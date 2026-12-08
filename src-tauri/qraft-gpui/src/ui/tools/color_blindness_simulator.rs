//! 色盲模拟（GPUI 视图）：按 Viénot 1999 矩阵在线性 sRGB 域逐像素变换。
//!
//! 图片经 `image` 解码后限制在 1200px 内（与原 Tauri 实现同口径），
//! 原图与模拟图都以 `RenderImage` 交给 gpui 绘制；保存走 rfd + image 编码。

#![allow(clippy::option_if_let_else)]

use std::sync::Arc;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::{
    AnyElement, App, Context, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderImage, Styled, StyledImage, Window, div, px,
};
use image::RgbaImage;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const MAX_IMAGE_EDGE: u32 = 1200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Deficiency {
    #[default]
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl Deficiency {
    const ALL: [Self; 3] = [Self::Protanopia, Self::Deuteranopia, Self::Tritanopia];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Protanopia => "tools.color_blindness_simulator.deficiency_protanopia",
            Self::Deuteranopia => "tools.color_blindness_simulator.deficiency_deuteranopia",
            Self::Tritanopia => "tools.color_blindness_simulator.deficiency_tritanopia",
        }
    }

    /// Viénot 1999 近似矩阵（sRGB 线性域，行主序）。
    const fn matrix(self) -> [[f64; 3]; 3] {
        match self {
            Self::Protanopia => [
                [0.112_38, 0.887_62, 0.0],
                [0.112_38, 0.887_62, 0.0],
                [0.004_01, -0.004_01, 1.0],
            ],
            Self::Deuteranopia => [
                [0.292_75, 0.707_25, 0.0],
                [0.292_75, 0.707_25, 0.0],
                [-0.022_34, 0.022_34, 1.0],
            ],
            Self::Tritanopia => [
                [1.0, 0.144_61, -0.144_61],
                [0.0, 0.859_24, 0.140_76],
                [0.0, 0.859_24, 0.140_76],
            ],
        }
    }
}

/// 视图内错误：保存 i18n 键与可选插值，渲染时按当前语言格式化。
struct ViewError {
    key: &'static str,
    message: Option<String>,
}

struct Simulation {
    deficiency: Deficiency,
    pixels: RgbaImage,
    image: Arc<RenderImage>,
}

pub struct ColorBlindnessView {
    original_pixels: Option<RgbaImage>,
    original_image: Option<Arc<RenderImage>>,
    /// 三种色觉缺陷同屏展示；重建时一次算完。
    simulations: Vec<Simulation>,
    error: Option<ViewError>,
}

impl ColorBlindnessView {
    pub const fn new(_lang: Lang, _window: &mut Window, _cx: &mut Context<ToolView>) -> Self {
        Self {
            original_pixels: None,
            original_image: None,
            simulations: Vec::new(),
            error: None,
        }
    }

