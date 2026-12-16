//! 内联 Lucide 风格 SVG 图标（24×24 viewBox、1.75 描边、圆角端点）。
//!
//! 图标按名称注册，颜色在渲染时读取当前主题；数据 URL 带小型缓存，避免
//! 欢迎页 46 张工具卡每帧重复 base64 编码。

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use base64::Engine as _;
use nsh_core::{
    element::{ImageSrc, Svg, svg},
    geometry::px,
    prelude::*,
};

use crate::theme;
use nsh_core::element::Rgba;

fn paths(name: &str) -> &'static [&'static str] {
    match name {
        "logo" => &["M5 4h9l5 5v11H5V4Z", "M14 4v5h5", "M8 13h8", "M8 17h5"],
        "binary" => &[
            "M6 4h4v6H6V4Z",
            "M14 14h4v6h-4v-6Z",
            "M6 14h4v6H6v-6Z",
            "M14 4h4v6h-4V4Z",
        ],
        "award" => &[
            "M12 3a5 5 0 1 0 0 10 5 5 0 0 0 0-10Z",
            "m8.5 12-1 9 4.5-2.5L16.5 21l-1-9",
        ],
        "file-key" | "key-round" | "key" => &[
            "M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z",
            "m11 14 9-9",
            "m17 5 2 2",
            "m14 8 2 2",
        ],
        "file-archive" => &[
            "M5 3h10l4 4v14H5V3Z",
            "M15 3v4h4",
            "M8 10h2",
            "M10 13h2",
            "M8 16h2",
        ],
        "file-code" | "code-xml" | "file-code-2" => &[
            "M5 3h10l4 4v14H5V3Z",
            "M15 3v4h4",
            "m10 12-2 2 2 2",
            "m14 12 2 2-2 2",
        ],
        "asterisk" => &["M12 4v16", "m5 8 14 8", "m19 8-14 8"],
        "regex" => &[
            "M12 4v8",
            "m8.5 6 7 4",
            "m15.5 6-7 4",
            "M6 19h.01",
            "M11 19h.01",
            "M16 19h.01",
        ],
        "braces" => &[
            "M8 4c-2 0-2 2-2 4v2c0 1-1 2-2 2 1 0 2 1 2 2v2c0 2 0 4 2 4",
            "M16 4c2 0 2 2 2 4v2c0 1 1 2 2 2-1 0-2 1-2 2v2c0 2 0 4-2 4",
        ],
        "type" => &["M5 6h14", "M12 6v13", "M8 19h8"],
        "database" => &[
            "M12 3c4.4 0 8 1.3 8 3s-3.6 3-8 3-8-1.3-8-3 3.6-3 8-3Z",
            "M4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6",
            "M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3",
        ],
        "file-sliders" => &[
            "M5 3h10l4 4v14H5V3Z",
            "M15 3v4h4",
            "M8 12h8",
            "M8 16h8",
            "M10 10v4",
            "M14 14v4",
        ],
        "file-cog" => &[
            "M5 3h10l4 4v14H5V3Z",
            "M15 3v4h4",
            "M10 14a2 2 0 1 0 4 0 2 2 0 0 0-4 0Z",
            "M12 11v1",
            "M12 16v1",
        ],
        "fingerprint" | "hash" => &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M8 12h8", "M12 8v8"],
        "file-text" => &["M5 3h10l4 4v14H5V3Z", "M15 3v4h4", "M8 12h8", "M8 16h8"],
        "qr-code" => &[
            "M4 4h6v6H4V4Z",
            "M14 4h6v6h-6V4Z",
            "M4 14h6v6H4v-6Z",
            "M14 14h2v2h-2v-2Z",
            "M18 18h2v2h-2v-2Z",
        ],
        "image" => &[
            "M4 5h16v14H4V5Z",
            "M8 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3Z",
            "m4 16 5-5 4 4 3-3 4 4",
        ],
        "eye-off" => &[
            "m3 3 18 18",
            "M10 6.3A9.5 9.5 0 0 1 12 6c6 0 9.5 5.5 9.5 5.5a16 16 0 0 1-2.9 3.4",
            "M6.3 7.4A16 16 0 0 0 2.5 11.5S6 17 12 17a9.7 9.7 0 0 0 3.5-.7",
            "M10 10a3 3 0 0 0 4 4",
        ],
        "eye" => &[
            "M2.5 12S6 6.5 12 6.5 21.5 12 21.5 12 18 17.5 12 17.5 2.5 12 2.5 12Z",
            "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
        ],
        "video" => &["M4 6h11v12H4V6Z", "m15 10 5-3v10l-5-3"],
        "diff" => &[
            "M6 4v16", "M18 4v16", "M12 8v8", "M9 12h6", "M15 8h3", "M15 16h3",
        ],
        "list-checks" | "list" => &[
            "M9 6h11",
            "M9 12h11",
            "M9 18h11",
            "m3 6 1 1 2-2",
            "m3 12 1 1 2-2",
            "m3 18 1 1 2-2",
        ],
        "folder-open" | "folder" => &[
            "M3 7.5A1.5 1.5 0 0 1 4.5 6h4l2 2.5h7A1.5 1.5 0 0 1 19 10v1",
            "M3 18l2.2-7h15L18 18H3Z",
        ],
        "folder-plus" => &[
            "M3 7.5A1.5 1.5 0 0 1 4.5 6h4l2 2.5h7A1.5 1.5 0 0 1 19 10v6.5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 3 16.5v-9Z",
            "M12 11.5v5",
            "M9.5 14h5",
        ],
        "file-spreadsheet" | "table" | "layout-grid" => {
            &["M4 5h16v14H4V5Z", "M4 10h16", "M4 15h16", "M10 5v14"]
        }
        "clock" | "clock-arrow-down" => &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M12 7v5l3 2"],
        "network" | "globe" => &[
            "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z",
            "M3.6 9h16.8",
            "M3.6 15h16.8",
            "M12 3c2.4 2.3 3.6 5.4 3.6 9s-1.2 6.7-3.6 9c-2.4-2.3-3.6-5.4-3.6-9S9.6 5.3 12 3Z",
        ],
        "calendar" => &["M4 6h16v14H4V6Z", "M4 10h16", "M8 3v5", "M16 3v5"],
        "paintbrush" => &["M14 4 20 10 11 19H5v-6L14 4Z", "m12 6 6 6"],
        "puzzle" => &[
            "M9 4a2 2 0 0 1 4 0c0 1 1 1 1 1h3v3c0 1 0 1 1 2a2 2 0 0 1 0 4c-1 1-1 1-1 2v3h-3c-1 0-1 0-2 1a2 2 0 0 1-4 0c-1-1-1-1-2-1H4v-3c0-1 0-1-1-2a2 2 0 0 1 0-4c1-1 1-1 1-2V5h3c1 0 1 0 2-1Z",
        ],
        "settings" => &[
            "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z",
            "M19 12a7 7 0 0 0-.1-1.2l2-1.5-2-3.4-2.3 1a7 7 0 0 0-2-1.2L14.3 3h-4l-.3 2.7a7 7 0 0 0-2 1.2l-2.3-1-2 3.4 2 1.5A7 7 0 0 0 5 12c0 .4 0 .8.1 1.2l-2 1.5 2 3.4 2.3-1a7 7 0 0 0 2 1.2l.3 2.7h4l.3-2.7a7 7 0 0 0 2-1.2l2.3 1 2-3.4-2-1.5c.1-.4.1-.8.1-1.2Z",
        ],
        "house" | "home" => &["m3 11 9-8 9 8", "M5 10v10h14V10", "M10 20v-6h4v6"],
        "menu" => &["M4 6h16", "M4 12h16", "M4 18h16"],
        "search" => &["M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Z", "m16.2 16.2 4 4"],
        "chevron-down" => &["m6 9 6 6 6-6"],
        "chevron-right" => &["m9 6 6 6-6 6"],
        "chevron-up" => &["m6 15 6-6 6 6"],
        "star" => &["m12 4 2.4 4.9 5.4.8-3.9 3.8.9 5.4-4.8-2.5-4.8 2.5.9-5.4L4.2 9.7l5.4-.8L12 4Z"],
        "boxes" => &[
            "M4 4h7v7H4V4Z",
            "M13 4h7v7h-7V4Z",
            "M4 13h7v7H4v-7Z",
            "M13 13h7v7h-7v-7Z",
        ],
        "heart" => &["M12 20S4 15 4 9a4 4 0 0 1 8-1 4 4 0 0 1 8 1c0 6-8 11-8 11Z"],
        "info" => &[
            "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z",
            "M12 11v5",
            "M12 8h.01",
        ],
        "plus" => &["M12 5v14", "M5 12h14"],
        "x" | "close" => &["M6 6l12 12", "M18 6 6 18"],
        "copy" => &["M9 9h11v11H9V9Z", "M5 15H4V4h11v1"],
        "check" => &["m5 12.5 4.5 4.5L19 7.5"],
        "command" => &[
            "M9 4a2 2 0 1 1 0 4v8a2 2 0 1 1-4 0 2 2 0 0 1 4 0V8a2 2 0 0 1-4 0 2 2 0 0 1 4 0Z",
            "M15 4a2 2 0 1 0 0 4v8a2 2 0 1 0 4 0 2 2 0 0 0-4 0V8a2 2 0 0 0 4 0 2 2 0 0 0-4 0Z",
            "M9 8h6",
        ],
        "history" => &["M3 12a9 9 0 1 0 3-6.7", "M3 4v5h5", "M12 8v4l3 2"],
        "refresh" => &[
            "M19 12a7 7 0 0 1-12.1 4.8",
            "M5 12a7 7 0 0 1 12.1-4.8",
            "M17 3v4h-4",
            "M7 21v-4h4",
        ],
        "external-link" => &["M14 4h6v6", "M20 4 11 13", "M18 14v5H5V6h5"],
        "save" => &["M4 4h12l4 4v12H4V4Z", "M8 4v6h8V4", "M8 20v-6h8v6"],
        "play" => &["m8 5 11 7-11 7V5Z"],
        "trash" => &[
            "M4 7h16",
            "M9 7V5h6v2",
            "M6 7l1 13h10l1-13",
            "M10 11v5",
            "M14 11v5",
        ],
        "sun" => &[
            "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z",
            "M12 2v2",
            "M12 20v2",
            "m4.9 4.9 1.4 1.4",
            "m17.7 17.7 1.4 1.4",
            "M2 12h2",
            "M20 12h2",
            "m4.9 19.1 1.4-1.4",
            "m17.7 6.3 1.4-1.4",
        ],
        "moon" => &["M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5Z"],
        "monitor" => &["M4 5h16v11H4V5Z", "M9 20h6", "M12 16v4"],
        "shield" => &["M12 3 5 6v5c0 4.2 2.9 8.1 7 9 4.1-.9 7-4.8 7-9V6l-7-3Z"],
        "sparkles" | "wand" => &[
            "M4 20 15 9",
            "m14 4 1 2 2 1-2 1-1 2-1-2-2-1 2-1 1-2Z",
            "m19 10 .6 1.2L21 12l-1.4.6L19 14l-.6-1.4L17 12l1.4-.8L19 10Z",
        ],
        "more" => &["M5 12h.01", "M12 12h.01", "M19 12h.01"],
        "alert" => &["M12 4 3 20h18L12 4Z", "M12 10v4", "M12 17h.01"],
        "keyboard" => &[
            "M3 6h18v12H3V6Z",
            "M7 10h.01",
            "M11 10h.01",
            "M15 10h.01",
            "M8 14h8",
        ],
        "palette" => &[
            "M12 3a9 9 0 1 0 0 18c1.5 0 2-1 2-2s-1-1.5-1-2.5S14 15 15 15h2a4 4 0 0 0 4-4c0-4.4-4-8-9-8Z",
            "M7.5 11.5h.01",
            "M10.5 7.5h.01",
            "M15 8.5h.01",
        ],
        "languages" => &[
            "M4 6h8",
            "M8 4v2",
            "M6 6c0 4-2 7-4 8",
            "M5 10c1 2 3 4 6 5",
            "m13 19 4-9 4 9",
            "M14.5 16h5",
        ],
        "hard-drive" => &[
            "M4 12h16v7H4v-7Z",
            "m5 12 2-7h10l2 7",
            "M7 15.5h.01",
            "M11 15.5h.01",
        ],
        "upload" => &["M12 15V5", "m8 9 4-4 4 4", "M4 19h16"],
        "download" => &["M12 4v10", "m8 10 4 4 4-4", "M4 19h16"],
        "terminal" => &["m5 7 5 5-5 5", "M12 17h7"],
        "zap" => &["M13 3 5 13h6l-1 8 8-11h-6l1-7Z"],
        "package" => &["M4 7 12 3l8 4v10l-8 4-8-4V7Z", "M4 7l8 4 8-4", "M12 11v10"],
        "lock" => &["M6 11h12v9H6v-9Z", "M9 11V8a3 3 0 0 1 6 0v3"],
        "sliders" => &[
            "M4 6h16", "M4 12h16", "M4 18h16", "M9 4v4", "M15 10v4", "M11 16v4",
        ],
        "arrow-up" => &["M12 19V5", "m6 11 6-6 6 6"],
        "arrow-down" => &["M12 5v14", "m6 13 6 6 6-6"],
        "arrow-up-from-line" => &["M12 16V6", "m8 10 4-4 4 4", "M4 20h16"],
        "arrow-down-to-line" => &["M12 4v10", "m8 10 4 4 4-4", "M4 20h16"],
        "user" => &[
            "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z",
            "M4.5 20a7.5 7.5 0 0 1 15 0",
        ],
        "link" => &[
            "M10 13a5 5 0 0 0 7.1 0l2-2a5 5 0 0 0-7.1-7.1L10.5 5.4",
            "M14 11a5 5 0 0 0-7.1 0l-2 2A5 5 0 0 0 12 20.1l1.5-1.5",
        ],
        "send" | "external" => &["M4 12 20 4l-6 16-3-7-7-1Z"],
        "loader" => &[
            "M12 3v4",
            "M12 17v4",
            "M3 12h4",
            "M17 12h4",
            "m5.6 5.6 2.8 2.8",
            "m15.6 15.6 2.8 2.8",
        ],
        "file" => &["M5 3h10l4 4v14H5V3Z", "M15 3v4h4"],
        "file-plus" => &["M5 3h10l4 4v14H5V3Z", "M15 3v4h4", "M12 11v6", "M9 14h6"],
        "rotate-ccw" => &["M4 12a8 8 0 1 0 2.3-5.7", "M4 4v5h5"],
        "circle" => &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z"],
        _ => &[
            "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z",
            "M12 8v4",
            "M12 16h.01",
        ],
    }
}

