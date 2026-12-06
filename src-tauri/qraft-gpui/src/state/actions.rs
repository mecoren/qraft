//! 壳层全局快捷键。
//!
//! 键位真相源是前端 `SettingsPanel.tsx` 的默认表与 `useShortcut` 调用：
//! Ctrl+B 侧栏、Ctrl+K 命令面板、Ctrl+, 设置、Ctrl+Shift+F 全局搜索
//! （M1 先聚焦侧栏搜索框，M2 换成全局搜索浮层）。
//!
//! GPUI 的 action 需要三处对齐：`actions!` 声明、`cx.bind_keys` 注册、
//! 元素树上的 `.on_action` 处理器。缺任意一处都不会报错，只会静默不触发。

#![allow(clippy::derive_partial_eq_without_eq)] // actions! 宏固定派生 PartialEq

use gpui::{App, KeyBinding, actions};

/// 根视图 key context；绑定带这个 context 才会在窗口内生效。
pub const KEY_CONTEXT: &str = "Qraft";

/// 文本编辑器工作区的 key context（编辑器内快捷键只在焦点落进该子树时生效）。
pub const EDITOR_KEY_CONTEXT: &str = "QraftEditor";

actions!(
    qraft,
    [
        ToggleSidebar,
        ToggleCommandPalette,
        OpenSettings,
        OpenAbout,
        OpenHistory,
        FocusSearch,
        EditorNewTab,
        EditorOpenFile,
        EditorSaveFile,
        EditorSaveAll,
        EditorCloseTab,
        EditorCloseAll,
        EditorToggleSidebar,
        EditorFind,
        EditorReplace,
        EditorGoto,
        EditorNextTab,
        EditorPrevTab,
        EditorReopenClosed,
        EditorNavBack,
        EditorNavForward
    ]
);

/// 启动时一次性注册全部全局键位。
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-b", ToggleSidebar, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-k", ToggleCommandPalette, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-p", ToggleCommandPalette, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-,", OpenSettings, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-h", OpenHistory, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-f", FocusSearch, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-n", EditorNewTab, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-o", EditorOpenFile, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-s", EditorSaveFile, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-s", EditorSaveAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-w", EditorCloseTab, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-w", EditorCloseAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(
            "ctrl-shift-b",
            EditorToggleSidebar,
            Some(EDITOR_KEY_CONTEXT),
        ),
        KeyBinding::new("ctrl-f", EditorFind, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-h", EditorReplace, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-g", EditorGoto, Some(EDITOR_KEY_CONTEXT)),
        // 编辑器内部 context：覆盖 gpui-base 的 Search / 词移动默认键位，
        // 让 Ctrl+F / Ctrl+H / Alt+←→ 走工作区自己的查找与位置历史。
        KeyBinding::new("ctrl-f", EditorFind, Some("Input && mode == editor")),
        KeyBinding::new("ctrl-h", EditorReplace, Some("Input && mode == editor")),
        KeyBinding::new("ctrl-g", EditorGoto, Some("Input && mode == editor")),
        KeyBinding::new("alt-left", EditorNavBack, Some("Input && mode == editor")),
        KeyBinding::new(
            "alt-right",
            EditorNavForward,
            Some("Input && mode == editor"),
        ),
        // 其余编辑器快捷键同步覆盖：编辑器内部默认无绑定，但显式声明
        // 可避免未来 gpui-base 新增同名默认键位时静默抢键。
        KeyBinding::new("ctrl-n", EditorNewTab, Some("Input && mode == editor")),
        KeyBinding::new("ctrl-o", EditorOpenFile, Some("Input && mode == editor")),
        KeyBinding::new("ctrl-s", EditorSaveFile, Some("Input && mode == editor")),
        KeyBinding::new(
            "ctrl-shift-s",
            EditorSaveAll,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new("ctrl-w", EditorCloseTab, Some("Input && mode == editor")),
        KeyBinding::new(
            "ctrl-shift-w",
            EditorCloseAll,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            "ctrl-shift-b",
            EditorToggleSidebar,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new("ctrl-tab", EditorNextTab, Some("Input && mode == editor")),
        KeyBinding::new(
            "ctrl-shift-tab",
            EditorPrevTab,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            "ctrl-shift-t",
            EditorReopenClosed,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new("ctrl-tab", EditorNextTab, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-tab", EditorPrevTab, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-t", EditorReopenClosed, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("alt-left", EditorNavBack, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("alt-right", EditorNavForward, Some(EDITOR_KEY_CONTEXT)),
    ]);
}

#[cfg(test)]
mod tests {
    use gpui::{Action, KeyBinding};

    use super::{
        EditorCloseAll, EditorCloseTab, EditorFind, EditorNavBack, EditorNavForward, EditorNewTab,
        EditorNextTab, EditorOpenFile, EditorPrevTab, EditorReopenClosed, EditorReplace,
        EditorSaveAll, EditorSaveFile, EditorToggleSidebar, FocusSearch, OpenAbout, OpenHistory,
        OpenSettings, ToggleCommandPalette, ToggleSidebar,
    };

    /// 键位字符串必须能被 GPUI 解析；`ctrl-,` 这类标点键最容易静默失败。
    #[test]
    fn default_bindings_parse() {
        let bindings = [
            KeyBinding::new("ctrl-b", ToggleSidebar, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-k", ToggleCommandPalette, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-p", ToggleCommandPalette, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-,", OpenSettings, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-shift-f", FocusSearch, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-h", OpenHistory, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-shift-a", OpenAbout, Some(super::KEY_CONTEXT)),
            KeyBinding::new("ctrl-n", EditorNewTab, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new("ctrl-o", EditorOpenFile, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new("ctrl-s", EditorSaveFile, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "ctrl-shift-s",
                EditorSaveAll,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new("ctrl-w", EditorCloseTab, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "ctrl-shift-w",
                EditorCloseAll,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new(
                "ctrl-shift-b",
                EditorToggleSidebar,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new("ctrl-f", EditorFind, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new("ctrl-h", EditorReplace, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new("ctrl-tab", EditorNextTab, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "ctrl-shift-tab",
                EditorPrevTab,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new(
                "ctrl-shift-t",
                EditorReopenClosed,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new("alt-left", EditorNavBack, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "alt-right",
                EditorNavForward,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
        ];
        assert_eq!(bindings.len(), 21);
    }

    #[test]
    fn actions_have_stable_names() {
        assert!(ToggleSidebar::name_for_type().contains("ToggleSidebar"));
        assert!(ToggleCommandPalette::name_for_type().contains("ToggleCommandPalette"));
        assert!(OpenSettings::name_for_type().contains("OpenSettings"));
    }
}
