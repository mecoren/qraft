//! ULID 生成器（M3）：48bit 时间戳 + 80bit 随机，Crockford Base32。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::ulid::generate;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct UlidGeneratorView {
    count: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
}

impl UlidGeneratorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.ulid_generator.section_hint"))
        });
        Self { count, output }
    }

    pub fn generate(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5)
            .clamp(1, 100);
        let lines: Vec<String> = (0..count).map(|_| generate()).collect();
        self.output.update(cx, |state, cx| {
            state.set_value(lines.join("\n"), window, cx);
        });
        cx.notify();
    }

    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![config::config_row(
            i18n::t(lang, "tools.ulid_generator.count"),
            None,
            Input::new(&self.count)
                .small()
                .w(px(96.))
                .into_any_element(),
            cx,
        )];

        let actions = vec![
            Button::new("ulid-generate")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.ulid_generator.generate"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.ulid_mut() {
                        view.generate(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("ulid-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.ulid_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let header = config::pane_header(
            i18n::t(lang, "tools.ulid_generator.generate").to_string(),
            actions,
            theme.border,
            theme.popover,
        );

        div()
            .id("ulid-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.ulid_generator.section_hint"),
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
