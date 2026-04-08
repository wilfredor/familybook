#!/usr/bin/env bash
# build_windows.sh — Build FamilyBook for Windows (x86_64)
#
# Cross-compilation from macOS is NOT possible for this project.
# GPUI's build.rs uses #[cfg(target_os = "windows")] to compile DirectX HLSL
# shaders — meaning it MUST run on a real Windows host. cargo-xwin and mingw
# both fail at this step. This is a GPUI limitation, not a tooling one.
#
# ── USE GITHUB ACTIONS INSTEAD ──────────────────────────────────────────────
# Workflow:  .github/workflows/build_windows.yml
#
#   Option A — Manual trigger:
#     Go to GitHub → Actions → "Build Windows" → Run workflow
#
#   Option B — Push a version tag:
#     git tag v1.0.0 && git push origin v1.0.0
#
#   The .exe is uploaded as a downloadable artifact (30 days retention).
# ─────────────────────────────────────────────────────────────────────────────

echo "❌  Cannot cross-compile from macOS."
echo "    GPUI requires DirectX shader compilation (build.rs) which only runs on Windows."
echo ""
echo "✅  Use GitHub Actions:"
echo "    → github.com → Actions → 'Build Windows' → Run workflow"
echo "    → Or: git tag v1.0.0 && git push origin v1.0.0"
echo ""
echo "    Workflow file: .github/workflows/build_windows.yml"
exit 1

TARGET="x86_64-pc-windows-gnu"
BINARY_NAME="familybook"
OUT_DIR="dist/windows"

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; NC='\033[0m'
info()  { echo -e "${GREEN}[+]${NC} $*"; }
warn()  { echo -e "${YELLOW}[!]${NC} $*"; }
abort() { echo -e "${RED}[x]${NC} $*"; exit 1; }

# ── 1. rustup ────────────────────────────────────────────────────────────────
# Source cargo env if available (rustup may not be in PATH yet)
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

RUSTUP_BIN=$(command -v rustup 2>/dev/null || echo "$HOME/.cargo/bin/rustup")
if [ ! -x "$RUSTUP_BIN" ]; then
  warn "rustup not found. Homebrew rust does not support cross targets."
  warn "Install rustup (does NOT remove Homebrew rust):"
  echo ""
  echo "    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- --no-modify-path -y"
  echo "    source \"\$HOME/.cargo/env\""
  echo ""
  abort "Re-run this script after installing rustup."
fi
info "rustup: $RUSTUP_BIN"

RUSTUP_CARGO="$HOME/.cargo/bin/cargo"
if [ ! -x "$RUSTUP_CARGO" ]; then
  abort "\$HOME/.cargo/bin/cargo not found. Run: source \"\$HOME/.cargo/env\""
fi
info "rustup cargo: $RUSTUP_CARGO ($(${RUSTUP_CARGO} --version))"

# ── 2. Windows target ────────────────────────────────────────────────────────
if ! "$RUSTUP_BIN" target list --installed | grep -q "$TARGET"; then
  info "Adding target $TARGET..."
  "$RUSTUP_BIN" target add "$TARGET"
fi
info "Target $TARGET: OK"

# ── 3. mingw-w64 linker ──────────────────────────────────────────────────────
if ! command -v x86_64-w64-mingw32-gcc &>/dev/null; then
  info "Installing mingw-w64 via Homebrew..."
  brew install mingw-w64
fi
MINGW_GCC=$(command -v x86_64-w64-mingw32-gcc)
info "mingw-w64 gcc: $MINGW_GCC"

# ── 4. cargo linker config ───────────────────────────────────────────────────
CARGO_CONFIG=".cargo/config.toml"
mkdir -p .cargo

# Write only if the windows target linker entry is missing
if ! grep -q "x86_64-pc-windows-gnu" "$CARGO_CONFIG" 2>/dev/null; then
  info "Writing linker config to $CARGO_CONFIG..."
  cat >> "$CARGO_CONFIG" <<EOF

[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
ar     = "x86_64-w64-mingw32-ar"
EOF
fi

# ── 5. Build ─────────────────────────────────────────────────────────────────
info "Building $BINARY_NAME for $TARGET (release)..."
"$RUSTUP_CARGO" build --target "$TARGET" --release

# ── 6. Collect output ────────────────────────────────────────────────────────
mkdir -p "$OUT_DIR"
EXE="target/$TARGET/release/${BINARY_NAME}.exe"

if [ ! -f "$EXE" ]; then
  abort "Build succeeded but .exe not found at $EXE"
fi

cp "$EXE" "$OUT_DIR/"
info "Done! Binary: $OUT_DIR/${BINARY_NAME}.exe"
ls -lh "$OUT_DIR/${BINARY_NAME}.exe"
