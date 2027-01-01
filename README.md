<div align="center">

<img src="assets/capmate-logo.svg" alt="Capmate" width="112" height="112">

# Capmate

**Offline-first screen &amp; audio recorder with real-time, on-device ASR subtitles.**

Auto mic + system audio capture · local Qwen3-ASR live subtitles · optional screen/window recording · TXT/SRT/VTT transcripts · 100% offline.

Built in Rust with GPUI. Powered by local Qwen3-ASR-1.7B. Zero cloud calls, zero telemetry, zero runtime downloads.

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

## Live subtitles, above anything you use

Capmate captures your microphone and system audio automatically, transcribes speech locally in real time, and floats the result above any application as text-only always-on-top subtitles. Recording the screen is optional — audio capture, live transcription, and subtitle display work independently of video encoding.

Everything you record and transcribe stays on your machine. The ASR model, Silero VAD model, and FFmpeg binary are bundled at build time; Capmate never contacts a server at runtime.

<p align="center">
  <img src="docs/screenshots/hero.png" alt="Capmate text-only live subtitles floating over a media player" width="900">
</p>
<p align="center"><em>Real-time, text-only subtitles floating over any window — no background bar, border, or shadow.</em></p>

## Highlights

| Area | Feature | What it does |
| --- | --- | --- |
| Audio | **Zero-setup audio** | Auto-follows the default mic and system output, mixes to 48 kHz mono, shares an occupied microphone, and degrades gracefully on device changes. Switch **All / System only / Mic only** on the fly without interrupting a recording. |
| ASR | **Real-time local ASR** | Bundled `Qwen3-ASR-1.7B (Q4_K)` + `Silero VAD`. VAD filters music, alerts and room noise before inference; sentence-level streaming refreshes the overlay every 0.5 s and commits authoritative text only on natural pauses. |
| Overlay | **Text-only floating subtitles** | Always-on-top pure text with no background, bar, border, or shadow. Drag the text itself to reposition; sentence-final punctuation always starts a new line and overlong lines wrap inside the overlay width, committed captions stay 4–12 s by sentence length, and the final caption holds for 15 s after speech stops. |
| Video | **Optional screen &amp; window capture** | Pick a display or window before each recording. Pure-audio mode never starts the capture or video-encoding pipeline. Video and mixed audio mux into a single MP4; if screen recording is not yet authorized, the picker shows a one-click link to macOS privacy settings instead of repeating permission prompts. |
| UI | **Minimal, adaptive UI** | Startup splash with real model-loading progress, auto-sizing main window that shrinks when the transcript collapses, quick audio/source menus, and a top mini-window (double-click to restore). |
| Output | **Complete local output** | `WAV` / `MP4` plus `TXT`, `SRT`, `VTT`; tabbed settings, global hotkeys, and Metal / CUDA / Vulkan acceleration with CPU fallback. |

## Interface at a Glance

Every screenshot below is from the real packaged app.

<table>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/main-window.png" alt="Minimal Capmate main window" width="420"></p>
      <p align="center"><strong>Minimal main window</strong><br>Start / stop, audio source, screen recording, mini-window and settings — nothing else. Height shrinks when history is collapsed.</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/audio-source-menu.png" alt="Audio source quick menu" width="420"></p>
      <p align="center"><strong>One-click audio source</strong><br>Pick All / System audio only / Microphone only from a small popup menu; changes apply immediately while recording.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/splash.png" alt="Startup splash with model loading progress" width="420"></p>
      <p align="center"><strong>Startup splash</strong><br>Real progress and status while bundled Qwen3-ASR-1.7B and Silero VAD load — no unexplained waiting.</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/history.png" alt="Collapsible transcript history panel" width="420"></p>
      <p align="center"><strong>Collapsible transcript history</strong><br>Recent committed sentences with timestamps; collapse the panel to shrink the window automatically.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/settings.png" alt="Settings window, General &amp; Save tab" width="420"></p>
      <p align="center"><strong>Settings — General &amp; Save</strong><br>Output folder and independent toggles for saving audio, video, and transcripts.</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/settings-audio.png" alt="Settings window, Recording tab" width="420"></p>
      <p align="center"><strong>Settings — Recording</strong><br>Checkbox audio source selection, optional screen recording, and FFmpeg video encoding parameters.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/mini-window.png" alt="Top mini-window" width="420"></p>
      <p align="center"><strong>Top mini-window</strong><br>Collapse the main UI into a 240 × 44 floating bar; double-click to restore.</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><strong>Screen &amp; window picker</strong><br>The recording button pops up a list of displays and windows. Select one to start capturing that exact surface; video and audio are muxed into one MP4. Before permission is granted, it shows a Chinese guide and an **Open System Settings** button.</p>
    </td>
  </tr>
</table>

## How It Works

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
        QWEN["Qwen3-ASR-1.7B Q4_K<br/>sentence-level streaming"]
        FILTER["Hallucination Filter<br/>&amp; Alignment"]
        VAD --> QWEN --> FILTER
    end

    RING --> VAD
    FILTER -->|"Live hypothesis"| OVERLAY["Always-on-top<br/>Text-only Subtitles"]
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

