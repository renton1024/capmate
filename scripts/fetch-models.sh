#!/usr/bin/env bash
# Pre-download the local ASR models into resources/models so the app ships with
# bundled assets and never downloads anything at runtime.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/resources/models"
ASR_BASE="https://huggingface.co/cstr/qwen3-asr-1.7b-GGUF/resolve/main"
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

fetch "$ASR_BASE/qwen3-asr-1.7b-q4_k.gguf" "qwen3-asr-1.7b-q4_k.gguf" "1607208832"
fetch "$VAD_BASE/ggml-silero-v5.1.2.bin" "ggml-silero-v5.1.2.bin" "885098"
