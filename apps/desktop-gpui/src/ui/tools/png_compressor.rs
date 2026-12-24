//! PNG 压缩（GPUI 视图）：OxiPNG 无损优化 / 调色板量化有损压缩。
//!
//! 双引擎语义与 Tauri 壳的 `media/png.rs` 一致：
//! - 无损：`oxipng::optimize_from_memory`（固定预设 4）。
//! - 有损：中位切分（median-cut）量化 + 可选 Floyd-Steinberg 抖动，输出
//!   Indexed 调色板 PNG；解码归一化与量化函数从 Tauri 版原样搬入，避免
//!   在两壳之间依赖 Tauri crate。
//!
//! 压缩在后台执行器上跑（OxiPNG 预设 4 含 zopfli，大图耗时明显），完成后
//! 回到 UI 上下文更新结果与预览。

#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Disableable, Icon, IndexPath, Sizable};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, InteractiveElement, IntoElement,
    ObjectFit, ParentElement, StatefulInteractiveElement, Styled, StyledImage, Task, Window, div,
    img, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 无损优化等级（OxiPNG preset，与 Tauri 版一致）。
const LOSSLESS_LEVELS: [u8; 4] = [1, 2, 4, 6];
/// 有损调色板颜色数档位（与 Tauri 版一致）。
const COLOR_OPTIONS: [&str; 4] = ["64", "128", "192", "255"];
const PNG_MAGIC: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;

