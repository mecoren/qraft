//! IPv4 子网计算器：CIDR / 点分掩码解析、结果表与子网划分预览。
//! 行为对齐 Tauri `Ipv4SubnetCalculator.tsx`：CIDR 输入即时重算，子网前缀
//! 选项按基础前缀动态生成（排除自身，/32 不可划分），最多展示 8 个子网。

use gpui::component::input::{Input, InputEvent, InputState};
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

/// 子网划分预览最多展示的子网数（与 Tauri `splitSubnet` 的 limit 一致）。
const SPLIT_PREVIEW_LIMIT: u32 = 8;

pub struct Ipv4SubnetView {
    input: gpui::Entity<InputState>,
    split_prefix: gpui::Entity<SelectState<SearchableVec<String>>>,
    /// 当前 CIDR 的基础前缀；`None` 表示输入为空或不可解析。
    info_prefix: Option<u8>,
    lines: Vec<String>,
    error: Option<String>,
    subs: Vec<Subscription>,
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
                    (1..=32)
                        .map(|value| format!("/{value}"))
                        .collect::<Vec<String>>(),
                ),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });

        let mut view = Self {
            input,
            split_prefix,
            info_prefix: None,
            lines: Vec::new(),
            error: None,
            subs: Vec::new(),
        };
        let input_sub = cx.subscribe_in(
            &view.input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.ipv4_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let split_sub = cx.subscribe_in(
            &view.split_prefix,
            window,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<String>>, window, cx| {
                if let Some(view) = this.ipv4_mut() {
                    view.run(window, cx);
                }
            },
        );
        view.subs = vec![input_sub, split_sub];
        view
    }

    /// 按基础前缀重建子网划分下拉项：仅保留更大的前缀；用户已选值仍可用时保留。
    fn sync_split_options(
        &mut self,
        base_prefix: u8,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.info_prefix == Some(base_prefix) {
            return;
        }
        self.info_prefix = Some(base_prefix);
        if base_prefix >= 32 {
            return;
        }
        let items: Vec<String> = ((u32::from(base_prefix) + 1)..=32)
            .map(|value| format!("/{value}"))
            .collect();
        let previous = self.split_prefix.read(cx).selected_value().cloned();
        let selected = previous
            .filter(|value| items.contains(value))
            .unwrap_or_else(|| items[0].clone());
        self.split_prefix.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(items), window, cx);
            state.set_selected_value(&selected, window, cx);
        });
    }

    /// 全局 Ctrl+L：清空 CIDR 输入并重算（结果随输入清空）。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.run(window, cx);
    }

    /// 全局 Ctrl+Shift+C：复制结果行（`Key: Value` 每行一条）。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.lines.join("\n");
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    #[allow(clippy::too_many_lines)] // 结果表 + 子网划分单一流程
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        self.error = None;
        if text.trim().is_empty() {
            self.lines.clear();
            self.info_prefix = None;
            cx.notify();
            return;
        }
        let Some(info) = parse_cidr(&text) else {
            self.lines.clear();
            self.info_prefix = None;
            self.error = Some(
                i18n::t(i18n::current(), "tools.ipv4_subnet_calculator.parse_error").to_string(),
            );
            cx.notify();
            return;
        };

        self.sync_split_options(info.prefix, window, cx);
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
            format_thousands(info.total_addrs),
        );
        push(
            "tools.ipv4_subnet_calculator.usable_hosts",
            format_thousands(info.usable_hosts),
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

        // 子网划分：新前缀必须大于基础前缀；最多展示 8 个子网（与 Tauri 一致）。
        let selected = self
            .split_prefix
            .read(cx)
            .selected_value()
            .and_then(|value| value.trim_start_matches('/').parse::<u32>().ok())
            .unwrap_or_else(|| u32::from(info.prefix) + 1);
        if selected > u32::from(info.prefix) && selected <= 32 {
            let step = 1_u32 << (32 - selected);
            let total = 1_u64 << (selected - u32::from(info.prefix));
            let usable = if selected >= 31 {
                u64::from(step)
            } else {
                u64::from(step.saturating_sub(2))
            };
            lines.push(String::new());
            lines.push(format!(
                "{} /{}",
                i18n::t(lang, "tools.ipv4_subnet_calculator.split_title"),
                selected
            ));
            lines.push(format!(
                "{}: {}    {}: {}",
                i18n::t(lang, "tools.ipv4_subnet_calculator.split_subnet_count"),
                format_thousands(total),
                i18n::t(lang, "tools.ipv4_subnet_calculator.split_hosts_per_subnet"),
                format_thousands(usable)
            ));
            let shown = total.min(u64::from(SPLIT_PREVIEW_LIMIT));
            if total > shown {
                lines.push(
                    i18n::t_with(
                        lang,
                        "tools.ipv4_subnet_calculator.split_limit_note",
                        &[("count", &shown.to_string())],
                    ),
                );
            }
            for index in 0..shown {
                let index = u32::try_from(index).unwrap_or(0);
                let network = info.network.wrapping_add(index.wrapping_mul(step));
                let broadcast = network.wrapping_add(step - 1);
                let (first, last) = if selected >= 31 {
                    (network, broadcast)
                } else {
                    (network.wrapping_add(1), broadcast.wrapping_sub(1))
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
        let split_hint = if self.info_prefix == Some(32) {
            Some(i18n::t(
                lang,
                "tools.ipv4_subnet_calculator.split_unavailable",
            ))
        } else {
            None
        };
        let split_control: AnyElement = if self.info_prefix.is_some_and(|prefix| prefix < 32) {
            Select::new(&self.split_prefix)
                .small()
                .w(px(120.))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let rows = vec![
            config::config_row(
                "CIDR",
                Some(i18n::t(lang, "tools.ipv4_subnet_calculator.cidr_hint")),
                Input::new(&self.input)
                    .small()
                    .w(px(240.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.ipv4_subnet_calculator.caption_split"),
                split_hint,
                split_control,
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
                    crate::ui::toast_bus::copy(output_text.clone(), cx);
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
            config::empty_hint(i18n::t(lang, "tools.ipv4_subnet_calculator.cidr_hint"), cx)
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
                    // Tauri 的每行 CopyAction 只复制值，不复制标签。
                    let copy_line = line
                        .split_once(": ")
                        .map_or_else(|| line.clone(), |(_, value)| value.to_string());
                    div()
                        .id(gpui::SharedString::from(format!("ipv4-line-{index}")))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(12.0 / 15.0))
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
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(move |style| style.bg(theme.accent))
                                .on_click(cx.listener(move |_: &mut ToolView, _, _, cx| {
                                    crate::ui::toast_bus::copy(copy_line.clone(), cx);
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

/// 千分位格式化（Tauri 侧经 `Intl.NumberFormat('en-US')` 展示）。
fn format_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(ch);
    }
    output
}
