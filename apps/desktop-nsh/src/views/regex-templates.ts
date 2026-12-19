//! 常用正则模板库（与 Tauri `regex-templates.json` 同源：5 类 24 条，Rust regex 兼容）。

export interface RegexTemplateItem {
  id: string;
  zh: string;
  en: string;
  pattern: string;
  flags: string;
  sample: string;
}

export interface RegexTemplateCategory {
  id: string;
  zh: string;
  en: string;
  templates: RegexTemplateItem[];
}

export const REGEX_TEMPLATE_CATEGORIES: RegexTemplateCategory[] = [
  {
    id: "web",
    zh: "网址与邮箱",
    en: "Web & Email",
    templates: [
      {
        id: "url",
        zh: "HTTP/HTTPS 网址",
        en: "HTTP/HTTPS URL",
        pattern: "https?://[^\\s<>\"')]+",
        flags: "gi",
        sample: "官网 https://example.com/docs 与镜像 http://mirror.example.org 均可访问",
      },
      {
        id: "email",
        zh: "电子邮箱地址",
        en: "Email address",
        pattern: "[\\w.+-]+@[\\w-]+\\.[\\w.]+",
        flags: "gi",
        sample: "联系人:alice@example.com,备用 bob.smith+tag@sub.example.co.uk",
      },
      {
        id: "domain",
        zh: "提取网址域名",
        en: "Extract domain from URL",
        pattern: "^https?://([^/:]+)",
        flags: "gm",
        sample: "https://api.example.com/v1\nhttp://mirror.example.org:8080/list\nhttps://127.0.0.1/debug",
      },
      {
        id: "ipv4",
        zh: "IPv4 地址(按行校验)",
        en: "IPv4 address (per-line validation)",
        pattern: "^(?:\\d{1,3}\\.){3}\\d{1,3}$",
        flags: "gm",
        sample: "192.168.1.1\n10.0.0.256\n255.255.255.255\nnot-an-ip",
      },
      {
        id: "html_pair",
        zh: "成对 HTML 标签(含中间内容)",
        en: "Paired HTML tags with content",
        pattern: "<([a-z][\\w-]*)(?:\\s[^>]*)?>((?s:.*?))</([a-z][\\w-]*)>",
        flags: "gi",
        sample: "<div class=\"box\">内容</div><p>段落</p><img src=\"a.png\"><br/>",
      },
    ],
  },
  {
    id: "datetime",
    zh: "日期与时间",
    en: "Date & Time",
    templates: [
      {
        id: "date_iso",
        zh: "ISO 日期(YYYY-MM-DD,校验月日范围)",
        en: "ISO date (YYYY-MM-DD, validates ranges)",
        pattern: "\\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\\d|3[01])",
        flags: "g",
        sample: "发布于 2026-09-13,草稿日期 2026-9-3,截止 2026-12-31",
      },
      {
        id: "datetime_iso",
        zh: "ISO 日期时间(校验时分范围)",
        en: "ISO date-time (validates hour/minute)",
        pattern: "\\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\\d|3[01])[T ](0\\d|1\\d|2[0-3]):[0-5]\\d(?::[0-5]\\d)?",
        flags: "g",
        sample: "创建 2026-09-13T09:30:00,更新 2026-09-12 23:59,错误示例 2026-09-13 24:00",
      },
      {
        id: "time_24h",
        zh: "24 小时制时间(HH:mm[:ss])",
        en: "24-hour time (HH:mm[:ss])",
        pattern: "([01]\\d|2[0-3]):[0-5]\\d(:[0-5]\\d)?",
        flags: "g",
        sample: "上班 09:00,午休 12:30:45,加班到 23:59,非法 24:00",
      },
      {
        id: "date_en_long",
        zh: "英文长格式日期(March 3, 2025)",
        en: "English long date (March 3, 2025)",
        pattern: "([A-Z][a-z]+\\s+\\d{1,2},?\\s+\\d{4})",
        flags: "g",
        sample: "Meeting on Monday, March 3, 2025 was moved to Friday, December 19, 2026.",
      },
    ],
  },
  {
    id: "number",
    zh: "数字",
    en: "Numbers",
    templates: [
      {
        id: "number_float",
        zh: "整数 / 浮点 / 科学计数法",
        en: "Integer / float / scientific notation",
        pattern: "[+-]?\\d+(?:\\.\\d+)?(?:[eE][+-]?\\d+)?",
        flags: "g",
        sample: "整数 42,负数 -7,浮点 3.14,科学计数 6.02e23,-0.5E-3",
      },
      {
        id: "number_thousands",
        zh: "千分位分隔数字(1,234.50)",
        en: "Thousands-separated number (1,234.50)",
        pattern: "[+-]?\\d{1,3}(?:,\\d{3})*(?:\\.\\d+)?",
        flags: "g",
        sample: "单价 1,234.50,总量 12,345,678,不带分隔符 1234567",
      },
      {
        id: "currency_amount",
        zh: "金额数字(至多两位小数)",
        en: "Monetary amount (up to 2 decimals)",
        pattern: "\\b\\d+(?:\\.\\d{1,2})?\\b",
        flags: "g",
        sample: "合计 ¥1299.50 与 $99.99,以及 49.999 这类需警惕的写法",
      },
      {
        id: "hex_literal",
        zh: "十六进制字面量(0xFF)",
        en: "Hexadecimal literal (0xFF)",
        pattern: "\\b0x[0-9a-fA-F]+\\b",
        flags: "g",
        sample: "颜色 #FFFFFF(非 0x),掩码 0xFF,字节 0xC0A8,变量 0x1G 无效",
      },
      {
        id: "number_line",
        zh: "整行是否为数字",
        en: "Line is a valid number",
        pattern: "^(?:-?\\d+|-?\\d+\\.\\d+|-?\\d+\\.?\\d*([eE][+-]?\\d+)?)$",
        flags: "gm",
        sample: "3.14\n-42\n1e10\n.\nabc",
      },
    ],
  },
  {
    id: "text",
    zh: "文本处理",
    en: "Text Processing",
    templates: [
      {
        id: "cjk",
        zh: "连续中文文本",
        en: "Consecutive CJK text",
        pattern: "[\\u4e00-\\u9fff]+",
        flags: "g",
        sample: "Hello 世界,RegEx 工具箱第 2 版上线。",
      },
      {
        id: "english_word",
        zh: "英文单词(连字符词)",
        en: "English word (hyphenated)",
        pattern: "\\b[\\w-]+\\b",
        flags: "g",
        sample: "The quick-brown fox jumps over the lazy dog.",
      },
      {
        id: "space_cleanup",
        zh: "标点周边空白(逗号后/分号前后)",
        en: "Whitespace around punctuation (after comma / around semicolon)",
        pattern: ",[ \\t]+|(?:[ \\t])+,|;[ \\t]*",
        flags: "gm",
        sample: "a , b , c ;  d\n,开头,  结尾  ;",
      },
      {
        id: "trailing_space",
        zh: "行尾空白(清理用)",
        en: "Trailing whitespace (for cleanup)",
        pattern: "[ \\t]+$",
        flags: "gm",
        sample: "first line   \nsecond line\t\nno-trailing  ",
      },
    ],
  },
  {
    id: "code",
    zh: "代码",
    en: "Code",
    templates: [
      {
        id: "string_double",
        zh: "双引号字符串(含转义)",
        en: "Double-quoted string (with escapes)",
        pattern: "\"(?:[^\"\\\\]|\\\\.)*\"",
        flags: "g",
        sample: "name = \"John \\\"Ace\\\" Smith\"; path = \"C:\\\\tools\"; broken = \"abc",
      },
      {
        id: "comment_line",
        zh: "行注释(// 开头)",
        en: "Line comment (// prefix)",
        pattern: "//.*$",
        flags: "gm",
        sample: "int x = 1; // 初始化\n// 整行注释\nint y = 2; /* 块注释不算 */",
      },
      {
        id: "comment_block",
        zh: "块注释(/* ... */)",
        en: "Block comment (/* ... */)",
        pattern: "/\\*[\\s\\S]*?\\*/",
        flags: "g",
        sample: "前文 /* 多行\n注释 */ 后文 /* 单行 */ 结束",
      },
      {
        id: "js_function",
        zh: "JavaScript 函数声明",
        en: "JavaScript function declaration",
        pattern: "^(?:export\\s+)?(?:async\\s+)?function\\s+([A-Za-z_$][\\w$]*)",
        flags: "gm",
        sample: "function add(a, b) {}\nasync function fetchData() {}\nexport function util() {}\nconst arrow = () => {}",
      },
      {
        id: "rust_fn",
        zh: "Rust 函数定义",
        en: "Rust function definition",
        pattern: "fn\\s+([A-Za-z_][\\w]*)",
        flags: "g",
        sample: "fn main() {}\npub fn run() {}\nlet closure = |x| x;",
      },
      {
        id: "log_line",
        zh: "注释行(# 或 //,提取内容)",
        en: "Comment line (# or //, extracts content)",
        pattern: "^(\\s*)(?:#|//)\\s*(.*)$",
        flags: "gm",
        sample: "# 注释行\n代码行\n  // 缩进注释\n正文",
      },
    ],
  },
];

export interface RegexTemplate extends RegexTemplateItem {
  category: string;
}

export const REGEX_TEMPLATES: RegexTemplate[] = REGEX_TEMPLATE_CATEGORIES.flatMap((category) =>
  category.templates.map((item) => ({ ...item, category: category.id })),
);

/** 工具条快捷模板（保持 4 个高频项；其余走「更多模板」面板）。 */
export const QUICK_TEMPLATE_IDS = ["email", "url", "ipv4", "date_iso"];
