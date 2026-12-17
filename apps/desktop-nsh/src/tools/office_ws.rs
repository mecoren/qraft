//! Office 工作区：docx / xlsx / pptx 多文档标签、Word 段落编辑与写回、
//! 工作表单元格编辑与 xlsx 导出、幻灯片大纲、文本 / CSV 导出。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use nsh_core::{
    element::{FileDropEvent, Interactive},
    geometry::px,
    prelude::*,
};

use crate::catalog;
use crate::files;
use crate::i18n::tr;
use crate::logic::office::{OfficeDoc, OfficeFormat, SlidesDoc, Workbook, plain_text, sheet_csv};
use crate::state::{self, ToastKind};
use crate::theme::{self, Theme};
use crate::tokens;
use crate::tools::ui as tool_ui;

const MAX_OFFICE_BYTES: u64 = 100 * 1024 * 1024;
const DISPLAY_ROWS: usize = 200;
const DISPLAY_COLS: usize = 26;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

thread_local! {
    static BYTES: RefCell<HashMap<u64, Arc<Vec<u8>>>> = RefCell::new(HashMap::new());
}

#[derive(Clone, Debug, PartialEq)]
pub enum OfficeData {
    /// Word（docx/docm）：段落文本列表（可编辑写回）。
    Word { paragraphs: Vec<String> },
    /// 工作表（可编辑单元格 / 导出 xlsx）。
    Workbook(Workbook),
    /// 幻灯片大纲（只读 / 导出文本）。
    Slides(SlidesDoc),
    /// 旧格式或无法结构化编辑的文档：纯文本展示。
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfficeTab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub extension: String,
    pub format: OfficeFormat,
    pub bytes_len: usize,
    pub data: OfficeData,
    pub sheet_index: usize,
    pub selected_cell: (usize, usize),
    pub modified: bool,
    pub editable: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct OfficeWorkspace {
    pub tabs: Vec<OfficeTab>,
    pub active: Option<u64>,
}

fn signal() -> Signal<OfficeWorkspace> {
    global::<OfficeWorkspace>()
}

pub fn state() -> OfficeWorkspace {
    signal().with(Clone::clone)
}

fn update(f: impl FnOnce(&mut OfficeWorkspace)) {
    let mut next = state();
    f(&mut next);
    signal().set(next);
}

fn store_bytes(id: u64, bytes: Vec<u8>) -> usize {
    let len = bytes.len();
    BYTES.with(|store| {
        store.borrow_mut().insert(id, Arc::new(bytes));
    });
    len
}

fn bytes_of(id: u64) -> Option<Arc<Vec<u8>>> {
    BYTES.with(|store| store.borrow().get(&id).cloned())
}

fn drop_bytes(id: u64) {
    BYTES.with(|store| {
        store.borrow_mut().remove(&id);
    });
}

fn flatten_word_blocks(doc: &crate::logic::office::WordDoc) -> Vec<String> {
    let mut out = Vec::new();
    for block in &doc.blocks {
        match block {
            crate::logic::office::WordBlock::Heading { text, .. }
            | crate::logic::office::WordBlock::Paragraph(text)
            | crate::logic::office::WordBlock::ListItem(text) => out.push(text.clone()),
            crate::logic::office::WordBlock::Table(rows) => {
                for row in rows {
                    out.push(row.join(" | "));
                }
            }
        }
    }
    out
}

/// 打开本地 Office 文件（多标签；同路径激活已有标签）。
pub fn open_path(path: PathBuf) {
    let path_text = path.display().to_string();
    let existing = state()
        .tabs
        .iter()
        .find(|tab| {
            tab.path
                .as_ref()
                .is_some_and(|p| p.display().to_string() == path_text)
        })
        .map(|tab| tab.id);
    if let Some(id) = existing {
        update(|ws| ws.active = Some(id));
        return;
    }
    let extension = files::extension_of(&path);
    if OfficeFormat::from_extension(&extension).is_none() {
        state::toast(
            ToastKind::Error,
            format!("{}: .{extension}", tr("不支持的 Office 格式")),
        );
        return;
    }
    let bytes = match files::read_bytes(&path, MAX_OFFICE_BYTES) {
        Ok(bytes) => bytes,
        Err(error) => {
            state::toast(ToastKind::Error, error);
            return;
        }
    };
    let doc = match crate::logic::office::load_office(&bytes, &extension) {
        Ok(doc) => doc,
        Err(error) => {
            state::toast(ToastKind::Error, error);
            return;
        }
    };
    let (format, data, editable) = match doc {
        OfficeDoc::Word(word) => {
            let paragraphs = crate::logic::office_edit::extract_docx_paragraphs(&bytes)
                .unwrap_or_else(|_| flatten_word_blocks(&word));
            let editable = matches!(extension.as_str(), "docx" | "docm");
            (
                OfficeFormat::Word,
                OfficeData::Word { paragraphs },
                editable,
            )
        }
        OfficeDoc::Sheet(workbook) => (OfficeFormat::Sheet, OfficeData::Workbook(workbook), true),
        OfficeDoc::Slides(slides) => (OfficeFormat::Slides, OfficeData::Slides(slides), false),
        OfficeDoc::Legacy(ext) => (
            OfficeFormat::Legacy,
            OfficeData::Text(legacy_hint(&ext)),
            false,
        ),
    };
    let id = next_id();
    let bytes_len = store_bytes(id, bytes);
    let title = files::file_title(&path);
    update(|ws| {
        ws.tabs.push(OfficeTab {
            id,
            path: Some(path),
            title,
            extension,
            format,
            bytes_len,
            data,
            sheet_index: 0,
            selected_cell: (0, 0),
            modified: false,
            editable,
        });
        ws.active = Some(id);
    });
}

fn legacy_hint(extension: &str) -> String {
    format!(
        "{}: .{extension}\n{}",
        tr("旧版二进制 Office 格式"),
        tr("请使用 Office 或 LibreOffice 另存为 docx / xlsx / pptx 后再打开；当前仅展示文本信息。")
    )
}

fn close_tab(id: u64) {
    drop_bytes(id);
    update(|ws| {
        ws.tabs.retain(|tab| tab.id != id);
        if ws.active == Some(id) {
            ws.active = ws.tabs.last().map(|tab| tab.id);
        }
    });
}

fn select_tab(id: u64) {
    update(|ws| {
        if ws.tabs.iter().any(|tab| tab.id == id) {
            ws.active = Some(id);
        }
    });
}

fn select_sheet(tab_id: u64, sheet_index: usize) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.sheet_index = sheet_index;
            tab.selected_cell = (0, 0);
        }
    });
}

