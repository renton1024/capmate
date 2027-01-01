<div align="center">

<img src="assets/capmate-logo.svg" alt="Capmate" width="112" height="112">

# Capmate

**完全离线的跨平台录屏 / 录音与实时本地字幕工具**

自动采集麦克风与系统声音 · 本地 Qwen3-ASR 实时字幕 · 可选屏幕/窗口录制 · TXT/SRT/VTT 转写文本 · 100% 离线运行。

基于 Rust 与 GPUI 构建，本地运行 Qwen3-ASR-1.7B。不调用云端、不收集遥测、运行时零下载。

[![CI](https://github.com/renton1024/capmate/actions/workflows/ci.yml/badge.svg)](https://github.com/renton1024/capmate/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/renton1024/capmate?display_name=tag&style=flat-square)](https://github.com/renton1024/capmate/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/renton1024/capmate/total?style=flat-square)](https://github.com/renton1024/capmate/releases)
[![Rust](https://img.shields.io/badge/Rust-2024%20%7C%201.85%2B-orange?style=flat-square)](https://www.rust-lang.org/)
[![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue?style=flat-square)](#平台支持)
[![Offline](https://img.shields.io/badge/runtime-100%25%20offline-teal?style=flat-square)](#隐私优先)
[![License](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

**语言：** [English](README.md) | **简体中文**

</div>

---

## 浮在任意应用之上的实时字幕

Capmate 自动采集麦克风与系统播放声音，在本地实时转写，并将结果以全局置顶的纯文字字幕浮于任意应用之上。录屏是可选模式——纯录音、实时转写与字幕显示完全独立于视频采集与编码链路。

所有录音与文字仅保存在本机。ASR 模型、Silero VAD 模型与 FFmpeg 在构建打包阶段预置，运行时不联网、不下载任何资源。

<p align="center">
  <img src="docs/screenshots/hero.png" alt="Capmate 纯文字实时字幕浮于播放器之上" width="900">
</p>
<p align="center"><em>纯文字实时字幕浮于任意窗口之上——没有背景长条、没有边框、没有阴影。</em></p>

## 功能亮点

| 模块 | 亮点 | 说明 |
| --- | --- | --- |
| 音频 | **免配置全自动音频** | 自动跟随默认麦克风与系统输出并混音为 48 kHz 单声道，兼容被其他程序占用的麦克风，设备切换自动降级恢复；「全部 / 仅系统 / 仅麦克风」可在录制中即时热切换，不中断 WAV 与转写链路。 |
| 转写 | **本地实时语音转写** | 内置 `Qwen3-ASR-1.7B (Q4_K)` + `Silero VAD`。VAD 先过滤音乐、提示音与环境噪声，仅对真实人声推理；语句级流式处理每 0.5 秒刷新悬浮字幕，仅在自然停顿或语句结束时提交权威文本。 |
| 字幕 | **纯文字置顶字幕** | 只有文字，无背景、无黑条、无边框、无阴影；直接拖拽字幕文字即可移动位置，遇到句号等句末标点立即换行、句子过长时按标点或宽度自动折行并居中，权威字幕按句长停留 4–12 秒，说话结束后保持 15 秒，字号可调。 |
| 录屏 | **可选屏幕与窗口录制** | 每次开始录屏前手动选择指定屏幕或窗口；纯音频模式不会启动视频采集与编码。开启录屏时画面与混音同步封装为单个 MP4；若尚未授予屏幕录制权限，菜单会给出中文指引与「打开系统设置」按钮，不会反复弹窗。 |
| 界面 | **极简自适应界面** | 启动 Splash 显示真实模型加载进度；主窗口高度随历史字幕折叠/展开自动伸缩；右上角小按钮弹出音源与屏幕/窗口菜单，支持收起为顶部矩形小窗（双击恢复）。 |
| 产物 | **完整本地产物** | 纯音频输出 `WAV`，录屏输出 `MP4`；转写文本同时保存 `TXT`、`SRT`、`VTT`。左侧 TAB 设置、全局快捷键，Metal / CUDA / Vulkan 加速并自动降级 CPU。 |

## 界面一览

以下截图均来自真实打包后的应用程序。

<table>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/main-window.png" alt="极简主界面" width="420"></p>
      <p align="center"><strong>极简主界面</strong><br>仅保留开始/停止、音源、录屏、顶部小窗与设置按钮；收起历史字幕后窗口自动缩短。</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/audio-source-menu.png" alt="音源快速切换菜单" width="420"></p>
      <p align="center"><strong>一键切换音源</strong><br>点击小按钮弹出「全都录制 / 仅录制系统播放中的声音 / 仅录制麦克风声音」，选择即时生效。</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/splash.png" alt="启动 Splash 与模型加载进度" width="420"></p>
      <p align="center"><strong>启动 Splash</strong><br>真实展示内置 Qwen3-ASR-1.7B 与 Silero VAD 的加载阶段与进度，加载完成自动进入主界面。</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/history.png" alt="可折叠历史字幕面板" width="420"></p>
      <p align="center"><strong>可折叠历史字幕</strong><br>按时间戳展示已提交的转写语句；收起面板时主窗口高度同步缩短。</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/settings.png" alt="设置窗口：通用与保存" width="420"></p>
      <p align="center"><strong>设置 · 通用与保存</strong><br>自定义保存目录，独立开关是否保存音频、视频与转写文本。</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/settings-audio.png" alt="设置窗口：录制参数" width="420"></p>
      <p align="center"><strong>设置 · 录制参数</strong><br>勾选录音音源、启用可选录屏，并配置内置 FFmpeg 的画面编码参数。</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <p align="center"><img src="docs/screenshots/mini-window.png" alt="顶部矩形小窗" width="420"></p>
      <p align="center"><strong>顶部矩形小窗</strong><br>将主界面收起为 240 × 44 的顶部悬浮条，双击即可展开主界面。</p>
    </td>
    <td width="50%" valign="top">
      <p align="center"><strong>屏幕与窗口选择菜单</strong><br>点击录屏小按钮弹出屏幕 / 窗口列表，选定后即刻开始录制对应画面；音频与画面同步封装为单个 MP4。未授权时显示中文指引与「打开系统设置」按钮。</p>
    </td>
  </tr>
</table>

## 架构设计

多线程流水线保证 GPUI 界面线程始终流畅，音频采集、VAD / ASR 推理与视频编码并发运行。

```mermaid
flowchart LR
    subgraph Input["音频输入（全自动）"]
        MIC["麦克风<br/>跟随默认设备"]
        SYS["系统输出<br/>跟随默认设备"]
    end
    MIC --> MIX["48 kHz 单声道混音"]
    SYS --> MIX
    MIX --> WAV["WAV 落盘"]
    MIX --> RING["ASR 环形缓冲<br/>积压控制"]

    subgraph Inference["本地 ASR 线程"]
        VAD["Silero VAD<br/>语音门控"]
        QWEN["Qwen3-ASR-1.7B Q4_K<br/>语句级流式推理"]
        FILTER["幻觉过滤与对齐"]
        VAD --> QWEN --> FILTER
    end

    RING --> VAD
    FILTER -->|"实时假设"| OVERLAY["全局置顶<br/>纯文字悬浮字幕"]
    FILTER -->|"权威语句"| STORE["转写存储<br/>TXT / SRT / VTT"]
    STORE --> HISTORY["可折叠<br/>历史字幕面板"]

    subgraph Optional["可选视频流水线"]
        CAP["屏幕 / 窗口<br/>画面采集"] --> ENC["FFmpeg libx264"]
        WAV --> MUX["MP4 封装"]
        ENC --> MUX
    end
```

程序自动检测 Metal / CUDA / Vulkan 硬件加速，不可用时透明降级到 CPU。所有平台使用同一份内置量化模型；低配机器只做速度降级，不切换模型尺寸，也不损失离线能力。

## 快速开始

### 下载发行版

从 [Releases](https://github.com/renton1024/capmate/releases/latest) 下载对应平台的预构建包。每个发行版均自带模型、CrispASR 运行时与 FFmpeg，解压即用，首次启动无需联网下载。

| 平台 | 产物 | 说明 |
| --- | --- | --- |
| macOS (Apple Silicon) | `Capmate-vX.Y.Z-macos-arm64.zip` | 内含 `Capmate.app`，拖入「应用程序」即可 |
| Windows (x86_64) | `Capmate-vX.Y.Z-windows-x86_64.zip` | 便携目录，运行 `capmate.exe` |
| Linux (x86_64) | `Capmate-vX.Y.Z-linux-x86_64.tar.gz` | 便携目录，运行 `./capmate` |

> **macOS Gatekeeper 提示**：本地构建 / ad-hoc 签名的应用未经公证，首次打开请右键点击 `Capmate.app` →「打开」，或执行 `xattr -dr com.apple.quarantine /Applications/Capmate.app`。

### 从源码构建

需要 Rust 工具链（1.85+ / edition 2024）与对应平台的 GUI / 音频系统构建依赖。

```bash
git clone https://github.com/renton1024/capmate.git
cd capmate

# 1. 预置构建期资源（模型、CrispASR 运行时与 FFmpeg；仅构建时下载，运行时零下载）
./scripts/fetch-models.sh
./scripts/fetch-libcrispasr.sh
./scripts/fetch-ffmpeg.sh

# 2. 运行
cargo run --release

# 3. 打包为离线分发产物
./scripts/package.sh
```

macOS 产出 `dist/Capmate.app`，Windows / Linux 产出 `dist/capmate/` 便携目录。

本地检查命令：

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## 使用流程

1. **启动**：Splash 展示本地模型加载进度，完成后进入待命状态；纯音频启动时不会弹出 macOS 权限授权。
2. **点击「开始」**（或按 `⌘/Ctrl + ⇧ + R`）：自动采集麦克风与系统声音并混音，纯文字字幕随即浮现在任意应用之上。
3. **随时切换音源或开启录屏**：音源小按钮切换「全部 / 仅系统 / 仅麦克风」，录屏小按钮选择指定屏幕或窗口；首次录屏时如未授权，可通过菜单中的「打开系统设置」按钮完成授权。
4. **点击「停止」**：音频（`WAV`，开启录屏时另存 `MP4`）与转写文本（`TXT` / `SRT` / `VTT`）保存到设定目录。

### 输出文件示例

```text
~/Documents/Capmate/
├── capmate-20261231-211300-audio.wav       # 采集到的音频（始终保存）
├── capmate-20261231-211300-audio.txt       # 纯文本转写
├── capmate-20261231-211300-audio.srt       # 带时间戳的 SubRip 字幕
├── capmate-20261231-211300-audio.vtt       # 带时间戳的 WebVTT 字幕
└── capmate-20261231-211300-video.mp4       # 仅在开启屏幕/窗口录制时生成
```

## 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `⌘ / Ctrl + ⇧ + R` | 开始 / 停止录制 |
| `⌘ / Ctrl + M` | 最小化到 Dock / 任务栏 |
| `⌘ / Ctrl + ⇧ + M` | 收起到顶部小窗 |
| `⌘ / Ctrl + 1` | 展开主界面 |
| `⌘ / Ctrl + ,` | 打开设置 |
| `⌘ / Ctrl + =` / `-` | 增大 / 减小字幕字号 |
| `⌘ / Ctrl + H` | 显示 / 隐藏悬浮字幕 |

所有操作同时提供 macOS / Windows / Linux 原生菜单栏入口。

## 平台支持

| 平台 | 麦克风与系统声音 | 屏幕 / 窗口捕获 | 状态 |
| --- | --- | --- | --- |
| macOS | CoreAudio 回环 + 共享麦克风采集 | 屏幕录制权限 (TCC) | 已在 Apple Silicon 实机全流程验证 |
| Windows | WASAPI loopback + 共享麦克风采集 | Windows Graphics Capture / GDI | CI 构建通过，欢迎实机反馈 |
| Linux | PipeWire / PulseAudio 监控源 | X11 / 门户捕获 | CI 构建通过，欢迎实机反馈 |

权限按需请求：**仅启动程序或使用纯录音 + 实时字幕时，macOS 不会弹出任何权限授权**；只有用户主动开启录屏模式时才会请求一次「屏幕录制」权限。

> **macOS 15+ 细分权限说明**：「录屏与系统录音」与「仅系统录音」是两项独立授权。转写系统播放声音只需要后者；录制屏幕或窗口则必须在「系统设置 → 隐私与安全性 → 录屏与系统录音」中开启 Capmate。本地重新打包（ad-hoc 签名变化）后，如系统设置开关仍绑定旧二进制，将该开关**关闭再打开**即可重新绑定到当前 `Capmate.app`。

## 隐私优先

- **运行时零联网**：模型、CrispASR 运行时库与 FFmpeg 均在打包阶段内置。
- **不上传、不遥测、不统计**：音频与转写文字只写入用户指定的本地目录。
- **纯本地推理**：Qwen3-ASR-1.7B Q4_K，通过 CrispASR (ggml) 支持 Metal / CUDA / Vulkan 加速或 CPU 降级。
- **配置本地持久化**：
  - macOS：`~/Library/Application Support/Capmate/settings.json`
  - Windows：`%APPDATA%\Capmate\settings.json`
  - Linux：`$XDG_CONFIG_HOME/capmate/settings.json`
- 默认保存目录为 `~/Documents/Capmate/`（可在设置中修改）。
- 环境变量覆盖：`CAPMATE_RESOURCES`、`CAPMATE_FFMPEG`、`CAPMATE_CONFIG_DIR`。

## 目录结构

```text
capmate/
├── assets/                  # 品牌 Logo（SVG/PNG）与 macOS 应用图标
├── docs/screenshots/        # README 所用的真实界面截图
├── resources/               # 构建期内置模型、运行时与 FFmpeg（不入库）
│   ├── models/
│   ├── lib/
│   └── bin/
├── scripts/                 # 资源预置与离线打包脚本
├── src/
│   ├── actions.rs           # 原生菜单、Action 与优雅退出
│   ├── asr/                 # Silero VAD、流式 Qwen3-ASR、对齐与幻觉过滤
│   ├── audio/               # 自动音频采集与环形缓冲
│   ├── capture/             # 屏幕/窗口枚举与视频帧采集
│   ├── config.rs            # 内置资源与输出路径解析
│   ├── hotkey.rs            # 全局快捷键
│   ├── mux/                 # WAV 写入、FFmpeg 编码与 MP4 封装
│   ├── session/             # 多线程会话协调
│   ├── settings.rs          # 持久化配置与默认值
│   ├── state.rs             # GPUI 主线程状态桥接
│   ├── transcript/          # TXT / SRT / VTT 生成
│   └── ui/                  # 主窗口、Splash、小窗、菜单、设置、关于与悬浮字幕
├── .github/workflows/       # CI 与自动构建发布工作流
├── Cargo.toml
├── CHANGELOG.md
├── LICENSE
└── README.md / README.zh-CN.md
```

## 开源技术栈

| 用途 | 组件 |
| --- | --- |
| GUI | [gpui-kit](https://crates.io/crates/gpui-kit) / [gpui-component](https://crates.io/crates/gpui-component) |
| 屏幕与窗口捕获 | [pinray](https://crates.io/crates/pinray) |
| 麦克风与系统声音自动采集 | [capture-system-or-process-audio](https://crates.io/crates/capture-system-or-process-audio) |
| 本地推理 | [CrispASR](https://github.com/CrispStrobe/CrispASR) (ggml) + [Qwen3-ASR-1.7B](https://huggingface.co/Qwen/Qwen3-ASR-1.7B) + Silero VAD |
| 音视频编码封装 | [ffmpeg-sidecar](https://crates.io/crates/ffmpeg-sidecar) + 预置静态 FFmpeg |
| 全局快捷键 | [global-hotkey](https://crates.io/crates/global-hotkey) |
| 线程间通信 | [crossbeam-channel](https://crates.io/crates/crossbeam-channel)、[parking_lot](https://crates.io/crates/parking_lot) |
| 文件夹选择 | [rfd](https://crates.io/crates/rfd) |

## 自动构建与版本发布

推送 `v*.*.*` 标签会触发 [Release 工作流](.github/workflows/release.yml)：自动构建 macOS / Windows / Linux 三个平台的离线安装包，校验标签与 `Cargo.toml` 版本一致，从 `CHANGELOG.md` 提取对应版本的更新说明，并创建附带全部归档文件的 GitHub Release。也可在 Actions 页面手动点击 **Run workflow** 并填写版本号（如 `v0.4.0`）触发发布。

## 贡献

欢迎提交 Issue 与 Pull Request，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md) 与 [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)。安全问题请按 [SECURITY.md](SECURITY.md) 私下报告。

## 许可

本项目采用 [MIT License](LICENSE) 开源。所依赖的第三方组件、模型与 FFmpeg 分别遵循各自许可协议。

---

<div align="center">
  <a href="README.md">English</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">更新日志</a> &nbsp;·&nbsp;
  <a href="https://github.com/renton1024/capmate/releases">发行版</a>
</div>
