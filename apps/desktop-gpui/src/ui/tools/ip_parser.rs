//! IP 解析（GPUI 视图）：IPv4 / IPv6 与 CIDR，离线计算为主。
//!
//! IPv4 复用 `logic::ipv4` 的点分十进制解析与格式化；IPv6 用标准库
//! `Ipv6Addr`（RFC 5952 压缩形式现成可用），作用域分类按 Tauri 版同序匹配。
//! 归属地经 `qraft-runtime` 的域名白名单在线查询（ip-api.com），失败或离线
//! 时只显示离线说明，不影响解析主路径。

use std::net::Ipv6Addr;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use gpui::prelude::FluentBuilder as _;
use qraft_runtime::net::ip_lookup::{self, IpGeoData};

use crate::i18n::{self, Lang};
use crate::logic::ipv4::{class_key, parse_ipv4, to_binary, to_ip};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// IPv4 解析结果（展示字段已格式化）。
struct V4Info {
    ip: String,
    int_value: u32,
    hex: String,
    binary: String,
    cidr: String,
    prefix: u16,
    netmask: String,
    wildcard: String,
    network: String,
    broadcast: Option<String>,
    first_host: String,
    last_host: String,
    usable_hosts: u64,
    total_addresses: u64,
    ptr: String,
    class_key: &'static str,
    scope_key: &'static str,
}

/// IPv6 解析结果。
struct V6Info {
    ip: String,
    full: String,
    cidr: String,
    prefix: u16,
    network: String,
    last_address: String,
    total_addresses: String,
    ptr: String,
    mapped_ipv4: Option<String>,
    scope_key: &'static str,
}

enum IpAnalysis {
    V4(V4Info),
    V6(V6Info),
}

impl IpAnalysis {
    const fn version(&self) -> u8 {
        match self {
            Self::V4(_) => 4,
            Self::V6(_) => 6,
        }
    }

    fn display_ip(&self) -> &str {
        match self {
            Self::V4(info) => &info.ip,
            Self::V6(info) => &info.ip,
        }
    }

    const fn scope_key(&self) -> &'static str {
        match self {
            Self::V4(info) => info.scope_key,
            Self::V6(info) => info.scope_key,
        }
    }
}

/// 解析失败：i18n 键 + 可选 `{{value}}` 插值。
#[derive(Debug)]
struct ParseError {
    key: &'static str,
    value: Option<String>,
}

impl ParseError {
    const fn new(key: &'static str) -> Self {
        Self { key, value: None }
    }

    fn with_value(key: &'static str, value: impl Into<String>) -> Self {
        Self {
            key,
            value: Some(value.into()),
        }
    }
}

/// 归属地查询状态（手动触发，不自动出网）。
enum GeoState {
    Idle,
    Loading,
    Ready(Box<IpGeoData>),
    Error(String),
}

pub struct IpParserView {
    input: gpui::Entity<InputState>,
    result: Option<IpAnalysis>,
    error: Option<ParseError>,
    geo: GeoState,
    geo_task: Option<Task<()>>,
    _input_sub: Subscription,
}

