//! Signing in through the user's default browser.
//!
//! UVD opens the default browser with a separate profile kept in UVD's data folder, lets the
//! user sign in there, and saves that profile's cookies as an ordinary cookies.txt that yt-dlp
//! and gallery-dl can use.
//!
//! * Chrome, Edge, Brave, Vivaldi, Opera: these encrypt their cookie files so other programs
//!   can't read them, so UVD asks the running browser for its cookies over its local DevTools
//!   connection and closes the window itself once the sign-in is seen.
//! * Firefox: its cookie file is readable, but only reliably after Firefox has closed. The user
//!   closes the window when done, and yt-dlp then exports the cookies from the profile folder.

use crate::deps;
use crate::i18n::tr;
use crate::settings::app_dir;
use crate::ytdlp::PidSlot;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Account {
    YouTube,
    Instagram,
    X,
    TikTok,
}

impl Account {
    pub fn from_index(i: i32) -> Account {
        match i {
            1 => Account::Instagram,
            2 => Account::X,
            3 => Account::TikTok,
            _ => Account::YouTube,
        }
    }

    fn login_url(self) -> &'static str {
        match self {
            Account::YouTube => "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F",
            Account::Instagram => "https://www.instagram.com/accounts/login/",
            Account::X => "https://x.com/i/flow/login",
            Account::TikTok => "https://www.tiktok.com/login",
        }
    }

    /// A cookie that only exists once the user is signed in: (name, site).
    fn login_cookie(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Account::YouTube => ("LOGIN_INFO", &["youtube.com"]),
            Account::Instagram => ("sessionid", &["instagram.com"]),
            Account::X => ("auth_token", &["x.com", "twitter.com"]),
            Account::TikTok => ("sessionid", &["tiktok.com"]),
        }
    }
}

/// Where the saved sign-in lives. Treat this file like a password: it gives access to the account.
pub fn cookies_path() -> PathBuf {
    app_dir().join("account-cookies.txt")
}

fn profile_dir() -> PathBuf {
    app_dir().join("signin-profile")
}

fn firefox_profile_dir() -> PathBuf {
    app_dir().join("signin-profile-firefox")
}

/// Forget the saved sign-in: the cookies file and the browser profiles UVD created.
pub fn sign_out() {
    let _ = std::fs::remove_file(cookies_path());
    let _ = std::fs::remove_dir_all(profile_dir());
    let _ = std::fs::remove_dir_all(firefox_profile_dir());
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Chrome, Edge, Brave, Vivaldi, Opera, Chromium
    Chromium,
    Firefox,
}

/// Which family a browser belongs to, judged by its file name. `None` for anything we can't drive.
pub fn kind_of(exe: &Path) -> Option<Kind> {
    // Take the file name by hand so Windows paths are understood on any system.
    let full = exe.to_string_lossy().to_lowercase();
    let file = full.rsplit(['/', '\\']).next()?;
    let name = file.strip_suffix(".exe").unwrap_or(file);
    if name.starts_with("firefox") || name == "librewolf" || name == "waterfox" {
        Some(Kind::Firefox)
    } else if ["chrome", "msedge", "brave", "vivaldi", "opera", "chromium", "google-chrome", "microsoft-edge"].iter().any(|n| name.starts_with(n)) {
        Some(Kind::Chromium)
    } else {
        None
    }
}

/// The program path at the start of a Windows "open" command such as
/// `"C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1"`.
#[cfg_attr(not(windows), allow(dead_code))]
fn exe_from_command(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let path = if let Some(rest) = command.strip_prefix('"') {
        &rest[..rest.find('"')?]
    } else {
        let end = command.to_lowercase().find(".exe")? + 4;
        &command[..end]
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// The value part of a line printed by `reg query`, e.g. `    ProgId    REG_SZ    ChromeHTML`.
/// The name column is translated on non-English Windows, so only the type marker is relied on.
#[cfg_attr(not(windows), allow(dead_code))]
fn reg_value(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        ["REG_EXPAND_SZ", "REG_SZ"].iter().find_map(|marker| {
            let (_, value) = line.split_once(marker)?;
            let value = value.trim();
            (!value.is_empty()).then(|| value.to_string())
        })
    })
}

#[cfg(windows)]
fn reg_query(key: &str, value_args: &[&str]) -> Option<String> {
    let out = deps::command("reg").arg("query").arg(key).args(value_args).stderr(std::process::Stdio::null()).output().ok()?;
    reg_value(&String::from_utf8_lossy(&out.stdout))
}

