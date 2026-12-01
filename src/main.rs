#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod deps;
mod gallery;
mod i18n;
mod settings;
mod signin;
mod ytdlp;

use i18n::{tr, trf};
use settings::{Settings, BROWSERS};
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use ytdlp::{CookieSource, Event, Fetched, Options, PidSlot, Problem, Site, VideoInfo};

slint::include_modules!();

// Must match the status numbers used in ui/app.slint.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Fetching = 0,
    Queued = 1,
    Downloading = 2,
    Processing = 3,
    Done = 4,
    Failed = 5,
    Cancelled = 6,
}

struct Job {
    id: i32,
    url: String,
    /// Set when the link holds several videos (an X post, for example): which one this row is.
    item: Option<usize>,
    /// False until yt-dlp has told us what the link is.
    resolved: bool,
    opts: Options,
    out_dir: PathBuf,
    status: Status,
    cancel: Arc<AtomicBool>,
    pid: PidSlot,
    file: Option<PathBuf>,
    /// Which stream is downloading (video first, then audio) and its format id.
    phase: (u32, String),
    /// The cookie setting the user had chosen; it decides the advice in error messages.
    cookie_setting: CookieSource,
    /// The cookie setting to make one more attempt with if the current one fails (see `ytdlp::cookie_plan`).
    fallback: Option<CookieSource>,
    /// What went wrong on the earlier attempt, kept to report if the other one fails too.
    earlier_error: Option<String>,
    /// The link held no video, so its photos and GIFs are being downloaded instead.
    auto_photos: bool,
}

impl Job {
    /// A new row that still has to find out what its link is. `opts.cookies` holds the first
    /// cookie setting to try, `fallback` the second.
    fn new(id: i32, url: String, opts: Options, out_dir: PathBuf, cookie_setting: CookieSource, fallback: Option<CookieSource>) -> Self {
        Job {
            id,
            url,
            item: None,
            resolved: false,
            opts,
            out_dir,
            status: Status::Fetching,
            cancel: Arc::new(AtomicBool::new(false)),
            pid: Arc::new(Mutex::new(None)),
            file: None,
            phase: (0, String::new()),
            cookie_setting,
            fallback,
            earlier_error: None,
            auto_photos: false,
        }
    }
}

/// A playlist whose videos the user still has to choose.
struct Picker {
    /// The placeholder row of the playlist link.
    job_id: i32,
    title: String,
    /// Each video, and whether it lacks a URL of its own (see `expand_playlist`).
    entries: Vec<(VideoInfo, bool)>,
    /// The previews loaded so far, one slot per entry.
    thumbs: Vec<Option<Thumb>>,
    /// Tells the preview loader to stop once the choice has been made.
    stop: Arc<AtomicBool>,
}

type Thumb = SharedPixelBuffer<Rgba8Pixel>;

struct App {
    ui: slint::Weak<AppWindow>,
    model: Rc<VecModel<QueueItem>>,
    /// Playlists waiting for the user's choice; the first one is on screen.
    pickers: VecDeque<Picker>,
    /// The rows of the chooser that is on screen.
    pick_model: Rc<VecModel<PickItem>>,
    jobs: Vec<Job>,
    next_id: i32,
    settings: Settings,
    /// A sign-in that is in progress: its cancel flag and the browser's process id.
    signin: Option<(Arc<AtomicBool>, PidSlot)>,
    /// yt-dlp is replacing its own program file: nothing new starts until it is done.
    tools_busy: bool,
    /// Rows whose details are to be fetched once that update is done.
    deferred: Vec<i32>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Run `f` against the app state. Only ever called on the UI thread.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

/// Hop from a worker thread back to the UI thread.
fn post(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        with_app(f);
    });
}

fn cookie_source(s: &Settings) -> CookieSource {
    if !s.use_cookies {
        CookieSource::None
    } else if !s.cookies_file.trim().is_empty() {
        CookieSource::File(s.cookies_file.trim().to_string())
    } else {
        CookieSource::Browser(BROWSERS[s.browser as usize].to_string())
    }
}

fn options_from(s: &Settings) -> Options {
    Options {
        images: s.mode == 2,
        audio: s.mode == 1,
        quality: s.quality as usize,
        container: s.container as usize,
        audio_format: s.audio_format as usize,
        subtitles: s.subtitles,
        sub_langs: s.sub_langs.clone(),
        embed_thumb: s.embed_thumb,
        cookies: cookie_source(s),
    }
}

/// "x.com/user/status/1" for a row that has no title of its own.
fn bare_link(url: &str) -> String {
    url.split_once("://").map(|(_, r)| r).unwrap_or(url).trim_start_matches("www.").to_string()
}

fn site_prefix(url: &str) -> &'static str {
    match ytdlp::site_of(url) {
        Site::YouTube => "YouTube  ·  ",
        Site::TikTok => "TikTok  ·  ",
        Site::X => "X  ·  ",
        Site::Instagram => "Instagram  ·  ",
        Site::Other => "",
    }
}

fn subtitle_for(info: &VideoInfo, opts: &Options) -> String {
    let mut parts = Vec::new();
    if !info.site.is_empty() {
        parts.push(info.site.clone());
    }
    if !info.uploader.is_empty() {
        parts.push(info.uploader.clone());
    }
    if let Some(d) = info.duration.filter(|d| *d > 0.0) {
        parts.push(ytdlp::fmt_duration(d));
    }
    parts.push(opts.label());
    parts.join("  ·  ")
}

impl App {
    fn index(&self, id: i32) -> Option<usize> {
        self.jobs.iter().position(|j| j.id == id)
    }

    fn update_row(&self, idx: usize, f: impl FnOnce(&mut QueueItem)) {
        if let Some(mut row) = self.model.row_data(idx) {
            f(&mut row);
            self.model.set_row_data(idx, row);
        }
    }

    fn set_status(&mut self, idx: usize, status: Status, detail: &str) {
        self.jobs[idx].status = status;
        self.update_row(idx, |r| {
            r.status = status as i32;
            r.detail = detail.into();
            if status == Status::Done {
                r.progress = 1.0;
            }
        });
        self.refresh_counts();
    }

