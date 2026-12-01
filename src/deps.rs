//! Locates yt-dlp / ffmpeg / deno and, on Windows, downloads the official builds on first run.

use crate::i18n::{tr, trf};
use crate::settings::app_dir;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
// The "shared" build is less than half the download of the static one (about 90 MB instead of 200 MB).
const FFMPEG_URL: &str =
    "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl-shared.zip";
// gallery-dl publishes its Windows build on Codeberg; ask for the newest one, fall back to a known release.
const GALLERY_DL_LATEST_API: &str = "https://codeberg.org/api/v1/repos/mikf/gallery-dl/releases/latest";
const GALLERY_DL_FALLBACK_URL: &str = "https://codeberg.org/mikf/gallery-dl/releases/download/v1.32.19/gallery-dl.exe";
const DENO_URL: &str =
    "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

pub fn bin_dir() -> PathBuf {
    app_dir().join("bin")
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// A `Command` that never flashes a console window and makes yt-dlp speak UTF-8.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    cmd.env("PYTHONIOENCODING", "utf-8").env("PYTHONUTF8", "1");
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Our own copy if present, otherwise whatever is on PATH.
pub fn ytdlp_path() -> PathBuf {
    let local = bin_dir().join(exe("yt-dlp"));
    if local.exists() {
        local
    } else {
        PathBuf::from("yt-dlp")
    }
}

pub fn gallery_dl_path() -> PathBuf {
    let local = bin_dir().join(exe("gallery-dl"));
    if local.exists() {
        local
    } else {
        PathBuf::from("gallery-dl")
    }
}

pub fn ffmpeg_path() -> PathBuf {
    let local = bin_dir().join(exe("ffmpeg"));
    if local.exists() {
        local
    } else {
        PathBuf::from("ffmpeg")
    }
}

fn gallery_dl_url() -> String {
    let latest = || -> Option<String> {
        let text = ureq::get(GALLERY_DL_LATEST_API).call().ok()?.body_mut().read_to_string().ok()?;
        let json: serde_json::Value = serde_json::from_str(&text).ok()?;
        json.get("assets")?.as_array()?.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            (name == "gallery-dl.exe" && url.starts_with("https://codeberg.org/")).then(|| url.to_string())
        })
    };
    latest().unwrap_or_else(|| GALLERY_DL_FALLBACK_URL.to_string())
}

/// Folder to pass to `--ffmpeg-location`, if we have our own ffmpeg.
pub fn ffmpeg_dir() -> Option<PathBuf> {
    bin_dir().join(exe("ffmpeg")).exists().then(bin_dir)
}

fn runs(program: &str, arg: &str) -> bool {
    command(program)
        .arg(arg)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Component {
    YtDlp,
    Ffmpeg,
    Deno,
    GalleryDl,
}

pub fn missing() -> Vec<Component> {
    let bin = bin_dir();
    let mut out = Vec::new();
    if cfg!(windows) {
        if !bin.join("yt-dlp.exe").exists() {
            out.push(Component::YtDlp);
        }
        if !bin.join("ffmpeg.exe").exists() || !bin.join("ffprobe.exe").exists() {
            out.push(Component::Ffmpeg);
        }
        if !bin.join("deno.exe").exists() {
            out.push(Component::Deno);
        }
        if !bin.join("gallery-dl.exe").exists() {
            out.push(Component::GalleryDl);
        }
    } else {
        if !runs(&ytdlp_path().to_string_lossy(), "--version") {
            out.push(Component::YtDlp);
        }
        if ffmpeg_dir().is_none() && !runs("ffmpeg", "-version") {
            out.push(Component::Ffmpeg);
        }
    }
    out
}

impl Component {
    /// Rough download size, used for the progress bar until the server reports the real one.
    fn expected_bytes(self) -> u64 {
        match self {
            Component::YtDlp => 24_000_000,
            Component::Ffmpeg => 91_000_000,
            Component::Deno => 43_000_000,
            Component::GalleryDl => 30_000_000,
        }
    }
}

/// Download everything in `list`, all at once. `progress(label, fraction)`; fraction < 0 means "unknown".
pub fn install(list: &[Component], progress: &(dyn Fn(&str, f32) + Sync)) -> Result<(), String> {
    if !cfg!(windows) {
        return Err(
            "Automatic setup is only available on Windows. Install yt-dlp and ffmpeg with your package manager, then restart UVD."
                .into(),
        );
    }
    let bin = bin_dir();
    std::fs::create_dir_all(&bin).map_err(|e| format!("Can't create {}: {e}", bin.display()))?;

    // (bytes so far, total bytes) per tool; one shared bar for all of them.
    let state = std::sync::Mutex::new(list.iter().map(|c| (0u64, c.expected_bytes())).collect::<Vec<_>>());
    let report = |index: usize, done: u64, total: Option<u64>| {
        let (sum_done, sum_total) = {
            let mut st = state.lock().unwrap();
            st[index].0 = done;
            if let Some(t) = total {
                st[index].1 = t;
            }
            st.iter().fold((0u64, 0u64), |acc, x| (acc.0 + x.0.min(x.1), acc.1 + x.1))
        };
        if sum_done >= sum_total {
            progress(&tr("Unpacking…"), -1.0);
        } else {
            let label = trf("Downloading tools  ·  {} of {}", &[&crate::ytdlp::fmt_bytes(sum_done as f64), &crate::ytdlp::fmt_bytes(sum_total as f64)]);
            progress(&label, sum_done as f32 / sum_total.max(1) as f32);
        }
    };

    let results: Vec<Result<(), String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = list
            .iter()
            .enumerate()
            .map(|(index, comp)| {
                let (bin, report) = (&bin, &report);
                scope.spawn(move || install_one(*comp, bin, &|done, total| report(index, done, total)))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("Setup stopped unexpectedly.".into()))).collect()
    });
    results.into_iter().collect()
}

