//! 工具视图 → 所属壳窗口 Toast 的单向通知总线。
//!
//! 工具实体不持有 `QraftShell`（主窗与 popout 共用同一工具实体），复制反馈等
//! 全局提示经 App 级 `Global` 登记的窗口 `WeakEntity` 回投：每个窗口（主窗 /
//! popout）创建时按窗口句柄登记，`notify` 按当前活动窗口路由到对应壳，popout
//! 内的反馈在本窗显示。没有活动窗口（无头测试）时静默丢弃，不影响剪贴板写入。

use gpui::{AnyWindowHandle, App, Global, WeakEntity};

use super::shell::{QraftShell, ToastKind};
use crate::i18n;

#[derive(Clone)]
struct ToastBus {
    /// 窗口句柄 → 该窗口的壳实体；同一句柄重复登记时覆盖。
    shells: Vec<(AnyWindowHandle, WeakEntity<QraftShell>)>,
}

impl Global for ToastBus {}

/// 登记某个窗口的 Toast 接收壳（主窗与 popout 创建时调用）。
pub fn install(window: AnyWindowHandle, shell: WeakEntity<QraftShell>, cx: &mut App) {
    let mut shells = cx
        .try_global::<ToastBus>()
        .map(|bus| bus.shells.clone())
        .unwrap_or_default();
    if let Some((_, existing)) = shells.iter_mut().find(|(handle, _)| *handle == window) {
        *existing = shell;
    } else {
        shells.push((window, shell));
    }
    cx.set_global(ToastBus { shells });
}

/// 推送一条提示（无活动窗口或窗口未登记时静默）。
pub fn notify(cx: &mut App, title: impl Into<String>, detail: Option<String>, kind: ToastKind) {
    let Some(handle) = cx.active_window() else {
        return;
    };
    let Some(shell) = cx.try_global::<ToastBus>().and_then(|bus| {
        bus.shells
            .iter()
            .find(|(registered, _)| *registered == handle)
            .map(|(_, shell)| shell.clone())
    }) else {
        return;
    };
    let title = title.into();
    let _ = handle.update(cx, |_, window, cx| {
        let _ = shell.update(cx, |shell, cx| {
            shell.push_toast_with_detail(title, detail, kind, window, cx);
        });
    });
}

/// 写剪贴板并给出统一成功反馈（含 >80 字符截断预览），对齐 Tauri
/// `copyTextWithFeedback`。失败无法从 `write_to_clipboard` 感知，按成功处理。
pub fn copy(text: impl Into<String>, cx: &mut App) {
    let text = text.into();
    if text.is_empty() {
        return;
    }
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
    let preview = if text.chars().count() > 80 {
        let mut preview: String = text.chars().take(80).collect();
        preview.push('…');
        preview
    } else {
        text
    };
    notify(
        cx,
        i18n::t(i18n::current(), "chrome.toast.copied"),
        Some(preview),
        ToastKind::Success,
    );
}
