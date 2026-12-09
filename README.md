<p align="center">
  <img src="docs/assets/logo.png" alt="Notepad_Mac Logo" width="112" height="112" />
</p>

<h1 align="center">Notepad_Mac</h1>

<p align="center">
  A lean, fast, Windows Notepad-style plain-text editor for macOS, written in Rust.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.95%2B-orange?style=flat-square&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-black?style=flat-square&logo=apple" alt="macOS" />
  <img src="https://img.shields.io/badge/UI-egui-06B6D4?style=flat-square" alt="egui" />
  <img src="https://img.shields.io/badge/DMG-4.0%20MB-2ea043?style=flat-square" alt="4.0 MB DMG" />
</p>

<p align="center">
  <img src="docs/assets/screenshot_dark.png" alt="Notepad_Mac Dark Theme" width="800" />
</p>

## Highlights

- **Launch & type:** Instant blank canvas (~150 ms startup) — saving is always optional.
- **Separate windows by default:** Open unlimited windows side-by-side (`⌘N` / `+ New`). Enable **Tabbed Mode** or **Auto-Save** (off by default) anytime in Settings (`⌘,`).
- **5 themes & 7 native macOS fonts:** Light, Dark, Warm Paper, Nord, Solarized Dark; `SF Mono`, `Menlo`, `Monaco`, `Courier New`, `Clean Sans`, `Helvetica Neue`, and `Georgia` (11–24 pt) loaded lazily on demand.
- **Native workflows:** Finder **Open With** / double-click `.txt`, **Open Recent**, clickable Edit menu (`Undo/Redo/Cut/Copy/Paste/Select All`), inline Find & Replace (`⌘F`/`⌥⌘F`), Go To Line (`⌘L`), Word Wrap (`⌥Z`), Zoom, Always on Top (`⌥⌘P`), and `F5` Time/Date.
- **Optimized Rust core:** $O(1)$ cached line/char stats, cached zero-allocation ASCII Find, debounced resize saves, and ~0% idle CPU.

<table>
  <tr>
    <td width="50%" align="center">
      <strong>Light</strong><br />
      <img src="docs/assets/screenshot_light.png" alt="Light Theme" />
    </td>
    <td width="50%" align="center">
      <strong>Warm Paper</strong><br />
      <img src="docs/assets/screenshot_warm.png" alt="Warm Paper Theme" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Find &amp; Replace (Nord + Optional Tabs)</strong><br />
      <img src="docs/assets/screenshot_find.png" alt="Find and Replace" />
    </td>
    <td width="50%" align="center">
      <strong>Settings (⌘,)</strong><br />
      <img src="docs/assets/screenshot_settings.png" alt="Settings" />
    </td>
  </tr>
</table>

## Shortcuts

| Action | Key | Action | Key |
| :--- | :---: | :--- | :---: |
| New Window *(or Tab)* | `⌘N` | Find / Replace | `⌘F` / `⌥⌘F` |
| Open / Save / Save As | `⌘O` / `⌘S` / `⇧⌘S` | Go To Line | `⌘L` |
| Close | `⌘W` | Word Wrap | `⌥Z` |
| Settings | `⌘,` | Zoom In / Out / Reset | `⌘+` / `⌘-` / `⌘0` |
| Status Bar / Always on Top | `⌘/` / `⌥⌘P` | Time &amp; Date | `F5` |

## Install & Update

**Option 1 — DMG (easiest):** Download `Notepad_Mac-v1.4.0-macos-arm64.dmg` from [Releases](../../releases), open it, and drag `Notepad_Mac.app` to `Applications`.  
*(First launch on macOS: if blocked as unnotarized, run `xattr -cr /Applications/Notepad_Mac.app` or Right-click → Open.)*

**Option 2 — Build from source:**
```bash
git clone https://github.com/evrenucar/Notepad_Mac.git
cd Notepad_Mac
./scripts/bundle.sh --install
```

**Updating later:** Download the new `.dmg` and drag into `Applications` (**Replace**), or run `git pull && ./scripts/bundle.sh --install`. Your settings (`~/Library/Application Support/Notepad_Mac/config.toml`) stay intact.
