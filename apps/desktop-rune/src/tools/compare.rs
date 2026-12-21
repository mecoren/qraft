//! 文本比较工作区：多文档标签、两侧交换与 `prefs.json` 持久化。
//!
//! 活动标签的原文/修改后始终落在 `ToolState::input` / `second`，切换与关闭前
//! 先写回标签快照；持久化走 `prefs.json#compareWorkspace`，不改写其它壳数据。

use std::hash::{Hash as _, Hasher as _};
use std::time::{Duration, Instant};

use rune::TextEdit;

use crate::app::{Page, QraftApp};
use crate::tools::{CompareTab, ToolState};

/// 自动持久化节流间隔（与 Markdown 工作区一致）。
const PERSIST_INTERVAL: Duration = Duration::from_millis(800);
/// 自动命名标题最大字符数（超出截断加省略号）。
const TITLE_MAX: usize = 32;

/// 由原文首行派生自动标题；首行过短或为空时回退 `compare-N`。
#[must_use]
pub fn derive_title(original: &str, auto_title: &str) -> String {
    for line in original.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() <= 3 {
            return auto_title.to_string();
        }
        if trimmed.chars().count() > TITLE_MAX {
            let mut title: String = trimmed.chars().take(TITLE_MAX).collect();
            title.push('…');
            return title;
        }
        return trimmed.to_string();
    }
    auto_title.to_string()
}

fn default_tab() -> CompareTab {
    CompareTab {
        id: 1,
        title: "compare-1".to_string(),
        auto_title: "compare-1".to_string(),
        ..CompareTab::default()
    }
}

fn next_auto_number(tabs: &[CompareTab]) -> u64 {
    let mut max = 0_u64;
    for tab in tabs {
        for name in [&tab.title, &tab.auto_title] {
            if let Some(rest) = name.strip_prefix("compare-")
                && let Ok(number) = rest.parse::<u64>()
            {
                max = max.max(number);
            }
        }
    }
    max + 1
}

/// 把活动输入框写回当前标签快照，并按原文首行刷新自动标题。
pub fn stash_active(state: &mut ToolState) {
    if state.compare_tabs.is_empty() {
        return;
    }
    let index = state.active_compare_tab.min(state.compare_tabs.len() - 1);
    state.active_compare_tab = index;
    let Some(tab) = state.compare_tabs.get_mut(index) else {
        return;
    };
    tab.original.clone_from(&state.input.text);
    tab.modified.clone_from(&state.second.text);
    if !tab.auto_title.is_empty() {
        tab.title = derive_title(&tab.original, &tab.auto_title);
    }
}

fn restore_active(state: &mut ToolState) {
    if state.compare_tabs.is_empty() {
        state.compare_tabs.push(default_tab());
    }
    let index = state
        .active_compare_tab
        .min(state.compare_tabs.len().saturating_sub(1));
    state.active_compare_tab = index;
    let (original, modified) = {
        let tab = &state.compare_tabs[index];
        (tab.original.clone(), tab.modified.clone())
    };
    state.input = TextEdit::new(original);
    state.second = TextEdit::new(modified);
    state.output = TextEdit::new("");
    state.output_text.clear();
    state.compare = None;
    state.error = None;
    state.status = None;
}

/// 首次打开文本比较时从 `prefs.json#compareWorkspace` 水合；用户已有输入时不覆盖。
pub fn ensure_loaded(app: &mut QraftApp) {
    let prefs = app.prefs.compare_workspace.clone();
    let state = app.tools.ensure("text_compare");
    if state.compare_loaded {
        return;
    }
    state.compare_loaded = true;
    if state.compare_tabs.is_empty() {
        state.compare_tabs.push(default_tab());
        state.compare_next_id = 2;
    }
    let has_content =
        !state.input.text.is_empty() || !state.second.text.is_empty() || state.compare.is_some();
    if has_content || prefs.docs.is_empty() {
        return;
    }
    let mut tabs = Vec::new();
    let mut next_id = 1_u64;
    for doc in prefs.docs {
        let id = if doc.id == 0 { next_id } else { doc.id };
        next_id = next_id.max(id.saturating_add(1));
        let auto_title = if doc.auto_title.is_empty() {
            format!("compare-{id}")
        } else {
            doc.auto_title
        };
        let title = if doc.title.is_empty() {
            auto_title.clone()
        } else {
            doc.title
        };
        tabs.push(CompareTab {
            id,
            title,
            auto_title,
            pinned: doc.pinned,
            original: doc.original,
            modified: doc.modified,
        });
    }
    if tabs.is_empty() {
        return;
    }
    state.compare_tabs = tabs;
    state.compare_next_id = next_id;
    let active = prefs
        .active_doc_id
        .and_then(|id| state.compare_tabs.iter().position(|tab| tab.id == id))
        .unwrap_or(0);
    state.active_compare_tab = active;
    restore_active(state);
}

