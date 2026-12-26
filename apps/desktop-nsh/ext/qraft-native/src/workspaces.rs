//! 文档工作区逻辑：编辑器工作区持久化、Markdown Mermaid/HTML、PDF 与 Office 会话。
//!
//! 重数据（PDF/Office 原文件字节、渲染位图缓存）留在 Rust 内存，经 `bridge` 暴露给
//! TSX 界面；UI 状态由 TSX 信号持有，保存/导出时回传必要字段。

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::files;
use crate::i18n::tr;
use crate::logic::office::{OfficeDoc, OfficeFormat, SheetData, Workbook, plain_text, sheet_csv};
use crate::logic::pdf::{PdfDoc, PdfInfo};
use crate::logic::pdf_form::{self, FieldKind, FormField};
use crate::logic::pdf_overlay::{self, OverlayItem, OverlayKind};

pub const MAX_EDITOR_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_PDF_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_OFFICE_BYTES: u64 = 100 * 1024 * 1024;
pub const ZOOM_MIN: u16 = 50;
pub const ZOOM_MAX: u16 = 300;

const WORKSPACE_MAX_CHARS: usize = 200_000;
const SIDEBAR_MIN: f32 = 140.0;
const SIDEBAR_MAX: f32 = 360.0;
const SIDEBAR_DEFAULT: f32 = 200.0;
const OUTLINE_WIDTH_DEFAULT: f32 = 220.0;
const OUTLINE_WIDTH_MIN: f32 = 160.0;
const OUTLINE_WIDTH_MAX: f32 = 420.0;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn clamp_sidebar_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
    } else {
        SIDEBAR_DEFAULT
    }
}

fn clamp_outline_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(OUTLINE_WIDTH_MIN, OUTLINE_WIDTH_MAX)
    } else {
        OUTLINE_WIDTH_DEFAULT
    }
}

/* =============================== 编辑器工作区 =============================== */

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceTab {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    draft: String,
    #[serde(default)]
    dirty: bool,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    auto_title: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    language: Option<String>,
    #[serde(default = "default_true")]
    language_auto: bool,
    #[serde(default)]
    word_wrap: Option<bool>,
    #[serde(default)]
    indent: Option<Value>,
    #[serde(default)]
    encoding: Option<String>,
    #[serde(default)]
    eol: Option<String>,
    #[serde(default)]
    large_file: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mtime_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved_content: Option<String>,
}

const fn default_true() -> bool {
    true
}

fn editor_workspace_path() -> PathBuf {
    if let Ok(path) = std::env::var("QRAFT_NSH_WORKSPACE") {
        return PathBuf::from(path);
    }
    qraft_runtime::paths::data_dir().join("editor-workspace.json")
}

/// 按路径 / 扩展名推断编辑器语言名。
pub fn language_for_path(path: &Path) -> &'static str {
    if let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) {
        let lower = name.to_ascii_lowercase();
        if lower == "dockerfile" {
            return "dockerfile";
        }
        if lower == "makefile" {
            return "makefile";
        }
    }
    match files::extension_of(path).as_str() {
        "rs" => "rust",
        "ts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "py" => "python",
        "go" => "go",
        "java" => "java",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "cpp",
        "cs" => "csharp",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "kt" => "kotlin",
        "lua" => "lua",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "xml" => "xml",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "vue" => "vue",
        "svelte" => "svelte",
        "md" | "markdown" => "markdown",
        "sh" | "bash" | "zsh" => "bash",
        "sql" => "sql",
        "ini" | "conf" | "env" => "ini",
        _ => "plaintext",
    }
}

/// 读取 `editor-workspace.json`（GPUI 同格式），返回归一化后的标签、激活索引与侧栏状态。
pub fn load_editor_workspace() -> Value {
    let path = editor_workspace_path();
    let root: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}));
    let tabs: Vec<WorkspaceTab> = root
        .get("tabs")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let active = root.get("active").and_then(Value::as_u64).unwrap_or(0);
    let sidebar_visible = root
        .get("sidebarVisible")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let sidebar_width = clamp_sidebar_width(
        root.get("sidebarWidth")
            .and_then(Value::as_f64)
            .map_or(SIDEBAR_DEFAULT, |value| value as f32),
    );
    let normalized: Vec<Value> = tabs
        .into_iter()
        .map(|tab| {
            let title = tab
                .title
                .or(tab.auto_title)
                .or_else(|| {
                    tab.path
                        .as_deref()
                        .map(|path| files::file_title(Path::new(path)))
                })
                .unwrap_or_else(|| tr("未命名.txt").to_owned());
            let language = tab
                .language
                .filter(|value| !value.is_empty() && value != "plaintext")
                .or_else(|| {
                    tab.path
                        .as_deref()
                        .map(|path| language_for_path(Path::new(path)).to_owned())
                })
                .unwrap_or_else(|| "plaintext".to_owned());
            let saved_content = tab.saved_content.unwrap_or_else(|| {
                if tab.dirty {
                    String::new()
                } else {
                    tab.draft.clone()
                }
            });
            json!({
                "path": tab.path,
                "draft": tab.draft,
                "dirty": tab.dirty,
                "title": title,
                "pinned": tab.pinned,
                "language": language,
                "languageAuto": tab.language_auto,
                "wordWrap": tab.word_wrap,
                "indent": tab.indent,
                "encoding": tab.encoding.unwrap_or_else(|| "utf-8".to_owned()),
                "eol": tab.eol.unwrap_or_else(|| "lf".to_owned()),
                "largeFile": tab.large_file,
                "mtimeMs": tab.mtime_ms.unwrap_or(0.0),
                "savedContent": saved_content,
            })
        })
        .collect();
    let folders: Vec<String> = root
        .get("folders")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .or_else(|| {
            root.get("folder")
                .and_then(Value::as_str)
                .map(|value| vec![value.to_owned()])
        })
        .unwrap_or_default();
    let expanded_dirs: Vec<String> = root
        .get("expandedDirs")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    json!({
        "tabs": normalized,
        "activeIndex": active,
        "sidebarVisible": sidebar_visible,
        "sidebarWidth": sidebar_width,
        "wordWrap": root.get("wordWrap").and_then(Value::as_bool).unwrap_or(false),
        "fontSize": root.get("fontSize").and_then(Value::as_u64).unwrap_or(13),
        "folders": folders,
        "expandedDirs": expanded_dirs,
    })
}

