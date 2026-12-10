//! 全局搜索与命中模型（命令面板复用）。
//!
//! 支持工具名/描述/关键词的模糊匹配；功能模式额外包含页面与设置字段。

use rune::{Cx, El, ScrollSpec, TextStyle, col, row};
use rune_kit::{Kit, ScrollBar as _, SegmentedControl, TextInput};

use crate::app::{AboutTab, Page, QraftApp, SettingsSection};
use crate::catalog::{self, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, glyph};

/// 一条可执行命中。
#[derive(Clone, Debug)]
pub struct Hit {
    pub icon: &'static rune::Icon,
    pub label: String,
    pub hint: String,
    pub action: HitAction,
}

#[derive(Clone, Copy, Debug)]
pub enum HitAction {
    Tool(&'static str),
    Page(Page),
    Settings(SettingsSection),
    About(AboutTab),
    ToggleSidebar,
    ClearHistory,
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

/// 收集命中（按分数降序）。
pub fn collect_hits(app: &QraftApp, query: &str, feature_mode: bool) -> Vec<Hit> {
    let lang = app.lang;
    let mut hits: Vec<(i32, Hit)> = Vec::new();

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
                    hint: catalog::category_label(entry.category, lang).to_string(),
                    action: HitAction::Tool(entry.id),
                },
            ));
        }
    }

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
                        hint: bi(lang, "页面", "Page").to_string(),
                        action: HitAction::Page(page),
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
                        hint: bi(lang, "设置", "Settings").to_string(),
                        action: HitAction::Settings(section),
                    },
                ));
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
                        hint: bi(lang, "关于", "About").to_string(),
                        action: HitAction::About(tab),
                    },
                ));
            }
        }
        for (label, action) in [
            (
                bi(lang, "折叠 / 展开侧栏", "Toggle sidebar"),
                HitAction::ToggleSidebar,
            ),
            (
                bi(lang, "清空历史", "Clear history"),
                HitAction::ClearHistory,
            ),
        ] {
            if let Some(score) = fuzzy_score(query, label) {
                hits.push((
                    score - 40,
                    Hit {
                        icon: &icons::Settings,
                        label: label.to_string(),
                        hint: bi(lang, "操作", "Action").to_string(),
                        action,
                    },
                ));
            }
        }
    }

    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.label.cmp(&b.1.label)));
    hits.into_iter().map(|(_, hit)| hit).collect()
}

