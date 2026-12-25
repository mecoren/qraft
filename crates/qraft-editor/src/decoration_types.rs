//! 富文本装饰类型与实例模型。
//!
//! 对应 rscode `editor/decoration_types.rs`（Apache-2.0）：扩展注册的装饰类型
//! （`IDecorationRenderOptions` 的 light/dark 覆盖）、CSS 声明解析与级联、
//! `before` / `after` 内容盒布局、装饰实例的 1 基坐标解析与编辑跟踪。
//! workbench 的 `OpenEditor` 集成方法不在此处，由组件层负责。

use std::borrow::Cow;
use std::cell::Cell;
use std::ops::Range;

use icu_segmenter::GraphemeClusterSegmenter;
use serde_json::Value;

use crate::folding::tracked;
use crate::selection::Position;
use crate::word_wrap::is_full_width_character;

thread_local! {
    /// 字体实测前 emoji 按 2 列宽计算，且不小于 2，避免没有 emoji 字体的系统改变网格。
    static EMOJI_COLUMNS: Cell<f32> = const { Cell::new(2.0) };
    static FULL_WIDTH_COLUMNS: Cell<f32> = const { Cell::new(2.0) };
}

/// 当前 emoji 列宽。
#[must_use]
pub fn emoji_columns() -> f32 {
    EMOJI_COLUMNS.get()
}

/// 设置 emoji 列宽（不小于 2）。
pub fn set_emoji_columns(columns: f32) {
    EMOJI_COLUMNS.set(columns.max(2.0));
}

/// 当前全角字符列宽。
#[must_use]
pub fn full_width_columns() -> f32 {
    FULL_WIDTH_COLUMNS.get()
}

/// 设置全角字符列宽。
pub fn set_full_width_columns(columns: f32) {
    FULL_WIDTH_COLUMNS.set(columns);
}

/// 扩展给出的 CSS 值：字符串或 `ThemeColor` id。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CssValue {
    Css(String),
    Theme(String),
}

impl CssValue {
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::String(css) => Some(Self::Css(css.clone())),
            Value::Object(theme) => theme
                .get("id")
                .and_then(Value::as_str)
                .map(|id| Self::Theme(id.to_string())),
            _ => None,
        }
    }

    fn css(&self) -> Option<&str> {
        match self {
            Self::Css(css) => Some(css),
            Self::Theme(_) => None,
        }
    }
}

/// 注册的装饰类型：每种主题对应的渲染选项与 `rangeBehavior` 决定的跟踪方式。
#[derive(Clone, Debug, PartialEq)]
pub struct DecorationType {
    light: DecorationStyle,
    dark: DecorationStyle,
    unthemed_rule: DecorationStyle,
    light_rule: DecorationStyle,
    dark_rule: DecorationStyle,
    pub stickiness: Stickiness,
    /// 两个类型的规则相同时，先注册（`order` 较小）的胜出。
    pub order: usize,
}

impl DecorationType {
    /// 从类型选项（`IDecorationRenderOptions`）解析。
    #[must_use]
    pub fn new(options: &Value, order: usize) -> Self {
        let stickiness = Stickiness::from_range_behavior(&options["rangeBehavior"]);
        Self {
            light: DecorationStyle::from_options(options, false),
            dark: DecorationStyle::from_options(options, true),
            unthemed_rule: DecorationStyle::from_rule(options),
            light_rule: DecorationStyle::from_rule(&options["light"]),
            dark_rule: DecorationStyle::from_rule(&options["dark"]),
            stickiness,
            order,
        }
    }

    /// 不带主题的规则与当前主题类型的规则，分开返回。
    #[must_use]
    pub fn rules(&self, dark: bool) -> (&DecorationStyle, &DecorationStyle) {
        (
            &self.unthemed_rule,
            if dark {
                &self.dark_rule
            } else {
                &self.light_rule
            },
        )
    }

    /// 当前主题类型的合并样式。
    #[must_use]
    pub fn style(&self, dark: bool) -> &DecorationStyle {
        if dark { &self.dark } else { &self.light }
    }
}

/// `TrackedRangeStickiness`（`DecorationRangeBehavior` 一一对应）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stickiness {
    #[default]
    AlwaysGrowsWhenTypingAtEdges,
    NeverGrowsWhenTypingAtEdges,
    GrowsOnlyWhenTypingBefore,
    GrowsOnlyWhenTypingAfter,
}

impl Stickiness {
    fn from_range_behavior(value: &Value) -> Self {
        match value.as_u64() {
            Some(1) => Self::NeverGrowsWhenTypingAtEdges,
            Some(2) => Self::GrowsOnlyWhenTypingBefore,
            Some(3) => Self::GrowsOnlyWhenTypingAfter,
            _ => Self::AlwaysGrowsWhenTypingAtEdges,
        }
    }

    /// intervalTree.ts `nodeAcceptEdit`：起止是否贴向前一个字符。
    fn sticks_to_previous(self) -> (bool, bool) {
        match self {
            Self::AlwaysGrowsWhenTypingAtEdges => (true, false),
            Self::NeverGrowsWhenTypingAtEdges => (false, true),
            Self::GrowsOnlyWhenTypingBefore => (true, true),
            Self::GrowsOnlyWhenTypingAfter => (false, false),
        }
    }
}

/// `before` / `after` 的一条 CSS 声明。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub property: &'static str,
    pub value: CssValue,
    pub important: bool,
}

/// `ContentStyle` 会读取的属性集合；其余属性在解析时丢弃。
const CONTENT_PROPERTIES: &[&str] = &[
    "content",
    "color",
    "background-color",
    "background",
    "border-radius",
    "box-sizing",
    "display",
    "font-style",
    "font-weight",
    "font-size",
    "font-family",
    "text-decoration",
    "opacity",
    "margin",
    "padding",
    "width",
    "height",
    "white-space",
    "box-shadow",
    "border",
    "border-color",
    "border-style",
    "border-width",
    "border-top",
    "border-top-color",
    "border-top-style",
    "border-top-width",
    "border-right",
    "border-right-color",
    "border-right-style",
    "border-right-width",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-style",
    "border-bottom-width",
    "border-left",
    "border-left-color",
    "border-left-style",
    "border-left-width",
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
];

fn content_property(name: &str) -> Option<&'static str> {
    CONTENT_PROPERTIES
        .iter()
        .find(|property| **property == name)
        .copied()
}

/// CSS 文本拆成 `property: value` 声明，属性名小写、`!important` 置尾。
fn css_declarations(css: &str) -> impl Iterator<Item = (String, &str, bool)> {
    split_top_level(css, ';')
        .into_iter()
        .filter_map(|declaration| {
            let (property, value) = declaration.split_once(':')?;
            let value = value.trim();
            Some(match value.strip_suffix("!important") {
                Some(value) => (property.trim().to_ascii_lowercase(), value.trim_end(), true),
                None => (property.trim().to_ascii_lowercase(), value, false),
            })
        })
}

/// `before` / `after` 的声明列表，以及主题对象声明的起始位置。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attachment {
    pub declarations: Vec<Declaration>,
    /// `light` / `dark` 对象的声明起点：其 `.vs-dark` 规则特异性更高。
    themed_from: usize,
}

