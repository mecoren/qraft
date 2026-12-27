//! Base64 编解码（M5）：文本 / URL / CSS / HTML / Hex / Basic Auth 与文件类模式。
//!
//! 文本类模式把参数交给 `qraft-core` 的 `base64_codec`（宽松解码、URL-safe
//! 嗅探、严格模式都在后端，前端不复制规则）；文件类模式在本地读字节直接
//! 编码，避免把二进制塞进 JSON IPC。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE as BASE64_URL_SAFE};
use gpui::component::input::{InputEvent, Position};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Window, div, img, px,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n::{self, Lang};
use crate::service::tools::ToolService;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 单个模式的定义（对应 Tauri `Base64Mode`，id / 展示名 / 图标 / 后端模式一一对齐）。
#[derive(Clone, Copy)]
struct ModeSpec {
    id: &'static str,
    label: &'static str,
    label_key: Option<&'static str>,
    hint_key: &'static str,
    file: bool,
    rust_mode: &'static str,
}

impl ModeSpec {
    /// 展示名：有 i18n 键时优先本地化（文件类模式的「文件/图片/音频/视频」）。
    fn display_label(&self, lang: Lang) -> &'static str {
        self.label_key
            .map_or(self.label, |key| i18n::t(lang, key))
    }
}

const ENCODE_MODES: [ModeSpec; 10] = [
    ModeSpec {
        id: "text",
        label: "Text",
        label_key: None,
        hint_key: "tools.base64_codec.mode_encode_text_hint",
        file: false,
        rust_mode: "text",
    },
    ModeSpec {
        id: "url",
        label: "URL",
        label_key: None,
        hint_key: "tools.base64_codec.mode_encode_url_hint",
        file: false,
        rust_mode: "text",
    },
    ModeSpec {
        id: "css",
        label: "CSS",
        label_key: None,
        hint_key: "tools.base64_codec.mode_encode_css_hint",
        file: false,
        rust_mode: "text",
    },
    ModeSpec {
        id: "html",
        label: "HTML",
        label_key: None,
        hint_key: "tools.base64_codec.mode_encode_html_hint",
        file: false,
        rust_mode: "text",
    },
    ModeSpec {
        id: "hex",
        label: "Hex",
        label_key: None,
        hint_key: "tools.base64_codec.mode_encode_hex_hint",
        file: false,
        rust_mode: "hex",
    },
    ModeSpec {
        id: "file",
        label: "File",
        label_key: Some("tools.base64_codec.mode_encode_file_label"),
        hint_key: "tools.base64_codec.mode_encode_file_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "image",
        label: "Image",
        label_key: Some("tools.base64_codec.mode_encode_image_label"),
        hint_key: "tools.base64_codec.mode_encode_image_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "audio",
        label: "Audio",
        label_key: Some("tools.base64_codec.mode_encode_audio_label"),
        hint_key: "tools.base64_codec.mode_encode_audio_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "video",
        label: "Video",
        label_key: Some("tools.base64_codec.mode_encode_video_label"),
        hint_key: "tools.base64_codec.mode_encode_video_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "pdf",
        label: "PDF",
        label_key: None,
        hint_key: "tools.base64_codec.mode_encode_pdf_hint",
        file: true,
        rust_mode: "binary",
    },
];

const DECODE_MODES: [ModeSpec; 9] = [
    ModeSpec {
        id: "text",
        label: "Text",
        label_key: None,
        hint_key: "tools.base64_codec.mode_decode_text_hint",
        file: false,
        rust_mode: "text",
    },
    ModeSpec {
        id: "ascii",
        label: "ASCII",
        label_key: None,
        hint_key: "tools.base64_codec.mode_decode_ascii_hint",
        file: false,
        rust_mode: "ascii",
    },
    ModeSpec {
        id: "hex",
        label: "Hex",
        label_key: None,
        hint_key: "tools.base64_codec.mode_decode_hex_hint",
        file: false,
        rust_mode: "hex",
    },
    ModeSpec {
        id: "basic_auth",
        label: "Basic Auth",
        label_key: None,
        hint_key: "tools.base64_codec.mode_decode_basic_auth_hint",
        file: false,
        rust_mode: "basic_auth",
    },
    ModeSpec {
        id: "file",
        label: "File",
        label_key: Some("tools.base64_codec.mode_decode_file_label"),
        hint_key: "tools.base64_codec.mode_decode_file_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "image",
        label: "Image",
        label_key: Some("tools.base64_codec.mode_decode_image_label"),
        hint_key: "tools.base64_codec.mode_decode_image_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "audio",
        label: "Audio",
        label_key: Some("tools.base64_codec.mode_decode_audio_label"),
        hint_key: "tools.base64_codec.mode_decode_audio_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "video",
        label: "Video",
        label_key: Some("tools.base64_codec.mode_decode_video_label"),
        hint_key: "tools.base64_codec.mode_decode_video_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "pdf",
        label: "PDF",
        label_key: None,
        hint_key: "tools.base64_codec.mode_decode_pdf_hint",
        file: true,
        rust_mode: "binary",
    },
];

