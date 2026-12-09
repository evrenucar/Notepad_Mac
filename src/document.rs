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

    pub fn toggle(self) -> Self {
        match self {
            Self::Lf => Self::Crlf,
            Self::Crlf => Self::Lf,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindMatch {
    pub start_char: usize,
    pub end_char: usize,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub text: String,
    pub path: Option<PathBuf>,
    pub line_ending: LineEnding,
    pub has_bom: bool,
    saved_text: String,
    saved_line_ending: LineEnding,
    saved_bom: bool,
    dirty: bool,
    cached_line_count: usize,
    cached_char_count: usize,
    revision: u64,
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
            saved_line_ending: LineEnding::Lf,
            saved_bom: false,
            dirty: false,
            cached_line_count: 1,
            cached_char_count: 0,
            revision: 1,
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

        let (cached_line_count, cached_char_count) = compute_counts(&normalized);

        Ok(Self {
            saved_text: normalized.clone(),
            text: normalized,
            path: Some(path),
            line_ending,
            saved_line_ending: line_ending,
            has_bom,
            saved_bom: has_bom,
            dirty: false,
            cached_line_count,
            cached_char_count,
            revision: 1,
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
        self.saved_line_ending = self.line_ending;
        self.saved_bom = self.has_bom;
        self.dirty = false;
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn is_blank_untitled(&self) -> bool {
        self.path.is_none() && self.text.is_empty() && !self.dirty
    }

    /// Recomputes dirty state and cached counts. Call only when `text` or metadata changed.
    pub fn sync_dirty(&mut self) {
        self.dirty = self.text != self.saved_text
            || self.line_ending != self.saved_line_ending
            || self.has_bom != self.saved_bom;
        let (lines, chars) = compute_counts(&self.text);
        self.cached_line_count = lines;
        self.cached_char_count = chars;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn toggle_line_ending(&mut self) {
        self.line_ending = self.line_ending.toggle();
        self.sync_dirty();
    }

    pub fn toggle_bom(&mut self) {
        self.has_bom = !self.has_bom;
        self.sync_dirty();
    }

    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }

    pub fn window_title(&self) -> String {
        match &self.path {
            Some(_) => {
                if self.dirty {
                    format!("{} • — Notepad_Mac", self.display_name())
                } else {
                    format!("{} — Notepad_Mac", self.display_name())
                }
            }
            None => {
                if self.dirty {
                    "Notepad_Mac •".to_owned()
                } else {
                    "Notepad_Mac".to_owned()
                }
            }
        }
    }

    pub fn encoding_label(&self) -> &'static str {
        if self.has_bom { "UTF-8 BOM" } else { "UTF-8" }
    }

    /// O(1) cached character count.
    pub fn char_count(&self) -> usize {
        self.cached_char_count
    }

    /// O(1) cached line count.
    pub fn line_count(&self) -> usize {
        self.cached_line_count
    }
}

#[inline]
fn compute_counts(text: &str) -> (usize, usize) {
    let bytes = text.as_bytes();
    let lines = bytes.iter().filter(|&&b| b == b'\n').count() + 1;
    // Fast path: for pure ASCII text (most notes & code), byte length == char count (O(1) after check).
    let chars = if text.is_ascii() {
        bytes.len()
    } else {
        text.chars().count()
    };
    (lines, chars)
}

/// Computes 1-based `(line, col)` for a character index (matching `egui::text::CCursor::index`).
pub fn line_col_at_char_idx(text: &str, char_idx: usize) -> (usize, usize) {
    // Fast SIMD-friendly byte path for pure ASCII documents.
    if text.is_ascii() {
        let bytes = text.as_bytes();
        let limit = char_idx.min(bytes.len());
        let prefix = &bytes[..limit];
        let mut line = 1usize;
        let mut last_nl = None;
        for (i, &b) in prefix.iter().enumerate() {
            if b == b'\n' {
                line += 1;
                last_nl = Some(i);
            }
        }
        let col = match last_nl {
            Some(pos) => limit - pos,
            None => limit + 1,
        };
        return (line, col);
    }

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

/// Returns the character index of the start of a 1-based line number (clamped to the last line).
pub fn char_idx_at_line(text: &str, target_line: usize) -> usize {
    if target_line <= 1 {
        return 0;
    }

    if text.is_ascii() {
        let bytes = text.as_bytes();
        let mut current_line = 1usize;
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                current_line += 1;
                if current_line == target_line {
                    return i + 1;
                }
            }
        }
        return bytes.len();
    }

    let mut current_line = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if ch == '\n' {
            current_line += 1;
            if current_line == target_line {
                return i + 1;
            }
        }
    }

    text.chars().count()
}

/// Finds all non-overlapping occurrences of `query` in `text`, returning character-index spans.
/// Uses zero-allocation byte fast-paths for case-sensitive and ASCII searches.
pub fn find_matches(text: &str, query: &str, case_sensitive: bool) -> Vec<FindMatch> {
    if query.is_empty() || text.is_empty() {
        return Vec::new();
    }

    // Fast path 1: case-sensitive UTF-8 search with zero Vec<char> allocation.
    if case_sensitive {
        let query_chars = query.chars().count();
        let mut matches = Vec::new();
        let mut last_byte = 0usize;
        let mut last_char = 0usize;

        for (byte_pos, _) in text.match_indices(query) {
            let delta = &text[last_byte..byte_pos];
            last_char += if delta.is_ascii() {
                delta.len()
            } else {
                delta.chars().count()
            };
            last_byte = byte_pos;
            matches.push(FindMatch {
                start_char: last_char,
                end_char: last_char + query_chars,
            });
        }
        return matches;
    }

    // Fast path 2: case-insensitive pure ASCII search with zero Vec<char> allocation.
    if text.is_ascii() && query.is_ascii() {
        let hay = text.as_bytes();
        let needle = query.as_bytes();
        if needle.len() > hay.len() {
            return Vec::new();
        }
        let first_lo = needle[0].to_ascii_lowercase();
        let first_hi = needle[0].to_ascii_uppercase();
        let mut matches = Vec::new();
        let mut i = 0;
        let end = hay.len() - needle.len();
        while i <= end {
            let b = hay[i];
            if (b == first_lo || b == first_hi)
                && hay[i..i + needle.len()].eq_ignore_ascii_case(needle)
            {
                matches.push(FindMatch {
                    start_char: i,
                    end_char: i + needle.len(),
                });
                i += needle.len();
            } else {
                i += 1;
            }
        }
        return matches;
    }

    // Unicode case-insensitive fallback.
    let needle: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let haystack: Vec<char> = text
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect();
    if needle.len() > haystack.len() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    let mut i = 0;
    while i + needle.len() <= haystack.len() {
        if haystack[i..i + needle.len()] == needle[..] {
            matches.push(FindMatch {
                start_char: i,
                end_char: i + needle.len(),
            });
            i += needle.len();
        } else {
            i += 1;
        }
    }
    matches
}

pub fn replace_match(text: &mut String, m: FindMatch, replacement: &str) {
    let start_byte = char_to_byte_idx(text, m.start_char);
    let end_byte = char_to_byte_idx(text, m.end_char);
    text.replace_range(start_byte..end_byte, replacement);
}

pub fn replace_all(text: &mut String, query: &str, replacement: &str, case_sensitive: bool) -> usize {
    let matches = find_matches(text, query, case_sensitive);
    let count = matches.len();
    for m in matches.into_iter().rev() {
        replace_match(text, m, replacement);
    }
    count
}

pub fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
    if text.is_ascii() {
        return char_idx.min(text.len());
    }
    text.char_indices()
        .nth(char_idx)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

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
        assert!(doc.is_blank_untitled());
        assert_eq!(doc.display_name(), "Untitled");
        assert_eq!(doc.window_title(), "Notepad_Mac");
        assert_eq!(doc.line_count(), 1);
        assert_eq!(doc.char_count(), 0);
    }

    #[test]
    fn dirty_state_tracks_edits_and_reverts() {
        let mut doc = Document::new();
        doc.text.push_str("hello");
        doc.sync_dirty();
        assert!(doc.is_dirty());
        assert!(!doc.is_blank_untitled());
        assert_eq!(doc.char_count(), 5);
        assert_eq!(doc.window_title(), "Notepad_Mac •");

        doc.text.clear();
        doc.sync_dirty();
        assert!(!doc.is_dirty());
        assert_eq!(doc.char_count(), 0);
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
        assert_eq!(doc.line_count(), 3);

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
    fn line_col_and_goto_line_handle_ascii_and_unicode() {
        let ascii = "abc\ndefg\nhi";
        assert_eq!(line_col_at_char_idx(ascii, 0), (1, 1));
        assert_eq!(line_col_at_char_idx(ascii, 3), (1, 4));
        assert_eq!(line_col_at_char_idx(ascii, 4), (2, 1));
        assert_eq!(line_col_at_char_idx(ascii, 9), (3, 1));
        assert_eq!(char_idx_at_line(ascii, 2), 4);
        assert_eq!(char_idx_at_line(ascii, 3), 9);

        let s = "hello\ncafé 🙂\nend";
        assert_eq!(line_col_at_char_idx(s, 0), (1, 1));
        assert_eq!(line_col_at_char_idx(s, 5), (1, 6));
        assert_eq!(line_col_at_char_idx(s, 6), (2, 1));
        assert_eq!(line_col_at_char_idx(s, 12), (2, 7));
        assert_eq!(line_col_at_char_idx(s, 13), (3, 1));
        assert_eq!(char_idx_at_line(s, 1), 0);
        assert_eq!(char_idx_at_line(s, 2), 6);
        assert_eq!(char_idx_at_line(s, 3), 13);
        assert_eq!(char_idx_at_line(s, 99), s.chars().count());
    }

    #[test]
    fn find_and_replace_works_with_case_sensitivity_and_unicode() {
        let mut s = "Café note: Note the NOTE!".to_owned();
        let insensitive = find_matches(&s, "note", false);
        assert_eq!(insensitive.len(), 3);

        let sensitive = find_matches(&s, "Note", true);
        assert_eq!(sensitive.len(), 1);
        assert_eq!(
            sensitive[0],
            FindMatch {
                start_char: 11,
                end_char: 15
            }
        );

        let replaced = replace_all(&mut s, "note", "memo", false);
        assert_eq!(replaced, 3);
        assert_eq!(s, "Café memo: memo the memo!");
    }

    #[test]
    fn large_document_find_and_line_col_are_fast() {
        let big = "Quick brown fox jumps over the lazy dog.\n".repeat(10_000); // ~410 KB
        let start = Instant::now();
        let m1 = find_matches(&big, "fox", true);
        let m2 = find_matches(&big, "FOX", false);
        let lc = line_col_at_char_idx(&big, big.len() - 5);
        let elapsed = start.elapsed();

        assert_eq!(m1.len(), 10_000);
        assert_eq!(m2.len(), 10_000);
        assert_eq!(lc, (10_000, 37));
        assert!(
            elapsed.as_millis() < 250,
            "expected fast scan on 410 KB doc, took {:?}",
            elapsed
        );
    }
}
