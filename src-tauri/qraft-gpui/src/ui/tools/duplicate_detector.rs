//! 重复行检测（GPUI 视图）。
//!
//! 与 Tauri 版 `DuplicateDetector.tsx` 同语义：整行 / 子串（偏移 + 长度）
//! 两种匹配方式，保留首次 / 保留末次 / 全部移除三种去重策略，右侧按首次
//! 出现顺序列出「值 / 数量」，底部汇总总计 / 不重复 / 重复。
//!
//! 纯逻辑放在本文件顶部，用 `HashMap` + `Vec` 一趟 O(n) 归并，10 万行不会
//! 退化成两两比较；视图只收集参数并渲染，不复制规则。

// `_subscriptions` / `_tick` 是「持有即生效」的守卫字段，保留前缀表达用途。
#![allow(clippy::used_underscore_binding)]


// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use gpui::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    Styled, Subscription, Window, div, px, uniform_list,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 输入上限：超过 10MB 不再分析，避免一次按键拖死 UI 线程。
const MAX_INPUT_BYTES: usize = 10 * 1024 * 1024;

/// 匹配方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MatchMode {
    Line,
    Substring,
}

impl MatchMode {
    const fn index(self) -> usize {
        match self {
            Self::Line => 0,
            Self::Substring => 1,
        }
    }
}

/// 去重策略（对重复出现的整组行生效）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DedupeMode {
    KeepFirst,
    KeepLast,
    RemoveAll,
}

impl DedupeMode {
    const fn index(self) -> usize {
        match self {
            Self::KeepFirst => 0,
            Self::KeepLast => 1,
            Self::RemoveAll => 2,
        }
    }

    const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::KeepLast,
            2 => Self::RemoveAll,
            _ => Self::KeepFirst,
        }
    }
}

/// 行归一化选项（默认值与 Tauri 版一致：区分大小写、不修剪、不忽略空行）。
#[derive(Clone, Copy, Debug)]
struct Options {
    case_sensitive: bool,
    trim: bool,
    ignore_empty: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            case_sensitive: true,
            trim: false,
            ignore_empty: false,
        }
    }
}

/// 结果表格行：值 + 出现次数。
#[derive(Clone, Debug, PartialEq, Eq)]
struct DupRow {
    value: String,
    count: usize,
}

/// 汇总统计：总计 = 不重复 + 重复 + 子串模式下无有效键的行。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DupStats {
    total: usize,
    unique: usize,
    duplicates: usize,
}

/// 一组同键行：首次出现时确定展示值，行号按原始顺序追加。
struct Group {
    display: String,
    indices: Vec<usize>,
}

/// 按 LF 拆行并兼容 CRLF；空输入返回空数组，末尾换行产生的空串保留。
fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

/// 把每行归并到同键分组；`Vec<Group>` 的插入顺序即首次出现顺序。
///
/// 返回 `(groups, orphans, counted)`：`orphans` 是子串模式下取不到有效子串
/// 的原始行号（不算重复、去重时始终保留）；`counted` 是参与统计的行数，
/// 忽略空行时不含被跳过的空行。
fn collect_groups(
    lines: &[&str],
    mode: MatchMode,
    offset: usize,
    length: usize,
    options: Options,
) -> (Vec<Group>, Vec<usize>, usize) {
    let mut groups: Vec<Group> = Vec::new();
    let mut lookup: HashMap<String, usize> = HashMap::new();
    let mut orphans = Vec::new();
    let mut counted = 0;

    for (position, raw) in lines.iter().enumerate() {
        let line = if options.trim { raw.trim() } else { raw };
        if options.ignore_empty && line.is_empty() {
            continue;
        }
        counted += 1;

        let segment: Cow<'_, str> = match mode {
            MatchMode::Line => Cow::Borrowed(line),
            MatchMode::Substring => {
                let segment = line.chars().skip(offset).take(length).collect::<String>();
                if segment.is_empty() {
                    orphans.push(position);
                    continue;
                }
                Cow::Owned(segment)
            }
        };
        let key = if options.case_sensitive {
            segment.into_owned()
        } else {
            segment.to_lowercase()
        };
        let display = match mode {
            MatchMode::Line => line.to_string(),
            MatchMode::Substring => (*raw).to_string(),
        };

        match lookup.entry(key) {
            Entry::Occupied(entry) => groups[*entry.get()].indices.push(position),
            Entry::Vacant(entry) => {
                entry.insert(groups.len());
                groups.push(Group {
                    display,
                    indices: vec![position],
                });
            }
        }
    }

    (groups, orphans, counted)
}

