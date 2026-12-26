//! Office 版式解析（Rune 壳本地增强，不改共享 `office.rs` 的只读文本模型）。
//!
//! - Word（docx/docm）：解析 `word/styles.xml` 的段落/标题/字符样式、`w:pPr` 对齐/缩进/间距、
//!   段落内 `w:rPr` 粗体/斜体/下划线/删除线/字号/颜色/高亮、嵌入图片（`a:blip` / VML `v:imagedata`）、
//!   表格（`w:tbl` 行/单元格/`gridSpan`/底纹），输出可渲染的版式模型。
//! - 工作表（xlsx/xlsm）：解析工作表 XML 的列宽（`cols`）与合并单元格（`mergeCells`），
//!   供表格渲染做列宽/跨列增强；解析失败时返回空版式，由 UI 回退内容估算。
//!
//! 纯逻辑模块，不依赖 Rune UI；所有上限与共享 `office.rs` 一致或更严格。

use std::collections::BTreeMap;
use std::io::{Cursor, Read as _};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

/// Word 最多保留的段落/表格块数量。
pub const MAX_WORD_LAYOUT_BLOCKS: usize = 5000;
/// Word 最多保留的嵌入图片数量。
pub const MAX_WORD_IMAGES: usize = 64;
/// 单张嵌入图片字节上限。
pub const MAX_WORD_IMAGE_BYTES: usize = 16 * 1024 * 1024;
/// 工作表最多解析列数。
pub const MAX_SHEET_COLUMNS: usize = 100;
/// 工作表最多解析行数（格式化单元格上限与共享 `office` 模型一致）。
const MAX_SHEET_ROWS: usize = 2000;
/// 工作表最多解析合并区域。
pub const MAX_SHEET_MERGES: usize = 2000;

/// 段落对齐方式（OOXML `w:jc`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alignment {
    /// 左对齐。
    #[default]
    Left,
    /// 居中。
    Center,
    /// 右对齐。
    Right,
    /// 两端对齐。
    Justify,
}

impl Alignment {
    /// 解析 OOXML `w:jc` 值；未知值按左对齐。
    #[must_use]
    pub fn from_ooxml(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "center" => Self::Center,
            "right" | "end" => Self::Right,
            "both" | "distribute" | "justify" => Self::Justify,
            _ => Self::Left,
        }
    }
}

/// 解析后的字符样式（run 级）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct RunStyle {
    /// 加粗。
    pub bold: bool,
    /// 斜体。
    pub italic: bool,
    /// 下划线。
    pub underline: bool,
    /// 删除线。
    pub strike: bool,
    /// 字号（半磅；Word `w:sz`）。
    pub size_half_points: Option<u16>,
    /// 文字颜色（`#RRGGBB`）。
    pub color: Option<String>,
    /// 背景高亮/底纹（`#RRGGBB`）。
    pub highlight: Option<String>,
}

/// 单个文本或图片 run。
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// 文本（图片 run 为 alt 文本）。
    pub text: String,
    /// 文本样式。
    pub style: RunStyle,
    /// 嵌入图片 key（指向 [`WordLayout::images`]）。
    pub image: Option<String>,
    /// 图片显示宽度（pt；来自 `wp:extent`）。
    pub image_width_pt: Option<f32>,
    /// 图片显示高度（pt）。
    pub image_height_pt: Option<f32>,
}

/// 版式段落（普通段落或标题）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutParagraph {
    /// 标题级别（0 为正文，1–6 为标题）。
    pub level: u8,
    /// 对齐方式。
    pub align: Alignment,
    /// 左缩进（twips）。
    pub indent_left_twips: u32,
    /// 段前间距（twips）。
    pub space_before_twips: u32,
    /// 段后间距（twips）。
    pub space_after_twips: u32,
    /// 是否为列表项。
    pub list: bool,
    /// 段落内 run。
    pub runs: Vec<Run>,
}

/// Word 单元格纵向合并状态（`w:vMerge`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VMerge {
    /// 不参与纵向合并。
    #[default]
    None,
    /// 合并起点（`w:vMerge w:val="restart"`）。
    Restart,
    /// 被上方合并覆盖的续接单元格（`w:vMerge`）。
    Continue,
}

/// 表格单元格。
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutCell {
    /// 跨列数（`w:gridSpan`）。
    pub span: u8,
    /// 纵向合并状态（`w:vMerge`）。
    pub v_merge: VMerge,
    /// 单元格底纹（`#RRGGBB`）。
    pub shading: Option<String>,
    /// 单元格内段落。
    pub paragraphs: Vec<LayoutParagraph>,
}

impl Default for LayoutCell {
    fn default() -> Self {
        Self {
            span: 1,
            v_merge: VMerge::None,
            shading: None,
            paragraphs: Vec::new(),
        }
    }
}

/// Word 版式块。
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutBlock {
    /// 段落/标题。
    Paragraph(LayoutParagraph),
    /// 表格。
    Table {
        /// 行 → 单元格。
        rows: Vec<Vec<LayoutCell>>,
        /// 列宽（`w:tblGrid` 的 `w:gridCol w:w`，twips，按列顺序）。
        col_widths: Vec<u32>,
    },
}

/// 嵌入图片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordImage {
    /// 图片字节。
    pub bytes: Vec<u8>,
    /// alt 文本。
    pub alt: String,
}

/// Word 版式模型。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordLayout {
    /// 块序列。
    pub blocks: Vec<LayoutBlock>,
    /// 嵌入图片（key → 数据）。
    pub images: BTreeMap<String, WordImage>,
    /// 是否因上限截断。
    pub truncated: bool,
}

/// 工作表合并区域（0 基行列）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeRange {
    /// 起始行。
    pub row: usize,
    /// 起始列。
    pub col: usize,
    /// 跨行数。
    pub row_span: usize,
    /// 跨列数。
    pub col_span: usize,
}

impl MergeRange {
    /// 是否覆盖该单元格。
    #[must_use]
    pub const fn contains(&self, row: usize, col: usize) -> bool {
        row >= self.row
            && row < self.row + self.row_span
            && col >= self.col
            && col < self.col + self.col_span
    }
}

/// 工作表版式。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetLayout {
    /// 列宽（字符数，按列下标）。
    pub col_widths: Vec<f32>,
    /// 合并区域。
    pub merges: Vec<MergeRange>,
    /// 按单元格样式格式化后的显示文本（键 `"row:col"`）；只含带数字/日期格式的数值单元格。
    pub formatted_cells: BTreeMap<String, String>,
}

/// Office 版式集合：Word 与各工作表版式（幻灯片/旧格式为空）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OfficeLayout {
    /// Word 版式。
    pub word: Option<WordLayout>,
    /// 工作表版式（按 workbook 内顺序）。
    pub sheets: Vec<SheetLayout>,
}