fn select_cell(tab_id: u64, row: usize, col: usize) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.selected_cell = (row, col);
        }
    });
}

fn set_word_paragraph(tab_id: u64, index: usize, value: String) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == tab_id)
            && let OfficeData::Word { paragraphs } = &mut tab.data
            && let Some(paragraph) = paragraphs.get_mut(index)
            && *paragraph != value
        {
            *paragraph = value;
            tab.modified = true;
        }
    });
}

fn set_cell_value(tab_id: u64, row: usize, col: usize, value: String) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == tab_id)
            && let OfficeData::Workbook(workbook) = &mut tab.data
            && let Some(sheet) = workbook.sheets.get_mut(tab.sheet_index)
        {
            if row >= sheet.rows.len() {
                sheet.rows.resize_with(row + 1, Vec::new);
            }
            if col >= sheet.rows[row].len() {
                sheet.rows[row].resize(col + 1, String::new());
            }
            if sheet.rows[row][col] != value {
                sheet.rows[row][col] = value;
                tab.modified = true;
            }
        }
    });
}

fn cell_address(row: usize, col: usize) -> String {
    let mut name = String::new();
    let mut index = col;
    loop {
        let digit = index % 26;
        name.insert(0, char::from(b'A' + u8::try_from(digit).unwrap_or(0)));
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    format!("{name}{}", row + 1)
}

fn text_export(tab: &OfficeTab) -> String {
    match &tab.data {
        OfficeData::Word { paragraphs } => paragraphs.join("\n\n"),
        OfficeData::Workbook(workbook) => workbook
            .sheets
            .iter()
            .map(|sheet| format!("## {}\n{}", sheet.name, sheet_csv(sheet)))
            .collect::<Vec<_>>()
            .join("\n\n"),
        OfficeData::Slides(slides) => slides
            .slides
            .iter()
            .enumerate()
            .map(|(index, slide)| {
                let mut text = format!("## Slide {}\n{}", index + 1, slide.title);
                for line in &slide.lines {
                    text.push('\n');
                    text.push_str(line);
                }
                text
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        OfficeData::Text(text) => text.clone(),
    }
}

fn plain_office_text(tab: &OfficeTab) -> String {
    if let Some(bytes) = bytes_of(tab.id)
        && let Ok(doc) = crate::logic::office::load_office(&bytes, &tab.extension)
    {
        return plain_text(&doc);
    }
    text_export(tab)
}

fn copy_text(tab_id: u64) {
    let Some(tab) = state().tabs.into_iter().find(|tab| tab.id == tab_id) else {
        return;
    };
    let text = plain_office_text(&tab);
    drop(nsh_core::element::set_clipboard_text(text));
    state::toast(ToastKind::Success, tr("已复制"));
}

fn export_text(tab_id: u64) {
    let Some(tab) = state().tabs.into_iter().find(|tab| tab.id == tab_id) else {
        return;
    };
    let text = plain_office_text(&tab);
    let stem = tab
        .title
        .rsplit_once('.')
        .map_or_else(|| tab.title.clone(), |(stem, _)| stem.to_owned());
    files::save_file(&format!("{stem}.txt"), "文本", &["txt"], move |path| {
        match files::write_bytes(&path, text.as_bytes()) {
            Ok(()) => state::toast(ToastKind::Success, tr("已保存")),
            Err(error) => state::toast(ToastKind::Error, error),
        }
    });
}

fn export_sheet_csv(tab_id: u64) {
    let Some(tab) = state().tabs.into_iter().find(|tab| tab.id == tab_id) else {
        return;
    };
    let OfficeData::Workbook(workbook) = &tab.data else {
        return;
    };
    let Some(sheet) = workbook.sheets.get(tab.sheet_index) else {
        return;
    };
    let csv = sheet_csv(sheet);
    let name = format!("{}.csv", sheet.name);
    files::save_file(
        &name,
        "CSV",
        &["csv"],
        move |path| match files::write_bytes(&path, csv.as_bytes()) {
            Ok(()) => state::toast(ToastKind::Success, tr("已保存")),
            Err(error) => state::toast(ToastKind::Error, error),
        },
    );
}

fn document_bytes_for_save(tab: &OfficeTab) -> Result<Vec<u8>, String> {
    match &tab.data {
        OfficeData::Word { paragraphs } if tab.editable => {
            let original =
                bytes_of(tab.id).ok_or_else(|| "文档字节已释放，请重新打开".to_owned())?;
            crate::logic::office_edit::rewrite_docx_paragraphs(original.as_slice(), paragraphs)
        }
        OfficeData::Workbook(workbook) => crate::logic::office_export::workbook_to_xlsx(workbook),
        _ => Ok(text_export(tab).into_bytes()),
    }
}

fn save_tab(tab_id: u64) {
    let Some(tab) = state().tabs.into_iter().find(|tab| tab.id == tab_id) else {
        return;
    };
    let is_exportable = matches!(tab.data, OfficeData::Workbook(_))
        || (matches!(tab.data, OfficeData::Word { .. }) && tab.editable);
    if let Some(path) = tab.path.clone()
        && is_exportable
    {
        write_tab_to(tab_id, path);
        return;
    }
    save_tab_as(tab_id);
}

fn save_tab_as(tab_id: u64) {
    let Some(tab) = state().tabs.into_iter().find(|tab| tab.id == tab_id) else {
        return;
    };
    let stem = tab
        .title
        .rsplit_once('.')
        .map_or_else(|| tab.title.clone(), |(stem, _)| stem.to_owned());
    match &tab.data {
        OfficeData::Workbook(_) => {
            files::save_file(&format!("{stem}.xlsx"), "Excel", &["xlsx"], move |path| {
                let path = files::ensure_extension(path, "xlsx");
                write_tab_to(tab_id, path);
            });
        }
        OfficeData::Word { .. } if tab.editable => {
            files::save_file(&format!("{stem}.docx"), "Word", &["docx"], move |path| {
                let path = files::ensure_extension(path, "docx");
                write_tab_to(tab_id, path);
            });
        }
        _ => export_text(tab_id),
    }
}

fn write_tab_to(tab_id: u64, path: PathBuf) {
    let Some(tab) = state().tabs.iter().find(|tab| tab.id == tab_id).cloned() else {
        return;
    };
    let bytes = match document_bytes_for_save(&tab) {
        Ok(bytes) => bytes,
        Err(error) => {
            state::toast(ToastKind::Error, error);
            return;
        }
    };
    if let Err(error) = files::write_bytes(&path, &bytes) {
        state::toast(ToastKind::Error, error);
        return;
    }
    let title = files::file_title(&path);
    let bytes_len = store_bytes(tab_id, bytes);
    let extension = files::extension_of(&path);
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.path = Some(path.clone());
            tab.title = title;
            tab.bytes_len = bytes_len;
            tab.modified = false;
            if !extension.is_empty() {
                tab.extension = extension;
            }
        }
    });
    state::toast(ToastKind::Success, tr("已保存"));
}