    fn refresh_counts(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let active = self.jobs.iter().filter(|j| !is_finished(j.status)).count();
            ui.set_active_count(active as i32);
            ui.set_finished_count((self.jobs.len() - active) as i32);
        }
    }

    // ------------------------------------------------------------ adding

    fn add_urls(&mut self, text: &str) {
        for url in text.split_whitespace() {
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            let mut opts = options_from(&self.settings);
            let setting = opts.cookies.clone();
            // yt-dlp doesn't know TikTok photo posts: their photos come from the photo tool, their
            // soundtrack from the same post under its /video/ address.
            let tiktok_photos = ytdlp::site_of(url) == Site::TikTok && url.contains("/photo/");
            let url = if tiktok_photos && opts.audio { ytdlp::tiktok_as_video(url) } else { url.to_string() };
            let (first, fallback) = ytdlp::cookie_plan(&setting, &url);
            opts.cookies = first;
            self.model.push(QueueItem {
                id,
                title: url.as_str().into(),
                subtitle: opts.label().into(),
                status: Status::Fetching as i32,
                detail: tr("Getting video details…").into(),
                audio: opts.audio,
                ..Default::default()
            });
            let wants_photos = opts.images || (tiktok_photos && !opts.audio);
            self.jobs.push(Job::new(id, url.clone(), opts, PathBuf::from(&self.settings.out_dir), setting, fallback));
            let idx = self.jobs.len() - 1;
            if wants_photos {
                // Photo posts have nothing for yt-dlp to describe, so they go straight into the queue.
                self.queue_photos(idx, url, None);
            } else {
                self.spawn_fetch(idx);
            }
        }
        self.pump();
    }

    /// Turn a row into a download of the photos and GIFs of `url`. Used for Photos & GIFs mode and
    /// for links that turn out to hold no video. `title`: the post's title, when yt-dlp has told it.
    fn queue_photos(&mut self, idx: usize, url: String, title: Option<&str>) {
        let job = &mut self.jobs[idx];
        // The photo tool starts afresh with the cookie plan (on TikTok: without cookies first).
        let (first, fallback) = ytdlp::cookie_plan(&job.cookie_setting, &url);
        job.auto_photos = !job.opts.images;
        job.opts.images = true;
        job.opts.cookies = first;
        job.fallback = fallback;
        job.earlier_error = None;
        job.item = None;
        job.resolved = true;
        job.status = Status::Queued;
        let title = title.map(str::to_string).unwrap_or_else(|| bare_link(&url));
        let subtitle = format!("{}{}", site_prefix(&url), tr("Photos and GIFs"));
        job.url = url;
        self.update_row(idx, |r| {
            r.title = title.into();
            r.subtitle = subtitle.into();
            r.status = Status::Queued as i32;
            r.detail = tr("Waiting…").into();
            r.audio = false;
        });
        self.refresh_counts();
    }

    fn spawn_fetch(&mut self, idx: usize) {
        if self.tools_busy {
            // yt-dlp is replacing itself; this row goes as soon as that is done.
            self.deferred.push(self.jobs[idx].id);
            self.update_row(idx, |r| r.detail = tr("Waiting for the yt-dlp update…").into());
            return;
        }
        let job = &self.jobs[idx];
        let (id, url, cookies, pid, cancel) = (job.id, job.url.clone(), job.opts.cookies.clone(), job.pid.clone(), job.cancel.clone());
        std::thread::spawn(move || {
            let result = ytdlp::fetch_info(&url, &cookies, &pid);
            if !cancel.load(Ordering::SeqCst) {
                post(move |app| app.on_fetched(id, result));
            }
        });
    }

    /// After a failed attempt, set the row up for one more with the other cookie setting, if that may help.
    fn try_other_cookies(&mut self, idx: usize, raw: &str) -> bool {
        let job = &mut self.jobs[idx];
        let used_cookies = job.opts.cookies != CookieSource::None;
        let Some(next) = job.fallback.take_if(|_| ytdlp::worth_other_cookies(raw, used_cookies)) else { return false };
        job.opts.cookies = next;
        job.earlier_error = Some(raw.to_string());
        true
    }

    /// Mark a row as failed, telling the more useful of its attempts' errors.
    fn fail(&mut self, idx: usize, raw: String) {
        let job = &mut self.jobs[idx];
        let raw = match job.earlier_error.take() {
            Some(first) => ytdlp::telling_error(first, raw),
            None => raw,
        };
        let msg = if !job.opts.images {
            ytdlp::friendly_error(&raw, &job.cookie_setting)
        } else if job.auto_photos && raw == gallery::NOTHING_FOUND {
            tr("Nothing to download was found at this link: no video, photos or GIFs.")
        } else if job.auto_photos && ytdlp::classify(&raw) == Problem::Unsupported {
            tr("This link isn't supported.")
        } else {
            gallery::friendly_error(&raw, &job.cookie_setting)
        };
        self.set_status(idx, Status::Failed, &msg);
    }

    /// The details of a link couldn't be read. Before reporting it, try the other cookie setting,
    /// then what a post without video does have.
    fn on_fetch_failed(&mut self, idx: usize, raw: String) {
        if self.try_other_cookies(idx, &raw) {
            self.spawn_fetch(idx);
            return;
        }
        let photo = ytdlp::tiktok_photo_url(&raw);
        let job = &mut self.jobs[idx];
        if job.opts.audio {
            // A short link to a TikTok photo post: its soundtrack is under the post's /video/ address.
            if let Some(url) = photo.map(|p| ytdlp::tiktok_as_video(&p)).filter(|u| *u != job.url) {
                let (first, fallback) = ytdlp::cookie_plan(&job.cookie_setting, &url);
                (job.url, job.opts.cookies, job.fallback, job.earlier_error) = (url, first, fallback, None);
                self.spawn_fetch(idx);
                return;
            }
        } else if matches!(ytdlp::classify(&raw), Problem::NoVideo | Problem::Unsupported) {
            // No video behind the link (a TikTok photo post, a picture post on X): get its photos and GIFs.
            let url = photo.unwrap_or_else(|| job.url.clone());
            self.queue_photos(idx, url, None);
            return;
        }
        self.fail(idx, raw);
    }

    fn on_fetched(&mut self, id: i32, result: Result<Fetched, String>) {
        let Some(idx) = self.index(id) else { return };
        if self.jobs[idx].status != Status::Fetching {
            return;
        }
        match result {
            Err(e) => self.on_fetch_failed(idx, e),
            Ok(Fetched::Single(info)) => {
                if info.audio_only && !self.jobs[idx].opts.audio && ytdlp::site_of(&info.url) == Site::TikTok {
                    // A TikTok photo post under its /video/ address: yt-dlp sees only its soundtrack.
                    self.queue_photos(idx, info.url.replacen("/video/", "/photo/", 1), Some(&info.title));
                } else {
                    self.apply_info(idx, &info);
                }
                fetch_thumbs(vec![(id, info.thumb_url.clone())]);
            }
            Ok(Fetched::Playlist { title, entries }) => {
                if entries.is_empty() {
                    self.set_status(idx, Status::Failed, &tr("This playlist has no downloadable videos."));
                    return;
                }
                // Several videos behind one link (an X post) can't be addressed by their own URLs:
                // download them as "video N of the original link" instead.
                let source = self.jobs[idx].url.clone();
                let mut seen: HashMap<&str, usize> = HashMap::new();
                for e in &entries {
                    *seen.entry(e.url.as_str()).or_default() += 1;
                }
                let shared: Vec<bool> = entries.iter().map(|e| e.url.is_empty() || e.url == source || seen[e.url.as_str()] > 1).collect();
                let same_post = shared.iter().all(|s| *s);
                let entries: Vec<(VideoInfo, bool)> = entries.into_iter().zip(shared).collect();
                if same_post || entries.len() == 1 {
                    self.expand_playlist(idx, &title, !same_post, entries.into_iter().map(|(info, shared)| (info, shared, None)).collect());
                } else {
                    // A real playlist: let the user choose which videos to take before anything starts.
                    self.update_row(idx, |r| {
                        r.title = title.as_str().into();
                        r.detail = tr("Choose which videos to download…").into();
                    });
                    let stop = Arc::new(AtomicBool::new(false));
                    fetch_pick_thumbs(id, entries.iter().map(|(info, _)| info.thumb_url.clone()).collect(), stop.clone());
                    self.pickers.push_back(Picker { job_id: id, title, thumbs: vec![None; entries.len()], entries, stop });
                    if self.pickers.len() == 1 {
                        self.show_picker();
                    }
                }
            }
        }
        self.pump();
    }

    /// Replace the placeholder row of a playlist link with one row per video.
    /// `in_folder`: save them into a folder named after the playlist.
    /// Each entry carries a flag (true when it has no URL of its own and is addressed by its position
    /// in the link) and its preview, when the chooser has already loaded it.
    fn expand_playlist(&mut self, idx: usize, title: &str, in_folder: bool, entries: Vec<(VideoInfo, bool, Option<Thumb>)>) {
        let template = self.jobs.remove(idx);
        self.model.remove(idx);
        let out_dir = if in_folder { template.out_dir.join(ytdlp::safe_folder_name(title)) } else { template.out_dir.clone() };
        let mut thumbs = Vec::new();
        for (n, (info, shared, thumb)) in entries.iter().enumerate() {
            let item = shared.then_some(info.index);
            let id = self.next_id;
            self.next_id += 1;
            self.model.insert(idx + n, QueueItem { id, audio: template.opts.audio, ..Default::default() });
            let url = if item.is_some() { template.url.clone() } else { info.url.clone() };
            // Each video starts with the cookie setting that worked for the list.
            let job = Job::new(id, url, template.opts.clone(), out_dir.clone(), template.cookie_setting.clone(), template.fallback.clone());
            self.jobs.insert(idx + n, Job { item, ..job });
            self.apply_info(idx + n, info);
            match thumb {
                Some(buf) => self.set_thumb(id, buf.clone()),
                None => thumbs.push((id, info.thumb_url.clone())),
            }
        }
        fetch_thumbs(thumbs);
    }

    // ------------------------------------------------------------ choosing playlist videos

    /// Show the playlist at the front of the line in the chooser, or hide the chooser when none is waiting.
    fn show_picker(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        match self.pickers.front() {
            Some(p) => {
                let rows: Vec<PickItem> = p
                    .entries
                    .iter()
                    .zip(&p.thumbs)
                    .map(|((info, _), thumb)| PickItem {
                        number: info.index as i32,
                        title: info.title.as_str().into(),
                        info: info.uploader.as_str().into(),
                        duration: info.duration.filter(|d| *d > 0.0).map(ytdlp::fmt_duration).unwrap_or_default().into(),
                        thumb: thumb.clone().map(slint::Image::from_rgba8).unwrap_or_default(),
                        has_thumb: thumb.is_some(),
                        checked: true,
                    })
                    .collect();
                ui.set_picker_selected(rows.len() as i32);
                self.pick_model.set_vec(rows);
                ui.set_picker_title(p.title.as_str().into());
                ui.set_picker_visible(true);
            }
            None => {
                ui.set_picker_visible(false);
                self.pick_model.set_vec(Vec::new());
            }
        }
    }

    /// A preview for the chooser has arrived; `job_id` says which playlist it belongs to.
    fn set_pick_thumb(&mut self, job_id: i32, row: usize, buf: Thumb) {
        let Some(pos) = self.pickers.iter().position(|p| p.job_id == job_id) else { return };
        if pos == 0 {
            if let Some(mut r) = self.pick_model.row_data(row) {
                r.thumb = slint::Image::from_rgba8(buf.clone());
                r.has_thumb = true;
                self.pick_model.set_row_data(row, r);
            }
        }
        if let Some(slot) = self.pickers[pos].thumbs.get_mut(row) {
            *slot = Some(buf);
        }
    }

    fn picker_count(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.set_picker_selected(self.pick_model.iter().filter(|r| r.checked).count() as i32);
        }
    }

    fn picker_toggle(&self, row: usize) {
        if let Some(mut r) = self.pick_model.row_data(row) {
            r.checked = !r.checked;
            self.pick_model.set_row_data(row, r);
            self.picker_count();
        }
    }

    fn picker_set_all(&self, checked: bool) {
        for i in 0..self.pick_model.row_count() {
            if let Some(mut r) = self.pick_model.row_data(i).filter(|r| r.checked != checked) {
                r.checked = checked;
                self.pick_model.set_row_data(i, r);
            }
        }
        self.picker_count();
    }

    /// Queue the ticked videos (`confirm`), or drop the playlist altogether.
    fn picker_close(&mut self, confirm: bool) {
        let Some(p) = self.pickers.pop_front() else { return };
        p.stop.store(true, Ordering::SeqCst);
        let chosen: Vec<(VideoInfo, bool, Option<Thumb>)> = p
            .entries
            .into_iter()
            .zip(p.thumbs)
            .enumerate()
            .filter(|(i, _)| confirm && self.pick_model.row_data(*i).is_some_and(|r| r.checked))
            .map(|(_, ((info, shared), thumb))| (info, shared, thumb))
            .collect();
        if let Some(idx) = self.index(p.job_id) {
            if chosen.is_empty() {
                self.jobs.remove(idx);
                self.model.remove(idx);
            } else {
                self.expand_playlist(idx, &p.title, true, chosen);
            }
        }
        self.show_picker();
        self.pump();
    }

    fn apply_info(&mut self, idx: usize, info: &VideoInfo) {
        let job = &mut self.jobs[idx];
        if job.item.is_none() {
            job.url = info.url.clone();
        }
        job.resolved = true;
        job.status = Status::Queued;
        let subtitle = subtitle_for(info, &job.opts);
        self.update_row(idx, |r| {
            r.title = info.title.as_str().into();
            r.subtitle = subtitle.into();
            r.age = info.age_restricted;
            r.status = Status::Queued as i32;
            r.detail = tr("Waiting…").into();
        });
    }

    // ------------------------------------------------------------ running

    /// Start queued jobs until the concurrency limit is reached.
    fn pump(&mut self) {
        while !self.tools_busy {
            let running = self.jobs.iter().filter(|j| matches!(j.status, Status::Downloading | Status::Processing)).count();
            if running >= self.settings.concurrency.max(1) as usize {
                break;
            }
            let Some(idx) = self.jobs.iter().position(|j| j.status == Status::Queued) else { break };
            self.start(idx);
        }
        self.refresh_counts();
    }

    fn start(&mut self, idx: usize) {
        if self.jobs[idx].opts.images {
            self.set_status(idx, Status::Processing, &tr("Looking for photos and GIFs…"));
            let job = &self.jobs[idx];
            let (id, pid, url, out_dir, cookies) = (job.id, job.pid.clone(), job.url.clone(), job.out_dir.clone(), job.opts.cookies.clone());
            std::thread::spawn(move || {
                let _ = std::fs::create_dir_all(&out_dir);
                let result = gallery::run(&url, &out_dir, id, &cookies, &pid, |n| post(move |app| app.on_image_count(id, n)));
                post(move |app| app.on_images_finished(id, result));
            });
            return;
        }
        self.jobs[idx].phase = (0, String::new());
        self.set_status(idx, Status::Downloading, &tr("Starting…"));
        self.update_row(idx, |r| r.progress = 0.0);
        let job = &self.jobs[idx];
        let (id, pid) = (job.id, job.pid.clone());
        let args = ytdlp::download_args(&job.opts, &job.out_dir, &job.url, job.item);
        let out_dir = job.out_dir.clone();
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&out_dir);
            let mut last = Instant::now() - Duration::from_secs(1);
            let result = ytdlp::run_download(&args, &pid, |ev| {
                // Progress lines arrive many times a second; ten UI updates a second is plenty.
                if matches!(ev, Event::Progress { .. }) {
                    if last.elapsed() < Duration::from_millis(100) {
                        return;
                    }
                    last = Instant::now();
                }
                post(move |app| app.on_event(id, ev));
            });
            post(move |app| app.on_finished(id, result));
        });
    }

    fn on_image_count(&mut self, id: i32, n: usize) {
        let Some(idx) = self.index(id) else { return };
        if self.jobs[idx].status == Status::Processing {
            let text = trf("Downloading  ·  files: {}", &[&n.to_string()]);
            self.update_row(idx, |r| r.detail = text.into());
        }
    }

    fn on_images_finished(&mut self, id: i32, result: Result<Vec<PathBuf>, String>) {
        let Some(idx) = self.index(id) else { return };
        if self.jobs[idx].status == Status::Processing && !self.jobs[idx].cancel.load(Ordering::SeqCst) {
            match result {
                Ok(files) => {
                    let n = files.len();
                    self.jobs[idx].file = files.first().cloned();
                    self.set_status(idx, Status::Done, &trf("Saved  ·  files: {}", &[&n.to_string()]));
                    // Use the first picture as the preview.
                    std::thread::spawn(move || {
                        for file in files {
                            let Ok(img) = image::open(&file) else { continue };
                            let img = img.thumbnail(320, 320).to_rgba8();
                            let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), img.width(), img.height());
                            post(move |app| app.set_thumb(id, buf));
                            break;
                        }
                    });
                }
                Err(e) if self.try_other_cookies(idx, &e) => self.set_status(idx, Status::Queued, &tr("Waiting…")),
                Err(e) => self.fail(idx, e),
            }
        }
        self.pump();
    }

    fn on_event(&mut self, id: i32, ev: Event) {
        let Some(idx) = self.index(id) else { return };
        if !matches!(self.jobs[idx].status, Status::Downloading | Status::Processing) {
            return;
        }
        match ev {
            Event::File(f) => self.jobs[idx].file = Some(PathBuf::from(f)),
            Event::Processing => {
                if self.jobs[idx].status != Status::Processing {
                    self.set_status(idx, Status::Processing, &tr("Finishing up (merging and converting)…"));
                    self.update_row(idx, |r| r.progress = 1.0);
                }
            }
            Event::Progress { downloaded, total, speed, eta, format_id } => {
                // Subtitles and thumbnails also report progress; ignore those tiny files.
                if total.is_some_and(|t| t < 256.0 * 1024.0) {
                    return;
                }
                let job = &mut self.jobs[idx];
                if job.phase.1.is_empty() {
                    job.phase.1 = format_id;
                } else if job.phase.1 != format_id {
                    job.phase = (job.phase.0 + 1, format_id);
                }
                let frac = total.map(|t| (downloaded / t.max(1.0)).clamp(0.0, 1.0)).unwrap_or(0.0) as f32;
                // A video is two downloads (picture, then sound); give the picture most of the bar.
                let overall = if job.opts.audio {
                    frac
                } else if job.phase.0 == 0 {
                    frac * 0.92
                } else {
                    0.92 + frac * 0.08
                };
                let mut parts = vec![format!("{:.0}%", overall * 100.0)];
                match total {
                    Some(t) => parts.push(trf("{} of {}", &[&ytdlp::fmt_bytes(downloaded), &ytdlp::fmt_bytes(t)])),
                    None => parts.push(ytdlp::fmt_bytes(downloaded)),
                }
                if let Some(s) = speed.filter(|s| *s > 0.0) {
                    parts.push(format!("{}/s", ytdlp::fmt_bytes(s)));
                }
                if let Some(e) = eta {
                    parts.push(trf("{} left", &[&ytdlp::fmt_duration(e)]));
                }
                if self.jobs[idx].status == Status::Processing {
                    self.jobs[idx].status = Status::Downloading;
                }
                self.update_row(idx, |r| {
                    r.status = Status::Downloading as i32;
                    r.progress = overall;
                    r.detail = parts.join("  ·  ").into();
                });
            }
        }
    }

    fn on_finished(&mut self, id: i32, result: Result<Option<String>, String>) {
        let Some(idx) = self.index(id) else { return };
        if !matches!(self.jobs[idx].status, Status::Downloading | Status::Processing) {
            self.pump();
            return;
        }
        if self.jobs[idx].cancel.load(Ordering::SeqCst) {
            self.set_status(idx, Status::Cancelled, &tr("Cancelled"));
        } else {
            match result {
                Ok(file) => {
                    if let Some(f) = file {
                        self.jobs[idx].file = Some(PathBuf::from(f));
                    }
                    let detail = match self.jobs[idx].file.as_ref().and_then(|f| std::fs::metadata(f).ok()) {
                        Some(meta) => format!("{}  ·  {}", tr("Saved"), ytdlp::fmt_bytes(meta.len() as f64)),
                        None => tr("Saved"),
                    };
                    self.set_status(idx, Status::Done, &detail);
                }
                Err(e) if self.try_other_cookies(idx, &e) => {
                    self.set_status(idx, Status::Queued, &tr("Waiting…"));
                    self.update_row(idx, |r| r.progress = 0.0);
                }
                Err(e) => self.fail(idx, e),
            }
        }
        self.pump();
    }

    // ------------------------------------------------------------ row actions

    fn cancel(&mut self, id: i32) {
        let Some(idx) = self.index(id) else { return };
        let job = &self.jobs[idx];
        if is_finished(job.status) {
            return;
        }
        job.cancel.store(true, Ordering::SeqCst);
        let pid = *job.pid.lock().unwrap();
        if let Some(pid) = pid {
            std::thread::spawn(move || deps::kill_tree(pid));
        }
        self.set_status(idx, Status::Cancelled, &tr("Cancelled"));
        self.pump();
    }

    fn retry(&mut self, id: i32) {
        let Some(idx) = self.index(id) else { return };
        if !matches!(self.jobs[idx].status, Status::Failed | Status::Cancelled) {
            return;
        }
        // Pick up the current cookie settings, so "turn on cookies, then retry" works.
        let setting = cookie_source(&self.settings);
        let job = &mut self.jobs[idx];
        let (first, fallback) = ytdlp::cookie_plan(&setting, &job.url);
        (job.opts.cookies, job.fallback, job.earlier_error, job.cookie_setting) = (first, fallback, None, setting);
        job.cancel = Arc::new(AtomicBool::new(false));
        job.pid = Arc::new(Mutex::new(None));
        self.update_row(idx, |r| r.progress = 0.0);
        if self.jobs[idx].resolved {
            self.set_status(idx, Status::Queued, &tr("Waiting…"));
            self.pump();
        } else {
            self.set_status(idx, Status::Fetching, &tr("Getting video details…"));
            self.spawn_fetch(idx);
        }
    }

    fn remove(&mut self, id: i32) {
        let Some(idx) = self.index(id) else { return };
        if is_finished(self.jobs[idx].status) {
            self.jobs.remove(idx);
            self.model.remove(idx);
            self.refresh_counts();
        }
    }

    fn clear_finished(&mut self) {
        for idx in (0..self.jobs.len()).rev() {
            if is_finished(self.jobs[idx].status) {
                self.jobs.remove(idx);
                self.model.remove(idx);
            }
        }
        self.refresh_counts();
    }

    fn reveal(&self, id: i32) {
        if let Some(idx) = self.index(id) {
            deps::reveal(self.jobs[idx].file.as_deref(), &self.jobs[idx].out_dir);
        }
    }

    fn set_thumb(&self, id: i32, buf: SharedPixelBuffer<Rgba8Pixel>) {
        if let Some(idx) = self.index(id) {
            self.update_row(idx, |r| {
                r.thumb = slint::Image::from_rgba8(buf);
                r.has_thumb = true;
            });
        }
    }

    // ------------------------------------------------------------ updating yt-dlp

    /// Hold back new downloads while yt-dlp replaces its program file.
    fn tools_update_started(&mut self) {
        self.tools_busy = true;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_updating(true);
            ui.set_update_note("".into());
        }
    }

    /// `note`: the result to show in Settings (only when the update was asked for there).
    fn tools_update_finished(&mut self, note: Option<String>, version: String) {
        self.tools_busy = false;
        if let Some(ui) = self.ui.upgrade() {
            ui.set_updating(false);
            if !version.is_empty() {
                ui.set_ytdlp_version(version.into());
            }
            if let Some(note) = note {
                ui.set_update_note(note.into());
            }
        }
        for id in std::mem::take(&mut self.deferred) {
            if let Some(idx) = self.index(id).filter(|&i| self.jobs[i].status == Status::Fetching) {
                self.update_row(idx, |r| r.detail = tr("Getting video details…").into());
                self.spawn_fetch(idx);
            }
        }
        self.pump();
    }
}