impl Attachment {
    fn unthemed_and_themed(&self) -> (&[Declaration], &[Declaration]) {
        self.declarations.split_at(self.themed_from)
    }

    fn from_options(options: &Value) -> Option<Self> {
        if !options.is_object() {
            return None;
        }
        let mut attachment = Self::default();
        if attachment.collect(
            options,
            &[
                "border",
                "borderColor",
                "borderRadius",
                "borderSpacing",
                "borderStyle",
                "borderWidth",
            ],
        ) {
            attachment.declare("box-sizing", CssValue::Css("border-box".into()));
        }
        if let Some(text) = options["contentText"].as_str() {
            attachment.declare(
                "content",
                CssValue::Css(
                    text.split(['\n', '\r'])
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                ),
            );
        }
        attachment.collect(
            options,
            &[
                "verticalAlign",
                "fontStyle",
                "fontWeight",
                "fontSize",
                "fontFamily",
                "textDecoration",
                "color",
                "opacity",
                "backgroundColor",
                "margin",
                "padding",
            ],
        );
        if attachment.collect(options, &["width", "height"]) {
            attachment.declare("display", CssValue::Css("inline-block".into()));
        }
        Some(attachment)
    }

    /// `collectCSSText`：`properties` 中是否有任意一项被设置。
    fn collect(&mut self, options: &Value, properties: &[&str]) -> bool {
        let before = self.declarations.len();
        for property in properties {
            let Some(value) = CssValue::from_value(&options[*property]) else {
                continue;
            };
            let property = kebab_case(property);
            match (&value, property.as_str()) {
                (_, "color") => self.declarations.push(Declaration {
                    property: "color",
                    value,
                    important: true,
                }),
                (CssValue::Css(css), "text-decoration") => {
                    self.declare_css(&format!("text-decoration:{css}"));
                }
                _ => self.declare(&property, value),
            }
        }
        self.declarations.len() != before
    }

    fn declare(&mut self, property: &str, value: CssValue) {
        if let Some(property) = content_property(property) {
            self.declarations.push(Declaration {
                property,
                value,
                important: false,
            });
        }
    }

    fn declare_css(&mut self, css: &str) {
        for (property, value, important) in css_declarations(css) {
            if let Some(property) = content_property(&property) {
                self.declarations.push(Declaration {
                    property,
                    value: CssValue::Css(value.to_string()),
                    important,
                });
            }
        }
    }
}

/// `fontWeight` -> `font-weight`。
fn kebab_case(name: &str) -> String {
    let mut kebab = String::with_capacity(name.len() + 2);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            kebab.push('-');
        }
        kebab.push(c.to_ascii_lowercase());
    }
    kebab
}

/// CSS 长度：`em` 相对字号，`ch` 相对字体 `0` 的宽度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssLength {
    Px(f32),
    Em(f32),
    Ch(f32),
    Percent(f32),
}

impl Default for CssLength {
    fn default() -> Self {
        Self::Px(0.0)
    }
}

impl CssLength {
    /// 解析 CSS 长度字符串；无法解析或非有限值时返回 `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let unit = value
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
            .unwrap_or(value.len());
        let number = value[..unit]
            .parse::<f32>()
            .ok()
            .filter(|number| number.is_finite())?;
        match &value[unit..] {
            "px" => Some(Self::Px(number)),
            "pt" => Some(Self::Px(number * 4.0 / 3.0)),
            "em" | "rem" => Some(Self::Em(number)),
            "ch" => Some(Self::Ch(number)),
            "%" => Some(Self::Percent(number)),
            "" if number == 0.0 => Some(Self::Px(0.0)),
            _ => None,
        }
    }

    /// 换算为像素；百分比相对 `whole`。
    #[must_use]
    pub fn px(self, font_size: f32, char_width: f32, whole: f32) -> f32 {
        let px = match self {
            Self::Px(px) => px,
            Self::Em(em) => em * font_size,
            Self::Ch(ch) => ch * char_width,
            Self::Percent(percent) => percent / 100.0 * whole,
        };
        px.clamp(-1e6, 1e6)
    }
}

/// CSS 盒模型简写的四边值（上、右、下、左）。
fn sides<T: Clone>(values: &[T]) -> Option<[T; 4]> {
    match values {
        [all] => Some([all.clone(), all.clone(), all.clone(), all.clone()]),
        [vertical, horizontal] => Some([
            vertical.clone(),
            horizontal.clone(),
            vertical.clone(),
            horizontal.clone(),
        ]),
        [top, horizontal, bottom] => Some([
            top.clone(),
            horizontal.clone(),
            bottom.clone(),
            horizontal.clone(),
        ]),
        [top, right, bottom, left] => {
            Some([top.clone(), right.clone(), bottom.clone(), left.clone()])
        }
        _ => None,
    }
}

fn side_index(side: &str) -> Option<usize> {
    ["top", "right", "bottom", "left"]
        .iter()
        .position(|name| *name == side)
}

/// 单个主题下的渲染选项：基础选项叠加 `light` / `dark` 对象（`from_options`），或仅一条规则（`from_rule`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecorationStyle {
    pub is_whole_line: bool,
    pub background_color: Option<CssValue>,
    pub color: Option<CssValue>,
    pub outline: Stroke,
    pub border: Stroke,
    pub border_radius: Option<CssLength>,
    pub font_style: Option<String>,
    pub font_weight: Option<String>,
    pub text_decoration: Option<String>,
    pub opacity: Option<f32>,
    /// `display: none`：范围文本不绘制也不占位。
    pub hides_text: bool,
    pub before: Option<Attachment>,
    pub after: Option<Attachment>,
    pub overview_ruler_color: Option<CssValue>,
    /// `OverviewRulerLane`：1 左、2 中、4 右、7 满宽。
    pub overview_ruler_lane: u64,
}

impl DecorationStyle {
    /// 某主题类型（`dark` 为真取 dark / hc-dark）的 `IDecorationRenderOptions`。
    #[must_use]
    pub fn from_options(options: &Value, dark: bool) -> Self {
        let mut style = Self {
            is_whole_line: options["isWholeLine"] == true,
            overview_ruler_lane: options["overviewRulerLane"].as_u64().unwrap_or(7),
            ..Self::default()
        };
        style.apply(options);
        for attachment in [&mut style.before, &mut style.after].into_iter().flatten() {
            attachment.themed_from = attachment.declarations.len();
        }
        style.apply(&options[if dark { "dark" } else { "light" }]);
        style
    }

    fn from_rule(options: &Value) -> Self {
        let mut style = Self::default();
        style.apply(options);
        style
    }

