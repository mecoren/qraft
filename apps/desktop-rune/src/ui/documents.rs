//! PDF / Office / Markdown 工具页。
//!
//! 布局对齐 GPUI 壳：顶部工具条 + 元数据/标签 + 左右分栏（页面列表 / 文本、
//! 源码 / 预览）。视图只读状态并转发事件，解析与导出在 `tools::documents`。

use rune::{El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextStyle, Tx, col, row};
use rune_kit::shell::SplitPane;
use rune_kit::{
    Kit, Markdown, PaletteFocus, PaletteSeed, ScrollBar as _, SegmentedControl, Select, Switch,
    TextArea, TextInput,
};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::logic::pdf_form::{self, FieldKind};
use crate::logic::pdf_overlay::OverlayKind;
use crate::logic::{office, office_layout, pdf};
use crate::theme::Theme;
use crate::tools::documents::{self, LoadedDocument};
use crate::tools::{ToolState, stats};
use crate::ui::{self, glyph};

/// 文档工具页入口。
#[allow(clippy::too_many_arguments)]
pub fn render(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    cx: &rune::Cx<QraftApp>,
    width: f32,
    height: f32,
    layers: &mut Vec<El>,
) -> El {
    let page = col()
        .key("tool-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .px(12.0)
        .pt(8.0)
        .pb(12.0)
        .gap(8.0);
    let content = match state.id {
        "pdf_editor" => pdf_body(app, state, theme, kit, lang, cx),
        "office_editor" => office_body(app, state, theme, kit, lang),
        _ => markdown_body(app, state, theme, kit, lang, width, height, layers),
    };
    page.child(content)
}

#[allow(clippy::option_if_let_else)] // 三分支视图树比闭包链更直观
fn pdf_body(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    cx: &rune::Cx<QraftApp>,
) -> El {
    let doc = match &state.document {
        Some(LoadedDocument::Pdf(doc)) => Some(doc),
        _ => None,
    };
    let page_count = doc.map_or(0, |doc| doc.page_count);
    let indicator = if doc.is_some() {
        bi(lang, "第 ", "Page ").to_string()
            + &(state.page_index + 1).to_string()
            + " / "
            + &page_count.to_string()
    } else {
        bi(lang, "未打开文档", "No document").to_string()
    };
    let toolbar = toolbar(
        theme,
        row()
            .flex_wrap()
            .items_center()
            .gap(2.0)
            .child(header_button_tx(
                "pdf-open",
                bi(lang, "打开", "Open"),
                &icons::FolderOpen,
                true,
                theme,
                pick_pdf,
            ))
            .child(header_button_tx(
                "pdf-prev",
                bi(lang, "上一页", "Previous"),
                &icons::ChevronLeft,
                doc.is_some() && state.page_index > 0,
                theme,
                |app, tx| {
                    let index = app
                        .tools
                        .get("pdf_editor")
                        .map_or(0, |state| state.page_index.saturating_sub(1));
                    documents::show_pdf_page(app, index);
                    if app
                        .tools
                        .get("pdf_editor")
                        .is_some_and(|state| state.pdf_continuous)
                    {
                        tx.scroll_key_to(format!("pdf-page-{index}"), 0.0);
                    }
                },
            ))
            .child(header_button_tx(
                "pdf-next",
                bi(lang, "下一页", "Next"),
                &icons::ChevronRight,
                doc.is_some() && state.page_index + 1 < page_count,
                theme,
                |app, tx| {
                    let index = app
                        .tools
                        .get("pdf_editor")
                        .map_or(0, |state| state.page_index + 1);
                    documents::show_pdf_page(app, index);
                    if app
                        .tools
                        .get("pdf_editor")
                        .is_some_and(|state| state.pdf_continuous)
                    {
                        tx.scroll_key_to(format!("pdf-page-{index}"), 0.0);
                    }
                },
            ))
            .child(header_button_tx(
                "pdf-copy",
                bi(lang, "复制本页", "Copy page"),
                &icons::Copy,
                doc.is_some(),
                theme,
                documents::copy_pdf_page,
            ))
            .child(header_button_tx(
                "pdf-export",
                bi(lang, "导出全文", "Export text"),
                &icons::Download,
                doc.is_some(),
                theme,
                documents::export_pdf,
            ))
            .child(header_button_tx(
                "pdf-page-export",
                bi(lang, "导出本页图片", "Export page image"),
                &icons::Image,
                doc.is_some() && state.pdf_page_png.is_some(),
                theme,
                documents::export_pdf_page,
            ))
            .child(header_button_tx(
                "pdf-split-page",
                bi(lang, "提取本页", "Extract page"),
                &icons::FileDown,
                doc.is_some(),
                theme,
                documents::split_pdf_current_page,
            ))
            .child(
                TextInput::new(&state.pdf_range)
                    .width(Some(112.0))
                    .height(24.0)
                    .label(bi(lang, "PDF 页码范围", "PDF page range").to_string())
                    .placeholder(bi(lang, "页码范围 1-3,5", "Pages 1-3,5").to_string())
                    .on_edit(|app: &mut QraftApp| &mut app.tool_state("pdf_editor").pdf_range)
                    .build(kit)
                    .key("pdf-range-input")
                    .help(bi(
                        lang,
                        "留空表示全部页；示例：1-3,5,8-",
                        "Empty means all pages; example: 1-3,5,8-",
                    )),
            )
            .child(header_button_tx(
                "pdf-extract",
                bi(lang, "按范围提取", "Extract pages"),
                &icons::FileDown,
                doc.is_some(),
                theme,
                documents::extract_pdf_pages,
            ))
            .child(header_button_tx(
                "pdf-merge",
                bi(lang, "合并 PDF", "Merge PDFs"),
                &icons::FilePlus,
                true,
                theme,
                documents::merge_pdf_files,
            ))
            .child(header_button(
                "pdf-merge-tabs",
                bi(lang, "合并标签", "Merge tabs"),
                &icons::FilePlus,
                state.pdf_tabs.len() >= 2,
                theme,
                documents::merge_pdf_tabs,
            ))
            .child(pdf_view_control(state, kit, lang))
            .child(pdf_zoom_control(state, kit, theme, lang)),
        Some(indicator),
    );
    let body = if let Some(doc) = doc {
        let meta = metadata_strip(doc, state, theme, lang);
        let pages = pdf_side_pane(state, doc, theme, kit, lang);
        let text = pdf_text_pane(app, state, doc, theme, kit, lang, cx);
        let split = SplitPane::horizontal(0.22, pages, text)
            .key("pdf-split")
            .min_sizes(180.0, 320.0)
            .divider_width(1.0)
            .divider_color(theme.border)
            .build(kit)
            .w_full()
            .grow(1.0)
            .min_h(0.0);
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(8.0)
            .child(meta)
            .child(split)
    } else if state.running {
        loading_state(theme, lang)
    } else {
        let hint = bi(
            lang,
            "打开或拖入 PDF；可提取文本、填写表单并写入标注",
            "Open or drop a PDF; extract text, fill forms and write marks",
        );
        empty_state(
            &icons::FileText,
            bi(lang, "未打开 PDF", "No PDF open"),
            hint,
            theme,
        )
    };
    let mut page = col().w_full().grow(1.0).min_h(0.0).gap(8.0).child(toolbar);
    if !state.pdf_tabs.is_empty() {
        page = page.child(pdf_tabs_strip(state, theme, lang));
    }
    if let Some(index) = state.pdf_close_confirm {
        page = page.child(pdf_close_bar(state, theme, lang, index));
    }
    if let Some(error) = &state.error {
        page = page.child(error_banner(error, theme));
    }
    page.child(body).child(hint_bar(
        bi(
            lang,
            "渲染页面位图；表单可填写保存，标注写盘后为页面内容（不可再编辑）",
            "Page bitmaps; form fields can be filled and saved, marks are flattened into the page on save",
        ),
        theme,
    ))
}

/// PDF 多文档标签条（切换、脏标记、关闭）。
fn pdf_tabs_strip(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let mut tabs = row().h(30.0).items_center();
    for (index, tab) in state.pdf_tabs.iter().enumerate() {
        let active = index == state.active_pdf_tab;
        let dirty = if active {
            documents::pdf_dirty(state)
        } else {
            tab.dirty
        };
        let title = tab.title.clone();
        let bar = if active {
            theme.primary
        } else {
            rune::Color::TRANSPARENT
        };
        let mut inner = row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .gap(6.0)
            .px(10.0)
            .child(glyph(
                &icons::FileText,
                14.0,
                if active {
                    theme.primary
                } else {
                    theme.muted_foreground.alpha(0.7)
                },
            ))
            .child(
                rune::text(title.clone())
                    .font(ui::small())
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .help_when_truncated(title.clone()),
            );
        if dirty {
            inner = inner.child(
                rune::el()
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(theme.primary)
                    .help(bi(lang, "未保存的更改", "Unsaved changes").to_string()),
            );
        }
        if state.pdf_tabs.len() > 1 {
            inner = inner.child(
                rune::el()
                    .key(format!("pdf-tab-close-{index}"))
                    .role("button")
                    .label(format!("{}: {title}", bi(lang, "关闭", "Close")))
                    .focusable(true)
                    .press_on_return()
                    .size(16.0, 16.0)
                    .center()
                    .radius(3.0)
                    .hover(theme.foreground.alpha(0.08))
                    .press(theme.foreground.alpha(0.14))
                    .help(bi(lang, "关闭标签", "Close tab").to_string())
                    .on_press(move |app: &mut QraftApp, _tx: &mut Tx| {
                        documents::request_close_pdf_tab(app, index);
                    })
                    .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
            );
        }
        let mut node = col()
            .key(format!("pdf-tab-{index}"))
            .role("tab")
            .label(title)
            .checked(active)
            .focusable(true)
            .press_on_return()
            .h(30.0)
            .min_w(132.0)
            .max_w(208.0)
            .items_center()
            .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
            .cursor(rune::Cursor::Pointer)
            .child(inner)
            .child(rune::el().w_full().h(3.0).fill(bar));
        if active {
            node = node.fill(theme.card);
        } else {
            node = node.hover(theme.foreground.alpha(0.04));
        }
        let mut item = node.on_press(move |app: &mut QraftApp, tx: &mut Tx| {
            documents::switch_pdf_tab(app, index);
            tx.scroll_into_view(format!("pdf-tab-{index}"));
        });
        if state.pdf_tabs.len() > 1 {
            item = item.on_middle_press(move |app: &mut QraftApp| {
                documents::request_close_pdf_tab(app, index);
            });
        }
        tabs = tabs.child(item);
    }
    row()
        .key("pdf-doc-tabs")
        .role("tablist")
        .label(bi(lang, "PDF 文档标签", "PDF document tabs").to_string())
        .w_full()
        .h(30.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .fill(theme.background)
        .child(row().grow(1.0).min_w(0.0).h(30.0).scroll_x().child(tabs))
}

/// 脏标签关闭确认条：取消 / 不保存 / 保存并关闭。
fn pdf_close_bar(state: &ToolState, theme: &Theme, lang: Lang, index: usize) -> El {
    let title = state
        .pdf_tabs
        .get(index)
        .map_or_else(|| "document.pdf".to_string(), |tab| tab.title.clone());
    row()
        .key("pdf-close-confirm")
        .w_full()
        .items_center()
        .gap(8.0)
        .px(10.0)
        .py(6.0)
        .radius(6.0)
        .fill(theme.muted)
        .border(1.0, theme.border)
        .child(
            rune::text(format!(
                "{} {} — {}",
                bi(lang, "关闭前是否保存更改？", "Save changes before closing?"),
                title,
                bi(lang, "未保存的更改", "unsaved changes")
            ))
            .font(ui::small())
            .color(theme.foreground)
            .grow(1.0)
            .min_w(0.0)
            .truncate(),
        )
        .child(header_button(
            "pdf-close-cancel",
            bi(lang, "取消", "Cancel"),
            &icons::X,
            true,
            theme,
            documents::cancel_pdf_close,
        ))
        .child(header_button(
            "pdf-close-discard",
            bi(lang, "不保存", "Don't save"),
            &icons::Trash2,
            true,
            theme,
            documents::discard_pdf_close,
        ))
        .child(header_button_tx(
            "pdf-close-save",
            bi(lang, "保存并关闭", "Save and close"),
            &icons::Save,
            true,
            theme,
            documents::save_and_close_pdf_tab,
        ))
}

/// 表单是否有未保存修改：文本输入以编辑模型为准，复选/单选/下拉取实时选择值。
fn pdf_form_dirty(state: &ToolState) -> bool {
    let mut values = state.pdf_form_values.clone();
    for (name, edit) in &state.pdf_form_edits {
        values.insert(name.clone(), edit.text.clone());
    }
    pdf_form::has_changed(&state.pdf_form_fields, &values)
}

/// PDF 单页 / 连续页切换。
fn pdf_view_control(state: &ToolState, kit: &Kit, lang: Lang) -> El {
    let labels = [bi(lang, "单页", "Single"), bi(lang, "连续", "Continuous")];
    SegmentedControl::new(&labels, Some(usize::from(state.pdf_continuous)))
        .fit()
        .on_pick(move |app: &mut QraftApp, index, tx| {
            let continuous = index == 1;
            documents::set_pdf_continuous(app, continuous);
            if continuous {
                let page = app
                    .tools
                    .get("pdf_editor")
                    .map_or(0, |state| state.page_index);
                tx.scroll_key_to(format!("pdf-page-{page}"), 0.0);
            }
        })
        .build(kit)
}

/// PDF 缩放：25% 步进按钮（50%–300%）+ 四个常用档位 + 当前百分比。
fn pdf_zoom_control(state: &ToolState, kit: &Kit, theme: &Theme, lang: Lang) -> El {
    let zooms = [0.75_f32, 1.0, 1.5, 2.0];
    let labels = ["75%", "100%", "150%", "200%"];
    let current = zooms
        .iter()
        .position(|zoom| (*zoom - state.pdf_zoom).abs() < 0.01);
    let presets = SegmentedControl::new(&labels, current)
        .fit()
        .on_pick(move |app: &mut QraftApp, index, _tx| {
            if let Some(zoom) = zooms.get(index) {
                documents::set_pdf_zoom(app, *zoom);
            }
        })
        .build(kit);
    let step = |key: &'static str, label: &'static str, icon: &'static rune::Icon, delta: f32| {
        rune::el()
            .key(key)
            .role("button")
            .label(label.to_string())
            .focusable(true)
            .press_on_return()
            .size(24.0, 24.0)
            .center()
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.06))
            .press(theme.foreground.alpha(0.12))
            .help(label.to_string())
            .on_press(move |app: &mut QraftApp| documents::step_pdf_zoom(app, delta))
            .child(glyph(icon, 12.0, theme.muted_foreground))
    };
    row()
        .items_center()
        .gap(2.0)
        .child(step(
            "pdf-zoom-out",
            bi(lang, "缩小 25%", "Zoom out 25%"),
            &icons::Minus,
            -0.25,
        ))
        .child(presets)
        .child(step(
            "pdf-zoom-in",
            bi(lang, "放大 25%", "Zoom in 25%"),
            &icons::Plus,
            0.25,
        ))
        .child(
            rune::text(format!("{}%", (state.pdf_zoom * 100.0).round() as i32))
                .key("pdf-zoom-label")
                .font(ui::small())
                .color(theme.muted_foreground),
        )
}

fn pdf_side_pane(state: &ToolState, doc: &pdf::PdfDoc, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let labels = [
        bi(lang, "页面", "Pages"),
        bi(lang, "表单", "Form"),
        bi(lang, "标注", "Marks"),
    ];
    let tabs = SegmentedControl::new(&labels, Some(state.pdf_side_tab.min(2)))
        .fit()
        .on_pick(|app: &mut QraftApp, index, _tx| {
            app.tool_state("pdf_editor").pdf_side_tab = index;
        })
        .build(kit);
    let mut actions = row();
    if state.pdf_side_tab == 1 && state.file.is_some() && pdf_form_dirty(state) {
        actions = actions.child(icon_button_tx(
            "pdf-form-save",
            bi(lang, "保存表单", "Save form"),
            &icons::Save,
            theme,
            documents::save_pdf_form,
        ));
    }
    if state.pdf_side_tab == 2 && !state.pdf_overlays.is_empty() {
        actions = actions.child(icon_button_tx(
            "pdf-overlay-save",
            bi(lang, "写入标注", "Apply marks"),
            &icons::Save,
            theme,
            documents::write_pdf_overlays,
        ));
    }
    let body = match state.pdf_side_tab {
        1 => pdf_form_pane(state, theme, kit, lang),
        2 => pdf_overlay_pane(state, theme, kit, lang),
        _ => pdf_pages_list(state, doc, theme, kit, lang),
    };
    let status = match state.pdf_side_tab {
        1 => format!(
            "{} {}",
            state.pdf_form_fields.len(),
            bi(lang, "个表单域", "fields")
        ),
        2 => format!(
            "{} {}",
            state.pdf_overlays.len(),
            bi(lang, "条标注", "marks")
        ),
        _ => format!("{} {}", doc.page_count, bi(lang, "页", "pages")),
    };
    pane_card(theme)
        .child(pane_header(
            bi(lang, "PDF 导航", "PDF navigation").to_string(),
            actions,
            theme,
        ))
        .child(row().w_full().px(8.0).pt(6.0).child(tabs))
        .child(body)
        .child(
            row()
                .w_full()
                .h(20.0)
                .items_center()
                .px(8.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
                .child(
                    rune::text(status)
                        .font(ui::small())
                        .color(theme.muted_foreground),
                ),
        )
}

fn pdf_pages_list(
    state: &ToolState,
    doc: &pdf::PdfDoc,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let query = state.pdf_find.text.trim().to_string();
    let hits = documents::pdf_search_hits(doc, &query);
    let search = row()
        .key("pdf-search-row")
        .w_full()
        .items_center()
        .gap(6.0)
        .px(8.0)
        .pt(6.0)
        .child(
            TextInput::new(&state.pdf_find)
                .width(None)
                .label(bi(lang, "搜索 PDF 全文", "Search PDF text").to_string())
                .placeholder(bi(lang, "搜索全文…", "Search text…").to_string())
                .on_edit(|app: &mut QraftApp| &mut app.tool_state("pdf_editor").pdf_find)
                .build(kit)
                .key("pdf-search-input")
                .grow(1.0),
        )
        .child(
            rune::text(if query.is_empty() {
                String::new()
            } else {
                format!("{} {}", hits.len(), bi(lang, "处命中", "hits"))
            })
            .font(ui::small())
            .color(theme.muted_foreground),
        );
    let mut list = col().w_full().gap(1.0).px(4.0).py(4.0);
    if query.is_empty() {
        for index in 0..doc.page_count {
            let active = index == state.page_index;
            let mut item =
                row()
                    .key(format!("pdf-page-image-{index}"))
                    .role("button")
                    .label((index + 1).to_string())
                    .focusable(true)
                    .press_on_return()
                    .w_full()
                    .h(28.0)
                    .items_center()
                    .px(10.0)
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .child(rune::text((index + 1).to_string()).font(ui::small()).color(
                        if active {
                            theme.accent_foreground
                        } else {
                            theme.muted_foreground
                        },
                    ));
            if active {
                item = item.fill(theme.accent);
            } else {
                item = ui::interactive_row(item, theme, 4.0);
            }
            list = list.child(item.on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                documents::show_pdf_page(app, index);
                let continuous = app
                    .tools
                    .get("pdf_editor")
                    .is_some_and(|state| state.pdf_continuous);
                if continuous {
                    tx.scroll_key_to(format!("pdf-page-{index}"), 0.0);
                }
            }));
        }
    } else if hits.is_empty() {
        list = list.child(
            col()
                .w_full()
                .h(64.0)
                .items_center()
                .justify_center()
                .child(
                    rune::text(bi(lang, "没有命中", "No matches"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                ),
        );
    } else {
        for (index, hit) in hits.into_iter().enumerate() {
            let page = hit.page;
            let label = format!("{} {}: {}", bi(lang, "第", "Page"), page + 1, hit.snippet);
            list = list.child(
                row()
                    .key(format!("pdf-search-hit-{index}"))
                    .role("button")
                    .label(label)
                    .focusable(true)
                    .press_on_return()
                    .w_full()
                    .items_start()
                    .gap(6.0)
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .cursor(rune::Cursor::Pointer)
                    .hover(ui::hover_fill(theme))
                    .child(
                        rune::text(format!("P{}", page + 1))
                            .font(ui::small_medium())
                            .color(theme.primary)
                            .w(28.0),
                    )
                    .child(
                        rune::text(hit.snippet)
                            .font(ui::small())
                            .color(theme.foreground)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                        documents::show_pdf_page(app, page);
                        let continuous = app
                            .tools
                            .get("pdf_editor")
                            .is_some_and(|state| state.pdf_continuous);
                        if continuous {
                            tx.scroll_key_to(format!("pdf-page-{page}"), 0.0);
                        }
                    }),
            );
        }
    }
    col()
        .key("pdf-pages-pane")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(search)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
}

