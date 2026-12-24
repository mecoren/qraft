//! 图片转换（GPUI 视图）：解码 → 缩放 → 背景合成 → 重编码 → 预览 / 导出。
//!
//! 转换逻辑全部在本地完成（`image` crate），不经后端 IPC：图片是二进制，
//! 塞进 JSON 既无必要也会放大体积。预览把 RGBA 像素交换成 BGRA 后交给
//! GPUI 的 `img` 元素；GPUI 的内部解码路径同样以 BGRA 交给渲染器。
//!
//! 参数变更走 250ms 防抖重转（与 Tauri 基准一致）；批量队列串行执行，
//! 失败项只标记错误、不中断后续项。
//!
//! WebP 有损走 `image-webp` 的 VP8 编码（质量滑杆生效）；无损仍走默认编码。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut)]

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::slider::{Slider, SliderEvent, SliderState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Disableable, Icon, IndexPath, Sizable};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, InteractiveElement, IntoElement,
    ObjectFit, ParentElement, StatefulInteractiveElement as _, Styled, StyledImage, Subscription,
    Window, div, img, px,
};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 目标格式（与 Tauri 一致，只暴露 PNG / JPEG / WebP）。
const TARGET_FORMATS: [&str; 3] = ["PNG", "JPEG", "WebP"];
/// 背景色预设（带 # 便于直接显示，存储时去掉）。
const BG_PRESETS: [&str; 3] = ["#ffffff", "#000000", "#0f172a"];
/// 打开文件对话框接受的图片扩展名。
const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
/// 单边像素上限，避免手输尺寸触发超大分配。
const MAX_DIMENSION: u32 = 20_000;
/// 质量滑杆默认值（Tauri 基准 92）。
const DEFAULT_QUALITY: f32 = 92.;
/// 缩放滑杆默认值（百分比）。
const DEFAULT_SCALE: f32 = 100.;
/// 参数变更后的重转防抖。
const CONVERT_DEBOUNCE: Duration = Duration::from_millis(250);

/// 目标格式（与 `image::ImageFormat` 解耦，便于映射扩展名与标签）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetFormat {
    Png,
    Jpeg,
    Webp,
}

impl TargetFormat {
    fn from_label(label: &str) -> Self {
        match label.to_ascii_lowercase().as_str() {
            "jpeg" | "jpg" => Self::Jpeg,
            "webp" => Self::Webp,
            _ => Self::Png,
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
        }
    }

    /// 质量参数对 JPEG 与有损 WebP 生效（Tauri 侧 `format !== 'image/png'`）。
    const fn supports_quality(self) -> bool {
        matches!(self, Self::Jpeg | Self::Webp)
    }

    /// 背景合成行只对会落盘的 JPEG / WebP 显示（PNG 保留透明通道）。
    const fn has_background_option(self) -> bool {
        matches!(self, Self::Jpeg | Self::Webp)
    }

    /// JPEG 没有透明通道；WebP 在启用背景合成时也先铺底色。
    const fn needs_background(self, use_bg: bool) -> bool {
        matches!(self, Self::Jpeg) || (matches!(self, Self::Webp) && use_bg)
    }
}

/// 解码后的源图：保留 RGBA 缓冲，参数变化时无需重新读盘解码。
struct SourceImage {
    name: String,
    bytes_len: usize,
    /// 源像素用 `Arc` 持有：后台载入/转换共享同一份，不按帧整图复制。
    rgba: Arc<RgbaImage>,
    format: Option<ImageFormat>,
    preview: Arc<gpui::RenderImage>,
}

/// 后台载入结果（全部字段 `Send`；预览已换成 BGRA 字节）。
struct LoadedImage {
    name: String,
    bytes_len: usize,
    rgba: Arc<RgbaImage>,
    format: Option<ImageFormat>,
    preview_bgra: Vec<u8>,
}

/// 后台转换结果。
struct ConvertedData {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    preview_bgra: Vec<u8>,
}

/// 一次转换产物（字节 + 预览）。
struct ConvertedImage {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    format: TargetFormat,
    preview: Arc<gpui::RenderImage>,
}

/// 批量队列项的执行态。
#[derive(Clone, Debug, PartialEq, Eq)]
enum BatchStatus {
    Pending,
    Done,
    Error(String),
}

/// 批量下载的单项数据：(源文件名, 产物字节, 输出尺寸, 源尺寸, 目标格式)。
type BatchTransfer = (String, Vec<u8>, (u32, u32), (u32, u32), TargetFormat);

/// 批量队列项：文件缓存 + 产物。
struct BatchItem {
    name: String,
    path: PathBuf,
    input_bytes: usize,
    source_dims: (u32, u32),
    status: BatchStatus,
    output: Option<Vec<u8>>,
    output_dims: Option<(u32, u32)>,
    /// 该项执行时冻结的目标格式（决定下载扩展名，之后改格式不回写旧产物）。
    format: TargetFormat,
}

/// 一次转换的参数快照（批量任务在后台线程里使用）。
#[derive(Clone, Copy)]
struct ConvertParams {
    format: TargetFormat,
    quality: u8,
    scale_percent: u32,
    exact_width: u32,
    use_bg: bool,
    bg: [u8; 3],
}

/// 图片转换工具视图。
pub struct ImageConverterView {
    format: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    quality: gpui::Entity<SliderState>,
    scale: gpui::Entity<SliderState>,
    exact_width: gpui::Entity<InputState>,
    bg_color: gpui::Entity<InputState>,
    bg_picker: gpui::Entity<ColorPickerState>,
    bg_preset: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    use_bg: bool,
    source: Option<SourceImage>,
    output: Option<ConvertedImage>,
    batch: Vec<BatchItem>,
    batch_running: bool,
    error: Option<String>,
    status: Option<String>,
    /// 单图载入代次：连续拖入多张图时只应用最后一次结果。
    load_seq: u64,
    load_task: Option<gpui::Task<()>>,
    /// 转换代次：参数连续变化时只应用最后一次编码结果。
    convert_seq: u64,
    convert_task: Option<gpui::Task<()>>,
    batch_task: Option<gpui::Task<()>>,
    save_task: Option<gpui::Task<()>>,
    window_handle: AnyWindowHandle,
    subs: Vec<Subscription>,
}