    fn apply(&mut self, options: &Value) {
        let color = |key: &str| CssValue::from_value(&options[key]);
        let text = |key: &str| options[key].as_str().map(str::to_string);
        set(&mut self.background_color, color("backgroundColor"));
        self.outline.apply(options, "outline");
        self.border.apply(options, "border");
        set(
            &mut self.border_radius,
            options["borderRadius"]
                .as_str()
                .and_then(|radius| radius.split_whitespace().next())
                .and_then(CssLength::parse),
        );
        set(&mut self.font_style, text("fontStyle"));
        set(&mut self.font_weight, text("fontWeight"));
        if let Some(css) = options["textDecoration"].as_str() {
            for (property, value, _) in css_declarations(&format!("text-decoration:{css}")) {
                let value = Some(value.to_string());
                match property.as_str() {
                    "text-decoration" => set(&mut self.text_decoration, value),
                    "font-style" => set(&mut self.font_style, value),
                    "font-weight" => set(&mut self.font_weight, value),
                    "color" => set(&mut self.color, value.map(CssValue::Css)),
                    "opacity" => set(&mut self.opacity, value.as_deref().and_then(opacity)),
                    "display" => self.hides_text = value.as_deref() == Some("none"),
                    _ => {}
                }
            }
        }
        set(&mut self.color, color("color"));
        set(
            &mut self.opacity,
            options["opacity"].as_str().and_then(opacity),
        );
        set(&mut self.overview_ruler_color, color("overviewRulerColor"));
        for (key, slot) in [("before", &mut self.before), ("after", &mut self.after)] {
            if let Some(attachment) = Attachment::from_options(&options[key]) {
                slot.get_or_insert_default()
                    .declarations
                    .extend(attachment.declarations);
            }
        }
    }
}

/// CSS `outline` / `border`：各边宽度、线型与颜色（`None` 表示 `currentColor`）。
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub widths: [f32; 4],
    pub styles: [&'static str; 4],
    pub color: Option<CssValue>,
}

impl Default for Stroke {
    fn default() -> Self {
        Self {
            widths: [3.0; 4],
            styles: ["none"; 4],
            color: None,
        }
    }
}

impl Stroke {
    /// 实际绘制的边宽；没有任何边绘制时返回 `None`。
    #[must_use]
    pub fn drawn_widths(&self) -> Option<[f32; 4]> {
        let widths = std::array::from_fn(|side| {
            if matches!(self.styles[side], "none" | "hidden") {
                0.0
            } else {
                self.widths[side]
            }
        });
        widths.iter().any(|width| *width > 0.0).then_some(widths)
    }

    /// 是否有绘制边为 `dotted` / `dashed`。
    #[must_use]
    pub fn is_dashed(&self) -> bool {
        (0..4)
            .any(|side| self.widths[side] > 0.0 && matches!(self.styles[side], "dotted" | "dashed"))
    }

    fn apply(&mut self, options: &Value, property: &str) {
        for part in ["", "Color", "Style", "Width"] {
            if let Some(value) = CssValue::from_value(&options[format!("{property}{part}")]) {
                self.declare(&part.to_ascii_lowercase(), &value);
            }
        }
    }

    fn declare(&mut self, part: &str, value: &CssValue) {
        let css = match value {
            CssValue::Theme(_) => {
                if matches!(part, "" | "color")
                    || part.ends_with("-color")
                    || side_index(part).is_some()
                {
                    self.color = Some(value.clone());
                }
                return;
            }
            CssValue::Css(css) => css.as_str(),
        };
        let tokens = css_tokens(css);
        let (side, part) = match part.split_once('-') {
            Some((side, part)) => (side_index(side), part),
            None => match side_index(part) {
                Some(side) => (Some(side), ""),
                None => (None, part),
            },
        };
        let set_sides = |stroke: &mut Self, width: f32, style: &'static str| {
            if let Some(side) = side {
                (stroke.widths[side], stroke.styles[side]) = (width, style);
            } else {
                (stroke.widths, stroke.styles) = ([width; 4], [style; 4]);
            }
        };
        match part {
            "" => {
                if tokens.is_empty() {
                    return;
                }
                let (mut width, mut style, mut color) = (3.0, "none", None);
                for token in tokens {
                    if let Some(px) = css_width(&token) {
                        width = px;
                    } else if let Some(line) = line_style(&token) {
                        style = line;
                    } else if !token.eq_ignore_ascii_case("currentcolor") {
                        color = Some(CssValue::Css(token));
                    }
                }
                if side.is_none() || color.is_some() {
                    self.color = color;
                }
                set_sides(self, width, style);
            }
            "color" => {
                self.color = tokens
                    .into_iter()
                    .next()
                    .filter(|token| !token.eq_ignore_ascii_case("currentcolor"))
                    .map(CssValue::Css);
            }
            "style" => {
                if let Some(side) = side {
                    self.styles[side] = tokens
                        .first()
                        .and_then(|token| line_style(token))
                        .unwrap_or(self.styles[side]);
                } else {
                    let styles: Vec<&'static str> = tokens
                        .iter()
                        .filter_map(|token| line_style(token))
                        .collect();
                    if let Some(styles) = sides(&styles) {
                        self.styles = styles;
                    }
                }
            }
            "width" => {
                if let Some(side) = side {
                    self.widths[side] = tokens
                        .first()
                        .and_then(|token| css_width(token))
                        .unwrap_or(self.widths[side]);
                } else {
                    let widths: Option<Vec<f32>> =
                        tokens.iter().map(|token| css_width(token)).collect();
                    if let Some(widths) = widths.as_deref().and_then(sides) {
                        self.widths = widths;
                    }
                }
            }
            _ => {}
        }
    }
}

const LINE_STYLES: [&str; 10] = [
    "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset", "outset",
];

fn line_style(token: &str) -> Option<&'static str> {
    LINE_STYLES.iter().find(|style| **style == token).copied()
}

/// CSS 线宽：关键字、px、pt 或无单位 0。
fn css_width(value: &str) -> Option<f32> {
    match value {
        "thin" => Some(1.0),
        "medium" => Some(3.0),
        "thick" => Some(5.0),
        _ => match CssLength::parse(value)? {
            CssLength::Px(px) => Some(px),
            _ => None,
        },
    }
}

/// 在括号外的 `separator` 处切分；`linear-gradient(a, b), c` 得到两层。
#[must_use]
pub fn split_top_level(value: &str, separator: char) -> Vec<&str> {
    let (mut parts, mut depth, mut start) = (Vec::new(), 0, 0);
    for (index, c) in value.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == separator && depth == 0 => {
                parts.push(&value[start..index]);
                start = index + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&value[start..]);
    parts
}

/// 简写中按空白分隔的值，保留 `rgb(1, 2, 3)` 整体。
#[must_use]
pub fn css_tokens(value: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let (mut token, mut depth) = (String::new(), 0i32);
    for c in value.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth == 0 {
            if !token.is_empty() {
                tokens.push(std::mem::take(&mut token));
            }
            continue;
        }
        token.push(c);
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    tokens
}

/// CSS `opacity`，夹取到 0..1。
fn opacity(css: &str) -> Option<f32> {
    css.trim()
        .parse::<f32>()
        .ok()
        .filter(|opacity| opacity.is_finite())
        .map(|opacity| opacity.clamp(0.0, 1.0))
}

fn set<T>(slot: &mut Option<T>, value: Option<T>) {
    if value.is_some() {
        *slot = value;
    }
}

