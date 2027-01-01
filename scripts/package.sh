#!/usr/bin/env bash
# Build-time packaging: assemble a self-contained Capmate distribution with
# bundled Qwen3-ASR-1.7B / Silero VAD models, CrispASR native runtime and the
# FFmpeg binary. No runtime downloads.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"
PROFILE="${CAPMATE_PROFILE:-release}"
OS="$(uname -s)"
EXE=""
case "$OS" in
  MINGW*|MSYS*|CYGWIN*) EXE=".exe" ;;
esac
BIN="$ROOT/target/$PROFILE/capmate$EXE"

if [ ! -f "$BIN" ]; then
  echo "Building $PROFILE binary..." >&2
  (cd "$ROOT" && cargo build --profile "$PROFILE")
fi

"$ROOT/scripts/fetch-models.sh"
"$ROOT/scripts/fetch-libcrispasr.sh"
"$ROOT/scripts/fetch-ffmpeg.sh"

rm -rf "$DIST"
mkdir -p "$DIST"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1)"
if [ -z "$VERSION" ]; then
  echo "Failed to read version from Cargo.toml" >&2
  exit 1
fi

if [ "$OS" = "Darwin" ]; then
  APP="$DIST/Capmate.app"
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/models" "$APP/Contents/Resources/bin" "$APP/Contents/Frameworks"
  cp "$BIN" "$APP/Contents/MacOS/capmate"
  cp "$ROOT/resources/models/qwen3-asr-1.7b-q4_k.gguf" "$ROOT/resources/models/ggml-silero-v5.1.2.bin" "$APP/Contents/Resources/models/"
  cp "$ROOT/resources/bin/"* "$APP/Contents/Resources/bin/"
  cp -a "$ROOT/resources/lib/." "$APP/Contents/Frameworks/"
  if [ -f "$ROOT/assets/AppIcon.icns" ]; then
    cp "$ROOT/assets/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
  fi
  if [ -f "$ROOT/assets/capmate-logo.png" ]; then
    cp "$ROOT/assets/capmate-logo.png" "$APP/Contents/Resources/logo.png"
  fi
  cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Capmate</string>
  <key>CFBundleIdentifier</key><string>local.capmate.app</string>
  <key>CFBundleExecutable</key><string>capmate</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>NSMicrophoneUsageDescription</key><string>Capmate 需要麦克风权限以录制并转写你的声音。</string>
  <key>NSAudioCaptureUsageDescription</key><string>Capmate 需要系统音频录制权限以采集正在播放的声音。</string>
  <key>NSScreenCaptureUsageDescription</key><string>Capmate 需要屏幕录制权限以采集系统声音与选定屏幕/窗口画面。</string>
</dict>
</plist>
PLIST
  # Sign the bundle with a stable ad-hoc identity matching CFBundleIdentifier.
  # Without an explicit bundle signature, macOS derives the identity from the
  # raw Mach-O ("capmate"), which conflicts with Info.plist and makes TCC
  # screen-recording grants inconsistent across rebuilds.
  if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - --identifier local.capmate.app "$APP" >/dev/null 2>&1 || true
  fi
  echo "Packaged: $APP (v$VERSION)"
else
  PORTABLE="$DIST/capmate"
  mkdir -p "$PORTABLE/resources/models" "$PORTABLE/resources/bin" "$PORTABLE/lib"
  cp "$BIN" "$PORTABLE/"
  cp "$ROOT/resources/models/qwen3-asr-1.7b-q4_k.gguf" "$ROOT/resources/models/ggml-silero-v5.1.2.bin" "$PORTABLE/resources/models/"
  cp "$ROOT/resources/bin/"* "$PORTABLE/resources/bin/"
  cp -a "$ROOT/resources/lib/." "$PORTABLE/lib/"
  # Windows DLL loader searches the executable's directory.
  if [ "$EXE" = ".exe" ]; then
    find "$ROOT/resources/lib" -maxdepth 1 -type f -name '*.dll' -exec cp -f {} "$PORTABLE/" \;
  fi
  if [ -f "$ROOT/assets/capmate-logo.png" ]; then
    cp "$ROOT/assets/capmate-logo.png" "$PORTABLE/logo.png"
  fi
  echo "Packaged: $PORTABLE (v$VERSION)"
fi