/// 文件类模式的对话框过滤器（与 Tauri `<input accept>` 对齐）。
fn mode_extensions(id: &str) -> &'static [&'static str] {
    match id {
        "image" => &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico"],
        "audio" => &["mp3", "wav", "ogg", "m4a", "flac", "aac"],
        "video" => &["mp4", "webm", "mov", "mkv", "avi"],
        "pdf" => &["pdf"],
        _ => &[],
    }
}

/// 按扩展名推断 MIME，用于 Data URL 前缀（Tauri 用 `FileReader` 的 `file.type`）。
fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// 人类可读的文件大小（与 Tauri formatBytes 同口径）。
fn format_bytes(bytes: usize) -> String {
    crate::logic::units::human_bytes(bytes as u64)
}

/// 后端告警 chip（宽松解码等）；Tauri 以琥珀色小字排在状态前。
fn alert_chips(alerts: &[String], cx: &gpui::App) -> Vec<gpui::AnyElement> {
    let warning = cx.theme().warning;
    alerts
        .iter()
        .map(|message| {
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(warning)
                .child(message.clone())
                .into_any_element()
        })
        .collect()
}

/// 解码结果状态：`输入字节 → 输出字节 · 耗时`（Tauri `bytes_unit` 同款）。
fn bytes_status(input_bytes: usize, output_bytes: usize, duration_ms: u64) -> String {
    i18n::t_with(
        i18n::current(),
        "tools.base64_codec.bytes_unit",
        &[
            ("input", &input_bytes.to_string()),
            ("output", &output_bytes.to_string()),
            ("ms", &duration_ms.to_string()),
        ],
    )
}

/// MIME → 默认文件扩展名（另存为时使用，与 Tauri `MIME_EXT` 对齐）。
fn mime_ext(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        "image/svg+xml" => "svg",
        "image/x-icon" => "ico",
        "application/pdf" => "pdf",
        "audio/mpeg" => "mp3",
        "audio/wav" => "wav",
        "audio/ogg" => "ogg",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        _ => "bin",
    }
}

/// 二进制解码结果（对应 Tauri `BinaryResult`）：嗅探 MIME + 解码字节 + 图片预览。
struct BinaryResult {
    mime: String,
    data: Vec<u8>,
    preview: Option<Arc<gpui::RenderImage>>,
}

/// 解析后端 binary 解码返回的 `extra`：`{ base64, mime, bytes }`。
fn binary_from_extra(extra: Option<&serde_json::Value>) -> Option<BinaryResult> {
    let extra = extra?;
    let base64 = extra.get("base64")?.as_str()?;
    let mime = extra.get("mime")?.as_str()?.to_string();
    // 宽松模式可能按 URL-safe 字母表归一化输出（`-` / `_`），两种字母表都试。
    let data = BASE64_STANDARD
        .decode(base64)
        .or_else(|_| BASE64_URL_SAFE.decode(base64))
        .ok()?;
    let preview = render_preview(&mime, &data);
    Some(BinaryResult {
        mime,
        data,
        preview,
    })
}

