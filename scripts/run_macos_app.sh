#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Este script es solo para macOS." >&2
  exit 1
fi

APP_NAME="FamilyBook"
APP_BUNDLE="${APP_NAME}.app"
DIST_DIR="dist"
APP_DIR="${DIST_DIR}/${APP_BUNDLE}"
BIN_PATH="target/release/familybook"
ICONSET_DIR="${DIST_DIR}/icon.iconset"
ICNS_PATH="${DIST_DIR}/${APP_NAME}.icns"

cargo build --release

rm -rf "$ICONSET_DIR"
mkdir -p "$ICONSET_DIR"
cp assets/icon_16x16.png "$ICONSET_DIR/icon_16x16.png"
cp assets/icon_16x16@2x.png "$ICONSET_DIR/icon_16x16@2x.png"
cp assets/icon_32x32.png "$ICONSET_DIR/icon_32x32.png"
cp assets/icon_32x32@2x.png "$ICONSET_DIR/icon_32x32@2x.png"
cp assets/icon_128x128.png "$ICONSET_DIR/icon_128x128.png"
cp assets/icon_128x128@2x.png "$ICONSET_DIR/icon_128x128@2x.png"
cp assets/icon_256x256.png "$ICONSET_DIR/icon_256x256.png"
cp assets/icon_256x256@2x.png "$ICONSET_DIR/icon_256x256@2x.png"
cp assets/icon_512x512.png "$ICONSET_DIR/icon_512x512.png"
cp assets/icon_512x512@2x.png "$ICONSET_DIR/icon_512x512@2x.png"
iconutil -c icns "$ICONSET_DIR" -o "$ICNS_PATH"

rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/familybook"
chmod +x "$APP_DIR/Contents/MacOS/familybook"
cp "$ICNS_PATH" "$APP_DIR/Contents/Resources/${APP_NAME}.icns"

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
  <dict>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>familybook</string>
    <key>CFBundleIdentifier</key>
    <string>dev.familybook.app</string>
    <key>CFBundleIconFile</key>
    <string>${APP_NAME}.icns</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>dev</string>
    <key>CFBundleVersion</key>
    <string>dev</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
  </dict>
</plist>
PLIST

open "$APP_DIR"