/// 合并写回工作区 JSON：只更新 `tabs` / `active` / `sidebarVisible` /
/// `sidebarWidth`，保留 GPUI 写入的 `folders` 等其它字段。
///
/// # Errors
///
/// 参数非法或写盘失败时返回可读错误。
pub fn save_editor_workspace(body: &Value) -> Result<(), String> {
    let docs = body
        .get("tabs")
        .and_then(Value::as_array)
        .ok_or_else(|| "tabs 缺失".to_owned())?;
    let tabs: Vec<WorkspaceTab> = docs
        .iter()
        .map(|doc| {
            let raw_draft = doc.get("draft").and_then(Value::as_str).unwrap_or("");
            // 超限草稿整份剥离（与 Tauri / VSCode 备份语义一致）：不落截断前缀，
            // 有路径的标签恢复时按磁盘重读；无路径的未保存草稿不落盘。
            let oversized = raw_draft.chars().count() > WORKSPACE_MAX_CHARS;
            let draft: String = if oversized {
                String::new()
            } else {
                raw_draft.chars().take(WORKSPACE_MAX_CHARS).collect()
            };
            WorkspaceTab {
                path: doc.get("path").and_then(Value::as_str).map(str::to_owned),
                draft,
                dirty: doc.get("dirty").and_then(Value::as_bool).unwrap_or(false),
                title: doc.get("title").and_then(Value::as_str).map(str::to_owned),
                auto_title: None,
                pinned: doc.get("pinned").and_then(Value::as_bool).unwrap_or(false),
                language: doc
                    .get("language")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                language_auto: doc
                    .get("languageAuto")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
                word_wrap: doc.get("wordWrap").and_then(Value::as_bool),
                indent: doc.get("indent").cloned().filter(|value| !value.is_null()),
                encoding: Some(
                    doc.get("encoding")
                        .and_then(Value::as_str)
                        .unwrap_or("utf-8")
                        .to_owned(),
                ),
                eol: Some(
                    doc.get("eol")
                        .and_then(Value::as_str)
                        .unwrap_or("lf")
                        .to_owned(),
                ),
                large_file: doc
                    .get("largeFile")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                mtime_ms: doc.get("mtimeMs").and_then(Value::as_f64),
                saved_content: if oversized {
                    None
                } else {
                    doc.get("savedContent")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                },
            }
        })
        .collect();
    let active = body.get("active").and_then(Value::as_u64).unwrap_or(0);
    let sidebar_visible = body
        .get("sidebarVisible")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let sidebar_width = clamp_sidebar_width(
        body.get("sidebarWidth")
            .and_then(Value::as_f64)
            .map_or(SIDEBAR_DEFAULT, |value| value as f32),
    );
    let path = editor_workspace_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut root: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}));
    let Some(object) = root.as_object_mut() else {
        return Err("工作区文件不是对象".to_owned());
    };
    object.insert(
        "tabs".to_owned(),
        serde_json::to_value(&tabs).map_err(|error| error.to_string())?,
    );
    object.insert("active".to_owned(), json!(active));
    object.insert("sidebarVisible".to_owned(), json!(sidebar_visible));
    object.insert("sidebarWidth".to_owned(), json!(sidebar_width));
    if let Some(word_wrap) = body.get("wordWrap").and_then(Value::as_bool) {
        object.insert("wordWrap".to_owned(), json!(word_wrap));
    }
    if let Some(font_size) = body.get("fontSize").and_then(Value::as_u64) {
        object.insert("fontSize".to_owned(), json!(font_size));
    }
    if let Some(folders) = body.get("folders").and_then(Value::as_array) {
        let list: Vec<&str> = folders.iter().filter_map(Value::as_str).collect();
        object.insert("folders".to_owned(), json!(list));
        object.remove("folder");
    }
    if let Some(dirs) = body.get("expandedDirs").and_then(Value::as_array) {
        let list: Vec<&str> = dirs.iter().filter_map(Value::as_str).collect();
        object.insert("expandedDirs".to_owned(), json!(list));
    }
    let json = serde_json::to_string_pretty(&root).map_err(|error| error.to_string())?;
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_err() {
        return Err("写入工作区失败".to_owned());
    }
    if std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err("写入工作区失败".to_owned());
    }
    Ok(())
}

/* =============================== Markdown =============================== */

fn hash_str(source: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in source.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn svg_data_uri(svg: &str) -> String {
    let mut uri = String::with_capacity(svg.len() + 24);
    uri.push_str("data:image/svg+xml,");
    for byte in svg.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

type MermaidCache = Mutex<HashMap<(u64, bool), Option<String>>>;

fn mermaid_cache() -> &'static MermaidCache {
    static CACHE: OnceLock<MermaidCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 把 Mermaid 源码渲染为 SVG data URI（暗/亮主题），结果按源码哈希缓存 16 条。
pub fn mermaid_render(source: &str, dark: bool) -> Option<String> {
    let key = (hash_str(source), dark);
    if let Some(hit) = lock(mermaid_cache()).get(&key) {
        return hit.clone();
    }
    let theme = if dark {
        mermaid_svg::Theme::dark()
    } else {
        mermaid_svg::Theme::default()
    };
    let rendered = mermaid_svg::render_with(source, &theme)
        .ok()
        .map(|svg| svg_data_uri(&svg));
    let mut cache = lock(mermaid_cache());
    if cache.len() >= 16 {
        cache.clear();
    }
    cache.insert(key, rendered.clone());
    rendered
}

/// 生成完整 HTML 文档（用于复制 HTML 与导出 HTML）。
pub fn markdown_html(title: &str, source: &str) -> String {
    let blocks = crate::logic::markdown::parse_markdown(source);
    crate::logic::markdown::to_html_document(title, &blocks)
}

/// 允许落盘的粘贴图片扩展名（与 Tauri `md_assets` 对齐）。
const MD_ASSET_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// 单张粘贴图片上限（16MB，拒绝异常载荷）。
const MD_ASSET_MAX_BYTES: usize = 16 * 1024 * 1024;

/// 粘贴图片资产目录：默认与 Tauri 同路径（`app_data_dir/markdown_assets`），
/// 可用 `QRAFT_NSH_MD_ASSETS` 指向隔离目录。
fn md_assets_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("QRAFT_NSH_MD_ASSETS")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    qraft_runtime::paths::data_dir().join("markdown_assets")
}

/// 校验资产文件名：仅 `[A-Za-z0-9._-]`、白名单扩展名、不含 `..`。
pub fn is_valid_markdown_asset_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 128 || name.contains("..") {
        return false;
    }
    let ok_chars = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    let ext = name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    ok_chars && MD_ASSET_EXTS.contains(&ext.as_str())
}