/// 图片 / PDF 预览：GPUI 的 `RenderImage` 采样 BGRA，交换 R/B 后交给渲染器；
/// PDF 解码结果渲染首页位图（hayro 纯 Rust 栅格化，上限 64MB 输入）；
/// 非图片/PDF 或解码失败时返回 `None`，预览区退化为下载卡片。
fn render_preview(mime: &str, data: &[u8]) -> Option<Arc<gpui::RenderImage>> {
    if mime == "application/pdf" {
        if data.len() > 64 * 1024 * 1024 {
            return None;
        }
        let png = crate::logic::pdf_render::render_page_png(data, 0, 1.0).ok()?;
        let mut buffer = image::load_from_memory(&png).ok()?.to_rgba8();
        for pixel in buffer.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        return Some(Arc::new(gpui::RenderImage::new(vec![
            image::Frame::new(buffer),
        ])));
    }
    if !mime.starts_with("image/") || mime == "image/svg+xml" {
        return None;
    }
    let mut buffer = image::load_from_memory(data).ok()?.to_rgba8();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Base64 工具视图。
#[allow(clippy::struct_excessive_bools)] // 方向/URL-safe/严格/十六进制/Data URL 五个正交开关
pub struct Base64View {
    encode: bool,
    encode_mode: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    decode_mode: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    url_safe: bool,
    strict: bool,
    hex_case_upper: bool,
    data_url_prefix: bool,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    file_name: Option<String>,
    file_bytes: Option<Vec<u8>>,
    /// 文件类解码的二进制结果（预览 + 另存为数据源）。
    binary: Option<BinaryResult>,
    error: Option<String>,
    status: Option<String>,
    /// 后端告警（如宽松解码）；Tauri 以琥珀色 chip 展示。
    alerts: Vec<String>,
    task: Option<gpui::Task<()>>,
    /// 异步执行中：动作按钮显示「执行中」并禁用，避免重复提交。
    loading: bool,
    _encode_sub: Subscription,
    _decode_sub: Subscription,
    _input_sub: Subscription,
    auto_task: Option<gpui::Task<()>>,
    window_handle: gpui::AnyWindowHandle,
}

impl Base64View {
    /// 跨工具 handoff：写入输入区并清空上一次结果。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.binary = None;
        self.error = None;
        self.status = None;
        self.alerts.clear();
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let encode_labels: Vec<&'static str> = ENCODE_MODES
            .iter()
            .map(|mode| mode.display_label(lang))
            .collect();
        let decode_labels: Vec<&'static str> = DECODE_MODES
            .iter()
            .map(|mode| mode.display_label(lang))
            .collect();
        let encode_mode = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(encode_labels),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let decode_mode = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(decode_labels),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("text")
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("text")
        });
        // Select 只在自己的实体里维护状态；订阅后重绘 ToolView，渲染侧才能
        // 读到新选中的模式，并在切换模式时清空上一次的输出。
        let encode_sub = cx.subscribe_in(
            &encode_mode,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<&'static str>>,
             window,
             cx| {
                if let Some(view) = this.base64_mut() {
                    view.reset_workspace(window, cx);
                    view.schedule_auto_run(cx);
                }
                cx.notify();
            },
        );
        let decode_sub = cx.subscribe_in(
            &decode_mode,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<&'static str>>,
             window,
             cx| {
                if let Some(view) = this.base64_mut() {
                    view.reset_workspace(window, cx);
                    view.schedule_auto_run(cx);
                }
                cx.notify();
            },
        );
        // 文本类模式与 Tauri 一致：输入停顿 400ms 自动执行，清空时立即清空输出。
        let input_sub = cx.subscribe(
            &input,
            |this: &mut ToolView, _window, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                if let Some(view) = this.base64_mut() {
                    view.schedule_auto_run(cx);
                }
            },
        );
        Self {
            encode: false,
            encode_mode,
            decode_mode,
            url_safe: false,
            strict: false,
            hex_case_upper: false,
            data_url_prefix: true,
            input,
            output,
            file_name: None,
            file_bytes: None,
            binary: None,
            error: None,
            status: None,
            alerts: Vec::new(),
            task: None,
            loading: false,
            _encode_sub: encode_sub,
            _decode_sub: decode_sub,
            _input_sub: input_sub,
            auto_task: None,
            window_handle: window.window_handle(),
        }
    }

    /// 文本输入停顿 400ms 后自动执行；重复调用会取消上一轮计时（防抖）。
    ///
    /// 文件类编码需要用户先选文件，不自动执行；文件类解码（粘贴 Base64）
    /// 与 Tauri 一致走同一防抖，自动解析出预览。
    fn schedule_auto_run(&mut self, cx: &Context<ToolView>) {
        if self.encode && self.is_file_mode(cx) {
            return;
        }
        self.auto_task.take();
        let executor = cx.background_executor().clone();
        let handle = self.window_handle;
        self.auto_task = Some(cx.spawn(async move |this, cx| {
            executor.timer(Duration::from_millis(400)).await;
            let _ = handle.update(cx, |_, window, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    if let Some(view) = this.base64_mut()
                        && !(view.encode && view.is_file_mode(cx))
                    {
                        if view.is_file_mode(cx) {
                            view.run_binary(window, cx);
                        } else {
                            view.run_text(window, cx);
                        }
                    }
                });
            });
        }));
    }

    /// 清空执行产物（输出 / 告警 / 状态 / 文件信息 / 二进制预览），输入文本保留。
    fn reset_workspace(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.status = None;
        self.alerts.clear();
        self.file_name = None;
        self.file_bytes = None;
        self.binary = None;
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    fn mode_index(&self, cx: &gpui::App) -> usize {
        let state = if self.encode {
            &self.encode_mode
        } else {
            &self.decode_mode
        };
        state
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row)
    }

    fn mode(&self, cx: &gpui::App) -> ModeSpec {
        let modes: &[ModeSpec] = if self.encode {
            &ENCODE_MODES
        } else {
            &DECODE_MODES
        };
        modes[self.mode_index(cx).min(modes.len() - 1)]
    }

    fn is_file_mode(&self, cx: &gpui::App) -> bool {
        self.mode(cx).file
    }

    /// 全局 Ctrl+Enter：按当前模式执行编解码（文本或文件）。
    pub fn shortcut_execute(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.run(window, cx);
    }

    /// 全局 Ctrl+L：清空输入与上一次结果（文件模式下并清空已选文件）。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.set_handoff_text(String::new(), window, cx);
        self.file_name = None;
        self.file_bytes = None;
    }

    /// 全局 Ctrl+Shift+C：复制文本输出；空输出不覆盖剪贴板。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 执行文本模式（经后端）或文件模式（本地编码 / 后端二进制解码）。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.status = None;
        self.alerts.clear();
        if !self.is_file_mode(cx) {
            self.run_text(window, cx);
            return;
        }
        if !self.encode {
            self.run_binary(window, cx);
            return;
        }
        let Some(bytes) = self.file_bytes.clone() else {
            return;
        };
        let started = Instant::now();
        let encoded = BASE64_STANDARD.encode(&bytes);
        let text = if self.data_url_prefix {
            let name = self.file_name.as_deref().unwrap_or_default();
            format!("data:{};base64,{encoded}", mime_of(name))
        } else {
            encoded
        };
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.status = Some(bytes_status(bytes.len(), text.len(), elapsed_ms));
        self.output
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    fn run_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        let Some(service) = ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
            cx.notify();
            return;
        };
        let mode = self.mode(cx);
        let mut params = std::collections::HashMap::new();
        params.insert(
            "action".to_string(),
            serde_json::Value::String(if self.encode { "encode" } else { "decode" }.into()),
        );
        params.insert(
            "mode".to_string(),
            serde_json::Value::String(mode.rust_mode.into()),
        );
        params.insert(
            "url_safe".to_string(),
            serde_json::Value::Bool(self.url_safe),
        );
        params.insert("strict".to_string(), serde_json::Value::Bool(self.strict));
        if !self.encode && mode.id == "hex" {
            params.insert(
                "hex_case".to_string(),
                serde_json::Value::String(if self.hex_case_upper { "upper" } else { "lower" }.into()),
            );
        }
        let input = crate::service::tools::input_text(text, params);
        let output_state = self.output.clone();
        self.loading = true;
        cx.notify();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("base64_codec", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.base64_mut() else {
                    return;
                };
                view.task = None;
                view.loading = false;
                match result {
                    Ok(out) => {
                        output_state.update(cx, |state, cx| {
                            state.set_value(&out.text, window, cx);
                        });
                        view.status = out.meta.as_ref().map(|meta| {
                            bytes_status(meta.input_bytes, meta.output_bytes, meta.duration_ms)
                        });
                        view.alerts = out
                            .alerts
                            .iter()
                            .map(|alert| alert.message.clone())
                            .collect();
                        view.error = None;
                    }
                    Err(error) => {
                        output_state.update(cx, |state, cx| {
                            state.set_value("", window, cx);
                        });
                        view.alerts.clear();
                        view.error = Some(i18n::t_with(
                            i18n::current(),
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

    /// 文件类解码：经后端校验 base64 并嗅探 MIME，结果转成预览 + 另存为数据源。
    fn run_binary(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        self.status = None;
        self.alerts.clear();
        if text.trim().is_empty() {
            self.binary = None;
            self.error = None;
            cx.notify();
            return;
        }
        let Some(service) = ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
            cx.notify();
            return;
        };
        let mut params = std::collections::HashMap::new();
        params.insert(
            "action".to_string(),
            serde_json::Value::String("decode".into()),
        );
        params.insert(
            "mode".to_string(),
            serde_json::Value::String("binary".into()),
        );
        params.insert(
            "url_safe".to_string(),
            serde_json::Value::Bool(self.url_safe),
        );
        params.insert("strict".to_string(), serde_json::Value::Bool(self.strict));
        let input = crate::service::tools::input_text(text, params);
        self.loading = true;
        cx.notify();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("base64_codec", input).await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.base64_mut() else {
                    return;
                };
                view.task = None;
                view.loading = false;
                match result {
                    Ok(out) => {
                        if let Some(binary) = binary_from_extra(out.extra.as_ref()) {
                            view.binary = Some(binary);
                            view.error = None;
                        } else {
                            view.binary = None;
                            view.error = Some(i18n::t(
                                i18n::current(),
                                "tools.base64_codec.binary_invalid_response",
                            )
                            .to_string());
                        }
                    }
                    Err(error) => {
                        view.binary = None;
                        view.error = Some(i18n::t_with(
                            i18n::current(),
                            "tools.base64_codec.error_decode_prefix",
                            &[("message", &error.to_string())],
                        ));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 文件类编码：选择文件并读入内存。
    /// 拖入文件：仅编码方向的文件类模式接收，读入后立即编码。
    fn load_dropped(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if !self.encode || !self.is_file_mode(cx) {
            return;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                self.file_name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned());
                self.file_bytes = Some(bytes);
                self.error = None;
                self.run(window, cx);
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.base64_codec.read_failed",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
            }
        }
    }

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let mode = self.mode(cx);
        let mut dialog = rfd::FileDialog::new();
        let extensions = mode_extensions(mode.id);
        if !extensions.is_empty() {
            dialog = dialog.add_filter(mode.display_label(i18n::current()), extensions);
        }
        let Some(path) = dialog.pick_file() else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.file_name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned());
                self.file_bytes = Some(bytes);
                self.error = None;
                self.run(window, cx);
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.base64_codec.read_failed",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 文件类解码：把预览中的二进制写入用户选择的路径。
    fn save_binary(&mut self, cx: &mut Context<ToolView>) {
        let Some(binary) = self.binary.as_ref() else {
            return;
        };
        let ext = mime_ext(&binary.mime);
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("decoded.{ext}"))
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, &binary.data) {
            Ok(()) => {
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    "tools.base64_codec.saved_to_path",
                    &[("path", &path.display().to_string())],
                ));
                self.error = None;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.base64_codec.save_failed",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 错误条：解析后端 `[offset=N]` 标记，给出行列并支持点击定位。
    fn error_banner(&self, error: &str, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let Some(offset) = parse_error_offset(error) else {
            return config::error_banner(error, cx);
        };
        let text = self.input.read(cx).value().to_string();
        let (line, character) = line_col(&text, offset);
        let message = strip_error_offset(error);
        div()
            .id("base64-error-location")
            .m(px(12.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme.danger)
            .bg(theme.danger.opacity(0.1))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .cursor_pointer()
            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.base64_mut() {
                    view.input.update(cx, |state, cx| {
                        state.set_cursor_position(Position { line, character }, window, cx);
                    });
                }
            }))
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.danger)
                    .child(message),
            )
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        i18n::current(),
                        "tools.base64_codec.error_location",
                        &[
                            ("line", &(line + 1).to_string()),
                            ("column", &(character + 1).to_string()),
                        ],
                    )),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let mode = self.mode(cx);
        let file_kind = mode.file;
        let file_encode = file_kind && self.encode;

        let direction = TabBar::new("base64-direction")
            .small()
            .segmented()
            .selected_index(usize::from(!self.encode))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.base64_mut() {
                    view.encode = *index == 0;
                    view.reset_workspace(window, cx);
                    // 切方向后模式回到该方向的第一个（Text），与 Tauri 一致。
                    let state = if view.encode {
                        &view.encode_mode
                    } else {
                        &view.decode_mode
                    };
                    let state = state.clone();
                    state.update(cx, |state, cx| {
                        state.set_selected_index(Some(IndexPath::default().row(0)), window, cx);
                    });
                    // 文本输入非空时立即按新方向重算（与 Tauri 一致）。
                    let has_input = !view.input.read(cx).value().trim().is_empty();
                    if has_input && !view.is_file_mode(cx) {
                        view.run(window, cx);
                    }
                }
                cx.notify();
            }))
            .child(
                Tab::new()
                    .prefix(
                        div().mr(px(4.)).child(
                            Icon::empty()
                                .path(crate::ui::icon_path("arrow-up-from-line"))
                                .size(px(14.)),
                        ),
                    )
                    .label(i18n::t(lang, "tools.base64_codec.tab_encode")),
            )
            .child(
                Tab::new()
                    .prefix(
                        div().mr(px(4.)).child(
                            Icon::empty()
                                .path(crate::ui::icon_path("arrow-down-to-line"))
                                .size(px(14.)),
                        ),
                    )
                    .label(i18n::t(lang, "tools.base64_codec.tab_decode")),
            );

        let row_direction = config::config_row_icon(
            "binary",
            i18n::t(lang, "tools.base64_codec.label_direction"),
            Some(i18n::t(lang, "tools.base64_codec.direction_hint")),
            direction.into_any_element(),
            cx,
        );

        let mut mode_controls = div().flex().flex_wrap().items_center().gap(px(8.));
        if !file_kind {
            mode_controls = mode_controls
                .child(labeled_switch(
                    "base64-urlsafe",
                    i18n::t(lang, "tools.base64_codec.url_safe_label"),
                    self.url_safe,
                    |view, checked| view.url_safe = checked,
                    cx,
                ))
                .child(group_divider(cx));
        }
        if !self.encode && mode.id == "hex" {
            mode_controls = mode_controls
                .child(labeled_switch(
                    "base64-hexcase",
                    i18n::t(lang, "tools.base64_codec.hex_case_upper_label"),
                    self.hex_case_upper,
                    |view, checked| view.hex_case_upper = checked,
                    cx,
                ))
                .child(group_divider(cx));
        }
        if self.encode && file_kind {
            mode_controls = mode_controls
                .child(labeled_switch(
                    "base64-dataurl",
                    i18n::t(lang, "tools.base64_codec.data_url_prefix_aria"),
                    self.data_url_prefix,
                    |view, checked| view.data_url_prefix = checked,
                    cx,
                ))
                .child(group_divider(cx));
        }
        if !self.encode && !file_kind {
            mode_controls = mode_controls
                .child(labeled_switch(
                    "base64-strict",
                    i18n::t(lang, "tools.base64_codec.strict_label"),
                    self.strict,
                    |view, checked| view.strict = checked,
                    cx,
                ))
                .child(group_divider(cx));
        }
        mode_controls = mode_controls.child(
            div()
                .w(px(144.))
                .flex_shrink_0()
                .child(
                    Select::new(if self.encode {
                        &self.encode_mode
                    } else {
                        &self.decode_mode
                    })
                    .small(),
                ),
        );
        let row_mode = config::config_row_icon(
            "binary",
            i18n::t(lang, "tools.base64_codec.label_mode"),
            Some(i18n::t(lang, mode.hint_key)),
            mode_controls.into_any_element(),
            cx,
        );

        let run_action = config::header_action_disabled(
            "base64-run",
            i18n::t(
                lang,
                if self.loading {
                    "tools.base64_codec.executing"
                } else {
                    "tools.base64_codec.execute"
                },
            ),
            Some("play"),
            self.loading,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.base64_mut() {
                    view.run(window, cx);
                }
            }),
        );
        let copy_action = config::header_action(
            "base64-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.base64_mut() {
                    let value = view.output.read(cx).value().to_string();
                    if !value.is_empty() {
                        crate::ui::toast_bus::copy(value, cx);
                    }
                }
            }),
        );

        let input_title = if file_encode {
            i18n::t(lang, "tools.base64_codec.file_section_title")
        } else if !self.encode && file_kind {
            i18n::t(lang, "tools.base64_codec.input_title_base64")
        } else {
            i18n::t(lang, "tools.base64_codec.input_title")
        };
        let input_text = self.input.read(cx).value();
        let input_cursor = self.input.read(cx).cursor_position();
        let (input_chars, input_crlf) = config::text_metrics(&input_text);
        let input_status = config::editor_status_metrics(
            input_chars,
            input_cursor.line + 1,
            input_cursor.character + 1,
            2,
            if input_crlf { "CRLF" } else { "LF" },
            cx,
        );
        let input_pane = if file_encode {
            let (icon, hint, info) = if let Some(bytes) = self.file_bytes.as_ref() {
                let name = self.file_name.clone().unwrap_or_default();
                (
                    "file-check",
                    String::new(),
                    format!(
                        "{name} · {} · {}",
                        format_bytes(bytes.len()),
                        mime_of(&name)
                    ),
                )
            } else {
                (
                    mode.icon(),
                    i18n::t(lang, mode.hint_key).to_string(),
                    String::new(),
                )
            };
            let mut empty = div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(28.))
                        .text_color(theme.muted_foreground),
                );
            if !hint.is_empty() {
                empty = empty.child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(hint),
                );
            }
            if !info.is_empty() {
                empty = empty.child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(info),
                );
            }
            config::text_pane(
                input_title.to_string(),
                vec![config::header_action(
                    "base64-pick",
                    i18n::t(lang, "tools.base64_codec.choose_file"),
                    Some("folder-open"),
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.base64_mut() {
                            view.pick_file(window, cx);
                        }
                    }),
                )],
                empty.into_any_element(),
                cx,
            )
        } else {
            let body = div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::editor(&self.input, false))
                .into_any_element();
            config::editor_pane(input_title.to_string(), vec![run_action], body, input_status, cx)
        };

        let output_text = self.output.read(cx).value();
        let (output_chars, output_crlf) = config::text_metrics(&output_text);
        let output_status = config::editor_status_metrics(
            output_chars,
            1,
            1,
            2,
            if output_crlf { "CRLF" } else { "LF" },
            cx,
        );
        let output_pane = if !self.encode && file_kind {
            let mut preview_actions: Vec<gpui::AnyElement> = Vec::new();
            if let Some(status) = self.status.as_ref() {
                preview_actions.push(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(status.clone())
                        .into_any_element(),
                );
            }
            preview_actions.extend(alert_chips(&self.alerts, cx));
            preview_actions.push(config::header_action_disabled(
                "base64-save",
                i18n::t(lang, "tools.base64_codec.save_as"),
                Some("save"),
                self.binary.is_none(),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.base64_mut() {
                        view.save_binary(cx);
                    }
                }),
            ));
            let preview_body = if let Some(error) = self.error.as_ref() {
                div()
                    .id("base64-error-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.error_banner(error, cx))
                    .into_any_element()
            } else if let Some(binary) = self.binary.as_ref() {
                binary_preview(binary, cx)
            } else {
                config::empty_hint(i18n::t(lang, mode.hint_key), cx)
            };
            config::text_pane(
                i18n::t(lang, "tools.base64_codec.preview_title").to_string(),
                preview_actions,
                preview_body,
                cx,
            )
        } else {
            let mut output_actions: Vec<gpui::AnyElement> = Vec::new();
            if let Some(status) = self.status.as_ref() {
                output_actions.push(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(status.clone())
                        .into_any_element(),
                );
            }
            output_actions.extend(alert_chips(&self.alerts, cx));
            if let Some(send) =
                config::send_to_menu("base64-send", &output_text, "base64_codec", cx)
            {
                output_actions.push(send);
            }
            output_actions.push(copy_action);
            let output_body = if let Some(error) = self.error.as_ref() {
                div()
                    .id("base64-error-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(self.error_banner(error, cx))
                    .into_any_element()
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
                            .child(config::editor(&self.output, true)),
                    )
                    .into_any_element()
            };
            let output_title = if self.encode && file_kind {
                i18n::t(lang, "tools.base64_codec.output_title_base64")
            } else {
                i18n::t(lang, "tools.base64_codec.output_title")
            };
            config::editor_pane(
                output_title.to_string(),
                output_actions,
                output_body,
                output_status,
                cx,
            )
        };

        let split = config::split_half(
            "base64-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane,
            cx,
        );

        div()
            .id("base64-codec")
            .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                style.bg(cx.theme().accent)
            })
            .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                if let Some(view) = this.base64_mut() {
                    view.load_dropped(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.base64_codec.section_hint"),
                vec![row_direction, row_mode],
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 二进制预览：图片与 PDF 首页直接渲染，音视频 / 未知类型显示下载卡片
/// （GPUI 无内嵌媒体播放器，卡片承载 MIME 与体积，另存为仍在标题栏）。
fn binary_preview(binary: &BinaryResult, cx: &Context<ToolView>) -> gpui::AnyElement {
    let theme = cx.theme();
    let container = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(12.));
    if let Some(preview) = binary.preview.as_ref() {
        return container
            .child(
                img(preview.clone())
                    .max_w_full()
                    .max_h_full()
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element();
    }
    let ext = mime_ext(&binary.mime);
    container
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .p(px(24.))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("file-down"))
                        .size(px(40.))
                        .text_color(theme.primary),
                )
                .child(
                    div()
                        .text_size(gpui::rems(14.0 / 15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(format!("decoded.{ext}")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(
                            div()
                                .rounded(px(6.))
                                .bg(theme.secondary)
                                .px(px(6.))
                                .py(px(2.))
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.muted_foreground)
                                .child(binary.mime.clone()),
                        )
                        .child(format_bytes(binary.data.len())),
                ),
        )
        .into_any_element()
}

impl ModeSpec {
    /// 文件类模式的拖放区图标（与 Tauri Lucide 图标语义一致）。
    fn icon(&self) -> &'static str {
        match self.id {
            "image" => "image",
            "audio" => "music",
            "video" => "video",
            "pdf" => "file-type",
            "hex" => "hash",
            "basic_auth" => "key-round",
            "ascii" | "text" => "file-text",
            _ => "folder-open",
        }
    }
}

