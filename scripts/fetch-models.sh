#!/usr/bin/env bash
# Pre-download the local ASR models into resources/models so the app ships with
# bundled assets and never downloads anything at runtime.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/resources/models"
WHISPER_BASE="https://huggingface.co/ggerganov/whisper.cpp/resolve/main"
VAD_BASE="https://huggingface.co/ggml-org/whisper-vad/resolve/main"
mkdir -p "$DEST"

fetch() {
  local url="$1"
  local name="$2"
  local expected="$3"
  local target="$DEST/$name"
  if [ -f "$target" ] && [ "$(stat -f%z "$target" 2>/dev/null || stat -c%s "$target")" = "$expected" ]; then
    echo "[skip] $name already present ($expected bytes)"
    return
  fi
  echo "[download] $name -> $target"
  curl -fL --retry 3 --continue-at - -o "$target.part" "$url"
  mv "$target.part" "$target"
  echo "[done] $name ($(stat -f%z "$target" 2>/dev/null || stat -c%s "$target") bytes)"
}

fetch "$WHISPER_BASE/ggml-large-v3-turbo-q5_0.bin" "ggml-large-v3-turbo-q5_0.bin" "574041195"
fetch "$VAD_BASE/ggml-silero-v5.1.2.bin" "ggml-silero-v5.1.2.bin" "885098"