impl IpParserView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.ip_parser.input_placeholder"))
        });
        // 输入即解析（与原 Tauri 的 useDeferredValue 体验一致）。
        let input_sub = cx.subscribe(&input, |this: &mut ToolView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(view) = this.ip_parser_mut() {
                    view.parse(cx);
                }
                cx.notify();
            }
        });
        Self {
            input,
            result: None,
            error: None,
            geo: GeoState::Idle,
            geo_task: None,
            _input_sub: input_sub,
        }
    }

    /// 查询归属地：输入为空时查本机公网 IP；网络调用在后台线程执行。
    fn query_geo(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        if matches!(self.geo, GeoState::Loading) {
            return;
        }
        let raw = self.input.read(cx).value().to_string();
        let ip = raw
            .trim()
            .split('/')
            .next()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        self.geo = GeoState::Loading;
        cx.notify();
        let executor = cx.background_executor().clone();
        self.geo_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = executor
                .spawn(async move { ip_lookup::lookup(ip.as_deref()) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                if let Some(view) = this.ip_parser_mut() {
                    view.geo_task = None;
                    view.geo = match result {
                        Ok(data) => GeoState::Ready(Box::new(data)),
                        Err(message) => GeoState::Error(message),
                    };
                }
                cx.notify();
            });
        }));
    }

    fn parse(&mut self, cx: &App) {
        let text = self.input.read(cx).value().to_string();
        match analyze_ip(&text) {
            Ok(analysis) => {
                self.result = Some(analysis);
                self.error = None;
            }
            Err(error) => {
                self.result = None;
                self.error = Some(error);
            }
        }
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let input_text = self.input.read(cx).value().to_string();

        let config_rows = vec![config::config_row(
            i18n::t(lang, "tools.ip_parser.input_aria"),
            Some(i18n::t(lang, "tools.ip_parser.input_hint")),
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(Input::new(&self.input).small().w(px(320.)))
                .child(config::header_action_disabled(
                    "ip-copy-input",
                    i18n::t(lang, "chrome.copy"),
                    Some("copy"),
                    input_text.trim().is_empty(),
                    cx,
                    cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.ip_parser_mut() {
                            let value = view.input.read(cx).value().trim().to_string();
                            if !value.is_empty() {
                                crate::ui::toast_bus::copy(value, cx);
                            }
                        }
                    }),
                ))
                .into_any_element(),
            cx,
        )];

        let mut content = div()
            .id("ip-parser-content")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(8.))
            .p(px(12.));

        if input_text.trim().is_empty() {
            content = content.child(config::empty_hint(
                i18n::t(lang, "tools.ip_parser.empty_state"),
                cx,
            ));
        } else if let Some(error) = self.error.as_ref() {
            let message = error.value.as_ref().map_or_else(
                || i18n::t(lang, error.key).to_string(),
                |value| i18n::t_with(lang, error.key, &[("value", value.as_str())]),
            );
            content = content.child(config::error_banner(&message, cx));
        } else if let Some(analysis) = self.result.as_ref() {
            let fields = analysis_fields(analysis, lang);
            content = content
                .child(summary_card(analysis, lang, cx))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(i18n::t(lang, "tools.ip_parser.info_section_aria")),
                )
                .children(
                    fields
                        .into_iter()
                        .map(|(label, value)| field_row(&label, &value, cx)),
                )
                .child(
                    div()
                        .pt(px(4.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.ip_parser.offline_note")),
                );
        }

        let content = content.child(self.geo_section(lang, cx));

        div()
            .id("ip-parser")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section("", config_rows, cx))
            .child(content)
            .into_any_element()
    }

    /// 归属地与运营商：手动查询按钮 + 加载/错误态 + 结果卡片网格。
    #[allow(clippy::too_many_lines)] // 单一视图树
    fn geo_section(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let loading = matches!(self.geo, GeoState::Loading);
        let button = Button::new("ip-geo-query")
            .small()
            .secondary()
            .disabled(loading)
            .label(if loading {
                i18n::t(lang, "tools.ip_parser.geo_querying")
            } else {
                i18n::t(lang, "tools.ip_parser.geo_query_btn")
            })
            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.ip_parser_mut() {
                    view.query_geo(window, cx);
                }
            }));

        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(i18n::t(lang, "tools.ip_parser.geo_heading")),
                            )
                            .child(
                                div()
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .text_color(theme.muted_foreground)
                                    .child(i18n::t(lang, "tools.ip_parser.geo_hint")),
                            ),
                    )
                    .child(button),
            );

        match &self.geo {
            GeoState::Idle | GeoState::Loading => {}
            GeoState::Error(message) => {
                section = section.child(config::error_banner(message, cx));
            }
            GeoState::Ready(data) => {
                let unavailable = i18n::t(lang, "tools.ip_parser.unavailable").to_string();
                let country = data.country.clone().unwrap_or_else(|| unavailable.clone());
                let region = data.region.clone().unwrap_or_else(|| unavailable.clone());
                let city = data.city.clone().unwrap_or_else(|| unavailable.clone());
                let org = data.org_isp.clone().unwrap_or_else(|| unavailable.clone());
                let asn = data
                    .asn_number
                    .map_or_else(|| unavailable.clone(), |number| number.to_string());
                let timezone = data
                    .timezone_display
                    .clone()
                    .unwrap_or_else(|| unavailable.clone());
                let postal = data
                    .postal_code
                    .clone()
                    .unwrap_or_else(|| unavailable.clone());
                let cards = vec![
                    geo_card(
                        "country",
                        "Country",
                        country_badge_value(data.as_ref(), country.clone(), cx),
                        country,
                        cx,
                    ),
                    geo_card("region", "Region", plain_value(&region, cx), region, cx),
                    geo_card("city", "City", plain_value(&city, cx), city, cx),
                    geo_card("org", "Org&ISP", plain_value(&org, cx), org, cx),
                    geo_card(
                        "network",
                        "Network Type",
                        plain_value(&data.network_type, cx),
                        data.network_type.clone(),
                        cx,
                    ),
                    geo_card("asn", "ASN", plain_value(&asn, cx), asn, cx),
                    geo_card(
                        "timezone",
                        "Time Zone",
                        plain_value(&timezone, cx),
                        timezone,
                        cx,
                    ),
                    geo_card(
                        "postal",
                        "Postal Code",
                        plain_value(&postal, cx),
                        postal,
                        cx,
                    ),
                ];
                section = section.child(div().flex().flex_wrap().gap(px(8.)).children(cards));
            }
        }
        section.into_any_element()
    }
}

