# Notepad_Mac

A lean, fast, Windows Notepad-inspired native macOS text editor written in Rust with `egui` (`eframe` + `rfd`).

## Features (Phase 1 MVP)
- **Instant blank canvas:** Launch and start typing immediately — saving is optional.
- **File operations:** New (`⌘N`), Open (`⌘O`), Save (`⌘S`), Save As (`⇧⌘S`), drag-and-drop, CLI file argument, and a clean Save / Don't Save / Cancel prompt on unsaved edits.
- **Notepad essentials:** Word Wrap (`⌥Z`), Zoom (`⌘+` / `⌘-` / `⌘0`), live Status Bar (`Ln`, `Col`, char count, zoom, `LF`/`CRLF`, `UTF-8`), Monospace/Proportional font toggle, Insert Time/Date (`F5`).
- **Curated Themes:** Classic Light, Refined Dark, Warm Paper, Nord, Solarized Dark, plus a one-click Light/Dark toggle.

## Roadmap
- **Phase 2:** Inline Find & Replace (`⌘F` / `⌥⌘F`), Go To Line (`⌘G`), multi-tab editing (`⌘T`), persistent settings.
- **Phase 3:** Encrypted draft vault (AEAD encryption with key in macOS Keychain) + **Restore Drafts** menu so unsaved notes closed without saving can be safely recovered later.

## Build & Run

```bash
# Run in development
cargo run

# Open a file directly
cargo run -- notes.txt

# Build release macOS .app bundle (dist/Notepad_Mac.app)
./scripts/bundle.sh
open dist/Notepad_Mac.app
```
