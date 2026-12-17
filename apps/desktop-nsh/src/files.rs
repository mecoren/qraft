//! 原生文件交互：打开 / 保存对话框、拖放路径解析与扩展名路由。
//!
//! 对话框经 nsh 0.10 的 `pick_paths` / `pick_save_path`（系统原生 IFileDialog）；
//! 拖放经元素 `on_file_drop`，`file:` URI 用 `nsh_core::access::file_url_path`
//! 解码。所有入口最终汇聚到 [`open_path`]：按扩展名选择对应工具并载入工作区。

use std::path::{Path, PathBuf};

use nsh_core::{
    element::{FileDropEvent, pick_paths, pick_save_path},
    file_dialog::{FileFilter, OpenDialog, SaveDialog},
    prelude::*,
};

use crate::state::ToastKind;

/// 与 GPUI / Tauri 文件关联一致的扩展名分组（26 组 / 40 项）。
pub const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "json", "csv", "log", "xml", "yaml", "yml", "toml", "ini", "conf", "env", "js", "ts",
    "jsx", "tsx", "py", "rs", "go", "java", "c", "h", "cpp", "hpp", "sh", "bash", "sql", "vue",
    "svelte",
];
pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown"];
pub const PDF_EXTENSIONS: &[&str] = &["pdf"];
pub const OFFICE_EXTENSIONS: &[&str] = &[
    "docx", "docm", "doc", "xlsx", "xlsm", "xls", "xlsb", "ods", "pptx", "pptm", "ppt",
];
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

/// 小写扩展名（不含点）。
pub fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// 文件展示名（无文件名时回退完整路径）。
pub fn file_title(path: &Path) -> String {
    path.file_name()
        .and_then(std::ffi::OsStr::to_str)
        .map_or_else(|| path.display().to_string(), str::to_owned)
}

/// 按扩展名决定默认打开工具（与 Tauri / GPUI 文件关联同口径）。
pub fn tool_for_path(path: &Path) -> &'static str {
    let ext = extension_of(path);
    if MARKDOWN_EXTENSIONS.contains(&ext.as_str()) {
        "markdown_editor"
    } else if PDF_EXTENSIONS.contains(&ext.as_str()) {
        "pdf_editor"
    } else if OFFICE_EXTENSIONS.contains(&ext.as_str()) {
        "office_editor"
    } else if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        "image_metadata"
    } else {
        "text_editor"
    }
}

/// 文件是否可作为纯文本载入编辑器。
pub fn is_text_extension(ext: &str) -> bool {
    TEXT_EXTENSIONS.contains(&ext)
        || !IMAGE_EXTENSIONS.contains(&ext)
            && !PDF_EXTENSIONS.contains(&ext)
            && !OFFICE_EXTENSIONS.contains(&ext)
}

/// 弹出系统打开对话框（可多选），异步回调选中路径；取消不触发。
pub fn choose_files(
    title: &'static str,
    filter_name: &'static str,
    extensions: &[&'static str],
    multiple: bool,
    on_pick: impl FnOnce(Vec<PathBuf>) + 'static,
) {
    let mut dialog = OpenDialog::files().title(crate::i18n::tr(title));
    if multiple {
        dialog = dialog.multiple(true);
    }
    if !extensions.is_empty() {
        dialog = dialog.filter(FileFilter::new(
            crate::i18n::tr(filter_name),
            extensions.iter().copied(),
        ));
    }
    spawn(async move {
        match pick_paths(dialog).await {
            Ok(Some(paths)) if !paths.is_empty() => on_pick(paths),
            Ok(_) => {}
            Err(error) => crate::state::toast(ToastKind::Error, error),
        }
    });
}

/// 弹出系统文件夹选择对话框。
pub fn choose_folder(on_pick: impl FnOnce(PathBuf) + 'static) {
    let dialog = OpenDialog::folders().title(crate::i18n::tr("选择文件夹"));
    spawn(async move {
        match pick_paths(dialog).await {
            Ok(Some(paths)) => {
                if let Some(path) = paths.into_iter().next() {
                    on_pick(path);
                }
            }
            Ok(None) => {}
            Err(error) => crate::state::toast(ToastKind::Error, error),
        }
    });
}

/// 弹出系统保存对话框，异步回调目标路径；取消不触发。
pub fn save_file(
    default_name: &str,
    filter_name: &'static str,
    extensions: &[&'static str],
    on_pick: impl FnOnce(PathBuf) + 'static,
) {
    let mut dialog = SaveDialog::new()
        .title(crate::i18n::tr("另存为"))
        .file_name(default_name);
    if !extensions.is_empty() {
        dialog = dialog.filter(FileFilter::new(
            crate::i18n::tr(filter_name),
            extensions.iter().copied(),
        ));
    }
    spawn(async move {
        match pick_save_path(dialog).await {
            Ok(Some(path)) => on_pick(path),
            Ok(None) => {}
            Err(error) => crate::state::toast(ToastKind::Error, error),
        }
    });
}

/// 拖放事件中的本地路径（`file:` URI 解码，忽略网络链接与无效 URI）。
pub fn dropped_paths(event: &FileDropEvent) -> Vec<PathBuf> {
    event
        .uris
        .iter()
        .filter_map(|uri| nsh_core::access::file_url_path(uri))
        .collect()
}

/// 当前不存在时追加扩展名。
pub fn ensure_extension(path: PathBuf, extension: &str) -> PathBuf {
    if extension.is_empty() || !extension_of(&path).is_empty() {
        return path;
    }
    let mut os = path.into_os_string();
    os.push(".");
    os.push(extension);
    PathBuf::from(os)
}

/// 读取文件字节，超过 `max_bytes` 返回可读错误。
pub fn read_bytes(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|error| format!("读取文件失败: {error}"))?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{}: {} > {}",
            crate::i18n::tr("文件过大"),
            crate::tools::format_bytes(metadata.len()),
            crate::tools::format_bytes(max_bytes)
        ));
    }
    std::fs::read(path).map_err(|error| format!("读取文件失败: {error}"))
}