/// RGBA8 像素缓冲（解码归一化产物）。
struct RgbaPixels {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// 后台载入结果（预览已换成 BGRA 字节，纹理在 UI 线程创建）。
struct LoadedPng {
    name: String,
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    preview_bgra: Vec<u8>,
}

/// 压缩结果：产物字节 + 前后体积 + 实际调色板条目数。
struct CompressedPng {
    bytes: Vec<u8>,
    input_bytes: usize,
    output_bytes: usize,
    colors_used: Option<usize>,
    duration_ms: u64,
}

/// 已载入的源 PNG。
struct PngSource {
    name: String,
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    preview: Arc<gpui::RenderImage>,
}

/// 一次压缩结果（含预览）。
struct PngResult {
    bytes: Vec<u8>,
    input_bytes: usize,
    output_bytes: usize,
    colors_used: Option<usize>,
    duration_ms: u64,
    preview: Arc<gpui::RenderImage>,
}

/// 批量队列项的执行态。
#[derive(Clone, Debug, PartialEq, Eq)]
enum BatchStatus {
    Pending,
    Done,
    Error(String),
}

/// 批量队列项：路径 + 执行态 + 产物。
struct BatchItem {
    name: String,
    path: PathBuf,
    input_bytes: usize,
    status: BatchStatus,
    output: Option<Vec<u8>>,
    colors_used: Option<usize>,
    /// 该项执行时使用的引擎（决定下载文件后缀）。
    lossless: bool,
}

/// PNG 压缩工具视图。
pub struct PngCompressorView {
    lossless: bool,
    level: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    colors: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    dither: bool,
    source: Option<PngSource>,
    result: Option<PngResult>,
    batch: Vec<BatchItem>,
    batch_running: bool,
    error: Option<String>,
    status: Option<String>,
    task: Option<Task<()>>,
    batch_task: Option<Task<()>>,
    /// 单图载入代次与任务：连续拖入多张 PNG 只应用最后一次。
    load_seq: u64,
    load_task: Option<Task<()>>,
    save_task: Option<Task<()>>,
    window_handle: AnyWindowHandle,
}

impl PngCompressorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let level = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.png_compressor.level_1"),
                    i18n::t(lang, "tools.png_compressor.level_2"),
                    i18n::t(lang, "tools.png_compressor.level_4"),
                    i18n::t(lang, "tools.png_compressor.level_6"),
                ]),
                Some(IndexPath::default().row(1)),
                window,
                cx,
            )
        });
        let colors = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    "64",
                    "128",
                    "192",
                    i18n::t(lang, "tools.png_compressor.colors_max"),
                ]),
                Some(IndexPath::default().row(2)),
                window,
                cx,
            )
        });
        Self {
            lossless: true,
            level,
            colors,
            dither: false,
            source: None,
            result: None,
            batch: Vec::new(),
            batch_running: false,
            error: None,
            status: None,
            task: None,
            batch_task: None,
            load_seq: 0,
            load_task: None,
            save_task: None,
            window_handle: window.window_handle(),
        }
    }

    /// 当前颜色档位（64 / 128 / 192 / 255）。
    fn selected_colors(&self, cx: &App) -> usize {
        let index = self
            .colors
            .read(cx)
            .selected_index(cx)
            .map_or(2, |index| index.row);
        colors_for_index(index)
    }

    /// 当前无损优化等级（1 / 2 / 4 / 6）。
    fn selected_level(&self, cx: &App) -> u8 {
        let index = self
            .level
            .read(cx)
            .selected_index(cx)
            .map_or(1, |index| index.row);
        level_for_index(index)
    }

    /// 打开一个或多个 PNG；≥2 个进入批量队列。
    fn pick_file(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(lang, "tools.png_compressor.only_png_files"),
                &["png"],
            )
            .pick_files();
        let Some(paths) = picked else {
            return;
        };
        self.intake(paths, lang, window, cx);
    }

    /// 入口统一分流：0 个提示、1 个单图预览、≥2 个进批量队列。
    fn intake(
        &mut self,
        paths: Vec<PathBuf>,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let pngs: Vec<PathBuf> = paths.into_iter().filter(|path| is_png_path(path)).collect();
        match pngs.len() {
            0 => {
                self.error =
                    Some(i18n::t(lang, "tools.png_compressor.only_png_files").to_string());
                cx.notify();
            }
            1 => self.load_path(&pngs[0], lang, window, cx),
            _ => self.enter_batch(pngs, window, cx),
        }
    }

    /// 批量模式：构建队列并清空单图预览。
    fn enter_batch(
        &mut self,
        paths: Vec<PathBuf>,
        _window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.batch = paths
            .into_iter()
            .map(|path| {
                let input_bytes = std::fs::metadata(&path)
                    .map_or(0, |meta| usize::try_from(meta.len()).unwrap_or(0));
                BatchItem {
                    name: file_name(&path),
                    path,
                    input_bytes,
                    status: BatchStatus::Pending,
                    output: None,
                    colors_used: None,
                    lossless: true,
                }
            })
            .collect();
        self.source = None;
        self.result = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 从指定路径载入 PNG（拖放与文件对话框共用）；读盘/解码/预览在后台线程。
    #[allow(clippy::needless_pass_by_ref_mut)]
    pub fn load_path(
        &mut self,
        path: &std::path::Path,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;
        let path = path.to_path_buf();
        self.error = None;
        self.status = None;
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_png_file(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.png_compressor_mut() else {
                    return;
                };
                if view.load_seq != seq {
                    return;
                }
                match result {
                    Ok(loaded) => view.apply_loaded_png(loaded, lang, window, cx),
                    Err(message) => {
                        view.source = None;
                        view.result = None;
                        view.error = Some(i18n::t_with(
                            lang,
                            "tools.png_compressor.compress_failed",
                            &[("message", &message)],
                        ));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 应用后台载入结果（纹理在 UI 线程创建）。
    fn apply_loaded_png(
        &mut self,
        loaded: LoadedPng,
        lang: Lang,
        _window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(preview) = preview_from_bgra(loaded.width, loaded.height, loaded.preview_bgra)
        else {
            self.error = Some(i18n::t(lang, "tools.png_compressor.only_png_files").to_string());
            cx.notify();
            return;
        };
        self.source = Some(PngSource {
            name: loaded.name,
            bytes: loaded.bytes,
            width: loaded.width,
            height: loaded.height,
            preview,
        });
        self.result = None;
        self.error = None;
        self.status = None;
        self.batch.clear();
        cx.notify();
    }

    /// 从剪贴板载入图片（编码 PNG / 解码 / 预览全部在后台线程）。
    #[allow(clippy::needless_pass_by_ref_mut)]
    pub fn load_clipboard(
        &mut self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;
        self.error = None;
        self.status = None;
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async {
                    let rgba = config::clipboard_rgba()?;
                    let bytes = config::rgba_to_png(&rgba)?;
                    load_png_bytes("clipboard.png".to_string(), bytes)
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.png_compressor_mut() else {
                    return;
                };
                if view.load_seq != seq {
                    return;
                }
                if let Some(loaded) = result {
                    view.apply_loaded_png(loaded, lang, window, cx);
                } else {
                    view.error = Some(
                        i18n::t(lang, "tools.png_compressor.only_png_files").to_string(),
                    );
                    cx.notify();
                }
            });
        }));
    }

    /// 后台执行压缩，完成后回到 UI 线程更新结果。
    fn compress(&mut self, lang: Lang, window: &Window, cx: &mut Context<ToolView>) {
        if self.task.is_some() {
            return;
        }
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let bytes = source.bytes.clone();
        let lossless = self.lossless;
        let colors = self.selected_colors(cx);
        let level = self.selected_level(cx);
        let dither = self.dither;
        self.error = None;
        self.status = None;
        cx.notify();

        let executor = cx.background_executor().clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let outcome = executor
                .spawn(async move {
                    let output = compress_png(&bytes, lossless, colors, dither, level)?;
                    let decoded = decode_png_rgba(&output.bytes)?;
                    let preview_bgra = preview_bytes_png(&decoded);
                    Ok::<_, String>((
                        output,
                        decoded.width,
                        decoded.height,
                        preview_bgra,
                    ))
                })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.png_compressor_mut() else {
                    return;
                };
                view.task = None;
                match outcome {
                    Ok((output, width, height, preview_bgra)) => {
                        let Some(preview) = preview_from_bgra(width, height, preview_bgra) else {
                            view.result = None;
                            view.error = Some(i18n::t(
                                lang,
                                "tools.png_compressor.only_png_files",
                            )
                            .to_string());
                            cx.notify();
                            return;
                        };
                        view.status = Some(i18n::t_with(
                            lang,
                            "tools.png_compressor.compress_success",
                            &[
                                ("input", &format_bytes(output.input_bytes)),
                                ("output", &format_bytes(output.output_bytes)),
                            ],
                        ));
                        view.result = Some(PngResult {
                            preview,
                            bytes: output.bytes,
                            input_bytes: output.input_bytes,
                            output_bytes: output.output_bytes,
                            colors_used: output.colors_used,
                            duration_ms: output.duration_ms,
                        });
                        view.error = None;
                    }
                    Err(message) => {
                        view.result = None;
                        view.status = None;
                        view.error = Some(i18n::t_with(
                            lang,
                            "tools.png_compressor.compress_failed",
                            &[("message", &message)],
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    #[allow(clippy::needless_pass_by_ref_mut)]
    fn save(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(result) = self.result.as_ref() else {
            return;
        };
        let bytes = result.bytes.clone();
        let stem = self
            .source
            .as_ref()
            .and_then(|source| Path::new(&source.name).file_stem())
            .map_or_else(
                || "image".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
        let suffix = if self.lossless { ".min.png" } else { ".q.png" };
        let default_name = format!("{stem}{suffix}");
        let picked = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("PNG", &["png"])
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let handle = self.window_handle;
        self.save_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    std::fs::write(&path, &bytes).map_err(|error| error.to_string())
                })
                .await;
            let _ = handle.update(cx, |_, _, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    let Some(view) = this.png_compressor_mut() else {
                        return;
                    };
                    match result {
                        Ok(()) => view.error = None,
                        Err(error) => {
                            view.error = Some(i18n::t_with(
                                lang,
                                "tools.png_compressor.compress_failed",
                                &[("message", &error)],
                            ));
                        }
                    }
                    cx.notify();
                });
            });
        }));
    }

    fn clear(&mut self, cx: &mut Context<ToolView>) {
        self.source = None;
        self.result = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 清空批量队列。
    fn clear_batch(&mut self, cx: &mut Context<ToolView>) {
        self.batch.clear();
        self.batch_running = false;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 串行压缩批量队列（只跑仍为 pending 的项）。
    fn run_batch(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        if self.batch_running || self.batch.is_empty() {
            return;
        }
        let lossless = self.lossless;
        let colors = self.selected_colors(cx);
        let dither = self.dither;
        let level = self.selected_level(cx);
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
        self.error = None;
        self.status = None;
        cx.notify();

        let handle = self.window_handle;
        self.batch_task = Some(cx.spawn(async move |this, cx| {
            for (index, path) in jobs {
                let result = cx
                    .background_spawn(async move {
                        match std::fs::read(&path) {
                            Ok(bytes) => {
                                compress_png(&bytes, lossless, colors, dither, level)
                            }
                            Err(error) => Err(format!("{error}")),
                        }
                    })
                    .await;
                let _ = handle.update(cx, |_, _, app| {
                    let _ = this.update(app, |this: &mut ToolView, cx| {
                        if let Some(view) = this.png_compressor_mut()
                            && let Some(item) = view.batch.get_mut(index)
                        {
                            match result {
                                Ok(output) => {
                                    item.status = BatchStatus::Done;
                                    item.colors_used = output.colors_used;
                                    item.output = Some(output.bytes);
                                    item.lossless = lossless;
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
                    if let Some(view) = this.png_compressor_mut() {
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
                "tools.png_compressor.batch_partial",
                &[
                    ("done", &done.to_string()),
                    ("error", &error.to_string()),
                ],
            )
        } else {
            i18n::t_with(
                lang,
                "tools.png_compressor.batch_done",
                &[("count", &done.to_string())],
            )
        });
        cx.notify();
    }

    /// 保存批量队列里的单项产物。
    fn save_batch_item(&mut self, index: usize, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(item) = self.batch.get(index) else {
            return;
        };
        let Some(bytes) = item.output.clone() else {
            return;
        };
        let suffix = if item.lossless { ".min.png" } else { ".q.png" };
        let stem = Path::new(&item.name)
            .file_stem()
            .map_or_else(|| "image".to_string(), |stem| stem.to_string_lossy().into_owned());
        let picked = rfd::FileDialog::new()
            .set_file_name(format!("{stem}{suffix}"))
            .add_filter("PNG", &["png"])
            .save_file();
        let Some(path) = picked else {
            return;
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                self.status = Some(i18n::t(lang, "tools.png_compressor.save_result").to_string());
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        cx.notify();
    }

    /// 全部下载：选目标目录后按各自命名写盘。
    fn download_all(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let done: Vec<(String, Vec<u8>, bool)> = self
            .batch
            .iter()
            .filter_map(|item| {
                let bytes = item.output.clone()?;
                Some((item.name.clone(), bytes, item.lossless))
            })
            .collect();
        if done.is_empty() {
            return;
        }
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let mut saved = 0_usize;
        for (name, bytes, lossless) in done {
            let suffix = if lossless { ".min.png" } else { ".q.png" };
            let stem = Path::new(&name)
                .file_stem()
                .map_or_else(|| "image".to_string(), |stem| stem.to_string_lossy().into_owned());
            if std::fs::write(folder.join(format!("{stem}{suffix}")), bytes).is_ok() {
                saved += 1;
            }
        }
        self.status = Some(i18n::t_with(
            lang,
            "tools.png_compressor.batch_done",
            &[("count", &saved.to_string())],
        ));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let mode = TabBar::new("png-mode")
            .small()
            .segmented()
            .selected_index(usize::from(!self.lossless))
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.png_compressor_mut() {
                    // 与 Tauri 一致：切换模式保留已有结果，便于对比两种引擎。
                    view.lossless = *index == 0;
                    view.error = None;
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.png_compressor.mode_lossless")))
            .child(Tab::new().label(i18n::t(lang, "tools.png_compressor.mode_lossy")));
        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.png_compressor.caption_mode"),
            Some(i18n::t(lang, "tools.png_compressor.hint_mode")),
            mode.into_any_element(),
            cx,
        )];

        if self.lossless {
            rows.push(config::config_row(
                i18n::t(lang, "tools.png_compressor.caption_level"),
                Some(i18n::t(lang, "tools.png_compressor.hint_level")),
                Select::new(&self.level)
                    .small()
                    .w(px(160.))
                    .into_any_element(),
                cx,
            ));
        } else {
            rows.push(config::config_row(
                i18n::t(lang, "tools.png_compressor.label_colors"),
                Some(i18n::t(lang, "tools.png_compressor.hint_colors")),
                Select::new(&self.colors)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ));
            rows.push(config::config_row(
                i18n::t(lang, "tools.png_compressor.label_dither"),
                Some(i18n::t(lang, "tools.png_compressor.hint_dither")),
                Switch::new("png-dither")
                    .checked(self.dither)
                    .accessibility_label(i18n::t(lang, "tools.png_compressor.label_dither"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.png_compressor_mut() {
                            view.dither = *checked;
                            view.result = None;
                            view.status = None;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        let left_body = self.source.as_ref().map_or_else(
            || config::empty_hint(i18n::t(lang, "tools.png_compressor.dropzone_hint"), cx),
            |source| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(preview_area(&source.preview))
                    .child(info_bar(
                        format!(
                            "{} · {}×{}",
                            i18n::t_with(
                                lang,
                                "tools.png_compressor.original_size",
                                &[
                                    ("name", &source.name),
                                    ("size", &format_bytes(source.bytes.len())),
                                ],
                            ),
                            source.width,
                            source.height
                        ),
                        cx,
                    ))
                    .into_any_element()
            },
        );
        let left_title = self.source.as_ref().map_or_else(
            || i18n::t(lang, "tools.png_compressor.section_image").to_string(),
            |source| {
                i18n::t_with(
                    lang,
                    "tools.png_compressor.pane_original",
                    &[("size", &format_bytes(source.bytes.len()))],
                )
            },
        );
        let left_pane = config::text_pane(left_title, Vec::new(), left_body, cx);

        // 批量模式的「批量压缩」在顶部工具栏；单图压缩同样上移，右侧只保留保存动作。
        let actions: Vec<AnyElement> = if self.batch.is_empty() {
            vec![config::header_action_disabled(
                "png-save",
                i18n::t(lang, "tools.png_compressor.save_result"),
                None,
                self.result.is_none(),
                cx,
                cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.png_compressor_mut() {
                        view.save(lang, cx);
                    }
                }),
            )]
        } else {
            Vec::new()
        };

        let mut right_body = div().flex().flex_col().flex_1().min_h_0().w_full();
        if let Some(error) = self.error.as_ref() {
            right_body = right_body.child(config::error_banner(error, cx));
        }
        if let Some(result) = self.result.as_ref() {
            right_body = right_body
                .child(preview_area(&result.preview))
                .child(info_bar(result_info(lang, result), cx));
        } else if self.error.is_none() {
            right_body = right_body.child(config::empty_hint(
                i18n::t(lang, "tools.png_compressor.pane_pending"),
                cx,
            ));
        }
        if let Some(status) = self.status.as_ref() {
            right_body = right_body.child(info_bar(status.clone(), cx));
        }
        let right_title = self.result.as_ref().map_or_else(
            || i18n::t(lang, "tools.png_compressor.pane_result").to_string(),
            |result| {
                format!(
                    "{} · {}",
                    i18n::t(lang, "tools.png_compressor.pane_result"),
                    format_bytes(result.output_bytes)
                )
            },
        );
        let right_pane = config::text_pane(right_title, actions, right_body.into_any_element(), cx);

        let split = config::split_half(
            "png-compressor-split",
            crate::ui::tools::config::viewport_size(window).0,
            left_pane,
            right_pane,
            cx,
        );

        let main: AnyElement = if self.batch.is_empty() {
            split
        } else {
            self.render_batch(lang, cx)
        };

        div()
            .id("png-compressor")
            .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                style.bg(cx.theme().primary.opacity(0.05))
            })
            .on_drop(config::drop_paths_all(cx, move |this, paths, window, cx| {
                if let Some(view) = this.png_compressor_mut() {
                    view.intake(paths, lang, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.png_compressor.section_hint"),
                rows,
                cx,
            ))
            .child(self.render_toolbar(lang, cx))
            .child(div().flex_1().min_h_0().child(main))
            .into_any_element()
    }

    /// 内容区工具栏：标题 + 选择 / 粘贴 / 压缩（批量）等动作，对齐 Tauri 的图片区标题行。
    #[allow(clippy::too_many_lines)] // 单一动作组
    fn render_toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let busy = self.task.is_some();
        let mut actions = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                Button::new("png-pick")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.png_compressor.choose_png"))
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.png_compressor_mut() {
                            view.pick_file(lang, window, cx);
                        }
                    })),
            )
            .child(
                Button::new("png-paste")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "chrome.paste_image"))
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.png_compressor_mut() {
                            view.load_clipboard(lang, window, cx);
                        }
                    })),
            );

        if self.batch.is_empty() {
            actions = actions
                .child(
                    Button::new("png-clear")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.png_compressor.clear"))
                        .disabled(self.source.is_none())
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.png_compressor_mut() {
                                view.clear(cx);
                            }
                        })),
                )
                .child(
                    Button::new("png-compress")
                        .small()
                        .primary()
                        .label(if busy {
                            i18n::t(lang, "tools.png_compressor.compressing")
                        } else {
                            i18n::t(lang, "tools.png_compressor.compress")
                        })
                        .disabled(busy || self.source.is_none())
                        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.png_compressor_mut() {
                                view.compress(lang, window, cx);
                            }
                        })),
                );
        } else {
            let has_pending = self
                .batch
                .iter()
                .any(|item| item.status == BatchStatus::Pending);
            let has_done = self
                .batch
                .iter()
                .any(|item| item.status == BatchStatus::Done);
            let run_label = if self.batch_running {
                i18n::t(lang, "tools.png_compressor.batch_running")
            } else {
                i18n::t(lang, "tools.png_compressor.batch_run")
            };
            actions = actions
                .child(
                    Button::new("png-batch-run")
                        .small()
                        .primary()
                        .label(run_label)
                        .disabled(self.batch_running || !has_pending)
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.png_compressor_mut() {
                                view.run_batch(lang, cx);
                            }
                        })),
                )
                .child(
                    Button::new("png-batch-download-all")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.png_compressor.batch_download_all"))
                        .disabled(!has_done)
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.png_compressor_mut() {
                                view.download_all(lang, cx);
                            }
                        })),
                )
                .child(
                    Button::new("png-batch-clear")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.png_compressor.clear"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.png_compressor_mut() {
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
                    .child(i18n::t(lang, "tools.png_compressor.section_image")),
            )
            .child(actions)
            .into_any_element()
    }

    /// 批量队列面板：汇总 + 逐项状态 / 失败原因 / 单项下载。
    #[allow(clippy::too_many_lines)] // 单一列表视图树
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
            "tools.png_compressor.batch_summary",
            &[("count", &total.to_string()), ("done", &done.to_string())],
        );
        if saved > 0 {
            summary = format!(
                "{summary} · {}",
                i18n::t_with(
                    lang,
                    "tools.png_compressor.batch_saved",
                    &[("size", &format_bytes(saved))],
                )
            );
        }

        let mut body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .gap(px(8.))
            .p(px(12.));

        if let Some(error) = self.error.as_ref() {
            body = body.child(config::error_banner(error, cx));
        }

        body = body.child(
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
        );

        let mut list = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(560.))
            .gap(px(4.));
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
                    if let Some(colors) = item.colors_used {
                        row = row.child(
                            div().flex_shrink_0().text_color(theme.muted_foreground).child(
                                format!(
                                    "{colors} {}",
                                    i18n::t(lang, "tools.png_compressor.color_unit")
                                ),
                            ),
                        );
                    }
                    row = row.child(
                        div()
                            .id(("png-batch-save", index))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .text_color(theme.muted_foreground)
                            .hover(move |this| this.text_color(theme.foreground))
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.png_compressor_mut() {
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
                            .max_w(px(180.))
                            .truncate()
                            .text_color(theme.danger)
                            .child(format!(
                                "{}: {message}",
                                i18n::t(lang, "tools.png_compressor.batch_item_failed")
                            )),
                    );
                }
                BatchStatus::Pending => {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .text_color(theme.muted_foreground)
                            .child("—"),
                    );
                }
            }
            list = list.child(row);
        }
        body = body.child(list);

        if let Some(status) = self.status.as_ref() {
            body = body.child(info_bar(status.clone(), cx));
        }

        config::text_pane(
            i18n::t(lang, "tools.png_compressor.batch_title").to_string(),
            Vec::new(),
            body.into_any_element(),
            cx,
        )
    }
}