/// 表单页签：文本输入 / 复选开关 / 单选与选择域的候选项。
fn pdf_form_pane(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    if state.pdf_form_fields.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .padding(12.0)
            .child(
                rune::text(bi(
                    lang,
                    "此 PDF 没有可填写表单",
                    "This PDF has no fillable form",
                ))
                .font(ui::small())
                .color(theme.muted_foreground),
            );
    }
    let mut list = col().w_full().gap(10.0).px(8.0).py(8.0);
    for field in &state.pdf_form_fields {
        let name = field.name.clone();
        let current = state
            .pdf_form_values
            .get(&name)
            .cloned()
            .unwrap_or_else(|| field.value.clone());
        let mut block = col().w_full().gap(4.0).child(
            rune::text(field.label.clone())
                .font(ui::small())
                .color(theme.muted_foreground)
                .truncate(),
        );
        let control = if field.read_only {
            col().w_full().child(
                rune::text(if field.value.is_empty() {
                    bi(lang, "只读", "Read-only").to_string()
                } else {
                    field.value.clone()
                })
                .font(ui::small())
                .color(theme.muted_foreground)
                .wrap(),
            )
        } else {
            match field.kind {
                FieldKind::Text => state.pdf_form_edits.get(&name).map_or_else(col, |edit| {
                    let edit_name = name.clone();
                    col().w_full().child(
                        TextArea::new(edit)
                            .plain()
                            .rows(1)
                            .width(None)
                            .scroll_bar(false)
                            .on_edit_opt(move |app: &mut QraftApp| {
                                app.tool_state("pdf_editor")
                                    .pdf_form_edits
                                    .get_mut(&edit_name)
                            })
                            .build(kit)
                            .w_full(),
                    )
                }),
                FieldKind::Checkbox => {
                    let checked = current == "true";
                    let toggle_name = name.clone();
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(
                            Switch::new(checked)
                                .label(field.label.clone())
                                .hide_label()
                                .on_toggle(move |app: &mut QraftApp| {
                                    let state = app.tool_state("pdf_editor");
                                    let checked = state
                                        .pdf_form_values
                                        .get(&toggle_name)
                                        .is_some_and(|value| value == "true");
                                    state.pdf_form_values.insert(
                                        toggle_name.clone(),
                                        if checked { "false" } else { "true" }.to_string(),
                                    );
                                })
                                .build(kit),
                        )
                        .child(
                            rune::text(if checked {
                                bi(lang, "已勾选", "Checked")
                            } else {
                                bi(lang, "未勾选", "Unchecked")
                            })
                            .font(ui::small())
                            .color(theme.muted_foreground),
                        )
                }
                FieldKind::Button | FieldKind::Signature => col().w_full().child(
                    rune::text("—")
                        .font(ui::small())
                        .color(theme.muted_foreground),
                ),
                FieldKind::Radio | FieldKind::Dropdown | FieldKind::OptionList => {
                    if field.options.is_empty() {
                        col().w_full().child(
                            rune::text(if current.is_empty() {
                                "—".to_string()
                            } else {
                                current.clone()
                            })
                            .font(ui::small())
                            .color(theme.muted_foreground),
                        )
                    } else {
                        let mut options = col().w_full().gap(2.0);
                        for option in &field.options {
                            let selected = current == *option;
                            let pick_name = name.clone();
                            let pick_value = option.clone();
                            let mut chip = row()
                                .w_full()
                                .h(24.0)
                                .items_center()
                                .px(6.0)
                                .radius(6.0)
                                .child(
                                    rune::text(option.clone())
                                        .font(ui::small())
                                        .color(if selected {
                                            theme.primary_foreground
                                        } else {
                                            theme.foreground
                                        })
                                        .truncate(),
                                );
                            chip = if selected {
                                chip.fill(theme.primary)
                            } else {
                                ui::interactive_row(chip, theme, 4.0)
                            };
                            options = options.child(chip.on_press(move |app: &mut QraftApp| {
                                app.tool_state("pdf_editor")
                                    .pdf_form_values
                                    .insert(pick_name.clone(), pick_value.clone());
                            }));
                        }
                        options
                    }
                }
            }
        };
        block = block.child(control);
        list = list.child(block);
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
}

