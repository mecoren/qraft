//! 密码生成器（M3）：纯本地生成，参数与熵提示对齐 TS 版。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::password::{PasswordOptions, generate};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

#[allow(clippy::struct_excessive_bools)] // 四个字符集开关 + 排除易混淆
pub struct PasswordGeneratorView {
    length: gpui::Entity<InputState>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
    lower: bool,
    upper: bool,
    digits: bool,
    symbols: bool,
    exclude_ambiguous: bool,
    error: Option<String>,
}

impl PasswordGeneratorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let length = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("16")
                .default_value("16")
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.password_generator.output_title"))
        });
        Self {
            length,
            count,
            output,
            lower: true,
            upper: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
            error: None,
        }
    }

    fn options(&self, cx: &gpui::App) -> PasswordOptions {
        let length = self
            .length
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(16)
            .clamp(4, 256);
        PasswordOptions {
            length,
            lower: self.lower,
            upper: self.upper,
            digits: self.digits,
            symbols: self.symbols,
            exclude_ambiguous: self.exclude_ambiguous,
        }
    }

    pub fn generate(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let options = self.options(cx);
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5)
            .clamp(1, 100);
        let mut lines = Vec::with_capacity(count);
        for _ in 0..count {
            match generate(options) {
                Ok(password) => lines.push(password),
                Err(key) => {
                    self.error = Some(i18n::t(Lang::ZhCn, key).to_string());
                    cx.notify();
                    return;
                }
            }
        }
        self.error = None;
        self.output.update(cx, |state, cx| {
            state.set_value(lines.join("\n"), window, cx);
        });
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let options = self.options(cx);
        let entropy = options.entropy();
        let strength_key = if entropy >= 128 {
            "tools.password_generator.strength_very_strong"
        } else if entropy >= 80 {
            "tools.password_generator.strength_strong"
        } else if entropy >= 60 {
            "tools.password_generator.strength_medium"
        } else if entropy >= 40 {
            "tools.password_generator.strength_below_average"
        } else {
            "tools.password_generator.strength_weak"
        };
        let strength = i18n::t_with(
            lang,
            "tools.password_generator.strength_with_entropy",
            &[
                ("label", i18n::t(lang, strength_key)),
                ("entropy", &entropy.to_string()),
            ],
        );

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.password_generator.length"),
                None,
                Input::new(&self.length)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.password_generator.count"),
                None,
                Input::new(&self.count)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.password_generator.caption_charsets"),
                None,
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(10.))
                    .gap_y(px(4.))
                    .child(switch(
                        "pwd-lower",
                        self.lower,
                        i18n::t(lang, "tools.password_generator.lowercase"),
                        cx,
                        |this, checked, cx| {
                            if let Some(view) = this.password_mut() {
                                view.lower = *checked;
                                cx.notify();
                            }
                        },
                    ))
                    .child(switch(
                        "pwd-upper",
                        self.upper,
                        i18n::t(lang, "tools.password_generator.uppercase"),
                        cx,
                        |this, checked, cx| {
                            if let Some(view) = this.password_mut() {
                                view.upper = *checked;
                                cx.notify();
                            }
                        },
                    ))
                    .child(switch(
                        "pwd-digits",
                        self.digits,
                        i18n::t(lang, "tools.password_generator.digits"),
                        cx,
                        |this, checked, cx| {
                            if let Some(view) = this.password_mut() {
                                view.digits = *checked;
                                cx.notify();
                            }
                        },
                    ))
                    .child(switch(
                        "pwd-symbols",
                        self.symbols,
                        i18n::t(lang, "tools.password_generator.symbols"),
                        cx,
                        |this, checked, cx| {
                            if let Some(view) = this.password_mut() {
                                view.symbols = *checked;
                                cx.notify();
                            }
                        },
                    ))
                    .child(switch(
                        "pwd-ambiguous",
                        self.exclude_ambiguous,
                        i18n::t(lang, "tools.password_generator.exclude_ambiguous"),
                        cx,
                        |this, checked, cx| {
                            if let Some(view) = this.password_mut() {
                                view.exclude_ambiguous = *checked;
                                cx.notify();
                            }
                        },
                    ))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.password_generator.strength_title"),
                None,
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(strength)
                    .into_any_element(),
                cx,
            ),
        ];

        let actions = vec![
            Button::new("pwd-generate")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.password_generator.generate"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.password_mut() {
                        view.generate(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("pwd-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.password_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let header = config::pane_header(
            i18n::t(lang, "tools.password_generator.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let body = self.error.as_ref().map_or_else(
            || {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Textarea::new(&self.output).readonly(true).h_full().w_full())
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );

        div()
            .id("password-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.password_generator.section_hint"),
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
                    .child(body),
            )
            .into_any_element()
    }
}

fn switch(
    id: &'static str,
    checked: bool,
    label: &'static str,
    cx: &Context<ToolView>,
    handler: impl Fn(&mut ToolView, &bool, &mut Context<ToolView>) + 'static,
) -> impl IntoElement {
    Switch::new(id)
        .checked(checked)
        .label(label)
        .on_click(cx.listener(move |this: &mut ToolView, checked, _, cx| {
            handler(this, checked, cx);
        }))
}
