//! HMAC 计算（M3）：算法/输出编码可选，左右分栏输入与结果。

use gpui::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AnyWindowHandle, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    Styled, Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::hmac::{Algorithm, Encoding, compute};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct HmacView {
    algorithm: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    encoding: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    secret: gpui::Entity<InputState>,
    message: gpui::Entity<TextareaState>,
    output: gpui::Entity<TextareaState>,
    window_handle: AnyWindowHandle,
    subscriptions: Vec<Subscription>,
}

impl HmacView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let window_handle = window.window_handle();
        let algorithm = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["SHA-1", "SHA-224", "SHA-256", "SHA-384", "SHA-512"]),
                Some(IndexPath::default().row(2)),
                window,
                cx,
            )
        });
        let encoding = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["hex", "base64", "base64url"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let secret = cx.new(|cx| InputState::new(window, cx).masked(true));
        let message = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.hmac_generator.message_placeholder"))
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.hmac_generator.output_title"))
        });
        let mut view = Self {
            algorithm,
            encoding,
            secret,
            message,
            output,
            window_handle,
            subscriptions: Vec::new(),
        };
        // 消息 / 密钥 / 算法 / 编码任一变化立即重算（Tauri 的 effect 依赖四项）。
        let message_sub = cx.subscribe(&view.message, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.hmac_mut()
            {
                view.schedule_recompute(cx);
            }
        });
        let secret_sub = cx.subscribe(&view.secret, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.hmac_mut()
            {
                view.schedule_recompute(cx);
            }
        });
        let algorithm_sub = cx.subscribe(
            &view.algorithm,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.hmac_mut() {
                    view.schedule_recompute(cx);
                }
            },
        );
        let encoding_sub = cx.subscribe(
            &view.encoding,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.hmac_mut() {
                    view.schedule_recompute(cx);
                }
            },
        );
        view.subscriptions = vec![message_sub, secret_sub, algorithm_sub, encoding_sub];
        view
    }

    /// 输入变化后立即重算；订阅回调没有 Window，借窗口句柄异步补一拍。
    fn schedule_recompute(&self, cx: &Context<ToolView>) {
        let handle = self.window_handle;
        cx.spawn(async move |this, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.hmac_mut() {
                        view.run(window, cx);
                    }
                });
            });
        })
        .detach();
    }

    fn selected_algorithm(&self, cx: &gpui::App) -> Algorithm {
        match self.algorithm.read(cx).selected_value().copied() {
            Some("SHA-1") => Algorithm::Sha1,
            Some("SHA-224") => Algorithm::Sha224,
            Some("SHA-384") => Algorithm::Sha384,
            Some("SHA-512") => Algorithm::Sha512,
            _ => Algorithm::Sha256,
        }
    }

    fn selected_encoding(&self, cx: &gpui::App) -> Encoding {
        match self.encoding.read(cx).selected_value().copied() {
            Some("base64") => Encoding::Base64,
            Some("base64url") => Encoding::Base64Url,
            _ => Encoding::Hex,
        }
    }

    /// 全局 Ctrl+L：清空消息、密钥与结果。
    pub fn shortcut_clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.message
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.secret
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    /// 全局 Ctrl+Shift+C：复制结果。
    pub fn shortcut_copy_output(&self, cx: &Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    pub fn run(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let message = self.message.read(cx).value().to_string();
        let secret = self.secret.read(cx).value().to_string();
        if message.is_empty() || secret.is_empty() {
            // 输入不全时不计算，结果视为不存在（Tauri 的 ready 门禁）。
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        let value = compute(
            &message,
            &secret,
            self.selected_algorithm(cx),
            self.selected_encoding(cx),
        );
        self.output
            .update(cx, |state, cx| state.set_value(value, window, cx));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.hmac_generator.secret"),
                Some(i18n::t(lang, "tools.hmac_generator.privacy_hint")),
                Input::new(&self.secret)
                    .small()
                    .w(px(240.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.hmac_generator.algorithm"),
                None,
                Select::new(&self.algorithm)
                    .small()
                    .w(px(128.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.hmac_generator.encoding"),
                None,
                Select::new(&self.encoding)
                    .small()
                    .w(px(128.))
                    .into_any_element(),
                cx,
            ),
        ];

        let message_header = config::pane_header(
            i18n::t(lang, "tools.hmac_generator.message").to_string(),
            Vec::new(),
            theme.border,
            theme.popover,
        );
        let message_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(message_header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(&self.message, false, 2, cx)),
            );

        let mut actions = vec![config::header_action(
            "hmac-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.hmac_mut() {
                    let value = view.output.read(cx).value().to_string();
                    if !value.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                    }
                }
            }),
        )];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) = config::send_to_menu("hmac-send", &output_text, "hmac_generator", cx) {
            actions.push(send);
        }
        let output_header = config::pane_header(
            i18n::t(lang, "tools.hmac_generator.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(&self.output, true, 2, cx)),
            );

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("hmac-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(message_pane),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(output_pane),
            );

        div()
            .id("hmac-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.hmac_generator.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