#[derive(Clone, Debug, Default)]
#[allow(clippy::struct_excessive_bools)]
struct RawStyle {
    name: Option<String>,
    based_on: Option<String>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    size: Option<u16>,
    color: Option<String>,
    align: Option<Alignment>,
    indent_left: Option<u32>,
    space_before: Option<u32>,
    space_after: Option<u32>,
    heading_level: Option<u8>,
}

#[derive(Clone, Debug, Default)]
#[allow(clippy::struct_excessive_bools)]
struct StyleDef {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    size: Option<u16>,
    color: Option<String>,
    align: Option<Alignment>,
    indent_left: u32,
    space_before: u32,
    space_after: u32,
    heading_level: Option<u8>,
}

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn local_name(name: &[u8]) -> &[u8] {
    name.rsplit(|byte| *byte == b':').next().unwrap_or(name)
}

fn attr(reader: &Reader<&[u8]>, element: &BytesStart<'_>, wanted: &[u8]) -> Option<String> {
    for attribute in element.attributes().flatten() {
        let key = attribute.key.as_ref();
        let local = key.rsplit(|byte| *byte == b':').next().unwrap_or(key);
        if local == wanted
            && let Ok(value) = attribute.decode_and_unescape_value(reader.decoder())
        {
            return Some(value.into_owned());
        }
    }
    None
}

fn attr_u32(reader: &Reader<&[u8]>, element: &BytesStart<'_>, wanted: &[u8]) -> Option<u32> {
    attr(reader, element, wanted)?.trim().parse().ok()
}

fn attr_u16(reader: &Reader<&[u8]>, element: &BytesStart<'_>, wanted: &[u8]) -> Option<u16> {
    attr(reader, element, wanted)?.trim().parse().ok()
}

fn attr_u64(reader: &Reader<&[u8]>, element: &BytesStart<'_>, wanted: &[u8]) -> Option<u64> {
    attr(reader, element, wanted)?.trim().parse().ok()
}

fn flag(reader: &Reader<&[u8]>, element: &BytesStart<'_>) -> bool {
    !matches!(
        attr(reader, element, b"val")
            .map(|value| value.to_ascii_lowercase())
            .as_deref(),
        Some("0" | "false" | "off" | "none")
    )
}

fn normalize_hex(value: &str) -> Option<String> {
    let raw = value.trim().trim_start_matches('#');
    if raw.eq_ignore_ascii_case("auto") || raw.is_empty() {
        return None;
    }
    let raw = raw
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect::<String>();
    if raw.len() < 6 {
        return None;
    }
    Some(format!("#{}", raw[..6].to_ascii_uppercase()))
}

fn highlight_color(name: &str) -> Option<String> {
    let lower = name.trim().to_ascii_lowercase();
    if lower == "none" || lower.is_empty() {
        return None;
    }
    if let Some(hex) = normalize_hex(&lower) {
        return Some(hex);
    }
    Some(
        match lower.as_str() {
            "green" => "#B9F6CA",
            "cyan" => "#B2EBF2",
            "magenta" => "#F8BBD0",
            "blue" => "#BBDEFB",
            "red" => "#FFCDD2",
            "darkblue" => "#90CAF9",
            "darkcyan" => "#80DEEA",
            "darkgreen" => "#A5D6A7",
            "darkmagenta" => "#CE93D8",
            "darkred" => "#EF9A9A",
            "darkyellow" => "#FFE082",
            "lightgray" | "lightgrey" => "#EEEEEE",
            _ => "#FFF2A8",
        }
        .to_string(),
    )
}

fn heading_from_name(name: &str) -> Option<u8> {
    let lower = name.trim().to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    let rest = lower.strip_prefix("heading")?.trim();
    rest.chars()
        .next()
        .and_then(|ch| ch.to_digit(10))
        .and_then(|level| u8::try_from(level).ok())
        .filter(|level| (1..=6).contains(level))
}

#[allow(clippy::too_many_lines)]
fn parse_styles(xml: &[u8]) -> (StyleDef, BTreeMap<String, StyleDef>) {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut raw_default = RawStyle::default();
    let mut raw_styles: BTreeMap<String, RawStyle> = BTreeMap::new();
    let mut current: Option<(String, RawStyle)> = None;
    let mut in_rpr = false;
    let mut in_paragraph_props = false;
    let mut in_rpr_default = false;
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        let is_empty = matches!(&event, Ok(Event::Empty(_)));
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                let name = local_name(element.name().as_ref()).to_vec();
                match name.as_slice() {
                    b"style" => {
                        if !is_empty && let Some(id) = attr(&reader, &element, b"styleId") {
                            current = Some((id, RawStyle::default()));
                        }
                    }
                    b"rPrDefault" => in_rpr_default = !is_empty,
                    b"rPr" => in_rpr = !is_empty,
                    b"pPr" => in_paragraph_props = !is_empty,
                    b"name" => {
                        if let Some((_, style)) = current.as_mut()
                            && let Some(value) = attr(&reader, &element, b"val")
                        {
                            style.name = Some(value);
                        }
                    }
                    b"basedOn" => {
                        if let Some((_, style)) = current.as_mut()
                            && let Some(value) = attr(&reader, &element, b"val")
                        {
                            style.based_on = Some(value);
                        }
                    }
                    _ => {
                        if in_rpr {
                            let target = if in_rpr_default {
                                Some(&mut raw_default)
                            } else {
                                current.as_mut().map(|(_, style)| style)
                            };
                            if let Some(target) = target {
                                match name.as_slice() {
                                    b"b" => target.bold = Some(flag(&reader, &element)),
                                    b"i" => target.italic = Some(flag(&reader, &element)),
                                    b"u" => {
                                        let on =
                                            attr(&reader, &element, b"val").is_none_or(|value| {
                                                !value.eq_ignore_ascii_case("none")
                                            });
                                        target.underline = Some(on);
                                    }
                                    b"strike" | b"dstrike" => {
                                        target.strike = Some(flag(&reader, &element));
                                    }
                                    b"sz" => target.size = attr_u16(&reader, &element, b"val"),
                                    b"color" => {
                                        target.color = attr(&reader, &element, b"val")
                                            .and_then(|value| normalize_hex(&value));
                                    }
                                    _ => {}
                                }
                            }
                        } else if in_paragraph_props && let Some((_, style)) = current.as_mut() {
                            apply_ppr_property(&reader, &element, &name, style);
                        }
                    }
                }
            }
            Ok(Event::End(element)) => match local_name(element.name().as_ref()) {
                b"style" => {
                    if let Some((id, style)) = current.take()
                        && !id.is_empty()
                    {
                        raw_styles.insert(id, style);
                    }
                }
                b"rPr" => in_rpr = false,
                b"pPr" => in_paragraph_props = false,
                b"rPrDefault" => in_rpr_default = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    // 从样式名/id 推导标题级别（Heading1 / Title）。
    for (id, style) in &mut raw_styles {
        if style.heading_level.is_none() {
            style.heading_level = style
                .name
                .as_deref()
                .and_then(heading_from_name)
                .or_else(|| heading_from_name(id));
        }
    }

    let mut resolved: BTreeMap<String, StyleDef> = BTreeMap::new();
    for id in raw_styles.keys() {
        resolve_style(id, &raw_styles, &mut resolved, 0);
    }
    let default = StyleDef {
        bold: raw_default.bold.unwrap_or(false),
        italic: raw_default.italic.unwrap_or(false),
        underline: raw_default.underline.unwrap_or(false),
        strike: raw_default.strike.unwrap_or(false),
        size: raw_default.size,
        color: raw_default.color,
        align: None,
        indent_left: 0,
        space_before: 0,
        space_after: 0,
        heading_level: None,
    };
    (default, resolved)
}

