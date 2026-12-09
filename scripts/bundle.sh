#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Notepad_Mac"
CARGO_BIN="notepad_mac"
VERSION="1.3.0"
BUNDLE_DIR="$ROOT_DIR/dist/${APP_NAME}.app"
ZIP_PATH="$ROOT_DIR/dist/${APP_NAME}-v${VERSION}-macos-arm64.zip"
DMG_PATH="$ROOT_DIR/dist/${APP_NAME}-v${VERSION}-macos-arm64.dmg"

export PATH="$HOME/.cargo/bin:$PATH"

cd "$ROOT_DIR"
cargo build --release

rm -rf "$BUNDLE_DIR" "$ZIP_PATH" "$DMG_PATH" "$ROOT_DIR/dist/Notepad.app"
mkdir -p "$BUNDLE_DIR/Contents/MacOS" "$BUNDLE_DIR/Contents/Resources"

cp "$ROOT_DIR/target/release/$CARGO_BIN" "$BUNDLE_DIR/Contents/MacOS/$APP_NAME"
cp "$ROOT_DIR/assets/Info.plist" "$BUNDLE_DIR/Contents/Info.plist"
cp "$ROOT_DIR/assets/AppIcon.icns" "$BUNDLE_DIR/Contents/Resources/AppIcon.icns"
chmod +x "$BUNDLE_DIR/Contents/MacOS/$APP_NAME"

# Validate Info.plist syntax
plutil -lint "$BUNDLE_DIR/Contents/Info.plist" >/dev/null

# Ad-hoc code sign for clean local macOS execution
codesign --force --deep --sign - "$BUNDLE_DIR" >/dev/null 2>&1 || true

# Create distributable zip archive preserving macOS metadata
ditto -c -k --sequesterRsrc --keepParent "$BUNDLE_DIR" "$ZIP_PATH"

# Create drag-to-Applications compressed macOS DMG installer
DMG_STAGE="$(mktemp -d)"
trap 'rm -rf "$DMG_STAGE"' EXIT
cp -R "$BUNDLE_DIR" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
hdiutil create \
    -volname "$APP_NAME" \
    -srcfolder "$DMG_STAGE" \
    -ov \
    -format UDZO \
    "$DMG_PATH" >/dev/null

echo "Built bundle: $BUNDLE_DIR"
ls -lh "$BUNDLE_DIR/Contents/MacOS/$APP_NAME" "$DMG_PATH" "$ZIP_PATH"

if [[ "${1:-}" == "--install" ]]; then
    pkill -x "notepad_mac" 2>/dev/null || true
    pkill -x "Notepad" 2>/dev/null || true
    pkill -x "$APP_NAME" 2>/dev/null || true
    sleep 0.3

    rm -rf "/Applications/Notepad.app"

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
    echo "Installed: $INSTALL_DIR"
fi