/// 国籍卡片值：国家码徽标 + 国家名（无国旗图片，避免额外出网与解码）。
fn country_badge_value(data: &IpGeoData, country: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let mut row = div().flex().items_center().gap(px(6.));
    if let Some(code) = data.country_code.as_ref() {
        row = row.child(
            div()
                .rounded(px(6.))
                .bg(theme.muted)
                .px(px(4.))
                .py(px(1.))
                .font_family(theme.mono_font_family.clone())
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(code.to_uppercase()),
        );
    }
    row.child(country).into_any_element()
}

/// 地理卡片普通值。
fn plain_value(value: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(gpui::rems(1.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.foreground)
        .child(value.to_string())
        .into_any_element()
}

/// 单张地理卡片：标签 + 复制动作 + 值。
fn geo_card(
    id: &'static str,
    label: &'static str,
    value: AnyElement,
    copy_text: String,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    div()
        .id(gpui::SharedString::from(format!("ip-geo-card-{id}")))
        .min_w(px(200.))
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .px(px(12.))
        .py(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.primary)
                        .child(label),
                )
                .child(
                    div()
                        .id(gpui::SharedString::from(format!("ip-geo-copy-{id}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(move |style| style.bg(theme.accent))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            crate::ui::toast_bus::copy(copy_text.clone(), cx);
                        }))
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path("copy"))
                                .size(px(12.))
                                .text_color(muted),
                        ),
                ),
        )
        .child(value)
        .into_any_element()
}

/// 摘要卡：大号 IP + 版本与作用域徽标。
fn summary_card(analysis: &IpAnalysis, lang: Lang, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .p(px(12.))
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.ip_parser.summary_heading")),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(analysis.display_ip().to_string()),
                )
                .child(badge(
                    format!("IPv{}", analysis.version()),
                    theme.background,
                    theme.muted_foreground,
                    theme.border,
                ))
                .child(badge(
                    i18n::t(lang, analysis.scope_key()),
                    theme.secondary,
                    theme.foreground,
                    theme.border,
                )),
        )
        .into_any_element()
}

fn badge(
    text: impl Into<String>,
    background: gpui::Hsla,
    color: gpui::Hsla,
    border: gpui::Hsla,
) -> AnyElement {
    let text: String = text.into();
    div()
        .rounded_full()
        .border_1()
        .border_color(border)
        .bg(background)
        .px(px(8.))
        .py(px(2.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(color)
        .child(text)
        .into_any_element()
}

/// 结果网格行：96px caption + 等宽值 + 行尾复制。
fn field_row(label: &str, value: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let copy_text = value.to_string();
    let copyable = !value.is_empty() && value != "-";
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            div()
                .w(px(96.))
                .flex_shrink_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .font_family(theme.mono_font_family.clone())
                .child(value.to_string()),
        )
        .when(copyable, |this| {
            this.child(
                div()
                    .id(SharedString::from(format!("ip-copy-{label}")))
                    .role(gpui::Role::Button)
                    .aria_label(format!(
                        "{} {label}",
                        i18n::t(i18n::current(), "chrome.copy")
                    ))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_color(theme.muted_foreground)
                    .hover(move |style| style.text_color(theme.foreground))
                    .on_click(move |_, _, cx| {
                        crate::ui::toast_bus::copy(copy_text.clone(), cx);
                    })
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("copy"))
                            .size(px(12.)),
                    ),
            )
        })
        .into_any_element()
}

