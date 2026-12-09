#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Notepad_Mac"
BIN_NAME="notepad_mac"
VERSION="1.1.0"
BUNDLE_DIR="$ROOT_DIR/dist/${APP_NAME}.app"
ZIP_PATH="$ROOT_DIR/dist/${APP_NAME}-v${VERSION}-macos-arm64.zip"

export PATH="$HOME/.cargo/bin:$PATH"

cd "$ROOT_DIR"
cargo build --release

rm -rf "$BUNDLE_DIR" "$ZIP_PATH"
mkdir -p "$BUNDLE_DIR/Contents/MacOS" "$BUNDLE_DIR/Contents/Resources"

cp "$ROOT_DIR/target/release/$BIN_NAME" "$BUNDLE_DIR/Contents/MacOS/$BIN_NAME"
cp "$ROOT_DIR/assets/Info.plist" "$BUNDLE_DIR/Contents/Info.plist"
if [ -f "$ROOT_DIR/assets/AppIcon.icns" ]; then
    cp "$ROOT_DIR/assets/AppIcon.icns" "$BUNDLE_DIR/Contents/Resources/AppIcon.icns"
fi
chmod +x "$BUNDLE_DIR/Contents/MacOS/$BIN_NAME"

# Ad-hoc code sign for clean local macOS execution & Keychain identity
codesign --force --deep --sign - "$BUNDLE_DIR" >/dev/null 2>&1 || true

# Create distributable zip archive preserving macOS metadata
ditto -c -k --sequesterRsrc --keepParent "$BUNDLE_DIR" "$ZIP_PATH"

echo "Built bundle: $BUNDLE_DIR"
ls -lh "$BUNDLE_DIR/Contents/MacOS/$BIN_NAME" "$ZIP_PATH"

if [[ "${1:-}" == "--install" ]]; then
    # Close any running instance before replacing /Applications/Notepad_Mac.app
    pkill -x "$BIN_NAME" 2>/dev/null || true
    sleep 0.3

    INSTALL_DIR="/Applications/${APP_NAME}.app"
    rm -rf "$INSTALL_DIR"
    cp -R "$BUNDLE_DIR" "$INSTALL_DIR"

    # Register with LaunchServices and trigger Spotlight indexing
    LSREG="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
    if [ -x "$LSREG" ]; then
        "$LSREG" -f "$INSTALL_DIR" >/dev/null 2>&1 || true
    fi
    mdimport "$INSTALL_DIR" >/dev/null 2>&1 || true
    echo "Installed and indexed for Spotlight: $INSTALL_DIR"
fi