/// 配置行里的「文字 + 开关」组（Tauri 模式行内联开关）。
fn labeled_switch(
    id: &'static str,
    label: &'static str,
    checked: bool,
    set: impl Fn(&mut Base64View, bool) + 'static,
    cx: &Context<ToolView>,
) -> gpui::AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.foreground)
                .child(label),
        )
        .child(Switch::new(id).checked(checked).on_click(cx.listener(
            move |this: &mut ToolView, next: &bool, _: &mut Window, cx: &mut Context<ToolView>| {
                if let Some(view) = this.base64_mut() {
                    set(view, *next);
                }
                cx.notify();
            },
        )))
        .into_any_element()
}

/// 模式行内联分组之间的 1px 竖向分隔条。
fn group_divider(cx: &gpui::App) -> gpui::AnyElement {
    div()
        .w(px(1.))
        .h(px(16.))
        .bg(cx.theme().border)
        .into_any_element()
}

/// 从后端错误文本解析 `[offset=N]`（原始输入字节偏移）。
fn parse_error_offset(error: &str) -> Option<usize> {
    let marker = error.rsplit_once("[offset=")?.1;
    marker.trim_end_matches(']').parse().ok()
}

/// 去掉错误文本里的 `[offset=N]` 标记（行列 chip 已单独展示）。
fn strip_error_offset(error: &str) -> String {
    error
        .split_once(" [offset=")
        .map_or_else(|| error.to_string(), |(head, _)| head.to_string())
}

