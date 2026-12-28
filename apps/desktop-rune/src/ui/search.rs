//! 全局搜索与命中模型（命令面板复用）。
//!
//! 功能模式索引工具 / 页面 / 设置分区 / 关于分区 / 操作，按类别分组；
//! 文本模式逐行搜索文本编辑器缓冲区，行内命中用半透明橙黄底色标出，
//! 支持大小写 / 整词 / 正则与「替换全部」。

use rune::{Curve, Cx, Easing, El, ScrollSpec, Span, Transition, col, row};
use rune_kit::{Kit, ScrollBar as _, SegmentedControl, TextInput};

use crate::app::{AboutTab, Overlay, Page, QraftApp, SettingsSection};
use crate::catalog::{self, icons};
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};

/// 命中分组（决定标题行与排序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Clipboard,
    Tool,
    Page,
    Settings,
    About,
    Action,
    Text,
}

impl HitKind {
    const fn rank(self) -> u8 {
        match self {
            Self::Clipboard => 0,
            Self::Tool => 1,
            Self::Page => 2,
            Self::Settings => 3,
            Self::About => 4,
            Self::Action => 5,
            Self::Text => 6,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Clipboard => bi(lang, "检测到剪贴板", "Detected in clipboard"),
            Self::Tool => bi(lang, "工具", "Tools"),
            Self::Page => bi(lang, "页面", "Pages"),
            Self::Settings => bi(lang, "设置", "Settings"),
            Self::About => bi(lang, "关于", "About"),
            Self::Action => bi(lang, "操作", "Actions"),
            Self::Text => bi(lang, "文本", "Text"),
        }
    }
}

/// 一条可执行命中。
#[derive(Clone, Debug)]
pub struct Hit {
    pub icon: &'static rune::Icon,
    pub label: String,
    /// 次级说明（工具描述 / 剪贴板原因 / 文件名）。
    pub description: Option<String>,
    /// 行尾短标签（分类 / 页面 / 行号）。
    pub hint: String,
    pub kind: HitKind,
    pub action: HitAction,
    /// 文本模式命中的行内高亮范围（字节）。
    pub highlight: Vec<(usize, usize)>,
}