fn install_one(comp: Component, bin: &Path, report: &dyn Fn(u64, Option<u64>)) -> Result<(), String> {
    match comp {
        Component::YtDlp => download(YTDLP_URL, &bin.join("yt-dlp.exe"), report),
        Component::GalleryDl => download(&gallery_dl_url(), &bin.join("gallery-dl.exe"), report),
        Component::Ffmpeg => {
            let zip = bin.join("ffmpeg.zip");
            download(FFMPEG_URL, &zip, report)?;
            let res = extract_ffmpeg(&zip, bin);
            let _ = std::fs::remove_file(&zip);
            res
        }
        Component::Deno => {
            let zip = bin.join("deno.zip");
            download(DENO_URL, &zip, report)?;
            let res = extract(&zip, bin, &|name| name == "deno.exe", &["deno.exe"]);
            let _ = std::fs::remove_file(&zip);
            res
        }
    }
}

fn download(url: &str, dest: &Path, report: &dyn Fn(u64, Option<u64>)) -> Result<(), String> {
    let net = |e: &dyn std::fmt::Display| trf("Download failed ({}). Check your internet connection.", &[&e.to_string()]);
    let mut resp = ureq::get(url).call().map_err(|e| net(&e))?;
    let total: Option<u64> = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok());
    let part = dest.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| format!("Can't write {}: {e}", part.display()))?;
    let mut reader = resp.body_mut().as_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done: u64 = 0;
    let mut last = std::time::Instant::now();
    report(0, total);
    loop {
        let n = reader.read(&mut buf).map_err(|e| net(&e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("Disk write failed: {e}"))?;
        done += n as u64;
        if last.elapsed().as_millis() >= 80 {
            last = std::time::Instant::now();
            report(done, total);
        }
    }
    if let Some(t) = total {
        if done != t {
            let _ = std::fs::remove_file(&part);
            return Err(tr("Download was interrupted. Check your internet connection."));
        }
    }
    drop(file);
    std::fs::rename(&part, dest).map_err(|e| format!("Can't save {}: {e}", dest.display()))?;
    // Count this tool as complete even if the size estimate was off.
    report(done, Some(done));
    Ok(())
}

/// FFmpeg "shared" build: small ffmpeg.exe / ffprobe.exe plus the DLLs they both use.
/// The DLLs are written first, so the .exe files only appear once everything they need is there.
pub(crate) fn extract_ffmpeg(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    extract(zip_path, dest_dir, &|name| name.ends_with(".dll"), &[])?;
    extract(zip_path, dest_dir, &|name| name == "ffmpeg.exe" || name == "ffprobe.exe", &["ffmpeg.exe", "ffprobe.exe"])
}