/// 字节偏移 → 0 基（行，列）；列按字符计数。
fn line_col(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let mut line = 0_u32;
    let mut column = 0_u32;
    for (index, ch) in text.char_indices() {
        if index >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::{
        BASE64_STANDARD, binary_from_extra, line_col, mime_ext, parse_error_offset,
        render_preview, strip_error_offset,
    };
    use base64::Engine as _;

    #[test]
    fn parses_and_strips_offset_marker() {
        let error = "invalid base64 character [offset=12]";
        assert_eq!(parse_error_offset(error), Some(12));
        assert_eq!(strip_error_offset(error), "invalid base64 character");
        assert_eq!(parse_error_offset("no marker"), None);
    }

    #[test]
    fn maps_byte_offset_to_line_and_column() {
        let text = "abc\ndef\nghi";
        assert_eq!(line_col(text, 0), (0, 0));
        assert_eq!(line_col(text, 2), (0, 2));
        assert_eq!(line_col(text, 4), (1, 0));
        assert_eq!(line_col(text, 6), (1, 2));
        assert_eq!(line_col(text, 99), (2, 3));
    }

    #[test]
    fn parses_binary_extra_and_falls_back_to_card_preview() {
        let data = [0x89_u8, 0x50, 0x4E, 0x47];
        let extra = serde_json::json!({
            "base64": BASE64_STANDARD.encode(data),
            "mime": "image/png",
            "bytes": data.len(),
        });
        let binary = binary_from_extra(Some(&extra)).expect("valid binary extra");
        assert_eq!(binary.mime, "image/png");
        assert_eq!(binary.data, data.to_vec());
        // 不完整的 PNG 无法解码为预览图，退化为下载卡片（preview 为空）。
        assert!(binary.preview.is_none());
        assert!(binary_from_extra(None).is_none());
        assert!(binary_from_extra(Some(&serde_json::json!({}))).is_none());

        // 宽松模式可能归一化为 URL-safe 字母表，STANDARD 解不了也要能回退。
        let url_safe = serde_json::json!({
            "base64": "-_-_",
            "mime": "application/octet-stream",
            "bytes": 3,
        });
        let binary = binary_from_extra(Some(&url_safe)).expect("url-safe extra");
        assert_eq!(binary.data.len(), 3);
    }

    #[test]
    fn renders_first_page_preview_for_decoded_pdf() {
        let bytes = include_bytes!("../../../../desktop-nsh/assets/fixtures/sample.pdf");
        let preview = render_preview("application/pdf", bytes);
        assert!(preview.is_some(), "PDF decode should render first page preview");
        // 损坏或空数据回退下载卡片，不 panic。
        assert!(render_preview("application/pdf", b"not a pdf").is_none());
    }

    #[test]
    fn maps_mime_to_default_extension() {
        assert_eq!(mime_ext("image/jpeg"), "jpg");
        assert_eq!(mime_ext("audio/mpeg"), "mp3");
        assert_eq!(mime_ext("application/pdf"), "pdf");
        assert_eq!(mime_ext("application/octet-stream"), "bin");
    }
}
