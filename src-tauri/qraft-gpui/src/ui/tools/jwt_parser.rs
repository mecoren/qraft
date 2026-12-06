//! JWT 解析器（M3）：调用 `qraft-core` 的 `jwt_parser`，只解码不验签。

use gpui::component::input::{Editor, EditorState};
use gpui::component::ActiveTheme;
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, Window,
    div, px,
};
use qraft_core::ToolInput;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct JwtParserView {
    token: gpui::Entity<EditorState>,
    header: gpui::Entity<EditorState>,
    payload: gpui::Entity<EditorState>,
    signature: gpui::Entity<EditorState>,
    error: Option<String>,
    status: Option<String>,
    task: Option<Task<()>>,
}

impl JwtParserView {
    /// 跨工具 handoff：写入待解析的 JWT。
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
        let token = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.jwt_parser.token_placeholder"))
        });
        let header = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("json"));
        let payload = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("json"));
        let signature = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("text"));
        Self {
            token,
            header,
            payload,
            signature,
            error: None,
            status: None,
            task: None,
        }
    }

    pub fn parse(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.token.read(cx).value().to_string();
        self.error = None;
        self.status = None;
        if text.trim().is_empty() {
            self.clear_output(window, cx);
            cx.notify();
            return;
        }
        let Some(service) = crate::service::tools::ToolService::global() else {
            self.error = Some("工具执行服务初始化失败".into());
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
                        view.status = jwt_status(&extra);
                        if let Some(expires) =
                            extra.get("expires_at").and_then(serde_json::Value::as_str)
                        {
                            view.status = Some(i18n::t_with(
                                i18n::current(),
                                "tools.jwt_parser.expires_at",
                                &[("time", expires)],
                            ));
                        }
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
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let actions = vec![
            config::header_action_disabled("jwt-parse", i18n::t(lang, "tools.jwt_parser.parse"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.jwt_mut() {
                        view.parse(window, cx);
                    }
                })),
            
            config::header_action("jwt-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.jwt_mut() {
                        let value = view.payload.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];

        let token_header = config::pane_header(
            i18n::t(lang, "tools.jwt_parser.token_label").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let token_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(token_header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Editor::new(&self.token).h_full().w_full()),
            );

        let section = |title: &'static str, state: &gpui::Entity<EditorState>, height: f32| {
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .h(px(height))
                .min_h_0()
                .child(config::pane_header(
                    i18n::t(lang, title).to_string(),
                    Vec::new(),
                    theme.border,
                    theme.popover,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(Editor::new(state).readonly(true).h_full().w_full()),
                )
        };

        let left = div().flex().flex_col().flex_1().min_h_0().child(token_pane);
        let right = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(section("tools.jwt_parser.header", &self.header, 170.))
            .child(section("tools.jwt_parser.payload", &self.payload, 210.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(config::pane_header(
                        i18n::t(lang, "tools.jwt_parser.signature").to_string(),
                        Vec::new(),
                        theme.border,
                        theme.popover,
                    ))
                    .child(
                        div().flex_1().min_h_0().w_full().child(
                            Editor::new(&self.signature)
                                .readonly(true)
                                .h_full()
                                .w_full(),
                        ),
                    ),
            );

        let half = ((window.viewport_size().width.as_f32() - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("jwt-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(left),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(right),
            );

        let status_bar = div()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(4.))
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(
                self.error
                    .clone()
                    .or_else(|| self.status.clone())
                    .unwrap_or_else(|| i18n::t(lang, "tools.jwt_parser.empty_state").to_string()),
            );

        div()
            .id("jwt-parser")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(split))
            .child(status_bar)
            .into_any_element()
    }
}

fn jwt_status(extra: &serde_json::Value) -> Option<String> {
    let exp = extra.get("payload")?.get("exp")?.as_i64()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(if now >= u64::try_from(exp).ok()? {
        i18n::t(i18n::current(), "tools.jwt_parser.status_expired").to_string()
    } else {
        i18n::t(i18n::current(), "tools.jwt_parser.status_valid").to_string()
    })
}
