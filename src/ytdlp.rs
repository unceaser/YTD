//! Thin wrapper around the yt-dlp command line: building arguments, reading metadata,
//! running a download and turning its output into progress events.

use crate::deps;
use crate::i18n::{tr, trf};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

pub const QUALITY_LABELS: [&str; 6] = ["Best", "2160p", "1440p", "1080p", "720p", "480p"];
const QUALITY_HEIGHTS: [u32; 6] = [0, 2160, 1440, 1080, 720, 480];
pub const CONTAINERS: [&str; 2] = ["mp4", "mkv"];
pub const AUDIO_FORMATS: [&str; 4] = ["mp3", "m4a", "opus", "flac"];

/// yt-dlp can't put a cover into .webm, .flv or .avi and then reports the whole download as failed,
/// although the video is already saved. Such files are rewrapped first; picture and sound are copied as they are.
const REMUX_FOR_COVER: &str = "webm>mkv/flv>mkv/avi>mkv/aac>m4a/wav>mka/aiff>mka";

const PROGRESS_TEMPLATE: &str = "download:YTDP|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(info.format_id)s";
const POST_TEMPLATE: &str = "postprocess:YTDPP|%(progress.postprocessor)s";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Site {
    YouTube,
    TikTok,
    X,
    Instagram,
    Other,
}