#[derive(Clone, Copy, Debug)]
pub enum HitAction {
    Tool(&'static str),
    /// 打开工具并滚动到指定配置字段锚点。
    ToolField(&'static str, &'static str),
    Page(Page),
    Settings(SettingsSection),
    /// 打开设置分区并滚动到字段锚点。
    SettingsField(SettingsSection, &'static str),
    About(AboutTab),
    ToggleSidebar,
    ClearHistory,
    PopoutTool,
    Clipboard(&'static str),
    /// 打开文本编辑器、切换到指定标签并选中匹配文本。
    TextLine {
        tab_id: Option<u64>,
        offset: usize,
        len: usize,
    },
}

pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let haystack = text.to_lowercase();
    if let Some(position) = haystack.find(&query) {
        let start_bonus = if position == 0 { 40 } else { 0 };
        return Some(400 - position as i32 + start_bonus);
    }
    let mut score = 0;
    let mut haystack_index = 0;
    for character in query.chars() {
        let rest = &haystack[haystack_index..];
        let found = rest.find(character)?;
        score += 10 - (found.min(8) as i32);
        haystack_index += found + character.len_utf8();
    }
    Some(score)
}

fn tool_hits(app: &QraftApp, query: &str) -> Vec<(i32, Hit)> {
    let lang = app.lang;
    let mut hits = Vec::new();
    for entry in catalog::tools() {
        let name = catalog::name(entry, lang);
        let description = catalog::description(entry, lang);
        let mut best = fuzzy_score(query, name);
        for keyword in entry.keywords {
            if let Some(score) = fuzzy_score(query, keyword) {
                best = Some(best.map_or(score, |current: i32| current.max(score)));
            }
        }
        if best.is_none() {
            best = fuzzy_score(query, description).map(|score| score - 50);
        }
        if let Some(score) = best {
            hits.push((
                score,
                Hit {
                    icon: catalog::icon(entry),
                    label: name.to_string(),
                    description: Some(description.to_string()),
                    hint: catalog::category_label(entry.category, lang).to_string(),
                    kind: HitKind::Tool,
                    action: HitAction::Tool(entry.id),
                    highlight: Vec::new(),
                },
            ));
        }
    }
    hits
}

fn action_hits(app: &QraftApp, query: &str) -> Vec<(i32, Hit)> {
    let lang = app.lang;
    let mut entries = vec![
        (
            bi(lang, "欢迎页", "Home"),
            bi(lang, "所有工具与分类", "All tools and categories"),
            &icons::LayoutGrid,
            HitAction::Page(Page::Welcome),
        ),
        (
            bi(lang, "历史记录", "History"),
            bi(lang, "最近执行记录", "Recent runs"),
            &icons::Clock,
            HitAction::Page(Page::History),
        ),
        (
            bi(lang, "设置", "Settings"),
            bi(
                lang,
                "主题、字体、通用、工具与快捷键",
                "Theme, fonts, general, tools, shortcuts",
            ),
            &icons::Settings,
            HitAction::Settings(SettingsSection::Theme),
        ),
        (
            bi(lang, "折叠 / 展开侧栏", "Toggle sidebar"),
            bi(lang, "切换侧栏宽度", "Switch sidebar width"),
            &icons::PanelLeft,
            HitAction::ToggleSidebar,
        ),
        (
            bi(lang, "清空历史", "Clear history"),
            bi(lang, "删除 history.jsonl", "Delete history.jsonl"),
            &icons::Trash2,
            HitAction::ClearHistory,
        ),
    ];
    if app.page == Page::Tool && !app.popout && app.current_tool.is_some() {
        entries.push((
            bi(
                lang,
                "在新窗口打开当前工具",
                "Open current tool in new window",
            ),
            bi(lang, "弹出独立窗口并实时同步", "Pop out with live sync"),
            &icons::ExternalLink,
            HitAction::PopoutTool,
        ));
    }
    entries
        .into_iter()
        .filter_map(|(label, description, icon, action)| {
            fuzzy_score(query, label).map(|score| {
                (
                    score - 40,
                    Hit {
                        icon,
                        label: label.to_string(),
                        description: Some(description.to_string()),
                        hint: bi(lang, "操作", "Action").to_string(),
                        kind: HitKind::Action,
                        action,
                        highlight: Vec::new(),
                    },
                )
            })
        })
        .collect()
}

/// 功能模式：工具 + 页面 + 设置 + 关于 + 操作。
pub fn collect_hits(app: &QraftApp, query: &str, feature_mode: bool) -> Vec<Hit> {
    let lang = app.lang;
    let mut hits = tool_hits(app, query);
    if feature_mode {
        for (label, page, icon) in [
            (
                bi(lang, "欢迎 / 所有工具", "Welcome / All tools"),
                Page::Welcome,
                &icons::LayoutGrid,
            ),
            (
                bi(lang, "历史记录", "History"),
                Page::History,
                &icons::Clock,
            ),
            (
                bi(lang, "扩展", "Extensions"),
                Page::Extensions,
                &icons::Puzzle,
            ),
        ] {
            if let Some(score) = fuzzy_score(query, label) {
                hits.push((
                    score - 20,
                    Hit {
                        icon,
                        label: label.to_string(),
                        description: None,
                        hint: bi(lang, "页面", "Page").to_string(),
                        kind: HitKind::Page,
                        action: HitAction::Page(page),
                        highlight: Vec::new(),
                    },
                ));
            }
        }
        for (label, section) in [
            (bi(lang, "主题", "Theme"), SettingsSection::Theme),
            (bi(lang, "字体", "Fonts"), SettingsSection::Font),
            (bi(lang, "通用", "General"), SettingsSection::General),
            (bi(lang, "工具设置", "Tools"), SettingsSection::Tools),
            (bi(lang, "快捷键", "Shortcuts"), SettingsSection::Shortcuts),
        ] {
            if let Some(score) = fuzzy_score(query, label) {
                hits.push((
                    score - 30,
                    Hit {
                        icon: &icons::Settings,
                        label: format!("{} · {}", bi(lang, "设置", "Settings"), label),
                        description: None,
                        hint: bi(lang, "设置", "Settings").to_string(),
                        kind: HitKind::Settings,
                        action: HitAction::Settings(section),
                        highlight: Vec::new(),
                    },
                ));
            }
        }
        if !query.trim().is_empty() {
            for (label, section, anchor) in [
                (
                    bi(
                        lang,
                        "外观模式 / 预设主题 / 自定义强调色",
                        "Appearance / preset / custom accent",
                    ),
                    SettingsSection::Theme,
                    "settings-theme",
                ),
                (
                    bi(
                        lang,
                        "界面字体 / 代码字体 / 系统字体",
                        "UI font / code font / system fonts",
                    ),
                    SettingsSection::Font,
                    "settings-font",
                ),
                (
                    bi(lang, "字号", "Font size"),
                    SettingsSection::Font,
                    "font-scale-control",
                ),
                (
                    bi(lang, "字重", "Font weight"),
                    SettingsSection::Font,
                    "font-weight-control",
                ),
                (
                    bi(
                        lang,
                        "界面语言 / 剪贴板智能检测 / 历史记录",
                        "Language / clipboard detection / history",
                    ),
                    SettingsSection::General,
                    "settings-general",
                ),
                (
                    bi(
                        lang,
                        "编辑器行号 / 当前行高亮 / 自动换行 / 缩进",
                        "Editor options",
                    ),
                    SettingsSection::Tools,
                    "settings-editor",
                ),
                (
                    bi(lang, "快捷键录制", "Shortcut recorder"),
                    SettingsSection::Shortcuts,
                    "settings-shortcuts",
                ),
            ] {
                if let Some(score) = fuzzy_score(query, label) {
                    hits.push((
                        score - 45,
                        Hit {
                            icon: &icons::Settings,
                            label: label.to_string(),
                            description: Some(format!(
                                "{} · {}",
                                bi(lang, "设置", "Settings"),
                                bi(lang, "字段", "field")
                            )),
                            hint: bi(lang, "设置", "Settings").to_string(),
                            kind: HitKind::Settings,
                            action: HitAction::SettingsField(section, anchor),
                            highlight: Vec::new(),
                        },
                    ));
                }
            }
        }
        for (label, tab) in [
            (bi(lang, "关于信息", "About info"), AboutTab::Info),
            (bi(lang, "更新日志", "Changelog"), AboutTab::Changelog),
            (bi(lang, "许可", "License"), AboutTab::Licenses),
            (bi(lang, "开源组件", "Components"), AboutTab::Components),
        ] {
            if let Some(score) = fuzzy_score(query, label) {
                hits.push((
                    score - 30,
                    Hit {
                        icon: &icons::Info,
                        label: format!("{} · {}", bi(lang, "关于", "About"), label),
                        description: None,
                        hint: bi(lang, "关于", "About").to_string(),
                        kind: HitKind::About,
                        action: HitAction::About(tab),
                        highlight: Vec::new(),
                    },
                ));
            }
        }
        if !query.trim().is_empty() {
            for entry in catalog::tools() {
                let tool_name = catalog::name(entry, lang);
                for spec in
                    crate::tools::fields::flat_fields(&crate::tools::fields::fields(entry.id))
                {
                    let label = if lang.is_zh() { spec.zh } else { spec.en };
                    if label.is_empty() {
                        continue;
                    }
                    if let Some(score) = fuzzy_score(query, label) {
                        hits.push((
                            score - 60,
                            Hit {
                                icon: catalog::icon(entry),
                                label: label.to_string(),
                                description: Some(format!(
                                    "{tool_name} · {}",
                                    bi(lang, "配置字段", "field")
                                )),
                                hint: catalog::category_label(entry.category, lang).to_string(),
                                kind: HitKind::Tool,
                                action: HitAction::ToolField(entry.id, spec.key),
                                highlight: Vec::new(),
                            },
                        ));
                    }
                }
            }
        }
    }
    hits.extend(action_hits(app, query));
    sort_hits(hits, query)
}

/// 命令面板：剪贴板建议 + 工具 + 操作。
pub fn palette_hits(app: &QraftApp, query: &str) -> Vec<Hit> {
    let lang = app.lang;
    let mut hits = Vec::new();
    for detection in &app.clipboard_detections {
        let Some(entry) = catalog::by_id(detection.tool_id) else {
            continue;
        };
        let name = catalog::name(entry, lang);
        if let Some(score) = fuzzy_score(query, name) {
            hits.push((
                score + 10,
                Hit {
                    icon: catalog::icon(entry),
                    label: name.to_string(),
                    description: Some(crate::app::detection_reason(lang, detection.reason)),
                    hint: catalog::category_label(entry.category, lang).to_string(),
                    kind: HitKind::Clipboard,
                    action: HitAction::Clipboard(detection.tool_id),
                    highlight: Vec::new(),
                },
            ));
        }
    }
    hits.extend(tool_hits(app, query));
    hits.extend(action_hits(app, query));
    sort_hits(hits, query)
}

/// 大小写不敏感的非重叠命中范围（字节）；小写展开改变字节长度时回退为空。
#[must_use]
pub fn match_ranges(query: &str, text: &str) -> Vec<(usize, usize)> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut offset = 0;
    while let Some(found) = lower[offset..].find(&query) {
        let start = offset + found;
        let end = start + query.len();
        ranges.push((start, end));
        offset = end;
    }
    ranges
}

fn sort_hits(mut hits: Vec<(i32, Hit)>, query: &str) -> Vec<Hit> {
    if !query.trim().is_empty() {
        hits.sort_by(|a, b| {
            a.1.kind
                .rank()
                .cmp(&b.1.kind.rank())
                .then_with(|| b.0.cmp(&a.0))
                .then_with(|| a.1.label.cmp(&b.1.label))
        });
    }
    hits.into_iter()
        .map(|(_, mut hit)| {
            if hit.highlight.is_empty() && hit.kind != HitKind::Text {
                hit.highlight = match_ranges(query, &hit.label);
            }
            hit
        })
        .collect()
}

/// 文本搜索匹配器；非法正则返回错误文案。
pub fn text_matcher(app: &QraftApp) -> Result<Option<regex::Regex>, String> {
    let query = app.search_query.text.trim();
    if query.is_empty() {
        return Ok(None);
    }
    let mut pattern = if app.search_options.regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if app.search_options.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!app.search_options.case_sensitive)
        .build()
        .map(Some)
        .map_err(|error| error.to_string())
}

