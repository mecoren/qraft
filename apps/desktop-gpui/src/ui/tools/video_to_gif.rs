//! 视频转 GIF（GPUI 视图）。
//!
//! 视频解码走 Windows Media Foundation（系统解码器），只接受视频文件。
//!
//! 编码全部在后台线程完成：逐帧等比缩放、中位切分调色板与 LZW 压缩
//! 都在 [`video_to_gif_gif`] 中实现；产物 GIF 再在后台解回逐帧延时，
//! UI 线程只负责收集参数、播放动画预览与展示进度/结果。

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
use video_to_gif_gif::{EncodeOutcome, MAX_DIM};
#[cfg(windows)]
use video_to_gif_gif::MAX_FRAMES;

const FPS_OPTIONS: [&str; 4] = ["5 fps", "10 fps", "15 fps", "24 fps"];
const WIDTH_OPTIONS: [&str; 4] = ["320px", "480px", "640px", "854px"];
const GIF_EXTENSIONS: &[&str] = &["gif"];
const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "webm", "mkv", "avi", "mov", "m4v", "flv", "wmv", "ts", "m2ts", "ogv", "3gp",
];

/// 平台解码结果：(宽, 高, RGBA 帧序列, 帧间隔毫秒)。
type DecodedFrames = (u32, u32, Vec<Vec<u8>>, u32);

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

/// 已载入的素材：Media Foundation 解码出的视频帧。
struct Source {
    name: String,
    width: u32,
    height: u32,
    frames: Vec<SourceFrame>,
}

/// 素材帧(统一为源尺寸 RGBA8)。
#[derive(Clone)]
struct SourceFrame {
    rgba: Vec<u8>,
    delay_ms: u32,
}

impl Source {
    /// 片段总时长(ms)。
    fn duration_ms(&self) -> u64 {
        self.frames
            .iter()
            .map(|frame| u64::from(frame.delay_ms))
            .sum()
    }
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

