//! 文本编辑器工作区：多标签、打开/保存、语法高亮与查找替换。
//!
//! 活动标签的正文始终存放在 `ToolState` 的 `input`（`TextArea` 直接编辑它），
//! 非活动标签存放在这里；切换/关闭标签时把活动正文写回快照，避免双缓冲不一致。

use std::path::{Path, PathBuf};

use qraft_runtime::media::text_encoding::{
    decode_text, detect_encoding, encode_text, is_supported_encoding,
};
use qraft_runtime::store::file_history::{FileHistoryStore, FileSnapshotMeta};
use rune::{FileDialogOptions, TextEdit, Tx};
use rune_kit::syntax::Highlighter;

use crate::app::QraftApp;
use crate::i18n::bi;
use crate::tools::editor_tree::FolderTree;

/// 文件行尾序列。正文在内存里统一为 LF，保存时按标签设置写回。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Eol {
    #[default]
    Lf,
    Crlf,
}

impl Eol {
    /// `drafts.json` 与状态栏使用的稳定标识。
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Lf => "lf",
            Self::Crlf => "crlf",
        }
    }

    /// 从持久化标识解析；未知值回退 LF。
    #[must_use]
    pub fn from_id(id: &str) -> Self {
        if id.eq_ignore_ascii_case("crlf") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }

    /// 把内部的 LF 正文转换成该行尾序列。
    #[must_use]
    pub fn encode(self, text: &str) -> String {
        match self {
            Self::Lf => text.to_string(),
            Self::Crlf => text.replace('\n', "\r\n"),
        }
    }
}

/// 缩进方式（与 Tauri `IndentStyle` 的子集对齐）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndentSettings {
    pub insert_spaces: bool,
    pub tab_size: u8,
}

impl Default for IndentSettings {
    fn default() -> Self {
        Self {
            insert_spaces: true,
            tab_size: 2,
        }
    }
}

/// 从磁盘读出的文本与元数据。
#[derive(Clone, Debug)]
pub struct LoadedText {
    pub text: String,
    pub encoding: String,
    pub eol: Eol,
}

/// CRLF / 孤立 CR 统一为 LF，编辑器内部只处理一种换行。
#[must_use]
pub fn normalize_newlines(text: &str) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.to_string()
    }
}

/// 探测编码并解码，正文归一化为 LF。
///
/// # Errors
///
/// 读取文件失败时返回底层 I/O 错误。
pub fn read_text_file(path: &Path) -> std::io::Result<LoadedText> {
    read_text_file_with_encoding(path, None)
}

/// 按指定（或探测）编码读取文件；`forced` 为 `None` 时走自动探测。
///
/// # Errors
///
/// 读取文件失败时返回底层 I/O 错误。
pub fn read_text_file_with_encoding(
    path: &Path,
    forced: Option<&str>,
) -> std::io::Result<LoadedText> {
    let bytes = std::fs::read(path)?;
    let encoding = forced
        .filter(|id| is_supported_encoding(id))
        .map_or_else(|| detect_encoding(&bytes).to_string(), str::to_string);
    let raw = decode_text(&bytes, &encoding);
    let eol = if raw.contains("\r\n") {
        Eol::Crlf
    } else {
        Eol::Lf
    };
    Ok(LoadedText {
        text: normalize_newlines(&raw),
        encoding,
        eol,
    })
}

/// 按指定编码与行尾写回，正文先按 LF 归一化再转换行尾。
///
/// # Errors
///
/// 编码不可用或写盘失败时返回 I/O 错误（编码错误映射为 `InvalidData`）。
pub fn write_text_file(path: &Path, text: &str, encoding: &str, eol: Eol) -> std::io::Result<()> {
    let payload = eol.encode(&normalize_newlines(text));
    let bytes = encode_text(&payload, encoding).map_err(std::io::Error::other)?;
    std::fs::write(path, bytes)
}

/// 文本编辑器中 `.md` 标签的三态视图（编辑 / 分屏 / 预览），按标签记忆。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorMarkdownView {
    /// 仅源码编辑（默认）。
    #[default]
    Edit,
    /// 左侧源码 + 右侧预览。
    Split,
    /// 仅预览。
    Preview,
}

impl EditorMarkdownView {
    /// 控件/测试使用的稳定标识。
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Split => "split",
            Self::Preview => "preview",
        }
    }
}

/// 一个打开的文件标签。
pub struct EditorTab {
    /// 会话内稳定 id：重开/草稿/位置历史用它定位，避免下标漂移。
    pub id: u64,
    pub path: Option<PathBuf>,
    pub name: String,
    /// 非活动标签的快照正文；活动标签以 `ToolState::input` 为准。
    pub text: String,
    /// 最近一次保存的正文，用于脏标记。
    pub saved: String,
    /// 上次读/写磁盘时的 mtime（外部修改探测基准）。
    pub mtime: Option<std::time::SystemTime>,
    /// 固定标签排在标签条/左栏最前，关闭其他时保留。
    pub pinned: bool,
    /// 已折叠块的 0-based 头行。只在会话内保存；正文变化后失效的项会被忽略。
    pub folded: std::collections::BTreeSet<usize>,
    /// 文件编码标识（`qraft_runtime::media::text_encoding` 的 9 项之一）。
    pub encoding: String,
    /// 上次保存/读取时的编码；与 `encoding` 不同表示待按新编码写回。
    pub saved_encoding: String,
    /// 保存时使用的行尾序列。
    pub eol: Eol,
    /// 上次保存/读取时的行尾；与 `eol` 不同表示待按新行尾写回。
    pub saved_eol: Eol,
    /// 当前标签的缩进方式（Tab / Enter 与状态栏展示共用）。
    pub indent: IndentSettings,
    /// 语言模式覆盖；`None` 表示按路径推断。
    pub language: Option<String>,
    /// `.md` 标签当前视图（编辑 / 分屏 / 预览）；非 Markdown 标签忽略。
    pub markdown_view: EditorMarkdownView,
    /// 每标签自动换行覆盖；`None` 跟随全局偏好。
    pub word_wrap: Option<bool>,
    /// 大文件只读会话（>20MB）；`None` 表示普通可编辑标签。
    pub large: Option<crate::tools::large_file::LargeFileState>,
}

impl EditorTab {
    fn untitled(id: u64, index: usize, lang: crate::i18n::Lang) -> Self {
        Self {
            id,
            path: None,
            name: untitled_name(index, lang),
            text: String::new(),
            saved: String::new(),
            mtime: None,
            pinned: false,
            folded: std::collections::BTreeSet::new(),
            encoding: "utf-8".to_string(),
            saved_encoding: "utf-8".to_string(),
            eol: Eol::Lf,
            saved_eol: Eol::Lf,
            indent: IndentSettings::default(),
            language: None,
            markdown_view: EditorMarkdownView::Edit,
            word_wrap: None,
            large: None,
        }
    }

    /// 正文、编码或行尾与上次保存不同即视为脏。
    pub fn dirty(&self, active_text: Option<&str>) -> bool {
        let text = active_text.map_or(self.text.as_str(), |text| text);
        text != self.saved || self.encoding != self.saved_encoding || self.eol != self.saved_eol
    }

    /// 当前标签实际生效的语法语言（覆盖优先，否则按路径推断）。
    #[must_use]
    pub fn effective_language(&self) -> Option<&str> {
        match self.language.as_deref() {
            Some("plaintext") => None,
            Some(id) => Some(id),
            None => language_for(self.path.as_deref()),
        }
    }
}

/// 未命名标签的显示名；草稿恢复时按当前界面语言重新生成，避免切换语言后残留旧文案。
fn untitled_name(index: usize, lang: crate::i18n::Lang) -> String {
    format!("{} {index}", bi(lang, "未命名", "Untitled"))
}

/// 已关闭标签快照（`Ctrl+Shift+T` 重开，栈上限 20）。
#[derive(Clone, Debug)]
pub struct ClosedTab {
    pub path: Option<PathBuf>,
    pub name: String,
    pub text: String,
    pub saved: String,
    pub mtime: Option<std::time::SystemTime>,
    pub pinned: bool,
    pub encoding: String,
    pub saved_encoding: String,
    pub eol: Eol,
    pub saved_eol: Eol,
    pub indent: IndentSettings,
    pub language: Option<String>,
}

/// 位置历史条目：标签 id + 光标字节偏移。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavEntry {
    pub tab_id: u64,
    pub offset: usize,
}

/// 编辑器位置历史（Alt+← / Alt+→）。只保留「跳跃」语义：切标签、查找、
/// 全局搜索跳转时记录；普通打字不产生条目。
#[derive(Default)]
pub struct NavHistory {
    back: Vec<NavEntry>,
    forward: Vec<NavEntry>,
    last: Option<NavEntry>,
}

impl NavHistory {
    const LIMIT: usize = 50;

    /// 记录一个新位置；与上一条同标签且偏移接近时合并。
    pub fn push(&mut self, entry: NavEntry) {
        if let Some(last) = &self.last
            && last.tab_id == entry.tab_id
            && last.offset.abs_diff(entry.offset) < 10
        {
            self.last = Some(entry);
            return;
        }
        if let Some(last) = self.last.replace(entry) {
            self.back.push(last);
            if self.back.len() > Self::LIMIT {
                self.back.remove(0);
            }
        }
        self.forward.clear();
    }

    /// 后退一步并跳过 `exists` 判定失效的条目（已关闭标签）；失效条目直接丢弃。
    pub fn back_where(
        &mut self,
        current: NavEntry,
        exists: impl Fn(u64) -> bool,
    ) -> Option<NavEntry> {
        while let Some(target) = self.back.pop() {
            if exists(target.tab_id) {
                self.forward.push(current);
                self.last = Some(target.clone());
                return Some(target);
            }
        }
        None
    }

    /// 前进一步并跳过失效条目（已关闭标签）；失效条目直接丢弃。
    pub fn forward_where(
        &mut self,
        current: NavEntry,
        exists: impl Fn(u64) -> bool,
    ) -> Option<NavEntry> {
        while let Some(target) = self.forward.pop() {
            if exists(target.tab_id) {
                self.back.push(current);
                self.last = Some(target.clone());
                return Some(target);
            }
        }
        None
    }
}

/// `drafts.json` 单个标签（未保存正文随标签恢复）。
///
/// 第三十四轮新增编码 / 行尾 / 缩进 / 语言字段；旧文件缺这些字段时按
/// `utf-8` / `lf` / 跟随设置 / 按扩展名回退（`Option` 避免覆盖用户显式选择）。
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DraftTab {
    pub path: Option<String>,
    pub name: String,
    pub text: String,
    pub saved: String,
    pub pinned: bool,
    pub encoding: Option<String>,
    pub eol: Option<String>,
    #[serde(rename = "indentSpaces")]
    pub indent_spaces: Option<bool>,
    #[serde(rename = "indentWidth")]
    pub indent_width: Option<u8>,
    pub language: Option<String>,
}

/// `drafts.json` 根结构；单标签正文上限 200k 字符（超出截断并标注）。
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DraftFile {
    pub version: u32,
    pub tabs: Vec<DraftTab>,
    pub active: usize,
}

/// 草稿单条正文上限（与 Tauri 编辑器草稿 20 万字符边界一致）。
pub const DRAFT_TEXT_LIMIT: usize = 200_000;

/// 查找/替换选项。
// 选项各自独立组合，拆枚举只会让状态切换更啰嗦。
#[allow(clippy::struct_excessive_bools)]
pub struct FindOptions {
    pub open: bool,
    pub query: TextEdit,
    pub replace: TextEdit,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub show_replace: bool,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            open: false,
            query: TextEdit::new(""),
            replace: TextEdit::new(""),
            case_sensitive: false,
            whole_word: false,
            regex: false,
            show_replace: false,
        }
    }
}

/// 编辑器跳转行浮层状态（`Ctrl+G`）。
pub struct GotoLine {
    pub open: bool,
    pub input: TextEdit,
}

impl Default for GotoLine {
    fn default() -> Self {
        Self {
            open: false,
            input: TextEdit::new(""),
        }
    }
}

/// 词级补全弹层状态（候选列表 + 当前前缀范围）。
#[derive(Default)]
pub struct CompletionState {
    pub open: bool,
    pub items: Vec<String>,
    pub selected: usize,
    pub prefix_start: usize,
    pub prefix: String,
}

/// 悬停符号的语义分类（提示卡徽标与内建文档匹配用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverCategory {
    Keyword,
    Builtin,
    Function,
    Property,
    Identifier,
    Number,
    String,
}

/// 一次指针悬停解析出的符号信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoverInfo {
    /// 悬停词（标识符、数字字面量或带引号字符串）。
    pub word: String,
    /// 词在正文中的字节范围 `[start, end)`，用于锚定提示卡矩形。
    pub span_start: usize,
    pub span_end: usize,
    /// 1-based 行号。
    pub line: usize,
    /// 全文出现次数（数字与字符串字面量为 1）。
    pub occurrences: usize,
    pub category: HoverCategory,
    /// 内建说明 `(中文, 英文)`。
    pub doc: Option<(&'static str, &'static str)>,
}

/// 粘性作用域头的类别（Markdown 标题 / 声明头 / 普通块）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Heading,
    Declaration,
    Block,
}

/// 编辑器顶部粘性作用域条的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeHeader {
    /// 头部所在 0-based 行号。
    pub line: usize,
    /// 归一化后的单行头文本。
    pub text: String,
    pub kind: ScopeKind,
}

/// 文档缩略图（Minimap）单桶：`indent` / `width` 均为 0–1 归一化值。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MinimapBucket {
    pub indent: f32,
    pub width: f32,
}

/// 缩略图上方的行数/体积阈值（超过后自动隐藏，避免大文件每帧采样）。
pub const MINIMAP_LINE_LIMIT: usize = 20_000;
pub const MINIMAP_BYTE_LIMIT: usize = 1_500_000;
/// 缩略图默认采样桶数。
pub const MINIMAP_BUCKETS: usize = 96;

/// 编辑器派生缓存失效键：标签、文本修订号、长度、语言与首尾采样指纹。
#[derive(Clone, Debug, PartialEq, Eq)]
struct EditorDerivedKey {
    tab_id: u64,
    revision: u64,
    len: usize,
    language: Option<String>,
    sample: u64,
}

/// 文本首尾/中段采样哈希（O(1)），用于兜底检测绕过修订号的整串替换。
fn text_sample_hash(text: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let bytes = text.as_bytes();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.len().hash(&mut hasher);
    if bytes.len() <= 96 {
        bytes.hash(&mut hasher);
    } else {
        bytes[..32].hash(&mut hasher);
        let middle = bytes.len() / 2;
        bytes[middle..middle + 24].hash(&mut hasher);
        bytes[bytes.len() - 32..].hash(&mut hasher);
    }
    hasher.finish()
}

/// 文本编辑器每帧复用的一揽子派生计算（按文本修订号失效）。
#[derive(Default)]
pub struct EditorDerivedCache {
    key: Option<EditorDerivedKey>,
    /// 语言服务快照（符号与诊断）。
    pub snapshot: Option<crate::logic::lang_service::LanguageSnapshot>,
    /// 行数（空文本按 1 行计）。
    pub line_count: usize,
    /// 全文 Unicode 字符数。
    pub char_count: usize,
    /// 是否包含 CRLF。
    pub crlf: bool,
    /// 每行行首字节偏移（含末尾换行后的空行）。
    pub line_starts: Vec<usize>,
    /// 折叠区间（行号 0 基）。
    pub fold_ranges: Vec<(usize, usize)>,
    /// 缩略图采样桶。
    pub minimap_buckets: Vec<MinimapBucket>,
    /// 每行对应的作用域头 id（0 表示无作用域）。
    scope_ids: Vec<u32>,
    /// 作用域头表（`scope_ids` 的 1-based 索引）。
    scope_headers: Vec<ScopeHeader>,
}

impl EditorDerivedCache {
    /// 文本/语言变化时重建派生数据；未变化时直接复用。
    pub fn sync(&mut self, tab_id: u64, edit: &TextEdit, language: Option<&str>) {
        let text = &edit.text;
        let key = EditorDerivedKey {
            tab_id,
            revision: edit.content_revision(),
            len: text.len(),
            language: language.map(ToOwned::to_owned),
            sample: text_sample_hash(text),
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        let mut line_starts = Vec::new();
        line_starts.push(0);
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        let line_count = line_starts.len().max(1);
        let char_count = text.chars().count();
        let crlf = text.contains("\r\n");
        let snapshot = crate::logic::lang_service::language_snapshot(text, language);
        let ranges = if line_count <= FOLD_LINE_LIMIT && text.len() <= FOLD_SCAN_MAX_BYTES {
            fold_ranges(text)
        } else {
            Vec::new()
        };
        let buckets = if line_count <= MINIMAP_LINE_LIMIT && text.len() <= MINIMAP_BYTE_LIMIT {
            minimap_buckets(text, MINIMAP_BUCKETS)
        } else {
            Vec::new()
        };
        self.key = Some(key);
        self.snapshot = Some(snapshot);
        self.line_count = line_count;
        self.char_count = char_count;
        self.crlf = crlf;
        self.line_starts = line_starts;
        self.fold_ranges = ranges;
        self.minimap_buckets = buckets;
        let (scope_ids, scope_headers) = build_scope_table(text, &self.line_starts, language);
        self.scope_ids = scope_ids;
        self.scope_headers = scope_headers;
    }

    /// 顶部粘性作用域：按预计算行作用域表 O(1) 查询，滚动不再逐行重扫全文。
    pub fn sticky(&self, top_line: usize) -> Option<ScopeHeader> {
        let id = *self.scope_ids.get(top_line)?;
        if id == 0 {
            return None;
        }
        let scope = self.scope_headers.get(usize::try_from(id - 1).ok()?)?;
        (scope.line < top_line).then(|| scope.clone())
    }

    /// 用缓存的全文统计与行首索引计算光标行列（O(log n) + 当前行长度）。
    pub fn editor_stats(&self, edit: &TextEdit) -> crate::tools::EditorStats {
        let text = &edit.text;
        let focus = char_boundary(text, edit.focus.min(text.len()));
        let line = self
            .line_starts
            .partition_point(|&start| start <= focus)
            .max(1);
        let line_start = self
            .line_starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let column = text[line_start..focus].chars().count() + 1;
        crate::tools::EditorStats {
            chars: self.char_count,
            line,
            column,
            spaces: 2,
            crlf: self.crlf,
        }
    }
}

/// 编辑器本地历史弹窗状态（保存前快照元数据与选中项）。
#[derive(Clone, Debug)]
pub struct EditorHistoryDialog {
    pub tab_id: u64,
    pub path: PathBuf,
    pub items: Vec<FileSnapshotMeta>,
    pub selected: Option<String>,
    pub confirm_clear: bool,
}

/// 编辑器工作区。
pub struct EditorWorkspace {
    pub tabs: Vec<EditorTab>,
    pub active: usize,
    /// 标签 id 分配器（只增不减）。
    pub next_id: u64,
    /// 启动时是否已从 prefs 恢复过标签。
    pub restored: bool,
    pub find: FindOptions,
    /// `Ctrl+G` 跳转行浮层。
    pub goto: GotoLine,
    /// 词级补全弹层（`Ctrl+Space` / 工具栏触发）。
    pub completion: CompletionState,
    /// 指针悬停符号提示（`None` 表示未悬停在可解析 token 上）。
    pub hover: Option<HoverInfo>,
    /// `CodeEditor` 布局/滚动句柄（缩略图视口高亮与跳转行定位）。
    pub layout: rune_kit::CodeLayoutHandle,
    pub highlighter: Highlighter,
    /// 每帧派生计算缓存（诊断/折叠/缩略图/行索引，按文本修订号失效）。
    pub derived: std::cell::RefCell<EditorDerivedCache>,
    /// 左栏（打开的编辑器 / 文件夹）是否显示（View 菜单与 Ctrl+B）。
    pub sidebar_visible: bool,
    /// 左栏文件夹树（多根、懒加载）。
    pub tree: FolderTree,
    /// 等待确认保存的关闭请求（标签下标）。
    pub pending_close: Option<usize>,
    /// 「关闭其他 / 全部关闭」的待处理队列；逐个确认脏标签。
    pub pending_close_queue: Vec<u64>,
    /// 已关闭标签栈（重开）。
    pub closed: Vec<ClosedTab>,
    /// 位置历史（Alt+← / Alt+→）。
    pub nav: NavHistory,
    /// 最近一次草稿写盘的指纹（避免每 2s 重复写盘）。
    pub drafts_fingerprint: Option<u64>,
    /// 活动文件在磁盘上被修改时待处理的路径。
    pub external_change: Option<PathBuf>,
    /// 上次 mtime 轮询时间（2s 节流）。
    pub mtime_checked: Option<std::time::Instant>,
    /// 「全部标签」下拉是否展开。
    pub tabs_menu_open: bool,
    /// 正在拖拽的标签下标。
    pub tab_drag: Option<usize>,
    /// 拖拽落点标签下标（高亮提示）。
    pub tab_drop: Option<usize>,
    /// 大文件搜索/跳转输入的兜底模型：标签在编辑事件到达前被切走时承接输入，
    /// 避免 `on_edit` 回调返回悬空引用。
    pub large_input_fallback: TextEdit,
    /// 本地历史弹窗（文件历史版本列表 / 恢复 / 对比 / 清空）。
    pub history: Option<EditorHistoryDialog>,
    /// 标签对比基准：右键设为基准后，另一标签可与其对比（复用文本比较工具）。
    pub compare_selection: Option<u64>,
}

impl Default for EditorWorkspace {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            restored: false,
            find: FindOptions::default(),
            goto: GotoLine::default(),
            completion: CompletionState::default(),
            hover: None,
            layout: rune_kit::CodeLayoutHandle::new(),
            highlighter: Highlighter::builtin(),
            derived: std::cell::RefCell::new(EditorDerivedCache::default()),
            sidebar_visible: true,
            tree: FolderTree::default(),
            pending_close: None,
            pending_close_queue: Vec::new(),
            closed: Vec::new(),
            nav: NavHistory::default(),
            drafts_fingerprint: None,
            external_change: None,
            mtime_checked: None,
            tabs_menu_open: false,
            tab_drag: None,
            tab_drop: None,
            large_input_fallback: TextEdit::new(""),
            history: None,
            compare_selection: None,
        }
    }
}

impl EditorWorkspace {
    pub fn active_tab(&self) -> Option<&EditorTab> {
        self.tabs.get(self.active)
    }

    /// 把活动正文写回当前标签快照。
    pub fn stash(&mut self, text: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.text = text.to_string();
        }
    }

    /// 分配一个稳定标签 id。
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

/// 首次进入工具时恢复上次打开的标签；草稿文件优先于磁盘快照。
pub fn ensure_restored(app: &mut QraftApp) {
    if app.editor.restored {
        return;
    }
    app.editor.restored = true;
    restore_tree(app);

    let drafts = load_drafts();
    if !drafts.tabs.is_empty() {
        for draft in drafts.tabs {
            let path = draft.path.as_ref().map(PathBuf::from);
            // 文件在两次会话之间越过整读上限：不按草稿恢复成可编辑标签，
            // 避免保存时用草稿覆盖 GB 级文件；用户重新打开即进入只读视图。
            if path
                .as_ref()
                .is_some_and(|path| crate::tools::large_file::is_large_file(path))
            {
                continue;
            }
            // 磁盘按实际编码重读（不强制草稿里的待保存编码）：只切了编码但
            // 正文未改时，草稿 text 为空，必须拿到正确正文并把 saved_encoding
            // 设为磁盘编码，待保存编码的差异由脏标记表达。
            let disk = path.as_ref().and_then(|path| read_text_file(path).ok());
            let (text, saved, mtime, eol, encoding, saved_eol, saved_encoding) =
                if let Some(disk) = disk {
                    // 草稿与磁盘不同 = 未保存修改；恢复草稿，脏标记保持。
                    let text = if draft.text.is_empty() {
                        disk.text.clone()
                    } else {
                        draft.text.clone()
                    };
                    (
                        text,
                        disk.text.clone(),
                        path.as_ref().and_then(|path| file_mtime(path)),
                        draft.eol.as_deref().map_or(disk.eol, Eol::from_id),
                        draft
                            .encoding
                            .clone()
                            .unwrap_or_else(|| disk.encoding.clone()),
                        disk.eol,
                        disk.encoding,
                    )
                } else {
                    // 文件被移走/删除时仍保留草稿正文，避免静默丢失。
                    let encoding = draft
                        .encoding
                        .clone()
                        .unwrap_or_else(|| "utf-8".to_string());
                    let eol = draft.eol.as_deref().map_or(Eol::Lf, Eol::from_id);
                    (
                        draft.text.clone(),
                        draft.saved.clone(),
                        None,
                        eol,
                        encoding.clone(),
                        eol,
                        encoding,
                    )
                };
            let id = app.editor.alloc_id();
            let index = app.editor.tabs.len() + 1;
            let name = if path.is_none() {
                untitled_name(index, app.lang)
            } else {
                draft.name
            };
            app.editor.tabs.push(EditorTab {
                id,
                path,
                name,
                text,
                saved,
                mtime,
                pinned: draft.pinned,
                folded: std::collections::BTreeSet::new(),
                encoding,
                saved_encoding,
                eol,
                saved_eol,
                indent: IndentSettings {
                    insert_spaces: draft
                        .indent_spaces
                        .unwrap_or(app.prefs.editor_insert_spaces),
                    tab_size: draft.indent_width.unwrap_or(app.prefs.editor_tab_size),
                },
                language: draft.language,
                markdown_view: EditorMarkdownView::Edit,
                word_wrap: None,
                large: None,
            });
        }
        app.editor.active = drafts.active.min(app.editor.tabs.len() - 1);
        load_active_into_state(app);
        return;
    }

    let paths = app.prefs.editor_tabs.clone();
    let mut restored = Vec::new();
    for path in &paths {
        // 大文件不进入整读恢复；重新打开时走只读视图。
        if crate::tools::large_file::is_large_file(Path::new(path)) {
            continue;
        }
        if let Ok(loaded) = read_text_file(Path::new(path)) {
            restored.push((PathBuf::from(path), loaded));
        }
    }
    if restored.is_empty() {
        new_tab(app);
        return;
    }
    for (path, loaded) in restored {
        let id = app.editor.alloc_id();
        let indent = default_indent(app);
        app.editor.tabs.push(tab_for_path(path, loaded, id, indent));
    }
    app.editor.active = app.prefs.editor_active.min(app.editor.tabs.len() - 1);
    load_active_into_state(app);
}

/// 把活动标签快照装入 `ToolState`（恢复/切换共用）。
fn load_active_into_state(app: &mut QraftApp) {
    app.editor.completion = CompletionState::default();
    let Some(tab) = app.editor.tabs.get(app.editor.active) else {
        return;
    };
    let text = tab.text.clone();
    let path = tab.path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
}

fn drafts_path() -> PathBuf {
    crate::prefs::data_dir().join("drafts.json")
}

fn load_drafts() -> DraftFile {
    let Ok(text) = std::fs::read_to_string(drafts_path()) else {
        return DraftFile::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// 把当前标签与正文写入 `drafts.json`（每 2s 轮询、切工具与关闭前调用）。
///
/// 只持久化脏标签正文：干净的有路径标签启动时从磁盘重读，避免把整库正文写进草稿。
pub fn persist_drafts(app: &mut QraftApp) {
    use std::hash::{Hash as _, Hasher as _};

    let active_text = current_text(app);
    // 大文件只读标签不进入草稿：正文不在内存，恢复时也无法安全写回。
    let mut active_index = 0usize;
    let mut persisted = 0usize;
    for (index, tab) in app.editor.tabs.iter().enumerate() {
        if tab.large.is_some() {
            continue;
        }
        if index == app.editor.active {
            active_index = persisted;
        }
        persisted += 1;
    }
    let tabs = app
        .editor
        .tabs
        .iter()
        .enumerate()
        .filter(|(_, tab)| tab.large.is_none())
        .map(|(index, tab)| {
            let raw = if index == app.editor.active {
                active_text.as_str()
            } else {
                tab.text.as_str()
            };
            let dirty = raw != tab.saved;
            let text = if dirty {
                truncate_chars(raw, DRAFT_TEXT_LIMIT)
            } else {
                String::new()
            };
            DraftTab {
                path: tab.path.as_ref().map(|path| path.display().to_string()),
                name: tab.name.clone(),
                text,
                saved: tab.saved.clone(),
                pinned: tab.pinned,
                encoding: Some(tab.encoding.clone()),
                eol: Some(tab.eol.id().to_string()),
                indent_spaces: Some(tab.indent.insert_spaces),
                indent_width: Some(tab.indent.tab_size),
                language: tab.language.clone(),
            }
        })
        .collect();
    let payload = DraftFile {
        version: 1,
        tabs,
        active: active_index,
    };
    let Ok(serialized) = serde_json::to_string(&payload) else {
        return;
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serialized.hash(&mut hasher);
    let fingerprint = hasher.finish();
    if app.editor.drafts_fingerprint == Some(fingerprint) {
        return;
    }
    let path = drafts_path();
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return;
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, serialized).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
        app.editor.drafts_fingerprint = Some(fingerprint);
    }
}

/// 按字符截断（避免把多字节字符切坏）。
fn truncate_chars(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    text.chars().take(limit).collect()
}

/// 从 prefs 恢复文件夹根与展开集合。
fn restore_tree(app: &mut QraftApp) {
    for folder in app.prefs.editor_folders.clone() {
        app.editor.tree.add_root(Path::new(&folder));
    }
    let expanded = app.prefs.editor_expanded.iter().map(PathBuf::from);
    app.editor.tree.restore_expanded(expanded);
    app.editor.tree.refresh();
}

/// 打开文件夹：加入左栏树，根目录展开并预读一层。
pub fn open_folder(app: &QraftApp, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: bi(app.lang, "打开文件夹", "Open folder").to_string(),
        ..FileDialogOptions::default()
    };
    tx.open_folder(
        options,
        |app: &mut QraftApp, result: rune::FileDialogResult, _tx: &mut Tx| {
            if let Ok(Some(path)) = result {
                add_root(app, &path);
            }
        },
    );
}