impl ImageConverterView {
    #[allow(clippy::too_many_lines)]
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let format = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(TARGET_FORMATS.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let quality = cx.new(|_| {
            SliderState::new()
                .min(10.)
                .max(100.)
                .step(1.)
                .default_value(DEFAULT_QUALITY)
        });
        let scale = cx.new(|_| {
            SliderState::new()
                .min(10.)
                .max(200.)
                .step(5.)
                .default_value(DEFAULT_SCALE)
        });
        let exact_width = cx.new(|cx| InputState::new(window, cx).placeholder("auto"));
        let bg_color = cx.new(|cx| InputState::new(window, cx).default_value("ffffff"));
        let bg_picker = cx.new(|cx| {
            let mut picker = ColorPickerState::new(window, cx);
            picker.set_value(gpui::Hsla::from(gpui::rgb(0x00FF_FFFF)), window, cx);
            picker
        });
        let bg_preset = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(BG_PRESETS.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });

        let mut view = Self {
            format: format.clone(),
            quality: quality.clone(),
            scale: scale.clone(),
            exact_width: exact_width.clone(),
            bg_color: bg_color.clone(),
            bg_picker: bg_picker.clone(),
            bg_preset: bg_preset.clone(),
            use_bg: true,
            source: None,
            output: None,
            batch: Vec::new(),
            batch_running: false,
            error: None,
            status: None,
            load_seq: 0,
            load_task: None,
            convert_seq: 0,
            convert_task: None,
            batch_task: None,
            save_task: None,
            window_handle: window.window_handle(),
            subs: Vec::new(),
        };
        view.subs.push(cx.subscribe(
            &format,
            move |this: &mut ToolView,
                  _state,
                  _: &SelectEvent<SearchableVec<&'static str>>,
                  cx| {
                if let Some(view) = this.image_converter_mut() {
                    view.schedule_convert(lang, cx);
                }
            },
        ));
        view.subs.push(cx.subscribe(
            &quality,
            move |this: &mut ToolView, _, event: &SliderEvent, cx| {
                if matches!(event, SliderEvent::Change(_) | SliderEvent::Release(_))
                    && let Some(view) = this.image_converter_mut()
                {
                    view.schedule_convert(lang, cx);
                }
            },
        ));
        view.subs.push(cx.subscribe(
            &scale,
            move |this: &mut ToolView, _, event: &SliderEvent, cx| {
                if !matches!(event, SliderEvent::Change(_) | SliderEvent::Release(_)) {
                    return;
                }
                let Some(view) = this.image_converter_mut() else {
                    return;
                };
                // 与基准一致：拖动缩放即清空精确宽度，两者互斥。
                if view.exact_width_value(cx) > 0 {
                    let exact_width = view.exact_width.clone();
                    let handle = view.window_handle;
                    let _ = handle.update(cx, move |_, window, cx| {
                        exact_width.update(cx, |state, cx| state.set_value("", window, cx));
                    });
                }
                view.schedule_convert(lang, cx);
            },
        ));
        view.subs.push(cx.subscribe(
            &exact_width,
            move |this: &mut ToolView, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.image_converter_mut()
                {
                    view.schedule_convert(lang, cx);
                }
            },
        ));
        view.subs.push(cx.subscribe(
            &bg_color,
            move |this: &mut ToolView, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.image_converter_mut()
                {
                    // hex 输入与取色器双向同步；取色器写入同样会触发这里。
                    if let Some(rgb) = parse_hex_color(&view.bg_color.read(cx).value()) {
                        let value = (u32::from(rgb[0]) << 16)
                            | (u32::from(rgb[1]) << 8)
                            | u32::from(rgb[2]);
                        let picker = view.bg_picker.clone();
                        let handle = view.window_handle;
                        let _ = handle.update(cx, move |_, window, cx| {
                            picker.update(cx, |picker, cx| {
                                picker.set_value(gpui::Hsla::from(gpui::rgb(value)), window, cx);
                            });
                        });
                    }
                    view.schedule_convert(lang, cx);
                }
            },
        ));
        view.subs.push(cx.subscribe(
            &bg_picker,
            move |this: &mut ToolView, _, event: &ColorPickerEvent, cx| {
                let ColorPickerEvent::Change(Some(color)) = event else {
                    return;
                };
                let rgba = gpui::Rgba::from(*color);
                let hex = format!(
                    "#{:02x}{:02x}{:02x}",
                    channel_byte(rgba.r),
                    channel_byte(rgba.g),
                    channel_byte(rgba.b)
                );
                let Some(view) = this.image_converter_mut() else {
                    return;
                };
                let bg_color = view.bg_color.clone();
                let handle = view.window_handle;
                let _ = handle.update(cx, move |_, window, cx| {
                    bg_color.update(cx, |input, cx| input.set_value(hex, window, cx));
                });
                view.schedule_convert(lang, cx);
            },
        ));
        view.subs.push(cx.subscribe(
            &bg_preset,
            move |this: &mut ToolView,
                  state,
                  _: &SelectEvent<SearchableVec<&'static str>>,
                  cx| {
                let Some(view) = this.image_converter_mut() else {
                    return;
                };
                let preset = state
                    .read(cx)
                    .selected_value()
                    .copied()
                    .unwrap_or("#ffffff");
                let hex = preset.trim_start_matches('#').to_ascii_lowercase();
                let bg_color = view.bg_color.clone();
                let handle = view.window_handle;
                let _ = handle.update(cx, move |_, window, cx| {
                    bg_color.update(cx, |input, cx| input.set_value(hex, window, cx));
                });
                view.schedule_convert(lang, cx);
            },
        ));

        if std::env::var("QRAFT_GPUI_PASTE_IMAGE").is_ok() {
            view.load_clipboard(lang, window, cx);
        }
        view
    }

    fn selected_format(&self, cx: &App) -> TargetFormat {
        TargetFormat::from_label(
            self.format
                .read(cx)
                .selected_value()
                .copied()
                .unwrap_or("PNG"),
        )
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn quality_value(&self, cx: &App) -> u8 {
        self.quality
            .read(cx)
            .value()
            .start()
            .round()
            .clamp(10., 100.) as u8
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn scale_percent(&self, cx: &App) -> u32 {
        self.scale.read(cx).value().start().round().clamp(10., 200.) as u32
    }

    /// 读取精确宽度输入；空、非法或 0 均视为「未指定」。
    fn exact_width_value(&self, cx: &App) -> u32 {
        self.exact_width
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .unwrap_or(0)
            .min(MAX_DIMENSION)
    }

    /// 解析背景色；非法 hex 回退白色（与基线 canvas 回退一致）。
    fn bg_rgb(&self, cx: &App) -> [u8; 3] {
        parse_hex_color(&self.bg_color.read(cx).value()).unwrap_or([255, 255, 255])
    }

    /// 当前参数快照（批量后台任务使用）。
    fn params(&self, cx: &App) -> ConvertParams {
        ConvertParams {
            format: self.selected_format(cx),
            quality: self.quality_value(cx),
            scale_percent: self.scale_percent(cx),
            exact_width: self.exact_width_value(cx),
            use_bg: self.use_bg,
            bg: self.bg_rgb(cx),
        }
    }

    /// 参数变更后 250ms 防抖重转（与 Tauri 基准一致）。
    fn schedule_convert(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        // 防抖窗口内完成的旧编码不得覆盖新参数。
        self.convert_seq = self.convert_seq.wrapping_add(1);
        let handle = self.window_handle;
        self.convert_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CONVERT_DEBOUNCE).await;
            let _ = handle.update(cx, |_, _, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    if let Some(view) = this.image_converter_mut() {
                        view.convert(lang, cx);
                        cx.notify();
                    }
                });
            });
        }));
    }

    /// 打开文件对话框（支持多选）；选完统一走入口分流。
    fn pick_file(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(lang, "tools.image_converter.only_image_files"),
                &IMAGE_EXTENSIONS,
            )
            .pick_files();
        let Some(paths) = picked else {
            return;
        };
        self.intake(paths, lang, window, cx);
    }

    /// 入口统一分流：0 张提示、1 张实时预览、≥2 张进批量队列。
    fn intake(
        &mut self,
        paths: Vec<PathBuf>,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let images: Vec<PathBuf> = paths
            .into_iter()
            .filter(|path| is_image_path(path))
            .collect();
        match images.len() {
            0 => {
                self.error = Some(
                    i18n::t(lang, "tools.image_converter.only_image_files").to_string(),
                );
                cx.notify();
            }
            1 => {
                self.load_path(&images[0], lang, window, cx);
            }
            _ => {
                self.enter_batch(images, window, cx);
            }
        }
    }

    /// 批量模式：构建队列并清空单图预览。
    fn enter_batch(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<ToolView>) {
        let format = self.selected_format(cx);
        self.batch = paths
            .into_iter()
            .map(|path| {
                let bytes_len = std::fs::metadata(&path)
                    .map_or(0, |meta| usize::try_from(meta.len()).unwrap_or(0));
                BatchItem {
                    name: file_name(&path),
                    path,
                    input_bytes: bytes_len,
                    source_dims: (0, 0),
                    status: BatchStatus::Pending,
                    output: None,
                    output_dims: None,
                    format,
                }
            })
            .collect();
        self.clear(window, cx);
        cx.notify();
    }

    /// 从指定路径载入图片（拖放与文件对话框共用）；读盘/解码/预览在后台线程。
    pub fn load_path(
        &mut self,
        path: &Path,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;
        // 新图尚未解码时，旧参数的转换结果必须全部作废。
        self.convert_seq = self.convert_seq.wrapping_add(1);
        let path = path.to_path_buf();
        self.error = None;
        self.status = Some(i18n::t(lang, "tools.image_converter.converting").to_string());
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_image_file(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.image_converter_mut() else {
                    return;
                };
                if view.load_seq != seq {
                    return;
                }
                match result {
                    Ok(loaded) => view.apply_loaded_image(loaded, lang, window, cx),
                    Err(message) => {
                        view.source = None;
                        view.output = None;
                        view.status = None;
                        view.error = Some(format!(
                            "{}: {message}",
                            i18n::t(lang, "tools.image_converter.error_decode")
                        ));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 应用后台载入结果：预览纹理必须在 UI 线程创建（GPUI `RenderImage` 约束）。
    fn apply_loaded_image(
        &mut self,
        loaded: LoadedImage,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let dims = loaded.rgba.dimensions();
        let Some(preview) = preview_from_bgra(dims.0, dims.1, loaded.preview_bgra) else {
            self.error = Some(i18n::t(lang, "tools.image_converter.error_decode").to_string());
            self.status = None;
            cx.notify();
            return;
        };
        self.source = Some(SourceImage {
            name: loaded.name,
            bytes_len: loaded.bytes_len,
            rgba: loaded.rgba,
            format: loaded.format,
            preview,
        });
        self.output = None;
        self.batch.clear();
        self.error = None;
        self.status = None;
        self.reset_geometry(dims.0, window, cx);
        self.convert(lang, cx);
    }

    /// 换图时把缩放 / 精确宽度恢复默认，并把占位符更新为源宽。
    fn reset_geometry(&mut self, width: u32, window: &mut Window, cx: &mut Context<ToolView>) {
        self.scale
            .update(cx, |state, cx| state.set_value(DEFAULT_SCALE, window, cx));
        self.exact_width
            .update(cx, |state, cx| state.set_value("", window, cx));
        let placeholder = width.to_string();
        self.exact_width
            .update(cx, |state, cx| state.set_placeholder(placeholder, window, cx));
    }

    /// 从剪贴板载入图片（读剪贴板/解码/预览在后台线程）。
    pub fn load_clipboard(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;
        self.convert_seq = self.convert_seq.wrapping_add(1);
        self.error = None;
        self.status = Some(i18n::t(lang, "tools.image_converter.converting").to_string());
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async {
                    config::clipboard_rgba().map(|rgba| {
                        let preview_bgra = preview_bytes(&rgba);
                        let bytes_len = rgba.as_raw().len();
                        LoadedImage {
                            name: "clipboard.png".to_string(),
                            bytes_len,
                            rgba: Arc::new(rgba),
                            format: Some(image::ImageFormat::Png),
                            preview_bgra,
                        }
                    })
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.image_converter_mut() else {
                    return;
                };
                if view.load_seq != seq {
                    return;
                }
                if let Some(loaded) = result {
                    view.apply_loaded_image(loaded, lang, window, cx);
                } else {
                    view.status = None;
                    view.error = Some(
                        i18n::t(lang, "tools.image_converter.error_image_load").to_string(),
                    );
                    cx.notify();
                }
            });
        }));
    }

    /// 按当前格式 / 质量 / 缩放 / 背景重新编码；缩放/合成/编码均在后台线程。
    fn convert(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let params = self.params(cx);
        let rgba = Arc::clone(&source.rgba);
        self.convert_seq = self.convert_seq.wrapping_add(1);
        let seq = self.convert_seq;
        self.status = None;
        let handle = self.window_handle;
        self.convert_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { convert_rgba(&rgba, params) })
                .await;
            let _ = handle.update(cx, |_, _, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    let Some(view) = this.image_converter_mut() else {
                        return;
                    };
                    if view.convert_seq != seq {
                        return;
                    }
                    match result {
                        Ok(converted) => {
                            let Some(preview) = preview_from_bgra(
                                converted.width,
                                converted.height,
                                converted.preview_bgra,
                            ) else {
                                view.output = None;
                                view.error = Some(
                                    i18n::t(lang, "tools.image_converter.error_decode")
                                        .to_string(),
                                );
                                cx.notify();
                                return;
                            };
                            view.output = Some(ConvertedImage {
                                bytes: converted.bytes,
                                width: converted.width,
                                height: converted.height,
                                format: params.format,
                                preview,
                            });
                            view.error = None;
                        }
                        Err(message) => {
                            view.output = None;
                            view.error = Some(format!(
                                "{}: {message}",
                                i18n::t(
                                    lang,
                                    "tools.image_converter.error_convert_unsupported"
                                )
                            ));
                        }
                    }
                    cx.notify();
                });
            });
        }));
    }

    /// 按当前参数在后台重转并写盘；文件对话框仍在 UI 线程（系统 API 约束）。
    fn save(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let params = self.params(cx);
        let (width, height) = target_size(
            source.rgba.width(),
            source.rgba.height(),
            params.scale_percent,
            params.exact_width,
        );
        let source_name = source.name.clone();
        let source_dims = (source.rgba.width(), source.rgba.height());
        let rgba = Arc::clone(&source.rgba);
        let default_name =
            output_file_name(&source_name, params.format, (width, height), source_dims);
        let picked = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(params.format.label(), &[params.format.extension()])
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let handle = self.window_handle;
        self.save_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let converted = convert_rgba(&rgba, params)?;
                    std::fs::write(&path, &converted.bytes)
                        .map_err(|error| error.to_string())?;
                    Ok::<ConvertedData, String>(converted)
                })
                .await;
            let _ = handle.update(cx, |_, _, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    let Some(view) = this.image_converter_mut() else {
                        return;
                    };
                    match result {
                        Ok(converted) => {
                            view.status = Some(i18n::t_with(
                                lang,
                                "tools.image_converter.exported_with_size",
                                &[
                                    ("format", params.format.label()),
                                    ("size", &format_bytes(converted.bytes.len())),
                                ],
                            ));
                            view.error = None;
                        }
                        Err(error) => {
                            view.error = Some(format!(
                                "{}: {error}",
                                i18n::t(
                                    lang,
                                    "tools.image_converter.error_convert_unsupported"
                                )
                            ));
                        }
                    }
                    cx.notify();
                });
            });
        }));
    }

    fn clear(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        self.source = None;
        self.output = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    fn clear_batch(&mut self, cx: &mut Context<ToolView>) {
        self.batch.clear();
        self.batch_running = false;
        self.output = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 串行转换批量队列（只跑仍为 pending 的项；后台线程解码编码）。
    fn run_batch(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        if self.batch_running || self.batch.is_empty() {
            return;
        }
        let params = self.params(cx);
        let jobs: Vec<(usize, PathBuf)> = self
            .batch
            .iter()
            .enumerate()
            .filter(|(_, item)| item.status == BatchStatus::Pending)
            .map(|(index, item)| (index, item.path.clone()))
            .collect();
        if jobs.is_empty() {
            return;
        }
        self.batch_running = true;
        let handle = self.window_handle;
        let format = params.format;
        self.batch_task = Some(cx.spawn(async move |this, cx| {
            for (index, path) in jobs {
                let result = cx
                    .background_spawn(async move { convert_file(&path, params) })
                    .await;
                let _ = handle.update(cx, |_, _, app| {
                    let _ = this.update(app, |this: &mut ToolView, cx| {
                        if let Some(view) = this.image_converter_mut()
                            && let Some(item) = view.batch.get_mut(index)
                        {
                            match result.clone() {
                                Ok((bytes, dims)) => {
                                    item.status = BatchStatus::Done;
                                    item.output = Some(bytes);
                                    item.output_dims = Some(dims);
                                    item.format = format;
                                }
                                Err(message) => {
                                    item.status = BatchStatus::Error(message);
                                }
                            }
                            cx.notify();
                        }
                    });
                });
            }
            let _ = handle.update(cx, |_, _, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    if let Some(view) = this.image_converter_mut() {
                        view.finish_batch(lang, cx);
                    }
                });
            });
        }));
    }

    fn finish_batch(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        self.batch_running = false;
        let done = self
            .batch
            .iter()
            .filter(|item| item.status == BatchStatus::Done)
            .count();
        let error = self
            .batch
            .iter()
            .filter(|item| matches!(item.status, BatchStatus::Error(_)))
            .count();
        self.status = Some(if error > 0 {
            i18n::t_with(
                lang,
                "tools.image_converter.batch_partial",
                &[
                    ("done", &done.to_string()),
                    ("error", &error.to_string()),
                ],
            )
        } else {
            i18n::t_with(
                lang,
                "tools.image_converter.batch_done",
                &[("count", &done.to_string())],
            )
        });
        cx.notify();
    }

    /// 保存单项产物（批量列表里的下载图标）。
    fn save_batch_item(&mut self, index: usize, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(item) = self.batch.get(index) else {
            return;
        };
        let Some(bytes) = item.output.clone() else {
            return;
        };
        let dims = item.output_dims.unwrap_or(item.source_dims);
        let format = item.format;
        let name = output_file_name(&item.name, format, dims, item.source_dims);
        let picked = rfd::FileDialog::new()
            .set_file_name(&name)
            .add_filter(format.label(), &[format.extension()])
            .save_file();
        let Some(path) = picked else {
            return;
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                self.status = Some(i18n::t(
                    lang,
                    "tools.image_converter.exported_with_size",
                ).to_string());
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        cx.notify();
    }

    /// 全部下载：选目标目录后按各自命名写盘。
    fn download_all(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let done: Vec<BatchTransfer> = self
            .batch
            .iter()
            .filter_map(|item| {
                let bytes = item.output.clone()?;
                Some((
                    item.name.clone(),
                    bytes,
                    item.output_dims.unwrap_or(item.source_dims),
                    item.source_dims,
                    item.format,
                ))
            })
            .collect();
        if done.is_empty() {
            return;
        }
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let mut saved = 0_usize;
        for (name, bytes, dims, source_dims, format) in done {
            let file = output_file_name(&name, format, dims, source_dims);
            if std::fs::write(folder.join(file), bytes).is_ok() {
                saved += 1;
            }
        }
        self.status = Some(i18n::t_with(
            lang,
            "tools.image_converter.batch_done",
            &[("count", &saved.to_string())],
        ));
        cx.notify();
    }

    /// 顶部工具栏：标题 + 单图 / 批量两组动作。
    #[allow(clippy::too_many_lines)]
    fn render_toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut actions = div().flex().items_center().gap(px(4.));
        actions = actions.child(
            Button::new("image-converter-pick")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.image_converter.choose_image"))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.image_converter_mut() {
                        view.pick_file(lang, window, cx);
                    }
                })),
        );
        if self.batch.is_empty() {
            actions = actions
                .child(
                    Button::new("image-converter-clear")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.image_converter.clear"))
                        .disabled(self.source.is_none())
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.image_converter_mut() {
                                view.clear(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("image-converter-download")
                        .small()
                        .primary()
                        .label(i18n::t(lang, "tools.image_converter.convert_export"))
                        .disabled(self.output.is_none())
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.image_converter_mut() {
                                view.save(lang, cx);
                            }
                        })),
                );
        } else {
            let has_pending = self
                .batch
                .iter()
                .any(|item| item.status == BatchStatus::Pending);
            let label = if self.batch_running {
                i18n::t(lang, "tools.image_converter.batch_running")
            } else {
                i18n::t(lang, "tools.image_converter.batch_run")
            };
            actions = actions
                .child(
                    Button::new("image-converter-batch-run")
                        .small()
                        .primary()
                        .label(label)
                        .disabled(self.batch_running || !has_pending)
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.image_converter_mut() {
                                view.run_batch(lang, cx);
                            }
                        })),
                )
                .child(
                    Button::new("image-converter-batch-download-all")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.image_converter.batch_download_all"))
                        .disabled(!self
                            .batch
                            .iter()
                            .any(|item| item.status == BatchStatus::Done))
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.image_converter_mut() {
                                view.download_all(lang, cx);
                            }
                        })),
                )
                .child(
                    Button::new("image-converter-batch-clear")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.image_converter.clear"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.image_converter_mut() {
                                view.clear_batch(cx);
                            }
                        })),
                );
        }
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .child(
                div()
                    .text_size(gpui::rems(1.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(i18n::t(lang, "tools.image_converter.section_image")),
            )
            .child(actions)
            .into_any_element()
    }

    /// 拖放区内容：批量列表 / 单图预览 / 空态三态。
    #[allow(clippy::too_many_lines)]
    fn render_dropzone(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut inner = div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .p(px(16.))
            .h_full()
            .min_h(px(280.));

        if !self.batch.is_empty() {
            inner = inner.child(self.render_batch(lang, cx));
        } else if let Some(source) = self.source.as_ref() {
            // 源图占满拖放区剩余高度（对应 Tauri 的 max-h-[55%]，不设固定像素上限），
            // 输出预览与信息行保持固定高度贴在下方。
            let mut content = div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .w_full()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .items_center()
                        .justify_center()
                        .child(
                            img(source.preview.clone())
                                .max_w_full()
                                .max_h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                );
            if let Some(output) = self.output.as_ref() {
                content = content
                    .child(
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, "tools.image_converter.output_preview")),
                    )
                    .child(
                        img(output.preview.clone())
                            .max_w(px(420.))
                            .max_h(px(160.))
                            .border_1()
                            .border_color(theme.border)
                            .rounded(px(6.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(format!(
                                "{} · {}×{} · ~{}",
                                output.format.label(),
                                output.width,
                                output.height,
                                format_bytes(output.bytes.len())
                            )),
                    );
            }
            let format_label = source
                .format
                .and_then(|format| format.extensions_str().first().copied())
                .map_or_else(|| "?".to_string(), str::to_uppercase);
            content = content.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} · {}×{} · {} · {}",
                        source.name,
                        source.rgba.width(),
                        source.rgba.height(),
                        format_bytes(source.bytes_len),
                        format_label
                    )),
            );
            inner = inner.child(content);
        } else {
            inner = inner
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("file-image"))
                        .size(px(32.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.image_converter.dropzone_hint")),
                );
        }

        div()
            .id("image-converter-dropzone")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .child(inner)
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)]
    fn render_batch(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let total = self.batch.len();
        let done = self
            .batch
            .iter()
            .filter(|item| item.status == BatchStatus::Done)
            .count();
        let saved: usize = self
            .batch
            .iter()
            .filter_map(|item| {
                item.output
                    .as_ref()
                    .map(|bytes| item.input_bytes.saturating_sub(bytes.len()))
            })
            .sum();
        let mut summary = i18n::t_with(
            lang,
            "tools.image_converter.batch_summary",
            &[("count", &total.to_string()), ("done", &done.to_string())],
        );
        if saved > 0 {
            summary = format!(
                "{summary} · {}",
                i18n::t_with(
                    lang,
                    "tools.image_converter.batch_saved",
                    &[("size", &format_bytes(saved))],
                )
            );
        }

        let mut list = div().flex().flex_col().w_full().max_w(px(560.)).gap(px(4.));
        for (index, item) in self.batch.iter().enumerate() {
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .text_size(gpui::rems(12.0 / 15.0))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .child(item.name.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(theme.muted_foreground)
                        .child(format_bytes(item.input_bytes)),
                );
            match &item.status {
                BatchStatus::Done => {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .text_color(theme.primary)
                            .child(format_bytes(item.output.as_ref().map_or(0, Vec::len))),
                    );
                    row = row.child(
                        div()
                            .id(("image-converter-batch-save", index))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .text_color(theme.muted_foreground)
                            .hover(move |this| this.text_color(theme.foreground))
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.image_converter_mut() {
                                    view.save_batch_item(index, lang, cx);
                                }
                            }))
                            .child(
                                Icon::empty()
                                    .path(crate::ui::icon_path("download"))
                                    .size(px(14.)),
                            ),
                    );
                }
                BatchStatus::Error(message) => {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .max_w(px(160.))
                            .truncate()
                            .text_color(theme.danger)
                            .child(format!(
                                "{}: {message}",
                                i18n::t(lang, "tools.image_converter.batch_item_failed")
                            )),
                    );
                }
                BatchStatus::Pending => {}
            }
            list = list.child(row);
        }

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .flex()
                    .w_full()
                    .max_w(px(560.))
                    .items_center()
                    .gap(px(6.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("layers"))
                            .size(px(14.)),
                    )
                    .child(summary),
            )
            .child(list)
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)]
    fn render_config(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let format = self.selected_format(cx);
        let mut rows = vec![config::config_row_icon(
            "file-image",
            i18n::t(lang, "tools.image_converter.caption_format"),
            None,
            Select::new(&self.format)
                .small()
                .w(px(112.))
                .into_any_element(),
            cx,
        )];

        if format.supports_quality() {
            rows.push(config::config_row_icon(
                "file-image",
                i18n::t(lang, "tools.image_converter.label_quality"),
                Some(i18n::t(lang, "tools.image_converter.hint_quality")),
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Slider::new(&self.quality)
                            .flex_1()
                            .max_w(px(140.))
                            .accessibility_label(i18n::t(lang, "tools.image_converter.label_quality")),
                    )
                    .child(
                        div()
                            .w(px(28.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.foreground)
                            .child(self.quality_value(cx).to_string()),
                    )
                    .into_any_element(),
                cx,
            ));
        }

        rows.push(config::config_row_icon(
            "maximize-2",
            i18n::t(lang, "tools.image_converter.label_scale"),
            Some(i18n::t(lang, "tools.image_converter.hint_scale")),
            div()
                .flex()
                .flex_1()
                .items_center()
                .gap(px(12.))
                .child(
                    Slider::new(&self.scale)
                        .flex_1()
                        .max_w(px(140.))
                        .accessibility_label(i18n::t(lang, "tools.image_converter.label_scale")),
                )
                .child(
                    div()
                        .w(px(40.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.foreground)
                        .child(format!("{}%", self.scale_percent(cx))),
                )
                .into_any_element(),
            cx,
        ));

        let target_label = self.source.as_ref().map(|source| {
            let (w, h) = target_size(
                source.rgba.width(),
                source.rgba.height(),
                self.scale_percent(cx),
                self.exact_width_value(cx),
            );
            format!("{w}×{h}")
        });
        let mut width_controls = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(Input::new(&self.exact_width).small().w(px(112.)));
        if let Some(label) = target_label {
            width_controls = width_controls.child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(label),
            );
        }
        rows.push(config::config_row_icon(
            "maximize-2",
            i18n::t(lang, "tools.image_converter.label_exact_width"),
            Some(i18n::t(lang, "tools.image_converter.hint_exact_width")),
            width_controls.into_any_element(),
            cx,
        ));

        if format.has_background_option() {
            // 与 Tauri 基准一致：JPEG 强制合成背景，颜色控件禁用；
            // WebP 关闭背景开关时同样不再接受颜色编辑。
            let bg_locked = matches!(format, TargetFormat::Jpeg) || !self.use_bg;
            rows.push(config::config_row_icon(
                "file-image",
                i18n::t(lang, "tools.image_converter.label_bg"),
                Some(i18n::t(lang, "tools.image_converter.hint_bg")),
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Switch::new("image-converter-bg-switch")
                            .checked(self.use_bg)
                            .accessibility_label(i18n::t(lang, "tools.image_converter.label_bg"))
                            .on_click(cx.listener(move |this: &mut ToolView, checked, _window, cx| {
                                if let Some(view) = this.image_converter_mut() {
                                    view.use_bg = *checked;
                                    view.convert(lang, cx);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        ColorPicker::new(&self.bg_picker)
                            .small()
                            .anchor(gpui::Anchor::TopLeft),
                    )
                    .child(
                        Input::new(&self.bg_color)
                            .small()
                            .w(px(84.))
                            .disabled(bg_locked),
                    )
                    .child(
                        Select::new(&self.bg_preset)
                            .small()
                            .w(px(96.))
                            .disabled(bg_locked)
                            .into_any_element(),
                    )
                    .into_any_element(),
                cx,
            ));
        }

        config::config_section(
            i18n::t(lang, "tools.image_converter.section_hint"),
            rows,
            cx,
        )
        .into_any_element()
    }

    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut content = div().flex_1().min_h_0().flex().flex_col();
        if let Some(error) = self.error.as_ref() {
            content = content.child(config::error_banner(error, cx));
        }
        content = content.child(self.render_dropzone(lang, cx));
        if let Some(status) = self.status.as_ref() {
            content = content.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(status.clone()),
            );
        }

        div()
            .id("image-converter")
            .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                style.bg(cx.theme().primary.opacity(0.05))
            })
            .on_drop(config::drop_paths_all(cx, move |this, paths, window, cx| {
                if let Some(view) = this.image_converter_mut() {
                    view.intake(paths, lang, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.render_config(lang, cx))
            .child(self.render_toolbar(lang, cx))
            .child(content)
            .into_any_element()
    }
}

/// 解码结果：RGBA 缓冲 + 嗅探出的原始格式。
struct DecodedSource {
    rgba: RgbaImage,
    format: Option<ImageFormat>,
}

/// 按魔数嗅探格式并解码为 RGBA8。
fn decode_source(bytes: &[u8]) -> Result<DecodedSource, String> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let format = reader.format();
    let decoded = reader.decode().map_err(|error| error.to_string())?;
    Ok(DecodedSource {
        rgba: decoded.to_rgba8(),
        format,
    })
}

/// 计算输出尺寸：精确宽度优先（锁定纵横比），否则按百分比缩放。
fn target_size(width: u32, height: u32, scale_percent: u32, exact_width: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width.max(1), height.max(1));
    }
    if exact_width > 0 {
        let target_w = exact_width.max(1);
        let target_h = scale_dimension(height, width, target_w);
        return (target_w, target_h);
    }
    let target_w = scale_dimension(width, 100, scale_percent);
    let target_h = scale_dimension(height, 100, scale_percent);
    (target_w, target_h)
}