fn fingerprint(state: &ToolState) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    state.active_compare_tab.hash(&mut hasher);
    for tab in &state.compare_tabs {
        tab.id.hash(&mut hasher);
        tab.title.hash(&mut hasher);
        tab.auto_title.hash(&mut hasher);
        tab.pinned.hash(&mut hasher);
        tab.original.hash(&mut hasher);
        tab.modified.hash(&mut hasher);
    }
    hasher.finish()
}

/// 把当前工作区写入 `prefs.json#compareWorkspace`（保留其它字段）。
pub fn persist_workspace(app: &mut QraftApp) {
    let snapshot = {
        let Some(state) = app.tools.get_mut("text_compare") else {
            return;
        };
        if !state.compare_loaded {
            return;
        }
        stash_active(state);
        let active_id = state
            .compare_tabs
            .get(state.active_compare_tab)
            .map(|tab| tab.id);
        let docs = state
            .compare_tabs
            .iter()
            .map(|tab| crate::prefs::CompareDocPrefs {
                id: tab.id,
                title: tab.title.clone(),
                auto_title: tab.auto_title.clone(),
                pinned: tab.pinned,
                original: tab.original.clone(),
                modified: tab.modified.clone(),
            })
            .collect();
        state.compare_persist_fingerprint = fingerprint(state);
        state.compare_last_persist = Some(Instant::now());
        crate::prefs::CompareWorkspacePrefs {
            docs,
            active_doc_id: active_id,
        }
    };
    app.prefs.compare_workspace = snapshot;
    app.prefs.save();
}

/// 每帧轮询：内容变化后节流 800ms 自动落盘；不强制重绘。
pub fn poll_autosave(app: &mut QraftApp) -> bool {
    if app.current_tool != Some("text_compare") || app.page != Page::Tool || app.overlay.is_some() {
        return false;
    }
    let dirty = {
        let Some(state) = app.tools.get_mut("text_compare") else {
            return false;
        };
        if !state.compare_loaded {
            return false;
        }
        if state
            .compare_last_persist
            .is_some_and(|last| last.elapsed() < PERSIST_INTERVAL)
        {
            return false;
        }
        stash_active(state);
        if fingerprint(state) == state.compare_persist_fingerprint {
            // 干净态也推进节拍：空闲时不每帧写回/哈希全文（仅在 800ms 窗口后检查一次）。
            state.compare_last_persist = Some(Instant::now());
            false
        } else {
            true
        }
    };
    if dirty {
        persist_workspace(app);
    }
    false
}

/// 新建空白比较标签并激活。
pub fn new_tab(app: &mut QraftApp) {
    let state = app.tool_state("text_compare");
    if state.compare_tabs.is_empty() {
        state.compare_tabs.push(default_tab());
    }
    stash_active(state);
    let number = next_auto_number(&state.compare_tabs);
    let id = state.compare_next_id;
    state.compare_next_id = state.compare_next_id.saturating_add(1);
    state.compare_tabs.push(CompareTab {
        id,
        title: format!("compare-{number}"),
        auto_title: format!("compare-{number}"),
        ..CompareTab::default()
    });
    state.active_compare_tab = state.compare_tabs.len() - 1;
    state.input = TextEdit::new("");
    state.second = TextEdit::new("");
    state.output = TextEdit::new("");
    state.output_text.clear();
    state.compare = None;
    state.error = None;
    state.status = None;
    persist_workspace(app);
}

/// 切换到指定比较标签；切换后重算差异。
pub fn switch_tab(app: &mut QraftApp, index: usize) {
    let state = app.tool_state("text_compare");
    if index >= state.compare_tabs.len() || index == state.active_compare_tab {
        return;
    }
    stash_active(state);
    state.active_compare_tab = index;
    restore_active(state);
    persist_workspace(app);
    if app.handle.is_some() {
        crate::tools::execute_current(app);
    }
}

