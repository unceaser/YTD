use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const BROWSERS: [&str; 6] = ["firefox", "chrome", "edge", "brave", "opera", "vivaldi"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub out_dir: String,
    /// 0 = video, 1 = audio only, 2 = photos and GIFs
    pub mode: i32,
    pub quality: i32,
    pub container: i32,
    pub audio_format: i32,
    pub subtitles: bool,
    pub embed_thumb: bool,
    pub use_cookies: bool,
    pub browser: i32,
    pub cookies_file: String,
    pub sub_langs: String,
    pub concurrency: i32,
    /// 0 = Inter (sans-serif), 1 = Literata (serif)
    pub font: i32,
    /// Interface language: "en", "uk", "de", "it" or "es"
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        let out_dir = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .to_string_lossy()
            .into_owned();
        Self {
            out_dir,
            mode: 0,
            quality: 3, // 1080p
            container: 0,
            audio_format: 0,
            subtitles: false,
            embed_thumb: true,
            use_cookies: false,
            browser: 0, // Firefox
            cookies_file: String::new(),
            sub_langs: "en,uk".into(),
            concurrency: 2,
            font: 0,
            language: crate::i18n::system_lang().to_string(),
        }
    }
}

/// Folder holding settings.json and the downloaded tools.
pub fn app_dir() -> PathBuf {
    dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("UVD")
}

/// The app used to be called YTD: carry its settings and downloaded tools over once.
pub fn migrate_old_data() {
    let new = app_dir();
    if let Some(old) = new.parent().map(|p| p.join("YTD")) {
        if old.is_dir() && !new.exists() {
            let _ = std::fs::rename(old, new);
        }
    }
}

fn settings_path() -> PathBuf {
    app_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(settings_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(app_dir());
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(settings_path(), json);
        }
    }

    /// Clamp values that index into fixed lists so a hand-edited file can't break the UI.
    pub fn sanitized(mut self) -> Self {
        self.mode = self.mode.clamp(0, 2);
        self.quality = self.quality.clamp(0, 5);
        self.container = self.container.clamp(0, 1);
        self.audio_format = self.audio_format.clamp(0, crate::ytdlp::AUDIO_FORMATS.len() as i32 - 1);
        self.browser = self.browser.clamp(0, BROWSERS.len() as i32 - 1);
        self.concurrency = self.concurrency.clamp(1, 4);
        self.font = self.font.clamp(0, 1);
        self.language = crate::i18n::LANGS[crate::i18n::index_of(&self.language)].to_string();
        if self.out_dir.trim().is_empty() {
            self.out_dir = Settings::default().out_dir;
        }
        self
    }
}
