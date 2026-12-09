//! JSON 数组表格（GPUI 视图）：对象数组 / 二维数组 → 只读表格。
//!
//! 列取所有对象键的并集（按首次出现顺序）；`deep_flatten` 把嵌套对象映射
//! 为 `a.b.c` 点路径，数组与非展平时的嵌套对象都序列化为 JSON 字符串。
//! 输入是二维数组时可选「首行作表头」；行虚拟化走 `uniform_list`，列宽按
//! 内容在 120–320px 间取档、外层横向滚动，表头与数据行共享同一条横向滚动
//! 视口；截断单元格悬浮显示全文。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::cmp::Ordering;
use std::ops::Range;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{InputEvent, TextareaState};
use gpui::component::switch::Switch;
use gpui::component::tooltip::Tooltip;
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Hsla, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Subscription, UniformListScrollHandle,
    Window, div, px, uniform_list,
};
use serde_json::{Map, Value};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 列宽按内容估算，限制在 120–320px；超宽时整表横向滚动。
const MIN_COLUMN_WIDTH: f32 = 120.;
const MAX_COLUMN_WIDTH: f32 = 320.;
const DEFAULT_COLUMN_WIDTH: f32 = 160.;
/// 数据行高（`uniform_list` 要求逐行等高）。
const ROW_HEIGHT: f32 = 24.;
/// 表头行高，与结果面板标题栏同档。
const HEADER_HEIGHT: f32 = 26.;

/// 建表失败原因；渲染时再按语言取文案。
#[derive(Clone, Debug, PartialEq, Eq)]
enum TableError {
    /// JSON 语法错误，附带解析器原文（与 Tauri 版直接展示 parse 错误一致）。
    InvalidJson(String),
    /// 顶层既不是数组也不是对象。
    NotArray,
}

