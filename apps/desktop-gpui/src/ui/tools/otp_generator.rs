//! OTP 动态口令（TOTP / HOTP，RFC 6238 / RFC 4226）。
//!
//! 纯逻辑（Base32 解码、HMAC-SHA1 动态截断、时间窗余秒）放在本文件底部，
//! 视图只收集参数与展示；口令仅在本机内存计算，不落盘不上传。
//!
//! TOTP 需要跟随时间窗刷新：`cx.spawn_in` 里每秒 `background_executor().timer`
//! 一次并 `cx.notify()`，弱引用失效（视图被丢弃）即退出循环；持有的 `Task`
//! 随视图析构，双重保证不会遗留后台循环。

// `_subscriptions` / `_tick` 是「持有即生效」的守卫字段，保留前缀表达用途。
#![allow(clippy::used_underscore_binding)]


// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputEvent, InputState, MaskPattern};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use hmac::{Hmac, Mac};
use sha1::Sha1;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// TOTP 时间窗（秒），与 Tauri 版默认 period 一致。
const PERIOD_SECS: u64 = 30;

/// OTP 工具视图。
pub struct OtpGeneratorView {
    totp: bool,
    digits: gpui::Entity<InputState>,
    counter: gpui::Entity<InputState>,
    secret: gpui::Entity<InputState>,
    verify_enabled: bool,
    verify_code: gpui::Entity<InputState>,
    _subs: Vec<Subscription>,
    /// 1s 重绘定时器；字段存在的唯一目的是持有 Task（视图释放即取消）。
    _tick: Option<Task<()>>,
}

