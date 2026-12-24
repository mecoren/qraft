//! JWT 解析器：调用 `qraft-core` 的 `jwt_parser`，只解码不验签。
//! 输入变化 200ms 防抖自动解析；显示有效 / 过期 / 未生效状态与签发 / 过期时间，
//! 三节各自可复制，与 Tauri `JwtParser.tsx` 对齐。

use chrono::{Local, TimeZone as _};
use gpui::component::input::{InputEvent};
use gpui::component::ActiveTheme;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    Subscription, Task, Window, div, px,
};
use qraft_core::ToolInput;

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 令牌状态徽标（`unknown` 不显示）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JwtStatus {
    Valid,
    Expired,
    NotYetValid,
    Unknown,
}

/// 解析结果里的时间元数据（已按本地时区格式化）。
#[derive(Clone, Debug, Default)]
struct JwtTimes {
    issued_at: Option<String>,
    expires_at: Option<String>,
}

pub struct JwtParserView {
    token: gpui::Entity<EditorState>,
    header: gpui::Entity<EditorState>,
    payload: gpui::Entity<EditorState>,
    signature: gpui::Entity<EditorState>,
    error: Option<String>,
    status: JwtStatus,
    times: JwtTimes,
    task: Option<Task<()>>,
    debounce: Option<Task<()>>,
    run_seq: u64,
    window_handle: gpui::AnyWindowHandle,
    _token_sub: Subscription,
}

