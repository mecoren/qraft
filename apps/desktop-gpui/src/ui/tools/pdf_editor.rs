//! PDF 阅读器（GPUI，CAP-02 的 CAP-B 档）：元数据 + 页数 + 逐页文本。
//!
//! 不渲染页面位图、不编辑表单/标注；工具栏提供打开、翻页、复制本页与导出
//! 全文。解析走 `logic::pdf`（纯 Rust `lopdf`），全部在后台线程执行。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::component::ActiveTheme;
use gpui::component::input::{EditorState, Input, InputState};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    RenderImage, StatefulInteractiveElement, Styled, StyledImage, Task, TestSupportExt as _,
    Window, div, px, uniform_list,
};

use crate::i18n::{self, Lang};
use crate::logic::pdf::{self, PdfDoc};
use crate::logic::pdf_edit;
use crate::logic::pdf_render;
use crate::logic::units::human_bytes;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 打开后的 PDF 与其来源信息。
struct LoadedPdf {
    path: PathBuf,
    bytes_len: usize,
    doc: PdfDoc,
}

/// PDF 阅读器视图。
pub struct PdfEditorView {
    lang: Lang,
    doc: Option<LoadedPdf>,
    page_index: usize,
    page_text: gpui::Entity<EditorState>,
    /// 提取页的页码范围（`1-3,5,8-`，空表示全部）。
    page_range: gpui::Entity<InputState>,
    /// 当前页位图（纯 Rust hayro 栅格化）；渲染失败时为 None，仅保留文本。
    page_image: Option<Arc<RenderImage>>,
    error: Option<String>,
    status: Option<String>,
    load_task: Option<Task<()>>,
    export_task: Option<Task<()>>,
    render_task: Option<Task<()>>,
}