/// 在 `dir` 下落盘一张 Base64 图片，返回生成的资产名（`img-<hex>.<ext>`）。
fn write_markdown_asset(dir: &Path, base64: &str, ext: &str) -> Result<String, String> {
    use base64::Engine as _;

    let ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if !MD_ASSET_EXTS.contains(&ext.as_str()) {
        return Err(format!("unsupported image ext: {ext}"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64.trim())
        .map_err(|error| format!("invalid base64: {error}"))?;
    if bytes.is_empty() {
        return Err("empty image".to_owned());
    }
    if bytes.len() > MD_ASSET_MAX_BYTES {
        return Err("image too large (max 16MB)".to_owned());
    }
    std::fs::create_dir_all(dir).map_err(|error| format!("create assets dir: {error}"))?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let mut salt = 0u32;
    loop {
        let suffix = hash_str(&format!("{nanos}-{salt}-{}", bytes.len())) & 0xffff_ffff_ffff;
        let name = format!("img-{suffix:012x}.{ext}");
        let path = dir.join(&name);
        if !path.exists() {
            std::fs::write(&path, &bytes).map_err(|error| format!("write asset: {error}"))?;
            return Ok(name);
        }
        salt = salt.wrapping_add(1);
    }
}

/// 读取资产图片为 Base64（非法文件名 / 缺失文件返回可读错误）。
fn read_markdown_asset(dir: &Path, name: &str) -> Result<String, String> {
    use base64::Engine as _;

    if !is_valid_markdown_asset_name(name) {
        return Err(format!("invalid asset name: {name}"));
    }
    let path = dir.join(name);
    if !path.is_file() {
        return Err(format!("asset not found: {name}"));
    }
    let bytes = std::fs::read(&path).map_err(|error| format!("read asset: {error}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// 保存一张粘贴 / 拖入的 Markdown 图片资产，返回 `mdasset:` 引用的资产名。
///
/// # Errors
///
/// 扩展名不在白名单、Base64 非法、超过 16MB 或写盘失败时返回可读错误。
pub fn markdown_save_image(base64: &str, ext: &str) -> Result<String, String> {
    write_markdown_asset(&md_assets_dir(), base64, ext)
}

/// 读取 Markdown 图片资产为 Base64。
///
/// # Errors
///
/// 资产名非法或文件不存在 / 读取失败时返回可读错误。
pub fn markdown_read_image(name: &str) -> Result<String, String> {
    read_markdown_asset(&md_assets_dir(), name)
}

/// 读取 Markdown 编辑器 UI 偏好（与 GPUI 同 key：`markdown_editor_ui_v1`）。
pub fn load_markdown_ui() -> Value {
    let pref = crate::store::load_tool_pref("markdown_editor_ui_v1").unwrap_or_else(|| json!({}));
    let width = pref
        .get("outlineWidth")
        .and_then(Value::as_f64)
        .map_or(OUTLINE_WIDTH_DEFAULT, |value| value as f32);
    let mode = pref
        .get("mode")
        .and_then(Value::as_str)
        .filter(|value| ["split", "source", "preview", "wysiwyg"].contains(value))
        .unwrap_or("split");
    let theme = pref
        .get("theme")
        .and_then(Value::as_str)
        .filter(|value| ["qraft", "github", "newsprint", "pixyll", "night"].contains(value))
        .unwrap_or("qraft");
    json!({
        "outlineWidth": clamp_outline_width(width),
        "outlineOpen": pref.get("outlineOpen").and_then(Value::as_bool).unwrap_or(true),
        "outlineListOpen": pref.get("outlineListOpen").and_then(Value::as_bool).unwrap_or(true),
        "mode": mode,
        "theme": theme,
    })
}

/// 保存 Markdown 编辑器 UI 偏好（含视图模式与预览主题）。
pub fn save_markdown_ui(ui: &Value) {
    let width = ui
        .get("outlineWidth")
        .and_then(Value::as_f64)
        .map_or(OUTLINE_WIDTH_DEFAULT, |value| value as f32);
    let mode = ui
        .get("mode")
        .and_then(Value::as_str)
        .filter(|value| ["split", "source", "preview", "wysiwyg"].contains(value))
        .unwrap_or("split");
    let theme = ui
        .get("theme")
        .and_then(Value::as_str)
        .filter(|value| ["qraft", "github", "newsprint", "pixyll", "night"].contains(value))
        .unwrap_or("qraft");
    crate::store::save_tool_pref(
        "markdown_editor_ui_v1",
        &json!({
            "outlineWidth": clamp_outline_width(width),
            "outlineOpen": ui.get("outlineOpen").and_then(Value::as_bool).unwrap_or(true),
            "outlineListOpen": ui.get("outlineListOpen").and_then(Value::as_bool).unwrap_or(true),
            "mode": mode,
            "theme": theme,
        }),
    );
}

/* =============================== PDF 工作区 =============================== */

#[derive(Default)]
struct PdfState {
    bytes: Arc<Vec<u8>>,
    fields: Vec<FormField>,
}

#[derive(Default)]
struct PdfStore {
    tabs: HashMap<u64, PdfState>,
    rendered: HashMap<(u64, u32, u16), (u32, u32, String)>,
}

fn pdf_store() -> &'static Mutex<PdfStore> {
    static STORE: OnceLock<Mutex<PdfStore>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(PdfStore::default()))
}

/// 缩放百分比夹取到 50–300。
pub fn clamp_zoom(zoom: u16) -> u16 {
    zoom.clamp(ZOOM_MIN, ZOOM_MAX)
}

fn field_kind_str(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Text => "text",
        FieldKind::Checkbox => "checkbox",
        FieldKind::Radio => "radio",
        FieldKind::Dropdown => "dropdown",
        FieldKind::OptionList => "optionlist",
        FieldKind::Button => "button",
        FieldKind::Signature => "signature",
    }
}

fn fields_json(fields: &[FormField]) -> Value {
    Value::Array(
        fields
            .iter()
            .map(|field| {
                json!({
                    "name": field.name,
                    "label": field.label,
                    "kind": field_kind_str(field.kind),
                    "readOnly": field.read_only,
                    "value": field.value,
                    "checked": field.checked,
                    "options": field.options,
                })
            })
            .collect(),
    )
}

fn info_json(info: &PdfInfo) -> Value {
    json!({
        "title": info.title,
        "author": info.author,
        "subject": info.subject,
        "creator": info.creator,
        "producer": info.producer,
        "creationDate": info.creation_date,
        "modificationDate": info.modification_date,
    })
}

fn tab_payload(
    id: u64,
    path: Option<&Path>,
    title: String,
    bytes_len: usize,
    doc: &PdfDoc,
    fields: &[FormField],
    values: &BTreeMap<String, String>,
) -> Value {
    json!({
        "id": id,
        "path": path.map(|path| path.display().to_string()),
        "title": title,
        "bytesLen": bytes_len,
        "info": info_json(&doc.info),
        "pageCount": doc.page_count,
        "pageSizes": doc.page_sizes.iter().map(|(w, h)| json!([w, h])).collect::<Vec<_>>(),
        "fields": fields_json(fields),
        "values": values,
    })
}

/// 打开本地 PDF，返回标签信息（字节留在 Rust 会话表）。
///
/// # Errors
///
/// 超过 100MB、加密、损坏或页面树无法解析时返回可读错误。
pub fn pdf_open(path: &Path) -> Result<Value, String> {
    let bytes = files::read_bytes(path, MAX_PDF_BYTES)?;
    let doc = crate::logic::pdf::load_pdf(&bytes)?;
    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
    let values = pdf_form::initial_values(&fields);
    let id = next_id();
    let bytes_len = bytes.len();
    let title = files::file_title(path);
    let payload = tab_payload(id, Some(path), title, bytes_len, &doc, &fields, &values);
    lock(pdf_store()).tabs.insert(
        id,
        PdfState {
            bytes: Arc::new(bytes),
            fields,
        },
    );
    Ok(payload)
}

/// 栅格化 PDF 页面为 PNG data URI（按 文档/页/缩放 缓存，超 48 条清空）。
///
/// # Errors
///
/// 文档不存在或渲染失败时返回可读错误。
pub fn pdf_render(tab_id: u64, page: u32, zoom: u16) -> Result<Value, String> {
    let zoom = clamp_zoom(zoom);
    let key = (tab_id, page, zoom);
    if let Some((width, height, data_uri)) = lock(pdf_store()).rendered.get(&key).cloned() {
        return Ok(json!({ "width": width, "height": height, "dataUri": data_uri }));
    }
    let bytes = {
        let store = lock(pdf_store());
        let state = store
            .tabs
            .get(&tab_id)
            .ok_or_else(|| "文档已关闭".to_owned())?;
        Arc::clone(&state.bytes)
    };
    let scale = f32::from(zoom) / 100.0;
    #[allow(clippy::cast_possible_truncation)]
    let page_index = page as usize;
    let png = crate::logic::pdf_render::render_page_png(bytes.as_slice(), page_index, scale)?;
    let image = image::load_from_memory(&png).map_err(|error| format!("图片解码失败: {error}"))?;
    let (width, height) = (image.width(), image.height());
    use base64::Engine as _;
    let data_uri = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    );
    {
        let mut store = lock(pdf_store());
        if store.rendered.len() > 48 {
            store.rendered.clear();
        }
        store
            .rendered
            .insert(key, (width, height, data_uri.clone()));
    }
    Ok(json!({ "width": width, "height": height, "dataUri": data_uri }))
}

/// 导出 PDF 全文（逐页文本）。
///
/// # Errors
///
/// 文档不存在或解析失败时返回可读错误。
pub fn pdf_text(tab_id: u64) -> Result<String, String> {
    let bytes = pdf_bytes(tab_id)?;
    let doc = crate::logic::pdf::load_pdf(bytes.as_slice())?;
    Ok(crate::logic::pdf::export_text(&doc))
}

fn pdf_bytes(tab_id: u64) -> Result<Arc<Vec<u8>>, String> {
    let store = lock(pdf_store());
    store
        .tabs
        .get(&tab_id)
        .map(|state| Arc::clone(&state.bytes))
        .ok_or_else(|| "文档已关闭".to_owned())
}

fn parse_overlay_kind(value: &str) -> OverlayKind {
    match value {
        "note" => OverlayKind::Note,
        "highlight" => OverlayKind::Highlight,
        "strike" => OverlayKind::Strike,
        _ => OverlayKind::Text,
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayDto {
    pub id: String,
    pub kind: String,
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub font_size: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub color: Option<String>,
}

impl Default for OverlayDto {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: "text".to_owned(),
            page: 1,
            x: 0.1,
            y: 0.1,
            text: String::new(),
            font_size: None,
            width: None,
            height: None,
            color: None,
        }
    }
}

fn overlay_from_dto(dto: &OverlayDto) -> OverlayItem {
    let mut item = OverlayItem::new(
        dto.id.clone(),
        parse_overlay_kind(&dto.kind),
        dto.page,
        dto.x,
        dto.y,
    );
    item.text = dto.text.clone();
    item.font_size = dto.font_size;
    item.width = dto.width;
    item.height = dto.height;
    item.color = dto.color.clone();
    item
}

/// 收集表单写回 + 叠加标注后的最终字节。
fn collect_pdf_bytes(
    fields: &[FormField],
    bytes: &[u8],
    values: &BTreeMap<String, String>,
    overlays: &[OverlayItem],
) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut out = bytes.to_vec();
    let mut errors = Vec::new();
    if pdf_form::has_changed(fields, values) {
        let outcome = pdf_form::apply_values(&out, values)?;
        out = outcome.bytes;
        errors.extend(outcome.errors);
    }
    if !overlays.is_empty() {
        let outcome = pdf_overlay::apply_overlays(&out, overlays)?;
        out = outcome.bytes;
        errors.extend(outcome.errors);
    }
    Ok((out, errors))
}

