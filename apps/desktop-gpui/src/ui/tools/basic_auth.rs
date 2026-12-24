//! Basic Auth 生成/解码（M3，RFC 7617）。

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::logic::basic_auth::{decode, encode};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct BasicAuthView {
    encode_mode: bool,
    username: gpui::Entity<InputState>,
    password: gpui::Entity<InputState>,
    encoded: gpui::Entity<InputState>,
    output: gpui::Entity<CodeEditorState>,
    /// 解码态结果（Tauri 用两行 Username/Password 呈现，空为 "-"）。
    decoded_user: Option<String>,
    decoded_password: Option<String>,
    error: Option<String>,
    _subs: Vec<Subscription>,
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
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.basic_auth_generator.section_hint"))
        });
        // Tauri 版随用户名 / 密码 / 编码输入实时重算；这里订阅三处输入。
        let user_sub = cx.subscribe_in(
            &username,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.basic_auth_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let password_sub = cx.subscribe_in(
            &password,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.basic_auth_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let encoded_sub = cx.subscribe_in(
            &encoded,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.basic_auth_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        Self {
            encode_mode: true,
            username,
            password,
            encoded,
            output,
            decoded_user: None,
            decoded_password: None,
            error: None,
            _subs: vec![user_sub, password_sub, encoded_sub],
        }
    }

    /// 全局 Ctrl+L：清空两项凭据与编码输入。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        for field in [&self.username, &self.password, &self.encoded] {
            field.update(cx, |state, cx| state.set_value("", window, cx));
        }
        self.error = None;
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制编码后的 Authorization 头。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 按当前方向重算：编码要求两项凭据齐全，解码空输入保持空态。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.decoded_user = None;
        self.decoded_password = None;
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
            if input.trim().is_empty() {
                self.output
                    .update(cx, |state, cx| state.set_value("", window, cx));
            } else {
                match decode(&input) {
                    Ok(decoded) => {
                        self.decoded_user = Some(decoded.user);
                        self.decoded_password = Some(decoded.password);
                        self.output
                            .update(cx, |state, cx| state.set_value("", window, cx));
                    }
                    Err(message) => {
                        self.error = Some(i18n::t_with(
                            i18n::current(),
                            "tools.basic_auth_generator.error_decode",
                            &[("message", message)],
                        ));
                        // 解码失败时不保留上一个方向 / 上一次的旧结果。
                        self.output
                            .update(cx, |state, cx| state.set_value("", window, cx));
                    }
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
            .segmented()
            .selected_index(usize::from(!self.encode_mode))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.basic_auth_mut() {
                    view.encode_mode = *index == 0;
                    view.run(window, cx);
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

        let root = div()
            .id("basic-auth-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.basic_auth_generator.section_hint"),
                rows,
                cx,
            ));

        if self.encode_mode {
            let actions = vec![
                config::header_action("auth-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.basic_auth_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                })),
            ];
            let output_text = self.output.read(cx).value().to_string();
            let mut actions = actions;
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
            return root
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(header)
                        .child(body),
                )
                .into_any_element();
        }

        // 解码态：错误条或两行 Username / Password（空值显示 "-"），与 Tauri 一致。
        let result_rows = self.error.as_ref().map_or_else(
            || {
                let value_text = |value: Option<&String>| {
                    div()
                        .min_w_0()
                        .max_w(px(288.))
                        .truncate()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(12.0 / 15.0))
                        .child(value.cloned().unwrap_or_else(|| "-".to_string()))
                        .into_any_element()
                };
                vec![
                    config::config_row(
                        i18n::t(lang, "tools.basic_auth_generator.username"),
                        None,
                        value_text(self.decoded_user.as_ref()),
                        cx,
                    ),
                    config::config_row(
                        i18n::t(lang, "tools.basic_auth_generator.password"),
                        None,
                        value_text(self.decoded_password.as_ref()),
                        cx,
                    ),
                ]
            },
            |error| vec![config::error_banner(error, cx)],
        );

        root.child(div().flex().flex_col().flex_1().min_h_0().child(
            config::config_section("", result_rows, cx),
        ))
        .into_any_element()
    }
}