/// 标注页签：类型选择 / 文字 / 当前页已放置标注。
fn pdf_overlay_pane(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let kinds = [
        (OverlayKind::Text, "文本", "Text", &icons::Type),
        (OverlayKind::Note, "便签", "Note", &icons::SquarePen),
        (
            OverlayKind::Highlight,
            "高亮",
            "Highlight",
            &icons::Paintbrush,
        ),
        (
            OverlayKind::Strike,
            "删除线",
            "Strike",
            &icons::Strikethrough,
        ),
    ];
    let mut list = col().w_full().gap(4.0).px(8.0).py(8.0);
    for (kind, zh, en, icon) in kinds {
        let selected = state.pdf_overlay_kind == kind;
        let mut item = row()
            .w_full()
            .h(26.0)
            .items_center()
            .gap(6.0)
            .px(6.0)
            .radius(6.0)
            .child(glyph(
                icon,
                13.0,
                if selected {
                    theme.primary_foreground
                } else {
                    theme.muted_foreground
                },
            ))
            .child(
                rune::text(bi(lang, zh, en))
                    .font(ui::small())
                    .color(if selected {
                        theme.primary_foreground
                    } else {
                        theme.foreground
                    }),
            );
        item = if selected {
            item.fill(theme.primary)
        } else {
            ui::interactive_row(item, theme, 4.0)
        };
        list = list.child(item.on_press(move |app: &mut QraftApp| {
            app.tool_state("pdf_editor").pdf_overlay_kind = kind;
        }));
    }
    if matches!(
        state.pdf_overlay_kind,
        OverlayKind::Text | OverlayKind::Note
    ) {
        list = list.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    rune::text(bi(lang, "文字", "Text"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(
                    TextArea::new(&state.pdf_overlay_text)
                        .plain()
                        .rows(2)
                        .width(None)
                        .scroll_bar(false)
                        .on_edit(|app: &mut QraftApp| {
                            &mut app.tool_state("pdf_editor").pdf_overlay_text
                        })
                        .build(kit)
                        .w_full(),
                ),
        );
    }
    list = list.child(
        rune::text(bi(
            lang,
            "在右侧页面拖拽放置标注",
            "Drag on the page to place a mark",
        ))
        .font(ui::small())
        .color(theme.muted_foreground),
    );
    let mut marks = col().w_full().gap(2.0);
    let overlays: Vec<(usize, &crate::logic::pdf_overlay::OverlayItem)> = state
        .pdf_overlays
        .iter()
        .enumerate()
        .filter(|(_, overlay)| overlay.page as usize == state.page_index + 1)
        .collect();
    for (index, overlay) in overlays.iter().copied() {
        let kind_label = match overlay.kind {
            OverlayKind::Text => bi(lang, "文本", "Text"),
            OverlayKind::Note => bi(lang, "便签", "Note"),
            OverlayKind::Highlight => bi(lang, "高亮", "Highlight"),
            OverlayKind::Strike => bi(lang, "删除线", "Strike"),
        };
        let label = if overlay.text.is_empty() {
            format!("#{}", index + 1)
        } else {
            overlay.text.clone()
        };
        marks = marks.child(
            row()
                .w_full()
                .h(22.0)
                .items_center()
                .gap(6.0)
                .child(
                    rune::text(kind_label)
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(
                    rune::text(label)
                        .font(ui::small())
                        .color(theme.foreground)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    rune::el()
                        .key(format!("pdf-overlay-del-{index}"))
                        .role("button")
                        .label(bi(lang, "删除标注", "Delete mark"))
                        .focusable(true)
                        .press_on_return()
                        .size(16.0, 16.0)
                        .center()
                        .radius(3.0)
                        .hover(theme.foreground.alpha(0.08))
                        .on_press(move |app: &mut QraftApp| {
                            documents::remove_pdf_overlay(app, index);
                        })
                        .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
                ),
        );
    }
    list = list.child(marks);
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
}

/// Fit 布局下页面图像在容器内的实际绘制矩形：`(宽, 高, 偏移 x, 偏移 y)`。
fn fit_display(width: f32, height: f32, page_w: f32, page_h: f32) -> (f32, f32, f32, f32) {
    if width <= 1.0 || height <= 1.0 || page_w <= 0.0 || page_h <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let scale = (width / page_w).min(height / page_h);
    let draw_w = page_w * scale;
    let draw_h = page_h * scale;
    (
        draw_w,
        draw_h,
        (width - draw_w) * 0.5,
        (height - draw_h) * 0.5,
    )
}

#[allow(clippy::too_many_arguments)]
fn pdf_text_pane(
    app: &QraftApp,
    state: &ToolState,
    doc: &pdf::PdfDoc,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    cx: &rune::Cx<QraftApp>,
) -> El {
    let title = format!(
        "{} {} / {}",
        bi(lang, "第", "Page"),
        state.page_index + 1,
        doc.page_count
    );
    let area = TextArea::new(&state.output)
        .plain()
        .label("PDF page text")
        .width(None)
        .rows(200)
        .read_only(true)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(|app: &mut QraftApp| app.tool_output_mut("pdf_editor"))
        .build(kit);
    let actions = row().items_center().gap(1.0).child(icon_button_tx(
        "pdf-page-copy",
        bi(lang, "复制本页", "Copy page"),
        &icons::Copy,
        theme,
        documents::copy_pdf_page,
    ));
    let actions = if let Some(status) = &state.status {
        actions.child(
            rune::text(status.clone())
                .font(ui::small())
                .color(theme.destructive)
                .max_w(240.0)
                .truncate(),
        )
    } else {
        actions
    };
    let mut content = col().w_full().grow(1.0).min_h(0.0);
    if state.pdf_continuous {
        let images = pdf_continuous_pane(state, doc, theme, kit, lang);
        let text = col()
            .w_full()
            .min_h(0.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
            .child(area.w_full().grow(1.0).min_h(0.0));
        content = content.child(
            SplitPane::vertical(0.72, images, text)
                .key("pdf-continuous-split")
                .min_sizes(180.0, 120.0)
                .divider_width(1.0)
                .divider_color(theme.border)
                .build(kit),
        );
    } else {
        let bitmap = state.pdf_page_png.as_ref().and_then(|bytes| {
            app.image_cache
                .as_ref()
                .map(|cache| cache.load(bytes.clone()))
        });
        if let Some(image) = bitmap {
            let rect = cx
                .window_layout("pdf-preview-page")
                .unwrap_or([0.0, 0.0, 0.0, 0.0]);
            let (page_w, page_h) = state
                .pdf_page_sizes
                .get(state.page_index)
                .copied()
                .unwrap_or((612.0, 792.0));
            let (disp_w, disp_h, off_x, off_y) = fit_display(rect[2], rect[3], page_w, page_h);
            let kind = state.pdf_overlay_kind;
            let page_index = state.page_index;
            let mut stack = rune::el()
                .key("pdf-preview-page")
                .w_full()
                .h(340.0)
                .shrink()
                .fill(theme.muted.alpha(0.25))
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .on_any_press(
                    move |app: &mut QraftApp,
                          button: rune::PointerButton,
                          press: rune::PointerEvent,
                          tx: &mut Tx| {
                        if !matches!(button, rune::PointerButton::Primary)
                            || !matches!(kind, OverlayKind::Text | OverlayKind::Note)
                            || disp_w <= 1.0
                            || disp_h <= 1.0
                        {
                            return;
                        }
                        let x = ((press.x - off_x) / disp_w).clamp(0.0, 1.0);
                        let y = ((press.y - off_y) / disp_h).clamp(0.0, 1.0);
                        let (width, height) = if matches!(kind, OverlayKind::Text) {
                            (0.28_f32, 0.045_f32)
                        } else {
                            (0.2_f32, 0.06_f32)
                        };
                        documents::add_pdf_overlay(
                            app,
                            kind,
                            x.min(1.0 - width),
                            y.min(1.0 - height),
                            width,
                            height,
                        );
                        tx.instant();
                    },
                )
                .on_drag(
                    move |app: &mut QraftApp, drag: &mut rune::Drag, tx: &mut Tx| {
                        if disp_w <= 1.0 || disp_h <= 1.0 {
                            return;
                        }
                        let point = |x: f32, y: f32| {
                            (
                                ((x - off_x) / disp_w).clamp(0.0, 1.0),
                                ((y - off_y) / disp_h).clamp(0.0, 1.0),
                            )
                        };
                        let (nx, ny) = point(drag.x, drag.y);
                        match drag.phase {
                            rune::Phase::Down => {
                                if matches!(kind, OverlayKind::Text | OverlayKind::Note) {
                                    return;
                                }
                                let (width, height) = (0.02_f32, 0.02_f32);
                                app.tool_state("pdf_editor").pdf_overlay_draft = Some((
                                    nx.min(1.0 - width),
                                    ny.min(1.0 - height),
                                    width,
                                    height,
                                ));
                            }
                            rune::Phase::Move => {
                                if !matches!(kind, OverlayKind::Text | OverlayKind::Note)
                                    && let Some((sx, sy, _, _)) = app
                                        .tools
                                        .get("pdf_editor")
                                        .and_then(|state| state.pdf_overlay_draft)
                                {
                                    let x = sx.min(nx);
                                    let y = sy.min(ny);
                                    let width = (sx - nx).abs().max(0.02);
                                    let height = (sy - ny).abs().max(0.01);
                                    app.tool_state("pdf_editor").pdf_overlay_draft =
                                        Some((x, y, width, height.min(1.0 - y)));
                                    tx.animated();
                                }
                            }
                            rune::Phase::Up => {
                                let draft = app.tool_state("pdf_editor").pdf_overlay_draft.take();
                                if !drag.cancelled()
                                    && let Some((x, y, width, height)) = draft
                                {
                                    let _ = page_index;
                                    documents::add_pdf_overlay(app, kind, x, y, width, height);
                                }
                                tx.instant();
                            }
                        }
                    },
                )
                .child(
                    rune::el()
                        .w_full()
                        .h_full()
                        .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
                );
            if disp_w > 1.0 && disp_h > 1.0 {
                for (index, overlay) in state
                    .pdf_overlays
                    .iter()
                    .enumerate()
                    .filter(|(_, overlay)| overlay.page as usize == page_index + 1)
                {
                    let color = overlay
                        .color
                        .as_deref()
                        .and_then(crate::theme::parse_accent)
                        .or_else(|| crate::theme::parse_accent(overlay.kind.default_color()))
                        .unwrap_or(theme.primary);
                    let left = overlay.x.mul_add(disp_w, off_x);
                    let top = overlay.y.mul_add(disp_h, off_y);
                    let width = (overlay.width.unwrap_or(0.2) * disp_w).max(2.0);
                    let height = (overlay.height.unwrap_or(0.03) * disp_h).max(2.0);
                    let element = match overlay.kind {
                        OverlayKind::Highlight => rune::el()
                            .key(format!("pdf-overlay-{index}"))
                            .absolute(left, top)
                            .w(width)
                            .h(height)
                            .radius(2.0)
                            .fill(color.alpha(0.55)),
                        OverlayKind::Strike => rune::el()
                            .key(format!("pdf-overlay-{index}"))
                            .absolute(left, height.mul_add(0.5, top))
                            .w(width)
                            .h(2.0)
                            .fill(color),
                        OverlayKind::Text => rune::text(overlay.text.clone())
                            .key(format!("pdf-overlay-{index}"))
                            .absolute(left, top)
                            .w(width)
                            .h(height)
                            .font(TextStyle::new(
                                (overlay.font_size.unwrap_or(0.02) * disp_w).clamp(6.0, 40.0),
                                400.0,
                            ))
                            .color(color)
                            .truncate(),
                        OverlayKind::Note => col()
                            .key(format!("pdf-overlay-{index}"))
                            .absolute(left, top)
                            .w(width)
                            .h(height)
                            .radius(2.0)
                            .padding(2.0)
                            .fill(color.alpha(0.85))
                            .child(
                                rune::text(overlay.text.clone())
                                    .font(TextStyle::new(
                                        (overlay.font_size.unwrap_or(0.02) * disp_w)
                                            .clamp(6.0, 18.0),
                                        400.0,
                                    ))
                                    .color(theme.foreground)
                                    .truncate(),
                            ),
                    };
                    stack = stack.child(element);
                }
                if let Some((x, y, width, height)) = state.pdf_overlay_draft {
                    stack = stack.child(
                        rune::el()
                            .key("pdf-overlay-draft")
                            .absolute(x.mul_add(disp_w, off_x), y.mul_add(disp_h, off_y))
                            .w((width * disp_w).max(2.0))
                            .h((height * disp_h).max(2.0))
                            .radius(2.0)
                            .fill(theme.primary.alpha(0.25))
                            .border(1.0, theme.primary),
                    );
                }
            }
            content = content.child(stack);
        }
        content = content.child(area.w_full().grow(1.0).min_h(0.0));
    }
    pane_card(theme)
        .child(pane_header(title, actions, theme))
        .child(content)
        .child(status_bar(stats(&state.output), theme))
}

/// 连续页视图：全部页纵向排列，仅挂载可视行并逐页按需渲染（对齐 Tauri pdfjs）。
fn pdf_continuous_pane(
    state: &ToolState,
    doc: &pdf::PdfDoc,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let display_height = (620.0 * (state.pdf_zoom / 1.5)).clamp(320.0, 1000.0);
    let row_height = display_height + 34.0;
    let page_count = doc.page_count;
    let theme_copy = *theme;
    let version = (
        state.pdf_generation,
        state.pdf_images_version,
        (display_height * 10.0) as u32,
    );
    let list = col()
        .key("pdf-continuous-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            page_count,
            row_height,
            |_: &QraftApp, index| std::borrow::Cow::Owned(format!("pdf-page-{index}")),
            move |app: &QraftApp, index| {
                let label = format!("{} {} / {page_count}", bi(lang, "第", "Page"), index + 1);
                let image = app
                    .tools
                    .get("pdf_editor")
                    .and_then(|state| state.pdf_page_images.get(&index))
                    .and_then(|bytes| {
                        app.image_cache
                            .as_ref()
                            .map(|cache| cache.load(bytes.clone()))
                    });
                let mut page = col().w_full().h(row_height).items_center().gap(6.0).child(
                    rune::text(label)
                        .font(ui::small_medium())
                        .color(theme_copy.muted_foreground),
                );
                if let Some(image) = image {
                    page = page.child(
                        rune::el()
                            .w_full()
                            .h(display_height)
                            .fill(theme_copy.muted.alpha(0.18))
                            .border(1.0, theme_copy.border)
                            .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
                    );
                } else {
                    page = page.child(
                        col()
                            .w_full()
                            .h(display_height)
                            .center()
                            .gap(8.0)
                            .fill(theme_copy.muted.alpha(0.12))
                            .border(1.0, theme_copy.border)
                            .child(glyph(
                                &icons::LoaderCircle,
                                18.0,
                                theme_copy.muted_foreground,
                            ))
                            .child(
                                rune::text(bi(lang, "渲染中…", "Rendering…"))
                                    .font(ui::small())
                                    .color(theme_copy.muted_foreground),
                            ),
                    );
                }
                page
            },
        )
        .virtual_rows_version(version)
        .virtual_row_heights(move |_: &QraftApp, _| Some(row_height))
        .virtual_row_heights_version(version)
        .virtual_overscan(1.0, 0.5)
        .on_visible_rows(|app: &mut QraftApp, range| {
            let start = range.start;
            let pending = documents::request_pdf_pages(app, range);
            let synced = documents::sync_pdf_visible_page(app, start);
            pending || synced
        });
    let mut status = row().w_full().h(20.0).items_center().gap(8.0).px(8.0);
    if state.pdf_pending.is_empty() {
        status = status.child(
            rune::text(format!(
                "{} {}",
                state.pdf_page_images.len(),
                bi(lang, "页已渲染（可视窗口）", "pages rendered (visible)")
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        );
    } else {
        status = status
            .child(glyph(&icons::LoaderCircle, 12.0, theme.muted_foreground))
            .child(
                rune::text(format!(
                    "{} {}",
                    state.pdf_pending.len(),
                    bi(lang, "页渲染中…", "pages rendering…")
                ))
                .font(ui::small())
                .color(theme.muted_foreground),
            )
            .child(
                rune::el()
                    .grow(1.0)
                    .child(rune_kit::Progress::new(None).build(kit)),
            );
    }
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(24.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
        .child(status)
}

fn metadata_strip(doc: &pdf::PdfDoc, state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let mut items = vec![
        format!("{} {}", doc.page_count, bi(lang, "页", "pages")),
        human_bytes(state.document_bytes),
    ];
    if let Some(title) = &doc.info.title {
        items.push(title.clone());
    }
    if let Some(author) = &doc.info.author {
        items.push(author.clone());
    }
    if let Some(creator) = &doc.info.creator {
        items.push(creator.clone());
    }
    row()
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(12.0)
        .px(12.0)
        .py(6.0)
        .radius(14.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .children(items.into_iter().map(|item| {
            rune::text(item)
                .font(ui::small())
                .color(theme.muted_foreground)
                .max_w(360.0)
                .truncate()
        }))
}

#[allow(clippy::option_if_let_else)] // 三分支视图树比闭包链更直观
fn office_body(app: &QraftApp, state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let doc = match &state.document {
        Some(LoadedDocument::Office(doc)) => Some(doc),
        _ => None,
    };
    let sheet = doc.is_some_and(|doc| matches!(doc, office::OfficeDoc::Sheet(_)));
    let word = doc.is_some_and(|doc| matches!(doc, office::OfficeDoc::Word(_)));
    let mut actions = row()
        .flex_wrap()
        .items_center()
        .gap(2.0)
        .child(header_button_tx(
            "office-open",
            bi(lang, "打开", "Open"),
            &icons::FolderOpen,
            true,
            theme,
            pick_office,
        ))
        .child(header_button_tx(
            "office-copy",
            bi(lang, "复制文本", "Copy text"),
            &icons::Copy,
            doc.is_some(),
            theme,
            documents::copy_office,
        ))
        .child(header_button_tx(
            "office-export",
            bi(lang, "导出", "Export"),
            &icons::Download,
            doc.is_some(),
            theme,
            documents::export_office,
        ))
        .child(header_button_tx(
            "office-export-csv",
            bi(lang, "导出 CSV", "Export CSV"),
            &icons::FileText,
            sheet,
            theme,
            documents::export_office_csv,
        ));
    if sheet && !state.edit_sheets.is_empty() {
        actions = actions.child(header_button_tx(
            "office-save-xlsx",
            bi(lang, "保存 XLSX", "Save XLSX"),
            &icons::Save,
            true,
            theme,
            documents::save_office_xlsx,
        ));
    }
    if word {
        actions = actions.child(header_button(
            "office-edit-toggle",
            if state.office_edit_mode {
                bi(lang, "退出编辑", "Exit editing")
            } else {
                bi(lang, "编辑文本", "Edit text")
            },
            &icons::SquarePen,
            true,
            theme,
            documents::toggle_office_edit,
        ));
    }
    if word && state.office_edit_mode {
        actions = actions.child(header_button_tx(
            "office-save-docx",
            bi(lang, "保存 DOCX", "Save DOCX"),
            &icons::Save,
            true,
            theme,
            documents::save_office_docx,
        ));
    }
    let toolbar = toolbar(
        theme,
        actions,
        doc.map(|_| {
            format!(
                "{}  {}",
                state.document_ext.to_uppercase(),
                human_bytes(state.document_bytes)
            )
        }),
    );
    let body = if let Some(doc) = doc {
        match doc {
            office::OfficeDoc::Word(word) => {
                if state.office_edit_mode {
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .gap(6.0)
                        .child(hint_bar(
                            bi(
                                lang,
                                "每行一个段落；保存时保留原段落样式",
                                "One paragraph per line; original paragraph styles are preserved",
                            ),
                            theme,
                        ))
                        .child(
                            TextArea::new(&state.input)
                                .plain()
                                .width(None)
                                .rows(200)
                                .scroll_bar_styled(ui::scroll_style(kit, theme))
                                .on_edit(|app: &mut QraftApp| app.tool_input_mut("office_editor"))
                                .build(kit),
                        )
                } else {
                    word_body(app, state, word, theme, kit, lang)
                }
            }
            office::OfficeDoc::Sheet(workbook) => {
                sheet_body(app, state, workbook, theme, kit, lang)
            }
            office::OfficeDoc::Slides(slides) => slides_body(app, state, slides, theme, kit, lang),
            office::OfficeDoc::Legacy(extension) => legacy_body(extension, theme, lang),
        }
    } else if state.running {
        loading_state(theme, lang)
    } else {
        let hint = bi(
            lang,
            "打开或拖入 Word / Excel / PowerPoint 文档；旧格式给出转换指引",
            "Open or drop a Word / Excel / PowerPoint document; legacy formats show a guide",
        );
        empty_state(
            &icons::FileSpreadsheet,
            bi(lang, "未打开文档", "No document open"),
            hint,
            theme,
        )
    };
    let mut page = col().w_full().grow(1.0).min_h(0.0).gap(8.0).child(toolbar);
    if !state.office_tabs.is_empty() {
        page = page.child(office_tabs_strip(state, theme, lang));
    }
    if let Some(error) = &state.error {
        page = page.child(error_banner(error, theme));
    }
    page.child(body).child(hint_bar(
        bi(
            lang,
            "Word 按标题/对齐/表格/图片版式渲染并可编辑另存 DOCX；工作表支持列宽、跨行跨列合并并导出 xlsx/CSV；幻灯片支持文本与嵌入图片",
            "Word renders heading/alignment/table/image layout and can edit/save DOCX; sheets support column widths, row/column merges and xlsx/CSV export; slides show text and embedded images",
        ),
        theme,
    ))
}

/// 工作表单元格：数字右对齐、首行加粗底纹、可编辑时支持点击进入编辑。
#[allow(clippy::too_many_arguments)]
fn sheet_cell_el(
    theme: &Theme,
    row_index: usize,
    column: usize,
    width: f32,
    height: f32,
    value: String,
    display: String,
    editable: bool,
    editing: bool,
) -> El {
    let numeric = !display.trim().is_empty()
        && display
            .trim()
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '-' || ch == '+')
        && display.trim().replace(',', "").parse::<f64>().is_ok();
    let mut cell_el = rune::el()
        .key(format!("office-cell-{row_index}-{column}"))
        .w(width)
        .h(height)
        .px(8.0)
        .items_center()
        .border_sides([0.0, 1.0, 1.0, 0.0], theme.border);
    if height > 24.0 {
        cell_el = cell_el.paint_order(2);
    }
    if numeric {
        cell_el = cell_el.justify_end();
    }
    cell_el = cell_el.child(
        rune::text(display)
            .font(if row_index == 0 {
                ui::small_medium()
            } else {
                ui::small()
            })
            .color(theme.foreground)
            .truncate(),
    );
    if editable {
        cell_el = cell_el
            .cursor(rune::Cursor::Pointer)
            .hover(theme.primary.alpha(0.06))
            .on_press(move |app: &mut QraftApp| {
                documents::begin_sheet_cell_edit(app, row_index, column, value.clone());
            });
    }
    if row_index == 0 {
        cell_el = cell_el.fill(theme.muted);
    }
    if editing {
        cell_el = cell_el.fill(theme.accent.alpha(0.18));
    }
    cell_el
}

/// Office 文档类别图标（对齐 GPUI/Tauri 标签栏）。
fn office_doc_icon(doc: &office::OfficeDoc) -> &'static rune::Icon {
    match doc {
        office::OfficeDoc::Sheet(_) => &icons::FileSpreadsheet,
        office::OfficeDoc::Slides(_) => &icons::Presentation,
        office::OfficeDoc::Word(_) | office::OfficeDoc::Legacy(_) => &icons::FileText,
    }
}

/// Office 多文档标签条：切换、关闭与右端固定「打开」按钮。
fn office_tabs_strip(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let mut tabs = row().h(30.0).items_center();
    for (index, tab) in state.office_tabs.iter().enumerate() {
        let active = index == state.active_office_tab;
        let title = tab.title.clone();
        let icon = office_doc_icon(&tab.doc);
        let bar = if active {
            theme.primary
        } else {
            rune::Color::TRANSPARENT
        };
        let mut node = col()
            .key(format!("office-tab-{index}"))
            .role("tab")
            .label(title.clone())
            .checked(active)
            .focusable(true)
            .press_on_return()
            .h(30.0)
            .min_w(132.0)
            .max_w(208.0)
            .items_center()
            .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
            .cursor(rune::Cursor::Pointer)
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .items_center()
                    .gap(6.0)
                    .px(10.0)
                    .child(glyph(
                        icon,
                        14.0,
                        if active {
                            theme.primary
                        } else {
                            theme.muted_foreground.alpha(0.7)
                        },
                    ))
                    .child(
                        rune::text(title.clone())
                            .font(ui::small())
                            .color(if active {
                                theme.foreground
                            } else {
                                theme.muted_foreground
                            })
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .help_when_truncated(title.clone()),
                    )
                    .child(
                        rune::el()
                            .key(format!("office-tab-close-{index}"))
                            .role("button")
                            .label(format!("{}: {title}", bi(lang, "关闭标签", "Close tab")))
                            .focusable(true)
                            .press_on_return()
                            .size(16.0, 16.0)
                            .center()
                            .radius(3.0)
                            .hover(theme.foreground.alpha(0.08))
                            .press(theme.foreground.alpha(0.14))
                            .help(bi(lang, "关闭标签", "Close tab").to_string())
                            .on_press(move |app: &mut QraftApp, _tx: &mut Tx| {
                                documents::close_office_tab(app, index);
                            })
                            .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
                    ),
            )
            .child(rune::el().w_full().h(3.0).fill(bar));
        if active {
            node = node.fill(theme.card);
        } else {
            node = node.hover(theme.foreground.alpha(0.04));
        }
        tabs = tabs.child(
            node.on_middle_press(move |app: &mut QraftApp| {
                documents::close_office_tab(app, index);
            })
            .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                documents::switch_office_tab(app, index);
                tx.scroll_into_view(format!("office-tab-{index}"));
            }),
        );
    }
    let scroller = row().grow(1.0).min_w(0.0).h(30.0).scroll_x().child(tabs);
    let open = rune::el()
        .key("office-open-more")
        .role("button")
        .label(bi(lang, "打开文档", "Open document").to_string())
        .focusable(true)
        .press_on_return()
        .size(30.0, 30.0)
        .center()
        .border_sides([0.0, 0.0, 0.0, 1.0], theme.border)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .help(bi(lang, "打开文档", "Open document").to_string())
        .on_press(pick_office)
        .child(glyph(&icons::FolderOpen, 14.0, theme.muted_foreground));
    row()
        .key("office-doc-tabs")
        .role("tablist")
        .label(bi(lang, "Office 文档标签", "Office document tabs").to_string())
        .w_full()
        .h(30.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .fill(theme.background)
        .child(scroller)
        .child(open)
}

fn sheet_body(
    _app: &QraftApp,
    state: &ToolState,
    workbook: &office::Workbook,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    if workbook.sheets.is_empty() {
        return empty_state(
            &icons::FileSpreadsheet,
            bi(lang, "工作表为空", "No sheets"),
            "",
            theme,
        );
    }
    let index = state.sheet_index.min(workbook.sheets.len() - 1);
    let sheet = &workbook.sheets[index];
    let mut tabs = row().items_center().flex_wrap().gap(4.0).px(8.0).py(6.0);
    for (tab_index, tab) in workbook.sheets.iter().enumerate() {
        let active = tab_index == index;
        let mut item = row()
            .key(format!("office-sheet-{tab_index}"))
            .role("button")
            .label(tab.name.clone())
            .focusable(true)
            .press_on_return()
            .h(22.0)
            .items_center()
            .px(8.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text(tab.name.clone())
                    .font(ui::small_medium())
                    .color(if active {
                        theme.accent_foreground
                    } else {
                        theme.muted_foreground
                    }),
            );
        if active {
            item = item.fill(theme.accent);
        } else {
            item = ui::interactive_row(item, theme, 4.0);
        }
        tabs = tabs.child(item.on_press(move |app: &mut QraftApp| {
            documents::show_sheet(app, tab_index);
        }));
    }
    let row_count = sheet.rows.len();
    let editable = !sheet.truncated;
    let rows = state
        .edit_sheets
        .get(&index)
        .cloned()
        .unwrap_or_else(|| sheet.rows.clone());
    let editing_cell = state.cell_edit;
    let theme_copy = *theme;
    // 有表格版式（xlsx cols）时用真实列宽；否则按内容估算（有上限），避免固定 96px 截断长内容。
    let layout = state
        .office_layout
        .as_ref()
        .and_then(|layout| layout.sheets.get(index));
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<f32> = (0..column_count)
        .map(|column| {
            if let Some(width) = layout.and_then(|layout| layout.col_widths.get(column)) {
                return (width * 7.2 + 20.0).clamp(56.0, 520.0);
            }
            let chars = rows
                .iter()
                .take(2000)
                .filter_map(|cells| cells.get(column))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0);
            ((chars as f32).mul_add(7.2, 24.0)).clamp(96.0, 320.0)
        })
        .collect();
    let merges: Vec<office_layout::MergeRange> = layout
        .map(|layout| layout.merges.clone())
        .unwrap_or_default();
    let formatted_cells = layout
        .map(|layout| layout.formatted_cells.clone())
        .unwrap_or_default();
    let sheet_has_edits = state.edit_sheets.contains_key(&index);
    let row_number_width = 44.0_f32;
    let total_width = row_number_width + widths.iter().sum::<f32>();
    let mut header = row()
        .key("office-sheet-header")
        .w(total_width)
        .min_w(total_width)
        .h(24.0)
        .sticky_top(0.0);
    header = header.child(
        rune::el()
            .key("office-sheet-corner")
            .w(row_number_width)
            .h(24.0)
            .items_center()
            .justify_center()
            .fill(theme.muted)
            .border_sides([0.0, 1.0, 1.0, 0.0], theme.border)
            .sticky_left(0.0)
            .child(
                rune::text("#")
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
    );
    for (index, width) in widths.iter().enumerate() {
        header = header.child(
            rune::el()
                .w(*width)
                .h(24.0)
                .px(8.0)
                .items_center()
                .fill(theme.muted)
                .border_sides([0.0, 1.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(column_letter(index))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                ),
        );
    }
    let table = col()
        .key("office-sheet-rows")
        .w(total_width)
        .min_w(total_width)
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(
            col()
                .w(total_width)
                .grow(1.0)
                .min_h(0.0)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    row_count,
                    24.0,
                    |_: &QraftApp, row_index| {
                        std::borrow::Cow::Owned(format!("office-row-{row_index}"))
                    },
                    move |_: &QraftApp, row_index| {
                        let cells = &rows[row_index];
                        let covered_by_vertical = merges.iter().any(|merge| {
                            merge.row < row_index && row_index < merge.row + merge.row_span
                        });
                        let mut line = row().w(total_width).h(24.0).fill(
                            if covered_by_vertical || row_index % 2 == 0 {
                                rune::Color::TRANSPARENT
                            } else {
                                theme_copy.muted.alpha(0.28)
                            },
                        );
                        let number = rune::el()
                            .key(format!("office-row-number-{row_index}"))
                            .w(row_number_width)
                            .h(24.0)
                            .items_center()
                            .justify_center()
                            .fill(theme_copy.muted)
                            .border_sides([0.0, 1.0, 1.0, 0.0], theme_copy.border)
                            .sticky_left(0.0)
                            .child(
                                rune::text((row_index + 1).to_string())
                                    .font(ui::small())
                                    .color(theme_copy.muted_foreground),
                            );
                        line = line.child(number);
                        let mut column = 0_usize;
                        while column < cells.len() {
                            if let Some(merge) = merges
                                .iter()
                                .find(|merge| merge.contains(row_index, column))
                            {
                                if merge.row == row_index && merge.col == column {
                                    let span = merge.col_span.max(1);
                                    let end = (column + span).min(widths.len());
                                    let width = widths
                                        .get(column..end)
                                        .map_or(96.0, |slice| slice.iter().sum::<f32>().max(56.0));
                                    let row_span = merge
                                        .row_span
                                        .max(1)
                                        .min(row_count.saturating_sub(row_index));
                                    let height = 24.0 * row_span as f32;
                                    let raw = cells.get(column).cloned().unwrap_or_default();
                                    let display = if sheet_has_edits {
                                        raw.clone()
                                    } else {
                                        formatted_cells
                                            .get(&format!("{row_index}:{column}"))
                                            .cloned()
                                            .unwrap_or_else(|| raw.clone())
                                    };
                                    line = line.child(sheet_cell_el(
                                        &theme_copy,
                                        row_index,
                                        column,
                                        width,
                                        height,
                                        raw,
                                        display,
                                        editable,
                                        editing_cell == Some((row_index, column)),
                                    ));
                                    column = (column + span).max(column + 1);
                                    continue;
                                }
                                if merge.row < row_index {
                                    // 行跨合并的覆盖格：保留同宽占位，避免后续列左移错位。
                                    let width = widths.get(column).copied().unwrap_or(96.0);
                                    line = line.child(
                                        rune::el()
                                            .key(format!("office-cell-spacer-{row_index}-{column}"))
                                            .w(width)
                                            .h(24.0),
                                    );
                                    column += 1;
                                    continue;
                                }
                                // 同行跨列合并的覆盖格：宽度已计入合并起始格。
                                column += 1;
                                continue;
                            }
                            let width = widths.get(column).copied().unwrap_or(96.0);
                            let raw = cells[column].clone();
                            let display = if sheet_has_edits {
                                raw.clone()
                            } else {
                                formatted_cells
                                    .get(&format!("{row_index}:{column}"))
                                    .cloned()
                                    .unwrap_or_else(|| raw.clone())
                            };
                            line = line.child(sheet_cell_el(
                                &theme_copy,
                                row_index,
                                column,
                                width,
                                24.0,
                                raw,
                                display,
                                editable,
                                editing_cell == Some((row_index, column)),
                            ));
                            column += 1;
                        }
                        line
                    },
                ),
        );
    let mut stats_line = row().items_center().gap(10.0).px(8.0).py(4.0).child(
        rune::text(format!(
            "{} {} × {} {}",
            sheet.total_rows,
            bi(lang, "行", "rows"),
            sheet.total_cols,
            bi(lang, "列", "cols")
        ))
        .font(ui::small())
        .color(theme.muted_foreground),
    );
    if sheet.truncated {
        stats_line = stats_line.child(
            rune::text(if lang.is_zh() {
                format!("仅解析前 {} 行", sheet.rows.len())
            } else {
                format!("parsed first {} rows", sheet.rows.len())
            })
            .font(ui::small())
            .color(theme.warning),
        );
    }
    let mut container = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(14.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(
            row()
                .w_full()
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(tabs),
        )
        .child(stats_line);
    if let Some((row_index, column)) = editing_cell
        && let Some(model) = state.texts.get("cell_edit")
    {
        container = container.child(
            row()
                .key("office-cell-edit")
                .w_full()
                .items_center()
                .gap(6.0)
                .px(8.0)
                .py(4.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(format!("{}{}", column_letter(column), row_index + 1))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(
                    TextInput::new(model)
                        .width(Some(240.0))
                        .label(bi(lang, "单元格内容", "Cell value").to_string())
                        .on_edit(|app: &mut QraftApp| {
                            app.tool_text_mut("office_editor", "cell_edit")
                        })
                        .build(kit),
                )
                .child(header_button_tx(
                    "office-cell-apply",
                    bi(lang, "应用", "Apply"),
                    &icons::Check,
                    true,
                    theme,
                    documents::commit_sheet_cell_edit,
                ))
                .child(header_button_tx(
                    "office-cell-cancel",
                    bi(lang, "取消", "Cancel"),
                    &icons::X,
                    true,
                    theme,
                    documents::cancel_sheet_cell_edit,
                )),
        );
    }
    container.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll_xy()
            .scroll_edge_fade(20.0)
            .child(table)
            .scroll_bar_styled(ui::scroll_style(kit, theme)),
    )
}

fn slides_body(
    app: &QraftApp,
    state: &ToolState,
    slides: &office::SlidesDoc,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    if slides.slides.is_empty() {
        return empty_state(
            &icons::Presentation,
            bi(lang, "没有幻灯片", "No slides"),
            "",
            theme,
        );
    }
    let index = state.slide_index.min(slides.slides.len() - 1);
    let mut list = col().w_full().gap(2.0).px(4.0).py(4.0);
    for slide_index in 0..slides.slides.len() {
        let active = slide_index == index;
        let slide = &slides.slides[slide_index];
        let snippet = if slide.title.is_empty() {
            slide.lines.first().cloned().unwrap_or_default()
        } else {
            slide.title.clone()
        };
        let snippet = truncate_chars(&snippet, 18);
        let mut item = row()
            .key(format!("office-slide-{slide_index}"))
            .role("button")
            .label(format!(
                "{} {}: {}",
                bi(lang, "第", "Slide"),
                slide_index + 1,
                snippet
            ))
            .focusable(true)
            .press_on_return()
            .w_full()
            .h(38.0)
            .items_center()
            .gap(8.0)
            .px(8.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text(format!("{:02}", slide_index + 1))
                    .font(ui::small_medium())
                    .color(if active {
                        theme.accent_foreground
                    } else {
                        theme.muted_foreground
                    })
                    .w(22.0),
            )
            .child(
                rune::text(snippet)
                    .font(ui::small())
                    .color(if active {
                        theme.accent_foreground
                    } else {
                        theme.foreground
                    })
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            );
        if active {
            item = item.fill(theme.accent);
        } else {
            item = ui::interactive_row(item, theme, 4.0);
        }
        list = list.child(item.on_press(move |app: &mut QraftApp| {
            if let Some(state) = app.tools.get_mut("office_editor") {
                state.slide_index = slide_index;
            }
        }));
    }
    let left = pane_card(theme)
        .key("office-slides-pane")
        .child(pane_header(
            format!("{} ({})", bi(lang, "幻灯片", "Slides"), slides.slides.len()),
            row(),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(20.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    let slide = &slides.slides[index];
    let slide_count = slides.slides.len();
    let mut canvas = col()
        .key("office-slide-canvas")
        .w_full()
        .max_w(760.0)
        .gap(14.0)
        .padding(24.0)
        .radius(12.0)
        .fill(theme.background)
        .border(1.0, theme.border);
    if !slide.title.is_empty() {
        canvas = canvas.child(
            rune::text(slide.title.clone())
                .font(ui::hero())
                .color(theme.foreground)
                .wrap(),
        );
    }
    let mut body = col().w_full().gap(8.0);
    for line in &slide.lines {
        body = body.child(
            row()
                .w_full()
                .items_start()
                .gap(8.0)
                .child(
                    rune::text("•")
                        .font(ui::body())
                        .color(theme.muted_foreground),
                )
                .child(
                    rune::text(line.clone())
                        .font(ui::body())
                        .color(theme.foreground)
                        .wrap()
                        .grow(1.0),
                ),
        );
    }
    if slide.lines.is_empty() && slide.title.is_empty() && slide.images.is_empty() {
        body = body.child(
            rune::text(bi(
                lang,
                "此页没有可提取文本",
                "No extractable text on this slide",
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        );
    }
    for (image_index, image) in slide.images.iter().enumerate() {
        let alt = if image.alt.trim().is_empty() {
            bi(lang, "幻灯片图片", "Slide image").to_string()
        } else {
            image.alt.clone()
        };
        let mut picture = rune::el()
            .key(format!("office-slide-image-{image_index}"))
            .role("image")
            .label(alt.clone())
            .w(240.0)
            .h(135.0)
            .radius(4.0)
            .border(1.0, theme.border);
        if let Some(cache) = app.image_cache.as_ref() {
            let loaded = cache.load(image.bytes.clone());
            picture = picture.pixels_fit(loaded.pixels(), rune::SurfaceFit::Fit);
        } else {
            picture = picture.items_center().justify_center().child(
                rune::text(alt)
                    .font(ui::small())
                    .color(theme.muted_foreground),
            );
        }
        body = body.child(picture);
    }
    canvas = canvas.child(body);
    let actions = row()
        .items_center()
        .gap(2.0)
        .child(header_button(
            "office-slide-prev",
            bi(lang, "上一页", "Previous"),
            &icons::ChevronLeft,
            index > 0,
            theme,
            move |app| {
                if let Some(state) = app.tools.get_mut("office_editor") {
                    state.slide_index = index.saturating_sub(1);
                }
            },
        ))
        .child(header_button(
            "office-slide-next",
            bi(lang, "下一页", "Next"),
            &icons::ChevronRight,
            index + 1 < slide_count,
            theme,
            move |app| {
                if let Some(state) = app.tools.get_mut("office_editor") {
                    state.slide_index = (index + 1).min(slide_count.saturating_sub(1));
                }
            },
        ));
    let right = pane_card(theme)
        .key("office-slide-pane")
        .child(pane_header(
            format!(
                "{} {} / {}",
                bi(lang, "第", "Slide"),
                index + 1,
                slide_count
            ),
            actions,
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(col().w_full().padding(18.0).items_center().child(canvas))
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    SplitPane::horizontal(0.22, left, right)
        .key("office-slide-split")
        .min_sizes(180.0, 320.0)
        .divider_width(1.0)
        .divider_color(theme.border)
        .build(kit)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

fn word_body(
    app: &QraftApp,
    state: &ToolState,
    word: &office::WordDoc,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    if let Some(layout) = state
        .office_layout
        .as_ref()
        .and_then(|layout| layout.word.as_ref())
        && !layout.blocks.is_empty()
    {
        return word_layout_body(app, layout, theme, kit, lang);
    }
    word_body_basic(word, theme, kit, lang)
}

/// Word 版式渲染：按解析出的标题/对齐/缩进/字符样式/表格/图片还原页面版式。
fn word_layout_body(
    app: &QraftApp,
    layout: &office_layout::WordLayout,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let headings: Vec<(usize, u8, String)> = layout
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| match block {
            office_layout::LayoutBlock::Paragraph(paragraph) if paragraph.level > 0 => {
                let text = paragraph
                    .runs
                    .iter()
                    .filter(|run| run.image.is_none())
                    .map(|run| run.text.as_str())
                    .collect::<String>();
                (!text.trim().is_empty()).then_some((index, paragraph.level, text))
            }
            _ => None,
        })
        .collect();
    let mut page = col()
        .key("office-word-page")
        .role("document")
        .label(bi(lang, "Word 文档版式", "Word document layout").to_string())
        .w_full()
        .max_w(860.0)
        .gap(2.0)
        .padding(32.0)
        .fill(if theme.light {
            rune::Color::WHITE
        } else {
            theme.card
        })
        .border(1.0, theme.border)
        .radius(6.0);
    for (index, block) in layout.blocks.iter().enumerate() {
        let element = match block {
            office_layout::LayoutBlock::Paragraph(paragraph) => {
                let mut element = word_layout_paragraph(app, layout, paragraph, theme);
                if paragraph.level > 0 {
                    element = element.role("heading");
                }
                element.key(format!("office-word-block-{index}"))
            }
            office_layout::LayoutBlock::Table { rows, col_widths } => {
                word_layout_table(app, layout, rows, col_widths, theme)
                    .key(format!("office-word-block-{index}"))
            }
        };
        page = page.child(element);
    }
    let stats = format!(
        "{} {} · {} {} · {} {} · {} {}",
        layout.blocks.len(),
        bi(lang, "块", "blocks"),
        headings.len(),
        bi(lang, "标题", "headings"),
        layout
            .blocks
            .iter()
            .filter(|block| matches!(block, office_layout::LayoutBlock::Table { .. }))
            .count(),
        bi(lang, "表格", "tables"),
        layout.images.len(),
        bi(lang, "图片", "images")
    );
    let right = pane_card(theme)
        .key("office-word-pane")
        .child(pane_header(
            bi(lang, "文档内容", "Document").to_string(),
            row().child(
                rune::text(stats)
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(20.0)
                .child(page)
                .padding(12.0)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    if headings.is_empty() {
        return right;
    }
    let mut outline = col().w_full().gap(1.0).px(4.0).py(4.0);
    for (ordinal, (block_index, level, text)) in headings.iter().enumerate() {
        let block_index = *block_index;
        let indent = f32::from(level.saturating_sub(1)) * 10.0;
        outline = outline.child(
            row()
                .key(format!("office-word-outline-{ordinal}"))
                .role("button")
                .label(text.clone())
                .focusable(true)
                .press_on_return()
                .w_full()
                .h(26.0)
                .items_center()
                .gap(6.0)
                .radius(6.0)
                .pl(6.0 + indent)
                .pr(6.0)
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .on_press(move |_app: &mut QraftApp, tx: &mut Tx| {
                    tx.scroll_into_view(format!("office-word-block-{block_index}"));
                })
                .child(
                    rune::text(text.clone())
                        .font(ui::small())
                        .color(theme.foreground)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(text.clone()),
                ),
        );
    }
    let left = pane_card(theme)
        .key("office-word-outline")
        .child(pane_header(
            bi(lang, "大纲", "Outline").to_string(),
            row(),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(outline)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    SplitPane::horizontal(0.2, left, right)
        .key("office-word-split")
        .min_sizes(168.0, 320.0)
        .divider_width(1.0)
        .divider_color(theme.border)
        .build(kit)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

fn word_layout_paragraph(
    app: &QraftApp,
    layout: &office_layout::WordLayout,
    paragraph: &office_layout::LayoutParagraph,
    theme: &Theme,
) -> El {
    let (default_size, default_weight) = match paragraph.level {
        1 => (24.0, 600.0),
        2 => (20.0, 600.0),
        3 => (17.0, 600.0),
        4 => (15.0, 600.0),
        5 | 6 => (14.5, 600.0),
        _ => (14.0, 400.0),
    };
    let before = (paragraph.space_before_twips as f32 / 15.0).clamp(0.0, 48.0);
    let after = (paragraph.space_after_twips as f32 / 15.0).clamp(0.0, 48.0);
    let indent = (paragraph.indent_left_twips as f32 / 15.0).clamp(0.0, 220.0)
        + if paragraph.list { 12.0 } else { 0.0 };
    let has_image = paragraph.runs.iter().any(|run| {
        run.image.is_some()
            && layout
                .images
                .contains_key(run.image.as_deref().unwrap_or(""))
    });
    let align = match paragraph.align {
        office_layout::Alignment::Center => rune::Align::Center,
        office_layout::Alignment::Right => rune::Align::End,
        _ => rune::Align::Start,
    };
    let content = if has_image {
        let mut container = col().w_full().gap(6.0);
        if matches!(paragraph.align, office_layout::Alignment::Center) {
            container = container.items_center();
        } else if matches!(paragraph.align, office_layout::Alignment::Right) {
            container = container.items_end();
        }
        let mut children: Vec<El> = Vec::new();
        let mut pending: Vec<&office_layout::Run> = Vec::new();
        for run in &paragraph.runs {
            if let Some(image) = word_image_el(app, layout, run, theme) {
                if !pending.is_empty() {
                    children.push(word_runs_text(
                        &pending,
                        default_size,
                        default_weight,
                        align,
                        theme,
                    ));
                    pending.clear();
                }
                children.push(image);
            } else {
                pending.push(run);
            }
        }
        if !pending.is_empty() {
            children.push(word_runs_text(
                &pending,
                default_size,
                default_weight,
                align,
                theme,
            ));
        }
        for child in children {
            container = container.child(child);
        }
        container
    } else {
        let refs: Vec<&office_layout::Run> = paragraph.runs.iter().collect();
        word_runs_text(&refs, default_size, default_weight, align, theme)
    };
    let content = if paragraph.list {
        row()
            .w_full()
            .items_start()
            .gap(8.0)
            .child(
                rune::text("•")
                    .font(ui::body())
                    .color(theme.muted_foreground),
            )
            .child(content.grow(1.0))
    } else {
        content
    };
    col()
        .w_full()
        .gap(2.0)
        .pl(indent)
        .pt(before)
        .pb((after + 6.0).max(4.0))
        .child(content)
}

fn word_runs_text(
    runs: &[&office_layout::Run],
    default_size: f32,
    default_weight: f32,
    align: rune::Align,
    theme: &Theme,
) -> El {
    let mut text = String::new();
    let mut spans = Vec::new();
    let mut strikes: Vec<(usize, usize, Option<rune::Color>)> = Vec::new();
    for run in runs {
        if run.image.is_some() {
            if !run.text.trim().is_empty() {
                text.push_str(&run.text);
            }
            continue;
        }
        let start = text.len();
        text.push_str(&run.text);
        let end = text.len();
        if start >= end {
            continue;
        }
        let mut span = rune::Span::new(start, end);
        if run.style.bold {
            span = span.weight(if default_weight >= 600.0 {
                700.0
            } else {
                600.0
            });
        }
        if run.style.italic {
            span = span.italic();
        }
        let color = run
            .style
            .color
            .as_deref()
            .and_then(office_hex_color)
            .unwrap_or(theme.foreground);
        if run.style.color.is_some() {
            span = span.color(color);
        }
        if run.style.underline {
            span = span.underline(color);
        }
        if let Some(highlight) = run.style.highlight.as_deref().and_then(office_hex_color) {
            span = span.bg(highlight, 2.0);
        }
        if let Some(half_points) = run.style.size_half_points {
            let px = (f32::from(half_points) / 2.0 * 1.25).clamp(9.0, 48.0);
            span = span.size(px);
        }
        if run.style.strike {
            strikes.push((start, end, None));
        }
        spans.push(span);
    }
    let mut element = rune::text(text)
        .font(TextStyle::new(default_size, default_weight).lh(default_size * 1.45))
        .color(theme.foreground)
        .w_full()
        .wrap()
        .align(align);
    if !spans.is_empty() {
        element = element.spans(spans);
    }
    if !strikes.is_empty() {
        element = element.strikes(strikes);
    }
    element
}

fn office_hex_color(value: &str) -> Option<rune::Color> {
    rune::theme::hex(value).or_else(|| {
        let raw = value.trim().trim_start_matches('#');
        (raw.len() == 6)
            .then(|| rune::theme::hex(&format!("#{raw}")))
            .flatten()
    })
}

fn word_image_el(
    app: &QraftApp,
    layout: &office_layout::WordLayout,
    run: &office_layout::Run,
    theme: &Theme,
) -> Option<El> {
    let key = run.image.as_deref()?;
    let image = layout.images.get(key)?;
    let cache = app.image_cache.as_ref()?;
    let loaded = cache.load(image.bytes.clone());
    let width = run
        .image_width_pt
        .map_or(360.0, |pt| (pt * 1.2).clamp(40.0, 720.0));
    let height = run
        .image_height_pt
        .map_or(width * 0.62, |pt| (pt * 1.2).clamp(24.0, 900.0));
    Some(
        rune::el()
            .key(format!("office-word-image-{key}"))
            .w(width)
            .h(height)
            .radius(4.0)
            .border(1.0, theme.border)
            .pixels_fit(loaded.pixels(), rune::SurfaceFit::Fit),
    )
}

fn word_layout_table(
    app: &QraftApp,
    layout: &office_layout::WordLayout,
    rows: &[Vec<office_layout::LayoutCell>],
    col_widths: &[u32],
    theme: &Theme,
) -> El {
    let mut table = col().w_full().pb(10.0);
    for (row_index, row_cells) in rows.iter().enumerate() {
        let mut line = row().w_full().items_stretch();
        let mut column = 0_usize;
        for cell in row_cells {
            let span = usize::from(cell.span.max(1));
            let weight = if col_widths.is_empty() {
                f32::from(cell.span.max(1))
            } else {
                col_widths
                    .iter()
                    .skip(column)
                    .take(span)
                    .map(|width| *width as f32)
                    .sum::<f32>()
                    .max(1.0)
            };
            let cell_width_col = column;
            column += span;
            let mut cell_col = col()
                .key(format!("office-word-cell-{row_index}-{cell_width_col}"))
                .grow(weight)
                .min_w(70.0)
                .gap(4.0)
                .px(8.0)
                .py(6.0)
                .border(1.0, theme.border);
            if let Some(shading) = cell.shading.as_deref().and_then(office_hex_color) {
                cell_col = cell_col.fill(shading);
            } else if row_index == 0 {
                cell_col = cell_col.fill(theme.muted);
            }
            if cell.v_merge != office_layout::VMerge::Continue {
                for paragraph in &cell.paragraphs {
                    cell_col = cell_col.child(word_layout_paragraph(app, layout, paragraph, theme));
                }
            }
            line = line.child(cell_col);
        }
        table = table.child(line);
    }
    table
}

fn word_body_basic(word: &office::WordDoc, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    if word.blocks.is_empty() {
        return empty_state(
            &icons::FileText,
            bi(lang, "文档没有可提取的文本", "No extractable text"),
            "",
            theme,
        );
    }
    let headings: Vec<(usize, u8, String)> = word
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| match block {
            office::WordBlock::Heading { level, text } => Some((index, *level, text.clone())),
            _ => None,
        })
        .collect();
    let mut content = col().w_full().gap(10.0).padding(20.0);
    for (index, block) in word.blocks.iter().enumerate() {
        let block_el = match block {
            office::WordBlock::Heading { level, text } => rune::text(text.clone())
                .font(TextStyle::new(
                    match level {
                        1 => 26.0,
                        2 => 21.0,
                        3 => 17.0,
                        4 => 15.0,
                        _ => 14.0,
                    },
                    600.0,
                ))
                .color(theme.foreground)
                .wrap(),
            office::WordBlock::Paragraph(text) => rune::text(text.clone())
                .font(ui::body())
                .color(theme.foreground)
                .wrap(),
            office::WordBlock::ListItem(text) => row()
                .w_full()
                .items_start()
                .gap(8.0)
                .child(
                    rune::text("•")
                        .font(ui::body())
                        .color(theme.muted_foreground),
                )
                .child(
                    rune::text(text.clone())
                        .font(ui::body())
                        .color(theme.foreground)
                        .wrap()
                        .grow(1.0),
                ),
            office::WordBlock::Table(rows) => {
                let mut table = col().w_full();
                for (row_index, cells) in rows.iter().enumerate() {
                    let mut line = row().w_full();
                    for cell in cells {
                        let mut cell_el = rune::el()
                            .min_w(110.0)
                            .px(8.0)
                            .py(5.0)
                            .border(1.0, theme.border)
                            .child(
                                rune::text(cell.clone())
                                    .font(if row_index == 0 {
                                        ui::small_medium()
                                    } else {
                                        ui::small()
                                    })
                                    .color(theme.foreground)
                                    .wrap(),
                            );
                        if row_index == 0 {
                            cell_el = cell_el.fill(theme.muted);
                        }
                        line = line.child(cell_el);
                    }
                    table = table.child(line);
                }
                table
            }
        };
        content = content.child(block_el.key(format!("office-word-block-{index}")));
    }
    let stats = format!(
        "{} {} · {} {} · {} {}",
        word.blocks.len(),
        bi(lang, "块", "blocks"),
        headings.len(),
        bi(lang, "标题", "headings"),
        word.blocks
            .iter()
            .filter(|block| matches!(block, office::WordBlock::Table(_)))
            .count(),
        bi(lang, "表格", "tables")
    );
    let right = pane_card(theme)
        .key("office-word-pane")
        .child(pane_header(
            bi(lang, "文档内容", "Document").to_string(),
            row().child(
                rune::text(stats)
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(20.0)
                .child(content)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    if headings.is_empty() {
        return right;
    }
    let mut outline = col().w_full().gap(1.0).px(4.0).py(4.0);
    for (ordinal, (block_index, level, text)) in headings.iter().enumerate() {
        let block_index = *block_index;
        let indent = f32::from(level.saturating_sub(1)) * 10.0;
        outline = outline.child(
            row()
                .key(format!("office-word-outline-{ordinal}"))
                .role("button")
                .label(text.clone())
                .focusable(true)
                .press_on_return()
                .w_full()
                .h(26.0)
                .items_center()
                .gap(6.0)
                .radius(6.0)
                .pl(6.0 + indent)
                .pr(6.0)
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .on_press(move |_app: &mut QraftApp, tx: &mut Tx| {
                    tx.scroll_into_view(format!("office-word-block-{block_index}"));
                })
                .child(
                    rune::text(text.clone())
                        .font(ui::small())
                        .color(theme.foreground)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(text.clone()),
                ),
        );
    }
    let left = pane_card(theme)
        .key("office-word-outline")
        .child(pane_header(
            bi(lang, "大纲", "Outline").to_string(),
            row(),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(outline)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );
    SplitPane::horizontal(0.2, left, right)
        .key("office-word-split")
        .min_sizes(168.0, 320.0)
        .divider_width(1.0)
        .divider_color(theme.border)
        .build(kit)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

/// 截断到 `max` 个字符并追加省略号（用于幻灯片列表摘要）。
fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

fn legacy_body(extension: &str, theme: &Theme, lang: Lang) -> El {
    let title = format!(".{extension}");
    empty_state(
        &icons::FileType,
        &title,
        bi(
            lang,
            "旧版二进制格式不直接解析，请先用 Office / WPS 另存为 docx、xlsx 或 pptx",
            "Legacy binary formats are not parsed; save as docx, xlsx or pptx first",
        ),
        theme,
    )
}

/// Markdown 预览排版主题显示名（与 Tauri `THEME_ITEMS` 对应）。
const fn markdown_theme_label(theme: documents::MarkdownTheme, lang: Lang) -> &'static str {
    match theme {
        documents::MarkdownTheme::Qraft => bi(lang, "Qraft 默认", "Qraft"),
        documents::MarkdownTheme::Github => "GitHub",
        documents::MarkdownTheme::Newsprint => bi(lang, "报纸 Newsprint", "Newsprint"),
        documents::MarkdownTheme::Pixyll => "Pixyll",
        documents::MarkdownTheme::Night => bi(lang, "纯黑 Night", "Night"),
    }
}

/// Markdown 工作区入口：标签条 + 重命名/关闭确认条 + 工具条 + 大纲/主区 + 状态栏。
#[allow(clippy::too_many_arguments)]
fn markdown_body(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    width: f32,
    height: f32,
    layers: &mut Vec<El>,
) -> El {
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    let dirty = state.input.text != state.saved_text;
    let display_title = documents::markdown_tab_display_title(state, active);
    // 源码编辑器使用固定视口高度（随窗口与额外条带收缩），避免长文撑破分栏卡片。
    let mut content_height = height - 218.0;
    if state.markdown_rename.is_some() {
        content_height -= 42.0;
    }
    if state.markdown_close_confirm.is_some() {
        content_height -= 44.0;
    }
    if state.error.is_some() {
        content_height -= 40.0;
    }
    if state.markdown_find.open {
        content_height -= if state.markdown_find.show_replace {
            82.0
        } else {
            40.0
        };
    }
    let active_id = state.markdown_tabs.get(active).map(|tab| tab.id);
    let external_active = active_id.is_some_and(|id| state.markdown_external.contains(&id));
    if state.markdown_conflict.is_some() {
        content_height -= 42.0;
    }
    if external_active {
        content_height -= 42.0;
    }
    let source_height = (content_height - 29.0).max(140.0);
    let mut page = col()
        .key("markdown-editor")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0);
    if !state.markdown_tabs.is_empty() {
        page = page.child(markdown_tabs_strip(state, theme, lang));
    }
    if let Some(bar) = markdown_rename_bar(state, theme, kit, lang) {
        page = page.child(bar);
    }
    if let Some(index) = state.markdown_close_confirm
        && let Some(bar) = markdown_close_bar(state, theme, lang, index)
    {
        page = page.child(bar);
    }
    page = page.child(markdown_toolbar(
        state,
        theme,
        kit,
        lang,
        layers,
        width,
        &display_title,
        dirty,
    ));
    if let Some(bar) = markdown_conflict_banner(state, theme, lang) {
        page = page.child(bar);
    }
    if let Some(bar) = markdown_external_banner(state, theme, lang) {
        page = page.child(bar);
    }
    if let Some(bar) = markdown_find_bar(state, theme, kit, lang) {
        page = page.child(bar);
    }
    if let Some(error) = &state.error {
        page = page.child(error_banner(error, theme));
    }
    page = page.child(
        markdown_content(app, state, theme, kit, lang, width, source_height)
            .grow(1.0)
            .min_h(0.0),
    );
    page = page.child(hint_bar(
        bi(
            lang,
            "预览支持 Mermaid 图表与 KaTeX 公式；内联 HTML 按白名单转 Markdown（脚本丢弃）",
            "Preview renders Mermaid and KaTeX; inline HTML is converted from a whitelist (scripts dropped)",
        ),
        theme,
    ));
    page.child(markdown_status_bar(state, theme, lang))
}

/// Markdown 多文档标签条：固定优先排序、脏点、关闭、新建。
fn markdown_tabs_strip(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    let mut tabs = row().h(30.0).items_center();
    for index in documents::markdown_display_order(state) {
        let Some(tab) = state.markdown_tabs.get(index) else {
            continue;
        };
        let is_active = index == active;
        let title = documents::markdown_tab_display_title(state, index);
        let dirty = if is_active {
            state.input.text != state.saved_text
        } else {
            tab.dirty()
        };
        let pinned = tab.pinned;
        let bar = if is_active {
            theme.primary
        } else {
            rune::Color::TRANSPARENT
        };
        let close_label = format!("{}: {title}", bi(lang, "关闭标签", "Close tab"));
        let mut inner = row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .gap(5.0)
            .px(8.0)
            .child(glyph(
                if pinned {
                    &icons::Pin
                } else {
                    &icons::FileText
                },
                12.0,
                if pinned {
                    theme.primary
                } else if is_active {
                    theme.muted_foreground
                } else {
                    theme.muted_foreground.alpha(0.7)
                },
            ))
            .child(
                rune::text(title.clone())
                    .font(ui::small())
                    .color(if is_active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .help_when_truncated(title.clone()),
            );
        if dirty {
            inner = inner.child(
                rune::el()
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(theme.primary)
                    .help(bi(lang, "未保存的更改", "Unsaved changes").to_string()),
            );
        }
        if state.markdown_external.contains(&tab.id) || state.markdown_conflict == Some(tab.id) {
            inner = inner.child(
                glyph(&icons::TriangleAlert, 11.0, theme.destructive)
                    .help(bi(lang, "文件已在磁盘上修改", "File changed on disk").to_string()),
            );
        }
        inner = inner.child(
            rune::el()
                .key(format!("markdown-tab-close-{index}"))
                .role("button")
                .label(close_label)
                .focusable(true)
                .press_on_return()
                .size(16.0, 16.0)
                .center()
                .radius(4.0)
                .hover(theme.foreground.alpha(0.08))
                .press(theme.foreground.alpha(0.14))
                .help(bi(lang, "关闭标签", "Close tab").to_string())
                .on_press(move |app: &mut QraftApp, _tx: &mut Tx| {
                    documents::request_close_markdown_tab(app, index);
                })
                .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
        );
        let mut node = col()
            .key(format!("markdown-tab-{index}"))
            .role("tab")
            .label(title)
            .checked(is_active)
            .focusable(true)
            .press_on_return()
            .h(30.0)
            .min_w(110.0)
            .max_w(200.0)
            .items_center()
            .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
            .cursor(rune::Cursor::Pointer)
            .on_secondary_press(move |app: &mut QraftApp, press, _tx: &mut Tx| {
                app.markdown_tab_menu = Some((index, press));
            })
            .child(inner)
            .child(rune::el().w_full().h(2.0).fill(bar));
        node = if is_active {
            node.fill(theme.card)
        } else {
            node.hover(ui::hover_fill(theme))
        };
        tabs = tabs.child(
            node.on_middle_press(move |app: &mut QraftApp, _tx: &mut Tx| {
                documents::request_close_markdown_tab(app, index);
            })
            .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                documents::switch_markdown_tab(app, index);
                tx.scroll_into_view(format!("markdown-tab-{index}"));
            }),
        );
    }
    let scroller = row().grow(1.0).min_w(0.0).h(30.0).scroll_x().child(tabs);
    let add = rune::el()
        .key("markdown-new-tab")
        .role("button")
        .label(bi(lang, "新建文档", "New document").to_string())
        .focusable(true)
        .press_on_return()
        .size(30.0, 30.0)
        .center()
        .border_sides([0.0, 0.0, 0.0, 1.0], theme.border)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .help(bi(lang, "新建文档", "New document").to_string())
        .on_press(|app: &mut QraftApp| documents::new_markdown(app))
        .child(glyph(&icons::FilePlus, 14.0, theme.muted_foreground));
    row()
        .key("markdown-tabs")
        .role("tablist")
        .label(bi(lang, "Markdown 文档标签", "Markdown document tabs").to_string())
        .w_full()
        .h(30.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .fill(theme.background)
        .child(scroller)
        .child(add)
}

/// 标签重命名输入条：输入框 + 确定 / 取消。
fn markdown_rename_bar(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> Option<El> {
    let (index, edit) = state.markdown_rename.as_ref()?;
    if *index >= state.markdown_tabs.len() {
        return None;
    }
    let input = TextInput::new(edit)
        .label(bi(lang, "标签名称", "Tab name").to_string())
        .width(Some(240.0))
        .height(24.0)
        .autofocus()
        .on_edit_opt(|app: &mut QraftApp| {
            app.tools
                .get_mut("markdown_editor")?
                .markdown_rename
                .as_mut()
                .map(|(_, edit)| edit)
        })
        .on_key(
            |app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx| match event.key {
                Key::Enter => {
                    documents::confirm_markdown_rename(app);
                    true
                }
                Key::Escape => {
                    documents::cancel_markdown_rename(app);
                    true
                }
                _ => false,
            },
        )
        .build(kit)
        .key("markdown-rename-input");
    Some(
        row()
            .key("markdown-rename-bar")
            .w_full()
            .h(34.0)
            .items_center()
            .gap(8.0)
            .px(10.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
            .fill(theme.muted)
            .child(
                rune::text(bi(lang, "重命名标签", "Rename tab"))
                    .font(ui::small())
                    .color(theme.muted_foreground),
            )
            .child(input)
            .child(header_button(
                "markdown-rename-confirm",
                bi(lang, "确定", "Confirm"),
                &icons::Check,
                true,
                theme,
                documents::confirm_markdown_rename,
            ))
            .child(header_button(
                "markdown-rename-cancel",
                bi(lang, "取消", "Cancel"),
                &icons::X,
                true,
                theme,
                documents::cancel_markdown_rename,
            )),
    )
}

/// 关闭标签确认条：固定标签二选（取消 / 关闭）；脏标签三选（取消 / 不保存 / 保存并关闭）。
fn markdown_close_bar(state: &ToolState, theme: &Theme, lang: Lang, index: usize) -> Option<El> {
    let tab = state.markdown_tabs.get(index)?;
    let title = documents::markdown_tab_display_title(state, index);
    let pinned = tab.pinned;
    let heading = if pinned {
        format!(
            "{} {title}",
            bi(lang, "关闭固定标签？", "Close pinned tab?")
        )
    } else {
        format!(
            "{} {title}",
            bi(lang, "关闭前是否保存更改？", "Save changes before closing?")
        )
    };
    let desc = if pinned {
        bi(
            lang,
            "标签已固定；关闭后未保存内容将丢失",
            "This tab is pinned; unsaved changes will be lost on close",
        )
    } else {
        bi(lang, "未保存的更改将丢失", "Unsaved changes will be lost")
    };
    let discard_label = if pinned {
        bi(lang, "关闭", "Close")
    } else {
        bi(lang, "不保存", "Don't save")
    };
    let mut bar = row()
        .key("markdown-close-confirm")
        .w_full()
        .items_center()
        .gap(8.0)
        .px(10.0)
        .py(6.0)
        .radius(6.0)
        .fill(theme.muted)
        .border(1.0, theme.border)
        .child(
            col()
                .min_w(0.0)
                .grow(1.0)
                .gap(2.0)
                .child(
                    rune::text(heading)
                        .font(ui::small_medium())
                        .color(theme.foreground)
                        .truncate(),
                )
                .child(
                    rune::text(desc.to_string())
                        .font(ui::small())
                        .color(theme.muted_foreground)
                        .truncate(),
                ),
        )
        .child(header_button(
            "markdown-close-cancel",
            bi(lang, "取消", "Cancel"),
            &icons::X,
            true,
            theme,
            documents::cancel_markdown_tab_close,
        ))
        .child(header_button(
            "markdown-close-discard",
            discard_label,
            &icons::Trash2,
            true,
            theme,
            documents::discard_markdown_close_tab,
        ));
    if !pinned {
        bar = bar.child(header_button_tx(
            "markdown-close-save",
            bi(lang, "保存并关闭", "Save and close"),
            &icons::Save,
            true,
            theme,
            documents::save_and_close_markdown_tab,
        ));
    }
    Some(bar)
}

/// Markdown 顶部工具条：格式动作 + 打开/保存 + 视图分段 + 预览主题 + 大纲开关。
#[allow(clippy::too_many_arguments)]
fn markdown_toolbar(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
    width: f32,
    display_title: &str,
    dirty: bool,
) -> El {
    let compact = markdown_toolbar_compact(width);
    let actions = if state.markdown_view_mode == documents::MarkdownViewMode::Rich {
        markdown_rich_actions(state, theme, lang)
    } else {
        row()
            .flex_wrap()
            .items_center()
            .gap(2.0)
            .grow(1.0)
            .min_w(0.0)
            .child(markdown_action(
                "md-bold",
                bi(lang, "加粗 (Ctrl+B)", "Bold (Ctrl+B)"),
                &icons::Bold,
                theme,
                |app| documents::markdown_wrap(app, "**", "**", bi(app.lang, "粗体", "bold")),
            ))
            .child(markdown_action(
                "md-italic",
                bi(lang, "斜体", "Italic"),
                &icons::Italic,
                theme,
                |app| documents::markdown_wrap(app, "*", "*", bi(app.lang, "斜体", "italic")),
            ))
            .child(markdown_action(
                "md-strike",
                bi(lang, "删除线", "Strikethrough"),
                &icons::Strikethrough,
                theme,
                |app| documents::markdown_wrap(app, "~~", "~~", bi(app.lang, "删除线", "strike")),
            ))
            .child(markdown_action(
                "md-code",
                bi(lang, "行内代码", "Inline code"),
                &icons::Code,
                theme,
                |app| documents::markdown_wrap(app, "`", "`", bi(app.lang, "代码", "code")),
            ))
            .child(toolbar_divider(theme))
            .child(markdown_action(
                "md-h1",
                bi(lang, "一级标题 (Ctrl+Alt+1)", "Heading 1 (Ctrl+Alt+1)"),
                &icons::Heading1,
                theme,
                |app| documents::markdown_prefix(app, "# "),
            ))
            .child(markdown_action(
                "md-h2",
                bi(lang, "二级标题 (Ctrl+Alt+2)", "Heading 2 (Ctrl+Alt+2)"),
                &icons::Heading2,
                theme,
                |app| documents::markdown_prefix(app, "## "),
            ))
            .child(markdown_action(
                "md-quote",
                bi(lang, "引用", "Quote"),
                &icons::TextQuote,
                theme,
                |app| documents::markdown_prefix(app, "> "),
            ))
            .child(markdown_action(
                "md-bullet",
                bi(lang, "无序列表", "Bullet list"),
                &icons::List,
                theme,
                |app| documents::markdown_prefix(app, "- "),
            ))
            .child(markdown_action(
                "md-ordered",
                bi(lang, "有序列表", "Ordered list"),
                &icons::ListOrdered,
                theme,
                |app| documents::markdown_prefix(app, "1. "),
            ))
            .child(markdown_action(
                "md-task",
                bi(lang, "任务列表", "Task list"),
                &icons::ListChecks,
                theme,
                |app| documents::markdown_prefix(app, "- [ ] "),
            ))
            .child(markdown_action(
                "md-table",
                bi(lang, "插入表格", "Insert table"),
                &icons::Table,
                theme,
                |app| {
                    let column_a = bi(app.lang, "列 A", "Column A");
                    let column_b = bi(app.lang, "列 B", "Column B");
                    let cell = bi(app.lang, "内容", "Cell");
                    let template = format!(
                        "| {column_a} | {column_b} |\n| --- | --- |\n| {cell} | {cell} |\n"
                    );
                    documents::markdown_insert(app, &template);
                },
            ))
            .child(markdown_action(
                "md-link",
                bi(lang, "链接", "Link"),
                &icons::Link,
                theme,
                |app| {
                    documents::markdown_wrap(
                        app,
                        "[",
                        "](https://)",
                        bi(app.lang, "链接文字", "text"),
                    );
                },
            ))
    };
    let open_label = bi(lang, "打开", "Open");
    let save_label = bi(lang, "保存", "Save");
    let save_as_label = bi(lang, "另存为", "Save as");
    let file_actions = if compact {
        row()
            .items_center()
            .gap(2.0)
            .child(icon_button_tx(
                "md-open",
                open_label,
                &icons::FolderOpen,
                theme,
                pick_markdown,
            ))
            .child(icon_button_tx(
                "md-save",
                save_label,
                &icons::Save,
                theme,
                |app, tx| documents::save_markdown(app, tx, false),
            ))
            .child(icon_button_tx(
                "md-save-as",
                save_as_label,
                &icons::SaveAll,
                theme,
                |app, tx| documents::save_markdown(app, tx, true),
            ))
    } else {
        row()
            .items_center()
            .gap(2.0)
            .child(header_button_tx(
                "md-open",
                open_label,
                &icons::FolderOpen,
                true,
                theme,
                pick_markdown,
            ))
            .child(header_button_tx(
                "md-save",
                save_label,
                &icons::Save,
                true,
                theme,
                |app, tx| documents::save_markdown(app, tx, false),
            ))
            .child(header_button_tx(
                "md-save-as",
                save_as_label,
                &icons::SaveAll,
                true,
                theme,
                |app, tx| documents::save_markdown(app, tx, true),
            ))
    };

    let mode_labels = [
        bi(lang, "源码", "Source"),
        bi(lang, "分屏", "Split"),
        bi(lang, "预览", "Preview"),
        bi(lang, "富文本", "Rich"),
    ];
    let mode_index = match state.markdown_view_mode {
        documents::MarkdownViewMode::Edit => 0,
        documents::MarkdownViewMode::Split => 1,
        documents::MarkdownViewMode::Preview => 2,
        documents::MarkdownViewMode::Rich => 3,
    };
    let view_control = SegmentedControl::new(&mode_labels, Some(mode_index))
        .fit()
        .on_pick(move |app: &mut QraftApp, index, _tx| {
            let mode = match index {
                0 => documents::MarkdownViewMode::Edit,
                2 => documents::MarkdownViewMode::Preview,
                3 => documents::MarkdownViewMode::Rich,
                _ => documents::MarkdownViewMode::Split,
            };
            documents::set_markdown_view_mode(app, mode);
        })
        .build(kit);

    let theme_labels = [
        markdown_theme_label(documents::MarkdownTheme::Qraft, lang),
        markdown_theme_label(documents::MarkdownTheme::Github, lang),
        markdown_theme_label(documents::MarkdownTheme::Newsprint, lang),
        markdown_theme_label(documents::MarkdownTheme::Pixyll, lang),
        markdown_theme_label(documents::MarkdownTheme::Night, lang),
    ];
    let theme_index = documents::MarkdownTheme::ALL
        .iter()
        .position(|preset| *preset == state.markdown_theme)
        .unwrap_or(0);
    let theme_select = Select::new("markdown-theme", &theme_labels)
        .label(bi(lang, "预览主题", "Preview theme").to_string())
        .current(Some(theme_labels[theme_index]))
        .width(118.0)
        .menu_width(160.0)
        .open(state.open_select == Some("markdown-theme"))
        .on_toggle(|app: &mut QraftApp| {
            let state = app.tool_state("markdown_editor");
            state.open_select = if state.open_select == Some("markdown-theme") {
                None
            } else {
                Some("markdown-theme")
            };
        })
        .on_close(|app: &mut QraftApp| {
            app.tool_state("markdown_editor").open_select = None;
        })
        .on_choose(move |app: &mut QraftApp, label: &str, _tx| {
            if let Some(index) = theme_labels
                .iter()
                .position(|candidate| *candidate == label)
                && let Some(preset) = documents::MarkdownTheme::ALL.get(index)
            {
                documents::set_markdown_theme(app, *preset);
            }
            app.tool_state("markdown_editor").open_select = None;
        })
        .build(kit, layers);
    let outline_toggle = markdown_toggle_action(
        "md-outline-toggle",
        bi(lang, "大纲", "Outline"),
        &icons::PanelLeft,
        state.markdown_outline_open,
        theme,
        documents::toggle_markdown_outline,
    );
    let width_toggle = markdown_toggle_action(
        "md-width-toggle",
        if state.markdown_narrow {
            bi(lang, "窄栏内容", "Narrow content")
        } else {
            bi(lang, "自适应宽度", "Adaptive width")
        },
        &icons::Scale,
        state.markdown_narrow,
        theme,
        documents::toggle_markdown_content_width,
    );
    let controls = row()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(6.0)
        .child(view_control)
        .child(theme_select)
        .child(outline_toggle)
        .child(width_toggle);

    let mut right = row().items_center().gap(6.0);
    if let Some(path) = &state.file {
        let path_text = path.display().to_string();
        right = right.child(
            rune::text(path_text.clone())
                .font(ui::small())
                .color(theme.muted_foreground)
                .max_w(if compact { 140.0 } else { 220.0 })
                .truncate()
                .help_when_truncated(path_text),
        );
    } else {
        right = right.child(
            rune::text(display_title.to_string())
                .font(ui::small())
                .color(theme.muted_foreground)
                .max_w(if compact { 110.0 } else { 180.0 })
                .truncate()
                .help_when_truncated(display_title.to_string()),
        );
    }
    if dirty {
        right = right.child(
            rune::el()
                .size(7.0, 7.0)
                .radius(3.5)
                .fill(theme.primary)
                .help(bi(lang, "未保存的更改", "Unsaved changes").to_string()),
        );
    }
    col()
        .key("markdown-toolbar")
        .w_full()
        .gap(2.0)
        .py(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            row()
                .w_full()
                .min_h(30.0)
                .items_center()
                .gap(6.0)
                .px(8.0)
                .child(actions)
                .child(right),
        )
        .child(
            row()
                .w_full()
                .min_h(30.0)
                .items_center()
                .gap(6.0)
                .px(8.0)
                .child(controls)
                .child(file_actions),
        )
}

/// 内容列宽度低于此值时 Markdown 工具条的文件动作收成纯图标，保持两行稳定高度。
const fn markdown_toolbar_compact(content_width: f32) -> bool {
    content_width < 620.0
}

/// 带选中态填充的紧凑图标开关按钮（大纲显隐等）。
fn markdown_toggle_action(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    checked: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let mut button = rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(24.0)
        .items_center()
        .gap(4.0)
        .px(6.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .help(label.to_string())
        .on_press(on_press)
        .child(glyph(
            icon,
            13.0,
            if checked {
                theme.foreground
            } else {
                theme.muted_foreground
            },
        ));
    if checked {
        button = button.fill(ui::active_fill(theme));
    }
    button
}

/// Markdown 主区：可选大纲栏 + 源码/预览/分屏。
fn markdown_content(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    width: f32,
    source_height: f32,
) -> El {
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    let display_title = documents::markdown_tab_display_title(state, active);
    let source = markdown_source_pane(app, state, theme, kit, lang, &display_title, source_height);
    let preview = markdown_preview_pane(app, state, theme, kit, lang);
    let split_min = if width < 760.0 { 180.0 } else { 320.0 };
    let main = match state.markdown_view_mode {
        documents::MarkdownViewMode::Edit => source,
        documents::MarkdownViewMode::Preview => preview,
        documents::MarkdownViewMode::Rich => {
            markdown_rich_pane(state, theme, kit, lang, source_height)
        }
        documents::MarkdownViewMode::Split => SplitPane::horizontal(0.5, source, preview)
            .key("markdown-split")
            .min_sizes(split_min, split_min)
            .divider_width(1.0)
            .divider_color(theme.border)
            .build(kit)
            .w_full()
            .grow(1.0)
            .min_h(0.0),
    };
    if !state.markdown_outline_open {
        return main;
    }
    let outline = markdown_outline_pane(state, theme, kit, lang);
    let (ratio, outline_min, main_min) = if width < 760.0 {
        (0.24, 148.0, 300.0)
    } else {
        (0.18, 176.0, 360.0)
    };
    SplitPane::horizontal(ratio, outline, main)
        .key("markdown-outline-split")
        .min_sizes(outline_min, main_min)
        .divider_width(1.0)
        .divider_color(theme.border)
        .build(kit)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

/// Rich 模式主区：基于 `rune-edit` 富文本模型的所见即所得编辑（基础块/内联标记）。
fn markdown_rich_pane(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang, height: f32) -> El {
    let card = pane_card(theme)
        .key("markdown-rich-pane")
        .child(pane_header(
            bi(lang, "富文本", "Rich").to_string(),
            row(),
            theme,
        ));
    let Some(rich) = state.texts.get("markdown_rich") else {
        return card.child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .justify_center()
                .child(
                    rune::text(bi(lang, "富文本模型未加载", "Rich model is not loaded"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                ),
        );
    };
    let area = TextArea::new(rich)
        .plain()
        .width(None)
        .rows(200)
        .max_height((height - 26.0).max(120.0))
        .return_inserts_newline(true)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(|app: &mut QraftApp| app.tool_text_mut("markdown_editor", "markdown_rich"))
        .on_change(|app: &mut QraftApp, _tx: &mut Tx| {
            documents::sync_markdown_rich_on_change(app);
        })
        .build(kit)
        .key("markdown-rich-editor");
    card.child(area.w_full().grow(1.0).min_h(0.0))
}

/// 左侧大纲面板：标题列表、折叠、点击定位源码行。
fn markdown_outline_pane(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let items = documents::markdown_outline_cached(state);
    let list_toggle_label = bi(
        lang,
        if state.markdown_outline_list_open {
            "折叠大纲"
        } else {
            "展开大纲"
        },
        if state.markdown_outline_list_open {
            "Collapse outline"
        } else {
            "Expand outline"
        },
    );
    let header = row()
        .w_full()
        .h(26.0)
        .items_center()
        .justify_between()
        .gap(8.0)
        .px(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(
            rune::text(bi(lang, "大纲", "Outline"))
                .font(ui::small_medium())
                .color(theme.foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            rune::el()
                .key("markdown-outline-toggle-list")
                .role("button")
                .label(list_toggle_label.to_string())
                .focusable(true)
                .press_on_return()
                .size(20.0, 20.0)
                .center()
                .radius(6.0)
                .cursor(rune::Cursor::Pointer)
                .hover(theme.foreground.alpha(0.06))
                .help(list_toggle_label.to_string())
                .on_press(|app: &mut QraftApp| documents::toggle_markdown_outline_list(app))
                .child(glyph(
                    if state.markdown_outline_list_open {
                        &icons::ChevronDown
                    } else {
                        &icons::ChevronRight
                    },
                    12.0,
                    theme.muted_foreground,
                )),
        );
    let card = pane_card(theme).key("markdown-outline").child(header);
    if !state.markdown_outline_list_open {
        return card;
    }
    let mut list = col().w_full().gap(1.0).padding(4.0);
    if items.is_empty() {
        list = list.child(
            col().w_full().h(64.0).center().child(
                rune::text(bi(lang, "暂无标题", "No headings"))
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
        );
    } else {
        for (index, item) in items.iter().enumerate() {
            let selected = state.markdown_active_outline == Some(index);
            let indent = f32::from(item.level.saturating_sub(1)) * 10.0;
            list = list.child(
                row()
                    .key(format!("markdown-outline-{index}"))
                    .role("button")
                    .label(item.text.clone())
                    .focusable(true)
                    .press_on_return()
                    .w_full()
                    .h(24.0)
                    .items_center()
                    .gap(6.0)
                    .radius(6.0)
                    .pl(6.0 + indent)
                    .pr(6.0)
                    .min_w(0.0)
                    .fill(if selected {
                        ui::active_fill(theme)
                    } else {
                        rune::Color::TRANSPARENT
                    })
                    .hover(ui::hover_fill(theme))
                    .cursor(rune::Cursor::Pointer)
                    .on_press(move |app: &mut QraftApp, _tx: &mut Tx| {
                        documents::jump_markdown_outline(app, index);
                    })
                    .child(
                        rune::text(item.text.clone())
                            .font(ui::small())
                            .color(if selected {
                                theme.foreground
                            } else {
                                theme.muted_foreground
                            })
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .help_when_truncated(item.text.clone()),
                    ),
            );
        }
    }
    card.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(16.0)
            .child(list)
            .scroll_bar_styled(ui::scroll_style(kit, theme)),
    )
}

/// 源码区快捷键（Ctrl+B / Ctrl+Alt+1/2），与全局 Markdown 快捷键一致。
fn markdown_source_key(app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx) -> bool {
    let primary = event.mods.cmd;
    if primary && !event.mods.shift && !event.mods.alt && matches!(event.key, Key::Command('b')) {
        let placeholder = bi(app.lang, "粗体", "bold");
        documents::markdown_wrap(app, "**", "**", placeholder);
        return true;
    }
    if primary && event.mods.alt && matches!(event.key, Key::Command('1')) {
        documents::markdown_prefix(app, "# ");
        return true;
    }
    if primary && event.mods.alt && matches!(event.key, Key::Command('2')) {
        documents::markdown_prefix(app, "## ");
        return true;
    }
    false
}

/// 保存冲突提示条：覆盖保存 / 重新载入 / 取消（对齐 Tauri `FileModifiedDialog` 语义）。
fn markdown_conflict_banner(state: &ToolState, theme: &Theme, lang: Lang) -> Option<El> {
    let tab_id = state.markdown_conflict?;
    let index = state
        .markdown_tabs
        .iter()
        .position(|tab| tab.id == tab_id)?;
    let title = documents::markdown_tab_display_title(state, index);
    let help = format!(
        "{} {title} — {}",
        bi(lang, "保存冲突：", "Save conflict:"),
        bi(
            lang,
            "文件已在磁盘上修改，请选择处理方式",
            "file changed on disk, choose how to continue"
        )
    );
    Some(
        row()
            .key("markdown-conflict-banner")
            .role("alert")
            .w_full()
            .min_h(34.0)
            .items_center()
            .gap(8.0)
            .px(10.0)
            .py(4.0)
            .radius(6.0)
            .fill(theme.destructive.alpha(0.10))
            .border(1.0, theme.destructive.alpha(0.35))
            .child(glyph(&icons::TriangleAlert, 14.0, theme.destructive))
            .child(
                rune::text(format!(
                    "{} {title}",
                    bi(lang, "保存冲突：", "Save conflict:")
                ))
                .font(ui::small())
                .color(theme.foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .help(help),
            )
            .child(header_button_tx(
                "markdown-conflict-overwrite",
                bi(lang, "覆盖保存", "Overwrite"),
                &icons::Save,
                true,
                theme,
                documents::markdown_overwrite_conflict,
            ))
            .child(header_button(
                "markdown-conflict-reload",
                bi(lang, "重新载入", "Reload"),
                &icons::RefreshCw,
                true,
                theme,
                move |app| {
                    documents::markdown_reload_external(app, tab_id);
                },
            ))
            .child(header_button(
                "markdown-conflict-cancel",
                bi(lang, "取消", "Cancel"),
                &icons::X,
                true,
                theme,
                documents::cancel_markdown_conflict,
            )),
    )
}

/// 活动标签的外部修改提示条：重新载入 / 保留本地内容。
fn markdown_external_banner(state: &ToolState, theme: &Theme, lang: Lang) -> Option<El> {
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    let tab = state.markdown_tabs.get(active)?;
    if !state.markdown_external.contains(&tab.id) {
        return None;
    }
    let tab_id = tab.id;
    let title = documents::markdown_tab_display_title(state, active);
    Some(
        row()
            .key("markdown-external-banner")
            .role("alert")
            .w_full()
            .min_h(34.0)
            .items_center()
            .gap(8.0)
            .px(10.0)
            .py(4.0)
            .radius(6.0)
            .fill(theme.primary.alpha(0.08))
            .border(1.0, theme.primary.alpha(0.28))
            .child(glyph(&icons::CircleAlert, 14.0, theme.primary))
            .child(
                rune::text(format!(
                    "{} {title}",
                    bi(lang, "文件已在磁盘上修改：", "File changed on disk:")
                ))
                .font(ui::small())
                .color(theme.foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
            )
            .child(header_button(
                "markdown-external-reload",
                bi(lang, "重新载入", "Reload"),
                &icons::RefreshCw,
                true,
                theme,
                move |app| {
                    documents::markdown_reload_external(app, tab_id);
                },
            ))
            .child(header_button(
                "markdown-external-keep",
                bi(lang, "保留本地", "Keep local"),
                &icons::Check,
                true,
                theme,
                move |app| {
                    documents::markdown_keep_local(app, tab_id);
                },
            )),
    )
}

/// Markdown 源码查找/替换条：查询/替换输入 + 选项 + 匹配计数 + 上一个/下一个 + 关闭。
fn markdown_find_bar(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> Option<El> {
    if !state.markdown_find.open {
        return None;
    }
    let found = documents::markdown_find_matches(state);
    let (count, invalid) = (found.as_ref().map_or(0, Vec::len), found.is_err());
    let status = if invalid {
        bi(lang, "正则无效", "Invalid regex").to_string()
    } else if count == 0 {
        "0 / 0".to_string()
    } else {
        let index = found
            .as_ref()
            .ok()
            .and_then(|ranges| crate::tools::editor::current_match_index(ranges, state.input.focus))
            .map_or(1, |index| index + 1);
        format!("{index} / {count}")
    };
    let query = TextInput::new(&state.markdown_find.query)
        .width(None)
        .height(24.0)
        .label(bi(lang, "在 Markdown 中查找", "Find in Markdown").to_string())
        .placeholder(bi(lang, "查找", "Find").to_string())
        .on_edit(|app: &mut QraftApp| &mut app.tool_state("markdown_editor").markdown_find.query)
        .on_key_preview(|app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx| {
            if matches!(event.key, Key::Escape) {
                documents::close_markdown_find(app);
                return true;
            }
            if matches!(event.key, Key::Enter) && event.mods.shift {
                documents::markdown_find_step(app, false);
                return true;
            }
            false
        })
        .on_submit(|app: &mut QraftApp, _tx: &mut Tx| {
            documents::markdown_find_step(app, true);
        })
        .build(kit)
        .key("markdown-find-input")
        .grow(1.0)
        .min_w(120.0);
    let query_row = row()
        .w_full()
        .min_h(30.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .child(glyph(&icons::Search, 13.0, theme.muted_foreground))
        .child(query)
        .child(markdown_find_toggle(
            "markdown-find-case",
            "Aa",
            bi(lang, "区分大小写", "Match case"),
            state.markdown_find.case_sensitive,
            theme,
            |app| {
                let find = &mut app.tool_state("markdown_editor").markdown_find;
                find.case_sensitive = !find.case_sensitive;
            },
        ))
        .child(markdown_find_toggle(
            "markdown-find-word",
            bi(lang, "整词", "Word"),
            bi(lang, "整词匹配", "Whole word"),
            state.markdown_find.whole_word,
            theme,
            |app| {
                let find = &mut app.tool_state("markdown_editor").markdown_find;
                find.whole_word = !find.whole_word;
            },
        ))
        .child(markdown_find_toggle(
            "markdown-find-regex",
            ".*",
            bi(lang, "正则表达式", "Regular expression"),
            state.markdown_find.regex,
            theme,
            |app| {
                let find = &mut app.tool_state("markdown_editor").markdown_find;
                find.regex = !find.regex;
            },
        ))
        .child(markdown_find_toggle(
            "markdown-find-replace-toggle",
            bi(lang, "替换", "Replace"),
            bi(lang, "显示替换输入", "Show replace field"),
            state.markdown_find.show_replace,
            theme,
            |app| {
                let find = &mut app.tool_state("markdown_editor").markdown_find;
                find.show_replace = !find.show_replace;
            },
        ))
        .child(
            rune::text(status)
                .key("markdown-find-status")
                .font(ui::small())
                .color(if invalid {
                    theme.destructive
                } else {
                    theme.muted_foreground
                })
                .min_w(44.0),
        )
        .child(icon_button_tx(
            "markdown-find-prev",
            bi(lang, "上一个匹配", "Previous match"),
            &icons::ChevronUp,
            theme,
            |app, _tx| documents::markdown_find_step(app, false),
        ))
        .child(icon_button_tx(
            "markdown-find-next",
            bi(lang, "下一个匹配", "Next match"),
            &icons::ChevronDown,
            theme,
            |app, _tx| documents::markdown_find_step(app, true),
        ))
        .child(icon_button_tx(
            "markdown-find-close",
            bi(lang, "关闭查找", "Close find"),
            &icons::X,
            theme,
            |app, tx| {
                documents::close_markdown_find(app);
                tx.focus("markdown-source-editor", true);
            },
        ));
    let mut bar = col()
        .key("markdown-find-bar")
        .w_full()
        .gap(2.0)
        .py(4.0)
        .fill(theme.muted)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(query_row);
    if state.markdown_find.show_replace {
        let mut replace_row = row()
            .w_full()
            .min_h(30.0)
            .items_center()
            .gap(6.0)
            .px(8.0)
            .child(glyph(&icons::Replace, 13.0, theme.muted_foreground))
            .child(
                TextInput::new(&state.markdown_find.replace)
                    .width(None)
                    .height(24.0)
                    .label(bi(lang, "替换为", "Replace with").to_string())
                    .placeholder(bi(lang, "替换为", "Replace with").to_string())
                    .on_edit(|app: &mut QraftApp| {
                        &mut app.tool_state("markdown_editor").markdown_find.replace
                    })
                    .on_key_preview(|app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx| {
                        if matches!(event.key, Key::Escape) {
                            documents::close_markdown_find(app);
                            return true;
                        }
                        false
                    })
                    .build(kit)
                    .key("markdown-find-replace")
                    .grow(1.0)
                    .min_w(120.0),
            )
            .child(markdown_find_button(
                "markdown-replace-current",
                bi(lang, "替换", "Replace"),
                false,
                theme,
                |app| {
                    let count = documents::markdown_replace_current(app);
                    if count == 0 {
                        // 没有选中命中时仅跳到下一个，保持静默。
                    }
                },
            ))
            .child(markdown_find_button(
                "markdown-replace-all",
                bi(lang, "全部替换", "Replace all"),
                true,
                theme,
                |app| {
                    let count = documents::markdown_replace_all(app);
                    app.notify(
                        bi(app.lang, "已替换", "Replaced").to_string(),
                        format!("{count} {}", bi(app.lang, "处匹配", "occurrences")),
                    );
                },
            ));
        replace_row = replace_row.child(
            rune::text(bi(
                lang,
                "正则替换支持 $1 / ${name} 捕获组",
                "Regex replace supports $1 / ${name} captures",
            ))
            .font(ui::small())
            .color(theme.muted_foreground)
            .truncate(),
        );
        bar = bar.child(replace_row);
    }
    Some(bar)
}

fn markdown_find_toggle(
    key: &'static str,
    label: &'static str,
    help: &'static str,
    active: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(help.to_string())
        .checked(active)
        .focusable(true)
        .press_on_return()
        .h(22.0)
        .px(6.0)
        .center()
        .radius(6.0)
        .fill(if active { theme.accent } else { theme.muted })
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .help(help.to_string())
        .on_press(action)
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(if active {
                    theme.accent_foreground
                } else {
                    theme.muted_foreground
                }),
        )
}

fn markdown_find_button(
    key: &'static str,
    label: &'static str,
    primary: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(24.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .fill(if primary { theme.primary } else { theme.card })
        .cursor(rune::Cursor::Pointer)
        .hover(if primary {
            theme.primary.alpha(0.88)
        } else {
            ui::hover_fill(theme)
        })
        .press(if primary {
            theme.primary.alpha(0.78)
        } else {
            ui::press_fill(theme)
        })
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(action)
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(if primary {
                    theme.primary_foreground
                } else {
                    theme.foreground
                }),
        )
}

/// Markdown 源码面板：`rune-kit` `CodeEditor` 语法高亮与滚动 + 标题栏复制/查找。
fn markdown_source_pane(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    display_title: &str,
    source_height: f32,
) -> El {
    let mut spans = if state.input.text.len() <= 1_500_000 {
        rune_kit::syntax::SyntaxTheme::from_kit(kit).spans(
            &app.editor
                .highlighter
                .highlight(Some("markdown"), &state.input.text),
            0,
        )
    } else {
        Vec::new()
    };
    if state.markdown_find.open
        && !state.markdown_find.query.text.trim().is_empty()
        && state.input.text.len() <= 1_500_000
        && let Ok(ranges) = documents::markdown_find_matches(state)
    {
        let selection = (state.input.anchor != state.input.focus).then(|| {
            (
                state.input.anchor.min(state.input.focus),
                state.input.anchor.max(state.input.focus),
            )
        });
        let normal = theme.primary.alpha(if theme.light { 0.18 } else { 0.3 });
        let active = theme.primary.alpha(if theme.light { 0.45 } else { 0.6 });
        spans.extend(crate::tools::editor::match_highlight_spans(
            &ranges, selection, normal, active, 5_000,
        ));
    }
    let source_area = rune_kit::CodeEditor::new(&state.input)
        .plain()
        .key("markdown-source-editor")
        .label("Markdown source")
        .language("markdown")
        .syntax_theme(rune_kit::syntax::SyntaxTheme::from_kit(kit))
        .style(TextStyle::new(13.0, 400.0).lh(20.0).mono())
        .width(None)
        .height(source_height)
        .line_numbers(false)
        .highlight_active_line(false)
        .highlight_matching_brackets(false)
        .auto_indent(true)
        .auto_close_pairs(true)
        .wrap(true)
        .wrap_anywhere(true)
        .spans(spans)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_key(markdown_source_key)
        .on_edit(|app: &mut QraftApp| app.tool_input_mut("markdown_editor"))
        .on_input_paste(
            |app: &mut QraftApp, content: &rune::ClipboardContent, _tx: &mut Tx| {
                let Some(image) = content.image() else {
                    return false;
                };
                documents::insert_markdown_asset(app, image.png(), "png").is_some()
            },
        )
        .build(kit);
    let title = state.file.as_ref().map_or_else(
        || display_title.to_string(),
        |path| {
            path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            )
        },
    );
    pane_card(theme)
        .key("markdown-source-pane")
        .child(pane_header(
            title,
            row()
                .child(icon_button_tx(
                    "md-find",
                    bi(lang, "查找 (Ctrl+F)", "Find (Ctrl+F)"),
                    &icons::Search,
                    theme,
                    |app, tx| {
                        documents::open_markdown_find(app);
                        tx.focus_when_shown("markdown-find-input", true);
                    },
                ))
                .child(icon_button_tx(
                    "md-copy",
                    bi(lang, "复制源码", "Copy source"),
                    &icons::Copy,
                    theme,
                    documents::copy_markdown,
                )),
            theme,
        ))
        .child(source_area)
}

/// 预览配色：Qraft 跟随应用主题，其余主题使用固定排版色板。
fn markdown_preview_style(
    base: &Kit,
    theme: &Theme,
    preset: documents::MarkdownTheme,
) -> (Kit, rune::Color, rune::Color, rune::Color, rune::Color) {
    if preset == documents::MarkdownTheme::Qraft {
        return (
            base.clone(),
            theme.card,
            theme.foreground,
            theme.muted_foreground,
            theme.border,
        );
    }
    let (bg, fg, muted, border, accent, primary) = match preset {
        documents::MarkdownTheme::Github => (
            "#FFFFFF", "#1F2328", "#656D76", "#D0D7DE", "#F6F8FA", "#0969DA",
        ),
        documents::MarkdownTheme::Newsprint => (
            "#F5F2E8", "#1B1B1B", "#5B5B5B", "#D8D0BD", "#ECE7D8", "#8B3A1A",
        ),
        documents::MarkdownTheme::Pixyll => (
            "#FFFFFF", "#333333", "#777777", "#EEEEEE", "#F7F7F7", "#0088CC",
        ),
        documents::MarkdownTheme::Night => (
            "#0A0A0E", "#DCDCE2", "#8B8B98", "#23232C", "#191922", "#82AAFF",
        ),
        documents::MarkdownTheme::Qraft => unreachable!(),
    };
    let bg = markdown_hex(bg);
    let fg = markdown_hex(fg);
    let muted = markdown_hex(muted);
    let border = markdown_hex(border);
    let accent = markdown_hex(accent);
    let primary = markdown_hex(primary);
    let mut preview_kit = Kit::from_palette_focus(
        PaletteSeed {
            bg,
            fg,
            accent: primary,
        },
        PaletteFocus::Custom(primary),
    );
    preview_kit.dark = preset.is_dark();
    preview_kit.ty = base.ty;
    preview_kit.radius = base.radius;
    preview_kit.motion = base.motion;
    preview_kit.metrics = base.metrics;
    preview_kit.c.bg_base = bg;
    preview_kit.c.page = bg;
    preview_kit.c.layer_01 = accent;
    preview_kit.c.layer_02 = accent;
    preview_kit.c.layer_03 = primary.alpha(0.45);
    preview_kit.c.text_base = fg;
    preview_kit.c.text_muted = muted;
    preview_kit.c.text_faint = muted;
    preview_kit.c.text_accent = primary;
    preview_kit.c.icon_accent = primary;
    preview_kit.c.border_base = border;
    preview_kit.c.border_muted = border;
    preview_kit.c.border_strong = border;
    preview_kit.roles = preview_kit.roles.with(rune_kit::TextRole::Link, primary);
    (preview_kit, bg, fg, muted, border)
}

fn markdown_hex(value: &str) -> rune::Color {
    rune::theme::hex(value).unwrap_or(rune::Color::WHITE)
}

fn markdown_preview_action(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    muted: rune::Color,
    action: impl Fn(&mut QraftApp, &mut Tx) + 'static,
) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .hover(muted.alpha(0.14))
        .press(muted.alpha(0.2))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .help(label.to_string())
        .on_press(action)
        .child(glyph(icon, 13.0, muted))
}

/// 预览面板：按选中排版主题渲染 Markdown（Mermaid/KaTeX/白名单内联 HTML/本地图片灯箱）。
fn markdown_preview_pane(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let markdown_text = state.input.text.clone();
    let base_dir = state
        .markdown_tabs
        .get(state.markdown_active_tab)
        .and_then(|tab| tab.path.as_ref())
        .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
    let (preview_kit, bg, fg, muted, border) =
        markdown_preview_style(kit, theme, state.markdown_theme);
    let preview_actions = row()
        .child(markdown_preview_action(
            "md-copy-source",
            bi(lang, "复制源码", "Copy source"),
            &icons::Copy,
            muted,
            documents::copy_markdown,
        ))
        .child(markdown_preview_action(
            "md-copy-rich",
            bi(lang, "复制富文本", "Copy rich text"),
            &icons::Clipboard,
            muted,
            documents::copy_markdown_rich,
        ))
        .child(markdown_preview_action(
            "md-copy-html",
            bi(lang, "复制 HTML 源码", "Copy HTML source"),
            &icons::FileCode,
            muted,
            documents::copy_markdown_html_source,
        ));
    let header = row()
        .w_full()
        .h(26.0)
        .items_center()
        .justify_between()
        .gap(8.0)
        .px(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], border)
        .child(
            rune::text(bi(lang, "预览", "Preview"))
                .font(ui::small_medium())
                .color(fg)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(preview_actions);
    let body = if markdown_text.trim().is_empty() {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .gap(8.0)
            .child(glyph(&icons::FileText, 28.0, muted))
            .child(
                rune::text(bi(lang, "在左侧输入 Markdown", "Type Markdown on the left"))
                    .font(ui::body_medium())
                    .color(fg),
            )
            .child(
                rune::text(bi(
                    lang,
                    "预览会同步更新",
                    "The preview updates as you type",
                ))
                .font(ui::small())
                .color(muted)
                .wrap(),
            )
    } else {
        let (front_matter, preview_source) =
            crate::logic::markdown_ext::preview_markdown(&markdown_text, lang);
        let mut content = col().w_full().gap(12.0).padding(18.0);
        if let Some(entries) = front_matter.filter(|entries| !entries.is_empty()) {
            content = content.child(markdown_front_matter_table(
                &entries, fg, muted, border, lang,
            ));
        }
        let image_cache = app.image_cache.clone();
        let markdown_images = app.markdown_images.clone();
        let frame_base = base_dir.clone();
        let find_highlights = documents::markdown_preview_find_highlights(state, &preview_source);
        let frame_sizes =
            std::rc::Rc::new(crate::logic::markdown_ext::image_sizes(&preview_source));
        let mut preview = Markdown::new(preview_source)
            .key("markdown-preview")
            .windowed(true)
            .selectable(true)
            .scroll_wide(true)
            .missing_image(rune_kit::MissingImage::AltText)
            .images(move |src| {
                let cache = image_cache.clone()?;
                let path = documents::markdown_image_path(src, base_dir.as_deref())?;
                let key = path.to_string_lossy().into_owned();
                let mut images = markdown_images.borrow_mut();
                if let Some(image) = images.get(&key) {
                    return Some(image.clone());
                }
                if images.len() >= 64 {
                    images.clear();
                }
                let image = cache.file(path, 360.0, 1.0);
                images.insert(key, image.clone());
                Some(image)
            })
            .image_frame(move |el, frame| {
                let image = frame.image.clone();
                let title = if frame.alt.is_empty() {
                    frame.src.to_string()
                } else {
                    frame.alt.to_string()
                };
                let src = frame.src.to_string();
                let alt = frame.alt.to_string();
                let mut el =
                    el.key(format!("md-image:{src}"))
                        .on_press(move |app: &mut QraftApp| {
                            app.image_zoom.reset();
                            app.markdown_image = Some(crate::app::MarkdownImagePreview {
                                title: title.clone(),
                                image: image.clone(),
                            });
                        });
                if let Some(size) = frame_sizes.get(&(src.clone(), alt)) {
                    el = el.max_w(640.0).max_h(360.0);
                    if let Some(width) = size.width {
                        el = el.w(width as f32);
                    }
                    if let Some(height) = size.height {
                        el = el.h(height as f32);
                    }
                }
                let mut menu = rune::ImageMenu::new(frame.image).address(src.clone());
                if let Some(path) = documents::markdown_image_path(&src, frame_base.as_deref()) {
                    menu = menu.file_name(src.clone()).save_path(path);
                }
                el.image_menu(menu)
            })
            .on_link_tx(|_app: &mut QraftApp, url: &str, tx: &mut Tx| {
                if !url.starts_with('#') {
                    let _ = tx.open_url(url);
                }
            })
            .on_task_tx(
                |app: &mut QraftApp, _key: &str, marker: usize, checked: bool, _tx: &mut Tx| {
                    documents::toggle_markdown_task(app, marker, checked);
                },
            )
            .code_frame_key((preview_kit.dark, fg, muted, border));
        let code_muted = muted;
        let copy_label = bi(lang, "复制代码", "Copy code").to_string();
        let toast_label = copy_label.clone();
        preview = preview
            .code_frame(move |card, frame| {
                let index = frame.index;
                let language = frame.language.unwrap_or("").to_ascii_uppercase();
                let source = frame.source.to_string();
                let label = copy_label.clone();
                let toast_label = toast_label.clone();
                let header = row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(8.0)
                    .child(rune::text(language).font(ui::small()).color(code_muted))
                    .child(
                        row()
                            .key(format!("md-code-copy-{index}"))
                            .role("button")
                            .label(label.clone())
                            .focusable(true)
                            .press_on_return()
                            .h(20.0)
                            .px(5.0)
                            .items_center()
                            .gap(4.0)
                            .radius(4.0)
                            .fill(code_muted.alpha(0.1))
                            .cursor(rune::Cursor::Pointer)
                            .hover(code_muted.alpha(0.24))
                            .press(code_muted.alpha(0.32))
                            .hover_motion(
                                rune::Spring::new(0.12, 0.0),
                                rune::Spring::new(0.16, 0.0),
                            )
                            .help(label.clone())
                            .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                                app.copy_with_toast(tx, &source, toast_label.clone());
                            })
                            .child(glyph(&icons::Copy, 12.0, code_muted))
                            .child(rune::text(label).font(ui::small()).color(code_muted)),
                    );
                col()
                    .key(format!("md-code-block-{index}"))
                    .w_full()
                    .gap(4.0)
                    .child(header)
                    .child(card)
            })
            .style(rune_kit::MarkdownStyle::from_kit(&preview_kit));
        if !find_highlights.is_empty() {
            preview = preview.highlights(find_highlights.into_iter().map(|(ranges, active)| {
                let ranges: Vec<std::ops::Range<usize>> =
                    ranges.into_iter().map(|(start, end)| start..end).collect();
                let highlight = if active {
                    rune_kit::Highlight::current()
                } else {
                    rune_kit::Highlight::new()
                };
                (ranges, highlight)
            }));
        }
        content = content.child(preview.build(&preview_kit));
        let content = if state.markdown_narrow {
            row().w_full().justify_center().child(content.max_w(760.0))
        } else {
            content
        };
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .fill(bg)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(20.0)
            .child(content)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
    };
    col()
        .key("markdown-preview-pane")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .radius(14.0)
        .fill(bg)
        .border(1.0, theme.border)
        .child(header)
        .child(body)
}

/// 预览 front matter 属性表（键值两列，首部置顶，与 Tauri `md-frontmatter` 对齐）。
fn markdown_front_matter_table(
    entries: &[crate::logic::markdown_ext::FrontMatterEntry],
    fg: rune::Color,
    muted: rune::Color,
    border: rune::Color,
    lang: Lang,
) -> El {
    let mut table = col()
        .key("markdown-front-matter")
        .w_full()
        .radius(8.0)
        .border(1.0, border)
        .padding(10.0)
        .gap(4.0)
        .child(
            rune::text(bi(lang, "文档属性", "Properties"))
                .font(ui::small_medium())
                .color(muted),
        );
    for entry in entries {
        table = table.child(
            row()
                .w_full()
                .items_start()
                .gap(10.0)
                .child(
                    rune::text(entry.key.clone())
                        .font(ui::small_medium())
                        .color(muted)
                        .w(112.0),
                )
                .child(
                    rune::text(entry.value.clone())
                        .font(ui::small())
                        .color(fg)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }
    table
}

/// Markdown 状态栏：光标行列/当前章节 + 选区统计 + 字数/行数/阅读时间 + 编码/大小。
fn markdown_status_bar(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let text = &state.input.text;
    let summary_stats = documents::markdown_stats_cached(state);
    let cursor = stats(&state.input);
    let selected = state.input.selected();
    let selection_stats =
        (!selected.is_empty()).then(|| documents::compute_markdown_stats(selected));
    let left = if state.markdown_view_mode == documents::MarkdownViewMode::Preview {
        let section = state
            .markdown_active_outline
            .and_then(|index| documents::markdown_outline_section(state, index))
            .unwrap_or_else(|| bi(lang, "预览", "Preview").to_string());
        rune::text(section)
            .font(ui::small())
            .color(theme.muted_foreground)
            .truncate()
    } else if lang.is_zh() {
        rune::text(format!("行 {}, 列 {}", cursor.line, cursor.column))
            .font(ui::small())
            .color(theme.muted_foreground)
    } else {
        rune::text(format!("Ln {}, Col {}", cursor.line, cursor.column))
            .font(ui::small())
            .color(theme.muted_foreground)
    };
    let mut left_group = row()
        .min_w(0.0)
        .grow(1.0)
        .items_center()
        .gap(8.0)
        .child(left);
    if let Some(selection) = selection_stats {
        let text = if lang.is_zh() {
            format!("已选 {} 字 / {} 字符", selection.words, selection.chars)
        } else {
            format!(
                "{} words / {} chars selected",
                selection.words, selection.chars
            )
        };
        left_group = left_group.child(
            rune::text(text)
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    }
    let summary = if lang.is_zh() {
        if summary_stats.minutes > 0 {
            format!(
                "{} 字 · {} 字符 · {} 行 · 约 {} 分钟",
                summary_stats.words,
                summary_stats.chars,
                summary_stats.lines,
                summary_stats.minutes
            )
        } else {
            format!(
                "{} 字 · {} 字符 · {} 行",
                summary_stats.words, summary_stats.chars, summary_stats.lines
            )
        }
    } else if summary_stats.minutes > 0 {
        format!(
            "{} words · {} chars · {} lines · ~{} min read",
            summary_stats.words, summary_stats.chars, summary_stats.lines, summary_stats.minutes
        )
    } else {
        format!(
            "{} words · {} chars · {} lines",
            summary_stats.words, summary_stats.chars, summary_stats.lines
        )
    };
    let encoding_label = state
        .markdown_tabs
        .get(
            state
                .markdown_active_tab
                .min(state.markdown_tabs.len().saturating_sub(1)),
        )
        .map_or("UTF-8", |tab| {
            qraft_runtime::media::text_encoding::ENCODING_IDS
                .iter()
                .find_map(|(id, label)| (*id == tab.encoding.as_str()).then_some(*label))
                .unwrap_or("UTF-8")
        });
    row()
        .key("markdown-status")
        .w_full()
        .h(22.0)
        .items_center()
        .gap(8.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(left_group)
        .child(
            rune::text(summary)
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(
            rune::text(encoding_label)
                .font(ui::code())
                .color(theme.muted_foreground),
        )
        .child(
            rune::text(human_bytes(text.len()))
                .font(ui::code())
                .color(theme.muted_foreground),
        )
}

/// 顶部工具条：动作区（可换行） + 右侧状态。
fn toolbar(theme: &Theme, actions: El, status: Option<String>) -> El {
    let mut bar = row()
        .w_full()
        .min_h(34.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .py(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(actions.grow(1.0).min_w(0.0));
    if let Some(status) = status {
        bar = bar.child(
            rune::text(status)
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    }
    bar
}

fn header_button(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    enabled: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .press_on_return()
        .h(24.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .child(glyph(
            icon,
            13.0,
            if enabled {
                theme.muted_foreground
            } else {
                theme.muted_foreground.alpha(0.4)
            },
        ))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(if enabled {
                    theme.foreground
                } else {
                    theme.muted_foreground.alpha(0.5)
                }),
        );
    if enabled {
        button = button
            .hover(theme.foreground.alpha(0.06))
            .press(theme.foreground.alpha(0.12))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .on_press(on_press);
    }
    button
}

fn header_button_tx(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    enabled: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp, &mut Tx) + 'static,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .press_on_return()
        .h(24.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .child(glyph(
            icon,
            13.0,
            if enabled {
                theme.muted_foreground
            } else {
                theme.muted_foreground.alpha(0.4)
            },
        ))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(if enabled {
                    theme.foreground
                } else {
                    theme.muted_foreground.alpha(0.5)
                }),
        );
    if enabled {
        button = button
            .hover(theme.foreground.alpha(0.06))
            .press(theme.foreground.alpha(0.12))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .on_press(on_press);
    }
    button
}

fn markdown_action(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .size(26.0, 26.0)
        .center()
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .help(label.to_string())
        .on_press(on_press)
        .child(glyph(icon, 14.0, theme.muted_foreground))
}

/// Rich 模式格式按钮（带激活态底色）。
fn markdown_rich_action(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    active: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let mut button = rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .size(26.0, 26.0)
        .center()
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .help(label.to_string())
        .on_press(on_press)
        .child(glyph(
            icon,
            14.0,
            if active {
                theme.primary
            } else {
                theme.muted_foreground
            },
        ));
    if active {
        button = button.fill(ui::active_fill(theme));
    }
    button
}

/// Rich 模式格式工具条：内联标记 + 标题/列表/引用/代码块。
fn markdown_rich_actions(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let block = documents::markdown_rich_active_block(state);
    let bold = documents::markdown_rich_has_mark(state, &rune::Mark::Bold);
    let italic = documents::markdown_rich_has_mark(state, &rune::Mark::Italic);
    let strike = documents::markdown_rich_has_mark(state, &rune::Mark::Strike);
    let code = documents::markdown_rich_has_mark(state, &rune::Mark::Code);
    row()
        .flex_wrap()
        .items_center()
        .gap(2.0)
        .grow(1.0)
        .min_w(0.0)
        .child(markdown_rich_action(
            "md-bold",
            bi(lang, "加粗 (Ctrl+B)", "Bold (Ctrl+B)"),
            &icons::Bold,
            bold,
            theme,
            |app| documents::markdown_rich_toggle_mark(app, rune::Mark::Bold),
        ))
        .child(markdown_rich_action(
            "md-italic",
            bi(lang, "斜体", "Italic"),
            &icons::Italic,
            italic,
            theme,
            |app| documents::markdown_rich_toggle_mark(app, rune::Mark::Italic),
        ))
        .child(markdown_rich_action(
            "md-strike",
            bi(lang, "删除线", "Strikethrough"),
            &icons::Strikethrough,
            strike,
            theme,
            |app| documents::markdown_rich_toggle_mark(app, rune::Mark::Strike),
        ))
        .child(markdown_rich_action(
            "md-code",
            bi(lang, "行内代码", "Inline code"),
            &icons::Code,
            code,
            theme,
            |app| documents::markdown_rich_toggle_mark(app, rune::Mark::Code),
        ))
        .child(toolbar_divider(theme))
        .child(markdown_rich_action(
            "md-h1",
            bi(lang, "一级标题", "Heading 1"),
            &icons::Heading1,
            matches!(block, rune::Block::Heading(1)),
            theme,
            |app| documents::markdown_rich_toggle_block(app, rune::Block::Heading(1)),
        ))
        .child(markdown_rich_action(
            "md-h2",
            bi(lang, "二级标题", "Heading 2"),
            &icons::Heading2,
            matches!(block, rune::Block::Heading(2)),
            theme,
            |app| documents::markdown_rich_toggle_block(app, rune::Block::Heading(2)),
        ))
        .child(markdown_rich_action(
            "md-quote",
            bi(lang, "引用", "Quote"),
            &icons::TextQuote,
            matches!(block, rune::Block::Quote),
            theme,
            |app| documents::markdown_rich_toggle_block(app, rune::Block::Quote),
        ))
        .child(markdown_rich_action(
            "md-bullet",
            bi(lang, "无序列表", "Bullet list"),
            &icons::List,
            matches!(block, rune::Block::Bullet(_)),
            theme,
            |app| documents::markdown_rich_toggle_block(app, rune::Block::Bullet(0)),
        ))
        .child(markdown_rich_action(
            "md-ordered",
            bi(lang, "有序列表", "Ordered list"),
            &icons::ListOrdered,
            matches!(block, rune::Block::Numbered(_)),
            theme,
            |app| documents::markdown_rich_toggle_block(app, rune::Block::Numbered(0)),
        ))
        .child(markdown_rich_action(
            "md-rich-task",
            bi(lang, "任务清单", "Task item"),
            &icons::ListChecks,
            false,
            theme,
            |app| {
                documents::markdown_rich_toggle_task(app);
            },
        ))
        .child(markdown_rich_action(
            "md-codeblock",
            bi(lang, "代码块", "Code block"),
            &icons::FileCode,
            matches!(block, rune::Block::Code),
            theme,
            |app| documents::markdown_rich_toggle_block(app, rune::Block::Code),
        ))
}

fn icon_button_tx(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp, &mut Tx) + 'static,
) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .help(label.to_string())
        .on_press(on_press)
        .child(glyph(icon, 13.0, theme.muted_foreground))
}

fn toolbar_divider(theme: &Theme) -> El {
    rune::el().w(1.0).h(16.0).mx(4.0).fill(theme.border)
}

fn pane_card(theme: &Theme) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .radius(14.0)
        .fill(theme.card)
        .border(1.0, theme.border)
}

/// 卡片标题栏：标题占满剩余宽度并截断，动作区右对齐。
fn pane_header(title: String, actions: El, theme: &Theme) -> El {
    row()
        .w_full()
        .h(26.0)
        .items_center()
        .justify_between()
        .gap(8.0)
        .px(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(
            rune::text(title)
                .font(ui::small_medium())
                .color(theme.foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(actions)
}

fn status_bar(stats: crate::tools::EditorStats, theme: &Theme) -> El {
    row()
        .w_full()
        .h(20.0)
        .items_center()
        .justify_end()
        .gap(10.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            rune::text(format!(
                "{} 字符  行 {}, 列 {}  {}",
                stats.chars,
                stats.line,
                stats.column,
                if stats.crlf { "CRLF" } else { "LF" }
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        )
}

fn error_banner(message: &str, theme: &Theme) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .px(10.0)
        .py(6.0)
        .radius(6.0)
        .fill(theme.destructive.alpha(0.1))
        .border(1.0, theme.destructive.alpha(0.4))
        .child(glyph(&icons::CircleAlert, 14.0, theme.destructive))
        .child(
            rune::text(message.to_string())
                .font(ui::body())
                .color(theme.destructive)
                .wrap(),
        )
}

fn hint_bar(hint: &str, theme: &Theme) -> El {
    row().w_full().px(4.0).py(2.0).child(
        rune::text(hint.to_string())
            .font(ui::small())
            .color(theme.muted_foreground)
            .wrap(),
    )
}

fn loading_state(theme: &Theme, lang: Lang) -> El {
    empty_state(
        &icons::LoaderCircle,
        bi(lang, "正在解析文档…", "Parsing document…"),
        bi(
            lang,
            "大文件在后台线程处理",
            "Large files are parsed in the background",
        ),
        theme,
    )
}

/// 列字母表头：0 → A，25 → Z，26 → AA（与 Excel 一致）。
fn column_letter(index: usize) -> String {
    let mut value = index + 1;
    let mut letters = String::new();
    while value > 0 {
        let digit = (value - 1) % 26;
        letters.insert(0, char::from(b'A' + u8::try_from(digit).unwrap_or(0)));
        value = (value - 1) / 26;
    }
    letters
}

fn empty_state(icon: &'static rune::Icon, title: &str, hint: &str, theme: &Theme) -> El {
    let mut content = col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .items_center()
        .justify_center()
        .gap(8.0)
        .child(ui::icon_box(
            icon,
            44.0,
            21.0,
            theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }),
            theme.primary,
        ))
        .child(
            rune::text(title.to_string())
                .font(ui::body_medium())
                .color(theme.foreground),
        );
    if !hint.is_empty() {
        content = content.child(
            rune::text(hint.to_string())
                .font(ui::small())
                .color(theme.muted_foreground)
                .wrap()
                .max_w(420.0),
        );
    }
    content
}

fn pick_pdf(app: &mut QraftApp, tx: &mut Tx) {
    pick_document(app, tx, "pdf_editor", "PDF", &["pdf"]);
}

fn pick_office(app: &mut QraftApp, tx: &mut Tx) {
    pick_document(
        app,
        tx,
        "office_editor",
        "Office",
        documents::OFFICE_EXTENSIONS,
    );
}

pub fn pick_markdown(app: &mut QraftApp, tx: &mut Tx) {
    pick_document(
        app,
        tx,
        "markdown_editor",
        "Markdown",
        documents::MARKDOWN_EXTENSIONS,
    );
}

#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
fn pick_document(
    app: &mut QraftApp,
    tx: &mut Tx,
    tool_id: &'static str,
    filter: &'static str,
    extensions: &'static [&'static str],
) {
    let title = bi(app.lang, "打开文件", "Open file").to_string();
    let options = rune::FileDialogOptions {
        title,
        ..rune::FileDialogOptions::default()
    }
    .filter(filter, extensions);
    tx.open_file(options, move |app: &mut QraftApp, result, _tx| {
        if let Ok(Some(path)) = result {
            app.set_file(tool_id, path);
        }
    });
}

fn human_bytes(bytes: usize) -> String {
    let bytes = bytes as f64;
    if bytes < 1024.0 {
        format!("{bytes:.0} B")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{:.1} MB", bytes / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::fit_display;

    #[test]
    fn fit_display_letterboxes_a_portrait_page() {
        let (width, height, offset_x, offset_y) = fit_display(100.0, 100.0, 100.0, 200.0);
        assert_eq!((width, height), (50.0, 100.0));
        assert_eq!((offset_x, offset_y), (25.0, 0.0));
    }

    #[test]
    fn fit_display_letterboxes_a_landscape_page() {
        let (width, height, offset_x, offset_y) = fit_display(200.0, 100.0, 200.0, 100.0);
        assert_eq!((width, height), (200.0, 100.0));
        assert_eq!((offset_x, offset_y), (0.0, 0.0));
        let (width, height, _, offset_y) = fit_display(100.0, 100.0, 200.0, 100.0);
        assert_eq!((width, height), (100.0, 50.0));
        assert_eq!(offset_y, 25.0);
    }

    #[test]
    fn fit_display_rejects_empty_geometry() {
        assert_eq!(fit_display(0.0, 100.0, 612.0, 792.0), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(fit_display(100.0, 100.0, 0.0, 792.0), (0.0, 0.0, 0.0, 0.0));
    }
}

#[cfg(test)]
mod responsive_tests {
    use super::markdown_toolbar_compact;

    #[test]
    fn compact_threshold_matches_narrow_windows() {
        assert!(markdown_toolbar_compact(576.0), "800px window with sidebar");
        assert!(markdown_toolbar_compact(619.0));
        assert!(!markdown_toolbar_compact(620.0));
        assert!(
            !markdown_toolbar_compact(676.0),
            "900px window with sidebar"
        );
    }
}
