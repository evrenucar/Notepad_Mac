#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Notepad"
CARGO_BIN="notepad_mac"
VERSION="1.2.0"
BUNDLE_DIR="$ROOT_DIR/dist/${APP_NAME}.app"
ZIP_PATH="$ROOT_DIR/dist/${APP_NAME}-v${VERSION}-macos-arm64.zip"

export PATH="$HOME/.cargo/bin:$PATH"

cd "$ROOT_DIR"
cargo build --release

rm -rf "$BUNDLE_DIR" "$ZIP_PATH" "$ROOT_DIR/dist/Notepad_Mac.app"
mkdir -p "$BUNDLE_DIR/Contents/MacOS" "$BUNDLE_DIR/Contents/Resources"

cp "$ROOT_DIR/target/release/$CARGO_BIN" "$BUNDLE_DIR/Contents/MacOS/$APP_NAME"
cp "$ROOT_DIR/assets/Info.plist" "$BUNDLE_DIR/Contents/Info.plist"
cp "$ROOT_DIR/assets/AppIcon.icns" "$BUNDLE_DIR/Contents/Resources/AppIcon.icns"
chmod +x "$BUNDLE_DIR/Contents/MacOS/$APP_NAME"

# Validate Info.plist syntax
plutil -lint "$BUNDLE_DIR/Contents/Info.plist" >/dev/null

# Ad-hoc code sign for clean local macOS execution & Keychain identity
codesign --force --deep --sign - "$BUNDLE_DIR" >/dev/null 2>&1 || true

# Create distributable zip archive preserving macOS metadata
ditto -c -k --sequesterRsrc --keepParent "$BUNDLE_DIR" "$ZIP_PATH"

echo "Built bundle: $BUNDLE_DIR"
ls -lh "$BUNDLE_DIR/Contents/MacOS/$APP_NAME" "$ZIP_PATH"

if [[ "${1:-}" == "--install" ]]; then
    # Close any running previous instances before replacing /Applications/Notepad.app
    pkill -x "notepad_mac" 2>/dev/null || true
    pkill -x "$APP_NAME" 2>/dev/null || true
    sleep 0.3

    # Remove legacy underscore bundle if present so Spotlight has a single clean entry
    rm -rf "/Applications/Notepad_Mac.app"

    INSTALL_DIR="/Applications/${APP_NAME}.app"
    rm -rf "$INSTALL_DIR"
    cp -R "$BUNDLE_DIR" "$INSTALL_DIR"
    touch "$INSTALL_DIR"

    # Register with LaunchServices and trigger Spotlight indexing
    LSREG="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
    if [ -x "$LSREG" ]; then
        "$LSREG" -f "$INSTALL_DIR" >/dev/null 2>&1 || true
    fi
    mdimport "$INSTALL_DIR" >/dev/null 2>&1 || true
    echo "Installed and indexed for Spotlight: $INSTALL_DIR"
fi
