//! Qraft 原生扩展（nshm）：工具引擎、文件、文档工作区与平台能力。
//!
//! TSX 应用通过 `qraft-native` 调用本模块：`bootstrap` 提供目录/规格/偏好启动数据，
//! `request` 承载工具执行、文件对话框、PDF/Office 渲染与保存等异步路由。所有界面
//! 留在 `src/` 的 TSX 中，本 crate 只做原生与重计算。

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
#![allow(
    clippy::pedantic,
    clippy::nursery,
    clippy::redundant_closure,
    clippy::explicit_counter_loop,
    clippy::semicolon_if_nothing_returned,
    clippy::redundant_closure_for_method_calls,
    clippy::module_name_repetitions
)]

mod bridge;
mod catalog;
mod file_assoc;
mod files;
mod fonts;
mod i18n;
mod image_preview;
mod ip_lookup;
mod logic;
mod platform;
#[allow(dead_code)]
#[path = "../../../../desktop-gpui/src/state/prefs.rs"]
mod prefs;
mod store;
mod tools;
mod workspaces;

use nsh_core::prelude::*;

/// 应用导出的 Rust 能力集合，TSX 从 `qraft-native` 导入。
#[native_module("qraft-native")]
fn native(registry: &mut Registry) {
    registry.module::<Qraft>();
}

/// Qraft 原生能力模块。
#[module]
pub struct Qraft;

#[module]
impl Qraft {
    /// 翻译文案（i18n key 或中文原文），en 模式查生成表，未命中回退原文。
    pub fn tr(key: String) -> String {
        i18n::tr_key(&key).to_owned()
    }

    /// 切换 Rust 侧当前语言（影响工具错误动态翻译与默认示例文案）。
    pub fn set_language(lang: String) {
        bridge::set_language(&lang);
    }

    /// 启动引导数据（JSON）：目录、分类、工具规格、偏好、文件关联与窗口状态。
    pub fn bootstrap() -> String {
        bridge::bootstrap()
    }

    /// 系统高对比配色（JSON）：`{"active":bool,"window":...,"text":...}`；未开启时 `active=false`。
    pub fn system_contrast() -> String {
        platform::system_contrast_json()
    }

    /// 按扩展名选择默认工具 id（与 Tauri / GPUI 文件关联同口径）。
    pub fn route_tool(path: String) -> String {
        files::tool_for_path(std::path::Path::new(&path)).to_owned()
    }

    /// 按路径 / 扩展名推断编辑器语言名。
    pub fn language_for_path(path: String) -> String {
        bridge::language_for_path(&path)
    }

    /// 当前工具是否接受拖入 / 选中的文件。
    pub fn accepts_file(tool_id: String, path: String) -> bool {
        files::tool_accepts_file(&tool_id, std::path::Path::new(&path))
    }

    /// 文件展示名（无文件名时回退完整路径）。
    pub fn file_title(path: String) -> String {
        files::file_title(std::path::Path::new(&path))
    }

    /// 小写扩展名（不含点）。
    pub fn extension_of(path: String) -> String {
        files::extension_of(std::path::Path::new(&path))
    }

    /// 解码 `file:` 拖放 URI（无效 URI 返回空串）。
    pub fn decode_drop_uri(uri: String) -> String {
        files::dropped_path(&uri)
            .map(|path| path.display().to_string())
            .unwrap_or_default()
    }

    /// 读取环境变量（视觉验证 / 冒烟 / 性能脚本钩子）。
    pub fn env(name: String) -> String {
        std::env::var(name).unwrap_or_default()
    }

    /// 路径是否为已存在的文件（启动参数过滤；目录与非路径参数返回 false）。
    pub fn path_is_file(path: String) -> bool {
        std::path::Path::new(&path).is_file()
    }

    /// 字节数可读格式（B / KB / MB）。
    pub fn format_bytes(bytes: u64) -> String {
        files::format_bytes(bytes)
    }

    /// 编辑器语言服务（同步小请求）：`{"action":"symbols|definition|completions|diagnostics|hover","text":...,"language":...,"offset":...}`。
    pub fn lang_service(request: String) -> String {
        bridge::lang_service(&request)
    }

    /// 异步路由：工具执行、文件对话框、工作区持久化、PDF/Office 会话等。
    ///
    /// # Errors
    ///
    /// 路由未知、参数非法或底层操作失败时返回可读错误。
    pub async fn request(route: String, body: String) -> Result<String, String> {
        bridge::request(route, body).await
    }
}
