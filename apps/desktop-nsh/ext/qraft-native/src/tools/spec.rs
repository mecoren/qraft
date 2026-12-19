//! 工具规格：每个 toolId 的输入/输出标签与配置项。
//!
//! 配置项由通用工具面板渲染为 caption 微标签行（96 px + 控件列），
//! 参数值统一以字符串存会话，执行前由 [`build_params`] 转为 JSON 类型。

use std::collections::BTreeMap;

use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
}

impl Choice {
    const fn new(value: &'static str, zh: &'static str, en: &'static str) -> Self {
        Self { value, zh, en }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptKind {
    /// 单行或多行文本参数。
    Text {
        placeholder: &'static str,
        multiline: bool,
    },
    /// 密码 / 密钥输入（等宽掩码，避免明文展示）。
    Password { placeholder: &'static str },
    /// 分段控件（2–4 项互斥语义）。
    Seg(&'static [Choice]),
    /// 多选一按钮组（中等数量取值，自动换行）。
    Choice(&'static [Choice]),
    /// 下拉选择（大量取值，如时区 / 进制）。
    Select(&'static [Choice]),
    /// 布尔开关。
    Bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opt {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: OptKind,
    pub default: &'static str,
    /// 条件显示：仅当另一配置项取值落在给定列表时展示（如解码专属参数）。
    pub visible_when: Option<(&'static str, &'static [&'static str])>,
}

impl Opt {
    /// 条件显示：`key` 的当前值属于 `values` 时才展示本项。
    fn when(mut self, key: &'static str, values: &'static [&'static str]) -> Self {
        self.visible_when = Some((key, values));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSpec {
    pub input_label: &'static str,
    pub output_label: &'static str,
    pub placeholder: &'static str,
    pub run_label: &'static str,
    pub needs_input: bool,
    /// 输入或配置变化后自动执行（防抖），对齐 Tauri 的实时预览工具。
    pub live: bool,
    pub options: Vec<Opt>,
}

const COMPRESS_DECOMPRESS: &[Choice] = &[
    Choice::new("compress", "压缩", "Compress"),
    Choice::new("decompress", "解压", "Decompress"),
];
const GENERATE_READ: &[Choice] = &[
    Choice::new("generate", "生成", "Generate"),
    Choice::new("read", "读取", "Read"),
];
const QR_FORMATS: &[Choice] = &[
    Choice::new("svg", "SVG", "SVG"),
    Choice::new("png", "PNG", "PNG"),
];
const ENCRYPT_DECRYPT: &[Choice] = &[
    Choice::new("encrypt", "加密", "Encrypt"),
    Choice::new("decrypt", "解密", "Decrypt"),
];
const DETECT_REMOVE: &[Choice] = &[
    Choice::new("detect", "检测", "Detect"),
    Choice::new("remove", "去重", "Remove"),
];
const SAVE_OPEN: &[Choice] = &[
    Choice::new("save", "保存到文件", "Save to file"),
    Choice::new("open", "打开文件", "Open file"),
];
const PDF_ACTIONS: &[Choice] = &[
    Choice::new("read", "读取", "Read"),
    Choice::new("extract", "提取页面", "Extract pages"),
    Choice::new("merge", "合并文件", "Merge files"),
];
const FOLDER_MODES: &[Choice] = &[
    Choice::new("scan", "分析", "Analyze"),
    Choice::new("search", "搜索内容", "Search"),
    Choice::new("file", "文件分析", "File inspect"),
];
const ENCODE_DECODE: &[Choice] = &[
    Choice::new("encode", "编码", "Encode"),
    Choice::new("decode", "解码", "Decode"),
];
const BASE64_MODES: &[Choice] = &[
    Choice::new("text", "文本", "Text"),
    Choice::new("url", "URL", "URL"),
    Choice::new("css", "CSS", "CSS"),
    Choice::new("html", "HTML", "HTML"),
    Choice::new("hex", "十六进制", "Hex"),
    Choice::new("ascii", "ASCII", "ASCII"),
    Choice::new("basic_auth", "Basic Auth", "Basic Auth"),
    Choice::new("binary", "文件", "File"),
    Choice::new("image", "图片", "Image"),
    Choice::new("audio", "音频", "Audio"),
    Choice::new("video", "视频", "Video"),
    Choice::new("pdf", "PDF", "PDF"),
];
const HEX_CASES: &[Choice] = &[
    Choice::new("lower", "小写", "Lowercase"),
    Choice::new("upper", "大写", "Uppercase"),
];
const SOURCE_MODES: &[Choice] = &[
    Choice::new("text", "文本", "Text"),
    Choice::new("file", "文件", "File"),
];
const HTML_MODES: &[Choice] = &[
    Choice::new("minimal", "最小", "Minimal"),
    Choice::new("non_ascii", "非 ASCII", "Non-ASCII"),
    Choice::new("all", "全部", "All"),
];
const TEXT_MODES: &[Choice] = &[
    Choice::new("words", "单词", "Words"),
    Choice::new("sentences", "句子", "Sentences"),
    Choice::new("paragraphs", "段落", "Paragraphs"),
];
const HASH_ALGS: &[Choice] = &[
    Choice::new("md5", "MD5", "MD5"),
    Choice::new("sha1", "SHA-1", "SHA-1"),
    Choice::new("sha256", "SHA-256", "SHA-256"),
    Choice::new("sha512", "SHA-512", "SHA-512"),
    Choice::new("blake3", "BLAKE3", "BLAKE3"),
];
const UUID_VERSIONS: &[Choice] = &[Choice::new("v4", "v4", "v4"), Choice::new("v7", "v7", "v7")];
const HMAC_ALGS: &[Choice] = &[
    Choice::new("sha1", "SHA-1", "SHA-1"),
    Choice::new("sha224", "SHA-224", "SHA-224"),
    Choice::new("sha256", "SHA-256", "SHA-256"),
    Choice::new("sha384", "SHA-384", "SHA-384"),
    Choice::new("sha512", "SHA-512", "SHA-512"),
];
const HMAC_ENCODINGS: &[Choice] = &[
    Choice::new("hex", "Hex", "Hex"),
    Choice::new("base64", "Base64", "Base64"),
    Choice::new("base64url", "Base64URL", "Base64URL"),
];
const SQL_DIALECTS: &[Choice] = &[
    Choice::new("standard", "Standard SQL", "Standard SQL"),
    Choice::new("mysql", "MySQL", "MySQL"),
    Choice::new("postgresql", "PostgreSQL", "PostgreSQL"),
    Choice::new("sqlite", "SQLite", "SQLite"),
    Choice::new("mariadb", "MariaDB", "MariaDB"),
    Choice::new("tsql", "SQL Server (T-SQL)", "SQL Server (T-SQL)"),
    Choice::new("plsql", "Oracle (PL/SQL)", "Oracle (PL/SQL)"),
    Choice::new("bigquery", "BigQuery", "BigQuery"),
    Choice::new("db2", "DB2", "DB2"),
    Choice::new("hive", "Hive", "Hive"),
    Choice::new("singlestoredb", "SingleStoreDB", "SingleStoreDB"),
    Choice::new("trino", "Trino", "Trino"),
];
const KEYWORD_CASE: &[Choice] = &[
    Choice::new("upper", "大写", "Uppercase"),
    Choice::new("lower", "小写", "Lowercase"),
    Choice::new("preserve", "保持", "Preserve"),
];
const INDENT_TWO_FOUR_TAB: &[Choice] = &[
    Choice::new("two", "2 空格", "2 spaces"),
    Choice::new("four", "4 空格", "4 spaces"),
    Choice::new("tab", "Tab", "Tab"),
];
const INDENT_2_4: &[Choice] = &[
    Choice::new("2", "2 空格", "2 spaces"),
    Choice::new("4", "4 空格", "4 spaces"),
];
const XML_INDENTS: &[Choice] = &[
    Choice::new("two", "2 空格", "2 spaces"),
    Choice::new("four", "4 空格", "4 spaces"),
    Choice::new("tab", "Tab", "Tab"),
    Choice::new("minify", "压缩", "Minify"),
];
const YAML_INDENTS: &[Choice] = &[
    Choice::new("two", "2 空格", "2 spaces"),
    Choice::new("four", "4 空格", "4 spaces"),
    Choice::new("minify", "压缩", "Minify"),
];
const LIST_MODES: &[Choice] = &[
    Choice::new("intersection", "交集", "Intersection"),
    Choice::new("union", "并集", "Union"),
    Choice::new("only_a", "仅 A", "Only A"),
    Choice::new("only_b", "仅 B", "Only B"),
];
const DELIMITERS: &[Choice] = &[
    Choice::new("comma", "逗号", "Comma"),
    Choice::new("semicolon", "分号", "Semicolon"),
    Choice::new("tab", "Tab", "Tab"),
    Choice::new("pipe", "竖线", "Pipe"),
];
const CONVERT_DIRECTIONS: &[Choice] = &[
    Choice::new("json_to_csv", "JSON → CSV", "JSON → CSV"),
    Choice::new("csv_to_json", "CSV → JSON", "CSV → JSON"),
];
const OTP_MODES: &[Choice] = &[
    Choice::new("totp", "TOTP", "TOTP"),
    Choice::new("hotp", "HOTP", "HOTP"),
];
const AES_MODES: &[Choice] = &[
    Choice::new("passphrase", "口令派生", "Passphrase"),
    Choice::new("raw", "原始密钥", "Raw key"),
];
const BASE_CHOICES: &[Choice] = &[
    Choice::new("2", "2", "2"),
    Choice::new("3", "3", "3"),
    Choice::new("4", "4", "4"),
    Choice::new("5", "5", "5"),
    Choice::new("6", "6", "6"),
    Choice::new("7", "7", "7"),
    Choice::new("8", "8", "8"),
    Choice::new("9", "9", "9"),
    Choice::new("10", "10", "10"),
    Choice::new("11", "11", "11"),
    Choice::new("12", "12", "12"),
    Choice::new("13", "13", "13"),
    Choice::new("14", "14", "14"),
    Choice::new("15", "15", "15"),
    Choice::new("16", "16", "16"),
    Choice::new("17", "17", "17"),
    Choice::new("18", "18", "18"),
    Choice::new("19", "19", "19"),
    Choice::new("20", "20", "20"),
    Choice::new("21", "21", "21"),
    Choice::new("22", "22", "22"),
    Choice::new("23", "23", "23"),
    Choice::new("24", "24", "24"),
    Choice::new("25", "25", "25"),
    Choice::new("26", "26", "26"),
    Choice::new("27", "27", "27"),
    Choice::new("28", "28", "28"),
    Choice::new("29", "29", "29"),
    Choice::new("30", "30", "30"),
    Choice::new("31", "31", "31"),
    Choice::new("32", "32", "32"),
    Choice::new("33", "33", "33"),
    Choice::new("34", "34", "34"),
    Choice::new("35", "35", "35"),
    Choice::new("36", "36", "36"),
];
const BIT_WIDTHS: &[Choice] = &[
    Choice::new("0", "不限", "Unlimited"),
    Choice::new("8", "8 位", "8-bit"),
    Choice::new("16", "16 位", "16-bit"),
    Choice::new("32", "32 位", "32-bit"),
    Choice::new("64", "64 位", "64-bit"),
];
const COLOR_FORMATS: &[Choice] = &[
    Choice::new("auto", "自动", "Auto"),
    Choice::new("hex", "HEX", "HEX"),
    Choice::new("rgb", "RGB", "RGB"),
    Choice::new("hsl", "HSL", "HSL"),
    Choice::new("hsv", "HSV", "HSV"),
    Choice::new("cmyk", "CMYK", "CMYK"),
    Choice::new("name", "CSS 名称", "CSS name"),
];
const BLINDNESS_MODES: &[Choice] = &[
    Choice::new("protanopia", "红色盲", "Protanopia"),
    Choice::new("deuteranopia", "绿色盲", "Deuteranopia"),
    Choice::new("tritanopia", "蓝色盲", "Tritanopia"),
    Choice::new("achromatopsia", "全色盲", "Achromatopsia"),
];
const IMAGE_FORMATS: &[Choice] = &[
    Choice::new("png", "PNG", "PNG"),
    Choice::new("jpeg", "JPEG", "JPEG"),
    Choice::new("webp", "WebP", "WebP"),
    Choice::new("bmp", "BMP", "BMP"),
];
const PNG_MODES: &[Choice] = &[
    Choice::new("lossless", "无损优化", "Lossless"),
    Choice::new("lossy", "有损量化", "Lossy"),
];
const PNG_LEVELS: &[Choice] = &[
    Choice::new("1", "快速（1）", "Fast (1)"),
    Choice::new("2", "标准（2）", "Standard (2)"),
    Choice::new("4", "高质量（4）", "High quality (4)"),
    Choice::new("6", "极限（6）", "Extreme (6)"),
];
const PNG_COLORS: &[Choice] = &[
    Choice::new("64", "64", "64"),
    Choice::new("128", "128", "128"),
    Choice::new("192", "192", "192"),
    Choice::new("255", "255（最大）", "255 (max)"),
];
const GIF_FPS: &[Choice] = &[
    Choice::new("5", "5 fps", "5 fps"),
    Choice::new("10", "10 fps", "10 fps"),
    Choice::new("15", "15 fps", "15 fps"),
    Choice::new("24", "24 fps", "24 fps"),
];
const GIF_WIDTHS: &[Choice] = &[
    Choice::new("320", "320 px", "320 px"),
    Choice::new("480", "480 px", "480 px"),
    Choice::new("640", "640 px", "640 px"),
    Choice::new("854", "854 px", "854 px"),
];
const TEXT_ACTIONS: &[Choice] = &[
    Choice::new("uppercase", "大写", "Uppercase"),
    Choice::new("lowercase", "小写", "Lowercase"),
    Choice::new("swap_case", "大小写互换", "Swap case"),
    Choice::new("trim_lines", "去行首尾空格", "Trim lines"),
    Choice::new("sort_lines", "排序行", "Sort lines"),
    Choice::new("sort_lines_desc", "倒序行", "Sort lines desc"),
    Choice::new("reverse_lines", "反转行序", "Reverse lines"),
    Choice::new("unique_lines", "去重行", "Unique lines"),
    Choice::new(
        "remove_consecutive_duplicates",
        "删相邻重复",
        "Adjacent dedupe",
    ),
    Choice::new("remove_empty_lines", "删空行", "Remove empty lines"),
    Choice::new("remove_line_breaks", "移除换行", "Remove line breaks"),
    Choice::new("url_encode", "URL 编码", "URL encode"),
    Choice::new("url_encode_uri", "URL 编码（URI）", "Encode URI"),
    Choice::new("url_decode", "URL 解码", "URL decode"),
    Choice::new("unicode_to_chinese", "Unicode 转中文", "Unicode → Chinese"),
    Choice::new("chinese_to_unicode", "中文转 Unicode", "Chinese → Unicode"),
    Choice::new(
        "chinese_symbol_to_ascii",
        "中文标点转英文",
        "CJK punctuation → ASCII",
    ),
    Choice::new("fullwidth_to_ascii", "全角转半角", "Full-width → ASCII"),
    Choice::new("escape", "转义", "Escape"),
    Choice::new("unescape", "去转义", "Unescape"),
    Choice::new("strip_whitespace", "去空格", "Strip whitespace"),
    Choice::new("capitalize_words", "词首大写", "Title Case"),
    Choice::new("capitalize_sentences", "句首大写", "Sentence case"),
    Choice::new("snake_case", "snake_case", "snake_case"),
    Choice::new("kebab_case", "kebab-case", "kebab-case"),
    Choice::new("camel_case", "camelCase", "camelCase"),
    Choice::new("pascal_case", "PascalCase", "PascalCase"),
    Choice::new("constant_case", "CONSTANT_CASE", "CONSTANT_CASE"),
    Choice::new("reverse_text", "反转文本", "Reverse text"),
    Choice::new("natural_sort_lines", "自然排序行", "Natural sort lines"),
    Choice::new("shuffle_lines", "打乱行序", "Shuffle lines"),
    Choice::new("to_crlf", "LF→CRLF", "LF→CRLF"),
    Choice::new("to_lf", "CRLF→LF", "CRLF→LF"),
];
const TIMEZONES: &[Choice] = &[
    Choice::new("local", "本地时区", "Local timezone"),
    Choice::new("UTC", "UTC", "UTC"),
    Choice::new("Asia/Shanghai", "Asia/Shanghai", "Asia/Shanghai"),
    Choice::new("Asia/Hong_Kong", "Asia/Hong_Kong", "Asia/Hong_Kong"),
    Choice::new("Asia/Taipei", "Asia/Taipei", "Asia/Taipei"),
    Choice::new("Asia/Singapore", "Asia/Singapore", "Asia/Singapore"),
    Choice::new("Asia/Tokyo", "Asia/Tokyo", "Asia/Tokyo"),
    Choice::new("Asia/Seoul", "Asia/Seoul", "Asia/Seoul"),
    Choice::new("Asia/Kolkata", "Asia/Kolkata", "Asia/Kolkata"),
    Choice::new("Asia/Dubai", "Asia/Dubai", "Asia/Dubai"),
    Choice::new("Europe/London", "Europe/London", "Europe/London"),
    Choice::new("Europe/Paris", "Europe/Paris", "Europe/Paris"),
    Choice::new("Europe/Berlin", "Europe/Berlin", "Europe/Berlin"),
    Choice::new("Europe/Moscow", "Europe/Moscow", "Europe/Moscow"),
    Choice::new("America/New_York", "America/New_York", "America/New_York"),
    Choice::new("America/Chicago", "America/Chicago", "America/Chicago"),
    Choice::new("America/Denver", "America/Denver", "America/Denver"),
    Choice::new(
        "America/Los_Angeles",
        "America/Los_Angeles",
        "America/Los_Angeles",
    ),
    Choice::new(
        "America/Sao_Paulo",
        "America/Sao_Paulo",
        "America/Sao_Paulo",
    ),
    Choice::new("Australia/Sydney", "Australia/Sydney", "Australia/Sydney"),
    Choice::new("Pacific/Auckland", "Pacific/Auckland", "Pacific/Auckland"),
];
const JSON_SORTS: &[Choice] = &[
    Choice::new("alpha_asc", "字母升序", "Alphabetical A→Z"),
    Choice::new("alpha_desc", "字母降序", "Alphabetical Z→A"),
    Choice::new(
        "alpha_insensitive_asc",
        "字母忽略大小写升序",
        "A→Z (ignore case)",
    ),
    Choice::new(
        "alpha_insensitive_desc",
        "字母忽略大小写降序",
        "Z→A (ignore case)",
    ),
    Choice::new("natural_asc", "自然升序", "Natural ascending"),
    Choice::new("natural_desc", "自然降序", "Natural descending"),
    Choice::new("length_asc", "长度升序", "Length ascending"),
    Choice::new("length_desc", "长度降序", "Length descending"),
    Choice::new("hex_asc", "十六进制升序", "Hex ascending"),
    Choice::new("hex_desc", "十六进制降序", "Hex descending"),
    Choice::new("reverse", "反转键序", "Reverse keys"),
    Choice::new("random", "随机键序", "Random keys"),
];
const DUPLICATE_MATCH: &[Choice] = &[
    Choice::new("line", "整行", "Line"),
    Choice::new(
        "substring",
        "子串（偏移/长度）",
        "Substring (offset/length)",
    ),
];
const DEDUPE_MODES: &[Choice] = &[
    Choice::new("keep_first", "保留首个", "Keep first"),
    Choice::new("keep_last", "保留最后", "Keep last"),
    Choice::new("remove_all", "全部移除", "Remove all"),
];

fn text(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    default: &'static str,
) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Text {
            placeholder,
            multiline: false,
        },
        default,
        visible_when: None,
    }
}

fn textarea(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    default: &'static str,
) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Text {
            placeholder,
            multiline: true,
        },
        default,
        visible_when: None,
    }
}

fn password(key: &'static str, label: &'static str, placeholder: &'static str) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Password { placeholder },
        default: "",
        visible_when: None,
    }
}

fn seg(
    key: &'static str,
    label: &'static str,
    default: &'static str,
    choices: &'static [Choice],
) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Seg(choices),
        default,
        visible_when: None,
    }
}

fn choice(
    key: &'static str,
    label: &'static str,
    default: &'static str,
    choices: &'static [Choice],
) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Choice(choices),
        default,
        visible_when: None,
    }
}

fn select(
    key: &'static str,
    label: &'static str,
    default: &'static str,
    choices: &'static [Choice],
) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Select(choices),
        default,
        visible_when: None,
    }
}

fn flag(key: &'static str, label: &'static str, default: bool) -> Opt {
    Opt {
        key,
        label,
        kind: OptKind::Bool,
        default: if default { "true" } else { "false" },
        visible_when: None,
    }
}

fn build(
    input_label: &'static str,
    output_label: &'static str,
    placeholder: &'static str,
    needs_input: bool,
    options: Vec<Opt>,
) -> ToolSpec {
    ToolSpec {
        input_label,
        output_label,
        placeholder,
        run_label: "执行",
        needs_input,
        live: false,
        options,
    }
}

/// 标记为实时工具：输入或配置变化后自动执行（防抖）。
fn live(mut spec: ToolSpec) -> ToolSpec {
    spec.live = true;
    spec
}

/// 按 toolId 返回工具规格；未知 id 返回通用输入输出规格。
pub fn spec(id: &str) -> ToolSpec {
    match id {
        "base64_codec" => ToolSpec {
            live: true,
            ..build(
                "输入",
                "Base64 结果",
                "在这里输入文本或 Base64…",
                true,
                vec![
                    seg("action", "方向", "decode", ENCODE_DECODE),
                    select("mode", "模式", "text", BASE64_MODES),
                    flag("url_safe", "URL 安全", false),
                    select("hex_case", "十六进制大小写", "lower", HEX_CASES).when("mode", &["hex"]),
                    flag("strict", "严格模式", false),
                    flag("data_url", "Data URL 前缀", true)
                        .when("mode", &["binary", "image", "audio", "video", "pdf"]),
                ],
            )
        },
        "certificate_decoder" => build(
            "证书（PEM / DER Base64 / HEX）",
            "证书信息",
            "粘贴 PEM 证书或 Base64/HEX DER…",
            true,
            vec![],
        ),
        "public_key_decoder" => build(
            "公钥 / 私钥（PEM）",
            "密钥信息",
            "粘贴 PEM 公钥或私钥…",
            true,
            vec![],
        ),
        "gzip_codec" => live(build(
            "输入",
            "GZip 结果",
            "文本或 Base64 编码的 GZip 数据…",
            true,
            vec![
                seg("action", "方向", "compress", COMPRESS_DECOMPRESS),
                seg("source", "输入源", "text", SOURCE_MODES),
            ],
        )),
        "html_codec" => live(build(
            "输入",
            "HTML 结果",
            "输入文本或 HTML 实体…",
            true,
            vec![
                seg("action", "方向", "encode", ENCODE_DECODE),
                seg("mode", "编码模式", "minimal", HTML_MODES).when("action", &["encode"]),
            ],
        )),
        "jwt_parser" => live(build(
            "JWT",
            "Header / Payload / Signature",
            "粘贴 JWT（header.payload.signature）…",
            true,
            vec![],
        )),
        "basic_auth_generator" => live(build(
            "输入",
            "Authorization 结果",
            "编码：username:password；解码：Base64 字符串…",
            true,
            vec![seg("action", "方向", "encode", ENCODE_DECODE)],
        )),
        "regex_tester" => live(build(
            "测试文本",
            "匹配结果",
            "输入要匹配的文本…",
            true,
            vec![
                text("pattern", "正则表达式", "\\d+", "\\d+"),
                text("flags", "Flags", "g / i / m / s / x", "g"),
                text("replacement", "替换模板", "$1 / $& 等分组引用", ""),
            ],
        )),
        "xml_xsd_tester" => live(build(
            "XML 文档",
            "校验结果",
            "粘贴要校验的 XML…",
            true,
            vec![textarea(
                "xsd",
                "XSD 约束",
                "<xs:schema …>",
                "<xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"><xs:element name=\"root\" type=\"xs:string\"/></xs:schema>",
            )],
        )),
        "json_formatter" => live(build(
            "JSON",
            "格式化结果",
            "粘贴 JSON（或 XML / YAML / TOML / JSON5 / Properties / URL 参数）…",
            true,
            vec![
                text("indent", "缩进", "2", "2"),
                flag("use_tabs", "使用 Tab", false),
                flag("sort_keys", "键排序", false),
                flag("minify", "压缩", false),
                select("sort_mode", "排序方式", "alpha_asc", JSON_SORTS),
                text(
                    "convert_to",
                    "转换为",
                    "yaml / xml / toml / json5 / properties / url / csv",
                    "",
                ),
            ],
        )),
        "json_minifier" => build(
            "文本",
            "处理结果",
            "粘贴要处理的文本…",
            true,
            vec![choice("transform", "处理方式", "uppercase", TEXT_ACTIONS)],
        ),
        "sql_formatter" => live(build(
            "SQL",
            "格式化结果",
            "粘贴 SQL 语句…",
            true,
            vec![
                choice("dialect", "方言", "standard", SQL_DIALECTS),
                seg("keyword_case", "关键字大小写", "upper", KEYWORD_CASE),
                seg("indent", "缩进", "two", INDENT_TWO_FOUR_TAB).when("minify", &["false"]),
                flag("minify", "压缩", false),
            ],
        )),
        "xml_formatter" => live(build(
            "XML",
            "格式化结果",
            "粘贴 XML 文档…",
            true,
            vec![
                seg("indent", "缩进", "two", XML_INDENTS),
                flag("attr_newline", "属性换行", false),
            ],
        )),
        "yaml_formatter" => live(build(
            "YAML",
            "格式化结果",
            "粘贴 YAML 文档…",
            true,
            vec![
                seg("indent", "缩进", "two", YAML_INDENTS),
                flag("sort_keys", "键排序", false),
            ],
        )),
        "toml_formatter" => live(build(
            "TOML",
            "格式化结果",
            "粘贴 TOML 文档…",
            true,
            vec![
                seg("indent", "缩进", "2", INDENT_2_4),
                flag("align_entries", "对齐等号", false),
                flag("reorder_keys", "重排键", false),
            ],
        )),
        "hash_calculator" => build(
            "输入",
            "哈希值",
            "输入要计算哈希的文本（文件模式填路径）…",
            true,
            vec![
                choice("algorithm", "算法", "sha256", HASH_ALGS),
                seg("source", "输入源", "text", SOURCE_MODES),
            ],
        ),
        "lorem_ipsum" => live(build(
            "说明",
            "Lorem Ipsum",
            "无需输入，点击执行生成…",
            false,
            vec![
                seg("granularity", "粒度", "paragraphs", TEXT_MODES),
                text("count", "数量", "3", "3"),
                flag("start_lorem", "以 Lorem ipsum 开头", true),
            ],
        )),
        "password_generator" => live(build(
            "说明",
            "随机密码",
            "无需输入，点击执行生成…",
            false,
            vec![
                text("length", "长度", "16", "16"),
                text("count", "数量", "5", "5"),
                flag("lower", "小写字母", true),
                flag("upper", "大写字母", true),
                flag("digits", "数字", true),
                flag("symbols", "符号", false),
                flag("exclude_ambiguous", "排除易混淆字符", false),
            ],
        )),
        "qrcode_tool" => live(build(
            "内容 / 图片",
            "二维码 SVG / PNG / 解码文本",
            "生成：输入要编码的文本；读取：输入 PNG Base64 或文件路径…",
            true,
            vec![
                seg("action", "方向", "generate", GENERATE_READ),
                seg("format", "输出格式", "svg", QR_FORMATS).when("action", &["generate"]),
            ],
        )),
        "uuid_generator" => live(build(
            "说明",
            "UUID",
            "无需输入，点击执行生成…",
            false,
            vec![
                seg("version", "版本", "v4", UUID_VERSIONS),
                text("count", "数量", "1", "1"),
                flag("uppercase", "大写", false),
                flag("hyphens", "包含连字符", true),
            ],
        )),
        "ulid_generator" => live(build(
            "说明",
            "ULID",
            "无需输入，点击执行生成…",
            false,
            vec![text("count", "数量", "5", "5")],
        )),
        "nanoid_generator" => live(build(
            "说明",
            "NanoID",
            "无需输入，点击执行生成…",
            false,
            vec![
                text("count", "数量", "5", "5"),
                text("size", "长度", "21", "21"),
                text(
                    "alphabet",
                    "字母表",
                    "URL 安全字符集",
                    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-",
                ),
            ],
        )),
        "hmac_generator" => live(build(
            "消息",
            "HMAC 摘要",
            "输入消息文本…",
            true,
            vec![
                choice("algorithm", "算法", "sha256", HMAC_ALGS),
                seg("encoding", "编码", "hex", HMAC_ENCODINGS),
                password("secret", "Secret Key", "输入密钥…"),
            ],
        )),
        "otp_generator" => live(build(
            "说明",
            "动态口令",
            "无需输入，填写 Base32 密钥后执行…",
            false,
            vec![
                seg("mode", "模式", "totp", OTP_MODES),
                text("secret", "Base32 密钥", "JBSWY3DPEHPK3PXP", ""),
                text("digits", "位数", "6", "6"),
                text("period", "周期（秒）", "30", "30"),
                text("counter", "HOTP 计数器", "0", "0").when("mode", &["hotp"]),
                text("verify", "校验码", "输入验证码进行校验", ""),
            ],
        )),
        "aes_crypto" => live(build(
            "输入",
            "AES-256-GCM 结果",
            "加密：明文；解密：Base64 信封…",
            true,
            vec![
                seg("action", "方向", "encrypt", ENCRYPT_DECRYPT),
                seg("mode", "密钥模式", "passphrase", AES_MODES),
                password("key", "口令 / 密钥", "口令或 256-bit 密钥"),
            ],
        )),
        "color_blindness_simulator" => live(build(
            "图片路径或 Base64",
            "模拟结果（PNG Base64）",
            "输入 PNG/JPEG 文件路径或 Base64…",
            true,
            vec![seg("mode", "色盲类型", "deuteranopia", BLINDNESS_MODES)],
        )),
        "image_converter" => live(build(
            "图片路径或 Base64",
            "转换结果（Base64）",
            "输入图片文件路径或 Base64…",
            true,
            vec![
                seg("format", "目标格式", "png", IMAGE_FORMATS),
                text("quality", "JPEG / WebP 质量", "92", "92")
                    .when("format", &["jpeg", "webp", "jpg"]),
                text("scale", "缩放比例（%）", "10–200", "100"),
                text("width", "指定宽度（0=自动）", "0 = 按比例", "0"),
                flag("bg_enabled", "背景合成", false).when("format", &["jpeg", "webp", "jpg"]),
                text("bg_color", "背景色", "#ffffff", "#ffffff")
                    .when("format", &["jpeg", "webp", "jpg"]),
            ],
        )),
        "png_compressor" => build(
            "PNG 路径或 Base64",
            "压缩结果（PNG Base64）",
            "输入 PNG 文件路径或 Base64…",
            true,
            vec![
                seg("mode", "压缩模式", "lossless", PNG_MODES),
                select("level", "压缩级别", "2", PNG_LEVELS).when("mode", &["lossless"]),
                select("colors", "调色板颜色数", "192", PNG_COLORS).when("mode", &["lossy"]),
                flag("dither", "抖动", false).when("mode", &["lossy"]),
            ],
        ),
        "image_metadata" => live(build(
            "图片路径或 Base64",
            "图片元数据",
            "输入图片文件路径或 Base64…",
            true,
            vec![],
        )),
        "video_to_gif" => build(
            "视频路径",
            "GIF 输出路径 / 说明",
            "输入视频文件路径（需要本机 ffmpeg 或受支持编码）…",
            true,
            vec![
                text("start", "开始时间（秒）", "0", "0"),
                text("duration", "时长（秒）", "3", "3"),
                select("fps", "帧率", "10", GIF_FPS),
                select("width", "宽度", "480", GIF_WIDTHS),
                text("output", "输出路径", "output.gif", "qraft-output.gif"),
            ],
        ),
        "text_compare" => live(build(
            "A / B 文本（用单独一行 --- 分隔）",
            "差异结果",
            "左侧文本\n---\n右侧文本",
            true,
            vec![
                flag("ignore_whitespace", "忽略空白", true),
                flag("ignore_case", "忽略大小写", false),
                flag("ignore_eol", "忽略换行符", false),
            ],
        )),
        "markdown_editor" => build(
            "Markdown",
            "HTML 导出",
            "输入 Markdown 源文本…",
            true,
            vec![],
        ),
        "list_comparer" => live(build(
            "列表 A / B（用单独一行 --- 分隔）",
            "比对结果",
            "A 列表\n---\nB 列表",
            true,
            vec![
                seg("mode", "模式", "intersection", LIST_MODES),
                flag("case_sensitive", "区分大小写", false),
                flag("trim", "去除首尾空白", true),
                flag("with_counts", "显示出现次数", false),
            ],
        )),
        "duplicate_detector" => live(build(
            "文本",
            "重复行结果",
            "粘贴多行文本…",
            true,
            vec![
                seg("action", "动作", "detect", DETECT_REMOVE),
                seg("match_mode", "匹配模式", "line", DUPLICATE_MATCH),
                text("offset", "子串偏移", "0", "0").when("match_mode", &["substring"]),
                text("length", "子串长度", "1", "1").when("match_mode", &["substring"]),
                seg("dedupe_mode", "去重策略", "keep_first", DEDUPE_MODES)
                    .when("action", &["remove"]),
                flag("include_uniques", "包含唯一项", true),
                flag("case_sensitive", "区分大小写", true),
                flag("trim", "去除首尾空白", false),
            ],
        )),
        "folder_analyzer" => build(
            "文件夹 / 文件路径",
            "分析结果",
            "输入文件夹路径（如 D:\\DevTools\\project\\qraft）…",
            true,
            vec![
                seg("mode", "模式", "scan", FOLDER_MODES),
                flag("include_hidden", "包含隐藏文件", false),
                text("pattern", "搜索内容", "TODO", "TODO").when("mode", &["search"]),
                flag("is_regex", "使用正则", false).when("mode", &["search"]),
                flag("case_insensitive", "忽略大小写", false).when("mode", &["search"]),
            ],
        ),
        "text_editor" => build(
            "文本内容",
            "文件内容 / 状态",
            "输入文本，配合下方路径打开或保存…",
            true,
            vec![
                seg("action", "动作", "save", SAVE_OPEN),
                text("path", "文件路径", "D:\\notes.txt", ""),
            ],
        ),
        "pdf_editor" => build(
            "PDF 路径或 Base64",
            "PDF 结果",
            "读取：单个 PDF 路径/Base64；合并：每行一个路径…",
            true,
            vec![
                seg("action", "动作", "read", PDF_ACTIONS),
                text("pages", "页码范围", "1-3,5", ""),
                text("output", "输出文件", "qraft-output.pdf", ""),
            ],
        ),
        "office_editor" => build(
            "Office 文件路径或 Base64",
            "文档文本 / 表格",
            "输入 docx / xlsx / pptx 路径或 Base64…",
            true,
            vec![text("extension", "扩展名", "docx / xlsx / pptx", "docx")],
        ),
        "cron_parser" => live(build(
            "Cron 表达式",
            "执行计划",
            "*/5 * * * *",
            true,
            vec![
                flag("include_seconds", "包含秒（6 段）", false),
                text("count", "未来次数", "5", "5"),
                select("timezone", "时区", "local", TIMEZONES),
            ],
        )),
        "ipv4_subnet_calculator" => live(build(
            "IPv4 / CIDR",
            "子网信息",
            "192.168.1.10/24",
            true,
            vec![],
        )),
        "json_csv_converter" => live(build(
            "输入",
            "转换结果",
            "JSON 数组或 CSV 文本…",
            true,
            vec![
                seg("direction", "方向", "json_to_csv", CONVERT_DIRECTIONS),
                seg("delimiter", "分隔符", "comma", DELIMITERS),
                flag("header", "CSV 首行是表头", true).when("direction", &["csv_to_json"]),
                flag("infer", "数字/布尔推断", false).when("direction", &["csv_to_json"]),
                flag("deep", "深度扁平化", false).when("direction", &["json_to_csv"]),
            ],
        )),
        "ip_parser" => live(build(
            "IP / CIDR",
            "IP 信息",
            "192.168.1.10/24",
            true,
            vec![],
        )),
        "timestamp_converter" => live(build(
            "时间戳 / 日期",
            "日期信息",
            "1700000000 或 2026-12-16T12:00:00Z",
            true,
            vec![select("timezone", "时区", "local", TIMEZONES)],
        )),
        "number_base_converter" => live(build(
            "数字",
            "转换结果",
            "输入数字（如 255 / ff / 1010）…",
            true,
            vec![
                select("from_base", "源进制", "10", BASE_CHOICES),
                select("to_base", "目标进制", "16", BASE_CHOICES),
                select("bit_width", "位宽", "0", BIT_WIDTHS),
                flag("grouped", "分组显示", true),
            ],
        )),
        "json_array_table" => live(build(
            "JSON 数组",
            "表格 / CSV / TSV",
            "[{\"name\":\"Ada\",\"role\":\"admin\"}]",
            true,
            vec![
                seg("delimiter", "分隔符", "comma", DELIMITERS),
                flag("deep", "深度扁平化", false),
                flag("first_row_header", "首行作为表头", false),
            ],
        )),
        "color_converter" => live(build(
            "颜色值",
            "颜色格式",
            "#4cc2ff 或 rgb(76,194,255)…",
            true,
            vec![choice("from_format", "输入格式", "auto", COLOR_FORMATS)],
        )),
        _ => build("输入", "输出", "在这里输入内容…", true, vec![]),
    }
}

/// 工具主区形态：通用输入/输出面板或专用文档工作区。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceKind {
    Generic,
    TextEditor,
    Markdown,
    Pdf,
    Office,
}