fn add_root(app: &mut QraftApp, path: &Path) {
    app.editor.tree.add_root(path);
    sync_tree_prefs(app);
}

/// 关闭一个文件夹根（已打开的标签不受影响）。
pub fn close_root(app: &mut QraftApp, path: &Path) {
    app.editor.tree.remove_root(path);
    sync_tree_prefs(app);
}

/// 点击树行：目录切换展开；文件在编辑器标签中打开。
pub fn toggle_row(app: &mut QraftApp, path: PathBuf, is_dir: bool) {
    if is_dir {
        app.editor.tree.toggle(&path);
        sync_tree_prefs(app);
        return;
    }
    open_file(app, path);
}

/// 把文件夹根与展开集合写回 prefs。
fn sync_tree_prefs(app: &mut QraftApp) {
    app.prefs.editor_folders = app
        .editor
        .tree
        .roots()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    app.prefs.editor_expanded = app
        .editor
        .tree
        .expanded_dirs()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    app.prefs.save();
}

/// 树内输入模态的三种用途。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreePromptKind {
    NewFile,
    NewFolder,
    Rename,
}

/// 新建 / 重命名的输入状态。
pub struct TreePrompt {
    /// 模态是否打开；关闭时保留输入内容不影响渲染。
    pub open: bool,
    pub kind: TreePromptKind,
    /// 新建时的父目录 / 重命名时的父目录缓存。
    pub parent: PathBuf,
    /// 重命名的原始路径。
    pub target: Option<PathBuf>,
    pub input: TextEdit,
    pub error: Option<String>,
}

impl Default for TreePrompt {
    fn default() -> Self {
        Self {
            open: false,
            kind: TreePromptKind::NewFile,
            parent: PathBuf::new(),
            target: None,
            input: TextEdit::new(""),
            error: None,
        }
    }
}

/// 打开「新建文件 / 新建文件夹」输入框（右键菜单入口）。
pub fn begin_create(app: &mut QraftApp, parent: PathBuf, is_dir: bool, tx: &mut Tx) {
    app.editor.tree.expand(&parent);
    let kind = if is_dir {
        TreePromptKind::NewFolder
    } else {
        TreePromptKind::NewFile
    };
    app.tree_prompt = TreePrompt {
        open: true,
        kind,
        parent,
        target: None,
        input: TextEdit::new(""),
        error: None,
    };
    tx.focus_when_shown("tree-prompt-input", true);
}

/// 打开「重命名」输入框，预填当前名称并选中。
pub fn begin_rename(app: &mut QraftApp, path: PathBuf, tx: &mut Tx) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut input = TextEdit::new(&name);
    input.set_selection(0, name.len());
    app.tree_prompt = TreePrompt {
        open: true,
        kind: TreePromptKind::Rename,
        parent: path.parent().unwrap_or_else(|| Path::new("")).to_path_buf(),
        target: Some(path),
        input,
        error: None,
    };
    tx.focus_when_shown("tree-prompt-input", true);
}

/// 确认输入：新建并打开文件 / 创建目录 / 重命名（含打开标签的路径迁移）。
pub fn confirm_prompt(app: &mut QraftApp) {
    if !app.tree_prompt.open {
        return;
    }
    let name = app.tree_prompt.input.text.trim().to_string();
    if name.is_empty() {
        app.tree_prompt.error =
            Some(bi(app.lang, "名称不能为空", "Name cannot be empty").to_string());
        return;
    }
    let kind = app.tree_prompt.kind;
    let parent = app.tree_prompt.parent.clone();
    let target = app.tree_prompt.target.clone();
    let result = match kind {
        TreePromptKind::NewFile | TreePromptKind::NewFolder => {
            let is_dir = kind == TreePromptKind::NewFolder;
            crate::tools::editor_tree::create_entry(&app.editor.tree, &parent, &name, is_dir).map(
                |path| {
                    app.editor.tree.expand(&parent);
                    if !is_dir {
                        open_path(app, path, "");
                    }
                },
            )
        }
        TreePromptKind::Rename => {
            let Some(old) = target else {
                return;
            };
            crate::tools::editor_tree::rename_entry(&app.editor.tree, &old, &name).map(|new| {
                retarget_tabs(app, &old, &new);
                app.editor.tree.retarget(&old, &new);
                app.editor.tree.prune();
            })
        }
    };
    match result {
        Ok(()) => {
            app.editor.tree.refresh();
            sync_tree_prefs(app);
            app.tree_prompt.open = false;
            app.tree_prompt.error = None;
        }
        Err(error) => {
            app.tree_prompt.error = Some(tree_error(app.lang, &error));
        }
    }
}

/// 取消输入模态。
pub fn cancel_prompt(app: &mut QraftApp) {
    app.tree_prompt.open = false;
}

/// 请求删除条目（弹确认框）。
pub fn request_delete(app: &mut QraftApp, path: PathBuf, is_dir: bool) {
    app.tree_delete = Some((path, is_dir));
}

/// 确认删除；非空目录返回错误提示，不递归删除。
pub fn confirm_delete(app: &mut QraftApp) {
    let Some((path, is_dir)) = app.tree_delete.take() else {
        return;
    };
    match crate::tools::editor_tree::delete_entry(&app.editor.tree, &path, is_dir) {
        Ok(()) => {
            app.editor.tree.prune();
            app.editor.tree.refresh();
            sync_tree_prefs(app);
        }
        Err(error) => app.notify_error(
            bi(app.lang, "删除失败", "Delete failed").to_string(),
            tree_error(app.lang, &error),
        ),
    }
}

/// 取消删除。
pub fn cancel_delete(app: &mut QraftApp) {
    app.tree_delete = None;
}

/// 重命名后把打开标签的路径从旧前缀迁到新前缀。
fn retarget_tabs(app: &mut QraftApp, old: &Path, new: &Path) {
    let mut active_path = None;
    for (index, tab) in app.editor.tabs.iter_mut().enumerate() {
        let Some(path) = tab.path.clone() else {
            continue;
        };
        let next = if path == old {
            Some(new.to_path_buf())
        } else {
            path.strip_prefix(old)
                .ok()
                .map(|relative| new.join(relative))
        };
        let Some(next) = next else {
            continue;
        };
        tab.path = Some(next.clone());
        tab.name = next.file_name().map_or_else(
            || next.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        if index == app.editor.active {
            active_path = Some(next);
        }
    }
    if let Some(path) = active_path {
        app.tool_state("text_editor").file = Some(path);
    }
}

/// 把树操作的错误码转成用户可读文案。
fn tree_error(lang: crate::i18n::Lang, error: &str) -> String {
    match error {
        "ERR_ALREADY_EXISTS" => bi(
            lang,
            "同名文件或文件夹已存在",
            "A file or folder with that name already exists",
        ),
        "ERR_DIR_NOT_EMPTY" => bi(
            lang,
            "文件夹不为空，无法删除",
            "The folder is not empty and cannot be deleted",
        ),
        "ERR_EMPTY_NAME" => bi(lang, "名称不能为空", "Name cannot be empty"),
        "ERR_INVALID_NAME" => bi(
            lang,
            "名称不能包含路径分隔符",
            "Name cannot contain path separators",
        ),
        "ERR_OUTSIDE_ROOT" => bi(
            lang,
            "目标不在已打开的文件夹内",
            "The target is outside the open folder",
        ),
        "ERR_NO_PARENT" => bi(lang, "无法定位父目录", "Cannot locate the parent folder"),
        _ => error,
    }
    .to_string()
}

/// 按标签默认值构造一个已读入的文件标签。
fn tab_for_path(path: PathBuf, loaded: LoadedText, id: u64, indent: IndentSettings) -> EditorTab {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mtime = file_mtime(&path);
    EditorTab {
        id,
        saved: loaded.text.clone(),
        path: Some(path),
        name,
        text: loaded.text,
        mtime,
        pinned: false,
        folded: std::collections::BTreeSet::new(),
        encoding: loaded.encoding.clone(),
        saved_encoding: loaded.encoding,
        eol: loaded.eol,
        saved_eol: loaded.eol,
        indent,
        language: None,
        markdown_view: EditorMarkdownView::Edit,
        word_wrap: None,
        large: None,
    }
}

/// 读取文件 mtime（失败返回 `None`，外部修改探测随即跳过该文件）。
fn file_mtime(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

/// 新建标签使用的默认缩进（设置页可改，标签内菜单可覆盖）。
#[must_use]
pub fn default_indent(app: &QraftApp) -> IndentSettings {
    IndentSettings {
        insert_spaces: app.prefs.editor_insert_spaces,
        tab_size: app.prefs.editor_tab_size.clamp(1, 8),
    }
}

/// 一个语言选项：(id, 中文名, 英文名)。
pub type LanguageOption = (&'static str, &'static str, &'static str);

/// 一个语言分组：(中文名, 英文名, 选项列表)。
pub type LanguageGroup = (&'static str, &'static str, &'static [LanguageOption]);

/// 状态栏「语言模式」分组（只保留 rune-kit 有词法分析器的语言）。
///
/// 平铺 40 项会超出 800px 窗口高度，按用途分三组走二级菜单；根菜单只留
/// 「跟随扩展名」+ 三个分组。
pub const LANGUAGE_GROUPS: &[LanguageGroup] = &[
    (
        "常用",
        "Common",
        &[
            ("plaintext", "纯文本", "Plain text"),
            ("json", "JSON", "JSON"),
            ("yaml", "YAML", "YAML"),
            ("sql", "SQL", "SQL"),
            ("html", "HTML", "HTML"),
            ("css", "CSS", "CSS"),
            ("javascript", "JavaScript", "JavaScript"),
            ("typescript", "TypeScript", "TypeScript"),
            ("markdown", "Markdown", "Markdown"),
            ("xml", "XML", "XML"),
        ],
    ),
    (
        "编程语言",
        "Programming",
        &[
            ("rust", "Rust", "Rust"),
            ("go", "Go", "Go"),
            ("python", "Python", "Python"),
            ("java", "Java", "Java"),
            ("c", "C", "C"),
            ("cpp", "C++", "C++"),
            ("csharp", "C#", "C#"),
            ("php", "PHP", "PHP"),
            ("swift", "Swift", "Swift"),
            ("kotlin", "Kotlin", "Kotlin"),
            ("dart", "Dart", "Dart"),
            ("ruby", "Ruby", "Ruby"),
            ("lua", "Lua", "Lua"),
            ("r", "R", "R"),
            ("perl", "Perl", "Perl"),
            ("scala", "Scala", "Scala"),
            ("fsharp", "F#", "F#"),
            ("julia", "Julia", "Julia"),
            ("clojure", "Clojure", "Clojure"),
            ("elixir", "Elixir", "Elixir"),
        ],
    ),
    (
        "配置与脚本",
        "Config & scripts",
        &[
            ("shell", "Shell", "Shell"),
            ("powershell", "PowerShell", "PowerShell"),
            ("cmd", "Batch", "Batch"),
            ("dockerfile", "Dockerfile", "Dockerfile"),
            ("graphql", "GraphQL", "GraphQL"),
            ("hcl", "Terraform", "Terraform"),
            ("protobuf", "Protocol Buffers", "Protocol Buffers"),
            ("pascal", "Pascal", "Pascal"),
            ("diff", "Diff", "Diff"),
        ],
    ),
];

/// 状态栏「文件编码」列表（与 `text_encoding::ENCODING_IDS` 同序）。
pub const ENCODING_OPTIONS: &[(&str, &str, &str)] = &[
    ("utf-8", "UTF-8", "UTF-8"),
    ("utf-8-bom", "UTF-8 BOM", "UTF-8 BOM"),
    ("gb18030", "GB18030 (GBK)", "GB18030 (GBK)"),
    ("big5", "Big5 (繁体中文)", "Big5 (Traditional Chinese)"),
    ("shift_jis", "Shift-JIS (日语)", "Shift-JIS (Japanese)"),
    ("euc-kr", "EUC-KR (韩语)", "EUC-KR (Korean)"),
    (
        "windows-1252",
        "Windows-1252 (Latin-1)",
        "Windows-1252 (Latin-1)",
    ),
    ("utf-16le", "UTF-16 LE", "UTF-16 LE"),
    ("utf-16be", "UTF-16 BE", "UTF-16 BE"),
];

/// 活动标签实际生效的语法语言（覆盖优先，否则按路径推断）。
#[must_use]
pub fn active_language(app: &QraftApp) -> Option<&str> {
    app.editor
        .active_tab()
        .and_then(EditorTab::effective_language)
}

/// 状态栏「语言」文案：覆盖值优先，否则按路径推断，未知显示「纯文本」。
#[must_use]
pub fn active_language_label(app: &QraftApp, lang: crate::i18n::Lang) -> String {
    let id = app
        .editor
        .active_tab()
        .and_then(EditorTab::effective_language)
        .unwrap_or("plaintext");
    let id = match id {
        "zsh" => "shell",
        other => other,
    };
    LANGUAGE_GROUPS
        .iter()
        .flat_map(|(_, _, items)| items.iter())
        .find(|(value, _, _)| *value == id)
        .map_or_else(
            || id.to_string(),
            |(_, zh, en)| bi(lang, zh, en).to_string(),
        )
}

/// 修改活动标签的保存编码（不立即写盘）。
pub fn set_encoding(app: &mut QraftApp, encoding: &str) {
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        tab.encoding = encoding.to_string();
    }
}

/// 修改活动标签的保存行尾（正文保持 LF，保存时转换）。
pub fn set_eol(app: &mut QraftApp, eol: Eol) {
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        tab.eol = eol;
    }
}

/// 修改活动标签的缩进方式。
pub fn set_indent(app: &mut QraftApp, indent: IndentSettings) {
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        tab.indent = indent;
    }
}

/// 设置活动标签的语言覆盖；`"plaintext"` 表示显式纯文本，`"auto"` 清除覆盖。
pub fn set_language(app: &mut QraftApp, language: &str) {
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        tab.language = match language {
            "auto" => None,
            id => Some(id.to_string()),
        };
    }
}

/// 用指定编码重新读取活动文件；有未保存修改时拒绝，避免静默丢弃。
///
/// # Errors
///
/// 无磁盘路径、标签有未保存修改或读取失败时返回已本地化的提示。
pub fn reopen_with_encoding(app: &mut QraftApp, encoding: &str) -> Result<(), String> {
    let index = app.editor.active;
    if app
        .editor
        .tabs
        .get(index)
        .is_some_and(|tab| tab.large.is_some())
    {
        return Err(bi(
            app.lang,
            "只读大文件视图不支持切换编码",
            "The read-only large-file view cannot change its encoding",
        )
        .to_string());
    }
    let Some(path) = app.editor.tabs.get(index).and_then(|tab| tab.path.clone()) else {
        return Err(bi(
            app.lang,
            "未保存到磁盘，无法通过编码重新打开",
            "Not saved to disk; cannot reopen with an encoding",
        )
        .to_string());
    };
    let text = current_text(app);
    if app.editor.tabs[index].saved != text {
        return Err(bi(
            app.lang,
            "标签有未保存修改，请先保存或放弃修改",
            "The tab has unsaved changes; save or discard them first",
        )
        .to_string());
    }
    let loaded =
        read_text_file_with_encoding(&path, Some(encoding)).map_err(|error| error.to_string())?;
    if let Some(tab) = app.editor.tabs.get_mut(index) {
        tab.text.clone_from(&loaded.text);
        tab.saved.clone_from(&loaded.text);
        tab.encoding.clone_from(&loaded.encoding);
        tab.saved_encoding.clone_from(&loaded.encoding);
        tab.eol = loaded.eol;
        tab.saved_eol = loaded.eol;
        tab.mtime = file_mtime(&path);
    }
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(loaded.text);
    state.file = Some(path);
    Ok(())
}

/// 按指定编码立即保存活动文件（未落在磁盘上的标签拒绝）。
///
/// # Errors
///
/// 无磁盘路径或写盘失败时返回已本地化的提示。
pub fn save_with_encoding(app: &mut QraftApp, encoding: &str) -> Result<(), String> {
    let index = app.editor.active;
    if app
        .editor
        .tabs
        .get(index)
        .is_some_and(|tab| tab.large.is_some())
    {
        return Err(bi(
            app.lang,
            "只读大文件视图不支持保存",
            "The read-only large-file view cannot save",
        )
        .to_string());
    }
    let Some(path) = app.editor.tabs.get(index).and_then(|tab| tab.path.clone()) else {
        return Err(bi(
            app.lang,
            "未保存到磁盘，无法通过编码保存",
            "Not saved to disk; cannot save with an encoding",
        )
        .to_string());
    };
    if let Some(tab) = app.editor.tabs.get_mut(index) {
        tab.encoding = encoding.to_string();
    }
    let text = current_text(app);
    write_tab_text(app, index, &path, &text).map_err(|error| error.to_string())?;
    if let Some(tab) = app.editor.tabs.get_mut(index) {
        tab.saved.clone_from(&text);
        tab.saved_encoding.clone_from(&tab.encoding);
        tab.saved_eol = tab.eol;
        tab.mtime = file_mtime(&path);
    }
    Ok(())
}

/// 从正文前 1000 行推断缩进：Tab 行更多则用 Tab，否则取最常见的空格宽度。
#[must_use]
pub fn detect_indentation(text: &str) -> IndentSettings {
    const SAMPLE_LINES: usize = 1_000;
    let mut tabs = 0usize;
    let mut widths = [0usize; 9];
    for line in text.lines().take(SAMPLE_LINES) {
        if line.trim().is_empty() {
            continue;
        }
        let prefix_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        if prefix_len == 0 {
            continue;
        }
        let prefix = &line[..prefix_len];
        if prefix.contains('\t') {
            tabs += 1;
        } else if (1..=8).contains(&prefix_len) {
            widths[prefix_len] += 1;
        }
    }
    let spaces: usize = widths.iter().sum();
    if tabs > spaces {
        return IndentSettings {
            insert_spaces: false,
            tab_size: 4,
        };
    }
    let tab_size = widths
        .iter()
        .enumerate()
        .skip(1)
        .max_by_key(|(_, count)| **count)
        .filter(|(_, count)| **count > 0)
        .map_or(4, |(width, _)| width as u8);
    IndentSettings {
        insert_spaces: true,
        tab_size,
    }
}

