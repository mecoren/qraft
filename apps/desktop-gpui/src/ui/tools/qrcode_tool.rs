//! 二维码工具（GPUI 视图）。
//!
//! 左侧输入文本实时生成二维码，右侧上半区预览、下半区读取本地图片并展示
//! 解码结果。生成用 `qrcode`（纠错等级可选、模块尺寸 4..16、静区 4 模块），
//! 读取用 `rqrr`，落盘走 `rfd` 保存对话框。纯逻辑放在文件顶部，视图只负责
//! 收集参数、转换 `RenderImage` 与展示。

// `_subscriptions` / `_tick` 是「持有即生效」的守卫字段，保留前缀表达用途。
#![allow(clippy::used_underscore_binding)]


// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use std::path::Path;
use std::fmt::Write as _;
use std::sync::Arc;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{InputEvent};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Window, div, img, px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 二维码四周的静区宽度（模块数）。
/// 静区宽度（模块数）：与 Tauri `QRCode.toDataURL(..., { margin: 2 })` 一致。
const QUIET_ZONE: u32 = 2;
/// 模块尺寸下限 / 上限。
const MIN_SCALE: u32 = 4;
const MAX_SCALE: u32 = 16;
/// 预览最长边（预览按模块尺寸缩放，PNG 导出固定 [`EXPORT_PNG_PX`]）。
const MAX_PREVIEW_PX: f32 = 320.;
/// PNG 导出边长（与 Tauri 的 1024px 导出一致）。
const EXPORT_PNG_PX: u32 = 1024;
const EC_OPTIONS: [&str; 4] = ["L", "M", "Q", "H"];
const SCALE_OPTIONS: [&str; 6] = ["4", "6", "8", "10", "12", "16"];

/// 纠错等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EcLevel {
    L,
    M,
    Q,
    H,
}

impl EcLevel {
    fn parse(value: &str) -> Self {
        match value {
            "L" => Self::L,
            "Q" => Self::Q,
            "H" => Self::H,
            _ => Self::M,
        }
    }

    const fn to_qrcode(self) -> qrcode::EcLevel {
        match self {
            Self::L => qrcode::EcLevel::L,
            Self::M => qrcode::EcLevel::M,
            Self::Q => qrcode::EcLevel::Q,
            Self::H => qrcode::EcLevel::H,
        }
    }
}

/// 工具模式：生成 / 读取（与 Tauri 的两个 Tab 一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QrMode {
    Generate,
    Scan,
}

/// 生成后的模块矩阵（不含静区）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct QrMatrix {
    width: usize,
    modules: Vec<bool>,
}

/// 从文本生成模块矩阵。
fn generate_matrix(data: &str, ec: EcLevel) -> Result<QrMatrix, String> {
    let code = qrcode::QrCode::with_error_correction_level(data.as_bytes(), ec.to_qrcode())
        .map_err(|error| error.to_string())?;
    let width = code.width();
    let modules = code
        .to_colors()
        .into_iter()
        .map(|color| color == qrcode::Color::Dark)
        .collect();
    Ok(QrMatrix { width, modules })
}

/// 把模块矩阵渲染成 RGBA 图片（深色模块黑、浅色模块白，四周补静区）。
#[allow(clippy::cast_possible_truncation)] // QR 边长 ≤ 177，缩放 ≤ 16
fn render_matrix(matrix: &QrMatrix, scale: u32, quiet: u32) -> image::RgbaImage {
    let width = matrix.width as u32;
    let side = (width + quiet * 2) * scale;
    let dark = image::Rgba([0, 0, 0, 255]);
    let light = image::Rgba([255, 255, 255, 255]);
    let mut output = image::RgbaImage::from_pixel(side, side, light);

    for y in 0..width {
        for x in 0..width {
            let index = (y * width + x) as usize;
            if !matrix.modules.get(index).copied().unwrap_or(false) {
                continue;
            }
            let left = (x + quiet) * scale;
            let top = (y + quiet) * scale;
            for dy in 0..scale {
                for dx in 0..scale {
                    output.put_pixel(left + dx, top + dy, dark);
                }
            }
        }
    }
    output
}

