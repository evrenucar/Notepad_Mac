<p align="center">
  <img src="docs/assets/logo.png" alt="Notepad_Mac App Icon" width="128" height="128" />
</p>

<h1 align="center">Notepad_Mac</h1>

<p align="center">
  <strong>A lean, instant-launch, Windows Notepad-inspired native macOS editor in Rust.</strong><br />
  Launch, start typing immediately, optionally save — full separate windows by default, optional tabs in Settings, themes, and an encrypted draft vault.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.95%2B-orange?style=flat-square&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-black?style=flat-square&logo=apple" alt="macOS" />
  <img src="https://img.shields.io/badge/UI-egui%20%2F%20eframe-38A8FF?style=flat-square" alt="egui" />
  <img src="https://img.shields.io/badge/Vault-ChaCha20--Poly1305%20%2B%20Keychain-2ea043?style=flat-square" alt="Encrypted Vault" />
  <img src="https://img.shields.io/badge/Binary-4.9%20MB-6e7681?style=flat-square" alt="4.9 MB Binary" />
</p>

<p align="center">
  <img src="docs/assets/screenshot_dark.png" alt="Notepad_Mac Refined Dark Theme" width="820" />
</p>

---

## Visual Tour

<table>
  <tr>
    <td width="50%" align="center">
      <strong>Classic Light</strong><br />
      <img src="docs/assets/screenshot_light.png" alt="Classic Light Theme" />
    </td>
    <td width="50%" align="center">
      <strong>Warm Paper</strong><br />
      <img src="docs/assets/screenshot_warm.png" alt="Warm Paper Theme" />
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <strong>Find &amp; Replace + Optional Tabbed Mode (Nord)</strong><br />
      <img src="docs/assets/screenshot_find.png" alt="Find and Replace in Nord Theme" />
    </td>
    <td width="50%" align="center">
      <strong>Encrypted Draft Vault &amp; Restore</strong><br />
      <img src="docs/assets/screenshot_vault.png" alt="Encrypted Draft Vault" />
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <strong>Settings (⌘,) — Optional Tabbed Mode, Vault &amp; Appearance</strong><br />
      <img src="docs/assets/screenshot_settings.png" alt="Settings Modal" width="680" />
    </td>
  </tr>
</table>

---

## Why Notepad_Mac?

- **Zero-friction scratchpad:** Opens directly to a focused single-pane blank canvas — no tab bar clutter, no file picker modal, no rich-text surprises.
- **Full separate windows by default:** Press `⌘N` (or click `+ New`) to open as many independent windows side-by-side as you want without saving or closing previous notes. Opening a file (`⌘O`) or restoring a draft also opens cleanly in a new window when your current note has content.
- **Optional Tabbed Mode:** Prefer tabs? Enable **Tabbed Mode** anytime in **Settings** (`⌘,`).
- **Fast & lightweight:** ~4.9 MB stripped Rust release binary, on-demand GPU rendering (~0% idle CPU), crisp Retina `SF Mono` typography.
- **5 refined themes:** Classic Light, Refined Dark, Warm Paper, Nord, and Solarized Dark — plus a one-click Light/Dark toggle and persistent preferences (`~/Library/Application Support/Notepad_Mac/config.toml`).
- **Encrypted Draft Vault:** Close unsaved notes without losing them — drafts are encrypted at rest with **ChaCha20-Poly1305** using a 256-bit key stored in **macOS Keychain**, and can be restored anytime via **File → Restore Drafts…** (`⇧⌘R`) or auto-archived automatically on close.
- **Notepad classics:** Inline Find & Replace, Go To Line, Word Wrap toggle, Zoom (`70%–250%`), Always on Top, Insert Time/Date (`F5`), drag-and-drop file opening, and clickable `LF`/`CRLF` & `UTF-8`/`UTF-8 BOM` status bar controls.

---

## Keyboard Shortcuts

| Action | Shortcut | Action | Shortcut |
| :--- | :---: | :--- | :---: |
| New Window *(or New Tab in Tabbed Mode)* | `⌘N` | Find / Replace | `⌘F` / `⌥⌘F` |
| New Window *(always)* | `⇧⌘N` | Next / Prev Match | `⌘G` / `⇧⌘G` |
| Open File | `⌘O` | Go To Line | `⌘L` |
| Save / Save As | `⌘S` / `⇧⌘S` | Word Wrap | `⌥Z` |
| Close Window / Tab | `⌘W` | Zoom In / Out / Reset | `⌘+` / `⌘-` / `⌘0` |
| Settings | `⌘,` | Status Bar / Always on Top | `⌘/` / `⌥⌘P` |
| Restore Encrypted Drafts | `⇧⌘R` | Insert Time & Date | `F5` |

---

## Install

### Download Release (macOS Apple Silicon)
1. Download `Notepad_Mac-v1.1.0-macos-arm64.zip` from [Releases](../../releases).
2. Unzip and drag `Notepad_Mac.app` into `/Applications`.
3. Launch from **Spotlight** (`⌘Space` → `Notepad_Mac`) or open files from terminal:
   ```bash
   open -a Notepad_Mac notes.txt
   ```

### Build & Install from Source
```bash
git clone https://github.com/evrenucar/Notepad_Mac.git
cd Notepad_Mac

# Run tests & lints
cargo test && cargo clippy -- -D warnings

# Build release .app bundle and install to /Applications (with Spotlight indexing)
./scripts/bundle.sh --install
```

---

## Security: Encrypted Draft Vault

- **Cipher:** Authenticated encryption with **ChaCha20-Poly1305** (256-bit key, unique random 96-bit nonce per draft).
- **Key Storage:** Master key is generated via OS CSPRNG and stored exclusively in your **macOS Keychain** (`com.local.notepad-mac.vault`).
- **Storage:** Encrypted `.npvault` blobs live in `~/Library/Application Support/Notepad_Mac/vault/` with `0600` file permissions.