/// 读取文本文件（UTF-8，非法字节用替换字符）。
pub fn read_text(path: &Path, max_bytes: u64) -> Result<String, String> {
    let bytes = read_bytes(path, max_bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 写入文件字节并弹 Toast；失败返回错误。
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, bytes).map_err(|error| format!("写入文件失败: {error}"))
}

/// 打开本地路径：路由到默认工具并载入对应工作区。
pub fn open_path(path: PathBuf) {
    crate::tools::open_external_path(path);
}

/// 处理拖放：有路径则打开第一个文件并返回 true。
#[allow(dead_code)]
pub fn handle_drop(event: &FileDropEvent) -> bool {
    let paths = dropped_paths(event);
    if let Some(path) = paths.into_iter().next() {
        open_path(path);
        return true;
    }
    false
}

/// 当前工具是否接受该文件（按扩展名）。
pub fn tool_accepts_file(tool_id: &str, path: &Path) -> bool {
    let ext = extension_of(path);
    match tool_id {
        "text_editor" => is_text_extension(&ext),
        "markdown_editor" => MARKDOWN_EXTENSIONS.contains(&ext.as_str()) || is_text_extension(&ext),
        "pdf_editor" => PDF_EXTENSIONS.contains(&ext.as_str()),
        "office_editor" => OFFICE_EXTENSIONS.contains(&ext.as_str()),
        "image_metadata"
        | "image_converter"
        | "png_compressor"
        | "color_blindness_simulator"
        | "qrcode_tool" => IMAGE_EXTENSIONS.contains(&ext.as_str()),
        "video_to_gif" => {
            IMAGE_EXTENSIONS.contains(&ext.as_str())
                || matches!(
                    ext.as_str(),
                    "mp4" | "mov" | "avi" | "wmv" | "mkv" | "webm" | "m4v"
                )
        }
        "folder_analyzer" => path.is_dir(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_extensions_to_expected_tools() {
        assert_eq!(tool_for_path(Path::new("note.md")), "markdown_editor");
        assert_eq!(tool_for_path(Path::new("paper.PDF")), "pdf_editor");
        assert_eq!(tool_for_path(Path::new("book.xlsx")), "office_editor");
        assert_eq!(tool_for_path(Path::new("photo.png")), "image_metadata");
        assert_eq!(tool_for_path(Path::new("main.rs")), "text_editor");
        assert_eq!(tool_for_path(Path::new("README")), "text_editor");
    }

    #[test]
    fn ensure_extension_only_appends_when_missing() {
        assert_eq!(
            ensure_extension(PathBuf::from("out"), "md"),
            PathBuf::from("out.md")
        );
        assert_eq!(
            ensure_extension(PathBuf::from("out.html"), "md"),
            PathBuf::from("out.html")
        );
    }

    #[test]
    fn tool_accepts_file_matches_input_kind() {
        assert!(tool_accepts_file("text_editor", Path::new("a.txt")));
        assert!(!tool_accepts_file("pdf_editor", Path::new("a.txt")));
        assert!(tool_accepts_file("pdf_editor", Path::new("a.pdf")));
        assert!(tool_accepts_file("office_editor", Path::new("a.docx")));
        assert!(tool_accepts_file("image_converter", Path::new("a.png")));
    }
}
