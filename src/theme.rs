use eframe::egui::{self, Color32, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    WarmPaper,
    Nord,
    SolarizedDark,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub canvas_bg: Color32,
    pub chrome_bg: Color32,
    pub tab_inactive_bg: Color32,
    pub popup_bg: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub selection_bg: Color32,
    pub hover_bg: Color32,
}

impl Theme {
    pub const ALL: [Theme; 5] = [
        Theme::Light,
        Theme::Dark,
        Theme::WarmPaper,
        Theme::Nord,
        Theme::SolarizedDark,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "light" | "classic" => Some(Self::Light),
            "dark" | "refined" => Some(Self::Dark),
            "warm" | "paper" | "warmpaper" | "sepia" => Some(Self::WarmPaper),
            "nord" => Some(Self::Nord),
            "solarized" | "solarized-dark" | "solarizeddark" => Some(Self::SolarizedDark),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Light => "Classic Light",
            Theme::Dark => "Refined Dark",
            Theme::WarmPaper => "Warm Paper",
            Theme::Nord => "Nord",
            Theme::SolarizedDark => "Solarized Dark",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            Theme::Light => Palette {
                is_dark: false,
                canvas_bg: Color32::from_rgb(255, 255, 255),
                chrome_bg: Color32::from_rgb(245, 247, 250),
                tab_inactive_bg: Color32::from_rgb(236, 239, 244),
                popup_bg: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgb(223, 227, 232),
                text: Color32::from_rgb(31, 35, 40),
                text_muted: Color32::from_rgb(101, 109, 118),
                accent: Color32::from_rgb(9, 105, 218),
                selection_bg: Color32::from_rgba_unmultiplied(9, 105, 218, 52),
                hover_bg: Color32::from_rgb(230, 235, 241),
            },
            Theme::Dark => Palette {
                is_dark: true,
                canvas_bg: Color32::from_rgb(30, 30, 30),
                chrome_bg: Color32::from_rgb(37, 37, 38),
                tab_inactive_bg: Color32::from_rgb(45, 45, 48),
                popup_bg: Color32::from_rgb(42, 42, 44),
                border: Color32::from_rgb(56, 56, 58),
                text: Color32::from_rgb(232, 232, 232),
                text_muted: Color32::from_rgb(148, 148, 152),
                accent: Color32::from_rgb(56, 168, 255),
                selection_bg: Color32::from_rgba_unmultiplied(56, 168, 255, 68),
                hover_bg: Color32::from_rgb(54, 54, 58),
            },
            Theme::WarmPaper => Palette {
                is_dark: false,
                canvas_bg: Color32::from_rgb(250, 246, 238),
                chrome_bg: Color32::from_rgb(242, 236, 224),
                tab_inactive_bg: Color32::from_rgb(233, 225, 210),
                popup_bg: Color32::from_rgb(252, 249, 242),
                border: Color32::from_rgb(224, 215, 198),
                text: Color32::from_rgb(44, 40, 34),
                text_muted: Color32::from_rgb(120, 111, 96),
                accent: Color32::from_rgb(154, 103, 0),
                selection_bg: Color32::from_rgba_unmultiplied(154, 103, 0, 48),
                hover_bg: Color32::from_rgb(230, 221, 204),
            },
            Theme::Nord => Palette {
                is_dark: true,
                canvas_bg: Color32::from_rgb(46, 52, 64),
                chrome_bg: Color32::from_rgb(39, 44, 54),
                tab_inactive_bg: Color32::from_rgb(53, 60, 74),
                popup_bg: Color32::from_rgb(53, 60, 74),
                border: Color32::from_rgb(67, 76, 94),
                text: Color32::from_rgb(236, 239, 244),
                text_muted: Color32::from_rgb(152, 163, 181),
                accent: Color32::from_rgb(136, 192, 208),
                selection_bg: Color32::from_rgba_unmultiplied(136, 192, 208, 64),
                hover_bg: Color32::from_rgb(67, 76, 94),
            },
            Theme::SolarizedDark => Palette {
                is_dark: true,
                canvas_bg: Color32::from_rgb(0, 43, 54),
                chrome_bg: Color32::from_rgb(7, 54, 66),
                tab_inactive_bg: Color32::from_rgb(12, 64, 78),
                popup_bg: Color32::from_rgb(10, 62, 75),
                border: Color32::from_rgb(20, 74, 88),
                text: Color32::from_rgb(176, 192, 192),
                text_muted: Color32::from_rgb(101, 123, 131),
                accent: Color32::from_rgb(38, 139, 210),
                selection_bg: Color32::from_rgba_unmultiplied(38, 139, 210, 72),
                hover_bg: Color32::from_rgb(16, 72, 86),
            },
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = if p.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        visuals.panel_fill = p.canvas_bg;
        visuals.window_fill = p.popup_bg;
        visuals.extreme_bg_color = p.canvas_bg;
        visuals.faint_bg_color = p.chrome_bg;
        visuals.override_text_color = Some(p.text);

        visuals.selection.bg_fill = p.selection_bg;
        visuals.selection.stroke = Stroke::new(1.5, p.accent);

        visuals.window_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.noninteractive.bg_fill = p.chrome_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);

        visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);

        visuals.widgets.hovered.bg_fill = p.hover_bg;
        visuals.widgets.hovered.weak_bg_fill = p.hover_bg;
        visuals.widgets.hovered.bg_stroke = Stroke::NONE;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);

        visuals.widgets.active.bg_fill = p.hover_bg;
        visuals.widgets.active.weak_bg_fill = p.hover_bg;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text);

        visuals.widgets.open.bg_fill = p.hover_bg;
        visuals.widgets.open.weak_bg_fill = p.hover_bg;
        visuals.widgets.open.bg_stroke = Stroke::NONE;
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text);

        ctx.set_visuals(visuals);
    }

    pub fn toggle_light_dark(self) -> Self {
        if self.palette().is_dark {
            Theme::Light
        } else {
            Theme::Dark
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_apply_and_parse_cleanly() {
        let ctx = egui::Context::default();
        for theme in Theme::ALL {
            theme.apply(&ctx);
            assert!(!theme.label().is_empty());
        }
        assert_eq!(Theme::from_name("nord"), Some(Theme::Nord));
        assert_eq!(Theme::from_name("paper"), Some(Theme::WarmPaper));
        assert_eq!(Theme::Dark.toggle_light_dark(), Theme::Light);
        assert_eq!(Theme::Light.toggle_light_dark(), Theme::Dark);
    }
}
