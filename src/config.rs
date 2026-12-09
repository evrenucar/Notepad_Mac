use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use serde::{Deserialize, Serialize};

use crate::theme::Theme;

pub const MIN_FONT_SIZE: u16 = 11;
pub const MAX_FONT_SIZE: u16 = 24;
pub const MAX_RECENT_FILES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FontChoice {
    SfMono,
    Menlo,
    Monaco,
    CourierNew,
    SfSans,
    HelveticaNeue,
    Georgia,
}

impl FontChoice {
    pub const ALL: [FontChoice; 7] = [
        FontChoice::SfMono,
        FontChoice::Menlo,
        FontChoice::Monaco,
        FontChoice::CourierNew,
        FontChoice::SfSans,
        FontChoice::HelveticaNeue,
        FontChoice::Georgia,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FontChoice::SfMono => "SF Mono",
            FontChoice::Menlo => "Menlo",
            FontChoice::Monaco => "Monaco",
            FontChoice::CourierNew => "Courier New",
            FontChoice::SfSans => "Clean Sans",
            FontChoice::HelveticaNeue => "Helvetica Neue",
            FontChoice::Georgia => "Georgia",
        }
    }

    pub fn category_tag(self) -> &'static str {
        match self {
            FontChoice::SfMono
            | FontChoice::Menlo
            | FontChoice::Monaco
            | FontChoice::CourierNew => "Mono",
            FontChoice::SfSans | FontChoice::HelveticaNeue => "Sans",
            FontChoice::Georgia => "Serif",
        }
    }

    /// Returns `(font_key, file_path, ttc_face_index)` for lazy on-demand loading.
    pub fn system_font_spec(self) -> Option<(&'static str, &'static str, u32)> {
        match self {
            FontChoice::SfMono => Some(("sf_mono", "/System/Library/Fonts/SFNSMono.ttf", 0)),
            FontChoice::Menlo => Some(("menlo", "/System/Library/Fonts/Menlo.ttc", 0)),
            FontChoice::Monaco => Some(("monaco", "/System/Library/Fonts/Monaco.ttf", 0)),
            FontChoice::CourierNew => Some((
                "courier_new",
                "/System/Library/Fonts/Supplemental/Courier New.ttf",
                0,
            )),
            FontChoice::SfSans => None,
            FontChoice::HelveticaNeue => Some((
                "helvetica_neue",
                "/System/Library/Fonts/HelveticaNeue.ttc",
                0,
            )),
            FontChoice::Georgia => Some((
                "georgia",
                "/System/Library/Fonts/Supplemental/Georgia.ttf",
                0,
            )),
        }
    }

    pub fn family(self) -> FontFamily {
        match self {
            FontChoice::SfSans => FontFamily::Proportional,
            _ => FontFamily::Name(Arc::from(self.family_name())),
        }
    }

    fn family_name(self) -> &'static str {
        match self {
            FontChoice::SfMono => "editor_sf_mono",
            FontChoice::Menlo => "editor_menlo",
            FontChoice::Monaco => "editor_monaco",
            FontChoice::CourierNew => "editor_courier_new",
            FontChoice::SfSans => "Proportional",
            FontChoice::HelveticaNeue => "editor_helvetica_neue",
            FontChoice::Georgia => "editor_georgia",
        }
    }
}

/// Lazy font manager: loads ONLY the active editor font at startup (~0.4ms for SF Mono),
/// and loads additional macOS system fonts on demand when selected in Settings.
pub struct FontManager {
    defs: FontDefinitions,
    loaded: HashSet<FontChoice>,
}