/// Which service a link points to, judged by its host name.
pub fn site_of(url: &str) -> Site {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_lowercase();
    let host = host.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_string();
    let is = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if is("youtube.com") || is("youtu.be") || is("youtube-nocookie.com") {
        Site::YouTube
    } else if is("tiktok.com") {
        Site::TikTok
    } else if is("twitter.com") || is("x.com") || is("t.co") {
        Site::X
    } else if is("instagram.com") || is("instagr.am") {
        Site::Instagram
    } else {
        Site::Other
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CookieSource {
    None,
    Browser(String),
    File(String),
}

impl CookieSource {
    pub fn args(&self) -> Vec<String> {
        match self {
            CookieSource::None => vec![],
            CookieSource::Browser(b) => vec!["--cookies-from-browser".into(), b.clone()],
            CookieSource::File(f) => vec!["--cookies".into(), f.clone()],
        }
    }
}

/// With cookies turned on: which cookies to use first, and which to try if that attempt fails.
///
/// TikTok goes without them first. It answers "403 Forbidden" to signed-in cookies that come with
/// another browser's User-Agent (yt-dlp issue 18045), which is always the case here, and its public
/// posts need no cookies. Everywhere else cookies come first, as they unlock age-restricted videos.
pub fn cookie_plan(setting: &CookieSource, url: &str) -> (CookieSource, Option<CookieSource>) {
    match setting {
        CookieSource::None => (CookieSource::None, None),
        s if site_of(url) == Site::TikTok => (CookieSource::None, Some(s.clone())),
        s => (s.clone(), Some(CookieSource::None)),
    }
}

/// After a failed attempt: whether trying again with the other cookie setting makes sense.
pub fn worth_other_cookies(raw: &str, used_cookies: bool) -> bool {
    match classify(raw) {
        // Only an account opens these: cookies may help, going without them can't.
        Problem::Age | Problem::Login | Problem::Private => !used_cookies,
        // Nothing to do with cookies.
        Problem::Network | Problem::Unsupported | Problem::NoVideo | Problem::Gone => false,
        // Anything else may have been caused by the cookies themselves: a 403, cookies that can't be read.
        _ => used_cookies,
    }
}

/// Of the errors of two attempts at the same link, the one that tells the user more.
pub fn telling_error(first: String, second: String) -> String {
    let rank = |e: &str| match classify(e) {
        Problem::Cookies => 0,
        Problem::Age | Problem::Login | Problem::Private => 1,
        Problem::Other => 3,
        _ => 2,
    };
    if rank(&second) < rank(&first) {
        second
    } else {
        first
    }
}

/// A TikTok photo post named in a piece of text. yt-dlp doesn't support photo posts; a short link
/// to one ends in "Unsupported URL: https://www.tiktok.com/@user/photo/123".
pub fn tiktok_photo_url(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'')
        .map(|w| w.trim_end_matches(['.', ',', ';', ')']))
        .find(|w| w.starts_with("https://") && site_of(w) == Site::TikTok && w.contains("/photo/"))
        .map(str::to_string)
}

/// The same TikTok post under its /video/ address, where yt-dlp finds the soundtrack of a photo post.
pub fn tiktok_as_video(url: &str) -> String {
    url.replacen("/photo/", "/video/", 1)
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Photos and GIFs instead of video; handled by `gallery.rs`.
    pub images: bool,
    pub audio: bool,
    pub quality: usize,
    pub container: usize,
    pub audio_format: usize,
    pub subtitles: bool,
    pub sub_langs: String,
    pub embed_thumb: bool,
    pub cookies: CookieSource,
}

impl Options {
    /// Short human label, e.g. "1080p · MP4" or "Audio · MP3".
    pub fn label(&self) -> String {
        if self.images {
            tr("Photos and GIFs")
        } else if self.audio {
            format!("{} · {}", tr("Audio"), AUDIO_FORMATS[self.audio_format].to_uppercase())
        } else {
            let quality = if self.quality == 0 { tr("Best") } else { QUALITY_LABELS[self.quality].to_string() };
            format!("{} · {}", quality, CONTAINERS[self.container].to_uppercase())
        }
    }
}

fn common_args() -> Vec<String> {
    let mut a: Vec<String> = ["--no-warnings", "--encoding", "utf-8", "--no-playlist"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if let Some(dir) = deps::ffmpeg_dir() {
        a.push("--ffmpeg-location".into());
        a.push(dir.to_string_lossy().into_owned());
    }
    a
}

/// `item` is set for a post that holds several videos under one link (common on X):
/// it picks the n-th video of that link instead of the first.
pub fn download_args(o: &Options, out_dir: &Path, url: &str, item: Option<usize>) -> Vec<String> {
    let mut a = common_args();
    if let Some(n) = item {
        a.retain(|x| x != "--no-playlist");
        a.extend(["--yes-playlist".to_string(), "--playlist-items".to_string(), n.to_string()]);
    }
    let mut push = |items: &[&str]| a.extend(items.iter().map(|s| s.to_string()));
    push(&["--newline", "--progress", "--progress-template", PROGRESS_TEMPLATE]);
    push(&["--progress-template", POST_TEMPLATE]);
    push(&["--print", "after_move:YTDFILE|%(filepath)s"]);
    push(&["-P", &out_dir.to_string_lossy(), "-o", "%(title).180B [%(id)s].%(ext)s"]);
    push(&["--embed-metadata"]);

    if o.audio {
        push(&["-f", "ba/b", "-x", "--audio-format", AUDIO_FORMATS[o.audio_format], "--audio-quality", "0"]);
    } else {
        let h = QUALITY_HEIGHTS[o.quality];
        let res = if h == 0 { "res".to_string() } else { format!("res:{h}") };
        let sort = match (site_of(url), CONTAINERS[o.container], h) {
            // TikTok: take the best stream it offers. yt-dlp already ranks the
            // watermarked copies below the clean ones, whatever the sort order.
            (Site::TikTok, _, _) => res,
            // Up to 1080p YouTube offers H.264 + AAC, which plays everywhere.
            (_, "mp4", 1..=1080) => format!("{res},vcodec:h264,acodec:aac"),
            (_, "mp4", _) => format!("{res},ext:mp4:m4a"),
            _ => res,
        };
        push(&["-f", "bv*+ba/b", "-S", &sort, "--merge-output-format", CONTAINERS[o.container]]);
        if o.subtitles && !o.sub_langs.trim().is_empty() {
            let langs: String = o.sub_langs.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(",");
            push(&["--write-subs", "--write-auto-subs", "--sub-langs", &langs, "--embed-subs"]);
        }
    }
    if o.embed_thumb {
        if !o.audio {
            push(&["--remux-video", REMUX_FOR_COVER]);
        }
        push(&["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
    }
    a.extend(o.cookies.args());
    a.push("--".into());
    a.push(url.to_string());
    a
}

// ---------------------------------------------------------------- metadata

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoInfo {
    pub id: String,
    pub title: String,
    pub url: String,
    pub uploader: String,
    pub duration: Option<f64>,
    pub thumb_url: Option<String>,
    pub age_restricted: bool,
    /// "YouTube", "TikTok", "X", or yt-dlp's own name for other sites.
    pub site: String,
    /// Position inside its playlist or multi-video post (1-based); 0 for a single video.
    pub index: usize,
    /// Every format is sound only (a TikTok photo post looks like this to yt-dlp).
    pub audio_only: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fetched {
    Single(VideoInfo),
    Playlist { title: String, entries: Vec<VideoInfo> },
}

fn s(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn video_from(v: &Value, fallback_url: &str) -> VideoInfo {
    let id = s(v, "id");
    let key = [s(v, "extractor_key"), s(v, "ie_key")].into_iter().find(|k| !k.is_empty()).unwrap_or_default();
    let extractor = key.to_lowercase();
    let site = if extractor.contains("youtube") {
        "YouTube".to_string()
    } else if extractor.contains("tiktok") {
        "TikTok".to_string()
    } else if extractor.contains("twitter") {
        "X".to_string()
    } else if extractor.contains("instagram") {
        "Instagram".to_string()
    } else if extractor == "generic" {
        String::new()
    } else {
        key
    };
    let mut url = s(v, "webpage_url");
    if url.is_empty() {
        url = s(v, "url");
    }
    if url.is_empty() {
        url = fallback_url.to_string();
    }
    let thumb_url = if extractor.contains("youtube") && !id.is_empty() {
        // Small, always-JPEG preview.
        Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
    } else {
        let direct = s(v, "thumbnail");
        if !direct.is_empty() {
            Some(direct)
        } else {
            v.get("thumbnails")
                .and_then(Value::as_array)
                .and_then(|t| t.last())
                .map(|t| s(t, "url"))
                .filter(|u| !u.is_empty())
        }
    };
    let mut uploader = s(v, "uploader");
    if uploader.is_empty() {
        uploader = s(v, "channel");
    }
    let mut title = s(v, "title");
    if title.is_empty() {
        title = url.clone();
    }
    VideoInfo {
        id,
        title,
        url,
        uploader,
        duration: v.get("duration").and_then(Value::as_f64),
        thumb_url,
        age_restricted: v.get("age_limit").and_then(Value::as_i64).unwrap_or(0) >= 18,
        site,
        index: 0,
        audio_only: v
            .get("formats")
            .and_then(Value::as_array)
            .is_some_and(|list| !list.is_empty() && list.iter().all(|f| s(f, "vcodec") == "none")),
    }
}

pub fn parse_info(v: &Value, source_url: &str) -> Fetched {
    if v.get("_type").and_then(Value::as_str) == Some("playlist") {
        let entries = v
            .get("entries")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .enumerate()
                    .filter(|(_, e)| !e.is_null())
                    .map(|(i, e)| VideoInfo { index: i + 1, ..video_from(e, "") })
                    .collect()
            })
            .unwrap_or_default();
        let mut title = s(v, "title");
        if title.is_empty() {
            title = "Playlist".into();
        }
        Fetched::Playlist { title, entries }
    } else {
        Fetched::Single(video_from(v, source_url))
    }
}

/// True for a link to one video. A video opened from inside a playlist ("watch?v=…&list=…")
/// counts as the playlist, so the user gets to choose from all of its videos.
pub fn is_single_video_link(url: &str) -> bool {
    let video = url.contains("watch?") && url.contains("v=") || url.contains("youtu.be/") || url.contains("/shorts/");
    video && playlist_id(url).is_none()
}

/// The "list=" part of a link, unless it is one of YouTube's endless auto-generated mixes ("RD…").
fn playlist_id(url: &str) -> Option<&str> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or("");
    let id = query.split('&').find_map(|p| p.strip_prefix("list="))?;
    (!id.is_empty() && !id.starts_with("RD")).then_some(id)
}

pub type PidSlot = Arc<Mutex<Option<u32>>>;

pub fn fetch_info(url: &str, cookies: &CookieSource, pid: &PidSlot) -> Result<Fetched, String> {
    let mut args = common_args();
    if !is_single_video_link(url) {
        args.retain(|a| a != "--no-playlist");
    }
    args.extend(["-J", "--flat-playlist"].iter().map(|s| s.to_string()));
    args.extend(cookies.args());
    args.push("--".into());
    args.push(url.to_string());

    let mut child = deps::command(deps::ytdlp_path())
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| trf("Couldn't start {}: {}", &["yt-dlp", &e.to_string()]))?;
    *pid.lock().unwrap() = Some(child.id());
    let stderr = child.stderr.take().unwrap();
    let err_thread = std::thread::spawn(move || last_error(stderr));
    let mut out = Vec::new();
    let _ = child.stdout.take().unwrap().read_to_end(&mut out);
    let status = child.wait();
    *pid.lock().unwrap() = None;
    let err = err_thread.join().unwrap_or_default();

    match serde_json::from_slice::<Value>(&out) {
        Ok(v) if v.is_object() => Ok(parse_info(&v, url)),
        _ => Err(if !err.is_empty() {
            err
        } else if status.map(|s| s.success()).unwrap_or(false) {
            trf("{} returned no information for this link.", &["yt-dlp"])
        } else {
            trf("{} couldn't read this link.", &["yt-dlp"])
        }),
    }
}

fn last_error(stderr: impl Read) -> String {
    let mut last = String::new();
    let mut reader = BufReader::new(stderr);
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
        let line = String::from_utf8_lossy(&buf).trim().to_string();
        if line.starts_with("ERROR") {
            last = line;
        }
        buf.clear();
    }
    last
}

// ---------------------------------------------------------------- downloading

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Progress { downloaded: f64, total: Option<f64>, speed: Option<f64>, eta: Option<f64>, format_id: String },
    Processing,
    File(String),
}

