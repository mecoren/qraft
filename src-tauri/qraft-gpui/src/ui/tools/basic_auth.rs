//! Basic Auth 生成/解码（M3，RFC 7617）。

use gpui::component::input::{Input, InputState, TextareaState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::basic_auth::{decode, encode};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct BasicAuthView {
    encode_mode: bool,
    username: gpui::Entity<InputState>,
    password: gpui::Entity<InputState>,
    encoded: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
    error: Option<String>,
}

impl BasicAuthView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let username = cx.new(|cx| InputState::new(window, cx));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let encoded = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.basic_auth_generator.encoded_input"))
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.basic_auth_generator.section_hint"))
        });
        Self {
            encode_mode: true,
            username,
            password,
            encoded,
            output,
            error: None,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        if self.encode_mode {
            let user = self.username.read(cx).value().to_string();
            let password = self.password.read(cx).value().to_string();
            let value = if user.is_empty() || password.is_empty() {
                String::new()
            } else {
                encode(&user, &password)
            };
            self.output
                .update(cx, |state, cx| state.set_value(value, window, cx));
        } else {
            let input = self.encoded.read(cx).value().to_string();
            match decode(&input) {
                Ok(decoded) => {
                    let text = format!(
                        "{}: {}\n{}: {}",
                        i18n::t(i18n::current(), "tools.basic_auth_generator.username"),
                        decoded.user,
                        i18n::t(i18n::current(), "tools.basic_auth_generator.password"),
                        decoded.password
                    );
                    self.output
                        .update(cx, |state, cx| state.set_value(text, window, cx));
                }
                Err(message) => {
                    self.error = Some(i18n::t_with(
                        i18n::current(),
                        "tools.basic_auth_generator.error_decode",
                        &[("message", message)],
                    ));
                }
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let direction = TabBar::new("auth-direction")
            .small()
            .selected_index(usize::from(!self.encode_mode))
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.basic_auth_mut() {
                    view.encode_mode = *index == 0;
                    view.error = None;
                    cx.notify();
                }
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.basic_auth_generator.mode_encode")))
            .child(Tab::new().label(i18n::t(lang, "tools.basic_auth_generator.mode_decode")));

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.basic_auth_generator.label_direction"),
            None,
            direction.into_any_element(),
            cx,
        )];
        if self.encode_mode {
            rows.push(config::config_row(
                i18n::t(lang, "tools.basic_auth_generator.username"),
                None,
                Input::new(&self.username)
                    .small()
                    .w(px(220.))
                    .into_any_element(),
                cx,
            ));
            rows.push(config::config_row(
                i18n::t(lang, "tools.basic_auth_generator.password"),
                None,
                Input::new(&self.password)
                    .small()
                    .w(px(220.))
                    .into_any_element(),
                cx,
            ));
        } else {
            rows.push(config::config_row(
                i18n::t(lang, "tools.basic_auth_generator.encoded_input"),
                None,
                Input::new(&self.encoded)
                    .small()
                    .w_full()
                    .into_any_element(),
                cx,
            ));
        }

        let mut actions = vec![
            config::header_action_disabled("auth-run", if self.encode_mode {
                    i18n::t(lang, "tools.basic_auth_generator.mode_encode")
                } else {
                    i18n::t(lang, "tools.basic_auth_generator.mode_decode")
                }, Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.basic_auth_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("auth-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.basic_auth_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("auth-send", &output_text, "basic_auth_generator", cx)
        {
            actions.push(send);
        }
        let header = config::pane_header(
            i18n::t(lang, "tools.basic_auth_generator.output_title").to_string(),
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
                    .child(config::text_editor(&self.output, true, 2, cx))
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );

        div()
            .id("basic-auth-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.basic_auth_generator.section_hint"),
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
