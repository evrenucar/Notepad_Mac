use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    Crlf,
}

impl LineEnding {
    pub fn detect(raw: &str) -> Self {
        if raw.contains("\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Document {
    pub text: String,
    pub path: Option<PathBuf>,
    pub line_ending: LineEnding,
    pub has_bom: bool,
    saved_text: String,
    dirty: bool,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            path: None,
            line_ending: LineEnding::Lf,
            has_bom: false,
            saved_text: String::new(),
            dirty: false,
        }
    }

    pub fn open(path: PathBuf) -> io::Result<Self> {
        let bytes = fs::read(&path)?;
        let raw = String::from_utf8_lossy(&bytes);
        let (stripped, has_bom) = match raw.strip_prefix('\u{feff}') {
            Some(rest) => (rest, true),
            None => (raw.as_ref(), false),
        };

        let line_ending = LineEnding::detect(stripped);
        let normalized = if line_ending == LineEnding::Crlf {
            stripped.replace("\r\n", "\n")
        } else {
            stripped.to_owned()
        };

        Ok(Self {
            saved_text: normalized.clone(),
            text: normalized,
            path: Some(path),
            line_ending,
            has_bom,
            dirty: false,
        })
    }

    pub fn save(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "document has no path",
            ));
        };
        self.save_as(path)
    }

    pub fn save_as(&mut self, path: PathBuf) -> io::Result<()> {
        let mut out = String::with_capacity(self.text.len() + 3);
        if self.has_bom {
            out.push('\u{feff}');
        }
        match self.line_ending {
            LineEnding::Lf => out.push_str(&self.text),
            LineEnding::Crlf => out.push_str(&self.text.replace('\n', "\r\n")),
        }

        fs::write(&path, out.as_bytes())?;
        self.path = Some(path);
        self.saved_text = self.text.clone();
        self.dirty = false;
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn sync_dirty(&mut self) {
        self.dirty = self.text != self.saved_text;
    }

    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    pub fn window_title(&self) -> String {
        if self.dirty {
            format!("{} • — Notepad_Mac", self.display_name())
        } else {
            format!("{} — Notepad_Mac", self.display_name())
        }
    }

    pub fn encoding_label(&self) -> &'static str {
        if self.has_bom {
            "UTF-8 BOM"
        } else {
            "UTF-8"
        }
    }

    pub fn char_count(&self) -> usize {
        self.text.chars().count()
    }

    pub fn line_count(&self) -> usize {
        self.text.bytes().filter(|&b| b == b'\n').count() + 1
    }
}

/// Computes 1-based `(line, col)` for a character index (matching `egui::text::CCursor::index`).
pub fn line_col_at_char_idx(text: &str, char_idx: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;

    for (i, ch) in text.chars().enumerate() {
        if i >= char_idx {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }

    (line, col)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("notepad_mac_test_{name}_{nanos}.txt"))
    }

    #[test]
    fn new_document_is_clean_and_untitled() {
        let doc = Document::new();
        assert!(!doc.is_dirty());
        assert_eq!(doc.display_name(), "Untitled");
        assert_eq!(doc.window_title(), "Untitled — Notepad_Mac");
        assert_eq!(doc.line_count(), 1);
        assert_eq!(doc.char_count(), 0);
    }

    #[test]
    fn dirty_state_tracks_edits_and_reverts() {
        let mut doc = Document::new();
        doc.text.push_str("hello");
        doc.sync_dirty();
        assert!(doc.is_dirty());
        assert_eq!(doc.window_title(), "Untitled • — Notepad_Mac");

        doc.text.clear();
        doc.sync_dirty();
        assert!(!doc.is_dirty());
    }

    #[test]
    fn save_and_reopen_preserves_crlf_and_bom() {
        let path = temp_path("crlf");
        fs::write(&path, "\u{feff}line1\r\nline2\r\n").unwrap();

        let mut doc = Document::open(path.clone()).unwrap();
        assert_eq!(doc.line_ending, LineEnding::Crlf);
        assert!(doc.has_bom);
        assert_eq!(doc.text, "line1\nline2\n");
        assert_eq!(doc.encoding_label(), "UTF-8 BOM");

        doc.text.push_str("line3");
        doc.sync_dirty();
        assert!(doc.is_dirty());

        doc.save().unwrap();
        assert!(!doc.is_dirty());

        let raw = fs::read_to_string(&path).unwrap();
        assert_eq!(raw, "\u{feff}line1\r\nline2\r\nline3");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn line_col_handles_unicode_and_newlines() {
        let s = "hello\ncafé 🙂\nend";
        assert_eq!(line_col_at_char_idx(s, 0), (1, 1));
        assert_eq!(line_col_at_char_idx(s, 5), (1, 6));
        assert_eq!(line_col_at_char_idx(s, 6), (2, 1));
        assert_eq!(line_col_at_char_idx(s, 12), (2, 7)); // after 🙂
        assert_eq!(line_col_at_char_idx(s, 13), (3, 1));
        assert_eq!(line_col_at_char_idx(s, 99), (3, 4));
    }
}