fn apply_ppr_property(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
    name: &[u8],
    style: &mut RawStyle,
) {
    match name {
        b"jc" => {
            style.align = attr(reader, element, b"val").map(|value| Alignment::from_ooxml(&value));
        }
        b"ind" => {
            if let Some(left) =
                attr_u32(reader, element, b"left").or_else(|| attr_u32(reader, element, b"start"))
            {
                style.indent_left = Some(left);
            }
        }
        b"spacing" => {
            if let Some(before) = attr_u32(reader, element, b"before") {
                style.space_before = Some(before);
            }
            if let Some(after) = attr_u32(reader, element, b"after") {
                style.space_after = Some(after);
            }
        }
        b"outlineLvl" => {
            if let Some(level) = attr_u32(reader, element, b"val")
                && level < 6
            {
                style.heading_level = Some(u8::try_from(level + 1).unwrap_or(1));
            }
        }
        _ => {}
    }
}

fn resolve_style(
    id: &str,
    raw: &BTreeMap<String, RawStyle>,
    resolved: &mut BTreeMap<String, StyleDef>,
    depth: usize,
) -> StyleDef {
    if let Some(style) = resolved.get(id) {
        return style.clone();
    }
    let Some(raw_style) = raw.get(id) else {
        return StyleDef::default();
    };
    let mut base = if depth < 8 {
        raw_style
            .based_on
            .as_deref()
            .map(|parent| resolve_style(parent, raw, resolved, depth + 1))
            .unwrap_or_default()
    } else {
        StyleDef::default()
    };
    base.bold = raw_style.bold.unwrap_or(base.bold);
    base.italic = raw_style.italic.unwrap_or(base.italic);
    base.underline = raw_style.underline.unwrap_or(base.underline);
    base.strike = raw_style.strike.unwrap_or(base.strike);
    if raw_style.size.is_some() {
        base.size = raw_style.size;
    }
    if raw_style.color.is_some() {
        base.color.clone_from(&raw_style.color);
    }
    if raw_style.align.is_some() {
        base.align = raw_style.align;
    }
    if let Some(indent) = raw_style.indent_left {
        base.indent_left = indent;
    }
    if let Some(before) = raw_style.space_before {
        base.space_before = before;
    }
    if let Some(after) = raw_style.space_after {
        base.space_after = after;
    }
    if raw_style.heading_level.is_some() {
        base.heading_level = raw_style.heading_level;
    }
    resolved.insert(id.to_string(), base.clone());
    base
}

