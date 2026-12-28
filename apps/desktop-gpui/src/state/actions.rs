//! 壳层全局快捷键。
//!
//! 键位真相源是前端 `SettingsPanel.tsx` 的默认表与 `useShortcut` 调用：
//! Ctrl+B 侧栏、Ctrl+K 命令面板、Ctrl+, 设置、Ctrl+Shift+F 全局搜索
//! （M1 先聚焦侧栏搜索框，M2 换成全局搜索浮层）。
//!
//! GPUI 的 action 需要三处对齐：`actions!` 声明、`cx.bind_keys` 注册、
//! 元素树上的 `.on_action` 处理器。缺任意一处都不会报错，只会静默不触发。

#![allow(clippy::derive_partial_eq_without_eq)] // actions! 宏固定派生 PartialEq

use gpui::component::input::ShowCompletions;
use gpui::{App, KeyBinding, SharedString, actions};

/// 根视图 key context；绑定带这个 context 才会在窗口内生效。
pub const KEY_CONTEXT: &str = "Qraft";

/// 文本编辑器工作区的 key context（编辑器内快捷键只在焦点落进该子树时生效）。
pub const EDITOR_KEY_CONTEXT: &str = "QraftEditor";

/// 快捷键录制中的临时 key context：仅在设置面板录制态挂载，用于抢占
/// gpui-base Root 的 Tab 焦点切换绑定，把 Tab 录入为快捷键。
pub const SHORTCUT_CAPTURE_CONTEXT: &str = "QraftShortcutCapture";

// Zed 风格编辑命令按平台取主修饰键：macOS 用 Cmd（与 Zed 默认键位一致），
// Windows/Linux 用 Ctrl；移动行在 macOS 是 Ctrl+Cmd+↑/↓（Alt+↑ 被系统占用）。
const SELECT_NEXT_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-d"
} else {
    "ctrl-d"
};
const SELECT_NEXT_COMBO: &str = if cfg!(target_os = "macos") {
    "Cmd+D"
} else {
    "Ctrl+D"
};

const SELECT_ALL_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-l"
} else {
    "ctrl-shift-l"
};
const SELECT_ALL_COMBO: &str = if cfg!(target_os = "macos") {
    "Cmd+Shift+L"
} else {
    "Ctrl+Shift+L"
};

const DELETE_LINE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-k"
} else {
    "ctrl-shift-k"
};
const DELETE_LINE_COMBO: &str = if cfg!(target_os = "macos") {
    "Cmd+Shift+K"
} else {
    "Ctrl+Shift+K"
};

const DUPLICATE_LINE_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-d"
} else {
    "ctrl-shift-d"
};
const DUPLICATE_LINE_COMBO: &str = if cfg!(target_os = "macos") {
    "Cmd+Shift+D"
} else {
    "Ctrl+Shift+D"
};

const MOVE_LINE_UP_KEY: &str = if cfg!(target_os = "macos") {
    "ctrl-cmd-up"
} else {
    "alt-up"
};
const MOVE_LINE_UP_COMBO: &str = if cfg!(target_os = "macos") {
    "Ctrl+Cmd+Up"
} else {
    "Alt+Up"
};

const MOVE_LINE_DOWN_KEY: &str = if cfg!(target_os = "macos") {
    "ctrl-cmd-down"
} else {
    "alt-down"
};
const MOVE_LINE_DOWN_COMBO: &str = if cfg!(target_os = "macos") {
    "Ctrl+Cmd+Down"
} else {
    "Alt+Down"
};

const TOGGLE_COMMENT_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-/"
} else {
    "ctrl-/"
};
const TOGGLE_COMMENT_COMBO: &str = if cfg!(target_os = "macos") {
    "Cmd+/"
} else {
    "Ctrl+/"
};