/// 表格数据：列名 + 每行与列一一对应的单元格文本。
#[derive(Clone, Debug, Default)]
struct TableData {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// JSON 数组表格视图。
pub struct JsonArrayTableView {
    input: gpui::Entity<TextareaState>,
    lang: Lang,
    deep_flatten: bool,
    first_row_header: bool,
    table: Option<TableData>,
    error: Option<TableError>,
    is_matrix: bool,
    /// 当前排序列与方向：`None` 为原始顺序；切换列重置为升序。
    sort: Option<(usize, bool)>,
    rows_scroll: UniformListScrollHandle,
    /// 输入变更订阅；持有到视图销毁，避免 `Entity::subscribe` 提前解绑。
    _input_subscription: Subscription,
}

impl JsonArrayTableView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.json_array_table.input_title"))
        });
        let input_subscription =
            cx.subscribe(&input, |this: &mut ToolView, _, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                if let Some(view) = this.json_array_table_mut() {
                    view.refresh(cx);
                }
                cx.notify();
            });
        let rows_scroll = UniformListScrollHandle::new();
        // 滚动 glide 只重绘内容区域，不触发壳层整树重绘。
        rows_scroll.0.borrow().base_handle.isolate_glides();
        Self {
            input,
            lang,
            deep_flatten: false,
            first_row_header: false,
            table: None,
            error: None,
            is_matrix: false,
            sort: None,
            rows_scroll,
            _input_subscription: input_subscription,
        }
    }

    /// 重新解析当前输入；开关变化与编辑输入都走这里。
    fn refresh(&mut self, cx: &App) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.table = None;
            self.error = None;
            self.is_matrix = false;
            return;
        }
        match parse_table(&text, self.deep_flatten, self.first_row_header, self.lang) {
            Ok((table, is_matrix)) => {
                self.table = Some(table);
                self.error = None;
                self.is_matrix = is_matrix;
                self.apply_sort();
            }
            Err(error) => {
                self.table = None;
                self.error = Some(error);
                self.is_matrix = false;
            }
        }
    }

    fn set_deep_flatten(&mut self, checked: bool, cx: &App) {
        self.deep_flatten = checked;
        self.refresh(cx);
    }

    fn set_first_row_header(&mut self, checked: bool, cx: &App) {
        self.first_row_header = checked;
        self.refresh(cx);
    }

    /// 表头点击：同列在升序 / 降序 / 原序之间循环，换列从升序开始。
    fn toggle_sort(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((current, true)) if current == column => Some((column, false)),
            Some((current, false)) if current == column => None,
            _ => Some((column, true)),
        };
        self.apply_sort();
    }

    /// 按当前排序列重排行；解析新输入后也会调用，保持排序状态。
    fn apply_sort(&mut self) {
        let Some((column, ascending)) = self.sort else {
            return;
        };
        let Some(table) = self.table.as_mut() else {
            return;
        };
        table.rows.sort_by(|left, right| {
            let order = compare_cells(
                left.get(column).map_or("", String::as_str),
                right.get(column).map_or("", String::as_str),
            );
            if ascending { order } else { order.reverse() }
        });
    }

    /// 全局 Ctrl+L：清空输入（表格与错误随输入清空）。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    /// 全局 Ctrl+Shift+C：复制 TSV 表格。
    pub fn shortcut_copy_output(&mut self, cx: &mut Context<ToolView>) {
        self.copy_tsv(cx);
    }

    /// TSV 导出文本（含表头，字段按 Excel 口径转义）；无数据时为 `None`。
    fn tsv(&self) -> Option<String> {
        let table = self.table.as_ref()?;
        if table.columns.is_empty() {
            return None;
        }
        let mut lines = Vec::with_capacity(table.rows.len() + 1);
        lines.push(
            table
                .columns
                .iter()
                .map(|cell| escape_tsv(cell))
                .collect::<Vec<_>>()
                .join("\t"),
        );
        for row in &table.rows {
            lines.push(
                row.iter()
                    .map(|cell| escape_tsv(cell))
                    .collect::<Vec<_>>()
                    .join("\t"),
            );
        }
        Some(lines.join("\r\n"))
    }

    fn copy_tsv(&self, cx: &mut Context<ToolView>) {
        Self::copy_text(self.tsv(), cx);
    }

    fn copy_text(text: Option<String>, cx: &mut Context<ToolView>) {
        if let Some(text) = text {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    /// CSV 导出文本（RFC 4180 口径）；无数据时为 `None`。
    fn csv(&self) -> Option<String> {
        let table = self.table.as_ref()?;
        if table.columns.is_empty() {
            return None;
        }
        let mut lines = Vec::with_capacity(table.rows.len() + 1);
        lines.push(
            table
                .columns
                .iter()
                .map(|cell| escape_csv(cell))
                .collect::<Vec<_>>()
                .join(","),
        );
        for row in &table.rows {
            lines.push(
                row.iter()
                    .map(|cell| escape_csv(cell))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
        Some(lines.join("\r\n"))
    }

    /// Markdown 表格文本；无数据时为 `None`。
    fn markdown(&self) -> Option<String> {
        let table = self.table.as_ref()?;
        if table.columns.is_empty() {
            return None;
        }
        let mut lines = Vec::with_capacity(table.rows.len() + 2);
        lines.push(format!(
            "| {} |",
            table
                .columns
                .iter()
                .map(|cell| escape_markdown(cell))
                .collect::<Vec<_>>()
                .join(" | ")
        ));
        lines.push(format!(
            "| {} |",
            vec!["---"; table.columns.len()].join(" | ")
        ));
        for row in &table.rows {
            lines.push(format!(
                "| {} |",
                row.iter()
                    .map(|cell| escape_markdown(cell))
                    .collect::<Vec<_>>()
                    .join(" | ")
            ));
        }
        Some(lines.join("\n"))
    }

    /// 通过保存对话框导出当前表格；无数据时静默返回。
    fn save_table(&self, text: Option<String>, extension: &str) {
        let Some(text) = text else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(i18n::t(self.lang, "tools.json_array_table.table_title"))
            .set_file_name(format!("table.{extension}"))
            .save_file()
        else {
            return;
        };
        let _ = std::fs::write(path, text);
    }

    fn summary(&self, lang: Lang) -> Option<String> {
        let table = self.table.as_ref()?;
        let rows = table.rows.len().to_string();
        let cols = table.columns.len().to_string();
        Some(i18n::t_with(
            lang,
            "tools.json_array_table.table_summary",
            &[("rows", &rows), ("cols", &cols)],
        ))
    }

    /// 表格主体：按内容定宽的表头 + 虚拟化数据行，共用一个横向滚动容器。
    fn table_body(&self, table: &TableData, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let viewport = config::viewport_size(window).0;
        let available = ((viewport - 300.) / 2.).max(180.);
        let widths = column_widths(table, available);
        let total_width = px(widths.iter().sum::<f32>().max(1.));
        let sort = self.sort;
        let header = div()
            .flex()
            .flex_shrink_0()
            .h(px(HEADER_HEIGHT))
            .w(total_width)
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .children(table.columns.iter().enumerate().map(|(index, column)| {
                header_cell(
                    column,
                    widths.get(index).copied().unwrap_or(DEFAULT_COLUMN_WIDTH),
                    theme.border,
                    theme.muted_foreground,
                    index,
                    sort.and_then(|(sorted, ascending)| (sorted == index).then_some(ascending)),
                    cx,
                )
            }));

        let row_widths = widths;
        let list = uniform_list(
            "json-array-rows",
            table.rows.len(),
            cx.processor(move |this: &mut ToolView, range: Range<usize>, _window, cx| {
                let Some(view) = this.json_array_table_mut() else {
                    return Vec::new();
                };
                let Some(table) = view.table.as_ref() else {
                    return Vec::new();
                };
                let theme = cx.theme();
                range
                    .filter(|index| *index < table.rows.len())
                    .map(|index| {
                        let mut row = div()
                            .id(("json-array-row", index))
                            .flex()
                            .items_center()
                            .w_full()
                            .h(px(ROW_HEIGHT));
                        if index % 2 == 1 {
                            row = row.bg(theme.muted);
                        }
                        row.children(table.rows[index].iter().enumerate().map(
                            |(column, cell)| {
                                row_cell(
                                    cell,
                                    row_widths
                                        .get(column)
                                        .copied()
                                        .unwrap_or(DEFAULT_COLUMN_WIDTH),
                                    index,
                                    column,
                                    theme.border,
                                    theme.foreground,
                                )
                            },
                        ))
                        .into_any_element()
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .h_full()
        .w_full()
        .track_scroll(&self.rows_scroll);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .id("json-array-table-root")
            .overflow_x_scroll()
            .child(header)
            .child(div().flex_1().min_h_0().w(total_width).child(list))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    #[allow(clippy::similar_names)] // csv / tsv 导出按钮命名只差一个字母
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.json_array_table.caption_flatten"),
            Some(i18n::t(lang, "tools.json_array_table.deep_flatten_hint")),
            Switch::new("jat-deep-flatten")
                .checked(self.deep_flatten)
                .label(i18n::t(lang, "tools.json_array_table.deep_flatten"))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.json_array_table_mut() {
                        view.set_deep_flatten(*checked, cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        )];

        if self.is_matrix {
            rows.push(config::config_row(
                i18n::t(lang, "tools.json_array_table.caption_header"),
                Some(i18n::t(
                    lang,
                    "tools.json_array_table.first_row_header_hint",
                )),
                Switch::new("jat-first-row-header")
                    .checked(self.first_row_header)
                    .label(i18n::t(lang, "tools.json_array_table.first_row_header"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.json_array_table_mut() {
                            view.set_first_row_header(*checked, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        let input_pane = config::text_pane(
            i18n::t(lang, "tools.json_array_table.input_title").to_string(),
            Vec::new(),
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(&self.input, false, 2, cx))
                .into_any_element(),
            cx,
        );

        let copy_tsv = Button::new("jat-copy-tsv")
            .small()
            .ghost()
            .label(i18n::t(lang, "tools.json_array_table.copy_tsv"))
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.json_array_table_mut() {
                    view.copy_tsv(cx);
                }
            }))
            .into_any_element();
        let copy_markdown = Button::new("jat-copy-markdown")
            .small()
            .ghost()
            .label(i18n::t(lang, "tools.json_array_table.copy_markdown"))
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.json_array_table_mut() {
                    Self::copy_text(view.markdown(), cx);
                }
            }))
            .into_any_element();
        let export_csv = Button::new("jat-download-csv")
            .small()
            .ghost()
            .label(i18n::t(lang, "tools.json_array_table.download_csv"))
            .on_click(cx.listener(|this: &mut ToolView, _, _, _| {
                if let Some(view) = this.json_array_table_mut() {
                    view.save_table(view.csv(), "csv");
                }
            }))
            .into_any_element();
        let export_tsv = Button::new("jat-download-tsv")
            .small()
            .ghost()
            .label(i18n::t(lang, "tools.json_array_table.download_tsv"))
            .on_click(cx.listener(|this: &mut ToolView, _, _, _| {
                if let Some(view) = this.json_array_table_mut() {
                    view.save_table(view.tsv(), "tsv");
                }
            }))
            .into_any_element();
        let table_header = config::pane_header(
            i18n::t(lang, "tools.json_array_table.table_title").to_string(),
            vec![copy_tsv, copy_markdown, export_csv, export_tsv],
            theme.border,
            theme.popover,
        );

        let body: AnyElement = if let Some(error) = self.error.as_ref() {
            let message = match error {
                TableError::InvalidJson(message) => message.clone(),
                TableError::NotArray => {
                    i18n::t(lang, "tools.json_array_table.not_array").to_string()
                }
            };
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::error_banner(&message, cx))
                .into_any_element()
        } else if let Some(table) = self
            .table
            .as_ref()
            .filter(|table| !table.columns.is_empty())
        {
            self.table_body(table, window, cx)
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(config::empty_hint(
                    i18n::t(lang, "tools.json_array_table.empty_state"),
                    cx,
                ))
                .into_any_element()
        };

        let status = self
            .summary(lang)
            .unwrap_or_else(|| i18n::t(lang, "tools.json_array_table.empty_state").to_string());
        let status_bar = div()
            .flex_shrink_0()
            .w_full()
            .flex()
            .items_center()
            .justify_end()
            .border_t_1()
            .border_color(theme.border)
            .px(px(8.))
            .py(px(2.))
            .truncate()
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(status);

        let table_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(table_header)
            .child(body)
            .child(status_bar);

        let split = config::split_half(
            "json-array-table-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            table_pane.into_any_element(),
            cx,
        );

        div()
            .id("json-array-table")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.json_array_table.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 按字符数估算列宽；`u16` 截断后再转 `f32`，宽度上限 320px 远小于其值域。
fn estimated_width(chars: usize) -> f32 {
    let chars = u16::try_from(chars).unwrap_or(u16::MAX);
    f32::from(chars)
        .mul_add(8.5, 16.)
        .clamp(MIN_COLUMN_WIDTH, MAX_COLUMN_WIDTH)
}

/// 按表头与各列最长内容估算列宽，限制在 120–320px；内容不足时按比例铺满可用宽度。
fn column_widths(table: &TableData, available: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = table
        .columns
        .iter()
        .enumerate()
        .map(|(column, header)| {
            // 只采样前 200 行估算宽度：全量扫描会让大表每帧 O(rows × cols)。
            let chars = table
                .rows
                .iter()
                .take(200)
                .filter_map(|row| row.get(column))
                .map(|cell| cell.chars().count())
                .chain(std::iter::once(header.chars().count()))
                .max()
                .unwrap_or(0);
            estimated_width(chars)
        })
        .collect();
    let total: f32 = widths.iter().sum();
    if total > 0. && total < available {
        let scale = available / total;
        for width in &mut widths {
            *width *= scale;
        }
    }
    widths
}

/// 表头单元格：内容列宽、排序箭头、点击切换排序。
fn header_cell(
    text: &str,
    width: f32,
    border: Hsla,
    color: Hsla,
    column: usize,
    sort: Option<bool>,
    cx: &Context<ToolView>,
) -> AnyElement {
    let icon = match sort {
        Some(true) => "arrow-up",
        Some(false) => "arrow-down",
        None => "arrow-up-down",
    };
    div()
        .id(("json-array-header", column))
        .flex()
        .items_center()
        .gap(px(4.))
        .flex_shrink_0()
        .w(px(width))
        .h_full()
        .px(px(8.))
        .border_r_1()
        .border_color(border)
        .cursor_pointer()
        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.json_array_table_mut() {
                view.toggle_sort(column);
            }
            cx.notify();
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(color)
                .child(text.to_string()),
        )
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(11.))
                .text_color(color),
        )
        .into_any_element()
}

/// 数据单元格：内容列宽、单行截断；截断时悬浮显示全文。
fn row_cell(
    text: &str,
    width: f32,
    row: usize,
    column: usize,
    border: Hsla,
    color: Hsla,
) -> AnyElement {
    let truncated = estimated_width(text.chars().count()) > width;
    let tooltip_text = text.to_string();
    div()
        .id(("json-array-cell", row * 1000 + column))
        .flex()
        .items_center()
        .flex_shrink_0()
        .w(px(width))
        .h_full()
        .px(px(8.))
        .border_r_1()
        .border_color(border)
        .truncate()
        .text_size(px(12.))
        .text_color(color)
        .when(truncated, |this| {
            this.tooltip(move |window, cx| {
                Tooltip::new(tooltip_text.clone())
                    .max_w(px(480.))
                    .build(window, cx)
            })
        })
        .child(text.to_string())
        .into_any_element()
}

/// 单元格文本：`null` 空串、标量按字面、对象 / 数组序列化为 JSON。
fn cell_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Array(_) | Value::Object(_) => {
            serde_json::to_string(value).unwrap_or_else(|_| String::new())
        }
    }
}

/// 递归展平对象；`deep` 时嵌套对象展开为点路径，其余值原样落入叶子。
fn flatten_object(
    object: &Map<String, Value>,
    deep: bool,
    prefix: &str,
    out: &mut Vec<(String, Value)>,
) {
    for (key, value) in object {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            Value::Object(nested) if deep => flatten_object(nested, true, &path, out),
            _ => out.push((path, value.clone())),
        }
    }
}

/// 对象数组（含单个对象）建表：列取键并集，标量元素归入 `value` 列。
fn build_object_table(items: &[&Value], deep: bool) -> TableData {
    let mut flattened: Vec<Option<Vec<(String, Value)>>> = Vec::with_capacity(items.len());
    for item in items {
        flattened.push(item.as_object().map(|object| {
            let mut entries = Vec::new();
            flatten_object(object, deep, "", &mut entries);
            entries
        }));
    }

    let mut columns: Vec<String> = Vec::new();
    let mut has_scalar = false;
    for entries in &flattened {
        match entries {
            Some(entries) => {
                for (key, _) in entries {
                    if !columns.contains(key) {
                        columns.push(key.clone());
                    }
                }
            }
            None => has_scalar = true,
        }
    }
    if has_scalar && !columns.iter().any(|column| column == "value") {
        columns.push("value".to_string());
    }

    let rows = flattened
        .iter()
        .enumerate()
        .map(|(index, entries)| match entries {
            Some(entries) => columns
                .iter()
                .map(|column| {
                    entries
                        .iter()
                        .find(|(key, _)| key == column)
                        .map_or_else(String::new, |(_, value)| cell_text(value))
                })
                .collect(),
            None => columns
                .iter()
                .map(|column| {
                    if column == "value" {
                        cell_text(items[index])
                    } else {
                        String::new()
                    }
                })
                .collect(),
        })
        .collect();

    TableData { columns, rows }
}

/// 二维数组建表；`first_row_header` 时首行转列名，否则用「列 N」。
fn build_matrix_table(matrix: &[Vec<String>], first_row_header: bool, lang: Lang) -> TableData {
    let width = matrix.iter().map(Vec::len).max().unwrap_or(0);
    if first_row_header && matrix.len() > 1 {
        let columns: Vec<String> = matrix[0]
            .iter()
            .enumerate()
            .map(|(index, value)| {
                if value.is_empty() {
                    (index + 1).to_string()
                } else {
                    value.clone()
                }
            })
            .collect();
        let rows = matrix[1..]
            .iter()
            .map(|row| {
                columns
                    .iter()
                    .enumerate()
                    .map(|(index, _)| row.get(index).cloned().unwrap_or_default())
                    .collect()
            })
            .collect();
        return TableData { columns, rows };
    }

    let columns = (1..=width)
        .map(|number| {
            i18n::t_with(
                lang,
                "tools.json_array_table.column_n",
                &[("n", &number.to_string())],
            )
        })
        .collect();
    let rows = matrix
        .iter()
        .map(|row| {
            (0..width)
                .map(|index| row.get(index).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    TableData { columns, rows }
}

/// 解析输入并建表；返回值第二项标记输入是否为「数组的数组」。
fn parse_table(
    text: &str,
    deep_flatten: bool,
    first_row_header: bool,
    lang: Lang,
) -> Result<(TableData, bool), TableError> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| TableError::InvalidJson(error.to_string()))?;
    let items: Vec<&Value> = match &value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => vec![&value],
        _ => return Err(TableError::NotArray),
    };
    if items.is_empty() {
        return Ok((TableData::default(), false));
    }

    let is_matrix = matches!(&value, Value::Array(_)) && items.iter().all(|item| item.is_array());
    if is_matrix {
        let matrix: Vec<Vec<String>> = items
            .iter()
            .map(|row| {
                row.as_array()
                    .map_or_else(Vec::new, |cells| cells.iter().map(cell_text).collect())
            })
            .collect();
        return Ok((build_matrix_table(&matrix, first_row_header, lang), true));
    }

    Ok((build_object_table(&items, deep_flatten), false))
}

/// TSV 字段转义：含分隔符 / 引号 / 换行时双引号包裹并内部双写引号。
fn escape_tsv(cell: &str) -> String {
    if cell.contains('\t') || cell.contains('"') || cell.contains('\n') {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

/// 排序比较：两边都能解析为数字时按数值，否则忽略大小写按文本；空值靠后。
fn compare_cells(left: &str, right: &str) -> Ordering {
    if left.is_empty() != right.is_empty() {
        return if left.is_empty() {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    match (left.trim().parse::<f64>(), right.trim().parse::<f64>()) {
        (Ok(left), Ok(right)) => left.partial_cmp(&right).unwrap_or(Ordering::Equal),
        _ => left.to_lowercase().cmp(&right.to_lowercase()),
    }
}

/// CSV 字段转义：含逗号 / 引号 / 换行时双引号包裹并内部双写引号。
fn escape_csv(cell: &str) -> String {
    if cell.contains(',') || cell.contains('"') || cell.contains('\n') || cell.contains('\r') {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

/// Markdown 表格单元格：竖线转义、换行压成空格。
fn escape_markdown(cell: &str) -> String {
    cell.replace('|', "\\|").replace(['\r', '\n'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_of(input: &str, deep: bool) -> TableData {
        parse_table(input, deep, false, Lang::ZhCn)
            .expect("parse table")
            .0
    }

    #[test]
    fn union_of_keys_keeps_first_appearance_order() {
        let table = table_of(r#"[{"b":1,"a":"x"},{"c":true,"a":"y"}]"#, false);
        assert_eq!(table.columns, vec!["b", "a", "c"]);
        assert_eq!(
            table.rows,
            vec![
                vec!["1".to_string(), "x".to_string(), String::new()],
                vec![String::new(), "y".to_string(), "true".to_string()],
            ]
        );
    }

    #[test]
    fn deep_flatten_uses_dot_paths_and_serializes_arrays() {
        let table = table_of(r#"[{"user":{"name":"A","tags":["x"]},"id":1}]"#, true);
        assert_eq!(table.columns, vec!["user.name", "user.tags", "id"]);
        assert_eq!(table.rows[0][0], "A");
        assert_eq!(table.rows[0][1], r#"["x"]"#);
        assert_eq!(table.rows[0][2], "1");
    }

    #[test]
    fn shallow_nested_object_is_serialized_not_split() {
        let table = table_of(r#"[{"user":{"name":"A"}}]"#, false);
        assert_eq!(table.columns, vec!["user"]);
        assert_eq!(table.rows[0][0], r#"{"name":"A"}"#);
    }

    #[test]
    fn single_object_becomes_one_row() {
        let table = table_of(r#"{"a":1,"b":"two"}"#, false);
        assert_eq!(table.columns, vec!["a", "b"]);
        assert_eq!(table.rows, vec![vec!["1".to_string(), "two".to_string()]]);
    }

    #[test]
    fn scalar_items_go_to_value_column() {
        let table = table_of(r#"[{"a":1},2,null]"#, false);
        assert_eq!(table.columns, vec!["a", "value"]);
        assert_eq!(table.rows[1], vec![String::new(), "2".to_string()]);
        assert_eq!(table.rows[2], vec![String::new(), String::new()]);
    }

    #[test]
    fn non_array_non_object_input_reports_not_array() {
        assert_eq!(
            parse_table("42", false, false, Lang::ZhCn).unwrap_err(),
            TableError::NotArray
        );
        assert_eq!(
            parse_table("\"text\"", false, false, Lang::ZhCn).unwrap_err(),
            TableError::NotArray
        );
    }

    #[test]
    fn invalid_json_keeps_parser_message() {
        match parse_table("[", false, false, Lang::ZhCn) {
            Err(TableError::InvalidJson(message)) => assert_ne!(message, ""),
            other => panic!("expected invalid json, got {other:?}"),
        }
    }

    #[test]
    fn matrix_uses_first_row_as_header() {
        let (table, is_matrix) =
            parse_table(r#"[["name","age"],["Alice",30]]"#, false, true, Lang::ZhCn)
                .expect("parse matrix");
        assert!(is_matrix);
        assert_eq!(table.columns, vec!["name", "age"]);
        assert_eq!(
            table.rows,
            vec![vec!["Alice".to_string(), "30".to_string()]]
        );
    }

    #[test]
    fn matrix_without_header_generates_column_names() {
        let (table, _) =
            parse_table(r"[[1,2],[3]]", false, false, Lang::ZhCn).expect("parse matrix");
        assert_eq!(table.columns, vec!["列 1", "列 2"]);
        assert_eq!(
            table.rows,
            vec![
                vec!["1".to_string(), "2".to_string()],
                vec!["3".to_string(), String::new()],
            ]
        );
    }

    #[test]
    fn empty_array_yields_empty_table() {
        let (table, is_matrix) = parse_table("[]", false, false, Lang::ZhCn).expect("parse");
        assert!(!is_matrix);
        assert_eq!(table.columns.len(), 0);
        assert_eq!(table.rows.len(), 0);
    }

    #[test]
    fn tsv_escapes_tabs_quotes_and_newlines() {
        assert_eq!(escape_tsv("plain"), "plain");
        assert_eq!(escape_tsv("a\tb"), "\"a\tb\"");
        assert_eq!(escape_tsv("a\"b"), "\"a\"\"b\"");
        assert_eq!(escape_tsv("a\nb"), "\"a\nb\"");
    }

    #[test]
    fn compare_cells_sorts_numbers_case_insensitively_and_empty_last() {
        assert_eq!(compare_cells("2", "10"), Ordering::Less);
        assert_eq!(compare_cells("Beta", "alpha"), Ordering::Greater);
        assert_eq!(compare_cells("", "alpha"), Ordering::Greater);
        assert_eq!(compare_cells("alpha", ""), Ordering::Less);
    }

    #[test]
    fn csv_and_markdown_escape_specials() {
        assert_eq!(escape_csv("a,b"), "\"a,b\"");
        assert_eq!(escape_csv("a\"b"), "\"a\"\"b\"");
        assert_eq!(escape_csv("plain"), "plain");
        assert_eq!(escape_markdown("a|b"), "a\\|b");
        assert_eq!(escape_markdown("a\nb"), "a b");
    }
}