fn read_entry(archive: &mut Archive<'_>, name: &str) -> Option<Vec<u8>> {
    let mut file = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn parse_rels(xml: &[u8]) -> BTreeMap<String, String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut rels = BTreeMap::new();
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                if local_name(element.name().as_ref()) == b"Relationship" {
                    let id = attr(&reader, &element, b"Id");
                    let target = attr(&reader, &element, b"Target");
                    if let (Some(id), Some(target)) = (id, target) {
                        rels.insert(id, target);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    rels
}

fn resolve_media_path(target: &str) -> String {
    let trimmed = target.trim();
    let without_root = trimmed.trim_start_matches('/');
    if without_root.starts_with("word/") {
        return without_root.to_string();
    }
    if without_root.starts_with("../") {
        return without_root.trim_start_matches("../").to_string();
    }
    format!("word/{without_root}")
}

#[derive(Clone, Debug, Default)]
struct DrawingInfo {
    r_id: Option<String>,
    alt: String,
    width_pt: Option<f32>,
    height_pt: Option<f32>,
}

#[derive(Clone, Debug, Default)]
struct RunFlags {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    size: Option<u16>,
    color: Option<String>,
    highlight: Option<String>,
}

#[derive(Clone, Debug)]
enum RunPart {
    Text(String),
    Image(DrawingInfo),
}

#[derive(Clone, Debug)]
struct PendingRun {
    text: String,
    flags: RunFlags,
    image: Option<DrawingInfo>,
}

#[derive(Clone, Debug, Default)]
struct ParagraphBuild {
    style_id: String,
    align: Option<Alignment>,
    indent_left: Option<u32>,
    space_before: Option<u32>,
    space_after: Option<u32>,
    list: bool,
    outline_level: Option<u8>,
    runs: Vec<PendingRun>,
}

struct DocContext<'a, 'b> {
    default_style: &'a StyleDef,
    styles: &'a BTreeMap<String, StyleDef>,
    rels: &'a BTreeMap<String, String>,
    archive: &'b mut Archive<'a>,
    images: BTreeMap<String, WordImage>,
    truncated: bool,
}

impl DocContext<'_, '_> {
    fn resolve_run_style(&self, style: &StyleDef, flags: &RunFlags) -> RunStyle {
        RunStyle {
            bold: flags.bold.unwrap_or(style.bold || self.default_style.bold),
            italic: flags
                .italic
                .unwrap_or(style.italic || self.default_style.italic),
            underline: flags
                .underline
                .unwrap_or(style.underline || self.default_style.underline),
            strike: flags
                .strike
                .unwrap_or(style.strike || self.default_style.strike),
            size_half_points: flags.size.or(style.size).or(self.default_style.size),
            color: flags
                .color
                .clone()
                .or_else(|| style.color.clone())
                .or_else(|| self.default_style.color.clone()),
            highlight: flags.highlight.clone(),
        }
    }

    fn push_image(&mut self, info: &DrawingInfo) -> Option<Run> {
        let r_id = info.r_id.as_deref()?;
        let target = self.rels.get(r_id)?;
        let path = resolve_media_path(target);
        if self.images.len() >= MAX_WORD_IMAGES {
            self.truncated = true;
            return None;
        }
        let bytes = read_entry(self.archive, &path)?;
        if bytes.is_empty() || bytes.len() > MAX_WORD_IMAGE_BYTES {
            return None;
        }
        let key = format!("img-{}", self.images.len());
        self.images.insert(
            key.clone(),
            WordImage {
                bytes,
                alt: info.alt.clone(),
            },
        );
        Some(Run {
            text: info.alt.clone(),
            style: RunStyle::default(),
            image: Some(key),
            image_width_pt: info.width_pt,
            image_height_pt: info.height_pt,
        })
    }

    fn finalize_paragraph(
        &mut self,
        paragraph: &ParagraphBuild,
        blocks: &mut Vec<LayoutBlock>,
        cell_stack: &mut [LayoutCell],
    ) {
        if paragraph.runs.is_empty() {
            return;
        }
        let style = self
            .styles
            .get(&paragraph.style_id)
            .cloned()
            .unwrap_or_default();
        let mut runs = Vec::with_capacity(paragraph.runs.len());
        for pending in &paragraph.runs {
            if let Some(info) = pending.image.as_ref() {
                if let Some(run) = self.push_image(info) {
                    runs.push(run);
                } else if !info.alt.trim().is_empty() {
                    runs.push(Run {
                        text: format!("[{}]", info.alt.trim()),
                        style: self.resolve_run_style(&style, &pending.flags),
                        image: None,
                        image_width_pt: None,
                        image_height_pt: None,
                    });
                }
                continue;
            }
            if pending.text.is_empty() {
                continue;
            }
            runs.push(Run {
                text: pending.text.clone(),
                style: self.resolve_run_style(&style, &pending.flags),
                image: None,
                image_width_pt: None,
                image_height_pt: None,
            });
        }
        if runs.is_empty() {
            return;
        }
        let layout = LayoutParagraph {
            level: paragraph.outline_level.or(style.heading_level).unwrap_or(0),
            align: paragraph.align.or(style.align).unwrap_or_default(),
            indent_left_twips: paragraph.indent_left.unwrap_or(style.indent_left),
            space_before_twips: paragraph.space_before.unwrap_or(style.space_before),
            space_after_twips: paragraph.space_after.unwrap_or(style.space_after),
            list: paragraph.list,
            runs,
        };
        if let Some(cell) = cell_stack.last_mut() {
            cell.paragraphs.push(layout);
            return;
        }
        if blocks.len() >= MAX_WORD_LAYOUT_BLOCKS {
            self.truncated = true;
            return;
        }
        blocks.push(LayoutBlock::Paragraph(layout));
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::needless_lifetimes,
    clippy::collapsible_if,
    clippy::cast_precision_loss
)]
fn parse_document<'a, 'b>(
    xml: &[u8],
    default_style: &'a StyleDef,
    styles: &'a BTreeMap<String, StyleDef>,
    rels: &'a BTreeMap<String, String>,
    archive: &'b mut Archive<'a>,
) -> (Vec<LayoutBlock>, BTreeMap<String, WordImage>, bool) {
    let mut ctx = DocContext {
        default_style,
        styles,
        rels,
        archive,
        images: BTreeMap::new(),
        truncated: false,
    };
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut blocks: Vec<LayoutBlock> = Vec::new();
    let mut paragraph = ParagraphBuild::default();
    let mut run_parts: Vec<RunPart> = Vec::new();
    let mut text_buf = String::new();
    let mut run_flags = RunFlags::default();
    let mut in_paragraph = false;
    let mut in_run = false;
    let mut in_text = false;
    let mut in_rpr = false;
    let mut in_tcpr = false;
    let mut in_tbl_grid = false;
    let mut drawing: Option<DrawingInfo> = None;
    let mut table_depth = 0_usize;
    let mut current_table: Option<Vec<Vec<LayoutCell>>> = None;
    let mut current_table_widths: Vec<u32> = Vec::new();
    let mut current_row: Vec<LayoutCell> = Vec::new();
    let mut cell_stack: Vec<LayoutCell> = Vec::new();
    let mut buf = Vec::new();

    let flush_text = |text_buf: &mut String, run_parts: &mut Vec<RunPart>| {
        if !text_buf.is_empty() {
            run_parts.push(RunPart::Text(std::mem::take(text_buf)));
        }
    };

    loop {
        let event = reader.read_event_into(&mut buf);
        let is_empty = matches!(&event, Ok(Event::Empty(_)));
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                let name = local_name(element.name().as_ref()).to_vec();
                match name.as_slice() {
                    b"p" => {
                        if !is_empty && !in_paragraph {
                            paragraph = ParagraphBuild::default();
                            in_paragraph = true;
                        }
                    }
                    b"pStyle" if in_paragraph && !in_run => {
                        if let Some(value) = attr(&reader, &element, b"val") {
                            paragraph.style_id = value;
                        }
                    }
                    b"jc" if in_paragraph && !in_run && !in_rpr => {
                        paragraph.align = attr(&reader, &element, b"val")
                            .map(|value| Alignment::from_ooxml(&value));
                    }
                    b"ind" if in_paragraph && !in_run && !in_rpr => {
                        paragraph.indent_left = attr_u32(&reader, &element, b"left")
                            .or_else(|| attr_u32(&reader, &element, b"start"));
                    }
                    b"spacing" if in_paragraph && !in_run && !in_rpr => {
                        if let Some(before) = attr_u32(&reader, &element, b"before") {
                            paragraph.space_before = Some(before);
                        }
                        if let Some(after) = attr_u32(&reader, &element, b"after") {
                            paragraph.space_after = Some(after);
                        }
                    }
                    b"numPr" if in_paragraph => paragraph.list = true,
                    b"outlineLvl" if in_paragraph => {
                        if let Some(level) = attr_u32(&reader, &element, b"val")
                            && level < 6
                        {
                            paragraph.outline_level = Some(u8::try_from(level + 1).unwrap_or(1));
                        }
                    }
                    b"r" => {
                        if !is_empty {
                            in_run = true;
                            run_flags = RunFlags::default();
                        }
                    }
                    b"rPr" if in_run => {
                        if !is_empty {
                            in_rpr = true;
                            run_flags = RunFlags::default();
                        }
                    }
                    b"t" if in_run => in_text = true,
                    b"br" if in_run => text_buf.push('\n'),
                    b"tab" if in_run => text_buf.push('\t'),
                    b"b" if in_run && in_rpr => {
                        run_flags.bold = Some(flag(&reader, &element));
                    }
                    b"i" if in_run && in_rpr => {
                        run_flags.italic = Some(flag(&reader, &element));
                    }
                    b"u" if in_run && in_rpr => {
                        let on = attr(&reader, &element, b"val")
                            .is_none_or(|value| !value.eq_ignore_ascii_case("none"));
                        run_flags.underline = Some(on);
                    }
                    b"strike" | b"dstrike" if in_run && in_rpr => {
                        run_flags.strike = Some(flag(&reader, &element));
                    }
                    b"sz" if in_run && in_rpr => {
                        run_flags.size = attr_u16(&reader, &element, b"val");
                    }
                    b"color" if in_run && in_rpr => {
                        run_flags.color =
                            attr(&reader, &element, b"val").and_then(|value| normalize_hex(&value));
                    }
                    b"highlight" if in_run && in_rpr => {
                        run_flags.highlight = attr(&reader, &element, b"val")
                            .and_then(|value| highlight_color(&value));
                    }
                    b"shd" if in_run && in_rpr => {
                        if let Some(fill) = attr(&reader, &element, b"fill")
                            && let Some(hex) = normalize_hex(&fill)
                            && hex != "#FFFFFF"
                        {
                            run_flags.highlight = Some(hex);
                        }
                    }
                    b"drawing" | b"pict" if in_run && !is_empty => {
                        drawing = Some(DrawingInfo::default());
                    }
                    b"extent" if drawing.is_some() => {
                        if let Some(info) = drawing.as_mut() {
                            info.width_pt = attr_u64(&reader, &element, b"cx")
                                .map(|emu| (emu as f32) / 12_700.0);
                            info.height_pt = attr_u64(&reader, &element, b"cy")
                                .map(|emu| (emu as f32) / 12_700.0);
                        }
                    }
                    b"docPr" if drawing.is_some() => {
                        if let Some(info) = drawing.as_mut() {
                            info.alt = attr(&reader, &element, b"descr")
                                .or_else(|| attr(&reader, &element, b"name"))
                                .unwrap_or_default();
                        }
                    }
                    b"blip" if drawing.is_some() => {
                        if let Some(info) = drawing.as_mut() {
                            info.r_id = attr(&reader, &element, b"embed")
                                .or_else(|| attr(&reader, &element, b"link"));
                        }
                    }
                    b"imagedata" if drawing.is_some() => {
                        if let Some(info) = drawing.as_mut() {
                            info.r_id = attr(&reader, &element, b"id")
                                .or_else(|| attr(&reader, &element, b"embed"));
                        }
                    }
                    b"tbl" if !is_empty && table_depth == 0 => {
                        table_depth = 1;
                        current_table = Some(Vec::new());
                        current_table_widths.clear();
                    }
                    b"tbl" if !is_empty => table_depth += 1,
                    b"tblGrid" if !is_empty && table_depth == 1 => in_tbl_grid = true,
                    b"gridCol" if in_tbl_grid && table_depth == 1 => {
                        if let Some(width) = attr_u32(&reader, &element, b"w")
                            && current_table_widths.len() < 64
                        {
                            current_table_widths.push(width.clamp(1, 20_000));
                        }
                    }
                    b"tr" if !is_empty && table_depth == 1 => current_row.clear(),
                    b"tc" if !is_empty && table_depth >= 1 => {
                        cell_stack.push(LayoutCell::default());
                    }
                    b"tcPr" if !is_empty && !cell_stack.is_empty() => {
                        in_tcpr = true;
                        if let Some(cell) = cell_stack.last_mut() {
                            cell.span = 1;
                            cell.v_merge = VMerge::None;
                            cell.shading = None;
                        }
                    }
                    b"gridSpan" if in_tcpr => {
                        if let Some(cell) = cell_stack.last_mut()
                            && let Some(span) = attr_u32(&reader, &element, b"val")
                        {
                            cell.span = u8::try_from(span.clamp(1, 32)).unwrap_or(1);
                        }
                    }
                    b"vMerge" if in_tcpr => {
                        if let Some(cell) = cell_stack.last_mut() {
                            cell.v_merge = match attr(&reader, &element, b"val") {
                                Some(value) if value.trim().eq_ignore_ascii_case("restart") => {
                                    VMerge::Restart
                                }
                                _ => VMerge::Continue,
                            };
                        }
                    }
                    b"shd" if in_tcpr => {
                        if let Some(cell) = cell_stack.last_mut() {
                            cell.shading = attr(&reader, &element, b"fill")
                                .and_then(|value| normalize_hex(&value));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(element)) => match local_name(element.name().as_ref()) {
                b"t" => in_text = false,
                b"rPr" => in_rpr = false,
                b"tcPr" => in_tcpr = false,
                b"tblGrid" => in_tbl_grid = false,
                b"drawing" | b"pict" => {
                    if let Some(info) = drawing.take() {
                        if info.r_id.is_some() {
                            flush_text(&mut text_buf, &mut run_parts);
                            run_parts.push(RunPart::Image(info));
                        }
                    }
                }
                b"r" => {
                    if in_run {
                        flush_text(&mut text_buf, &mut run_parts);
                        for part in std::mem::take(&mut run_parts) {
                            match part {
                                RunPart::Text(text) => paragraph.runs.push(PendingRun {
                                    text,
                                    flags: run_flags.clone(),
                                    image: None,
                                }),
                                RunPart::Image(info) => paragraph.runs.push(PendingRun {
                                    text: String::new(),
                                    flags: RunFlags::default(),
                                    image: Some(info),
                                }),
                            }
                        }
                        in_run = false;
                        in_rpr = false;
                        in_text = false;
                    }
                }
                b"p" => {
                    if in_paragraph {
                        ctx.finalize_paragraph(&paragraph, &mut blocks, &mut cell_stack);
                        in_paragraph = false;
                        paragraph = ParagraphBuild::default();
                    }
                }
                b"tc" => {
                    if table_depth >= 1
                        && let Some(cell) = cell_stack.pop()
                    {
                        if table_depth == 1 {
                            current_row.push(cell);
                        }
                    }
                }
                b"tr" => {
                    if table_depth == 1
                        && !current_row.is_empty()
                        && let Some(table) = current_table.as_mut()
                    {
                        table.push(std::mem::take(&mut current_row));
                    }
                }
                b"tbl" => {
                    if table_depth == 1 {
                        if let Some(table) = current_table.take()
                            && !table.is_empty()
                        {
                            if blocks.len() >= MAX_WORD_LAYOUT_BLOCKS {
                                ctx.truncated = true;
                            } else {
                                blocks.push(LayoutBlock::Table {
                                    rows: table,
                                    col_widths: std::mem::take(&mut current_table_widths),
                                });
                            }
                        }
                    }
                    table_depth = table_depth.saturating_sub(1);
                }
                _ => {}
            },
            Ok(Event::Text(text)) => {
                if in_text
                    && in_run
                    && let Ok(decoded) = text.decode()
                    && let Ok(unescaped) = quick_xml::escape::unescape(&decoded)
                {
                    text_buf.push_str(&unescaped);
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if in_text
                    && in_run
                    && let Ok(name) = reference.decode()
                {
                    text_buf.push_str(&resolve_xml_reference(&name));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    (blocks, ctx.images, ctx.truncated)
}

fn resolve_xml_reference(name: &str) -> String {
    if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        return u32::from_str_radix(hex, 16)
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| format!("&{name};"), String::from);
    }
    if let Some(decimal) = name.strip_prefix('#') {
        return decimal
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| format!("&{name};"), String::from);
    }
    quick_xml::escape::resolve_predefined_entity(name)
        .map_or_else(|| format!("&{name};"), ToString::to_string)
}

fn parse_docx_layout(bytes: &[u8]) -> Option<WordLayout> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).ok()?;
    let document = read_entry(&mut archive, "word/document.xml")?;
    let (default_style, styles) = read_entry(&mut archive, "word/styles.xml").map_or_else(
        || (StyleDef::default(), BTreeMap::new()),
        |xml| parse_styles(&xml),
    );
    let rels = read_entry(&mut archive, "word/_rels/document.xml.rels")
        .map(|xml| parse_rels(&xml))
        .unwrap_or_default();
    let (blocks, images, truncated) =
        parse_document(&document, &default_style, &styles, &rels, &mut archive);
    Some(WordLayout {
        blocks,
        images,
        truncated,
    })
}

fn parse_cell_ref(reference: &str) -> Option<(usize, usize)> {
    let letters: String = reference
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    let digits: String = reference
        .chars()
        .skip(letters.len())
        .take_while(char::is_ascii_digit)
        .collect();
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    let mut col = 0_usize;
    for ch in letters.chars() {
        col = col * 26 + (ch.to_ascii_uppercase() as u8 - b'A' + 1) as usize;
    }
    let row = digits.parse::<usize>().ok()?;
    Some((row.saturating_sub(1), col.saturating_sub(1)))
}

fn parse_merge_range(reference: &str) -> Option<MergeRange> {
    let (start, end) = reference.split_once(':').unwrap_or((reference, reference));
    let (start_row, start_col) = parse_cell_ref(start)?;
    let (end_row, end_col) = parse_cell_ref(end)?;
    if end_row < start_row || end_col < start_col {
        return None;
    }
    Some(MergeRange {
        row: start_row,
        col: start_col,
        row_span: end_row - start_row + 1,
        col_span: end_col - start_col + 1,
    })
}

/// 工作表 cellXfs 数字格式（索引 → 格式代码；None 为 General/文本）。
#[derive(Debug, Default)]
struct SheetStyles {
    xf_formats: Vec<Option<String>>,
}

impl SheetStyles {
    fn format_for(&self, style: usize) -> Option<&str> {
        self.xf_formats.get(style).and_then(Option::as_deref)
    }
}

fn builtin_sheet_format(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        14 => "m/d/yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        _ => return None,
    })
}

fn parse_sheet_styles(xml: &[u8]) -> SheetStyles {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut custom: BTreeMap<u32, String> = BTreeMap::new();
    let mut formats: Vec<Option<String>> = Vec::new();
    let mut in_num_fmts = false;
    let mut in_cell_xfs = false;
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                match local_name(element.name().as_ref()) {
                    b"numFmts" => in_num_fmts = true,
                    b"cellXfs" => in_cell_xfs = true,
                    b"numFmt" if in_num_fmts => {
                        if let (Some(id), Some(code)) = (
                            attr_u32(&reader, &element, b"numFmtId"),
                            attr(&reader, &element, b"formatCode"),
                        ) {
                            custom.insert(id, code);
                        }
                    }
                    b"xf" if in_cell_xfs => {
                        let id = attr_u32(&reader, &element, b"numFmtId").unwrap_or(0);
                        let code = custom
                            .get(&id)
                            .cloned()
                            .or_else(|| builtin_sheet_format(id).map(str::to_owned));
                        let usable = code.as_deref().is_some_and(|value| {
                            let trimmed = value.trim();
                            !trimmed.is_empty()
                                && !trimmed.eq_ignore_ascii_case("general")
                                && trimmed != "@"
                        });
                        formats.push(if usable { code } else { None });
                    }
                    _ => {}
                }
            }
            Ok(Event::End(element)) => match local_name(element.name().as_ref()) {
                b"numFmts" => in_num_fmts = false,
                b"cellXfs" => in_cell_xfs = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    SheetStyles {
        xf_formats: formats,
    }
}

/// 去掉格式代码里的引号文本之外的方括号条件块（`[Red]` 等），保留引号中的字面量。
fn strip_format_conditions(code: &str) -> String {
    let mut out = String::new();
    let mut in_quote = false;
    let mut in_bracket = false;
    let mut chars = code.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote {
            if ch == '[' {
                in_bracket = true;
                continue;
            }
            if ch == ']' {
                in_bracket = false;
                continue;
            }
        }
        if in_bracket {
            continue;
        }
        out.push(ch);
    }
    out
}

