#!/usr/bin/env bash
# bundle_app.sh — Compila FamilyBook y crea FamilyBook.app con ícono para macOS
#
# Uso:
#   ./bundle_app.sh           → build release, bundle, lanzar
#   ./bundle_app.sh --debug   → build debug (más rápido), bundle, lanzar
#   ./bundle_app.sh --no-open → bundle sin abrir la app al final
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$ROOT_DIR"

DEBUG_MODE=0
NO_OPEN=0
for arg in "$@"; do
  case "$arg" in
    --debug)   DEBUG_MODE=1 ;;
    --no-open) NO_OPEN=1 ;;
  esac
done

APP_NAME="FamilyBook"
BUNDLE_DIR="$ROOT_DIR/output/${APP_NAME}.app"
CONTENTS="$BUNDLE_DIR/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RESOURCES_DIR="$CONTENTS/Resources"
ICONSET_DIR="$RESOURCES_DIR/${APP_NAME}.iconset"
ICNS_FILE="$RESOURCES_DIR/AppIcon.icns"
SVG_SRC="$ROOT_DIR/assets/app_icon.svg"

if [[ $DEBUG_MODE -eq 1 ]]; then
  echo "==> Compilando en modo debug..."
  cargo build
  BINARY_SRC="$ROOT_DIR/target/debug/familybook"
else
  echo "==> Compilando en modo release..."
  cargo build --release
  BINARY_SRC="$ROOT_DIR/target/release/familybook"
fi

echo "==> Creando estructura de bundle..."
rm -rf "$BUNDLE_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR" "$ICONSET_DIR"

echo "==> Generando ícono .icns desde SVG..."
PNG_BASE="$RESOURCES_DIR/icon_1024.png"

if command -v rsvg-convert &>/dev/null; then
  rsvg-convert -w 1024 -h 1024 "$SVG_SRC" -o "$PNG_BASE"
elif command -v magick &>/dev/null; then
  magick -background none -size 1024x1024 "$SVG_SRC" "$PNG_BASE"
elif command -v convert &>/dev/null; then
  convert -background none -size 1024x1024 "$SVG_SRC" "$PNG_BASE"
else
  echo "⚠️  No se encontró rsvg-convert ni ImageMagick."
  echo "   Instala con: brew install librsvg   o   brew install imagemagick"
  echo "   Generando ícono de fallback con Python..."
  PNG_BASE="$RESOURCES_DIR/icon_1024.png" python3 - <<'PYEOF'
import struct, zlib, os

def make_png(size, bg, tree, trunk):
    w = h = size
    rows = []
    for y in range(h):
        row = bytearray([0])  # filter none
        cx = w // 2
        for x in range(w):
            r, g, b, a = bg
            dx = x - cx
            # Three circles for canopy
            for (ox, oy, rad) in [(-w//7, h//3, w//4), (w//7, h//3, w//4), (0, h//4, w//3)]:
                if (dx - ox)**2 + (y - oy - h//10)**2 < rad**2:
                    r, g, b, a = tree; break
            # Trunk
            tw = w // 11
            if abs(dx) < tw and h*55//100 < y < h*82//100:
                r, g, b, a = trunk
            row += [r, g, b, a]
        rows.append(bytes(row))

    def chunk(tag, data):
        c = tag + data
        return struct.pack('>I', len(data)) + c + struct.pack('>I', zlib.crc32(c) & 0xffffffff)

    ihdr = struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)
    idat = zlib.compress(b''.join(rows))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IDAT', idat) + chunk(b'IEND', b'')

out = os.environ['PNG_BASE']
data = make_png(1024,
    bg=(40, 44, 52, 255),
    tree=(93, 187, 135, 255),
    trunk=(168, 136, 90, 255))
with open(out, 'wb') as f:
    f.write(data)
print(f"Ícono fallback: {out}")
PYEOF
fi

echo "==> Generando resoluciones del ícono..."
gen_icon() {
  sips -z "$1" "$1" "$PNG_BASE" --out "$ICONSET_DIR/${2}.png" \
       --setProperty format png > /dev/null 2>&1
}
gen_icon 16   "icon_16x16"
gen_icon 32   "icon_16x16@2x"
gen_icon 32   "icon_32x32"
gen_icon 64   "icon_32x32@2x"
gen_icon 128  "icon_128x128"
gen_icon 256  "icon_128x128@2x"
gen_icon 256  "icon_256x256"
gen_icon 512  "icon_256x256@2x"
gen_icon 512  "icon_512x512"
gen_icon 1024 "icon_512x512@2x"

iconutil -c icns "$ICONSET_DIR" -o "$ICNS_FILE"
rm -rf "$ICONSET_DIR" "$PNG_BASE"
echo "    Ícono: $ICNS_FILE"

echo "==> Escribiendo Info.plist..."
cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleIdentifier</key>
  <string>com.familybook.app</string>
  <key>CFBundleVersion</key>
  <string>1.0</string>
  <key>CFBundleShortVersionString</key>
  <string>1.0</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleExecutable</key>
  <string>familybook</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key>
  <true/>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
</dict>
</plist>
PLIST

echo "==> Copiando binario..."
cp "$BINARY_SRC" "$MACOS_DIR/familybook"

echo ""
echo "✓ Bundle listo: $BUNDLE_DIR"

if [[ $NO_OPEN -eq 0 ]]; then
  echo "==> Lanzando ${APP_NAME}.app..."
  open "$BUNDLE_DIR"
else
  echo "   Para lanzar: open \"$BUNDLE_DIR\""
fi