/// 保存 PDF：写回表单与标注，更新会话字节并返回刷新后的表单域/值/页数。
///
/// # Errors
///
/// 文档不存在、写回失败或写盘失败时返回可读错误。
#[allow(clippy::too_many_arguments)]
pub fn pdf_save(
    tab_id: u64,
    out_path: &Path,
    values: &BTreeMap<String, String>,
    overlays: &[OverlayDto],
) -> Result<Value, String> {
    let (bytes, fields) = {
        let store = lock(pdf_store());
        let state = store
            .tabs
            .get(&tab_id)
            .ok_or_else(|| "文档已关闭".to_owned())?;
        (Arc::clone(&state.bytes), state.fields.clone())
    };
    let items: Vec<OverlayItem> = overlays.iter().map(overlay_from_dto).collect();
    let (final_bytes, errors) = collect_pdf_bytes(&fields, bytes.as_slice(), values, &items)?;
    files::write_bytes(out_path, &final_bytes)?;
    let new_fields = pdf_form::extract_fields(&final_bytes).unwrap_or_default();
    let new_values = pdf_form::initial_values(&new_fields);
    let page_count = crate::logic::pdf::load_pdf(&final_bytes).map_or(1, |doc| doc.page_count);
    let bytes_len = final_bytes.len();
    {
        let mut store = lock(pdf_store());
        store.rendered.retain(|key, _| key.0 != tab_id);
        if let Some(state) = store.tabs.get_mut(&tab_id) {
            state.bytes = Arc::new(final_bytes);
            state.fields = new_fields.clone();
        }
    }
    Ok(json!({
        "bytesLen": bytes_len,
        "pageCount": page_count.max(1),
        "fields": fields_json(&new_fields),
        "values": new_values,
        "errors": errors,
    }))
}

/// 提取页面范围到新 PDF 文件。
///
/// # Errors
///
/// 范围非法、文档不存在或写盘失败时返回可读错误。
pub fn pdf_extract(tab_id: u64, range: &str, out_path: &Path) -> Result<(), String> {
    let bytes = pdf_bytes(tab_id)?;
    let doc = crate::logic::pdf::load_pdf(bytes.as_slice())?;
    let pages = crate::logic::pdf_edit::parse_page_range(range, doc.page_count)?;
    let out = crate::logic::pdf_edit::extract_pages(bytes.as_slice(), &pages)?;
    files::write_bytes(out_path, &out)
}

/// 合并多个 PDF 文件到目标路径。
///
/// # Errors
///
/// 少于两个文件、读取失败、合并失败或写盘失败时返回可读错误。
pub fn pdf_merge(paths: &[String], out_path: &Path) -> Result<(), String> {
    if paths.len() < 2 {
        return Err(tr("请选择至少两个 PDF 文件").to_owned());
    }
    let mut documents = Vec::new();
    for path in paths {
        documents.push(files::read_bytes(Path::new(path), MAX_PDF_BYTES)?);
    }
    let merged = crate::logic::pdf_edit::merge_documents(&documents)?;
    files::write_bytes(out_path, &merged)
}