/// Pull the files whose name passes `want` out of a zip (flattened into `dest_dir`);
/// every name in `required` must be among them.
fn extract(zip_path: &Path, dest_dir: &Path, want: &dyn Fn(&str) -> bool, required: &[&str]) -> Result<(), String> {
    let bad = |e: &dyn std::fmt::Display| format!("Couldn't unpack {}: {e}", zip_path.display());
    let file = std::fs::File::open(zip_path).map_err(|e| bad(&e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| bad(&e))?;
    let mut found: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| bad(&e))?;
        let name = entry.name().map_err(|e| bad(&e))?.replace('\\', "/");
        let base = name.rsplit('/').next().unwrap_or("").to_string();
        if entry.is_file() && !base.is_empty() && want(&base) {
            let mut out = std::fs::File::create(dest_dir.join(&base)).map_err(|e| bad(&e))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| bad(&e))?;
            found.push(base);
        }
    }
    if required.iter().any(|r| !found.iter().any(|f| f == r)) {
        return Err(format!("{} didn't contain the expected files.", zip_path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run with the real archive: UVD_TEST_FFMPEG_ZIP=/path/to/ffmpeg-...-gpl-shared.zip cargo test -- --ignored
    #[test]
    #[ignore]
    fn unpacks_the_real_ffmpeg_archive() {
        let zip = std::env::var("UVD_TEST_FFMPEG_ZIP").expect("set UVD_TEST_FFMPEG_ZIP");
        let dest = std::env::temp_dir().join(format!("uvd-ffmpeg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dest).unwrap();
        extract_ffmpeg(Path::new(&zip), &dest).unwrap();
        let names: Vec<String> = std::fs::read_dir(&dest).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(names.contains(&"ffmpeg.exe".to_string()) && names.contains(&"ffprobe.exe".to_string()));
        assert!(!names.contains(&"ffplay.exe".to_string()));
        let dlls = names.iter().filter(|n| n.ends_with(".dll")).count();
        assert!(dlls >= 5, "expected the shared libraries, found {dlls}: {names:?}");
        let total: u64 = std::fs::read_dir(&dest).unwrap().map(|e| e.unwrap().metadata().unwrap().len()).sum();
        println!("files: {}, total size: {} MB, names: {names:?}", names.len(), total / 1_000_000);
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn rejects_an_archive_without_the_tools() {
        let dir = std::env::temp_dir().join(format!("uvd-zip-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("empty.zip");
        // The smallest valid zip: just an end-of-central-directory record.
        let mut eocd = vec![0x50, 0x4b, 0x05, 0x06];
        eocd.extend([0u8; 18]);
        std::fs::write(&zip_path, eocd).unwrap();
        assert!(extract_ffmpeg(&zip_path, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub fn ytdlp_version() -> Option<String> {
    let out = command(ytdlp_path()).arg("--version").stderr(Stdio::null()).output().ok()?;
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !v.is_empty()).then_some(v)
}

/// Touched whenever yt-dlp has looked for a newer version of itself.
fn update_stamp() -> PathBuf {
    app_dir().join("yt-dlp-update-check")
}

/// True when our own yt-dlp hasn't looked for a newer version in the last day.
pub fn update_due() -> bool {
    if !cfg!(windows) || !bin_dir().join(exe("yt-dlp")).exists() {
        return false;
    }
    let age = std::fs::metadata(update_stamp()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    age.is_none_or(|a| a > std::time::Duration::from_secs(24 * 3600))
}

pub fn mark_update_checked() {
    let _ = std::fs::write(update_stamp(), b"");
}

/// Ask yt-dlp to update itself in place.
pub fn update_ytdlp() -> Result<(), String> {
    let out = command(ytdlp_path())
        .arg("-U")
        .output()
        .map_err(|e| format!("Couldn't run yt-dlp: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err.lines().last().unwrap_or("Update failed").trim().to_string())
    }
}

/// Kill a process and everything it started (yt-dlp.exe is a launcher with a child, plus ffmpeg).
pub fn kill_tree(pid: u32) {
    if cfg!(windows) {
        let _ = command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    } else {
        let _ = Command::new("kill").arg(pid.to_string()).status();
    }
}

/// Show a finished file in the file manager (or just open the folder).
pub fn reveal(file: Option<&Path>, dir: &Path) {
    if cfg!(windows) {
        match file.filter(|f| f.exists()) {
            Some(f) => {
                let _ = Command::new("explorer").arg("/select,").arg(f).spawn();
            }
            None => {
                let _ = Command::new("explorer").arg(dir).spawn();
            }
        }
    } else {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = Command::new(opener).arg(dir).spawn();
    }
}