/// `value * numerator / denominator`，至少保留 1 像素。
fn scale_dimension(value: u32, denominator: u32, numerator: u32) -> u32 {
    let scaled = u64::from(value) * u64::from(numerator.max(1)) / u64::from(denominator.max(1));
    u32::try_from(scaled.max(1)).unwrap_or(u32::MAX)
}

/// 尺寸变化才重采样，避免无谓的 Lanczos 开销。
fn resize_to(rgba: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if rgba.width() == width && rgba.height() == height {
        return rgba.clone();
    }
    image::imageops::resize(rgba, width, height, FilterType::Lanczos3)
}

/// 按目标格式决定是否需要背景合成，需要时把透明像素叠到背景色上。
fn apply_background(
    rgba: &RgbaImage,
    format: TargetFormat,
    use_bg: bool,
    bg: [u8; 3],
) -> RgbaImage {
    if !format.needs_background(use_bg) {
        return rgba.clone();
    }
    composite_background(rgba, bg)
}

/// 与 canvas “先铺底色再 drawImage”等价：`out = src·a + bg·(1-a)`。
#[allow(clippy::cast_possible_truncation)]
fn composite_background(rgba: &RgbaImage, bg: [u8; 3]) -> RgbaImage {
    RgbaImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let pixel = rgba.get_pixel(x, y);
        let alpha = u16::from(pixel[3]);
        if alpha == 255 {
            return *pixel;
        }
        let blend = |channel: usize| -> u8 {
            let src = u16::from(pixel[channel]);
            let dst = u16::from(bg[channel]);
            ((src * alpha + dst * (255 - alpha)) / 255) as u8
        };
        Rgba([blend(0), blend(1), blend(2), 255])
    })
}