/* ------------------------------- 渲染 ------------------------------- */

/// 渲染 Office 工作区。
pub fn render(entry: &'static catalog::Entry) -> AnyElement {
    let t = theme::theme();
    let ws = state();
    let active_tab = ws
        .active
        .and_then(|id| ws.tabs.iter().find(|tab| tab.id == id).cloned());

    let card = crate::ui::kit::card()
        .flex_1()
        .min_h(px(0.))
        .on_file_drop(move |event: &FileDropEvent| {
            if let Some(path) = files::dropped_paths(event).into_iter().next() {
                if files::tool_accepts_file("office_editor", &path) {
                    open_path(path);
                } else {
                    files::open_path(path);
                }
            }
        })
        .child(tool_ui::header(entry, &t, None));

    let Some(tab) = active_tab else {
        let empty = card
            .child(
                view()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(tokens::SPACE_XXL))
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(tokens::SPACE_MD))
                            .child(crate::icons::icon(
                                "file-text",
                                tokens::ICON_HERO,
                                t.muted_foreground,
                            ))
                            .child(
                                text(tr("打开 Office 文件"))
                                    .text_size(px(tokens::FONT_BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.foreground),
                            )
                            .child(
                                text(tr(
                                    "支持 docx / xlsx / pptx 等文档，可编辑段落与单元格并导出",
                                ))
                                .text_size(px(tokens::FONT_SMALL))
                                .text_color(t.muted_foreground),
                            )
                            .child(
                                tool_ui::primary_action(tr("打开文件"), Some("folder-open"), &t)
                                    .on_press(open_picker),
                            ),
                    ),
            )
            .child(tool_ui::status_bar(
                tr("未打开文档").to_owned(),
                "NSH 0.10 · calamine / OOXML".to_owned(),
                &t,
            ));
        return empty.into_element();
    };
    let id = tab.id;

    let tabs: Vec<tool_ui::TabItem> = ws
        .tabs
        .iter()
        .map(|tab| tool_ui::TabItem {
            id: tab.id,
            title: format!("{}{}", tab.title, if tab.modified { " •" } else { "" }),
            dirty: false,
        })
        .collect();
    let select = Rc::new(select_tab);
    let close = Rc::new(close_tab);
    let tab_strip = tool_ui::tab_strip(&tabs, id, select, Some(close), &t);

    let format_label = match tab.format {
        OfficeFormat::Word => "Word",
        OfficeFormat::Sheet => "Excel",
        OfficeFormat::Slides => "PowerPoint",
        OfficeFormat::Legacy => "Legacy",
    };
    let mut toolbar = tool_ui::toolbar()
        .child(tool_ui::action_button(tr("打开"), Some("folder-open"), &t).on_press(open_picker))
        .child(tool_ui::action_button(tr("保存"), Some("save"), &t).on_press(move || save_tab(id)))
        .child(tool_ui::action_button(tr("另存为"), None, &t).on_press(move || save_tab_as(id)))
        .child(
            tool_ui::action_button(tr("复制文本"), Some("copy"), &t)
                .on_press(move || copy_text(id)),
        )
        .child(tool_ui::action_button(tr("导出文本"), None, &t).on_press(move || export_text(id)));
    if matches!(tab.data, OfficeData::Workbook(_)) {
        toolbar = toolbar.child(
            tool_ui::action_button(tr("导出当前表 CSV"), None, &t)
                .on_press(move || export_sheet_csv(id)),
        );
    }
    toolbar = toolbar.child(view().flex_1()).child(
        text(format!("{format_label} · .{}", tab.extension))
            .text_size(px(tokens::FONT_CAPTION))
            .text_color(t.muted_foreground)
            .font_family(tokens::FONT_MONO_FAMILY),
    );

    let body = match &tab.data {
        OfficeData::Word { paragraphs } => word_view(&tab, paragraphs, &t),
        OfficeData::Workbook(workbook) => workbook_view(&tab, workbook, &t),
        OfficeData::Slides(slides) => slides_view(slides, &t),
        OfficeData::Text(text) => text_view(text, &t),
    };

    let left = format!(
        "{} · {} · {}{}",
        tab.title,
        format_label,
        crate::tools::format_bytes(tab.bytes_len as u64),
        if tab.modified {
            format!(" · {}", tr("未保存"))
        } else {
            String::new()
        }
    );
    let right = match &tab.data {
        OfficeData::Word { paragraphs } => format!("{} {}", paragraphs.len(), tr("段落")),
        OfficeData::Workbook(workbook) => {
            let rows = workbook
                .sheets
                .get(tab.sheet_index)
                .map_or(0, |sheet| sheet.rows.len());
            format!(
                "{} {} · {} {}",
                workbook.sheets.len(),
                tr("工作表"),
                rows,
                tr("行")
            )
        }
        OfficeData::Slides(slides) => format!("{} {}", slides.slides.len(), tr("幻灯片")),
        OfficeData::Text(_) => tr("只读").to_owned(),
    };

    card.child(tab_strip)
        .child(toolbar)
        .child(view().flex_1().min_h(px(0.)).w_full().flex().child(body))
        .child(tool_ui::status_bar(left, right, &t))
        .into_element()
}

