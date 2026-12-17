//! PDF / Office / Markdown 工具页。
//!
//! 布局对齐 GPUI 壳：顶部工具条 + 元数据/标签 + 左右分栏（页面列表 / 文本、
//! 源码 / 预览）。视图只读状态并转发事件，解析与导出在 `tools::documents`。

use rune::{El, GrowthSpec, ScrollSpec, TextStyle, Tx, col, row};
use rune_kit::shell::SplitPane;
use rune_kit::{
    Kit, Markdown, ScrollBar as _, ScrollBarStyle, SegmentedControl, Switch, TextArea, TextInput,
};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::logic::pdf_form::{self, FieldKind};
use crate::logic::pdf_overlay::OverlayKind;
use crate::logic::{office, pdf};
use crate::theme::Theme;
use crate::tools::documents::{self, LoadedDocument};
use crate::tools::{ToolState, stats};
use crate::ui::{self, glyph};

/// 文档工具页入口。
pub fn render(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    cx: &rune::Cx<QraftApp>,
    _height: f32,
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
        _ => markdown_body(app, state, theme, kit, lang),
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
            .child(header_button(
                "pdf-prev",
                bi(lang, "上一页", "Previous"),
                &icons::ChevronLeft,
                doc.is_some() && state.page_index > 0,
                theme,
                |app| {
                    let index = app
                        .tools
                        .get("pdf_editor")
                        .map_or(0, |state| state.page_index.saturating_sub(1));
                    documents::show_pdf_page(app, index);
                },
            ))
            .child(header_button(
                "pdf-next",
                bi(lang, "下一页", "Next"),
                &icons::ChevronRight,
                doc.is_some() && state.page_index + 1 < page_count,
                theme,
                |app| {
                    let index = app
                        .tools
                        .get("pdf_editor")
                        .map_or(0, |state| state.page_index + 1);
                    documents::show_pdf_page(app, index);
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
            .child(pdf_zoom_control(state, kit)),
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

/// PDF 缩放档位（75% / 100% / 150% / 200%）。
fn pdf_zoom_control(state: &ToolState, kit: &Kit) -> El {
    let zooms = [0.75_f32, 1.0, 1.5, 2.0];
    let labels = ["75%", "100%", "150%", "200%"];
    let current = zooms
        .iter()
        .position(|zoom| (*zoom - state.pdf_zoom).abs() < 0.01)
        .unwrap_or(2);
    SegmentedControl::new(&labels, Some(current))
        .fit()
        .on_pick(move |app: &mut QraftApp, index, _tx| {
            if let Some(zoom) = zooms.get(index) {
                documents::set_pdf_zoom(app, *zoom);
            }
        })
        .build(kit)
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
                        .font(TextStyle::new(10.5, 400.0))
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
    let mut list = col().w_full().gap(1.0).px(4.0).py(4.0);
    for index in 0..doc.page_count {
        let active = index == state.page_index;
        let mut item = row()
            .key(format!("pdf-page-image-{index}"))
            .role("button")
            .label((index + 1).to_string())
            .focusable(true)
            .w_full()
            .h(28.0)
            .items_center()
            .px(10.0)
            .radius(4.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text((index + 1).to_string())
                    .font(ui::small())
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
    let _ = lang;
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
        .scroll_bar(kit)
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
                                .radius(4.0)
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
        .child(list)
        .scroll_bar(kit)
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
            .radius(4.0)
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
        .child(list)
        .scroll_bar(kit)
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
        .scroll_bar_styled(ScrollBarStyle::from_kit(kit))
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
                        .font(TextStyle::new(10.5, 500.0))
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
        .virtual_overscan(1.0, 0.5)
        .on_visible_rows(|app: &mut QraftApp, range| documents::request_pdf_pages(app, range));
    let mut status = row().w_full().h(20.0).items_center().gap(8.0).px(8.0);
    if state.pdf_pending.is_empty() {
        status = status.child(
            rune::text(format!(
                "{} {}",
                state.pdf_page_images.len(),
                bi(lang, "页已渲染（可视窗口）", "pages rendered (visible)")
            ))
            .font(TextStyle::new(10.5, 400.0))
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
                .font(TextStyle::new(10.5, 400.0))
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
                .child(list)
                .scroll_bar(kit),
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
        .radius(8.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .children(items.into_iter().map(|item| {
            rune::text(item)
                .font(TextStyle::new(11.0, 400.0))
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
                                .scroll_bar_styled(ScrollBarStyle::from_kit(kit))
                                .on_edit(|app: &mut QraftApp| app.tool_input_mut("office_editor"))
                                .build(kit),
                        )
                } else {
                    word_body(word, theme, lang)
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
            "不还原版式；Word 段落可编辑并另存 DOCX，工作表可导出 xlsx/CSV",
            "Layout is simplified; Word paragraphs can be edited and saved as DOCX, sheets exported as xlsx/CSV",
        ),
        theme,
    ))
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
            .h(22.0)
            .items_center()
            .px(8.0)
            .radius(4.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text(tab.name.clone())
                    .font(TextStyle::new(11.0, 500.0))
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
    // 按内容估算列宽（有上限），避免固定 96px 把所有长内容都截断。
    let column_count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<f32> = (0..column_count)
        .map(|index| {
            let chars = rows
                .iter()
                .take(2000)
                .filter_map(|cells| cells.get(index))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0);
            ((chars as f32).mul_add(7.2, 24.0)).clamp(96.0, 320.0)
        })
        .collect();
    let mut header = row().w_full().h(24.0);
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
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(header)
        .child(
            col()
                .w_full()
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
                        let mut line = row().w_full().h(24.0);
                        for (index, cell) in cells.iter().enumerate() {
                            let width = widths.get(index).copied().unwrap_or(96.0);
                            let value = cell.clone();
                            let mut cell_el = rune::el()
                                .w(width)
                                .h(24.0)
                                .px(8.0)
                                .items_center()
                                .border_sides([0.0, 1.0, 1.0, 0.0], theme_copy.border)
                                .child(
                                    rune::text(cell.clone())
                                        .font(ui::small().mono())
                                        .color(theme_copy.foreground)
                                        .truncate(),
                                );
                            if editable {
                                cell_el = cell_el.cursor(rune::Cursor::Pointer).on_press(
                                    move |app: &mut QraftApp| {
                                        documents::begin_sheet_cell_edit(
                                            app,
                                            row_index,
                                            index,
                                            value.clone(),
                                        );
                                    },
                                );
                            }
                            if row_index == 0 {
                                cell_el = cell_el.fill(theme_copy.muted);
                            }
                            if editing_cell == Some((row_index, index)) {
                                cell_el = cell_el.fill(theme_copy.accent.alpha(0.18));
                            }
                            line = line.child(cell_el);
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
        .font(TextStyle::new(11.0, 400.0))
        .color(theme.muted_foreground),
    );
    if sheet.truncated {
        stats_line = stats_line.child(
            rune::text(if lang.is_zh() {
                format!("仅解析前 {} 行", sheet.rows.len())
            } else {
                format!("parsed first {} rows", sheet.rows.len())
            })
            .font(TextStyle::new(11.0, 400.0))
            .color(theme.warning),
        );
    }
    let mut container = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(8.0)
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
            .scroll(ScrollSpec::default())
            .child(table)
            .scroll_bar(kit),
    )
}

fn slides_body(
    _app: &QraftApp,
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
    let mut list = col().w_full().gap(1.0).px(4.0).py(4.0);
    for slide_index in 0..slides.slides.len() {
        let active = slide_index == index;
        let mut item = row()
            .key(format!("office-slide-{slide_index}"))
            .role("button")
            .label((slide_index + 1).to_string())
            .focusable(true)
            .w_full()
            .h(28.0)
            .items_center()
            .px(10.0)
            .radius(4.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text((slide_index + 1).to_string())
                    .font(ui::small())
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
        list = list.child(item.on_press(move |app: &mut QraftApp| {
            if let Some(state) = app.tools.get_mut("office_editor") {
                state.slide_index = slide_index;
            }
        }));
    }
    let left = pane_card(theme)
        .child(pane_header(
            bi(lang, "幻灯片", "Slides").to_string(),
            row(),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar(kit),
        );
    let slide = &slides.slides[index];
    let mut content = col().w_full().gap(10.0).padding(18.0);
    if !slide.title.is_empty() {
        content = content.child(
            rune::text(slide.title.clone())
                .font(TextStyle::new(22.0, 600.0))
                .color(theme.foreground)
                .wrap(),
        );
    }
    for line in &slide.lines {
        content = content.child(
            rune::text(line.clone())
                .font(ui::body())
                .color(theme.foreground)
                .wrap(),
        );
    }
    let right = pane_card(theme)
        .child(pane_header(
            format!(
                "{} {} / {}",
                bi(lang, "第", "Slide"),
                index + 1,
                slides.slides.len()
            ),
            row(),
            theme,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content)
                .scroll_bar(kit),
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

fn word_body(word: &office::WordDoc, theme: &Theme, lang: Lang) -> El {
    if word.blocks.is_empty() {
        return empty_state(
            &icons::FileText,
            bi(lang, "文档没有可提取的文本", "No extractable text"),
            "",
            theme,
        );
    }
    let mut content = col().w_full().gap(8.0).padding(18.0);
    for block in &word.blocks {
        content = content.child(match block {
            office::WordBlock::Heading { level, text } => rune::text(text.clone())
                .font(TextStyle::new(
                    match level {
                        1 => 24.0,
                        2 => 20.0,
                        3 => 17.0,
                        _ => 15.0,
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
                for cells in rows {
                    let mut line = row().w_full();
                    for cell in cells {
                        line = line.child(
                            rune::el()
                                .min_w(96.0)
                                .px(8.0)
                                .py(4.0)
                                .border(1.0, theme.border)
                                .child(
                                    rune::text(cell.clone())
                                        .font(ui::small())
                                        .color(theme.foreground)
                                        .wrap(),
                                ),
                        );
                    }
                    table = table.child(line);
                }
                table
            }
        });
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(8.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content),
        )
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

fn markdown_body(app: &QraftApp, state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let dirty = state.input.text != state.saved_text;
    let name = state.file.as_ref().map_or_else(
        || bi(lang, "未命名.md", "Untitled.md").to_string(),
        |path| {
            path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            )
        },
    );
    let mut right = row().items_center().gap(6.0);
    if let Some(path) = &state.file {
        right = right.child(
            rune::text(path.display().to_string())
                .font(TextStyle::new(11.0, 400.0))
                .color(theme.muted_foreground)
                .max_w(280.0)
                .truncate(),
        );
    }
    if dirty {
        right = right.child(rune::el().size(7.0, 7.0).radius(3.5).fill(theme.primary));
    }
    let mut toolbar_row = row().items_center().gap(2.0);
    toolbar_row = toolbar_row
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
                let template =
                    format!("| {column_a} | {column_b} |\n| --- | --- |\n| {cell} | {cell} |\n");
                documents::markdown_insert(app, &template);
            },
        ))
        .child(markdown_action(
            "md-link",
            bi(lang, "链接", "Link"),
            &icons::Link,
            theme,
            |app| {
                documents::markdown_wrap(app, "[", "](https://)", bi(app.lang, "链接文字", "text"));
            },
        ))
        .child(toolbar_divider(theme))
        .child(header_button_tx(
            "md-open",
            bi(lang, "打开", "Open"),
            &icons::FolderOpen,
            true,
            theme,
            pick_markdown,
        ))
        .child(header_button_tx(
            "md-save",
            bi(lang, "保存", "Save"),
            &icons::Save,
            true,
            theme,
            |app, tx| documents::save_markdown(app, tx, false),
        ))
        .child(header_button_tx(
            "md-save-as",
            bi(lang, "另存为", "Save as"),
            &icons::SaveAll,
            true,
            theme,
            |app, tx| documents::save_markdown(app, tx, true),
        ));
    toolbar_row = toolbar_row.child(rune::el().grow(1.0)).child(right);
    let toolbar = toolbar_row
        .w_full()
        .h(34.0)
        .items_center()
        .px(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border);

    let spans = if state.input.text.len() <= 1_500_000 {
        rune_kit::syntax::SyntaxTheme::from_kit(kit).spans(
            &app.editor
                .highlighter
                .highlight(Some("markdown"), &state.input.text),
            0,
        )
    } else {
        Vec::new()
    };
    let source_area = TextArea::new(&state.input)
        .plain()
        .label("Markdown source")
        .width(None)
        .rows(200)
        .scroll_bar_styled(ScrollBarStyle::from_kit(kit))
        .spans(spans)
        .on_edit(|app: &mut QraftApp| app.tool_input_mut("markdown_editor"))
        .build(kit);
    let source_pane = pane_card(theme)
        .child(pane_header(
            name,
            row().child(icon_button_tx(
                "md-copy",
                bi(lang, "复制", "Copy"),
                &icons::Copy,
                theme,
                documents::copy_markdown,
            )),
            theme,
        ))
        .child(source_area.w_full().grow(1.0).min_h(0.0))
        .child(status_bar(stats(&state.input), theme));

    let markdown_text = state.input.text.clone();
    let preview_actions = row().child(icon_button_tx(
        "md-copy-source",
        bi(lang, "复制源码", "Copy source"),
        &icons::Copy,
        theme,
        documents::copy_markdown,
    ));
    let preview_body = if markdown_text.trim().is_empty() {
        empty_state(
            &icons::FileText,
            bi(lang, "在左侧输入 Markdown", "Type Markdown on the left"),
            bi(lang, "预览会同步更新", "The preview updates as you type"),
            theme,
        )
    } else {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(
                col().w_full().padding(18.0).child(
                    Markdown::new(crate::logic::html::inline_html_to_markdown(&markdown_text))
                        .selectable(true)
                        .scroll_wide(true)
                        .build(kit),
                ),
            )
            .scroll_bar(kit)
    };
    let preview_pane = pane_card(theme)
        .child(pane_header(
            bi(lang, "预览", "Preview").to_string(),
            preview_actions,
            theme,
        ))
        .child(preview_body);
    let split = SplitPane::horizontal(0.5, source_pane, preview_pane)
        .key("markdown-split")
        .min_sizes(320.0, 320.0)
        .divider_width(1.0)
        .divider_color(theme.border)
        .build(kit)
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    let mut page = col().w_full().grow(1.0).min_h(0.0).gap(8.0).child(toolbar);
    if let Some(error) = &state.error {
        page = page.child(error_banner(error, theme));
    }
    page.child(split).child(hint_bar(
        bi(
            lang,
            "预览支持 Mermaid 图表与 KaTeX 公式；内联 HTML 按白名单转 Markdown（脚本丢弃）",
            "Preview renders Mermaid and KaTeX; inline HTML is converted from a whitelist (scripts dropped)",
        ),
        theme,
    ))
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
                .font(TextStyle::new(11.0, 400.0))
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
                .font(TextStyle::new(11.5, 500.0))
                .color(if enabled {
                    theme.foreground
                } else {
                    theme.muted_foreground.alpha(0.5)
                }),
        );
    if enabled {
        button = button
            .hover(theme.foreground.alpha(0.06))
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
                .font(TextStyle::new(11.5, 500.0))
                .color(if enabled {
                    theme.foreground
                } else {
                    theme.muted_foreground.alpha(0.5)
                }),
        );
    if enabled {
        button = button
            .hover(theme.foreground.alpha(0.06))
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
        .size(26.0, 26.0)
        .center()
        .radius(4.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.accent.alpha(0.18))
        .help(label.to_string())
        .on_press(on_press)
        .child(glyph(icon, 14.0, theme.muted_foreground))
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
        .size(22.0, 20.0)
        .center()
        .radius(4.0)
        .hover(theme.foreground.alpha(0.06))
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
        .radius(8.0)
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
            .font(TextStyle::new(10.5, 400.0))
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
    row().w_full().px(4.0).child(
        rune::text(hint.to_string())
            .font(TextStyle::new(11.0, 400.0))
            .color(theme.muted_foreground),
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
        .center()
        .gap(8.0)
        .child(glyph(icon, 32.0, theme.muted_foreground))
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