    fn pick_image(&mut self, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
            )
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(ViewError {
                    key: "tools.color_blindness_simulator.read_failed",
                    message: Some(error.to_string()),
                });
                cx.notify();
                return;
            }
        };
        let decoded = match image::load_from_memory(&bytes) {
            Ok(image) => image,
            Err(error) => {
                self.error = Some(ViewError {
                    key: "tools.color_blindness_simulator.error_image_load",
                    message: Some(error.to_string()),
                });
                cx.notify();
                return;
            }
        };
        let rgba = decoded.thumbnail(MAX_IMAGE_EDGE, MAX_IMAGE_EDGE).to_rgba8();
        self.original_image = Some(render_image(&rgba));
        self.original_pixels = Some(rgba);
        self.error = None;
        self.rebuild_simulation();
        cx.notify();
    }

    /// 从拖放的图片文件读取并重建模拟结果（对齐 Tauri 的 drop zone）。
    pub fn load_path(&mut self, path: &std::path::Path, cx: &mut Context<ToolView>) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(ViewError {
                    key: "tools.color_blindness_simulator.read_failed",
                    message: Some(error.to_string()),
                });
                cx.notify();
                return;
            }
        };
        let decoded = match image::load_from_memory(&bytes) {
            Ok(image) => image,
            Err(error) => {
                self.error = Some(ViewError {
                    key: "tools.color_blindness_simulator.error_image_load",
                    message: Some(error.to_string()),
                });
                cx.notify();
                return;
            }
        };
        let rgba = decoded.thumbnail(MAX_IMAGE_EDGE, MAX_IMAGE_EDGE).to_rgba8();
        self.original_image = Some(render_image(&rgba));
        self.original_pixels = Some(rgba);
        self.error = None;
        self.rebuild_simulation();
        cx.notify();
    }

    /// 从剪贴板读取图片并重建模拟结果。
    ///
    /// 粘贴入口只保留事件通道（对齐 Tauri 的 onPaste）；壳层暂未转发
    /// Ctrl+V 图片事件，因此这里先允许未调用，避免配置栏出现额外按钮。
    #[allow(dead_code)]
    pub fn load_clipboard(&mut self, cx: &mut Context<ToolView>) {
        let Some(rgba) = config::clipboard_rgba() else {
            self.error = Some(ViewError {
                key: "tools.color_blindness_simulator.error_image_load",
                message: None,
            });
            cx.notify();
            return;
        };
        let rgba = image::DynamicImage::ImageRgba8(rgba)
            .thumbnail(MAX_IMAGE_EDGE, MAX_IMAGE_EDGE)
            .to_rgba8();
        self.original_image = Some(render_image(&rgba));
        self.original_pixels = Some(rgba);
        self.error = None;
        self.rebuild_simulation();
        cx.notify();
    }

    fn rebuild_simulation(&mut self) {
        let Some(source) = self.original_pixels.as_ref() else {
            self.simulations.clear();
            return;
        };
        self.simulations = Deficiency::ALL
            .into_iter()
            .map(|deficiency| {
                let pixels = simulate_pixels(source, deficiency);
                let image = render_image(&pixels);
                Simulation {
                    deficiency,
                    pixels,
                    image,
                }
            })
            .collect();
    }

    fn save_simulated(&mut self, index: usize, cx: &mut Context<ToolView>) {
        let Some(simulation) = self.simulations.get(index) else {
            return;
        };
        let name = match simulation.deficiency {
            Deficiency::Protanopia => "protanopia.png",
            Deficiency::Deuteranopia => "deuteranopia.png",
            Deficiency::Tritanopia => "tritanopia.png",
        };
        let picked = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name(name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        match image::DynamicImage::ImageRgba8(simulation.pixels.clone()).save(&path) {
            Ok(()) => self.error = None,
            Err(error) => {
                self.error = Some(ViewError {
                    key: "tools.base64_codec.save_failed",
                    message: Some(error.to_string()),
                });
            }
        }
        cx.notify();
    }

    fn image_body(image: Arc<RenderImage>) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .p(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                gpui::img(image)
                    .max_w_full()
                    .max_h_full()
                    .object_fit(gpui::ObjectFit::Contain),
            )
            .into_any_element()
    }

    /// 空结果格：EyeOff 图标 + 可选提示，与 Tauri 空态四宫格同构。
    fn empty_cell(text: Option<&'static str>, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let mut cell = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path("eye-off"))
                    .size(px(32.))
                    .text_color(theme.muted_foreground),
            );
        if let Some(text) = text {
            cell = cell.child(
                div()
                    .max_w(px(420.))
                    .px(px(24.))
                    .text_center()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(text),
            );
        }
        cell.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let rows = vec![config::config_row(
            i18n::t(lang, "tools.color_blindness_simulator.source_title"),
            Some(i18n::t(
                lang,
                "tools.color_blindness_simulator.only_image_files",
            )),
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    Button::new("cb-choose-image")
                        .small()
                        .label(i18n::t(
                            lang,
                            "tools.color_blindness_simulator.choose_image",
                        ))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.color_blindness_mut() {
                                view.pick_image(cx);
                            }
                        })),
                )
                .into_any_element(),
            cx,
        )];

        let error = self.error.as_ref().map(|error| {
            error.message.as_ref().map_or_else(
                || config::error_banner(i18n::t(lang, error.key), cx),
                |message| {
                    config::error_banner(
                        &i18n::t_with(lang, error.key, &[("message", message)]),
                        cx,
                    )
                },
            )
        });

        // 四宫格常驻：空态也渲染 2×2，原图格给拖放提示，其余格显示 EyeOff。
        let mut grid = div()
            .id("color-blindness-grid")
            .grid()
            .grid_cols(2)
            .grid_rows(2)
            .gap(px(12.))
            .flex_1()
            .min_h_0()
            .p(px(12.));
        let original_body = self.original_image.as_ref().map_or_else(
            || {
                Self::empty_cell(
                    Some(i18n::t(
                        lang,
                        "tools.color_blindness_simulator.dropzone_hint",
                    )),
                    cx,
                )
            },
            |original| Self::image_body(original.clone()),
        );
        grid = grid.child(config::text_pane(
            i18n::t(lang, "tools.color_blindness_simulator.original").to_string(),
            Vec::new(),
            original_body,
            cx,
        ));
        for (index, deficiency) in Deficiency::ALL.into_iter().enumerate() {
            let simulation = self
                .simulations
                .get(index)
                .filter(|simulation| simulation.deficiency == deficiency);
            let actions = if simulation.is_some() {
                vec![
                    Button::new(gpui::SharedString::from(format!("cb-save-{index}")))
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.color_blindness_simulator.save"))
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.color_blindness_mut() {
                                view.save_simulated(index, cx);
                            }
                        }))
                        .into_any_element(),
                ]
            } else {
                Vec::new()
            };
            let body = simulation.map_or_else(
                || Self::empty_cell(None, cx),
                |simulation| Self::image_body(simulation.image.clone()),
            );
            grid = grid.child(config::text_pane(
                i18n::t(lang, deficiency.label_key()).to_string(),
                actions,
                body,
                cx,
            ));
        }

        let highlight = theme.primary.opacity(0.05);
        div()
            .id("color-blindness-simulator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .drag_over::<ExternalPaths>(move |style, _paths, _window, _cx| style.bg(highlight))
            .on_drop(config::drop_paths(cx, |this, path, _window, cx| {
                if let Some(view) = this.color_blindness_mut() {
                    view.load_path(&path, cx);
                }
            }))
            .child(config::config_section("", rows, cx))
            .children(error)
            .child(grid)
            .into_any_element()
    }
}