/// 展开为「标签（已翻译）+ 值」序列，字段顺序与原 Tauri 版一致。
fn analysis_fields(analysis: &IpAnalysis, lang: Lang) -> Vec<(String, String)> {
    let label = |key: &str| i18n::t(lang, key).to_string();
    match analysis {
        IpAnalysis::V4(info) => {
            let mut fields = vec![
                (label("tools.ip_parser.field_ip"), info.ip.clone()),
                (label("tools.ip_parser.field_netmask"), info.netmask.clone()),
                (
                    label("tools.ip_parser.field_wildcard"),
                    info.wildcard.clone(),
                ),
                (label("tools.ip_parser.field_cidr"), info.cidr.clone()),
                (
                    label("tools.ip_parser.field_prefix_len"),
                    format!("/{}", info.prefix),
                ),
                (label("tools.ip_parser.field_network"), info.network.clone()),
            ];
            if let Some(broadcast) = info.broadcast.as_ref() {
                fields.push((label("tools.ip_parser.field_broadcast"), broadcast.clone()));
            }
            let host_range = if info.first_host == info.last_host {
                info.first_host.clone()
            } else {
                format!("{} - {}", info.first_host, info.last_host)
            };
            fields.push((label("tools.ip_parser.field_host_range"), host_range));
            fields.push((
                label("tools.ip_parser.field_usable_hosts"),
                info.usable_hosts.to_string(),
            ));
            fields.push((
                label("tools.ip_parser.field_total_addresses"),
                info.total_addresses.to_string(),
            ));
            fields.push((label("tools.ip_parser.field_scope"), label(info.scope_key)));
            fields.push((label("tools.ip_parser.field_class"), label(info.class_key)));
            fields.push((
                label("tools.ip_parser.field_int"),
                info.int_value.to_string(),
            ));
            fields.push((label("tools.ip_parser.field_hex"), info.hex.clone()));
            fields.push((label("tools.ip_parser.field_binary"), info.binary.clone()));
            fields.push((label("tools.ip_parser.field_ptr"), info.ptr.clone()));
            fields
        }
        IpAnalysis::V6(info) => {
            let mut fields = vec![
                (label("tools.ip_parser.field_ip"), info.ip.clone()),
                (label("tools.ip_parser.field_full_form"), info.full.clone()),
                (label("tools.ip_parser.field_cidr"), info.cidr.clone()),
                (
                    label("tools.ip_parser.field_prefix_len"),
                    format!("/{}", info.prefix),
                ),
                (
                    label("tools.ip_parser.field_network"),
                    format!("{}/{}", info.network, info.prefix),
                ),
                (
                    label("tools.ip_parser.field_last_address"),
                    info.last_address.clone(),
                ),
                (
                    label("tools.ip_parser.field_total_addresses"),
                    info.total_addresses.clone(),
                ),
            ];
            if let Some(mapped) = info.mapped_ipv4.as_ref() {
                fields.push((label("tools.ip_parser.field_mapped_ipv4"), mapped.clone()));
            }
            fields.push((label("tools.ip_parser.field_scope"), label(info.scope_key)));
            fields.push((label("tools.ip_parser.field_ptr"), info.ptr.clone()));
            fields
        }
    }
}

// ============================================================
// 纯解析逻辑
// ============================================================

/// 解析 IP 或 CIDR；无前缀时 IPv4 按 /32、IPv6 按 /128 处理。
fn analyze_ip(raw: &str) -> Result<IpAnalysis, ParseError> {
    let input = raw.trim();
    if input.is_empty() {
        return Err(ParseError::new("tools.ip_parser.err_empty"));
    }
    let (ip_text, prefix_text) = input
        .rsplit_once('/')
        .map_or((input, None), |(ip, prefix)| {
            (ip.trim(), Some(prefix.trim()))
        });
    if ip_text.is_empty() {
        return Err(ParseError::new("tools.ip_parser.err_missing_ip"));
    }
    let explicit_prefix = match prefix_text {
        Some(text) => {
            if text.is_empty() || text.len() > 3 || !text.chars().all(|ch| ch.is_ascii_digit()) {
                return Err(ParseError::with_value(
                    "tools.ip_parser.err_bad_prefix",
                    text,
                ));
            }
            Some(
                text.parse::<u16>()
                    .map_err(|_| ParseError::with_value("tools.ip_parser.err_bad_prefix", text))?,
            )
        }
        None => None,
    };
    if ip_text.contains(':') {
        analyze_v6(ip_text, explicit_prefix)
    } else {
        analyze_v4(ip_text, explicit_prefix)
    }
}