/// 关闭指定比较标签（至少保留一个）。
pub fn close_tab(app: &mut QraftApp, index: usize) {
    let state = app.tool_state("text_compare");
    if state.compare_tabs.len() <= 1 || index >= state.compare_tabs.len() {
        return;
    }
    stash_active(state);
    state.compare_tabs.remove(index);
    let last = state.compare_tabs.len().saturating_sub(1);
    if index < state.active_compare_tab {
        state.active_compare_tab = state.active_compare_tab.saturating_sub(1);
    }
    state.active_compare_tab = state.active_compare_tab.min(last);
    restore_active(state);
    persist_workspace(app);
    if app.handle.is_some() {
        crate::tools::execute_current(app);
    }
}

/// 交换当前比较标签的原文（A）与修改后（B）两侧内容。
pub fn swap_sides(app: &mut QraftApp) {
    let state = app.tool_state("text_compare");
    std::mem::swap(&mut state.input, &mut state.second);
    stash_active(state);
    state.compare = None;
    state.output = TextEdit::new("");
    state.output_text.clear();
    state.error = None;
    state.status = None;
    persist_workspace(app);
    if app.handle.is_some() {
        crate::tools::execute_current(app);
    }
}

/// 把一对文本作为新比较标签打开（文件历史对比等入口复用）。
pub fn open_pair(app: &mut QraftApp, original: String, modified: String, title: Option<String>) {
    let state = app.tool_state("text_compare");
    if state.compare_tabs.is_empty() {
        state.compare_tabs.push(default_tab());
    }
    stash_active(state);
    let number = next_auto_number(&state.compare_tabs);
    let auto_title = format!("compare-{number}");
    let id = state.compare_next_id;
    state.compare_next_id = state.compare_next_id.saturating_add(1);
    let (title, auto_title) = title.map_or_else(
        || (auto_title.clone(), auto_title),
        |title| (title, String::new()),
    );
    state.compare_tabs.push(CompareTab {
        id,
        title,
        auto_title,
        pinned: false,
        original,
        modified,
    });
    state.active_compare_tab = state.compare_tabs.len() - 1;
    restore_active(state);
    persist_workspace(app);
    if app.handle.is_some() {
        crate::tools::execute_current(app);
    }
}

/// 按任意 EOL（`\r\n` / `\n` / 孤立 `\r`）切行，保留末尾空段（与 GPUI `split_eol_lines` 同口径）。
fn split_eol_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                lines.push(text[start..index].to_string());
                index += 1;
                if index < bytes.len() && bytes[index] == b'\n' {
                    index += 1;
                }
                start = index;
            }
            b'\n' => {
                lines.push(text[start..index].to_string());
                index += 1;
                start = index;
            }
            _ => index += 1,
        }
    }
    lines.push(text[start..].to_string());
    lines
}

fn read_line_range(text: &str, start: usize, end: usize) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = split_eol_lines(text);
    let from = start.max(1);
    let to = end.min(lines.len());
    if from > to {
        return String::new();
    }
    lines[from - 1..to].join(eol)
}

/// 复制差异块到对侧（移植 GPUI/Tauri `applyDiffBlockCopy`，保留 CRLF、纯插入/纯删除锚点）。
///
/// `from_original` 表示块内容取自左侧（原文）还是右侧（修改后）；返回对侧新全文。
#[must_use]
pub fn apply_block_copy(
    from_text: &str,
    to_text: &str,
    block: &crate::tools::CompareBlock,
    from_original: bool,
) -> String {
    let (src_start, src_end, dst_start, dst_end) = if from_original {
        (
            block.orig_start,
            block.orig_end,
            block.mod_start,
            block.mod_end,
        )
    } else {
        (
            block.mod_start,
            block.mod_end,
            block.orig_start,
            block.orig_end,
        )
    };
    let (Some(src_start), Some(src_end)) = (src_start, src_end) else {
        return to_text.to_string();
    };
    let source = read_line_range(from_text, src_start, src_end);
    let to_eol = if to_text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut to_lines = split_eol_lines(to_text);
    let src_lines = split_eol_lines(&source);
    let (Some(dst_start), Some(dst_end)) = (dst_start, dst_end) else {
        let insert_at = src_start.saturating_sub(1).min(to_lines.len());
        let tail = to_lines.split_off(insert_at);
        to_lines.extend(src_lines);
        to_lines.extend(tail);
        return to_lines.join(to_eol);
    };
    let from = dst_start.max(1);
    let to = dst_end.min(to_lines.len());
    if from > to {
        return to_text.to_string();
    }
    let mut next = Vec::with_capacity(to_lines.len() + src_lines.len());
    next.extend(to_lines.drain(..(from - 1)));
    next.extend(src_lines);
    next.extend(to_lines.drain(to - (from - 1)..));
    next.join(to_eol)
}