/// 解码 PNG 为 RGBA8（`EXPAND` 归一化 palette / tRNS / 低位深，`STRIP_16` 降到 8bit）。
fn decode_png_rgba(bytes: &[u8]) -> Result<RgbaPixels, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("PNG 解析失败: {error}"))?;
    let (color_type, _depth) = reader.output_color_type();
    let info = reader.info();
    let width = info.width;
    let height = info.height;
    let channels: usize = match color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err("unsupported color type Indexed after expand".into());
        }
    };
    let capacity = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(channels))
        .ok_or_else(|| "png dimensions overflow".to_string())?;
    let mut raw = vec![0u8; capacity];
    reader
        .next_frame(&mut raw)
        .map_err(|error| format!("PNG 解码失败: {error}"))?;

    let pixel_count = (width as usize) * (height as usize);
    let mut pixels = Vec::with_capacity(pixel_count * 4);
    for index in 0..pixel_count {
        match channels {
            1 => {
                let gray = raw[index];
                pixels.extend_from_slice(&[gray, gray, gray, 255]);
            }
            2 => {
                let gray = raw[index * 2];
                let alpha = raw[index * 2 + 1];
                pixels.extend_from_slice(&[gray, gray, gray, alpha]);
            }
            3 => pixels.extend_from_slice(&[
                raw[index * 3],
                raw[index * 3 + 1],
                raw[index * 3 + 2],
                255,
            ]),
            _ => pixels.extend_from_slice(&raw[index * 4..index * 4 + 4]),
        }
    }
    Ok(RgbaPixels {
        width,
        height,
        pixels,
    })
}

