//! Photos and GIFs. yt-dlp only handles video, so image posts go through gallery-dl,
//! and GIFs from X (which X stores as silent MP4 clips) are turned back into .gif with FFmpeg.

use crate::deps;
use crate::i18n::{tr, trf};
use crate::ytdlp::{self, CookieSource, PidSlot, Site};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The error `run` gives when the link holds no photos or GIFs (translated by `friendly_error`).
pub const NOTHING_FOUND: &str = "UVD: no photos or GIFs found";

/// Marks added to file names on X so we can tell a GIF clip from a photo afterwards.
const GIF_MARK: &str = "_animated_gif";
const PHOTO_MARK: &str = "_photo";

pub fn args(url: &str, work_dir: &Path, cookies: &CookieSource) -> Vec<String> {
    let mut a: Vec<String> = vec!["--no-colors".into(), "--no-input".into(), "-D".into(), work_dir.to_string_lossy().into_owned()];
    let mut push = |items: &[&str]| a.extend(items.iter().map(|s| s.to_string()));
    match ytdlp::site_of(url) {
        Site::X => {
            // Photos and GIF clips, but not ordinary videos (those belong to Video mode).
            push(&["-f", "{tweet_id}_{num}{type:?_//}.{extension}", "--filter", "type != 'video'"]);
        }
        Site::Instagram => {
            // Only the pictures of a post; reels and other videos belong to Video mode.
            push(&["-o", "videos=false"]);
        }
        Site::TikTok => {
            // Only the pictures of a photo post: no soundtrack file, no videos.
            push(&["-o", "videos=false", "-o", "audio=false"]);
        }
        _ => {}
    }
    a.extend(cookies.args());
    a.push(url.to_string());
    a
}

/// Counts a line of gallery-dl output: a saved file is a plain path, a skipped one starts with "# ".
pub fn is_saved_line(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && !line.starts_with('#')
}

/// Where a downloaded file ends up: (final file name, whether it must be converted to GIF).
pub fn final_name(name: &str) -> (String, bool) {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, e),
        None => (name, ""),
    };
    let dot = |stem: &str, ext: &str| if ext.is_empty() { stem.to_string() } else { format!("{stem}.{ext}") };
    if let Some(base) = stem.strip_suffix(GIF_MARK) {
        if ext.eq_ignore_ascii_case("mp4") {
            return (format!("{base}.gif"), true);
        }
        return (dot(base, ext), false);
    }
    if let Some(base) = stem.strip_suffix(PHOTO_MARK) {
        return (dot(base, ext), false);
    }
    (name.to_string(), false)
}

/// A path in `dir` that doesn't exist yet: "name.ext", then "name (2).ext", …
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap()
}

fn to_gif(src: &Path, dest: &Path) -> bool {
    // Two-pass palette gives a clean GIF; cap the width so files stay a sensible size.
    let filter = "[0:v]fps=20,scale='min(640,iw)':-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5";
    let ok = deps::command(deps::ffmpeg_path())
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(src)
        .args(["-filter_complex", filter, "-loop", "0"])
        .arg(dest)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    ok && dest.metadata().map(|m| m.len() > 0).unwrap_or(false)
}

/// Downloads every photo/GIF of the post into `out_dir`. `on_count(n)` is called as files arrive.
pub fn run(url: &str, out_dir: &Path, job_id: i32, cookies: &CookieSource, pid: &PidSlot, mut on_count: impl FnMut(usize)) -> Result<Vec<PathBuf>, String> {
    // Download into a private folder first, so two jobs never mix up each other's files.
    let work = out_dir.join(format!(".uvd-tmp-{}-{job_id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| trf("Can't create a folder in {}: {}", &[&out_dir.display().to_string(), &e.to_string()]))?;

    let result = download(url, &work, cookies, pid, &mut on_count).and_then(|()| collect(&work, out_dir));
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn download(url: &str, work: &Path, cookies: &CookieSource, pid: &PidSlot, on_count: &mut dyn FnMut(usize)) -> Result<(), String> {
    let mut child = deps::command(deps::gallery_dl_path())
        .args(args(url, work, cookies))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| trf("Couldn't start {}: {}", &["gallery-dl", &e.to_string()]))?;
    *pid.lock().unwrap() = Some(child.id());
    let stderr = child.stderr.take().unwrap();
    let err_thread = std::thread::spawn(move || last_error(stderr));

    let mut count = 0;
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
        if is_saved_line(&String::from_utf8_lossy(&buf)) {
            count += 1;
            on_count(count);
        }
        buf.clear();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    *pid.lock().unwrap() = None;
    let err = err_thread.join().unwrap_or_default();

    let got_files = std::fs::read_dir(work).map(|mut d| d.next().is_some()).unwrap_or(false);
    if got_files {
        Ok(()) // keep what arrived even if one item of the post failed
    } else if !err.is_empty() {
        Err(err)
    } else if status.success() {
        Err(NOTHING_FOUND.into())
    } else {
        Err(trf("{} couldn't read this link.", &["gallery-dl"]))
    }
}

/// Move the downloaded files into place, fixing names and converting GIF clips.
fn collect(work: &Path, out_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(work)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().map(|e| e != "part").unwrap_or(true))
        .collect();
    files.sort();
    let mut saved = Vec::new();
    for src in files {
        let name = src.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (wanted, convert) = final_name(&name);
        if convert {
            let dest = free_path(out_dir, &wanted);
            if to_gif(&src, &dest) {
                saved.push(dest);
                continue;
            }
            let _ = std::fs::remove_file(&dest);
            // Conversion failed: keep the clip as the MP4 it came as.
            let dest = free_path(out_dir, &wanted.replace(".gif", ".mp4"));
            if std::fs::rename(&src, &dest).is_ok() {
                saved.push(dest);
            }
        } else {
            let dest = free_path(out_dir, &wanted);
            if std::fs::rename(&src, &dest).is_ok() {
                saved.push(dest);
            }
        }
    }
    if saved.is_empty() {
        Err(tr("The files were downloaded but couldn't be moved into the folder."))
    } else {
        Ok(saved)
    }
}

fn last_error(stderr: impl Read) -> String {
    let mut last = String::new();
    let mut reader = BufReader::new(stderr);
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
        let line = String::from_utf8_lossy(&buf).trim().to_string();
        if line.contains("[error]") {
            last = line;
        }
        buf.clear();
    }
    last
}