/// `before` / `after` 经级联后的内容样式。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContentStyle {
    /// `content`：没有它伪元素不生成。
    pub content_text: Option<String>,
    /// `display` 不是伪元素的 `inline`（带 `width` / `height`）。
    pub inline_block: bool,
    pub color: Option<CssValue>,
    pub background_color: Option<CssValue>,
    pub border: Stroke,
    pub border_radius: Option<CssLength>,
    /// `box-sizing: border-box`：`width` 包含 padding 与 border。
    pub border_box: bool,
    pub font_style: Option<String>,
    pub font_weight: Option<String>,
    pub font_size: Option<CssLength>,
    pub font_family: Option<String>,
    pub text_decoration: Option<String>,
    pub opacity: Option<f32>,
    pub margin: [CssLength; 4],
    pub padding: [CssLength; 4],
    pub width: Option<CssLength>,
    pub height: Option<CssLength>,
    /// `box-shadow: inset <x> <y> <color>`。
    pub inset_shadow: Option<(CssLength, CssLength, CssValue)>,
    /// `white-space: pre`；否则视图行的 `nowrap` 会折叠内容文本中的空白。
    pub white_space_pre: bool,
}

/// 内容盒的像素布局：外边距、宽度、高度、字号、字符宽与内边距。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentBox {
    pub margin_left: f32,
    pub margin_right: f32,
    pub width: f32,
    pub height: Option<f32>,
    pub font_size: f32,
    /// 自身字体 `0` 的宽度。
    pub char_width: f32,
    pub padding: [f32; 4],
}

impl ContentBox {
    /// 它在行上占用的宽度。
    #[must_use]
    pub fn advance(&self) -> f32 {
        self.margin_left + self.width + self.margin_right
    }
}

impl ContentStyle {
    /// 类型基础规则与装饰自身规则按特异性排序级联。
    #[must_use]
    pub fn cascade(base: Option<&Attachment>, own: Option<&Attachment>) -> Self {
        let (base_unthemed, base_themed) =
            base.map_or((&[][..], &[][..]), Attachment::unthemed_and_themed);
        let (own_unthemed, own_themed) =
            own.map_or((&[][..], &[][..]), Attachment::unthemed_and_themed);
        Self::resolve(
            base_unthemed
                .iter()
                .chain(own_unthemed)
                .chain(base_themed)
                .chain(own_themed),
        )
    }

    /// 按 `!important` 分层应用声明。
    #[must_use]
    pub fn resolve<'a>(declarations: impl Iterator<Item = &'a Declaration> + Clone) -> Self {
        let mut style = Self::default();
        for important in [false, true] {
            for declaration in declarations
                .clone()
                .filter(|declaration| declaration.important == important)
            {
                style.declare(declaration.property, &declaration.value);
            }
        }
        style
    }

    fn declare(&mut self, property: &str, value: &CssValue) {
        let css = value.css();
        let text = || css.map(|css| css.trim().to_string());
        let length = || css.and_then(CssLength::parse);
        let box_sides = || {
            css.and_then(|css| {
                sides(
                    &css_tokens(css)
                        .iter()
                        .map(|token| CssLength::parse(token))
                        .collect::<Option<Vec<_>>>()?,
                )
            })
        };
        match property {
            "content" => self.content_text = Some(css.unwrap_or_default().to_string()),
            "display" => self.inline_block = css.is_some_and(|css| css.trim() != "inline"),
            "color" => self.color = Some(value.clone()),
            "background-color" => self.background_color = Some(value.clone()),
            "background" => {
                self.background_color = match css {
                    None => Some(value.clone()),
                    Some(css) if split_top_level(css, ',').len() > 1 => {
                        Some(CssValue::Css(css.trim().to_string()))
                    }
                    Some(css) => css_tokens(css)
                        .into_iter()
                        .find(|token| !token.starts_with("url("))
                        .map(CssValue::Css),
                };
            }
            "border-radius" => {
                self.border_radius = css
                    .and_then(|css| css.split_whitespace().next())
                    .and_then(CssLength::parse);
            }
            "box-sizing" => self.border_box = css == Some("border-box"),
            "font-style" => self.font_style = text(),
            "font-weight" => self.font_weight = text(),
            "font-size" => self.font_size = length(),
            "font-family" => self.font_family = text(),
            "text-decoration" => self.text_decoration = text(),
            "opacity" => self.opacity = css.and_then(opacity),
            "margin" => self.margin = box_sides().unwrap_or(self.margin),
            "padding" => self.padding = box_sides().unwrap_or(self.padding),
            "width" => self.width = length(),
            "height" => self.height = length(),
            "white-space" => {
                self.white_space_pre = css.is_some_and(|css| css.trim().starts_with("pre"));
            }
            "box-shadow" => self.inset_shadow = css.and_then(inset_shadow),
            property => {
                if let Some(part) = property.strip_prefix("border") {
                    self.border.declare(part.trim_start_matches('-'), value);
                } else if let Some((side, length)) = ["margin-", "padding-"]
                    .iter()
                    .find_map(|prefix| property.strip_prefix(prefix))
                    .and_then(side_index)
                    .zip(length())
                {
                    let target = if property.starts_with("margin") {
                        &mut self.margin
                    } else {
                        &mut self.padding
                    };
                    target[side] = length;
                }
            }
        }
    }

    /// 显示文本：默认折叠连续空格/制表符/换行为一个空格（不折叠不换行空格）。
    #[must_use]
    pub fn text(&self) -> Cow<'_, str> {
        let content = self.content_text.as_deref().unwrap_or_default();
        let collapsible = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
        if self.white_space_pre || !content.contains(collapsible) {
            return Cow::Borrowed(content);
        }
        let mut text = String::with_capacity(content.len());
        for c in content.chars() {
            if collapsible(c) {
                if !text.ends_with(' ') {
                    text.push(' ');
                }
            } else {
                text.push(c);
            }
        }
        Cow::Owned(text)
    }

    /// 去掉行盒首尾可折叠空白。
    pub fn trim_collapsible(&mut self, start: bool, end: bool) {
        if self.white_space_pre {
            return;
        }
        let text = self.text();
        let mut trimmed = text.as_ref();
        if start {
            trimmed = trimmed.trim_start_matches(' ');
        }
        if end {
            trimmed = trimmed.trim_end_matches(' ');
        }
        if trimmed.len() != text.len() || matches!(text, Cow::Owned(_)) {
            self.content_text = Some(trimmed.to_string());
        }
    }

    /// 文本占用的典型半宽列数：emoji 按实测列宽，全角字符按全角列宽。
    fn text_columns(&self) -> f32 {
        let text = self.text();
        if text.is_ascii() {
            return text.len() as f32;
        }
        let mut columns = 0.0;
        let mut start = 0;
        for end in GraphemeClusterSegmenter::new().segment_str(&text).skip(1) {
            columns += cluster_columns(&text[start..end]);
            start = end;
        }
        columns
    }

    /// 文本在字号 `font_size`、半宽字符宽 `char_width` 的编辑器字体下的盒子。
    #[must_use]
    pub fn layout(&self, font_size: f32, char_width: f32) -> ContentBox {
        let own_font_size = match self
            .font_size
            .map(|size| size.px(font_size, char_width, font_size))
        {
            Some(size) if size >= 0.0 => size.min(font_size * 8.0),
            _ => font_size,
        };
        let own_char_width = char_width * own_font_size / font_size.max(1.0);
        let px = |length: CssLength| length.px(own_font_size, own_char_width, 0.0).max(0.0);
        let border = self.border.drawn_widths().unwrap_or_default();
        let padding = self.padding.map(px);
        let margin = self
            .margin
            .map(|length| length.px(own_font_size, own_char_width, 0.0));
        let frame = padding[1] + padding[3] + border[1] + border[3];
        let sized = |length: Option<CssLength>| length.filter(|_| self.inline_block).map(px);
        let width = match sized(self.width) {
            Some(width) if self.border_box => width.max(frame),
            Some(width) => width + frame,
            None => self.text_columns().mul_add(own_char_width, frame),
        };
        ContentBox {
            margin_left: margin[3],
            margin_right: margin[1],
            width,
            height: sized(self.height),
            font_size: own_font_size,
            char_width: own_char_width,
            padding,
        }
    }
}