/// `OxiPNG` 无损优化（等级 1 / 2 / 4 / 6，与 Tauri 版档位一致）。
fn optimize_lossless(bytes: &[u8], level: u8) -> Result<Vec<u8>, String> {
    oxipng::optimize_from_memory(bytes, &oxipng::Options::from_preset(level))
        .map_err(|error| format!("OxiPNG 优化失败: {error}"))
}

/// 中位切分量化上下文。
struct Quantized {
    palette_rgb: Vec<[u8; 3]>,
    /// 透明保留槽固定为索引 0（`palette_rgb[0]` 只是占位）。
    indices: Vec<u8>,
    colors_used: usize,
    has_transparency: bool,
}

/// RGB 中位切分：对去重后的颜色按计数加权，反复在最长通道上切分直到达到目标色数。
fn median_cut_palette(hist: &HashMap<[u8; 3], u32>, target_colors: usize) -> Vec<[u8; 3]> {
    struct Bucket {
        colors: Vec<[u8; 3]>,
        counts: Vec<u32>,
    }

    impl Bucket {
        fn channel_range(&self, channel: usize) -> u32 {
            let (mut min, mut max) = (u8::MAX, u8::MIN);
            for color in &self.colors {
                min = min.min(color[channel]);
                max = max.max(color[channel]);
            }
            u32::from(max) - u32::from(min)
        }

        /// 桶内加权平均色（即调色板条目）。
        fn average(&self) -> [u8; 3] {
            let (mut r, mut g, mut b, mut total) = (0u64, 0u64, 0u64, 0u64);
            for (color, count) in self.colors.iter().zip(self.counts.iter()) {
                let count = u64::from(*count);
                r += u64::from(color[0]) * count;
                g += u64::from(color[1]) * count;
                b += u64::from(color[2]) * count;
                total += count;
            }
            if total == 0 {
                return [0, 0, 0];
            }
            [(r / total) as u8, (g / total) as u8, (b / total) as u8]
        }

        /// 在跨度最长的通道按加权中位数切分为两桶。
        fn split(&self) -> Option<(Self, Self)> {
            if self.colors.len() < 2 {
                return None;
            }
            let channel = (0..3)
                .max_by_key(|&index| self.channel_range(index))
                .unwrap_or(0);
            let mut order: Vec<usize> = (0..self.colors.len()).collect();
            order.sort_by_key(|&index| self.colors[index][channel]);
            let total: u32 = self.counts.iter().sum();
            let mut accumulated = 0u32;
            let mut split_at = order.len() / 2;
            for (position, &index) in order.iter().enumerate() {
                accumulated += self.counts[index];
                if accumulated * 2 >= total {
                    split_at = position + 1;
                    break;
                }
            }
            if split_at >= order.len() || split_at == 0 {
                split_at = order.len() / 2;
            }
            let (low, high) = order.split_at(split_at);
            let make = |indices: &[usize]| Self {
                colors: indices.iter().map(|&index| self.colors[index]).collect(),
                counts: indices.iter().map(|&index| self.counts[index]).collect(),
            };
            Some((make(low), make(high)))
        }
    }

    if hist.is_empty() {
        return Vec::new();
    }
    let initial = Bucket {
        colors: hist.keys().copied().collect(),
        counts: hist.values().copied().collect(),
    };
    let mut buckets = vec![initial];
    while buckets.len() < target_colors {
        let best = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.colors.len() >= 2)
            .max_by_key(|(_, bucket)| {
                let spread = (0..3)
                    .map(|channel| bucket.channel_range(channel))
                    .max()
                    .unwrap_or(0);
                let count: u32 = bucket.counts.iter().sum();
                u64::from(spread) * u64::from(count)
            });
        let Some((index, _)) = best else { break };
        let bucket = buckets.swap_remove(index);
        if let Some((low, high)) = bucket.split() {
            buckets.push(low);
            buckets.push(high);
        } else {
            buckets.push(bucket);
            break;
        }
    }
    buckets.iter().map(Bucket::average).collect()
}

