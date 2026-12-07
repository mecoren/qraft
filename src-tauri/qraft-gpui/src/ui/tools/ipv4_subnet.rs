//! IPv4 子网计算器：CIDR / 点分掩码解析、结果表与子网划分预览。
//! 行为对齐 Tauri `Ipv4SubnetCalculator.tsx`：前缀选择即时重算，最多展示 8 个子网。

use gpui::component::input::{Input, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::ipv4::{class_key, parse_cidr, scope_key, to_binary, to_ip};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct Ipv4SubnetView {
    input: gpui::Entity<InputState>,
    split_prefix: gpui::Entity<SelectState<SearchableVec<String>>>,
    lines: Vec<String>,
    error: Option<String>,
    #[allow(dead_code)] // 持有订阅，Drop 时取消
    split_sub: Option<Subscription>,
}

impl Ipv4SubnetView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.ipv4_subnet_calculator.cidr_hint"))
        });
        let split_prefix = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(
                    (8..=32)
                        .map(|value| value.to_string())
                        .collect::<Vec<String>>(),
                ),
                Some(IndexPath::default().row(8)),
                window,
                cx,
            )
        });
        let mut view = Self {
            input,
            split_prefix,
            lines: Vec::new(),
            error: None,
            split_sub: None,
        };
        view.split_sub = Some(cx.subscribe(
            &view.split_prefix,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<String>>, cx| {
                if let Some(view) = this.ipv4_mut() {
                    view.run(cx);
                }
                cx.notify();
            },
        ));
        view
    }

    #[allow(clippy::too_many_lines)] // 结果表 + 子网划分单一流程
    pub fn run(&mut self, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        self.error = None;
        if text.trim().is_empty() {
            self.lines.clear();
            cx.notify();
            return;
        }
        let Some(info) = parse_cidr(&text) else {
            self.lines.clear();
            self.error = Some(
                i18n::t(i18n::current(), "tools.ipv4_subnet_calculator.parse_error").to_string(),
            );
            cx.notify();
            return;
        };

        let lang = i18n::current();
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

        // 子网划分：前缀必须大于基础前缀；最多展示 8 个子网（与 Tauri 一致）。
        let selected = self
            .split_prefix
            .read(cx)
            .selected_value()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or_else(|| u32::from(info.prefix) + 1);
        if selected > u32::from(info.prefix) && selected <= 32 {
            let step = 1_u32 << (32 - selected);
            let total = 1_u32 << (selected - u32::from(info.prefix));
            let usable = if selected >= 31 { step } else { step - 2 };
            lines.push(String::new());
            lines.push(format!(
                "{} /{}",
                i18n::t(lang, "tools.ipv4_subnet_calculator.split_title"),
                selected
            ));
            lines.push(format!(
                "{}: {total}    {}: {usable}",
                i18n::t(lang, "tools.ipv4_subnet_calculator.split_subnet_count"),
                i18n::t(lang, "tools.ipv4_subnet_calculator.split_hosts_per_subnet")
            ));
            for index in 0..total.min(8) {
                let network = info.network + index * step;
                let broadcast = network + step - 1;
                let (first, last) = if selected >= 31 {
                    (network, broadcast)
                } else {
                    (network + 1, broadcast - 1)
                };
                lines.push(format!(
                    "{}/{selected}    {} - {}",
                    to_ip(network),
                    to_ip(first),
                    to_ip(last)
                ));
            }
        }

        self.lines = lines;
        cx.notify();
    }

    #[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                "CIDR",
                Some(i18n::t(lang, "tools.ipv4_subnet_calculator.cidr_hint")),
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(Input::new(&self.input).small().w(px(240.)))
                    .child(config::header_action_disabled(
                        "ipv4-run",
                        i18n::t(lang, "tools.ipv4_subnet_calculator.parse"),
                        Some("play"),
                        false,
                        cx,
                        cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.ipv4_mut() {
                                view.run(cx);
                            }
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.ipv4_subnet_calculator.caption_split"),
                Some(i18n::t(lang, "tools.ipv4_subnet_calculator.split_new_prefix")),
                Select::new(&self.split_prefix)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
        ];

        let output_text = self.lines.join("\n");
        let actions = vec![config::header_action(
            "ipv4-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(move |_: &mut ToolView, _, _, cx| {
                if !output_text.is_empty() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(output_text.clone()));
                }
            }),
        )];
        let header = config::pane_header(
            i18n::t(lang, "tools.ipv4_subnet_calculator.network_address").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let body: AnyElement = if let Some(error) = self.error.as_ref() {
            config::error_banner(error, cx)
        } else if self.lines.is_empty() {
            config::empty_hint(
                i18n::t(lang, "tools.ipv4_subnet_calculator.cidr_hint"),
                cx,
            )
        } else {
            div()
                .id("ipv4-output")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(12.))
                .gap(px(2.))
                .children(self.lines.iter().enumerate().map(|(index, line)| {
                    let highlight = line.contains(':') && !line.starts_with(char::is_whitespace);
                    let copy_line = line.clone();
                    div()
                        .id(gpui::SharedString::from(format!("ipv4-line-{index}")))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(12.))
                        .text_color(if highlight {
                            theme.foreground
                        } else {
                            theme.muted_foreground
                        })
                        .child(line.clone())
                        .children((!line.is_empty()).then(|| {
                            div()
                                .id(gpui::SharedString::from(format!("ipv4-copy-{index}")))
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(18.))
                                .rounded(px(4.))
                                .cursor_pointer()
                                .hover(move |style| style.bg(theme.secondary))
                                .on_click(cx.listener(move |_: &mut ToolView, _, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        copy_line.clone(),
                                    ));
                                }))
                                .child(
                                    Icon::empty()
                                        .path(crate::ui::icon_path("copy"))
                                        .size(px(11.))
                                        .text_color(theme.muted_foreground),
                                )
                        }))
                }))
                .into_any_element()
        };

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