/// Update yt-dlp in place. `tools_update_started` must have run first, on the UI thread.
/// `manual`: asked for in Settings, so the result is shown there.
fn run_ytdlp_update(manual: bool) {
    let result = deps::update_ytdlp();
    deps::mark_update_checked();
    let version = deps::ytdlp_version().unwrap_or_default();
    let note = manual.then(|| match result {
        Ok(()) => tr("Up to date"),
        Err(e) => e,
    });
    post(move |app| app.tools_update_finished(note, version));
}

fn is_finished(s: Status) -> bool {
    matches!(s, Status::Done | Status::Failed | Status::Cancelled)
}

/// Download preview images in the background, one after another.
fn fetch_thumbs(list: Vec<(i32, Option<String>)>) {
    std::thread::spawn(move || {
        for (id, url) in list {
            let Some(buf) = url.as_deref().and_then(load_thumb) else { continue };
            post(move |app| app.set_thumb(id, buf));
        }
    });
}

fn load_thumb(url: &str) -> Option<Thumb> {
    let mut resp = ureq::get(url).call().ok()?;
    let bytes = resp.body_mut().read_to_vec().ok()?;
    let img = image::load_from_memory(&bytes).ok()?.thumbnail(320, 320).to_rgba8();
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), img.width(), img.height()))
}