/// 保存当前活动文档（Ctrl+S）。
pub fn save_active() {
    if let Some(id) = state().active {
        save_tab(id);
    }
}

fn open_picker() {
    files::choose_files(
        "打开文件",
        "Office",
        &[
            "docx", "docm", "doc", "xlsx", "xlsm", "xls", "xlsb", "ods", "pptx", "pptm", "ppt",
        ],
        true,
        |paths| {
            for path in paths {
                open_path(path);
            }
        },
    );
}

fn word_view(tab: &OfficeTab, paragraphs: &[String], t: &Theme) -> AnyElement {
    let tab_id = tab.id;
    let editable = tab.editable;
    let mut list = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_SM))
        .p(px(tokens::SPACE_LG));
    if !editable {
        list = list.child(
            text(tr(
                "当前格式仅支持只读文本；docx / docm 可直接编辑段落并保存。",
            ))
            .text_size(px(tokens::FONT_SMALL))
            .text_color(t.muted_foreground),
        );
    }
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let row_value = paragraph.clone();
        let editing = editable;
        let mut row = view()
            .w_full()
            .flex()
            .items_start()
            .gap(px(tokens::SPACE_MD))
            .child(
                text(format!("{}", index + 1))
                    .w(px(32.))
                    .flex_shrink_0()
                    .pt(px(5.))
                    .text_size(px(tokens::FONT_CAPTION))
                    .font_family(tokens::FONT_MONO_FAMILY)
                    .text_color(t.muted_foreground),
            );
        if editing {
            row = row.child(
                crate::ui::kit::small_text_field()
                    .flex_1()
                    .min_w(px(0.))
                    .value(row_value)
                    .on_change(move |value: &str| {
                        set_word_paragraph(tab_id, index, value.to_owned())
                    })
                    .placeholder(tr("空段落")),
            );
        } else {
            row = row.child(
                view().flex_1().min_w(px(0.)).pt(px(2.)).child(
                    text(row_value)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.foreground),
                ),
            );
        }
        list = list.child(row);
    }
    scroll().flex_1().min_h(px(0.)).child(list).into_element()
}

