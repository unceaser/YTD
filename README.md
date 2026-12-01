# UVD by Y. Pylypchuk

A desktop video, photo and GIF downloader with a modern dark UI, written in Rust with [Slint](https://slint.dev) on top of [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [gallery-dl](https://codeberg.org/mikf/gallery-dl). Version 1.3.0. The Android version lives in `android/` (see its own README).

## Features

- Paste a video or playlist link and press Download (several links at once also work)
- Works with YouTube, TikTok, X (Twitter), Instagram (posts and Reels) and the other sites yt-dlp supports
- TikTok: takes the best stream TikTok serves and the copy without the watermark when one is offered
- X: a post with several videos becomes one queue row per video
- **Photos & GIFs** mode: saves every photo of an X, TikTok or Instagram post; GIFs from X (stored by X as silent MP4 clips) are converted to real `.gif` files with FFmpeg
- Quality picker (Best / 4K / 1440p / 1080p / 720p / 480p), MP4 or MKV
- Audio only: MP3, M4A, Opus or FLAC
- A link without a video (a TikTok photo post, a picture post on X) is saved as photos and GIFs, also in Video mode;
  in Audio mode a TikTok photo post gives its soundtrack
- Playlists: a dialog lists the videos so you can tick the ones you want (all are ticked to start with);
  the chosen ones go into the queue and are saved into a folder named after the playlist
- Queue with per-item progress, speed, time left, cancel, retry, "show in folder"
- Subtitles (embedded), cover image and metadata embedding
- Age-restricted videos: uses the cookies of a browser where you are signed in to YouTube
  (`--cookies-from-browser`), or a `cookies.txt` file
- First run downloads the official yt-dlp, FFmpeg, Deno and gallery-dl builds into `%LOCALAPPDATA%\UVD\bin`, all four at once.
  FFmpeg is the "shared" build (about 90 MB to download instead of 200 MB)
  (an existing `%LOCALAPPDATA%\YTD` folder from the old name is renamed automatically)
- yt-dlp updates itself once a day (sites change often and yt-dlp follows within days); new downloads wait the
  few seconds that takes. There is also a button for it in Settings
- Interface in English, Ukrainian, German, Italian and Spanish, switchable in Settings (first start follows the system language)
- Two bundled open-source fonts, switchable in Settings: Inter (sans-serif) and Literata (serif).
  Both are under the SIL Open Font License; the license texts are in `ui/fonts`.

## Build on Windows

1. Install Rust from https://rustup.rs (accept the offer to install the Visual Studio C++ Build Tools).
2. Double-click `build.bat` in this folder (or run `cargo build --release`).
3. The app is `target\release\uvd.exe`. It is a single file; copy it anywhere.

Photos & GIFs mode uses the standalone `gallery-dl.exe`, which needs the Microsoft Visual C++ Redistributable (x86): https://aka.ms/vs/17/release/vc_redist.x86.exe

## Age-restricted videos

1. Sign in to YouTube in Firefox with an account that has a confirmed adult age.
2. In UVD turn on **Browser cookies (18+)**.
3. If a download already failed, press its retry button.

Chrome and Edge keep their cookie database locked and encrypted while running, so Firefox is the
reliable choice. As an alternative, pick an exported `cookies.txt` file in Settings.

Cookies can also get in the way, so with cookies on UVD works like this:

- **TikTok** is tried without cookies first. TikTok answers "403 Forbidden" to signed-in cookies that arrive with
  another browser's User-Agent (yt-dlp sends its own), and public TikToks need no cookies at all. The cookies are
  used only when TikTok asks for a sign-in.
- **Everywhere else** cookies come first; if that attempt fails for a reason that isn't "you need an account"
  (cookies that can't be read, a 403), UVD tries once more without them.

## Signing in through your browser

Settings has **Sign in with your browser** with a button per site (YouTube, Instagram, X, TikTok).
It uses the browser Windows opens links with. If that one isn't supported, it falls back to Chrome, Edge or Brave.

1. Press the site's button. Your default browser opens in a separate window with its own profile, kept in UVD's data folder.
2. Sign in there.
   - Chrome, Edge, Brave, Vivaldi, Opera: the window closes by itself once UVD sees the sign-in.
   - Firefox: close the window yourself when you are signed in.
3. UVD saves the cookies to `%LOCALAPPDATA%\UVD\account-cookies.txt` and uses that file for every download. **Sign out** deletes the file and the profiles.

How it works: Chrome-family browsers encrypt their cookie files, so UVD asks the running browser for its cookies through
its local DevTools connection (127.0.0.1 only). Firefox's cookie file is readable once Firefox has closed, so yt-dlp exports it from
the profile folder. `account-cookies.txt` gives access to the signed-in accounts, so treat it like a password.

## Project layout

| File | Purpose |
| --- | --- |
| `ui/app.slint` | The whole interface |
| `ui/icons/app.svg`, `assets/uvd.ico` | The dragon icon (window / header, and the `.exe` file), drawn by `tools/make_logo.ps1` |
| `src/main.rs` | Queue, app state, wiring between UI and workers |
| `src/ytdlp.rs` | yt-dlp arguments, metadata and progress parsing (with unit tests) |
| `src/gallery.rs` | Photos and GIFs through gallery-dl, GIF conversion (with unit tests) |
| `src/deps.rs` | Finding, downloading and updating yt-dlp / FFmpeg / Deno / gallery-dl |
| `src/signin.rs` | Sign-in through the default browser (Chrome family or Firefox), cookie export (with unit tests) |
| `src/i18n.rs` | Translations of the texts produced in Rust (statuses, errors) |
| `lang/*/LC_MESSAGES/uvd.po` | Translations of the texts in `ui/app.slint`, written by `tools/gen_lang.py` |
| `src/settings.rs` | Settings saved to `%LOCALAPPDATA%\UVD\settings.json` |

Run the tests with `cargo test`.

The release build is tuned for a small `.exe` (`[profile.release]` in `Cargo.toml`), and the bundled fonts are trimmed to Latin and Cyrillic; other scripts fall back to the system fonts.

## Adding or changing interface texts

Texts in `ui/app.slint` are wrapped in `@tr("...")`. After changing one, add its translations to the table in `tools/gen_lang.py` and run `python tools/gen_lang.py`; it rewrites the `.po` files and stops if a text has no translation. Texts produced in Rust go through `tr()` / `trf()` and live in the table in `src/i18n.rs`; `cargo test` fails if one is missing.

Instagram usually shows posts only to signed-in users: sign in to Instagram in Firefox and turn on **Browser cookies (18+)**.

Only download videos and images you have the right to download.
