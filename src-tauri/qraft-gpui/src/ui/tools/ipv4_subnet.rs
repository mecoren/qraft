//! IPv4 子网计算器（M3）：CIDR/点分掩码解析与结果表。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::ipv4::{class_key, parse_cidr, scope_key, to_binary, to_ip};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct Ipv4SubnetView {
    input: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
    error: Option<String>,
}

impl Ipv4SubnetView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.ipv4_subnet_calculator.cidr_hint"))
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.ipv4_subnet_calculator.section_hint"))
        });
        Self {
            input,
            output,
            error: None,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        self.error = None;
        match parse_cidr(&text) {
            Some(info) => {
                let lang = Lang::ZhCn;
                let mut lines = Vec::new();
                let mut push = |key: &str, value: String| {
                    lines.push(format!("{}: {value}", i18n::t(lang, key)));
                };
                push(
                    "tools.ipv4_subnet_calculator.network_address",
                    format!("{}/{}", to_ip(info.network), info.prefix),
                );
                push("tools.ipv4_subnet_calculator.netmask", to_ip(info.netmask));
                push(
                    "tools.ipv4_subnet_calculator.wildcard_mask",
                    to_ip(info.wildcard),
                );
                push(
                    "tools.ipv4_subnet_calculator.broadcast_address",
                    to_ip(info.broadcast),
                );
                push(
                    "tools.ipv4_subnet_calculator.first_host",
                    to_ip(info.first_host),
                );
                push(
                    "tools.ipv4_subnet_calculator.last_host",
                    to_ip(info.last_host),
                );
                push(
                    "tools.ipv4_subnet_calculator.total_addresses",
                    info.total_addrs.to_string(),
                );
                push(
                    "tools.ipv4_subnet_calculator.usable_hosts",
                    info.usable_hosts.to_string(),
                );
                push(
                    "tools.ipv4_subnet_calculator.prefix_length",
                    format!("/{}", info.prefix),
                );
                push(
                    "tools.ipv4_subnet_calculator.host_bits",
                    (32 - info.prefix).to_string(),
                );
                push(
                    "tools.ipv4_subnet_calculator.ip_class",
                    i18n::t(lang, class_key(info.ip)).to_string(),
                );
                push(
                    "tools.ipv4_subnet_calculator.ip_scope",
                    i18n::t(lang, scope_key(info.ip)).to_string(),
                );
                push("tools.ipv4_subnet_calculator.binary_ip", to_binary(info.ip));
                push(
                    "tools.ipv4_subnet_calculator.binary_mask",
                    to_binary(info.netmask),
                );
                self.output.update(cx, |state, cx| {
                    state.set_value(lines.join("\n"), window, cx);
                });
            }
            None => {
                self.error = Some(
                    i18n::t(Lang::ZhCn, "tools.ipv4_subnet_calculator.parse_error").to_string(),
                );
            }
        }
        cx.notify();
    }

    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![config::config_row(
            i18n::t(lang, "tools.ipv4_subnet_calculator.section_hint"),
            None,
            Input::new(&self.input)
                .small()
                .w(px(320.))
                .into_any_element(),
            cx,
        )];
        let actions = vec![
            Button::new("ipv4-run")
                .small()
                .primary()
                .label(i18n::t(
                    lang,
                    "tools.ipv4_subnet_calculator.network_address",
                ))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.ipv4_mut() {
                        view.run(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("ipv4-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.ipv4_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let header = config::pane_header(
            i18n::t(lang, "tools.ipv4_subnet_calculator.network_address").to_string(),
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
            .id("ipv4-subnet-calculator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.ipv4_subnet_calculator.section_hint"),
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
