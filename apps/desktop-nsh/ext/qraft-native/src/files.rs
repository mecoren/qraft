//! 原生文件交互：系统打开 / 保存 / 文件夹对话框、拖放路径解析、文件读写与扩展名路由。
//!
//! 对话框经 nsh 的 `file_dialog()`（系统原生 IFileDialog），由
//! `bridge` 的异步路由 await 结果；拖放 URI 用 `nsh_core::access::file_url_path`
//! 解码。所有入口最终汇聚到路由函数，TSX 侧据此打开对应工作区。

use std::path::{Path, PathBuf};

use nsh_core::{element::file_dialog, file_dialog::FileFilter};
use serde::Deserialize;

use crate::i18n::tr;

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

/// 文件对话框请求（TSX → bridge）。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OpenRequest {
    pub title: String,
    pub filter_name: String,
    pub extensions: Vec<String>,
    pub multiple: bool,
}

/// 保存对话框请求（TSX → bridge）。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SaveRequest {
    pub title: String,
    pub default_name: String,
    pub filter_name: String,
    pub extensions: Vec<String>,
}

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

/// 弹出系统打开文件对话框（可多选）。
///
/// # Errors
///
/// 平台无法显示对话框时返回可读错误；用户取消返回 `Ok(None)`。
pub async fn choose_files(request: OpenRequest) -> Result<Option<Vec<PathBuf>>, String> {
    let mut dialog = file_dialog().title(tr_string(&request.title));
    if !request.extensions.is_empty() {
        dialog = dialog.filter(FileFilter::new(
            tr_string(&request.filter_name),
            request.extensions,
        ));
    }
    if request.multiple {
        match dialog.open_files().await {
            Ok(paths) if !paths.is_empty() => Ok(Some(paths)),
            Ok(_) => Ok(None),
            Err(error) => Err(error),
        }
    } else {
        match dialog.open_file().await {
            Ok(Some(path)) => Ok(Some(vec![path])),
            Ok(None) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// 弹出系统文件夹选择对话框。
///
/// # Errors
///
/// 平台无法显示对话框时返回可读错误；用户取消返回 `Ok(None)`。
pub async fn choose_folder(title: &str) -> Result<Option<PathBuf>, String> {
    let dialog = file_dialog().title(tr_string(title));
    match dialog.open_folder().await {
        Ok(path) => Ok(path),
        Err(error) => Err(error),
    }
}

/// 弹出系统保存对话框。
///
/// # Errors
///
/// 平台无法显示对话框时返回可读错误；用户取消返回 `Ok(None)`。
pub async fn save_file(request: SaveRequest) -> Result<Option<PathBuf>, String> {
    let mut dialog = file_dialog()
        .title(tr_string(&request.title))
        .file_name(request.default_name);
    if !request.extensions.is_empty() {
        dialog = dialog.filter(FileFilter::new(
            tr_string(&request.filter_name),
            request.extensions,
        ));
    }
    match dialog.save_file().await {
        Ok(path) => Ok(path),
        Err(error) => Err(error),
    }
}

fn tr_string(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        crate::i18n::tr_key(text).to_owned()
    }
}

/// 拖放事件中的本地路径（`file:` URI 解码，忽略网络链接与无效 URI）。
pub fn dropped_paths(uris: &[String]) -> Vec<PathBuf> {
    uris.iter()
        .filter_map(|uri| nsh_core::access::file_url_path(uri))
        .collect()
}

/// 解码单个拖放 URI / 路径。
pub fn dropped_path(uri: &str) -> Option<PathBuf> {
    nsh_core::access::file_url_path(uri).or_else(|| {
        let path = PathBuf::from(uri);
        path.is_absolute().then_some(path)
    })
}

/// 读取文件字节，超过 `max_bytes` 返回可读错误。
///
/// # Errors
///
/// 读取失败或超过上限时返回可读错误。
pub fn read_bytes(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|error| format!("读取文件失败: {error}"))?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{}: {} > {}",
            tr("文件过大"),
            format_bytes(metadata.len()),
            format_bytes(max_bytes)
        ));
    }
    std::fs::read(path).map_err(|error| format!("读取文件失败: {error}"))
}

/// 读取文本文件（UTF-8，非法字节用替换字符）。
///
/// # Errors
///
/// 读取失败或超过上限时返回可读错误。
pub fn read_text(path: &Path, max_bytes: u64) -> Result<String, String> {
    let bytes = read_bytes(path, max_bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 采样前 8 KiB 判定是否像二进制文件（含 NUL 字节或超过 10% 控制字符）。
#[must_use]
pub fn looks_binary(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(8192)];
    if sample.contains(&0) {
        return true;
    }
    if sample.is_empty() {
        return false;
    }
    let control = sample
        .iter()
        .filter(|&&byte| byte < 0x09 || (0x0E..0x20).contains(&byte))
        .count();
    control * 10 > sample.len()
}

/// 写入文件字节（自动创建父目录）。
///
/// # Errors
///
/// 创建目录或写入失败时返回可读错误。
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, bytes).map_err(|error| format!("写入文件失败: {error}"))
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
        "hash_calculator" | "gzip_codec" | "base64_codec" => !path.is_dir(),
        "folder_analyzer" => path.is_dir(),
        _ => false,
    }
}

/// 字节数可读格式（B / KB / MB）。
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB {
        format!("{:.2} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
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
    fn tool_accepts_file_matches_input_kind() {
        assert!(tool_accepts_file("text_editor", Path::new("a.txt")));
        assert!(!tool_accepts_file("pdf_editor", Path::new("a.txt")));
        assert!(tool_accepts_file("pdf_editor", Path::new("a.pdf")));
        assert!(tool_accepts_file("office_editor", Path::new("a.docx")));
        assert!(tool_accepts_file("image_converter", Path::new("a.png")));
        assert!(tool_accepts_file("hash_calculator", Path::new("a.bin")));
        assert!(tool_accepts_file("gzip_codec", Path::new("a.gz")));
        assert!(tool_accepts_file("base64_codec", Path::new("a.pdf")));
        assert!(!tool_accepts_file("base64_codec", Path::new(".")));
    }

    #[test]
    fn formats_bytes_in_human_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.00 MB");
    }

    #[test]
    fn detects_binary_samples() {
        assert!(!looks_binary(b"plain text\nwith lines\n"));
        assert!(!looks_binary(b""));
        assert!(looks_binary(b"PNG\0\x01\x02"));
        assert!(looks_binary(&[0x01_u8; 16]));
    }
}
