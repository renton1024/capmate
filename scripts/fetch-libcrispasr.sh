#!/usr/bin/env bash
# Pre-download the platform-specific prebuilt libcrispasr (ggml / Qwen3-ASR
# runtime) so the application builds and ships fully offline.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/resources/lib"
CACHE="$ROOT/resources/.cache"
VERSION="0.8.61"
BASE="https://github.com/CrispStrobe/CrispASR/releases/download/v$VERSION"

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS" in
  MINGW*|MSYS*|CYGWIN*) OS="Windows" ;;
esac

case "$OS:$ARCH" in
  Darwin:arm64)     ASSET="libcrispasr-macos-arm64.tar.gz" ;;
  Darwin:x86_64)    ASSET="crispasr-macos-x86_64.tar.gz" ;;
  Linux:x86_64)     ASSET="libcrispasr-linux-x86_64.tar.gz" ;;
  Linux:aarch64|Linux:arm64) ASSET="libcrispasr-linux-arm64.tar.gz" ;;
  Windows:x86_64|Windows:AMD64) ASSET="libcrispasr-windows-x86_64.tar.gz" ;;
  *)
    echo "Unsupported platform for prebuilt libcrispasr: $OS/$ARCH" >&2
    exit 1
    ;;
esac

if [ -f "$DEST/.version" ] && [ "$(cat "$DEST/.version")" = "$VERSION" ]; then
  case "$OS" in
    Darwin) MAIN="libcrispasr.dylib" ;;
    Linux)  MAIN="libcrispasr.so" ;;
    Windows) MAIN="crispasr.dll" ;;
  esac
  if [ -e "$DEST/$MAIN" ]; then
    echo "[skip] libcrispasr $VERSION already present in $DEST"
    exit 0
  fi
fi

mkdir -p "$DEST" "$CACHE"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/capmate-libcrispasr.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

ARCHIVE="$CACHE/$ASSET"
if [ ! -f "$ARCHIVE" ]; then
  echo "[download] $ASSET"
  curl -fL --retry 3 --max-time 600 -o "$ARCHIVE.part" "$BASE/$ASSET"
  mv "$ARCHIVE.part" "$ARCHIVE"
fi

if [[ "$ASSET" == *.zip ]]; then
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$ARCHIVE" -d "$TMP"
  else
    powershell.exe -NoProfile -Command "Expand-Archive -Force '$ARCHIVE' '$TMP'" >/dev/null
  fi
else
  tar -xzf "$ARCHIVE" -C "$TMP"
fi

# Keep symlinks intact for macOS dylibs (libcrispasr.1.dylib -> 0.8.61, etc.).
find "$TMP" -type d -name lib -print0 | while IFS= read -r -d '' libdir; do
  cp -a "$libdir/." "$DEST/"
done

# The Windows archive has no `lib/` directory: its MSVC import library lives
# under `src/Release/` and the runtime DLLs under `bin/`.
if [ "$OS" = "Windows" ]; then
  find "$TMP" -type f -name '*.dll' -exec cp -f {} "$DEST/" \;
  find "$TMP" -type f -path '*/src/Release/crispasr.lib' -exec cp -f {} "$DEST/" \;
fi
find "$TMP" -maxdepth 3 \( -name LICENSE -o -name THIRD_PARTY_NOTICES.txt \) -print0 | while IFS= read -r -d '' doc; do
  cp -f "$doc" "$DEST/"
done

echo "$VERSION" > "$DEST/.version"
echo "[done] libcrispasr $VERSION -> $DEST"
ls -lh "$DEST" | head -30