/// 生成矩阵与图片；空文本由调用方先拦掉（空态不是错误）。
fn render_qr(data: &str, ec: EcLevel, scale: u32) -> Result<(QrMatrix, image::RgbaImage), String> {
    let matrix = generate_matrix(data, ec)?;
    let image = render_matrix(&matrix, scale, QUIET_ZONE);
    Ok((matrix, image))
}

/// 解码失败类型：没找到二维码 vs. 找到了但内容无法解码。
#[derive(Debug)]
enum DecodeError {
    NotFound,
    Decode(String),
}

/// 从灰度图识别并解码二维码。
fn decode_luma(luma: image::GrayImage) -> Result<String, DecodeError> {
    let mut prepared = rqrr::PreparedImage::prepare(luma);
    let grids = prepared.detect_grids();
    let Some(grid) = grids.first() else {
        return Err(DecodeError::NotFound);
    };
    grid.decode()
        .map(|(_meta, content)| content)
        .map_err(|error| DecodeError::Decode(error.to_string()))
}

/// 读取图片文件并解码。
#[derive(Debug)]
enum FileDecodeError {
    Image(String),
    Decode(DecodeError),
}

fn decode_file(path: &Path) -> Result<String, FileDecodeError> {
    let image = image::open(path).map_err(|error| FileDecodeError::Image(error.to_string()))?;
    decode_luma(image.to_luma8()).map_err(FileDecodeError::Decode)
}

/// RGBA → GPUI `RenderImage`；GPUI 需要 BGRA，交换红蓝通道。
fn to_render_image(rgba: image::RgbaImage) -> Arc<gpui::RenderImage> {
    let mut frame = image::Frame::new(rgba);
    for pixel in frame.buffer_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(gpui::RenderImage::new(vec![frame]))
}

fn parse_scale(value: &str) -> u32 {
    value
        .parse::<u32>()
        .unwrap_or(8)
        .clamp(MIN_SCALE, MAX_SCALE)
}

