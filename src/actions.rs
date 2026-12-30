//! Native application menu, GPUI actions, and in-app keybindings.

use crate::{
    hotkey,
    session::{Command, Session},
    settings,
    ui::{SessionHandle, about_window, settings_window, window_manager},
};
use gpui_kit::{App, KeyBinding, Menu, MenuItem};

gpui_kit::actions!(
    capmate,
    [
        ToggleRecording,
        ToggleVideoCapture,
        RefreshCaptureSources,
        SubtitleLarger,
        SubtitleSmaller,
        ToggleSubtitles,
        ToggleTranscript,
        OpenSettings,
        OpenOutputFolder,
        AboutApp,
        ShowShortcuts,
        MinimizeWindow,
        MinimizeToMini,
        RestoreMainWindow,
        CloseWindow,
        QuitApp,
    ]
);

pub fn register(cx: &mut App, session: Session) {
    // Global toggle (Cmd/Ctrl+Shift+R) is owned by global-hotkey so it works
    // even when Capmate is not focused; do not bind it again here.
    cx.bind_keys([
        KeyBinding::new("cmd-=", SubtitleLarger, None),
        KeyBinding::new("cmd--", SubtitleSmaller, None),
        KeyBinding::new("cmd-h", ToggleSubtitles, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("cmd-shift-m", MinimizeToMini, None),
        KeyBinding::new("cmd-1", RestoreMainWindow, None),
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-q", QuitApp, None),
    ]);

    let s = session.clone();
    cx.on_action(move |_: &ToggleRecording, _| s.toggle());
    let s = session.clone();
    cx.on_action(move |_: &ToggleVideoCapture, _| s.send(Command::ToggleVideo));
    let s = session.clone();
    cx.on_action(move |_: &RefreshCaptureSources, _| s.send(Command::RefreshSources));
    let s = session.clone();
    cx.on_action(move |_: &SubtitleLarger, _| {
        let size = s.snapshot().subtitle_font_size;
        s.send(Command::SetSubtitleFont(size + 2.0));
    });
    let s = session.clone();
    cx.on_action(move |_: &SubtitleSmaller, _| {
        let size = s.snapshot().subtitle_font_size;
        s.send(Command::SetSubtitleFont(size - 2.0));
    });
    let s = session.clone();
    cx.on_action(move |_: &ToggleSubtitles, _| s.send(Command::ToggleSubtitles));
    let s = session.clone();
    cx.on_action(move |_: &ToggleTranscript, _| s.send(Command::ToggleTranscript));
    cx.on_action(|_: &OpenSettings, cx| {
        settings_window::open(cx, cx.global::<SessionHandle>().0.clone());
    });
    cx.on_action(|_: &OpenOutputFolder, cx| {
        let dir = cx.global::<SessionHandle>().0.settings().output_dir;
        let _ = std::fs::create_dir_all(&dir);
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(dir).spawn();
        #[cfg(target_os = "windows")]
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    });
    cx.on_action(|_: &AboutApp, cx| about_window::open(cx));
    let s = session.clone();
    cx.on_action(move |_: &ShowShortcuts, _| {
        s.send(Command::ShowNotice(Some(format!(
            "快捷键：{} 开始或停止 · ⌘/Ctrl+M 最小化到任务栏 · ⌘/Ctrl+⇧M 顶部小窗 · ⌘/Ctrl+1 展开主界面 · ⌘/Ctrl+= / - 字幕字号 · ⌘/Ctrl+, 设置 · ⌘/Ctrl+Q 退出",
            hotkey::TOGGLE_HINT
        ))));
    });
    cx.on_action(|_: &MinimizeWindow, cx| {
        window_manager::minimize_to_taskbar(cx);
    });
    let s = session.clone();
    cx.on_action(move |_: &MinimizeToMini, cx| {
        window_manager::open_mini(cx, s.clone());
    });
    let s = session.clone();
    cx.on_action(move |_: &RestoreMainWindow, cx| {
        window_manager::open_main(cx, s.clone());
    });
    let s = session.clone();
    cx.on_action(move |_: &CloseWindow, cx| quit_after_idle(cx, s.clone()));

    let s = session.clone();
    cx.on_action(move |_: &QuitApp, cx| quit_after_idle(cx, s.clone()));

    cx.set_menus(build_menus());
    cx.on_app_quit(move |_| {
        session.shutdown_now();
        async {}
    })
    .detach();
}

fn quit_after_idle(cx: &mut App, session: Session) {
    session.shutdown_gracefully();
    let (tx, rx) = async_channel::bounded::<()>(1);
    let s = session.clone();
    let _ = std::thread::Builder::new()
        .name("capmate-quit".into())
        .spawn(move || {
            let _ = s.wait_for_idle(std::time::Duration::from_secs(4));
            let _ = tx.try_send(());
        });
    cx.spawn(async move |app| {
        let _ = rx.recv().await;
        app.update(|cx| cx.quit());
    })
    .detach();
}

fn build_menus() -> Vec<Menu> {
    vec![
        Menu::new("Capmate").items([
            MenuItem::action(format!("关于 Capmate v{}", settings::APP_VERSION), AboutApp),
            MenuItem::action("设置… (⌘,)", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("显示 / 隐藏悬浮字幕", ToggleSubtitles),
            MenuItem::action("展开 / 收起历史字幕", ToggleTranscript),
            MenuItem::action("打开输出目录", OpenOutputFolder),
            MenuItem::separator(),
            MenuItem::action("退出 Capmate", QuitApp),
        ]),
        Menu::new("录制").items([
            MenuItem::action("开始 / 停止录制 (⌘⇧R)", ToggleRecording),
            MenuItem::action("切换录屏模式", ToggleVideoCapture),
            MenuItem::action("刷新屏幕与窗口列表", RefreshCaptureSources),
        ]),
        Menu::new("字幕").items([
            MenuItem::action("放大字幕", SubtitleLarger),
            MenuItem::action("缩小字幕", SubtitleSmaller),
            MenuItem::action("显示 / 隐藏悬浮字幕", ToggleSubtitles),
        ]),
        Menu::new("窗口").items([
            MenuItem::action("最小化到任务栏 (⌘M)", MinimizeWindow),
            MenuItem::action("收起到顶部小窗 (⌘⇧M)", MinimizeToMini),
            MenuItem::action("展开主界面 (⌘1)", RestoreMainWindow),
            MenuItem::separator(),
            MenuItem::action("关闭窗口", CloseWindow),
        ]),
        Menu::new("帮助").items([MenuItem::action("快捷键说明", ShowShortcuts)]),
    ]
}