/// 按 toolId 返回工作区类型。
pub fn workspace_kind(id: &str) -> WorkspaceKind {
    match id {
        "text_editor" => WorkspaceKind::TextEditor,
        "markdown_editor" => WorkspaceKind::Markdown,
        "pdf_editor" => WorkspaceKind::Pdf,
        "office_editor" => WorkspaceKind::Office,
        _ => WorkspaceKind::Generic,
    }
}

/// 通用面板输入来源：文本 / 文件 / 文件夹 / 图片 / 无需输入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Text,
    File,
    Folder,
    Image,
    None,
}

/// 按 toolId 返回输入来源形态（决定输入区是否提供选择文件按钮）。
pub fn input_kind(id: &str) -> InputKind {
    match id {
        "lorem_ipsum" | "password_generator" | "uuid_generator" | "ulid_generator"
        | "nanoid_generator" | "otp_generator" => InputKind::None,
        "folder_analyzer" => InputKind::Folder,
        "image_converter"
        | "png_compressor"
        | "image_metadata"
        | "color_blindness_simulator"
        | "qrcode_tool" => InputKind::Image,
        "video_to_gif" => InputKind::File,
        _ => InputKind::Text,
    }
}

/// 文件对话框过滤器（名称, 扩展名列表）。
pub fn file_filters(id: &str) -> (&'static str, &'static [&'static str]) {
    match id {
        "image_converter"
        | "png_compressor"
        | "image_metadata"
        | "color_blindness_simulator"
        | "qrcode_tool" => ("Image", crate::files::IMAGE_EXTENSIONS),
        "video_to_gif" => (
            "Video",
            &[
                "mp4", "mov", "avi", "wmv", "mkv", "webm", "m4v", "gif", "png", "jpg", "jpeg",
            ],
        ),
        _ => ("File", &[]),
    }
}

/// 输出区是否支持图片预览。
pub fn previews_image(id: &str) -> bool {
    matches!(
        id,
        "image_converter"
            | "png_compressor"
            | "color_blindness_simulator"
            | "image_metadata"
            | "qrcode_tool"
    )
}

/// 默认参数表（从规格默认值生成）。
pub fn default_params(id: &str) -> BTreeMap<String, String> {
    spec(id)
        .options
        .into_iter()
        .map(|option| (option.key.to_owned(), option.default.to_owned()))
        .collect()
}

/// 字符串会话参数 → 强类型 JSON 参数（供 qraft-core 工具使用）。
pub fn build_params(id: &str, values: &BTreeMap<String, String>) -> serde_json::Map<String, Value> {
    let spec = spec(id);
    let mut out = serde_json::Map::new();
    for option in spec.options {
        let raw = values
            .get(option.key)
            .map_or(option.default, String::as_str);
        let numeric_key = matches!(
            option.key,
            "indent"
                | "count"
                | "size"
                | "digits"
                | "period"
                | "counter"
                | "quality"
                | "scale"
                | "width"
                | "level"
                | "colors"
                | "offset"
                | "length"
                | "fps"
        );
        let value = match option.kind {
            OptKind::Bool => json!(raw == "true"),
            OptKind::Text { .. } | OptKind::Password { .. } => {
                if numeric_key {
                    raw.parse::<u64>()
                        .map_or_else(|_| json!(raw), |number| json!(number))
                } else {
                    json!(raw)
                }
            }
            OptKind::Seg(_) | OptKind::Choice(_) | OptKind::Select(_) => {
                if numeric_key {
                    raw.parse::<u64>()
                        .map_or_else(|_| json!(raw), |number| json!(number))
                } else {
                    json!(raw)
                }
            }
        };
        out.insert(option.key.to_owned(), value);
    }
    out
}

/// 是否由 `qraft-core` 后端执行。
pub fn is_backend(id: &str) -> bool {
    matches!(
        id,
        "base64_codec"
            | "jwt_parser"
            | "regex_tester"
            | "json_formatter"
            | "toml_formatter"
            | "hash_calculator"
            | "uuid_generator"
            | "folder_analyzer"
            | "timestamp_converter"
            | "color_converter"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    #[test]
    fn every_tool_has_a_spec_with_defaults() {
        for entry in catalog::tools() {
            let spec = spec(entry.id);
            assert!(!spec.input_label.is_empty(), "{} input label", entry.id);
            let params = default_params(entry.id);
            assert_eq!(params.len(), spec.options.len(), "{} params", entry.id);
        }
    }

    #[test]
    fn bool_params_convert_to_json_bool() {
        let mut values = default_params("base64_codec");
        values.insert("strict".to_owned(), "true".to_owned());
        let params = build_params("base64_codec", &values);
        assert_eq!(params.get("strict"), Some(&json!(true)));
        assert_eq!(params.get("action"), Some(&json!("decode")));
    }

    #[test]
    fn numeric_params_convert_to_numbers() {
        let values = default_params("hash_calculator");
        let params = build_params("uuid_generator", &values);
        assert_eq!(params.get("count"), Some(&json!(1_u64)));
    }
}