fn workbook_view(tab: &OfficeTab, workbook: &Workbook, t: &Theme) -> AnyElement {
    let tab_id = tab.id;
    let Some(sheet) = workbook.sheets.get(tab.sheet_index) else {
        return crate::ui::kit::empty_state("table", tr("工作簿没有工作表"), None).into_element();
    };
    let sheet_tabs = view()
        .h(px(34.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XS))
        .px(px(tokens::SPACE_MD))
        .border_b_1()
        .border_b_color(t.border)
        .bg(t.muted);
    let mut sheet_tabs = sheet_tabs;
    for (index, item) in workbook.sheets.iter().enumerate() {
        let active = index == tab.sheet_index;
        let bg = if active {
            t.card
        } else {
            crate::ui::kit::transparent()
        };
        let fg = if active {
            t.primary
        } else {
            t.muted_foreground
        };
        let border = if active {
            t.primary
        } else {
            crate::ui::kit::transparent()
        };
        sheet_tabs = sheet_tabs.child(
            nsh_base::button()
                .h(px(26.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(tokens::RADIUS_SM))
                .border_1()
                .border_color(border)
                .bg(bg)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(fg)
                .on_press(move || select_sheet(tab_id, index))
                .child(text(item.name.clone())),
        );
    }

    let (row, col) = tab.selected_cell;
    let address = cell_address(row, col);
    let editor_value = sheet
        .rows
        .get(row)
        .and_then(|cells| cells.get(col))
        .cloned()
        .unwrap_or_default();
    let formula_editor = view()
        .h(px(36.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_SM))
        .px(px(tokens::SPACE_MD))
        .border_b_1()
        .border_b_color(t.border)
        .child(
            text(address.clone())
                .w(px(52.))
                .text_size(px(tokens::FONT_SMALL))
                .font_family(tokens::FONT_MONO_FAMILY)
                .text_color(t.primary),
        )
        .child(
            crate::ui::kit::small_text_field()
                .flex_1()
                .value(move || selected_cell_value(tab_id))
                .on_change(move |value: &str| {
                    let (row, col) = state()
                        .tabs
                        .iter()
                        .find(|tab| tab.id == tab_id)
                        .map_or((0, 0), |tab| tab.selected_cell);
                    set_cell_value(tab_id, row, col, value.to_owned());
                })
                .placeholder(tr("单元格内容")),
        );
    let _ = editor_value;

    let display_rows = sheet.rows.len().min(DISPLAY_ROWS);
    let display_cols = sheet
        .rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(1)
        .clamp(1, DISPLAY_COLS);

    let mut grid = view().flex().flex_col();
    // 表头：列字母
    let mut header = view()
        .h(px(24.))
        .flex()
        .flex_row()
        .border_b_1()
        .border_b_color(t.border);
    header = header.child(view().w(px(44.)).h_full().flex_shrink_0().bg(t.muted));
    for col_index in 0..display_cols {
        header = header.child(
            view()
                .w(px(112.))
                .h_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .border_r_1()
                .border_r_color(t.border)
                .bg(t.muted)
                .child(
                    text(cell_address(0, col_index).trim_end_matches('1').to_owned())
                        .text_size(px(tokens::FONT_MICRO))
                        .font_family(tokens::FONT_MONO_FAMILY)
                        .text_color(t.muted_foreground),
                ),
        );
    }
    grid = grid.child(header);
    for row_index in 0..display_rows {
        let mut row_view = view().h(px(26.)).flex().flex_row();
        row_view = row_view.child(
            view()
                .w(px(44.))
                .h_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .border_b_1()
                .border_b_color(t.border)
                .border_r_1()
                .border_r_color(t.border)
                .bg(t.muted)
                .child(
                    text((row_index + 1).to_string())
                        .text_size(px(tokens::FONT_MICRO))
                        .font_family(tokens::FONT_MONO_FAMILY)
                        .text_color(t.muted_foreground),
                ),
        );
        let cells = sheet.rows.get(row_index);
        for col_index in 0..display_cols {
            let value = cells
                .and_then(|cells| cells.get(col_index))
                .cloned()
                .unwrap_or_default();
            let selected = tab.selected_cell == (row_index, col_index);
            let border = if selected { t.primary } else { t.border };
            let bg = if selected {
                theme::mix(t.card, t.primary, 0.12)
            } else {
                t.card
            };
            row_view = row_view.child(
                view()
                    .w(px(112.))
                    .h_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .px(px(tokens::SPACE_XS))
                    .border_r_1()
                    .border_b_1()
                    .border_color(border)
                    .bg(bg)
                    .role(AccessibilityRole::Button)
                    .label(format!("{} {}", cell_address(row_index, col_index), value))
                    .on_press(move || select_cell(tab_id, row_index, col_index))
                    .child(
                        text(value)
                            .text_size(px(tokens::FONT_CAPTION))
                            .text_color(t.foreground)
                            .truncate(),
                    ),
            );
        }
        grid = grid.child(row_view);
    }
    let truncated_note = if sheet.rows.len() > DISPLAY_ROWS
        || sheet.total_rows > DISPLAY_ROWS
        || sheet.total_cols > DISPLAY_COLS
    {
        Some(format!(
            "{} {} / {} · {} {} / {}",
            tr("仅显示前"),
            display_rows,
            sheet.total_rows,
            display_cols,
            tr("列"),
            sheet.total_cols
        ))
    } else {
        None
    };

    view()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .flex()
        .flex_col()
        .child(sheet_tabs)
        .child(formula_editor)
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.))
                .child(view().w_full().child(grid)),
        )
        .children(truncated_note.map(|note| {
            text(note)
                .px(px(tokens::SPACE_MD))
                .py(px(tokens::SPACE_XS))
                .text_size(px(tokens::FONT_MICRO))
                .text_color(t.muted_foreground)
                .into_element()
        }))
        .into_element()
}