/// Previews for the "choose videos" dialog: a few at a time, top of the list first,
/// until all are loaded or the dialog is closed.
fn fetch_pick_thumbs(job_id: i32, urls: Vec<Option<String>>, stop: Arc<AtomicBool>) {
    let urls = Arc::new(urls);
    let next = Arc::new(AtomicUsize::new(0));
    for _ in 0..4 {
        let (urls, next, stop) = (urls.clone(), next.clone(), stop.clone());
        std::thread::spawn(move || loop {
            let row = next.fetch_add(1, Ordering::SeqCst);
            if row >= urls.len() || stop.load(Ordering::SeqCst) {
                break;
            }
            let Some(buf) = urls[row].as_deref().and_then(load_thumb) else { continue };
            post(move |app| app.set_pick_thumb(job_id, row, buf));
        });
    }
}

// ---------------------------------------------------------------- settings <-> UI

fn apply_settings(ui: &AppWindow, s: &Settings) {
    ui.set_out_dir(s.out_dir.as_str().into());
    ui.set_mode_index(s.mode);
    ui.set_quality_index(s.quality);
    ui.set_container_index(s.container);
    ui.set_audio_format_index(s.audio_format);
    ui.set_subtitles(s.subtitles);
    ui.set_embed_thumb(s.embed_thumb);
    ui.set_use_cookies(s.use_cookies);
    ui.set_browser_index(s.browser);
    ui.set_cookies_file(s.cookies_file.as_str().into());
    ui.set_sub_langs(s.sub_langs.as_str().into());
    ui.set_concurrency_index(s.concurrency - 1);
    ui.set_font_index(s.font);
    ui.set_language_index(i18n::index_of(&s.language) as i32);
}