    /// 选择视频文件（单文件，与 Tauri 的文件选择一致）。
    fn choose_files(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.busy {
            return;
        }
        let video_filter = i18n::t(lang, "tools.video_to_gif.section_video");
        let Some(path) = rfd::FileDialog::new()
            .add_filter(video_filter, VIDEO_EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.load_paths(vec![path], lang, window, cx);
    }

    /// 后台读取并解码素材;完成后回到 UI 线程更新预览与状态。
    fn load_paths(
        &mut self,
        paths: Vec<PathBuf>,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        // 与 Tauri 一致：只接受视频扩展名，GIF / 静态图片不再作为素材。
        if !has_extension(&path, VIDEO_EXTENSIONS) {
            self.error = Some(i18n::t(lang, "tools.video_to_gif.only_video_files").to_string());
            cx.notify();
            return;
        }
        self.error = None;
        self.status = Some(i18n::t(lang, "tools.video_to_gif.running").to_string());
        self.busy = true;
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let loaded = async_cx
                .background_executor()
                .spawn(async move { load_video(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.video_to_gif_mut() else {
                    return;
                };
                view.busy = false;
                view.task = None;
                match loaded {
                    Ok(source) => {
                        view.preview = source.frames.first().and_then(|frame| {
                            to_render_image(source.width, source.height, frame.rgba.clone())
                        });
                        view.status = Some(source_status(&source, lang));
                        // 默认片段：0 ~ min(3s, duration)；时长不足 3s 时贴合真实时长。
                        let seconds = source.duration_ms() / 1000;
                        let end_seconds = if seconds == 0 { 3 } else { seconds.min(3) };
                        view.start
                            .update(cx, |state, cx| state.set_value("0", window, cx));
                        view.end.update(cx, |state, cx| {
                            state.set_value(end_seconds.to_string(), window, cx);
                        });
                        view.source = Some(source);
                        view.result = None;
                        view.error = None;
                        if std::env::var("QRAFT_GPUI_VIDEO_ENCODE").is_ok() {
                            view.encode(lang, window, cx);
                        }
                    }
                    Err(message) => {
                        // 保留上一份素材与结果，只提示本次载入失败。
                        view.error = Some(format!(
                            "{}: {message}",
                            i18n::t(lang, "tools.video_to_gif.error_decode")
                        ));
                        view.status = view
                            .source
                            .as_ref()
                            .map(|source| source_status(source, lang));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 按当前参数抽帧并在后台编码 GIF。
    #[allow(clippy::too_many_lines)] // 采样 → 逐帧缩放 → 编码 → 解码预览的单一流水线
    fn encode(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.busy {
            return;
        }
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let fps = selected_u32(&self.fps, cx, 10).max(1);
        let out_width = selected_u32(&self.width, cx, 480).clamp(1, MAX_DIM);
        let duration_ms = source.duration_ms();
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
            (1000 / fps).max(1),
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
        let total = frames.len();
        let request = EncodeRequest {
            frames,
            width: source.width,
            height: source.height,
            out_width,
            out_height,
            delay_ms: (1000 / fps).max(20),
        };
        self.error = None;
        self.status = Some(i18n::t(lang, "tools.video_to_gif.progress_encode").to_string());
        self.busy = true;
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let executor = async_cx.background_executor().clone();
            let (out_width, out_height, delay_ms) =
                (request.out_width, request.out_height, request.delay_ms);
            let mut resized: Vec<Vec<u8>> = Vec::with_capacity(total);
            let mut failure = None;
            for (index, frame) in request.frames.into_iter().enumerate() {
                let (width, height) = (request.width, request.height);
                let converted = executor
                    .spawn(async move {
                        video_to_gif_gif::resize_rgba(width, height, &frame, out_width, out_height)
                    })
                    .await;
                match converted {
                    Ok(rgba) => resized.push(rgba),
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                }
                // 抽帧 / 缩放进度逐帧回报（对应 Tauri 的 progress_frames）。
                let done = index + 1;
                let _ = this.update(async_cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.video_to_gif_mut() {
                        view.status = Some(i18n::t_with(
                            lang,
                            "tools.video_to_gif.progress_frames",
                            &[("done", &done.to_string()), ("total", &total.to_string())],
                        ));
                        cx.notify();
                    }
                });
            }
            if failure.is_none() {
                let _ = this.update(async_cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.video_to_gif_mut() {
                        view.status =
                            Some(i18n::t(lang, "tools.video_to_gif.progress_encode").to_string());
                        cx.notify();
                    }
                });
            }
            let encoded = match failure {
                Some(error) => Err(error),
                None => {
                    // 编码后把产物 GIF 解回逐帧（含延时）供动画预览，帧缓冲在后台释放。
                    executor
                        .spawn(async move {
                            let outcome = video_to_gif_gif::encode_rgba_frames(
                                out_width, out_height, &resized, delay_ms,
                            )?;
                            // 编码完成后先释放缩放帧，再解码产物做动画预览。
                            drop(resized);
                            let decoded = video_to_gif_gif::decode_gif(&outcome.bytes)?;
                            Ok((outcome, decoded))
                        })
                        .await
                }
            };
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.video_to_gif_mut() else {
                    return;
                };
                view.busy = false;
                view.task = None;
                match encoded {
                    Ok((outcome, decoded)) => {
                        // 用产物 GIF 的全部帧构造动画预览（GPUI 按帧延时自动播放）。
                        view.preview = to_animated_render_image(&decoded);
                        view.status = Some(result_info(&outcome, lang));
                        view.result = Some(outcome);
                        view.error = None;
                    }
                    Err(error) => {
                        // 保留上一份结果，只把本次失败作为提示条展示。
                        view.error = Some(i18n::t_with(
                            lang,
                            "tools.video_to_gif.failed",
                            &[("message", &error.to_string())],
                        ));
                        view.status = view
                            .source
                            .as_ref()
                            .map(|source| source_status(source, lang));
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

        let duration_suffix = self.source.as_ref().map(|source| {
            let ms = source.duration_ms();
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
                    .text_size(gpui::rems(12.0 / 15.0))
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
                    .text_size(gpui::rems(12.0 / 15.0))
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
                .label(i18n::t(lang, "tools.video_to_gif.choose_video"))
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
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(status.clone())
        });

        // 错误只以提示条展示，预览 / 结果保持在原处（与 Tauri 的 toast 行为一致）。
        let content = if let Some(preview) = self.preview.as_ref() {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(12.))
                .child(
                    img(preview.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element()
        } else {
            config::empty_hint(i18n::t(lang, "tools.video_to_gif.dropzone_hint"), cx)
        };
        let mut body = div().flex().flex_col().flex_1().min_h_0();
        if let Some(error) = self.error.as_ref() {
            body = body.child(config::error_banner(error, cx));
        }
        let body = body.child(content).children(status_row).into_any_element();

        let title = i18n::t(lang, "tools.video_to_gif.section_video").to_string();
        let pane = config::text_pane(title, actions, body, cx);

        div()
            .id("video-to-gif")
            .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                style.bg(cx.theme().primary.opacity(0.05))
            })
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

/// 读取并解码视频（Windows Media Foundation 系统解码器）。
///
/// 非 Windows 保留同一入口但返回明确错误：GIF 编码管线仍然可用，
/// 只是没有系统视频解码器（CAP-07 既定边界）。
fn load_video(path: &Path) -> Result<Source, String> {
    // Media Foundation 在已初始化的 GPUI 线程池 STA 上可能死锁；
    // 用独立线程（MTA）解码，再回投结果。
    let decode_path = path.to_path_buf();
    let joined = std::thread::spawn(move || decode_video_frames(&decode_path))
        .join()
        .map_err(|_| "decode thread panicked".to_string())?;
    let (width, height, frames, delay_ms) = joined?;
    if width > MAX_DIM || height > MAX_DIM || width == 0 || height == 0 {
        return Err("video dimensions exceed limit".to_string());
    }
    Ok(Source {
        name: file_name(path),
        width,
        height,
        frames: frames
            .into_iter()
            .map(|rgba| SourceFrame { rgba, delay_ms })
            .collect(),
    })
}

/// 平台视频解码：Windows 走 Media Foundation，其余平台返回明确错误。
#[cfg(windows)]
fn decode_video_frames(path: &Path) -> Result<DecodedFrames, String> {
    let decoded = crate::logic::video_decode::decode_video(path, 15, MAX_FRAMES)?;
    Ok((decoded.width, decoded.height, decoded.frames, decoded.delay_ms))
}

#[cfg(not(windows))]
fn decode_video_frames(_path: &Path) -> Result<DecodedFrames, String> {
    Err("video decoding requires Windows Media Foundation".to_string())
}

/// RGBA8 → GPUI 可渲染图像。
fn to_render_image(width: u32, height: u32, rgba: Vec<u8>) -> Option<Arc<gpui::RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, rgba)?;
    Some(Arc::new(gpui::RenderImage::new(vec![
        image::Frame::new(buffer),
    ])))
}

/// 解码后的 GIF 帧序列 → GPUI 动画图像（`RenderImage` 按帧延时自动循环播放）。
fn to_animated_render_image(
    decoded: &video_to_gif_gif::DecodedImage,
) -> Option<Arc<gpui::RenderImage>> {
    let mut rendered = Vec::with_capacity(decoded.frames.len());
    for frame in &decoded.frames {
        let mut buffer =
            image::RgbaImage::from_raw(decoded.width, decoded.height, frame.rgba.clone())?;
        for pixel in buffer.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let delay = image::Delay::from_numer_denom_ms(frame.delay_ms.max(10), 1);
        rendered.push(image::Frame::from_parts(buffer, 0, 0, delay));
    }
    if rendered.is_empty() {
        return None;
    }
    Some(Arc::new(gpui::RenderImage::new(rendered)))
}

/// 等比缩放后的输出高度(至少 1 像素),用 u64 中间量避免溢出。
fn scale_height(width: u32, height: u32, out_width: u32) -> u32 {
    let scaled = u64::from(height) * u64::from(out_width) / u64::from(width.max(1));
    u32::try_from(scaled.max(1)).unwrap_or(1).min(MAX_DIM)
}

/// 从下拉选择读取数值（选项标签带单位，如 `10 fps` / `480px`）。
fn selected_u32(
    state: &gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    cx: &gpui::App,
    fallback: u32,
) -> u32 {
    state
        .read(cx)
        .selected_value()
        .copied()
        .and_then(parse_option_u32)
        .unwrap_or(fallback)
}

/// 选项标签 → 数值（去掉 `fps` 空白后缀与 `px` 单位后缀）。
fn parse_option_u32(label: &str) -> Option<u32> {
    label
        .split_whitespace()
        .next()?
        .trim_end_matches("px")
        .parse()
        .ok()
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

/// 体积格式化（与 Tauri `formatBytes` 同口径，1024 进制）。
fn format_bytes(bytes: u64) -> String {
    crate::logic::units::human_bytes(bytes)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_labels_parse_with_units() {
        assert_eq!(parse_option_u32("10 fps"), Some(10));
        assert_eq!(parse_option_u32("480px"), Some(480));
        assert_eq!(parse_option_u32("24"), Some(24));
        assert_eq!(parse_option_u32(""), None);
    }

    #[test]
    fn gif_names_replace_extension() {
        assert_eq!(gif_file_name("clip.mp4"), "clip.gif");
        assert_eq!(gif_file_name("clip"), "clip.gif");
        assert_eq!(gif_file_name(""), "output.gif");
    }
}