fn selected_cell_value(tab_id: u64) -> String {
    let ws = state();
    let Some(tab) = ws.tabs.iter().find(|tab| tab.id == tab_id) else {
        return String::new();
    };
    let OfficeData::Workbook(workbook) = &tab.data else {
        return String::new();
    };
    let (row, col) = tab.selected_cell;
    workbook
        .sheets
        .get(tab.sheet_index)
        .and_then(|sheet| sheet.rows.get(row))
        .and_then(|cells| cells.get(col))
        .cloned()
        .unwrap_or_default()
}

fn slides_view(slides: &SlidesDoc, t: &Theme) -> AnyElement {
    let mut list = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_MD))
        .p(px(tokens::SPACE_LG));
    if slides.truncated {
        list = list.child(
            text(tr("幻灯片数量超过上限，仅显示前部分。"))
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground),
        );
    }
    for (index, slide) in slides.slides.iter().enumerate() {
        let mut card = view()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_XS))
            .p(px(tokens::SPACE_LG))
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .bg(t.card)
            .child(
                text(format!("{} {} · {}", tr("幻灯片"), index + 1, slide.title))
                    .text_size(px(tokens::FONT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.foreground),
            );
        for line in &slide.lines {
            card = card.child(
                text(line.clone())
                    .text_size(px(tokens::FONT_SMALL))
                    .text_color(t.muted_foreground),
            );
        }
        list = list.child(card);
    }
    scroll().flex_1().min_h(px(0.)).child(list).into_element()
}

fn text_view(text_body: &str, _t: &Theme) -> AnyElement {
    view()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .p(px(tokens::SPACE_LG))
        .child(
            crate::ui::kit::output_area()
                .w_full()
                .h_full()
                .flex_1()
                .value(text_body.to_owned()),
        )
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_address_matches_excel_columns() {
        assert_eq!(cell_address(0, 0), "A1");
        assert_eq!(cell_address(4, 1), "B5");
        assert_eq!(cell_address(0, 26), "AA1");
    }

    #[test]
    fn legacy_formats_are_rejected_by_format() {
        assert!(OfficeFormat::from_extension("docx").is_some());
        assert!(OfficeFormat::from_extension("bin").is_none());
    }
}