/// 把每行前导空白转换成目标缩进方式；行内空白不动。
#[must_use]
pub fn convert_indentation(text: &str, indent: IndentSettings) -> String {
    let tab_size = usize::from(indent.tab_size.max(1));
    text.split('\n')
        .map(|line| {
            let prefix_len = line.len() - line.trim_start_matches([' ', '\t']).len();
            if prefix_len == 0 {
                return line.to_string();
            }
            let columns: usize = line[..prefix_len]
                .chars()
                .map(|ch| if ch == '\t' { tab_size } else { 1 })
                .sum();
            let replacement = if indent.insert_spaces {
                " ".repeat(columns)
            } else {
                format!(
                    "{}{}",
                    "\t".repeat(columns / tab_size),
                    " ".repeat(columns % tab_size)
                )
            };
            format!("{replacement}{}", &line[prefix_len..])
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 去掉每行行尾空格与 Tab。
#[must_use]
pub fn trim_trailing_whitespace(text: &str) -> String {
    text.split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 用新正文替换活动标签内容（缩进转换 / 裁剪行尾共用）。
fn replace_active_text(app: &mut QraftApp, text: String) {
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    mark_dirty(app);
}

/// 从正文检测缩进并应用到活动标签。
pub fn detect_indent_from_content(app: &mut QraftApp) {
    let indent = detect_indentation(&current_text(app));
    set_indent(app, indent);
}

/// 把活动标签前导空白转换成空格 / Tab。
pub fn convert_active_indent(app: &mut QraftApp, to_spaces: bool) {
    let indent = app
        .editor
        .active_tab()
        .map_or_else(IndentSettings::default, |tab| tab.indent);
    let text = convert_indentation(
        &current_text(app),
        IndentSettings {
            insert_spaces: to_spaces,
            ..indent
        },
    );
    replace_active_text(app, text);
    set_indent(
        app,
        IndentSettings {
            insert_spaces: to_spaces,
            ..indent
        },
    );
}

/// 裁剪活动标签每行行尾空白。
pub fn trim_active_trailing(app: &mut QraftApp) {
    let text = trim_trailing_whitespace(&current_text(app));
    replace_active_text(app, text);
}

/// 打开（或聚焦已打开的）文件标签；正文按 UTF-8 / LF 处理。
pub fn open_path(app: &mut QraftApp, path: PathBuf, text: &str) {
    open_loaded(
        app,
        path,
        LoadedText {
            text: normalize_newlines(text),
            encoding: "utf-8".to_string(),
            eol: Eol::Lf,
        },
    );
}

/// 打开文件：按大小路由到普通编辑标签或只读大文件视图。
///
/// 对话框、拖放、文件夹树、文件关联与外部重新加载共用此入口；
/// 超过 [`crate::tools::large_file::MAX_EDIT_BYTES`] 的文件不整读进内存。
pub fn open_file(app: &mut QraftApp, path: PathBuf) {
    if crate::tools::large_file::is_large_file(&path) {
        open_large(app, path);
        return;
    }
    match read_text_file(&path) {
        Ok(loaded) => open_loaded(app, path, loaded),
        Err(error) => app.notify_error(
            bi(app.lang, "无法打开文件", "Cannot open file").to_string(),
            error.to_string(),
        ),
    }
}

/// 打开只读大文件标签并启动后台行索引扫描。
pub fn open_large(app: &mut QraftApp, path: PathBuf) {
    stash_active(app);
    if let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    {
        app.editor.active = index;
        app.editor.completion = CompletionState::default();
        app.editor.external_change = None;
        let state = app.tool_state("text_editor");
        state.input = TextEdit::new("");
        state.file = Some(path);
        sync_prefs(app);
        return;
    }
    let id = app.editor.alloc_id();
    let indent = default_indent(app);
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mtime = file_mtime(&path);
    app.editor.tabs.push(EditorTab {
        id,
        path: Some(path.clone()),
        name,
        text: String::new(),
        saved: String::new(),
        mtime,
        pinned: false,
        folded: std::collections::BTreeSet::new(),
        encoding: "utf-8".to_string(),
        saved_encoding: "utf-8".to_string(),
        eol: Eol::Lf,
        saved_eol: Eol::Lf,
        indent,
        language: None,
        markdown_view: EditorMarkdownView::Edit,
        word_wrap: None,
        large: Some(crate::tools::large_file::LargeFileState::default()),
    });
    app.editor.active = app.editor.tabs.len() - 1;
    app.editor.completion = CompletionState::default();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new("");
    state.file = Some(path.clone());
    crate::tools::large_file::spawn_scan(app, id, &path);
    sync_prefs(app);
}

/// 打开带编码 / 行尾元数据的文件标签（编码探测或指定编码读取后调用）。
pub fn open_loaded(app: &mut QraftApp, path: PathBuf, loaded: LoadedText) {
    stash_active(app);
    if let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    {
        record_nav(app);
        app.editor.active = index;
        app.editor.completion = CompletionState::default();
        app.editor.external_change = None;
        let text = app.editor.tabs[index].text.clone();
        let path = app.editor.tabs[index].path.clone();
        let state = app.tool_state("text_editor");
        state.input = TextEdit::new(text);
        state.file = path;
        sync_prefs(app);
        return;
    }
    record_nav(app);
    app.editor.completion = CompletionState::default();
    let id = app.editor.alloc_id();
    let indent = default_indent(app);
    let text = loaded.text.clone();
    app.editor.tabs.push(tab_for_path(path, loaded, id, indent));
    app.editor.active = app.editor.tabs.len() - 1;
    let path = app.editor.tabs[app.editor.active].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
    sync_prefs(app);
}

/// 标签达到该数量时显示「全部标签」下拉。
///
/// 声明式布局读不到标签条的实际宽度，因此用数量阈值作为确定性判据；
/// 下拉是横向滚动的补充入口，不替代原有标签条。
pub const TAB_OVERFLOW_THRESHOLD: usize = 6;

/// 是否显示「全部标签」下拉。
#[must_use]
pub fn tab_overflow_visible(count: usize) -> bool {
    count >= TAB_OVERFLOW_THRESHOLD
}

/// 新建空白标签。
pub fn new_tab(app: &mut QraftApp) {
    stash_active(app);
    record_nav(app);
    app.editor.completion = CompletionState::default();
    app.editor.hover = None;
    let index = app.editor.tabs.len() + 1;
    let id = app.editor.alloc_id();
    let indent = default_indent(app);
    let mut tab = EditorTab::untitled(id, index, app.lang);
    tab.indent = indent;
    app.editor.tabs.push(tab);
    app.editor.active = app.editor.tabs.len() - 1;
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new("");
    state.file = None;
    sync_prefs(app);
}

/// 切换活动标签。
pub fn switch(app: &mut QraftApp, index: usize) {
    if index >= app.editor.tabs.len() || index == app.editor.active {
        return;
    }
    stash_active(app);
    record_nav(app);
    app.editor.active = index;
    app.editor.completion = CompletionState::default();
    app.editor.hover = None;
    app.editor.external_change = None;
    let text = app.editor.tabs[index].text.clone();
    let path = app.editor.tabs[index].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
    sync_prefs(app);
}

/// 当前活动标签与光标位置（位置历史用）。
fn nav_entry(app: &QraftApp) -> Option<NavEntry> {
    let tab = app.editor.active_tab()?;
    let offset = app
        .tools
        .get("text_editor")
        .map_or(0, |state| state.input.focus);
    Some(NavEntry {
        tab_id: tab.id,
        offset,
    })
}

/// 记录当前位置（切标签、查找跳转、全局搜索跳转时调用）。
pub fn record_nav(app: &mut QraftApp) {
    if let Some(entry) = nav_entry(app) {
        app.editor.nav.push(entry);
    }
}

/// 跳到指定标签与偏移；用于位置历史。
fn goto_nav(app: &mut QraftApp, entry: &NavEntry) {
    if let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.id == entry.tab_id)
    {
        if index != app.editor.active {
            stash_active(app);
            app.editor.active = index;
            app.editor.external_change = None;
            let text = app.editor.tabs[index].text.clone();
            let path = app.editor.tabs[index].path.clone();
            let state = app.tool_state("text_editor");
            state.input = TextEdit::new(text);
            state.file = path;
        }
        let state = app.tool_state("text_editor");
        let offset = entry.offset.min(state.input.text.len());
        state.input.set_caret(offset);
        state.input.focused = true;
        sync_prefs(app);
    }
}

/// 位置历史后退（`Alt+←`），自动跳过已关闭标签。
pub fn nav_back(app: &mut QraftApp) -> bool {
    let Some(current) = nav_entry(app) else {
        return false;
    };
    let open: std::collections::BTreeSet<u64> = app.editor.tabs.iter().map(|tab| tab.id).collect();
    let Some(target) = app.editor.nav.back_where(current, |id| open.contains(&id)) else {
        return false;
    };
    goto_nav(app, &target);
    true
}

/// 位置历史前进（`Alt+→`），自动跳过已关闭标签。
pub fn nav_forward(app: &mut QraftApp) -> bool {
    let Some(current) = nav_entry(app) else {
        return false;
    };
    let open: std::collections::BTreeSet<u64> = app.editor.tabs.iter().map(|tab| tab.id).collect();
    let Some(target) = app
        .editor
        .nav
        .forward_where(current, |id| open.contains(&id))
    else {
        return false;
    };
    goto_nav(app, &target);
    true
}

/// `Alt+1..9` 直达第 N 个标签（1-based，超出标签数夹到末尾）；返回是否消费按键。
pub fn select_tab_number(app: &mut QraftApp, number: usize) -> bool {
    let count = app.editor.tabs.len();
    if number == 0 || count == 0 {
        return false;
    }
    let index = (number - 1).min(count - 1);
    if index != app.editor.active {
        switch(app, index);
    }
    true
}

/// 下一个 / 上一个标签（Ctrl+Tab / Ctrl+Shift+Tab，循环）。
pub fn cycle_tab(app: &mut QraftApp, forward: bool) {
    let count = app.editor.tabs.len();
    if count < 2 {
        return;
    }
    let next = if forward {
        (app.editor.active + 1) % count
    } else {
        (app.editor.active + count - 1) % count
    };
    switch(app, next);
}

/// 左栏显示开关（View 菜单 / Ctrl+B）。
pub fn toggle_sidebar(app: &mut QraftApp) {
    app.editor.sidebar_visible = !app.editor.sidebar_visible;
}

/// 固定 / 取消固定标签；固定标签稳定排在最前。
pub fn toggle_pin(app: &mut QraftApp, index: usize) {
    if index >= app.editor.tabs.len() {
        return;
    }
    let active_id = app.editor.active_tab().map(|tab| tab.id);
    let pin = !app.editor.tabs[index].pinned;
    app.editor.tabs[index].pinned = pin;
    // 稳定分区：固定 tab 保持相对顺序在前，其余保持相对顺序在后。
    let mut pinned: Vec<EditorTab> = Vec::new();
    let mut normal: Vec<EditorTab> = Vec::new();
    for tab in app.editor.tabs.drain(..) {
        if tab.pinned {
            pinned.push(tab);
        } else {
            normal.push(tab);
        }
    }
    pinned.extend(normal);
    app.editor.tabs = pinned;
    if let Some(active_id) = active_id
        && let Some(position) = app.editor.tabs.iter().position(|tab| tab.id == active_id)
    {
        app.editor.active = position;
    }
    sync_prefs(app);
}

/// 拖拽重排标签：把 `from` 移到 `to`；固定区仍稳定排在前面（与 `toggle_pin` 同约束）。
pub fn reorder_tab(app: &mut QraftApp, from: usize, to: usize) {
    if from >= app.editor.tabs.len() || to >= app.editor.tabs.len() || from == to {
        return;
    }
    let active_id = app.editor.active_tab().map(|tab| tab.id);
    let tab = app.editor.tabs.remove(from);
    let to = to.min(app.editor.tabs.len());
    app.editor.tabs.insert(to, tab);
    let mut pinned: Vec<EditorTab> = Vec::new();
    let mut normal: Vec<EditorTab> = Vec::new();
    for tab in app.editor.tabs.drain(..) {
        if tab.pinned {
            pinned.push(tab);
        } else {
            normal.push(tab);
        }
    }
    pinned.extend(normal);
    app.editor.tabs = pinned;
    if let Some(active_id) = active_id
        && let Some(position) = app.editor.tabs.iter().position(|tab| tab.id == active_id)
    {
        app.editor.active = position;
    }
    sync_prefs(app);
}

/// 命中测试：窗口横坐标 `x` 对应的标签下标（取中心点最近者）。
///
/// `rects` 是上一帧标签条各标签的窗口矩形（`Cx::window_layout`），水平滚动后仍然准确。
pub fn tab_index_in(rects: &[(usize, [f32; 4])], x: f32) -> usize {
    let mut best = rects.first().map_or(0, |(index, _)| *index);
    let mut best_distance = f32::INFINITY;
    for (index, rect) in rects {
        let center = rect[2].mul_add(0.5, rect[0]);
        let distance = (x - center).abs();
        if distance < best_distance {
            best_distance = distance;
            best = *index;
        }
    }
    best
}

/// 查找匹配的底色 spans（当前匹配用强调色）；`cap` 限制绘制数量，超出降级。
///
/// spans 追加在语法 spans 之后：只带 `bg`，不影响着色与排版。
pub fn match_highlight_spans(
    ranges: &[(usize, usize)],
    selection: Option<(usize, usize)>,
    normal: rune::Color,
    active: rune::Color,
    cap: usize,
) -> Vec<rune::Span> {
    ranges
        .iter()
        .take(cap)
        .map(|(start, end)| {
            let color = if selection == Some((*start, *end)) {
                active
            } else {
                normal
            };
            rune::Span::new(*start, *end).bg(color, 1.0)
        })
        .collect()
}

/// 文本编辑器的选区（anchor/focus 归一化）；无选区返回 `None`。
pub fn selection_range(edit: &rune::TextEdit) -> Option<(usize, usize)> {
    if edit.anchor == edit.focus {
        return None;
    }
    Some(if edit.anchor <= edit.focus {
        (edit.anchor, edit.focus)
    } else {
        (edit.focus, edit.anchor)
    })
}

/// 命中测试：左栏列表纵坐标 `y` 对应的标签下标（取中心点最近者）。
pub fn list_index_in(rects: &[(usize, [f32; 4])], y: f32) -> usize {
    let mut best = rects.first().map_or(0, |(index, _)| *index);
    let mut best_distance = f32::INFINITY;
    for (index, rect) in rects {
        let center = rect[3].mul_add(0.5, rect[1]);
        let distance = (y - center).abs();
        if distance < best_distance {
            best_distance = distance;
            best = *index;
        }
    }
    best
}

/// 第一个有未保存修改的标签（窗口关闭流程逐个确认）。
pub fn first_dirty_tab(app: &QraftApp) -> Option<usize> {
    let active_text = app
        .tools
        .get("text_editor")
        .map(|state| state.input.text.as_str());
    app.editor
        .tabs
        .iter()
        .enumerate()
        .find(|(index, tab)| {
            tab.dirty(if *index == app.editor.active {
                active_text
            } else {
                None
            })
        })
        .map(|(index, _)| index)
}

/// 窗口关闭流程：继续提示下一个脏标签，全部处理完后关闭窗口。
fn advance_close_request(app: &mut QraftApp) {
    if !app.close_requested {
        return;
    }
    if let Some(index) = first_dirty_tab(app) {
        app.editor.pending_close = Some(index);
        return;
    }
    app.close_requested = false;
    if let Some(handle) = &app.handle {
        handle.close();
    }
}

/// 关闭标签前检查脏状态：干净则立即关闭，脏则挂起等待确认。
///
/// 返回 `true` 表示已关闭；`false` 表示等待确认或下标无效。
pub fn request_close(app: &mut QraftApp, index: usize) -> bool {
    if index >= app.editor.tabs.len() {
        return false;
    }
    let active_text = if index == app.editor.active {
        Some(current_text(app))
    } else {
        None
    };
    let dirty = app.editor.tabs[index].dirty(active_text.as_deref());
    if dirty {
        app.editor.pending_close = Some(index);
        return false;
    }
    close_tab(app, index);
    advance_close_request(app);
    advance_close_plan(app);
    true
}

/// 「关闭其他」：保留 `keep`，其余标签走逐个确认流程。
pub fn close_others(app: &mut QraftApp, keep: usize) {
    if keep >= app.editor.tabs.len() {
        return;
    }
    stash_active(app);
    let ids: Vec<u64> = app
        .editor
        .tabs
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != keep)
        .map(|(_, tab)| tab.id)
        .collect();
    start_close_plan(app, ids);
}

/// 「关闭右侧」：保留 `keep` 左侧与固定标签，关闭其右侧其余标签（逐个确认流程）。
pub fn close_right(app: &mut QraftApp, keep: usize) {
    if keep >= app.editor.tabs.len() {
        return;
    }
    stash_active(app);
    let ids: Vec<u64> = app
        .editor
        .tabs
        .iter()
        .enumerate()
        .filter(|(index, tab)| *index > keep && !tab.pinned)
        .map(|(_, tab)| tab.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    start_close_plan(app, ids);
}

/// 「关闭已保存」：关闭所有未固定的无修改标签（脏标签与固定标签保留）。
pub fn close_saved(app: &mut QraftApp) {
    let active_text = app
        .tools
        .get("text_editor")
        .map(|state| state.input.text.as_str());
    let ids: Vec<u64> = app
        .editor
        .tabs
        .iter()
        .enumerate()
        .filter(|(index, tab)| {
            !tab.pinned
                && !tab.dirty(if *index == app.editor.active {
                    active_text
                } else {
                    None
                })
        })
        .map(|(_, tab)| tab.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    stash_active(app);
    start_close_plan(app, ids);
}

/// 「全部关闭」：所有标签走逐个确认流程。
pub fn close_all_editors(app: &mut QraftApp) {
    stash_active(app);
    let ids: Vec<u64> = app.editor.tabs.iter().map(|tab| tab.id).collect();
    start_close_plan(app, ids);
}

fn start_close_plan(app: &mut QraftApp, ids: Vec<u64>) {
    app.editor.pending_close_queue = ids;
    advance_close_plan(app);
}

fn advance_close_plan(app: &mut QraftApp) {
    while let Some(id) = app.editor.pending_close_queue.first().copied() {
        let Some(index) = app.editor.tabs.iter().position(|tab| tab.id == id) else {
            app.editor.pending_close_queue.remove(0);
            continue;
        };
        if request_close(app, index) {
            continue;
        }
        return;
    }
}

/// 按标签的编码与行尾写回正文；覆盖保存前把旧内容快照到本地历史。
fn write_tab_text(app: &QraftApp, index: usize, path: &Path, text: &str) -> std::io::Result<()> {
    let Some(tab) = app.editor.tabs.get(index) else {
        return Err(std::io::Error::other("editor tab is missing"));
    };
    snapshot_before_save(path);
    write_text_file(path, text, &tab.encoding, tab.eol)
}

#[cfg(test)]
static TEST_HISTORY_DIR: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
#[cfg(test)]
static TEST_HISTORY_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 测试并行时隔离本地历史目录，避免共享全局数据目录互相覆盖。
#[cfg(test)]
fn set_test_history_dir(path: PathBuf) {
    *TEST_HISTORY_DIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
}

/// 与 Tauri/GPUI 同口径的本地历史存储根（本壳隔离在 `cn.wait.qraft.rune` 下）。
fn history_store() -> FileHistoryStore {
    #[cfg(test)]
    let test_path = TEST_HISTORY_DIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    #[cfg(test)]
    if let Some(path) = test_path {
        return FileHistoryStore::new(path);
    }
    FileHistoryStore::new(crate::prefs::data_dir().join("file-history"))
}

fn unix_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

/// 覆盖保存前把磁盘旧内容快照到 `file-history/`；失败不阻塞保存。
fn snapshot_before_save(path: &Path) {
    if let Some(path) = path.to_str() {
        let _ = history_store().snapshot_before_write(path, unix_now_ms());
    }
}

fn decode_snapshot(bytes: &[u8]) -> String {
    let encoding = detect_encoding(bytes);
    normalize_newlines(&decode_text(bytes, encoding))
}

/// 格式化历史快照时间（本地时区）；无效时间回退毫秒数。
#[must_use]
pub fn format_history_time(ms: u64) -> String {
    let millis = i64::try_from(ms).unwrap_or(i64::MAX);
    chrono::DateTime::from_timestamp_millis(millis).map_or_else(
        || format!("{ms} ms"),
        |utc| {
            utc.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        },
    )
}

/// 打开指定标签的本地历史弹窗。
pub fn open_history(app: &mut QraftApp, tab_id: u64) {
    let Some(tab) = app.editor.tabs.iter().find(|tab| tab.id == tab_id) else {
        return;
    };
    let Some(path) = tab.path.clone() else {
        return;
    };
    let items = history_store().list_snapshots(&path.to_string_lossy());
    let selected = items.first().map(|item| item.id.clone());
    app.editor.history = Some(EditorHistoryDialog {
        tab_id,
        path,
        items,
        selected,
        confirm_clear: false,
    });
}

/// 关闭本地历史弹窗。
pub fn close_history(app: &mut QraftApp) {
    app.editor.history = None;
}

/// 选中某个历史快照。
pub fn select_history(app: &mut QraftApp, id: String) {
    if let Some(dialog) = app.editor.history.as_mut() {
        dialog.selected = Some(id);
        dialog.confirm_clear = false;
    }
}

/// 第一次点击「清空历史」进入确认态；再次点击才真正清空。
pub fn request_clear_history(app: &mut QraftApp) {
    let Some(dialog) = app.editor.history.as_mut() else {
        return;
    };
    if dialog.confirm_clear {
        clear_history(app);
    } else {
        dialog.confirm_clear = true;
    }
}

/// 清空当前文件全部历史快照并刷新列表。
pub fn clear_history(app: &mut QraftApp) {
    let Some(dialog) = app.editor.history.clone() else {
        return;
    };
    let path = dialog.path.to_string_lossy().into_owned();
    if let Err(error) = history_store().clear_snapshots(&path) {
        app.notify_error(
            bi(app.lang, "清空历史失败", "Failed to clear history").to_string(),
            error.to_string(),
        );
        return;
    }
    if let Some(dialog) = app.editor.history.as_mut() {
        dialog.items.clear();
        dialog.selected = None;
        dialog.confirm_clear = false;
    }
    app.notify(
        bi(app.lang, "历史已清空", "History cleared").to_string(),
        app.editor
            .history
            .as_ref()
            .map_or_else(String::new, |dialog| dialog.path.display().to_string()),
    );
}

/// 把选中的历史版本恢复到新标签（不动原文件，由用户自行保存）。
pub fn restore_history(app: &mut QraftApp) {
    let Some(dialog) = app.editor.history.clone() else {
        return;
    };
    let Some(selected) = dialog.selected.as_deref() else {
        return;
    };
    let bytes = match history_store().read_snapshot(&dialog.path.to_string_lossy(), selected) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(app.lang, "读取历史失败", "Failed to read history").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    let text = decode_snapshot(&bytes);
    let saved_at = dialog
        .items
        .iter()
        .find(|item| item.id == selected)
        .map_or(0, |item| item.saved_at_ms);
    let base_name = dialog.path.file_name().map_or_else(
        || dialog.path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let name = format!("{base_name} · {}", format_history_time(saved_at));
    new_tab(app);
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        tab.name = name;
        tab.path = None;
        tab.text.clone_from(&text);
        tab.saved.clear();
        tab.mtime = None;
    }
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = None;
    app.editor.history = None;
    mark_dirty(app);
    sync_prefs(app);
    app.notify(
        bi(app.lang, "已恢复历史版本", "History restored").to_string(),
        bi(
            app.lang,
            "内容已写入新标签，保存前不会覆盖原文件",
            "Restored into a new tab; the original file is untouched until you save",
        )
        .to_string(),
    );
}

/// 以「当前编辑 vs 历史版本」打开文本比较工具。
pub fn compare_history(app: &mut QraftApp) {
    let Some(dialog) = app.editor.history.clone() else {
        return;
    };
    let Some(selected) = dialog.selected.as_deref() else {
        return;
    };
    let bytes = match history_store().read_snapshot(&dialog.path.to_string_lossy(), selected) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(app.lang, "读取历史失败", "Failed to read history").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    let snapshot = decode_snapshot(&bytes);
    let current = if app
        .editor
        .tabs
        .get(app.editor.active)
        .is_some_and(|tab| tab.id == dialog.tab_id)
    {
        current_text(app)
    } else {
        app.editor
            .tabs
            .iter()
            .find(|tab| tab.id == dialog.tab_id)
            .map_or_else(|| current_text(app), |tab| tab.text.clone())
    };
    let saved_at = dialog
        .items
        .iter()
        .find(|item| item.id == selected)
        .map_or(0, |item| item.saved_at_ms);
    let name = dialog.path.file_name().map_or_else(
        || dialog.path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    app.editor.history = None;
    app.open_tool("text_compare");
    crate::tools::compare::open_pair(
        app,
        current,
        snapshot,
        Some(format!("{name} @ {}", format_history_time(saved_at))),
    );
}

/// 右键把标签设为/取消对比基准。
pub fn toggle_compare_selection(app: &mut QraftApp, tab_id: u64) {
    if app.editor.compare_selection == Some(tab_id) {
        app.editor.compare_selection = None;
        return;
    }
    if app.editor.tabs.iter().any(|tab| tab.id == tab_id) {
        app.editor.compare_selection = Some(tab_id);
    }
}

/// 把已选基准标签与当前标签交给文本比较工具（原文=基准，修改后=当前）。
pub fn compare_with_selected(app: &mut QraftApp, tab_id: u64) {
    let Some(left_id) = app.editor.compare_selection else {
        return;
    };
    if left_id == tab_id {
        return;
    }
    stash_active(app);
    let left = app
        .editor
        .tabs
        .iter()
        .find(|tab| tab.id == left_id)
        .map(|tab| (tab.name.clone(), tab.text.clone(), tab.large.is_some()));
    let right = app
        .editor
        .tabs
        .iter()
        .find(|tab| tab.id == tab_id)
        .map(|tab| (tab.name.clone(), tab.text.clone(), tab.large.is_some()));
    let (Some((left_name, left_text, left_large)), Some((right_name, right_text, right_large))) =
        (left, right)
    else {
        return;
    };
    if left_large || right_large {
        app.notify_error(
            bi(app.lang, "无法对比", "Cannot compare").to_string(),
            bi(
                app.lang,
                "大文件只读视图不参与标签对比",
                "Read-only large-file tabs cannot be compared",
            )
            .to_string(),
        );
        return;
    }
    app.editor.compare_selection = None;
    app.open_tool("text_compare");
    crate::tools::compare::open_pair(
        app,
        left_text,
        right_text,
        Some(format!("{left_name} ↔ {right_name}")),
    );
}

/// 保存指定标签（右键菜单）；活动标签走完整保存流程。
pub fn save_tab(app: &mut QraftApp, tx: &mut Tx, tab_id: u64) -> bool {
    let Some(index) = app.editor.tabs.iter().position(|tab| tab.id == tab_id) else {
        return false;
    };
    if app.editor.tabs[index].large.is_some() {
        notify_read_only(app);
        return false;
    }
    if index == app.editor.active {
        save_active(app, tx);
        return true;
    }
    let Some(path) = app.editor.tabs[index].path.clone() else {
        return false;
    };
    let text = app.editor.tabs[index].text.clone();
    if save_conflict(app, index).is_some() {
        app.notify_error(
            bi(app.lang, "保存被阻止", "Save blocked").to_string(),
            bi(
                app.lang,
                "文件已在磁盘上修改；请打开该标签后重新加载",
                "File changed on disk; open the tab and reload first",
            )
            .to_string(),
        );
        return false;
    }
    if let Err(error) = write_tab_text(app, index, &path, &text) {
        app.notify_error(
            bi(app.lang, "保存失败", "Save failed").to_string(),
            error.to_string(),
        );
        return false;
    }
    if let Some(tab) = app.editor.tabs.get_mut(index) {
        tab.saved = text;
        tab.saved_encoding.clone_from(&tab.encoding);
        tab.saved_eol = tab.eol;
        tab.mtime = file_mtime(&path);
    }
    app.notify(
        bi(app.lang, "已保存", "Saved").to_string(),
        path.display().to_string(),
    );
    true
}

/// 全部保存：有路径的脏标签直接写盘；活动未命名标签转「另存为」。
pub fn save_all(app: &mut QraftApp, tx: &mut Tx) {
    stash_active(app);
    let active = app.editor.active;
    let active_text = current_text(app);
    let mut saved = 0usize;
    let mut blocked = 0usize;
    for index in 0..app.editor.tabs.len() {
        if app.editor.tabs[index].large.is_some() {
            continue;
        }
        let Some(path) = app.editor.tabs[index].path.clone() else {
            if index == active {
                save_active(app, tx);
            }
            continue;
        };
        let text = if index == active {
            active_text.clone()
        } else {
            app.editor.tabs[index].text.clone()
        };
        if !app.editor.tabs[index].dirty(Some(&text)) {
            continue;
        }
        if save_conflict(app, index).is_some() {
            blocked += 1;
            continue;
        }
        if let Err(error) = write_tab_text(app, index, &path, &text) {
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                format!("{}: {error}", path.display()),
            );
            continue;
        }
        if let Some(tab) = app.editor.tabs.get_mut(index) {
            tab.saved = text;
            tab.saved_encoding.clone_from(&tab.encoding);
            tab.saved_eol = tab.eol;
            tab.mtime = file_mtime(&path);
        }
        saved += 1;
    }
    if blocked > 0 {
        app.notify_error(
            bi(app.lang, "部分文件未保存", "Some files were not saved").to_string(),
            format!(
                "{blocked} {}",
                bi(
                    app.lang,
                    "个文件已在磁盘上修改，请重新加载后再保存",
                    "files changed on disk; reload before saving"
                )
            ),
        );
    } else if saved > 0 {
        app.notify(
            bi(app.lang, "已全部保存", "All saved").to_string(),
            format!("{saved} {}", bi(app.lang, "个文件", "files")),
        );
    }
    sync_prefs(app);
}

/// 重开最近关闭的标签（栈上限 20）；同一路径已打开时聚焦既有标签。
pub fn reopen_closed(app: &mut QraftApp) -> bool {
    let Some(closed) = app.editor.closed.pop() else {
        return false;
    };
    stash_active(app);
    if let Some(path) = &closed.path
        && let Some(index) = app
            .editor
            .tabs
            .iter()
            .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    {
        switch(app, index);
        return true;
    }
    let id = app.editor.alloc_id();
    app.editor.tabs.push(EditorTab {
        id,
        path: closed.path,
        name: closed.name,
        text: closed.text.clone(),
        saved: closed.saved,
        mtime: closed.mtime,
        pinned: closed.pinned,
        folded: std::collections::BTreeSet::new(),
        encoding: closed.encoding,
        saved_encoding: closed.saved_encoding,
        eol: closed.eol,
        saved_eol: closed.saved_eol,
        indent: closed.indent,
        language: closed.language,
        markdown_view: EditorMarkdownView::Edit,
        word_wrap: None,
        large: None,
    });
    app.editor.active = app.editor.tabs.len() - 1;
    let path = app.editor.tabs[app.editor.active].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(closed.text);
    state.file = path;
    sync_prefs(app);
    true
}

/// 保存并关闭挂起的标签；无路径时先弹「另存为」。
pub fn save_and_close(app: &mut QraftApp, tx: &mut Tx) {
    let Some(index) = app.editor.pending_close.take() else {
        return;
    };
    if index >= app.editor.tabs.len() {
        return;
    }
    let active = index == app.editor.active;
    let text = if active {
        current_text(app)
    } else {
        app.editor.tabs[index].text.clone()
    };
    if let Some(path) = app.editor.tabs[index].path.clone() {
        if let Some(conflict) = save_conflict(app, index) {
            app.editor.pending_close = Some(index);
            app.editor.external_change = Some(conflict);
            app.notify_error(
                bi(app.lang, "保存被阻止", "Save blocked").to_string(),
                bi(
                    app.lang,
                    "文件已在磁盘上修改：请先重新加载，或取消关闭后点「忽略」",
                    "File changed on disk: reload first, or cancel and choose Ignore",
                )
                .to_string(),
            );
            return;
        }
        if let Err(error) = write_tab_text(app, index, &path, &text) {
            app.editor.pending_close = Some(index);
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        if let Some(tab) = app.editor.tabs.get_mut(index) {
            tab.saved = text;
            tab.saved_encoding.clone_from(&tab.encoding);
            tab.saved_eol = tab.eol;
            tab.mtime = file_mtime(&path);
        }
        close_tab(app, index);
        advance_close_request(app);
        advance_close_plan(app);
        return;
    }
    let suggested = app.editor.tabs[index].name.clone();
    let options = FileDialogOptions {
        title: bi(app.lang, "保存文本文件", "Save text file").to_string(),
        file_name: Some(suggested),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
    tx.save_file(
        options,
        move |app: &mut QraftApp, result: rune::FileDialogResult, _tx: &mut Tx| {
            let Ok(Some(path)) = result else {
                app.editor.pending_close = Some(index);
                return;
            };
            if index >= app.editor.tabs.len() {
                return;
            }
            if let Err(error) = write_tab_text(app, index, &path, &text) {
                app.editor.pending_close = Some(index);
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Some(tab) = app.editor.tabs.get_mut(index) {
                tab.path = Some(path.clone());
                tab.name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                tab.saved = text;
                tab.saved_encoding.clone_from(&tab.encoding);
                tab.saved_eol = tab.eol;
                tab.mtime = file_mtime(&path);
            }
            close_tab(app, index);
            advance_close_request(app);
            advance_close_plan(app);
        },
    );
}

/// 放弃修改并关闭挂起的标签。
pub fn discard_close(app: &mut QraftApp) {
    let Some(index) = app.editor.pending_close.take() else {
        return;
    };
    close_tab(app, index);
    advance_close_request(app);
    advance_close_plan(app);
}

/// 取消关闭（保留草稿）。
pub fn cancel_close(app: &mut QraftApp) {
    app.close_requested = false;
    app.editor.pending_close = None;
}

/// 关闭标签；返回是否仍有标签（不存在时 false）。
pub fn close_tab(app: &mut QraftApp, index: usize) -> bool {
    if index >= app.editor.tabs.len() {
        return !app.editor.tabs.is_empty();
    }
    app.editor.hover = None;
    // 活动标签以 ToolState 为准；关闭前把它并入已关闭快照，供 Ctrl+Shift+T 重开。
    let active_text = if index == app.editor.active {
        Some(current_text(app))
    } else {
        None
    };
    let is_large = app.editor.tabs[index].large.is_some();
    if let Some(state) = app.editor.tabs[index].large.as_ref() {
        // 关闭即取消行索引与搜索，后台不再读盘。
        state.cancel_jobs();
    }
    if !is_large {
        let closed = {
            let tab = &app.editor.tabs[index];
            ClosedTab {
                path: tab.path.clone(),
                name: tab.name.clone(),
                text: active_text.unwrap_or_else(|| tab.text.clone()),
                saved: tab.saved.clone(),
                mtime: tab.mtime,
                pinned: tab.pinned,
                encoding: tab.encoding.clone(),
                saved_encoding: tab.saved_encoding.clone(),
                eol: tab.eol,
                saved_eol: tab.saved_eol,
                indent: tab.indent,
                language: tab.language.clone(),
            }
        };
        app.editor.closed.push(closed);
        if app.editor.closed.len() > 20 {
            app.editor.closed.remove(0);
        }
    }
    app.editor.tabs.remove(index);
    if app.editor.tabs.is_empty() {
        new_tab(app);
        return false;
    }
    if app.editor.active >= index {
        app.editor.active = app.editor.active.saturating_sub(1);
    }
    app.editor.active = app.editor.active.min(app.editor.tabs.len() - 1);
    load_active_into_state(app);
    sync_prefs(app);
    true
}

/// 当前活动标签的正文（以 `ToolState` 为准）。
pub fn current_text(app: &QraftApp) -> String {
    app.tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone())
}

/// 标记正文已变（跨标签替换后调用），仅让下一次 2s 轮询重写草稿。
pub fn mark_dirty(app: &mut QraftApp) {
    app.editor.drafts_fingerprint = None;
}

/// 保存前冲突校验：磁盘内容已被外部改写（或删除）时返回冲突路径。
///
/// 只比较内容：仅 mtime 变化（touch / 保存事件）不算冲突，由调用方刷新基准。
fn save_conflict(app: &QraftApp, index: usize) -> Option<PathBuf> {
    let tab = app.editor.tabs.get(index)?;
    let path = tab.path.clone()?;
    let expected = tab.mtime?;
    let current = file_mtime(&path);
    if current == Some(expected) {
        return None;
    }
    match read_text_file_with_encoding(&path, Some(&tab.saved_encoding)) {
        Ok(disk) if disk.text != tab.saved => Some(path),
        Ok(_) => None,
        Err(_) => Some(path),
    }
}

/// 保存活动标签；无路径时弹出另存为。
pub fn save_active(app: &mut QraftApp, tx: &mut Tx) {
    if app
        .editor
        .active_tab()
        .is_some_and(|tab| tab.large.is_some())
    {
        notify_read_only(app);
        return;
    }
    let text = current_text(app);
    let path = app.editor.active_tab().and_then(|tab| tab.path.clone());
    if let Some(path) = path {
        if let Some(conflict) = save_conflict(app, app.editor.active) {
            app.editor.external_change = Some(conflict);
            app.notify_error(
                bi(app.lang, "保存被阻止", "Save blocked").to_string(),
                bi(
                    app.lang,
                    "文件已在磁盘上修改：请先重新加载，或点「忽略」后再保存覆盖",
                    "File changed on disk: reload first, or Ignore and save again to overwrite",
                )
                .to_string(),
            );
            return;
        }
        if let Err(error) = write_tab_text(app, app.editor.active, &path, &text) {
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
            tab.saved.clone_from(&text);
            tab.saved_encoding.clone_from(&tab.encoding);
            tab.saved_eol = tab.eol;
            tab.mtime = file_mtime(&path);
        }
        app.notify(
            bi(app.lang, "已保存", "Saved").to_string(),
            path.display().to_string(),
        );
        return;
    }
    let options = FileDialogOptions {
        title: bi(app.lang, "保存文本文件", "Save text file").to_string(),
        file_name: Some("untitled.txt".to_string()),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        if let Ok(Some(path)) = result {
            let text = current_text(app);
            if let Err(error) = write_tab_text(app, app.editor.active, &path, &text) {
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
                tab.path = Some(path.clone());
                tab.name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                tab.saved = text;
                tab.saved_encoding.clone_from(&tab.encoding);
                tab.saved_eol = tab.eol;
                tab.mtime = file_mtime(&path);
            }
            sync_prefs(app);
            app.notify(
                bi(app.lang, "已保存", "Saved").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 另存为：始终弹窗。
pub fn save_as(app: &QraftApp, tx: &mut Tx) {
    if app
        .editor
        .active_tab()
        .is_some_and(|tab| tab.large.is_some())
    {
        return;
    }
    let options = FileDialogOptions {
        title: bi(app.lang, "另存为", "Save as").to_string(),
        file_name: Some("untitled.txt".to_string()),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        if let Ok(Some(path)) = result {
            let text = current_text(app);
            if let Err(error) = write_tab_text(app, app.editor.active, &path, &text) {
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
                tab.path = Some(path.clone());
                tab.name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                tab.saved = text;
                tab.saved_encoding.clone_from(&tab.encoding);
                tab.saved_eol = tab.eol;
                tab.mtime = file_mtime(&path);
            }
            sync_prefs(app);
        }
    });
}

/// 大文件只读标签上的保存类动作统一提示，不写盘。
fn notify_read_only(app: &mut QraftApp) {
    app.notify(
        bi(app.lang, "只读视图", "Read-only view").to_string(),
        bi(
            app.lang,
            "超过 20MB 的文件以只读方式打开；保存已禁用",
            "Files over 20MB open read-only; saving is disabled",
        )
        .to_string(),
    );
}

fn stash_active(app: &mut QraftApp) {
    let text = current_text(app);
    app.editor.stash(&text);
}

fn sync_prefs(app: &mut QraftApp) {
    app.prefs.editor_tabs = app
        .editor
        .tabs
        .iter()
        .filter_map(|tab| tab.path.as_ref().map(|path| path.display().to_string()))
        .collect();
    app.prefs.editor_active = app.editor.active;
    app.prefs.save();
    persist_drafts(app);
}

/// 当前查找匹配器；空查询返回 `None`，非法正则返回错误。
pub fn matcher(app: &QraftApp) -> Result<Option<regex::Regex>, String> {
    let query = app.editor.find.query.text.trim();
    if query.is_empty() {
        return Ok(None);
    }
    let mut pattern = if app.editor.find.regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if app.editor.find.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!app.editor.find.case_sensitive)
        .build()
        .map(Some)
        .map_err(|error| error.to_string())
}

/// 全部匹配范围。
pub fn matches(app: &QraftApp) -> Result<Vec<(usize, usize)>, String> {
    let Some(matcher) = matcher(app)? else {
        return Ok(Vec::new());
    };
    Ok(matcher
        .find_iter(&current_text(app))
        .map(|found| (found.start(), found.end()))
        .collect())
}

/// 跳到下一个 / 上一个匹配并选中。
pub fn find_step(app: &mut QraftApp, forward: bool) {
    let Ok(ranges) = matches(app) else {
        return;
    };
    if ranges.is_empty() {
        return;
    }
    record_nav(app);
    let state = app.tool_state("text_editor");
    let caret = state.input.focus.min(state.input.text.len());
    let index = if forward {
        ranges
            .iter()
            .position(|&(start, _)| start >= caret)
            .unwrap_or(0)
    } else {
        ranges
            .iter()
            .rposition(|&(_, end)| end <= caret)
            .unwrap_or(ranges.len() - 1)
    };
    let (start, end) = ranges[index];
    state.input.anchor = start;
    state.input.focus = end;
    state.input.focused = true;
}

/// 把全部查找命中变成多光标选区（等价于「高亮全部匹配」的可编辑表达）。
///
/// `rune-kit` 的 `TextArea` 没有匹配装饰 API；多选区能让所有命中可见并可
/// 一次性编辑/替换，同时保留原有上一个/下一个导航。
pub fn select_all_matches(app: &mut QraftApp) -> usize {
    let Ok(ranges) = matches(app) else {
        return 0;
    };
    if ranges.is_empty() {
        return 0;
    }
    record_nav(app);
    let state = app.tool_state("text_editor");
    state.input.clear_extra_carets();
    state.input.set_selection(ranges[0].0, ranges[0].1);
    for &(start, end) in &ranges[1..] {
        state.input.add_selection(start, end);
    }
    state.input.focused = true;
    ranges.len()
}

/// 替换当前选中（不是匹配则先跳到下一个）；返回替换次数。
pub fn replace_current(app: &mut QraftApp) -> usize {
    let Ok(Some(matcher)) = matcher(app) else {
        return 0;
    };
    let replacement = app.editor.find.replace.text.clone();
    let state = app.tool_state("text_editor");
    let (start, end) = (
        state.input.anchor.min(state.input.focus),
        state.input.anchor.max(state.input.focus),
    );
    let selected = state.input.text.get(start..end).unwrap_or("");
    if !selected.is_empty() && matcher.is_match(selected) {
        let mut next = String::with_capacity(state.input.text.len());
        next.push_str(&state.input.text[..start]);
        next.push_str(&replacement);
        next.push_str(&state.input.text[end..]);
        state.input = TextEdit::new(next);
        state.input.anchor = start + replacement.len();
        state.input.focus = state.input.anchor;
        state.input.focused = true;
        return 1;
    }
    find_step(app, true);
    0
}

/// 替换全部匹配；返回替换次数。
pub fn replace_all(app: &mut QraftApp) -> usize {
    let Ok(Some(matcher)) = matcher(app) else {
        return 0;
    };
    let replacement = app.editor.find.replace.text.clone();
    let text = current_text(app);
    let count = matcher.find_iter(&text).count();
    if count == 0 {
        return 0;
    }
    let next = matcher
        .replace_all(&text, regex::NoExpand(&replacement))
        .into_owned();
    app.tool_state("text_editor").input = TextEdit::new(next);
    count
}

/// 按扩展名取语法高亮语言（rune-kit 的命名）。
pub fn language_for(path: Option<&Path>) -> Option<&'static str> {
    let path = path?;
    if path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("mdx"))
    {
        return Some("markdown");
    }
    rune_kit::syntax::lang_for_path(path.to_str()?)
}

/// 当前标签是否为 Markdown 文档（`.md` / `.markdown` / `.mdx` 或手动语言覆盖）。
#[must_use]
pub fn is_markdown_tab(tab: &EditorTab) -> bool {
    tab.effective_language() == Some("markdown")
}

/// 设置活动标签的 Markdown 视图（编辑 / 分屏 / 预览）。
pub fn set_markdown_view(app: &mut QraftApp, view: EditorMarkdownView) {
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        tab.markdown_view = view;
    }
}

/// 当前标签生效的自动换行：标签覆盖优先，否则跟随全局偏好。
#[must_use]
pub fn effective_word_wrap(app: &QraftApp) -> bool {
    app.editor
        .active_tab()
        .and_then(|tab| tab.word_wrap)
        .unwrap_or(app.prefs.editor_word_wrap)
}

/// 切换当前标签的自动换行覆盖（写入标签，不改全局偏好）。
pub fn toggle_word_wrap(app: &mut QraftApp) {
    let default = app.prefs.editor_word_wrap;
    if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
        let current = tab.word_wrap.unwrap_or(default);
        tab.word_wrap = Some(!current);
    }
}

/// 单次补全最多返回的候选数（与 GPUI/NSH 同口径）。
pub const COMPLETION_MAX_ITEMS: usize = 50;
/// 触发补全所需的最小前缀字符数。
pub const COMPLETION_MIN_PREFIX: usize = 2;
/// 大文件只扫描光标前后各 10 万字符。
const COMPLETION_SCAN_RADIUS: usize = 100_000;

fn is_completion_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// 返回光标前标识符前缀的起始字节与文本；光标不在标识符上时返回 `None`。
#[must_use]
pub fn completion_prefix_at(text: &str, caret: usize) -> Option<(usize, &str)> {
    let mut end = caret.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let before = &text[..end];
    let mut start = end;
    for (index, ch) in before.char_indices().rev() {
        if !is_completion_word_char(ch) {
            break;
        }
        start = index;
    }
    (start < end).then_some((start, &text[start..end]))
}

fn completion_scan_window(text: &str, caret: usize) -> &str {
    if text.len() <= COMPLETION_SCAN_RADIUS * 2 {
        return text;
    }
    let before = &text[..caret];
    let start = before
        .char_indices()
        .rev()
        .nth(COMPLETION_SCAN_RADIUS)
        .map_or(0, |(index, _)| index);
    let after = &text[caret..];
    let end = after
        .char_indices()
        .nth(COMPLETION_SCAN_RADIUS)
        .map_or(text.len(), |(index, _)| caret + index);
    &text[start..end]
}

fn push_completion_word(
    unique: &mut std::collections::HashSet<String>,
    current: &mut String,
    prefix: &str,
    prefix_chars: usize,
) {
    if current.chars().count() > prefix_chars && current.starts_with(prefix) && current != prefix {
        unique.insert(current.clone());
    }
    current.clear();
}

/// 当前文档词级补全：标识符含字母数字/下划线，前缀至少 2 字符，
/// 候选按长度再字典序排序并截断到 `limit`（大文件只扫描光标附近窗口）。
#[must_use]
pub fn word_completions(text: &str, caret: usize, limit: usize) -> Vec<String> {
    let caret = caret.min(text.len());
    let Some((_, prefix)) = completion_prefix_at(text, caret) else {
        return Vec::new();
    };
    let prefix_chars = prefix.chars().count();
    if prefix_chars < COMPLETION_MIN_PREFIX {
        return Vec::new();
    }
    let window = completion_scan_window(text, caret);
    let mut unique = std::collections::HashSet::new();
    let mut current = String::new();
    for ch in window.chars() {
        if is_completion_word_char(ch) {
            current.push(ch);
        } else {
            push_completion_word(&mut unique, &mut current, prefix, prefix_chars);
        }
    }
    push_completion_word(&mut unique, &mut current, prefix, prefix_chars);
    let mut words: Vec<String> = unique.into_iter().collect();
    words.sort_by(|a, b| {
        a.chars()
            .count()
            .cmp(&b.chars().count())
            .then_with(|| a.cmp(b))
    });
    words.truncate(limit);
    words
}

/// 内建语言服务补全：符号 → 关键字 → 内建函数优先，再合并文档词级候选。
#[must_use]
pub fn language_completions(
    text: &str,
    caret: usize,
    language: Option<&str>,
    limit: usize,
) -> Vec<String> {
    let mut items = crate::logic::lang_service::semantic_completions(text, caret, language, limit);
    if items.len() >= limit {
        return items;
    }
    for word in word_completions(text, caret, limit) {
        if !items.contains(&word) {
            items.push(word);
        }
        if items.len() >= limit {
            break;
        }
    }
    items
}

/// 打开词级/语言服务补全；没有候选时给出提示并返回 `false`。
pub fn open_completion(app: &mut QraftApp) -> bool {
    if app
        .editor
        .active_tab()
        .is_some_and(|tab| tab.large.is_some())
    {
        notify_read_only(app);
        return false;
    }
    let language = active_language(app).map(ToOwned::to_owned);
    let Some((prefix_start, prefix, items)) = ({
        let Some(state) = app.tools.get("text_editor") else {
            return false;
        };
        let caret = state.input.focus.min(state.input.text.len());
        let items = language_completions(
            &state.input.text,
            caret,
            language.as_deref(),
            COMPLETION_MAX_ITEMS,
        );
        let Some((start, prefix)) = completion_prefix_at(&state.input.text, caret) else {
            app.editor.completion = CompletionState::default();
            return false;
        };
        if prefix.chars().count() < COMPLETION_MIN_PREFIX || items.is_empty() {
            None
        } else {
            Some((start, prefix.to_string(), items))
        }
    }) else {
        app.editor.completion = CompletionState::default();
        app.notify(
            bi(app.lang, "没有补全建议", "No completions").to_string(),
            bi(
                app.lang,
                "输入至少 2 个标识符字符后再试",
                "Type at least 2 identifier characters and try again",
            )
            .to_string(),
        );
        return false;
    };
    app.editor.completion = CompletionState {
        open: true,
        items,
        selected: 0,
        prefix_start,
        prefix,
    };
    true
}

/// 关闭词级补全。
pub fn close_completion(app: &mut QraftApp) {
    app.editor.completion = CompletionState::default();
}

/// 文本变化后刷新候选；前缀失效或无候选时自动关闭。
pub fn refresh_completion(app: &mut QraftApp) {
    if !app.editor.completion.open {
        return;
    }
    let language = active_language(app).map(ToOwned::to_owned);
    let snapshot = {
        let Some(state) = app.tools.get("text_editor") else {
            return;
        };
        let caret = state.input.focus.min(state.input.text.len());
        match completion_prefix_at(&state.input.text, caret) {
            Some((start, prefix)) if prefix.chars().count() >= COMPLETION_MIN_PREFIX => {
                let items = language_completions(
                    &state.input.text,
                    caret,
                    language.as_deref(),
                    COMPLETION_MAX_ITEMS,
                );
                Some((start, prefix.to_string(), items))
            }
            _ => None,
        }
    };
    let Some((prefix_start, prefix, items)) = snapshot.filter(|(_, _, items)| !items.is_empty())
    else {
        close_completion(app);
        return;
    };
    let previous = app
        .editor
        .completion
        .items
        .get(app.editor.completion.selected)
        .cloned();
    let selected = previous
        .and_then(|word| items.iter().position(|item| *item == word))
        .unwrap_or(0);
    app.editor.completion = CompletionState {
        open: true,
        items,
        selected,
        prefix_start,
        prefix,
    };
}

/// 上下移动候选选择；返回是否消费。
pub fn completion_step(app: &mut QraftApp, forward: bool) -> bool {
    let completion = &mut app.editor.completion;
    if !completion.open || completion.items.is_empty() {
        return false;
    }
    let len = completion.items.len();
    completion.selected = if forward {
        (completion.selected + 1) % len
    } else {
        (completion.selected + len - 1) % len
    };
    true
}

/// 接受当前选中的补全候选并替换前缀。
pub fn accept_completion(app: &mut QraftApp) -> bool {
    let prepared = {
        if !app.editor.completion.open {
            return false;
        }
        let completion = &app.editor.completion;
        let Some(item) = completion.items.get(completion.selected).cloned() else {
            return false;
        };
        let Some(state) = app.tools.get("text_editor") else {
            return false;
        };
        let start = completion.prefix_start;
        let end = state.input.focus.min(state.input.text.len());
        if start > end || state.input.text.get(start..end) != Some(completion.prefix.as_str()) {
            None
        } else {
            Some((start, end, item))
        }
    };
    let Some((start, end, item)) = prepared else {
        close_completion(app);
        return false;
    };
    let text = {
        let state = app.tool_state("text_editor");
        let mut next =
            String::with_capacity(state.input.text.len() + item.len().saturating_sub(end - start));
        next.push_str(&state.input.text[..start]);
        next.push_str(&item);
        next.push_str(&state.input.text[end..]);
        state.input.replace_text_recorded(next);
        let caret = start + item.len();
        state.input.set_selection(caret, caret);
        state.input.focused = true;
        state.input.text.clone()
    };
    app.editor.stash(&text);
    close_completion(app);
    true
}

/// 点击候选：选中并立即接受。
pub fn accept_completion_at(app: &mut QraftApp, index: usize) -> bool {
    if index >= app.editor.completion.items.len() {
        return false;
    }
    app.editor.completion.selected = index;
    accept_completion(app)
}

/// 悬停提示内建文档条目：按语言族命中，`word` 精确匹配。
struct HoverDoc {
    word: &'static str,
    family: &'static str,
    category: HoverCategory,
    zh: &'static str,
    en: &'static str,
}

use HoverCategory::{Builtin as DocBuiltin, Keyword as DocKeyword};

/// 悬停提示的内建关键字 / 类型 / 标准库文档表。
const HOVER_DOCS: &[HoverDoc] = &[
    // Rust
    HoverDoc {
        word: "fn",
        family: "rust",
        category: DocKeyword,
        zh: "函数定义",
        en: "Function definition",
    },
    HoverDoc {
        word: "let",
        family: "rust",
        category: DocKeyword,
        zh: "绑定不可变变量",
        en: "Bind an immutable variable",
    },
    HoverDoc {
        word: "mut",
        family: "rust",
        category: DocKeyword,
        zh: "声明可变绑定",
        en: "Mark a binding as mutable",
    },
    HoverDoc {
        word: "pub",
        family: "rust",
        category: DocKeyword,
        zh: "公开可见性修饰符",
        en: "Public visibility modifier",
    },
    HoverDoc {
        word: "struct",
        family: "rust",
        category: DocKeyword,
        zh: "定义结构体",
        en: "Define a struct",
    },
    HoverDoc {
        word: "enum",
        family: "rust",
        category: DocKeyword,
        zh: "定义枚举",
        en: "Define an enum",
    },
    HoverDoc {
        word: "trait",
        family: "rust",
        category: DocKeyword,
        zh: "定义特征（接口）",
        en: "Define a trait",
    },
    HoverDoc {
        word: "impl",
        family: "rust",
        category: DocKeyword,
        zh: "为类型实现方法或特征",
        en: "Implement methods or traits for a type",
    },
    HoverDoc {
        word: "match",
        family: "rust",
        category: DocKeyword,
        zh: "穷尽式模式匹配",
        en: "Exhaustive pattern matching",
    },
    HoverDoc {
        word: "if",
        family: "rust",
        category: DocKeyword,
        zh: "条件分支",
        en: "Conditional branch",
    },
    HoverDoc {
        word: "else",
        family: "rust",
        category: DocKeyword,
        zh: "否则分支",
        en: "Fallback branch",
    },
    HoverDoc {
        word: "while",
        family: "rust",
        category: DocKeyword,
        zh: "条件循环",
        en: "Conditional loop",
    },
    HoverDoc {
        word: "for",
        family: "rust",
        category: DocKeyword,
        zh: "遍历迭代器",
        en: "Iterate over an iterator",
    },
    HoverDoc {
        word: "loop",
        family: "rust",
        category: DocKeyword,
        zh: "无限循环",
        en: "Infinite loop",
    },
    HoverDoc {
        word: "return",
        family: "rust",
        category: DocKeyword,
        zh: "提前返回",
        en: "Return early",
    },
    HoverDoc {
        word: "use",
        family: "rust",
        category: DocKeyword,
        zh: "导入路径到作用域",
        en: "Bring a path into scope",
    },
    HoverDoc {
        word: "mod",
        family: "rust",
        category: DocKeyword,
        zh: "定义或声明模块",
        en: "Define or declare a module",
    },
    HoverDoc {
        word: "crate",
        family: "rust",
        category: DocKeyword,
        zh: "当前 crate 根路径",
        en: "Path rooted at the current crate",
    },
    HoverDoc {
        word: "super",
        family: "rust",
        category: DocKeyword,
        zh: "父模块路径",
        en: "Parent module path",
    },
    HoverDoc {
        word: "self",
        family: "rust",
        category: DocKeyword,
        zh: "当前实例或模块自身",
        en: "Current instance or module",
    },
    HoverDoc {
        word: "Self",
        family: "rust",
        category: DocBuiltin,
        zh: "当前实现类型的别名",
        en: "Alias for the implementing type",
    },
    HoverDoc {
        word: "async",
        family: "rust",
        category: DocKeyword,
        zh: "异步函数或代码块",
        en: "Asynchronous function or block",
    },
    HoverDoc {
        word: "await",
        family: "rust",
        category: DocKeyword,
        zh: "等待异步结果",
        en: "Await an asynchronous result",
    },
    HoverDoc {
        word: "move",
        family: "rust",
        category: DocKeyword,
        zh: "按值捕获到闭包",
        en: "Capture variables by value in a closure",
    },
    HoverDoc {
        word: "dyn",
        family: "rust",
        category: DocKeyword,
        zh: "动态分发特征对象",
        en: "Dynamic dispatch trait object",
    },
    HoverDoc {
        word: "where",
        family: "rust",
        category: DocKeyword,
        zh: "泛型约束子句",
        en: "Generic bounds clause",
    },
    HoverDoc {
        word: "unsafe",
        family: "rust",
        category: DocKeyword,
        zh: "标记需要人工保证安全性的代码",
        en: "Mark code whose safety must be upheld manually",
    },
    HoverDoc {
        word: "const",
        family: "rust",
        category: DocKeyword,
        zh: "编译期常量或常量函数",
        en: "Compile-time constant or const fn",
    },
    HoverDoc {
        word: "static",
        family: "rust",
        category: DocKeyword,
        zh: "全局静态项",
        en: "Global static item",
    },
    HoverDoc {
        word: "type",
        family: "rust",
        category: DocKeyword,
        zh: "类型别名",
        en: "Type alias",
    },
    HoverDoc {
        word: "ref",
        family: "rust",
        category: DocKeyword,
        zh: "模式中按引用绑定",
        en: "Bind by reference in a pattern",
    },
    HoverDoc {
        word: "as",
        family: "rust",
        category: DocKeyword,
        zh: "类型转换或导入别名",
        en: "Type cast or import alias",
    },
    HoverDoc {
        word: "Option",
        family: "rust",
        category: DocBuiltin,
        zh: "可选值：`Some(T)` 或 `None`",
        en: "Optional value: `Some(T)` or `None`",
    },
    HoverDoc {
        word: "Result",
        family: "rust",
        category: DocBuiltin,
        zh: "可失败结果：`Ok(T)` 或 `Err(E)`",
        en: "Fallible result: `Ok(T)` or `Err(E)`",
    },
    HoverDoc {
        word: "Vec",
        family: "rust",
        category: DocBuiltin,
        zh: "可增长堆分配数组",
        en: "Growable heap-allocated vector",
    },
    HoverDoc {
        word: "String",
        family: "rust",
        category: DocBuiltin,
        zh: "拥有所有权的 UTF-8 字符串",
        en: "Owned UTF-8 string",
    },
    HoverDoc {
        word: "Box",
        family: "rust",
        category: DocBuiltin,
        zh: "堆分配且拥有所有权的指针",
        en: "Owned heap-allocated pointer",
    },
    HoverDoc {
        word: "Rc",
        family: "rust",
        category: DocBuiltin,
        zh: "单线程引用计数智能指针",
        en: "Single-threaded reference-counted pointer",
    },
    HoverDoc {
        word: "Arc",
        family: "rust",
        category: DocBuiltin,
        zh: "原子引用计数智能指针",
        en: "Atomically reference-counted pointer",
    },
    HoverDoc {
        word: "HashMap",
        family: "rust",
        category: DocBuiltin,
        zh: "哈希表映射",
        en: "Hash map",
    },
    HoverDoc {
        word: "Some",
        family: "rust",
        category: DocBuiltin,
        zh: "`Option` 的有值分支",
        en: "Present variant of `Option`",
    },
    HoverDoc {
        word: "None",
        family: "rust",
        category: DocBuiltin,
        zh: "`Option` 的空值分支",
        en: "Empty variant of `Option`",
    },
    HoverDoc {
        word: "Ok",
        family: "rust",
        category: DocBuiltin,
        zh: "`Result` 的成功分支",
        en: "Success variant of `Result`",
    },
    HoverDoc {
        word: "Err",
        family: "rust",
        category: DocBuiltin,
        zh: "`Result` 的错误分支",
        en: "Error variant of `Result`",
    },
    HoverDoc {
        word: "usize",
        family: "rust",
        category: DocBuiltin,
        zh: "指针宽度无符号整数",
        en: "Pointer-sized unsigned integer",
    },
    HoverDoc {
        word: "u32",
        family: "rust",
        category: DocBuiltin,
        zh: "32 位无符号整数",
        en: "32-bit unsigned integer",
    },
    HoverDoc {
        word: "i32",
        family: "rust",
        category: DocBuiltin,
        zh: "32 位有符号整数",
        en: "32-bit signed integer",
    },
    HoverDoc {
        word: "f64",
        family: "rust",
        category: DocBuiltin,
        zh: "64 位双精度浮点数",
        en: "64-bit floating point number",
    },
    HoverDoc {
        word: "bool",
        family: "rust",
        category: DocBuiltin,
        zh: "布尔类型：`true` / `false`",
        en: "Boolean type: `true` / `false`",
    },
    HoverDoc {
        word: "str",
        family: "rust",
        category: DocBuiltin,
        zh: "不可变 UTF-8 字符串切片",
        en: "Immutable UTF-8 string slice",
    },
    // JavaScript / TypeScript
    HoverDoc {
        word: "function",
        family: "js",
        category: DocKeyword,
        zh: "函数声明或表达式",
        en: "Function declaration or expression",
    },
    HoverDoc {
        word: "const",
        family: "js",
        category: DocKeyword,
        zh: "块级只读常量绑定",
        en: "Block-scoped constant binding",
    },
    HoverDoc {
        word: "let",
        family: "js",
        category: DocKeyword,
        zh: "块级可变变量绑定",
        en: "Block-scoped mutable binding",
    },
    HoverDoc {
        word: "var",
        family: "js",
        category: DocKeyword,
        zh: "函数作用域变量声明",
        en: "Function-scoped variable declaration",
    },
    HoverDoc {
        word: "class",
        family: "js",
        category: DocKeyword,
        zh: "类声明",
        en: "Class declaration",
    },
    HoverDoc {
        word: "extends",
        family: "js",
        category: DocKeyword,
        zh: "继承父类",
        en: "Extend a base class",
    },
    HoverDoc {
        word: "implements",
        family: "js",
        category: DocKeyword,
        zh: "实现接口（TypeScript）",
        en: "Implement an interface (TypeScript)",
    },
    HoverDoc {
        word: "interface",
        family: "js",
        category: DocKeyword,
        zh: "接口声明（TypeScript）",
        en: "Interface declaration (TypeScript)",
    },
    HoverDoc {
        word: "type",
        family: "js",
        category: DocKeyword,
        zh: "类型别名（TypeScript）",
        en: "Type alias (TypeScript)",
    },
    HoverDoc {
        word: "import",
        family: "js",
        category: DocKeyword,
        zh: "导入模块",
        en: "Import a module",
    },
    HoverDoc {
        word: "export",
        family: "js",
        category: DocKeyword,
        zh: "导出模块成员",
        en: "Export module members",
    },
    HoverDoc {
        word: "from",
        family: "js",
        category: DocKeyword,
        zh: "导入来源子句",
        en: "Import source clause",
    },
    HoverDoc {
        word: "default",
        family: "js",
        category: DocKeyword,
        zh: "默认导出或 switch 默认分支",
        en: "Default export or switch fallback",
    },
    HoverDoc {
        word: "async",
        family: "js",
        category: DocKeyword,
        zh: "异步函数",
        en: "Asynchronous function",
    },
    HoverDoc {
        word: "await",
        family: "js",
        category: DocKeyword,
        zh: "等待 Promise 完成",
        en: "Wait for a Promise to settle",
    },
    HoverDoc {
        word: "return",
        family: "js",
        category: DocKeyword,
        zh: "返回函数结果",
        en: "Return a function result",
    },
    HoverDoc {
        word: "if",
        family: "js",
        category: DocKeyword,
        zh: "条件分支",
        en: "Conditional branch",
    },
    HoverDoc {
        word: "else",
        family: "js",
        category: DocKeyword,
        zh: "否则分支",
        en: "Fallback branch",
    },
    HoverDoc {
        word: "for",
        family: "js",
        category: DocKeyword,
        zh: "循环语句",
        en: "Loop statement",
    },
    HoverDoc {
        word: "while",
        family: "js",
        category: DocKeyword,
        zh: "条件循环",
        en: "Conditional loop",
    },
    HoverDoc {
        word: "switch",
        family: "js",
        category: DocKeyword,
        zh: "多分支选择",
        en: "Multi-way branch",
    },
    HoverDoc {
        word: "case",
        family: "js",
        category: DocKeyword,
        zh: "switch 分支标签",
        en: "Switch case label",
    },
    HoverDoc {
        word: "try",
        family: "js",
        category: DocKeyword,
        zh: "异常捕获块",
        en: "Exception handling block",
    },
    HoverDoc {
        word: "catch",
        family: "js",
        category: DocKeyword,
        zh: "捕获异常",
        en: "Catch an exception",
    },
    HoverDoc {
        word: "throw",
        family: "js",
        category: DocKeyword,
        zh: "抛出异常",
        en: "Throw an error",
    },
    HoverDoc {
        word: "new",
        family: "js",
        category: DocKeyword,
        zh: "构造实例",
        en: "Construct an instance",
    },
    HoverDoc {
        word: "this",
        family: "js",
        category: DocKeyword,
        zh: "当前调用上下文",
        en: "Current invocation context",
    },
    HoverDoc {
        word: "super",
        family: "js",
        category: DocKeyword,
        zh: "父类引用",
        en: "Base class reference",
    },
    HoverDoc {
        word: "typeof",
        family: "js",
        category: DocKeyword,
        zh: "运行时类型查询",
        en: "Runtime type query",
    },
    HoverDoc {
        word: "instanceof",
        family: "js",
        category: DocKeyword,
        zh: "原型链类型判断",
        en: "Prototype chain check",
    },
    HoverDoc {
        word: "in",
        family: "js",
        category: DocKeyword,
        zh: "属性存在或遍历键",
        en: "Property check or key iteration",
    },
    HoverDoc {
        word: "of",
        family: "js",
        category: DocKeyword,
        zh: "遍历可迭代值",
        en: "Iterate over an iterable",
    },
    HoverDoc {
        word: "void",
        family: "js",
        category: DocKeyword,
        zh: "无返回值类型或求值丢弃",
        en: "No-return type or discard a value",
    },
    HoverDoc {
        word: "null",
        family: "js",
        category: DocKeyword,
        zh: "显式空值",
        en: "Explicit empty value",
    },
    HoverDoc {
        word: "undefined",
        family: "js",
        category: DocKeyword,
        zh: "未定义值",
        en: "Undefined value",
    },
    HoverDoc {
        word: "string",
        family: "js",
        category: DocBuiltin,
        zh: "字符串类型",
        en: "String type",
    },
    HoverDoc {
        word: "number",
        family: "js",
        category: DocBuiltin,
        zh: "双精度数字类型",
        en: "Double-precision number type",
    },
    HoverDoc {
        word: "boolean",
        family: "js",
        category: DocBuiltin,
        zh: "布尔类型",
        en: "Boolean type",
    },
    HoverDoc {
        word: "unknown",
        family: "js",
        category: DocBuiltin,
        zh: "安全未知类型（TypeScript）",
        en: "Safe unknown type (TypeScript)",
    },
    HoverDoc {
        word: "never",
        family: "js",
        category: DocBuiltin,
        zh: "永不返回的类型（TypeScript）",
        en: "Never-returning type (TypeScript)",
    },
    HoverDoc {
        word: "any",
        family: "js",
        category: DocBuiltin,
        zh: "关闭类型检查的任意类型（TypeScript）",
        en: "Unchecked any type (TypeScript)",
    },
    HoverDoc {
        word: "Promise",
        family: "js",
        category: DocBuiltin,
        zh: "异步结果容器",
        en: "Asynchronous result container",
    },
    HoverDoc {
        word: "Array",
        family: "js",
        category: DocBuiltin,
        zh: "数组类型与构造器",
        en: "Array type and constructor",
    },
    HoverDoc {
        word: "Record",
        family: "js",
        category: DocBuiltin,
        zh: "键值映射类型（TypeScript）",
        en: "Key-value record type (TypeScript)",
    },
    HoverDoc {
        word: "Map",
        family: "js",
        category: DocBuiltin,
        zh: "键值映射集合",
        en: "Key-value map collection",
    },
    HoverDoc {
        word: "Set",
        family: "js",
        category: DocBuiltin,
        zh: "唯一值集合",
        en: "Collection of unique values",
    },
    HoverDoc {
        word: "JSON",
        family: "js",
        category: DocBuiltin,
        zh: "JSON 序列化与解析全局对象",
        en: "Global JSON serialization and parsing object",
    },
    // Python
    HoverDoc {
        word: "def",
        family: "python",
        category: DocKeyword,
        zh: "定义函数",
        en: "Define a function",
    },
    HoverDoc {
        word: "class",
        family: "python",
        category: DocKeyword,
        zh: "定义类",
        en: "Define a class",
    },
    HoverDoc {
        word: "import",
        family: "python",
        category: DocKeyword,
        zh: "导入模块",
        en: "Import a module",
    },
    HoverDoc {
        word: "from",
        family: "python",
        category: DocKeyword,
        zh: "从模块导入名称",
        en: "Import names from a module",
    },
    HoverDoc {
        word: "as",
        family: "python",
        category: DocKeyword,
        zh: "导入或上下文别名",
        en: "Import or context alias",
    },
    HoverDoc {
        word: "return",
        family: "python",
        category: DocKeyword,
        zh: "返回函数结果",
        en: "Return a function result",
    },
    HoverDoc {
        word: "yield",
        family: "python",
        category: DocKeyword,
        zh: "产出生成器值",
        en: "Yield a generator value",
    },
    HoverDoc {
        word: "if",
        family: "python",
        category: DocKeyword,
        zh: "条件分支",
        en: "Conditional branch",
    },
    HoverDoc {
        word: "elif",
        family: "python",
        category: DocKeyword,
        zh: "否则如果分支",
        en: "Else-if branch",
    },
    HoverDoc {
        word: "else",
        family: "python",
        category: DocKeyword,
        zh: "否则分支",
        en: "Fallback branch",
    },
    HoverDoc {
        word: "for",
        family: "python",
        category: DocKeyword,
        zh: "遍历可迭代对象",
        en: "Iterate over an iterable",
    },
    HoverDoc {
        word: "while",
        family: "python",
        category: DocKeyword,
        zh: "条件循环",
        en: "Conditional loop",
    },
    HoverDoc {
        word: "in",
        family: "python",
        category: DocKeyword,
        zh: "成员或遍历判断",
        en: "Membership test or iteration",
    },
    HoverDoc {
        word: "not",
        family: "python",
        category: DocKeyword,
        zh: "逻辑非",
        en: "Logical negation",
    },
    HoverDoc {
        word: "and",
        family: "python",
        category: DocKeyword,
        zh: "逻辑与",
        en: "Logical and",
    },
    HoverDoc {
        word: "or",
        family: "python",
        category: DocKeyword,
        zh: "逻辑或",
        en: "Logical or",
    },
    HoverDoc {
        word: "is",
        family: "python",
        category: DocKeyword,
        zh: "对象身份比较",
        en: "Identity comparison",
    },
    HoverDoc {
        word: "None",
        family: "python",
        category: DocKeyword,
        zh: "空值单例",
        en: "Null singleton",
    },
    HoverDoc {
        word: "True",
        family: "python",
        category: DocKeyword,
        zh: "布尔真值",
        en: "Boolean true",
    },
    HoverDoc {
        word: "False",
        family: "python",
        category: DocKeyword,
        zh: "布尔假值",
        en: "Boolean false",
    },
    HoverDoc {
        word: "async",
        family: "python",
        category: DocKeyword,
        zh: "异步函数或上下文",
        en: "Asynchronous function or context",
    },
    HoverDoc {
        word: "await",
        family: "python",
        category: DocKeyword,
        zh: "等待协程结果",
        en: "Await a coroutine",
    },
    HoverDoc {
        word: "lambda",
        family: "python",
        category: DocKeyword,
        zh: "匿名函数表达式",
        en: "Anonymous function expression",
    },
    HoverDoc {
        word: "try",
        family: "python",
        category: DocKeyword,
        zh: "异常捕获块",
        en: "Exception handling block",
    },
    HoverDoc {
        word: "except",
        family: "python",
        category: DocKeyword,
        zh: "捕获异常分支",
        en: "Exception handler",
    },
    HoverDoc {
        word: "finally",
        family: "python",
        category: DocKeyword,
        zh: "收尾执行块",
        en: "Cleanup block",
    },
    HoverDoc {
        word: "raise",
        family: "python",
        category: DocKeyword,
        zh: "抛出异常",
        en: "Raise an exception",
    },
    HoverDoc {
        word: "with",
        family: "python",
        category: DocKeyword,
        zh: "上下文管理器块",
        en: "Context manager block",
    },
    HoverDoc {
        word: "pass",
        family: "python",
        category: DocKeyword,
        zh: "空语句占位",
        en: "No-op placeholder statement",
    },
    HoverDoc {
        word: "list",
        family: "python",
        category: DocBuiltin,
        zh: "有序可变列表",
        en: "Mutable ordered list",
    },
    HoverDoc {
        word: "dict",
        family: "python",
        category: DocBuiltin,
        zh: "键值字典",
        en: "Key-value dictionary",
    },
    HoverDoc {
        word: "set",
        family: "python",
        category: DocBuiltin,
        zh: "唯一值集合",
        en: "Set of unique values",
    },
    HoverDoc {
        word: "tuple",
        family: "python",
        category: DocBuiltin,
        zh: "不可变元组",
        en: "Immutable tuple",
    },
    HoverDoc {
        word: "str",
        family: "python",
        category: DocBuiltin,
        zh: "Unicode 字符串类型",
        en: "Unicode string type",
    },
    HoverDoc {
        word: "int",
        family: "python",
        category: DocBuiltin,
        zh: "任意精度整数类型",
        en: "Arbitrary-precision integer type",
    },
    HoverDoc {
        word: "float",
        family: "python",
        category: DocBuiltin,
        zh: "浮点数类型",
        en: "Floating-point type",
    },
    HoverDoc {
        word: "bool",
        family: "python",
        category: DocBuiltin,
        zh: "布尔类型",
        en: "Boolean type",
    },
    HoverDoc {
        word: "self",
        family: "python",
        category: DocKeyword,
        zh: "实例方法的首个参数",
        en: "First parameter of an instance method",
    },
    // Go
    HoverDoc {
        word: "func",
        family: "go",
        category: DocKeyword,
        zh: "函数或方法定义",
        en: "Function or method definition",
    },
    HoverDoc {
        word: "package",
        family: "go",
        category: DocKeyword,
        zh: "包声明",
        en: "Package declaration",
    },
    HoverDoc {
        word: "import",
        family: "go",
        category: DocKeyword,
        zh: "导入包",
        en: "Import packages",
    },
    HoverDoc {
        word: "var",
        family: "go",
        category: DocKeyword,
        zh: "变量声明",
        en: "Variable declaration",
    },
    HoverDoc {
        word: "const",
        family: "go",
        category: DocKeyword,
        zh: "常量声明",
        en: "Constant declaration",
    },
    HoverDoc {
        word: "type",
        family: "go",
        category: DocKeyword,
        zh: "类型定义或别名",
        en: "Type definition or alias",
    },
    HoverDoc {
        word: "struct",
        family: "go",
        category: DocKeyword,
        zh: "结构体类型",
        en: "Struct type",
    },
    HoverDoc {
        word: "interface",
        family: "go",
        category: DocKeyword,
        zh: "接口类型",
        en: "Interface type",
    },
    HoverDoc {
        word: "map",
        family: "go",
        category: DocKeyword,
        zh: "映射类型",
        en: "Map type",
    },
    HoverDoc {
        word: "chan",
        family: "go",
        category: DocKeyword,
        zh: "通道类型",
        en: "Channel type",
    },
    HoverDoc {
        word: "go",
        family: "go",
        category: DocKeyword,
        zh: "启动并发协程",
        en: "Start a concurrent goroutine",
    },
    HoverDoc {
        word: "defer",
        family: "go",
        category: DocKeyword,
        zh: "延迟到函数返回时执行",
        en: "Defer execution until function return",
    },
    HoverDoc {
        word: "select",
        family: "go",
        category: DocKeyword,
        zh: "多通道等待选择",
        en: "Wait on multiple channel operations",
    },
    HoverDoc {
        word: "range",
        family: "go",
        category: DocKeyword,
        zh: "遍历切片、映射或通道",
        en: "Iterate over a slice, map, or channel",
    },
    HoverDoc {
        word: "return",
        family: "go",
        category: DocKeyword,
        zh: "返回函数结果",
        en: "Return a function result",
    },
    HoverDoc {
        word: "nil",
        family: "go",
        category: DocKeyword,
        zh: "零值空引用",
        en: "Zero value null reference",
    },
    HoverDoc {
        word: "error",
        family: "go",
        category: DocBuiltin,
        zh: "标准错误接口",
        en: "Standard error interface",
    },
    HoverDoc {
        word: "string",
        family: "go",
        category: DocBuiltin,
        zh: "不可变字节字符串",
        en: "Immutable byte string",
    },
    HoverDoc {
        word: "int",
        family: "go",
        category: DocBuiltin,
        zh: "平台相关有符号整数",
        en: "Platform-sized signed integer",
    },
    HoverDoc {
        word: "float64",
        family: "go",
        category: DocBuiltin,
        zh: "64 位浮点数",
        en: "64-bit floating-point number",
    },
    HoverDoc {
        word: "bool",
        family: "go",
        category: DocBuiltin,
        zh: "布尔类型",
        en: "Boolean type",
    },
    HoverDoc {
        word: "make",
        family: "go",
        category: DocBuiltin,
        zh: "创建切片、映射或通道",
        en: "Allocate a slice, map, or channel",
    },
    HoverDoc {
        word: "len",
        family: "go",
        category: DocBuiltin,
        zh: "返回长度",
        en: "Return the length",
    },
    HoverDoc {
        word: "append",
        family: "go",
        category: DocBuiltin,
        zh: "向切片追加元素",
        en: "Append elements to a slice",
    },
    // JSON / YAML
    HoverDoc {
        word: "true",
        family: "json",
        category: DocKeyword,
        zh: "布尔真值",
        en: "Boolean true",
    },
    HoverDoc {
        word: "false",
        family: "json",
        category: DocKeyword,
        zh: "布尔假值",
        en: "Boolean false",
    },
    HoverDoc {
        word: "null",
        family: "json",
        category: DocKeyword,
        zh: "空值",
        en: "Null value",
    },
    HoverDoc {
        word: "true",
        family: "yaml",
        category: DocKeyword,
        zh: "布尔真值",
        en: "Boolean true",
    },
    HoverDoc {
        word: "false",
        family: "yaml",
        category: DocKeyword,
        zh: "布尔假值",
        en: "Boolean false",
    },
    HoverDoc {
        word: "null",
        family: "yaml",
        category: DocKeyword,
        zh: "空值",
        en: "Null value",
    },
    // SQL
    HoverDoc {
        word: "select",
        family: "sql",
        category: DocKeyword,
        zh: "查询结果集",
        en: "Query a result set",
    },
    HoverDoc {
        word: "from",
        family: "sql",
        category: DocKeyword,
        zh: "指定数据来源表",
        en: "Specify source tables",
    },
    HoverDoc {
        word: "where",
        family: "sql",
        category: DocKeyword,
        zh: "过滤行条件",
        en: "Filter rows",
    },
    HoverDoc {
        word: "insert",
        family: "sql",
        category: DocKeyword,
        zh: "插入行",
        en: "Insert rows",
    },
    HoverDoc {
        word: "into",
        family: "sql",
        category: DocKeyword,
        zh: "指定目标表",
        en: "Specify the target table",
    },
    HoverDoc {
        word: "values",
        family: "sql",
        category: DocKeyword,
        zh: "插入值列表",
        en: "Inserted value list",
    },
    HoverDoc {
        word: "update",
        family: "sql",
        category: DocKeyword,
        zh: "更新行",
        en: "Update rows",
    },
    HoverDoc {
        word: "set",
        family: "sql",
        category: DocKeyword,
        zh: "指定更新列",
        en: "Assign updated columns",
    },
    HoverDoc {
        word: "delete",
        family: "sql",
        category: DocKeyword,
        zh: "删除行",
        en: "Delete rows",
    },
    HoverDoc {
        word: "create",
        family: "sql",
        category: DocKeyword,
        zh: "创建对象",
        en: "Create an object",
    },
    HoverDoc {
        word: "table",
        family: "sql",
        category: DocKeyword,
        zh: "表对象",
        en: "Table object",
    },
    HoverDoc {
        word: "alter",
        family: "sql",
        category: DocKeyword,
        zh: "修改对象结构",
        en: "Alter an object definition",
    },
    HoverDoc {
        word: "drop",
        family: "sql",
        category: DocKeyword,
        zh: "删除对象",
        en: "Drop an object",
    },
    HoverDoc {
        word: "join",
        family: "sql",
        category: DocKeyword,
        zh: "连接查询表",
        en: "Join tables",
    },
    HoverDoc {
        word: "on",
        family: "sql",
        category: DocKeyword,
        zh: "连接或索引条件",
        en: "Join or index condition",
    },
    HoverDoc {
        word: "group",
        family: "sql",
        category: DocKeyword,
        zh: "分组子句",
        en: "Grouping clause",
    },
    HoverDoc {
        word: "order",
        family: "sql",
        category: DocKeyword,
        zh: "排序子句",
        en: "Ordering clause",
    },
    HoverDoc {
        word: "limit",
        family: "sql",
        category: DocKeyword,
        zh: "限制返回行数",
        en: "Limit returned rows",
    },
    HoverDoc {
        word: "distinct",
        family: "sql",
        category: DocKeyword,
        zh: "去重结果",
        en: "Deduplicate results",
    },
    HoverDoc {
        word: "count",
        family: "sql",
        category: DocBuiltin,
        zh: "计数聚合函数",
        en: "Count aggregate function",
    },
    // Shell
    HoverDoc {
        word: "export",
        family: "shell",
        category: DocKeyword,
        zh: "导出环境变量",
        en: "Export an environment variable",
    },
    HoverDoc {
        word: "local",
        family: "shell",
        category: DocKeyword,
        zh: "声明函数局部变量",
        en: "Declare a function-local variable",
    },
    HoverDoc {
        word: "readonly",
        family: "shell",
        category: DocKeyword,
        zh: "声明只读变量",
        en: "Declare a read-only variable",
    },
    HoverDoc {
        word: "function",
        family: "shell",
        category: DocKeyword,
        zh: "定义 Shell 函数",
        en: "Define a shell function",
    },
    HoverDoc {
        word: "echo",
        family: "shell",
        category: DocBuiltin,
        zh: "输出文本",
        en: "Print text",
    },
    HoverDoc {
        word: "cd",
        family: "shell",
        category: DocBuiltin,
        zh: "切换当前目录",
        en: "Change the current directory",
    },
    HoverDoc {
        word: "pwd",
        family: "shell",
        category: DocBuiltin,
        zh: "输出当前目录",
        en: "Print the current directory",
    },
    HoverDoc {
        word: "source",
        family: "shell",
        category: DocBuiltin,
        zh: "在当前 Shell 执行脚本",
        en: "Execute a script in the current shell",
    },
    // C 系
    HoverDoc {
        word: "int",
        family: "clike",
        category: DocBuiltin,
        zh: "整数类型",
        en: "Integer type",
    },
    HoverDoc {
        word: "long",
        family: "clike",
        category: DocBuiltin,
        zh: "长整数类型",
        en: "Long integer type",
    },
    HoverDoc {
        word: "double",
        family: "clike",
        category: DocBuiltin,
        zh: "双精度浮点类型",
        en: "Double-precision float type",
    },
    HoverDoc {
        word: "float",
        family: "clike",
        category: DocBuiltin,
        zh: "单精度浮点类型",
        en: "Single-precision float type",
    },
    HoverDoc {
        word: "boolean",
        family: "clike",
        category: DocBuiltin,
        zh: "布尔类型",
        en: "Boolean type",
    },
    HoverDoc {
        word: "void",
        family: "clike",
        category: DocBuiltin,
        zh: "无返回值类型",
        en: "No-return type",
    },
    HoverDoc {
        word: "class",
        family: "clike",
        category: DocKeyword,
        zh: "类定义",
        en: "Class definition",
    },
    HoverDoc {
        word: "interface",
        family: "clike",
        category: DocKeyword,
        zh: "接口定义",
        en: "Interface definition",
    },
    HoverDoc {
        word: "struct",
        family: "clike",
        category: DocKeyword,
        zh: "结构体定义",
        en: "Struct definition",
    },
    HoverDoc {
        word: "enum",
        family: "clike",
        category: DocKeyword,
        zh: "枚举定义",
        en: "Enum definition",
    },
    HoverDoc {
        word: "public",
        family: "clike",
        category: DocKeyword,
        zh: "公开访问修饰符",
        en: "Public access modifier",
    },
    HoverDoc {
        word: "private",
        family: "clike",
        category: DocKeyword,
        zh: "私有访问修饰符",
        en: "Private access modifier",
    },
    HoverDoc {
        word: "protected",
        family: "clike",
        category: DocKeyword,
        zh: "受保护访问修饰符",
        en: "Protected access modifier",
    },
    HoverDoc {
        word: "static",
        family: "clike",
        category: DocKeyword,
        zh: "静态成员修饰符",
        en: "Static member modifier",
    },
    HoverDoc {
        word: "final",
        family: "clike",
        category: DocKeyword,
        zh: "不可重写或常量修饰符",
        en: "Final or constant modifier",
    },
    HoverDoc {
        word: "const",
        family: "clike",
        category: DocKeyword,
        zh: "常量修饰符",
        en: "Constant modifier",
    },
    HoverDoc {
        word: "return",
        family: "clike",
        category: DocKeyword,
        zh: "返回函数结果",
        en: "Return a function result",
    },
    HoverDoc {
        word: "import",
        family: "clike",
        category: DocKeyword,
        zh: "导入声明",
        en: "Import declaration",
    },
    HoverDoc {
        word: "package",
        family: "clike",
        category: DocKeyword,
        zh: "包声明",
        en: "Package declaration",
    },
    HoverDoc {
        word: "new",
        family: "clike",
        category: DocKeyword,
        zh: "构造实例",
        en: "Construct an instance",
    },
    HoverDoc {
        word: "this",
        family: "clike",
        category: DocKeyword,
        zh: "当前实例引用",
        en: "Current instance reference",
    },
    HoverDoc {
        word: "null",
        family: "clike",
        category: DocKeyword,
        zh: "空引用",
        en: "Null reference",
    },
    HoverDoc {
        word: "true",
        family: "clike",
        category: DocKeyword,
        zh: "布尔真值",
        en: "Boolean true",
    },
    HoverDoc {
        word: "false",
        family: "clike",
        category: DocKeyword,
        zh: "布尔假值",
        en: "Boolean false",
    },
    HoverDoc {
        word: "try",
        family: "clike",
        category: DocKeyword,
        zh: "异常处理块",
        en: "Exception handling block",
    },
    HoverDoc {
        word: "catch",
        family: "clike",
        category: DocKeyword,
        zh: "捕获异常",
        en: "Catch an exception",
    },
    HoverDoc {
        word: "finally",
        family: "clike",
        category: DocKeyword,
        zh: "收尾执行块",
        en: "Cleanup block",
    },
    HoverDoc {
        word: "throw",
        family: "clike",
        category: DocKeyword,
        zh: "抛出异常",
        en: "Throw an exception",
    },
    HoverDoc {
        word: "override",
        family: "clike",
        category: DocKeyword,
        zh: "重写父类成员",
        en: "Override a base member",
    },
    // CSS（常用属性）
    HoverDoc {
        word: "display",
        family: "css",
        category: DocBuiltin,
        zh: "设置元素盒模型显示方式",
        en: "Set the element's display box type",
    },
    HoverDoc {
        word: "position",
        family: "css",
        category: DocBuiltin,
        zh: "设置元素定位方式",
        en: "Set the element positioning scheme",
    },
    HoverDoc {
        word: "color",
        family: "css",
        category: DocBuiltin,
        zh: "设置文本前景色",
        en: "Set the text foreground color",
    },
    HoverDoc {
        word: "background",
        family: "css",
        category: DocBuiltin,
        zh: "设置背景样式",
        en: "Set background styles",
    },
    HoverDoc {
        word: "margin",
        family: "css",
        category: DocBuiltin,
        zh: "设置元素外边距",
        en: "Set outer margins",
    },
    HoverDoc {
        word: "padding",
        family: "css",
        category: DocBuiltin,
        zh: "设置元素内边距",
        en: "Set inner padding",
    },
    HoverDoc {
        word: "border",
        family: "css",
        category: DocBuiltin,
        zh: "设置边框样式",
        en: "Set border styles",
    },
    HoverDoc {
        word: "flex",
        family: "css",
        category: DocBuiltin,
        zh: "弹性盒布局属性",
        en: "Flexible box layout property",
    },
    HoverDoc {
        word: "grid",
        family: "css",
        category: DocBuiltin,
        zh: "网格布局属性",
        en: "Grid layout property",
    },
    HoverDoc {
        word: "overflow",
        family: "css",
        category: DocBuiltin,
        zh: "控制内容溢出行为",
        en: "Control content overflow behavior",
    },
];

/// 语言 id 到内建文档族。
fn hover_family(language: Option<&str>) -> Option<&'static str> {
    Some(match language? {
        "rust" => "rust",
        "javascript" | "typescript" => "js",
        "python" => "python",
        "go" => "go",
        "json" => "json",
        "yaml" => "yaml",
        "java" | "c" | "cpp" | "csharp" | "kotlin" | "swift" | "dart" | "php" => "clike",
        "shell" | "powershell" | "cmd" => "shell",
        "sql" => "sql",
        "css" => "css",
        _ => return None,
    })
}

fn builtin_doc(word: &str, family: Option<&'static str>) -> Option<&'static HoverDoc> {
    let family = family?;
    HOVER_DOCS
        .iter()
        .find(|doc| doc.word == word && doc.family == family)
}

/// 悬停词的分类双语标签。
#[must_use]
pub fn hover_category_label(category: HoverCategory, lang: crate::i18n::Lang) -> &'static str {
    match category {
        HoverCategory::Keyword => bi(lang, "关键字", "Keyword"),
        HoverCategory::Builtin => bi(lang, "内建", "Built-in"),
        HoverCategory::Function => bi(lang, "函数", "Function"),
        HoverCategory::Property => bi(lang, "对象键名", "Object key"),
        HoverCategory::Identifier => bi(lang, "标识符", "Identifier"),
        HoverCategory::Number => bi(lang, "数字", "Number"),
        HoverCategory::String => bi(lang, "字符串", "String"),
    }
}

fn is_hover_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

fn clamp_probe(text: &str, byte: usize) -> Option<usize> {
    if text.is_empty() {
        return None;
    }
    let mut probe = byte.min(text.len());
    while probe > 0 && !text.is_char_boundary(probe) {
        probe -= 1;
    }
    if probe == text.len() {
        if probe == 0 {
            return None;
        }
        let prev = text[..probe].chars().next_back()?;
        probe -= prev.len_utf8();
    }
    Some(probe)
}

/// 取 `byte` 处的标识符（字母 / 下划线 / `$` 开头，可含数字与 Unicode 字母）。
#[must_use]
pub fn identifier_at(text: &str, byte: usize) -> Option<(usize, usize, &str)> {
    let probe = clamp_probe(text, byte)?;
    let ch = text[probe..].chars().next()?;
    if !is_hover_word_char(ch) || ch.is_numeric() {
        return None;
    }
    let mut start = probe;
    for (index, candidate) in text[..probe].char_indices().rev() {
        if is_hover_word_char(candidate) {
            start = index;
        } else {
            break;
        }
    }
    let after = probe + ch.len_utf8();
    let mut end = after;
    for (index, candidate) in text[after..].char_indices() {
        if is_hover_word_char(candidate) {
            end = after + index + candidate.len_utf8();
        } else {
            break;
        }
    }
    Some((start, end, &text[start..end]))
}

fn number_at(text: &str, byte: usize) -> Option<(usize, usize, &str)> {
    let probe = clamp_probe(text, byte)?;
    let ch = text[probe..].chars().next()?;
    if !(ch.is_ascii_digit() || ch == '.') {
        return None;
    }
    let is_num_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.');
    let mut start = probe;
    for (index, candidate) in text[..probe].char_indices().rev() {
        if is_num_char(candidate) {
            start = index;
        } else {
            break;
        }
    }
    let after = probe + ch.len_utf8();
    let mut end = after;
    for (index, candidate) in text[after..].char_indices() {
        if is_num_char(candidate) {
            end = after + index + candidate.len_utf8();
        } else {
            break;
        }
    }
    let raw = &text[start..end];
    let first = raw.chars().next()?;
    let valid = (first.is_ascii_digit() || first == '.') && raw.chars().any(|c| c.is_ascii_digit());
    valid.then_some((start, end, raw))
}

/// 取同一行内包含 `byte` 的引号字符串（跳过转义引号）；第四项表示后面紧跟 `:`（对象键）。
fn string_at(text: &str, byte: usize) -> Option<(usize, usize, &str, bool)> {
    let probe = clamp_probe(text, byte)?;
    let line_start = text[..probe].rfind('\n').map_or(0, |index| index + 1);
    let line_end = text[probe..]
        .find('\n')
        .map_or(text.len(), |index| probe + index);
    let line = &text[line_start..line_end];
    let local = probe - line_start;
    let bytes = line.as_bytes();
    let mut quote: Option<(usize, u8)> = None;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            index += 2;
            continue;
        }
        if matches!(byte, b'"' | b'\'' | b'`') {
            if let Some((open, kind)) = quote {
                if kind == byte {
                    if local >= open && local <= index {
                        let raw = &line[open..=index];
                        let after = line[index + 1..].trim_start();
                        return Some((
                            line_start + open,
                            line_start + index + 1,
                            raw,
                            after.starts_with(':'),
                        ));
                    }
                    quote = None;
                }
            } else {
                quote = Some((index, byte));
            }
        }
        index += 1;
    }
    None
}

fn is_yaml_key(text: &str, end: usize) -> bool {
    let line_end = text[end..]
        .find('\n')
        .map_or(text.len(), |index| end + index);
    text[end..line_end].trim_start().starts_with(':')
}

fn is_call_site(text: &str, end: usize) -> bool {
    text[end..].trim_start().starts_with('(')
}

fn count_word_occurrences(text: &str, word: &str) -> usize {
    if word.is_empty() {
        return 0;
    }
    let mut count = 0usize;
    let mut from = 0usize;
    while let Some(rel) = text[from..].find(word) {
        let start = from + rel;
        let end = start + word.len();
        let before_ok = text[..start]
            .chars()
            .next_back()
            .is_none_or(|ch| !is_hover_word_char(ch));
        let after_ok = text[end..]
            .chars()
            .next()
            .is_none_or(|ch| !is_hover_word_char(ch));
        if before_ok && after_ok {
            count += 1;
        }
        from = end.max(start + 1);
    }
    count
}

/// 解析指针所在字节的悬停信息（标识符 / 关键字 / 数字 / 字符串 / 对象键）。
#[must_use]
pub fn hover_info(text: &str, byte: usize, language: Option<&str>) -> Option<HoverInfo> {
    let family = hover_family(language);
    if let Some((start, end, word)) = identifier_at(text, byte) {
        let line = line_of_offset(text, start) + 1;
        let occurrences = count_word_occurrences(text, word);
        let quoted_bounds = string_at(text, start)
            .filter(|(quote_start, quote_end, _, _)| start >= *quote_start && end <= *quote_end);
        let quoted = quoted_bounds.is_some();
        let quoted_key = quoted_bounds.is_some_and(|(_, _, _, is_key)| is_key);
        let yaml_key = language == Some("yaml") && is_yaml_key(text, end);
        let (category, doc) = if quoted_key || yaml_key {
            (HoverCategory::Property, Some(("对象键名", "Object key")))
        } else if quoted {
            (
                HoverCategory::String,
                Some(("字符串字面量", "String literal")),
            )
        } else if let Some(doc) = builtin_doc(word, family) {
            (doc.category, Some((doc.zh, doc.en)))
        } else if is_call_site(text, end) {
            (HoverCategory::Function, None)
        } else {
            (HoverCategory::Identifier, None)
        };
        return Some(HoverInfo {
            word: word.to_string(),
            span_start: start,
            span_end: end,
            line,
            occurrences,
            category,
            doc,
        });
    }
    if let Some((start, end, raw)) = number_at(text, byte) {
        let line = line_of_offset(text, start) + 1;
        return Some(HoverInfo {
            word: truncate_chars(raw, 80),
            span_start: start,
            span_end: end,
            line,
            occurrences: 1,
            category: HoverCategory::Number,
            doc: Some(("数字字面量", "Numeric literal")),
        });
    }
    if let Some((start, end, raw, is_key)) = string_at(text, byte) {
        let line = line_of_offset(text, start) + 1;
        let (category, doc) = if is_key {
            (HoverCategory::Property, Some(("对象键名", "Object key")))
        } else {
            (
                HoverCategory::String,
                Some(("字符串字面量", "String literal")),
            )
        };
        return Some(HoverInfo {
            word: truncate_chars(raw, 160),
            span_start: start,
            span_end: end,
            line,
            occurrences: 1,
            category,
            doc,
        });
    }
    None
}

/// 处理 `CodeEditor::on_hover_offset`：同一符号内移动不重绘，换词或离开时触发局
/// 部重绘（`Tx::local_only`，不唤醒共享窗口）。
pub fn update_hover(app: &mut QraftApp, offset: Option<usize>, tx: &mut Tx) {
    let changed = match offset {
        None => app.editor.hover.take().is_some(),
        Some(byte) => {
            if app
                .editor
                .hover
                .as_ref()
                .is_some_and(|info| byte >= info.span_start && byte < info.span_end)
            {
                false
            } else {
                let info = {
                    let text = app
                        .tools
                        .get("text_editor")
                        .map_or("", |state| state.input.text.as_str());
                    hover_info(text, byte, active_language(app))
                };
                let changed = app.editor.hover != info;
                if changed {
                    app.editor.hover = info;
                }
                changed
            }
        }
    };
    if changed {
        tx.local_only();
    }
}

/// 编辑器文本变化后丢弃旧悬停信息（不触发额外重绘）。
pub fn clear_hover(app: &mut QraftApp) {
    app.editor.hover = None;
}

fn normalize_scope_text(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(collapsed.trim_end_matches('{').trim(), 120)
}

fn indent_width(line: &str) -> usize {
    line.chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .map(|ch| if ch == '\t' { 4 } else { 1 })
        .sum()
}

fn is_declaration_header(line: &str) -> bool {
    let trimmed = line.trim_start_matches(['}', ' ', '\t']);
    if trimmed.is_empty() || trimmed.starts_with('.') || trimmed.starts_with('|') {
        return false;
    }
    let words: Vec<&str> = trimmed
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .filter(|word| !word.is_empty())
        .take(8)
        .collect();
    if words.iter().any(|word| {
        matches!(
            *word,
            "fn" | "function"
                | "def"
                | "func"
                | "class"
                | "struct"
                | "enum"
                | "trait"
                | "impl"
                | "interface"
                | "type"
                | "namespace"
                | "module"
                | "mod"
                | "object"
                | "record"
                | "protocol"
                | "extension"
                | "actor"
                | "union"
                | "constructor"
        )
    }) {
        return true;
    }
    let first = words.first().copied().unwrap_or("");
    let control = matches!(
        first,
        "if" | "else"
            | "for"
            | "while"
            | "loop"
            | "match"
            | "switch"
            | "do"
            | "try"
            | "catch"
            | "finally"
            | "select"
            | "when"
            | "with"
            | "unless"
            | "return"
            | "yield"
            | "await"
    );
    if control {
        return false;
    }
    trimmed.contains('(')
        || (trimmed.contains("=>")
            && words
                .iter()
                .any(|word| matches!(*word, "const" | "let" | "var" | "function")))
}

/// 读取行首索引表中的第 `index` 行（去除行尾 `\n`/`\r`，越界返回空串）。
fn scope_line<'a>(text: &'a str, starts: &[usize], index: usize) -> &'a str {
    let Some(&start) = starts.get(index) else {
        return "";
    };
    let start = start.min(text.len());
    let end = starts
        .get(index + 1)
        .map_or(text.len(), |next| next.saturating_sub(1));
    let raw = &text[start..end.min(text.len())];
    raw.strip_suffix('\r').unwrap_or(raw)
}