pub fn parse_line(line: &str) -> Option<Event> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("YTDP|") {
        let p: Vec<&str> = rest.split('|').collect();
        if p.len() < 6 {
            return None;
        }
        let num = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        Some(Event::Progress {
            downloaded: num(p[0])?,
            total: num(p[1]).or_else(|| num(p[2])),
            speed: num(p[3]),
            eta: num(p[4]),
            format_id: p[5].trim().to_string(),
        })
    } else if line.starts_with("YTDPP|") {
        Some(Event::Processing)
    } else {
        line.strip_prefix("YTDFILE|").map(|f| Event::File(f.to_string()))
    }
}

/// Runs yt-dlp to completion. Returns the final file path when yt-dlp reported one.
pub fn run_download(args: &[String], pid: &PidSlot, mut on_event: impl FnMut(Event)) -> Result<Option<String>, String> {
    let mut child = deps::command(deps::ytdlp_path())
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| trf("Couldn't start {}: {}", &["yt-dlp", &e.to_string()]))?;
    *pid.lock().unwrap() = Some(child.id());
    let stderr = child.stderr.take().unwrap();
    let err_thread = std::thread::spawn(move || last_error(stderr));

    let mut file = None;
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
        if let Some(ev) = parse_line(&String::from_utf8_lossy(&buf)) {
            if let Event::File(f) = &ev {
                file = Some(f.clone());
            }
            on_event(ev);
        }
        buf.clear();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    *pid.lock().unwrap() = None;
    let err = err_thread.join().unwrap_or_default();
    if status.success() {
        Ok(file)
    } else if err.is_empty() {
        Err(trf("{} stopped unexpectedly.", &["yt-dlp"]))
    } else {
        Err(err)
    }
}