impl OtpGeneratorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let digits = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("6")
                .mask_pattern(MaskPattern::Number {
                    separator: None,
                    fraction: None,
                })
                .validate(|text, _| text.chars().all(|ch| ch.is_ascii_digit()))
                .min(6.)
                .max(8.)
        });
        let counter = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("0")
                .mask_pattern(MaskPattern::Number {
                    separator: None,
                    fraction: None,
                })
                .validate(|text, _| text.chars().all(|ch| ch.is_ascii_digit()))
                .min(0.)
        });
        let secret = cx.new(|cx| {
            InputState::new(window, cx).placeholder(i18n::t(lang, "tools.otp_generator.secret"))
        });
        let verify_code = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.otp_generator.code_input"))
        });
        // 位数立即收口到 6..8（Tauri 数值输入 onChange 同口径），不等到失焦。
        let digits_sub = cx.subscribe_in(
            &digits,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.otp_mut() else {
                    return;
                };
                let raw = view.digits.read(cx).value().to_string();
                if let Ok(value) = raw.parse::<usize>()
                    && value.clamp(6, 8) != value
                {
                    let clamped = value.clamp(6, 8);
                    view.digits.update(cx, |state, cx| {
                        state.set_value(clamped.to_string(), window, cx);
                    });
                }
                cx.notify();
            },
        );

        let mut view = Self {
            totp: true,
            digits,
            counter,
            secret,
            verify_enabled: false,
            verify_code,
            _subs: vec![digits_sub],
            _tick: None,
        };
        view.start_tick(window, cx);
        view
    }

    /// 每秒通知一次重绘：TOTP 倒计时与输入联动都靠它驱动（幂等）。
    fn start_tick(&mut self, window: &Window, cx: &Context<ToolView>) {
        if self._tick.is_some() {
            return;
        }
        let executor = cx.background_executor().clone();
        self._tick = Some(cx.spawn_in(window, async move |this, async_cx| {
            loop {
                executor.timer(Duration::from_secs(1)).await;
                let alive = this.update_in(async_cx, |_tool, _window, cx| cx.notify());
                if alive.is_err() {
                    break;
                }
            }
        }));
    }

    /// 当前工具是否可见；切走后停止倒计时，切回时恢复。
    pub fn set_active(&mut self, active: bool, window: &Window, cx: &Context<ToolView>) {
        if active {
            self.start_tick(window, cx);
        } else {
            self._tick = None;
        }
    }

    fn selected_digits(&self, cx: &App) -> usize {
        self.digits
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(6)
            .clamp(6, 8)
    }

    fn counter_value(&self, cx: &App) -> u64 {
        self.counter
            .read(cx)
            .value()
            .to_string()
            .trim()
            .parse()
            .unwrap_or(0)
    }

    /// 当前参数下的口令；密钥为空返回空串，非法密钥返回错误文案片段。
    fn current_code(&self, cx: &App) -> Result<String, String> {
        let secret = self.secret.read(cx).value().to_string();
        let secret = secret.trim();
        if secret.is_empty() {
            return Ok(String::new());
        }
        let bytes = base32_decode(secret)?;
        let digits = self.selected_digits(cx);
        Ok(if self.totp {
            totp(&bytes, unix_seconds(), digits)
        } else {
            hotp(&bytes, self.counter_value(cx), digits)
        })
    }

    /// 全局 Ctrl+L：清空密钥与验证码输入。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        for field in [&self.secret, &self.verify_code] {
            field.update(cx, |state, cx| state.set_value("", window, cx));
        }
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制当前口令（密钥非法/为空时不覆盖剪贴板）。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        if let Ok(code) = self.current_code(cx) {
            crate::ui::toast_bus::copy(code, cx);
        }
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let digits = self.selected_digits(cx);
        let (code, secret_error) = match self.current_code(cx) {
            Ok(code) => (code, None),
            Err(message) => (
                String::new(),
                Some(i18n::t_with(
                    lang,
                    "tools.otp_generator.error_secret",
                    &[("message", &message)],
                )),
            ),
        };
        let remaining = seconds_remaining(unix_seconds());
        let verify_text = self.verify_code.read(cx).value().trim().to_string();
        let verify_result = (self.verify_enabled && !code.is_empty() && !verify_text.is_empty())
            .then(|| constant_time_eq(&verify_text, &code));

        let mode = TabBar::new("otp-mode")
            .small()
            .segmented()
            .selected_index(usize::from(!self.totp))
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.otp_mut() {
                    view.totp = *index == 0;
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.otp_generator.mode_totp")))
            .child(Tab::new().label(i18n::t(lang, "tools.otp_generator.mode_hotp")));

        let mut rows = vec![
            config::config_row(
                i18n::t(lang, "tools.otp_generator.caption_secret"),
                Some(i18n::t(lang, "tools.otp_generator.secret_hint")),
                Input::new(&self.secret)
                    .small()
                    .w(px(360.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.otp_generator.mode"),
                Some(i18n::t(lang, "tools.otp_generator.mode_hint")),
                mode.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.otp_generator.digits"),
                None,
                Input::new(&self.digits)
                    .small()
                    .w(px(80.))
                    .into_any_element(),
                cx,
            ),
        ];
        if !self.totp {
            rows.push(config::config_row(
                i18n::t(lang, "tools.otp_generator.counter"),
                None,
                Input::new(&self.counter)
                    .small()
                    .w(px(128.))
                    .into_any_element(),
                cx,
            ));
        }

        let verify_control = Switch::new("otp-verify-mode")
            .checked(self.verify_enabled)
            .label(i18n::t(lang, "tools.otp_generator.verify"))
            .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                if let Some(view) = this.otp_mut() {
                    view.verify_enabled = *checked;
                }
                cx.notify();
            }))
            .into_any_element();
        rows.push(config::config_row(
            i18n::t(lang, "tools.otp_generator.caption_verify"),
            Some(i18n::t(lang, "tools.otp_generator.verify_hint")),
            verify_control,
            cx,
        ));

        let mode_label = if self.totp {
            i18n::t(lang, "tools.otp_generator.mode_totp")
        } else {
            i18n::t(lang, "tools.otp_generator.mode_hotp")
        };
        let mut params = vec![param_block(
            i18n::t(lang, "tools.otp_generator.mode"),
            mode_label.to_string(),
            cx,
        )];
        if !self.totp {
            params.push(param_block(
                i18n::t(lang, "tools.otp_generator.counter"),
                self.counter_value(cx).to_string(),
                cx,
            ));
        }
        params.push(param_block(
            i18n::t(lang, "tools.otp_generator.digits"),
            digits.to_string(),
            cx,
        ));
        if self.totp && !code.is_empty() {
            params.push(param_block(
                i18n::t(lang, "tools.otp_generator.window_title"),
                i18n::t_with(
                    lang,
                    "tools.otp_generator.remaining",
                    &[("seconds", &remaining.to_string())],
                ),
                cx,
            ));
        }

        let mut left_body = div()
            .id("otp-params")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(12.))
            .p(px(12.))
            .overflow_y_scroll()
            .children(params);
        if let Some(error) = secret_error.as_ref() {
            left_body = left_body.child(config::error_banner(error, cx));
        }
        let left_pane = config::text_pane(
            i18n::t(lang, "tools.otp_generator.params_title").to_string(),
            Vec::new(),
            left_body.into_any_element(),
            cx,
        );

        let actions = if code.is_empty() {
            Vec::new()
        } else {
            vec![
                Button::new("otp-copy")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "chrome.copy"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.otp_mut()
                            && let Ok(code) = view.current_code(cx)
                                && !code.is_empty() {
                                    crate::ui::toast_bus::copy(code, cx);
                                }
                    }))
                    .into_any_element(),
            ]
        };
        let mut right_body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .p(px(16.))
            .child(
                div()
                    .text_size(gpui::rems(40.0 / 15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .font_family(theme.mono_font_family.clone())
                    .text_color(theme.foreground)
                    .child(if code.is_empty() {
                        "------".to_string()
                    } else {
                        code.clone()
                    }),
            );
        if self.totp && !code.is_empty() {
            right_body = right_body.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.otp_generator.remaining",
                        &[("seconds", &remaining.to_string())],
                    )),
            );
        }
        // 校验输入与比对结果属于输出区（Tauri 右栏），配置区只留开关。
        if self.verify_enabled {
            let mut verify_area = div()
                .flex()
                .w_full()
                .max_w(px(320.))
                .flex_col()
                .gap(px(8.))
                .child(
                    Input::new(&self.verify_code)
                        .small()
                        .w_full()
                        .text_align(gpui::TextAlign::Center),
                );
            if let Some(passed) = verify_result {
                let color = if passed { theme.success } else { theme.danger };
                verify_area = verify_area.child(
                    div()
                        .border_1()
                        .border_color(color)
                        .rounded(px(6.))
                        .px(px(10.))
                        .py(px(4.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(color)
                        .child(i18n::t(
                            lang,
                            if passed {
                                "tools.otp_generator.verify_pass"
                            } else {
                                "tools.otp_generator.verify_fail"
                            },
                        )),
                );
            }
            right_body = right_body.child(verify_area);
        }
        let right_pane = config::text_pane(
            i18n::t(lang, "tools.otp_generator.output_title").to_string(),
            actions,
            right_body.into_any_element(),
            cx,
        );

        let split = config::split_half(
            "otp-split",
            crate::ui::tools::config::viewport_size(window).0,
            left_pane,
            right_pane,
            cx,
        );

        div()
            .id("otp-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.otp_generator.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 参数摘要的一行：小号灰标签 + 常规值。
fn param_block(label: &'static str, value: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            div()
                .text_size(gpui::rems(1.0))
                .text_color(theme.foreground)
                .child(value),
        )
        .into_any_element()
}

/// 解码 Base32 密钥（RFC 4648，容忍小写、空格、连字符与末尾 padding）。
#[allow(clippy::cast_possible_truncation)] // 命中 A-Z / 2-7 分支后取低 8 位安全
fn base32_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: String = input
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .collect();
    let clean = clean.trim_end_matches('=');
    if clean.is_empty() {
        return Err("empty secret".to_string());
    }

    let mut bits = 0_u32;
    let mut value = 0_u32;
    let mut out = Vec::new();
    for ch in clean.chars() {
        let index = match ch.to_ascii_uppercase() {
            upper @ 'A'..='Z' => u32::from(upper as u8 - b'A'),
            digit @ '2'..='7' => u32::from(digit as u8 - b'2') + 26,
            _ => return Err(format!("invalid base32 character: {ch}")),
        };
        value = (value << 5) | index;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
            value &= (1 << bits) - 1;
        }
    }
    if out.is_empty() {
        return Err("empty secret".to_string());
    }
    Ok(out)
}

