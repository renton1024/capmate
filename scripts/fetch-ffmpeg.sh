#!/usr/bin/env bash
# Build-time helper: place a bundled open-source FFmpeg binary in resources/bin/.
# The application never downloads anything at runtime.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/resources/bin"
mkdir -p "$DEST"

OS="$(uname -s)"
ARCH="$(uname -m)"
BIN="ffmpeg"
case "$OS" in
  Darwin)
    if [ "$ARCH" = "arm64" ]; then
      URL="https://github.com/eugeneware/ffmpeg-static/releases/download/b6.0/ffmpeg-darwin-arm64"
    else
      URL="https://github.com/eugeneware/ffmpeg-static/releases/download/b6.0/ffmpeg-darwin-x64"
    fi
    ;;
  Linux)
    if [ "$ARCH" = "aarch64" ] || [ "$ARCH" = "arm64" ]; then
      URL="https://github.com/eugeneware/ffmpeg-static/releases/download/b6.0/ffmpeg-linux-arm64"
    else
      URL="https://github.com/eugeneware/ffmpeg-static/releases/download/b6.0/ffmpeg-linux-x64"
    fi
    ;;
  MINGW*|MSYS*|CYGWIN*)
    BIN="ffmpeg.exe"
    URL="https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip"
    ;;
  *)
    echo "Unsupported OS: $OS" >&2
    exit 1
    ;;
esac

TARGET="$DEST/$BIN"
if [ -f "$TARGET" ] && [ -x "$TARGET" ]; then
  echo "[skip] $TARGET already present"
  exit 0
fi

echo "[download] $URL -> $TARGET"
if [[ "$URL" == *.zip ]]; then
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  curl -fL --retry 3 -o "$TMP/ffmpeg.zip" "$URL"
  unzip -j -o "$TMP/ffmpeg.zip" '*/bin/ffmpeg.exe' -d "$DEST" >/dev/null
else
  curl -fL --retry 3 -o "$TARGET.part" "$URL"
  mv "$TARGET.part" "$TARGET"
  chmod +x "$TARGET"
fi
echo "[done] $TARGET"