/// What went wrong, judged from the error text of yt-dlp or gallery-dl.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    /// The browser's cookies couldn't be read.
    Cookies,
    Age,
    /// TikTok's "IP address is blocked": its status 10204, which TikTok's own page reports as a
    /// deleted post ("status_deleted") or one only its author can see ("status_self_see").
    Gone,
    Blocked,
    Login,
    NoVideo,
    Private,
    Unavailable,
    Unsupported,
    Network,
    Other,
}

pub fn classify(raw: &str) -> Problem {
    let low = raw.to_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|p| low.contains(p));
    let cookie_trouble = low.contains("cookie") && !low.contains("use --cookies") && has(&["could not", "failed", "unable", "permission"]);
    if cookie_trouble {
        Problem::Cookies
    } else if has(&["confirm your age", "age-restricted", "inappropriate for some users", "not be comfortable for some audiences"]) {
        Problem::Age
    } else if low.contains("ip address is blocked") && low.contains("tiktok") {
        Problem::Gone
    } else if low.contains("ip address is blocked") {
        Problem::Blocked
    } else if has(&[
        "not a bot", "sign in to confirm", "nsfw", "requires authentication", "login required", "log in for access", "log into",
        "requiring login", "use --cookies", "login page", "rate-limit reached", "authrequired", "authenticationerror",
        "authorizationerror", "cookies needed", "authentication is required",
    ]) {
        Problem::Login
    } else if has(&["no video could be found", "is not a video", "no video in this", "no video found", "no media found", "no photos or gifs found"]) {
        Problem::NoVideo
    } else if has(&["private video", "this account is private"]) {
        Problem::Private
    } else if has(&["video unavailable", "is not available", "notfounderror", "could not be found"]) {
        Problem::Unavailable
    } else if has(&["unsupported url", "is not a valid url", "no suitable extractor"]) {
        Problem::Unsupported
    } else if has(&["getaddrinfo", "timed out", "connection", "unable to resolve", "network is unreachable"]) {
        Problem::Network
    } else {
        Problem::Other
    }
}