/// 按目标格式编码；JPEG 与 WebP 都使用质量参数（WebP 走 image-webp 的 VP8 有损）。
fn encode_image(rgba: &RgbaImage, format: TargetFormat, quality: u8) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::new());
    let dynamic = DynamicImage::ImageRgba8(rgba.clone());
    match format {
        TargetFormat::Jpeg => {
            let mut encoder = JpegEncoder::new_with_quality(&mut cursor, quality.clamp(1, 100));
            encoder
                .encode_image(&dynamic)
                .map_err(|error| error.to_string())?;
        }
        TargetFormat::Webp => {
            let mut encoder = image_webp::WebPEncoder::new(&mut cursor);
            let mut params = image_webp::EncoderParams::default();
            params.use_lossy = true;
            params.lossy_quality = quality.clamp(1, 100);
            encoder.set_params(params);
            encoder
                .encode(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    image_webp::ColorType::Rgba8,
                )
                .map_err(|error| error.to_string())?;
        }
        TargetFormat::Png => dynamic
            .write_to(&mut cursor, ImageFormat::Png)
            .map_err(|error| error.to_string())?,
    }
    Ok(cursor.into_inner())
}

/// 读取并转换一个批量项（后台线程执行）。
fn convert_file(
    path: &Path,
    params: ConvertParams,
) -> Result<(Vec<u8>, (u32, u32)), String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let source = decode_source(&bytes)?;
    let converted = convert_rgba(&source.rgba, params)?;
    Ok((converted.bytes, (converted.width, converted.height)))
}

