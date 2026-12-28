//! 文本编辑器 Markdown 预览：复用 `logic::markdown` 块模型做只读轻量渲染。
//!
//! 与 Markdown 编辑器工具共用解析层，但不带编辑/任务/公式图片能力，
//! 用于文本编辑器的分屏与预览模式；块缓存由宿主按编辑器版本维护。

use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Theme};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveElement,
    IntoElement, ParentElement, ScrollHandle, StatefulInteractiveElement, StrikethroughStyle,
    Styled, StyledText, TestSupportExt as _, div, px,
};

use crate::logic::markdown::{Block, InlineRun, TableBlock};
use crate::ui::tools::ToolView;

use super::EditorTab;

/// 渲染活动 Markdown 标签的预览区。
pub(super) fn render(
    tab: &EditorTab,
    scroll: &ScrollHandle,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let blocks = tab.markdown_blocks(cx);
    div()
        .id("editor-md-preview")
        .test_support()
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .w_full()
        .min_w_0()
        .min_h_0()
        .gap(px(10.))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .vertical_scrollbar(scroll)
        .bg(theme.background)
        .text_color(theme.foreground)
        .p(px(18.))
        .children(blocks.iter().map(|block| block_element(block, theme)))
        .into_any_element()
}

fn block_element(block: &Block, theme: &Theme) -> AnyElement {
    match block {
        Block::Heading { level, runs } => {
            let (size, weight) = match level {
                1 => (24., FontWeight::BOLD),
                2 => (20., FontWeight::BOLD),
                3 => (17., FontWeight::SEMIBOLD),
                4 => (15., FontWeight::SEMIBOLD),
                5 => (14., FontWeight::SEMIBOLD),
                _ => (13., FontWeight::SEMIBOLD),
            };
            inline_element(runs, size, weight, theme.foreground, theme)
        }
        Block::Paragraph(runs) => {
            inline_element(runs, 13., FontWeight::NORMAL, theme.foreground, theme)
        }
        Block::Code { language, text } => {
            let mut card = div()
                .w_full()
                .min_w_0()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.sidebar_accent)
                .overflow_hidden();
            if !language.is_empty() {
                card = card.child(
                    div()
                        .px(px(10.))
                        .pt(px(6.))
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(language.clone()),
                );
            }
            card.child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(theme.foreground)
                    .child(text.clone()),
            )
            .into_any_element()
        }
        Block::Quote(inner) => div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_l_3()
            .border_color(theme.primary.opacity(0.4))
            .pl(px(12.))
            .children(inner.iter().map(|block| block_element(block, theme)))
            .into_any_element(),
        Block::List {
            ordered,
            start,
            items,
        } => list_element(*ordered, *start, items, theme),
        Block::Table(table) => table_element(table, theme),
        Block::Rule => div().h(px(1.)).w_full().bg(theme.border).into_any_element(),
        Block::Math { latex } => div()
            .w_full()
            .flex()
            .justify_center()
            .rounded(px(6.))
            .bg(theme.sidebar_accent)
            .px(px(10.))
            .py(px(8.))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(12.))
            .text_color(theme.foreground)
            .child(format!("$$ {latex} $$"))
            .into_any_element(),
        Block::Html(html) => div()
            .w_full()
            .min_w_0()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar_accent)
            .p(px(8.))
            .font_family(theme.mono_font_family.clone())
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(html.clone())
            .into_any_element(),
    }
}

fn list_element(
    ordered: bool,
    start: u64,
    items: &[crate::logic::markdown::ListItem],
    theme: &Theme,
) -> AnyElement {
    let mut list = div().flex().flex_col().gap(px(4.));
    for (index, item) in items.iter().enumerate() {
        let marker = item.checked.map_or_else(
            || {
                if ordered {
                    format!("{}", start + index as u64)
                } else {
                    "•".to_string()
                }
            },
            |checked| if checked { "☑" } else { "☐" }.to_string(),
        );
        let mut body = div().flex_1().min_w_0().flex().flex_col().gap(px(4.));
        for child in &item.blocks {
            body = body.child(block_element(child, theme));
        }
        list = list.child(
            div()
                .flex()
                .items_start()
                .gap(px(6.))
                .text_size(px(13.))
                .line_height(px(20.))
                .child(
                    div()
                        .flex_shrink_0()
                        .min_w(px(18.))
                        .text_color(theme.muted_foreground)
                        .child(marker),
                )
                .child(body),
        );
    }
    list.into_any_element()
}

fn table_element(table: &TableBlock, theme: &Theme) -> AnyElement {
    let mut rows: Vec<&[Vec<String>]> = Vec::new();
    if !table.header.is_empty() {
        rows.push(&table.header);
    }
    if !table.rows.is_empty() {
        rows.push(&table.rows);
    }
    let columns = rows
        .iter()
        .flat_map(|group| group.iter())
        .map(Vec::len)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut container = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .overflow_hidden();
    let mut row_index = 0usize;
    for group in rows {
        for row in group {
            let header = row_index == 0 && !table.header.is_empty();
            let mut row_el = div()
                .flex()
                .w_full()
                .when(header, |this| this.bg(theme.secondary))
                .when(row_index > 0, |this| {
                    this.border_t_1().border_color(theme.border)
                });
            for column in 0..columns {
                let cell = row.get(column).map_or("", String::as_str);
                row_el = row_el.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px(px(8.))
                        .py(px(4.))
                        .text_size(px(12.))
                        .text_color(theme.foreground)
                        .when(header, |this| this.font_weight(FontWeight::SEMIBOLD))
                        .child(cell.to_string()),
                );
            }
            container = container.child(row_el);
            row_index += 1;
        }
    }
    container.into_any_element()
}

fn inline_element(
    runs: &[InlineRun],
    size: f32,
    weight: FontWeight,
    color: Hsla,
    theme: &Theme,
) -> AnyElement {
    let mut text = String::new();
    let mut highlights = Vec::new();
    let mut mono_overrides = Vec::new();
    for run in runs {
        let shown = if run.image.is_some() && run.text.is_empty() {
            run.image.as_deref().unwrap_or_default()
        } else {
            run.text.as_str()
        };
        let start = text.len();
        text.push_str(shown);
        let end = text.len();
        if start == end {
            continue;
        }
        let is_math = run.math.is_some();
        if run.bold || run.italic || run.strike || run.code || run.link.is_some() || is_math {
            let highlight = HighlightStyle {
                color: run.link.as_ref().map(|_| theme.primary),
                font_weight: run.bold.then_some(FontWeight::BOLD),
                font_style: run.italic.then_some(FontStyle::Italic),
                background_color: (run.code || is_math).then_some(theme.sidebar_accent),
                strikethrough: run.strike.then_some(StrikethroughStyle {
                    thickness: px(1.),
                    color: Some(theme.muted_foreground),
                }),
                ..HighlightStyle::default()
            };
            highlights.push((start..end, highlight));
        }
        if run.code || is_math {
            mono_overrides.push((start..end, theme.mono_font_family.clone()));
        }
    }
    let mut styled = StyledText::new(text);
    if !highlights.is_empty() {
        styled = styled.with_highlights(highlights);
    }
    if !mono_overrides.is_empty() {
        styled = styled.with_font_family_overrides(mono_overrides);
    }
    div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .line_height(px(size * 1.55))
        .child(styled)
        .into_any_element()
}
