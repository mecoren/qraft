//! 乱数假文生成器（M3）：词/句/段三种粒度。

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::logic::lorem::{Granularity, generate_with_os};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct LoremIpsumView {
    granularity: gpui::Entity<SelectState<SearchableVec<String>>>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<CodeEditorState>,
    start_with_lorem: bool,
    _subs: Vec<Subscription>,
}

impl LoremIpsumView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let granularity = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.lorem_ipsum.granularity_paragraphs").to_string(),
                    i18n::t(lang, "tools.lorem_ipsum.granularity_sentences").to_string(),
                    i18n::t(lang, "tools.lorem_ipsum.granularity_words").to_string(),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("3")
                .default_value("3")
        });
        let output = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.lorem_ipsum.output_title"))
        });
        // Tauri 版用 useMemo 随配置实时生成；这里订阅控件变化并立即重生成。
        // 数量框是通用文本框：输入即清洗为纯数字并钳到 1 ~ 999，回写后框内
        // 显示值即实际生成量（对齐 Tauri `type=number` 的 min/max）。
        let count_sub = cx.subscribe_in(
            &count,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.lorem_mut() else {
                    return;
                };
                let raw = view.count.read(cx).value().to_string();
                let clamped = clamp_count(&raw);
                if clamped != raw {
                    view.count
                        .update(cx, |state, cx| state.set_value(&clamped, window, cx));
                }
                view.generate(window, cx);
            },
        );
        let granularity_sub = cx.subscribe_in(
            &granularity,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<String>>,
             window,
             cx| {
                if let Some(view) = this.lorem_mut() {
                    view.generate(window, cx);
                }
            },
        );
        let view = Self {
            granularity,
            count,
            output,
            start_with_lorem: true,
            _subs: vec![count_sub, granularity_sub],
        };
        view.generate(window, cx);
        view
    }

    fn selected(&self, cx: &gpui::App) -> Granularity {
        match self
            .granularity
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row)
        {
            1 => Granularity::Sentences,
            2 => Granularity::Words,
            _ => Granularity::Paragraphs,
        }
    }

    pub fn generate(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(3)
            .clamp(1, 999);
        let text = generate_with_os(self.selected(cx), count, self.start_with_lorem);
        self.output
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.lorem_ipsum.label_type"),
                Some(i18n::t(lang, "tools.lorem_ipsum.hint_granularity")),
                Select::new(&self.granularity)
                    .small()
                    .w(px(140.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.lorem_ipsum.label_count"),
                Some("1 ~ 999"),
                Input::new(&self.count)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.lorem_ipsum.caption_start_with_lorem"),
                Some(i18n::t(lang, "tools.lorem_ipsum.start_with_lorem_aria")),
                Switch::new("lorem-start")
                    .checked(self.start_with_lorem)
                    .label(i18n::t(lang, "tools.lorem_ipsum.label_start_with_lorem"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.lorem_mut() {
                            view.start_with_lorem = *checked;
                            view.generate(window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let actions = vec![
            config::header_action_disabled("lorem-generate", i18n::t(lang, "tools.lorem_ipsum.regenerate"), Some("refresh-cw"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.lorem_mut() {
                        view.generate(window, cx);
                    }
                })),
            
            config::header_action("lorem-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.lorem_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                })),
            
        ];
        let header = config::pane_header(
            i18n::t(lang, "tools.lorem_ipsum.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );

        div()
            .id("lorem-ipsum")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.lorem_ipsum.section_hint"),
                rows,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(config::text_editor(&self.output, true, 2, cx)),
                    ),
            )
            .into_any_element()
    }
}

/// 数量输入清洗：只保留数字，并钳到 1 ~ 999（对齐 Tauri `type=number` 的 min/max）。
fn clamp_count(raw: &str) -> String {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse::<u64>()
        .map_or(1, |value| value.clamp(1, 999))
        .to_string()
}