/// 缩放 → 背景合成 → 编码 → BGRA 预览；全部可在后台线程执行。
fn convert_rgba(rgba: &RgbaImage, params: ConvertParams) -> Result<ConvertedData, String> {
    let (width, height) = target_size(
        rgba.width(),
        rgba.height(),
        params.scale_percent,
        params.exact_width,
    );
    let resized = resize_to(rgba, width, height);
    let rendered = apply_background(&resized, params.format, params.use_bg, params.bg);
    let bytes = encode_image(&rendered, params.format, params.quality)?;
    let preview_bgra = preview_bytes(&rendered);
    Ok(ConvertedData {
        bytes,
        width,
        height,
        preview_bgra,
    })
}

/// 读取图片并生成 BGRA 预览字节（后台线程）。
fn load_image_file(path: &Path) -> Result<LoadedImage, String> {
    let name = file_name(path);
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let decoded = decode_source(&bytes)?;
    let preview_bgra = preview_bytes(&decoded.rgba);
    Ok(LoadedImage {
        name,
        bytes_len: bytes.len(),
        rgba: Arc::new(decoded.rgba),
        format: decoded.format,
        preview_bgra,
    })
}

/// GPUI 的 `RenderImage` 采样 BGRA；RGBA 缓冲交换 R/B 后使用（后台线程）。
fn preview_bytes(rgba: &RgbaImage) -> Vec<u8> {
    let mut buffer = rgba.clone();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    buffer.into_raw()
}

