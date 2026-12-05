//! Base64 编解码（M5）：文本 / Hex / ASCII / Basic Auth + 文件模式。
//!
//! 文本模式把参数交给 `qraft-core` 的 `base64_codec`（宽松解码、URL-safe
//! 嗅探、严格模式都在后端，前端不复制规则）；文件模式在本地读字节直接
//! 编码/落盘，避免把二进制塞进 JSON IPC。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Editor, EditorState};
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::service::tools::ToolService;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const ENCODE_MODES: [&str; 3] = ["text", "hex", "file"];
const DECODE_MODES: [&str; 5] = ["text", "ascii", "hex", "basic_auth", "file"];

/// Base64 工具视图。
#[allow(clippy::struct_excessive_bools)] // 方向/URL-safe/严格/十六进制/Data URL 五个正交开关
pub struct Base64View {
    encode: bool,
    encode_mode: gpui::Entity<SelectState<gpui::component::searchable_list::SearchableVec<&'static str>>>,
    decode_mode: gpui::Entity<SelectState<gpui::component::searchable_list::SearchableVec<&'static str>>>,
    url_safe: bool,
    strict: bool,
    hex_case_upper: bool,
    data_url_prefix: bool,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    file_name: Option<String>,
    file_bytes: Option<Vec<u8>>,
    error: Option<String>,
    status: Option<String>,
    task: Option<gpui::Task<()>>,
}

