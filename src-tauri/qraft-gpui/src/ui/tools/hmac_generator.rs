//! HMAC 计算（M3）：算法/输出编码可选，左右分栏输入与结果。

use gpui::component::input::{Input, InputState, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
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
}

impl HmacView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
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
        Self {
            algorithm,
            encoding,
            secret,
            message,
            output,
        }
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

    pub fn run(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let message = self.message.read(cx).value().to_string();
        let secret = self.secret.read(cx).value().to_string();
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
            config::config_row(
                i18n::t(lang, "tools.hmac_generator.secret"),
                None,
                Input::new(&self.secret)
                    .small()
                    .w(px(240.))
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

        let mut actions = vec![
            config::header_action_disabled("hmac-run", i18n::t(lang, "tools.hmac_generator.compute"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.hmac_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("hmac-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.hmac_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("hmac-send", &output_text, "hmac_generator", cx)
        {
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
