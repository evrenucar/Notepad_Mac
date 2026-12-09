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
  <img src="https://img.shields.io/badge/Download-3.1%20MB-2ea043?style=flat-square" alt="3.1 MB" />
</p>

<p align="center">
  <img src="docs/assets/screenshot_dark.png" alt="Notepad_Mac Dark Theme" width="800" />
</p>

## Highlights

- **Launch & type:** Instant blank canvas — saving is always optional.
- **Separate windows by default:** Open unlimited windows side-by-side (`⌘N` / `+ New`). Enable **Tabbed Mode** anytime in Settings (`⌘,`).
- **5 themes:** Light, Dark, Warm Paper, Nord, and Solarized Dark with persistent preferences.
- **Core tools:** Inline Find & Replace (`⌘F` / `⌥⌘F`), Go To Line (`⌘L`), Word Wrap (`⌥Z`), Zoom (`⌘+`/`⌘-`/`⌘0`), Always on Top (`⌥⌘P`), and `F5` Time/Date.
- **Lightweight:** ~4.9 MB native Rust binary, ~0% idle CPU, crisp `SF Mono` typography.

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

**Option 1 — DMG (easiest):** Download `Notepad_Mac-v1.3.0-macos-arm64.dmg` from [Releases](../../releases), open it, and drag `Notepad_Mac.app` to `Applications`.  
*(First launch on macOS: if blocked as unnotarized, run `xattr -cr /Applications/Notepad_Mac.app` or Right-click → Open.)*

**Option 2 — Build from source:**
```bash
git clone https://github.com/evrenucar/Notepad_Mac.git
cd Notepad_Mac
./scripts/bundle.sh --install
```

**Updating later:** Download the new `.dmg` and drag into `Applications` (**Replace**), or run `git pull && ./scripts/bundle.sh --install`. Your settings (`~/Library/Application Support/Notepad_Mac/config.toml`) stay intact.
