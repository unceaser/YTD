# UVD by Y. Pylypchuk — Android

The phone version of UVD. Its main trick: in YouTube, TikTok, Instagram, X or a browser press
**Share → UVD**, and the video (or the photos and GIFs of the post) is downloaded straight into the
folder chosen in Settings, without leaving the app you were in.

Written in Kotlin with Jetpack Compose on top of [youtubedl-android](https://github.com/yausername/youtubedl-android),
which bundles yt-dlp, Python, FFmpeg and a JavaScript engine. Photos and GIFs go through
[gallery-dl](https://codeberg.org/mikf/gallery-dl), packed into the app and run on that same Python.
Version 1.4.0.

## What it does

- **Share → UVD** from other apps: a link is downloaded in the background, a picture or video file
  is saved as it is. A message confirms the start, notifications show the progress and the result;
  tapping a finished one opens the file
- A post without video (photos, GIFs) is recognised by itself and saved as photos and GIFs; in Audio mode a
  TikTok photo post gives its soundtrack
- yt-dlp brings itself up to date on the first start and then once a day, before anything is downloaded.
  The copy that comes with youtubedl-android is a year old and can no longer read TikTok; sites change all
  the time and yt-dlp follows within days
- With "Use my sign-in" on, TikTok is tried without the sign-in first: TikTok answers "403 Forbidden" to
  signed-in cookies that arrive with another browser's User-Agent, and public TikToks need none. Elsewhere the
  sign-in comes first, and a failure that isn't "you need an account" gets one more try without it
- Download folder of your choice (Settings → Download folder); `Download/UVD` until one is chosen
- Video with a quality picker (Best / 4K / 1440p / 1080p / 720p / 480p), MP4 or MKV; audio only as MP3, M4A, Opus or FLAC
- Photos & GIFs mode for posts from X, Instagram and TikTok; GIFs from X (stored by X as silent
  MP4 clips) are converted to real `.gif` files
- Playlists and multi-video posts become a queue; several downloads at once
- Subtitles, cover image and metadata embedding
- Sign-in inside the app (YouTube, Instagram, X, TikTok) for age-restricted and login-only content
- English, Ukrainian, German, Italian, Spanish; Inter or Literata font
- The same look as the desktop app: its palette, its line icons, its dragon

## Build

From a terminal in this folder: `gradlew assembleRelease` (or `assembleDebug`). The APKs land in
`app/build/outputs/apk/release`: one per processor type (`arm64-v8a` is the one for today's phones)
and a `universal` one that runs everywhere but is three times the size.

`g.ps1` runs Gradle with the JDK and Android SDK kept in `D:\Projects\AndroidTools`:
`.\g.ps1 assembleRelease`, `.\g.ps1 testDebugUnitTest`.

Or open this folder in Android Studio (https://developer.android.com/studio) and let it sync.

## Where things are

| File | Purpose |
| --- | --- |
| `Engine.kt` | Arguments for yt-dlp and gallery-dl, reading their answers and progress, error sorting (no Android code; unit-tested) |
| `Downloads.kt` | The queue: fetch details, run downloads, switch to photos when there is no video, cancel / retry |
| `Gallery.kt` | Runs gallery-dl on the bundled Python, and FFmpeg for GIF conversion |
| `ShareActivity.kt` | "Share → UVD": takes the link or file and steps aside |
| `Storage.kt` | Moves finished files into the chosen folder or `Download/UVD` |
| `DownloadService.kt`, `Notifier.kt` | The progress notification that keeps downloads running in the background; the "saved" / "failed" notifications |
| `SignInActivity.kt` | In-app sign-in page and saving its cookies for the download tools |
| `Settings.kt` | Remembered choices |
| `ui/` | The screens (Jetpack Compose); `ui/Icons.kt` holds the desktop app's icons |
| `tools/gen_strings.py` | All interface texts in five languages; writes `res/values*/strings.xml` |
| `tools/fetch_gallery_dl.py` | Rebuilds `assets/gallery-dl.zip` with the current gallery-dl |
| `../tools/make_logo.ps1` | Draws the dragon logo for both apps |

Only download videos and images you have the right to download.
