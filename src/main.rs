mod app;
mod config;
mod document;
mod macos_open;
mod theme;

use std::path::PathBuf;

use eframe::egui::ViewportBuilder;

use crate::app::{NotepadApp, ScreenshotSpec};
use crate::config::{AppConfig, FontManager};
use crate::theme::Theme;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon_256.png");

fn main() -> eframe::Result<()> {
    // Register native macOS Finder "Open With" / double-click Apple Event handler early.
    macos_open::install();

    let (initial_file, screenshot_spec) = parse_args();
    let cfg = AppConfig::load();

    let initial_title = initial_file
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| format!("{} — Notepad_Mac", n.to_string_lossy()))
        .unwrap_or_else(|| "Notepad_Mac".to_owned());

    let (w, h) = if screenshot_spec.is_some() {
        (920.0, 600.0)
    } else {
        (cfg.window_width.max(420.0), cfg.window_height.max(280.0))
    };

    let mut viewport = ViewportBuilder::default()
        .with_title(initial_title)
        .with_inner_size([w, h])
        .with_min_inner_size([420.0, 280.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(APP_ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Notepad_Mac",
        options,
        Box::new(move |cc| {
            macos_open::set_context(cc.egui_ctx.clone());
            let font_mgr = FontManager::new(cfg.font, &cc.egui_ctx);
            Ok(Box::new(NotepadApp::new(
                initial_file,
                screenshot_spec,
                font_mgr,
            )))
        }),
    )
}

fn parse_args() -> (Option<PathBuf>, Option<ScreenshotSpec>) {
    let mut args = std::env::args().skip(1);
    let mut initial_file: Option<PathBuf> = None;
    let mut screenshot_path: Option<PathBuf> = None;
    let mut theme: Option<Theme> = None;
    let mut demo: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => {
                screenshot_path = args.next().map(PathBuf::from);
            }
            "--theme" => {
                if let Some(t) = args.next() {
                    theme = Theme::from_name(&t);
                }
            }
            "--demo" => {
                demo = args.next();
            }
            _ if !arg.starts_with('-') && initial_file.is_none() => {
                initial_file = Some(PathBuf::from(arg));
            }
            _ => {}
        }
    }

    let spec = screenshot_path.map(|output_path| ScreenshotSpec {
        output_path,
        theme,
        demo,
    });

    (initial_file, spec)
}
