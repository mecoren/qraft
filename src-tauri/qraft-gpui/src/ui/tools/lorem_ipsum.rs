//! 乱数假文生成器（M3）：词/句/段三种粒度。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::lorem::{Granularity, generate_with_os};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct LoremIpsumView {
    granularity: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
    start_with_lorem: bool,
}

impl LoremIpsumView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let granularity = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["paragraphs", "sentences", "words"]),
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
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.lorem_ipsum.output_title"))
        });
        Self {
            granularity,
            count,
            output,
            start_with_lorem: true,
        }
    }

    fn selected(&self, cx: &gpui::App) -> Granularity {
        match self.granularity.read(cx).selected_value().copied() {
            Some("words") => Granularity::Words,
            Some("sentences") => Granularity::Sentences,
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
                None,
                Select::new(&self.granularity)
                    .small()
                    .w(px(140.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.lorem_ipsum.label_count"),
                None,
                Input::new(&self.count)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.lorem_ipsum.caption_start_with_lorem"),
                None,
                Switch::new("lorem-start")
                    .checked(self.start_with_lorem)
                    .label(i18n::t(lang, "tools.lorem_ipsum.label_start_with_lorem"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.lorem_mut() {
                            view.start_with_lorem = *checked;
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let actions = vec![
            Button::new("lorem-generate")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.lorem_ipsum.regenerate"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.lorem_mut() {
                        view.generate(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("lorem-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.lorem_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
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
                            .child(Textarea::new(&self.output).readonly(true).h_full().w_full()),
                    ),
            )
            .into_any_element()
    }
}