/// 复制当前差异块到对侧并立即重算比较（返回是否发生修改）。
pub fn copy_compare_block(app: &mut QraftApp, from_original: bool) -> bool {
    let Some(block) = app
        .tools
        .get("text_compare")
        .and_then(|state| state.compare.as_ref())
        .and_then(|compare| compare.blocks.get(compare.current).cloned())
    else {
        return false;
    };
    let Some((from_text, to_text)) = app.tools.get("text_compare").map(|state| {
        if from_original {
            (state.input.text.clone(), state.second.text.clone())
        } else {
            (state.second.text.clone(), state.input.text.clone())
        }
    }) else {
        return false;
    };
    let next = apply_block_copy(&from_text, &to_text, &block, from_original);
    if next == to_text {
        return false;
    }
    let state = app.tool_state("text_compare");
    if from_original {
        state.second.replace_text_recorded(next);
    } else {
        state.input.replace_text_recorded(next);
    }
    stash_active(state);
    let input = format!("{}\n---\n{}", state.input.text, state.second.text);
    let values = state.snapshot_values();
    state.compare = crate::tools::run::build_compare(&input, &values);
    state.output_text = similar::TextDiff::from_lines(&state.input.text, &state.second.text)
        .unified_diff()
        .header("original", "modified")
        .to_string();
    state.output = TextEdit::new(state.output_text.clone());
    state.error = None;
    state.status = None;
    persist_workspace(app);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated_app(tag: &str) -> QraftApp {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-compare-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = std::fs::create_dir_all(&dir);
        crate::prefs::set_test_data_dir(dir);
        QraftApp::default()
    }

    #[test]
    fn tabs_new_switch_close_and_swap_keep_content() {
        let mut app = isolated_app("tabs");
        app.open_tool("text_compare");
        {
            let state = app.tool_state("text_compare");
            state.input = TextEdit::new("alpha\nbeta");
            state.second = TextEdit::new("alpha\nBETA");
        }
        new_tab(&mut app);
        {
            let state = app.tool_state("text_compare");
            assert_eq!(state.compare_tabs.len(), 2);
            assert_eq!(state.active_compare_tab, 1);
            assert_eq!(state.compare_tabs[0].title, "alpha");
            state.input = TextEdit::new("one");
            state.second = TextEdit::new("two");
        }
        switch_tab(&mut app, 0);
        {
            let state = app.tool_state("text_compare");
            assert_eq!(state.input.text, "alpha\nbeta");
            assert_eq!(state.second.text, "alpha\nBETA");
            assert_eq!(state.compare_tabs[1].original, "one");
            assert_eq!(state.compare_tabs[1].modified, "two");
        }
        swap_sides(&mut app);
        {
            let state = app.tool_state("text_compare");
            assert_eq!(state.input.text, "alpha\nBETA");
            assert_eq!(state.second.text, "alpha\nbeta");
            assert_eq!(state.compare_tabs[0].original, "alpha\nBETA");
        }
        close_tab(&mut app, 0);
        {
            let state = app.tool_state("text_compare");
            assert_eq!(state.compare_tabs.len(), 1);
            assert_eq!(state.input.text, "one");
            assert_eq!(state.second.text, "two");
        }
        assert_eq!(app.prefs.compare_workspace.docs.len(), 1);
    }

    #[test]
    fn workspace_hydrates_from_prefs() {
        let mut app = isolated_app("hydrate");
        app.open_tool("text_compare");
        {
            let state = app.tool_state("text_compare");
            state.input = TextEdit::new("left side");
            state.second = TextEdit::new("right side");
        }
        persist_workspace(&mut app);
        let saved = app.prefs.clone();
        let mut restored = QraftApp {
            prefs: saved,
            ..QraftApp::default()
        };
        restored.open_tool("text_compare");
        let state = restored.tool_state("text_compare");
        assert_eq!(state.input.text, "left side");
        assert_eq!(state.second.text, "right side");
        assert_eq!(state.compare_tabs.len(), 1);
    }

    #[test]
    fn derive_title_uses_first_nonempty_line() {
        assert_eq!(
            derive_title("\n  hello world\nsecond", "compare-1"),
            "hello world"
        );
        assert_eq!(derive_title("ab\n", "compare-2"), "compare-2");
        let long = "x".repeat(50);
        let title = derive_title(&long, "compare-3");
        assert_eq!(title.chars().count(), TITLE_MAX + 1);
        assert!(title.ends_with('…'));
    }

    #[test]
    fn poll_autosave_throttles_clean_ticks_and_persists_dirty() {
        let mut app = isolated_app("autosave");
        app.open_tool("text_compare");
        {
            let state = app.tool_state("text_compare");
            state.input = TextEdit::new("left");
            state.second = TextEdit::new("right");
        }
        assert!(!poll_autosave(&mut app));
        assert_eq!(app.prefs.compare_workspace.docs.len(), 1);
        let saved_fingerprint = app.tool_state("text_compare").compare_persist_fingerprint;

        // 节流窗口内再次轮询直接返回。
        assert!(!poll_autosave(&mut app));
        // 窗口已过且内容未变：推进节拍但不重写。
        app.tool_state("text_compare").compare_last_persist = Some(
            Instant::now()
                .checked_sub(Duration::from_secs(1))
                .expect("instant in the past"),
        );
        assert!(!poll_autosave(&mut app));
        let state = app.tool_state("text_compare");
        assert_eq!(state.compare_persist_fingerprint, saved_fingerprint);
        assert!(
            state
                .compare_last_persist
                .expect("clean tick records throttle time")
                .elapsed()
                < Duration::from_secs(1)
        );

        // 内容变化且窗口已过：自动持久化新正文。
        {
            let state = app.tool_state("text_compare");
            state.input = TextEdit::new("changed");
            state.compare_last_persist = Some(
                Instant::now()
                    .checked_sub(Duration::from_secs(1))
                    .expect("instant in the past"),
            );
        }
        assert!(!poll_autosave(&mut app));
        assert_eq!(app.prefs.compare_workspace.docs[0].original, "changed");
    }

    fn block(
        orig: Option<(usize, usize)>,
        modified: Option<(usize, usize)>,
    ) -> crate::tools::CompareBlock {
        crate::tools::CompareBlock {
            first: 0,
            last: 0,
            orig_start: orig.map(|range| range.0),
            orig_end: orig.map(|range| range.1),
            mod_start: modified.map(|range| range.0),
            mod_end: modified.map(|range| range.1),
        }
    }

    #[test]
    fn block_copy_replaces_paired_range_both_directions() {
        let b = block(Some((2, 2)), Some((2, 2)));
        assert_eq!(
            apply_block_copy("a\nb\nc\n", "a\nB\nc\n", &b, true),
            "a\nb\nc\n"
        );
        assert_eq!(
            apply_block_copy("a\nB\nc\n", "a\nb\nc\n", &b, false),
            "a\nB\nc\n"
        );
    }

    #[test]
    fn block_copy_handles_pure_insert_delete_and_crlf() {
        let insert = block(None, Some((2, 2)));
        assert_eq!(
            apply_block_copy("a\nX\nc\n", "a\nc\n", &insert, false),
            "a\nX\nc\n"
        );
        let delete = block(Some((2, 2)), None);
        assert_eq!(
            apply_block_copy("a\nX\nc\n", "a\nc\n", &delete, true),
            "a\nX\nc\n"
        );
        let paired = block(Some((2, 2)), Some((2, 2)));
        assert_eq!(
            apply_block_copy("a\nb\nc\n", "a\r\nB\r\nc\r\n", &paired, true),
            "a\r\nb\r\nc\r\n"
        );
        let missing = block(None, Some((2, 2)));
        assert_eq!(
            apply_block_copy("a\nc\n", "a\nX\nc\n", &missing, true),
            "a\nX\nc\n"
        );
    }

    #[test]
    fn copy_compare_block_updates_opposite_side_and_recomputes() {
        let mut app = isolated_app("block-copy");
        app.open_tool("text_compare");
        let values = app.tool_state("text_compare").snapshot_values();
        {
            let state = app.tool_state("text_compare");
            state.input = TextEdit::new("a\nb\nc\n");
            state.second = TextEdit::new("a\nB\nc\n");
            let input = format!("{}\n---\n{}", state.input.text, state.second.text);
            state.compare = crate::tools::run::build_compare(&input, &values);
        }
        assert!(copy_compare_block(&mut app, true));
        let state = app.tool_state("text_compare");
        assert_eq!(state.second.text, "a\nb\nc\n");
        assert_eq!(
            state
                .compare
                .as_ref()
                .map_or(1, |compare| compare.blocks.len()),
            0
        );
    }
}