/// 文本搜索结果分页大小。
pub const SEARCH_TEXT_PAGE_SIZE: usize = 50;

/// 文本模式：逐行匹配全部打开的编辑器标签（活动标签以 `ToolState` 为准）。
pub fn text_hits(app: &QraftApp, matcher: &regex::Regex) -> Vec<Hit> {
    let Some(state) = app.tools.get("text_editor") else {
        return Vec::new();
    };
    let active_text = state.input.text.as_str();
    let mut hits = Vec::new();
    for (index, tab) in app.editor.tabs.iter().enumerate() {
        let text = if index == app.editor.active {
            active_text
        } else {
            tab.text.as_str()
        };
        let mut offset = 0usize;
        for (line_index, line) in text.split('\n').enumerate() {
            let label = line.trim_end();
            let ranges: Vec<(usize, usize)> = matcher
                .find_iter(label)
                .filter(|found| found.start() < found.end())
                .map(|found| (found.start(), found.end()))
                .collect();
            if !ranges.is_empty() {
                hits.push(Hit {
                    icon: &icons::FileCode,
                    label: label.to_string(),
                    description: Some(tab.name.clone()),
                    hint: format!("L{}", line_index + 1),
                    kind: HitKind::Text,
                    action: HitAction::TextLine {
                        tab_id: Some(tab.id),
                        offset: offset + ranges[0].0,
                        len: ranges[0].1 - ranges[0].0,
                    },
                    highlight: ranges,
                });
                if hits.len() >= 200 {
                    return hits;
                }
            }
            offset += line.len() + 1;
        }
    }
    hits
}