/// UI 线程用 BGRA 字节创建纹理；尺寸与字节数不匹配时返回 `None`。
fn preview_from_bgra(
    width: u32,
    height: u32,
    preview: Vec<u8>,
) -> Option<Arc<gpui::RenderImage>> {
    let frame = RgbaImage::from_raw(width, height, preview)?;
    Some(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        frame,
    )])))
}

/// 解析 `rrggbb` / `#rrggbb` 背景色。
fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).ok();
    Some([parse(0..2)?, parse(2..4)?, parse(4..6)?])
}

/// f32 通道（0..1）→ u8（取整并钳制），取色器同步 hex 输入用。
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn channel_byte(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

/// 体积展示（与 Tauri `formatBytes` 同口径）。
fn format_bytes(bytes: usize) -> String {
    crate::logic::units::human_bytes(bytes as u64)
}

/// 取文件名；异常路径回落到占位名。
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "image".to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// 是否为图片路径（拖放 / 多选入口的类型过滤）。
fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            IMAGE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// 产物命名：`{base}{-WxH}.{ext}`，尺寸未变时不带后缀。
fn output_file_name(
    source_name: &str,
    format: TargetFormat,
    dims: (u32, u32),
    source_dims: (u32, u32),
) -> String {
    let base = Path::new(source_name)
        .file_stem()
        .map_or_else(|| "image".to_string(), |stem| stem.to_string_lossy().into_owned());
    let suffix = if dims == source_dims {
        String::new()
    } else {
        format!("-{}x{}", dims.0, dims.1)
    };
    format!("{base}{suffix}.{}", format.extension())
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    #[test]
    fn webp_encoding_uses_lossy_vp8_and_decodes() {
        let rgba = RgbaImage::from_pixel(32, 32, image::Rgba([200, 40, 40, 255]));
        let bytes = encode_image(&rgba, TargetFormat::Webp, 40).expect("encode webp");
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WEBP");
        assert!(
            bytes.windows(4).any(|window| window == b"VP8 "),
            "expected a lossy VP8 chunk"
        );
        let decoded =
            image::load_from_memory_with_format(&bytes, ImageFormat::WebP).expect("decode webp");
        assert_eq!((decoded.width(), decoded.height()), (32, 32));
    }

    fn sample_png(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x * 8) as u8, (y * 8) as u8, 128, 255])
        });
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("encode sample png");
        cursor.into_inner()
    }

    #[test]
    fn decodes_png_and_encodes_jpeg() {
        let png = sample_png(8, 4);
        let source = decode_source(&png).expect("decode png");
        assert_eq!(source.rgba.dimensions(), (8, 4));

        let jpeg = encode_image(&source.rgba, TargetFormat::Jpeg, 90).expect("encode jpeg");
        assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF]);
        assert_eq!(&jpeg[jpeg.len() - 2..], &[0xFF, 0xD9]);
    }

    #[test]
    fn target_size_follows_scale_and_exact_width() {
        assert_eq!(target_size(400, 200, 100, 0), (400, 200));
        assert_eq!(target_size(400, 200, 50, 0), (200, 100));
        assert_eq!(target_size(400, 200, 100, 100), (100, 50));
        assert_eq!(target_size(400, 200, 100, 300), (300, 150));

        let source = decode_source(&sample_png(40, 20)).expect("decode png");
        let resized = resize_to(&source.rgba, 100, 50);
        assert_eq!(resized.dimensions(), (100, 50));
    }

    #[test]
    fn invalid_file_is_error() {
        assert!(decode_source(b"definitely not an image").is_err());
    }

    #[test]
    fn png_round_trip_keeps_dimensions() {
        let png = sample_png(16, 8);
        let source = decode_source(&png).expect("decode png");
        let encoded = encode_image(&source.rgba, TargetFormat::Png, 92).expect("encode png");
        let decoded = decode_source(&encoded).expect("decode re-encoded png");
        assert_eq!(decoded.rgba.dimensions(), (16, 8));
    }

    #[test]
    fn quality_only_applies_to_jpeg_and_background_row_covers_webp() {
        assert!(TargetFormat::Jpeg.supports_quality());
        assert!(TargetFormat::Webp.supports_quality());
        assert!(!TargetFormat::Png.supports_quality());

        assert!(TargetFormat::Jpeg.has_background_option());
        assert!(TargetFormat::Webp.has_background_option());
        assert!(!TargetFormat::Png.has_background_option());
    }

    #[test]
    fn background_composition_flattens_alpha() {
        let rgba = RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 128]));
        let flat = composite_background(&rgba, [255, 255, 255]);
        let pixel = flat.get_pixel(0, 0);
        assert_eq!(pixel[3], 255);
        assert_eq!(pixel[0], 255);
        assert!(pixel[1] > 120 && pixel[1] < 135);
        let untouched = apply_background(&rgba, TargetFormat::Png, true, [0, 0, 0]);
        assert_eq!(untouched.get_pixel(0, 0), rgba.get_pixel(0, 0));
    }

    #[test]
    fn hex_colors_parse_with_or_without_hash() {
        assert_eq!(parse_hex_color("ffffff"), Some([255, 255, 255]));
        assert_eq!(parse_hex_color("#0f172a"), Some([15, 23, 42]));
        assert_eq!(parse_hex_color("nope"), None);
    }

    #[test]
    fn output_names_only_suffix_changed_dimensions() {
        assert_eq!(
            output_file_name("photo.png", TargetFormat::Jpeg, (800, 400), (800, 400)),
            "photo.jpg"
        );
        assert_eq!(
            output_file_name("photo.png", TargetFormat::Webp, (400, 200), (800, 400)),
            "photo-400x200.webp"
        );
    }
}