fn read_settings(ui: &AppWindow, out_dir: String) -> Settings {
    Settings {
        out_dir,
        mode: ui.get_mode_index(),
        quality: ui.get_quality_index(),
        container: ui.get_container_index(),
        audio_format: ui.get_audio_format_index(),
        subtitles: ui.get_subtitles(),
        embed_thumb: ui.get_embed_thumb(),
        use_cookies: ui.get_use_cookies(),
        browser: ui.get_browser_index(),
        cookies_file: ui.get_cookies_file().to_string(),
        sub_langs: ui.get_sub_langs().to_string(),
        concurrency: ui.get_concurrency_index() + 1,
        font: ui.get_font_index(),
        language: i18n::LANGS[(ui.get_language_index().max(0) as usize).min(i18n::LANGS.len() - 1)].to_string(),
    }
    .sanitized()
}

/// Switch both halves of the interface: the texts in app.slint and the ones produced in Rust.
fn apply_language(code: &str) {
    i18n::set_lang(code);
    let _ = slint::select_bundled_translation(code);
}

// ---------------------------------------------------------------- first-run setup

fn run_setup() {
    std::thread::spawn(|| {
        let missing = deps::missing();
        if !missing.is_empty() {
            let show = |text: String, progress: f32, error: String| {
                post(move |app| {
                    if let Some(ui) = app.ui.upgrade() {
                        ui.set_setup_visible(true);
                        ui.set_setup_text(text.into());
                        ui.set_setup_progress(progress);
                        ui.set_setup_error(error.into());
                    }
                });
            };
            show(tr("Getting things ready…"), -1.0, String::new());
            if let Err(e) = deps::install(&missing, &|label, f| show(label.to_string(), f, String::new())) {
                show("Setup didn't finish".into(), 0.0, e);
                return;
            }
            if missing.contains(&deps::Component::YtDlp) {
                deps::mark_update_checked(); // just downloaded the newest one
            }
        }
        // Let the user in straight away; asking yt-dlp for its version can take a few seconds.
        post(|app| {
            if let Some(ui) = app.ui.upgrade() {
                ui.set_setup_visible(false);
            }
        });
        // Sites change all the time and yt-dlp follows within days, so it updates itself once a day.
        if deps::update_due() {
            let (started, ready) = std::sync::mpsc::channel();
            post(move |app| {
                app.tools_update_started();
                let _ = started.send(());
            });
            // Replace the program file only once the app has stopped starting new downloads.
            if ready.recv().is_ok() {
                run_ytdlp_update(false);
            }
            return;
        }
        let version = deps::ytdlp_version().unwrap_or_default();
        post(move |app| {
            if let Some(ui) = app.ui.upgrade() {
                ui.set_ytdlp_version(version.into());
            }
        });
    });
}

