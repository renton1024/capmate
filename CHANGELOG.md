# Changelog

All notable changes to Capmate are documented here. Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.4.1] - 2027-01-01

### Fixed
- Fixed several clipped UI edges: the third item of the audio source popup menu, the video encoding card in Settings → Recording, the Splash footer text, header icon buttons pressing against their borders, main-window height when both error and notice banners are shown, and long lines overflowing the history/subtitle panels.
- Fixed startup Splash timing: the native splash window is created before model loading begins, stays visible for at least 900 ms, and advances its displayed progress smoothly during blocking model initialization.
- Fixed repeated macOS screen-recording permission prompts: preflight before enumerating sources, a single authorization request, Chinese guidance with a one-click **Open System Settings** button, and a consistent ad-hoc bundle identifier (`local.capmate.app`).
- Fixed recording stop hanging on "Saving…": release the retained video sender before joining the FFmpeg encoder, add a 20 s encoder timeout fallback, and add a regression test (`encoder_finalizes_when_senders_drop`).
- Fixed subtitle layout and hold timing: sentence-final punctuation (。！？；!?; and standalone `.`) now always starts a new line, overlong lines wrap at clause punctuation or the overlay width instead of running off the edge, and live drafts keep the previous sentence on the row above; authoritative lines stay 4–12 s based on reading length and the final caption holds 15 s after speech stops; pending lines refresh the idle timer on promotion.
- Fixed audio-only recording being blocked when screen recording permission was inactive: it now degrades to pure audio with a concise notice. Long status banners wrap and grow the main window instead of being clipped.
- Fixed subtitle line breaking: sentence-final punctuation (。！？；!?; and standalone `.`) now always starts a new line, overlong sentences wrap at clause punctuation or the overlay's width limit, and completed sentences stay on the row above a growing draft. Added deterministic simulated-ASR timeline tests covering period/length wrapping, reading-time hold, and idle clearing.

### Changed
- Refreshed both READMEs and interface screenshots to match the current UI, and documented macOS 15+ split Screen & System Audio Recording / System Audio Only permissions.

## [0.4.0] - 2026-12-31

### Added
- 启动 Splash 窗体：真实上报「检查资源 → 初始化推理引擎 → 加载 Silero VAD → 预热内核 → 就绪」进度与状态，模型加载完成后自动切换至主界面。
- 主界面新增音源快捷小按钮：点击弹出轻量菜单，随时切换「全部 / 系统声音 / 麦克风」并即时生效。
- 主界面新增录屏快捷小按钮：点击弹出屏幕 / 窗口选择菜单，选定后自动开始同步录屏。
- 弹出式菜单基础设施（独立 PopUp 窗口，自动避让屏幕边界），替代旧的内嵌源选择器。
- 图文并茂的双语 README：新增 8 张来自真实打包版的界面截图、Hero 大图、界面一览表与架构 Mermaid 图。

### Changed
- 默认本地 ASR 模型切换为 `Qwen3-ASR-1.7B`（Q4_K 量化版），由 CrispASR (ggml) 运行时驱动，Metal / CUDA / Vulkan / CPU 自动选择；模型、VAD 与三平台预编译运行时均在构建期预置，运行时零联网。
- 重新规划极简主界面：移除系统已有的最小化按钮、离线标签、电平表、延迟胶囊与底部路径栏；只保留开始/停止、音源、录屏、顶部小窗与设置入口；历史字幕收起 / 展开时窗口高度精确自适应。
- 悬浮字幕改为纯文字：无背景、无边框、无原生阴影，直接拖拽文字即可移动位置；内容区恒定预留至少两行高度。
- 字幕队列重构为「第 1 行权威句（至少停留 3 秒）+ 第 2 行实时草稿（每 0.5 秒刷新）」，权威句排队不再阻塞实时草稿，静音后保持 6 秒。
- 流式 ASR 低延迟重构：Silero VAD 逐帧仅判语句起止，句内短停顿音频全部保留；新增 0.45 秒 pre-roll 保护句首辅音；提交使用完整语句而非截断窗口；音频环积压上限降至约 1 秒；模型加载后静音预热避免首句内核编译卡顿。
- 设置新增「录音音源」勾选：全都录制 / 仅录制系统播放中的声音 / 仅录制麦克风声音，支持录制中热切换；移除已无意义的字幕背景样式选项。
- 更新 GPUI 主线程刷新顺序（先更新实体再刷新窗口），消除透明字幕窗口偶发停留在旧帧的问题。

