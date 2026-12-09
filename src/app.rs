use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Button, CentralPanel, FontFamily, FontId, Frame, Id, Key, Layout, Margin,
    MenuBar, Modal, Modifiers, Panel, RichText, ScrollArea, Stroke, TextEdit, Vec2,
    ViewportCommand,
};

use crate::document::{Document, line_col_at_char_idx};
use crate::theme::Theme;

const BASE_FONT_SIZE: f32 = 14.0;
const MIN_ZOOM: u16 = 70;
const MAX_ZOOM: u16 = 250;
const ZOOM_STEP: u16 = 10;

#[derive(Debug, Clone)]
enum PendingAction {
    New,
    OpenDialog,
    OpenPath(PathBuf),
    Close,
}

pub struct NotepadApp {
    doc: Document,
    theme: Theme,
    theme_applied: bool,
    word_wrap: bool,
    show_status_bar: bool,
    monospace: bool,
    zoom_percent: u16,
    cursor_char_idx: usize,
    cursor_line: usize,
    cursor_col: usize,
    needs_focus: bool,
    pending_action: Option<PendingAction>,
    allow_close: bool,
    last_title: String,
    notice: Option<(String, Instant)>,
}

impl NotepadApp {
    pub fn new(initial_file: Option<PathBuf>) -> Self {
        let mut notice = None;
        let doc = match initial_file {
            Some(path) => match Document::open(path.clone()) {
                Ok(d) => d,
                Err(err) => {
                    notice = Some((
                        format!("Could not open {}: {err}", path.display()),
                        Instant::now(),
                    ));
                    Document::new()
                }
            },
            None => Document::new(),
        };

        Self {
            doc,
            theme: Theme::Dark,
            theme_applied: false,
            word_wrap: true,
            show_status_bar: true,
            monospace: true,
            zoom_percent: 100,
            cursor_char_idx: 0,
            cursor_line: 1,
            cursor_col: 1,
            needs_focus: true,
            pending_action: None,
            allow_close: false,
            last_title: String::new(),
            notice,
        }
    }

    fn set_notice(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }

    fn sync_window_title(&mut self, ctx: &egui::Context) {
        let title = self.doc.window_title();
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, theme: Theme) {
        self.theme = theme;
        self.theme.apply(ctx);
        self.theme_applied = true;
    }

    fn request_action(&mut self, ctx: &egui::Context, action: PendingAction) {
        if self.doc.is_dirty() {
            self.pending_action = Some(action);
        } else {
            self.execute_action(ctx, action);
        }
    }

    fn execute_action(&mut self, ctx: &egui::Context, action: PendingAction) {
        match action {
            PendingAction::New => {
                self.doc = Document::new();
                self.cursor_char_idx = 0;
                self.cursor_line = 1;
                self.cursor_col = 1;
                self.needs_focus = true;
            }
            PendingAction::OpenDialog => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Open File")
                    .pick_file()
                {
                    self.open_path(path);
                }
            }
            PendingAction::OpenPath(path) => {
                self.open_path(path);
            }
            PendingAction::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        match Document::open(path) {
            Ok(doc) => {
                self.doc = doc;
                self.cursor_char_idx = 0;
                self.cursor_line = 1;
                self.cursor_col = 1;
                self.needs_focus = true;
                self.set_notice("Opened");
            }
            Err(err) => {
                self.set_notice(format!("Open failed: {err}"));
            }
        }
    }

    /// Saves the document. Returns `true` if saved, `false` if cancelled or failed.
    fn save(&mut self) -> bool {
        if self.doc.path.is_some() {
            match self.doc.save() {
                Ok(()) => {
                    self.set_notice("Saved");
                    true
                }
                Err(err) => {
                    self.set_notice(format!("Save failed: {err}"));
                    false
                }
            }
        } else {
            self.save_as()
        }
    }

    fn save_as(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new().set_title("Save File");
        if let Some(path) = &self.doc.path {
            if let Some(parent) = path.parent() {
                dialog = dialog.set_directory(parent);
            }
            if let Some(name) = path.file_name() {
                dialog = dialog.set_file_name(name.to_string_lossy());
            }
        } else {
            dialog = dialog.set_file_name("Untitled.txt");
        }

        let Some(path) = dialog.save_file() else {
            return false;
        };

        match self.doc.save_as(path) {
            Ok(()) => {
                self.set_notice("Saved");
                true
            }
            Err(err) => {
                self.set_notice(format!("Save failed: {err}"));
                false
            }
        }
    }