fn is_date_format(code: &str) -> bool {
    let clean = strip_format_conditions(code).to_ascii_lowercase();
    clean.chars().any(|ch| matches!(ch, 'y' | 'd' | 'h' | 's'))
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year, month, day)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn format_excel_date(value: f64, code: &str) -> String {
    let clean = strip_format_conditions(code).to_ascii_lowercase();
    let has_date = clean.contains('y') || clean.contains('d');
    let has_time = clean.contains('h') || clean.contains('s');
    let days = value.floor() as i64;
    let fraction = value - value.floor();
    let total_seconds = (fraction * 86_400.0).round() as i64;
    let hours = (total_seconds / 3600).rem_euclid(24);
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    let (year, month, day) = civil_from_days(days - 25_569);
    let show_seconds = clean.contains('s');
    if has_date {
        let date = if clean.contains('y') {
            format!("{year:04}-{month:02}-{day:02}")
        } else {
            format!("{month:02}-{day:02}")
        };
        if has_time {
            if show_seconds {
                format!("{date} {hours:02}:{minutes:02}:{seconds:02}")
            } else {
                format!("{date} {hours:02}:{minutes:02}")
            }
        } else {
            date
        }
    } else if has_time {
        if show_seconds {
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        } else {
            format!("{hours:02}:{minutes:02}")
        }
    } else {
        value.to_string()
    }
}