fn push_scope_id(headers: &mut Vec<ScopeHeader>, scope: ScopeHeader) -> u32 {
    headers.push(scope);
    u32::try_from(headers.len()).unwrap_or(u32::MAX)
}

/// 预计算每行所属作用域（0 = 无）；与 `enclosing_scope` 同语义，供粘性条 O(1) 查询。
fn build_scope_table(
    text: &str,
    starts: &[usize],
    language: Option<&str>,
) -> (Vec<u32>, Vec<ScopeHeader>) {
    let line_count = starts.len();
    let mut ids = Vec::with_capacity(line_count);
    let mut headers = Vec::new();
    if text.is_empty() {
        ids.push(0);
        return (ids, headers);
    }
    if language == Some("markdown") {
        let mut in_fence = false;
        let mut current = 0_u32;
        for index in 0..line_count {
            let raw = scope_line(text, starts, index);
            let trimmed = raw.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                in_fence = !in_fence;
                ids.push(current);
                continue;
            }
            if in_fence {
                ids.push(current);
                continue;
            }
            let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
            if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
                let title = trimmed[hashes..].trim();
                if !title.is_empty() {
                    let scope = ScopeHeader {
                        line: index,
                        text: normalize_scope_text(&format!("{} {}", "#".repeat(hashes), title)),
                        kind: ScopeKind::Heading,
                    };
                    current = push_scope_id(&mut headers, scope);
                }
            }
            ids.push(current);
        }
        return (ids, headers);
    }
    if language == Some("python") {
        let mut stack: Vec<(usize, u32)> = Vec::new();
        for index in 0..line_count {
            let raw = scope_line(text, starts, index);
            let trimmed = raw.trim_start();
            let indent = indent_width(raw);
            while stack
                .last()
                .is_some_and(|&(decl_indent, _)| decl_indent >= indent)
            {
                stack.pop();
            }
            let is_decl = trimmed.starts_with("def ")
                || trimmed.starts_with("async def ")
                || trimmed.starts_with("class ");
            if is_decl {
                let scope = ScopeHeader {
                    line: index,
                    text: normalize_scope_text(trimmed.trim_end_matches(':')),
                    kind: ScopeKind::Declaration,
                };
                let id = push_scope_id(&mut headers, scope);
                stack.push((indent, id));
                ids.push(id);
            } else {
                ids.push(stack.last().map_or(0, |&(_, id)| id));
            }
        }
        return (ids, headers);
    }
    let mut stack: Vec<(u32, bool)> = Vec::new();
    let mut decl_stack: Vec<u32> = Vec::new();
    let mut in_block_comment = false;
    for index in 0..line_count {
        let raw = scope_line(text, starts, index);
        let bytes = raw.as_bytes();
        let mut col = 0_usize;
        let mut in_double = false;
        let mut in_backtick = false;
        while col < bytes.len() {
            let byte = bytes[col];
            if in_block_comment {
                if byte == b'*' && bytes.get(col + 1) == Some(&b'/') {
                    in_block_comment = false;
                    col += 2;
                    continue;
                }
                col += 1;
                continue;
            }
            if in_double || in_backtick {
                if byte == b'\\' {
                    col += 2;
                    continue;
                }
                if (in_double && byte == b'"') || (in_backtick && byte == b'`') {
                    in_double = false;
                    in_backtick = false;
                }
                col += 1;
                continue;
            }
            if byte == b'/' && bytes.get(col + 1) == Some(&b'/') {
                break;
            }
            if byte == b'/' && bytes.get(col + 1) == Some(&b'*') {
                in_block_comment = true;
                col += 2;
                continue;
            }
            if byte == b'"' {
                in_double = true;
                col += 1;
                continue;
            }
            if byte == b'`' {
                in_backtick = true;
                col += 1;
                continue;
            }
            if byte == b'{' {
                let header = open_brace_header_at(text, starts, index, col);
                let decl = is_declaration_header(&header);
                let kind = if decl {
                    ScopeKind::Declaration
                } else {
                    ScopeKind::Block
                };
                let scope = ScopeHeader {
                    line: index,
                    text: normalize_scope_text(&header),
                    kind,
                };
                let id = push_scope_id(&mut headers, scope);
                stack.push((id, decl));
                if decl {
                    decl_stack.push(id);
                }
            } else if byte == b'}'
                && let Some((id, decl)) = stack.pop()
                && decl
                && decl_stack.last() == Some(&id)
            {
                decl_stack.pop();
            }
            col += 1;
        }
        if stack.is_empty() {
            let trimmed = raw.trim();
            if is_declaration_header(trimmed) {
                let scope = ScopeHeader {
                    line: index,
                    text: normalize_scope_text(trimmed),
                    kind: ScopeKind::Declaration,
                };
                ids.push(push_scope_id(&mut headers, scope));
            } else {
                ids.push(0);
            }
        } else {
            ids.push(
                decl_stack
                    .last()
                    .copied()
                    .or_else(|| stack.last().map(|&(id, _)| id))
                    .unwrap_or(0),
            );
        }
    }
    (ids, headers)
}

