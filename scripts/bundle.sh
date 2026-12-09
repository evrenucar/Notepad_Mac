#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Notepad_Mac"
BIN_NAME="notepad_mac"
BUNDLE_DIR="$ROOT_DIR/dist/${APP_NAME}.app"

export PATH="$HOME/.cargo/bin:$PATH"

cd "$ROOT_DIR"
cargo build --release

rm -rf "$BUNDLE_DIR"
mkdir -p "$BUNDLE_DIR/Contents/MacOS" "$BUNDLE_DIR/Contents/Resources"

cp "$ROOT_DIR/target/release/$BIN_NAME" "$BUNDLE_DIR/Contents/MacOS/$BIN_NAME"
cp "$ROOT_DIR/assets/Info.plist" "$BUNDLE_DIR/Contents/Info.plist"
chmod +x "$BUNDLE_DIR/Contents/MacOS/$BIN_NAME"

# Ad-hoc code sign for clean local macOS execution
codesign --force --deep --sign - "$BUNDLE_DIR" >/dev/null 2>&1 || true

echo "Built bundle: $BUNDLE_DIR"
ls -lh "$BUNDLE_DIR/Contents/MacOS/$BIN_NAME"
