use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, ColorImage, CornerRadius, FontId, Frame, Id, Key,
    Layout, Margin, MenuBar, Modal, Modifiers, Panel, RichText, ScreenshotCallback, ScrollArea,
    Stroke, TextEdit, Vec2, ViewportCommand, WindowLevel,
    text::{CCursor, CCursorRange},
};

use crate::config::{AppConfig, FontChoice, FontManager, MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::document::{
    Document, FindMatch, char_idx_at_line, char_to_byte_idx, find_matches, line_col_at_char_idx,
    replace_all, replace_match,
};
use crate::macos_open;
use crate::theme::Theme;

const MIN_ZOOM: u16 = 70;
const MAX_ZOOM: u16 = 250;
const ZOOM_STEP: u16 = 10;
const AUTO_SAVE_DELAY: Duration = Duration::from_millis(1500);
const RESIZE_SAVE_DELAY: Duration = Duration::from_millis(450);

#[derive(Debug, Clone)]
pub struct ScreenshotSpec {
    pub output_path: PathBuf,
    pub theme: Option<Theme>,
    pub demo: Option<String>,
}

#[derive(Debug, Clone)]
enum PendingClose {
    Tab(usize),
    Window,
}

#[derive(Debug, Clone, Copy)]
enum EditAction {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

struct Tab {
    id: u64,
    doc: Document,
    cursor_char_idx: usize,
    cursor_line: usize,
    cursor_col: usize,
    pending_selection: Option<(usize, usize)>,
    last_edit_at: Option<Instant>,
}

impl Tab {
    fn new(id: u64, doc: Document) -> Self {
        Self {
            id,
            doc,
            cursor_char_idx: 0,
            cursor_line: 1,
            cursor_col: 1,
            pending_selection: None,
            last_edit_at: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FindCacheKey {
    tab_id: u64,
    doc_revision: u64,
    query: String,
    case_sensitive: bool,
}

#[derive(Default)]
struct FindState {
    open: bool,
    show_replace: bool,
    query: String,
    replacement: String,
    case_sensitive: bool,
    current_match: usize,
    focus_input: bool,
    cache_key: Option<FindCacheKey>,
    cached_matches: Vec<FindMatch>,
}

pub struct NotepadApp {
    config: AppConfig,
    font_mgr: FontManager,
    tabs: Vec<Tab>,
    active_tab: usize,
    next_tab_id: u64,

    theme_applied: bool,
    window_level_applied: bool,
    needs_editor_focus: bool,
    allow_close: bool,
    last_title: String,
    last_window_size: Option<(f32, f32)>,
    resize_dirty_at: Option<Instant>,

    find: FindState,
    goto_open: bool,
    goto_input: String,
    goto_focus: bool,

    settings_open: bool,
    pending_close: Option<PendingClose>,
    pending_edit_action: Option<EditAction>,
    notice: Option<(String, Instant)>,

    screenshot_spec: Option<ScreenshotSpec>,
    screenshot_frames: u8,
    screenshot_requested: bool,
}

impl NotepadApp {
    pub fn new(
        initial_file: Option<PathBuf>,
        screenshot_spec: Option<ScreenshotSpec>,
        font_mgr: FontManager,
    ) -> Self {
        let mut config = AppConfig::load();
        let mut notice = None;
        let mut tabs = Vec::new();
        let mut next_tab_id = 1u64;

        if let Some(spec) = &screenshot_spec {
            if let Some(t) = spec.theme {
                config.theme = t;
            }
            config.always_on_top = false;
            config.tabs_enabled = false;
        }

        let first_doc = match initial_file {
            Some(path) => match Document::open(path.clone()) {
                Ok(d) => {
                    if screenshot_spec.is_none() {
                        config.record_recent(path);
                        config.save();
                    }
                    d
                }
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

        tabs.push(Tab::new(next_tab_id, first_doc));
        next_tab_id += 1;

        let mut app = Self {
            config,
            font_mgr,
            tabs,
            active_tab: 0,
            next_tab_id,
            theme_applied: false,
            window_level_applied: false,
            needs_editor_focus: true,
            allow_close: false,
            last_title: String::new(),
            last_window_size: None,
            resize_dirty_at: None,
            find: FindState::default(),
            goto_open: false,
            goto_input: String::new(),
            goto_focus: false,
            settings_open: false,
            pending_close: None,
            pending_edit_action: None,
            notice,
            screenshot_spec: screenshot_spec.clone(),
            screenshot_frames: 0,
            screenshot_requested: false,
        };

        if let Some(spec) = screenshot_spec
            && let Some(demo) = spec.demo
        {
            app.populate_demo_state(&demo);
        }

        app
    }

    fn populate_demo_state(&mut self, mode: &str) {
        self.tabs.clear();

        let mut notes = Document::new();
        notes.path = Some(PathBuf::from("notes.txt"));
        notes.text = "\
Notepad_Mac — Quick Notes\n\
=========================\n\n\
Just launch, type, and optionally save.\n\n\
Highlights:\n\
  • Full separate windows by default (Cmd+N)\n\
  • Optional Tabbed Mode & Auto-Save in Settings (Cmd+,)\n\
  • Inline Find & Replace (Cmd+F / Option+Cmd+F) + Go To Line (Cmd+L)\n\
  • 5 themes, 7 native macOS fonts, Open Recent, Finder Open-With\n\
  • Word Wrap (Option+Z), Zoom (Cmd+/Cmd-), Always on Top\n"
            .to_owned();
        notes.sync_dirty();
        let mut tab1 = Tab::new(self.next_tab_id, notes);
        tab1.cursor_line = 7;
        tab1.cursor_col = 44;
        self.next_tab_id += 1;
        self.tabs.push(tab1);
        self.active_tab = 0;

        match mode {
            "find" => {
                self.config.tabs_enabled = true;
                let mut scratch = Document::new();
                scratch.text = "Scratchpad ideas:\n- Meeting notes at 14:30\n".to_owned();
                scratch.sync_dirty();
                self.tabs.push(Tab::new(self.next_tab_id, scratch));
                self.next_tab_id += 1;

                let mut snippets = Document::new();
                snippets.path = Some(PathBuf::from("snippets.txt"));
                snippets.text = "curl -s https://api.github.com/zen\n".to_owned();
                self.tabs.push(Tab::new(self.next_tab_id, snippets));
                self.next_tab_id += 1;

                self.find.open = true;
                self.find.show_replace = true;
                self.find.query = "Cmd".to_owned();
                self.find.replacement = "⌘".to_owned();
                self.focus_first_match();
            }
            "settings" => {
                self.settings_open = true;
            }
            _ => {}
        }
    }

    fn current_tab(&self) -> &Tab {
        &self.tabs[self.active_tab]
    }

    fn current_tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active_tab]
    }

    fn set_notice(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()));
    }

    fn persist_config(&self) {
        if self.screenshot_spec.is_none() {
            self.config.save();
        }
    }

    fn sync_window_title(&mut self, ctx: &egui::Context) {
        let title = self.current_tab().doc.window_title();
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, theme: Theme) {
        self.config.theme = theme;
        theme.apply(ctx);
        self.theme_applied = true;
        self.persist_config();
    }

    fn set_font(&mut self, ctx: &egui::Context, font: FontChoice) {
        self.config.font = font;
        self.font_mgr.ensure_loaded(font, ctx);
        self.persist_config();
    }

    fn apply_window_level(&mut self, ctx: &egui::Context) {
        let level = if self.config.always_on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        self.window_level_applied = true;
    }

    fn new_tab(&mut self, doc: Document) {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(Tab::new(id, doc));
        self.active_tab = self.tabs.len() - 1;
        self.needs_editor_focus = true;
    }

    fn open_in_tab(&mut self, path: PathBuf) {
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|t| t.doc.path.as_ref() == Some(&path))
        {
            self.active_tab = existing;
            self.needs_editor_focus = true;
            return;
        }

        if self.current_tab().doc.is_blank_untitled() {
            match Document::open(path.clone()) {
                Ok(doc) => {
                    let id = self.current_tab().id;
                    self.tabs[self.active_tab] = Tab::new(id, doc);
                    self.needs_editor_focus = true;
                    self.config.record_recent(path);
                    self.persist_config();
                    self.set_notice("Opened");
                }
                Err(err) => {
                    self.set_notice(format!("Open failed: {err}"));
                }
            }
        } else if self.config.tabs_enabled {
            match Document::open(path.clone()) {
                Ok(doc) => {
                    self.new_tab(doc);
                    self.config.record_recent(path);
                    self.persist_config();
                    self.set_notice("Opened");
                }
                Err(err) => {
                    self.set_notice(format!("Open failed: {err}"));
                }
            }
        } else {
            self.spawn_new_window(Some(&path));
        }
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().set_title("Open File").pick_file() {
            self.open_in_tab(path);
        }
    }

    fn spawn_new_window(&mut self, file: Option<&Path>) {
        let result = std::env::current_exe().and_then(|exe| {
            let mut cmd = Command::new(exe);
            if let Some(path) = file {
                cmd.arg(path);
            }
            cmd.spawn().map(|_| ())
        });
        if let Err(err) = result {
            self.set_notice(format!("New window failed: {err}"));
        }
    }

    fn save_tab(&mut self, idx: usize) -> bool {
        if let Some(path) = self.tabs[idx].doc.path.clone() {
            match self.tabs[idx].doc.save() {
                Ok(()) => {
                    self.tabs[idx].last_edit_at = None;
                    self.config.record_recent(path);
                    self.persist_config();
                    self.set_notice("Saved");
                    true
                }
                Err(err) => {
                    self.set_notice(format!("Save failed: {err}"));
                    false
                }
            }
        } else {
            self.save_tab_as(idx)
        }
    }

    fn save_tab_as(&mut self, idx: usize) -> bool {
        let mut dialog = rfd::FileDialog::new().set_title("Save File");
        if let Some(path) = &self.tabs[idx].doc.path {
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

        match self.tabs[idx].doc.save_as(path.clone()) {
            Ok(()) => {
                self.tabs[idx].last_edit_at = None;
                self.config.record_recent(path);
                self.persist_config();
                self.set_notice("Saved");
                true
            }
            Err(err) => {
                self.set_notice(format!("Save failed: {err}"));
                false
            }
        }
    }

    fn tick_auto_save(&mut self, ctx: &egui::Context) {
        if !self.config.auto_save || self.screenshot_spec.is_some() {
            return;
        }

        let mut next_wakeup: Option<Duration> = None;
        let mut saved_any = false;

        for tab in &mut self.tabs {
            if !tab.doc.is_dirty() || tab.doc.path.is_none() {
                tab.last_edit_at = None;
                continue;
            }
            let Some(edited_at) = tab.last_edit_at else {
                continue;
            };
            let elapsed = edited_at.elapsed();
            if elapsed >= AUTO_SAVE_DELAY {
                if tab.doc.save().is_ok() {
                    tab.last_edit_at = None;
                    saved_any = true;
                }
            } else {
                let rem = AUTO_SAVE_DELAY - elapsed;
                next_wakeup = Some(match next_wakeup {
                    Some(prev) => prev.min(rem),
                    None => rem,
                });
            }
        }

        if let Some(rem) = next_wakeup {
            ctx.request_repaint_after(rem);
        }
        if saved_any {
            self.set_notice("Auto-saved");
        }
    }

    fn request_close_tab(&mut self, ctx: &egui::Context, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if !self.tabs[idx].doc.is_dirty() {
            self.remove_tab(ctx, idx);
            return;
        }
        self.active_tab = idx;
        self.pending_close = Some(PendingClose::Tab(idx));
    }

    fn request_close_window(&mut self, ctx: &egui::Context) {
        let has_dirty = self.tabs.iter().any(|t| t.doc.is_dirty());
        if !has_dirty {
            self.flush_resize_save();
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.pending_close = Some(PendingClose::Window);
    }

    fn remove_tab(&mut self, ctx: &egui::Context, idx: usize) {
        if self.tabs.len() <= 1 {
            self.flush_resize_save();
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.needs_editor_focus = true;
    }

    fn mark_active_tab_edited(&mut self) {
        let tab = self.current_tab_mut();
        tab.doc.sync_dirty();
        if tab.doc.is_dirty() && tab.doc.path.is_some() {
            tab.last_edit_at = Some(Instant::now());
        } else {
            tab.last_edit_at = None;
        }
    }

    fn insert_time_date(&mut self) {
        let stamp = current_timestamp();
        let tab = self.current_tab_mut();
        let byte_idx = char_to_byte_idx(&tab.doc.text, tab.cursor_char_idx);
        tab.doc.text.insert_str(byte_idx, &stamp);
        tab.cursor_char_idx += stamp.chars().count();
        let (line, col) = line_col_at_char_idx(&tab.doc.text, tab.cursor_char_idx);
        tab.cursor_line = line;
        tab.cursor_col = col;
        tab.pending_selection = Some((tab.cursor_char_idx, tab.cursor_char_idx));
        self.mark_active_tab_edited();
    }

    fn zoom_in(&mut self) {
        self.config.zoom_percent = (self.config.zoom_percent + ZOOM_STEP).min(MAX_ZOOM);
        self.persist_config();
    }

    fn zoom_out(&mut self) {
        self.config.zoom_percent = self
            .config
            .zoom_percent
            .saturating_sub(ZOOM_STEP)
            .max(MIN_ZOOM);
        self.persist_config();
    }

    fn zoom_reset(&mut self) {
        self.config.zoom_percent = 100;
        self.persist_config();
    }

    /// Returns cached Find matches, recomputing ONLY when tab, revision, query, or case changes.
    fn ensure_find_matches(&mut self) -> &[FindMatch] {
        let tab = &self.tabs[self.active_tab];
        let key = FindCacheKey {
            tab_id: tab.id,
            doc_revision: tab.doc.revision(),
            query: self.find.query.clone(),
            case_sensitive: self.find.case_sensitive,
        };
        if self.find.cache_key.as_ref() != Some(&key) {
            self.find.cached_matches =
                find_matches(&tab.doc.text, &self.find.query, self.find.case_sensitive);
            self.find.cache_key = Some(key);
        }
        &self.find.cached_matches
    }

    fn select_find_match(&mut self, forward: bool) {
        let total = self.ensure_find_matches().len();
        if total == 0 {
            return;
        }
        if forward {
            self.find.current_match = (self.find.current_match + 1) % total;
        } else if self.find.current_match == 0 {
            self.find.current_match = total - 1;
        } else {
            self.find.current_match -= 1;
        }
        let m = self.find.cached_matches[self.find.current_match];
        self.select_range_in_active_tab(m.start_char, m.end_char);
    }

    fn focus_first_match(&mut self) {
        let cursor = self.current_tab().cursor_char_idx;
        let matches = self.ensure_find_matches();
        if matches.is_empty() {
            self.find.current_match = 0;
            return;
        }
        let idx = matches
            .iter()
            .position(|m| m.start_char >= cursor)
            .unwrap_or(0);
        let m = matches[idx];
        self.find.current_match = idx;
        self.select_range_in_active_tab(m.start_char, m.end_char);
    }

    fn replace_current_match(&mut self) {
        let total = self.ensure_find_matches().len();
        if total == 0 {
            return;
        }
        let idx = self.find.current_match.min(total - 1);
        let m = self.find.cached_matches[idx];
        let replacement = self.find.replacement.clone();
        replace_match(&mut self.current_tab_mut().doc.text, m, &replacement);
        self.mark_active_tab_edited();
        let after = m.start_char + replacement.chars().count();
        self.select_range_in_active_tab(after, after);
        self.focus_first_match();
    }

    fn replace_all_matches(&mut self) {
        let query = self.find.query.clone();
        let replacement = self.find.replacement.clone();
        let case_sensitive = self.find.case_sensitive;
        let count = replace_all(
            &mut self.current_tab_mut().doc.text,
            &query,
            &replacement,
            case_sensitive,
        );
        if count > 0 {
            self.mark_active_tab_edited();
            self.set_notice(format!("Replaced {count} occurrence(s)"));
        }
    }

    fn select_range_in_active_tab(&mut self, start_char: usize, end_char: usize) {
        let tab = self.current_tab_mut();
        tab.pending_selection = Some((start_char, end_char));
        tab.cursor_char_idx = end_char;
        let (line, col) = line_col_at_char_idx(&tab.doc.text, end_char);
        tab.cursor_line = line;
        tab.cursor_col = col;
    }

    fn jump_to_line(&mut self, line_num: usize) {
        let idx = char_idx_at_line(&self.current_tab().doc.text, line_num);
        self.select_range_in_active_tab(idx, idx);
        self.needs_editor_focus = true;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending_close.is_some() || self.settings_open {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.pending_close = None;
                self.settings_open = false;
                self.needs_editor_focus = true;
            }
            return;
        }

        if self.goto_open {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.goto_open = false;
                self.needs_editor_focus = true;
            }
            return;
        }

        let mut new_tab = false;
        let mut new_window = false;
        let mut open_file = false;
        let mut save = false;
        let mut save_as = false;
        let mut close_tab = false;
        let mut close_window = false;
        let mut open_find = false;
        let mut open_replace = false;
        let mut find_next = false;
        let mut find_prev = false;
        let mut open_goto = false;
        let mut open_settings = false;
        let mut zoom_in = false;
        let mut zoom_out = false;
        let mut zoom_reset = false;
        let mut toggle_wrap = false;
        let mut toggle_status = false;
        let mut toggle_pin = false;
        let mut insert_time = false;
        let mut next_tab = false;
        let mut prev_tab = false;
        let mut jump_tab: Option<usize> = None;
        let mut close_find = false;

        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N) {
                new_window = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::N) {
                if self.config.tabs_enabled {
                    new_tab = true;
                } else {
                    new_window = true;
                }
            } else if i.consume_key(Modifiers::COMMAND, Key::T) && self.config.tabs_enabled {
                new_tab = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Comma) {
                open_settings = true;
            } else if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
                save_as = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::S) {
                save = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::O) {
                open_file = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::W) {
                close_tab = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Q) {
                close_window = true;
            } else if i.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::F)
                || i.consume_key(Modifiers::COMMAND, Key::H)
            {
                open_replace = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::F) {
                open_find = true;
            } else if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::G) {
                find_prev = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::G) {
                find_next = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::L) {
                open_goto = true;
            } else if i.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::P) {
                toggle_pin = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Plus)
                || i.consume_key(Modifiers::COMMAND, Key::Equals)
            {
                zoom_in = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                zoom_out = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Num0) {
                zoom_reset = true;
            } else if i.consume_key(Modifiers::ALT, Key::Z) {
                toggle_wrap = true;
            } else if i.consume_key(Modifiers::COMMAND, Key::Slash) {
                toggle_status = true;
            } else if i.consume_key(Modifiers::NONE, Key::F5) {
                insert_time = true;
            } else if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) {
                prev_tab = true;
            } else if i.consume_key(Modifiers::CTRL, Key::Tab) {
                next_tab = true;
            } else if self.find.open && i.consume_key(Modifiers::NONE, Key::Escape) {
                close_find = true;
            } else {
                let num_keys = [
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                    Key::Num7,
                    Key::Num8,
                    Key::Num9,
                ];
                for (idx, key) in num_keys.into_iter().enumerate() {
                    if i.consume_key(Modifiers::COMMAND, key) {
                        jump_tab = Some(idx);
                        break;
                    }
                }
            }
        });

        if new_window {
            self.spawn_new_window(None);
        } else if new_tab {
            self.new_tab(Document::new());
        } else if open_settings {
            self.settings_open = true;
        } else if save_as {
            self.save_tab_as(self.active_tab);
        } else if save {
            self.save_tab(self.active_tab);
        } else if open_file {
            self.open_dialog();
        } else if close_tab {
            self.request_close_tab(ctx, self.active_tab);
        } else if close_window {
            self.request_close_window(ctx);
        } else if open_replace {
            self.find.open = true;
            self.find.show_replace = true;
            self.find.focus_input = true;
        } else if open_find {
            self.find.open = true;
            self.find.focus_input = true;
        } else if find_next && self.find.open {
            self.select_find_match(true);
        } else if find_prev && self.find.open {
            self.select_find_match(false);
        } else if open_goto {
            self.goto_open = true;
            self.goto_input = self.current_tab().cursor_line.to_string();
            self.goto_focus = true;
        } else if toggle_pin {
            self.config.always_on_top = !self.config.always_on_top;
            self.apply_window_level(ctx);
            self.persist_config();
        } else if zoom_in {
            self.zoom_in();
        } else if zoom_out {
            self.zoom_out();
        } else if zoom_reset {
            self.zoom_reset();
        } else if toggle_wrap {
            self.config.word_wrap = !self.config.word_wrap;
            self.persist_config();
        } else if toggle_status {
            self.config.show_status_bar = !self.config.show_status_bar;
            self.persist_config();
        } else if insert_time {
            self.insert_time_date();
        } else if next_tab && self.tabs.len() > 1 {
            self.active_tab = (self.active_tab + 1) % self.tabs.len();
            self.needs_editor_focus = true;
        } else if prev_tab && self.tabs.len() > 1 {
            self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
            self.needs_editor_focus = true;
        } else if let Some(idx) = jump_tab
            && idx < self.tabs.len()
        {
            self.active_tab = idx;
            self.needs_editor_focus = true;
        } else if close_find {
            self.find.open = false;
            self.needs_editor_focus = true;
        }
    }

    fn flush_resize_save(&mut self) {
        if self.resize_dirty_at.take().is_some() {
            self.persist_config();
        }
    }

    fn handle_window_events(&mut self, ctx: &egui::Context) {
        // Drain files opened via Finder double-click, "Open With", or Dock drop.
        for path in macos_open::take_pending_files() {
            self.open_in_tab(path);
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            let has_dirty = self.tabs.iter().any(|t| t.doc.is_dirty());
            if has_dirty {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.request_close_window(ctx);
            } else {
                self.flush_resize_save();
            }
        }

        let dropped_paths: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        for path in dropped_paths {
            self.open_in_tab(path);
        }

        // Debounced window-size persistence (zero disk writes while actively dragging border).
        if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
            let (w, h) = (rect.width().round(), rect.height().round());
            if w >= 420.0 && h >= 280.0 {
                let changed = self
                    .last_window_size
                    .map(|(lw, lh)| (lw - w).abs() > 2.0 || (lh - h).abs() > 2.0)
                    .unwrap_or(false);
                if changed {
                    self.config.window_width = w;
                    self.config.window_height = h;
                    self.resize_dirty_at = Some(Instant::now());
                }
                self.last_window_size = Some((w, h));
            }
        }

        if let Some(ts) = self.resize_dirty_at {
            let elapsed = ts.elapsed();
            if elapsed >= RESIZE_SAVE_DELAY {
                self.flush_resize_save();
            } else {
                ctx.request_repaint_after(RESIZE_SAVE_DELAY - elapsed);
            }
        }
    }

    fn handle_screenshot_capture(&mut self, ctx: &egui::Context) {
        let Some(spec) = self.screenshot_spec.clone() else {
            return;
        };
        if self.screenshot_requested {
            return;
        }
        self.screenshot_frames = self.screenshot_frames.saturating_add(1);
        if self.screenshot_frames < 4 {
            ctx.request_repaint();
            return;
        }

        self.screenshot_requested = true;
        self.allow_close = true;
        let out_path = spec.output_path.clone();
        let ctx_clone = ctx.clone();
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(
            move |image: Arc<ColorImage>| {
                if let Err(err) = save_color_image_png(&out_path, &image) {
                    eprintln!("screenshot save failed: {err}");
                }
                ctx_clone.send_viewport_cmd(ViewportCommand::Close);
            },
        )));
    }

    fn render_menu_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.config.theme.palette();
        let ctx = ui.ctx().clone();
        let recent_snapshot = self.config.recent_files.clone();
        let mut open_recent_path: Option<PathBuf> = None;
        let mut clear_recent = false;
        let mut selected_font: Option<FontChoice> = None;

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
                            if self.config.tabs_enabled {
                                if menu_item(ui, "New Tab", "⌘T") {
                                    ui.close();
                                    self.new_tab(Document::new());
                                }
                                if menu_item(ui, "New Window", "⇧⌘N") {
                                    ui.close();
                                    self.spawn_new_window(None);
                                }
                            } else if menu_item(ui, "New Window", "⌘N") {
                                ui.close();
                                self.spawn_new_window(None);
                            }
                            if menu_item(ui, "Open…", "⌘O") {
                                ui.close();
                                self.open_dialog();
                            }
                            ui.menu_button("Open Recent", |ui| {
                                if recent_snapshot.is_empty() {
                                    ui.label(
                                        RichText::new("No recent files")
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                } else {
                                    for path in &recent_snapshot {
                                        let label = format_recent_label(path);
                                        if ui.button(label).clicked() {
                                            ui.close();
                                            open_recent_path = Some(path.clone());
                                        }
                                    }
                                    ui.separator();
                                    if ui.button("Clear Recent").clicked() {
                                        ui.close();
                                        clear_recent = true;
                                    }
                                }
                            });
                            ui.separator();
                            if menu_item(ui, "Save", "⌘S") {
                                ui.close();
                                self.save_tab(self.active_tab);
                            }
                            if menu_item(ui, "Save As…", "⇧⌘S") {
                                ui.close();
                                self.save_tab_as(self.active_tab);
                            }
                            ui.separator();
                            if menu_item(ui, "Settings…", "⌘,") {
                                ui.close();
                                self.settings_open = true;
                            }
                            ui.separator();
                            if self.config.tabs_enabled || self.tabs.len() > 1 {
                                if menu_item(ui, "Close Tab", "⌘W") {
                                    ui.close();
                                    self.request_close_tab(&ctx, self.active_tab);
                                }
                                if menu_item(ui, "Close Window", "⌘Q") {
                                    ui.close();
                                    self.request_close_window(&ctx);
                                }
                            } else if menu_item(ui, "Close Window", "⌘W") {
                                ui.close();
                                self.request_close_window(&ctx);
                            }
                        });

                        ui.menu_button("Edit", |ui| {
                            if menu_item(ui, "Undo", "⌘Z") {
                                ui.close();
                                self.pending_edit_action = Some(EditAction::Undo);
                            }
                            if menu_item(ui, "Redo", "⇧⌘Z") {
                                ui.close();
                                self.pending_edit_action = Some(EditAction::Redo);
                            }
                            ui.separator();
                            if menu_item(ui, "Cut", "⌘X") {
                                ui.close();
                                self.pending_edit_action = Some(EditAction::Cut);
                            }
                            if menu_item(ui, "Copy", "⌘C") {
                                ui.close();
                                self.pending_edit_action = Some(EditAction::Copy);
                            }
                            if menu_item(ui, "Paste", "⌘V") {
                                ui.close();
                                self.pending_edit_action = Some(EditAction::Paste);
                            }
                            if menu_item(ui, "Select All", "⌘A") {
                                ui.close();
                                self.pending_edit_action = Some(EditAction::SelectAll);
                            }
                            ui.separator();
                            if menu_item(ui, "Find…", "⌘F") {
                                ui.close();
                                self.find.open = true;
                                self.find.focus_input = true;
                            }
                            if menu_item(ui, "Replace…", "⌥⌘F") {
                                ui.close();
                                self.find.open = true;
                                self.find.show_replace = true;
                                self.find.focus_input = true;
                            }
                            if menu_item(ui, "Go To Line…", "⌘L") {
                                ui.close();
                                self.goto_open = true;
                                self.goto_input = self.current_tab().cursor_line.to_string();
                                self.goto_focus = true;
                            }
                            ui.separator();
                            if menu_item(ui, "Time / Date", "F5") {
                                ui.close();
                                self.insert_time_date();
                            }
                        });

                        ui.menu_button("View", |ui| {
                            if menu_toggle(ui, "Word Wrap", "⌥Z", self.config.word_wrap) {
                                ui.close();
                                self.config.word_wrap = !self.config.word_wrap;
                                self.persist_config();
                            }
                            if menu_toggle(ui, "Status Bar", "⌘/", self.config.show_status_bar) {
                                ui.close();
                                self.config.show_status_bar = !self.config.show_status_bar;
                                self.persist_config();
                            }
                            if menu_toggle(ui, "Always on Top", "⌥⌘P", self.config.always_on_top) {
                                ui.close();
                                self.config.always_on_top = !self.config.always_on_top;
                                self.apply_window_level(&ctx);
                                self.persist_config();
                            }
                            ui.separator();
                            ui.menu_button("Font", |ui| {
                                for font in FontChoice::ALL {
                                    let label =
                                        format!("{}  ({})", font.label(), font.category_tag());
                                    if menu_toggle(ui, &label, "", self.config.font == font) {
                                        ui.close();
                                        selected_font = Some(font);
                                    }
                                }
                            });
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
                                if menu_toggle(ui, theme.label(), "", self.config.theme == theme) {
                                    ui.close();
                                    self.set_theme(&ctx, theme);
                                }
                            }
                        });
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let toggle_label = if p.is_dark { "Light" } else { "Dark" };
                        let btn =
                            Button::new(RichText::new(toggle_label).size(11.5).color(p.text_muted))
                                .corner_radius(4.0);
                        if ui
                            .add(btn)
                            .on_hover_text("Quick switch Light / Dark")
                            .clicked()
                        {
                            self.set_theme(&ctx, self.config.theme.toggle_light_dark());
                        }

                        let settings_btn =
                            Button::new(RichText::new("Settings").size(11.5).color(p.text_muted))
                                .corner_radius(4.0);
                        if ui
                            .add(settings_btn)
                            .on_hover_text("Preferences, Fonts, Auto-Save & Tabbed Mode (⌘,)")
                            .clicked()
                        {
                            self.settings_open = true;
                        }

                        if !self.config.tabs_enabled {
                            let new_win_btn = Button::new(
                                RichText::new("+ New").size(11.5).color(p.text_muted),
                            )
                            .corner_radius(4.0);
                            if ui
                                .add(new_win_btn)
                                .on_hover_text("Open a new independent window (⌘N)")
                                .clicked()
                            {
                                self.spawn_new_window(None);
                            }
                        }

                        if self.config.always_on_top {
                            let pin_btn =
                                Button::new(RichText::new("Pinned").size(11.5).color(p.accent))
                                    .corner_radius(4.0);
                            if ui
                                .add(pin_btn)
                                .on_hover_text("Click to unpin window (⌥⌘P)")
                                .clicked()
                            {
                                self.config.always_on_top = false;
                                self.apply_window_level(&ctx);
                                self.persist_config();
                            }
                        }
                    });
                });
            });

        if let Some(path) = open_recent_path {
            self.open_in_tab(path);
        } else if clear_recent {
            self.config.recent_files.clear();
            self.persist_config();
        }
        if let Some(font) = selected_font {
            self.set_font(&ctx, font);
        }
    }

    fn render_tab_bar(&mut self, ui: &mut egui::Ui) {
        if !self.config.tabs_enabled && self.tabs.len() <= 1 {
            return;
        }
        let p = self.config.theme.palette();
        let ctx = ui.ctx().clone();

        let bar_frame = Frame::NONE
            .fill(p.chrome_bg)
            .inner_margin(Margin {
                left: 8,
                right: 8,
                top: 4,
                bottom: 0,
            })
            .stroke(Stroke::new(1.0, p.border));

        let mut switch_to: Option<usize> = None;
        let mut close_idx: Option<usize> = None;
        let mut add_new_tab = false;
        let mut add_new_window = false;

        Panel::top("tab_bar")
            .exact_size(31.0)
            .frame(bar_frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    for (idx, tab) in self.tabs.iter().enumerate() {
                        let is_active = idx == self.active_tab;
                        let fill = if is_active {
                            p.canvas_bg
                        } else {
                            p.tab_inactive_bg
                        };
                        let border = if is_active {
                            Stroke::new(1.0, p.border)
                        } else {
                            Stroke::NONE
                        };

                        let tab_frame = Frame::NONE
                            .fill(fill)
                            .stroke(border)
                            .corner_radius(CornerRadius {
                                nw: 6,
                                ne: 6,
                                sw: 0,
                                se: 0,
                            })
                            .inner_margin(Margin::symmetric(10, 4));

                        tab_frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let mut name = tab.doc.display_name();
                                if tab.doc.is_dirty() {
                                    name.push_str(" •");
                                }

                                let text_color = if is_active { p.text } else { p.text_muted };
                                let label_resp = ui.add(
                                    Button::new(RichText::new(name).size(12.0).color(text_color))
                                        .frame(false),
                                );
                                if label_resp.clicked() {
                                    switch_to = Some(idx);
                                }
                                if label_resp.middle_clicked() {
                                    close_idx = Some(idx);
                                }

                                let close_resp = ui.add(
                                    Button::new(RichText::new("×").size(12.5).color(p.text_muted))
                                        .frame(false),
                                );
                                if close_resp.clicked() {
                                    close_idx = Some(idx);
                                }
                            });
                        });
                    }

                    let plus_btn = Button::new(RichText::new("+").size(14.0).color(p.text_muted))
                        .min_size(Vec2::new(24.0, 22.0))
                        .corner_radius(5.0);
                    if ui.add(plus_btn).on_hover_text("New Tab (⌘T)").clicked() {
                        add_new_tab = true;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let win_btn =
                            Button::new(RichText::new("+ Window").size(11.0).color(p.text_muted))
                                .corner_radius(4.0);
                        if ui
                            .add(win_btn)
                            .on_hover_text("Open another independent window (⇧⌘N)")
                            .clicked()
                        {
                            add_new_window = true;
                        }
                    });
                });
            });

        if let Some(idx) = switch_to {
            self.active_tab = idx;
            self.needs_editor_focus = true;
        }
        if let Some(idx) = close_idx {
            self.request_close_tab(&ctx, idx);
        }
        if add_new_tab {
            self.new_tab(Document::new());
        }
        if add_new_window {
            self.spawn_new_window(None);
        }
    }

    fn render_find_bar(&mut self, ui: &mut egui::Ui) {
        if !self.find.open {
            return;
        }

        let p = self.config.theme.palette();
        let total = self.ensure_find_matches().len();
        if total > 0 && self.find.current_match >= total {
            self.find.current_match = 0;
        }

        let bar_frame = Frame::NONE
            .fill(p.chrome_bg)
            .inner_margin(Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, p.border));

        let mut trigger_next = false;
        let mut trigger_prev = false;
        let mut trigger_first = false;
        let mut trigger_replace = false;
        let mut trigger_replace_all = false;
        let mut close_bar = false;

        Panel::top("find_bar").frame(bar_frame).show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 5.0;

                ui.horizontal(|ui| {
                    let chevron = if self.find.show_replace { "▾" } else { "▸" };
                    if ui
                        .add(Button::new(chevron).min_size(Vec2::new(22.0, 22.0)))
                        .on_hover_text("Toggle Replace")
                        .clicked()
                    {
                        self.find.show_replace = !self.find.show_replace;
                    }

                    let find_resp = ui.add_sized(
                        Vec2::new(230.0, 24.0),
                        TextEdit::singleline(&mut self.find.query)
                            .hint_text("Find…")
                            .frame(
                                Frame::NONE
                                    .fill(p.canvas_bg)
                                    .stroke(Stroke::new(1.0, p.border))
                                    .corner_radius(4.0)
                                    .inner_margin(Margin::symmetric(8, 3)),
                            ),
                    );
                    if self.find.focus_input {
                        find_resp.request_focus();
                        self.find.focus_input = false;
                    }
                    if find_resp.changed() {
                        trigger_first = true;
                    }
                    if find_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        if ui.input(|i| i.modifiers.shift) {
                            trigger_prev = true;
                        } else {
                            trigger_next = true;
                        }
                        find_resp.request_focus();
                    }

                    let case_color = if self.find.case_sensitive {
                        p.accent
                    } else {
                        p.text_muted
                    };
                    if ui
                        .add(
                            Button::new(RichText::new("Aa").size(12.0).color(case_color))
                                .min_size(Vec2::new(28.0, 22.0)),
                        )
                        .on_hover_text("Match Case")
                        .clicked()
                    {
                        self.find.case_sensitive = !self.find.case_sensitive;
                        trigger_first = true;
                    }

                    if ui
                        .add(Button::new("↑").min_size(Vec2::new(24.0, 22.0)))
                        .on_hover_text("Previous Match (⇧⌘G)")
                        .clicked()
                    {
                        trigger_prev = true;
                    }
                    if ui
                        .add(Button::new("↓").min_size(Vec2::new(24.0, 22.0)))
                        .on_hover_text("Next Match (⌘G)")
                        .clicked()
                    {
                        trigger_next = true;
                    }

                    let counter = if self.find.query.is_empty() {
                        String::new()
                    } else if total == 0 {
                        "No matches".to_owned()
                    } else {
                        format!("{} of {}", self.find.current_match + 1, total)
                    };
                    ui.label(RichText::new(counter).size(11.5).color(p.text_muted));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new("×").min_size(Vec2::new(24.0, 22.0)))
                            .on_hover_text("Close (Esc)")
                            .clicked()
                        {
                            close_bar = true;
                        }
                    });
                });

                if self.find.show_replace {
                    ui.horizontal(|ui| {
                        ui.add_space(26.0);
                        ui.add_sized(
                            Vec2::new(230.0, 24.0),
                            TextEdit::singleline(&mut self.find.replacement)
                                .hint_text("Replace with…")
                                .frame(
                                    Frame::NONE
                                        .fill(p.canvas_bg)
                                        .stroke(Stroke::new(1.0, p.border))
                                        .corner_radius(4.0)
                                        .inner_margin(Margin::symmetric(8, 3)),
                                ),
                        );

                        if ui
                            .add_enabled(
                                total > 0,
                                Button::new("Replace").min_size(Vec2::new(66.0, 22.0)),
                            )
                            .clicked()
                        {
                            trigger_replace = true;
                        }
                        if ui
                            .add_enabled(
                                total > 0,
                                Button::new("Replace All").min_size(Vec2::new(82.0, 22.0)),
                            )
                            .clicked()
                        {
                            trigger_replace_all = true;
                        }
                    });
                }
            });
        });

        if trigger_first {
            self.focus_first_match();
        } else if trigger_next {
            self.select_find_match(true);
        } else if trigger_prev {
            self.select_find_match(false);
        } else if trigger_replace {
            self.replace_current_match();
        } else if trigger_replace_all {
            self.replace_all_matches();
        } else if close_bar {
            self.find.open = false;
            self.needs_editor_focus = true;
        }
    }

    fn render_status_bar(&mut self, ui: &mut egui::Ui) {
        if !self.config.show_status_bar {
            return;
        }

        let p = self.config.theme.palette();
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

        let mut do_reset_zoom = false;
        let mut do_toggle_eol = false;
        let mut do_toggle_bom = false;

        Panel::bottom("status_bar")
            .exact_size(24.0)
            .frame(bar_frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let muted = |s: String| RichText::new(s).size(11.5).color(p.text_muted);
                    let tab = self.current_tab();
                    let lines = tab.doc.line_count();
                    let line_word = if lines == 1 { "line" } else { "lines" };

                    ui.label(muted(format!("Ln {}, Col {}", tab.cursor_line, tab.cursor_col)));
                    ui.label(muted("·".to_owned()));
                    ui.label(muted(format!("{lines} {line_word}")));
                    ui.label(muted("·".to_owned()));
                    ui.label(muted(format!("{} chars", tab.doc.char_count())));

                    if let Some(msg) = active_notice {
                        ui.label(muted("·".to_owned()));
                        ui.label(RichText::new(msg).size(11.5).color(p.accent));
                    } else if self.config.auto_save && tab.doc.path.is_some() {
                        ui.label(muted("·".to_owned()));
                        ui.label(muted("Auto-Save".to_owned()));
                    }

                    let enc = tab.doc.encoding_label().to_owned();
                    let eol = tab.doc.line_ending.label().to_owned();
                    let zoom = self.config.zoom_percent;

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new(muted(enc)).frame(false))
                            .on_hover_text("Click to toggle UTF-8 / UTF-8 BOM")
                            .clicked()
                        {
                            do_toggle_bom = true;
                        }
                        ui.label(muted("·".to_owned()));
                        if ui
                            .add(Button::new(muted(eol)).frame(false))
                            .on_hover_text("Click to convert line endings (LF ↔ CRLF)")
                            .clicked()
                        {
                            do_toggle_eol = true;
                        }
                        ui.label(muted("·".to_owned()));
                        if ui
                            .add(Button::new(muted(format!("{zoom}%"))).frame(false))
                            .on_hover_text("Click to reset zoom to 100% (⌘0)")
                            .clicked()
                        {
                            do_reset_zoom = true;
                        }
                    });
                });
            });

        if do_reset_zoom {
            self.zoom_reset();
        }
        if do_toggle_eol {
            self.current_tab_mut().doc.toggle_line_ending();
            let label = self.current_tab().doc.line_ending.label();
            self.set_notice(format!("Line ending set to {label}"));
        }
        if do_toggle_bom {
            self.current_tab_mut().doc.toggle_bom();
            let label = self.current_tab().doc.encoding_label();
            self.set_notice(format!("Encoding set to {label}"));
        }
    }

    fn render_editor(&mut self, ui: &mut egui::Ui) {
        let p = self.config.theme.palette();
        let word_wrap = self.config.word_wrap;
        let font_size =
            self.config.font_size as f32 * (self.config.zoom_percent as f32 / 100.0);
        let family = self.config.font.family();
        let needs_focus = self.needs_editor_focus;
        self.needs_editor_focus = false;
        let pending_action = self.pending_edit_action.take();
        let mut text_modified = false;

        let editor_frame = Frame::NONE
            .fill(p.canvas_bg)
            .inner_margin(Margin::symmetric(16, 12));

        CentralPanel::default()
            .frame(editor_frame)
            .show(ui, |ui| {
                let avail = ui.available_size();
                let tab = self.current_tab_mut();
                let tab_id = tab.id;

                let scroll = if word_wrap {
                    ScrollArea::vertical()
                } else {
                    ScrollArea::both()
                };

                scroll
                    .id_salt(("editor_scroll", tab_id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut edit = TextEdit::multiline(&mut tab.doc.text)
                            .id_salt(("main_editor", tab_id))
                            .frame(Frame::NONE)
                            .font(FontId::new(font_size, family))
                            .text_color(p.text)
                            .lock_focus(true)
                            .min_size(avail);

                        edit = if word_wrap {
                            edit.desired_width(avail.x)
                        } else {
                            edit.desired_width(f32::INFINITY)
                        };

                        let mut output = edit.show(ui);

                        if let Some(action) = pending_action {
                            output.response.request_focus();
                            match action {
                                EditAction::Cut => {
                                    ui.ctx().send_viewport_cmd(ViewportCommand::RequestCut);
                                }
                                EditAction::Copy => {
                                    ui.ctx().send_viewport_cmd(ViewportCommand::RequestCopy);
                                }
                                EditAction::Paste => {
                                    ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
                                }
                                EditAction::SelectAll => {
                                    let len = tab.doc.char_count();
                                    let range =
                                        CCursorRange::two(CCursor::new(0), CCursor::new(len));
                                    output.state.cursor.set_char_range(Some(range));
                                    output.state.store(ui.ctx(), output.response.id);
                                }
                                EditAction::Undo => {
                                    let mut undoer = output.state.undoer();
                                    let current_range = output
                                        .cursor_range
                                        .unwrap_or_else(|| {
                                            CCursorRange::one(CCursor::new(tab.cursor_char_idx))
                                        });
                                    let current = (current_range, tab.doc.text.clone());
                                    if let Some((restored_range, restored)) = undoer.undo(&current)
                                    {
                                        let restored_range = *restored_range;
                                        tab.doc.text = restored.clone();
                                        output.state.set_undoer(undoer);
                                        output.state.cursor.set_char_range(Some(restored_range));
                                        output.state.store(ui.ctx(), output.response.id);
                                        text_modified = true;
                                    }
                                }
                                EditAction::Redo => {
                                    let mut undoer = output.state.undoer();
                                    let current_range = output
                                        .cursor_range
                                        .unwrap_or_else(|| {
                                            CCursorRange::one(CCursor::new(tab.cursor_char_idx))
                                        });
                                    let current = (current_range, tab.doc.text.clone());
                                    if let Some((restored_range, restored)) = undoer.redo(&current)
                                    {
                                        let restored_range = *restored_range;
                                        tab.doc.text = restored.clone();
                                        output.state.set_undoer(undoer);
                                        output.state.cursor.set_char_range(Some(restored_range));
                                        output.state.store(ui.ctx(), output.response.id);
                                        text_modified = true;
                                    }
                                }
                            }
                        } else if let Some((start, end)) = tab.pending_selection.take() {
                            let range = CCursorRange::two(CCursor::new(start), CCursor::new(end));
                            output.state.cursor.set_char_range(Some(range));
                            output.state.store(ui.ctx(), output.response.id);
                            output.response.request_focus();
                        } else if needs_focus {
                            output.response.request_focus();
                        }

                        if output.response.changed() {
                            text_modified = true;
                        }

                        if let Some(range) = output.cursor_range {
                            let idx: usize = range.primary.index.into();
                            if idx != tab.cursor_char_idx || text_modified {
                                tab.cursor_char_idx = idx;
                                let (line, col) = line_col_at_char_idx(&tab.doc.text, idx);
                                tab.cursor_line = line;
                                tab.cursor_col = col;
                            }
                        }
                    });
            });

        if text_modified {
            self.mark_active_tab_edited();
        }
    }

    fn render_goto_modal(&mut self, ctx: &egui::Context) {
        if !self.goto_open {
            return;
        }
        let p = self.config.theme.palette();
        let total_lines = self.current_tab().doc.line_count();
        let mut jump_target: Option<usize> = None;
        let mut close_modal = false;

        let modal = Modal::new(Id::unique("goto_line_modal"))
            .area(Modal::default_area(Id::unique("goto_line_modal")).fade_in(false))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_black_alpha(150))
            .show(ctx, |ui| {
                ui.set_min_width(280.0);
                ui.label(
                    RichText::new(format!("Go To Line (1 – {total_lines})"))
                        .size(14.5)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(8.0);
                let resp = ui.add_sized(
                    Vec2::new(260.0, 26.0),
                    TextEdit::singleline(&mut self.goto_input).frame(
                        Frame::NONE
                            .fill(p.canvas_bg)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(4.0)
                            .inner_margin(Margin::symmetric(8, 4)),
                    ),
                );
                if self.goto_focus {
                    resp.request_focus();
                    self.goto_focus = false;
                }
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let go_btn = Button::new(RichText::new("Go").color(Color32::WHITE))
                            .fill(p.accent)
                            .min_size(Vec2::new(64.0, 26.0));
                        if (ui.add(go_btn).clicked() || enter)
                            && let Ok(line) = self.goto_input.trim().parse::<usize>()
                        {
                            jump_target = Some(line.clamp(1, total_lines));
                            close_modal = true;
                        }
                        if ui
                            .add(Button::new("Cancel").min_size(Vec2::new(68.0, 26.0)))
                            .clicked()
                        {
                            close_modal = true;
                        }
                    });
                });
            });

        if modal.should_close() {
            close_modal = true;
        }
        if let Some(line) = jump_target {
            self.jump_to_line(line);
        }
        if close_modal {
            self.goto_open = false;
            self.needs_editor_focus = true;
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let p = self.config.theme.palette();
        let mut close_modal = false;
        let mut changed = false;
        let mut new_theme: Option<Theme> = None;
        let mut new_font: Option<FontChoice> = None;
        let mut pin_changed = false;

        let modal = Modal::new(Id::unique("settings_modal"))
            .area(Modal::default_area(Id::unique("settings_modal")).fade_in(false))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_black_alpha(150))
            .show(ctx, |ui| {
                ui.visuals_mut().widgets.inactive.bg_fill = p.canvas_bg;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, p.text_muted);
                ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);

                ui.set_min_width(450.0);
                ui.set_max_width(490.0);

                ui.label(
                    RichText::new("Settings")
                        .size(16.0)
                        .strong()
                        .color(p.text),
                );
                ui.add_space(10.0);

                // Section: Windows & Saving
                ui.label(
                    RichText::new("Windows & Saving")
                        .size(12.0)
                        .strong()
                        .color(p.accent),
                );
                ui.add_space(4.0);
                if ui
                    .checkbox(
                        &mut self.config.tabs_enabled,
                        "Enable Tabbed Mode (show tab bar inside window)",
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.label(
                    RichText::new("When off, ⌘N and opening files launch clean separate windows.")
                        .size(11.5)
                        .color(p.text_muted),
                );
                ui.add_space(6.0);
                if ui
                    .checkbox(
                        &mut self.config.auto_save,
                        "Auto-Save saved files after pausing typing (1.5s)",
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.label(
                    RichText::new("Off by default. Only saves files that already have a path — never prompts.")
                        .size(11.5)
                        .color(p.text_muted),
                );

                ui.add_space(12.0);

                // Section: Appearance & Typography
                ui.label(
                    RichText::new("Appearance & Typography")
                        .size(12.0)
                        .strong()
                        .color(p.accent),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Theme:").size(12.5).color(p.text));
                    ui.add_space(6.0);
                    for theme in Theme::ALL {
                        let selected = self.config.theme == theme;
                        let btn = Button::new(
                            RichText::new(match theme {
                                Theme::Light => "Light",
                                Theme::Dark => "Dark",
                                Theme::WarmPaper => "Paper",
                                Theme::Nord => "Nord",
                                Theme::SolarizedDark => "Solarized",
                            })
                            .size(11.5)
                            .color(if selected { Color32::WHITE } else { p.text }),
                        )
                        .fill(if selected { p.accent } else { p.tab_inactive_bg })
                        .corner_radius(5.0);
                        if ui.add(btn).clicked() {
                            new_theme = Some(theme);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Font:").size(12.5).color(p.text));
                    ui.add_space(6.0);
                    for font in FontChoice::ALL {
                        let selected = self.config.font == font;
                        let btn = Button::new(
                            RichText::new(font.label())
                                .size(11.5)
                                .color(if selected { Color32::WHITE } else { p.text }),
                        )
                        .fill(if selected { p.accent } else { p.tab_inactive_bg })
                        .corner_radius(5.0);
                        if ui.add(btn).clicked() {
                            new_font = Some(font);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Font Size:").size(12.5).color(p.text));
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(
                            self.config.font_size > MIN_FONT_SIZE,
                            Button::new("−").min_size(Vec2::new(26.0, 22.0)),
                        )
                        .clicked()
                    {
                        self.config.font_size = self.config.font_size.saturating_sub(1);
                        changed = true;
                    }
                    ui.label(
                        RichText::new(format!("{} pt", self.config.font_size))
                            .size(12.5)
                            .color(p.text),
                    );
                    if ui
                        .add_enabled(
                            self.config.font_size < MAX_FONT_SIZE,
                            Button::new("+").min_size(Vec2::new(26.0, 22.0)),
                        )
                        .clicked()
                    {
                        self.config.font_size = (self.config.font_size + 1).min(MAX_FONT_SIZE);
                        changed = true;
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(&mut self.config.word_wrap, "Word Wrap")
                        .changed()
                    {
                        changed = true;
                    }
                    ui.add_space(8.0);
                    if ui
                        .checkbox(&mut self.config.show_status_bar, "Status Bar")
                        .changed()
                    {
                        changed = true;
                    }
                    ui.add_space(8.0);
                    if ui
                        .checkbox(&mut self.config.always_on_top, "Always on Top")
                        .changed()
                    {
                        changed = true;
                        pin_changed = true;
                    }
                });

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let done_btn = Button::new(RichText::new("Done").color(Color32::WHITE))
                            .fill(p.accent)
                            .min_size(Vec2::new(72.0, 26.0));
                        if ui.add(done_btn).clicked() {
                            close_modal = true;
                        }
                    });
                });
            });

        if modal.should_close() {
            close_modal = true;
        }
        if let Some(theme) = new_theme {
            self.set_theme(ctx, theme);
        }
        if let Some(font) = new_font {
            self.set_font(ctx, font);
        }
        if pin_changed {
            self.apply_window_level(ctx);
        }
        if changed {
            self.persist_config();
        }
        if close_modal {
            self.settings_open = false;
            self.needs_editor_focus = true;
        }
    }

    fn render_close_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_close.clone() else {
            return;
        };

        let p = self.config.theme.palette();
        let dirty_indices: Vec<usize> = match pending {
            PendingClose::Tab(idx) => vec![idx],
            PendingClose::Window => self
                .tabs
                .iter()
                .enumerate()
                .filter_map(|(i, t)| t.doc.is_dirty().then_some(i))
                .collect(),
        };

        let headline = if dirty_indices.len() == 1 {
            format!(
                "Save changes to \"{}\"?",
                self.tabs[dirty_indices[0]].doc.display_name()
            )
        } else {
            format!("Save changes to {} unsaved tabs?", dirty_indices.len())
        };

        let mut do_save = false;
        let mut do_discard = false;
        let mut do_cancel = false;

        let modal = Modal::new(Id::unique("unsaved_changes_modal"))
            .area(Modal::default_area(Id::unique("unsaved_changes_modal")).fade_in(false))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_black_alpha(160))
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.add_space(4.0);
                ui.label(RichText::new(headline).size(15.0).strong().color(p.text));
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Your changes will be lost if you don't save them.")
                        .size(12.5)
                        .color(p.text_muted),
                );
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(RichText::new("Save").color(Color32::WHITE))
                                    .fill(p.accent)
                                    .min_size(Vec2::new(72.0, 28.0)),
                            )
                            .clicked()
                        {
                            do_save = true;
                        }

                        if ui
                            .add(Button::new("Don't Save").min_size(Vec2::new(86.0, 28.0)))
                            .clicked()
                        {
                            do_discard = true;
                        }

                        if ui
                            .add(Button::new("Cancel").min_size(Vec2::new(68.0, 28.0)))
                            .clicked()
                        {
                            do_cancel = true;
                        }
                    });
                });
            });

        if modal.should_close() {
            do_cancel = true;
        }

        if do_cancel {
            self.pending_close = None;
            return;
        }

        if do_save {
            let mut all_saved = true;
            for idx in dirty_indices {
                if !self.save_tab(idx) {
                    all_saved = false;
                    break;
                }
            }
            if all_saved {
                self.pending_close = None;
                match pending {
                    PendingClose::Tab(idx) => self.remove_tab(ctx, idx),
                    PendingClose::Window => {
                        self.flush_resize_save();
                        self.allow_close = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
        } else if do_discard {
            self.pending_close = None;
            match pending {
                PendingClose::Tab(idx) => self.remove_tab(ctx, idx),
                PendingClose::Window => {
                    self.flush_resize_save();
                    self.allow_close = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }
}

impl eframe::App for NotepadApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if !self.theme_applied {
            self.config.theme.apply(&ctx);
            self.theme_applied = true;
        }
        if !self.window_level_applied {
            self.apply_window_level(&ctx);
        }

        self.handle_window_events(&ctx);
        self.tick_auto_save(&ctx);
        self.handle_shortcuts(&ctx);
        self.sync_window_title(&ctx);

        self.render_menu_bar(ui);
        self.render_tab_bar(ui);
        self.render_find_bar(ui);
        self.render_status_bar(ui);
        self.render_editor(ui);

        self.render_goto_modal(&ctx);
        self.render_settings_modal(&ctx);
        self.render_close_modal(&ctx);

        self.handle_screenshot_capture(&ctx);
    }
}

fn format_recent_label(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    if let Some(parent) = path.parent().and_then(|p| p.file_name()) {
        format!("{name}  —  {}", parent.to_string_lossy())
    } else {
        name
    }
}

fn modal_frame(p: crate::theme::Palette) -> Frame {
    Frame::NONE
        .fill(p.popup_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10.0)
        .inner_margin(Margin::same(18))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(95),
        })
}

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