fn open_brace_header_at(text: &str, starts: &[usize], line_index: usize, col: usize) -> String {
    let current = scope_line(text, starts, line_index);
    let prefix = current.get(..col).unwrap_or(current).trim();
    if !prefix.is_empty() && !matches!(prefix, "{" | "else" | "do" | "try" | "finally") {
        return prefix.to_string();
    }
    let mut pieces = Vec::new();
    let mut index = line_index;
    while index > 0 && pieces.len() < 3 {
        index -= 1;
        let trimmed = scope_line(text, starts, index).trim();
        if trimmed.is_empty() || trimmed == "{" {
            continue;
        }
        if trimmed.ends_with(';')
            || trimmed.ends_with('}')
            || trimmed.starts_with('}')
            || trimmed.starts_with("//")
            || trimmed.starts_with('#')
        {
            break;
        }
        pieces.push(trimmed);
        if trimmed.contains('(')
            || trimmed.starts_with("fn ")
            || trimmed.starts_with("impl ")
            || trimmed.starts_with("pub ")
        {
            break;
        }
    }
    pieces.reverse();
    if pieces.is_empty() {
        prefix.to_string()
    } else {
        pieces.join(" ")
    }
}

/// 计算 `line` 处所在的作用域头（Markdown 标题 / Python def / 花括号声明或块）。
#[must_use]
#[allow(dead_code)]
pub fn enclosing_scope(text: &str, line: usize, language: Option<&str>) -> Option<ScopeHeader> {
    if text.is_empty() {
        return None;
    }
    let mut starts = Vec::new();
    starts.push(0);
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    let target = line.min(starts.len().saturating_sub(1));
    let (ids, headers) = build_scope_table(text, &starts, language);
    let id = *ids.get(target)?;
    if id == 0 {
        return None;
    }
    headers.get(usize::try_from(id - 1).ok()?).cloned()
}

