//! AES-256-GCM 加解密（M3）：口令派生 / 原始密钥，自包含 Base64 信封。

use gpui::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::aes::{decrypt, encrypt};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct AesCryptoView {
    encrypt_mode: bool,
    use_passphrase: bool,
    key: gpui::Entity<InputState>,
    input: gpui::Entity<TextareaState>,
    output: gpui::Entity<TextareaState>,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl AesCryptoView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let key = cx.new(|cx| {
            // 默认密钥来源是口令（PBKDF2），占位文案随来源切换（见 key_source tab）。
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.aes_crypto.passphrase_hint"))
                .masked(true)
        });
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.aes_crypto.plaintext_placeholder"))
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.aes_crypto.ciphertext_output"))
        });
        // Tauri 版仅在输入与本机密钥齐全时计算；这里订阅文本与密钥变化。
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.aes_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let key_sub = cx.subscribe_in(
            &key,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.aes_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        Self {
            encrypt_mode: true,
            use_passphrase: true,
            key,
            input,
            output,
            error: None,
            _subs: vec![input_sub, key_sub],
        }
    }

    /// 全局 Ctrl+L：清空文本、密钥与结果（Tauri 同样重置三者）。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.key
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.error = None;
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制结果文本。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 按当前方向与密钥来源计算；输入或密钥不齐时清空且不报错。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        let key = self.key.read(cx).value().to_string();
        if text.trim().is_empty() || key.is_empty() {
            self.error = None;
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        let result = if self.encrypt_mode {
            encrypt(&text, &key, self.use_passphrase)
        } else {
            decrypt(&text, &key, self.use_passphrase)
        };
        match result {
            Ok(value) => {
                self.error = None;
                self.output
                    .update(cx, |state, cx| state.set_value(value, window, cx));
            }
            Err(message) => {
                // 口令/密钥不匹配与一般失败分开提示（Tauri `error_key_mismatch`）。
                let key_mismatch = message.contains("key mismatch")
                    || message.contains("decryption failed")
                    || message.contains("invalid key");
                self.error = Some(if key_mismatch {
                    i18n::t(i18n::current(), "tools.aes_crypto.error_key_mismatch").to_string()
                } else {
                    i18n::t_with(
                        i18n::current(),
                        "tools.aes_crypto.error_generic",
                        &[("message", &message)],
                    )
                });
                self.output
                    .update(cx, |state, cx| state.set_value("", window, cx));
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let direction = TabBar::new("aes-direction")
            .small()
            .segmented()
            .selected_index(usize::from(!self.encrypt_mode))
            .on_click(cx.listener(move |this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.aes_mut() {
                    view.encrypt_mode = *index == 0;
                    let (input_hint, output_hint) = if view.encrypt_mode {
                        (
                            "tools.aes_crypto.plaintext_placeholder",
                            "tools.aes_crypto.ciphertext_output",
                        )
                    } else {
                        (
                            "tools.aes_crypto.ciphertext_placeholder",
                            "tools.aes_crypto.plaintext_output",
                        )
                    };
                    view.input.update(cx, |state, cx| {
                        state.set_placeholder(i18n::t(lang, input_hint), window, cx);
                    });
                    view.output.update(cx, |state, cx| {
                        state.set_placeholder(i18n::t(lang, output_hint), window, cx);
                    });
                    view.run(window, cx);
                }
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.aes_crypto.mode_encrypt")))
            .child(Tab::new().label(i18n::t(lang, "tools.aes_crypto.mode_decrypt")));
        let key_source = TabBar::new("aes-key-source")
            .small()
            .segmented()
            .selected_index(usize::from(!self.use_passphrase))
            .on_click(cx.listener(move |this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.aes_mut() {
                    view.use_passphrase = *index == 0;
                    let hint = if view.use_passphrase {
                        "tools.aes_crypto.passphrase_hint"
                    } else {
                        "tools.aes_crypto.raw_key_hint"
                    };
                    view.key.update(cx, |state, cx| {
                        state.set_placeholder(i18n::t(lang, hint), window, cx);
                    });
                    view.run(window, cx);
                }
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.aes_crypto.key_source_passphrase")))
            .child(Tab::new().label(i18n::t(lang, "tools.aes_crypto.key_source_raw")));

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.aes_crypto.label_direction"),
                None,
                direction.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.aes_crypto.label_key_source"),
                None,
                key_source.into_any_element(),
                cx,
            ),
            config::config_row(
                if self.use_passphrase {
                    i18n::t(lang, "tools.aes_crypto.passphrase")
                } else {
                    i18n::t(lang, "tools.aes_crypto.raw_key")
                },
                Some(if self.use_passphrase {
                    i18n::t(lang, "tools.aes_crypto.passphrase_hint")
                } else {
                    i18n::t(lang, "tools.aes_crypto.raw_key_hint")
                }),
                Input::new(&self.key).small().w(px(320.)).into_any_element(),
                cx,
            ),
        ];

        let input_header = config::pane_header(
            if self.encrypt_mode {
                i18n::t(lang, "tools.aes_crypto.plaintext")
            } else {
                i18n::t(lang, "tools.aes_crypto.ciphertext_input")
            }
            .to_string(),
            Vec::new(),
            theme.border,
            theme.popover,
        );
        let input_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(input_header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(&self.input, false, 2, cx)),
            );

        let mut actions = vec![
            config::header_action_disabled("aes-run", if self.encrypt_mode {
                    i18n::t(lang, "tools.aes_crypto.mode_encrypt")
                } else {
                    i18n::t(lang, "tools.aes_crypto.mode_decrypt")
                }, Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.aes_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("aes-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.aes_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) = config::send_to_menu("aes-send", &output_text, "aes_crypto", cx) {
            actions.push(send);
        }
        let output_header = config::pane_header(
            if self.encrypt_mode {
                i18n::t(lang, "tools.aes_crypto.ciphertext_output")
            } else {
                i18n::t(lang, "tools.aes_crypto.plaintext_output")
            }
            .to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let output_body = self.error.as_ref().map_or_else(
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
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(output_body);

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("aes-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(input_pane),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(output_pane),
            );

        div()
            .id("aes-crypto")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.aes_crypto.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