#[allow(clippy::needless_pass_by_ref_mut)]
impl PdfEditorView {
    /// 创建视图。
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let page_text = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .language("text")
        });
        let page_range = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.pdf_editor.pages_extract_hint"))
        });
        let mut view = Self {
            lang,
            doc: None,
            page_index: 0,
            page_text,
            page_range,
            page_image: None,
            error: None,
            status: None,
            load_task: None,
            export_task: None,
            render_task: None,
        };
        if let Ok(path) = std::env::var("QRAFT_GPUI_PDF_SAMPLE") {
            view.load_path(Path::new(&path), window, cx);
        }
        view
    }

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(i18n::t(self.lang, "tools.pdf_editor.open"), &["pdf"])
            .pick_file();
        if let Some(path) = picked {
            self.load_path(&path, window, cx);
        }
    }

    /// 文件关联/命令行入口。
    pub fn open_document_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_path(path, window, cx);
    }

    fn load_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        let path = path.to_path_buf();
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
                    let doc = std::panic::catch_unwind(|| pdf::load_pdf(&bytes))
                        .map_err(|_| "PDF parser panicked".to_string())??;
                    Ok::<_, String>(LoadedPdf {
                        path,
                        bytes_len: bytes.len(),
                        doc,
                    })
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(loaded) => view.apply_doc(loaded, window, cx),
                    Err(error) => {
                        view.error = Some(load_error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn apply_doc(&mut self, loaded: LoadedPdf, window: &mut Window, cx: &mut Context<ToolView>) {
        self.doc = Some(loaded);
        self.page_index = 0;
        self.error = None;
        self.status = None;
        self.show_page(0, window, cx);
        cx.notify();
    }

    fn show_page(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if index >= doc.doc.page_count {
            return;
        }
        self.page_index = index;
        let text = self.page_text(index);
        self.page_text
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.render_page(window, cx);
        cx.notify();
    }

    /// 后台栅格化当前页；页号切换后旧任务结果按页号丢弃。
    fn render_page(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.page_image = None;
            return;
        };
        let index = self.page_index;
        let path = doc.path.clone();
        self.page_image = None;
        self.render_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
                    pdf_render::render_page_png(&bytes, index, 1.5)
                })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                if view.page_index != index {
                    return;
                }
                match result {
                    Ok(png) => {
                        view.page_image = render_image(&png);
                        view.status = None;
                    }
                    Err(error) => {
                        view.page_image = None;
                        view.status = Some(error);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 保存生成的 PDF：弹另存为对话框，后台写盘后回填状态条。
    fn save_generated_pdf(
        &mut self,
        bytes: Vec<u8>,
        default_name: String,
        status: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let picked = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(default_name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let write_path = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&write_path, bytes) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(status);
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_op_failed",
                            &[("message", &error.to_string())],
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 按页码范围提取页为新 PDF。
    fn extract_range(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.pages_empty_doc").to_string());
            cx.notify();
            return;
        };
        let page_count = doc.doc.page_count;
        let input = self.page_range.read(cx).value().to_string();
        let pages = match pdf_edit::parse_page_range(&input, page_count) {
            Ok(pages) => pages,
            Err(_) => {
                self.error =
                    Some(i18n::t(self.lang, "tools.pdf_editor.pages_range_invalid").to_string());
                cx.notify();
                return;
            }
        };
        let source = doc.path.clone();
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let selected = pages.clone();
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&source).map_err(|error| error.to_string())?;
                    pdf_edit::extract_pages(&bytes, &selected)
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(bytes) => {
                        let status = i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_extract_done",
                            &[("pages", &pages.len().to_string())],
                        );
                        view.save_generated_pdf(
                            bytes,
                            format!("{stem}-pages.pdf"),
                            status,
                            window,
                            cx,
                        );
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_op_failed",
                            &[("message", &error)],
                        ));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 选择多份 PDF，与当前文档按选择顺序合并。
    fn merge_files(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.pages_empty_doc").to_string());
            cx.notify();
            return;
        };
        let current = doc.path.clone();
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files();
        let Some(paths) = picked else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let count = paths.len() + 1;
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let mut documents = Vec::with_capacity(paths.len() + 1);
                    documents.push(std::fs::read(&current).map_err(|error| error.to_string())?);
                    for path in &paths {
                        documents.push(std::fs::read(path).map_err(|error| error.to_string())?);
                    }
                    pdf_edit::merge_documents(&documents)
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(bytes) => {
                        let status = i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.merge_done",
                            &[("count", &count.to_string())],
                        );
                        view.save_generated_pdf(
                            bytes,
                            format!("{stem}-merged.pdf"),
                            status,
                            window,
                            cx,
                        );
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.merge_failed",
                            &[("message", &error)],
                        ));
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn page_text(&self, index: usize) -> String {
        let Some(doc) = self.doc.as_ref() else {
            return i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string();
        };
        match doc.doc.pages.get(index) {
            Some(Ok(text)) if !text.is_empty() => text.clone(),
            Some(Ok(_)) => i18n::t(self.lang, "tools.pdf_editor.page_empty").to_string(),
            Some(Err(error)) => i18n::t_with(
                self.lang,
                "tools.pdf_editor.page_error",
                &[("message", error)],
            ),
            None => String::new(),
        }
    }

    fn copy_page(&self, cx: &mut Context<ToolView>) {
        if self.doc.is_none() {
            return;
        }
        let text = self.page_text.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    fn export_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let text = pdf::export_text(&doc.doc);
        let default_name = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter("Text", &["txt"])
            .set_file_name(format!("{default_name}.txt"))
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let display = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let write_path = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&write_path, text) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.export_done",
                            &[("name", &display)],
                        ));
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.pdf_editor.export_failed")
                        ));
                    }
                }
                // 保持当前页文本不变，仅刷新状态条。
                cx.notify();
            });
        }));
    }

    /// 渲染工具页。
    #[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let toolbar = self.toolbar(lang, cx);

        let body = if let Some(doc) = self.doc.as_ref() {
            let page_list = self.page_list(cx);
            let page_pane = config::text_pane(
                i18n::t(lang, "tools.pdf_editor.title_pages").to_string(),
                Vec::new(),
                page_list,
                cx,
            );
            let text_pane = config::text_pane(
                i18n::t_with(
                    lang,
                    "tools.pdf_editor.page_indicator",
                    &[
                        ("current", &(self.page_index + 1).to_string()),
                        ("total", &doc.doc.page_count.to_string()),
                    ],
                ),
                Vec::new(),
                {
                    let mut content = div().flex().flex_col().flex_1().min_h_0().w_full();
                    if let Some(image) = self.page_image.clone() {
                        content = content.child(
                            div()
                                .h(px(320.))
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .border_b_1()
                                .border_color(theme.border)
                                .child(
                                    gpui::img(image)
                                        .max_w_full()
                                        .max_h_full()
                                        .object_fit(gpui::ObjectFit::Contain),
                                ),
                        );
                    }
                    content
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .child(config::editor(&self.page_text, true)),
                        )
                        .into_any_element()
                },
                cx,
            );
            let split = config::split_ratio(
                "pdf-split",
                config::viewport_size(window).0,
                22.0,
                page_pane,
                text_pane,
                cx,
            );
            let meta = metadata_strip(doc, lang, cx);
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(meta)
                .child(div().flex_1().min_h_0().child(split))
                .into_any_element()
        } else {
            config::empty_state(
                "file-text",
                i18n::t(lang, "tools.pdf_editor.empty_title"),
                cx,
            )
        };

        let page_ops = self.doc.is_some().then(|| {
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .h(px(38.))
                .px(px(8.))
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.pdf_editor.pages_section")),
                )
                .child(div().w(px(180.)).child(Input::new(&self.page_range)))
                .child(config::header_action(
                    "pdf-extract",
                    i18n::t(lang, "tools.pdf_editor.pages_extract"),
                    None,
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.pdf_mut() {
                            view.extract_range(window, cx);
                        }
                    }),
                ))
                .child(config::header_action(
                    "pdf-merge",
                    i18n::t(lang, "tools.pdf_editor.merge_files"),
                    None,
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.pdf_mut() {
                            view.merge_files(window, cx);
                        }
                    }),
                ))
                .into_any_element()
        });

        let mut root = div()
            .id("pdf-editor")
            .test_support()
            .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                if let Some(view) = this.pdf_mut() {
                    view.load_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(toolbar);
        if let Some(page_ops) = page_ops {
            root = root.child(page_ops);
        }
        if let Some(error) = self.error.as_deref() {
            root = root.child(div().flex_shrink_0().child(config::error_banner(error, cx)));
        }
        if let Some(status) = self.status.as_deref() {
            root = root.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(status.to_string()),
            );
        }
        root.child(body)
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.pdf_editor.readonly_title")),
            )
            .into_any_element()
    }

    fn toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let has_doc = self.doc.is_some();
        let page_count = self.doc.as_ref().map_or(0, |doc| doc.doc.page_count);
        let can_prev = has_doc && self.page_index > 0;
        let can_next = has_doc && self.page_index + 1 < page_count;
        let indicator = if has_doc {
            i18n::t_with(
                lang,
                "tools.pdf_editor.page_indicator",
                &[
                    ("current", &(self.page_index + 1).to_string()),
                    ("total", &page_count.to_string()),
                ],
            )
        } else {
            i18n::t(lang, "tools.pdf_editor.no_doc").to_string()
        };

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .h(px(34.))
            .px(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(config::header_action(
                "pdf-open",
                i18n::t(lang, "tools.pdf_editor.open"),
                Some("folder-open"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.pick_file(window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-prev",
                i18n::t(lang, "tools.office_editor.prev_slide"),
                Some("chevron-left"),
                !can_prev,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        let next = view.page_index.saturating_sub(1);
                        view.show_page(next, window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-next",
                i18n::t(lang, "tools.office_editor.next_slide"),
                Some("chevron-right"),
                !can_next,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        let next = view.page_index + 1;
                        view.show_page(next, window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-copy",
                i18n::t(lang, "tools.pdf_editor.copy_page"),
                Some("copy"),
                !has_doc,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.copy_page(cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-export",
                i18n::t(lang, "tools.pdf_editor.export_text"),
                Some("download"),
                !has_doc,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.export_text(window, cx);
                    }
                }),
            ))
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(indicator),
            )
            .into_any_element()
    }

    fn page_list(&self, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let accent = theme.accent;
        let accent_foreground = theme.accent_foreground;
        let muted = theme.muted_foreground;
        let entity = cx.entity().downgrade();
        let selected = self.page_index;
        let count = self.doc.as_ref().map_or(0, |doc| doc.doc.page_count);
        let list = uniform_list("pdf-page-list", count, move |range, _, _| {
            range
                .map(|index| {
                    let weak = entity.clone();
                    let active = index == selected;
                    div()
                        .id(gpui::SharedString::from(format!("pdf-page-{index}")))
                        .flex()
                        .items_center()
                        .h(px(28.))
                        .w_full()
                        .px(px(10.))
                        .text_size(px(12.))
                        .text_color(if active { accent_foreground } else { muted })
                        .when(active, |this| this.bg(accent))
                        .hover(move |style| style.bg(accent))
                        .on_click(move |_, window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.show_page(index, window, cx);
                                }
                            });
                        })
                        .child((index + 1).to_string())
                        .into_any_element()
                })
                .collect::<Vec<_>>()
        })
        .h_full()
        .w_full();
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(list)
            .into_any_element()
    }
}

