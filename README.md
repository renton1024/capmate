<div align="center">

<img src="assets/capmate-logo.svg" alt="Capmate" width="112" height="112">

# Capmate

**Offline-first screen & audio recorder with real-time, on-device ASR subtitles.**

Auto mic + system audio capture · local Whisper live subtitles · optional screen/window recording · TXT/SRT/VTT transcripts · 100% offline.

Built in Rust with GPUI. Powered by local Whisper large-v3-turbo. Zero cloud calls, zero telemetry, zero runtime downloads.

[![CI](https://github.com/renton1024/capmate/actions/workflows/ci.yml/badge.svg)](https://github.com/renton1024/capmate/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/renton1024/capmate?display_name=tag&style=flat-square)](https://github.com/renton1024/capmate/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/renton1024/capmate/total?style=flat-square)](https://github.com/renton1024/capmate/releases)
[![Rust](https://img.shields.io/badge/Rust-2024%20%7C%201.85%2B-orange?style=flat-square)](https://www.rust-lang.org/)
[![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue?style=flat-square)](#platform-support)
[![Offline](https://img.shields.io/badge/runtime-100%25%20offline-teal?style=flat-square)](#privacy-first)
[![License](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

**Language:** **English** | [简体中文](README.zh-CN.md)

</div>

---

Capmate captures your microphone and system audio automatically, transcribes speech locally in real time, and floats the result above any application as an always-on-top subtitle overlay. Recording the screen is optional — audio capture, live transcription, and subtitle display work independently of video encoding.

Everything you record and transcribe stays on your machine. The ASR model, Silero VAD model, and FFmpeg binary are bundled at build time; Capmate never contacts a server at runtime.

## At a Glance

- **Zero-setup audio** — Auto-follows the default mic and system output, mixes to 48 kHz mono, shares an occupied microphone, and degrades gracefully on device changes.
- **Real-time local ASR** — Bundled `Whisper large-v3-turbo Q5_0` + `Silero VAD`; filters music and noise so no hallucinated captions appear, with a 0.5 s subtitle refresh.
- **Truly transparent subtitles** — Always-on-top text-only overlay with no black bar, border, or shadow; switchable to a draggable card, with 6 s hold and adjustable size/position.
- **Screen recording on demand** — Pick a display or window; audio-only mode never starts video encoding; video and mixed audio mux into one MP4.
- **Compact, adaptable UI** — Auto-sizing main window, collapsible transcript history, minimize to Dock/taskbar, and a top mini-window (double-click to restore).
- **Complete local output** — `WAV` / `MP4` plus `TXT`, `SRT`, `VTT`; tabbed settings, global hotkeys, and Metal / CUDA / Vulkan acceleration with CPU fallback.

## Highlights

<table>
  <tr>
    <td width="33%" valign="top">
      <strong>Automatic audio, no device picking</strong><br>
      Follows the default microphone and default output automatically, mixes both into 48 kHz mono, and keeps working when the mic is held by another app. Falls back gracefully if a device disappears.
    </td>
    <td width="33%" valign="top">
      <strong>Real-time on-device transcription</strong><br>
      Bundled <code>Whisper large-v3-turbo (Q5_0)</code> + <code>Silero VAD</code>. VAD filters music, alerts and room noise before inference; sentence-level streaming refreshes the overlay every 0.5 s and commits authoritative text only on natural pauses.
    </td>
    <td width="33%" valign="top">
      <strong>Floating subtitle overlay</strong><br>
      Always-on-top, draggable card or fully transparent text-only mode with no background bar, border, or shadow. Subtitles hold for 6 seconds after speech stops; position and font size are adjustable.
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <strong>Optional screen &amp; window capture</strong><br>
      Pick a display or window before each recording. Pure-audio mode never starts the capture or video-encoding pipeline. Video and mixed audio are muxed into a single MP4.
    </td>
    <td width="33%" valign="top">
      <strong>Compact, adaptable interface</strong><br>
      A small main window whose height adapts to its panels, collapsible transcript history, minimize to Dock/taskbar, and a compact top mini-window (double-click to restore).
    </td>
    <td width="33%" valign="top">
      <strong>Structured output &amp; settings</strong><br>
      Save <code>WAV</code> (audio-only) or <code>MP4</code> (with video), plus <code>TXT</code>, <code>SRT</code> and <code>VTT</code> transcripts. Tabbed settings window for paths, codecs, language, and subtitle appearance.
    </td>
  </tr>
</table>

## Architecture

A multithreaded pipeline keeps the GPUI UI thread responsive while audio capture, VAD/ASR inference, and video encoding run concurrently.

```mermaid
flowchart LR
    subgraph Input["Audio Input (auto)"]
        MIC["Microphone<br/>Follow default"]
        SYS["System Output<br/>Follow default"]
    end
    MIC --> MIX["48 kHz Mono Mixer"]
    SYS --> MIX
    MIX --> WAV["WAV Writer"]
    MIX --> RING["ASR Ring Buffer<br/>backlog control"]

    subgraph Inference["Local ASR Thread"]
        VAD["Silero VAD<br/>speech gating"]
        WHISPER["Whisper large-v3-turbo<br/>11 s context / 0.5 s hop"]
        FILTER["Hallucination Filter<br/>&amp; Alignment"]
        VAD --> WHISPER --> FILTER
    end

    RING --> VAD
    FILTER -->|"Live hypothesis"| OVERLAY["Always-on-top<br/>Subtitle Window"]
    FILTER -->|"Committed segments"| STORE["Transcript Store<br/>TXT / SRT / VTT"]
    STORE --> HISTORY["Collapsible<br/>History Panel"]

    subgraph Optional["Optional Video Pipeline"]
        CAP["Display / Window<br/>Capture"] --> ENC["FFmpeg libx264"]
        WAV --> MUX["MP4 Muxer"]
        ENC --> MUX
    end
```

Hardware acceleration is detected automatically (Metal / CUDA / Vulkan) with a transparent CPU fallback. The same bundled quantized model is used on every machine; lower-spec devices degrade in speed, never in model size or offline capability.

## Getting Started

### Download a release

Download the prebuilt bundle for your platform from [Releases](https://github.com/renton1024/capmate/releases/latest). Each release is self-contained — models and FFmpeg are included, and no first-run download is required.

| Platform | Asset | Notes |
| --- | --- | --- |
| macOS (Apple Silicon) | `Capmate-vX.Y.Z-macos-arm64.zip` | Contains `Capmate.app`; drag to Applications |
| Windows (x86_64) | `Capmate-vX.Y.Z-windows-x86_64.zip` | Portable folder, run `capmate.exe` |
| Linux (x86_64) | `Capmate-vX.Y.Z-linux-x86_64.tar.gz` | Portable folder, run `./capmate` |

> **macOS Gatekeeper:** locally built / ad-hoc signed apps are not notarized. On first launch, right-click `Capmate.app` → **Open**, or run `xattr -dr com.apple.quarantine /Applications/Capmate.app`.

### Build from source

Requires a Rust toolchain (1.85+, edition 2024) and the usual platform GUI/audio build dependencies.

```bash
git clone https://github.com/renton1024/capmate.git
cd capmate

# 1. Prepare build-time assets (models + FFmpeg) — never downloaded at runtime
./scripts/fetch-models.sh
./scripts/fetch-ffmpeg.sh

# 2. Run
cargo run --release

# 3. Assemble a self-contained offline distribution
./scripts/package.sh
```

Output: `dist/Capmate.app` on macOS, `dist/capmate/` on Windows and Linux.

Run checks locally with:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `⌘ / Ctrl + ⇧ + R` | Start / stop recording |
| `⌘ / Ctrl + M` | Minimize to Dock / taskbar |
| `⌘ / Ctrl + ⇧ + M` | Collapse to top mini-window |
| `⌘ / Ctrl + 1` | Restore main window |
| `⌘ / Ctrl + ,` | Open settings |
| `⌘ / Ctrl + =` / `-` | Increase / decrease subtitle font size |
| `⌘ / Ctrl + H` | Show / hide floating subtitles |

All actions are also available from the native macOS / Windows / Linux menu bar.

## Platform Support

| Platform | Microphone &amp; system audio | Screen / window capture | Status |
| --- | --- | --- | --- |
| macOS | CoreAudio loopback + shared mic capture | Screen Recording (TCC) | Verified on Apple Silicon |
| Windows | WASAPI loopback + shared mic capture | Windows Graphics Capture / GDI | CI build; runtime verification welcome |
| Linux | PipeWire / PulseAudio monitor sources | X11 / portal capture | CI build; runtime verification welcome |

Permissions are requested **only when needed**: launching Capmate or using audio-only transcription shows no macOS permission prompt. Screen Recording is requested once when you explicitly enable screen capture.

## Privacy First

- **No network at runtime.** Models and FFmpeg are bundled during packaging.
- **No uploads, no telemetry, no analytics.** Audio and transcripts are written only to your chosen local folder.
- **On-device inference.** Whisper large-v3-turbo Q5_0 with Metal / CUDA / Vulkan acceleration or CPU fallback.
- **Local settings** live in `~/Library/Application Support/Capmate/settings.json` (macOS), `%APPDATA%\Capmate\settings.json` (Windows), or `$XDG_CONFIG_HOME/capmate/settings.json` (Linux). Default output directory is `~/Documents/Capmate/`.

Environment overrides: `CAPMATE_RESOURCES`, `CAPMATE_FFMPEG`, `CAPMATE_CONFIG_DIR`.

## Project Layout

```text
capmate/
├── assets/                  # Brand logo (SVG/PNG) and macOS app icon
├── resources/               # Build-time bundled models & FFmpeg (gitignored)
│   ├── models/
│   └── bin/
├── scripts/                 # Asset fetchers & offline packaging
├── src/
│   ├── actions.rs           # Native menus, actions, graceful shutdown
│   ├── asr/                 # Silero VAD, streaming Whisper, alignment, filters
│   ├── audio/               # Automatic capture & ring buffer
│   ├── capture/             # Display/window enumeration & frame capture
│   ├── config.rs            # Resource & output path resolution
│   ├── hotkey.rs            # Global shortcuts
│   ├── mux/                 # WAV writer, FFmpeg encoding & MP4 muxing
│   ├── session/             # Multithreaded pipeline coordination
│   ├── settings.rs          # Persistent configuration
│   ├── state.rs             # GPUI main-thread state bridge
│   ├── transcript/          # TXT / SRT / VTT generation
│   └── ui/                  # Main, mini, settings, about, subtitle & overlay windows
├── .github/workflows/       # CI and automated release workflows
├── Cargo.toml
├── CHANGELOG.md
├── LICENSE
└── README.md / README.zh-CN.md
```

## Built With Open Source

| Role | Crate / Project |
| --- | --- |
| GUI | [gpui-kit](https://crates.io/crates/gpui-kit), [gpui-component](https://crates.io/crates/gpui-component) |
| Screen &amp; window capture | [pinray](https://crates.io/crates/pinray) |
| Microphone &amp; system audio | [capture-system-or-process-audio](https://crates.io/crates/capture-system-or-process-audio) |
| Local inference | [whisper-rs](https://crates.io/crates/whisper-rs) / [whisper.cpp](https://github.com/ggml-org/whisper.cpp), Silero VAD |
| Media encoding | [ffmpeg-sidecar](https://crates.io/crates/ffmpeg-sidecar) + static FFmpeg |
| Global hotkeys | [global-hotkey](https://crates.io/crates/global-hotkey) |
| Concurrency | [crossbeam-channel](https://crates.io/crates/crossbeam-channel), [parking_lot](https://crates.io/crates/parking_lot) |

## Releases &amp; Automation

Pushing a `v*.*.*` tag triggers the [Release workflow](.github/workflows/release.yml), which builds macOS, Windows, and Linux bundles, verifies the tag against `Cargo.toml`, extracts the matching section from `CHANGELOG.md`, and publishes a GitHub Release with all archives attached. You can also trigger it manually via **Run workflow** and entering a tag such as `v0.3.4`.

## Contributing

Issues and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) first. Report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

Capmate is released under the [MIT License](LICENSE). Bundled third-party crates, models, and FFmpeg remain subject to their respective licenses.

---

<div align="center">
  <a href="README.zh-CN.md">阅读简体中文文档</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a> &nbsp;·&nbsp;
  <a href="https://github.com/renton1024/capmate/releases">Releases</a>
</div>