fn analyze_v4(text: &str, prefix: Option<u16>) -> Result<IpAnalysis, ParseError> {
    let ip = parse_ipv4(text)
        .ok_or_else(|| ParseError::with_value("tools.ip_parser.err_bad_ipv4", text))?;
    let prefix = prefix.unwrap_or(32);
    if prefix > 32 {
        return Err(ParseError::with_value(
            "tools.ip_parser.err_v4_prefix_range",
            prefix.to_string(),
        ));
    }
    let shift = 32 - u32::from(prefix);
    let mask = if prefix == 0 { 0 } else { u32::MAX << shift };
    let network = ip & mask;
    let broadcast = network | !mask;
    let total_addresses = 1_u64 << shift;
    let (usable_hosts, first_host, last_host, broadcast) = match prefix {
        32 => (1, ip, ip, None),
        31 => (2, network, broadcast, None),
        _ => (
            total_addresses - 2,
            network + 1,
            broadcast - 1,
            Some(to_ip(broadcast)),
        ),
    };
    Ok(IpAnalysis::V4(V4Info {
        ip: to_ip(ip),
        int_value: ip,
        hex: format!("0x{ip:08X}"),
        binary: to_binary(ip),
        cidr: format!("{}/{prefix}", to_ip(network)),
        prefix,
        netmask: to_ip(mask),
        wildcard: to_ip(!mask),
        network: to_ip(network),
        broadcast,
        first_host: to_ip(first_host),
        last_host: to_ip(last_host),
        usable_hosts,
        total_addresses,
        ptr: ptr4(ip),
        class_key: class_key(ip),
        scope_key: v4_scope_key(ip),
    }))
}

fn analyze_v6(text: &str, prefix: Option<u16>) -> Result<IpAnalysis, ParseError> {
    let addr = text
        .parse::<Ipv6Addr>()
        .map_err(|_| ParseError::with_value("tools.ip_parser.err_bad_ip", text))?;
    let prefix = prefix.unwrap_or(128);
    if prefix > 128 {
        return Err(ParseError::with_value(
            "tools.ip_parser.err_v6_prefix_range",
            prefix.to_string(),
        ));
    }
    let shift = 128 - u32::from(prefix);
    let value = u128::from(addr);
    let mask = if prefix == 0 { 0 } else { u128::MAX << shift };
    let network = value & mask;
    let last = network | !mask;
    // 2^128 超出 u128，/0 用十进制常量展示总地址数。
    let total_addresses = if prefix == 0 {
        "340282366920938463463374607431768211456".to_string()
    } else {
        (1_u128 << shift).to_string()
    };
    let network_addr = Ipv6Addr::from(network);
    let mapped_ipv4 = if value >> 32 == 0xffff {
        let low = value & 0xffff_ffff;
        Some(format!(
            "{}.{}.{}.{}",
            (low >> 24) & 255,
            (low >> 16) & 255,
            (low >> 8) & 255,
            low & 255
        ))
    } else {
        None
    };
    Ok(IpAnalysis::V6(V6Info {
        ip: addr.to_string(),
        full: full_form(&addr),
        cidr: format!("{network_addr}/{prefix}"),
        prefix,
        network: network_addr.to_string(),
        last_address: Ipv6Addr::from(last).to_string(),
        total_addresses,
        ptr: ptr6(value),
        mapped_ipv4,
        scope_key: v6_scope_key(value),
    }))
}