Download the prebuilt bundle for your platform from [Releases](https://github.com/renton1024/capmate/releases/latest). Each release is self-contained — models, runtime libraries, and FFmpeg are included, and no first-run download is required.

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

# 1. Prepare build-time assets (models, libcrispasr & FFmpeg) — never downloaded at runtime
./scripts/fetch-models.sh
./scripts/fetch-libcrispasr.sh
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

## Using Capmate

1. **Launch** — the splash shows real model-loading progress; Capmate then waits in standby with no permission prompts on audio-only startup.
2. **Click Start** (or press `⌘/Ctrl + ⇧ + R`) — microphone and system output are captured and mixed automatically, and floating subtitles appear above any app.
3. **Switch sources or add video** — use the small audio button for All / System only / Mic only, or the recording button to pick a screen or window to capture. On first use of screen capture, authorize Capmate via the **Open System Settings** button shown in the picker.
4. **Click Stop** — audio (`WAV`, plus `MP4` when video is enabled) and transcript (`TXT`, `SRT`, `VTT`) are saved to your chosen folder.

### Output files

```text
~/Documents/Capmate/
├── capmate-20261231-211300-audio.wav       # captured audio (always written)
├── capmate-20261231-211300-audio.txt       # plain text transcript
├── capmate-20261231-211300-audio.srt       # SubRip subtitles with timestamps
├── capmate-20261231-211300-audio.vtt       # WebVTT subtitles with timestamps
└── capmate-20261231-211300-video.mp4       # only when screen/window recording is enabled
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

> **macOS 15+ Fine-Grained Permissions:** **Screen & System Audio Recording** and **System Audio Only** are separate entries in Privacy & Security. Transcribing system audio needs only the latter; capturing a display or window requires Capmate to be enabled under the former (`Privacy & Security → Screen & System Audio Recording`). If a local rebuild (ad-hoc signing) changes the app's signature, toggle Capmate off and on again in that pane so the authorization rebinds to the current `Capmate.app`.

## Privacy First

- **No network at runtime.** Models, CrispASR runtime libraries, and FFmpeg are bundled during packaging.
- **No uploads, no telemetry, no analytics.** Audio and transcripts are written only to your chosen local folder.
- **On-device inference.** Qwen3-ASR-1.7B Q4_K via CrispASR (ggml) with Metal / CUDA / Vulkan acceleration or CPU fallback.
- **Local settings** live in `~/Library/Application Support/Capmate/settings.json` (macOS), `%APPDATA%\Capmate\settings.json` (Windows), or `$XDG_CONFIG_HOME/capmate/settings.json` (Linux). Default output directory is `~/Documents/Capmate/`.

Environment overrides: `CAPMATE_RESOURCES`, `CAPMATE_FFMPEG`, `CAPMATE_CONFIG_DIR`.

## Project Layout

```text
capmate/
├── assets/                  # Brand logo (SVG/PNG) and macOS app icon
├── docs/screenshots/        # Screenshots used in this README
├── resources/               # Build-time bundled models, runtime & FFmpeg (gitignored)
│   ├── models/
│   ├── lib/
│   └── bin/
├── scripts/                 # Asset fetchers & offline packaging
├── src/
│   ├── actions.rs           # Native menus, actions, graceful shutdown
│   ├── asr/                 # Silero VAD, streaming Qwen3-ASR, alignment, filters
│   ├── audio/               # Automatic capture & ring buffer
│   ├── capture/             # Display/window enumeration & frame capture
│   ├── config.rs            # Resource & output path resolution
│   ├── hotkey.rs            # Global shortcuts
│   ├── mux/                 # WAV writer, FFmpeg encoding & MP4 muxing
│   ├── session/             # Multithreaded pipeline coordination
│   ├── settings.rs          # Persistent configuration
│   ├── state.rs             # GPUI main-thread state bridge
│   ├── transcript/          # TXT / SRT / VTT generation
│   └── ui/                  # Main, splash, mini, menus, settings, about & subtitle windows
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
| Local inference | [CrispASR](https://github.com/CrispStrobe/CrispASR) (ggml), [Qwen3-ASR-1.7B](https://huggingface.co/Qwen/Qwen3-ASR-1.7B), Silero VAD |
| Media encoding | [ffmpeg-sidecar](https://crates.io/crates/ffmpeg-sidecar) + static FFmpeg |
| Global hotkeys | [global-hotkey](https://crates.io/crates/global-hotkey) |
| Concurrency | [crossbeam-channel](https://crates.io/crates/crossbeam-channel), [parking_lot](https://crates.io/crates/parking_lot) |

## Releases &amp; Automation

Pushing a `v*.*.*` tag triggers the [Release workflow](.github/workflows/release.yml), which builds macOS, Windows, and Linux bundles, verifies the tag against `Cargo.toml`, extracts the matching section from `CHANGELOG.md`, and publishes a GitHub Release with all archives attached. You can also trigger it manually via **Run workflow** and entering a tag such as `v0.4.0`.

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