/// 顶部粘性条内容：仅当作用域头已滚出视口顶缘（`scope.line < top_line`）时显示。
#[must_use]
#[allow(dead_code)]
pub fn sticky_scope(text: &str, top_line: usize, language: Option<&str>) -> Option<ScopeHeader> {
    let scope = enclosing_scope(text, top_line, language)?;
    (scope.line < top_line).then_some(scope)
}

/// 命名风格（与 Tauri `naming-convention.ts` 的 7 种一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamingCase {
    Kebab,
    ScreamingSnake,
    CamelSpace,
    Pascal,
    Camel,
    Snake,
    Space,
}

/// 循环顺序（与 Tauri `DEFAULT_EDITOR_CONFIG.namingConvention.enabled/order`
/// 一致：`snake_case` → `camelCase` → `SNAKE_CASE` → `CamelCase` → 回到 `snake_case`）。
const NAMING_ORDER: [NamingCase; 4] = [
    NamingCase::Snake,
    NamingCase::Camel,
    NamingCase::ScreamingSnake,
    NamingCase::Pascal,
];

/// 拆词：显式分隔符（空格/下划线/连字符）+ 驼峰边界。
pub fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for segment in text.split([' ', '_', '-']) {
        if segment.is_empty() {
            continue;
        }
        let chars: Vec<char> = segment.chars().collect();
        let mut current = String::new();
        for (index, &ch) in chars.iter().enumerate() {
            let prev = index.checked_sub(1).map(|i| chars[i]);
            let next = chars.get(index + 1).copied();
            let boundary = ch.is_uppercase()
                && !current.is_empty()
                && prev.is_some_and(|prev| {
                    prev.is_lowercase()
                        || prev.is_ascii_digit()
                        || (prev.is_uppercase() && next.is_some_and(char::is_lowercase))
                });
            if boundary {
                words.push(std::mem::take(&mut current));
            }
            current.push(ch);
        }
        if !current.is_empty() {
            words.push(current);
        }
    }
    words
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first
        .to_uppercase()
        .chain(chars.flat_map(char::to_lowercase))
        .collect()
}