/// Usual install places of a browser, for when the registry path can't be used as it is.
#[cfg(windows)]
fn known_paths(prog_id: &str) -> Vec<PathBuf> {
    let id = prog_id.to_lowercase();
    let app = if id.starts_with("firefox") {
        "Mozilla Firefox\\firefox.exe"
    } else if id.starts_with("chrome") {
        "Google\\Chrome\\Application\\chrome.exe"
    } else if id.starts_with("msedge") {
        "Microsoft\\Edge\\Application\\msedge.exe"
    } else if id.starts_with("brave") {
        "BraveSoftware\\Brave-Browser\\Application\\brave.exe"
    } else if id.starts_with("vivaldi") {
        "Vivaldi\\Application\\vivaldi.exe"
    } else {
        return Vec::new();
    };
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).map(|root| PathBuf::from(root).join(app)).collect()
}

/// The browser Windows opens links with, if it is one UVD knows how to use.
#[cfg(windows)]
fn default_browser() -> Option<PathBuf> {
    let prog_id = ["https", "http"].iter().find_map(|scheme| {
        reg_query(&format!("HKCU\\Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\{scheme}\\UserChoice"), &["/v", "ProgId"])
    })?;
    let from_registry = reg_query(&format!("HKCR\\{prog_id}\\shell\\open\\command"), &["/ve"]).and_then(|c| exe_from_command(&c));
    from_registry.into_iter().chain(known_paths(&prog_id)).find(|p| p.is_file() && kind_of(p).is_some())
}

#[cfg(not(windows))]
fn default_browser() -> Option<PathBuf> {
    None
}

/// The browser the sign-in will use: the default one when UVD can drive it, otherwise any
/// Chromium-family browser that is installed (Edge ships with Windows 10 and 11).
pub fn chosen_browser() -> Option<(PathBuf, Kind)> {
    let custom = std::env::var_os("UVD_BROWSER").map(PathBuf::from).filter(|p| p.exists());
    let browser = custom.or_else(default_browser).or_else(find_browser)?;
    let kind = kind_of(&browser).unwrap_or(Kind::Chromium);
    Some((browser, kind))
}

