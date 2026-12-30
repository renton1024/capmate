# Contributing to Capmate

感谢你愿意参与 Capmate！以下约定帮助保持代码简洁、模块化、跨平台且可维护。

## 开发前准备

1. Rust 1.85+（edition 2024）与平台构建工具链。
2. 预置构建期资源（运行时不会联网下载）：

```bash
./scripts/fetch-models.sh
./scripts/fetch-ffmpeg.sh
```

3. 运行检查与测试：

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --release
```

## 代码结构约定

- **模块边界**：音频采集、视频采集、ASR 推理、字幕渲染、文本持久化、编码封装、配置、状态、UI 各自独立，不跨模块直接共享可变全局状态。
- **不阻塞 UI 线程**：`AsyncApp::update_entity` 只用于发布不可变状态快照；所有采集、编码、推理、文件 IO 都在专用工作线程完成。
- **单文件规模**：避免超大文件；新增逻辑请按职责拆分到子模块，尽量让单个源文件保持在 300 行左右。
- **跨平台**：避免直接使用平台私有 API；确需区分时使用 `#[cfg(target_os = "...")]` 并保证 Windows / macOS / Linux 都有可用路径。
- **离线优先**：不得在运行时下载模型、FFmpeg 或其他必需资源；新增外部资源应通过 `scripts/` 在构建期预置并纳入打包脚本。
- **设置项**：新增用户可配置项时，请同时在 `src/settings.rs` 定义字段与默认值、在 `src/ui/settings_tabs.rs` 添加界面控件、在 `src/state.rs` 同步快照，并让对应工作线程真正读取该参数。

## 提交与 PR

- 一个 PR 聚焦一个变更，附简短说明与验证方式（在哪些平台运行过哪些检查）。
- 提交信息使用清晰的动词开头，例如 `Fix: 收起历史字幕后保持状态`、`Add: 透明字幕背景样式`。
- 更新用户可见行为时，同步更新 `README.md` 与 `CHANGELOG.md`。

## 报告问题

提交 Issue 时请附上操作系统与版本、Capmate 版本、复现步骤以及相关日志（可用 `RUST_LOG=capmate=debug` 启动以获取详细日志）。请勿在 Issue 中上传私人录音或转写内容。