    fn insert_time_date(&mut self) {
        let stamp = current_timestamp();
        let byte_idx = self
            .doc
            .text
            .char_indices()
            .nth(self.cursor_char_idx)
            .map(|(idx, _)| idx)
            .unwrap_or(self.doc.text.len());
        self.doc.text.insert_str(byte_idx, &stamp);
        self.cursor_char_idx += stamp.chars().count();
        self.doc.sync_dirty();
        let (line, col) = line_col_at_char_idx(&self.doc.text, self.cursor_char_idx);
        self.cursor_line = line;
        self.cursor_col = col;
    }

    fn zoom_in(&mut self) {
        self.zoom_percent = (self.zoom_percent + ZOOM_STEP).min(MAX_ZOOM);
    }

    fn zoom_out(&mut self) {
        self.zoom_percent = self.zoom_percent.saturating_sub(ZOOM_STEP).max(MIN_ZOOM);
    }

    fn zoom_reset(&mut self) {
        self.zoom_percent = 100;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending_action.is_some() {
            return;
        }

        let mut action: Option<PendingAction> = None;
        let mut do_save = false;
        let mut do_save_as = false;
        let mut do_zoom_in = false;
        let mut do_zoom_out = false;
        let mut do_zoom_reset = false;
        let mut do_toggle_wrap = false;
        let mut do_toggle_status = false;
        let mut do_time_date = false;

        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
                do_save_as = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::S) {
                do_save = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::N) {
                action = Some(PendingAction::New);
            } else if i.consume_key(Modifiers::COMMAND, Key::O) {
                action = Some(PendingAction::OpenDialog);
            } else if i.consume_key(Modifiers::COMMAND, Key::W)
                || i.consume_key(Modifiers::COMMAND, Key::Q)
            {
                action = Some(PendingAction::Close);
            } else if i.consume_key(Modifiers::COMMAND, Key::Plus)
                || i.consume_key(Modifiers::COMMAND, Key::Equals)
            {
                do_zoom_in = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                do_zoom_out = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                do_zoom_reset = true;
            } else if i.consume_key(Modifiers::ALT, Key::Z) {
                do_toggle_wrap = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Slash) {
                do_toggle_status = true;
            } else if i.consume_key(Modifiers::NONE, Key::F5) {
                do_time_date = true;
            }
        });

        if do_save_as {
            self.save_as();
        } else if do_save {
            self.save();
        } else if let Some(act) = action {
            self.request_action(ctx, act);
        } else if do_zoom_in {
            self.zoom_in();
        } else if do_zoom_out {
            self.zoom_out();
        } else if do_zoom_reset {
            self.zoom_reset();
        } else if do_toggle_wrap {
            self.word_wrap = !self.word_wrap;
        } else if do_toggle_status {
            self.show_status_bar = !self.show_status_bar;
        } else if do_time_date {
            self.insert_time_date();
        }
    }

    fn handle_window_events(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.doc.is_dirty()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending_action = Some(PendingAction::Close);
        }

        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .map(|f| f.path().to_path_buf())
        });
        if let Some(path) = dropped {
            self.request_action(ctx, PendingAction::OpenPath(path));
        }
    }

    fn render_menu_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.theme.palette();
        let ctx = ui.ctx().clone();

        let bar_frame = Frame::NONE
            .fill(p.chrome_bg)
            .inner_margin(Margin::symmetric(10, 4))
            .stroke(Stroke::new(1.0, p.border));

        Panel::top("menu_bar")
            .exact_size(30.0)
            .frame(bar_frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    MenuBar::new().ui(ui, |ui| {
                        ui.menu_button("File", |ui| {
                            if menu_item(ui, "New", "⌘N") {
                                ui.close();
                                self.request_action(&ctx, PendingAction::New);
                            }
                            if menu_item(ui, "Open…", "⌘O") {
                                ui.close();
                                self.request_action(&ctx, PendingAction::OpenDialog);
                            }
                            ui.separator();
                            if menu_item(ui, "Save", "⌘S") {
                                ui.close();
                                self.save();
                            }
                            if menu_item(ui, "Save As…", "⇧⌘S") {
                                ui.close();
                                self.save_as();
                            }
                            ui.separator();
                            if menu_item(ui, "Close", "⌘W") {
                                ui.close();
                                self.request_action(&ctx, PendingAction::Close);
                            }
                        });

                        ui.menu_button("Edit", |ui| {
                            if menu_item(ui, "Time / Date", "F5") {
                                ui.close();
                                self.insert_time_date();
                            }
                        });

                        ui.menu_button("View", |ui| {
                            if menu_toggle(ui, "Word Wrap", "⌥Z", self.word_wrap) {
                                ui.close();
                                self.word_wrap = !self.word_wrap;
                            }
                            if menu_toggle(ui, "Status Bar", "⌘/", self.show_status_bar) {
                                ui.close();
                                self.show_status_bar = !self.show_status_bar;
                            }
                            if menu_toggle(ui, "Monospace Font", "", self.monospace) {
                                ui.close();
                                self.monospace = !self.monospace;
                            }
                            ui.separator();
                            if menu_item(ui, "Zoom In", "⌘+") {
                                ui.close();
                                self.zoom_in();
                            }
                            if menu_item(ui, "Zoom Out", "⌘-") {
                                ui.close();
                                self.zoom_out();
                            }
                            if menu_item(ui, "Restore Default Zoom", "⌘0") {
                                ui.close();
                                self.zoom_reset();
                            }
                        });

                        ui.menu_button("Theme", |ui| {
                            for theme in Theme::ALL {
                                if menu_toggle(ui, theme.label(), "", self.theme == theme) {
                                    ui.close();
                                    self.set_theme(&ctx, theme);
                                }
                            }
                        });
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let toggle_label = if p.is_dark { "Light" } else { "Dark" };
                        let btn = Button::new(
                            RichText::new(toggle_label)
                                .size(11.5)
                                .color(p.text_muted),
                        )
                        .frame(true)
                        .corner_radius(4.0);

                        if ui
                            .add(btn)
                            .on_hover_text("Quick switch Light / Dark")
                            .clicked()
                        {
                            self.set_theme(&ctx, self.theme.toggle_light_dark());
                        }
                    });
                });
            });
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui) {
        if !self.show_status_bar {
            return;
        }

        let p = self.theme.palette();
        let active_notice = self.notice.as_ref().and_then(|(msg, ts)| {
            let elapsed = ts.elapsed();
            let ttl = Duration::from_secs(3);
            if elapsed < ttl {
                ui.ctx().request_repaint_after(ttl - elapsed);
                Some(msg.clone())
            } else {
                None
            }
        });
        if active_notice.is_none() {
            self.notice = None;
        }

        let bar_frame = Frame::NONE
            .fill(p.chrome_bg)
            .inner_margin(Margin::symmetric(12, 3))
            .stroke(Stroke::new(1.0, p.border));

        Panel::bottom("status_bar")
            .exact_size(24.0)
            .frame(bar_frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let muted = |s: String| RichText::new(s).size(11.5).color(p.text_muted);
                    let lines = self.doc.line_count();
                    let line_word = if lines == 1 { "line" } else { "lines" };

                    ui.label(muted(format!(
                        "Ln {}, Col {}",
                        self.cursor_line, self.cursor_col
                    )));
                    ui.label(muted("·".to_owned()));
                    ui.label(muted(format!("{lines} {line_word}")));
                    ui.label(muted("·".to_owned()));
                    ui.label(muted(format!("{} chars", self.doc.char_count())));

                    if let Some(msg) = active_notice {
                        ui.label(muted("·".to_owned()));
                        ui.label(RichText::new(msg).size(11.5).color(p.accent));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(muted(self.doc.encoding_label().to_owned()));
                        ui.label(muted("·".to_owned()));
                        ui.label(muted(self.doc.line_ending.label().to_owned()));
                        ui.label(muted("·".to_owned()));
                        ui.label(muted(format!("{}%", self.zoom_percent)));
                    });
                });
            });
    }

    fn render_editor(&mut self, ui: &mut egui::Ui) {
        let p = self.theme.palette();
        let editor_frame = Frame::NONE
            .fill(p.canvas_bg)
            .inner_margin(Margin::symmetric(16, 12));

        CentralPanel::default()
            .frame(editor_frame)
            .show(ui, |ui| {
                let avail = ui.available_size();
                let font_size = BASE_FONT_SIZE * (self.zoom_percent as f32 / 100.0);
                let family = if self.monospace {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                };

                let scroll = if self.word_wrap {
                    ScrollArea::vertical()
                } else {
                    ScrollArea::both()
                };

                scroll
                    .id_salt("editor_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut edit = TextEdit::multiline(&mut self.doc.text)
                            .id_salt("main_editor")
                            .frame(Frame::NONE)
                            .font(FontId::new(font_size, family))
                            .text_color(p.text)
                            .lock_focus(true)
                            .min_size(avail);

                        edit = if self.word_wrap {
                            edit.desired_width(avail.x)
                        } else {
                            edit.desired_width(f32::INFINITY)
                        };

                        let output = edit.show(ui);

                        if self.needs_focus {
                            output.response.request_focus();
                            self.needs_focus = false;
                        }

                        if output.response.changed() {
                            self.doc.sync_dirty();
                        }

                        if let Some(range) = output.cursor_range {
                            let idx: usize = range.primary.index.into();
                            if idx != self.cursor_char_idx || output.response.changed() {
                                self.cursor_char_idx = idx;
                                let (line, col) = line_col_at_char_idx(&self.doc.text, idx);
                                self.cursor_line = line;
                                self.cursor_col = col;
                            }
                        }
                    });
            });
    }

    fn render_unsaved_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_action.clone() else {
            return;
        };

        let p = self.theme.palette();
        let modal = Modal::new(Id::unique("unsaved_changes_modal")).show(ctx, |ui| {
            ui.set_min_width(340.0);
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Save changes to \"{}\"?",
                    self.doc.display_name()
                ))
                .size(15.0)
                .strong()
                .color(p.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Your changes will be lost if you don't save them.")
                    .size(12.5)
                    .color(p.text_muted),
            );
            ui.add_space(16.0);

            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let save_btn = Button::new(RichText::new("Save").color(Color32::WHITE))
                        .fill(p.accent)
                        .min_size(Vec2::new(78.0, 28.0));

                    if ui.add(save_btn).clicked() && self.save() {
                        self.pending_action = None;
                        self.execute_action(ctx, pending.clone());
                    }

                    let discard_btn =
                        Button::new("Don't Save").min_size(Vec2::new(88.0, 28.0));
                    if ui.add(discard_btn).clicked() {
                        self.pending_action = None;
                        self.execute_action(ctx, pending.clone());
                    }

                    let cancel_btn = Button::new("Cancel").min_size(Vec2::new(72.0, 28.0));
                    if ui.add(cancel_btn).clicked() {
                        self.pending_action = None;
                    }
                });
            });
        });

        if modal.should_close() {
            self.pending_action = None;
        }
    }
}

