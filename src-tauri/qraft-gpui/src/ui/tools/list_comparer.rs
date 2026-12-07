//! 列表比对（M3）：A/B/结果三栏，交集/并集/仅 A/仅 B。

use gpui::component::input::{InputEvent, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::list_compare::{Mode, compare};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

#[allow(clippy::struct_excessive_bools)] // 大小写/修剪/计数三个独立开关
pub struct ListComparerView {
    mode: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    list_a: gpui::Entity<TextareaState>,
    list_b: gpui::Entity<TextareaState>,
    result: gpui::Entity<TextareaState>,
    case_sensitive: bool,
    trim: bool,
    with_counts: bool,
    _subs: Vec<Subscription>,
}

impl ListComparerView {
    /// 跨工具 handoff：写入 A 列（首个输入位）。
    pub fn set_handoff_text(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.list_a
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let mode = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["intersection", "union", "onlyA", "onlyB"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let list_a = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(i18n::t(lang, "tools.list_comparer.list_a"))
        });
        let list_b = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(i18n::t(lang, "tools.list_comparer.list_b"))
        });
        let result = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.list_comparer.result_pending"))
        });
        // Tauri 版随输入 / 模式 / 选项实时重算；这里订阅控件变化。
        let left_input_sub = cx.subscribe_in(
            &list_a,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.list_compare_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let right_input_sub = cx.subscribe_in(
            &list_b,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.list_compare_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let mode_sub = cx.subscribe_in(
            &mode,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<&'static str>>,
             window,
             cx| {
                if let Some(view) = this.list_compare_mut() {
                    view.run(window, cx);
                }
            },
        );
        let subs = vec![left_input_sub, right_input_sub, mode_sub];
        Self {
            mode,
            list_a,
            list_b,
            result,
            case_sensitive: false,
            trim: true,
            with_counts: false,
            _subs: subs,
        }
    }

    fn selected_mode(&self, cx: &gpui::App) -> Mode {
        match self.mode.read(cx).selected_value().copied() {
            Some("union") => Mode::Union,
            Some("onlyA") => Mode::OnlyA,
            Some("onlyB") => Mode::OnlyB,
            _ => Mode::Intersection,
        }
    }

    pub fn run(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let a = self.list_a.read(cx).value().to_string();
        let b = self.list_b.read(cx).value().to_string();
        let rows = compare(
            &a,
            &b,
            self.selected_mode(cx),
            self.case_sensitive,
            self.trim,
        );
        let text = if self.with_counts {
            rows.iter()
                .map(|row| format!("{}\t{}", row.value, row.count))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            rows.iter()
                .map(|row| row.value.clone())
                .collect::<Vec<_>>()
                .join("\n")
        };
        self.result
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let mode_label = match self.selected_mode(cx) {
            Mode::Intersection => "tools.list_comparer.mode_intersection",
            Mode::Union => "tools.list_comparer.mode_union",
            Mode::OnlyA => "tools.list_comparer.mode_only_a",
            Mode::OnlyB => "tools.list_comparer.mode_only_b",
        };
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.list_comparer.compare_mode"),
                None,
                Select::new(&self.mode)
                    .small()
                    .w(px(160.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.list_comparer.case_sensitive"),
                None,
                Switch::new("lc-case")
                    .checked(self.case_sensitive)
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.list_compare_mut() {
                            view.case_sensitive = *checked;
                            view.run(window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.list_comparer.trim_whitespace"),
                None,
                Switch::new("lc-trim")
                    .checked(self.trim)
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.list_compare_mut() {
                            view.trim = *checked;
                            view.run(window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.list_comparer.with_counts"),
                None,
                Switch::new("lc-counts")
                    .checked(self.with_counts)
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.list_compare_mut() {
                            view.with_counts = *checked;
                            view.run(window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let pane = |title: String, state: &gpui::Entity<TextareaState>, readonly: bool| {
            let header = config::pane_header(title, Vec::new(), theme.border, theme.popover);
            div()
                .flex()
                .flex_col()
                .h_full()
                .w_full()
                .min_h_0()
                .child(header)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(config::text_editor(state, readonly, 2, cx)),
                )
        };

        let actions = vec![
            config::header_action_disabled("lc-run", i18n::t(lang, "tools.list_comparer.compare"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.list_compare_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("lc-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.list_compare_mut() {
                        let value = view.result.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(150.);
        let split =
            gpui::component::h_resizable("list-compare-split")
                .child(
                    gpui::component::resizable_panel()
                        .size(px(half))
                        .child(pane(
                            i18n::t(lang, "tools.list_comparer.list_a").to_string(),
                            &self.list_a,
                            false,
                        )),
                )
                .child(
                    gpui::component::resizable_panel()
                        .size(px(half))
                        .child(pane(
                            i18n::t(lang, "tools.list_comparer.list_b").to_string(),
                            &self.list_b,
                            false,
                        )),
                )
                .child(
                    gpui::component::resizable_panel().size(px(half)).child(
                        div()
                            .flex()
                            .flex_col()
                            .h_full()
                            .w_full()
                            .min_h_0()
                            .child(config::pane_header(
                                i18n::t_with(
                                    lang,
                                    "tools.list_comparer.result_title",
                                    &[("mode", i18n::t(lang, mode_label))],
                                ),
                                actions,
                                theme.border,
                                theme.popover,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .child(if self.result.read(cx).value().trim().is_empty() {
                                        config::empty_hint(
                                            i18n::t(lang, "tools.list_comparer.result_pending"),
                                            cx,
                                        )
                                    } else {
                                        config::text_editor(&self.result, true, 2, cx)
                                    }),
                            ),
                    ),
                );

        div()
            .id("list-comparer")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.list_comparer.compare_mode"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