pub fn run_hit(app: &mut QraftApp, action: HitAction) {
    match action {
        HitAction::Tool(id) => app.open_tool(id),
        HitAction::Page(page) => app.open_page(page),
        HitAction::Settings(section) => {
            app.settings_section = section;
            app.open_overlay(crate::app::Overlay::Settings);
        }
        HitAction::About(tab) => {
            app.about_tab = tab;
            app.open_overlay(crate::app::Overlay::About);
        }
        HitAction::ToggleSidebar => app.toggle_sidebar(),
        HitAction::ClearHistory => {
            crate::prefs::clear_history();
            app.notify(
                bi(app.lang, "历史已清空", "History cleared").to_string(),
                bi(app.lang, "history.jsonl 已删除", "history.jsonl removed").to_string(),
            );
        }
    }
}

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let width = (window_width - 32.0).min(720.0);
    let height = (window_height - 32.0).min(560.0);

    let scrim = rune::el()
        .key("search-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .on_press(|app: &mut QraftApp| app.close_overlay());

    let query = app.search_query.text.clone();
    let feature_mode = app.search_feature_mode;
    let hits = collect_hits(app, &query, feature_mode);
    let labels = [bi(lang, "工具", "Tools"), bi(lang, "功能", "Features")];
    let mode = SegmentedControl::new(&labels, Some(usize::from(feature_mode)))
        .fit()
        .on_pick(|app: &mut QraftApp, index, _tx| {
            app.search_feature_mode = index == 1;
        })
        .build(kit);

    let input = TextInput::new(&app.search_query)
        .width(None)
        .placeholder(
            bi(
                lang,
                "搜索工具、设置与页面",
                "Search tools, settings and pages",
            )
            .to_string(),
        )
        .leading_icon(&icons::Search)
        .on_edit(|app: &mut QraftApp| &mut app.search_query)
        .on_change(|app: &mut QraftApp, _tx| app.palette_selected = None)
        .on_key(|app: &mut QraftApp, event, _tx| {
            if handle_list_key(app, event, true) {
                return true;
            }
            false
        })
        .build(kit);

    let mut list = col().w_full().gap(1.0);
    if hits.is_empty() {
        list = list.child(
            col().w_full().h(160.0).center().child(
                rune::text(bi(lang, "没有匹配项", "No matches"))
                    .font(ui::BODY)
                    .color(theme.muted_foreground),
            ),
        );
    }
    for (index, hit) in hits.iter().take(30).enumerate() {
        let selected = app.palette_selected == Some(index);
        let mut row = row()
            .key(format!("search-hit-{index}"))
            .role("button")
            .label(hit.label.clone())
            .focusable(true)
            .w_full()
            .min_h(36.0)
            .items_center()
            .gap(10.0)
            .px(10.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(glyph(hit.icon, 15.0, theme.muted_foreground))
            .child(
                rune::text(hit.label.clone())
                    .font(ui::BODY)
                    .color(theme.foreground)
                    .grow(1.0)
                    .truncate(),
            )
            .child(
                rune::text(hit.hint.clone())
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            );
        if selected {
            row = row.fill(ui::active_fill(theme));
        }
        let action = hit.action;
        list = list.child(ui::interactive_row(row, theme, 6.0).on_press(
            move |app: &mut QraftApp| {
                run_hit(app, action);
            },
        ));
    }

    let mut surface = col()
        .key("search")
        .w(width)
        .h(height)
        .radius(12.0)
        .fill(theme.popover)
        .border(1.0, theme.border);
    for shadow in Theme::palette_shadow() {
        surface = surface.box_shadow(shadow);
    }
    let surface = surface
        .on_press(|_: &mut QraftApp| {})
        .child(
            col()
                .w_full()
                .gap(10.0)
                .px(12.0)
                .pt(12.0)
                .pb(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(input.grow(1.0))
                        .child(mode),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "↑↓ 选择 · Enter 打开 · Esc 关闭",
                        "↑↓ select · Enter open · Esc close",
                    ))
                    .font(TextStyle::new(10.5, 400.0))
                    .color(theme.muted_foreground),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .padding(8.0)
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar(kit),
        );

    col()
        .key("search-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}

/// 列表键盘处理（命令面板与全局搜索共用）。
pub fn handle_list_key(app: &mut QraftApp, event: &rune::KeyEvent, search: bool) -> bool {
    let query = if search {
        app.search_query.text.clone()
    } else {
        app.palette_query.text.clone()
    };
    let len = collect_hits(app, &query, true).len();
    match event.key {
        rune::Key::Down => {
            app.palette_selected = Some(
                app.palette_selected
                    .map_or(0, |current| (current + 1).min(len.saturating_sub(1))),
            );
            true
        }
        rune::Key::Up => {
            app.palette_selected = Some(app.palette_selected.map_or_else(
                || len.saturating_sub(1),
                |current| current.saturating_sub(1),
            ));
            true
        }
        rune::Key::Enter => {
            let hits = collect_hits(app, &query, true);
            if let Some(index) = app.palette_selected
                && let Some(hit) = hits.get(index)
            {
                run_hit(app, hit.action);
            }
            true
        }
        _ => false,
    }
}

/// 搜索输入框的空查询默认展示最近使用。
pub fn default_hits(app: &QraftApp) -> Vec<Hit> {
    app.prefs
        .recents
        .iter()
        .filter_map(|id| catalog::by_id(id))
        .take(8)
        .map(|entry| Hit {
            icon: catalog::icon(entry),
            label: catalog::name(entry, app.lang).to_string(),
            hint: catalog::category_label(entry.category, app.lang).to_string(),
            action: HitAction::Tool(entry.id),
        })
        .collect()
}