actions!(
    qraft,
    [
        ToggleSidebar,
        ToggleCommandPalette,
        OpenSettings,
        OpenAbout,
        OpenHistory,
        ClosePanel,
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
        EditorGotoDefinition,
        EditorRenameSymbol,
        EditorNextTab,
        EditorPrevTab,
        EditorReopenClosed,
        EditorNavBack,
        EditorNavForward,
        EditorSelectNextOccurrence,
        EditorSelectAllOccurrences,
        EditorDeleteLine,
        EditorDuplicateLine,
        EditorMoveLineUp,
        EditorMoveLineDown,
        EditorToggleComment,
        EditorFold,
        EditorUnfold,
        EditorFoldAll,
        EditorUnfoldAll,
        ExecuteTool,
        ClearInput,
        CopyOutput,
        PasteImage,
        CycleNamingCase,
        ToggleCase,
        DiffPrevChange,
        DiffNextChange,
        CaptureShortcutTab,
        CaptureShortcutTabPrev
    ]
);

/// 输出区「发送到」：把文本交给目标工具，并在主窗口切换到该工具。
///
/// 工具视图不持有 shell 实体，用带载荷的 action 冒泡到根节点统一处理；
/// `side` 仅对文本比较生效（`0` 修改后 / `1` 修改前），其余工具忽略。
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = qraft, no_json)]
pub struct SendToTool {
    pub tool_id: SharedString,
    pub text: SharedString,
    pub side: u8,
}