/// RFC 4226 HOTP：HMAC-SHA1（8 字节大端计数器）+ 动态截断。
fn hotp(secret: &[u8], counter: u64, digits: usize) -> String {
    let Ok(mut mac) = <Hmac<Sha1> as Mac>::new_from_slice(secret) else {
        // HMAC 接受任意长度密钥，此分支不可达，防御性返回空口令。
        return String::new();
    };
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let binary = (u32::from(digest[offset] & 0x7f) << 24)
        | (u32::from(digest[offset + 1]) << 16)
        | (u32::from(digest[offset + 2]) << 8)
        | u32::from(digest[offset + 3]);
    let modulus = 10_u32.pow(u32::try_from(digits).unwrap_or(6));
    format!("{:0width$}", binary % modulus, width = digits)
}

/// RFC 6238 TOTP：HOTP 的时间窗形态。
fn totp(secret: &[u8], unix_secs: u64, digits: usize) -> String {
    hotp(secret, unix_secs / PERIOD_SECS, digits)
}

/// 当前时间窗剩余秒数（1 ~ 30）。
const fn seconds_remaining(unix_secs: u64) -> u64 {
    PERIOD_SECS - unix_secs % PERIOD_SECS
}

/// 常数时间比较，避免口令校验的计时侧信道。
fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (left, right) in a.iter().zip(b) {
        diff |= left ^ right;
    }
    diff == 0
}