/// 生成「值 / 数量」表格行；`include_unique` 关闭时只保留出现 ≥2 次的分组。
fn table_rows(groups: &[Group], include_unique: bool) -> Vec<DupRow> {
    groups
        .iter()
        .filter(|group| include_unique || group.indices.len() > 1)
        .map(|group| DupRow {
            value: group.display.clone(),
            count: group.indices.len(),
        })
        .collect()
}

/// 汇总统计；子串模式的无有效键行只计入 `total`。
fn summarize(groups: &[Group], counted: usize) -> DupStats {
    let mut unique = 0;
    let mut duplicates = 0;
    for group in groups {
        if group.indices.len() == 1 {
            unique += 1;
        } else {
            duplicates += group.indices.len();
        }
    }
    DupStats {
        total: counted,
        unique,
        duplicates,
    }
}

/// 按策略去重并保持原始行序；无有效键行始终保留。
fn dedupe_lines(
    lines: &[&str],
    mode: MatchMode,
    offset: usize,
    length: usize,
    options: Options,
    dedupe: DedupeMode,
) -> Vec<String> {
    let (groups, orphans, _) = collect_groups(lines, mode, offset, length, options);
    let mut keep = vec![false; lines.len()];
    for position in orphans {
        keep[position] = true;
    }
    for group in &groups {
        match (dedupe, group.indices.len()) {
            (_, 1) | (DedupeMode::KeepFirst, _) => {
                if let Some(&first) = group.indices.first() {
                    keep[first] = true;
                }
            }
            (DedupeMode::KeepLast, _) => {
                if let Some(&last) = group.indices.last() {
                    keep[last] = true;
                }
            }
            (DedupeMode::RemoveAll, _) => {}
        }
    }
    lines
        .iter()
        .enumerate()
        .filter(|(position, _)| keep[*position])
        .map(|(_, line)| (*line).to_string())
        .collect()
}

/// 报告文本：每行「值 \t 数量」，与 Tauri 版复制表格一致。
fn report_text(rows: &[DupRow]) -> String {
    rows.iter()
        .map(|row| format!("{}\t{}", row.value, row.count))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 解析非负整数：空白视为 0，非法或负数返回 `None`。
fn parse_non_negative(value: &str) -> Option<usize> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    trimmed.parse::<usize>().ok()
}

/// 重复行检测视图。
#[allow(clippy::struct_excessive_bools)] // 大小写/修剪/空行/统计四个独立开关
pub struct DuplicateDetectorView {
    lang: Lang,
    match_mode: MatchMode,
    dedupe_mode: DedupeMode,
    case_sensitive: bool,
    trim: bool,
    ignore_empty: bool,
    stat_unique: bool,
    offset: gpui::Entity<InputState>,
    length: gpui::Entity<InputState>,
    input: gpui::Entity<TextareaState>,
    rows: Rc<Vec<DupRow>>,
    stats: DupStats,
    error: Option<String>,
    status: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl DuplicateDetectorView {
    /// 跨工具 handoff：写入待去重文本。
    pub fn set_handoff_text(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let offset = cx.new(|cx| InputState::new(window, cx).placeholder("0"));
        let length = cx.new(|cx| InputState::new(window, cx).placeholder("1"));
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.duplicate_detector.input_title"))
        });

        let mut view = Self {
            lang,
            match_mode: MatchMode::Line,
            dedupe_mode: DedupeMode::KeepFirst,
            case_sensitive: true,
            trim: false,
            ignore_empty: false,
            stat_unique: true,
            offset,
            length,
            input,
            rows: Rc::new(Vec::new()),
            stats: DupStats::default(),
            error: None,
            status: None,
            _subscriptions: Vec::new(),
        };

