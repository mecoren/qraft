//! 列表比对（M3）：A/B/结果三栏，交集/并集/仅 A/仅 B。

use gpui::component::input::{InputEvent};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::logic::list_compare::{Mode, compare};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

#[allow(clippy::struct_excessive_bools)] // 大小写/修剪/计数三个独立开关
pub struct ListComparerView {
    mode: gpui::Entity<SelectState<SearchableVec<String>>>,
    list_a: gpui::Entity<CodeEditorState>,
    list_b: gpui::Entity<CodeEditorState>,
    result: gpui::Entity<CodeEditorState>,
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
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.list_comparer.mode_intersection").to_string(),
                    i18n::t(lang, "tools.list_comparer.mode_union").to_string(),
                    i18n::t(lang, "tools.list_comparer.mode_only_a").to_string(),
                    i18n::t(lang, "tools.list_comparer.mode_only_b").to_string(),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let list_a = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text").placeholder(i18n::t(lang, "tools.list_comparer.list_a"))
        });
        let list_b = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text").placeholder(i18n::t(lang, "tools.list_comparer.list_b"))
        });
        let result = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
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
             _: &SelectEvent<SearchableVec<String>>,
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
        match self.mode.read(cx).selected_index(cx).map(|index| index.row) {
            Some(1) => Mode::Union,
            Some(2) => Mode::OnlyA,
            Some(3) => Mode::OnlyB,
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
                    .accessibility_label(i18n::t(lang, "tools.list_comparer.case_sensitive"))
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
                Some(i18n::t(lang, "tools.list_comparer.trim_whitespace_hint")),
                Switch::new("lc-trim")
                    .checked(self.trim)
                    .accessibility_label(i18n::t(lang, "tools.list_comparer.trim_whitespace"))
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
                Some(i18n::t(lang, "tools.list_comparer.with_counts_hint")),
                Switch::new("lc-counts")
                    .checked(self.with_counts)
                    .accessibility_label(i18n::t(lang, "tools.list_comparer.with_counts"))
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

        // 结果随输入/模式/选项实时重算，标题栏只保留复制动作。
        let result_title = i18n::t_with(
            lang,
            "tools.list_comparer.result_title",
            &[("mode", i18n::t(lang, mode_label))],
        );
        let actions = vec![config::header_action(
            "lc-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.list_compare_mut() {
                    let value = view.result.read(cx).value().to_string();
                    if !value.is_empty() {
                        crate::ui::toast_bus::copy(value, cx);
                    }
                }
            }),
        )];

        // 结果为空时给双向居中的空态，而不是让只读编辑器左上角落显示 placeholder。
        let result_empty = self.result.read(cx).value().trim().is_empty();
        let result_body = if result_empty {
            config::empty_hint(i18n::t(lang, "tools.list_comparer.result_pending"), cx)
        } else {
            config::text_editor(&self.result, true, 2, cx)
        };

        // 三栏宽度对齐 Tauri：34 / 33 / 33。
        let split = config::split_three(
            "list-compare-split",
            config::viewport_size(window).0,
            [34., 33., 33.],
            [
                config::text_pane(
                    i18n::t(lang, "tools.list_comparer.list_a").to_string(),
                    Vec::new(),
                    config::text_editor(&self.list_a, false, 2, cx),
                    cx,
                ),
                config::text_pane(
                    i18n::t(lang, "tools.list_comparer.list_b").to_string(),
                    Vec::new(),
                    config::text_editor(&self.list_b, false, 2, cx),
                    cx,
                ),
                config::text_pane(result_title, actions, result_body, cx),
            ],
            cx,
        );

        div()
            .id("list-comparer")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            // Tauri 版 ConfigSection title=""：不重复「比较模式」说明。
            .child(config::config_section("", rows, cx))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