/// Debug builds only: `UVD_DEMO=shot.png` fills the window with sample rows and saves a screenshot.
#[cfg(debug_assertions)]
fn demo(ui: &AppWindow, shot: String) {
    if let Ok(lang) = std::env::var("UVD_DEMO_LANG") {
        apply_language(&lang);
        ui.set_language_index(i18n::index_of(&lang) as i32);
    }
    let progress_text = format!("63%  ·  {}  ·  6.4 MB/s  ·  {}", trf("{} of {}", &["148 MB", "235 MB"]), trf("{} left", &["0:14"]));
    let rows: [(&str, String, i32, f32, String, bool, bool); 5] = [
        ("Building a line-following robot from scratch", "YouTube  ·  Workshop Notes  ·  18:42  ·  1080p · MP4".into(), 2, 0.63, progress_text, false, false),
        ("Servo arm test, take 4", format!("TikTok  ·  bench.builds  ·  0:27  ·  {} · MP4", tr("Best")), 3, 1.0, tr("Finishing up (merging and converting)…"), false, false),
        ("Morning ride, part 2", format!("Instagram  ·  trail.notes  ·  0:41  ·  {} · MP3", tr("Audio")), 4, 1.0, format!("{}  ·  1.3 MB", tr("Saved")), true, false),
        ("Laparoscopic suturing technique, full lecture", "YouTube  ·  Surgical Academy  ·  41:27  ·  1080p · MP4".into(), 5, 0.0, tr("Age-restricted video. Turn on “Browser cookies (18+)” and retry."), false, true),
        ("x.com/automationweekly/status/1987654321", format!("X  ·  {}", tr("Photos and GIFs")), 4, 1.0, trf("Saved  ·  files: {}", &["4"]), false, false),
    ];
    with_app(|app| {
        for (i, (title, sub, status, progress, detail, audio, age)) in rows.iter().enumerate() {
            let (w, h) = (320u32, 180u32);
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let t = (x + y) as f32 / (w + h) as f32;
                    let base = [(70u8, 60u8, 160u8), (30, 110, 120), (140, 70, 110), (150, 100, 50), (50, 90, 150)][i];
                    px.extend_from_slice(&[(base.0 as f32 * (0.5 + t)) as u8, (base.1 as f32 * (0.5 + t)) as u8, (base.2 as f32 * (0.5 + t)) as u8, 255]);
                }
            }
            let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, w, h);
            app.model.push(QueueItem {
                id: i as i32,
                title: (*title).into(),
                subtitle: sub.as_str().into(),
                thumb: slint::Image::from_rgba8(buf),
                has_thumb: true,
                status: *status,
                progress: *progress,
                detail: detail.as_str().into(),
                audio: *audio,
                age: *age,
            });
        }
    });
    ui.set_active_count(3);
    ui.set_finished_count(2);
    ui.set_ytdlp_version("2026.11.04".into());
    if let Ok(mode) = std::env::var("UVD_DEMO_MODE") {
        match mode.as_str() {
            "settings" => ui.invoke_demo_open_settings(),
            "signin" => {
                ui.set_signin_busy(true);
                ui.set_signin_status(tr("Sign in in the browser window that opened. It closes by itself once you're signed in.").into());
                ui.invoke_demo_open_settings();
            }
            "signedin" => {
                ui.set_signed_in(true);
                ui.set_signin_status(tr("Signed in. Failed downloads can now be retried.").into());
                ui.invoke_demo_open_settings();
            }
            "picker" => {
                with_app(|app| {
                    let titles = ["Line follower: choosing the sensors", "Line follower: wiring the motor driver", "Line follower: PID tuning on the bench", "Line follower: first laps", "Line follower: 3D-printed chassis, a very long title that has to be cut off somewhere near the end of the row", "Line follower: race day"];
                    let entries: Vec<(VideoInfo, bool)> = (0..18)
                        .map(|i| (VideoInfo { title: titles[i % titles.len()].into(), uploader: "Workshop Notes".into(), duration: Some(190.0 + 373.0 * i as f64), index: i + 1, ..Default::default() }, false))
                        .collect();
                    // Sample previews; the second row stays without one to show the placeholder.
                    let thumbs = (0..entries.len())
                        .map(|i| {
                            let base = [(70.0, 60.0, 160.0), (30.0, 110.0, 120.0), (140.0, 70.0, 110.0), (150.0, 100.0, 50.0), (50.0, 90.0, 150.0)][i % 5];
                            let px: Vec<u8> = (0..180u32)
                                .flat_map(|y| (0..320u32).map(move |x| 0.5 + (x + y) as f32 / 500.0))
                                .flat_map(|t| [(base.0 * t) as u8, (base.1 * t) as u8, (base.2 * t) as u8, 255])
                                .collect();
                            (i != 1).then(|| SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, 320, 180))
                        })
                        .collect();
                    app.pickers.push_back(Picker { job_id: -1, title: "Building a line-following robot from scratch".into(), entries, thumbs, stop: Default::default() });
                    app.show_picker();
                    app.picker_toggle(2);
                    app.picker_toggle(4);
                });
            }
            "literata" => ui.set_font_index(1),
            "settings-literata" => { ui.set_font_index(1); ui.invoke_demo_open_settings(); }
            "setup" => {
                ui.set_setup_visible(true);
                ui.set_setup_text("Downloading FFmpeg (2 of 3)".into());
                ui.set_setup_progress(0.42);
            }
            "e2e" => {
                with_app(|app| {
                    while app.model.row_count() > 0 { app.model.remove(0); }
                    // UVD_DEMO_SETTINGS: settings to test with instead of the saved ones (never written to disk).
                    if let Some(s) = std::env::var("UVD_DEMO_SETTINGS").ok().and_then(|j| serde_json::from_str::<Settings>(&j).ok()) {
                        app.settings = s.sanitized();
                        apply_settings(ui, &app.settings);
                    }
                    // UVD_DEMO_UPDATE: run the yt-dlp update while the links are being added.
                    if std::env::var("UVD_DEMO_UPDATE").is_ok() {
                        app.tools_update_started();
                        std::thread::spawn(|| run_ytdlp_update(false));
                    }
                    app.add_urls(&std::env::var("UVD_DEMO_URLS").unwrap_or_else(|_| "https://example.com/watch?v=one https://example.com/playlist?list=PL not-a-link https://example.com/watch?v=bad".into()));
                });
            }
            "empty" => {
                with_app(|app| app.clear_finished());
                with_app(|app| while app.model.row_count() > 0 { app.model.remove(0); });
                ui.set_active_count(0);
            }
            _ => {}
        }
    }
    let weak = ui.as_weak();
    let delay = std::env::var("UVD_DEMO_DELAY").ok().and_then(|d| d.parse().ok()).unwrap_or(900);
    slint::Timer::single_shot(Duration::from_millis(delay), move || {
        if let Some(ui) = weak.upgrade() {
            if let Ok(img) = ui.window().take_snapshot() {
                let _ = image::save_buffer(&shot, img.as_bytes(), img.width(), img.height(), image::ColorType::Rgba8);
            }
        }
        // Every row as text, also the ones scrolled out of the picture: "status | title | subtitle | detail | file".
        with_app(|app| {
            let rows: Vec<String> = app
                .jobs
                .iter()
                .zip(app.model.iter())
                .map(|(j, r)| format!("{:?} | {} | {} | {} | {}", j.status, r.title, r.subtitle, r.detail, j.file.as_ref().map(|f| f.display().to_string()).unwrap_or_default()))
                .collect();
            let _ = std::fs::write(format!("{shot}.txt"), rows.join("\n"));
        });
        let _ = slint::quit_event_loop();
    });
}

