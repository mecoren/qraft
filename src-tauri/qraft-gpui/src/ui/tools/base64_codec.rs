//! Base64 编解码（M5）：文本 / URL / CSS / HTML / Hex / Basic Auth 与文件类模式。
//!
//! 文本类模式把参数交给 `qraft-core` 的 `base64_codec`（宽松解码、URL-safe
//! 嗅探、严格模式都在后端，前端不复制规则）；文件类模式在本地读字节直接
//! 编码，避免把二进制塞进 JSON IPC。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use gpui::component::input::{Editor, EditorState, InputEvent, Position};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use std::time::Duration;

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
        label: "文件",
        label_key: Some("tools.base64_codec.mode_encode_file_label"),
        hint_key: "tools.base64_codec.mode_encode_file_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "image",
        label: "图片",
        label_key: Some("tools.base64_codec.mode_encode_image_label"),
        hint_key: "tools.base64_codec.mode_encode_image_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "audio",
        label: "音频",
        label_key: Some("tools.base64_codec.mode_encode_audio_label"),
        hint_key: "tools.base64_codec.mode_encode_audio_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "video",
        label: "视频",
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
        label: "文件",
        label_key: Some("tools.base64_codec.mode_decode_file_label"),
        hint_key: "tools.base64_codec.mode_decode_file_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "image",
        label: "图片",
        label_key: Some("tools.base64_codec.mode_decode_image_label"),
        hint_key: "tools.base64_codec.mode_decode_image_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "audio",
        label: "音频",
        label_key: Some("tools.base64_codec.mode_decode_audio_label"),
        hint_key: "tools.base64_codec.mode_decode_audio_hint",
        file: true,
        rust_mode: "binary",
    },
    ModeSpec {
        id: "video",
        label: "视频",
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

/// 人类可读的文件大小（与 Tauri formatBytes 对齐：B / KB / MB）。
fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let whole = bytes / 1024;
    let tenths = (bytes % 1024) * 10 / 1024;
    if whole < 1024 {
        return format!("{whole}.{tenths} KB");
    }
    let mb = bytes / (1024 * 1024);
    let mb_tenths = (bytes % (1024 * 1024)) * 10 / (1024 * 1024);
    format!("{mb}.{mb_tenths} MB")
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
    error: Option<String>,
    status: Option<String>,
    task: Option<gpui::Task<()>>,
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
        self.error = None;
        self.status = None;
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
        let encode_sub = cx.subscribe(
            &encode_mode,
            |this: &mut ToolView, _window, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.base64_mut() {
                    view.reset_workspace();
                    view.schedule_auto_run(cx);
                }
                cx.notify();
            },
        );
        let decode_sub = cx.subscribe(
            &decode_mode,
            |this: &mut ToolView, _window, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.base64_mut() {
                    view.reset_workspace();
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
            data_url_prefix: false,
            input,
            output,
            file_name: None,
            file_bytes: None,
            error: None,
            status: None,
            task: None,
            _encode_sub: encode_sub,
            _decode_sub: decode_sub,
            _input_sub: input_sub,
            auto_task: None,
            window_handle: window.window_handle(),
        }
    }

    /// 文本输入停顿 400ms 后自动执行；重复调用会取消上一轮计时（防抖）。
    fn schedule_auto_run(&mut self, cx: &Context<ToolView>) {
        if self.is_file_mode(cx) {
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
                        && !view.is_file_mode(cx)
                    {
                        view.run_text(window, cx);
                    }
                });
            });
        }));
    }

    /// 清空执行产物（输出 / 状态 / 文件信息），输入文本保留。
    fn reset_workspace(&mut self) {
        self.error = None;
        self.status = None;
        self.file_name = None;
        self.file_bytes = None;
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

    /// 执行文本模式（经后端）或文件模式（本地读写）。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.status = None;
        if !self.encode && self.is_file_mode(cx) {
            self.save_decoded(cx);
            return;
        }
        if !self.is_file_mode(cx) {
            self.run_text(window, cx);
            return;
        }
        let Some(bytes) = self.file_bytes.clone() else {
            return;
        };
        let encoded = BASE64_STANDARD.encode(&bytes);
        let text = if self.data_url_prefix {
            let name = self.file_name.as_deref().unwrap_or_default();
            format!("data:{};base64,{encoded}", mime_of(name))
        } else {
            encoded
        };
        self.status = Some(format_bytes(bytes.len()));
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
            self.error = Some("工具执行服务初始化失败".into());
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
            dialog = dialog.add_filter(mode.label, extensions);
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

    /// 文件类解码：保存到用户选择的路径。
    fn save_decoded(&mut self, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        let cleaned = text
            .trim()
            .rsplit_once(',')
            .map_or_else(|| text.trim(), |(_, tail)| tail.trim());
        let bytes = match BASE64_STANDARD.decode(cleaned.replace(char::is_whitespace, "").as_bytes())
        {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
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
                    .text_size(px(12.))
                    .text_color(theme.danger)
                    .child(message),
            )
            .child(
                div()
                    .text_size(px(11.))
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
                    view.reset_workspace();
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

        let run_action = config::header_action(
            "base64-run",
            i18n::t(lang, "tools.base64_codec.execute"),
            Some("play"),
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
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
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
        let input_text = self.input.read(cx).value().to_string();
        let input_cursor = self.input.read(cx).cursor_position();
        let input_status = config::editor_status(
            &input_text,
            input_cursor.line + 1,
            input_cursor.character + 1,
            2,
            eol_of(&input_text),
            cx,
        );
        let input_pane = if file_encode {
            let (icon, hint, info) = if let Some(bytes) = self.file_bytes.as_ref() {
                let name = self.file_name.clone().unwrap_or_default();
                (
                    "file-check",
                    String::new(),
                    format!("{name} · {}", format_bytes(bytes.len())),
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
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(hint),
                );
            }
            if !info.is_empty() {
                empty = empty.child(
                    div()
                        .text_size(px(12.))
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
                .child(Editor::new(&self.input).h_full().w_full())
                .into_any_element();
            config::editor_pane(input_title.to_string(), vec![run_action], body, input_status, cx)
        };

        let output_text = self.output.read(cx).value().to_string();
        let output_status = config::editor_status(&output_text, 1, 1, 2, eol_of(&output_text), cx);
        let mut output_actions: Vec<gpui::AnyElement> = Vec::new();
        if let Some(status) = self.status.as_ref() {
            output_actions.push(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(status.clone())
                    .into_any_element(),
            );
        }
        if let Some(send) = config::send_to_menu("base64-send", &output_text, "base64_codec", cx) {
            output_actions.push(send);
        }
        output_actions.push(copy_action);
        if !self.encode && file_kind {
            output_actions.push(config::header_action(
                "base64-save",
                i18n::t(lang, "tools.base64_codec.save_as"),
                Some("save"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.base64_mut() {
                        view.save_decoded(cx);
                    }
                }),
            ));
        }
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
                        .child(Editor::new(&self.output).readonly(true).h_full().w_full()),
                )
                .into_any_element()
        };
        let output_title = if self.encode && file_kind {
            i18n::t(lang, "tools.base64_codec.output_title_base64")
        } else {
            i18n::t(lang, "tools.base64_codec.output_title")
        };
        let output_pane = config::editor_pane(
            output_title.to_string(),
            output_actions,
            output_body,
            output_status,
            cx,
        );

        let split = config::split_half(
            "base64-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane,
            cx,
        );

        div()
            .id("base64-codec")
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
                .text_size(px(12.))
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

/// 按内容推断行尾序列（有 CRLF 即 CRLF）。
fn eol_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "CRLF" } else { "LF" }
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
    use super::{line_col, parse_error_offset, strip_error_offset};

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
}