pub fn friendly_error(raw: &str, cookies: &CookieSource) -> String {
    if raw == NOTHING_FOUND {
        return tr("No photos or GIFs found at this link. For a video, switch to Video.");
    }
    let low = raw.to_lowercase();
    let login = ["authrequired", "authorization", "authenticat", "login", "log in", "nsfw", "cookies"];
    if login.iter().any(|p| low.contains(p)) {
        return ytdlp::friendly_error("login required", cookies);
    }
    if low.contains("notfound") || low.contains("not found") || low.contains("could not be found") {
        return tr("Post not found, or it isn't public.");
    }
    if low.contains("unsupported url") || low.contains("no suitable extractor") {
        return tr("This link isn't supported for photos.");
    }
    // "[twitter][error] message" -> "message"
    let msg = raw.rsplit_once("[error]").map(|(_, m)| m).unwrap_or(raw).trim();
    if msg.is_empty() {
        tr("Download failed.")
    } else {
        msg.chars().take(200).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_pair(a: &[String], k: &str, v: &str) -> bool {
        a.windows(2).any(|w| w[0] == k && w[1] == v)
    }

    #[test]
    fn arguments_per_site() {
        let x = args("https://x.com/u/status/1", Path::new("/w"), &CookieSource::Browser("firefox".into()));
        assert!(has_pair(&x, "-D", "/w"));
        assert!(has_pair(&x, "--filter", "type != 'video'"));
        assert!(has_pair(&x, "--cookies-from-browser", "firefox"));
        assert_eq!(x.last().unwrap(), "https://x.com/u/status/1");

        let t = args("https://www.tiktok.com/@u/photo/1", Path::new("/w"), &CookieSource::None);
        assert!(has_pair(&t, "-o", "videos=false") && has_pair(&t, "-o", "audio=false"));
        assert!(!t.contains(&"--filter".to_string()) && !t.contains(&"-f".to_string()));

        let i = args("https://www.instagram.com/p/Cabc/", Path::new("/w"), &CookieSource::None);
        assert!(has_pair(&i, "-o", "videos=false") && !has_pair(&i, "-o", "audio=false"));
        let e = "[instagram][error] HTTP redirect to login page (https://www.instagram.com/accounts/login/)";
        assert!(friendly_error(e, &CookieSource::None).contains("signed-in account"));
    }

    #[test]
    fn names_and_lines() {
        assert_eq!(final_name("123_1_photo.jpg"), ("123_1.jpg".into(), false));
        assert_eq!(final_name("123_2_animated_gif.mp4"), ("123_2.gif".into(), true));
        assert_eq!(final_name("7 holiday pics [abc].webp"), ("7 holiday pics [abc].webp".into(), false));
        assert!(is_saved_line("C:\\out\\123_1_photo.jpg\r\n"));
        assert!(!is_saved_line("# C:\\out\\123_1_photo.jpg"));
        assert!(!is_saved_line("  \n"));
    }

    #[test]
    fn errors() {
        let e = "[twitter][error] AuthRequired: authenticated cookies needed to access this post";
        assert!(friendly_error(e, &CookieSource::None).contains("signed-in account"));
        assert_eq!(friendly_error("[tiktok][error] Something odd", &CookieSource::None), "Something odd");
    }

    #[test]
    fn free_names_and_collect() {
        let base = std::env::temp_dir().join(format!("uvd-test-{}", std::process::id()));
        let (work, out) = (base.join("w"), base.join("o"));
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(work.join("5_1_photo.jpg"), b"a").unwrap();
        std::fs::write(work.join("5_2_photo.jpg"), b"b").unwrap();
        std::fs::write(out.join("5_1.jpg"), b"old").unwrap();
        let saved = collect(&work, &out).unwrap();
        let names: Vec<String> = saved.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["5_1 (2).jpg", "5_2.jpg"]);
        assert_eq!(std::fs::read(out.join("5_1.jpg")).unwrap(), b"old");
        let _ = std::fs::remove_dir_all(&base);
    }
}