/// A Chromium-family browser installed on this computer (Edge ships with Windows 10 and 11).
fn find_browser() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
        let apps = [
            "Google\\Chrome\\Application\\chrome.exe",
            "Microsoft\\Edge\\Application\\msedge.exe",
            "BraveSoftware\\Brave-Browser\\Application\\brave.exe",
            "Vivaldi\\Application\\vivaldi.exe",
            "Chromium\\Application\\chrome.exe",
        ];
        for app in apps {
            for root in &roots {
                candidates.push(root.join(app));
            }
        }
    } else if cfg!(target_os = "macos") {
        for app in ["Google Chrome", "Microsoft Edge", "Brave Browser", "Chromium"] {
            candidates.push(PathBuf::from(format!("/Applications/{app}.app/Contents/MacOS/{app}")));
        }
    } else {
        let names = ["google-chrome", "google-chrome-stable", "microsoft-edge", "brave-browser", "chromium", "chromium-browser"];
        for dir in std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default() {
            for name in names {
                candidates.push(dir.join(name));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn domain_matches(cookie_domain: &str, site: &str) -> bool {
    let d = cookie_domain.trim_start_matches('.').to_lowercase();
    d == site || d.ends_with(&format!(".{site}"))
}

fn is_signed_in(cookies: &[Value], account: Account) -> bool {
    let (name, sites) = account.login_cookie();
    cookies.iter().any(|c| {
        c.get("name").and_then(Value::as_str) == Some(name)
            && !c.get("value").and_then(Value::as_str).unwrap_or("").is_empty()
            && sites.iter().any(|s| domain_matches(c.get("domain").and_then(Value::as_str).unwrap_or(""), s))
    })
}

/// The cookies in the cookies.txt (Netscape) format that yt-dlp and gallery-dl read.
fn to_cookies_txt(cookies: &[Value]) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n# Saved by UVD. Keep this file private: it gives access to the signed-in accounts.\n\n");
    for c in cookies {
        let text = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("");
        let flag = |k: &str| c.get(k).and_then(Value::as_bool).unwrap_or(false);
        let (domain, name, value) = (text("domain"), text("name"), text("value"));
        // A tab or line break would corrupt the file; such cookies don't occur in practice.
        if domain.is_empty() || name.is_empty() || [domain, name, value, text("path")].iter().any(|s| s.contains(['\t', '\n', '\r'])) {
            continue;
        }
        let expires = c.get("expires").and_then(Value::as_f64).filter(|e| *e > 0.0).map(|e| e as i64).unwrap_or(0);
        let path = if text("path").is_empty() { "/" } else { text("path") };
        let yes_no = |b: bool| if b { "TRUE" } else { "FALSE" };
        out.push_str(&format!(
            "{}{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            if flag("httpOnly") { "#HttpOnly_" } else { "" },
            domain,
            yes_no(domain.starts_with('.')),
            path,
            yes_no(flag("secure")),
            expires,
            name,
            value
        ));
    }
    out
}

// ---------------------------------------------------------------- talking to the browser

/// One request over the browser's local DevTools connection (127.0.0.1 only).
fn devtools_call(ws_url: &str, method: &str, params: Value) -> Result<Value, String> {
    let (mut socket, _) = tungstenite::connect(ws_url).map_err(|e| e.to_string())?;
    if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    }
    let request = json!({ "id": 1, "method": method, "params": params });
    socket.send(tungstenite::Message::Text(request.to_string().into())).map_err(|e| e.to_string())?;
    loop {
        let message = socket.read().map_err(|e| e.to_string())?;
        let tungstenite::Message::Text(text) = message else { continue };
        let Ok(reply) = serde_json::from_str::<Value>(text.as_str()) else { continue };
        if reply.get("id").and_then(Value::as_i64) == Some(1) {
            let _ = socket.close(None);
            return match reply.get("error") {
                Some(err) => Err(err.to_string()),
                None => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
            };
        }
    }
}

fn read_cookies(ws_url: &str) -> Result<Vec<Value>, String> {
    let result = devtools_call(ws_url, "Storage.getCookies", json!({}))?;
    Ok(result.get("cookies").and_then(Value::as_array).cloned().unwrap_or_default())
}

/// The browser writes its DevTools port and path into this file once it is up.
fn devtools_url(profile: &Path) -> Option<String> {
    let text = std::fs::read_to_string(profile.join("DevToolsActivePort")).ok()?;
    let mut lines = text.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();
    path.starts_with('/').then(|| format!("ws://127.0.0.1:{port}{path}"))
}

/// Reads a cookies.txt back into the same shape the browser reports cookies in.
fn parse_cookies_txt(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|line| {
            let (http_only, line) = match line.strip_prefix("#HttpOnly_") {
                Some(rest) => (true, rest),
                None => (false, line),
            };
            if line.starts_with('#') {
                return None;
            }
            let f: Vec<&str> = line.split('\t').collect();
            (f.len() >= 7).then(|| {
                json!({ "domain": f[0], "path": f[2], "secure": f[3] == "TRUE", "expires": f[4].parse::<f64>().unwrap_or(0.0), "name": f[5], "value": f[6], "httpOnly": http_only })
            })
        })
        .collect()
}

/// Opens the browser, waits for the user to sign in, saves the cookies.
/// Returns how many cookies were saved.
pub fn run(account: Account, pid: &PidSlot, cancel: &AtomicBool) -> Result<usize, String> {
    let (browser, kind) = chosen_browser().ok_or_else(|| tr("No supported browser was found on this computer."))?;
    match kind {
        Kind::Chromium => run_chromium(&browser, account, pid, cancel),
        Kind::Firefox => run_firefox(&browser, account, pid, cancel),
    }
}