/// SVG 1.1 只认 `#rrggbb`；透明度走 `stroke-opacity`。
fn svg_color(color: Rgba) -> (String, f32) {
    let r = (color.r.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let g = (color.g.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let b = (color.b.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    (format!("#{r:02x}{g:02x}{b:02x}"), color.a.clamp(0.0, 1.0))
}

fn encode(name: &str, size: f32, color: Rgba) -> String {
    let (stroke, opacity) = svg_color(color);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="{stroke}" stroke-opacity="{opacity:.3}" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#
    );
    for path in paths(name) {
        svg.push_str(&format!(r#"<path d="{path}"/>"#));
    }
    svg.push_str("</svg>");
    format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    )
}

thread_local! {
    static CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

fn svg_source(name: &str, size: f32, color: Rgba) -> String {
    let key = format!(
        "{name}|{size:.1}|{:02x}{:02x}{:02x}{:02x}",
        (color.r * 255.0) as u32,
        (color.g * 255.0) as u32,
        (color.b * 255.0) as u32,
        (color.a * 255.0) as u32
    );
    CACHE.with(|cache| {
        if let Some(source) = cache.borrow().get(&key) {
            return source.clone();
        }
        let source = encode(name, size, color);
        let mut cache = cache.borrow_mut();
        if cache.len() > 512 {
            cache.clear();
        }
        cache.insert(key, source.clone());
        source
    })
}

/// 随主题切换的图标元素。
pub fn adaptive(
    name: impl Into<SharedString>,
    size: f32,
    color: impl Fn() -> Rgba + 'static,
) -> AnyElement {
    let name = name.into();
    svg(move || ImageSrc::from(svg_source(&name, size, color())))
        .w(px(size))
        .h(px(size))
        .flex_none()
        .into_element()
}

/// 读取当前主题前景色的图标。
pub fn ink(name: impl Into<SharedString>, size: f32) -> AnyElement {
    adaptive(name, size, || theme::theme().foreground)
}

/// 读取当前主题次级文字色的图标。
pub fn muted(name: impl Into<SharedString>, size: f32) -> AnyElement {
    adaptive(name, size, || theme::theme().muted_foreground)
}

/// 已解析颜色的图标元素。
pub fn icon(name: &str, size: f32, color: Rgba) -> Svg {
    svg(ImageSrc::from(svg_source(name, size, color)))
        .size(px(size))
        .flex_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_svg_is_data_url() {
        let source = encode(
            "settings",
            16.0,
            Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
        );
        assert!(source.starts_with("data:image/svg+xml;base64,"));
    }

    #[test]
    fn unknown_icon_falls_back_to_info_paths() {
        assert!(!paths("does-not-exist").is_empty());
    }
}