/// 一个字素簇占用的列数。
fn cluster_columns(cluster: &str) -> f32 {
    let Some(base) = cluster.chars().next() else {
        return 1.0;
    };
    if icu_properties::CodePointSetData::new::<icu_properties::props::EmojiPresentation>()
        .contains(base)
        || cluster.contains(EMOJI_VARIATION_SELECTOR)
    {
        return emoji_columns();
    }
    if is_full_width_character(base as u32) {
        return full_width_columns();
    }
    1.0
}

/// U+FE0F，请求 emoji 呈现的变体选择符。
const EMOJI_VARIATION_SELECTOR: char = '\u{FE0F}';

/// `box-shadow: inset 2px 0 #f00`：第一个 inset 阴影的偏移与颜色。
fn inset_shadow(css: &str) -> Option<(CssLength, CssLength, CssValue)> {
    let tokens = css_tokens(split_top_level(css, ',').first()?);
    if !tokens.iter().any(|token| token == "inset") {
        return None;
    }
    let lengths: Vec<CssLength> = tokens
        .iter()
        .filter_map(|token| CssLength::parse(token))
        .collect();
    let color = tokens
        .into_iter()
        .find(|token| token != "inset" && CssLength::parse(token).is_none())?;
    Some((*lengths.first()?, *lengths.get(1)?, CssValue::Css(color)))
}

/// 装饰实例自身的 `renderOptions`（`IDecorationOptions`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstanceRenderOptions {
    light: [Option<Attachment>; 2],
    dark: Option<[Option<Attachment>; 2]>,
}

impl InstanceRenderOptions {
    fn from_options(options: &Value) -> Option<Self> {
        options.is_object().then(|| {
            let kind = |dark: bool| {
                let style = DecorationStyle::from_options(options, dark);
                [style.before, style.after]
            };
            let themed = options["light"].is_object() || options["dark"].is_object();
            Self {
                light: kind(false),
                dark: themed.then(|| kind(true)),
            }
        })
    }

    /// `side` 为 0 取 `before`，1 取 `after`。
    #[must_use]
    pub fn attachment(&self, dark: bool, side: usize) -> Option<&Attachment> {
        (if dark {
            self.dark.as_ref().unwrap_or(&self.light)
        } else {
            &self.light
        })[side]
            .as_ref()
    }
}

/// 某个类型的一条装饰实例：0 基模型位置、`renderOptions`、`hoverMessage` 与类型的 stickiness。
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::derive_partial_eq_without_eq)]
pub struct TextDecoration {
    pub key: String,
    pub start: Position,
    pub end: Position,
    pub render_options: Option<Box<InstanceRenderOptions>>,
    /// `hoverMessage` 的 `IMarkdownString` 列表。
    pub hover_message: Vec<Value>,
    pub stickiness: Stickiness,
    pub is_whole_line: bool,
    /// 类型的 `DecorationStyle::hides_text`。
    pub hides_text: bool,
}

impl TextDecoration {
    /// 新建一条空装饰。
    #[must_use]
    pub fn new(key: impl Into<String>, start: Position, end: Position) -> Self {
        Self {
            key: key.into(),
            start,
            end,
            render_options: None,
            hover_message: Vec::new(),
            stickiness: Stickiness::default(),
            is_whole_line: false,
            hides_text: false,
        }
    }

    /// `before`（`side == 0`）或 `after`（`side == 1`）在模型中的位置。
    #[must_use]
    pub fn content_position(&self, side: usize, lines: &[String]) -> Position {
        if self.is_whole_line {
            match side {
                0 => Position::new(self.start.line, 0),
                _ => Position::new(
                    self.end.line,
                    lines
                        .get(self.end.line)
                        .map_or(self.end.column, |line| line.chars().count()),
                ),
            }
        } else if side == 0 {
            self.start
        } else {
            self.end
        }
    }

    /// 装饰范围随编辑移动（按自身 stickiness）。
    pub fn track(&mut self, start: Position, end: Position, new_end: Position) {
        let (start_sticks, end_sticks) = self.stickiness.sticks_to_previous();
        self.start = track_marker(self.start, start, end, new_end, start_sticks);
        self.end = track_marker(self.end, start, end, new_end, end_sticks).max(self.start);
    }
}

/// intervalTree.ts `nodeAcceptEdit`。
fn track_marker(
    marker: Position,
    start: Position,
    end: Position,
    new_end: Position,
    sticks_to_previous: bool,
) -> Position {
    if start < marker && marker <= end && start.line == end.line && end.line == new_end.line {
        let (deleted, inserted) = (end.column - start.column, new_end.column - start.column);
        let common = start.column + deleted.min(inserted);
        if marker.column < common
            || (marker.column == common && (deleted > inserted || sticks_to_previous))
        {
            return marker;
        }
    }
    tracked(marker, start, end, new_end, sticks_to_previous)
}

/// `$trySetDecorations(id, key, ranges)`：带 1 基坐标的 `IDecorationOptions`。
#[must_use]
pub fn decorations_from_options(key: &str, options: &Value) -> Vec<TextDecoration> {
    options
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|option| {
            let range = &option["range"];
            let position = |line: &str, column: &str| {
                Some(host_position(
                    host_coord(&range[line])?,
                    host_coord(&range[column])?,
                ))
            };
            let mut decoration = TextDecoration::new(
                key,
                position("startLineNumber", "startColumn")?,
                position("endLineNumber", "endColumn")?,
            );
            decoration.render_options =
                InstanceRenderOptions::from_options(&option["renderOptions"]).map(Box::new);
            decoration.hover_message = match &option["hoverMessage"] {
                Value::Array(messages) => messages
                    .iter()
                    .filter(|message| message.is_object())
                    .cloned()
                    .collect(),
                Value::String(message) => vec![serde_json::json!({ "value": message })],
                message if message.is_object() => vec![message.clone()],
                _ => Vec::new(),
            };
            Some(decoration)
        })
        .collect()
}

/// `$trySetDecorationsFast(id, key, ranges)`：每 4 个 1 基数字构成一个范围。
#[must_use]
pub fn decorations_from_numbers(key: &str, numbers: &Value) -> Vec<TextDecoration> {
    let numbers: Vec<usize> = numbers
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(host_coord)
        .collect();
    numbers
        .as_chunks::<4>()
        .0
        .iter()
        .map(|range| {
            TextDecoration::new(
                key,
                host_position(range[0], range[1]),
                host_position(range[2], range[3]),
            )
        })
        .collect()
}