/// 执行有损量化：完全透明像素 → 索引 0；其余映射到最近调色板色（可选 FS 抖动）。
fn quantize(image: &RgbaPixels, target_colors: usize, dither: bool) -> Quantized {
    let mut hist: HashMap<[u8; 3], u32> = HashMap::new();
    let pixel_count = (image.width as usize) * (image.height as usize);
    let mut has_transparency = false;
    for index in 0..pixel_count {
        let pixel = &image.pixels[index * 4..index * 4 + 4];
        if pixel[3] == 0 {
            has_transparency = true;
            continue;
        }
        *hist.entry([pixel[0], pixel[1], pixel[2]]).or_insert(0) += 1;
    }

    let budget = target_colors
        .saturating_sub(usize::from(has_transparency))
        .max(1);
    let quantized_palette = median_cut_palette(&hist, budget);
    let palette_rgb: Vec<[u8; 3]> = if has_transparency {
        std::iter::once([0, 0, 0])
            .chain(quantized_palette.iter().copied())
            .collect()
    } else {
        quantized_palette
    };

    // 最近邻查找（唯一色数 ≤ 数万、调色板 ≤ 256，线性扫描足够）。
    let nearest = |rgb: [u8; 3]| -> usize {
        let start = usize::from(has_transparency);
        let mut best_index = start.min(palette_rgb.len().saturating_sub(1));
        let mut best_distance = u32::MAX;
        for (index, color) in palette_rgb.iter().enumerate().skip(start) {
            let dr = i32::from(rgb[0]) - i32::from(color[0]);
            let dg = i32::from(rgb[1]) - i32::from(color[1]);
            let db = i32::from(rgb[2]) - i32::from(color[2]);
            let distance = u32::try_from(dr * dr + dg * dg + db * db).unwrap_or(u32::MAX);
            if distance < best_distance {
                best_distance = distance;
                best_index = index;
            }
        }
        best_index
    };

    let mut indices = vec![0u8; pixel_count];
    if dither {
        // Floyd-Steinberg：i16 误差缓冲逐行传播，映射仍走最近邻。
        let width = image.width as usize;
        let height = image.height as usize;
        let mut error = vec![0i16; pixel_count.saturating_mul(3)];
        let at = |x: usize, y: usize| y * width + x;
        for y in 0..height {
            for x in 0..width {
                let index = at(x, y);
                let pixel = &image.pixels[index * 4..index * 4 + 4];
                if pixel[3] == 0 {
                    continue;
                }
                let mut want = [0i32; 3];
                for channel in 0..3 {
                    want[channel] =
                        i32::from(pixel[channel]) + i32::from(error[index * 3 + channel]);
                    want[channel] = want[channel].clamp(0, 255);
                }
                let chosen = nearest([want[0] as u8, want[1] as u8, want[2] as u8]);
                indices[index] = chosen as u8;
                let palette_color = palette_rgb[chosen];
                let new_error = [
                    want[0] - i32::from(palette_color[0]),
                    want[1] - i32::from(palette_color[1]),
                    want[2] - i32::from(palette_color[2]),
                ];
                // 标准 FS 权重：x+1 7/16，x-1/y+1 3/16，y+1 5/16，x+1/y+1 1/16。
                let mut push = |x: usize, y: usize, weight: i32| {
                    if x < width && y < height {
                        let base = at(x, y) * 3;
                        for (channel, value) in new_error.iter().enumerate() {
                            error[base + channel] += ((value * weight) / 16) as i16;
                        }
                    }
                };
                push(x + 1, y, 7);
                if x > 0 {
                    push(x - 1, y + 1, 3);
                }
                push(x, y + 1, 5);
                push(x + 1, y + 1, 1);
            }
        }
    } else {
        for (index, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] == 0 {
                continue;
            }
            indices[index] = nearest([pixel[0], pixel[1], pixel[2]]) as u8;
        }
    }

    Quantized {
        colors_used: palette_rgb.len(),
        palette_rgb,
        indices,
        has_transparency,
    }
}

