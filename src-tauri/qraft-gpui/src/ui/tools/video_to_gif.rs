//! 视频转 GIF（GPUI 视图）。
//!
//! 视频解码走 Windows Media Foundation（系统解码器），GIF/图片序列沿用
//! `image` crate；统一转成 RGBA 帧后进入同一套缩放、调色板与 LZW 编码管线。
//!
//! 编码全部在后台线程完成：读取/解码、等比缩放、中位切分调色板与 LZW 压缩
//! 都在 [`video_to_gif_gif`] 中实现，UI 线程只负责收集参数、渲染首帧预览与
//! 展示进度/结果。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


#[path = "video_to_gif_gif.rs"]
mod video_to_gif_gif;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::{ActiveTheme, Disableable, IndexPath, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Styled, StyledImage as _, Task, Window, div, img, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;
use video_to_gif_gif::{EncodeOutcome, GifError, MAX_DIM, MAX_FRAMES};

const FPS_OPTIONS: [&str; 4] = ["5", "10", "15", "24"];
const WIDTH_OPTIONS: [&str; 4] = ["320", "480", "640", "854"];
const GIF_EXTENSIONS: &[&str] = &["gif"];
const IMAGE_EXTENSIONS: &[&str] = &["gif", "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"];
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "webm", "mkv", "avi", "mov", "m4v", "flv", "wmv", "ts", "m2ts", "ogv", "3gp",
];

/// 视频转 GIF 工具视图。
pub struct VideoToGifView {
    fps: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    width: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    start: gpui::Entity<InputState>,
    end: gpui::Entity<InputState>,
    source: Option<Source>,
    preview: Option<Arc<gpui::RenderImage>>,
    result: Option<EncodeOutcome>,
    error: Option<String>,
    status: Option<String>,
    busy: bool,
    task: Option<Task<()>>,
}

/// 已载入的素材：动画 GIF 或图片序列。
struct Source {
    name: String,
    width: u32,
    height: u32,
    frames: Vec<SourceFrame>,
    kind: SourceKind,
}

/// 素材帧(统一为源尺寸 RGBA8)。
#[derive(Clone)]
struct SourceFrame {
    rgba: Vec<u8>,
    delay_ms: u32,
}

/// 素材类型。
#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceKind {
    AnimatedGif,
    StillSequence,
    /// Media Foundation 解码出的视频帧（已按 15fps 抽帧）。
    Video,
}

impl Source {
    /// 片段总时长(ms);图片序列按当前目标帧率折算。
    fn duration_ms(&self, fps: u32) -> u64 {
        match self.kind {
            SourceKind::AnimatedGif | SourceKind::Video => self
                .frames
                .iter()
                .map(|frame| u64::from(frame.delay_ms))
                .sum(),
            SourceKind::StillSequence => {
                let delay = u64::from(1000 / fps.max(1));
                self.frames.len() as u64 * delay
            }
        }
    }

    /// 源帧平均间隔(ms),用于把起止时间映射到源帧索引。
    fn source_delay_ms(&self, fps: u32) -> u32 {
        match self.kind {
            SourceKind::AnimatedGif => {
                let total: u64 = self
                    .frames
                    .iter()
                    .map(|frame| u64::from(frame.delay_ms))
                    .sum();
                let count = u64::try_from(self.frames.len()).unwrap_or(1).max(1);
                u32::try_from(total / count).unwrap_or(10).max(10)
            }
            SourceKind::StillSequence => (1000 / fps.max(1)).max(10),
            SourceKind::Video => 1000 / fps.max(1),
        }
    }
}

/// 载入失败原因(用于选择对应的本地化提示)。
enum LoadFailure {
    /// 视频解码失败（格式不受支持/文件损坏）。
    VideoDecode(String),
    /// GIF / 图片解码失败或序列尺寸不一致。
    Decode,
}

/// 后台编码请求(全部数据已脱离 UI 线程)。
struct EncodeRequest {
    frames: Vec<Vec<u8>>,
    width: u32,
    height: u32,
    out_width: u32,
    out_height: u32,
    delay_ms: u32,
}

