mod app;
mod document;
mod theme;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, ViewportBuilder};

use crate::app::NotepadApp;

fn main() -> eframe::Result<()> {
    let initial_file = std::env::args().nth(1).map(PathBuf::from);

    let initial_title = initial_file
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| format!("{} — Notepad_Mac", n.to_string_lossy()))
        .unwrap_or_else(|| "Untitled — Notepad_Mac".to_owned());

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(initial_title)
            .with_inner_size([840.0, 580.0])
            .with_min_inner_size([420.0, 280.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Notepad_Mac",
        options,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            Ok(Box::new(NotepadApp::new(initial_file)))
        }),
    )
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Load native macOS SF Mono for crisp Retina monospace editing, falling back cleanly if unavailable.
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNSMono.ttf") {
        fonts.font_data.insert(
            "sf_mono".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "sf_mono".to_owned());
    }

    // Load native macOS SF Compact for crisp UI labels and proportional mode.
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFCompact.ttf") {
        fonts.font_data.insert(
            "sf_compact".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "sf_compact".to_owned());
    }

    ctx.set_fonts(fonts);
}