/// 合并多个已打开（含未保存）的 PDF 标签到目标路径。
///
/// # Errors
///
/// 少于两个标签、标签已关闭、合并失败或写盘失败时返回可读错误。
pub fn pdf_merge_tabs(tab_ids: &[u64], out_path: &Path) -> Result<(), String> {
    if tab_ids.len() < 2 {
        return Err(tr("请选择至少两个 PDF 文件").to_owned());
    }
    let documents: Vec<Vec<u8>> = {
        let store = lock(pdf_store());
        let mut list = Vec::with_capacity(tab_ids.len());
        for id in tab_ids {
            let Some(state) = store.tabs.get(id) else {
                return Err("文档已关闭".to_owned());
            };
            list.push(state.bytes.as_ref().clone());
        }
        list
    };
    let merged = crate::logic::pdf_edit::merge_documents(&documents)?;
    files::write_bytes(out_path, &merged)
}

/// 导出当前页为 PNG 或 JPEG（`format` 为 `"jpeg"` 时走 JPEG，其余走 PNG）。
///
/// # Errors
///
/// 文档不存在、渲染失败或写盘失败时返回可读错误。
pub fn pdf_export_page(
    tab_id: u64,
    page: u32,
    zoom: u16,
    format: &str,
    out_path: &Path,
) -> Result<(), String> {
    let bytes = pdf_bytes(tab_id)?;
    let scale = f32::from(clamp_zoom(zoom)) / 100.0;
    let image_format = if format.eq_ignore_ascii_case("jpeg") || format.eq_ignore_ascii_case("jpg")
    {
        crate::logic::pdf_render::ImageFormat::Jpeg
    } else {
        crate::logic::pdf_render::ImageFormat::Png
    };
    let pages = crate::logic::pdf_render::render_pages(
        bytes.as_slice(),
        &[page.max(1)],
        scale,
        image_format,
    )?;
    let Some(rendered) = pages.into_iter().next() else {
        return Err("未渲染出页面".to_owned());
    };
    files::write_bytes(out_path, &rendered.bytes)
}

/// 导出 PDF 全文到指定文件。
///
/// # Errors
///
/// 文档不存在、解析失败或写盘失败时返回可读错误。
pub fn pdf_export_text(tab_id: u64, out_path: &Path) -> Result<(), String> {
    let text = pdf_text(tab_id)?;
    files::write_bytes(out_path, text.as_bytes())
}

/// 关闭 PDF 标签：释放字节与渲染缓存。
pub fn pdf_close(tab_id: u64) {
    let mut store = lock(pdf_store());
    store.tabs.remove(&tab_id);
    store.rendered.retain(|key, _| key.0 != tab_id);
}

/* =============================== Office 工作区 =============================== */

#[derive(Clone, Debug, Default)]
struct OfficeState {
    bytes: Arc<Vec<u8>>,
    extension: String,
    editable: bool,
}