/// 当前搜索模式的命中列表（键盘导航与渲染共用）。
pub fn search_hits(app: &QraftApp) -> Vec<Hit> {
    if app.search_feature_mode {
        collect_hits(app, &app.search_query.text, true)
    } else {
        match text_matcher(app) {
            Ok(Some(matcher)) => text_hits(app, &matcher),
            _ => Vec::new(),
        }
    }
}

pub fn run_hit(app: &mut QraftApp, action: HitAction) {
    match action {
        HitAction::Tool(id) | HitAction::ToolField(id, _) => app.open_tool(id),
        HitAction::Page(page) => app.open_page(page),
        HitAction::Settings(section) | HitAction::SettingsField(section, _) => {
            app.settings_section = section;
            app.open_overlay(Overlay::Settings);
        }
        HitAction::About(tab) => {
            app.about_tab = tab;
            app.open_overlay(crate::app::Overlay::About);
        }
        HitAction::ToggleSidebar => app.toggle_sidebar(),
        HitAction::PopoutTool => {
            app.close_overlay();
            if let Some(tool_id) = app.current_tool {
                app.open_popout(tool_id);
            }
        }
        HitAction::ClearHistory => {
            crate::prefs::clear_history();
            app.notify_info(
                bi(app.lang, "历史已清空", "History cleared").to_string(),
                bi(app.lang, "history.jsonl 已删除", "history.jsonl removed").to_string(),
            );
        }
        HitAction::Clipboard(tool_id) => app.open_clipboard_suggestion(tool_id),
        HitAction::TextLine {
            tab_id,
            offset,
            len,
        } => {
            app.open_tool("text_editor");
            crate::tools::editor::record_nav(app);
            if let Some(tab_id) = tab_id
                && let Some(index) = app.editor.tabs.iter().position(|tab| tab.id == tab_id)
            {
                crate::tools::editor::switch(app, index);
            }
            let state = app.tool_state("text_editor");
            let start = offset.min(state.input.text.len());
            let end = (start + len).min(state.input.text.len());
            state.input.anchor = start;
            state.input.focus = end;
            state.input.focused = true;
        }
    }
}

/// 执行命中动作；打开历史页时同时把焦点交给选中行（方向键与 Enter 由历史页处理）。
fn run_hit_tx(app: &mut QraftApp, action: HitAction, tx: &mut rune::Tx) {
    match action {
        HitAction::Page(crate::app::Page::History) => {
            app.open_history_page(tx);
            return;
        }
        HitAction::ToolField(tool_id, field_key) => {
            app.open_tool(tool_id);
            tx.scroll_into_view(format!("config-field-{field_key}"));
            return;
        }
        HitAction::SettingsField(section, anchor) => {
            app.settings_section = section;
            app.open_overlay(Overlay::Settings);
            tx.scroll_into_view(anchor.to_string());
            return;
        }
        _ => {}
    }
    run_hit(app, action);
}

/// 命中分组标题。
pub fn group_heading(label: &str, theme: &Theme) -> El {
    row().w_full().px(8.0).py(6.0).child(
        rune::text(label.to_string())
            .font(ui::small_medium())
            .color(theme.muted_foreground),
    )
}

/// 单条命中行（命令面板与全局搜索共用）。
pub fn hit_row(hit: &Hit, index: usize, selected: bool, theme: &Theme) -> El {
    let foreground = if selected {
        theme.accent_foreground
    } else {
        theme.foreground
    };
    let muted = if selected {
        theme.accent_foreground.alpha(0.78)
    } else {
        theme.muted_foreground
    };
    let compact = hit.kind == HitKind::Action;
    let highlight_bg = if hit.kind == HitKind::Text {
        theme.warning.alpha(0.45)
    } else if selected {
        theme.primary.alpha(0.35)
    } else {
        theme.primary.alpha(0.18)
    };
    let mut label = rune::text(hit.label.clone()).font(ui::body_medium());
    if hit.highlight.is_empty() {
        label = label.color(foreground);
    } else {
        label = label.spans(
            hit.highlight
                .iter()
                .map(|&(start, end)| {
                    Span::new(start, end)
                        .bg(highlight_bg, 1.0)
                        .color(foreground)
                })
                .collect::<Vec<_>>(),
        );
    }

    let mut info = col().grow(1.0).min_w(0.0).gap(1.0).child(label.truncate());
    if !compact && let Some(description) = &hit.description {
        info = info.child(
            rune::text(description.clone())
                .font(ui::small())
                .color(muted)
                .truncate(),
        );
    }

    let mut row = row()
        .key(format!("hit-{}-{index}", hit.kind.rank()))
        .role("button")
        .label(hit.label.clone())
        .focusable(true)
        .press_on_return()
        .w_full()
        .min_h(if compact { 32.0 } else { 48.0 })
        .items_center()
        .gap(8.0)
        .px(if compact { 12.0 } else { 10.0 })
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .child(glyph(hit.icon, 16.0, muted))
        .child(info);
    if !compact {
        row =
            row.child(
                rune::row()
                    .h(18.0)
                    .px(6.0)
                    .center()
                    .radius(6.0)
                    .fill(if selected {
                        theme.accent_foreground.alpha(0.18)
                    } else {
                        theme.secondary
                    })
                    .child(rune::text(hit.hint.clone()).font(ui::small_medium()).color(
                        if selected {
                            theme.accent_foreground
                        } else {
                            theme.muted_foreground
                        },
                    )),
            );
    }
    if selected {
        row = row
            .checked(true)
            .fill(ui::active_fill(theme))
            .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary);
    } else {
        row = row.checked(false);
        row = ui::interactive_row(row, theme, 6.0);
    }
    let action = hit.action;
    row.on_press(move |app: &mut QraftApp, tx: &mut rune::Tx| run_hit_tx(app, action, tx))
}