fn full_form(addr: &Ipv6Addr) -> String {
    addr.segments()
        .iter()
        .map(|segment| format!("{segment:04x}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn ptr4(value: u32) -> String {
    format!(
        "{}.{}.{}.{}.in-addr.arpa",
        value & 255,
        (value >> 8) & 255,
        (value >> 16) & 255,
        (value >> 24) & 255
    )
}

fn ptr6(value: u128) -> String {
    let nibbles = (0..32_u32)
        .map(|index| format!("{:x}", (value >> (index * 4)) & 0xf))
        .collect::<Vec<_>>()
        .join(".");
    format!("{nibbles}.ip6.arpa")
}

/// IPv4 保留地址段（顺序与原 Tauri 版一致，命中即返回）。
fn v4_scope_key(ip: u32) -> &'static str {
    const RANGES: &[(u32, u32, &str)] = &[
        (
            0x0000_0000,
            0x00ff_ffff,
            "tools.ip_parser.scope_this_network",
        ),
        (0x0a00_0000, 0x0aff_ffff, "tools.ip_parser.scope_private"),
        (0x6440_0000, 0x647f_ffff, "tools.ip_parser.scope_cgnat"),
        (0x7f00_0000, 0x7fff_ffff, "tools.ip_parser.scope_loopback"),
        (0xa9fe_0000, 0xa9fe_ffff, "tools.ip_parser.scope_link_local"),
        (0xac10_0000, 0xac1f_ffff, "tools.ip_parser.scope_private"),
        (0xc000_0000, 0xc000_00ff, "tools.ip_parser.scope_ietf"),
        (0xc000_0200, 0xc000_02ff, "tools.ip_parser.scope_test_net1"),
        (
            0xc058_6300,
            0xc058_63ff,
            "tools.ip_parser.scope_6to4_anycast",
        ),
        (0xc0a8_0000, 0xc0a8_ffff, "tools.ip_parser.scope_private"),
        (0xc612_0000, 0xc613_ffff, "tools.ip_parser.scope_benchmark"),
        (0xc633_6400, 0xc633_64ff, "tools.ip_parser.scope_test_net2"),
        (0xcb00_7100, 0xcb00_71ff, "tools.ip_parser.scope_test_net3"),
        (0xe000_0000, 0xefff_ffff, "tools.ip_parser.scope_multicast"),
        (0xf000_0000, 0xffff_ffff, "tools.ip_parser.scope_reserved"),
    ];
    RANGES
        .iter()
        .find(|(low, high, _)| ip >= *low && ip <= *high)
        .map_or("tools.ip_parser.scope_public", |(_, _, key)| key)
}

/// IPv6 作用域分类（顺序与原 Tauri 版一致）。
const fn v6_scope_key(value: u128) -> &'static str {
    if value == 0 {
        return "tools.ip_parser.v6_unspecified";
    }
    if value == 1 {
        return "tools.ip_parser.v6_loopback";
    }
    if value >> 120 == 0xff {
        return "tools.ip_parser.v6_multicast";
    }
    if value >> 32 == 0xffff {
        return "tools.ip_parser.v6_v4mapped";
    }
    if value >> 118 == 0x3fa {
        return "tools.ip_parser.v6_link_local";
    }
    if value >> 121 == 0x7e {
        return "tools.ip_parser.v6_unique_local";
    }
    if value >> 96 == 0x2001_0db8 {
        return "tools.ip_parser.v6_doc";
    }
    if value >> 96 == 0x2001_0000 {
        return "tools.ip_parser.v6_teredo";
    }
    if value >> 112 == 0x2002 {
        return "tools.ip_parser.v6_6to4";
    }
    if value >> 96 == 0x0064_ff9b {
        return "tools.ip_parser.v6_nat64";
    }
    "tools.ip_parser.v6_global"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v4(input: &str) -> V4Info {
        match analyze_ip(input).unwrap() {
            IpAnalysis::V4(info) => info,
            IpAnalysis::V6(_) => panic!("expected IPv4"),
        }
    }

    fn v6(input: &str) -> V6Info {
        match analyze_ip(input).unwrap() {
            IpAnalysis::V6(info) => info,
            IpAnalysis::V4(_) => panic!("expected IPv6"),
        }
    }

    #[test]
    fn parses_private_ipv4_subnet() {
        let info = v4("192.168.1.10/24");
        assert_eq!(info.ip, "192.168.1.10");
        assert_eq!(info.prefix, 24);
        assert_eq!(info.network, "192.168.1.0");
        assert_eq!(info.broadcast.as_deref(), Some("192.168.1.255"));
        assert_eq!(info.first_host, "192.168.1.1");
        assert_eq!(info.last_host, "192.168.1.254");
        assert_eq!(info.usable_hosts, 254);
        assert_eq!(info.total_addresses, 256);
        assert_eq!(info.netmask, "255.255.255.0");
        assert_eq!(info.wildcard, "0.0.0.255");
        assert_eq!(info.cidr, "192.168.1.0/24");
        assert_eq!(info.class_key, "tools.ip_parser.class_c");
        assert_eq!(info.scope_key, "tools.ip_parser.scope_private");
        assert_eq!(info.int_value, 3_232_235_786);
        assert_eq!(info.hex, "0xC0A8010A");
        assert_eq!(info.binary, "11000000.10101000.00000001.00001010");
        assert_eq!(info.ptr, "10.1.168.192.in-addr.arpa");
    }

    #[test]
    fn parses_class_a_slash_8() {
        let info = v4("10.0.0.1/8");
        assert_eq!(info.network, "10.0.0.0");
        assert_eq!(info.broadcast.as_deref(), Some("10.255.255.255"));
        assert_eq!(info.first_host, "10.0.0.1");
        assert_eq!(info.last_host, "10.255.255.254");
        assert_eq!(info.usable_hosts, 16_777_214);
        assert_eq!(info.total_addresses, 16_777_216);
        assert_eq!(info.class_key, "tools.ip_parser.class_a");
        assert_eq!(info.scope_key, "tools.ip_parser.scope_private");
    }

    #[test]
    fn ipv4_single_host_has_no_broadcast() {
        let info = v4("192.168.1.10");
        assert_eq!(info.prefix, 32);
        assert!(info.broadcast.is_none());
        assert_eq!(info.first_host, "192.168.1.10");
        assert_eq!(info.last_host, "192.168.1.10");
        assert_eq!(info.usable_hosts, 1);
        assert_eq!(info.total_addresses, 1);
    }

    #[test]
    fn parses_ipv6_loopback() {
        let info = v6("::1");
        assert_eq!(info.ip, "::1");
        assert_eq!(info.prefix, 128);
        assert_eq!(info.full, "0000:0000:0000:0000:0000:0000:0000:0001");
        assert_eq!(info.cidr, "::1/128");
        assert_eq!(info.network, "::1");
        assert_eq!(info.last_address, "::1");
        assert_eq!(info.total_addresses, "1");
        assert_eq!(info.scope_key, "tools.ip_parser.v6_loopback");
        assert!(info.mapped_ipv4.is_none());
        assert!(info.ptr.starts_with("1.0.0.0."));
    }

    #[test]
    fn parses_ipv6_documentation_address() {
        let info = v6("2001:db8::1");
        assert_eq!(info.ip, "2001:db8::1");
        assert_eq!(info.full, "2001:0db8:0000:0000:0000:0000:0000:0001");
        assert_eq!(info.cidr, "2001:db8::1/128");
        assert_eq!(info.scope_key, "tools.ip_parser.v6_doc");
    }

    #[test]
    fn classifies_ipv6_scopes() {
        assert_eq!(v6("::").scope_key, "tools.ip_parser.v6_unspecified");
        assert_eq!(v6("ff02::1").scope_key, "tools.ip_parser.v6_multicast");
        assert_eq!(v6("fe80::1").scope_key, "tools.ip_parser.v6_link_local");
        assert_eq!(v6("fc00::1").scope_key, "tools.ip_parser.v6_unique_local");
        assert_eq!(v6("2001::1").scope_key, "tools.ip_parser.v6_teredo");
        assert_eq!(v6("2002::1").scope_key, "tools.ip_parser.v6_6to4");
        assert_eq!(v6("64:ff9b::1.2.3.4").scope_key, "tools.ip_parser.v6_nat64");
        assert_eq!(v6("2606:4700::1111").scope_key, "tools.ip_parser.v6_global");

        let mapped = v6("::ffff:192.168.1.1");
        assert_eq!(mapped.scope_key, "tools.ip_parser.v6_v4mapped");
        assert_eq!(mapped.mapped_ipv4.as_deref(), Some("192.168.1.1"));
    }

    #[test]
    fn rejects_invalid_inputs() {
        for (input, key) in [
            ("", "tools.ip_parser.err_empty"),
            ("   ", "tools.ip_parser.err_empty"),
            ("/24", "tools.ip_parser.err_missing_ip"),
            ("999.1.1.1", "tools.ip_parser.err_bad_ipv4"),
            ("192.168.1.10/33", "tools.ip_parser.err_v4_prefix_range"),
            ("192.168.1.10/abc", "tools.ip_parser.err_bad_prefix"),
            ("192.168.1.10/", "tools.ip_parser.err_bad_prefix"),
            ("2001:zz::1", "tools.ip_parser.err_bad_ip"),
            ("2001:db8::1/129", "tools.ip_parser.err_v6_prefix_range"),
        ] {
            let error = analyze_ip(input).err().expect("invalid input");
            assert_eq!(error.key, key, "{input}");
        }
    }
}