        // 输入与偏移/长度变化时即时重算（O(n)，10MB 上限内可接受）。
        let input_sub = cx.subscribe(&view.input, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(view) = this.duplicate_mut() {
                    view.refresh(cx);
                }
                cx.notify();
            }
        });
        let offset_sub = cx.subscribe(&view.offset, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(view) = this.duplicate_mut() {
                    view.refresh(cx);
                }
                cx.notify();
            }
        });
        let length_sub = cx.subscribe(&view.length, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(view) = this.duplicate_mut() {
                    view.refresh(cx);
                }
                cx.notify();
            }
        });
        view._subscriptions = vec![input_sub, offset_sub, length_sub];
        view
    }

    const fn options(&self) -> Options {
        Options {
            case_sensitive: self.case_sensitive,
            trim: self.trim,
            ignore_empty: self.ignore_empty,
        }
    }

    /// 解析偏移 / 长度；整行模式不需要这两个值。
    fn offset_length(&self, cx: &App) -> Result<(usize, usize), String> {
        if self.match_mode == MatchMode::Line {
            return Ok((0, 0));
        }
        let offset = parse_non_negative(self.offset.read(cx).value().as_ref());
        let length = parse_non_negative(self.length.read(cx).value().as_ref());
        match (offset, length) {
            (Some(offset), Some(length)) => Ok((offset, length)),
            _ => Err(i18n::t(
                self.lang,
                "tools.duplicate_detector.toast_invalid_offset_length",
            )
            .to_string()),
        }
    }

    /// 重算分组、统计与表格行；超限或偏移非法时清空结果并给出错误。
    fn refresh(&mut self, cx: &App) {
        self.status = None;
        let text = self.input.read(cx).value().to_string();
        if text.len() > MAX_INPUT_BYTES {
            self.error = Some(i18n::t_with(
                self.lang,
                "chrome.code_editor.file_too_large",
                &[("size", "10MB")],
            ));
            self.rows = Rc::new(Vec::new());
            self.stats = DupStats::default();
            return;
        }
        let (offset, length) = match self.offset_length(cx) {
            Ok(values) => values,
            Err(message) => {
                self.error = Some(message);
                self.rows = Rc::new(Vec::new());
                self.stats = DupStats::default();
                return;
            }
        };
        let lines = split_lines(&text);
        let (groups, _orphans, counted) =
            collect_groups(&lines, self.match_mode, offset, length, self.options());
        self.stats = summarize(&groups, counted);
        self.rows = Rc::new(table_rows(&groups, self.stat_unique));
        self.error = None;
    }

    /// 按当前策略把去重结果写回输入框。
    fn dedupe(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.is_empty() {
            self.status =
                Some(i18n::t(self.lang, "tools.duplicate_detector.toast_empty_input").to_string());
            cx.notify();
            return;
        }
        let (offset, length) = match self.offset_length(cx) {
            Ok(values) => values,
            Err(message) => {
                self.error = Some(message);
                cx.notify();
                return;
            }
        };
        let lines = split_lines(&text);
        let deduped = dedupe_lines(
            &lines,
            self.match_mode,
            offset,
            length,
            self.options(),
            self.dedupe_mode,
        )
        .join("\n");
        if deduped == text {
            self.status = Some(
                i18n::t(self.lang, "tools.duplicate_detector.toast_already_unique").to_string(),
            );
            cx.notify();
            return;
        }
        self.input
            .update(cx, |state, cx| state.set_value(&deduped, window, cx));
        self.refresh(cx);
        self.status =
            Some(i18n::t(self.lang, "tools.duplicate_detector.toast_dedup_done").to_string());
        cx.notify();
    }

    /// 复制去重结果（当前策略下）。
    fn copy_deduped(&mut self, cx: &App) {
        let text = self.input.read(cx).value().to_string();
        if text.is_empty() {
            self.status =
                Some(i18n::t(self.lang, "tools.duplicate_detector.toast_empty_input").to_string());
            return;
        }
        let Ok((offset, length)) = self.offset_length(cx) else {
            return;
        };
        let lines = split_lines(&text);
        let deduped = dedupe_lines(
            &lines,
            self.match_mode,
            offset,
            length,
            self.options(),
            self.dedupe_mode,
        )
        .join("\n");
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(deduped));
    }

    /// 导出「值 / 数量」报告为 UTF-8 BOM TSV（Excel 双击不乱码）。
    fn export_tsv(&mut self) {
        let body = report_text(&self.rows);
        if body.is_empty() {
            self.status = Some(
                i18n::t(
                    self.lang,
                    "tools.duplicate_detector.toast_nothing_to_copy",
                )
                .to_string(),
            );
            return;
        }
        let header = format!(
            "{}\t{}",
            i18n::t(self.lang, "tools.duplicate_detector.col_value"),
            i18n::t(self.lang, "tools.duplicate_detector.col_count")
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("duplicates.tsv")
            .add_filter("TSV", &["tsv"])
            .save_file()
        else {
            return;
        };
        let content = format!("\u{feff}{header}\n{body}");
        match std::fs::write(path, content) {
            Ok(()) => {
                self.status = Some(
                    i18n::t(self.lang, "tools.duplicate_detector.export_done").to_string(),
                );
            }
            Err(error) => {
                self.status = Some(error.to_string());
            }
        }
    }

    /// 复制「值 / 数量」报告。
    fn copy_report(&mut self, cx: &App) {
        let text = report_text(&self.rows);
        if text.is_empty() {
            self.status = Some(
                i18n::t(self.lang, "tools.duplicate_detector.toast_nothing_to_copy").to_string(),
            );
            return;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let is_substring = self.match_mode == MatchMode::Substring;

        let match_tabs = TabBar::new("duplicate-match-mode")
            .small()
            .selected_index(self.match_mode.index())
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.duplicate_mut() {
                    view.match_mode = if *index == 0 {
                        MatchMode::Line
                    } else {
                        MatchMode::Substring
                    };
                    view.refresh(cx);
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.duplicate_detector.mode_line")))
            .child(Tab::new().label(i18n::t(lang, "tools.duplicate_detector.mode_substring")));

        let mut config_rows = vec![config::config_row(
            i18n::t(lang, "tools.duplicate_detector.match_mode"),
            None,
            match_tabs.into_any_element(),
            cx,
        )];

        if is_substring {
            let offset_control = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(Input::new(&self.offset).small().w(px(72.)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(i18n::t(lang, "tools.duplicate_detector.offset_label")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(Input::new(&self.length).small().w(px(72.)))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(i18n::t(lang, "tools.duplicate_detector.length_label")),
                        ),
                );
            config_rows.push(config::config_row(
                i18n::t(lang, "tools.duplicate_detector.match_mode"),
                None,
                offset_control.into_any_element(),
                cx,
            ));
        }

        let dedupe_tabs = TabBar::new("duplicate-dedupe-mode")
            .small()
            .selected_index(self.dedupe_mode.index())
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.duplicate_mut() {
                    view.dedupe_mode = DedupeMode::from_index(*index);
                    view.refresh(cx);
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.duplicate_detector.uniq_keep_first")))
            .child(Tab::new().label(i18n::t(lang, "tools.duplicate_detector.uniq_keep_last")))
            .child(Tab::new().label(i18n::t(lang, "tools.duplicate_detector.uniq_remove_all")));
        config_rows.push(config::config_row(
            i18n::t(lang, "tools.duplicate_detector.dedupe_mode"),
            None,
            dedupe_tabs.into_any_element(),
            cx,
        ));

        config_rows.push(config::config_row(
            i18n::t(lang, "tools.list_comparer.case_sensitive"),
            None,
            Switch::new("duplicate-case")
                .small()
                .checked(self.case_sensitive)
                .accessibility_label(i18n::t(lang, "tools.list_comparer.case_sensitive"))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.case_sensitive = *checked;
                        view.refresh(cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        ));
        config_rows.push(config::config_row(
            i18n::t(lang, "tools.list_comparer.trim_whitespace"),
            None,
            Switch::new("duplicate-trim")
                .small()
                .checked(self.trim)
                .accessibility_label(i18n::t(lang, "tools.list_comparer.trim_whitespace"))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.trim = *checked;
                        view.refresh(cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        ));
        config_rows.push(config::config_row(
            i18n::t(lang, "tools.json_minifier.label_remove_empty_lines"),
            None,
            Switch::new("duplicate-ignore-empty")
                .small()
                .checked(self.ignore_empty)
                .accessibility_label(i18n::t(
                    lang,
                    "tools.json_minifier.label_remove_empty_lines",
                ))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.ignore_empty = *checked;
                        view.refresh(cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        ));
        config_rows.push(config::config_row(
            i18n::t(lang, "tools.duplicate_detector.stat_unique"),
            Some(i18n::t(lang, "tools.duplicate_detector.stat_unique_title")),
            Switch::new("duplicate-stat-unique")
                .small()
                .checked(self.stat_unique)
                .accessibility_label(i18n::t(lang, "tools.duplicate_detector.stat_unique_aria"))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.stat_unique = *checked;
                        view.refresh(cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        ));

        let input_actions = vec![
            config::header_action_disabled("duplicate-dedupe", i18n::t(lang, "tools.duplicate_detector.dedupe_btn"), None, false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.dedupe(window, cx);
                    }
                })),
            
        ];
        let input_pane = config::text_pane(
            i18n::t(lang, "tools.duplicate_detector.input_title").to_string(),
            input_actions,
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(&self.input, false, 2, cx))
                .into_any_element(),
            cx,
        );

        let report_actions = vec![
            config::header_action("duplicate-copy-deduped", i18n::t(lang, "tools.duplicate_detector.copy_btn"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.copy_deduped(cx);
                    }
                    cx.notify();
                })),
            
            config::header_action(
                "duplicate-export-tsv",
                i18n::t(lang, "tools.duplicate_detector.export_btn"),
                Some("file-down"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.export_tsv();
                    }
                    cx.notify();
                }),
            ),
            config::header_action("duplicate-copy-report", i18n::t(lang, "tools.duplicate_detector.copy_table"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.duplicate_mut() {
                        view.copy_report(cx);
                    }
                    cx.notify();
                })),
            
        ];

        let result_header = config::pane_header(
            i18n::t(lang, "tools.duplicate_detector.result_title").to_string(),
            report_actions,
            theme.border,
            theme.popover,
        );

        let column_header = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .h(px(24.))
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(8.))
                    .child(i18n::t(lang, "tools.duplicate_detector.col_value")),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(72.))
                    .border_l_1()
                    .border_color(theme.border)
                    .px(px(8.))
                    .text_right()
                    .child(i18n::t(lang, "tools.duplicate_detector.col_count")),
            );

        let rows = self.rows.clone();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let empty_label = i18n::t(
            lang,
            if self.stat_unique {
                "tools.duplicate_detector.empty_all"
            } else {
                "tools.duplicate_detector.empty_duplicates"
            },
        );
        let empty_value = i18n::t(lang, "tools.duplicate_detector.empty_line_value");
        let list: AnyElement = if rows.is_empty() {
            div()
                .flex_1()
                .min_h_0()
                .child(config::empty_hint(empty_label, cx))
                .into_any_element()
        } else {
            let count = rows.len();
            uniform_list("duplicate-rows", count, move |range, _, _| {
                range
                    .filter_map(|index| rows.get(index).cloned())
                    .map(|row| {
                        let value: AnyElement = if row.value.is_empty() {
                            div()
                                .text_color(muted)
                                .child(empty_value)
                                .into_any_element()
                        } else {
                            div()
                                .min_w_0()
                                .truncate()
                                .child(row.value)
                                .into_any_element()
                        };
                        div()
                            .flex()
                            .items_center()
                            .h(px(30.))
                            .w_full()
                            .border_b_1()
                            .border_color(border)
                            .text_size(px(12.))
                            .child(div().flex_1().min_w_0().px(px(8.)).child(value))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(72.))
                                    .border_l_1()
                                    .border_color(border)
                                    .px(px(8.))
                                    .text_right()
                                    .child(row.count.to_string()),
                            )
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            })
            .h_full()
            .w_full()
            .into_any_element()
        };

        let mut summary = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(i18n::t_with(
                lang,
                "tools.duplicate_detector.summary_total",
                &[("n", &self.stats.total.to_string())],
            ));
        if self.stat_unique {
            summary = summary.child(i18n::t_with(
                lang,
                "tools.duplicate_detector.summary_unique",
                &[("n", &self.stats.unique.to_string())],
            ));
        }
        let summary = summary.child(i18n::t_with(
            lang,
            "tools.duplicate_detector.summary_duplicates",
            &[("n", &self.stats.duplicates.to_string())],
        ));
        let footer = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .border_t_1()
            .border_color(theme.border)
            .px(px(8.))
            .py(px(2.))
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(summary)
            .children(
                self.status
                    .clone()
                    .map(|status| div().min_w_0().truncate().child(status)),
            );

        let result_body: AnyElement = if let Some(error) = self.error.as_ref() {
            config::error_banner(error, cx)
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(column_header)
                .child(div().flex_1().min_h_0().w_full().child(list))
                .into_any_element()
        };
        let result_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .overflow_hidden()
            .child(result_header)
            .child(result_body)
            .child(footer)
            .into_any_element();

        div()
            .id("duplicate-detector")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.duplicate_detector.config_aria"),
                config_rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(config::split_half(
                "duplicate-split",
                crate::ui::tools::config::viewport_size(window).0,
                input_pane,
                result_pane,
            )))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_for(text: &str, options: Options) -> Vec<DupRow> {
        let lines = split_lines(text);
        let (groups, _, _) = collect_groups(&lines, MatchMode::Line, 0, 0, options);
        table_rows(&groups, true)
    }

    #[test]
    fn splits_crlf_and_keeps_trailing_empty_line() {
        assert_eq!(split_lines("a\r\nb\n"), vec!["a", "b", ""]);
        assert_eq!(split_lines(""), Vec::<&str>::new());
        assert_eq!(split_lines("\r\n"), vec!["", ""]);
    }

    #[test]
    fn groups_duplicates_in_first_seen_order() {
        let lines = split_lines("b\na\nb\nc\na");
        let (groups, _, counted) =
            collect_groups(&lines, MatchMode::Line, 0, 0, Options::default());

        assert_eq!(
            table_rows(&groups, true),
            vec![
                DupRow {
                    value: "b".into(),
                    count: 2
                },
                DupRow {
                    value: "a".into(),
                    count: 2
                },
                DupRow {
                    value: "c".into(),
                    count: 1
                },
            ]
        );
        assert_eq!(
            table_rows(&groups, false),
            vec![
                DupRow {
                    value: "b".into(),
                    count: 2
                },
                DupRow {
                    value: "a".into(),
                    count: 2
                },
            ]
        );
        assert_eq!(
            summarize(&groups, counted),
            DupStats {
                total: 5,
                unique: 1,
                duplicates: 4
            }
        );
    }

    #[test]
    fn case_insensitive_groups_merge_lines() {
        let options = Options {
            case_sensitive: false,
            ..Options::default()
        };
        assert_eq!(
            table_for("Apple\napple\nAPPLE\nbanana", options),
            vec![
                DupRow {
                    value: "Apple".into(),
                    count: 3
                },
                DupRow {
                    value: "banana".into(),
                    count: 1
                },
            ]
        );
        // 默认区分大小写时三条各自独立。
        assert_eq!(
            table_for("Apple\napple\nAPPLE", Options::default()).len(),
            3
        );
    }

    #[test]
    fn trim_merges_padded_lines() {
        let options = Options {
            trim: true,
            ..Options::default()
        };
        assert_eq!(
            table_for("  a\na  \n\ta", options),
            vec![DupRow {
                value: "a".into(),
                count: 3
            }]
        );
        assert_eq!(
            table_for("  a\na  \n\ta", Options::default())
                .iter()
                .map(|row| row.count)
                .collect::<Vec<_>>(),
            vec![1, 1, 1]
        );
    }

    #[test]
    fn empty_line_policy_can_ignore_blank_rows() {
        let kept = table_for("a\n\na\n\n", Options::default());
        assert_eq!(
            kept,
            vec![
                DupRow {
                    value: "a".into(),
                    count: 2
                },
                DupRow {
                    value: String::new(),
                    count: 3
                },
            ]
        );
        let ignored = Options {
            ignore_empty: true,
            ..Options::default()
        };
        let lines = split_lines("a\n\na\n\n");
        let (groups, _, counted) = collect_groups(&lines, MatchMode::Line, 0, 0, ignored);
        assert_eq!(
            table_rows(&groups, true),
            vec![DupRow {
                value: "a".into(),
                count: 2
            }]
        );
        assert_eq!(counted, 2);
        assert_eq!(
            summarize(&groups, counted),
            DupStats {
                total: 2,
                unique: 0,
                duplicates: 2
            }
        );
    }

    #[test]
    fn substring_mode_keeps_orphans_out_of_stats() {
        let lines = split_lines("abc\nabd\nabc\nx");
        let (groups, orphans, counted) =
            collect_groups(&lines, MatchMode::Substring, 1, 2, Options::default());
        assert_eq!(
            table_rows(&groups, true),
            vec![
                DupRow {
                    value: "abc".into(),
                    count: 2
                },
                DupRow {
                    value: "abd".into(),
                    count: 1
                },
            ]
        );
        assert_eq!(orphans, vec![3]);
        assert_eq!(
            summarize(&groups, counted),
            DupStats {
                total: 4,
                unique: 1,
                duplicates: 2
            }
        );
        // 无有效子串的行不参与去重，但始终保留。
        assert_eq!(
            dedupe_lines(
                &lines,
                MatchMode::Substring,
                1,
                2,
                Options::default(),
                DedupeMode::RemoveAll
            ),
            vec!["abd".to_string(), "x".to_string()]
        );
    }

    #[test]
    fn dedupe_preserves_original_order_per_policy() {
        let lines = split_lines("a\nb\na\nc\nb");
        let keep_first = dedupe_lines(
            &lines,
            MatchMode::Line,
            0,
            0,
            Options::default(),
            DedupeMode::KeepFirst,
        );
        assert_eq!(keep_first, vec!["a", "b", "c"]);

        let keep_last = dedupe_lines(
            &lines,
            MatchMode::Line,
            0,
            0,
            Options::default(),
            DedupeMode::KeepLast,
        );
        assert_eq!(keep_last, vec!["a", "c", "b"]);

        let remove_all = dedupe_lines(
            &lines,
            MatchMode::Line,
            0,
            0,
            Options::default(),
            DedupeMode::RemoveAll,
        );
        assert_eq!(remove_all, vec!["c"]);
    }

    #[test]
    fn dedupe_keeps_first_seen_order_for_unique_output() {
        let lines = split_lines("z\ny\nz\nx\ny\nw");
        let deduped = dedupe_lines(
            &lines,
            MatchMode::Line,
            0,
            0,
            Options::default(),
            DedupeMode::KeepFirst,
        );
        assert_eq!(deduped, vec!["z", "y", "x", "w"]);
    }

    #[test]
    fn handles_100k_lines_without_quadratic_scan() {
        let text = (0..100_000)
            .map(|index| format!("line{}", index % 1_000))
            .collect::<Vec<_>>()
            .join("\n");
        let lines = split_lines(&text);
        let (groups, _, counted) =
            collect_groups(&lines, MatchMode::Line, 0, 0, Options::default());
        assert_eq!(groups.len(), 1_000);
        assert_eq!(counted, 100_000);
        assert_eq!(
            summarize(&groups, counted),
            DupStats {
                total: 100_000,
                unique: 0,
                duplicates: 100_000
            }
        );
    }

    #[test]
    fn parses_non_negative_offset_and_length() {
        assert_eq!(parse_non_negative(""), Some(0));
        assert_eq!(parse_non_negative(" 12 "), Some(12));
        assert_eq!(parse_non_negative("-1"), None);
        assert_eq!(parse_non_negative("abc"), None);
    }

    #[test]
    fn report_text_matches_value_tab_count() {
        let rows = vec![
            DupRow {
                value: "a".into(),
                count: 2,
            },
            DupRow {
                value: "b".into(),
                count: 1,
            },
        ];
        assert_eq!(report_text(&rows), "a\t2\nb\t1");
    }
}