fn unix_seconds() -> u64 {
    let Ok(duration) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };
    duration.as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_decodes_rfc4648_vectors() {
        assert_eq!(
            base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
            b"12345678901234567890".to_vec()
        );
        assert_eq!(base32_decode("MZXW6===").unwrap(), b"foo".to_vec());
        assert_eq!(base32_decode("mzxw 6-===").unwrap(), b"foo".to_vec());
    }

    #[test]
    fn base32_rejects_invalid_input() {
        assert!(base32_decode("MZXW6!").is_err());
        assert!(base32_decode("").is_err());
        assert!(base32_decode("   ").is_err());
    }

    #[test]
    fn hotp_matches_rfc4226_vectors() {
        let secret = base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
        assert_eq!(hotp(&secret, 0, 6), "755224");
        assert_eq!(hotp(&secret, 1, 6), "287082");
    }

    #[test]
    fn totp_matches_rfc6238_sha1_vectors() {
        let secret = base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
        assert_eq!(totp(&secret, 59, 8), "94287082");
        assert_eq!(totp(&secret, 1_111_111_109, 8), "07081804");
        assert_eq!(totp(&secret, 1_111_111_111, 8), "14050471");
        assert_eq!(totp(&secret, 2_000_000_000, 8), "69279037");
    }

    #[test]
    fn seconds_remaining_stays_within_period() {
        assert_eq!(seconds_remaining(0), 30);
        assert_eq!(seconds_remaining(29), 1);
        assert_eq!(seconds_remaining(30), 30);
        assert_eq!(seconds_remaining(59), 1);
    }

    #[test]
    fn constant_time_compare_requires_same_length_and_content() {
        assert!(constant_time_eq("123456", "123456"));
        assert!(!constant_time_eq("123456", "123457"));
        assert!(!constant_time_eq("123456", "12345"));
    }
}