impl Base64View {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let encode_mode = cx.new(|cx| {
            SelectState::new(
                gpui::component::searchable_list::SearchableVec::new(ENCODE_MODES.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let decode_mode = cx.new(|cx| {
            SelectState::new(
                gpui::component::searchable_list::SearchableVec::new(DECODE_MODES.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.base64_codec.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.base64_codec.output_title"))
        });
        Self {
            encode: true,
            encode_mode,
            decode_mode,
            url_safe: false,
            strict: false,
            hex_case_upper: false,
            data_url_prefix: false,
            input,
            output,
            file_name: None,
            file_bytes: None,
            error: None,
            status: None,
            task: None,
        }
    }

    fn mode(&self, cx: &gpui::App) -> &'static str {
        let state = if self.encode {
            &self.encode_mode
        } else {
            &self.decode_mode
        };
        state.read(cx).selected_value().copied().unwrap_or("text")
    }

    fn is_file_mode(&self, cx: &gpui::App) -> bool {
        self.mode(cx) == "file" && self.encode
    }

    /// 执行文本模式（经后端）或文件模式（本地读写）。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.status = None;
        if !self.is_file_mode(cx) {
            if !self.encode && self.mode(cx) == "file" {
                self.save_decoded(cx);
                return;
            }
            self.run_text(window, cx);
            return;
        }
        let Some(bytes) = self.file_bytes.clone() else {
            return;
        };
        let encoded = BASE64_STANDARD.encode(&bytes);
        let text = if self.data_url_prefix {
            format!("data:application/octet-stream;base64,{encoded}")
        } else {
            encoded
        };
        self.status = Some(format!("{} bytes", bytes.len()));
        self.output
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    fn run_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.output.update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        let Some(service) = ToolService::global() else {
            self.error = Some("工具执行服务初始化失败".into());
            cx.notify();
            return;
        };
        let mut params = std::collections::HashMap::new();
        params.insert(
            "action".to_string(),
            serde_json::Value::String(if self.encode { "encode" } else { "decode" }.into()),
        );
        params.insert(
            "mode".to_string(),
            serde_json::Value::String(self.mode(cx).to_string()),
        );
        params.insert("url_safe".to_string(), serde_json::Value::Bool(self.url_safe));
        params.insert("strict".to_string(), serde_json::Value::Bool(self.strict));
        params.insert(
            "hex_case".to_string(),
            serde_json::Value::String(if self.hex_case_upper { "upper" } else { "lower" }.into()),
        );
        let input = crate::service::tools::input_text(text, params);
        let output_state = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("base64_codec", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.base64_mut() else {
                    return;
                };
                view.task = None;
                match result {
                    Ok(out) => {
                        output_state.update(cx, |state, cx| {
                            state.set_value(&out.text, window, cx);
                        });
                        let bytes = out
                            .meta
                            .as_ref()
                            .map_or(out.text.len() as u64, |meta| meta.output_bytes as u64);
                        view.status = Some(format!("{bytes} bytes"));
                        view.error = None;
                    }
                    Err(error) => {
                        output_state.update(cx, |state, cx| {
                            state.set_value("", window, cx);
                        });
                        view.error = Some(i18n::t_with(
                            Lang::ZhCn,
                            "tools.base64_codec.error_execute_prefix",
                            &[("message", &error.to_string())],
                        ));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 文件模式：选择文件并读入内存（编码用）。
    fn pick_file(&mut self, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new().pick_file();
        let Some(path) = picked else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.file_name = path.file_name().map(|name| name.to_string_lossy().into_owned());
                self.file_bytes = Some(bytes);
                self.error = None;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.base64_codec.read_failed",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 文件模式解码：保存到用户选择的路径。
    fn save_decoded(&mut self, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        let cleaned = text
            .trim()
            .rsplit_once(',')
            .map_or_else(|| text.trim(), |(_, tail)| tail.trim());
        let bytes = match BASE64_STANDARD.decode(cleaned.as_bytes()) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.base64_codec.error_decode_prefix",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        let Some(path) = rfd::FileDialog::new().save_file() else {
            return;
        };
        match std::fs::write(&path, &bytes) {
            Ok(()) => {
                self.status = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.base64_codec.saved_to_path",
                    &[("path", &path.display().to_string())],
                ));
                self.error = None;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.base64_codec.save_failed",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let mode = self.mode(cx);
        let is_hex = mode == "hex";

        let direction = TabBar::new("base64-direction")
            .small()
            .selected_index(usize::from(!self.encode))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.base64_mut() {
                    view.encode = *index == 0;
                    view.error = None;
                    let empty = view.input.clone();
                    empty.update(cx, |state, cx| state.set_value("", window, cx));
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.base64_codec.tab_encode")))
            .child(Tab::new().label(i18n::t(lang, "tools.base64_codec.tab_decode")));

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.base64_codec.label_direction"),
            None,
            direction.into_any_element(),
            cx,
        )];

        rows.push(config::config_row(
            i18n::t(lang, "tools.base64_codec.label_mode"),
            None,
            Select::new(if self.encode {
                &self.encode_mode
            } else {
                &self.decode_mode
            })
            .small()
            .w(px(140.))
            .into_any_element(),
            cx,
        ));

        if self.encode && mode != "file" {
            rows.push(config::config_row(
                i18n::t(lang, "tools.base64_codec.url_safe_label"),
                None,
                Switch::new("base64-urlsafe")
                    .checked(self.url_safe)
                    .label(i18n::t(lang, "tools.base64_codec.url_safe_label"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.url_safe = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        if is_hex {
            rows.push(config::config_row(
                i18n::t(lang, "tools.base64_codec.hex_case_upper_label"),
                None,
                Switch::new("base64-hexcase")
                    .checked(self.hex_case_upper)
                    .label(i18n::t(lang, "tools.base64_codec.hex_case_upper_label"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.hex_case_upper = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        if !self.encode {
            rows.push(config::config_row(
                i18n::t(lang, "tools.base64_codec.strict_label"),
                Some(i18n::t(lang, "tools.base64_codec.strict_hint")),
                Switch::new("base64-strict")
                    .checked(self.strict)
                    .label(i18n::t(lang, "tools.base64_codec.strict_label"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.strict = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        if mode == "file" && self.encode {
            rows.push(config::config_row(
                i18n::t(lang, "tools.base64_codec.data_url_prefix_aria"),
                None,
                Switch::new("base64-dataurl")
                    .checked(self.data_url_prefix)
                    .label(i18n::t(lang, "tools.base64_codec.data_url_prefix_aria"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.data_url_prefix = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        let mut actions = vec![
            Button::new("base64-run")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.base64_codec.execute"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.base64_mut() {
                        view.run(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("base64-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.base64_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        if !self.encode && mode == "file" {
            actions.push(
                Button::new("base64-save")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.base64_codec.save_as"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.save_decoded(cx);
                        }
                    }))
                    .into_any_element(),
            );
        }

        let input_title = if self.encode {
            i18n::t(lang, "tools.base64_codec.input_title")
        } else {
            i18n::t(lang, "tools.base64_codec.input_title_base64")
        };
        let file_encode = mode == "file" && self.encode;
        let file_actions = if file_encode {
            vec![
                Button::new("base64-pick")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.base64_codec.choose_file"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.pick_file(cx);
                        }
                    }))
                    .into_any_element(),
            ]
        } else {
            Vec::new()
        };
        let input_body = if file_encode {
            let hint = self.file_name.clone().unwrap_or_else(|| {
                i18n::t(lang, "tools.base64_codec.mode_encode_file_hint").to_string()
            });
            div()
                .flex_1()
                .min_h_0()
                .p(px(12.))
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(hint)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(Editor::new(&self.input).h_full().w_full())
                .into_any_element()
        };

        let input_pane = config::text_pane(
            input_title.to_string(),
            file_actions,
            input_body,
            cx,
        );

        let output_header = config::pane_header(
            i18n::t(lang, "tools.base64_codec.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let output_body = if let Some(error) = self.error.as_ref() {
            config::error_banner(error, cx)
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(Editor::new(&self.output).readonly(true).h_full().w_full()),
                )
                .children(self.status.as_ref().map(|status| {
                    div()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(theme.border)
                        .px(px(8.))
                        .py(px(2.))
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(status.clone())
                }))
                .into_any_element()
        };
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(output_body);

        let split = config::split_half(
            "base64-split",
            window.viewport_size().width.as_f32(),
            input_pane,
            output_pane.into_any_element(),
        );

        div()
            .id("base64-codec")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.base64_codec.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
