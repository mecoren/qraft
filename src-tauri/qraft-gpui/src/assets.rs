//! 应用自有资产。
//!
//! gpui-kit 的 `AllAssets` 只带 Lucide 图标；Qraft 品牌 Logo 以内嵌字节补充，
//! 其余路径原样委托，避免为一张 SVG 复制整套图标目录。

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// 透明背景的品牌 Logo（单色路径，绘制时按 `text_color` 着色）。
const LOGO: &[u8] = include_bytes!("../../../assets/logo.svg");

/// Qraft 资产源：`brand/logo.svg` + gpui-kit 图标目录。
pub struct QraftAssets;

impl AssetSource for QraftAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == "brand/logo.svg" {
            return Ok(Some(Cow::Borrowed(LOGO)));
        }
        gpui::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui::assets::AllAssets.list(path)
    }
}