/// 文本模式命中行：行号 + 行内容。
fn text_hit_row(hit: &Hit, index: usize, selected: bool, theme: &Theme) -> El {
    let foreground = if selected {
        theme.accent_foreground
    } else {
        theme.foreground
    };
    let content = rune::text(hit.label.clone())
        .font(ui::code())
        .color(foreground)
        .grow(1.0)
        .truncate()
        .help_when_truncated(hit.label.clone())
        .spans(
            hit.highlight
                .iter()
                .map(|&(start, end)| {
                    Span::new(start, end)
                        .bg(theme.warning.alpha(0.45), 1.0)
                        .color(foreground)
                })
                .collect::<Vec<_>>(),
        );
    let mut row = row()
        .key(format!("text-hit-{index}"))
        .role("button")
        .label(hit.label.clone())
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .w_full()
        .min_h(28.0)
        .items_center()
        .gap(10.0)
        .px(10.0)
        .radius(6.0)
        .child(
            rune::text(hit.hint.clone())
                .font(ui::small())
                .color(if selected {
                    theme.accent_foreground.alpha(0.72)
                } else {
                    theme.muted_foreground
                })
                .w(44.0),
        )
        .child(content);
    if selected {
        row = row.fill(ui::active_fill(theme));
    } else {
        row = ui::interactive_row(row, theme, 4.0);
    }
    let action = hit.action;
    row.on_press(move |app: &mut QraftApp, tx: &mut rune::Tx| run_hit_tx(app, action, tx))
}

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let max_width = (window_width - 32.0).max(0.0);
    let max_height = ui::overlay_max_height(window_height);
    let width = max_width.min(768.0).max(520.0_f32.min(max_width));
    let height = max_height.min(560.0).max(400.0_f32.min(max_height));

    let scrim = rune::el()
        .key("search-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| app.close_overlay());

    let hits = search_hits(app);
    let text_pages = if app.search_feature_mode {
        1
    } else {
        hits.len().max(1).div_ceil(SEARCH_TEXT_PAGE_SIZE)
    };
    let text_page = app.search_page.min(text_pages.saturating_sub(1));
    let labels = [bi(lang, "功能", "Features"), bi(lang, "文本", "Text")];
    let mode = SegmentedControl::new(&labels, Some(usize::from(!app.search_feature_mode)))
        .label(bi(lang, "搜索模式", "Search mode").to_string())
        .fit()
        .on_pick(|app: &mut QraftApp, index, _tx| {
            app.search_feature_mode = index == 0;
            app.palette_selected = None;
            app.search_page = 0;
        })
        .build(kit);

    let placeholder = if app.search_feature_mode {
        bi(
            lang,
            "搜索工具、设置与页面",
            "Search tools, settings and pages",
        )
    } else {
        bi(lang, "在所有打开的编辑器中搜索", "Search all open editors")
    };
    let regex_invalid =
        !app.search_feature_mode && app.search_options.regex && text_matcher(app).is_err();
    let input = TextInput::new(&app.search_query)
        .width(None)
        .label(bi(lang, "全局搜索", "Global search").to_string())
        .placeholder(placeholder.to_string())
        .leading_icon(&icons::Search)
        .invalid(regex_invalid)
        .on_edit(|app: &mut QraftApp| &mut app.search_query)
        .on_change(|app: &mut QraftApp, _tx| {
            app.palette_selected = Some(0);
            app.search_page = 0;
        })
        .on_key(|app: &mut QraftApp, event, tx| handle_list_key(app, event, true, tx))
        .build(kit);

    let mut header_row = row()
        .w_full()
        .h(48.0)
        .items_center()
        .gap(8.0)
        .px(12.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(mode)
        .child(input.grow(1.0));

    let mut replace_row = None;
    if !app.search_feature_mode {
        let mut toggles = row().items_center().gap(4.0).child(toggle_chip(
            &icons::CaseSensitive,
            bi(lang, "区分大小写", "Match case"),
            app.search_options.case_sensitive,
            false,
            theme,
            |app: &mut QraftApp| {
                app.search_options.case_sensitive = !app.search_options.case_sensitive;
            },
        ));
        toggles = toggles
            .child(toggle_chip(
                &icons::WholeWord,
                bi(lang, "整词", "Whole word"),
                app.search_options.whole_word,
                false,
                theme,
                |app: &mut QraftApp| app.search_options.whole_word = !app.search_options.whole_word,
            ))
            .child(toggle_chip(
                &icons::Regex,
                bi(lang, "正则", "Regex"),
                app.search_options.regex,
                regex_invalid,
                theme,
                |app: &mut QraftApp| app.search_options.regex = !app.search_options.regex,
            ))
            .child(toggle_chip(
                &icons::Replace,
                bi(lang, "替换", "Replace"),
                app.search_options.show_replace,
                false,
                theme,
                |app: &mut QraftApp| {
                    app.search_options.show_replace = !app.search_options.show_replace;
                },
            ));
        header_row = header_row.child(toggles);
        if app.search_options.show_replace {
            replace_row = Some(
                row()
                    .w_full()
                    .items_center()
                    .gap(8.0)
                    .px(12.0)
                    .py(8.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                    .child(
                        TextInput::new(&app.search_options.replace)
                            .width(None)
                            .label(bi(lang, "替换为", "Replace with").to_string())
                            .placeholder(bi(lang, "替换为", "Replace with").to_string())
                            .on_edit(|app: &mut QraftApp| &mut app.search_options.replace)
                            .build(kit)
                            .grow(1.0),
                    )
                    .child(
                        row()
                            .key("search-replace-all")
                            .role("button")
                            .label(bi(lang, "全部替换", "Replace all").to_string())
                            .focusable(true)
                            .press_on_return()
                            .h(28.0)
                            .px(10.0)
                            .center()
                            .radius(6.0)
                            .fill(theme.primary)
                            .hover(theme.primary.alpha(0.88))
                            .press(theme.primary.alpha(0.78))
                            .cursor(rune::Cursor::Pointer)
                            .child(
                                rune::text(bi(lang, "全部替换", "Replace all"))
                                    .font(ui::small_medium())
                                    .color(theme.primary_foreground),
                            )
                            .on_press(|app: &mut QraftApp| {
                                let count = replace_all(app);
                                let lang = app.lang;
                                if count == 0 {
                                    app.notify_warning(
                                        bi(lang, "无匹配", "No matches").to_string(),
                                        bi(lang, "未替换任何文本", "Nothing replaced").to_string(),
                                    );
                                } else {
                                    app.notify(
                                        bi(lang, "已替换", "Replaced").to_string(),
                                        format!("{count} {}", bi(lang, "处匹配", "occurrences")),
                                    );
                                }
                            }),
                    ),
            );
        }
    }

    header_row = header_row.child(
        rune::el()
            .key("search-close")
            .role("button")
            .label(bi(lang, "关闭", "Close"))
            .focusable(true)
            .press_on_return()
            .help(bi(lang, "关闭", "Close"))
            .size(26.0, 26.0)
            .center()
            .radius(6.0)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .on_press(|app: &mut QraftApp| app.close_overlay())
            .child(glyph(&icons::X, 14.0, theme.muted_foreground)),
    );
    let mut header_col = col().w_full().child(header_row);
    if let Some(replace_row) = replace_row {
        header_col = header_col.child(replace_row);
    }

    let mut list = col().w_full().gap(1.0).py(4.0);
    if hits.is_empty() {
        let empty = if app.search_feature_mode {
            bi(lang, "没有匹配项", "No matches")
        } else if app.search_query.text.trim().is_empty() {
            bi(
                lang,
                "输入关键词搜索编辑器文本",
                "Type to search the editor buffer",
            )
        } else if text_matcher(app).is_err() {
            bi(lang, "正则表达式无效", "Invalid regular expression")
        } else {
            bi(lang, "没有匹配行", "No matching lines")
        };
        list = list.child(
            col()
                .w_full()
                .h(180.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .child(glyph(&icons::Search, 20.0, theme.ink_3))
                .child(
                    rune::text(empty.to_string())
                        .font(ui::body_medium())
                        .color(theme.foreground),
                ),
        );
    } else if app.search_feature_mode {
        let mut current: Option<HitKind> = None;
        for (index, hit) in hits.iter().enumerate() {
            if current != Some(hit.kind) {
                current = Some(hit.kind);
                list = list.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .child(group_heading(hit.kind.label(lang), theme)),
                );
            }
            list = list.child(hit_row(
                hit,
                index,
                app.palette_selected == Some(index),
                theme,
            ));
        }
    } else {
        let start = text_page * SEARCH_TEXT_PAGE_SIZE;
        let end = (start + SEARCH_TEXT_PAGE_SIZE).min(hits.len());
        let mut current_tab: Option<String> = None;
        for index in start..end {
            let hit = &hits[index];
            let tab_name = hit.description.clone().unwrap_or_default();
            if current_tab.as_deref() != Some(tab_name.as_str()) {
                current_tab = Some(tab_name.clone());
                let count = hits
                    .iter()
                    .filter(|item| item.description.as_deref() == Some(tab_name.as_str()))
                    .count();
                let mut heading = row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .px(8.0)
                    .py(4.0)
                    .child(group_heading(
                        &format!("{tab_name} — {count} {}", bi(lang, "处命中", "matches")),
                        theme,
                    ));
                if app.search_options.show_replace
                    && let HitAction::TextLine {
                        tab_id: Some(tab_id),
                        ..
                    } = hit.action
                {
                    heading = heading.child(replace_file_button(tab_id, theme, lang));
                }
                list = list.child(heading);
            }
            list = list.child(text_hit_row(
                hit,
                index,
                app.palette_selected == Some(index),
                theme,
            ));
        }
    }

    let mut surface = col()
        .key("search")
        .w(width)
        .h(height)
        .radius(14.0)
        .fill(theme.popover)
        .border(1.0, theme.border)
        .transition(Transition::scale(0.96).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.25, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
        )
        .transition_opacity_motion(
            Curve::tween(0.083, Easing::LINEAR),
            Curve::tween(0.1, Easing::LINEAR),
        );
    for shadow in theme.palette_shadow() {
        surface = surface.box_shadow(shadow);
    }
    let count_label = if app.search_feature_mode {
        if lang.is_zh() {
            format!("{} 个结果", hits.len())
        } else {
            format!("{} results", hits.len())
        }
    } else if lang.is_zh() {
        format!("{} 处命中", hits.len())
    } else {
        format!("{} matches", hits.len())
    };
    let mut footer = row()
        .w_full()
        .h(36.0)
        .shrink()
        .items_center()
        .gap(6.0)
        .px(12.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
        .child(ui::keycap("↑", theme))
        .child(ui::keycap("↓", theme))
        .child(
            rune::text(bi(lang, "导航", "Navigate"))
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(ui::keycap("Enter", theme))
        .child(
            rune::text(bi(lang, "确认", "Confirm"))
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(ui::keycap("Esc", theme))
        .child(
            rune::text(bi(lang, "关闭", "Close"))
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(rune::el().grow(1.0));
    if !app.search_feature_mode && text_pages > 1 {
        footer = footer
            .child(pager_button(
                "search-page-prev",
                "‹",
                bi(lang, "上一页", "Previous page"),
                text_page > 0,
                theme,
                |app: &mut QraftApp| {
                    app.search_page = app.search_page.saturating_sub(1);
                    app.palette_selected = Some(app.search_page * SEARCH_TEXT_PAGE_SIZE);
                },
            ))
            .child(
                rune::text(format!("{} / {}", text_page + 1, text_pages))
                    .font(ui::small())
                    .color(theme.muted_foreground),
            )
            .child(pager_button(
                "search-page-next",
                "›",
                bi(lang, "下一页", "Next page"),
                text_page + 1 < text_pages,
                theme,
                move |app: &mut QraftApp| {
                    app.search_page = (app.search_page + 1).min(text_pages - 1);
                    app.palette_selected = Some(app.search_page * SEARCH_TEXT_PAGE_SIZE);
                },
            ));
    }
    let footer = footer.child(
        rune::text(count_label)
            .font(ui::small())
            .color(theme.muted_foreground),
    );

    let surface = surface
        .on_press(|_: &mut QraftApp| {})
        .child(header_col)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .padding(8.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
        .child(footer);

    col()
        .key("search-overlay")
        .role("dialog")
        .label(bi(lang, "全局搜索", "Global search").to_string())
        .modal(false, |app: &mut QraftApp| app.close_overlay())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pt(ui::TITLEBAR_HEIGHT)
        .center()
        .child(scrim)
        .child(surface)
}

fn toggle_chip(
    icon: &'static rune::Icon,
    label: &str,
    active: bool,
    invalid: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let mut chip = rune::el()
        .key(format!("toggle-{label}"))
        .role("button")
        .label(label.to_string())
        .checked(active)
        .help(label.to_string())
        .focusable(true)
        .press_on_return()
        .size(28.0, 28.0)
        .center()
        .radius(6.0)
        .fill(if invalid {
            theme.destructive.alpha(0.14)
        } else if active {
            theme.primary.alpha(0.18)
        } else {
            theme.muted
        })
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(action)
        .child(glyph(
            icon,
            14.0,
            if invalid {
                theme.destructive
            } else if active {
                theme.primary
            } else {
                theme.muted_foreground
            },
        ));
    if invalid {
        chip = chip.border(1.0, theme.destructive);
    } else if active {
        chip = chip.border(1.0, theme.primary.alpha(0.45));
    }
    chip
}

/// 按搜索模式替换文本：正则模式支持 `$1`/`${name}` 捕获组，普通模式按字面量替换。
fn replace_text(regex_mode: bool, matcher: &regex::Regex, text: &str, replacement: &str) -> String {
    if regex_mode {
        matcher.replace_all(text, replacement).into_owned()
    } else {
        matcher
            .replace_all(text, regex::NoExpand(replacement))
            .into_owned()
    }
}

/// 仅替换指定编辑器标签内的全部匹配，返回替换次数。
pub fn replace_in_tab(app: &mut QraftApp, tab_id: u64) -> usize {
    let Ok(Some(matcher)) = text_matcher(app) else {
        return 0;
    };
    let replacement = app.search_options.replace.text.clone();
    let regex_mode = app.search_options.regex;
    let Some(index) = app.editor.tabs.iter().position(|tab| tab.id == tab_id) else {
        return 0;
    };
    let active = app.editor.active;
    let text = if index == active {
        app.tools
            .get("text_editor")
            .map_or_else(String::new, |state| state.input.text.clone())
    } else {
        app.editor.tabs[index].text.clone()
    };
    let count = matcher.find_iter(&text).count();
    if count == 0 {
        return 0;
    }
    let next = replace_text(regex_mode, &matcher, &text, &replacement);
    if index == active {
        app.tool_state("text_editor").input = rune::TextEdit::new(next);
    } else if let Some(tab) = app.editor.tabs.get_mut(index) {
        tab.text = next;
    }
    crate::tools::editor::mark_dirty(app);
    count
}

fn replace_file_button(tab_id: u64, theme: &Theme, lang: Lang) -> El {
    let label = bi(lang, "替换此文件", "Replace this file");
    row()
        .key(format!("search-replace-tab-{tab_id}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(20.0)
        .px(6.0)
        .center()
        .radius(5.0)
        .fill(theme.muted)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(move |app: &mut QraftApp| {
            let count = replace_in_tab(app, tab_id);
            let lang = app.lang;
            if count == 0 {
                app.notify_warning(
                    bi(lang, "无匹配", "No matches").to_string(),
                    bi(lang, "未替换任何文本", "Nothing replaced").to_string(),
                );
            } else {
                app.notify(
                    bi(lang, "已替换", "Replaced").to_string(),
                    format!("{count} {}", bi(lang, "处匹配", "occurrences")),
                );
            }
        })
        .child(
            rune::text(label.to_string())
                .font(ui::small())
                .color(theme.muted_foreground),
        )
}

fn pager_button(
    key: &'static str,
    label: &'static str,
    accessible_label: &'static str,
    enabled: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(accessible_label.to_string())
        .help(accessible_label.to_string())
        .aria_disabled(!enabled)
        .focusable(enabled)
        .press_on_return()
        .size(24.0, 22.0)
        .center()
        .radius(5.0)
        .fill(theme.muted)
        .child(
            rune::text(label)
                .font(ui::small_medium())
                .color(theme.muted_foreground),
        );
    if enabled {
        button = button
            .cursor(rune::Cursor::Pointer)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .on_press(action);
    } else {
        button = button.opacity(0.4);
    }
    button
}

/// 按当前文本搜索选项替换全部标签中的匹配，返回替换次数。
pub fn replace_all(app: &mut QraftApp) -> usize {
    let Ok(Some(matcher)) = text_matcher(app) else {
        return 0;
    };
    let replacement = app.search_options.replace.text.clone();
    let regex_mode = app.search_options.regex;
    let mut total = 0usize;
    let active = app.editor.active;
    let active_text = app
        .tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone());
    for index in 0..app.editor.tabs.len() {
        let text = if index == active {
            active_text.clone()
        } else {
            app.editor.tabs[index].text.clone()
        };
        let count = matcher.find_iter(&text).count();
        if count == 0 {
            continue;
        }
        let next = replace_text(regex_mode, &matcher, &text, &replacement);
        if index == active {
            app.tool_state("text_editor").input = rune::TextEdit::new(next);
        } else if let Some(tab) = app.editor.tabs.get_mut(index) {
            tab.text = next;
        }
        total += count;
    }
    if total > 0 {
        crate::tools::editor::mark_dirty(app);
    }
    total
}

/// 列表键盘处理（命令面板与全局搜索共用）：方向键移动并滚动到可见，
/// Home/End/PageUp/PageDown 与常见列表一致（每页 8 行）。
pub fn handle_list_key(
    app: &mut QraftApp,
    event: &rune::KeyEvent,
    search: bool,
    tx: &mut rune::Tx,
) -> bool {
    let hits = if search {
        search_hits(app)
    } else {
        palette_hits(app, &app.palette_query.text)
    };
    let len = hits.len();
    let last = len.saturating_sub(1);
    let moved = match event.key {
        rune::Key::Down => {
            app.palette_selected = Some(
                app.palette_selected
                    .map_or(0, |current| (current + 1).min(last)),
            );
            true
        }
        rune::Key::Up => {
            app.palette_selected = Some(
                app.palette_selected
                    .map_or(last, |current| current.saturating_sub(1)),
            );
            true
        }
        rune::Key::Home => {
            app.palette_selected = Some(0);
            true
        }
        rune::Key::End => {
            app.palette_selected = Some(last);
            true
        }
        rune::Key::PageDown => {
            app.palette_selected = Some(
                app.palette_selected
                    .map_or(0, |current| (current + 8).min(last)),
            );
            true
        }
        rune::Key::PageUp => {
            app.palette_selected = Some(
                app.palette_selected
                    .map_or(0, |current| current.saturating_sub(8)),
            );
            true
        }
        rune::Key::Enter => {
            if let Some(index) = app.palette_selected
                && let Some(hit) = hits.get(index)
            {
                run_hit_tx(app, hit.action, tx);
            }
            true
        }
        _ => false,
    };
    if moved && let Some(index) = app.palette_selected {
        if search && !app.search_feature_mode {
            app.search_page = index / SEARCH_TEXT_PAGE_SIZE;
        }
        let key = if search && !app.search_feature_mode {
            Some(format!("text-hit-{index}"))
        } else {
            hits.get(index)
                .map(|hit| format!("hit-{}-{index}", hit.kind.rank()))
        };
        if let Some(key) = key {
            tx.scroll_into_view(key);
        }
    }
    moved
}