impl JwtParserView {
    /// 跨工具 handoff：写入待解析的 JWT 并立即解析。
    pub fn set_handoff_text(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.token
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let window_handle = window.window_handle();
        let token = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.jwt_parser.token_placeholder"))
        });
        let header = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("json"));
        let payload = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("json"));
        let signature = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("text"));
        let token_sub = cx.subscribe(&token, |this: &mut ToolView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.jwt_mut()
            {
                view.schedule_parse(cx);
            }
        });
        Self {
            token,
            header,
            payload,
            signature,
            error: None,
            status: JwtStatus::Unknown,
            times: JwtTimes::default(),
            task: None,
            debounce: None,
            run_seq: 0,
            window_handle,
            _token_sub: token_sub,
        }
    }

    /// 200ms 防抖：连续输入只解析最后一拍。
    fn schedule_parse(&mut self, cx: &Context<ToolView>) {
        self.run_seq += 1;
        let seq = self.run_seq;
        let handle = self.window_handle;
        self.debounce = Some(cx.spawn(async move |this, cx| {
            if seq == 0 {
                return;
            }
            cx.background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;
            let _ = handle.update(cx, |_, window, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    if let Some(view) = this.jwt_mut()
                        && view.run_seq == seq
                    {
                        view.parse(window, cx);
                    }
                });
            });
        }));
    }

    /// 全局 Ctrl+L：清空 token 与解析结果。
    #[allow(clippy::needless_pass_by_ref_mut)] // set_value 在订阅闭包内需要 &mut Window
    pub fn shortcut_clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.token
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制 payload（与 Tauri 的 copyOutput 一致）。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.payload.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    pub fn parse(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.token.read(cx).value().to_string();
        self.error = None;
        self.status = JwtStatus::Unknown;
        self.times = JwtTimes::default();
        if text.trim().is_empty() {
            self.clear_output(window, cx);
            cx.notify();
            return;
        }
        let Some(service) = crate::service::tools::ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
            cx.notify();
            return;
        };
        let input = ToolInput {
            text: Some(text),
            file_path: None,
            params: std::collections::HashMap::new(),
        };
        let header = self.header.clone();
        let payload = self.payload.clone();
        let signature = self.signature.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("jwt_parser", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.jwt_mut() else {
                    return;
                };
                view.task = None;
                match result {
                    Ok(output) => {
                        let extra = output.extra.unwrap_or(serde_json::Value::Null);
                        let pretty = |key: &str| {
                            extra.get(key).map_or_else(String::new, |value| {
                                serde_json::to_string_pretty(value).unwrap_or_default()
                            })
                        };
                        header.update(cx, |state, cx| {
                            state.set_value(pretty("header"), window, cx);
                        });
                        payload.update(cx, |state, cx| {
                            state.set_value(pretty("payload"), window, cx);
                        });
                        signature.update(cx, |state, cx| {
                            state.set_value(
                                extra
                                    .get("signature")
                                    .and_then(serde_json::Value::as_str)
                                    .unwrap_or(""),
                                window,
                                cx,
                            );
                        });
                        let claims = extra.get("payload");
                        view.status = jwt_status(claims);
                        view.times = JwtTimes {
                            issued_at: claims
                                .and_then(|claims| claims.get("iat"))
                                .and_then(claim_seconds)
                                .and_then(format_timestamp),
                            expires_at: claims
                                .and_then(|claims| claims.get("exp"))
                                .and_then(claim_seconds)
                                .and_then(format_timestamp),
                        };
                    }
                    Err(error) => {
                        view.clear_output(window, cx);
                        view.error = Some(i18n::t_with(
                            i18n::current(),
                            "tools.jwt_parser.error_parse",
                            &[("message", &error.to_string())],
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    fn clear_output(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.header
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.payload
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.signature
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let status = |state: &gpui::Entity<EditorState>| {
            let cursor = config::code_cursor(state, cx);
            let eol = if cursor.text.contains("\r\n") {
                "CRLF"
            } else {
                "LF"
            };
            config::editor_status(&cursor.text, cursor.line, cursor.column, 2, eol, cx)
        };

        let token_pane = config::editor_pane(
            i18n::t(lang, "tools.jwt_parser.token_label").to_string(),
            Vec::new(),
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::editor(&self.token, false))
                .into_any_element(),
            status(&self.token),
            cx,
        );

        let section = |title: &'static str,
                       state: &gpui::Entity<EditorState>,
                       copy_id: &'static str| {
            let actions = vec![config::header_action(
                copy_id,
                i18n::t(lang, "chrome.copy"),
                Some("copy"),
                cx,
                {
                    let state = state.clone();
                    cx.listener(move |_: &mut ToolView, _, _, cx| {
                        let value = state.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    })
                },
            )];
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(config::editor_pane(
                    i18n::t(lang, title).to_string(),
                    actions,
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(config::editor(state, true))
                        .into_any_element(),
                    status(state),
                    cx,
                ))
                .into_any_element()
        };

        let signature_actions = vec![config::header_action(
            "jwt-copy-signature",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.jwt_mut() {
                    let value = view.signature.read(cx).value().to_string();
                    if !value.is_empty() {
                        crate::ui::toast_bus::copy(value, cx);
                    }
                }
            }),
        )];
        let signature_pane = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::editor_pane(
                format!(
                    "{} · {}",
                    i18n::t(lang, "tools.jwt_parser.signature"),
                    i18n::t(lang, "tools.jwt_parser.signature_hint"),
                ),
                signature_actions,
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        config::editor(&self.signature, true),
                    )
                    .into_any_element(),
                status(&self.signature),
                cx,
            ))
            .into_any_element();

        let has_result = !self.header.read(cx).value().trim().is_empty();
        let right = div().flex().flex_col().h_full().flex_1().min_h_0();
        let right = if let Some(error) = self.error.as_ref() {
            right.child(config::error_banner(error, cx))
        } else if !has_result {
            right.child(config::empty_hint(
                i18n::t(lang, "tools.jwt_parser.empty_state"),
                cx,
            ))
        } else {
            right
                .children(self.render_status(lang, cx))
                .child(section(
                    "tools.jwt_parser.header",
                    &self.header,
                    "jwt-copy-header",
                ))
                .child(section(
                    "tools.jwt_parser.payload",
                    &self.payload,
                    "jwt-copy-payload",
                ))
                .child(signature_pane)
        };

        let split = config::split_half(
            "jwt-split",
            config::viewport_size(window).0,
            token_pane,
            right.into_any_element(),
            cx,
        );

        div()
            .id("jwt-parser")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }

    /// 结果区顶部的状态行：状态徽标 + 签发与过期时间；无内容时不渲染。
    fn render_status(&self, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
        let theme = cx.theme();
        let mut row = div().flex().items_center().flex_wrap().gap(px(10.));
        let status = match self.status {
            JwtStatus::Valid => Some(("tools.jwt_parser.status_valid", theme.success)),
            JwtStatus::Expired => Some(("tools.jwt_parser.status_expired", theme.danger)),
            JwtStatus::NotYetValid => Some(("tools.jwt_parser.status_not_yet_valid", theme.warning)),
            JwtStatus::Unknown => None,
        };
        let mut has_content = status.is_some();
        if let Some((key, color)) = status {
            row = row.child(
                div()
                    .rounded_full()
                    .border_1()
                    .border_color(color)
                    .px(px(8.))
                    .py(px(1.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(color)
                    .child(i18n::t(lang, key)),
            );
        }
        if let Some(issued) = self.times.issued_at.as_ref() {
            has_content = true;
            row = row.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.jwt_parser.issued_at",
                        &[("time", issued)],
                    )),
            );
        }
        if let Some(expires) = self.times.expires_at.as_ref() {
            has_content = true;
            row = row.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.jwt_parser.expires_at",
                        &[("time", expires)],
                    )),
            );
        }
        if !has_content {
            return None;
        }
        Some(
            div()
                .flex_shrink_0()
                .px(px(12.))
                .py(px(8.))
                .child(row)
                .into_any_element(),
        )
    }
}