/// PNG 字节 → gpui `RenderImage`（BGRA 字节序；与 Base64/图片工具同口径）。
fn render_image(png: &[u8]) -> Option<Arc<RenderImage>> {
    let mut buffer = image::load_from_memory(png).ok()?.to_rgba8();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

fn metadata_strip(doc: &LoadedPdf, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let mut items = vec![
        i18n::t_with(
            lang,
            "tools.pdf_editor.meta_pages",
            &[("count", &doc.doc.page_count.to_string())],
        ),
        i18n::t_with(
            lang,
            "tools.pdf_editor.meta_size",
            &[("size", &human_bytes(doc.bytes_len as u64))],
        ),
    ];
    if let Some(title) = doc.doc.info.title.clone() {
        items.push(title);
    }
    if let Some(author) = doc.doc.info.author.clone() {
        items.push(author);
    }
    div()
        .flex()
        .flex_shrink_0()
        .flex_wrap()
        .items_center()
        .gap_x(px(14.))
        .gap_y(px(2.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .children(items.into_iter().map(|item| {
            div()
                .max_w(px(360.))
                .truncate()
                .child(item)
                .into_any_element()
        }))
        .into_any_element()
}

fn load_error_text(lang: Lang, error: &str) -> String {
    if error == "encrypted" {
        return i18n::t(lang, "tools.pdf_editor.encrypted").to_string();
    }
    i18n::t_with(lang, "tools.pdf_editor.load_error", &[("message", error)])
}