### Fixed
- 修复字幕实时性不足、流式漏字与字幕滞后严重的问题：草稿增长不再被模糊判重冻结、假设尾句不再被截成空串、句内停顿不再丢字、回放与语音基本同步。
- 修复重复字幕刷屏：临时假设与权威文本均经过幻觉 / 重复循环拦截，最近权威文本在悬浮层与 `txt/srt/vtt` 存档前双重去重。
- macOS 打包版补齐 `NSAudioCaptureUsageDescription`，修复系统播放声音无法采集的问题；权限受限时主动请求一次授权并给出可操作提示。
- 修复录音音源热切换后停止录制时 WAV 写入线程未退出导致的保存卡死。
- 修复 macOS 无标题字幕窗口残留的原生阴影与淡边框。

## [0.3.5] - 2026-12-31

### Changed
- 重新设计 Capmate 品牌 Logo：黑底银灰极简风格（双同心银白金属弧 + 中央声波条 + 青色实时指示点），替换此前对比偏生硬的蓝绿粗环版本。
- 由新的 `assets/capmate-logo.svg` 统一派生 1024×1024 透明 PNG 与 macOS `AppIcon.icns`，README 与三平台离线安装包同步使用新图标。
- 版本号提升至 `0.3.5`。

## [0.3.4] - 2026-12-30

### Fixed
- 全面修复界面重叠与裁切：设置页选项芯片取消换行塌陷、统一 `flex_shrink_0()`；关于窗口与设置「关于」页改为固定高度扁平容器，移除嵌套滚动与不稳定的 inline SVG/img 测量；主窗口、源选择器、历史字幕面板增加防挤压约束。
- 设置窗口高度调整至 580，转写与字幕页所有选项无需滚动即可完整显示；录屏源列表高度收紧，避免与底部状态栏冲突。
- 主窗口改为按面板状态自适应高度：收起历史字幕与录屏源时自动收缩，展开时自动增高，既节省空间又不再裁切控件。
- 修复主窗口与顶部小窗切换时旧窗口未真正关闭的问题：GPUI 0.3 的 `remove_window()` 仅清理内部状态，新增平台原生窗口关闭（macOS `NSWindow.close`、Windows `WM_CLOSE`、Linux X11 `WM_DELETE_WINDOW`），避免残留叠窗与小窗。

### Changed
- 版本号提升至 `0.3.4`。

## [0.3.3] - 2026-12-30

### Fixed
- 修复字幕消失太快：静音与停顿不再立即清空悬浮字幕，最后一条实时假设或权威文本在屏幕上保持 6 秒后才淡出；暂停说话时字幕持续可读。
- 修复透明背景字幕显示为长条黑色矩形：字幕窗口改用原生 GPUI 窗口，避开 gpui-component 根插件强制施加的不透明主题背景与窗口边框；透明背景样式现在无任何底色与阴影，默认样式改为透明背景。
- 修复每次启动都弹出权限授权：启动与被动刷新只做无弹窗的权限预检，不再调用 macOS `CGRequestScreenCaptureAccess`；仅在用户主动开启录屏模式或选择录屏源时才请求一次屏幕录制权限，纯录音与实时字幕启动全程零弹窗。

## [0.3.2] - 2026-12-30

### Fixed
- 彻底修复中文实时转写大量漏字、断句破碎的问题：用真实中文录音建立离线评估，定位到 3 秒短窗口 + 温度回退 + 不稳定草稿提交是根因；改为 Silero VAD 语句分段、11 秒上下文逐 0.5 秒解码、仅在语句结束/自然停顿时提交权威文本。
- 实时悬浮字幕仍按 0.5 秒步进更新当前语句假设，但草稿不再写入历史字幕与 txt/srt/vtt，避免草稿与定稿相互冲突、重复或丢字。
- 超长连续语音按最低能量停顿点切分，并加入跨段尾文本去重与整句级重复检测，抑制 Whisper 重复循环与切词。
- 收紧 Silero VAD 门槛（概率 0.75、连续 4 帧、占比 18%），纯音调/粉红噪声与音乐回归测试保持 0 条字幕。
- 新增中文录音端到端引擎测试：验证 AudioRing → ASR → 历史字幕 → txt/srt/vtt 保存链路。