/// 把量化结果编码为 Indexed 调色板 PNG（PLTE + 可选 tRNS）。
fn encode_indexed_png(image: &RgbaPixels, quantized: &Quantized) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        let mut palette = Vec::with_capacity(quantized.palette_rgb.len() * 3);
        for color in &quantized.palette_rgb {
            palette.extend_from_slice(color);
        }
        encoder.set_palette(palette);
        if quantized.has_transparency {
            let trns: Vec<u8> = std::iter::once(0u8)
                .chain(std::iter::repeat_n(
                    255u8,
                    quantized.palette_rgb.len().saturating_sub(1),
                ))
                .collect();
            encoder.set_trns(trns);
        }
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("PNG 编码头失败: {error}"))?;
        writer
            .write_image_data(&quantized.indices)
            .map_err(|error| format!("PNG 编码失败: {error}"))?;
        writer
            .finish()
            .map_err(|error| format!("PNG 收尾失败: {error}"))?;
    }
    Ok(out)
}

/// 有损颜色数档位索引 → 调色板条目上限（64 / 128 / 192 / 255）。
fn colors_for_index(index: usize) -> usize {
    COLOR_OPTIONS[index.min(COLOR_OPTIONS.len() - 1)]
        .parse()
        .unwrap_or(192)
}

