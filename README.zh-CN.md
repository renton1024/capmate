<div align="center">

<img src="assets/capmate-logo.svg" alt="Capmate" width="112" height="112">

# Capmate

**完全离线的跨平台录屏 / 录音与实时本地字幕工具**

自动采集麦克风与系统声音 · 本地 Whisper 实时字幕 · 可选屏幕/窗口录制 · TXT/SRT/VTT 转写文本 · 100% 离线运行。

基于 Rust 与 GPUI 构建，本地运行 Whisper large-v3-turbo。不调用云端、不收集遥测、运行时零下载。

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

Capmate 自动采集麦克风与系统播放声音，在本地实时转写，并将结果以全局置顶悬浮字幕的形式浮于任意应用之上。录屏是可选模式——纯录音、实时转写与字幕显示完全独立于视频采集与编码链路。

所有录音与文字仅保存在本机。ASR 模型、Silero VAD 模型与 FFmpeg 在构建打包阶段预置，运行时不联网、不下载任何资源。

## 功能亮点速览

- **免配置全自动音频**：自动跟随默认麦克风与系统输出并混音为 48 kHz 单声道，兼容被其他程序占用的麦克风，设备切换自动降级恢复。
- **本地实时语音转写**：内置 `Whisper large-v3-turbo Q5_0` + `Silero VAD`，先过滤音乐与噪声、杜绝幻觉字幕，每 0.5 秒刷新一次字幕。
- **真正透明的置顶字幕**：纯文字模式无黑条、无边框、无阴影；可切换可拖拽卡片，停顿后保持 6 秒，位置与字号可调。
- **按需录屏，纯音频独立运行**：每次选择指定屏幕或窗口；纯录音模式不启动视频编码，录屏时画面与混音同步封装为单个 MP4。
- **紧凑自适应界面**：主窗口随面板自动伸缩，历史字幕一键折叠，支持最小化到任务栏/Dock 与顶部小窗（双击恢复）。
- **完整本地产物**：`WAV` / `MP4` 与 `TXT`、`SRT`、`VTT` 同步保存；左侧 TAB 设置、全局快捷键，Metal / CUDA / Vulkan 加速并自动降级 CPU。

## 核心亮点

<table>
  <tr>
    <td width="33%" valign="top">
      <strong>全自动音频采集，无需选择设备</strong><br>
      自动跟随默认麦克风与默认系统输出，混音为 48 kHz 单声道；麦克风被其他程序占用时兼容并发采集，设备不可用或切换时自动降级与恢复。
    </td>
    <td width="33%" valign="top">
      <strong>实时本地语音转写</strong><br>
      内置 <code>Whisper large-v3-turbo (Q5_0)</code> 与 <code>Silero VAD</code>。VAD 先过滤音乐、提示音与环境噪声，仅对真实人声推理；语句级流式处理每 0.5 秒刷新悬浮字幕，仅在自然停顿或语句结束时提交权威文本，中文完整不漏字、无噪声幻觉字幕。
    </td>
    <td width="33%" valign="top">
      <strong>全局置顶悬浮字幕</strong><br>
      支持可拖拽的「悬浮卡片」与完全透明的「纯文字」样式，后者无底色、无边框、无阴影，不留黑色长条。停顿后字幕保持 6 秒；位置与字号均可在设置中调整。
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <strong>可选屏幕与窗口录制</strong><br>
      每次开始录屏前手动选择指定屏幕或窗口；纯音频模式不会启动视频采集与编码。开启录屏时画面与混音同步封装为单个 MP4。
    </td>
    <td width="33%" valign="top">
      <strong>紧凑且自适应的界面</strong><br>
      主窗口高度随面板展开/收起自动调整；历史字幕面板一键折叠；可最小化到任务栏 / Dock，或收起为顶部矩形小窗（双击小窗恢复主界面）。
    </td>
    <td width="33%" valign="top">
      <strong>结构化产物与图形化设置</strong><br>
      纯音频输出 <code>WAV</code>，录屏输出 <code>MP4</code>；转写文本同时保存 <code>TXT</code>、<code>SRT</code>、<code>VTT</code>。左侧 TAB 分类设置窗口覆盖保存路径、录制参数、转写参数与字幕外观。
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
        WHISPER["Whisper large-v3-turbo<br/>11 秒上下文 / 0.5 秒步进"]
        FILTER["幻觉过滤与对齐"]
        VAD --> WHISPER --> FILTER
    end

    RING --> VAD
    FILTER -->|"实时假设"| OVERLAY["全局置顶<br/>悬浮字幕窗口"]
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

从 [Releases](https://github.com/renton1024/capmate/releases/latest) 下载对应平台的预构建包。每个发行版均自带模型与 FFmpeg，解压即用，首次启动无需联网下载。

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

# 1. 预置构建期资源（模型 + FFmpeg；仅构建时下载，运行时零下载）
./scripts/fetch-models.sh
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

## 隐私优先

- **运行时零联网**：模型与 FFmpeg 均在打包阶段内置。
- **不上传、不遥测、不统计**：音频与转写文字只写入用户指定的本地目录。
- **纯本地推理**：Whisper large-v3-turbo Q5_0，支持 Metal / CUDA / Vulkan 加速或 CPU 降级。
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
├── resources/               # 构建期内置模型与 FFmpeg（不入库）
│   ├── models/
│   └── bin/
├── scripts/                 # 资源预置与离线打包脚本
├── src/
│   ├── actions.rs           # 原生菜单、Action 与优雅退出
│   ├── asr/                 # Silero VAD、流式 Whisper、对齐与幻觉过滤
│   ├── audio/               # 自动音频采集与环形缓冲
│   ├── capture/             # 屏幕/窗口枚举与视频帧采集
│   ├── config.rs            # 内置资源与输出路径解析
│   ├── hotkey.rs            # 全局快捷键
│   ├── mux/                 # WAV 写入、FFmpeg 编码与 MP4 封装
│   ├── session/             # 多线程会话协调
│   ├── settings.rs          # 持久化配置与默认值
│   ├── state.rs             # GPUI 主线程状态桥接
│   ├── transcript/          # TXT / SRT / VTT 生成
│   └── ui/                  # 主窗口、小窗、设置、关于、悬浮字幕与窗口管理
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
| 本地推理 | [whisper-rs](https://crates.io/crates/whisper-rs) (whisper.cpp) + Silero VAD |
| 音视频编码封装 | [ffmpeg-sidecar](https://crates.io/crates/ffmpeg-sidecar) + 预置静态 FFmpeg |
| 全局快捷键 | [global-hotkey](https://crates.io/crates/global-hotkey) |
| 线程间通信 | [crossbeam-channel](https://crates.io/crates/crossbeam-channel)、[parking_lot](https://crates.io/crates/parking_lot) |
| 文件夹选择 | [rfd](https://crates.io/crates/rfd) |

## 自动构建与版本发布

推送 `v*.*.*` 标签会触发 [Release 工作流](.github/workflows/release.yml)：自动构建 macOS / Windows / Linux 三个平台的离线安装包，校验标签与 `Cargo.toml` 版本一致，从 `CHANGELOG.md` 提取对应版本的更新说明，并创建附带全部归档文件的 GitHub Release。也可在 Actions 页面手动点击 **Run workflow** 并填写版本号（如 `v0.3.5`）触发发布。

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