/// 二维码工具视图。
pub struct QrcodeToolView {
    lang: Lang,
    mode: QrMode,
    ec: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    scale: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<CodeEditorState>,
    decoded: gpui::Entity<CodeEditorState>,
    preview: Option<Arc<gpui::RenderImage>>,
    qr_image: Option<image::RgbaImage>,
    scan_preview: Option<Arc<gpui::RenderImage>>,
    preview_side: f32,
    generate_error: Option<String>,
    scan_error: Option<String>,
    status: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl QrcodeToolView {
    /// 跨工具 handoff：写入待生成二维码的文本。
    pub fn set_handoff_text(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let ec = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(EC_OPTIONS.to_vec()),
                Some(IndexPath::default().row(1)),
                window,
                cx,
            )
        });
        let scale = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(SCALE_OPTIONS.to_vec()),
                Some(IndexPath::default().row(2)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.qrcode_tool.input_placeholder"))
        });
        let decoded = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.qrcode_tool.choose_image"))
        });

        let mut view = Self {
            lang,
            // 默认停留在「读取二维码」：截图粘贴 / 拖放图片直接落到读取页。
            mode: QrMode::Scan,
            ec,
            scale,
            input,
            decoded,
            preview: None,
            qr_image: None,
            scan_preview: None,
            preview_side: 256.,
            generate_error: None,
            scan_error: None,
            status: None,
            _subscriptions: Vec::new(),
        };

        let input_sub = cx.subscribe(&view.input, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(view) = this.qrcode_mut() {
                    view.regenerate(cx);
                }
                cx.notify();
            }
        });
        let ec_sub = cx.subscribe(
            &view.ec,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.qrcode_mut() {
                    view.regenerate(cx);
                }
                cx.notify();
            },
        );
        let scale_sub = cx.subscribe(
            &view.scale,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.qrcode_mut() {
                    view.regenerate(cx);
                }
                cx.notify();
            },
        );
        view._subscriptions = vec![input_sub, ec_sub, scale_sub];
        view
    }

    fn ec_level(&self, cx: &App) -> EcLevel {
        EcLevel::parse(self.ec.read(cx).selected_value().copied().unwrap_or("M"))
    }

    fn module_scale(&self, cx: &App) -> u32 {
        parse_scale(self.scale.read(cx).selected_value().copied().unwrap_or("8"))
    }

    /// 按当前输入与配置重生成预览；空输入回到空态而不是报错。
    fn regenerate(&mut self, cx: &App) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.preview = None;
            self.qr_image = None;
            self.generate_error = None;
            return;
        }
        match render_qr(&text, self.ec_level(cx), self.module_scale(cx)) {
            Ok((matrix, image)) => {
                self.preview_side = preview_side(matrix.width, self.module_scale(cx));
                self.preview = Some(to_render_image(image.clone()));
                self.qr_image = Some(image);
                self.generate_error = None;
            }
            Err(message) => {
                self.preview = None;
                self.qr_image = None;
                self.generate_error = Some(format!(
                    "{}: {message}",
                    i18n::t(self.lang, "tools.qrcode_tool.generate_failed")
                ));
            }
        }
    }

    /// 保存当前预览为 PNG（统一放大到 1024px 导出）。
    fn save_png(&mut self) {
        let Some(image) = self.qr_image.clone() else {
            return;
        };
        let export = image::imageops::resize(
            &image,
            EXPORT_PNG_PX,
            EXPORT_PNG_PX,
            image::imageops::FilterType::Nearest,
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("qrcode.png")
            .add_filter("PNG", &["png"])
            .save_file()
        else {
            return;
        };
        match image::DynamicImage::ImageRgba8(export).save(&path) {
            Ok(()) => self.generate_error = None,
            Err(error) => {
                self.generate_error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.qrcode_tool.generate_failed")
                ));
            }
        }
    }

    /// 保存当前二维码为 SVG（矢量导出，与 Tauri 版一致）。
    fn save_svg(&mut self, cx: &App) {
        let text = self.input.read(cx).value().to_string();
        if text.is_empty() {
            return;
        }
        let matrix = match generate_matrix(&text, self.ec_level(cx)) {
            Ok(matrix) => matrix,
            Err(error) => {
                self.generate_error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.qrcode_tool.generate_failed")
                ));
                return;
            }
        };
        let quiet = usize::try_from(QUIET_ZONE).unwrap_or(0);
        let size = matrix.width + quiet * 2;
        let mut path = String::new();
        for y in 0..matrix.width {
            for x in 0..matrix.width {
                if matrix.modules[y * matrix.width + x] {
                    let _ = write!(path, "M{} {}h1v1h-1z", x + quiet, y + quiet);
                }
            }
        }
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#000000\"/></svg>"
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("qrcode.svg")
            .add_filter("SVG", &["svg"])
            .save_file()
        else {
            return;
        };
        match std::fs::write(&path, svg) {
            Ok(()) => self.generate_error = None,
            Err(error) => {
                self.generate_error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.qrcode_tool.generate_failed")
                ));
            }
        }
    }

    /// 选择本地图片并解码，结果显示在读取区。
    fn choose_image(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Image",
                &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tiff"],
            )
            .pick_file()
        else {
            return;
        };
        self.load_image_path(&path, window, cx);
    }

    /// 从剪贴板图片解码二维码。
    pub fn load_clipboard(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        // 与 Tauri 一致：粘贴/选择图片先切到读取页，识别结果才能立即可见。
        self.mode = QrMode::Scan;
        let Some(rgba) = config::clipboard_rgba() else {
            self.scan_error =
                Some(i18n::t(self.lang, "tools.qrcode_tool.error_image_load").to_string());
            cx.notify();
            return;
        };
        self.scan_preview = Some(to_render_image(rgba.clone()));
        match decode_luma(image::DynamicImage::ImageRgba8(rgba).to_luma8()) {
            Ok(payload) => {
                self.decoded
                    .update(cx, |state, cx| state.set_value(&payload, window, cx));
                self.scan_error = None;
                self.status =
                    Some(i18n::t(self.lang, "tools.qrcode_tool.scan_success").to_string());
            }
            Err(error) => {
                self.decoded
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.status = None;
                self.scan_error = Some(match error {
                    DecodeError::NotFound => {
                        i18n::t(self.lang, "tools.qrcode_tool.error_not_found").to_string()
                    }
                    DecodeError::Decode(message) => format!(
                        "{}: {message}",
                        i18n::t(self.lang, "tools.qrcode_tool.error_not_found")
                    ),
                });
            }
        }
        cx.notify();
    }

    /// 从指定路径解码二维码（拖放与文件对话框共用）。
    pub fn load_image_path(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        // 与 Tauri `only_image_files` 一致：非图片拖入先给文件类型提示，
        // 不要落到图片解码错误。
        let is_image = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .is_some_and(|ext| {
                matches!(
                    ext.as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tif" | "tiff"
                )
            });
        if !is_image {
            self.scan_preview = None;
            self.status = None;
            self.scan_error =
                Some(i18n::t(self.lang, "tools.qrcode_tool.only_image_files").to_string());
            self.decoded
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }
        if let Ok(image) = image::open(path) {
            // 保留清晰预览：大图才缩小到 1024，避免 160px 缩略图糊掉。
            let preview = if image.width() > 1024 || image.height() > 1024 {
                image.thumbnail(1024, 1024)
            } else {
                image
            };
            self.scan_preview = Some(to_render_image(preview.to_rgba8()));
        }
        self.mode = QrMode::Scan;
        match decode_file(path) {
            Ok(payload) => {
                self.decoded
                    .update(cx, |state, cx| state.set_value(&payload, window, cx));
                self.scan_error = None;
                self.status =
                    Some(i18n::t(self.lang, "tools.qrcode_tool.scan_success").to_string());
            }
            Err(error) => {
                self.decoded
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.status = None;
                self.scan_error = Some(match error {
                    FileDecodeError::Image(message) => format!(
                        "{}: {message}",
                        i18n::t(self.lang, "tools.qrcode_tool.error_image_load")
                    ),
                    FileDecodeError::Decode(DecodeError::NotFound) => {
                        i18n::t(self.lang, "tools.qrcode_tool.error_not_found").to_string()
                    }
                    FileDecodeError::Decode(DecodeError::Decode(message)) => format!(
                        "{}: {message}",
                        i18n::t(self.lang, "tools.qrcode_tool.error_not_found")
                    ),
                });
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();

        let mode_control = TabBar::new("qr-mode")
            .small()
            .segmented()
            .selected_index(usize::from(self.mode == QrMode::Scan))
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.qrcode_mut() {
                    view.mode = if *index == 0 {
                        QrMode::Generate
                    } else {
                        QrMode::Scan
                    };
                    view.status = None;
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.qrcode_tool.tab_generate")))
            .child(Tab::new().label(i18n::t(lang, "tools.qrcode_tool.tab_scan")));
        let mut config_rows = vec![config::config_row(
            i18n::t(lang, "tools.qrcode_tool.label_mode"),
            Some(i18n::t(lang, "tools.qrcode_tool.mode_hint")),
            mode_control.into_any_element(),
            cx,
        )];
        if self.mode == QrMode::Generate {
            config_rows.push(config::config_row(
                i18n::t(lang, "tools.qrcode_tool.caption_error_correction"),
                Some(i18n::t(lang, "tools.qrcode_tool.error_correction_hint")),
                Select::new(&self.ec).small().w(px(96.)).into_any_element(),
                cx,
            ));
            config_rows.push(config::config_row(
                i18n::t(lang, "tools.qrcode_tool.caption_scale"),
                Some(i18n::t(lang, "tools.qrcode_tool.scale_hint")),
                Select::new(&self.scale)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ));
        }

        let input_pane = config::text_pane(
            i18n::t(lang, "tools.qrcode_tool.input_title").to_string(),
            Vec::new(),
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(&self.input, false, 2, cx))
                .into_any_element(),
            cx,
        );

        let has_qr = self.qr_image.is_some();
        let preview_actions = vec![
            config::header_action_disabled(
                "qr-save-png",
                i18n::t(lang, "tools.qrcode_tool.export_png"),
                Some("download"),
                !has_qr,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.qrcode_mut() {
                        view.save_png();
                    }
                    cx.notify();
                }),
            ),
            config::header_action_disabled(
                "qr-save-svg",
                i18n::t(lang, "tools.qrcode_tool.export_svg"),
                Some("download"),
                !has_qr,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.qrcode_mut() {
                        view.save_svg(cx);
                    }
                    cx.notify();
                }),
            ),
        ];
        let preview_body: AnyElement = if let Some(error) = self.generate_error.as_ref() {
            config::error_banner(error, cx)
        } else if let Some(preview) = self.preview.as_ref() {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .justify_center()
                .child(
                    img(preview.clone())
                        .w(px(self.preview_side))
                        .h(px(self.preview_side)),
                )
                .into_any_element()
        } else {
            config::empty_hint(i18n::t(lang, "tools.qrcode_tool.preview_empty"), cx)
        };

        let mut scan_actions = vec![
            Button::new("qr-paste-image")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.paste_image"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.qrcode_mut() {
                        view.load_clipboard(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("qr-choose-image")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.qrcode_tool.choose_image"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.qrcode_mut() {
                        view.choose_image(window, cx);
                    }
                }))
                .into_any_element(),
        ];
        if let Some(status) = &self.status {
            scan_actions.push(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.success)
                    .child(status.clone())
                    .into_any_element(),
            );
        }
        let scan_body: AnyElement = div()
            .id("qrcode-scan-body")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .h_full()
                    .min_h_full()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .p(px(16.))
                    .child(self.scan_preview.as_ref().map_or_else(
                        || {
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(i18n::t(lang, "tools.qrcode_tool.dropzone_hint"))
                                .into_any_element()
                        },
                        |preview| {
                            img(preview.clone())
                                .max_h_full()
                                .max_w_full()
                                .object_fit(gpui::ObjectFit::Contain)
                                .into_any_element()
                        },
                    )),
            )
            .into_any_element();
        let scan_pane = config::text_pane(
            i18n::t(lang, "tools.qrcode_tool.scan_title").to_string(),
            scan_actions,
            scan_body,
            cx,
        );

        let mut decode_actions = vec![config::header_action(
            "qr-copy-decoded",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.qrcode_mut() {
                    let value = view.decoded.read(cx).value().to_string();
                    if !value.is_empty() {
                        crate::ui::toast_bus::copy(value, cx);
                    }
                }
            }),
        )];
        let decoded_text = self.decoded.read(cx).value().to_string();
        if let Some(send) = config::send_to_menu("qr-send", &decoded_text, "qrcode_tool", cx) {
            decode_actions.push(send);
        }
        let decode_body: AnyElement = if let Some(error) = self.scan_error.as_ref() {
            config::error_banner(error, cx)
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(&self.decoded, true, 2, cx))
                .into_any_element()
        };
        let result_pane = config::text_pane(
            i18n::t(lang, "tools.qrcode_tool.result_title").to_string(),
            decode_actions,
            decode_body,
            cx,
        );

        let preview_header = config::pane_header(
            i18n::t(lang, "tools.qrcode_tool.preview_title").to_string(),
            preview_actions,
            theme.border,
            theme.popover,
        );
        let preview_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .overflow_hidden()
            .child(preview_header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(preview_body),
            )
            .into_any_element();

        // 生成模式：文本 + 预览左右分栏；读取模式：左侧图片、右侧识别结果。
        let main = if self.mode == QrMode::Generate {
            config::split_half(
                "qrcode-split",
                crate::ui::tools::config::viewport_size(window).0,
                input_pane,
                preview_pane,
                cx,
            )
        } else {
            config::split_half(
                "qrcode-scan-split",
                crate::ui::tools::config::viewport_size(window).0,
                scan_pane,
                result_pane,
                cx,
            )
        };

        div()
            .id("qrcode-tool")
            .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                style.bg(cx.theme().primary.opacity(0.05))
            })
            .on_drop(config::drop_paths(cx, move |this, path, window, cx| {
                if let Some(view) = this.qrcode_mut() {
                    view.load_image_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.qrcode_tool.section_hint"),
                config_rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(main))
            .into_any_element()
    }
}

/// 预览显示边长：按模块数与缩放计算，并限制在合理范围内。
#[allow(clippy::cast_precision_loss)] // 显示尺寸，精度损失可忽略
#[allow(clippy::cast_possible_truncation)] // QR 边长 ≤ 177
const fn preview_side(matrix_width: usize, scale: u32) -> f32 {
    let modules = matrix_width as u32 + QUIET_ZONE * 2;
    ((modules * scale) as f32).min(MAX_PREVIEW_PX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_matches_qrcode_dimensions() {
        let matrix = generate_matrix("https://example.com", EcLevel::M).unwrap();
        assert!(matrix.width >= 21);
        assert_eq!(matrix.modules.len(), matrix.width * matrix.width);
        assert!(matrix.modules.iter().any(|module| *module));
    }

    #[test]
    fn rendered_image_has_quiet_zone_and_black_modules() {
        let (matrix, image) = render_qr("https://example.com", EcLevel::M, 4).unwrap();
        let width = u32::try_from(matrix.width).unwrap();
        let side = (width + QUIET_ZONE * 2) * 4;
        assert_eq!(image.dimensions(), (side, side));

        let quiet = QUIET_ZONE * 4;
        for x in 0..side {
            for y in 0..side {
                if x < quiet || y < quiet || x >= side - quiet || y >= side - quiet {
                    assert_eq!(image.get_pixel(x, y).0, [255, 255, 255, 255]);
                }
            }
        }
        // 静区之后的第一模块是定位图案的深色角。
        assert_eq!(image.get_pixel(quiet, quiet).0, [0, 0, 0, 255]);
    }

    #[test]
    fn generates_and_decodes_roundtrip() {
        let (_, image) = render_qr("https://example.com", EcLevel::M, 8).unwrap();
        let luma = image::DynamicImage::ImageRgba8(image).to_luma8();
        let payload = decode_luma(luma).unwrap();
        assert_eq!(payload, "https://example.com");
    }

    #[test]
    fn every_error_correction_level_roundtrips() {
        for level in [EcLevel::L, EcLevel::M, EcLevel::Q, EcLevel::H] {
            let (_, image) = render_qr("Qraft 本地优先", level, 6).unwrap();
            let luma = image::DynamicImage::ImageRgba8(image).to_luma8();
            let payload = decode_luma(luma).unwrap();
            assert_eq!(payload, "Qraft 本地优先");
        }
    }

    #[test]
    fn parse_helpers_clamp_and_default() {
        assert_eq!(EcLevel::parse("L"), EcLevel::L);
        assert_eq!(EcLevel::parse("H"), EcLevel::H);
        assert_eq!(EcLevel::parse("unknown"), EcLevel::M);
        assert_eq!(parse_scale("8"), 8);
        assert_eq!(parse_scale("2"), MIN_SCALE);
        assert_eq!(parse_scale("99"), MAX_SCALE);
        assert_eq!(parse_scale("bad"), 8);
    }

    #[test]
    fn render_image_swaps_red_and_blue_channels() {
        let rgba = image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 20, 30, 255]));
        let render = to_render_image(rgba);
        assert_eq!(render.as_bytes(0).unwrap(), &[30u8, 20, 10, 255][..]);
    }

    #[test]
    fn preview_side_is_capped() {
        // 21 模块 + 2 侧静区 × 2 模块 = 25，乘 scale 8。
        assert_eq!(preview_side(21, 8), 200.);
        assert_eq!(preview_side(177, 16), MAX_PREVIEW_PX);
    }
}