/// 后台编码产物 + 首帧预览。
struct EncodedResult {
    outcome: EncodeOutcome,
    preview_width: u32,
    preview_height: u32,
    preview_rgba: Vec<u8>,
}

impl VideoToGifView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let fps = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(FPS_OPTIONS.to_vec()),
                Some(IndexPath::default().row(1)),
                window,
                cx,
            )
        });
        let width = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(WIDTH_OPTIONS.to_vec()),
                Some(IndexPath::default().row(1)),
                window,
                cx,
            )
        });
        let start = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("0")
                .placeholder(i18n::t(lang, "tools.video_to_gif.label_start"))
        });
        let end = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value("3")
                .placeholder(i18n::t(lang, "tools.video_to_gif.label_end"))
        });
        let mut view = Self {
            fps,
            width,
            start,
            end,
            source: None,
            preview: None,
            result: None,
            error: None,
            status: None,
            busy: false,
            task: None,
        };
        if let Ok(path) = std::env::var("QRAFT_GPUI_VIDEO_SAMPLE") {
            view.load_paths(vec![PathBuf::from(path)], lang, window, cx);
        }
        view
    }

    /// 选择素材:GIF / 图片可多选(多张图片按选择顺序组成序列)。
    fn choose_files(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.busy {
            return;
        }
        let image_filter = i18n::t(lang, "tools.image_converter.section_image");
        let video_filter = i18n::t(lang, "tools.video_to_gif.section_video");
        let Some(paths) = rfd::FileDialog::new()
            .add_filter(image_filter, IMAGE_EXTENSIONS)
            .add_filter(video_filter, VIDEO_EXTENSIONS)
            .pick_files()
        else {
            return;
        };
        self.load_paths(paths, lang, window, cx);
    }

    /// 后台读取并解码素材;完成后回到 UI 线程更新预览与状态。
    fn load_paths(
        &mut self,
        paths: Vec<PathBuf>,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if paths.is_empty() {
            return;
        }
        self.error = None;
        self.status = Some(i18n::t(lang, "tools.video_to_gif.running").to_string());
        self.busy = true;
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let loaded = async_cx
                .background_executor()
                .spawn(async move { load_sources(&paths) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.video_to_gif_mut() else {
                    return;
                };
                view.busy = false;
                view.task = None;
                match loaded {
                    Ok(source) => {
                        view.preview = source
                            .frames
                            .first()
                            .and_then(|frame| {
                                to_render_image(source.width, source.height, frame.rgba.clone())
                            });
                        view.status = Some(source_status(&source, lang));
                        view.source = Some(source);
                        view.result = None;
                        view.error = None;
                        if std::env::var("QRAFT_GPUI_VIDEO_ENCODE").is_ok() {
                            view.encode(lang, window, cx);
                        }
                    }
                    Err(LoadFailure::VideoDecode(message)) => {
                        view.error = Some(format!(
                            "{}: {message}",
                            i18n::t(lang, "tools.video_to_gif.error_decode")
                        ));
                        view.status = None;
                        view.source = None;
                        view.preview = None;
                        view.result = None;
                    }
                    Err(LoadFailure::Decode) => {
                        view.error = Some(i18n::t_with(
                            lang,
                            "tools.video_to_gif.failed",
                            &[(
                                "message",
                                i18n::t(lang, "tools.image_converter.error_decode"),
                            )],
                        ));
                        view.status = None;
                        view.source = None;
                        view.preview = None;
                        view.result = None;
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 按当前参数抽帧并在后台编码 GIF。
    fn encode(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.busy {
            return;
        }
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let fps = selected_u32(&self.fps, cx, 10).max(1);
        let out_width = selected_u32(&self.width, cx, 480).clamp(1, MAX_DIM);
        let duration_ms = source.duration_ms(fps);
        let start_ms = parse_seconds(&self.start.read(cx).value()).unwrap_or(0);
        let end_ms = parse_seconds(&self.end.read(cx).value()).unwrap_or(duration_ms);
        if end_ms <= start_ms {
            self.error =
                Some(i18n::t(lang, "tools.video_to_gif.invalid_range").to_string());
            self.status = None;
            cx.notify();
            return;
        }
        let indices = video_to_gif_gif::sample_indices(
            source.frames.len(),
            source.source_delay_ms(fps),
            fps,
            start_ms,
            end_ms,
        );
        if indices.is_empty() {
            self.error =
                Some(i18n::t(lang, "tools.video_to_gif.invalid_range").to_string());
            self.status = None;
            cx.notify();
            return;
        }
        let out_height = scale_height(source.width, source.height, out_width);
        let frames: Vec<Vec<u8>> = indices
            .iter()
            .filter_map(|&index| source.frames.get(index))
            .map(|frame| frame.rgba.clone())
            .collect();
        let request = EncodeRequest {
            frames,
            width: source.width,
            height: source.height,
            out_width,
            out_height,
            delay_ms: (1000 / fps).max(20),
        };
        self.error = None;
        self.result = None;
        self.status = Some(i18n::t(lang, "tools.video_to_gif.progress_encode").to_string());
        self.busy = true;
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let encoded = async_cx
                .background_executor()
                .spawn(async move { run_encode(&request) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.video_to_gif_mut() else {
                    return;
                };
                view.busy = false;
                view.task = None;
                match encoded {
                    Ok(encoded) => {
                        view.preview = to_render_image(
                            encoded.preview_width,
                            encoded.preview_height,
                            encoded.preview_rgba,
                        );
                        view.status = Some(result_info(&encoded.outcome, lang));
                        view.result = Some(encoded.outcome);
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            lang,
                            "tools.video_to_gif.failed",
                            &[("message", &error.to_string())],
                        ));
                        view.status = None;
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 保存编码结果到用户选择的 GIF 路径。
    fn save_result(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let file_name = self
            .source
            .as_ref()
            .map_or_else(|| "output.gif".to_string(), |source| gif_file_name(&source.name));
        let save = {
            let Some(result) = self.result.as_ref() else {
                return;
            };
            let Some(path) = rfd::FileDialog::new()
                .add_filter("GIF", GIF_EXTENSIONS)
                .set_file_name(file_name)
                .save_file()
            else {
                return;
            };
            std::fs::write(&path, &result.bytes).map(|()| path)
        };
        match save {
            Ok(path) => {
                self.status = Some(i18n::t_with(
                    lang,
                    "tools.base64_codec.saved_to_path",
                    &[("path", &path.display().to_string())],
                ));
                self.error = None;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    lang,
                    "tools.base64_codec.save_failed",
                    &[("message", &error.to_string())],
                ));
                self.status = None;
            }
        }
        cx.notify();
    }

    /// 清空素材、预览与结果。
    fn clear(&mut self, cx: &mut Context<ToolView>) {
        self.source = None;
        self.preview = None;
        self.result = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let fps = selected_u32(&self.fps, cx, 10).max(1);

        let duration_suffix = self.source.as_ref().map(|source| {
            let ms = source.duration_ms(fps);
            format!(" / {}.{}s", ms / 1000, (ms % 1000) / 100)
        });
        let range = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                Input::new(&self.start)
                    .small()
                    .w(px(72.))
                    .disabled(self.source.is_none()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child("→"),
            )
            .child(
                Input::new(&self.end)
                    .small()
                    .w(px(72.))
                    .disabled(self.source.is_none()),
            )
            .children(duration_suffix.map(|suffix| {
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(suffix)
            }));

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.video_to_gif.label_range"),
                Some(i18n::t(lang, "tools.video_to_gif.section_hint")),
                range.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.video_to_gif.label_fps"),
                None,
                Select::new(&self.fps)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.video_to_gif.caption_width"),
                None,
                Select::new(&self.width)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
        ];

        let mut actions = vec![
            Button::new("vtg-open")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.base64_codec.choose_file"))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.video_to_gif_mut() {
                        view.choose_files(lang, window, cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
        ];
        if self.source.is_some() {
            actions.push(
                Button::new("vtg-clear")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.video_to_gif.clear"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.video_to_gif_mut() {
                            view.clear(cx);
                        }
                    }))
                    .into_any_element(),
            );
        }
        actions.push(
            Button::new("vtg-convert")
                .small()
                .primary()
                .label(if self.busy {
                    i18n::t(lang, "tools.video_to_gif.running")
                } else {
                    i18n::t(lang, "tools.video_to_gif.convert")
                })
                .disabled(self.source.is_none() || self.busy)
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.video_to_gif_mut() {
                        view.encode(lang, window, cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
        );
        if self.result.is_some() {
            actions.push(
                Button::new("vtg-save")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.video_to_gif.download"))
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.video_to_gif_mut() {
                            view.save_result(lang, cx);
                        }
                    }))
                    .into_any_element(),
            );
        }

        let status_row = self.status.as_ref().map(|status| {
            div()
                .flex_shrink_0()
                .border_t_1()
                .border_color(theme.border)
                .px(px(8.))
                .py(px(2.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(status.clone())
        });

        let body = if let Some(error) = self.error.as_ref() {
            config::error_banner(error, cx)
        } else {
            let content = if let Some(preview) = self.preview.as_ref() {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(12.))
                    .child(img(preview.clone()).size_full().object_fit(ObjectFit::Contain))
                    .into_any_element()
            } else {
                config::empty_hint(i18n::t(lang, "tools.base64_codec.choose_file"), cx)
            };
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(content)
                .children(status_row)
                .into_any_element()
        };

        let title = i18n::t(lang, "tools.video_to_gif.section_video").to_string();
        let pane = config::text_pane(title, actions, body, cx);

        div()
            .id("video-to-gif")
            .on_drop(config::drop_paths(cx, move |this, path, window, cx| {
                if let Some(view) = this.video_to_gif_mut() {
                    view.load_paths(vec![path], lang, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.video_to_gif.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(pane))
            .into_any_element()
    }
}

/// 读取选择素材:单个 GIF 走动画解码,其余按图片序列逐张载入。
fn load_sources(paths: &[PathBuf]) -> Result<Source, LoadFailure> {
    let Some(first) = paths.first() else {
        return Err(LoadFailure::Decode);
    };
    if paths
        .iter()
        .any(|path| has_extension(path, VIDEO_EXTENSIONS))
    {
        let path = paths
            .iter()
            .find(|path| has_extension(path, VIDEO_EXTENSIONS))
            .ok_or(LoadFailure::Decode)?;
        // Media Foundation 在已初始化的 GPUI 线程池 STA 上可能死锁；
        // 用独立线程（MTA）解码，再回投结果。
        let decode_path = path.clone();
        let decoded = std::thread::spawn(move || {
            crate::logic::video_decode::decode_video(&decode_path, 15, MAX_FRAMES)
        })
        .join()
        .map_err(|_| LoadFailure::VideoDecode("decode thread panicked".to_string()))?
        .map_err(LoadFailure::VideoDecode)?;
        if decoded.width > MAX_DIM
            || decoded.height > MAX_DIM
            || decoded.width == 0
            || decoded.height == 0
        {
            return Err(LoadFailure::VideoDecode(
                "video dimensions exceed limit".to_string(),
            ));
        }
        return Ok(Source {
            name: file_name(path),
            width: decoded.width,
            height: decoded.height,
            frames: decoded
                .frames
                .into_iter()
                .map(|rgba| SourceFrame {
                    rgba,
                    delay_ms: decoded.delay_ms,
                })
                .collect(),
            kind: SourceKind::Video,
        });
    }

    if paths.len() == 1 && has_extension(first, GIF_EXTENSIONS) {
        let bytes = std::fs::read(first).map_err(|_| LoadFailure::Decode)?;
        let decoded = video_to_gif_gif::decode_gif(&bytes).map_err(|_| LoadFailure::Decode)?;
        return Ok(Source {
            name: file_name(first),
            width: decoded.width,
            height: decoded.height,
            frames: decoded
                .frames
                .into_iter()
                .map(|frame| SourceFrame {
                    rgba: frame.rgba,
                    delay_ms: frame.delay_ms,
                })
                .collect(),
            kind: SourceKind::AnimatedGif,
        });
    }

    let mut frames = Vec::new();
    let mut width = 0u32;
    let mut height = 0u32;
    for path in paths {
        let (frame_width, frame_height, rgba) =
            video_to_gif_gif::load_image(path).map_err(|_| LoadFailure::Decode)?;
        if frames.is_empty() {
            width = frame_width;
            height = frame_height;
        } else if frame_width != width || frame_height != height {
            return Err(LoadFailure::Decode);
        }
        frames.push(SourceFrame {
            rgba,
            delay_ms: 0,
        });
        if frames.len() > MAX_FRAMES {
            return Err(LoadFailure::Decode);
        }
    }
    if frames.is_empty() {
        return Err(LoadFailure::Decode);
    }
    Ok(Source {
        name: file_name(first),
        width,
        height,
        frames,
        kind: SourceKind::StillSequence,
    })
}

/// 后台编码:逐帧等比缩放后统一编码。
fn run_encode(request: &EncodeRequest) -> Result<EncodedResult, GifError> {
    let mut frames = Vec::with_capacity(request.frames.len());
    for frame in &request.frames {
        frames.push(video_to_gif_gif::resize_rgba(
            request.width,
            request.height,
            frame,
            request.out_width,
            request.out_height,
        )?);
    }
    let outcome = video_to_gif_gif::encode_rgba_frames(
        request.out_width,
        request.out_height,
        &frames,
        request.delay_ms,
    )?;
    let preview_rgba = frames.first().cloned().unwrap_or_default();
    Ok(EncodedResult {
        outcome,
        preview_width: request.out_width,
        preview_height: request.out_height,
        preview_rgba,
    })
}

/// RGBA8 → GPUI 可渲染图像。
fn to_render_image(width: u32, height: u32, rgba: Vec<u8>) -> Option<Arc<gpui::RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, rgba)?;
    Some(Arc::new(gpui::RenderImage::new(vec![
        image::Frame::new(buffer),
    ])))
}

/// 等比缩放后的输出高度(至少 1 像素),用 u64 中间量避免溢出。
fn scale_height(width: u32, height: u32, out_width: u32) -> u32 {
    let scaled = u64::from(height) * u64::from(out_width) / u64::from(width.max(1));
    u32::try_from(scaled.max(1)).unwrap_or(1).min(MAX_DIM)
}

/// 从下拉选择读取数值(选项本身是数字字面量)。
fn selected_u32(
    state: &gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    cx: &gpui::App,
    fallback: u32,
) -> u32 {
    state
        .read(cx)
        .selected_value()
        .copied()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(fallback)
}

/// 秒文本 → 毫秒;空值 / 非法值 / 负值返回 `None`(由调用方取默认值)。
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn parse_seconds(value: &str) -> Option<u64> {
    let seconds: f64 = value.trim().parse().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    Some((seconds * 1000.0).round() as u64)
}

/// 源素材状态行(文件名 / 尺寸 / 帧数)。
fn source_status(source: &Source, lang: Lang) -> String {
    format!(
        "{} · {}×{} · {}: {}",
        source.name,
        source.width,
        source.height,
        i18n::t(lang, "tools.image_metadata.label_frames"),
        source.frames.len()
    )
}

/// 编码结果状态行(帧数 / 颜色数 / 体积 / 耗时)。
fn result_info(outcome: &EncodeOutcome, lang: Lang) -> String {
    i18n::t_with(
        lang,
        "tools.video_to_gif.result_info",
        &[
            ("frames", &outcome.frames.to_string()),
            ("colors", &outcome.colors_used.to_string()),
            ("size", &format_bytes(outcome.bytes.len() as u64)),
            ("ms", &outcome.elapsed_ms.to_string()),
        ],
    )
}

/// 体积格式化(1024 进制,一位小数)。
fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    if bytes < KB {
        format!("{bytes} B")
    } else if bytes < MB {
        format!("{}.{} KB", bytes / KB, (bytes % KB) * 10 / KB)
    } else {
        format!("{}.{} MB", bytes / MB, (bytes % MB) * 10 / MB)
    }
}

/// 源文件名(无文件名时用完整路径兜底)。
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// 源文件名 → `*.gif` 下载名。
fn gif_file_name(source_name: &str) -> String {
    let stem = source_name
        .rsplit_once('.')
        .map_or(source_name, |(stem, _)| stem);
    if stem.is_empty() {
        "output.gif".to_string()
    } else {
        format!("{stem}.gif")
    }
}

/// 扩展名匹配(大小写不敏感)。
fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}