/// Turn yt-dlp's error text into something a person can act on.
/// `cookies` is the setting the user chose, which decides the advice.
pub fn friendly_error(raw: &str, cookies: &CookieSource) -> String {
    let signed_out = *cookies == CookieSource::None;
    match classify(raw) {
        Problem::Cookies => {
            return tr("Couldn't read the browser's cookies. Close that browser and retry, or choose another browser or a cookies.txt file in Settings.")
        }
        Problem::Age if signed_out => return tr("Age-restricted video. Turn on “Browser cookies (18+)” and retry."),
        Problem::Age => {
            return tr("Age-restricted video, and the cookies didn't unlock it. Check that you're signed in to the site with an adult account in the selected browser.")
        }
        Problem::Gone => return tr("TikTok won't show this post: it was deleted, or it's private or not available in your country."),
        Problem::Blocked => {
            return tr("The site is blocking this connection. Try again later, or turn on “Browser cookies (18+)” and retry.")
        }
        Problem::Login if signed_out => {
            return tr("This one needs a signed-in account. Sign in to the site in your browser, turn on “Browser cookies (18+)” and retry.")
        }
        Problem::Login => {
            return tr("This one needs a signed-in account, and the cookies didn't help. Check that you're signed in to the site in the selected browser.")
        }
        Problem::NoVideo => return tr("This post has no video."),
        Problem::Private => return tr("This video is private."),
        Problem::Unavailable => return tr("This video is unavailable."),
        Problem::Unsupported => return tr("This link isn't supported."),
        Problem::Network => return tr("Network problem. Check your internet connection and retry."),
        Problem::Other => {}
    }
    let msg = raw.trim().trim_start_matches("ERROR:").trim();
    // Drop the "[youtube] id:" prefix yt-dlp adds.
    let msg = match msg.split_once("] ") {
        Some((head, tail)) if head.starts_with('[') => tail.split_once(": ").map(|(_, t)| t).unwrap_or(tail),
        _ => msg,
    };
    let mut out: String = msg.chars().take(200).collect();
    if msg.chars().count() > 200 {
        out.push('…');
    }
    if out.is_empty() {
        tr("Download failed.")
    } else {
        out
    }
}

// ---------------------------------------------------------------- formatting