fn group_thousands(text: &str) -> String {
    let (sign, rest) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let (int_part, frac) = rest
        .split_once('.')
        .map_or((rest, None), |(int, frac)| (int, Some(frac)));
    let mut reversed = String::new();
    for (index, ch) in int_part.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            reversed.push(',');
        }
        reversed.push(ch);
    }
    let grouped: String = reversed.chars().rev().collect();
    match frac {
        Some(frac) => format!("{sign}{grouped}.{frac}"),
        None => format!("{sign}{grouped}"),
    }
}

#[allow(clippy::cast_precision_loss)]
fn format_sheet_value(value: f64, code: &str) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let code = code.split(';').next().unwrap_or(code);
    if is_date_format(code) {
        return Some(format_excel_date(value, code));
    }
    let clean = strip_format_conditions(code);
    let first = clean.find(|ch| matches!(ch, '0' | '#' | '?'))?;
    let last = clean
        .rfind(|ch| matches!(ch, '0' | '#' | '?'))
        .unwrap_or(first);
    let prefix = clean[..first].to_string();
    let suffix = clean[last + 1..].to_string();
    let numeric = &clean[first..=last];
    let percent = code.contains('%');
    let thousand = numeric.contains(',');
    let lower = numeric.to_ascii_lowercase();
    let scientific = lower.contains("e+") || lower.contains("e-");
    let decimals = numeric
        .split_once('.')
        .map_or(0, |(_, frac)| {
            frac.chars()
                .take_while(|ch| matches!(ch, '0' | '#' | '?'))
                .count()
        })
        .min(8);
    let scaled = if percent { value * 100.0 } else { value };
    let body = if scientific {
        format!("{scaled:.decimals$E}")
    } else {
        let plain = format!("{scaled:.decimals$}");
        if thousand {
            group_thousands(&plain)
        } else {
            plain
        }
    };
    let suffix = if percent && !suffix.contains('%') {
        format!("{suffix}%")
    } else {
        suffix
    };
    Some(format!("{prefix}{body}{suffix}"))
}

