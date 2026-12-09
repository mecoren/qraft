//! 工具视图 → 主壳 Toast 的单向通知总线。
//!
//! 工具实体不持有 `QraftShell`（主窗与 popout 共用同一工具实体），复制反馈等
//! 全局提示经 App 级 `Global` 登记的主壳 `WeakEntity` 回投。主窗在创建时安装；
//! 没有活动窗口（无头测试）时静默丢弃，不影响剪贴板写入本身。

use gpui::{App, Global, WeakEntity};

use super::shell::{QraftShell, ToastKind};
use crate::i18n;

#[derive(Clone)]
struct ToastBus {
    shell: WeakEntity<QraftShell>,
}

impl Global for ToastBus {}

/// 主窗创建后登记 Toast 接收方。
pub fn install(shell: WeakEntity<QraftShell>, cx: &mut App) {
    cx.set_global(ToastBus { shell });
}

/// 推送一条提示（无活动窗口时静默）。
pub fn notify(cx: &mut App, title: impl Into<String>, detail: Option<String>, kind: ToastKind) {
    let Some(bus) = cx.try_global::<ToastBus>().cloned() else {
        return;
    };
    let Some(handle) = cx.active_window() else {
        return;
    };
    let title = title.into();
    let _ = handle.update(cx, |_, window, cx| {
        let _ = bus.shell.update(cx, |shell, cx| {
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