fn main() -> Result<(), slint::PlatformError> {
    settings::migrate_old_data();
    let ui = AppWindow::new()?;
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    let settings = Settings::load();
    apply_language(&settings.language);
    apply_settings(&ui, &settings);
    ui.set_signed_in(signin::cookies_path().exists());
    let model = Rc::new(VecModel::<QueueItem>::default());
    ui.set_items(ModelRc::from(model.clone()));

    let pick_model = Rc::new(VecModel::<PickItem>::default());
    ui.set_picker_items(ModelRc::from(pick_model.clone()));

    APP.with(|cell| {
        *cell.borrow_mut() =
            Some(App {
                ui: ui.as_weak(),
                model,
                pickers: VecDeque::new(),
                pick_model,
                jobs: Vec::new(),
                next_id: 1,
                settings,
                signin: None,
                tools_busy: false,
                deferred: Vec::new(),
            });
    });

    ui.on_picker_toggle(|row| {
        with_app(|app| app.picker_toggle(row.max(0) as usize));
    });
    ui.on_picker_set_all(|checked| {
        with_app(|app| app.picker_set_all(checked));
    });
    ui.on_picker_confirm(|| {
        with_app(|app| app.picker_close(true));
    });
    ui.on_picker_cancel(|| {
        with_app(|app| app.picker_close(false));
    });

    ui.on_add_url(|text| {
        with_app(|app| app.add_urls(&text));
    });
    ui.on_cancel(|id| {
        with_app(|app| app.cancel(id));
    });
    ui.on_retry(|id| {
        with_app(|app| app.retry(id));
    });
    ui.on_remove(|id| {
        with_app(|app| app.remove(id));
    });
    ui.on_reveal(|id| {
        with_app(|app| app.reveal(id));
    });
    ui.on_clear_finished(|| {
        with_app(|app| app.clear_finished());
    });
    ui.on_open_dir(|| {
        with_app(|app| {
            let dir = PathBuf::from(&app.settings.out_dir);
            let _ = std::fs::create_dir_all(&dir);
            deps::reveal(None, &dir);
        });
    });

    let weak = ui.as_weak();
    ui.on_settings_changed(move || {
        let Some(ui) = weak.upgrade() else { return };
        with_app(|app| {
            app.settings = read_settings(&ui, app.settings.out_dir.clone());
            apply_language(&app.settings.language);
            app.settings.save();
            app.pump(); // the download limit may have gone up
        });
    });

    // File dialogs run their own event loop, so they must not be opened while the app state is borrowed.
    let weak = ui.as_weak();
    ui.on_choose_dir(move || {
        let current = with_app(|app| app.settings.out_dir.clone()).unwrap_or_default();
        let Some(dir) = rfd::FileDialog::new().set_directory(&current).pick_folder() else { return };
        let dir = dir.to_string_lossy().into_owned();
        if let Some(ui) = weak.upgrade() {
            ui.set_out_dir(dir.as_str().into());
        }
        with_app(|app| {
            app.settings.out_dir = dir;
            app.settings.save();
        });
    });

    let weak = ui.as_weak();
    ui.on_choose_cookies_file(move || {
        let picked = rfd::FileDialog::new().add_filter("Cookies file", &["txt"]).pick_file();
        let (Some(file), Some(ui)) = (picked, weak.upgrade()) else { return };
        ui.set_cookies_file(file.to_string_lossy().as_ref().into());
        ui.invoke_settings_changed();
    });

    // Sign in through the user's own Chrome / Edge / Brave (see signin.rs).
    ui.on_sign_in(|site| {
        with_app(|app| {
            if app.signin.is_some() {
                return;
            }
            let (cancel, pid): (Arc<AtomicBool>, PidSlot) = Default::default();
            app.signin = Some((cancel.clone(), pid.clone()));
            if let Some(ui) = app.ui.upgrade() {
                ui.set_signin_busy(true);
                ui.set_signin_failed(false);
                // Firefox can't be watched from outside, so there the user closes the window themselves.
                let firefox = matches!(signin::chosen_browser(), Some((_, signin::Kind::Firefox)));
                ui.set_signin_status(if firefox {
                    tr("Sign in in the Firefox window that opened, then close that window.").into()
                } else {
                    tr("Sign in in the browser window that opened. It closes by itself once you're signed in.").into()
                });
            }
            std::thread::spawn(move || {
                let result = signin::run(signin::Account::from_index(site), &pid, &cancel);
                post(move |app| {
                    app.signin = None;
                    let Some(ui) = app.ui.upgrade() else { return };
                    ui.set_signin_busy(false);
                    match result {
                        Ok(_) => {
                            // From now on the saved sign-in is used for every download.
                            let file = signin::cookies_path().to_string_lossy().into_owned();
                            app.settings.use_cookies = true;
                            app.settings.cookies_file = file.clone();
                            app.settings.save();
                            ui.set_use_cookies(true);
                            ui.set_cookies_file(file.into());
                            ui.set_signed_in(true);
                            ui.set_signin_status(tr("Signed in. Failed downloads can now be retried.").into());
                        }
                        Err(e) => {
                            ui.set_signin_failed(true);
                            ui.set_signin_status(e.into());
                        }
                    }
                });
            });
        });
    });
    ui.on_cancel_sign_in(|| {
        with_app(|app| {
            if let Some((cancel, pid)) = &app.signin {
                cancel.store(true, Ordering::SeqCst);
                let pid = *pid.lock().unwrap();
                if let Some(pid) = pid {
                    std::thread::spawn(move || deps::kill_tree(pid));
                }
            }
        });
    });
    ui.on_sign_out(|| {
        with_app(|app| {
            if app.signin.is_some() {
                return;
            }
            signin::sign_out();
            let ours = signin::cookies_path().to_string_lossy().into_owned();
            if app.settings.cookies_file == ours {
                app.settings.cookies_file.clear();
                app.settings.use_cookies = false;
                app.settings.save();
            }
            if let Some(ui) = app.ui.upgrade() {
                ui.set_cookies_file(app.settings.cookies_file.as_str().into());
                ui.set_use_cookies(app.settings.use_cookies);
                ui.set_signed_in(false);
                ui.set_signin_failed(false);
                ui.set_signin_status(tr("Signed out. The saved sign-in was deleted.").into());
            }
        });
    });

    ui.on_update_ytdlp(|| {
        let start = with_app(|app| {
            let free = !app.tools_busy;
            if free {
                app.tools_update_started();
            }
            free
        });
        if start == Some(true) {
            std::thread::spawn(|| run_ytdlp_update(true));
        }
    });

    ui.on_retry_setup(run_setup);
    #[cfg(debug_assertions)]
    let demo_shot = std::env::var("UVD_DEMO").ok();
    #[cfg(not(debug_assertions))]
    let demo_shot: Option<String> = None;
    match demo_shot {
        #[cfg(debug_assertions)]
        Some(shot) => demo(&ui, shot),
        _ => run_setup(),
    }

    ui.run()?;

    // Don't leave yt-dlp running after the window closes.
    with_app(|app| {
        if let Some((cancel, pid)) = &app.signin {
            cancel.store(true, Ordering::SeqCst);
            let pid = *pid.lock().unwrap();
            if let Some(pid) = pid {
                deps::kill_tree(pid);
            }
        }
        for job in &app.jobs {
            job.cancel.store(true, Ordering::SeqCst);
            let pid = *job.pid.lock().unwrap();
            if let Some(pid) = pid {
                deps::kill_tree(pid);
            }
        }
    });
    Ok(())
}