/// JSON 中的 1 基坐标：非负整数与有限浮点（如 JS `Number.MAX_VALUE`），向下取整并饱和到 `usize::MAX`。
fn host_coord(value: &Value) -> Option<usize> {
    if let Some(number) = value.as_u64() {
        return Some(usize::try_from(number).unwrap_or(usize::MAX));
    }
    let number = value.as_f64()?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    let floored = number.floor();
    if floored >= usize::MAX as f64 {
        Some(usize::MAX)
    } else {
        Some(floored as usize)
    }
}

/// 宿主 1 基位置（列按 UTF-16 单位）；行小于 1 归到模型开头。
fn host_position(line: usize, column: usize) -> Position {
    match line {
        0 => Position::default(),
        line => Position::new(line - 1, column.saturating_sub(1)),
    }
}

/// 各模型行被装饰隐藏的字符列范围（重叠区间合并）。
#[must_use]
#[allow(clippy::suspicious_operation_groupings)]
pub fn hidden_text(decorations: &[TextDecoration], lines: &[String]) -> Vec<(usize, Range<usize>)> {
    let mut ranges = Vec::new();
    for decoration in decorations
        .iter()
        .filter(|decoration| decoration.hides_text)
    {
        for line in decoration.start.line..=decoration.end.line {
            let Some(text) = lines.get(line) else {
                break;
            };
            let start = if line == decoration.start.line && !decoration.is_whole_line {
                decoration.start.column
            } else {
                0
            };
            let end = if line == decoration.end.line && !decoration.is_whole_line {
                decoration.end.column
            } else {
                text.chars().count()
            };
            if start < end {
                ranges.push((line, start..end));
            }
        }
    }
    ranges.sort_by_key(|(line, range)| (*line, range.start));
    ranges.dedup_by(|(line, range), (last_line, last)| {
        let joins = line == last_line && range.start <= last.end;
        if joins {
            last.end = last.end.max(range.end);
        }
        joins
    });
    ranges
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn theme_overrides_apply_over_the_base_options() {
        let options = json!({
            "isWholeLine": true,
            "backgroundColor": { "id": "merge.currentHeaderBackground" },
            "outlineWidth": "1pt",
            "after": { "contentText": " (Current Change)", "color": { "id": "descriptionForeground" } },
            "light": { "backgroundColor": "#ff000033" },
        });
        let dark = DecorationStyle::from_options(&options, true);
        assert!(dark.is_whole_line);
        assert_eq!(
            dark.background_color,
            Some(CssValue::Theme("merge.currentHeaderBackground".into()))
        );
        assert_eq!(
            ContentStyle::resolve(dark.after.as_ref().unwrap().declarations.iter())
                .content_text
                .as_deref(),
            Some(" (Current Change)")
        );
        assert_eq!(
            DecorationStyle::from_options(&options, false).background_color,
            Some(CssValue::Css("#ff000033".into()))
        );
    }

    #[test]
    fn outline_and_border_follow_the_css_cascade() {
        let options = json!({
            "outlineColor": { "id": "merge.border" },
            "outlineStyle": "solid",
            "outlineWidth": "1pt",
            "border": "2px dashed rgb(1, 2, 3)",
            "borderStyle": "dotted",
            "dark": { "border": "solid" },
        });
        let light = DecorationStyle::from_options(&options, false);
        assert_eq!(
            light.outline,
            Stroke {
                widths: [4.0 / 3.0; 4],
                styles: ["solid"; 4],
                color: Some(CssValue::Theme("merge.border".into()))
            }
        );
        assert_eq!(
            light.border,
            Stroke {
                widths: [2.0; 4],
                styles: ["dotted"; 4],
                color: Some(CssValue::Css("rgb(1, 2, 3)".into()))
            }
        );
        assert_eq!(
            DecorationStyle::from_options(&options, true).border,
            Stroke {
                widths: [3.0; 4],
                styles: ["solid"; 4],
                color: None
            }
        );
        assert!(
            DecorationStyle::from_options(&json!({ "borderColor": "red" }), false)
                .border
                .drawn_widths()
                .is_none()
        );
    }

    #[test]
    fn border_widths_and_styles_are_per_side() {
        let style = DecorationStyle::from_options(
            &json!({
                "borderWidth": "0 0 2px 0",
                "borderStyle": "solid",
                "borderColor": "#e5534b",
                "borderRadius": "6px"
            }),
            true,
        );
        assert_eq!(style.border.drawn_widths(), Some([0.0, 0.0, 2.0, 0.0]));
        assert_eq!(style.border_radius, Some(CssLength::Px(6.0)));
        let style = DecorationStyle::from_options(
            &json!({ "borderWidth": "1px 2px", "borderStyle": "solid none" }),
            true,
        );
        assert_eq!(style.border.drawn_widths(), Some([1.0, 0.0, 1.0, 0.0]));
        assert!(
            DecorationStyle::from_options(&json!({ "border": "1px dotted #58a6ff" }), true)
                .border
                .is_dashed()
        );
    }

    #[test]
    fn the_decorations_own_before_merges_with_its_types_field_by_field() {
        let kind = DecorationType::new(
            &json!({ "before": { "color": { "id": "editorLineNumber.foreground" }, "margin": "0 1.5em 0 0", "fontStyle": "normal" } }),
            0,
        );
        let own = decorations_from_options(
            "k",
            &json!([{
                "range": { "startLineNumber": 1, "startColumn": 1, "endLineNumber": 1, "endColumn": 1 },
                "renderOptions": { "before": { "contentText": "  Ada  2 days ago", "textDecoration": "none; display: inline-block; box-sizing: content-box; width: 20ch; padding: 0 1ch; font-size: 90%; background: var(--vscode-editorGutter-background); box-shadow: inset 2px 0 #3fb950; white-space: pre" } },
                "hoverMessage": { "value": "blame" },
            }]),
        );
        let own_before = own[0]
            .render_options
            .as_ref()
            .unwrap()
            .attachment(true, 0)
            .unwrap();
        let style = ContentStyle::cascade(kind.style(true).before.as_ref(), Some(own_before));
        assert_eq!(
            style.color,
            Some(CssValue::Theme("editorLineNumber.foreground".into()))
        );
        assert_eq!(
            style.margin,
            [
                CssLength::Px(0.0),
                CssLength::Em(1.5),
                CssLength::Px(0.0),
                CssLength::Px(0.0)
            ]
        );
        assert_eq!(
            (style.width, style.padding[1], style.font_size),
            (
                Some(CssLength::Ch(20.0)),
                CssLength::Ch(1.0),
                Some(CssLength::Percent(90.0))
            )
        );
        assert_eq!(
            style.background_color,
            Some(CssValue::Css(
                "var(--vscode-editorGutter-background)".into()
            ))
        );
        assert_eq!(
            style.inset_shadow,
            Some((
                CssLength::Px(2.0),
                CssLength::Px(0.0),
                CssValue::Css("#3fb950".into())
            ))
        );
        assert_eq!(style.text(), "  Ada  2 days ago");
        let content = style.layout(10.0, 6.0);
        assert!((content.advance() - 22.0f32.mul_add(5.4, 13.5)).abs() < 0.01);
        assert_eq!(own[0].hover_message, [json!({ "value": "blame" })]);
    }

    #[test]
    fn content_text_collapses_white_space_and_takes_its_padding() {
        let kind = DecorationType::new(
            &json!({ "after": { "contentText": "    \u{2190} label", "margin": "0 0 0 3em", "padding": "0 2px", "border": "1px solid red" } }),
            0,
        );
        let style = ContentStyle::resolve(
            kind.style(false)
                .after
                .as_ref()
                .unwrap()
                .declarations
                .iter(),
        );
        assert_eq!(style.text(), " \u{2190} label");
        assert!(style.border_box);
        let content = style.layout(10.0, 6.0);
        assert_eq!(
            (content.margin_left, content.width),
            (30.0, 8.0f32.mul_add(6.0, 4.0 + 2.0))
        );
    }

    #[test]
    fn an_emoji_content_text_takes_the_columns_it_is_drawn_in() {
        set_emoji_columns(2.5);
        set_full_width_columns(1.5);
        let content = |text: &str| {
            ContentStyle::resolve(
                DecorationType::new(&json!({ "after": { "contentText": text } }), 0)
                    .style(false)
                    .after
                    .as_ref()
                    .unwrap()
                    .declarations
                    .iter(),
            )
        };
        assert_eq!(content("\u{2705}").layout(10.0, 6.0).width, 15.0);
        assert_eq!(
            content("\u{274C} 4.19.0").layout(10.0, 6.0).width,
            7.0f32.mul_add(6.0, 15.0)
        );
        assert_eq!(content("🇺🇸🇩🇪").layout(10.0, 6.0).width, 30.0);
        assert_eq!(content("🀄🃏🆎").layout(10.0, 6.0).width, 45.0);
        assert_eq!(content("\u{26A0}\u{FE0F}").layout(10.0, 6.0).width, 15.0);
        assert_eq!(
            content("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}")
                .layout(10.0, 6.0)
                .width,
            15.0
        );
        assert_eq!(content("\u{1F44D}\u{1F3FD}").layout(10.0, 6.0).width, 15.0);
        assert_eq!(content("1\u{FE0F}\u{20E3}").layout(10.0, 6.0).width, 15.0);
        assert_eq!(content("\u{732B}a").layout(10.0, 6.0).width, 9.0f32 + 6.0);
        assert_eq!(content("\u{2713} ok").layout(10.0, 6.0).width, 4.0 * 6.0);
        assert_eq!(content("ab \u{2190}").layout(10.0, 6.0).width, 4.0 * 6.0);
        set_emoji_columns(2.0);
        set_full_width_columns(2.0);
    }

    #[test]
    fn a_content_needs_a_content_text_and_its_width_an_inline_block() {
        let content = |options: Value| {
            ContentStyle::resolve(
                DecorationType::new(&json!({ "before": options }), 0)
                    .style(true)
                    .before
                    .as_ref()
                    .unwrap()
                    .declarations
                    .iter(),
            )
        };
        assert_eq!(
            content(json!({ "width": "2ch", "backgroundColor": "red" })).content_text,
            None
        );
        let bar = content(
            json!({ "contentText": "", "borderWidth": "0 0 0 2px", "borderStyle": "solid", "borderColor": "red", "margin": "0 4px" }),
        );
        assert_eq!(bar.content_text.as_deref(), Some(""));
        assert_eq!(bar.layout(10.0, 6.0).advance(), 4.0 + 2.0 + 4.0);
        assert_eq!(
            content(json!({ "contentText": "ab", "width": "5ch" }))
                .layout(10.0, 6.0)
                .width,
            30.0
        );
        assert_eq!(
            content(json!({ "contentText": "ab", "textDecoration": "none; width: 5ch" }))
                .layout(10.0, 6.0)
                .width,
            12.0
        );
    }

    #[test]
    fn declarations_appended_to_a_ranges_text_decoration_style_its_text() {
        let style = DecorationStyle::from_options(
            &json!({ "fontWeight": "300", "textDecoration": "none; font-weight: bold; opacity: 0.5; color: red", "color": "blue" }),
            true,
        );
        assert_eq!(
            (
                style.text_decoration.as_deref(),
                style.font_weight.as_deref(),
                style.opacity
            ),
            (Some("none"), Some("bold"), Some(0.5))
        );
        assert_eq!(style.color, Some(CssValue::Css("blue".into())));
        assert_eq!(
            DecorationStyle::from_options(
                &json!({ "opacity": "0.8", "textDecoration": "underline; opacity: 0.5" }),
                true
            )
            .opacity,
            Some(0.8)
        );
    }

    #[test]
    fn a_sides_shorthand_without_a_color_keeps_the_strokes() {
        let kind = DecorationType::new(
            &json!({ "after": { "contentText": "x", "textDecoration": "none; border: 1px solid red; border-left: 3px solid" } }),
            0,
        );
        let style = ContentStyle::resolve(
            kind.style(false)
                .after
                .as_ref()
                .unwrap()
                .declarations
                .iter(),
        );
        assert_eq!(
            style.border,
            Stroke {
                widths: [1.0, 1.0, 1.0, 3.0],
                styles: ["solid"; 4],
                color: Some(CssValue::Css("red".into()))
            }
        );
    }

    #[test]
    fn render_options_keep_what_is_read_once() {
        let options = |render_options: Value| {
            decorations_from_options(
                "k",
                &json!([{ "range": { "startLineNumber": 1, "startColumn": 1, "endLineNumber": 1, "endColumn": 1 }, "renderOptions": render_options }]),
            )
            .remove(0)
            .render_options
            .unwrap()
        };
        let own = options(
            json!({ "before": { "contentText": "a", "textDecoration": "none; display: inline-block; vertical-align: top; overflow: hidden; width: 2ch" } }),
        );
        assert!(own.dark.is_none());
        let properties: Vec<_> = own
            .attachment(true, 0)
            .unwrap()
            .declarations
            .iter()
            .map(|declaration| declaration.property)
            .collect();
        assert_eq!(
            properties,
            ["content", "text-decoration", "display", "width"]
        );
        let themed = options(
            json!({ "before": { "contentText": "a" }, "dark": { "before": { "color": "red" } } }),
        );
        assert_eq!(themed.attachment(true, 0).unwrap().declarations.len(), 2);
        assert_eq!(themed.attachment(false, 0).unwrap().declarations.len(), 1);
    }

    #[test]
    fn important_colors_win_over_the_text_decorations_own() {
        let kind = DecorationType::new(
            &json!({ "after": { "color": "red", "textDecoration": "none; color: blue" } }),
            0,
        );
        assert_eq!(
            ContentStyle::resolve(
                kind.style(false)
                    .after
                    .as_ref()
                    .unwrap()
                    .declarations
                    .iter()
            )
            .color,
            Some(CssValue::Css("red".into()))
        );
    }

    #[test]
    fn ranges_become_zero_based_positions() {
        let fast = decorations_from_numbers("k", &json!([1, 1, 2, 5, 3, 2, 3, 4]));
        assert_eq!(
            (fast[1].start, fast[1].end),
            (Position::new(2, 1), Position::new(2, 3))
        );
        assert_eq!(
            decorations_from_numbers("k", &json!([0, 5, 1, 3]))[0].start,
            Position::default()
        );
        let options = decorations_from_options(
            "k",
            &json!([{ "range": { "startLineNumber": 4, "startColumn": 1, "endLineNumber": 4, "endColumn": 7 }, "renderOptions": { "after": { "contentText": "x" } } }]),
        );
        assert_eq!(options[0].start, Position::new(3, 0));
        assert!(options[0].render_options.is_some());
        assert_eq!(
            DecorationType::new(&json!({ "rangeBehavior": 1 }), 0).stickiness,
            Stickiness::NeverGrowsWhenTypingAtEdges
        );
    }

    #[test]
    fn the_types_themed_rule_wins_over_the_decorations_own_unthemed_one() {
        let kind = DecorationType::new(
            &json!({ "after": { "contentText": "x", "color": "green" }, "dark": { "after": { "color": "red" } } }),
            0,
        );
        let own = |render_options: Value| {
            decorations_from_options(
                "k",
                &json!([{ "range": { "startLineNumber": 1, "startColumn": 1, "endLineNumber": 1, "endColumn": 1 }, "renderOptions": render_options }]),
            )
            .remove(0)
            .render_options
            .unwrap()
        };
        let blue = own(json!({ "after": { "color": "blue" } }));
        let color = |dark: bool, own: &InstanceRenderOptions| {
            ContentStyle::cascade(kind.style(dark).after.as_ref(), own.attachment(dark, 1)).color
        };
        assert_eq!(color(true, &blue), Some(CssValue::Css("red".into())));
        assert_eq!(color(false, &blue), Some(CssValue::Css("blue".into())));
        assert_eq!(
            color(
                true,
                &own(json!({ "dark": { "after": { "color": "blue" } } }))
            ),
            Some(CssValue::Css("blue".into()))
        );
    }

    #[test]
    fn a_no_break_space_does_not_collapse() {
        let style = ContentStyle {
            content_text: Some("\u{a0}\u{a0}a  b".into()),
            ..ContentStyle::default()
        };
        assert_eq!(style.text(), "\u{a0}\u{a0}a b");
    }

    #[test]
    fn a_line_box_drops_the_collapsible_spaces_at_its_edges() {
        let trimmed = |text: &str, start: bool, end: bool| {
            let mut style = ContentStyle {
                content_text: Some(text.into()),
                ..ContentStyle::default()
            };
            style.trim_collapsible(start, end);
            style.text().into_owned()
        };
        assert_eq!(
            (
                trimmed("  x  ", true, false),
                trimmed("  x  ", false, true),
                trimmed("\u{a0}x ", true, true)
            ),
            ("x ".to_string(), " x".to_string(), "\u{a0}x".to_string())
        );
    }

    #[test]
    fn current_color_strokes_take_the_text_color() {
        assert_eq!(
            DecorationStyle::from_options(&json!({ "border": "1px solid currentColor" }), true)
                .border
                .color,
            None
        );
        assert_eq!(
            DecorationStyle::from_options(
                &json!({ "border": "1px solid red", "borderColor": "currentcolor" }),
                true
            )
            .border
            .color,
            None
        );
    }

    #[test]
    fn out_of_range_css_values_are_dropped() {
        assert_eq!(
            CssLength::parse("1111111111111111111111111111111111111111ch"),
            None
        );
        let style = |css: &str| {
            ContentStyle::resolve(
                DecorationType::new(
                    &json!({ "after": { "contentText": "ab", "textDecoration": css } }),
                    0,
                )
                .style(false)
                .after
                .as_ref()
                .unwrap()
                .declarations
                .iter(),
            )
        };
        assert_eq!(
            style("none; font-size: -2em").layout(10.0, 6.0).font_size,
            10.0
        );
        assert_eq!(
            style("none; font-size: 5000em").layout(10.0, 6.0).font_size,
            80.0
        );
        assert_eq!(style("none; opacity: NaN").opacity, None);
        assert_eq!(style("none; opacity: 3").opacity, Some(1.0));
        assert_eq!(
            style("none; box-shadow: inset 2px 0 rgba(63, 185, 80, 0.4)").inset_shadow,
            Some((
                CssLength::Px(2.0),
                CssLength::Px(0.0),
                CssValue::Css("rgba(63, 185, 80, 0.4)".into())
            ))
        );
    }

    #[test]
    fn decorations_track_edits_as_their_stickiness_says() {
        let at = |column: usize| Position::new(0, column);
        let typed = |stickiness: Stickiness, column: usize| {
            let mut decoration = TextDecoration {
                stickiness,
                ..TextDecoration::new("k", at(1), at(3))
            };
            decoration.track(at(column), at(column), at(column + 1));
            (decoration.start.column, decoration.end.column)
        };
        assert_eq!(
            (
                typed(Stickiness::AlwaysGrowsWhenTypingAtEdges, 1),
                typed(Stickiness::AlwaysGrowsWhenTypingAtEdges, 3)
            ),
            ((1, 4), (1, 4))
        );
        assert_eq!(
            (
                typed(Stickiness::NeverGrowsWhenTypingAtEdges, 1),
                typed(Stickiness::NeverGrowsWhenTypingAtEdges, 3)
            ),
            ((2, 4), (1, 3))
        );
        assert_eq!(
            (
                typed(Stickiness::GrowsOnlyWhenTypingBefore, 1),
                typed(Stickiness::GrowsOnlyWhenTypingBefore, 3)
            ),
            ((1, 4), (1, 3))
        );
        assert_eq!(
            (
                typed(Stickiness::GrowsOnlyWhenTypingAfter, 1),
                typed(Stickiness::GrowsOnlyWhenTypingAfter, 3)
            ),
            ((2, 4), (1, 4))
        );
        let mut decoration = TextDecoration::new("k", at(1), at(2));
        decoration.track(at(0), at(3), at(6));
        assert_eq!((decoration.start, decoration.end), (at(1), at(2)));
        let mut decoration = TextDecoration::new("k", at(2), at(3));
        decoration.track(at(0), at(3), at(1));
        assert_eq!((decoration.start, decoration.end), (at(1), at(1)));
    }

    #[test]
    fn large_float_range_coordinates_saturate_instead_of_dropping() {
        let options = decorations_from_options(
            "k",
            &json!([
                { "range": { "startLineNumber": 2, "startColumn": f64::MAX, "endLineNumber": 2, "endColumn": f64::MAX } },
                { "range": { "startLineNumber": 1, "startColumn": -1, "endLineNumber": 1, "endColumn": 2 } },
                { "range": { "startLineNumber": 1, "startColumn": "bad", "endLineNumber": 1, "endColumn": 2 } },
            ]),
        );
        assert_eq!(options.len(), 1);
        assert_eq!(
            (options[0].start, options[0].end),
            (
                Position::new(1, usize::MAX - 1),
                Position::new(1, usize::MAX - 1)
            )
        );
        let fast = decorations_from_numbers("k", &json!([2, f64::MAX, 2, f64::MAX]));
        assert_eq!(fast.len(), 1);
        assert_eq!(
            (fast[0].start, fast[0].end),
            (
                Position::new(1, usize::MAX - 1),
                Position::new(1, usize::MAX - 1)
            )
        );
    }
}
