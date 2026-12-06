//! 大文件只读视图状态（E5 接入）。
//!
//! 超过 `MAX_EDIT_BYTES` 的文件不整读进内存：这里保存行索引扫描结果与
//! 行窗口缓存，渲染走 `uniform_list` 虚拟滚动。E5 实现前先占位。

use gpui::{IntoElement, ParentElement, Styled, div, px};
use gpui::component::ActiveTheme;

use qraft_runtime::media::large_file::LargeFileInfo;

/// 大文件 Tab 的会话状态（不持久化）。
#[allow(dead_code)] // E5 接入前先占位，避免半成品 UI
#[allow(clippy::struct_excessive_bools)] // 扫描/搜索运行态彼此独立
pub struct LargeFileState {
    pub size: u64,
    pub encoding: String,
    pub eol: String,
    pub line_count: usize,
    pub info: Option<LargeFileInfo>,
    pub scanning: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub search_query: String,
    pub search_case: bool,
    pub search_hits: Vec<(u64, String)>,
    pub search_truncated: bool,
    pub search_running: bool,
    pub search_progress: u8,
    pub goto_input: String,
}

impl LargeFileState {
    #[allow(dead_code)]
    pub fn new(size: u64, encoding: String) -> Self {
        Self {
            size,
            encoding,
            eol: "LF".to_string(),
            line_count: 0,
            info: None,
            scanning: true,
            progress: 0,
            error: None,
            search_query: String::new(),
            search_case: false,
            search_hits: Vec::new(),
            search_truncated: false,
            search_running: false,
            search_progress: 0,
            goto_input: String::new(),
        }
    }
}

/// 大文件只读视图渲染（E5 完成前显示扫描/错误占位，不伪造内容）。
pub(super) fn render(
    tab: &super::EditorTab,
    state: &LargeFileState,
    lang: crate::i18n::Lang,
    cx: &gpui::Context<super::ToolView>,
) -> gpui::AnyElement {
    let theme = cx.theme();
    let body = if let Some(error) = state.error.as_ref() {
        div()
            .flex()
            .h_full()
            .w_full()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(theme.danger)
            .child(crate::i18n::t_with(
                lang,
                "tools.text_editor.large_scan_failed",
                &[("reason", error)],
            ))
            .into_any_element()
    } else if state.scanning {
        div()
            .flex()
            .h_full()
            .w_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(crate::i18n::t_with(
                lang,
                "tools.text_editor.large_scanning",
                &[("percent", &state.progress.to_string())],
            ))
            .into_any_element()
    } else {
        div()
            .flex()
            .h_full()
            .w_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(tab.title.clone())
            .child(super::model::format_bytes(state.size))
            .into_any_element()
    };
    div()
        .flex()
        .h_full()
        .w_full()
        .flex_col()
        .child(
            div()
                .flex()
                .h(px(26.))
                .items_center()
                .gap(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .px(px(10.))
                .text_size(px(11.))
                .child(crate::i18n::t(lang, "tools.text_editor.large_badge").to_string())
                .child(super::model::format_bytes(state.size)),
        )
        .child(div().flex_1().min_h_0().child(body))
        .into_any_element()
}