fn save_color_image_png(path: &PathBuf, image: &ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let [w, h] = image.resolution();
    let mut encoder = png::Encoder::new(file, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(image.as_raw())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> NotepadApp {
        let ctx = egui::Context::default();
        let mgr = FontManager::new(FontChoice::SfSans, &ctx);
        NotepadApp::new(None, None, mgr)
    }

    #[test]
    fn zoom_clamps_within_bounds() {
        let mut app = test_app();
        app.config.zoom_percent = 100;
        for _ in 0..30 {
            app.zoom_in();
        }
        assert_eq!(app.config.zoom_percent, MAX_ZOOM);
        for _ in 0..30 {
            app.zoom_out();
        }
        assert_eq!(app.config.zoom_percent, MIN_ZOOM);
        app.zoom_reset();
        assert_eq!(app.config.zoom_percent, 100);
    }

    #[test]
    fn multi_tab_new_and_find_cache_stay_consistent() {
        let mut app = test_app();
        app.current_tab_mut().doc.text.push_str("alpha beta alpha");
        app.mark_active_tab_edited();
        assert!(app.current_tab().doc.is_dirty());

        app.find.query = "alpha".to_owned();
        assert_eq!(app.ensure_find_matches().len(), 2);

        app.current_tab_mut().doc.text.push_str(" alpha");
        app.mark_active_tab_edited();
        assert_eq!(app.ensure_find_matches().len(), 3);

        app.new_tab(Document::new());
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.ensure_find_matches().len(), 0);

        app.insert_time_date();
        assert!(app.current_tab().doc.is_dirty());
        assert!(app.current_tab().cursor_col > 1);
    }
}
