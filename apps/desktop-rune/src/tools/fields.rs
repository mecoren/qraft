//! 工具配置栏声明（数据驱动）。
//!
//! 每行一个字段，渲染层不写工具分支；值与 `ToolState::values` 一一对应。
//! 二选一语义（方向/模式）用分段控件；算法/格式/数值档位用下拉。

use crate::tools::ToolState;

/// 一个下拉/分段选项。
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub value: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
}

const fn choice(value: &'static str, zh: &'static str, en: &'static str) -> Choice {
    Choice { value, zh, en }
}

/// 字段默认值。
#[derive(Clone, Copy, Debug)]
pub enum FieldDefault {
    Bool(bool),
    Text(&'static str),
    Number(f64),
}

/// 字段类型。
#[derive(Clone, Copy, Debug)]
pub enum FieldKind {
    /// 分段控件（2–4 个互斥方向/模式）。
    Segmented(&'static [Choice]),
    /// 开关。
    Toggle,
    /// 下拉（算法/格式/档位）。
    Select(&'static [Choice]),
    /// 下拉，选项随其他字段取值变化（如 Base64 编码/解码的模式表）。
    SelectDynamic(fn(&ToolState) -> &'static [Choice]),
    /// 复合行：共用左侧 caption，右侧按顺序平铺子控件（开关带小标签）。
    Group(&'static [FieldSpec]),
    /// 单行文本。
    Text {
        placeholder_zh: &'static str,
        placeholder_en: &'static str,
        width: f32,
    },
    /// 密钥输入（遮罩）。
    Secret {
        placeholder_zh: &'static str,
        placeholder_en: &'static str,
        width: f32,
    },
    /// 数值输入（校验范围）。
    Number { min: f64, max: f64, step: f64 },
}

/// 一行配置。
#[derive(Clone, Copy, Debug)]
pub struct FieldSpec {
    pub key: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
    pub hint_zh: Option<&'static str>,
    pub hint_en: Option<&'static str>,
    pub kind: FieldKind,
    pub default: FieldDefault,
    /// 条件可见：返回 false 时该行（或复合行内的子控件）不渲染。
    pub visible_when: Option<fn(&ToolState) -> bool>,
}

const fn field(
    key: &'static str,
    zh: &'static str,
    en: &'static str,
    kind: FieldKind,
    default: FieldDefault,
) -> FieldSpec {
    FieldSpec {
        key,
        zh,
        en,
        hint_zh: None,
        hint_en: None,
        kind,
        default,
        visible_when: None,
    }
}

/// 带条件可见的字段（链式写法，保持声明表紧凑）。
const fn when(mut spec: FieldSpec, condition: fn(&ToolState) -> bool) -> FieldSpec {
    spec.visible_when = Some(condition);
    spec
}

/// 条件可见字段是否显示（配置卡按此过滤行）。
pub fn shown(spec: &FieldSpec, state: &ToolState) -> bool {
    spec.visible_when.is_none_or(|condition| condition(state))
}

/// 复合行里实际可见的子字段。
pub fn visible_children<'a>(spec: &'a FieldSpec, state: &'a ToolState) -> Vec<&'a FieldSpec> {
    let FieldKind::Group(children) = spec.kind else {
        return vec![spec];
    };
    children
        .iter()
        .filter(|child| shown(child, state))
        .collect()
}

/// 字段树扁平化（含复合行子字段），用于初始化控件状态。
pub fn flat_fields(specs: &[FieldSpec]) -> Vec<FieldSpec> {
    let mut flat = Vec::new();
    for spec in specs {
        flat.push(*spec);
        if let FieldKind::Group(children) = spec.kind {
            flat.extend_from_slice(children);
        }
    }
    flat
}

// ---------------------------------------------------------------------------
// 共享选项
// ---------------------------------------------------------------------------

const DIRECTION: &[Choice] = &[
    choice("encode", "编码", "Encode"),
    choice("decode", "解码", "Decode"),
];

const INDENT: &[Choice] = &[
    choice("2", "2 空格", "2 spaces"),
    choice("4", "4 空格", "4 spaces"),
    choice("tab", "Tab", "Tab"),
];

/// YAML 缩进（第三档是压缩而非 Tab，与 Tauri `yaml_formatter` 一致）。
const YAML_INDENTS: &[Choice] = &[
    choice("2", "2 空格", "2 spaces"),
    choice("4", "4 空格", "4 spaces"),
    choice("minify", "压缩", "Minify"),
];

/// TOML 缩进（与 Tauri `toml_formatter` 的 2/4 空格一致）。
const TOML_INDENTS: &[Choice] = &[
    choice("2", "2 空格", "2 spaces"),
    choice("4", "4 空格", "4 spaces"),
];

const HASH_ENCODINGS: &[Choice] = &[
    choice("hex", "Hex", "Hex"),
    choice("base64", "Base64", "Base64"),
];

/// HMAC 算法（与 Tauri `hmac-utils.ts` 一致；不再提供未实现的 MD5/BLAKE3）。
const HMAC_ALGOS: &[Choice] = &[
    choice("sha1", "SHA-1", "SHA-1"),
    choice("sha224", "SHA-224", "SHA-224"),
    choice("sha256", "SHA-256", "SHA-256"),
    choice("sha384", "SHA-384", "SHA-384"),
    choice("sha512", "SHA-512", "SHA-512"),
];

/// HMAC 输出编码（Tauri 支持 base64url）。
const HMAC_ENCODINGS: &[Choice] = &[
    choice("hex", "Hex", "Hex"),
    choice("base64", "Base64", "Base64"),
    choice("base64url", "Base64 URL", "Base64 URL"),
];

/// SQL 关键字大小写（保留 / 大写 / 小写）。
const KEYWORD_CASES: &[Choice] = &[
    choice("upper", "大写", "Uppercase"),
    choice("lower", "小写", "Lowercase"),
    choice("preserve", "保留原样", "Preserve"),
];

/// 重复检测：按整行或行内子串比较。
const DUP_MODES: &[Choice] = &[
    choice("line", "按行", "By line"),
    choice("substring", "按子串", "By substring"),
];

/// 去重策略（保留首次 / 保留最后 / 全部删除）。
const DUP_STRATEGIES: &[Choice] = &[
    choice("keep_first", "保留首次", "Keep first"),
    choice("keep_last", "保留最后", "Keep last"),
    choice("remove_all", "全部删除", "Remove all"),
];

fn dup_substring(state: &ToolState) -> bool {
    state.str_value("mode") == "substring"
}

/// 位宽档位（0 = 不限）。
const BIT_WIDTHS: &[Choice] = &[
    choice("0", "不限", "None"),
    choice("8", "8 bit", "8 bit"),
    choice("16", "16 bit", "16 bit"),
    choice("32", "32 bit", "32 bit"),
    choice("64", "64 bit", "64 bit"),
];

/// 目标进制：常用档位 + 全部进制。
const BASE_TARGETS: &[Choice] = &[
    choice("2", "2", "2"),
    choice("8", "8", "8"),
    choice("10", "10", "10"),
    choice("16", "16", "16"),
    choice("36", "36", "36"),
    choice("all", "全部 2–36", "All 2–36"),
];

const HASH_SOURCES: &[Choice] = &[
    choice("text", "文本", "Text"),
    choice("file", "文件", "File"),
];

const DELIMITERS: &[Choice] = &[
    choice(",", "逗号 (,)", "Comma (,)"),
    choice(";", "分号 (;)", "Semicolon (;)"),
    choice("\t", "制表符", "Tab"),
    choice("|", "竖线 (|)", "Pipe (|)"),
];

const SQL_DIALECTS: &[Choice] = &[
    choice("sql", "Standard SQL", "Standard SQL"),
    choice("mysql", "MySQL", "MySQL"),
    choice("postgresql", "PostgreSQL", "PostgreSQL"),
    choice("sqlite", "SQLite", "SQLite"),
    choice("mariadb", "MariaDB", "MariaDB"),
    choice("tsql", "SQL Server (T-SQL)", "SQL Server (T-SQL)"),
    choice("plsql", "Oracle (PL/SQL)", "Oracle (PL/SQL)"),
    choice("bigquery", "BigQuery", "BigQuery"),
    choice("db2", "DB2", "DB2"),
    choice("hive", "Hive", "Hive"),
    choice("singlestore", "SingleStoreDB", "SingleStoreDB"),
    choice("trino", "Trino", "Trino"),
];

const HTML_MODES: &[Choice] = &[
    choice("minimal", "最小实体", "Minimal"),
    choice("non-ascii", "含非 ASCII", "Non-ASCII"),
    choice("all", "全部字符", "All characters"),
];

/// Base64 编码方向：文本类 5 种 + 文件类 5 种（与 Tauri `ENCODE_MODES` 一致）。
const BASE64_ENCODE_MODES: &[Choice] = &[
    choice("text", "Text", "Text"),
    choice("url", "URL", "URL"),
    choice("css", "CSS", "CSS"),
    choice("html", "HTML", "HTML"),
    choice("hex", "Hex", "Hex"),
    choice("file", "文件", "File"),
    choice("image", "图片", "Image"),
    choice("audio", "音频", "Audio"),
    choice("video", "视频", "Video"),
    choice("pdf", "PDF", "PDF"),
];

/// Base64 解码方向：文本类 4 种 + 二进制类 5 种（与 Tauri `DECODE_MODES` 一致）。
const BASE64_DECODE_MODES: &[Choice] = &[
    choice("text", "Text", "Text"),
    choice("ascii", "ASCII", "ASCII"),
    choice("hex", "Hex", "Hex"),
    choice("basic_auth", "Basic Auth", "Basic Auth"),
    choice("file", "文件", "File"),
    choice("image", "图片", "Image"),
    choice("audio", "音频", "Audio"),
    choice("video", "视频", "Video"),
    choice("pdf", "PDF", "PDF"),
];

fn base64_modes(state: &ToolState) -> &'static [Choice] {
    if state.str_value("direction") == "decode" {
        BASE64_DECODE_MODES
    } else {
        BASE64_ENCODE_MODES
    }
}

fn base64_file_mode(state: &ToolState) -> bool {
    matches!(
        state.str_value("mode"),
        "file" | "image" | "audio" | "video" | "pdf"
    )
}

fn base64_show_url_safe(state: &ToolState) -> bool {
    !base64_file_mode(state)
}

fn base64_show_hex_case(state: &ToolState) -> bool {
    state.str_value("direction") == "decode" && state.str_value("mode") == "hex"
}

fn base64_show_data_url(state: &ToolState) -> bool {
    state.str_value("direction") == "encode" && base64_file_mode(state)
}

fn base64_show_strict(state: &ToolState) -> bool {
    state.str_value("direction") == "decode" && !base64_file_mode(state)
}

/// Base64「模式」复合行：开关与下拉同一行（与 GPUI/Tauri 布局一致）。
const BASE64_MODE_ROW: &[FieldSpec] = &[
    when(
        field(
            "url_safe",
            "URL 安全",
            "URL-safe",
            FieldKind::Toggle,
            FieldDefault::Bool(false),
        ),
        base64_show_url_safe,
    ),
    when(
        field(
            "hex_case_upper",
            "十六进制大写",
            "Uppercase hex",
            FieldKind::Toggle,
            FieldDefault::Bool(false),
        ),
        base64_show_hex_case,
    ),
    when(
        field(
            "data_url_prefix",
            "Data URL",
            "Data URL",
            FieldKind::Toggle,
            FieldDefault::Bool(false),
        ),
        base64_show_data_url,
    ),
    when(
        field(
            "strict",
            "严格模式",
            "Strict",
            FieldKind::Toggle,
            FieldDefault::Bool(false),
        ),
        base64_show_strict,
    ),
    field(
        "mode",
        "模式",
        "Mode",
        FieldKind::SelectDynamic(base64_modes),
        FieldDefault::Text("text"),
    ),
];

const GZIP_DIRECTION: &[Choice] = &[
    choice("compress", "压缩", "Compress"),
    choice("decompress", "解压", "Decompress"),
];

const QR_MODES: &[Choice] = &[
    choice("generate", "生成", "Generate"),
    choice("scan", "读取", "Scan"),
];

fn qr_generate(state: &ToolState) -> bool {
    state.str_value("mode") != "scan"
}

fn otp_totp(state: &ToolState) -> bool {
    state.str_value("mode") != "hotp"
}

fn otp_hotp(state: &ToolState) -> bool {
    state.str_value("mode") == "hotp"
}

fn otp_verify(state: &ToolState) -> bool {
    state.bool_value("verify")
}

fn basic_auth_encode(state: &ToolState) -> bool {
    state.str_value("direction") != "decode"
}

fn basic_auth_decode(state: &ToolState) -> bool {
    state.str_value("direction") == "decode"
}

const GZIP_LEVELS: &[Choice] = &[
    choice("1", "1（最快）", "1 (fastest)"),
    choice("6", "6（默认）", "6 (default)"),
    choice("9", "9（最小）", "9 (smallest)"),
];

const LOREM_KINDS: &[Choice] = &[
    choice("words", "词", "Words"),
    choice("sentences", "句", "Sentences"),
    choice("paragraphs", "段", "Paragraphs"),
];

const QR_EC: &[Choice] = &[
    choice("L", "L（7%）", "L (7%)"),
    choice("M", "M（15%）", "M (15%)"),
    choice("Q", "Q（25%）", "Q (25%)"),
    choice("H", "H（30%）", "H (30%)"),
];

const UUID_VERSIONS: &[Choice] = &[choice("v4", "v4", "v4"), choice("v7", "v7", "v7")];

const OTP_MODES: &[Choice] = &[
    choice("totp", "TOTP", "TOTP"),
    choice("hotp", "HOTP", "HOTP"),
];

const AES_DIRECTION: &[Choice] = &[
    choice("encrypt", "加密", "Encrypt"),
    choice("decrypt", "解密", "Decrypt"),
];

const AES_KEY_MODES: &[Choice] = &[
    choice("password", "口令", "Password"),
    choice("raw", "原始密钥", "Raw key"),
];

const COLOR_BLINDNESS: &[Choice] = &[
    choice("protanopia", "红色盲", "Protanopia"),
    choice("deuteranopia", "绿色盲", "Deuteranopia"),
    choice("tritanopia", "蓝色盲", "Tritanopia"),
    choice("achromatopsia", "全色盲", "Achromatopsia"),
];

const IMAGE_FORMATS: &[Choice] = &[
    choice("png", "PNG", "PNG"),
    choice("jpeg", "JPEG", "JPEG"),
    choice("webp", "WebP", "WebP"),
    choice("bmp", "BMP", "BMP"),
];

const PNG_LEVELS: &[Choice] = &[
    choice("1", "1（快）", "1 (fast)"),
    choice("2", "2", "2"),
    choice("3", "3", "3"),
    choice("4", "4", "4"),
    choice("5", "5", "5"),
    choice("6", "6（最小）", "6 (smallest)"),
];

const PNG_MODES: &[Choice] = &[
    choice("lossless", "无损", "Lossless"),
    choice("lossy", "有损", "Lossy"),
];

const LIST_MODES: &[Choice] = &[
    choice("intersection", "交集", "Intersection"),
    choice("union", "并集", "Union"),
    choice("only_a", "仅 A", "Only A"),
    choice("only_b", "仅 B", "Only B"),
];

const FOLDER_MODES: &[Choice] = &[
    choice("all", "全部", "All"),
    choice("code", "代码", "Code"),
    choice("data", "数据", "Data"),
];

const ANALYZER_MODES: &[Choice] = &[
    choice("scan", "目录统计", "Scan"),
    choice("search", "内容搜索", "Search"),
    choice("file", "单文件", "File"),
];

const JSON_CSV_DIRECTIONS: &[Choice] = &[
    choice("json_to_csv", "JSON → CSV", "JSON → CSV"),
    choice("csv_to_json", "CSV → JSON", "CSV → JSON"),
];

const JSON_TABLE_FORMATS: &[Choice] = &[
    choice("markdown", "Markdown 表格", "Markdown table"),
    choice("csv", "CSV", "CSV"),
    choice("tsv", "TSV", "TSV"),
];

const JSON_TABLE_SORT_ORDERS: &[Choice] = &[
    choice("asc", "升序", "Ascending"),
    choice("desc", "降序", "Descending"),
];

const TIMESTAMP_DIRECTIONS: &[Choice] = &[
    choice("to_date", "时间戳 → 日期", "Timestamp → Date"),
    choice("to_ts", "日期 → 时间戳", "Date → Timestamp"),
];

const TIMESTAMP_UNITS: &[Choice] = &[
    choice("s", "秒", "Seconds"),
    choice("ms", "毫秒", "Milliseconds"),
    choice("us", "微秒", "Microseconds"),
];

const REGEX_MODES: &[Choice] = &[
    choice("match", "匹配", "Match"),
    choice("replace", "替换", "Replace"),
    choice("explain", "解释", "Explain"),
    choice("tests", "单测", "Tests"),
    choice("debug", "调试器", "Debugger"),
    choice("reference", "快速参考", "Quick reference"),
];

const REGEX_CODEGEN: &[Choice] = &[
    choice("none", "不生成", "None"),
    choice("rust", "Rust", "Rust"),
    choice("javascript", "JavaScript", "JavaScript"),
    choice("python", "Python", "Python"),
    choice("java", "Java", "Java"),
    choice("csharp", "C#", "C#"),
    choice("go", "Go", "Go"),
];

const JSON_VIEWS: &[Choice] = &[
    choice("text", "文本", "Text"),
    choice("tree", "树形", "Tree"),
];

/// JSON 转换为目标数据格式（与 Tauri `CONVERT_MENU_GROUPS` / GPUI `json_formats` 同组目标）。
const JSON_TARGETS: &[Choice] = &[
    choice("none", "不转换", "None"),
    choice("yaml", "YAML", "YAML"),
    choice("xml", "XML", "XML"),
    choice("toml", "TOML", "TOML"),
    choice("json5", "JSON5", "JSON5"),
    choice("properties", "Properties", "Properties"),
    choice("url", "URL 参数", "URL params"),
    choice("csv", "CSV", "CSV"),
];

/// 键排序档位（与 Tauri `SORT_MENU_GROUPS` 的 12 种模式一致；`none` 保持原键序）。
const JSON_SORTS: &[Choice] = &[
    choice("none", "保持原序", "Keep order"),
    choice("alpha_asc", "A→Z（区分大小写）", "A→Z (case-sensitive)"),
    choice("alpha_desc", "Z→A（区分大小写）", "Z→A (case-sensitive)"),
    choice(
        "alpha_insensitive_asc",
        "A→Z（忽略大小写）",
        "A→Z (ignore case)",
    ),
    choice(
        "alpha_insensitive_desc",
        "Z→A（忽略大小写）",
        "Z→A (ignore case)",
    ),
    choice("natural_asc", "自然升序（数字按值）", "Natural ascending"),
    choice("natural_desc", "自然降序（数字按值）", "Natural descending"),
    choice("length_asc", "长度升序", "Length ascending"),
    choice("length_desc", "长度降序", "Length descending"),
    choice("hex_asc", "十六进制升序", "Hex ascending"),
    choice("hex_desc", "十六进制降序", "Hex descending"),
    choice("reverse", "反转原序", "Reverse order"),
    choice("random", "随机顺序", "Random order"),
];

const JSON_QUERY_ENGINES: &[Choice] = &[
    choice("jsonpath", "JSONPath", "JSONPath"),
    choice("jmespath", "JMESPath", "JMESPath"),
];

/// 文本处理工具的提取预设（与 Tauri `EXTRACT_PRESETS` 一致）。
pub const EXTRACT_PRESETS: &[Choice] = &[
    choice("url", "URL", "URLs"),
    choice("email", "邮箱", "Emails"),
    choice("ip", "IP 地址", "IP addresses"),
    choice("date", "日期", "Dates"),
    choice("quoted", "引号内文本", "Quoted text"),
];

/// JSON → 实体类目标语言（与 Tauri `JsonFormatter` 的「转换为」一致）。
const ENTITY_LANGUAGES: &[Choice] = &[
    choice("none", "不生成", "None"),
    choice("typescript", "TypeScript", "TypeScript"),
    choice("java", "Java", "Java"),
    choice("go", "Go", "Go"),
    choice("rust", "Rust", "Rust"),
    choice("python", "Python", "Python"),
    choice("csharp", "C#", "C#"),
];

const CSS_COLOR_FORMATS: &[Choice] = &[
    choice("auto", "自动识别", "Auto detect"),
    choice("hex", "HEX", "HEX"),
    choice("rgb", "RGB", "RGB"),
    choice("hsl", "HSL", "HSL"),
    choice("hsv", "HSV", "HSV"),
    choice("cmyk", "CMYK", "CMYK"),
    choice("name", "颜色名", "Named color"),
];

// ---------------------------------------------------------------------------
// 工具字段
// ---------------------------------------------------------------------------

/// 文件类工具的输入选择器。
#[derive(Clone, Copy, Debug)]
pub struct FilePicker {
    pub zh: &'static str,
    pub en: &'static str,
    pub extensions: &'static [&'static str],
    pub folder: bool,
}

/// 返回该工具需要的文件/文件夹选择器。
pub fn file_picker(id: &str) -> Option<FilePicker> {
    match id {
        "base64_codec" | "hash_calculator" => Some(FilePicker {
            zh: "选择任意文件",
            en: "Choose any file",
            extensions: &[],
            folder: false,
        }),
        "gzip_codec" => Some(FilePicker {
            zh: "选择文件",
            en: "Choose a file",
            extensions: &["gz", "txt", "log", "json", "csv", "bin"],
            folder: false,
        }),
        "certificate_decoder" => Some(FilePicker {
            zh: "选择证书文件",
            en: "Choose a certificate",
            extensions: &["pem", "crt", "cer", "der"],
            folder: false,
        }),
        "public_key_decoder" => Some(FilePicker {
            zh: "选择公钥文件",
            en: "Choose a public key",
            extensions: &["pem", "pub", "der"],
            folder: false,
        }),
        "image_converter" | "png_compressor" | "image_metadata" | "color_blindness_simulator" => {
            Some(FilePicker {
                zh: "选择图片",
                en: "Choose an image",
                extensions: &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
                folder: false,
            })
        }
        "qrcode_tool" => Some(FilePicker {
            zh: "选择二维码图片",
            en: "Choose a QR image",
            extensions: &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"],
            folder: false,
        }),
        "pdf_editor" => Some(FilePicker {
            zh: "选择 PDF 文件",
            en: "Choose a PDF",
            extensions: &["pdf"],
            folder: false,
        }),
        "office_editor" => Some(FilePicker {
            zh: "选择 Office 文档",
            en: "Choose an Office document",
            extensions: &[
                "docx", "docm", "xlsx", "xlsm", "xlsb", "ods", "pptx", "pptm", "doc", "xls", "ppt",
            ],
            folder: false,
        }),
        "markdown_editor" => Some(FilePicker {
            zh: "选择 Markdown 文件",
            en: "Choose a Markdown file",
            extensions: &["md", "markdown"],
            folder: false,
        }),
        "video_to_gif" => Some(FilePicker {
            zh: "选择视频",
            en: "Choose a video",
            extensions: &["mp4", "mov", "webm", "avi", "mkv", "wmv"],
            folder: false,
        }),
        "folder_analyzer" => Some(FilePicker {
            zh: "选择文件夹",
            en: "Choose a folder",
            extensions: &[],
            folder: true,
        }),
        "text_editor" => Some(FilePicker {
            zh: "打开文本文件",
            en: "Open a text file",
            extensions: &[
                "txt", "md", "json", "yaml", "yml", "toml", "xml", "csv", "log", "rs", "ts", "tsx",
                "js", "css", "html",
            ],
            folder: false,
        }),
        _ => None,
    }
}

/// 按工具 id 返回配置字段；无配置的工具返回空表。
pub fn fields(id: &str) -> Vec<FieldSpec> {
    match id {
        "base64_codec" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(DIRECTION),
                FieldDefault::Text("encode"),
            ),
            FieldSpec {
                hint_zh: Some("不同模式的输入区与可用选项随之变化"),
                hint_en: Some("Input shape and available options follow the mode"),
                ..field(
                    "mode_row",
                    "模式",
                    "Mode",
                    FieldKind::Group(BASE64_MODE_ROW),
                    FieldDefault::Text(""),
                )
            },
        ],
        "gzip_codec" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(GZIP_DIRECTION),
                FieldDefault::Text("compress"),
            ),
            field(
                "level",
                "压缩级别",
                "Level",
                FieldKind::Select(GZIP_LEVELS),
                FieldDefault::Text("6"),
            ),
        ],
        "html_codec" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(DIRECTION),
                FieldDefault::Text("encode"),
            ),
            field(
                "mode",
                "转义范围",
                "Escaping",
                FieldKind::Select(HTML_MODES),
                FieldDefault::Text("minimal"),
            ),
        ],
        "basic_auth_generator" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(DIRECTION),
                FieldDefault::Text("encode"),
            ),
            when(
                field(
                    "username",
                    "用户名",
                    "Username",
                    FieldKind::Text {
                        placeholder_zh: "用户名",
                        placeholder_en: "Username",
                        width: 220.0,
                    },
                    FieldDefault::Text(""),
                ),
                basic_auth_encode,
            ),
            when(
                field(
                    "password",
                    "密码",
                    "Password",
                    FieldKind::Secret {
                        placeholder_zh: "密码",
                        placeholder_en: "Password",
                        width: 220.0,
                    },
                    FieldDefault::Text(""),
                ),
                basic_auth_encode,
            ),
            when(
                field(
                    "encoded",
                    "Authorization",
                    "Authorization",
                    FieldKind::Text {
                        placeholder_zh: "粘贴 Basic ... 或裸 Base64",
                        placeholder_en: "Paste Basic ... or raw Base64",
                        width: 360.0,
                    },
                    FieldDefault::Text(""),
                ),
                basic_auth_decode,
            ),
        ],
        "regex_tester" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Select(REGEX_MODES),
                FieldDefault::Text("match"),
            ),
            when(
                field(
                    "pattern",
                    "表达式",
                    "Pattern",
                    FieldKind::Text {
                        placeholder_zh: "输入正则表达式",
                        placeholder_en: "Enter a regular expression",
                        width: 240.0,
                    },
                    FieldDefault::Text(""),
                ),
                |state| state.str_value("mode") != "reference",
            ),
            when(
                field(
                    "replacement",
                    "替换为",
                    "Replace with",
                    FieldKind::Text {
                        placeholder_zh: "支持 $1 / $name",
                        placeholder_en: "Supports $1 / $name",
                        width: 240.0,
                    },
                    FieldDefault::Text(""),
                ),
                |state| state.str_value("mode") == "replace",
            ),
            when(
                field(
                    "codegen",
                    "生成代码",
                    "Code snippet",
                    FieldKind::Select(REGEX_CODEGEN),
                    FieldDefault::Text("none"),
                ),
                |state| state.str_value("mode") == "match",
            ),
            field(
                "ignore_case",
                "忽略大小写",
                "Ignore case",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "multiline",
                "多行",
                "Multiline",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "dotall",
                "点匹配换行",
                "Dot matches newline",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "extended",
                "忽略空白",
                "Ignore whitespace",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "swap_greed",
                "反转贪婪",
                "Swap greed",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "crlf",
                "CRLF 行结束符",
                "CRLF line endings",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "xml_xsd_tester" => vec![],
        "json_formatter" => vec![
            field(
                "view",
                "视图",
                "View",
                FieldKind::Segmented(JSON_VIEWS),
                FieldDefault::Text("text"),
            ),
            field(
                "indent",
                "缩进",
                "Indent",
                FieldKind::Select(INDENT),
                FieldDefault::Text("2"),
            ),
            field(
                "sort",
                "键排序",
                "Key sort",
                FieldKind::Select(JSON_SORTS),
                FieldDefault::Text("none"),
            ),
            field(
                "minify",
                "压缩",
                "Minify",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "entity",
                "生成实体",
                "Entity",
                FieldKind::Select(ENTITY_LANGUAGES),
                FieldDefault::Text("none"),
            ),
            field(
                "target",
                "转换为格式",
                "Convert to",
                FieldKind::Select(JSON_TARGETS),
                FieldDefault::Text("none"),
            ),
            field(
                "engine",
                "查询引擎",
                "Query engine",
                FieldKind::Segmented(JSON_QUERY_ENGINES),
                FieldDefault::Text("jsonpath"),
            ),
            field(
                "jsonpath",
                "查询表达式",
                "Query",
                FieldKind::Text {
                    placeholder_zh: "$.items[*].name",
                    placeholder_en: "$.items[*].name",
                    width: 260.0,
                },
                FieldDefault::Text(""),
            ),
        ],
        "json_minifier" => vec![
            field(
                "find",
                "查找",
                "Find",
                FieldKind::Text {
                    placeholder_zh: "查找文本",
                    placeholder_en: "Find text",
                    width: 170.0,
                },
                FieldDefault::Text(""),
            ),
            field(
                "replace",
                "替换为",
                "Replace",
                FieldKind::Text {
                    placeholder_zh: "替换文本（支持 $1）",
                    placeholder_en: "Replacement ($1 groups)",
                    width: 170.0,
                },
                FieldDefault::Text(""),
            ),
            field(
                "regex",
                "正则",
                "Regex",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "case_sensitive",
                "区分大小写",
                "Case sensitive",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "extract",
                "提取",
                "Extract",
                FieldKind::Select(EXTRACT_PRESETS),
                FieldDefault::Text("url"),
            ),
            field(
                "keyword",
                "关键字",
                "Keyword",
                FieldKind::Text {
                    placeholder_zh: "删除包含关键字的行",
                    placeholder_en: "Remove lines containing",
                    width: 150.0,
                },
                FieldDefault::Text(""),
            ),
            field(
                "prefix",
                "前缀",
                "Prefix",
                FieldKind::Text {
                    placeholder_zh: "行前缀",
                    placeholder_en: "Line prefix",
                    width: 110.0,
                },
                FieldDefault::Text(""),
            ),
        ],
        "sql_formatter" => vec![
            field(
                "dialect",
                "方言",
                "Dialect",
                FieldKind::Select(SQL_DIALECTS),
                FieldDefault::Text("sql"),
            ),
            field(
                "indent",
                "缩进",
                "Indent",
                FieldKind::Select(INDENT),
                FieldDefault::Text("2"),
            ),
            field(
                "case",
                "关键字大小写",
                "Keyword case",
                FieldKind::Select(KEYWORD_CASES),
                FieldDefault::Text("upper"),
            ),
            field(
                "minify",
                "压缩",
                "Minify",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "xml_formatter" => vec![
            field(
                "indent",
                "缩进",
                "Indent",
                FieldKind::Select(INDENT),
                FieldDefault::Text("2"),
            ),
            field(
                "attributes",
                "属性换行",
                "Attributes on new lines",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "minify",
                "压缩",
                "Minify",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "yaml_formatter" => vec![
            field(
                "indent",
                "缩进",
                "Indent",
                FieldKind::Select(YAML_INDENTS),
                FieldDefault::Text("2"),
            ),
            field(
                "sort_keys",
                "键排序",
                "Sort keys",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "split_documents",
                "拆分多文档",
                "Split documents",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "toml_formatter" => vec![
            field(
                "indent",
                "缩进",
                "Indent",
                FieldKind::Select(TOML_INDENTS),
                FieldDefault::Text("2"),
            ),
            field(
                "align_entries",
                "对齐等号",
                "Align entries",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "reorder_keys",
                "重排键",
                "Reorder keys",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "hash_calculator" => vec![
            field(
                "source",
                "来源",
                "Source",
                FieldKind::Segmented(HASH_SOURCES),
                FieldDefault::Text("text"),
            ),
            field(
                "encoding",
                "输出编码",
                "Encoding",
                FieldKind::Select(HASH_ENCODINGS),
                FieldDefault::Text("hex"),
            ),
            field(
                "uppercase",
                "大写",
                "Uppercase",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "lorem_ipsum" => vec![
            field(
                "kind",
                "类型",
                "Kind",
                FieldKind::Segmented(LOREM_KINDS),
                FieldDefault::Text("paragraphs"),
            ),
            field(
                "count",
                "数量",
                "Count",
                FieldKind::Number {
                    min: 1.0,
                    max: 100.0,
                    step: 1.0,
                },
                FieldDefault::Number(1.0),
            ),
            field(
                "start_lorem",
                "以 Lorem 开头",
                "Start with Lorem",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
        ],
        "password_generator" => vec![
            field(
                "length",
                "长度",
                "Length",
                FieldKind::Number {
                    min: 4.0,
                    max: 128.0,
                    step: 1.0,
                },
                FieldDefault::Number(16.0),
            ),
            field(
                "count",
                "数量",
                "Count",
                FieldKind::Number {
                    min: 1.0,
                    max: 1000.0,
                    step: 1.0,
                },
                FieldDefault::Number(1.0),
            ),
            field(
                "lowercase",
                "小写字母",
                "Lowercase",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "symbols",
                "符号",
                "Symbols",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "digits",
                "数字",
                "Digits",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "uppercase",
                "大写字母",
                "Uppercase",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "exclude_ambiguous",
                "排除易混淆字符",
                "Exclude ambiguous",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "qrcode_tool" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(QR_MODES),
                FieldDefault::Text("scan"),
            ),
            when(
                field(
                    "ec",
                    "纠错级别",
                    "Error correction",
                    FieldKind::Select(QR_EC),
                    FieldDefault::Text("M"),
                ),
                qr_generate,
            ),
            when(
                field(
                    "size",
                    "尺寸 (px)",
                    "Size (px)",
                    FieldKind::Number {
                        min: 64.0,
                        max: 1024.0,
                        step: 8.0,
                    },
                    FieldDefault::Number(256.0),
                ),
                qr_generate,
            ),
            when(
                field(
                    "margin",
                    "边距",
                    "Margin",
                    FieldKind::Number {
                        min: 0.0,
                        max: 16.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(4.0),
                ),
                qr_generate,
            ),
        ],
        "uuid_generator" => vec![
            field(
                "version",
                "版本",
                "Version",
                FieldKind::Select(UUID_VERSIONS),
                FieldDefault::Text("v4"),
            ),
            field(
                "count",
                "数量",
                "Count",
                FieldKind::Number {
                    min: 1.0,
                    max: 100.0,
                    step: 1.0,
                },
                FieldDefault::Number(1.0),
            ),
            field(
                "uppercase",
                "大写",
                "Uppercase",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "hyphens",
                "连字符",
                "Hyphens",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
        ],
        "ulid_generator" => vec![field(
            "count",
            "数量",
            "Count",
            FieldKind::Number {
                min: 1.0,
                max: 100.0,
                step: 1.0,
            },
            FieldDefault::Number(1.0),
        )],
        "nanoid_generator" => vec![
            field(
                "size",
                "长度",
                "Length",
                FieldKind::Number {
                    min: 2.0,
                    max: 255.0,
                    step: 1.0,
                },
                FieldDefault::Number(21.0),
            ),
            field(
                "count",
                "数量",
                "Count",
                FieldKind::Number {
                    min: 1.0,
                    max: 100.0,
                    step: 1.0,
                },
                FieldDefault::Number(1.0),
            ),
            field(
                "alphabet",
                "字母表",
                "Alphabet",
                FieldKind::Text {
                    placeholder_zh: "自定义字母表（2–255 个唯一字符）",
                    placeholder_en: "Custom alphabet (2–255 unique chars)",
                    width: 300.0,
                },
                FieldDefault::Text(
                    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-",
                ),
            ),
        ],
        "hmac_generator" => vec![
            field(
                "algorithm",
                "算法",
                "Algorithm",
                FieldKind::Select(HMAC_ALGOS),
                FieldDefault::Text("sha256"),
            ),
            field(
                "encoding",
                "输出编码",
                "Encoding",
                FieldKind::Select(HMAC_ENCODINGS),
                FieldDefault::Text("hex"),
            ),
            field(
                "secret",
                "密钥",
                "Secret",
                FieldKind::Secret {
                    placeholder_zh: "HMAC 密钥",
                    placeholder_en: "HMAC secret",
                    width: 220.0,
                },
                FieldDefault::Text(""),
            ),
        ],
        "otp_generator" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(OTP_MODES),
                FieldDefault::Text("totp"),
            ),
            field(
                "secret",
                "密钥",
                "Secret",
                FieldKind::Secret {
                    placeholder_zh: "Base32 密钥（可含空格）",
                    placeholder_en: "Base32 secret (spaces allowed)",
                    width: 240.0,
                },
                FieldDefault::Text(""),
            ),
            field(
                "digits",
                "位数",
                "Digits",
                FieldKind::Number {
                    min: 6.0,
                    max: 8.0,
                    step: 1.0,
                },
                FieldDefault::Number(6.0),
            ),
            when(
                field(
                    "period",
                    "周期 (秒)",
                    "Period (s)",
                    FieldKind::Number {
                        min: 10.0,
                        max: 120.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(30.0),
                ),
                otp_totp,
            ),
            when(
                field(
                    "counter",
                    "HOTP 计数器",
                    "HOTP counter",
                    FieldKind::Number {
                        min: 0.0,
                        max: 1_000_000.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(0.0),
                ),
                otp_hotp,
            ),
            field(
                "verify",
                "校验",
                "Verify",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            when(
                field(
                    "code",
                    "校验码",
                    "Code",
                    FieldKind::Text {
                        placeholder_zh: "输入待校验的 6–8 位验证码",
                        placeholder_en: "6–8 digit code to verify",
                        width: 180.0,
                    },
                    FieldDefault::Text(""),
                ),
                otp_verify,
            ),
        ],
        "aes_crypto" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(AES_DIRECTION),
                FieldDefault::Text("encrypt"),
            ),
            field(
                "key_mode",
                "密钥方式",
                "Key mode",
                FieldKind::Segmented(AES_KEY_MODES),
                FieldDefault::Text("password"),
            ),
            field(
                "key",
                "密钥",
                "Key",
                FieldKind::Secret {
                    placeholder_zh: "口令或 64 位 hex 密钥",
                    placeholder_en: "Password or 64-hex key",
                    width: 240.0,
                },
                FieldDefault::Text(""),
            ),
        ],
        "color_blindness_simulator" => vec![field(
            "type",
            "类型",
            "Type",
            FieldKind::Select(COLOR_BLINDNESS),
            FieldDefault::Text("deuteranopia"),
        )],
        "image_converter" => vec![
            field(
                "format",
                "格式",
                "Format",
                FieldKind::Select(IMAGE_FORMATS),
                FieldDefault::Text("png"),
            ),
            field(
                "quality",
                "质量",
                "Quality",
                FieldKind::Number {
                    min: 1.0,
                    max: 100.0,
                    step: 1.0,
                },
                FieldDefault::Number(85.0),
            ),
            field(
                "scale",
                "缩放 (%)",
                "Scale (%)",
                FieldKind::Number {
                    min: 10.0,
                    max: 200.0,
                    step: 5.0,
                },
                FieldDefault::Number(100.0),
            ),
            field(
                "width",
                "宽度 (px)",
                "Width (px)",
                FieldKind::Number {
                    min: 0.0,
                    max: 8192.0,
                    step: 1.0,
                },
                FieldDefault::Number(0.0),
            ),
            field(
                "height",
                "高度 (px)",
                "Height (px)",
                FieldKind::Number {
                    min: 0.0,
                    max: 8192.0,
                    step: 1.0,
                },
                FieldDefault::Number(0.0),
            ),
            field(
                "background",
                "背景色",
                "Background",
                FieldKind::Text {
                    placeholder_zh: "#ffffff（透明扁平化）",
                    placeholder_en: "#ffffff (flatten alpha)",
                    width: 160.0,
                },
                FieldDefault::Text("#ffffff"),
            ),
        ],
        "png_compressor" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(PNG_MODES),
                FieldDefault::Text("lossless"),
            ),
            when(
                field(
                    "level",
                    "压缩级别",
                    "Level",
                    FieldKind::Select(PNG_LEVELS),
                    FieldDefault::Text("3"),
                ),
                |state| state.str_value("mode") == "lossless",
            ),
            when(
                field(
                    "colors",
                    "颜色数",
                    "Colors",
                    FieldKind::Number {
                        min: 2.0,
                        max: 255.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(128.0),
                ),
                |state| state.str_value("mode") == "lossy",
            ),
            when(
                field(
                    "dither",
                    "抖动",
                    "Dither",
                    FieldKind::Toggle,
                    FieldDefault::Bool(false),
                ),
                |state| state.str_value("mode") == "lossy",
            ),
        ],
        "video_to_gif" => vec![
            field(
                "fps",
                "帧率",
                "FPS",
                FieldKind::Number {
                    min: 1.0,
                    max: 30.0,
                    step: 1.0,
                },
                FieldDefault::Number(10.0),
            ),
            field(
                "width",
                "宽度 (px)",
                "Width (px)",
                FieldKind::Number {
                    min: 64.0,
                    max: 1920.0,
                    step: 2.0,
                },
                FieldDefault::Number(480.0),
            ),
            field(
                "start",
                "开始 (秒)",
                "Start (s)",
                FieldKind::Number {
                    min: 0.0,
                    max: 600.0,
                    step: 0.1,
                },
                FieldDefault::Number(0.0),
            ),
            field(
                "duration",
                "时长 (秒)",
                "Duration (s)",
                FieldKind::Number {
                    min: 0.1,
                    max: 60.0,
                    step: 0.1,
                },
                FieldDefault::Number(5.0),
            ),
        ],
        "text_compare" => vec![
            field(
                "ignore_case",
                "忽略大小写",
                "Ignore case",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "ignore_whitespace",
                "忽略空白",
                "Ignore whitespace",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "ignore_eol",
                "忽略行尾差异",
                "Ignore line endings",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "list_comparer" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(LIST_MODES),
                FieldDefault::Text("intersection"),
            ),
            field(
                "ignore_case",
                "忽略大小写",
                "Ignore case",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "trim",
                "去除空白",
                "Trim",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "with_counts",
                "显示计数",
                "Show counts",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "duplicate_detector" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(DUP_MODES),
                FieldDefault::Text("line"),
            ),
            when(
                field(
                    "offset",
                    "子串起点",
                    "Substring offset",
                    FieldKind::Number {
                        min: 0.0,
                        max: 10_000.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(0.0),
                ),
                dup_substring,
            ),
            when(
                field(
                    "length",
                    "子串长度",
                    "Substring length",
                    FieldKind::Number {
                        min: 1.0,
                        max: 1_000.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(1.0),
                ),
                dup_substring,
            ),
            field(
                "strategy",
                "去重策略",
                "Strategy",
                FieldKind::Select(DUP_STRATEGIES),
                FieldDefault::Text("keep_first"),
            ),
            field(
                "ignore_case",
                "忽略大小写",
                "Ignore case",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "trim",
                "去除空白",
                "Trim",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
            field(
                "keep_empty",
                "保留空行",
                "Keep empty lines",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "stat_unique",
                "统计不重复项",
                "Include unique items",
                FieldKind::Toggle,
                FieldDefault::Bool(true),
            ),
        ],
        "folder_analyzer" => vec![
            field(
                "mode",
                "模式",
                "Mode",
                FieldKind::Segmented(ANALYZER_MODES),
                FieldDefault::Text("scan"),
            ),
            field(
                "include_hidden",
                "包含隐藏项",
                "Include hidden items",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            when(
                field(
                    "categories",
                    "分类",
                    "Categories",
                    FieldKind::Segmented(FOLDER_MODES),
                    FieldDefault::Text("all"),
                ),
                |state| state.str_value("mode") == "scan",
            ),
            when(
                field(
                    "pattern",
                    "搜索内容",
                    "Search",
                    FieldKind::Text {
                        placeholder_zh: "要搜索的文本或正则",
                        placeholder_en: "Text or regular expression",
                        width: 240.0,
                    },
                    FieldDefault::Text(""),
                ),
                |state| state.str_value("mode") == "search",
            ),
            when(
                field(
                    "is_regex",
                    "正则",
                    "Regex",
                    FieldKind::Toggle,
                    FieldDefault::Bool(false),
                ),
                |state| state.str_value("mode") == "search",
            ),
            when(
                field(
                    "case_insensitive",
                    "忽略大小写",
                    "Ignore case",
                    FieldKind::Toggle,
                    FieldDefault::Bool(true),
                ),
                |state| state.str_value("mode") == "search",
            ),
            when(
                field(
                    "extensions",
                    "扩展名",
                    "Extensions",
                    FieldKind::Text {
                        placeholder_zh: "rs,ts,md（留空=文本文件）",
                        placeholder_en: "rs,ts,md (empty = text files)",
                        width: 200.0,
                    },
                    FieldDefault::Text(""),
                ),
                |state| state.str_value("mode") == "search",
            ),
            field(
                "depth",
                "深度",
                "Depth",
                FieldKind::Number {
                    min: 1.0,
                    max: 64.0,
                    step: 1.0,
                },
                FieldDefault::Number(32.0),
            ),
        ],
        "ip_parser" => vec![field(
            "geo",
            "查询归属地",
            "Look up geolocation",
            FieldKind::Toggle,
            FieldDefault::Bool(false),
        )],
        "cron_parser" => vec![
            field(
                "include_seconds",
                "包含秒字段",
                "Include seconds",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "count",
                "预览次数",
                "Next runs",
                FieldKind::Number {
                    min: 1.0,
                    max: 100.0,
                    step: 1.0,
                },
                FieldDefault::Number(5.0),
            ),
            field(
                "timezone",
                "时区",
                "Time zone",
                FieldKind::Text {
                    placeholder_zh: "本地时区，如 Asia/Shanghai",
                    placeholder_en: "Local zone, e.g. Asia/Shanghai",
                    width: 200.0,
                },
                FieldDefault::Text(""),
            ),
        ],
        "ipv4_subnet_calculator" => vec![
            field(
                "prefix",
                "前缀长度",
                "Prefix length",
                FieldKind::Number {
                    min: 0.0,
                    max: 32.0,
                    step: 1.0,
                },
                FieldDefault::Number(24.0),
            ),
            field(
                "show_hosts",
                "列出主机",
                "List hosts",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            FieldSpec {
                hint_zh: Some("按新前缀划分子网；0 表示不划分"),
                hint_en: Some("Split into subnets at the new prefix; 0 = off"),
                ..field(
                    "split_prefix",
                    "划分子网",
                    "Split subnets",
                    FieldKind::Number {
                        min: 0.0,
                        max: 32.0,
                        step: 1.0,
                    },
                    FieldDefault::Number(0.0),
                )
            },
        ],
        "json_csv_converter" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(JSON_CSV_DIRECTIONS),
                FieldDefault::Text("json_to_csv"),
            ),
            field(
                "delimiter",
                "分隔符",
                "Delimiter",
                FieldKind::Select(DELIMITERS),
                FieldDefault::Text(","),
            ),
            when(
                field(
                    "headers",
                    "首行表头",
                    "Header row",
                    FieldKind::Toggle,
                    FieldDefault::Bool(true),
                ),
                |state| state.str_value("direction") == "csv_to_json",
            ),
            when(
                field(
                    "infer",
                    "类型推断",
                    "Infer types",
                    FieldKind::Toggle,
                    FieldDefault::Bool(true),
                ),
                |state| state.str_value("direction") == "csv_to_json",
            ),
            when(
                field(
                    "deep_flatten",
                    "深展平嵌套对象",
                    "Deep flatten nested objects",
                    FieldKind::Toggle,
                    FieldDefault::Bool(false),
                ),
                |state| state.str_value("direction") == "json_to_csv",
            ),
        ],
        "json_array_table" => vec![
            field(
                "deep_flatten",
                "深展平嵌套对象",
                "Deep flatten nested objects",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "first_row_header",
                "首行作表头",
                "First row as header",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "sort_column",
                "排序列",
                "Sort column",
                FieldKind::Text {
                    placeholder_zh: "列名（留空不排序）",
                    placeholder_en: "Column name (empty = none)",
                    width: 150.0,
                },
                FieldDefault::Text(""),
            ),
            field(
                "sort_order",
                "排序方向",
                "Sort order",
                FieldKind::Segmented(JSON_TABLE_SORT_ORDERS),
                FieldDefault::Text("asc"),
            ),
            field(
                "format",
                "输出格式",
                "Output format",
                FieldKind::Select(JSON_TABLE_FORMATS),
                FieldDefault::Text("markdown"),
            ),
        ],
        "timestamp_converter" => vec![
            field(
                "direction",
                "方向",
                "Direction",
                FieldKind::Segmented(TIMESTAMP_DIRECTIONS),
                FieldDefault::Text("to_date"),
            ),
            field(
                "unit",
                "单位",
                "Unit",
                FieldKind::Select(TIMESTAMP_UNITS),
                FieldDefault::Text("ms"),
            ),
            field(
                "timezone",
                "时区",
                "Time zone",
                FieldKind::Text {
                    placeholder_zh: "本地时区，如 Asia/Shanghai",
                    placeholder_en: "Local zone, e.g. Asia/Shanghai",
                    width: 200.0,
                },
                FieldDefault::Text(""),
            ),
        ],
        "number_base_converter" => vec![
            field(
                "from",
                "源进制",
                "From",
                FieldKind::Number {
                    min: 2.0,
                    max: 36.0,
                    step: 1.0,
                },
                FieldDefault::Number(10.0),
            ),
            field(
                "to",
                "目标进制",
                "To",
                FieldKind::Select(BASE_TARGETS),
                FieldDefault::Text("16"),
            ),
            field(
                "width",
                "位宽",
                "Bit width",
                FieldKind::Select(BIT_WIDTHS),
                FieldDefault::Text("0"),
            ),
            field(
                "group",
                "分组显示",
                "Group digits",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
            field(
                "uppercase",
                "大写",
                "Uppercase",
                FieldKind::Toggle,
                FieldDefault::Bool(false),
            ),
        ],
        "color_converter" => vec![field(
            "format",
            "输入格式",
            "Input format",
            FieldKind::Select(CSS_COLOR_FORMATS),
            FieldDefault::Text("auto"),
        )],
        _ => Vec::new(),
    }
}

/// 该工具是否使用双栏输入/输出布局。
pub fn two_pane(id: &str) -> bool {
    !matches!(
        id,
        "lorem_ipsum"
            | "password_generator"
            | "uuid_generator"
            | "ulid_generator"
            | "nanoid_generator"
            | "otp_generator"
            | "basic_auth_generator"
    )
}

/// 该工具是否把文件作为唯一输入（输入区显示拖放区，不显示文本编辑器）。
pub fn file_only(id: &str) -> bool {
    matches!(
        id,
        "image_converter"
            | "png_compressor"
            | "image_metadata"
            | "color_blindness_simulator"
            | "folder_analyzer"
            | "video_to_gif"
    )
}

/// JSON 类工具是否支持多文档标签。
pub fn document_tabs(id: &str) -> bool {
    matches!(id, "json_formatter" | "json_minifier")
}

/// 是否需要第二个输入区（XML + XSD、比对 A/B）。
pub fn second_input(id: &str) -> Option<(String, String)> {
    match id {
        "xml_xsd_tester" => Some(("XSD".to_string(), "XSD".to_string())),
        "text_compare" => Some(("原文 B".to_string(), "Text B".to_string())),
        "list_comparer" => Some(("列表 B".to_string(), "List B".to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    #[test]
    fn every_tool_has_valid_defaults() {
        for entry in catalog::tools() {
            for field in fields(entry.id) {
                match field.default {
                    FieldDefault::Text(value) => match field.kind {
                        FieldKind::Segmented(options) | FieldKind::Select(options) => assert!(
                            options.iter().any(|option| option.value == value),
                            "{}: {} default {value} not in options",
                            entry.id,
                            field.key
                        ),
                        _ => {}
                    },
                    FieldDefault::Bool(_) | FieldDefault::Number(_) => {}
                }
            }
        }
    }

    #[test]
    fn every_choice_has_both_languages() {
        for entry in catalog::tools() {
            for field in fields(entry.id) {
                assert!(
                    !field.zh.is_empty() && !field.en.is_empty(),
                    "{}: {}",
                    entry.id,
                    field.key
                );
                if let FieldKind::Segmented(options) | FieldKind::Select(options) = field.kind {
                    for option in options {
                        assert!(
                            !option.zh.is_empty() && !option.en.is_empty(),
                            "{}: empty option",
                            field.key
                        );
                    }
                }
            }
        }
    }
}