/// 读取 JWT 数值时间声明：接受整数或有限浮点秒，截断到整秒。
#[allow(clippy::cast_possible_truncation)]
fn claim_seconds(value: &serde_json::Value) -> Option<i64> {
    value.as_i64().or_else(|| {
        value.as_f64().filter(|seconds| seconds.is_finite()).map(|seconds| {
            let clamped = seconds.clamp(-9_223_372_036_854_775_808.0, 9_223_372_036_854_775_807.0);
            clamped.trunc() as i64
        })
    })
}

/// 按 exp / nbf 与当前时间判定状态。
fn jwt_status(claims: Option<&serde_json::Value>) -> JwtStatus {
    let Some(claims) = claims else {
        return JwtStatus::Unknown;
    };
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs()),
    )
    .unwrap_or(i64::MAX);
    let exp = claims.get("exp").and_then(claim_seconds);
    let nbf = claims.get("nbf").and_then(claim_seconds);
    if let Some(exp) = exp
        && now >= exp
    {
        return JwtStatus::Expired;
    }
    if let Some(nbf) = nbf
        && now < nbf
    {
        return JwtStatus::NotYetValid;
    }
    if exp.is_some() || nbf.is_some() {
        JwtStatus::Valid
    } else {
        JwtStatus::Unknown
    }
}

/// Unix 秒 → 本地 `YYYY-MM-DD HH:mm:ss`。
fn format_timestamp(seconds: i64) -> Option<String> {
    Local
        .timestamp_opt(seconds, 0)
        .single()
        .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn status_detects_expired_and_not_yet_valid() {
        let now = i64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap();
        assert_eq!(
            jwt_status(Some(&json!({ "exp": now - 60 }))),
            JwtStatus::Expired
        );
        assert_eq!(
            jwt_status(Some(&json!({ "exp": now + 60 }))),
            JwtStatus::Valid
        );
        assert_eq!(
            jwt_status(Some(&json!({ "nbf": now + 60 }))),
            JwtStatus::NotYetValid
        );
        assert_eq!(
            jwt_status(Some(&json!({ "nbf": now - 60 }))),
            JwtStatus::Valid,
            "nbf-only token that is already active is valid"
        );
        assert_eq!(
            jwt_status(Some(&json!({ "exp": 4_102_444_800.5 }))),
            JwtStatus::Valid,
            "fractional numeric claims are accepted"
        );
        assert_eq!(claim_seconds(&json!(1_700_000_000.75)), Some(1_700_000_000));
        assert_eq!(jwt_status(Some(&json!({}))), JwtStatus::Unknown);
        assert_eq!(jwt_status(None), JwtStatus::Unknown);
    }

    #[test]
    fn timestamps_format_in_local_zone() {
        assert!(format_timestamp(0).is_some());
        assert_eq!(format_timestamp(i64::MAX), None);
    }
}