/// RGBA → gpui `RenderImage`（gpui 期望 BGRA 字节序，逐像素交换 R/B）。
fn render_image(rgba: &RgbaImage) -> Arc<RenderImage> {
    let mut bgra = rgba.clone();
    for pixel in bgra.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        pixel.0 = [b, g, r, a];
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]))
}

// ============================================================
// 纯模拟逻辑
// ============================================================

fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn linear_to_srgb(value: f64) -> u8 {
    let c = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        value.powf(1.0 / 2.4).mul_add(1.055, -0.055)
    };
    // c 已 clamp 到 0..=1，乘 255 后 round 不会越界
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    byte
}

/// 对整张图应用色觉缺陷矩阵；alpha 原样保留。
fn simulate_pixels(source: &RgbaImage, deficiency: Deficiency) -> RgbaImage {
    let matrix = deficiency.matrix();
    let mut output = source.clone();
    for pixel in output.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let r = srgb_to_linear(f64::from(r) / 255.0);
        let g = srgb_to_linear(f64::from(g) / 255.0);
        let b = srgb_to_linear(f64::from(b) / 255.0);
        let transform = |row: [f64; 3]| -> u8 {
            linear_to_srgb(row[0].mul_add(r, row[1].mul_add(g, row[2] * b)))
        };
        pixel.0 = [
            transform(matrix[0]),
            transform(matrix[1]),
            transform(matrix[2]),
            a,
        ];
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn pixel(rgba: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(1, 1, Rgba(rgba))
    }

    #[test]
    fn matrices_rows_sum_to_one() {
        for deficiency in Deficiency::ALL {
            for row in deficiency.matrix() {
                let sum = row[0] + row[1] + row[2];
                assert!((sum - 1.0).abs() < 1e-4, "{deficiency:?}: {row:?}");
            }
        }
    }

    #[test]
    fn grayscale_is_preserved() {
        let source = pixel([128, 128, 128, 255]);
        for deficiency in Deficiency::ALL {
            let output = simulate_pixels(&source, deficiency);
            let [r, g, b, a] = output.get_pixel(0, 0).0;
            assert!(r.abs_diff(128) <= 1, "{deficiency:?}: {r}");
            assert!(g.abs_diff(128) <= 1, "{deficiency:?}: {g}");
            assert!(b.abs_diff(128) <= 1, "{deficiency:?}: {b}");
            assert_eq!(a, 255);
        }
    }

    #[test]
    fn protanopia_suppresses_red_channel() {
        let output = simulate_pixels(&pixel([255, 0, 0, 255]), Deficiency::Protanopia);
        let [r, g, b, _] = output.get_pixel(0, 0).0;
        assert!(r < 128, "red should be damped: {r}");
        assert_eq!(r, g, "protanopia rows mirror red into green");
        assert!(b < 32, "blue barely picks up red leakage: {b}");
    }

    #[test]
    fn alpha_is_preserved() {
        let output = simulate_pixels(&pixel([10, 200, 30, 77]), Deficiency::Deuteranopia);
        assert_eq!(output.get_pixel(0, 0).0[3], 77);
    }
}
