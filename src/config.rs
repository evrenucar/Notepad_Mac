use std::fs;
use std::path::PathBuf;

use eframe::egui::FontFamily;
use serde::{Deserialize, Serialize};

use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontChoice {
    SfMono,
    SfSans,
}

impl FontChoice {
    pub const ALL: [FontChoice; 2] = [FontChoice::SfMono, FontChoice::SfSans];

    pub fn label(self) -> &'static str {
        match self {
            FontChoice::SfMono => "SF Mono (Monospace)",
            FontChoice::SfSans => "SF Sans (Proportional)",
        }
    }

    pub fn family(self) -> FontFamily {
        match self {
            FontChoice::SfMono => FontFamily::Monospace,
            FontChoice::SfSans => FontFamily::Proportional,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: Theme,
    pub tabs_enabled: bool,
    pub word_wrap: bool,
    pub show_status_bar: bool,
    pub font: FontChoice,
    pub zoom_percent: u16,
    pub auto_archive_drafts: bool,
    pub always_on_top: bool,
    pub window_width: f32,
    pub window_height: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            tabs_enabled: false,
            word_wrap: true,
            show_status_bar: true,
            font: FontChoice::SfMono,
            zoom_percent: 100,
            auto_archive_drafts: false,
            always_on_top: false,
            window_width: 900.0,
            window_height: 620.0,
        }
    }
}

pub fn app_support_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Library")
        .join("Application Support")
        .join("Notepad_Mac")
}

impl AppConfig {
    pub fn path() -> PathBuf {
        app_support_dir().join("config.toml")
    }

    pub fn load() -> Self {
        let Ok(raw) = fs::read_to_string(Self::path()) else {
            return Self::default();
        };
        toml::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let _ = fs::write(path, serialized);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_through_toml() {
        assert!(!AppConfig::default().tabs_enabled);
        let cfg = AppConfig {
            theme: Theme::Nord,
            tabs_enabled: true,
            word_wrap: false,
            show_status_bar: true,
            font: FontChoice::SfSans,
            zoom_percent: 120,
            auto_archive_drafts: true,
            always_on_top: true,
            window_width: 1024.0,
            window_height: 700.0,
        };
        let encoded = toml::to_string_pretty(&cfg).unwrap();
        let decoded: AppConfig = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.theme, Theme::Nord);
        assert!(decoded.tabs_enabled);
        assert!(!decoded.word_wrap);
        assert_eq!(decoded.font, FontChoice::SfSans);
        assert_eq!(decoded.zoom_percent, 120);
        assert!(decoded.auto_archive_drafts);
        assert!(decoded.always_on_top);
    }
}