## [0.3.1] - 2026-12-30

### Fixed
- 修复「没有说话却大量输出字幕」的噪声幻觉问题：启用随应用打包的 Silero VAD 语音门控，仅对真实人声运行 Whisper，音乐、系统音效、键盘声与底噪不再产生幻觉字幕。
- 重写流式确认算法：以已提交文本在滑动窗口中的后缀对齐替代简单前缀比较，并用相邻窗口双确认提交，消除标点抖动导致的整段丢弃与重复字幕。
- 固定 Greedy 温度 0 单次解码，避免温度回退带来的延迟暴涨与幻觉放大；增加常见幻觉短语与重复文本过滤。
- 历史字幕与保存的 txt/srt/vtt 使用同一套相邻片段合并结果，减少碎片条目。

## [0.3.0] - 2026-12-30

### Added
- 主界面支持最小化到系统任务栏 / Dock（标题栏按钮、主界面按钮、菜单与 `⌘/Ctrl+M`）。
- 新增顶部悬浮矩形小窗模式：可拖拽定位，双击小窗或点击展开按钮恢复主界面；支持 `⌘/Ctrl+⇧M` 收起、`⌘/Ctrl+1` 展开。
- 非透明「悬浮卡片」字幕支持拖拽移动；透明背景样式保持不可拖拽。

### Changed
- `QuitMode::Explicit`：关闭或替换主窗口不会退出应用，字幕与小窗继续运行。
- 主界面默认宽度调整至 520×440，为新增的最小化控件留出安全间距。

## [0.2.0] - 2026-12-30

### Added
- 主界面下方历史字幕面板支持一键收起 / 展开，并可在设置中选择默认状态。
- 悬浮字幕支持「悬浮卡片」与「透明背景（纯文字）」两种样式，可在设置中切换。
- 全新设置窗口：左侧 TAB 分类（通用与保存 / 录制参数 / 转写与字幕 / 关于），支持保存目录选择、音频/视频/文本保存开关、帧率、CRF 画质、编码速度、识别语言、推理线程、字幕样式与字号，并持久化到系统配置目录。
- 关于窗口，展示版本号、Logo、内置模型与运行时信息、开源许可。
- 项目 Logo（SVG / PNG），并接入 macOS `.app` 图标。
- 开源工程标准文件：`.gitignore`、`README.md`、`LICENSE`、`CHANGELOG.md`、`CONTRIBUTING.md`、`CODE_OF_CONDUCT.md`、`SECURITY.md`、`.editorconfig` 与 CI 工作流。

### Changed
- 主界面大幅精简与紧凑化，移除重复控件，控件间距重新排版以避免相互干涉；默认窗口尺寸缩小至 500×440。
- 配置参数从硬编码与环境变量改为统一的配置系统，设置变更即时生效于采集、编码、推理与落盘链路。
- 版本号提升至 `0.2.0`。

### Fixed
- 关闭视频保存后，主界面自动隐藏录屏开关，不再启动视频采集与编码线程。
- 关闭音频保存时，录屏模式仍使用临时 WAV 提供音轨，封装完成后自动清理临时文件。

## [0.1.0] - 2026-12-30

### Added
- 首个可用版本：Rust + GPUI / gpui-kit 界面，跨平台架构。
- 自动麦克风与系统声音采集、自动混音与设备降级。
- 屏幕 / 窗口选择与可选录屏模式。
- 内置 Whisper-large-v3-turbo (q5_0) 离线流式 ASR 与全局置顶字幕窗口。
- 实时字幕历史与 `txt` / `srt` / `vtt` 文本保存。
- 全局快捷键、原生菜单与优雅退出。
- 离线资源打包脚本与 macOS `.app` 打包。