fn render_case(words: &[String], case: NamingCase) -> String {
    match case {
        NamingCase::Kebab => words
            .iter()
            .map(|word| word.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        NamingCase::ScreamingSnake => words
            .iter()
            .map(|word| word.to_uppercase())
            .collect::<Vec<_>>()
            .join("_"),
        NamingCase::CamelSpace => words
            .iter()
            .map(|word| capitalize(word))
            .collect::<Vec<_>>()
            .join(" "),
        NamingCase::Pascal => words.iter().map(|word| capitalize(word)).collect(),
        NamingCase::Camel => words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                if index == 0 {
                    word.to_lowercase()
                } else {
                    capitalize(word)
                }
            })
            .collect(),
        NamingCase::Snake => words
            .iter()
            .map(|word| word.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        NamingCase::Space => words
            .iter()
            .map(|word| word.to_lowercase())
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// 检测文本当前风格；无法识别返回 `None`。
pub fn detect_naming_case(text: &str) -> Option<NamingCase> {
    let is_lower_alnum = |value: &str| {
        value
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
    };
    let is_upper_alnum = |value: &str| {
        value
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
    };
    let parts = text.split('-').collect::<Vec<_>>();
    if parts.len() > 1 && parts.iter().all(|part| is_lower_alnum(part)) {
        return Some(NamingCase::Kebab);
    }
    let parts = text.split('_').collect::<Vec<_>>();
    if parts.len() > 1 {
        if parts.iter().all(|part| is_upper_alnum(part)) {
            return Some(NamingCase::ScreamingSnake);
        }
        if parts.iter().all(|part| is_lower_alnum(part)) {
            return Some(NamingCase::Snake);
        }
    }
    let parts = text.split(' ').collect::<Vec<_>>();
    if parts.len() > 1 {
        if parts
            .iter()
            .all(|part| part.chars().next().is_some_and(char::is_uppercase))
        {
            return Some(NamingCase::CamelSpace);
        }
        if parts.iter().all(|part| is_lower_alnum(part)) {
            return Some(NamingCase::Space);
        }
    }
    let mut chars = text.chars();
    let first = chars.next()?;
    let rest = chars.as_str();
    if first.is_ascii_uppercase()
        && rest.chars().any(char::is_uppercase)
        && text.chars().all(char::is_alphanumeric)
    {
        return Some(NamingCase::Pascal);
    }
    if first.is_ascii_lowercase()
        && text.chars().any(char::is_uppercase)
        && text.chars().all(char::is_alphanumeric)
    {
        return Some(NamingCase::Camel);
    }
    None
}

/// 循环到下一个命名风格；无法拆词时原样返回。
pub fn cycle_naming_case(text: &str) -> String {
    let words = split_words(text);
    if words.is_empty() {
        return text.to_string();
    }
    let start = detect_naming_case(text)
        .and_then(|case| NAMING_ORDER.iter().position(|item| *item == case))
        .map_or(0, |index| (index + 1) % NAMING_ORDER.len());
    render_case(&words, NAMING_ORDER[start])
}

/// 大小写切换：全大写 → 全小写，否则全大写。
pub fn toggle_case_text(text: &str) -> String {
    let upper = text.to_uppercase();
    if text == upper {
        text.to_lowercase()
    } else {
        upper
    }
}

/// 对选区（空选区取光标所在词）做命名风格循环；返回是否改动。
fn transform_selection(app: &mut QraftApp, transform: fn(&str) -> String) -> bool {
    let state = app.tool_state("text_editor");
    let (start, end) = state.input.range();
    let (start, end) = if start == end {
        let word = word_range_at(&state.input.text, start);
        (word.start, word.end)
    } else {
        (start, end)
    };
    if start == end {
        return false;
    }
    let current = state.input.text[start..end].to_string();
    let next = transform(&current);
    if next == current {
        return false;
    }
    state.input.clear_extra_carets();
    state.input.set_selection(start, end);
    state.input.insert(&next);
    state.input.set_selection(start, start + next.len());
    state.input.focused = true;
    true
}

/// `Ctrl+Shift+U`：循环命名风格。
pub fn cycle_naming_case_selection(app: &mut QraftApp) -> bool {
    transform_selection(app, cycle_naming_case)
}

/// `Ctrl+Shift+L`：切换大小写。
pub fn toggle_case_selection(app: &mut QraftApp) -> bool {
    transform_selection(app, toggle_case_text)
}

/// 指针位置下的可打开链接：`http(s)://` / `mailto:` URL 或裸邮箱（补 `mailto:`）。
#[must_use]
pub fn link_at(text: &str, offset: usize) -> Option<String> {
    let offset = char_boundary(text, offset);
    let is_token = |ch: char| {
        !ch.is_whitespace()
            && !matches!(
                ch,
                '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | '`' | '，' | '。' | '；' | '：'
            )
    };
    let mut start = offset;
    while let Some(ch) = text[..start].chars().next_back() {
        if !is_token(ch) {
            break;
        }
        start -= ch.len_utf8();
    }
    let mut end = offset;
    while let Some(ch) = text[end..].chars().next() {
        if !is_token(ch) {
            break;
        }
        end += ch.len_utf8();
    }
    let token = text[start..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '。', '，']);
    if token.is_empty() {
        return None;
    }
    let lower = token.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
    {
        return Some(token.to_string());
    }
    if let Some((user, domain)) = token.split_once('@')
        && !user.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && domain
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-'))
        && !domain.starts_with('.')
        && !domain.ends_with('.')
    {
        return Some(format!("mailto:{token}"));
    }
    None
}

/// 字节偏移对齐到字符边界（输入来自指针命中或外部调用时防御越界）。
fn char_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// 词字符：字母 / 数字 / 下划线（CJK 由 `is_alphanumeric` 覆盖）。
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// 光标所在词（或光标旁的单个字符）的字节区间。
#[must_use]
pub fn word_range_at(text: &str, offset: usize) -> std::ops::Range<usize> {
    let offset = char_boundary(text, offset);
    let after = text[offset..].chars().next();
    let before = text[..offset].chars().next_back();

    if after.is_some_and(is_word_char) || before.is_some_and(is_word_char) {
        let mut start = offset;
        while let Some(ch) = text[..start].chars().next_back() {
            if !is_word_char(ch) {
                break;
            }
            start -= ch.len_utf8();
        }
        let mut end = offset;
        while let Some(ch) = text[end..].chars().next() {
            if !is_word_char(ch) {
                break;
            }
            end += ch.len_utf8();
        }
        return start..end;
    }

    match (after, before) {
        (Some(ch), _) => offset..offset + ch.len_utf8(),
        (None, Some(ch)) => offset - ch.len_utf8()..offset,
        (None, None) => offset..offset,
    }
}

/// 文本中某个片段的全部非重叠匹配，最多 `limit` 条。
#[must_use]
pub fn occurrence_ranges(text: &str, needle: &str, limit: usize) -> Vec<std::ops::Range<usize>> {
    if needle.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    for (start, _) in text.match_indices(needle) {
        ranges.push(start..start + needle.len());
        if ranges.len() >= limit {
            break;
        }
    }
    ranges
}

/// 包含 `start..end` 中所有字符的整行区间（行尾换行符一并包含）。
///
/// 选区结束在下一行行首时，不把下一行算进来；最后一行没有换行时区间到
/// 文本末尾。删除 / 复制 / 移动 / 注释共用这一口径。
#[must_use]
pub fn line_block_range(text: &str, start: usize, end: usize) -> std::ops::Range<usize> {
    let start = char_boundary(text, start);
    let end = char_boundary(text, end.max(start));
    let block_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let last = if end > start { end - 1 } else { end };
    let block_end = text[last..]
        .find('\n')
        .map_or(text.len(), |index| last + index + 1);
    block_start..block_end
}

/// 折叠扫描的行数上限；超过该值不计算折叠，避免大文件每帧线性构建行号槽。
pub const FOLD_LINE_LIMIT: usize = 20_000;

/// 折叠 / 括号高亮的正文上限（与语法高亮同一阈值）；超过后保留纯文本编辑。
pub const FOLD_SCAN_MAX_BYTES: usize = 1_500_000;

/// 按缩进生成 0-based 行折叠区间：`(header, last_body)`，两者都包含在区间语义里，
/// 但折叠时只隐藏 `header + 1..=last_body`，闭合行保持可见。
///
/// 空行不参与缩进比较，但会被计入所在块；与 GPUI/Tauri 的缩进折叠口径一致。
/// 单次线性扫描：每个缩进层级只在栈顶结算一次，20k 行不会退化成 O(n²)。
#[must_use]
pub fn fold_ranges(text: &str) -> Vec<(usize, usize)> {
    const MAX_RANGES: usize = 20_000;

    struct Open {
        indent: usize,
        header: usize,
        last_body: usize,
    }

    let mut ranges = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    for (line_index, line) in text.split('\n').enumerate() {
        let trimmed = line.trim_start();
        if trimmed.trim().is_empty() {
            continue;
        }
        let indent = line[..line.len() - trimmed.len()]
            .chars()
            .map(|ch| if ch == '\t' { 4 } else { 1 })
            .sum();
        while let Some(open) = stack.pop() {
            if open.indent < indent {
                stack.push(open);
                break;
            }
            if open.last_body > open.header && ranges.len() < MAX_RANGES {
                ranges.push((open.header, open.last_body));
            }
        }
        if let Some(open) = stack.last_mut() {
            open.last_body = line_index;
        }
        stack.push(Open {
            indent,
            header: line_index,
            last_body: line_index,
        });
    }
    while let Some(open) = stack.pop() {
        if open.last_body > open.header && ranges.len() < MAX_RANGES {
            ranges.push((open.header, open.last_body));
        }
    }
    ranges.sort_unstable();
    ranges
}

/// 光标所在行（0-based）。
#[must_use]
pub fn line_of_offset(text: &str, offset: usize) -> usize {
    let offset = char_boundary(text, offset);
    text[..offset].bytes().filter(|byte| *byte == b'\n').count()
}

/// 1-based 行号 → 行首字节偏移；越界返回 `None`。
#[must_use]
pub fn line_start_byte(text: &str, line: usize) -> Option<usize> {
    if line == 0 || line > text.split('\n').count() {
        return None;
    }
    if line == 1 {
        return Some(0);
    }
    text.char_indices()
        .filter(|(_, ch)| *ch == '\n')
        .nth(line - 2)
        .map(|(index, _)| index + 1)
}

/// 文本行数（空文本按 1 行计，与编辑器状态栏一致）。
#[must_use]
pub fn line_count(text: &str) -> usize {
    text.split('\n').count().max(1)
}

/// 打开跳转行浮层并清空上次输入。
pub fn open_goto(app: &mut QraftApp) {
    app.editor.goto.open = true;
    app.editor.goto.input = TextEdit::new("");
}

/// 关闭跳转行浮层。
pub fn close_goto(app: &mut QraftApp) {
    app.editor.goto.open = false;
}

/// 跳到 1-based 行首并聚焦编辑器；越界返回 `false`。
pub fn goto_line(app: &mut QraftApp, line: usize) -> bool {
    let text = current_text(app);
    let Some(offset) = line_start_byte(&text, line) else {
        return false;
    };
    record_nav(app);
    let state = app.tool_state("text_editor");
    state.input.clear_extra_carets();
    state.input.set_selection(offset, offset);
    state.input.focused = true;
    app.editor.goto.open = false;
    true
}

/// 从跳转行输入框提交；输入不是正整数或越界时返回 `false` 并保留浮层。
pub fn submit_goto(app: &mut QraftApp) -> bool {
    let Ok(line) = app.editor.goto.input.text.trim().parse::<usize>() else {
        return false;
    };
    goto_line(app, line)
}

/// F12：跳到光标处标识符的文档内定义并选中符号名；找不到时提示并返回 `false`。
pub fn goto_definition(app: &mut QraftApp) -> bool {
    let language = active_language(app).map(ToOwned::to_owned);
    let definition = {
        let Some(state) = app.tools.get("text_editor") else {
            return false;
        };
        crate::logic::lang_service::definition_for(
            &state.input.text,
            state.input.focus,
            language.as_deref(),
        )
    };
    let Some(definition) = definition else {
        app.notify(
            bi(app.lang, "未找到定义", "No definition found").to_string(),
            bi(
                app.lang,
                "将光标放在函数/类型/变量标识符上再按 F12",
                "Place the caret on a function, type or variable identifier and press F12",
            )
            .to_string(),
        );
        return false;
    };
    let text = current_text(app);
    let Some(line_start) = crate::logic::lang_service::line_start_byte(&text, definition.line)
    else {
        return false;
    };
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |offset| line_start + offset);
    let column_offset: usize = text[line_start..line_end]
        .chars()
        .take(definition.column.saturating_sub(1))
        .map(char::len_utf8)
        .sum();
    let start = (line_start + column_offset).min(text.len());
    let end = (start + definition.name.len()).min(line_end);
    record_nav(app);
    let state = app.tool_state("text_editor");
    state.input.clear_extra_carets();
    state.input.set_selection(start, end);
    state.input.focused = true;
    app.editor.goto.open = false;
    app.notify(
        bi(app.lang, "已转到定义", "Jumped to definition").to_string(),
        format!(
            "{} · {}:{}",
            definition.name, definition.line, definition.column
        ),
    );
    true
}

/// 当前匹配在全部命中中的 0-based 序号（用于 `k / n` 状态显示）。
#[must_use]
pub fn current_match_index(ranges: &[(usize, usize)], caret: usize) -> Option<usize> {
    if ranges.is_empty() {
        return None;
    }
    if let Some(index) = ranges
        .iter()
        .position(|&(start, end)| start <= caret && caret <= end)
    {
        return Some(index);
    }
    Some(
        ranges
            .iter()
            .position(|&(start, _)| start >= caret)
            .unwrap_or(ranges.len() - 1),
    )
}

/// 把 Markdown 编辑器文本按行采样为缩略图桶（0–1 归一化的缩进/宽度）。
#[must_use]
pub fn minimap_buckets(text: &str, buckets: usize) -> Vec<MinimapBucket> {
    struct Acc {
        min_indent: usize,
        max_cols: usize,
        lines: usize,
    }
    let buckets = buckets.max(1);
    let lines: Vec<&str> = text.split('\n').collect();
    let line_count = lines.len().max(1);
    let mut acc: Vec<Acc> = (0..buckets)
        .map(|_| Acc {
            min_indent: usize::MAX,
            max_cols: 0,
            lines: 0,
        })
        .collect();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut indent = 0_usize;
        for ch in line.chars() {
            match ch {
                ' ' => indent += 1,
                '\t' => indent += 4,
                _ => break,
            }
        }
        let bucket = (index * buckets / line_count).min(buckets - 1);
        let entry = &mut acc[bucket];
        entry.min_indent = entry.min_indent.min(indent);
        entry.max_cols = entry.max_cols.max(indent + trimmed.chars().count());
        entry.lines += 1;
    }
    acc.into_iter()
        .map(|entry| {
            if entry.lines == 0 {
                MinimapBucket::default()
            } else {
                let indent = (entry.min_indent as f32 / 64.0).clamp(0.0, 0.55);
                let span = entry.max_cols.saturating_sub(entry.min_indent).max(1) as f32;
                MinimapBucket {
                    indent,
                    width: (span / 96.0).clamp(0.06, 1.0),
                }
            }
        })
        .collect()
}

/// `line` 所属的最内层折叠块头；`line` 本身是头行时返回自身。
#[must_use]
pub fn fold_header_at(ranges: &[(usize, usize)], line: usize) -> Option<usize> {
    ranges
        .iter()
        .filter(|(header, last)| *header <= line && line <= *last)
        .min_by_key(|(header, last)| (last - header, usize::MAX - header))
        .map(|(header, _)| *header)
}

/// 折叠 / 展开光标所在块；返回是否改变了标签的折叠集合。
pub fn fold_at_caret(app: &mut QraftApp, collapse: bool) -> bool {
    let text = app
        .tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone());
    if text.len() > FOLD_SCAN_MAX_BYTES {
        return false;
    }
    let caret = app
        .tools
        .get("text_editor")
        .map_or(0, |state| state.input.focus);
    let ranges = fold_ranges(&text);
    let line = line_of_offset(&text, caret);
    let Some(header) = fold_header_at(&ranges, line) else {
        return false;
    };
    let active = app.editor.active;
    let Some(tab) = app.editor.tabs.get_mut(active) else {
        return false;
    };
    if collapse {
        tab.folded.insert(header)
    } else {
        tab.folded.remove(&header)
    }
}

/// 折叠全部 / 展开全部（只影响当前标签）。
pub fn set_all_folds(app: &mut QraftApp, collapse: bool) {
    let text = app
        .tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone());
    if text.len() > FOLD_SCAN_MAX_BYTES {
        return;
    }
    let active = app.editor.active;
    let Some(tab) = app.editor.tabs.get_mut(active) else {
        return;
    };
    if collapse {
        tab.folded = fold_ranges(&text)
            .into_iter()
            .map(|(header, _)| header)
            .collect();
    } else {
        tab.folded.clear();
    }
}

/// 把活动行块与上一行 / 下一行交换。
///
/// 返回 `(被替换区间, 替换文本, 交换后光标在替换文本内的偏移)`。最后一行
/// 没有换行时按“交换行内容”补一个换行，避免把两行粘成一行。
#[must_use]
pub fn move_line_block(
    text: &str,
    offset: usize,
    up: bool,
) -> Option<(std::ops::Range<usize>, String, usize)> {
    let offset = char_boundary(text, offset);
    let block = line_block_range(text, offset, offset);
    if block.is_empty() {
        return None;
    }
    let block_text = &text[block.clone()];
    let relative = offset - block.start;

    if up {
        if block.start == 0 {
            return None;
        }
        let prev_start = text[..block.start - 1]
            .rfind('\n')
            .map_or(0, |index| index + 1);
        let prev_text = &text[prev_start..block.start];
        let swapped = if block_text.ends_with('\n') {
            format!("{block_text}{prev_text}")
        } else {
            let prev_body = prev_text.strip_suffix('\n').unwrap_or(prev_text);
            format!("{block_text}\n{prev_body}")
        };
        Some((prev_start..block.end, swapped, relative))
    } else {
        if block.end >= text.len() {
            return None;
        }
        let next_end = text[block.end..]
            .find('\n')
            .map_or(text.len(), |index| block.end + index + 1);
        let next_text = &text[block.end..next_end];
        let (swapped, cursor) = if next_text.ends_with('\n') {
            (
                format!("{next_text}{block_text}"),
                next_text.len() + relative,
            )
        } else {
            let block_body = block_text.strip_suffix('\n')?;
            (
                format!("{next_text}\n{block_body}"),
                next_text.len() + 1 + relative,
            )
        };
        Some((block.start..next_end, swapped, cursor))
    }
}

/// 行注释 token（按编辑器语言 id）；没有行注释语法的语言返回 `None`。
#[must_use]
pub fn line_comment_token(language: &str) -> Option<&'static str> {
    Some(match language {
        "rust" | "javascript" | "typescript" | "c" | "cpp" | "csharp" | "java" | "go" | "swift"
        | "kotlin" | "dart" | "php" | "scala" | "objective-c" | "fsharp" | "proto" | "pascal"
        | "graphql" | "hcl" => "//",
        "python" | "ruby" | "shell" | "perl" | "r" | "toml" | "yaml" | "dockerfile"
        | "powershell" | "julia" | "elixir" => "#",
        "sql" | "lua" => "--",
        "ini" | "clojure" => ";",
        "vb" => "'",
        "bat" => "REM",
        _ => return None,
    })
}

/// 切换整行注释：全部已注释时去掉 token，否则给每个非空行加 token。
///
/// 返回 `(原行块区间, 替换文本)`；替换后调用方按新文本长度重设选区。
#[must_use]
pub fn toggle_line_comments(
    text: &str,
    start: usize,
    end: usize,
    token: &str,
) -> Option<(std::ops::Range<usize>, String)> {
    if token.is_empty() {
        return None;
    }
    let block = line_block_range(text, start, end);
    let block_text = &text[block.clone()];
    if block_text.trim().is_empty() {
        return None;
    }

    let mut all_commented = true;
    for line in block_text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let rest = body.trim_start();
        if rest.trim().is_empty() {
            continue;
        }
        if !rest.starts_with(token) {
            all_commented = false;
            break;
        }
    }

    let mut out = String::with_capacity(block_text.len() + 8);
    for line in block_text.split_inclusive('\n') {
        let (body, newline) = line
            .strip_suffix('\n')
            .map_or((line, ""), |body| (body, "\n"));
        let leading = body.len() - body.trim_start().len();
        if body.trim().is_empty() {
            out.push_str(line);
        } else if all_commented {
            let rest = &body[leading..];
            if let Some(after_token) = rest.strip_prefix(token) {
                out.push_str(&body[..leading]);
                out.push_str(after_token.strip_prefix(' ').unwrap_or(after_token));
            } else {
                out.push_str(body);
            }
            out.push_str(newline);
        } else {
            out.push_str(&body[..leading]);
            out.push_str(token);
            out.push(' ');
            out.push_str(&body[leading..]);
            out.push_str(newline);
        }
    }
    Some((block, out))
}

/// 选中全部出现（`Ctrl+Shift+L`）：无选区时先选词，最多 `10_000` 处。
pub fn select_all_occurrences(edit: &mut TextEdit) -> bool {
    let (start, end) = edit.range();
    let (start, end) = if start == end {
        let word = word_range_at(&edit.text, start);
        (word.start, word.end)
    } else {
        (start, end)
    };
    if start == end {
        return false;
    }
    let needle = edit.text[start..end].to_string();
    let ranges = occurrence_ranges(&edit.text, &needle, 10_000);
    if ranges.is_empty() {
        return false;
    }
    edit.clear_extra_carets();
    edit.set_selection(ranges[0].start, ranges[0].end);
    for range in &ranges[1..] {
        edit.add_selection(range.start, range.end);
    }
    edit.focused = true;
    true
}

/// 删除活动行块（`Ctrl+Shift+K`）。
pub fn delete_line(edit: &mut TextEdit) -> bool {
    let (start, end) = edit.range();
    let block = line_block_range(&edit.text, start, end);
    if block.is_empty() {
        return false;
    }
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert("");
    let at = block.start.min(edit.text.len());
    edit.set_caret(at);
    edit.focused = true;
    true
}

/// 复制活动行块（`Ctrl+Shift+D`）；最后一行没有换行时补一个换行，避免粘连。
pub fn duplicate_line(edit: &mut TextEdit) -> bool {
    let (start, end) = edit.range();
    let block = line_block_range(&edit.text, start, end);
    if block.is_empty() {
        return false;
    }
    let block_text = edit.text[block.clone()].to_string();
    let relative = start - block.start;
    let (inserted, cursor) = if block_text.ends_with('\n') {
        (
            format!("{block_text}{block_text}"),
            block_text.len() + relative,
        )
    } else {
        (
            format!("{block_text}\n{block_text}"),
            block_text.len() + 1 + relative,
        )
    };
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert(&inserted);
    let at = (block.start + cursor).min(edit.text.len());
    edit.set_caret(at);
    edit.focused = true;
    true
}

/// 上移 / 下移活动行块（`Alt+↑/↓`）。
pub fn move_line(edit: &mut TextEdit, up: bool) -> bool {
    let (start, end) = edit.range();
    let Some((block, swapped, cursor)) = move_line_block(&edit.text, start, up) else {
        return false;
    };
    let selection = end - start;
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert(&swapped);
    let at = (block.start + cursor).min(edit.text.len());
    edit.set_selection(at, (at + selection).min(edit.text.len()));
    edit.focused = true;
    true
}

/// 切换活动行块注释（`Ctrl+/`）。
pub fn toggle_comment(edit: &mut TextEdit, language: &str) -> bool {
    let Some(token) = line_comment_token(language) else {
        return false;
    };
    let (start, end) = edit.range();
    let Some((block, replaced)) = toggle_line_comments(&edit.text, start, end, token) else {
        return false;
    };
    let relative = start.saturating_sub(block.start).min(replaced.len());
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert(&replaced);
    let at = (block.start + relative).min(edit.text.len());
    edit.set_caret(at);
    edit.focused = true;
    true
}

/// 每 2s 轮询活动文件 mtime；磁盘内容与上次保存不同则挂起提示。
///
/// 返回 `true` 表示状态变化需要重绘。仅在编辑器工具激活时调用。
pub fn poll_external(app: &mut QraftApp) -> bool {
    let now = std::time::Instant::now();
    if app
        .editor
        .mtime_checked
        .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_secs(2))
    {
        return false;
    }
    app.editor.mtime_checked = Some(now);
    // 顺带冲刷草稿（2s 节流与 mtime 轮询共用一次 tick）。
    persist_drafts(app);
    let mut changed = false;
    for index in 0..app.editor.tabs.len() {
        if app.editor.tabs[index].large.is_some() {
            continue;
        }
        let Some(path) = app.editor.tabs[index].path.clone() else {
            continue;
        };
        let Some(expected) = app.editor.tabs[index].mtime else {
            continue;
        };
        let mtime = file_mtime(&path);
        if mtime == Some(expected) {
            continue;
        }
        let saved = app.editor.tabs[index].saved.clone();
        let saved_encoding = app.editor.tabs[index].saved_encoding.clone();
        match read_text_file_with_encoding(&path, Some(&saved_encoding)) {
            Ok(disk) if disk.text == saved => {
                // 只有时间戳变化（touch / 保存事件）：接受新 mtime，不打扰用户。
                app.editor.tabs[index].mtime = mtime;
            }
            // 内容变化或文件被删除：按外部变化提示（重新加载会给出可读错误）。
            _ => {
                if app.editor.external_change.as_deref() != Some(path.as_path()) {
                    app.editor.external_change = Some(path);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// 用磁盘内容重新加载外部修改的文件（放弃该标签的内存草稿）。
pub fn reload_external(app: &mut QraftApp) {
    let Some(path) = app.editor.external_change.take() else {
        return;
    };
    let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    else {
        return;
    };
    if app.editor.tabs[index].large.is_some() {
        app.notify(
            bi(app.lang, "只读视图", "Read-only view").to_string(),
            bi(
                app.lang,
                "大文件不参与自动重载；关闭标签后重新打开即可刷新",
                "Large files do not auto-reload; reopen the tab to refresh",
            )
            .to_string(),
        );
        return;
    }
    if index != app.editor.active {
        switch(app, index);
    }
    match read_text_file(&path) {
        Ok(loaded) => {
            if let Some(tab) = app.editor.tabs.get_mut(index) {
                tab.text.clone_from(&loaded.text);
                tab.saved.clone_from(&loaded.text);
                tab.encoding.clone_from(&loaded.encoding);
                tab.saved_encoding.clone_from(&loaded.encoding);
                tab.eol = loaded.eol;
                tab.saved_eol = loaded.eol;
                tab.mtime = file_mtime(&path);
            }
            let state = app.tool_state("text_editor");
            state.input = TextEdit::new(loaded.text);
            state.file = Some(path);
        }
        Err(error) => app.notify_error(
            bi(app.lang, "无法重新加载", "Cannot reload").to_string(),
            error.to_string(),
        ),
    }
}

/// 忽略磁盘变化：把该标签的当前 mtime 记为基准，不再提示。
pub fn ignore_external(app: &mut QraftApp) {
    let Some(path) = app.editor.external_change.take() else {
        return;
    };
    if let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    {
        app.editor.tabs[index].mtime = file_mtime(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-editor-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn open_file_routes_large_files_to_read_only_view() {
        let dir = temp_dir("large-route");
        let path = dir.join("huge.log");
        let file = std::fs::File::create(&path).expect("create");
        file.set_len(crate::tools::large_file::MAX_EDIT_BYTES + 1)
            .expect("sparse");
        drop(file);
        let mut app = crate::app::QraftApp::default();
        open_file(&mut app, path);
        assert_eq!(app.editor.tabs.len(), 1);
        let tab = &app.editor.tabs[0];
        assert!(tab.large.is_some(), "large file must open read-only");
        assert_eq!(tab.text, "");
        assert!(!tab.dirty(Some("")), "large tab is never dirty");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn large_tab_rejects_save_and_skips_external_poll() {
        let dir = temp_dir("large-save");
        let path = dir.join("huge.log");
        std::fs::write(&path, "original\n").expect("write");
        let mut app = crate::app::QraftApp::default();
        open_large(&mut app, path.clone());
        let mut tx = Tx::default();
        save_active(&mut app, &mut tx);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "original\n");
        assert!(!poll_external(&mut app));
        assert!(app.editor.external_change.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn closing_large_tab_cancels_jobs_and_skips_recently_closed() {
        let dir = temp_dir("large-close");
        let path = dir.join("huge.log");
        std::fs::write(&path, "alpha\n").expect("write");
        let mut app = crate::app::QraftApp::default();
        open_large(&mut app, path);
        let cancel = app.editor.tabs[0]
            .large
            .as_ref()
            .expect("large state")
            .scan_cancel
            .clone();
        let _ = close_tab(&mut app, 0);
        assert!(cancel.is_cancelled());
        assert!(app.editor.closed.is_empty(), "large tab is not reopenable");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn newline_normalization_keeps_lf_and_folds_crlf() {
        assert_eq!(normalize_newlines("a\nb"), "a\nb");
        assert_eq!(normalize_newlines("a\r\nb"), "a\nb");
        assert_eq!(normalize_newlines("a\rb"), "a\nb");
        assert_eq!(Eol::Crlf.encode("a\nb"), "a\r\nb");
        assert_eq!(Eol::Lf.encode("a\nb"), "a\nb");
        assert_eq!(Eol::from_id("CRLF"), Eol::Crlf);
        assert_eq!(Eol::from_id("unknown"), Eol::Lf);
        assert_eq!(Eol::Crlf.id(), "crlf");
    }

    #[test]
    fn read_text_file_detects_gb18030_and_crlf() {
        let dir = temp_dir("gb18030");
        let path = dir.join("gb.txt");
        let bytes = encode_text("第一行\r\n第二行", "gb18030").expect("encode");
        std::fs::write(&path, bytes).expect("write");

        let loaded = read_text_file(&path).expect("read");
        assert_eq!(loaded.text, "第一行\n第二行");
        assert_eq!(loaded.encoding, "gb18030");
        assert_eq!(loaded.eol, Eol::Crlf);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn read_text_file_detects_utf16_bom_and_strips_bom() {
        let dir = temp_dir("utf16");
        let path = dir.join("utf16.txt");
        let bytes = encode_text("hello\nworld", "utf-16le").expect("encode");
        assert_eq!(&bytes[..2], &[0xFF, 0xFE], "utf-16le writes a BOM");
        std::fs::write(&path, bytes).expect("write");

        let loaded = read_text_file(&path).expect("read");
        assert_eq!(loaded.text, "hello\nworld");
        assert_eq!(loaded.encoding, "utf-16le");
        assert_eq!(loaded.eol, Eol::Lf);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn write_text_file_round_trips_encoding_and_eol() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("bom-crlf.txt");
        write_text_file(&path, "a\nb", "utf-8-bom", Eol::Crlf).expect("write");
        let bytes = std::fs::read(&path).expect("read bytes");
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF], "utf-8-bom prefix");
        assert!(
            bytes
                .windows(2)
                .any(|pair| pair[0] == b'\r' && pair[1] == b'\n')
        );

        let loaded = read_text_file(&path).expect("read");
        assert_eq!(loaded.text, "a\nb");
        assert_eq!(loaded.encoding, "utf-8-bom");
        assert_eq!(loaded.eol, Eol::Crlf);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_drafts_without_encoding_fields_parse_with_defaults() {
        let draft: DraftTab = serde_json::from_str(
            r#"{"path":null,"name":"x","text":"a","saved":"a","pinned":false}"#,
        )
        .expect("parse old draft");
        assert!(draft.encoding.is_none());
        assert!(draft.eol.is_none());
        assert!(draft.indent_spaces.is_none());
        assert!(draft.indent_width.is_none());
        assert!(draft.language.is_none());
    }

    #[test]
    fn indentation_detection_and_conversion_follow_content() {
        let spaces = detect_indentation("fn main() {\n    let x = 1;\n    let y = 2;\n}");
        assert_eq!(
            spaces,
            IndentSettings {
                insert_spaces: true,
                tab_size: 4
            }
        );
        let tabs = detect_indentation("fn main() {\n\tlet x = 1;\n\tlet y = 2;\n}");
        assert!(!tabs.insert_spaces);

        let converted = convert_indentation(
            "a\n    b\n\tc",
            IndentSettings {
                insert_spaces: false,
                tab_size: 4,
            },
        );
        assert_eq!(converted, "a\n\tb\n\tc");
        let back = convert_indentation(
            &converted,
            IndentSettings {
                insert_spaces: true,
                tab_size: 4,
            },
        );
        assert_eq!(back, "a\n    b\n    c");
        assert_eq!(trim_trailing_whitespace("a  \nb\t\nc \t"), "a\nb\nc");
    }

    #[test]
    fn dirty_tracks_encoding_and_eol_changes() {
        let dir = temp_dir("dirty-meta");
        let path = dir.join("a.txt");
        std::fs::write(&path, "a").expect("write");
        let loaded = LoadedText {
            text: "a".to_string(),
            encoding: "utf-8".to_string(),
            eol: Eol::Lf,
        };
        let mut tab = tab_for_path(
            path,
            loaded,
            1,
            IndentSettings {
                insert_spaces: true,
                tab_size: 2,
            },
        );
        assert!(!tab.dirty(Some("a")));
        tab.encoding = "utf-8-bom".to_string();
        assert!(tab.dirty(Some("a")), "encoding change is dirty");
        tab.encoding = "utf-8".to_string();
        tab.eol = Eol::Crlf;
        assert!(tab.dirty(Some("a")), "eol change is dirty");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn language_override_plaintext_wins_over_extension() {
        let dir = temp_dir("language");
        let path = dir.join("main.rs");
        std::fs::write(&path, "fn main() {}").expect("write");
        let loaded = LoadedText {
            text: "fn main() {}".to_string(),
            encoding: "utf-8".to_string(),
            eol: Eol::Lf,
        };
        let mut tab = tab_for_path(
            path,
            loaded,
            1,
            IndentSettings {
                insert_spaces: true,
                tab_size: 2,
            },
        );
        assert_eq!(tab.effective_language(), Some("rust"));
        tab.language = Some("plaintext".to_string());
        assert_eq!(tab.effective_language(), None);
        tab.language = Some("python".to_string());
        assert_eq!(tab.effective_language(), Some("python"));
        tab.language = None;
        assert_eq!(tab.effective_language(), Some("rust"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_with_encoding_writes_selected_codec() {
        let dir = temp_dir("save-encoding");
        let path = dir.join("gb.txt");
        std::fs::write(&path, "hello").expect("write");
        let loaded = read_text_file(&path).expect("read");
        let mut app = crate::app::QraftApp::default();
        let indent = default_indent(&app);
        app.editor
            .tabs
            .push(tab_for_path(path.clone(), loaded, 1, indent));
        app.editor.active = 0;
        app.tool_state("text_editor").input = TextEdit::new("hello 世界".to_string());

        save_with_encoding(&mut app, "gb18030").expect("save gb18030");
        let bytes = std::fs::read(&path).expect("read bytes");
        assert_eq!(detect_encoding(&bytes), "gb18030");
        assert_eq!(decode_text(&bytes, "gb18030"), "hello 世界");
        assert!(!app.editor.tabs[0].dirty(Some("hello 世界")));
        assert_eq!(app.editor.tabs[0].saved_encoding, "gb18030");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reopen_with_encoding_reads_file_and_rejects_dirty_tabs() {
        let dir = temp_dir("reopen-encoding");
        let path = dir.join("gb.txt");
        let bytes = encode_text("中文内容", "gb18030").expect("encode");
        std::fs::write(&path, bytes).expect("write");
        let loaded = read_text_file_with_encoding(&path, Some("utf-8")).expect("read as utf-8");
        let initial_text = loaded.text.clone();
        let mut app = crate::app::QraftApp::default();
        let indent = default_indent(&app);
        app.editor.tabs.push(tab_for_path(path, loaded, 1, indent));
        app.editor.active = 0;
        app.tool_state("text_editor").input = TextEdit::new(initial_text);

        reopen_with_encoding(&mut app, "gb18030").expect("reopen");
        assert_eq!(app.editor.tabs[0].text, "中文内容");
        assert_eq!(app.editor.tabs[0].encoding, "gb18030");
        assert_eq!(app.editor.tabs[0].saved_encoding, "gb18030");

        app.tool_state("text_editor").input = TextEdit::new("草稿".to_string());
        assert!(reopen_with_encoding(&mut app, "utf-8").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn language_and_encoding_options_are_unique() {
        let mut ids = std::collections::BTreeSet::new();
        for (_, _, options) in LANGUAGE_GROUPS {
            for (id, _, _) in *options {
                assert!(ids.insert(*id), "duplicate language id: {id}");
            }
        }
        assert!(ids.contains("plaintext"));
        let mut encodings = std::collections::BTreeSet::new();
        for (id, _, _) in ENCODING_OPTIONS {
            assert!(encodings.insert(*id), "duplicate encoding id: {id}");
            assert!(is_supported_encoding(id));
        }
    }

    #[test]
    fn list_index_in_picks_nearest_row_center() {
        let rows = [
            (0, [0.0, 100.0, 200.0, 28.0]),
            (1, [0.0, 129.0, 200.0, 28.0]),
            (2, [0.0, 158.0, 200.0, 28.0]),
        ];
        assert_eq!(list_index_in(&rows, 0.0), 0);
        assert_eq!(list_index_in(&rows, 143.0), 1);
        assert_eq!(list_index_in(&rows, 999.0), 2);
        assert_eq!(list_index_in(&[], 50.0), 0);
    }

    #[test]
    fn match_highlight_spans_marks_current_and_caps() {
        let ranges = [(0, 5), (10, 15), (20, 25)];
        let normal = rune::Color::WHITE;
        let active = rune::Color::BLACK;
        let spans = match_highlight_spans(&ranges, Some((10, 15)), normal, active, 2);
        assert_eq!(spans.len(), 2, "cap limits painted matches");
        assert_eq!((spans[0].start, spans[0].end), (0, 5));
        assert_eq!(spans[0].bg, Some(normal));
        assert_eq!((spans[1].start, spans[1].end), (10, 15));
        assert_eq!(spans[1].bg, Some(active), "selection uses the active color");
    }

    #[test]
    fn selection_range_normalizes_direction() {
        let mut edit = rune::TextEdit::new("abcdef");
        edit.anchor = 4;
        edit.focus = 1;
        assert_eq!(selection_range(&edit), Some((1, 4)));
        edit.focus = 4;
        assert_eq!(selection_range(&edit), None);
    }

    #[test]
    fn fold_ranges_follow_indentation_and_skip_closing_line() {
        let json = "{\n  \"outer\": {\n    \"inner\": [1, 2, 3]\n\n  }\n}";
        let ranges = fold_ranges(json);
        assert!(
            ranges.contains(&(0, 4)),
            "外层对象折叠到最后一个更深行: {ranges:?}"
        );
        assert!(
            ranges.contains(&(1, 2)),
            "内层对象折叠到最后一个更深行: {ranges:?}"
        );
        assert!(!ranges.contains(&(2, 3)), "叶子行不应成为折叠候选");
        assert_eq!(fold_ranges("one\ntwo\nthree"), Vec::new());
        assert_eq!(fold_ranges(""), Vec::new());
    }

    #[test]
    fn fold_ranges_count_tabs_as_four_columns() {
        let text = "if x {\n\tif y {\n\t\tz\n\t}\n}";
        let ranges = fold_ranges(text);
        assert_eq!(ranges, vec![(0, 3), (1, 2)]);
    }

    #[test]
    fn fold_header_at_prefers_innermost_block() {
        let ranges = [(0, 4), (1, 2)];
        assert_eq!(fold_header_at(&ranges, 0), Some(0));
        assert_eq!(fold_header_at(&ranges, 1), Some(1));
        assert_eq!(fold_header_at(&ranges, 2), Some(1));
        assert_eq!(fold_header_at(&ranges, 3), Some(0));
        assert_eq!(fold_header_at(&ranges, 5), None);
    }

    #[test]
    fn fold_actions_update_active_tab_state() {
        let mut app = crate::app::QraftApp::default();
        app.editor.tabs.push(EditorTab::untitled(1, 1, app.lang));
        app.editor.active = 0;
        app.tool_state("text_editor").input =
            rune::TextEdit::new("{\n  \"a\": {\n    \"b\": 1\n  }\n}");
        app.tool_state("text_editor").input.focus = 2;

        assert!(fold_at_caret(&mut app, true));
        assert!(app.editor.tabs[0].folded.contains(&1));
        assert!(fold_at_caret(&mut app, false));
        assert!(!app.editor.tabs[0].folded.contains(&1));

        set_all_folds(&mut app, true);
        assert_eq!(app.editor.tabs[0].folded.len(), 2);
        set_all_folds(&mut app, false);
        assert!(app.editor.tabs[0].folded.is_empty());
    }

    #[test]
    fn line_of_offset_counts_newlines() {
        assert_eq!(line_of_offset("a\nb\nc", 0), 0);
        assert_eq!(line_of_offset("a\nb\nc", 2), 1);
        assert_eq!(line_of_offset("a\nb\nc", 4), 2);
        assert_eq!(line_of_offset("a\nb\nc", 99), 2);
    }

    #[test]
    fn reorder_tab_moves_unpinned_after_target_center() {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-reorder-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = std::fs::create_dir_all(&dir);
        crate::prefs::set_test_data_dir(dir.clone());

        let mut app = crate::app::QraftApp::default();
        let lang = app.lang;
        for (id, pinned) in [(1, false), (2, false), (3, false)] {
            let mut tab = EditorTab::untitled(id, id as usize, lang);
            tab.pinned = pinned;
            app.editor.tabs.push(tab);
        }
        app.editor.active = 0;
        reorder_tab(&mut app, 0, 2);
        let ids: Vec<u64> = app.editor.tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(ids, vec![2, 3, 1], "活动标签随拖动跟随");
        assert_eq!(app.editor.tabs[app.editor.active].id, 1);

        // 固定标签保持在最前：把未固定标签拖到固定区前会被稳定分区拉回。
        app.editor.tabs[0].pinned = true;
        reorder_tab(&mut app, 2, 0);
        let ids: Vec<u64> = app.editor.tabs.iter().map(|tab| tab.id).collect();
        assert_eq!(ids, vec![2, 1, 3]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tab_index_in_picks_nearest_center() {
        let rects = [
            (0, [100.0, 0.0, 90.0, 24.0]),
            (1, [200.0, 0.0, 90.0, 24.0]),
            (2, [300.0, 0.0, 90.0, 24.0]),
        ];
        assert_eq!(tab_index_in(&rects, 0.0), 0);
        assert_eq!(tab_index_in(&rects, 200.0), 1);
        assert_eq!(tab_index_in(&rects, 999.0), 2);
        assert_eq!(tab_index_in(&[], 120.0), 0, "空矩形表退回第一个标签");
    }

    #[test]
    fn tab_overflow_appears_from_six_tabs() {
        assert!(!tab_overflow_visible(0));
        assert!(!tab_overflow_visible(5));
        assert!(tab_overflow_visible(6));
        assert!(tab_overflow_visible(12));
    }

    #[test]
    fn word_range_prefers_word_under_caret() {
        let text = "alpha beta gamma";
        assert_eq!(word_range_at(text, 0), 0..5);
        assert_eq!(word_range_at(text, 2), 0..5);
        assert_eq!(
            word_range_at(text, 5),
            0..5,
            "cursor at word end stays in word"
        );
        assert_eq!(word_range_at(text, 6), 6..10);
        assert_eq!(word_range_at(text, 10), 6..10);
    }

    #[test]
    fn word_range_handles_cjk_and_punctuation() {
        assert_eq!(word_range_at("中文测试", 1), 0..12);
        assert_eq!(word_range_at("a, b", 1), 0..1);
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn occurrence_ranges_are_non_overlapping_and_limited() {
        let text = "aa aa aa";
        let ranges = occurrence_ranges(text, "aa", 10);
        assert_eq!(ranges, vec![0..2, 3..5, 6..8]);
        assert_eq!(occurrence_ranges(text, "aa", 2).len(), 2);
        assert_eq!(
            occurrence_ranges(text, "", 10),
            Vec::<std::ops::Range<usize>>::new()
        );
    }

    #[test]
    fn line_block_range_covers_whole_lines() {
        let text = "one\ntwo\nthree";
        assert_eq!(line_block_range(text, 0, 0), 0..4);
        assert_eq!(line_block_range(text, 5, 5), 4..8);
        assert_eq!(line_block_range(text, 9, 9), 8..13);
        assert_eq!(
            line_block_range(text, 0, 4),
            0..4,
            "a selection ending at the next line start stays on the first line"
        );
        assert_eq!(line_block_range("one\n", 4, 4), 4..4);
    }

    #[test]
    fn save_conflict_detects_external_rewrite_only() {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-save-conflict-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("main.rs");
        std::fs::write(&path, "original").expect("write");
        let mut app = crate::app::QraftApp::default();
        let id = app.editor.alloc_id();
        app.editor.tabs.push(EditorTab {
            id,
            path: Some(path.clone()),
            name: "main.rs".to_string(),
            text: "original".to_string(),
            saved: "original".to_string(),
            mtime: Some(std::time::UNIX_EPOCH),
            pinned: false,
            folded: std::collections::BTreeSet::new(),
            encoding: "utf-8".to_string(),
            saved_encoding: "utf-8".to_string(),
            eol: Eol::Lf,
            saved_eol: Eol::Lf,
            indent: IndentSettings::default(),
            language: None,
            markdown_view: EditorMarkdownView::Edit,
            word_wrap: None,
            large: None,
        });
        // 外部改写：内容与上次保存不同 → 冲突。
        std::fs::write(&path, "external").expect("rewrite");
        assert_eq!(save_conflict(&app, 0), Some(path));
        // 仅时间戳变化（内容仍是上次保存的）→ 不算冲突。
        app.editor.tabs[0].saved = "external".to_string();
        assert_eq!(save_conflict(&app, 0), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn move_line_block_swaps_adjacent_lines() {
        let text = "one\ntwo\nthree\n";
        let (range, swapped, cursor) = move_line_block(text, 4, true).unwrap();
        assert_eq!(range, 0..8);
        assert_eq!(swapped, "two\none\n");
        assert_eq!(cursor, 0);

        let (range, swapped, cursor) = move_line_block(text, 4, false).unwrap();
        assert_eq!(range, 4..14);
        assert_eq!(swapped, "three\ntwo\n");
        assert_eq!(cursor, 6);

        assert!(move_line_block(text, 0, true).is_none());
        assert!(move_line_block(text, 14, false).is_none());
    }

    #[test]
    fn move_line_block_keeps_last_line_from_merging() {
        let text = "one\ntwo";
        let (_, swapped, _) = move_line_block(text, 4, true).unwrap();
        assert_eq!(swapped, "two\none");

        let (_, swapped, cursor) = move_line_block(text, 0, false).unwrap();
        assert_eq!(swapped, "two\none");
        assert_eq!(cursor, 4);
    }

    #[test]
    fn toggle_line_comments_adds_and_removes_prefix() {
        let text = "  one\n\n  two\n";
        let (_, added) = toggle_line_comments(text, 0, text.len(), "//").unwrap();
        assert_eq!(added, "  // one\n\n  // two\n");
        let (_, removed) = toggle_line_comments(&added, 0, added.len(), "//").unwrap();
        assert_eq!(removed, "  one\n\n  two\n");
        assert!(toggle_line_comments("   \n", 0, 4, "//").is_none());
    }

    #[test]
    fn comment_tokens_cover_common_languages() {
        assert_eq!(line_comment_token("rust"), Some("//"));
        assert_eq!(line_comment_token("python"), Some("#"));
        assert_eq!(line_comment_token("sql"), Some("--"));
        assert_eq!(line_comment_token("toml"), Some("#"));
        assert_eq!(line_comment_token("markdown"), None);
    }

    #[test]
    fn select_all_occurrences_makes_one_caret_per_match() {
        let mut edit = TextEdit::new("foo bar foo baz foo");
        edit.set_selection(0, 3);
        assert!(select_all_occurrences(&mut edit));
        assert_eq!(edit.carets().len(), 3);
    }

    #[test]
    fn select_all_occurrences_selects_word_first() {
        let mut edit = TextEdit::new("alpha beta alpha");
        edit.set_caret(2);
        assert!(select_all_occurrences(&mut edit));
        assert_eq!(edit.carets().len(), 2);
    }

    #[test]
    fn delete_duplicate_move_and_comment_edit_text() {
        let mut edit = TextEdit::new("one\ntwo\nthree\n");
        edit.set_caret(4);
        assert!(duplicate_line(&mut edit));
        assert_eq!(edit.text, "one\ntwo\ntwo\nthree\n");

        let mut edit = TextEdit::new("one\ntwo\nthree\n");
        edit.set_caret(4);
        assert!(delete_line(&mut edit));
        assert_eq!(edit.text, "one\nthree\n");

        let mut edit = TextEdit::new("one\ntwo\nthree\n");
        edit.set_caret(4);
        assert!(move_line(&mut edit, true));
        assert_eq!(edit.text, "two\none\nthree\n");

        let mut edit = TextEdit::new("fn main() {}\n");
        edit.set_caret(0);
        assert!(toggle_comment(&mut edit, "rust"));
        assert_eq!(edit.text, "// fn main() {}\n");
        assert!(toggle_comment(&mut edit, "rust"));
        assert_eq!(edit.text, "fn main() {}\n");
        assert!(!toggle_comment(&mut edit, "markdown"));
    }

    #[test]
    fn editor_commands_keep_undo_history() {
        let mut edit = TextEdit::new("one\ntwo\n");
        edit.set_caret(0);
        assert!(delete_line(&mut edit));
        assert!(edit.has_history());
    }

    #[test]
    fn naming_case_cycles_like_tauri() {
        assert_eq!(split_words("hello_world"), vec!["hello", "world"]);
        assert_eq!(split_words("helloWorld"), vec!["hello", "World"]);
        assert_eq!(split_words("HTTPServer"), vec!["HTTP", "Server"]);
        assert_eq!(cycle_naming_case("hello_world"), "helloWorld");
        assert_eq!(cycle_naming_case("helloWorld"), "HELLO_WORLD");
        assert_eq!(cycle_naming_case("HELLO_WORLD"), "HelloWorld");
        assert_eq!(cycle_naming_case("HelloWorld"), "hello_world");
        // 不在启用集合内的风格回到循环起点。
        assert_eq!(cycle_naming_case("hello-world"), "hello_world");
        assert_eq!(toggle_case_text("Hello"), "HELLO");
        assert_eq!(toggle_case_text("HELLO"), "hello");
    }

    #[test]
    fn nav_history_back_and_forward() {
        let mut nav = NavHistory::default();
        nav.push(NavEntry {
            tab_id: 1,
            offset: 10,
        });
        nav.push(NavEntry {
            tab_id: 1,
            offset: 100,
        });
        nav.push(NavEntry {
            tab_id: 2,
            offset: 5,
        });
        let current = NavEntry {
            tab_id: 2,
            offset: 50,
        };
        let back = nav.back_where(current.clone(), |_| true).expect("back");
        assert_eq!(
            back,
            NavEntry {
                tab_id: 1,
                offset: 100
            }
        );
        let forward = nav.forward_where(back, |_| true).expect("forward");
        assert_eq!(forward, current);
        // 新位置清空前进栈。
        nav.push(NavEntry {
            tab_id: 3,
            offset: 1,
        });
        assert!(nav.forward_where(current, |_| true).is_none());
    }

    #[test]
    fn nav_history_skips_closed_tabs() {
        let mut nav = NavHistory::default();
        nav.push(NavEntry {
            tab_id: 1,
            offset: 10,
        });
        nav.push(NavEntry {
            tab_id: 2,
            offset: 20,
        });
        nav.push(NavEntry {
            tab_id: 3,
            offset: 30,
        });
        let current = NavEntry {
            tab_id: 3,
            offset: 99,
        };
        // 标签 2 已关闭：后退应跳过它直达标签 1，前进栈仍能回到标签 3。
        let back = nav.back_where(current.clone(), |id| id != 2).expect("back");
        assert_eq!(
            back,
            NavEntry {
                tab_id: 1,
                offset: 10
            }
        );
        let forward = nav.forward_where(back, |id| id != 2).expect("forward");
        assert_eq!(forward, current);
        // 所有条目都失效时返回 None，不误消费快捷键。
        assert!(
            nav.back_where(current, |_| false).is_none(),
            "no open tab should not navigate"
        );
    }

    #[test]
    fn untitled_tab_names_follow_language() {
        assert_eq!(untitled_name(1, crate::i18n::Lang::ZhCn), "未命名 1");
        assert_eq!(untitled_name(2, crate::i18n::Lang::EnUs), "Untitled 2");
    }

    #[test]
    fn draft_text_is_truncated_on_char_boundary() {
        let text = "中".repeat(DRAFT_TEXT_LIMIT + 10);
        let truncated = truncate_chars(&text, DRAFT_TEXT_LIMIT);
        assert_eq!(truncated.chars().count(), DRAFT_TEXT_LIMIT);
        assert!(truncated.chars().all(|ch| ch == '中'));
        let short = "hello";
        assert_eq!(truncate_chars(short, DRAFT_TEXT_LIMIT), short);
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-editor-history-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn save_snapshots_and_history_restore_compare_clear() {
        let _guard = TEST_HISTORY_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = temp_dir("flow");
        crate::prefs::set_test_data_dir(dir.join("data"));
        set_test_history_dir(dir.join("history"));
        let file = dir.join("note.txt");
        std::fs::write(&file, "version one").expect("write");
        let mut app = QraftApp {
            prefs: crate::prefs::Prefs::default(),
            ..QraftApp::default()
        };
        app.open_tool("text_editor");
        app.editor.tabs.clear();
        app.editor.active = 0;
        app.editor.restored = true;
        app.set_file("text_editor", file.clone());
        assert_eq!(app.editor.tabs.len(), 1);
        let tab_id = app.editor.tabs[app.editor.active].id;
        {
            let state = app.tool_state("text_editor");
            assert_eq!(state.input.text, "version one");
            state.input = TextEdit::new("version two");
        }
        write_tab_text(&app, app.editor.active, &file, "version two").expect("save");
        let items = history_store().list_snapshots(&file.to_string_lossy());
        assert_eq!(items.len(), 1);

        open_history(&mut app, tab_id);
        let dialog = app.editor.history.as_ref().expect("history dialog");
        assert_eq!(dialog.items.len(), 1);
        assert!(dialog.selected.is_some());

        restore_history(&mut app);
        assert_eq!(app.editor.tabs.len(), 2);
        assert_eq!(current_text(&app), "version one");
        assert!(app.editor.history.is_none());

        open_history(&mut app, tab_id);
        compare_history(&mut app);
        assert_eq!(app.current_tool, Some("text_compare"));
        let state = app.tools.get("text_compare").expect("compare state");
        let last = state.compare_tabs.last().expect("compare tab");
        assert_eq!(last.original, "version two");
        assert_eq!(last.modified, "version one");
        assert_eq!(
            last.title,
            "note.txt @ ".to_string() + &format_history_time(items[0].saved_at_ms)
        );

        open_history(&mut app, tab_id);
        request_clear_history(&mut app);
        assert!(
            app.editor
                .history
                .as_ref()
                .is_some_and(|dialog| dialog.confirm_clear)
        );
        request_clear_history(&mut app);
        assert_eq!(
            history_store()
                .list_snapshots(&file.to_string_lossy())
                .len(),
            0
        );
        assert!(
            app.editor
                .history
                .as_ref()
                .is_some_and(|dialog| dialog.items.is_empty())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tab_compare_selection_opens_compare_workspace() {
        let _guard = TEST_HISTORY_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = temp_dir("compare");
        crate::prefs::set_test_data_dir(dir.join("data"));
        set_test_history_dir(dir.join("history"));
        let left_file = dir.join("left.txt");
        let right_file = dir.join("right.txt");
        std::fs::write(&left_file, "left line").expect("write");
        std::fs::write(&right_file, "right line").expect("write");
        let mut app = QraftApp {
            prefs: crate::prefs::Prefs::default(),
            ..QraftApp::default()
        };
        app.open_tool("text_editor");
        app.editor.tabs.clear();
        app.editor.active = 0;
        app.editor.restored = true;
        app.set_file("text_editor", left_file);
        app.set_file("text_editor", right_file);
        assert!(app.editor.tabs.len() >= 2);
        let count = app.editor.tabs.len();
        let left_id = app.editor.tabs[count - 2].id;
        let right_id = app.editor.tabs[count - 1].id;
        toggle_compare_selection(&mut app, left_id);
        assert_eq!(app.editor.compare_selection, Some(left_id));
        compare_with_selected(&mut app, right_id);
        assert_eq!(app.current_tool, Some("text_compare"));
        let state = app.tools.get("text_compare").expect("compare state");
        let last = state.compare_tabs.last().expect("compare tab");
        assert_eq!(last.original, "left line");
        assert_eq!(last.modified, "right line");
        assert!(last.title.contains("left.txt"));
        assert!(app.editor.compare_selection.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn goto_line_helper_is_one_based_and_clamps() {
        assert_eq!(line_start_byte("a\nb\nc", 1), Some(0));
        assert_eq!(line_start_byte("a\nb\nc", 2), Some(2));
        assert_eq!(line_start_byte("a\nb\nc", 3), Some(4));
        assert_eq!(line_start_byte("a\nb\nc", 4), None);
        assert_eq!(line_start_byte("a\nb\nc", 0), None);
        assert_eq!(line_count(""), 1);
        assert_eq!(line_count("a\nb\n"), 3);
    }

    #[test]
    fn minimap_buckets_keep_indent_and_width_normalized() {
        let text = "fn main() {\n    let x = 1;\n\n        deep();\n}\n";
        let buckets = minimap_buckets(text, 4);
        assert_eq!(buckets.len(), 4);
        assert!(buckets[0].width > 0.0);
        assert!(buckets[2].width > 0.0);
        assert_eq!(buckets[3], MinimapBucket::default());
        let bigger = minimap_buckets(text, 8);
        assert!(bigger.iter().all(|bucket| {
            (0.0..=0.55).contains(&bucket.indent) && (0.0..=1.0).contains(&bucket.width)
        }));
    }

    #[test]
    fn current_match_index_tracks_caret_and_next_match() {
        let ranges = [(2, 5), (10, 14), (20, 22)];
        assert_eq!(current_match_index(&ranges, 0), Some(0));
        assert_eq!(current_match_index(&ranges, 3), Some(0));
        assert_eq!(current_match_index(&ranges, 5), Some(0));
        assert_eq!(current_match_index(&ranges, 7), Some(1));
        assert_eq!(current_match_index(&ranges, 12), Some(1));
        assert_eq!(current_match_index(&ranges, 22), Some(2));
        assert_eq!(current_match_index(&ranges, 99), Some(2));
        assert_eq!(current_match_index(&[], 0), None);
    }

    #[test]
    fn word_completions_prefix_sort_limit_and_unicode_boundaries() {
        assert_eq!(
            completion_prefix_at("let foo_bar", 11),
            Some((4, "foo_bar"))
        );
        assert_eq!(completion_prefix_at("let foo_bar", 4), None);
        let text = "alphabet alpha\n al";
        assert_eq!(
            word_completions(text, text.len(), 50),
            vec!["alpha", "alphabet"]
        );
        assert_eq!(word_completions("alpha", 1, 50), Vec::<String>::new());
        assert_eq!(word_completions("alpha", 5, 50), Vec::<String>::new());
        assert_eq!(
            word_completions("foo bar foobar foo\nfoobar2", 3, 50),
            vec!["foobar", "foobar2"]
        );
        assert_eq!(
            word_completions("foo bar foobar\nfoo", 18, 1),
            vec!["foobar"]
        );
        let mut prefix_text = "中文 alpha ".to_string();
        prefix_text.push_str("alp");
        assert_eq!(
            word_completions(&prefix_text, prefix_text.len(), 50),
            vec!["alpha"]
        );
    }

    #[test]
    fn completion_accepts_selected_candidate_and_replaces_prefix() {
        let dir = temp_dir("completion");
        crate::prefs::set_test_data_dir(dir.clone());
        let mut app = crate::app::QraftApp {
            prefs: crate::prefs::Prefs::default(),
            ..crate::app::QraftApp::default()
        };
        app.open_tool("text_editor");
        {
            let state = app.tool_state("text_editor");
            let text = "let alphabet = 1;\nlet alpha = 2;\nal";
            state.input = TextEdit::new(text);
            state.input.set_selection(text.len(), text.len());
        }
        assert!(open_completion(&mut app));
        assert_eq!(
            app.editor.completion.items,
            vec!["alpha".to_string(), "alphabet".to_string()]
        );
        assert!(completion_step(&mut app, true));
        assert_eq!(app.editor.completion.selected, 1);
        assert!(accept_completion(&mut app));
        let (text, focus) = {
            let state = app.tool_state("text_editor");
            (state.input.text.clone(), state.input.focus)
        };
        assert!(text.ends_with("\nalphabet"));
        assert_eq!(focus, text.len());
        assert!(!app.editor.completion.open);
        assert_eq!(
            app.editor.active_tab().map(|tab| tab.text.as_str()),
            Some(text.as_str())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hover_info_resolves_keywords_identifiers_literals_and_json_keys() {
        let rust = "fn main() {\n    let alpha = 42;\n    alpha + alpha;\n}\n";
        let fn_offset = rust.find("fn").expect("fn");
        let info = hover_info(rust, fn_offset, Some("rust")).expect("fn info");
        assert_eq!(info.word, "fn");
        assert_eq!(info.category, HoverCategory::Keyword);
        assert_eq!(info.line, 1);
        assert!(info.doc.is_some());

        let alpha = rust.find("alpha").expect("alpha");
        let info = hover_info(rust, alpha + 1, Some("rust")).expect("alpha info");
        assert_eq!(info.word, "alpha");
        assert_eq!(info.category, HoverCategory::Identifier);
        assert_eq!(info.line, 2);
        assert_eq!(info.occurrences, 3);
        assert_eq!((info.span_start, info.span_end), (alpha, alpha + 5));

        let number = rust.find("42").expect("42");
        let info = hover_info(rust, number, Some("rust")).expect("number info");
        assert_eq!(info.word, "42");
        assert_eq!(info.category, HoverCategory::Number);
        assert_eq!(info.line, 2);

        let json = "{\n  \"title\": \"hello world\",\n  \"flag\": true\n}\n";
        let key = json.find("title").expect("title");
        let info = hover_info(json, key, Some("json")).expect("key info");
        assert_eq!(info.word, "title");
        assert_eq!(info.category, HoverCategory::Property);
        assert_eq!(info.line, 2);

        let value = json.find("hello").expect("hello");
        let info = hover_info(json, value, Some("json")).expect("string info");
        assert_eq!(info.category, HoverCategory::String);

        let world = json.find("world").expect("world");
        let info = hover_info(json, world, Some("json")).expect("identifier in string");
        assert_eq!(info.category, HoverCategory::String);
        let space = json.find("hello world").expect("hello world") + "hello".len();
        let info = hover_info(json, space, Some("json")).expect("string_at info");
        assert_eq!(info.word, "\"hello world\"");
        assert_eq!(info.category, HoverCategory::String);

        let flag = json.find("true").expect("true");
        let info = hover_info(json, flag, Some("json")).expect("bool info");
        assert_eq!(info.category, HoverCategory::Keyword);
        assert!(info.doc.is_some());

        let ts = "function greet(name: string) { return name; }";
        let call = ts.find("greet").expect("greet");
        let info = hover_info(ts, call, Some("typescript")).expect("fn ident");
        assert_eq!(info.category, HoverCategory::Function);
        let last_name = ts.rfind("name").expect("last name");
        assert_eq!(
            identifier_at(ts, last_name + 1),
            Some((last_name, last_name + 4, "name"))
        );
        assert!(identifier_at(ts, ts.len() - 1).is_none());
    }

    #[test]
    fn enclosing_scope_tracks_rust_python_and_markdown() {
        let rust = "impl Foo {\n    fn bar(&self) {\n        if self.ok {\n            let x = 1;\n        }\n    }\n}\n";
        let scope = enclosing_scope(rust, 3, Some("rust")).expect("rust scope");
        assert_eq!(scope.line, 1);
        assert_eq!(scope.kind, ScopeKind::Declaration);
        assert!(scope.text.contains("fn bar(&self)"));
        assert_eq!(sticky_scope(rust, 3, Some("rust")).map(|s| s.line), Some(1));
        assert!(sticky_scope(rust, 1, Some("rust")).is_none());
        assert!(enclosing_scope("", 0, Some("rust")).is_none());

        let python = "class Foo:\n    def bar(self):\n        x = 1\n";
        let scope = enclosing_scope(python, 2, Some("python")).expect("python scope");
        assert_eq!(scope.line, 1);
        assert_eq!(scope.text, "def bar(self)");
        assert!(sticky_scope(python, 2, Some("python")).is_some());
        assert!(sticky_scope(python, 1, Some("python")).is_none());

        let markdown = "# Title\n\nintro\n## Section\n\nbody\n```md\n# not heading\n```\n";
        let scope = enclosing_scope(markdown, 2, Some("markdown")).expect("title scope");
        assert_eq!(scope.text, "# Title");
        assert_eq!(scope.kind, ScopeKind::Heading);
        let scope = enclosing_scope(markdown, 5, Some("markdown")).expect("section scope");
        assert_eq!(scope.line, 3);
        assert_eq!(scope.text, "## Section");
        let scope = enclosing_scope(markdown, 8, Some("markdown")).expect("fenced scope");
        assert_eq!(scope.text, "## Section");
        assert_eq!(
            sticky_scope(markdown, 5, Some("markdown")).map(|s| s.line),
            Some(3)
        );
        assert!(sticky_scope(markdown, 0, Some("markdown")).is_none());
    }

    #[test]
    fn derived_cache_tracks_edits_stats_and_language() {
        let mut cache = EditorDerivedCache::default();
        let mut edit = TextEdit::new("fn main() {\n  let x = 1;\n}\n");
        cache.sync(7, &edit, Some("rust"));
        assert_eq!(cache.line_count, 4);
        assert_eq!(cache.char_count, edit.text.chars().count());
        assert!(
            cache
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| !snapshot.symbols.is_empty())
        );
        edit.set_selection(12, 12);
        let stats = cache.editor_stats(&edit);
        assert_eq!(stats.line, 2);
        assert_eq!(stats.column, 1);
        assert_eq!(stats.chars, edit.text.chars().count());
        edit.replace_text_recorded("fn main() {\n  let y = 222;\n}\n");
        cache.sync(7, &edit, Some("rust"));
        assert_eq!(cache.char_count, edit.text.chars().count());
        edit.set_selection(edit.text.len(), edit.text.len());
        let stats = cache.editor_stats(&edit);
        assert_eq!(stats.line, 4);
    }

    #[inline(never)]
    fn legacy_editor_frame(
        text: &str,
        edit: &TextEdit,
        language: Option<&str>,
        top_line: usize,
    ) -> usize {
        let stats = crate::tools::stats(edit);
        let snapshot = crate::logic::lang_service::language_snapshot(text, language);
        let folds = fold_ranges(text);
        let buckets = minimap_buckets(text, MINIMAP_BUCKETS);
        let scope = sticky_scope(text, top_line, language);
        stats.chars
            + snapshot.symbols.len()
            + folds.len()
            + buckets.len()
            + usize::from(scope.is_some())
    }

    #[inline(never)]
    fn cached_editor_frame(cache: &EditorDerivedCache, edit: &TextEdit, top_line: usize) -> usize {
        let stats = cache.editor_stats(edit);
        let symbols = cache.snapshot.as_ref().map_or(0, |s| s.symbols.len());
        let folds = cache.fold_ranges.len();
        let buckets = cache.minimap_buckets.len();
        let scope = cache.sticky(top_line);
        stats.chars + symbols + folds + buckets + usize::from(scope.is_some())
    }

    #[test]
    #[ignore = "microbenchmark; run with --ignored --nocapture"]
    fn editor_derived_probe() {
        use std::fmt::Write as _;
        let mut text = String::with_capacity(20_000 * 32);
        for index in 0..20_000 {
            let _ = writeln!(text, "fn f{index}() {{\n    let x = {index};\n}}");
        }
        text.push('\n');
        let edit = TextEdit::new(text.clone());
        let language = Some("rust");
        let start = std::time::Instant::now();
        let iterations = 5_u32;
        let mut sink = 0_usize;
        for _ in 0..iterations {
            sink += legacy_editor_frame(
                std::hint::black_box(text.as_str()),
                std::hint::black_box(&edit),
                language,
                30_001,
            );
        }
        let legacy = start.elapsed().as_secs_f64() * 1000.0 / f64::from(iterations);
        let mut cache = EditorDerivedCache::default();
        let sync_start = std::time::Instant::now();
        cache.sync(1, &edit, language);
        let sync_ms = sync_start.elapsed().as_secs_f64() * 1000.0;
        let cached_iterations = 10_000_u32;
        let start = std::time::Instant::now();
        for _ in 0..cached_iterations {
            sink += cached_editor_frame(
                std::hint::black_box(&cache),
                std::hint::black_box(&edit),
                std::hint::black_box(30_001),
            );
        }
        let cached_us = start.elapsed().as_secs_f64() * 1_000_000.0 / f64::from(cached_iterations);
        let start = std::time::Instant::now();
        for index in 0..cached_iterations {
            let top = 30_001 + usize::try_from(index % 200).unwrap_or(0);
            let scope = cache.sticky(std::hint::black_box(top));
            sink += usize::from(scope.is_some());
            std::hint::black_box(scope);
        }
        let scroll_us = start.elapsed().as_secs_f64() * 1_000_000.0 / f64::from(cached_iterations);
        eprintln!(
            "editor_derived_probe: lines={} legacy={legacy:.3}ms/frame cached={cached_us:.3}us/frame ratio={:.1}x sync={sync_ms:.2}ms scroll_sticky={scroll_us:.3}us/frame sink={sink}",
            cache.line_count,
            (legacy * 1000.0) / cached_us
        );
        assert!(legacy > cached_us / 1000.0);
    }

    #[test]
    fn scope_table_matches_legacy_for_rust_python_and_markdown() {
        let fixtures: [(&str, Option<&str>); 5] = [
            (
                "impl Foo {\n    fn bar(&self) {\n        if self.ok {\n            let x = 1;\n        }\n    }\n}\n",
                Some("rust"),
            ),
            (
                "fn main() {\n    let s = \"}\";\n    // }\n    let t = `{`;\n}\nfn other() {\n}\n",
                Some("rust"),
            ),
            (
                "class Foo:\n    def bar(self):\n        x = 1\n\n    def baz(self):\n        y = 2\n",
                Some("python"),
            ),
            (
                "# Title\n\nintro\n## Section\n\nbody\n```md\n# not heading\n```\n### Sub\n",
                Some("markdown"),
            ),
            ("plain text\nline two\n", None),
        ];
        for (text, language) in fixtures {
            let edit = TextEdit::new(text);
            let mut cache = EditorDerivedCache::default();
            cache.sync(1, &edit, language);
            let line_count = text.split('\n').count();
            for line in 0..line_count {
                assert_eq!(
                    cache.sticky(line),
                    sticky_scope(text, line, language),
                    "mismatch at line {line} for {language:?}"
                );
            }
        }
    }
}