/// 无损等级索引 → `OxiPNG` preset（1 / 2 / 4 / 6）。
fn level_for_index(index: usize) -> u8 {
    LOSSLESS_LEVELS[index.min(LOSSLESS_LEVELS.len() - 1)]
}

/// PNG 路径判定（批量入口只按扩展名过滤；单图仍以魔数为准）。
fn is_png_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
}

/// 文件名展示（无效路径回退 image.png）。
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| "image.png".to_string(), |name| name.to_string_lossy().into_owned())
}

/// 压缩核心（同步阻塞实现，UI 负责放进后台执行器）。
fn compress_png(
    bytes: &[u8],
    lossless: bool,
    colors: usize,
    dither: bool,
    level: u8,
) -> Result<CompressedPng, String> {
    let started = Instant::now();
    if bytes.is_empty() {
        return Err("empty png input".into());
    }
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "png too large: {} bytes (max {MAX_INPUT_BYTES})",
            bytes.len()
        ));
    }
    let (output, colors_used) = if lossless {
        (optimize_lossless(bytes, level)?, None)
    } else {
        let image = decode_png_rgba(bytes)?;
        let quantized = quantize(&image, colors.clamp(2, 255), dither);
        (
            encode_indexed_png(&image, &quantized)?,
            Some(quantized.colors_used),
        )
    };
    Ok(CompressedPng {
        output_bytes: output.len(),
        bytes: output,
        input_bytes: bytes.len(),
        colors_used,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

/// GPUI 的 `RenderImage` 采样 BGRA；把 RGBA 交换 R/B 后交给渲染器。
/// 读取 PNG 文件并生成 BGRA 预览（后台线程）。
fn load_png_file(path: &std::path::Path) -> Result<LoadedPng, String> {
    let name = path.file_name().map_or_else(
        || "image.png".to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    load_png_bytes(name, bytes).ok_or_else(|| "not a PNG file".to_string())
}

/// 校验 PNG 魔数、解码并生成 BGRA 预览（后台线程）。
fn load_png_bytes(name: String, bytes: Vec<u8>) -> Option<LoadedPng> {
    if !bytes.starts_with(&PNG_MAGIC) {
        return None;
    }
    let decoded = decode_png_rgba(&bytes).ok()?;
    let preview_bgra = preview_bytes_png(&decoded);
    Some(LoadedPng {
        name,
        bytes,
        width: decoded.width,
        height: decoded.height,
        preview_bgra,
    })
}

/// RGBA 像素交换 R/B（后台线程）。
fn preview_bytes_png(image: &RgbaPixels) -> Vec<u8> {
    let mut buffer = image.pixels.clone();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    buffer
}

/// UI 线程用 BGRA 字节创建纹理；尺寸与字节数不匹配时返回 `None`。
fn preview_from_bgra(
    width: u32,
    height: u32,
    preview: Vec<u8>,
) -> Option<Arc<gpui::RenderImage>> {
    let frame = image::RgbaImage::from_raw(width, height, preview)?;
    Some(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        frame,
    )])))
}