struct PendingCell {
    row: usize,
    col: usize,
    style: usize,
    value: String,
}

#[allow(clippy::needless_range_loop, clippy::cast_possible_truncation)]
fn parse_sheet_layout(xml: &[u8], styles: &SheetStyles) -> SheetLayout {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut layout = SheetLayout::default();
    let mut in_cols = false;
    let mut in_merges = false;
    let mut in_value = false;
    let mut cell: Option<PendingCell> = None;
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        let is_empty = matches!(&event, Ok(Event::Empty(_)));
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                match local_name(element.name().as_ref()) {
                    b"cols" => in_cols = true,
                    b"mergeCells" => in_merges = true,
                    b"col" if in_cols => {
                        let min = attr_u32(&reader, &element, b"min").unwrap_or(1) as usize;
                        let max = attr_u32(&reader, &element, b"max")
                            .unwrap_or_else(|| u32::try_from(min).unwrap_or(u32::MAX))
                            as usize;
                        let width = attr(&reader, &element, b"width")
                            .and_then(|value| value.trim().parse::<f32>().ok());
                        if let Some(width) = width {
                            let max = max.min(MAX_SHEET_COLUMNS);
                            if min >= 1 && min <= max {
                                if layout.col_widths.len() < max {
                                    layout.col_widths.resize(max, 8.43);
                                }
                                for column in (min - 1)..max {
                                    layout.col_widths[column] = width.clamp(1.0, 80.0);
                                }
                            }
                        }
                    }
                    b"mergeCell" if in_merges => {
                        if layout.merges.len() < MAX_SHEET_MERGES
                            && let Some(reference) = attr(&reader, &element, b"ref")
                            && let Some(range) = parse_merge_range(&reference)
                        {
                            layout.merges.push(range);
                        }
                    }
                    b"c" if !is_empty => {
                        let reference = attr(&reader, &element, b"r");
                        let style = attr_u32(&reader, &element, b"s").unwrap_or(0) as usize;
                        let numeric = attr(&reader, &element, b"t")
                            .is_none_or(|kind| kind.eq_ignore_ascii_case("n"));
                        cell = if numeric
                            && styles.format_for(style).is_some()
                            && let Some((row, col)) = reference.as_deref().and_then(parse_cell_ref)
                            && row < MAX_SHEET_ROWS
                            && col < MAX_SHEET_COLUMNS
                        {
                            Some(PendingCell {
                                row,
                                col,
                                style,
                                value: String::new(),
                            })
                        } else {
                            None
                        };
                    }
                    b"v" if !is_empty && cell.is_some() => in_value = true,
                    _ => {}
                }
            }
            Ok(Event::End(element)) => match local_name(element.name().as_ref()) {
                b"cols" => in_cols = false,
                b"mergeCells" => in_merges = false,
                b"v" => in_value = false,
                b"c" => {
                    if let Some(current) = cell.take()
                        && let Some(code) = styles.format_for(current.style)
                        && let Ok(number) = current.value.trim().parse::<f64>()
                        && let Some(formatted) = format_sheet_value(number, code)
                    {
                        layout
                            .formatted_cells
                            .insert(format!("{}:{}", current.row, current.col), formatted);
                    }
                }
                _ => {}
            },
            Ok(Event::Text(text)) => {
                if in_value
                    && let Some(current) = cell.as_mut()
                    && let Ok(decoded) = text.decode()
                {
                    current.value.push_str(&decoded);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    layout
}

fn workbook_sheet_paths(archive: &mut Archive<'_>) -> Vec<String> {
    let Some(workbook) = read_entry(archive, "xl/workbook.xml") else {
        return Vec::new();
    };
    let rels = read_entry(archive, "xl/_rels/workbook.xml.rels")
        .map(|xml| parse_rels(&xml))
        .unwrap_or_default();
    let mut reader = Reader::from_reader(workbook.as_slice());
    reader.config_mut().trim_text(true);
    let mut paths = Vec::new();
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                if local_name(element.name().as_ref()) == b"sheet"
                    && let Some(r_id) = attr(&reader, &element, b"id")
                    && let Some(target) = rels.get(&r_id)
                {
                    let trimmed = target.trim().trim_start_matches('/');
                    let path = if trimmed.starts_with("xl/") {
                        trimmed.to_string()
                    } else {
                        format!("xl/{trimmed}")
                    };
                    paths.push(path);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    paths
}

fn parse_sheet_layouts(bytes: &[u8]) -> Vec<SheetLayout> {
    let Ok(mut archive) = ZipArchive::new(Cursor::new(bytes)) else {
        return Vec::new();
    };
    let styles = read_entry(&mut archive, "xl/styles.xml")
        .map(|xml| parse_sheet_styles(&xml))
        .unwrap_or_default();
    let paths = workbook_sheet_paths(&mut archive);
    paths
        .iter()
        .map(|path| {
            read_entry(&mut archive, path)
                .map(|xml| parse_sheet_layout(&xml, &styles))
                .unwrap_or_default()
        })
        .collect()
}

/// 解析 Office 文档版式；非 Word/工作表或解析失败返回 `None`（UI 回退只读文本模型）。
#[must_use]
pub fn parse_office_layout(bytes: &[u8], extension: &str) -> Option<OfficeLayout> {
    let lower = extension.to_ascii_lowercase();
    match lower.as_str() {
        "docx" | "docm" => Some(OfficeLayout {
            word: parse_docx_layout(bytes),
            sheets: Vec::new(),
        }),
        "xlsx" | "xlsm" => Some(OfficeLayout {
            word: None,
            sheets: parse_sheet_layouts(bytes),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use zip::write::SimpleFileOptions;

    fn zip_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        for (name, content) in files {
            writer.start_file(*name, options).expect("start zip entry");
            writer.write_all(content).expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    fn docx_layout_fixture() -> Vec<u8> {
        let styles = r#"<?xml version="1.0"?>
<w:styles xmlns:w="w">
  <w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:rPr><w:b/><w:color w:val="1F4E79"/><w:sz w:val="32"/></w:rPr>
  </w:style>
</w:styles>"#;
        let rels = r#"<?xml version="1.0"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId5" Type="image" Target="media/pic.png"/>
</Relationships>"#;
        let document = r#"<?xml version="1.0"?>
<w:document xmlns:w="w" xmlns:r="r" xmlns:wp="wp" xmlns:a="a">
  <w:body>
    <w:p><w:pPr><w:pStyle w:val="Heading1"/><w:jc w:val="center"/></w:pPr><w:r><w:t>标题</w:t></w:r></w:p>
    <w:p><w:pPr><w:ind w:left="360"/><w:spacing w:before="120" w:after="60"/></w:pPr>
      <w:r><w:rPr><w:b/><w:sz w:val="28"/><w:color w:val="C00000"/></w:rPr><w:t>粗体</w:t></w:r>
      <w:r><w:t xml:space="preserve"> 普通</w:t></w:r>
    </w:p>
    <w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:drawing><wp:extent cx="1270000" cy="635000"/><wp:docPr descr="示意图"/><a:blip r:embed="rId5"/></w:drawing></w:r></w:p>
    <w:tbl><w:tblGrid><w:gridCol w:w="2400"/><w:gridCol w:w="1200"/></w:tblGrid><w:tr>
      <w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vMerge w:val="restart"/><w:shd w:fill="DDEBF7"/></w:tcPr><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc>
      <w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc>
    </w:tr><w:tr>
      <w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc>
      <w:tc><w:p><w:r><w:t>D</w:t></w:r></w:p></w:tc>
    </w:tr></w:tbl>
  </w:body>
</w:document>"#;
        zip_bytes(&[
            ("word/document.xml", document.as_bytes()),
            ("word/styles.xml", styles.as_bytes()),
            ("word/_rels/document.xml.rels", rels.as_bytes()),
            ("word/media/pic.png", b"PNGDATA"),
        ])
    }

    #[test]
    fn docx_layout_captures_styles_alignment_tables_and_images() {
        let bytes = docx_layout_fixture();
        let layout = parse_office_layout(&bytes, "docx").expect("layout");
        let word = layout.word.expect("word layout");
        assert_eq!(word.blocks.len(), 4, "{:?}", word.blocks);
        let LayoutBlock::Paragraph(heading) = &word.blocks[0] else {
            panic!("heading");
        };
        assert_eq!(heading.level, 1);
        assert_eq!(heading.align, Alignment::Center);
        assert_eq!(heading.runs[0].style.size_half_points, Some(32));
        assert!(heading.runs[0].style.bold);
        assert_eq!(heading.runs[0].style.color.as_deref(), Some("#1F4E79"));

        let LayoutBlock::Paragraph(body) = &word.blocks[1] else {
            panic!("body");
        };
        assert_eq!(body.indent_left_twips, 360);
        assert_eq!(body.space_before_twips, 120);
        assert_eq!(body.space_after_twips, 60);
        assert_eq!(body.runs.len(), 2);
        assert!(body.runs[0].style.bold);
        assert_eq!(body.runs[0].style.size_half_points, Some(28));
        assert_eq!(body.runs[0].style.color.as_deref(), Some("#C00000"));
        assert!(!body.runs[1].style.bold);
        assert_eq!(body.runs[1].style.size_half_points, Some(22));

        let LayoutBlock::Paragraph(image_para) = &word.blocks[2] else {
            panic!("image paragraph");
        };
        assert_eq!(image_para.align, Alignment::Right);
        let image_run = &image_para.runs[0];
        let key = image_run.image.as_deref().expect("image run");
        assert_eq!(word.images[key].bytes, b"PNGDATA");
        assert_eq!(word.images[key].alt, "示意图");
        assert_eq!(image_run.image_width_pt, Some(100.0));

        let LayoutBlock::Table { rows, col_widths } = &word.blocks[3] else {
            panic!("table");
        };
        assert_eq!(col_widths, &vec![2400, 1200]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2);
        assert_eq!(rows[0][0].span, 2);
        assert_eq!(rows[0][0].v_merge, VMerge::Restart);
        assert_eq!(rows[0][0].shading.as_deref(), Some("#DDEBF7"));
        assert_eq!(rows[0][0].paragraphs[0].runs[0].text, "A".to_string());
        assert_eq!(rows[1][0].v_merge, VMerge::Continue);
        assert_eq!(rows[1][1].v_merge, VMerge::None);
    }

    #[test]
    fn xlsx_sheet_layout_reads_column_widths_and_merges() {
        let workbook = r#"<?xml version="1.0"?>
<workbook xmlns="x" xmlns:r="r"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
        let rels = r#"<?xml version="1.0"?>
<Relationships><Relationship Id="rId1" Type="ws" Target="worksheets/sheet1.xml"/></Relationships>"#;
        let styles = r#"<?xml version="1.0"?>
<styleSheet xmlns="x"><numFmts count="2"><numFmt numFmtId="164" formatCode="0.00%"/><numFmt numFmtId="165" formatCode="yyyy-mm-dd"/></numFmts><cellXfs count="4"><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="4"/></cellXfs></styleSheet>"#;
        let sheet = r#"<?xml version="1.0"?>
<worksheet xmlns="x"><cols><col min="1" max="2" width="18.5"/><col min="3" max="3" width="6"/></cols>
<mergeCells count="2"><mergeCell ref="A1:C1"/><mergeCell ref="B2:B4"/></mergeCells><sheetData><row r="1">
<c r="A1" s="1"><v>0.256</v></c><c r="B1" s="2"><v>45292</v></c><c r="C1" s="3"><v>12345.6</v></c><c r="D1" s="0"><v>5</v></c>
</row></sheetData></worksheet>"#;
        let bytes = zip_bytes(&[
            ("xl/workbook.xml", workbook.as_bytes()),
            ("xl/_rels/workbook.xml.rels", rels.as_bytes()),
            ("xl/styles.xml", styles.as_bytes()),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        ]);
        let layout = parse_office_layout(&bytes, "xlsx").expect("layout");
        assert!(layout.word.is_none());
        assert_eq!(layout.sheets.len(), 1);
        let sheet = &layout.sheets[0];
        assert_eq!(sheet.col_widths, vec![18.5, 18.5, 6.0]);
        assert_eq!(
            sheet.formatted_cells.get("0:0").map(String::as_str),
            Some("25.60%")
        );
        assert_eq!(
            sheet.formatted_cells.get("0:1").map(String::as_str),
            Some("2024-01-01")
        );
        assert_eq!(
            sheet.formatted_cells.get("0:2").map(String::as_str),
            Some("12,345.60")
        );
        assert!(!sheet.formatted_cells.contains_key("0:3"));
        assert_eq!(
            sheet.merges,
            vec![
                MergeRange {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 3,
                },
                MergeRange {
                    row: 1,
                    col: 1,
                    row_span: 3,
                    col_span: 1,
                },
            ]
        );
        assert!(sheet.merges.iter().any(|range| range.contains(0, 2)));
        assert!(sheet.merges.iter().any(|range| range.contains(3, 1)));
        assert!(!sheet.merges.iter().any(|range| range.contains(1, 0)));
    }

    #[test]
    fn invalid_or_unsupported_office_returns_none_or_empty() {
        assert!(parse_office_layout(b"not a zip", "docx").is_some_and(|l| l.word.is_none()));
        assert!(parse_office_layout(b"x", "pptx").is_none());
        assert!(parse_office_layout(b"x", "doc").is_none());
    }
}
