//! `GZip` 压缩 / 解压：文本 ↔ gzip base64。
//!
//! 压缩方向：UTF-8 文本 → gzip（flate2 默认压缩级别）→ 标准 base64；
//! 解压方向：宽松 base64（去空白、可选 data URL 前缀、URL-safe 与缺省
//! padding）→ gunzip → 文本。规则与 Tauri 版 `src/tools/gzip-utils.ts`
//! 同语义，纯函数放在本文件底部便于单测。

use std::io::{Read as _, Write as _};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use gpui::component::input::{EditorState, InputEvent};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 文本通道的输入上限；超过直接拒绝，避免一次压缩占满内存。
const MAX_INPUT_BYTES: usize = 10 * 1024 * 1024;

/// `GZip` 工具视图。
pub struct GzipCodecView {
    lang: Lang,
    compress: bool,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    /// 最近一次压缩的 (输入字节, gzip 字节)，解压方向为 `None`。
    ratio: Option<(usize, usize)>,
    error: Option<String>,
    _input_sub: Subscription,
}

impl GzipCodecView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.gzip_codec.placeholder_compress_input"))
        });
        let output = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("text"));
        // Tauri 版随输入即时重算；这里订阅输入框变更。
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.gzip_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        Self {
            lang,
            compress: true,
            input,
            output,
            ratio: None,
            error: None,
            _input_sub: input_sub,
        }
    }

    /// 全局 Ctrl+L：清空输入与结果。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.clear_output(window, cx);
        self.error = None;
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制文本输出。
    pub fn shortcut_copy_output(&self, cx: &Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    /// 按当前方向转换：空输入清空输出，超限与失败走错误条。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        self.error = None;
        self.ratio = None;

        if text.is_empty() {
            self.clear_output(window, cx);
            return;
        }

        if text.len() > MAX_INPUT_BYTES {
            let size = format_bytes(text.len());
            let detail = i18n::t_with(
                self.lang,
                "chrome.code_editor.file_too_large",
                &[("size", &size)],
            );
            self.error = Some(i18n::t_with(
                self.lang,
                "tools.gzip_codec.error_compress",
                &[("message", &detail)],
            ));
            self.clear_output(window, cx);
            return;
        }

        if self.compress {
            match compress_text(&text) {
                Ok((encoded, input_bytes, gzip_bytes)) => {
                    self.output
                        .update(cx, |state, cx| state.set_value(encoded, window, cx));
                    self.ratio = Some((input_bytes, gzip_bytes));
                }
                Err(message) => {
                    self.error = Some(i18n::t_with(
                        self.lang,
                        "tools.gzip_codec.error_compress",
                        &[("message", &message)],
                    ));
                    self.clear_output(window, cx);
                    return;
                }
            }
        } else if let Ok(decoded) = decompress_text(&text) {
            self.output
                .update(cx, |state, cx| state.set_value(decoded, window, cx));
        } else {
            self.error = Some(
                i18n::t(self.lang, "tools.gzip_codec.error_decompress_invalid").to_string(),
            );
            self.clear_output(window, cx);
            return;
        }
        cx.notify();
    }

    fn clear_output(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.ratio = None;
        cx.notify();
    }

    /// 切换方向：占位符跟随方向，并按当前输入重算。
    fn set_direction(&mut self, compress: bool, window: &mut Window, cx: &mut Context<ToolView>) {
        self.compress = compress;
        let placeholder = if compress {
            i18n::t(self.lang, "tools.gzip_codec.placeholder_compress_input")
        } else {
            i18n::t(self.lang, "tools.gzip_codec.placeholder_decompress_input")
        };
        self.input
            .update(cx, |state, cx| state.set_placeholder(placeholder, window, cx));
        self.run(window, cx);
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let direction = TabBar::new("gzip-direction")
            .small()
            .segmented()
            .selected_index(usize::from(!self.compress))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.gzip_mut() {
                    view.set_direction(*index == 0, window, cx);
                }
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.gzip_codec.mode_compress")))
            .child(Tab::new().label(i18n::t(lang, "tools.gzip_codec.mode_decompress")));

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.gzip_codec.caption_convert"),
            Some(i18n::t(lang, "tools.gzip_codec.hint_mode")),
            direction.into_any_element(),
            cx,
        )];

        if let Some((input_bytes, output_bytes)) = self.ratio
            && let Some(text) = ratio_summary(lang, input_bytes, output_bytes) {
                rows.push(config::config_row(
                    i18n::t(lang, "tools.gzip_codec.caption_ratio"),
                    None,
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(text)
                        .into_any_element(),
                    cx,
                ));
            }

        let input_pane = config::text_pane(
            i18n::t(lang, "tools.gzip_codec.title_input").to_string(),
            Vec::new(),
            config::code_editor(&self.input, false, 2, cx),
            cx,
        );

        let actions = vec![
            config::header_action_disabled("gzip-run", i18n::t(lang, "tools.gzip_codec.caption_convert"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.gzip_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("gzip-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.gzip_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_header = config::pane_header(
            i18n::t(lang, "tools.gzip_codec.title_output").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let output_body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .when_some(self.error.as_deref(), |this, error| {
                this.child(
                    div()
                        .id("gzip-error-scroll")
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .child(config::error_banner(error, cx)),
                )
            })
            .child(config::code_editor(&self.output, true, 2, cx))
            .into_any_element();
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(output_body);

        let split = config::split_half(
            "gzip-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane.into_any_element(),
            cx,
        );

        div()
            .id("gzip-codec")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.gzip_codec.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 压缩：UTF-8 文本 → gzip → 标准 base64，返回 (base64, 输入字节, 压缩字节)。
fn compress_text(text: &str) -> Result<(String, usize, usize), String> {
    let bytes = text.as_bytes();
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(bytes)
        .map_err(|error| error.to_string())?;
    let compressed = encoder.finish().map_err(|error| error.to_string())?;
    Ok((
        BASE64_STANDARD.encode(&compressed),
        bytes.len(),
        compressed.len(),
    ))
}

/// 解压：宽松 base64 → gunzip → 文本；无效 UTF-8 用替换字符兜底。
fn decompress_text(input: &str) -> Result<String, String> {
    let payload = input.trim();
    let payload = payload
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(',').map(|(_, data)| data))
        .unwrap_or(payload);

    let cleaned: String = payload.chars().filter(|ch| !ch.is_whitespace()).collect();
    let normalized = cleaned.replace('-', "+").replace('_', "/");
    let padding = (4 - normalized.len() % 4) % 4;
    let padded = format!("{normalized}{}", "=".repeat(padding));
    let bytes = BASE64_STANDARD
        .decode(padded.as_bytes())
        .map_err(|error| error.to_string())?;

    let mut decoder = GzDecoder::new(bytes.as_slice());
    let mut raw = Vec::new();
    decoder
        .read_to_end(&mut raw)
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

/// 压缩率行：`compress_text` 的字节数差换算成百分比（可能为负，表示变大）。
#[allow(clippy::cast_precision_loss)] // 展示用精度足够
fn ratio_summary(lang: Lang, input_bytes: usize, output_bytes: usize) -> Option<String> {
    if input_bytes == 0 {
        return None;
    }
    let saved = (1.0 - output_bytes as f64 / input_bytes as f64) * 100.0;
    Some(i18n::t_with(
        lang,
        "tools.gzip_codec.ratio_text",
        &[
            ("before", &format_bytes(input_bytes)),
            ("after", &format_bytes(output_bytes)),
            ("pct", &format!("{saved:.1}")),
        ],
    ))
}

/// 字节数格式化为 B/KB/MB/GB/TB，与 Tauri 版 `formatBytes` 同口径。
#[allow(clippy::cast_precision_loss)] // 展示用精度足够
fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    if value >= 100.0 {
        format!("{value:.0} {unit}")
    } else {
        format!("{value:.1} {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_and_decompress_roundtrip_ascii() {
        let text = "Hello, Qraft! gzip roundtrip.";
        let (encoded, input_bytes, gzip_bytes) = compress_text(text).unwrap();
        assert_eq!(input_bytes, text.len());
        assert!(gzip_bytes > 0);
        assert_eq!(decompress_text(&encoded).unwrap(), text);
    }

    #[test]
    fn compress_and_decompress_roundtrip_utf8() {
        let text = "你好，Qraft！压缩与解压往返。";
        let (encoded, input_bytes, _) = compress_text(text).unwrap();
        assert_eq!(input_bytes, text.len());
        assert_eq!(decompress_text(&encoded).unwrap(), text);
    }

    #[test]
    fn decompress_rejects_invalid_base64() {
        assert!(decompress_text("not@base64#data").is_err());
    }

    #[test]
    fn decompress_rejects_non_gzip_payload() {
        let encoded = BASE64_STANDARD.encode(b"plain text, not gzip");
        assert!(decompress_text(&encoded).is_err());
    }

    #[test]
    fn decompress_accepts_whitespace_data_url_and_url_safe_base64() {
        let text = "lenient";
        let (encoded, ..) = compress_text(text).unwrap();
        let wrapped = format!(
            "data:application/gzip;base64,{}\n",
            encoded.replace('+', "-").replace('/', "_")
        );
        assert_eq!(decompress_text(&wrapped).unwrap(), text);
    }

    #[test]
    fn ratio_summary_reports_saved_percentage() {
        let summary = ratio_summary(Lang::ZhCn, 100, 40).unwrap();
        assert!(summary.contains("100 B"));
        assert!(summary.contains("40 B"));
        assert!(summary.contains("60.0"));
        assert!(ratio_summary(Lang::ZhCn, 0, 0).is_none());
    }
}
