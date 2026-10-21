#!/bin/sh
# Build dist/ttlcd-<version>-x86_64.AppImage (ttlcd + bundled ffmpeg).
#   needs: cargo-zigbuild + zig (glibc 2.28 target, runs on older distros), appimagetool
#   FFMPEG=/path/to/static/ffmpeg  (default: vendor/linux/ffmpeg, then ~/.local/lib/ttlcd/ffmpeg)
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT"
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
FFMPEG=${FFMPEG:-}
[ -n "$FFMPEG" ] || for c in vendor/linux/ffmpeg "$HOME/.local/lib/ttlcd/ffmpeg"; do [ -x "$c" ] && FFMPEG=$c && break; done
[ -x "$FFMPEG" ] || { echo "ffmpeg not found (set FFMPEG=...)"; exit 1; }

cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28
BIN=target/x86_64-unknown-linux-gnu/release/ttlcd

APPDIR=$(mktemp -d)/ttlcd.AppDir
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/64x64/apps" "$APPDIR/usr/share/doc/ttlcd"
install -m 755 "$BIN" "$APPDIR/usr/bin/ttlcd"
install -m 755 "$FFMPEG" "$APPDIR/usr/bin/ffmpeg"
install -m 644 packaging/linux/ttlcd.desktop "$APPDIR/usr/share/applications/ttlcd.desktop"
install -m 644 packaging/linux/ttlcd.png "$APPDIR/usr/share/icons/hicolor/64x64/apps/ttlcd.png"
cp -r LICENSE LICENSES THIRD-PARTY-NOTICES.md README.md README.pt-BR.md "$APPDIR/usr/share/doc/ttlcd/"
cp packaging/linux/ttlcd.desktop packaging/linux/ttlcd.png "$APPDIR/"
ln -s ttlcd.png "$APPDIR/.DirIcon"
ln -s usr/bin/ttlcd "$APPDIR/AppRun"

mkdir -p dist
OUT="dist/ttlcd-$VER-x86_64.AppImage"
ARCH=x86_64 appimagetool --no-appstream "$APPDIR" "$OUT"
rm -rf "$(dirname "$APPDIR")"
chmod +x "$OUT"
sha256sum "$OUT"