/// 预览区：撑满面板并按 Contain 缩放。
fn preview_area(preview: &Arc<gpui::RenderImage>) -> AnyElement {
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .p(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            img(preview.clone())
                .max_w_full()
                .max_h_full()
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

/// 底部信息条（体积 / 节省比例 / 耗时等只读状态）。
fn info_bar(text: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_shrink_0()
        .w_full()
        .border_t_1()
        .border_color(theme.border)
        .px(px(8.))
        .py(px(4.))
        .truncate()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(text)
        .into_any_element()
}

/// 压缩结果信息行：输出体积 · 节省比例 · 耗时 · 调色板条目数。
fn result_info(lang: Lang, result: &PngResult) -> String {
    let mut parts = vec![format_bytes(result.output_bytes)];
    let saving = saving_percent(result.input_bytes, result.output_bytes);
    if saving > 0 {
        parts.push(i18n::t_with(
            lang,
            "tools.png_compressor.saving_percent",
            &[("percent", &saving.to_string())],
        ));
    } else if saving < 0 {
        parts.push(i18n::t_with(
            lang,
            "tools.png_compressor.increase_percent",
            &[("percent", &saving.unsigned_abs().to_string())],
        ));
    }
    parts.push(i18n::t_with(
        lang,
        "tools.png_compressor.duration_ms",
        &[("ms", &result.duration_ms.to_string())],
    ));
    if let Some(colors) = result.colors_used {
        parts.push(format!(
            "{colors} {}",
            i18n::t(lang, "tools.png_compressor.color_unit")
        ));
    }
    parts.join(" · ")
}

/// 节省百分比（正数 = 变小，负数 = 变大；整数截断足够展示）。
fn saving_percent(input: usize, output: usize) -> i64 {
    if input == 0 {
        return 0;
    }
    let input = i128::try_from(input).unwrap_or(i128::MAX);
    let output = i128::try_from(output).unwrap_or(i128::MAX);
    i64::try_from((input - output) * 100 / input).unwrap_or(0)
}

/// 体积展示（保留一位小数）。
#[allow(clippy::cast_precision_loss)] // 展示用途，无需精确到字节
fn format_bytes(bytes: usize) -> String {
    crate::logic::units::human_bytes(bytes as u64)
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    /// 用 `png` crate 编码 RGBA8 缓冲（Fast 压缩，给 `OxiPNG` 留出优化空间）。
    fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().expect("png header");
            writer.write_image_data(rgba).expect("png data");
            writer.finish().expect("png finish");
        }
        out
    }

    /// 64×64 平滑渐变：可压缩且颜色数远大于 16。
    fn gradient_png() -> Vec<u8> {
        let (width, height) = (64u32, 64u32);
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&[(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]);
            }
        }
        encode_rgba_png(width, height, &rgba)
    }

    #[test]
    fn lossless_is_not_larger_and_stays_valid_png() {
        let png = gradient_png();
        let output = compress_png(&png, true, 255, false, 2).expect("compress lossless");
        assert!(output.output_bytes <= png.len());
        assert_eq!(&output.bytes[..8], &PNG_MAGIC);
        assert!(output.colors_used.is_none());

        let decoded = decode_png_rgba(&output.bytes).expect("decode optimized png");
        assert_eq!((decoded.width, decoded.height), (64, 64));
    }

    #[test]
    fn lossy_output_is_indexed_and_within_256_colors() {
        let png = gradient_png();
        let output = compress_png(&png, false, 16, false, 2).expect("compress lossy");
        assert_eq!(&output.bytes[..8], &PNG_MAGIC);
        assert!(output.colors_used.unwrap_or(0) <= 16);

        let decoder = png::Decoder::new(Cursor::new(&output.bytes[..]));
        let reader = decoder.read_info().expect("read info");
        let info = reader.info();
        assert_eq!(info.color_type, png::ColorType::Indexed);
        let entries = info.palette.as_ref().map_or(0, |palette| palette.len() / 3);
        assert!(entries <= 256);

        let decoded_image = image::load_from_memory(&output.bytes).expect("image crate decode");
        assert_eq!((decoded_image.width(), decoded_image.height()), (64, 64));
    }

    #[test]
    fn invalid_input_is_error() {
        assert!(compress_png(b"", true, 255, false, 2).is_err());
        assert!(compress_png(b"not a png", false, 16, false, 2).is_err());
    }

    #[test]
    fn option_arrays_map_to_tauri_parity_values() {
        assert_eq!(level_for_index(0), 1);
        assert_eq!(level_for_index(1), 2);
        assert_eq!(level_for_index(2), 4);
        assert_eq!(level_for_index(3), 6);
        assert_eq!(level_for_index(9), 6);

        assert_eq!(colors_for_index(0), 64);
        assert_eq!(colors_for_index(1), 128);
        assert_eq!(colors_for_index(2), 192);
        assert_eq!(colors_for_index(3), 255);
    }

    #[test]
    fn png_path_filter_is_case_insensitive() {
        assert!(is_png_path(Path::new("a.png")));
        assert!(is_png_path(Path::new("A.PNG")));
        assert!(!is_png_path(Path::new("a.jpg")));
        assert!(!is_png_path(Path::new("png")));
    }
}