/// 启动时一次性注册全部全局键位。
#[allow(clippy::too_many_lines)] // 一张扁平的 action → 键位表，拆开反而难核对
pub fn init(cx: &mut App) {
    cx.bind_keys(vec![
        KeyBinding::new("ctrl-b", ToggleSidebar, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-k", ToggleCommandPalette, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-p", ToggleCommandPalette, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-,", OpenSettings, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-h", OpenHistory, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-f", FocusSearch, Some(KEY_CONTEXT)),
        // 工具级操作：作用于当前激活工具（与 Tauri `useShortcut` 三项一致）。
        KeyBinding::new("ctrl-enter", ExecuteTool, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-l", ClearInput, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-c", CopyOutput, Some(KEY_CONTEXT)),
        // 图片工具 Ctrl+V：仅在根上下文生效，输入框内的文本粘贴仍由组件处理。
        KeyBinding::new("ctrl-v", PasteImage, Some(KEY_CONTEXT)),
        // 命名风格 / 大小写与差异导航（默认键位与 Tauri 一致）。
        KeyBinding::new("ctrl-shift-u", CycleNamingCase, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-l", ToggleCase, Some(KEY_CONTEXT)),
        KeyBinding::new("f7", DiffPrevChange, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-f7", DiffNextChange, Some(KEY_CONTEXT)),
        // 仅录制态挂载的上下文：Tab / Shift+Tab 优先于 gpui-base Root 的焦点切换。
        KeyBinding::new("tab", CaptureShortcutTab, Some(SHORTCUT_CAPTURE_CONTEXT)),
        KeyBinding::new(
            "shift-tab",
            CaptureShortcutTabPrev,
            Some(SHORTCUT_CAPTURE_CONTEXT),
        ),
        KeyBinding::new("ctrl-n", EditorNewTab, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-o", EditorOpenFile, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-s", EditorSaveFile, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-s", EditorSaveAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-w", EditorCloseTab, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-w", EditorCloseAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-b", EditorToggleSidebar, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-f", EditorFind, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-h", EditorReplace, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-g", EditorGoto, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("f12", EditorGotoDefinition, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("f2", EditorRenameSymbol, Some(EDITOR_KEY_CONTEXT)),
        // 编辑器内部 context：覆盖 gpui-base 的 Search / 词移动默认键位，
        // 让 Ctrl+F / Ctrl+H / Alt+←→ 走工作区自己的查找与位置历史。
        KeyBinding::new("ctrl-f", EditorFind, Some("Input && mode == editor")),
        KeyBinding::new("ctrl-h", EditorReplace, Some("Input && mode == editor")),
        KeyBinding::new("ctrl-g", EditorGoto, Some("Input && mode == editor")),
        KeyBinding::new("f12", EditorGotoDefinition, Some("Input && mode == editor")),
        KeyBinding::new("f2", EditorRenameSymbol, Some("Input && mode == editor")),
        // 词级补全：Ctrl+Space 显式打开；输入标识符字符时由 provider 自动触发。
        KeyBinding::new(
            "ctrl-space",
            ShowCompletions,
            Some("Input && mode == editor"),
        ),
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
            "ctrl-b",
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
        // Zed 风格的编辑命令：选中下一个相同文本、选中全部、删除行、复制行、
        // 移动行、切换注释。同时在输入框 context 注册，避免 gpui-base 的默认
        // 键位或全局动作抢键。
        KeyBinding::new(
            SELECT_NEXT_KEY,
            EditorSelectNextOccurrence,
            Some(EDITOR_KEY_CONTEXT),
        ),
        KeyBinding::new(
            SELECT_ALL_KEY,
            EditorSelectAllOccurrences,
            Some(EDITOR_KEY_CONTEXT),
        ),
        KeyBinding::new(DELETE_LINE_KEY, EditorDeleteLine, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(
            DUPLICATE_LINE_KEY,
            EditorDuplicateLine,
            Some(EDITOR_KEY_CONTEXT),
        ),
        KeyBinding::new(MOVE_LINE_UP_KEY, EditorMoveLineUp, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new(
            MOVE_LINE_DOWN_KEY,
            EditorMoveLineDown,
            Some(EDITOR_KEY_CONTEXT),
        ),
        KeyBinding::new(
            TOGGLE_COMMENT_KEY,
            EditorToggleComment,
            Some(EDITOR_KEY_CONTEXT),
        ),
        KeyBinding::new(
            SELECT_NEXT_KEY,
            EditorSelectNextOccurrence,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            SELECT_ALL_KEY,
            EditorSelectAllOccurrences,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            DELETE_LINE_KEY,
            EditorDeleteLine,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            DUPLICATE_LINE_KEY,
            EditorDuplicateLine,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            MOVE_LINE_UP_KEY,
            EditorMoveLineUp,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            MOVE_LINE_DOWN_KEY,
            EditorMoveLineDown,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new(
            TOGGLE_COMMENT_KEY,
            EditorToggleComment,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new("ctrl-shift-[", EditorFold, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-]", EditorUnfold, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-alt-[", EditorFoldAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-alt-]", EditorUnfoldAll, Some(EDITOR_KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-[", EditorFold, Some("Input && mode == editor")),
        KeyBinding::new(
            "ctrl-shift-]",
            EditorUnfold,
            Some("Input && mode == editor"),
        ),
        KeyBinding::new("ctrl-alt-[", EditorFoldAll, Some("Input && mode == editor")),
        KeyBinding::new(
            "ctrl-alt-]",
            EditorUnfoldAll,
            Some("Input && mode == editor"),
        ),
    ]);
}

/// 重新应用 `config.json` 里的快捷键：只替换本应用注册的动作绑定，
/// 保留 gpui-component 的输入框/编辑器默认键位。
///
/// 设置页保存或恢复默认后调用，避免「录制了新键位但仍是旧绑定」。
#[allow(clippy::too_many_lines)] // 一张扁平的动作 → 键位映射表，拆开反而难核对
pub fn apply_config(cx: &App, shortcuts: &qraft_runtime::store::config::ShortcutBinding) {
    let keep: Vec<KeyBinding> = {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        keymap
            .bindings()
            .filter(|binding| !is_qraft_action(binding.action()))
            .cloned()
            .collect()
    };

    let mut bindings = Vec::new();
    let mut add = |combo: &str, action: Box<dyn gpui::Action>, context: &str| {
        let Some(keystrokes) = combo_to_keystrokes(combo) else {
            return;
        };
        let Ok(predicate) = gpui::KeyBindingContextPredicate::parse(context) else {
            return;
        };
        if let Ok(binding) = KeyBinding::load(
            &keystrokes,
            action,
            Some(std::rc::Rc::new(predicate)),
            false,
            None,
            cx,
        ) {
            bindings.push(binding);
        }
    };

    add(
        &shortcuts.open_command_palette,
        Box::new(ToggleCommandPalette),
        KEY_CONTEXT,
    );
    if !shortcuts.switch_tool.is_empty() && shortcuts.switch_tool != shortcuts.open_command_palette
    {
        add(
            &shortcuts.switch_tool,
            Box::new(ToggleCommandPalette),
            KEY_CONTEXT,
        );
    }
    add(
        &shortcuts.toggle_sidebar,
        Box::new(ToggleSidebar),
        KEY_CONTEXT,
    );
    add(
        &shortcuts.toggle_settings,
        Box::new(OpenSettings),
        KEY_CONTEXT,
    );
    add(&shortcuts.open_history, Box::new(OpenHistory), KEY_CONTEXT);
    add(&shortcuts.global_search, Box::new(FocusSearch), KEY_CONTEXT);
    // 根上下文里的「搜索」快捷键（默认 Ctrl+F）打开全局搜索面板；焦点落进编辑器时
    // 由下方 `EDITOR_KEY_CONTEXT` / `Input && mode == editor` 的 EditorFind 接管。
    if shortcuts.search != shortcuts.global_search {
        add(&shortcuts.search, Box::new(FocusSearch), KEY_CONTEXT);
    }
    add(&shortcuts.execute_tool, Box::new(ExecuteTool), KEY_CONTEXT);
    add(&shortcuts.clear_input, Box::new(ClearInput), KEY_CONTEXT);
    add(&shortcuts.copy_output, Box::new(CopyOutput), KEY_CONTEXT);
    add(
        &shortcuts.cycle_naming_case,
        Box::new(CycleNamingCase),
        KEY_CONTEXT,
    );
    add(&shortcuts.toggle_case, Box::new(ToggleCase), KEY_CONTEXT);
    add(
        &shortcuts.diff_prev_change,
        Box::new(DiffPrevChange),
        KEY_CONTEXT,
    );
    add(
        &shortcuts.diff_next_change,
        Box::new(DiffNextChange),
        KEY_CONTEXT,
    );
    // Esc 由根节点 key_down 处理（避免抢占输入框/浮层的 Esc 语义）；
    // 用户改成其它组合时才注册成 action。
    if shortcuts.close_panel != "Esc" && !shortcuts.close_panel.is_empty() {
        add(&shortcuts.close_panel, Box::new(ClosePanel), KEY_CONTEXT);
    }

    for context in [EDITOR_KEY_CONTEXT, "Input && mode == editor"] {
        add(&shortcuts.new_file, Box::new(EditorNewTab), context);
        add(&shortcuts.open_file, Box::new(EditorOpenFile), context);
        add(&shortcuts.save_file, Box::new(EditorSaveFile), context);
        add(&shortcuts.save_all, Box::new(EditorSaveAll), context);
        add(&shortcuts.close_editor, Box::new(EditorCloseTab), context);
        add(
            &shortcuts.close_all_editors,
            Box::new(EditorCloseAll),
            context,
        );
        add(
            &shortcuts.toggle_editor_sidebar,
            Box::new(EditorToggleSidebar),
            context,
        );
        // 查找/替换/转到行覆盖 gpui-base 的默认键位。
        add(&shortcuts.search, Box::new(EditorFind), context);
        // 替换 / 转到行没有设置项（Tauri 快捷键表同样不含），保持固定键位；
        // 显式注册以覆盖 gpui-base 输入框的默认 Ctrl+H。
        add("Ctrl+H", Box::new(EditorReplace), context);
        add("Ctrl+G", Box::new(EditorGoto), context);
        add(&shortcuts.next_tab, Box::new(EditorNextTab), context);
        add(&shortcuts.previous_tab, Box::new(EditorPrevTab), context);
        add(
            &shortcuts.reopen_closed_tab,
            Box::new(EditorReopenClosed),
            context,
        );
        add(
            &shortcuts.navigate_edit_back,
            Box::new(EditorNavBack),
            context,
        );
        add(
            &shortcuts.navigate_edit_forward,
            Box::new(EditorNavForward),
            context,
        );
        // Zed 风格编辑命令没有设置项（Tauri 快捷键表同样不含），
        // 重绑定时仍要注册，否则保存设置后静默失效。
        add(
            SELECT_NEXT_COMBO,
            Box::new(EditorSelectNextOccurrence),
            context,
        );
        add(
            SELECT_ALL_COMBO,
            Box::new(EditorSelectAllOccurrences),
            context,
        );
        add(DELETE_LINE_COMBO, Box::new(EditorDeleteLine), context);
        add(DUPLICATE_LINE_COMBO, Box::new(EditorDuplicateLine), context);
        add(MOVE_LINE_UP_COMBO, Box::new(EditorMoveLineUp), context);
        add(MOVE_LINE_DOWN_COMBO, Box::new(EditorMoveLineDown), context);
        add(TOGGLE_COMMENT_COMBO, Box::new(EditorToggleComment), context);
        add("Ctrl+Shift+[", Box::new(EditorFold), context);
        add("Ctrl+Shift+]", Box::new(EditorUnfold), context);
        add("Ctrl+Alt+[", Box::new(EditorFoldAll), context);
        add("Ctrl+Alt+]", Box::new(EditorUnfoldAll), context);
    }

    let keymap = cx.key_bindings();
    let mut keymap = keymap.borrow_mut();
    keymap.clear();
    keymap.add_bindings(keep);
    keymap.add_bindings(bindings);
}

/// 是否为本应用注册的动作（重绑定时整体替换）。
fn is_qraft_action(action: &dyn gpui::Action) -> bool {
    const NAMES: [&str; 42] = [
        "ToggleSidebar",
        "ToggleCommandPalette",
        "OpenSettings",
        "OpenAbout",
        "OpenHistory",
        "ClosePanel",
        "FocusSearch",
        "EditorNewTab",
        "EditorOpenFile",
        "EditorSaveFile",
        "EditorSaveAll",
        "EditorCloseTab",
        "EditorCloseAll",
        "EditorToggleSidebar",
        "EditorFind",
        "EditorReplace",
        "EditorGoto",
        "EditorNextTab",
        "EditorPrevTab",
        "EditorReopenClosed",
        "EditorNavBack",
        "EditorNavForward",
        "EditorSelectNextOccurrence",
        "EditorSelectAllOccurrences",
        "EditorDeleteLine",
        "EditorDuplicateLine",
        "EditorMoveLineUp",
        "EditorMoveLineDown",
        "EditorToggleComment",
        "EditorFold",
        "EditorUnfold",
        "EditorFoldAll",
        "EditorUnfoldAll",
        "ExecuteTool",
        "ClearInput",
        "CopyOutput",
        "PasteImage",
        "CycleNamingCase",
        "ToggleCase",
        "DiffPrevChange",
        "DiffNextChange",
        "SendToTool",
    ];
    let name = action.name();
    NAMES.iter().any(|candidate| name.ends_with(candidate))
}

/// `Ctrl+Shift+F` → `ctrl-shift-f`；空串或含未知修饰键时返回 `None`。
fn combo_to_keystrokes(combo: &str) -> Option<String> {
    let mut parts = combo
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let key = parts.pop()?;
    let mut keystrokes = String::new();
    for modifier in parts {
        let modifier = match modifier.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "ctrl",
            "alt" => "alt",
            "shift" => "shift",
            "super" | "meta" | "cmd" | "platform" => "platform",
            _ => return None,
        };
        keystrokes.push_str(modifier);
        keystrokes.push('-');
    }
    let lower = key.to_ascii_lowercase();
    let key = match lower.as_str() {
        "esc" | "escape" => "escape",
        "return" => "enter",
        "del" => "delete",
        other => other,
    };
    keystrokes.push_str(key);
    Some(keystrokes)
}

#[cfg(test)]
mod tests {
    use gpui::{Action, KeyBinding};

    use super::{
        EditorCloseAll, EditorCloseTab, EditorDeleteLine, EditorDuplicateLine, EditorFind,
        EditorFold, EditorFoldAll, EditorMoveLineDown, EditorMoveLineUp, EditorNavBack,
        EditorNavForward, EditorNewTab, EditorNextTab, EditorOpenFile, EditorPrevTab,
        EditorReopenClosed, EditorReplace, EditorSaveAll, EditorSaveFile,
        EditorSelectAllOccurrences, EditorSelectNextOccurrence, EditorToggleComment,
        EditorToggleSidebar, EditorUnfold, EditorUnfoldAll, FocusSearch, OpenAbout, OpenHistory,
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
                "ctrl-b",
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
            KeyBinding::new(
                "ctrl-d",
                EditorSelectNextOccurrence,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new(
                "ctrl-shift-l",
                EditorSelectAllOccurrences,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new(
                "ctrl-shift-k",
                EditorDeleteLine,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new(
                "ctrl-shift-d",
                EditorDuplicateLine,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new("alt-up", EditorMoveLineUp, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "alt-down",
                EditorMoveLineDown,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new(
                "ctrl-/",
                EditorToggleComment,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new("ctrl-shift-[", EditorFold, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "ctrl-shift-]",
                EditorUnfold,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
            KeyBinding::new("ctrl-alt-[", EditorFoldAll, Some(super::EDITOR_KEY_CONTEXT)),
            KeyBinding::new(
                "ctrl-alt-]",
                EditorUnfoldAll,
                Some(super::EDITOR_KEY_CONTEXT),
            ),
        ];
        assert_eq!(bindings.len(), 32);
    }

    /// 各平台自己的编辑器命令键位必须能被 GPUI 解析（macOS CI 跑 Cmd 变体）。
    #[test]
    fn editor_command_bindings_parse_on_this_platform() {
        let context = Some(super::EDITOR_KEY_CONTEXT);
        KeyBinding::new(super::SELECT_NEXT_KEY, EditorSelectNextOccurrence, context);
        KeyBinding::new(super::SELECT_ALL_KEY, EditorSelectAllOccurrences, context);
        KeyBinding::new(super::DELETE_LINE_KEY, EditorDeleteLine, context);
        KeyBinding::new(super::DUPLICATE_LINE_KEY, EditorDuplicateLine, context);
        KeyBinding::new(super::MOVE_LINE_UP_KEY, EditorMoveLineUp, context);
        KeyBinding::new(super::MOVE_LINE_DOWN_KEY, EditorMoveLineDown, context);
        KeyBinding::new(super::TOGGLE_COMMENT_KEY, EditorToggleComment, context);
        assert!(super::combo_to_keystrokes(super::SELECT_NEXT_COMBO).is_some());
        assert!(super::combo_to_keystrokes(super::MOVE_LINE_UP_COMBO).is_some());
    }

    #[test]
    fn actions_have_stable_names() {
        assert!(ToggleSidebar::name_for_type().contains("ToggleSidebar"));
        assert!(ToggleCommandPalette::name_for_type().contains("ToggleCommandPalette"));
        assert!(OpenSettings::name_for_type().contains("OpenSettings"));
    }

    /// 设置页的 `Ctrl+Shift+F` 形式必须能转成 GPUI 可解析的键位串。
    #[test]
    fn config_combos_convert_to_keystrokes() {
        assert_eq!(
            super::combo_to_keystrokes("Ctrl+Shift+F").as_deref(),
            Some("ctrl-shift-f")
        );
        assert_eq!(
            super::combo_to_keystrokes("Ctrl+/").as_deref(),
            Some("ctrl-/")
        );
        assert_eq!(
            super::combo_to_keystrokes("Ctrl+,").as_deref(),
            Some("ctrl-,")
        );
        assert_eq!(super::combo_to_keystrokes("F7").as_deref(), Some("f7"));
        assert_eq!(
            super::combo_to_keystrokes("Shift+F7").as_deref(),
            Some("shift-f7")
        );
        assert_eq!(super::combo_to_keystrokes("Esc").as_deref(), Some("escape"));
        assert_eq!(super::combo_to_keystrokes("Ctrl+Hyper+X"), None);
        assert_eq!(super::combo_to_keystrokes(""), None);
    }
}