pub fn fmt_bytes(b: f64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut v = b / 1024.0;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 || i == 0 {
        format!("{v:.0} {}", UNITS[i])
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn fmt_duration(secs: f64) -> String {
    let t = secs.max(0.0).round() as u64;
    let (h, m, s) = (t / 3600, (t % 3600) / 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Make a playlist title safe to use as a folder name.
pub fn safe_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned: String = cleaned.trim().trim_end_matches('.').chars().take(80).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        "Playlist".into()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Options {
        Options { images: false, audio: false, quality: 3, container: 0, audio_format: 0, subtitles: false, sub_langs: "en, uk".into(), embed_thumb: true, cookies: CookieSource::None }
    }
    fn has_pair(a: &[String], k: &str, v: &str) -> bool {
        a.windows(2).any(|w| w[0] == k && w[1] == v)
    }

    #[test]
    fn video_args() {
        let a = download_args(&opts(), Path::new("/out"), "https://x/watch?v=1", None);
        assert!(has_pair(&a, "-S", "res:1080,vcodec:h264,acodec:aac"));
        assert!(has_pair(&a, "--merge-output-format", "mp4"));
        assert!(a.contains(&"--embed-thumbnail".to_string()));
        assert!(!a.contains(&"--write-subs".to_string()));
        assert!(!a.iter().any(|x| x.contains("cookies")));
        assert_eq!(&a[a.len() - 2..], ["--", "https://x/watch?v=1"]);
    }

    #[test]
    fn best_mkv_with_subs_and_cookies() {
        let mut o = opts();
        o.quality = 0;
        o.container = 1;
        o.subtitles = true;
        o.cookies = CookieSource::Browser("firefox".into());
        let a = download_args(&o, Path::new("/out"), "u", None);
        assert!(has_pair(&a, "-S", "res"));
        assert!(has_pair(&a, "--sub-langs", "en,uk"));
        assert!(has_pair(&a, "--cookies-from-browser", "firefox"));
        o.container = 0;
        o.quality = 1;
        assert!(has_pair(&download_args(&o, Path::new("/out"), "u", None), "-S", "res:2160,ext:mp4:m4a"));
    }

    #[test]
    fn audio_args() {
        let mut o = opts();
        o.audio = true;
        o.audio_format = 1;
        o.subtitles = true;
        o.cookies = CookieSource::File("c.txt".into());
        let a = download_args(&o, Path::new("/out"), "u", None);
        assert!(has_pair(&a, "--audio-format", "m4a"));
        assert!(a.contains(&"-x".to_string()));
        assert!(!a.contains(&"--embed-subs".to_string()));
        assert!(has_pair(&a, "--cookies", "c.txt"));
        assert_eq!(o.label(), "Audio · M4A");
    }

    #[test]
    fn progress_lines() {
        assert_eq!(
            parse_line("YTDP|1048576|10485760|NA|524288.5|18|137\n"),
            Some(Event::Progress { downloaded: 1048576.0, total: Some(10485760.0), speed: Some(524288.5), eta: Some(18.0), format_id: "137".into() })
        );
        assert_eq!(
            parse_line("YTDP|100|NA|2000.0|NA|NA|251"),
            Some(Event::Progress { downloaded: 100.0, total: Some(2000.0), speed: None, eta: None, format_id: "251".into() })
        );
        assert_eq!(parse_line("YTDPP|Merger"), Some(Event::Processing));
        assert_eq!(parse_line("YTDFILE|C:\\v\\a | b.mp4\r\n"), Some(Event::File("C:\\v\\a | b.mp4".into())));
        assert_eq!(parse_line("[download] something"), None);
        assert_eq!(parse_line("YTDP|NA|NA"), None);
    }

    #[test]
    fn info_single_and_playlist() {
        let v: Value = serde_json::from_str(r#"{"id":"abc","title":"T","webpage_url":"https://www.youtube.com/watch?v=abc","extractor_key":"Youtube","uploader":"U","duration":75,"age_limit":18}"#).unwrap();
        match parse_info(&v, "src") {
            Fetched::Single(i) => {
                assert_eq!(i.title, "T");
                assert!(i.age_restricted);
                assert_eq!(i.thumb_url.as_deref(), Some("https://i.ytimg.com/vi/abc/mqdefault.jpg"));
            }
            _ => panic!(),
        }
        let p: Value = serde_json::from_str(r#"{"_type":"playlist","title":"PL","entries":[{"id":"a","title":"A","url":"https://www.youtube.com/watch?v=a","ie_key":"Youtube","channel":"C","duration":null},null,{"id":"b","title":"B","url":"https://www.youtube.com/watch?v=b","ie_key":"Youtube"}]}"#).unwrap();
        match parse_info(&p, "src") {
            Fetched::Playlist { title, entries } => {
                assert_eq!(title, "PL");
                assert_eq!(entries.len(), 2);
                assert_eq!((entries[0].index, entries[1].index), (1, 3));
                assert_eq!(entries[0].site, "YouTube");
                assert_eq!(entries[0].uploader, "C");
                assert_eq!(entries[0].duration, None);
            }
            _ => panic!(),
        }
    }

    #[test]
    fn sites_and_their_formats() {
        assert_eq!(site_of("https://www.tiktok.com/@user/video/123"), Site::TikTok);
        assert_eq!(site_of("https://vm.tiktok.com/ZMabc/"), Site::TikTok);
        assert_eq!(site_of("https://x.com/user/status/1"), Site::X);
        assert_eq!(site_of("https://mobile.twitter.com/user/status/1?s=20"), Site::X);
        assert_eq!(site_of("https://youtu.be/abc"), Site::YouTube);
        assert_eq!(site_of("https://www.instagram.com/reel/Cabc123/"), Site::Instagram);
        assert_eq!(site_of("https://instagram.com/p/Cabc123/?img_index=2"), Site::Instagram);
        let ig = "ERROR: [Instagram] Cabc: Requested content is not available, rate-limit reached or login required. Use --cookies, --cookies-from-browser";
        assert!(friendly_error(ig, &CookieSource::None).contains("signed-in account"));
        assert_eq!(site_of("https://netflix.com/x.com/tiktok.com"), Site::Other);
        assert_eq!(site_of("https://notx.com/a"), Site::Other);

        // TikTok: no codec preference, so the best stream wins.
        let a = download_args(&opts(), Path::new("/out"), "https://www.tiktok.com/@u/video/1", None);
        assert!(has_pair(&a, "-S", "res:1080"));
        assert!(a.contains(&"--no-playlist".to_string()));

        // Second video of a multi-video post.
        let a = download_args(&opts(), Path::new("/out"), "https://x.com/u/status/1", Some(2));
        assert!(has_pair(&a, "--playlist-items", "2"));
        assert!(a.contains(&"--yes-playlist".to_string()) && !a.contains(&"--no-playlist".to_string()));
        assert!(has_pair(&a, "-S", "res:1080,vcodec:h264,acodec:aac"));

        let e = "ERROR: [twitter] 1: NSFW tweet requires authentication. Use --cookies, --cookies-from-browser";
        assert!(friendly_error(e, &CookieSource::None).contains("signed-in account"));
        let v: Value = serde_json::from_str(r#"{"id":"7","title":"clip","webpage_url":"https://www.tiktok.com/@u/video/7","extractor_key":"TikTok","thumbnail":"https://cdn/t.jpg"}"#).unwrap();
        match parse_info(&v, "src") {
            Fetched::Single(i) => assert_eq!((i.site.as_str(), i.thumb_url.as_deref()), ("TikTok", Some("https://cdn/t.jpg"))),
            _ => panic!(),
        }
    }

    #[test]
    fn flac_and_cover_remux() {
        let mut o = opts();
        o.audio = true;
        o.audio_format = 3;
        let a = download_args(&o, Path::new("/out"), "u", None);
        assert!(has_pair(&a, "--audio-format", "flac") && a.contains(&"--embed-thumbnail".to_string()));
        assert!(!a.contains(&"--remux-video".to_string()), "audio is converted, not remuxed");
        assert_eq!(o.label(), "Audio · FLAC");

        // A video gets rewrapped where yt-dlp can't embed a cover, and only when a cover is wanted.
        let v = download_args(&opts(), Path::new("/out"), "u", None);
        assert!(has_pair(&v, "--remux-video", REMUX_FOR_COVER));
        let mut bare = opts();
        bare.embed_thumb = false;
        assert!(!download_args(&bare, Path::new("/out"), "u", None).contains(&"--remux-video".to_string()));
    }

    #[test]
    fn cookies_first_or_last() {
        let firefox = CookieSource::Browser("firefox".into());
        let tt = "https://www.tiktok.com/@u/video/1";
        assert_eq!(cookie_plan(&firefox, tt), (CookieSource::None, Some(firefox.clone())));
        assert_eq!(cookie_plan(&firefox, "https://youtu.be/a"), (firefox.clone(), Some(CookieSource::None)));
        assert_eq!(cookie_plan(&CookieSource::None, tt), (CookieSource::None, None));

        let forbidden = "ERROR: [TikTok] 7705071818968730898: Unable to download webpage: HTTP Error 403: Forbidden";
        assert!(worth_other_cookies(forbidden, true) && !worth_other_cookies(forbidden, false));
        let login = "ERROR: [TikTok] 1: TikTok is requiring login for access to this content";
        assert!(worth_other_cookies(login, false) && !worth_other_cookies(login, true));
        let unreadable = "ERROR: Could not copy Chrome cookie database. See https://github.com/yt-dlp/yt-dlp/issues/7271";
        assert!(worth_other_cookies(unreadable, true));
        for hopeless in ["ERROR: Unsupported URL: https://example.com/a", "ERROR: [TikTok] 1: Your IP address is blocked from accessing this post"] {
            assert!(!worth_other_cookies(hopeless, true) && !worth_other_cookies(hopeless, false));
        }

        assert_eq!(telling_error(login.into(), forbidden.into()), login);
        assert_eq!(telling_error(forbidden.into(), login.into()), login);
        assert_eq!(telling_error(unreadable.into(), login.into()), unreadable);
    }

    #[test]
    fn tiktok_posts() {
        let e = "ERROR: Unsupported URL: https://www.tiktok.com/@nasa/photo/7701866987609197837";
        assert_eq!(tiktok_photo_url(e).as_deref(), Some("https://www.tiktok.com/@nasa/photo/7701866987609197837"));
        assert_eq!(tiktok_photo_url("ERROR: Unsupported URL: https://example.com/photo/1"), None);
        assert_eq!(tiktok_as_video("https://www.tiktok.com/@nasa/photo/77"), "https://www.tiktok.com/@nasa/video/77");

        // Posts without a video, as each site words it: these fall back to their photos.
        for e in [
            "ERROR: [twitter] 1: No video could be found in this tweet",
            "ERROR: [twitter] 1: Media #2 is not a video",
            "ERROR: [Instagram] C1: There is no video in this post",
            "ERROR: [facebook] 1: No video found",
            "ERROR: [Reddit] x: No media found",
            "ERROR: [Bluesky] 3: No video could be found in this post",
        ] {
            assert_eq!(classify(e), Problem::NoVideo, "{e}");
        }
        // ...but not YouTube's "no formats", which is about access, not about the post.
        assert_ne!(classify("ERROR: [youtube] a: No video formats found!"), Problem::NoVideo);

        // TikTok's 10204 is a deleted or private post, not a blocked connection.
        let gone = "ERROR: [TikTok] 7656316584696319239: Your IP address is blocked from accessing this post";
        assert_eq!(classify(gone), Problem::Gone);
        assert!(friendly_error(gone, &CookieSource::None).contains("TikTok"));

        // A photo post seen through yt-dlp: nothing but its soundtrack.
        let photo: Value = serde_json::from_str(r#"{"id":"7","title":"t","webpage_url":"https://www.tiktok.com/@nasa/video/7","extractor_key":"TikTok","formats":[{"format_id":"audio","vcodec":"none","acodec":"aac"}]}"#).unwrap();
        let clip: Value = serde_json::from_str(r#"{"id":"8","title":"t","webpage_url":"https://www.tiktok.com/@nasa/video/8","extractor_key":"TikTok","formats":[{"format_id":"audio","vcodec":"none"},{"format_id":"h264_540p","vcodec":"h264"}]}"#).unwrap();
        let only = |v: &Value| match parse_info(v, "src") {
            Fetched::Single(i) => i.audio_only,
            _ => panic!(),
        };
        assert!(only(&photo) && !only(&clip));
    }

    #[test]
    fn link_kinds() {
        assert!(is_single_video_link("https://www.youtube.com/watch?v=abc"));
        assert!(is_single_video_link("https://youtu.be/abc"));
        // A video opened inside a playlist means the playlist...
        assert!(!is_single_video_link("https://www.youtube.com/watch?v=abc&list=PL1&index=3"));
        assert!(!is_single_video_link("https://youtu.be/abc?list=PL1"));
        // ...but not inside an auto-generated mix, which has no end.
        assert!(is_single_video_link("https://www.youtube.com/watch?v=abc&list=RDabc&start_radio=1"));
        assert!(is_single_video_link("https://www.youtube.com/watch?v=abc&playlist=1"));
        assert!(!is_single_video_link("https://www.youtube.com/playlist?list=PL1"));
    }

    #[test]
    fn errors_and_formatting() {
        let e = "ERROR: [youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users.";
        assert!(friendly_error(e, &CookieSource::None).contains("Turn on"));
        assert!(friendly_error(e, &CookieSource::Browser("firefox".into())).contains("signed in"));
        assert!(friendly_error("ERROR: Could not copy Chrome cookie database", &CookieSource::None).contains("cookies"));
        assert_eq!(friendly_error("ERROR: [youtube] abc: Something odd happened", &CookieSource::None), "Something odd happened");
        assert_eq!(fmt_bytes(1536.0 * 1024.0), "1.5 MB");
        assert_eq!(fmt_bytes(250.0 * 1024.0 * 1024.0), "250 MB");
        assert_eq!(fmt_duration(75.0), "1:15");
        assert_eq!(fmt_duration(3725.0), "1:02:05");
        assert_eq!(safe_folder_name("  My: List? / 2026. "), "My_ List_ _ 2026");
    }
}