fn office_store() -> &'static Mutex<HashMap<u64, OfficeState>> {
    static STORE: OnceLock<Mutex<HashMap<u64, OfficeState>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetDto {
    pub name: String,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub total_cols: usize,
    pub truncated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideImageDto {
    pub data_uri: String,
    pub alt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideDto {
    pub title: String,
    pub lines: Vec<String>,
    #[serde(default)]
    pub images: Vec<SlideImageDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OfficeDataDto {
    Word {
        paragraphs: Vec<String>,
    },
    Workbook {
        truncated: bool,
        sheets: Vec<SheetDto>,
    },
    Slides {
        truncated: bool,
        slides: Vec<SlideDto>,
    },
    Text {
        text: String,
    },
}

fn sheet_to_dto(sheet: &SheetData) -> SheetDto {
    SheetDto {
        name: sheet.name.clone(),
        rows: sheet.rows.clone(),
        total_rows: sheet.total_rows,
        total_cols: sheet.total_cols,
        truncated: sheet.truncated,
    }
}

fn workbook_to_dto(workbook: &Workbook) -> OfficeDataDto {
    OfficeDataDto::Workbook {
        truncated: workbook.truncated,
        sheets: workbook.sheets.iter().map(sheet_to_dto).collect(),
    }
}

fn word_paragraphs(bytes: &[u8], doc: &crate::logic::office::WordDoc) -> Vec<String> {
    crate::logic::office_edit::extract_docx_paragraphs(bytes).unwrap_or_else(|_| {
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
    })
}

fn legacy_hint(extension: &str) -> String {
    format!(
        "{}: .{extension}\n{}",
        tr("旧版二进制 Office 格式"),
        tr("请使用 Office 或 LibreOffice 另存为 docx / xlsx / pptx 后再打开；当前仅展示文本信息。")
    )
}

/// Office 嵌入图片（Word 版式 / 幻灯片图片）转 data URI，保持与 GPUI 版同口径。
fn office_image_data_uri(bytes: &[u8]) -> String {
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        "image/svg+xml"
    } else {
        "image/png"
    };
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{data}")
}

fn office_layout_json(layout: &crate::logic::office_layout::OfficeLayout) -> Value {
    use crate::logic::office_layout::{Alignment, LayoutBlock, LayoutParagraph};

    fn paragraph_json(paragraph: &LayoutParagraph) -> Value {
        let align = match paragraph.align {
            Alignment::Left => "left",
            Alignment::Center => "center",
            Alignment::Right => "right",
            Alignment::Justify => "justify",
        };
        json!({
            "level": paragraph.level,
            "align": align,
            "indentLeftTwips": paragraph.indent_left_twips,
            "spaceBeforeTwips": paragraph.space_before_twips,
            "spaceAfterTwips": paragraph.space_after_twips,
            "list": paragraph.list,
            "runs": paragraph.runs.iter().map(|run| json!({
                "text": run.text,
                "bold": run.style.bold,
                "italic": run.style.italic,
                "underline": run.style.underline,
                "strike": run.style.strike,
                "sizeHalfPoints": run.style.size_half_points,
                "color": run.style.color,
                "highlight": run.style.highlight,
                "image": run.image,
                "imageWidthPt": run.image_width_pt,
                "imageHeightPt": run.image_height_pt,
            })).collect::<Vec<_>>(),
        })
    }

    let word = layout.word.as_ref().map(|word| {
        let blocks: Vec<Value> = word
            .blocks
            .iter()
            .map(|block| match block {
                LayoutBlock::Paragraph(paragraph) => {
                    let mut value = paragraph_json(paragraph);
                    if let Value::Object(map) = &mut value {
                        map.insert("kind".to_owned(), Value::String("paragraph".to_owned()));
                    }
                    value
                }
                LayoutBlock::Table { rows, col_widths } => json!({
                    "kind": "table",
                    "colWidths": col_widths,
                    "rows": rows
                        .iter()
                        .map(|row| {
                            row.iter()
                                .map(|cell| {
                                    json!({
                                        "span": cell.span,
                                        "vMerge": match cell.v_merge {
                                            crate::logic::office_layout::VMerge::None => Value::Null,
                                            crate::logic::office_layout::VMerge::Restart => Value::String("restart".to_owned()),
                                            crate::logic::office_layout::VMerge::Continue => Value::String("continue".to_owned()),
                                        },
                                        "shading": cell.shading,
                                        "paragraphs": cell
                                            .paragraphs
                                            .iter()
                                            .map(paragraph_json)
                                            .collect::<Vec<_>>(),
                                    })
                                })
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>(),
                }),
            })
            .collect();
        let images: serde_json::Map<String, Value> = word
            .images
            .iter()
            .map(|(key, image)| {
                (
                    key.clone(),
                    json!({
                        "dataUri": office_image_data_uri(&image.bytes),
                        "alt": image.alt,
                    }),
                )
            })
            .collect();
        json!({
            "truncated": word.truncated,
            "blocks": blocks,
            "images": images,
        })
    });
    let sheets: Vec<Value> = layout
        .sheets
        .iter()
        .map(|sheet| {
            json!({
                "colWidths": sheet.col_widths,
                "formatted": sheet.formatted_cells,
                "merges": sheet
                    .merges
                    .iter()
                    .map(|merge| json!({
                        "row": merge.row,
                        "col": merge.col,
                        "rowSpan": merge.row_span,
                        "colSpan": merge.col_span,
                    }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "word": word, "sheets": sheets })
}

fn office_layout_for(bytes: &[u8], extension: &str) -> Value {
    crate::logic::office_layout::parse_office_layout(bytes, extension)
        .as_ref()
        .map_or(Value::Null, office_layout_json)
}

/// 打开本地 Office 文件，返回标签数据（字节留在 Rust 会话表）。
///
/// # Errors
///
/// 不支持的格式、超过 100MB、读取或解析失败时返回可读错误。
pub fn office_open(path: &Path) -> Result<Value, String> {
    let extension = files::extension_of(path);
    if OfficeFormat::from_extension(&extension).is_none() {
        return Err(format!("{}: .{extension}", tr("不支持的 Office 格式")));
    }
    let bytes = files::read_bytes(path, MAX_OFFICE_BYTES)?;
    let doc = crate::logic::office::load_office(&bytes, &extension)?;
    let (format, data, editable) = match doc {
        OfficeDoc::Word(word) => {
            let paragraphs = word_paragraphs(&bytes, &word);
            let editable = matches!(extension.as_str(), "docx" | "docm");
            ("word", OfficeDataDto::Word { paragraphs }, editable)
        }
        OfficeDoc::Sheet(workbook) => ("sheet", workbook_to_dto(&workbook), true),
        OfficeDoc::Slides(slides) => (
            "slides",
            OfficeDataDto::Slides {
                truncated: slides.truncated,
                slides: slides
                    .slides
                    .iter()
                    .map(|slide| SlideDto {
                        title: slide.title.clone(),
                        lines: slide.lines.clone(),
                        images: slide
                            .images
                            .iter()
                            .map(|image| SlideImageDto {
                                data_uri: office_image_data_uri(&image.bytes),
                                alt: image.alt.clone(),
                            })
                            .collect(),
                    })
                    .collect(),
            },
            false,
        ),
        OfficeDoc::Legacy(ext) => (
            "legacy",
            OfficeDataDto::Text {
                text: legacy_hint(&ext),
            },
            false,
        ),
    };
    let id = next_id();
    let bytes_len = bytes.len();
    let title = files::file_title(path);
    let layout = office_layout_for(&bytes, &extension);
    lock(office_store()).insert(
        id,
        OfficeState {
            bytes: Arc::new(bytes),
            extension: extension.clone(),
            editable,
        },
    );
    Ok(json!({
        "id": id,
        "path": path.display().to_string(),
        "title": title,
        "extension": extension,
        "format": format,
        "bytesLen": bytes_len,
        "data": data,
        "layout": layout,
        "sheetIndex": 0,
        "selectedCell": [0, 0],
        "modified": false,
        "editable": editable,
    }))
}

fn dto_to_workbook(truncated: bool, sheets: &[SheetDto]) -> Workbook {
    Workbook {
        truncated,
        sheets: sheets
            .iter()
            .map(|sheet| SheetData {
                name: sheet.name.clone(),
                rows: sheet.rows.clone(),
                total_rows: sheet.total_rows,
                total_cols: sheet.total_cols,
                truncated: sheet.truncated,
            })
            .collect(),
    }
}

fn text_export(data: &OfficeDataDto) -> String {
    match data {
        OfficeDataDto::Word { paragraphs } => paragraphs.join("\n\n"),
        OfficeDataDto::Workbook { truncated, sheets } => {
            let workbook = dto_to_workbook(*truncated, sheets);
            workbook
                .sheets
                .iter()
                .map(|sheet| format!("## {}\n{}", sheet.name, sheet_csv(sheet)))
                .collect::<Vec<_>>()
                .join("\n\n")
        }
        OfficeDataDto::Slides { slides, .. } => slides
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
        OfficeDataDto::Text { text } => text.clone(),
    }
}

fn document_bytes_for_save(state: &OfficeState, data: &OfficeDataDto) -> Result<Vec<u8>, String> {
    match data {
        OfficeDataDto::Word { paragraphs } if state.editable => {
            crate::logic::office_edit::rewrite_docx_paragraphs(state.bytes.as_slice(), paragraphs)
        }
        OfficeDataDto::Workbook { truncated, sheets } => {
            let workbook = dto_to_workbook(*truncated, sheets);
            crate::logic::office_export::workbook_to_xlsx(&workbook)
        }
        _ => Ok(text_export(data).into_bytes()),
    }
}

/// 构建 Office 文档字节。
fn office_build_bytes(tab_id: u64, data: &OfficeDataDto) -> Result<Vec<u8>, String> {
    let store = lock(office_store());
    let state = store
        .get(&tab_id)
        .ok_or_else(|| "文档字节已释放，请重新打开".to_owned())?;
    document_bytes_for_save(state, data)
}

/// 保存/导出 Office 文档到目标路径，并更新会话字节。
///
/// # Errors
///
/// 文档不存在、构建字节失败或写盘失败时返回可读错误。
pub fn office_save(tab_id: u64, out_path: &Path, data: &OfficeDataDto) -> Result<Value, String> {
    let bytes = office_build_bytes(tab_id, data)?;
    files::write_bytes(out_path, &bytes)?;
    let bytes_len = bytes.len();
    let title = files::file_title(out_path);
    let extension = files::extension_of(out_path);
    let layout = office_layout_for(&bytes, &extension);
    {
        let mut store = lock(office_store());
        if let Some(state) = store.get_mut(&tab_id) {
            state.bytes = Arc::new(bytes);
            if !extension.is_empty() {
                state.extension.clone_from(&extension);
            }
        }
    }
    Ok(json!({
        "bytesLen": bytes_len,
        "title": title,
        "extension": extension,
        "layout": layout,
    }))
}

/// 导出 Office 纯文本（优先重新解析原文档字节，失败回退当前数据）。
pub fn office_plain_text(tab_id: u64, data: &OfficeDataDto) -> String {
    let state = lock(office_store()).get(&tab_id).cloned();
    if let Some(state) = state
        && let Ok(doc) = crate::logic::office::load_office(state.bytes.as_slice(), &state.extension)
    {
        return plain_text(&doc);
    }
    text_export(data)
}

/// 当前工作表 CSV。
///
/// # Errors
///
/// 工作表不存在时返回可读错误。
pub fn office_sheet_csv(
    truncated: bool,
    sheets: &[SheetDto],
    sheet_index: usize,
) -> Result<String, String> {
    let workbook = dto_to_workbook(truncated, sheets);
    let Some(sheet) = workbook.sheets.get(sheet_index) else {
        return Err("工作表不存在".to_owned());
    };
    Ok(sheet_csv(sheet))
}

/// 关闭 Office 标签：释放字节。
pub fn office_close(tab_id: u64) {
    lock(office_store()).remove(&tab_id);
}

/// 供测试/诊断：当前会话数量。
#[cfg(test)]
fn session_counts() -> (usize, usize) {
    (lock(pdf_store()).tabs.len(), lock(office_store()).len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_is_clamped() {
        assert_eq!(clamp_zoom(10), 50);
        assert_eq!(clamp_zoom(500), 300);
        assert_eq!(clamp_zoom(150), 150);
    }

    #[test]
    fn language_for_path_covers_common_extensions() {
        assert_eq!(language_for_path(Path::new("main.rs")), "rust");
        assert_eq!(language_for_path(Path::new("App.tsx")), "tsx");
        assert_eq!(language_for_path(Path::new("Dockerfile")), "dockerfile");
        assert_eq!(language_for_path(Path::new("notes.unknown")), "plaintext");
    }

    #[test]
    fn mermaid_renders_svg_data_uri() {
        let uri = mermaid_render("graph TD\n  A --> B", false).expect("mermaid");
        assert!(uri.starts_with("data:image/svg+xml,"));
    }

    #[test]
    fn markdown_html_is_document() {
        let html = markdown_html("Title", "# Hello\n\nworld");
        assert!(html.contains("<html"));
        assert!(html.contains("Hello"));
        assert!(html.contains("world"));
    }

    #[test]
    fn pdf_open_render_save_roundtrip() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fixtures/sample.pdf");
        let payload = pdf_open(&path).expect("open sample pdf");
        let id = payload["id"].as_u64().expect("id");
        assert!(payload["pageCount"].as_u64().unwrap_or(0) >= 1);
        let rendered = pdf_render(id, 0, 100).expect("render");
        assert!(
            rendered["dataUri"]
                .as_str()
                .unwrap_or("")
                .starts_with("data:image/png;base64,")
        );
        let text = pdf_text(id).expect("text");
        assert!(!text.trim().is_empty());
        let values: BTreeMap<String, String> = BTreeMap::new();
        let dir = tempfile::tempdir().expect("temp");
        let out = dir.path().join("out.pdf");
        let saved = pdf_save(id, &out, &values, &[]).expect("save");
        assert!(saved["bytesLen"].as_u64().unwrap_or(0) > 0);
        assert!(out.exists());
        pdf_close(id);
    }

    #[test]
    fn office_open_word_sheet_slides() {
        let docx = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fixtures/sample.docx");
        let payload = office_open(&docx).expect("open docx");
        let id = payload["id"].as_u64().expect("id");
        assert_eq!(payload["format"], "word");
        assert!(payload["editable"].as_bool().unwrap_or(false));
        let data: OfficeDataDto =
            serde_json::from_value(payload["data"].clone()).expect("data dto");
        let text = office_plain_text(id, &data);
        assert!(!text.trim().is_empty());
        office_close(id);
    }

    #[test]
    fn office_layout_exposes_word_styles_tables_images_and_sheet_merges() {
        use std::io::Write as _;

        fn zip_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
            let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            let options = zip::write::SimpleFileOptions::default();
            for (name, content) in files {
                writer.start_file(*name, options).expect("start zip entry");
                writer.write_all(content).expect("write zip entry");
            }
            writer.finish().expect("finish zip").into_inner()
        }

        let styles = r#"<?xml version="1.0"?>
<w:styles xmlns:w="w"><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:rPr><w:b/><w:color w:val="1F4E79"/><w:sz w:val="32"/></w:rPr></w:style></w:styles>"#;
        let rels = r#"<?xml version="1.0"?>
<Relationships><Relationship Id="rId5" Type="image" Target="media/pic.png"/></Relationships>"#;
        let document = r#"<?xml version="1.0"?>
<w:document xmlns:w="w" xmlns:r="r" xmlns:wp="wp" xmlns:a="a"><w:body>
<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:jc w:val="center"/></w:pPr><w:r><w:t>标题</w:t></w:r></w:p>
<w:p><w:pPr><w:ind w:left="360"/><w:spacing w:before="120" w:after="60"/></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="28"/><w:color w:val="C00000"/></w:rPr><w:t>粗体</w:t></w:r><w:r><w:t xml:space="preserve"> 普通</w:t></w:r></w:p>
<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:drawing><wp:extent cx="1270000" cy="635000"/><wp:docPr descr="示意图"/><a:blip r:embed="rId5"/></w:drawing></w:r></w:p>
<w:tbl><w:tblGrid><w:gridCol w:w="2400"/><w:gridCol w:w="1200"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vMerge w:val="restart"/><w:shd w:fill="DDEBF7"/></w:tcPr><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>D</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#;
        let docx = zip_bytes(&[
            ("word/document.xml", document.as_bytes()),
            ("word/styles.xml", styles.as_bytes()),
            ("word/_rels/document.xml.rels", rels.as_bytes()),
            ("word/media/pic.png", b"PNGDATA"),
        ]);
        let dir = tempfile::tempdir().expect("temp");
        let path = dir.path().join("layout.docx");
        std::fs::write(&path, &docx).expect("write fixture");
        let payload = office_open(&path).expect("open docx");
        let word = &payload["layout"]["word"];
        let blocks = word["blocks"].as_array().expect("blocks");
        assert_eq!(blocks.len(), 4, "{blocks:?}");
        assert_eq!(blocks[0]["kind"], "paragraph");
        assert_eq!(blocks[0]["level"], 1);
        assert_eq!(blocks[0]["align"], "center");
        assert_eq!(blocks[0]["runs"][0]["bold"], true);
        assert_eq!(blocks[0]["runs"][0]["color"], "#1F4E79");
        assert_eq!(blocks[1]["indentLeftTwips"], 360);
        assert_eq!(blocks[1]["runs"][0]["sizeHalfPoints"], 28);
        let image_key = blocks[2]["runs"][0]["image"].as_str().expect("image key");
        let image_uri = word["images"][image_key]["dataUri"]
            .as_str()
            .expect("image uri");
        assert!(image_uri.starts_with("data:image/png;base64,"));
        assert_eq!(blocks[3]["kind"], "table");
        assert_eq!(blocks[3]["colWidths"], json!([2400, 1200]));
        assert_eq!(blocks[3]["rows"][0][0]["span"], 2);
        assert_eq!(blocks[3]["rows"][0][0]["vMerge"], "restart");
        assert_eq!(blocks[3]["rows"][1][0]["vMerge"], "continue");
        assert_eq!(blocks[3]["rows"][0][0]["shading"], "#DDEBF7");
        let payload_id = payload["id"].as_u64().expect("id");
        office_close(payload_id);

        let workbook = r#"<?xml version="1.0"?>
<workbook xmlns="x" xmlns:r="r"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
        let rels = r#"<?xml version="1.0"?>
<Relationships><Relationship Id="rId1" Type="ws" Target="worksheets/sheet1.xml"/></Relationships>"#;
        let styles = r#"<?xml version="1.0"?>
<styleSheet xmlns="x"><numFmts count="1"><numFmt numFmtId="164" formatCode="0.00%"/></numFmts><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="164"/></cellXfs></styleSheet>"#;
        let sheet = r#"<?xml version="1.0"?>
<worksheet xmlns="x"><cols><col min="1" max="2" width="18.5"/><col min="3" max="3" width="6"/></cols>
<mergeCells count="1"><mergeCell ref="A1:C1"/></mergeCells><sheetData><row r="1"><c r="A1" s="1"><v>0.25</v></c></row></sheetData></worksheet>"#;
        let xlsx = zip_bytes(&[
            ("xl/workbook.xml", workbook.as_bytes()),
            ("xl/_rels/workbook.xml.rels", rels.as_bytes()),
            ("xl/styles.xml", styles.as_bytes()),
            ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        ]);
        let layout = office_layout_for(&xlsx, "xlsx");
        assert_eq!(layout["sheets"][0]["colWidths"], json!([18.5, 18.5, 6.0]));
        assert_eq!(layout["sheets"][0]["merges"][0]["row"], 0);
        assert_eq!(layout["sheets"][0]["merges"][0]["colSpan"], 3);
        assert_eq!(layout["sheets"][0]["formatted"]["0:0"], "25.00%");
    }

    #[test]
    fn office_open_slides_expose_embedded_images() {
        use std::io::Write as _;

        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, content) in [
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:a="a" xmlns:p="p" xmlns:r="r"><a:t>第一页</a:t><a:t>要点一</a:t><p:pic><p:nvPicPr><p:cNvPr descr="示意图"/></p:nvPicPr><a:blip r:embed="rId2"/></p:pic></p:sld>"#,
            ),
            (
                "ppt/slides/_rels/slide1.xml.rels",
                r#"<Relationships xmlns="r"><Relationship Id="rId2" Type="image" Target="../media/pic.png"/></Relationships>"#,
            ),
            ("ppt/media/pic.png", "PNGDATA"),
        ] {
            writer.start_file(name, options).expect("start zip entry");
            writer
                .write_all(content.as_bytes())
                .expect("write zip entry");
        }
        let pptx = writer.finish().expect("finish zip").into_inner();
        let dir = tempfile::tempdir().expect("temp");
        let path = dir.path().join("slides.pptx");
        std::fs::write(&path, &pptx).expect("write fixture");
        let payload = office_open(&path).expect("open pptx");
        assert_eq!(payload["format"], "slides");
        let slide = &payload["data"]["slides"][0];
        assert_eq!(slide["title"], "第一页");
        assert_eq!(slide["lines"], json!(["要点一"]));
        let image = slide["images"][0]["dataUri"].as_str().expect("image uri");
        assert!(image.starts_with("data:image/png;base64,"), "{image}");
        assert_eq!(slide["images"][0]["alt"], "示意图");
        office_close(payload["id"].as_u64().expect("id"));
    }

    #[test]
    fn session_tables_start_empty_of_foreign_ids() {
        let (pdfs, offices) = session_counts();
        assert!(pdfs < 1000 && offices < 1000);
    }

    #[test]
    fn markdown_assets_roundtrip_and_reject_traversal() {
        use base64::Engine as _;

        let dir = tempfile::tempdir().expect("temp");
        let bytes = [137u8, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3];
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let name = write_markdown_asset(dir.path(), &b64, ".PNG").expect("save");
        assert!(name.starts_with("img-") && name.ends_with(".png"), "{name}");
        assert!(is_valid_markdown_asset_name(&name));
        assert_eq!(read_markdown_asset(dir.path(), &name).expect("read"), b64);

        assert!(!is_valid_markdown_asset_name("../evil.png"));
        assert!(!is_valid_markdown_asset_name("img-abc.exe"));
        assert!(write_markdown_asset(dir.path(), &b64, "gif").is_err());
        assert!(write_markdown_asset(dir.path(), "not base64!!!", "png").is_err());
        assert!(read_markdown_asset(dir.path(), "../evil.png").is_err());
        assert!(read_markdown_asset(dir.path(), "img-missing.png").is_err());
    }

    #[test]
    fn editor_workspace_roundtrips_mtime_and_strips_oversized_draft() {
        let dir = tempfile::tempdir().expect("temp");
        let workspace = dir.path().join("editor-workspace.json");
        let previous = std::env::var_os("QRAFT_NSH_WORKSPACE");
        unsafe {
            std::env::set_var("QRAFT_NSH_WORKSPACE", &workspace);
        }
        let oversized = "x".repeat(WORKSPACE_MAX_CHARS + 1);
        let body = json!({
            "tabs": [
                {
                    "path": "C:/tmp/normal.rs",
                    "draft": "fn main() {}",
                    "dirty": false,
                    "title": "normal.rs",
                    "language": "rust",
                    "languageAuto": false,
                    "mtimeMs": 1234.5,
                    "savedContent": "fn main() {}",
                    "encoding": "utf-8",
                    "eol": "lf",
                },
                {
                    "path": "C:/tmp/huge.txt",
                    "draft": oversized,
                    "dirty": true,
                    "title": "huge.txt",
                    "language": "plaintext",
                    "languageAuto": true,
                    "mtimeMs": 99.0,
                    "savedContent": oversized,
                }
            ],
            "active": 0,
            "sidebarVisible": true,
            "sidebarWidth": 220,
        });
        save_editor_workspace(&body).expect("save");
        let loaded = load_editor_workspace();
        let tabs = loaded["tabs"].as_array().expect("tabs");
        assert_eq!(tabs[0]["languageAuto"], false);
        assert_eq!(tabs[0]["mtimeMs"], 1234.5);
        assert_eq!(tabs[1]["draft"], "");
        assert_eq!(tabs[1]["savedContent"], "");
        assert_eq!(tabs[1]["mtimeMs"], 99.0);
        match previous {
            Some(value) => unsafe {
                std::env::set_var("QRAFT_NSH_WORKSPACE", value);
            },
            None => unsafe {
                std::env::remove_var("QRAFT_NSH_WORKSPACE");
            },
        }
    }
}