impl FontManager {
    pub fn new(initial: FontChoice, ctx: &egui::Context) -> Self {
        let mut mgr = Self {
            defs: FontDefinitions::default(),
            loaded: HashSet::new(),
        };
        // Always load lightweight SFNSMono.ttf (~214 KB, <0.4ms) as the final fallback for
        // Proportional UI labels so macOS symbols (⌘, ⇧, ⌥, ⌃) always render crisply without
        // needing heavy system_fonts scanning at startup.
        mgr.ensure_loaded(FontChoice::SfMono, ctx);
        if mgr.defs.font_data.contains_key("sf_mono") {
            mgr.defs
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("sf_mono".to_owned());
            ctx.set_fonts(mgr.defs.clone());
        }
        mgr.ensure_loaded(initial, ctx);
        mgr
    }

    pub fn ensure_loaded(&mut self, choice: FontChoice, ctx: &egui::Context) {
        if self.loaded.contains(&choice) {
            return;
        }
        self.loaded.insert(choice);

        let Some((key, path, face_index)) = choice.system_font_spec() else {
            return;
        };

        let Ok(bytes) = fs::read(path) else {
            // Fallback family cleanly to built-in Monospace/Proportional if missing.
            self.defs.families.insert(
                choice.family(),
                self.defs
                    .families
                    .get(&FontFamily::Monospace)
                    .cloned()
                    .unwrap_or_default(),
            );
            ctx.set_fonts(self.defs.clone());
            return;
        };

        let mut data = FontData::from_owned(bytes);
        data.index = face_index;
        self.defs.font_data.insert(key.to_owned(), Arc::new(data));

        // Build fallback chain so symbols (⌘, ⇧, ⌥, emoji, box drawing) always render cleanly.
        let mut chain = vec![key.to_owned()];
        if let Some(defaults) = self.defs.families.get(&FontFamily::Proportional) {
            chain.extend(defaults.iter().cloned());
        }
        self.defs.families.insert(choice.family(), chain);
        ctx.set_fonts(self.defs.clone());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub theme: Theme,
    pub tabs_enabled: bool,
    pub auto_save: bool,
    pub word_wrap: bool,
    pub show_status_bar: bool,
    pub font: FontChoice,
    pub font_size: u16,
    pub zoom_percent: u16,
    pub always_on_top: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub recent_files: Vec<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            tabs_enabled: false,
            auto_save: false,
            word_wrap: true,
            show_status_bar: true,
            font: FontChoice::SfMono,
            font_size: 14,
            zoom_percent: 100,
            always_on_top: false,
            window_width: 900.0,
            window_height: 620.0,
            recent_files: Vec::new(),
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
        let mut cfg: Self = toml::from_str(&raw).unwrap_or_default();
        cfg.font_size = cfg.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        cfg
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

    pub fn record_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(MAX_RECENT_FILES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_toml_round_trip() {
        let def = AppConfig::default();
        assert!(!def.tabs_enabled);
        assert!(!def.auto_save);
        assert_eq!(def.font_size, 14);

        let mut cfg = AppConfig {
            theme: Theme::Nord,
            tabs_enabled: true,
            auto_save: true,
            word_wrap: false,
            show_status_bar: true,
            font: FontChoice::Menlo,
            font_size: 16,
            zoom_percent: 120,
            always_on_top: true,
            window_width: 1024.0,
            window_height: 700.0,
            recent_files: Vec::new(),
        };
        cfg.record_recent(PathBuf::from("/tmp/a.txt"));
        cfg.record_recent(PathBuf::from("/tmp/b.txt"));
        cfg.record_recent(PathBuf::from("/tmp/a.txt"));
        assert_eq!(
            cfg.recent_files,
            vec![PathBuf::from("/tmp/a.txt"), PathBuf::from("/tmp/b.txt")]
        );

        let encoded = toml::to_string_pretty(&cfg).unwrap();
        let decoded: AppConfig = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.theme, Theme::Nord);
        assert!(decoded.tabs_enabled);
        assert!(decoded.auto_save);
        assert_eq!(decoded.font, FontChoice::Menlo);
        assert_eq!(decoded.font_size, 16);
        assert_eq!(decoded.recent_files.len(), 2);
    }
}