/// Firefox: open it with UVD's own profile, wait until the user closes it, then let yt-dlp
/// export the cookies from that profile folder.
fn run_firefox(browser: &Path, account: Account, pid: &PidSlot, cancel: &AtomicBool) -> Result<usize, String> {
    let profile = firefox_profile_dir();
    std::fs::create_dir_all(&profile).map_err(|e| e.to_string())?;
    // Skip the welcome pages and the "make Firefox your default browser" question.
    let prefs = "user_pref(\"browser.aboutwelcome.enabled\", false);\nuser_pref(\"browser.shell.checkDefaultBrowser\", false);\nuser_pref(\"browser.startup.homepage_override.mstone\", \"ignore\");\nuser_pref(\"datareporting.policy.dataSubmissionEnabled\", false);\nuser_pref(\"browser.tabs.warnOnClose\", false);\n";
    let _ = std::fs::write(profile.join("user.js"), prefs);

    let mut cmd = std::process::Command::new(browser);
    // -wait-for-browser keeps this process alive until the window is closed.
    cmd.args(["-no-remote", "-wait-for-browser", "-profile"]).arg(&profile);
    if let Ok(extra) = std::env::var("UVD_BROWSER_ARGS") {
        cmd.args(extra.split_whitespace());
    }
    cmd.arg(account.login_url());
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", browser.display()))?;
    *pid.lock().unwrap() = Some(child.id());

    let started = Instant::now();
    let outcome = loop {
        if cancel.load(Ordering::SeqCst) {
            deps::kill_tree(child.id());
            let _ = child.wait();
            break Err(tr("Sign-in cancelled."));
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            break Ok(());
        }
        if started.elapsed() > Duration::from_secs(15 * 60) {
            deps::kill_tree(child.id());
            let _ = child.wait();
            break Err(tr("Sign-in took too long and was stopped."));
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    *pid.lock().unwrap() = None;
    outcome?;

    let cookies = export_firefox_cookies(&profile)?;
    if !is_signed_in(&cookies, account) {
        return Err(tr("The browser window was closed before sign-in finished."));
    }
    std::fs::write(cookies_path(), to_cookies_txt(&cookies)).map_err(|e| format!("{}: {e}", cookies_path().display()))?;
    Ok(cookies.len())
}

/// yt-dlp reads a Firefox profile folder directly and can write what it found as cookies.txt.
/// It is run without a link on purpose: it complains about the missing link, but saves the cookies first.
fn export_firefox_cookies(profile: &Path) -> Result<Vec<Value>, String> {
    let out = app_dir().join("firefox-cookies.tmp");
    let _ = std::fs::remove_file(&out);
    let _ = deps::command(deps::ytdlp_path())
        .args(["--no-warnings", "--cookies-from-browser"])
        .arg(format!("firefox:{}", profile.display()))
        .arg("--cookies")
        .arg(&out)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_file(&out);
    text.map(|t| parse_cookies_txt(&t)).map_err(|_| tr("Couldn't read the cookies from Firefox."))
}

/// Chrome family: open it with UVD's own profile, watch for the sign-in over DevTools, save
/// the cookies and close the window.
fn run_chromium(browser: &Path, account: Account, pid: &PidSlot, cancel: &AtomicBool) -> Result<usize, String> {
    let profile = profile_dir();
    std::fs::create_dir_all(&profile).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(profile.join("DevToolsActivePort"));

    let mut cmd = std::process::Command::new(browser);
    cmd.arg(format!("--user-data-dir={}", profile.display()))
        .args(["--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--new-window"]);
    // Testing hook: extra switches such as "--headless=new --no-sandbox".
    if let Ok(extra) = std::env::var("UVD_BROWSER_ARGS") {
        cmd.args(extra.split_whitespace());
    }
    cmd.arg(account.login_url());
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", browser.display()))?;
    *pid.lock().unwrap() = Some(child.id());

    let result = wait_for_sign_in(account, &profile, &mut child, cancel);

    // Make sure the browser is gone, whatever happened.
    if !matches!(child.try_wait(), Ok(Some(_))) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && !matches!(child.try_wait(), Ok(Some(_))) {
            std::thread::sleep(Duration::from_millis(100));
        }
        if !matches!(child.try_wait(), Ok(Some(_))) {
            deps::kill_tree(child.id());
            let _ = child.wait();
        }
    }
    *pid.lock().unwrap() = None;
    result
}

fn wait_for_sign_in(account: Account, profile: &Path, child: &mut std::process::Child, cancel: &AtomicBool) -> Result<usize, String> {
    let started = Instant::now();
    let closed_early = || tr("The browser window was closed before sign-in finished.");
    loop {
        if cancel.load(Ordering::SeqCst) {
            deps::kill_tree(child.id());
            return Err(tr("Sign-in cancelled."));
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            return Err(closed_early());
        }
        if started.elapsed() > Duration::from_secs(15 * 60) {
            deps::kill_tree(child.id());
            return Err(tr("Sign-in took too long and was stopped."));
        }
        std::thread::sleep(Duration::from_millis(1500));

        let Some(ws) = devtools_url(profile) else {
            if started.elapsed() > Duration::from_secs(40) {
                deps::kill_tree(child.id());
                return Err(tr("Couldn't connect to the browser."));
            }
            continue;
        };
        let Ok(cookies) = read_cookies(&ws) else { continue };
        if !is_signed_in(&cookies, account) {
            continue;
        }

        // Signed in. Give the site a moment to finish setting its cookies, then take them all.
        std::thread::sleep(Duration::from_secs(3));
        let cookies = read_cookies(&ws).unwrap_or(cookies);
        std::fs::write(cookies_path(), to_cookies_txt(&cookies)).map_err(|e| format!("{}: {e}", cookies_path().display()))?;
        let _ = devtools_call(&ws, "Browser.close", json!({}));
        return Ok(cookies.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(name: &str, value: &str, domain: &str, http_only: bool, expires: f64) -> Value {
        json!({ "name": name, "value": value, "domain": domain, "path": "/", "secure": true, "httpOnly": http_only, "expires": expires })
    }

    #[test]
    fn detects_sign_in_per_site() {
        let cookies = vec![cookie("PREF", "x", ".youtube.com", false, 1.9e9), cookie("sessionid", "abc", ".instagram.com", true, 1.9e9)];
        assert!(!is_signed_in(&cookies, Account::YouTube));
        assert!(is_signed_in(&cookies, Account::Instagram));
        assert!(!is_signed_in(&cookies, Account::TikTok));
        let cookies = vec![cookie("LOGIN_INFO", "tok", ".youtube.com", true, 1.9e9), cookie("auth_token", "", ".x.com", true, 1.9e9)];
        assert!(is_signed_in(&cookies, Account::YouTube));
        assert!(!is_signed_in(&cookies, Account::X), "an empty cookie is not a sign-in");
        assert!(!is_signed_in(&[cookie("LOGIN_INFO", "tok", ".notyoutube.com", true, 0.0)], Account::YouTube));
        assert!(is_signed_in(&[cookie("auth_token", "t", ".twitter.com", true, 0.0)], Account::X));
    }

    #[test]
    fn writes_cookies_txt() {
        let cookies = vec![
            cookie("LOGIN_INFO", "tok", ".youtube.com", true, 1900000000.75),
            cookie("session", "s1", "www.example.com", false, -1.0),
            cookie("bad", "a\tb", ".example.com", false, 0.0),
        ];
        let text = to_cookies_txt(&cookies);
        assert!(text.starts_with("# Netscape HTTP Cookie File\n"));
        assert!(text.contains("#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1900000000\tLOGIN_INFO\ttok\n"));
        assert!(text.contains("\nwww.example.com\tFALSE\t/\tTRUE\t0\tsession\ts1\n"));
        assert!(!text.contains("bad"));
    }

    #[test]
    fn recognises_browsers_and_registry_output() {
        assert_eq!(kind_of(Path::new("C:\\Program Files\\Mozilla Firefox\\firefox.exe")), Some(Kind::Firefox));
        assert_eq!(kind_of(Path::new("C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe")), Some(Kind::Chromium));
        assert_eq!(kind_of(Path::new("/usr/bin/google-chrome-stable")), Some(Kind::Chromium));
        assert_eq!(kind_of(Path::new("C:\\Windows\\notepad.exe")), None);

        assert_eq!(reg_value("\r\nHKEY_CURRENT_USER\\Software\\...\\UserChoice\r\n    ProgId    REG_SZ    FirefoxURL-308046B0AF4A39CB\r\n\r\n").as_deref(), Some("FirefoxURL-308046B0AF4A39CB"));
        // The "(Default)" label is translated on non-English Windows.
        let localized = "HKEY_CLASSES_ROOT\\ChromeHTML\\shell\\open\\command\r\n    (За замовчуванням)    REG_SZ    \"C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe\" --single-argument %1\r\n";
        let command = reg_value(localized).unwrap();
        assert_eq!(exe_from_command(&command), Some(PathBuf::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe")));
        assert_eq!(exe_from_command("C:\\Tools\\firefox.exe -osint -url %1"), Some(PathBuf::from("C:\\Tools\\firefox.exe")));
        assert_eq!(reg_value("ERROR: The system was unable to find the specified registry key or value."), None);
    }

    #[test]
    fn cookies_txt_round_trip() {
        let original = vec![cookie("LOGIN_INFO", "tok", ".youtube.com", true, 1900000000.0), cookie("PREF", "hl=uk", ".youtube.com", false, 0.0)];
        let parsed = parse_cookies_txt(&to_cookies_txt(&original));
        assert_eq!(parsed.len(), 2);
        assert!(is_signed_in(&parsed, Account::YouTube));
        assert_eq!(to_cookies_txt(&parsed), to_cookies_txt(&original));
        // The form yt-dlp writes (no #HttpOnly_ prefix, its own header).
        let from_ytdlp = "# Netscape HTTP Cookie File\n# This file is generated by yt-dlp.  Do not edit.\n\n.youtube.com\tTRUE\t/\tTRUE\t1900000000\tLOGIN_INFO\tff-token\n";
        assert!(is_signed_in(&parse_cookies_txt(from_ytdlp), Account::YouTube));
        assert!(!is_signed_in(&parse_cookies_txt(from_ytdlp), Account::Instagram));
    }

    #[test]
    fn reads_the_devtools_port_file() {
        let dir = std::env::temp_dir().join(format!("uvd-port-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(devtools_url(&dir), None);
        std::fs::write(dir.join("DevToolsActivePort"), "45123\n/devtools/browser/abc-def\n").unwrap();
        assert_eq!(devtools_url(&dir).as_deref(), Some("ws://127.0.0.1:45123/devtools/browser/abc-def"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Firefox path, with a stand-in "firefox" that signs in by writing a cookie database and exits,
    /// and the real yt-dlp doing the export.
    /// UVD_BROWSER=/path/to/fake-firefox cargo test -- --ignored firefox_flow
    #[test]
    #[ignore]
    fn firefox_flow_with_stand_in() {
        sign_out();
        let (browser, kind) = chosen_browser().expect("UVD_BROWSER must point at the stand-in");
        assert_eq!(kind, Kind::Firefox, "{}", browser.display());
        let pid: PidSlot = Default::default();
        let cancel = AtomicBool::new(false);
        let saved = run(Account::YouTube, &pid, &cancel).expect("sign-in flow");
        assert!(saved >= 2);
        let text = std::fs::read_to_string(cookies_path()).unwrap();
        println!("{text}");
        assert!(text.contains("\tLOGIN_INFO\tff-token"));
        // Signed in to YouTube only: asking for Instagram must report "not signed in".
        assert!(run(Account::Instagram, &pid, &cancel).is_err());
        sign_out();
        assert!(!firefox_profile_dir().exists());
    }

    /// Full run against a real browser. A helper plays the user by planting the sign-in cookie.
    /// UVD_BROWSER=/path/to/chrome UVD_BROWSER_ARGS="--headless=new --no-sandbox" cargo test -- --ignored real_browser
    #[test]
    #[ignore]
    fn real_browser_round_trip() {
        sign_out();
        let pid: PidSlot = Default::default();
        let cancel = AtomicBool::new(false);
        let helper = std::thread::spawn(|| {
            for _ in 0..60 {
                std::thread::sleep(Duration::from_millis(500));
                let Some(ws) = devtools_url(&profile_dir()) else { continue };
                let cookies = json!({ "cookies": [
                    { "name": "LOGIN_INFO", "value": "test-token", "domain": ".youtube.com", "path": "/", "secure": true, "httpOnly": true, "expires": 1900000000 },
                    { "name": "PREF", "value": "hl=uk", "domain": ".youtube.com", "path": "/", "secure": true, "expires": 1900000000 }
                ] });
                if devtools_call(&ws, "Storage.setCookies", cookies).is_ok() {
                    return;
                }
            }
            panic!("could not reach the browser");
        });
        let saved = run(Account::YouTube, &pid, &cancel).expect("sign-in flow");
        helper.join().unwrap();
        assert!(saved >= 2);
        let text = std::fs::read_to_string(cookies_path()).unwrap();
        println!("{text}");
        // The browser caps cookie lifetimes, so don't expect the exact expiry back.
        let line = text.lines().find(|l| l.contains("\tLOGIN_INFO\t")).expect("sign-in cookie saved");
        assert!(line.starts_with("#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t") && line.ends_with("\tLOGIN_INFO\ttest-token"));
        assert!(text.contains("\tPREF\thl=uk"));
        assert!(pid.lock().unwrap().is_none());
        sign_out();
        assert!(!cookies_path().exists());
    }
}