impl eframe::App for NotepadApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if !self.theme_applied {
            self.theme.apply(&ctx);
            self.theme_applied = true;
        }

        self.handle_window_events(&ctx);
        self.handle_shortcuts(&ctx);
        self.sync_window_title(&ctx);

        self.render_menu_bar(ui);
        self.render_status_bar(ui);
        self.render_editor(ui);
        self.render_unsaved_modal(&ctx);
    }
}

use eframe::egui::Color32;

fn menu_item(ui: &mut egui::Ui, label: &str, shortcut: &str) -> bool {
    let btn = if shortcut.is_empty() {
        Button::new(label)
    } else {
        Button::new(label).shortcut_text(shortcut)
    };
    ui.add(btn).clicked()
}

fn menu_toggle(ui: &mut egui::Ui, label: &str, shortcut: &str, checked: bool) -> bool {
    let prefix = if checked { "✓  " } else { "     " };
    let text = format!("{prefix}{label}");
    menu_item(ui, &text, shortcut)
}

fn current_timestamp() -> String {
    Command::new("/bin/date")
        .arg("+%H:%M %Y-%m-%d")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "00:00".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_clamps_within_bounds() {
        let mut app = NotepadApp::new(None);
        assert_eq!(app.zoom_percent, 100);
        for _ in 0..30 {
            app.zoom_in();
        }
        assert_eq!(app.zoom_percent, MAX_ZOOM);
        for _ in 0..30 {
            app.zoom_out();
        }
        assert_eq!(app.zoom_percent, MIN_ZOOM);
        app.zoom_reset();
        assert_eq!(app.zoom_percent, 100);
    }

    #[test]
    fn insert_time_date_marks_document_dirty_and_advances_cursor() {
        let mut app = NotepadApp::new(None);
        assert!(!app.doc.is_dirty());
        app.insert_time_date();
        assert!(app.doc.is_dirty());
        assert!(!app.doc.text.is_empty());
        assert!(app.cursor_col > 1);
    }
}
