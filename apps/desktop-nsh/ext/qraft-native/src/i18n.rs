//! 双语 i18n：直接复用 GPUI 生成的 2342 条中英静态表（单一源）。
//!
//! 源语言为 zh-CN；en-US 由 `scripts/gen-gpui-i18n.mjs` 从
//! `apps/desktop-tauri/src/i18n/locales` 生成。nsh 侧新增文案优先使用既有 key；
//! 少数 nsh 专属文案（原生壳说明等）在 `EXTRA_EN` 表中成对登记，由
//! `scripts/check-nsh-parity.mjs` 扫描缺失。

#![allow(dead_code)]

use std::sync::atomic::{AtomicU8, Ordering};

#[path = "../../../../desktop-gpui/src/i18n/generated/en_us.rs"]
mod en_us;
#[path = "../../../../desktop-gpui/src/i18n/generated/zh_cn.rs"]
mod zh_cn;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    ZhCn,
    EnUs,
}

impl Lang {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    pub fn parse(value: &str) -> Self {
        if value.to_ascii_lowercase().starts_with("en") {
            Self::EnUs
        } else {
            Self::ZhCn
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::ZhCn => Self::EnUs,
            Self::EnUs => Self::ZhCn,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 {
        Lang::EnUs
    } else {
        Lang::ZhCn
    }
}

pub fn is_english() -> bool {
    current() == Lang::EnUs
}

/// 设置当前语言（读写跨线程共享，供阻塞线程池与引擎线程读取同一语言）。
pub fn set_language_flag(lang: Lang) {
    CURRENT.store(
        match lang {
            Lang::ZhCn => 0,
            Lang::EnUs => 1,
        },
        Ordering::Relaxed,
    );
}

fn lookup(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .binary_search_by(|(candidate, _)| (*candidate).cmp(key))
        .ok()
        .map(|index| table[index].1)
}

/// nsh 专属新增文案（键为中文原文，en 为英文）。只放 GPUI 表里没有的条目。
const EXTRA: &[(&str, &str)] = &[
    ("打开的编辑器", "Open Editors"),
    ("无打开的编辑器", "No open editors"),
    (
        "工具目录与 GPUI / Tauri 同源",
        "Tool catalog shared with GPUI / Tauri",
    ),
    (
        "数据目录与 GPUI / Tauri 共用",
        "Data directory shared with GPUI / Tauri",
    ),
    ("nsh Kit 自绘控件", "Custom controls on nsh Kit"),
    ("运行中…", "Running…"),
    ("执行", "Run"),
    ("清空", "Clear"),
    ("复制结果", "Copy result"),
    ("已复制", "Copied"),
    ("输入", "Input"),
    ("输出", "Output"),
    ("配置", "Configuration"),
    ("结果", "Result"),
    ("参数", "Parameters"),
    ("就绪", "Ready"),
    ("错误", "Error"),
    ("成功", "Success"),
    ("字符", "Characters"),
    ("行", "Lines"),
    ("字节", "Bytes"),
    ("耗时", "Elapsed"),
    ("在这里输入或粘贴内容…", "Type or paste content here…"),
    ("结果会显示在这里", "The result appears here"),
    ("暂无历史记录", "No history yet"),
    ("清空历史", "Clear history"),
    ("历史", "History"),
    ("扩展", "Extensions"),
    ("主题", "Theme"),
    ("外观", "Appearance"),
    ("常规", "General"),
    ("关于", "About"),
    ("关闭", "Close"),
    ("取消", "Cancel"),
    ("确定", "OK"),
    ("保存", "Save"),
    ("打开文件", "Open file"),
    ("另存为", "Save as"),
    ("选择文件", "Choose file"),
    ("未选择文件", "No file selected"),
    ("运行失败", "Run failed"),
    ("请输入内容", "Enter some content"),
    ("复制", "Copy"),
    ("粘贴", "Paste"),
    ("设置", "Settings"),
    ("语言", "Language"),
    ("简体中文", "简体中文"),
    ("English", "English"),
    ("字体", "Font"),
    ("界面字体", "UI font"),
    ("代码字体", "Code font"),
    ("字号", "Font size"),
    ("减少动效", "Reduce motion"),
    ("跟随系统", "System"),
    ("深色", "Dark"),
    ("浅色", "Light"),
    ("主题模式", "Theme mode"),
    ("数据", "Data"),
    ("配置目录", "Config directory"),
    ("历史文件", "History file"),
    ("偏好文件", "Preferences file"),
    ("重置", "Reset"),
    ("搜索工具、设置与页面", "Search tools, settings and pages"),
    ("命令面板", "Command palette"),
    ("转到工具", "Go to tool"),
    ("切换侧栏", "Toggle sidebar"),
    ("打开设置", "Open settings"),
    ("打开关于", "Open about"),
    ("首页", "Home"),
    ("所有工具", "All tools"),
    ("工具", "Tools"),
    ("分类", "Categories"),
    ("收藏", "Favorites"),
    ("最近", "Recent"),
    ("最近使用", "Recents"),
    ("无收藏", "No favorites yet"),
    ("无最近使用", "No recent tools"),
    ("收藏 / 取消收藏", "Favorite / Unfavorite"),
    ("克隆", "Clone"),
    ("待实现", "Not implemented"),
    ("内置", "Built-in"),
    ("更新检查", "Check for updates"),
    ("检查更新", "Check for updates"),
    ("当前已是最新版本", "You are up to date"),
    ("本地优先，无遥测", "Local-first, no telemetry"),
    ("版本", "Version"),
    ("许可", "License"),
    ("技术栈", "Stack"),
    ("项目主页", "Project homepage"),
    ("取消", "Cancel"),
    ("确认清空历史？", "Clear history?"),
    ("历史已清空", "History cleared"),
    ("窗口", "Window"),
    ("打开", "Open"),
    ("已保存", "Saved"),
    ("打开文本文件", "Open text file"),
    ("保存文本文件", "Save text file"),
    ("压缩", "Compress"),
    ("解压", "Decompress"),
    ("生成", "Generate"),
    ("读取", "Read"),
    ("加密", "Encrypt"),
    ("解密", "Decrypt"),
    ("检测", "Detect"),
    ("去重", "Remove duplicates"),
    ("保存到文件", "Save to file"),
    ("提取页面", "Extract pages"),
    ("合并文件", "Merge files"),
    ("分析", "Analyze"),
    ("搜索内容", "Search content"),
    ("编码", "Encode"),
    ("解码", "Decode"),
    ("文本", "Text"),
    ("十六进制", "Hex"),
    ("最小", "Minimal"),
    ("非 ASCII", "Non-ASCII"),
    ("全部", "All"),
    ("单词", "Words"),
    ("句子", "Sentences"),
    ("段落", "Paragraphs"),
    ("大写", "Uppercase"),
    ("小写", "Lowercase"),
    ("保持", "Preserve"),
    ("2 空格", "2 spaces"),
    ("4 空格", "4 spaces"),
    ("交集", "Intersection"),
    ("并集", "Union"),
    ("仅 A", "Only A"),
    ("仅 B", "Only B"),
    ("逗号", "Comma"),
    ("分号", "Semicolon"),
    ("竖线", "Pipe"),
    ("口令派生", "Passphrase"),
    ("原始密钥", "Raw key"),
    ("自动", "Auto"),
    ("红色盲", "Protanopia"),
    ("绿色盲", "Deuteranopia"),
    ("蓝色盲", "Tritanopia"),
    ("全色盲", "Achromatopsia"),
    ("大小写互换", "Swap case"),
    ("去行首尾空格", "Trim lines"),
    ("排序行", "Sort lines"),
    ("倒序行", "Sort lines desc"),
    ("反转行序", "Reverse lines"),
    ("去重行", "Unique lines"),
    ("删相邻重复", "Adjacent dedupe"),
    ("删空行", "Remove empty lines"),
    ("移除换行", "Remove line breaks"),
    ("URL 编码", "URL encode"),
    ("URL 解码", "URL decode"),
    ("Unicode 转中文", "Unicode → Chinese"),
    ("中文转 Unicode", "Chinese → Unicode"),
    ("中文标点转英文", "CJK punctuation → ASCII"),
    ("全角转半角", "Full-width → ASCII"),
    ("转义", "Escape"),
    ("去转义", "Unescape"),
    ("去空格", "Strip whitespace"),
    ("词首大写", "Title Case"),
    ("句首大写", "Sentence case"),
    ("反转文本", "Reverse text"),
    ("Base64 结果", "Base64 result"),
    ("在这里输入文本或 Base64…", "Type text or Base64 here…"),
    ("方向", "Direction"),
    ("模式", "Mode"),
    ("严格模式", "Strict mode"),
    (
        "证书（PEM / DER Base64 / HEX）",
        "Certificate (PEM / DER Base64 / HEX)",
    ),
    ("证书信息", "Certificate details"),
    (
        "粘贴 PEM 证书或 Base64/HEX DER…",
        "Paste a PEM certificate or Base64/HEX DER…",
    ),
    ("公钥 / 私钥（PEM）", "Public / private key (PEM)"),
    ("密钥信息", "Key details"),
    ("粘贴 PEM 公钥或私钥…", "Paste a PEM public or private key…"),
    ("GZip 结果", "GZip result"),
    (
        "文本或 Base64 编码的 GZip 数据…",
        "Text or Base64-encoded GZip data…",
    ),
    ("HTML 结果", "HTML result"),
    ("输入文本或 HTML 实体…", "Enter text or HTML entities…"),
    ("编码模式", "Encoding mode"),
    (
        "粘贴 JWT（header.payload.signature）…",
        "Paste a JWT (header.payload.signature)…",
    ),
    ("Authorization 结果", "Authorization result"),
    (
        "编码：username:password；解码：Base64 字符串…",
        "Encode: username:password; decode: Base64 string…",
    ),
    ("测试文本", "Test text"),
    ("匹配结果", "Matches"),
    ("输入要匹配的文本…", "Enter text to match…"),
    ("正则表达式", "Regular expression"),
    ("XML 文档", "XML document"),
    ("校验结果", "Validation result"),
    ("粘贴要校验的 XML…", "Paste the XML to validate…"),
    ("XSD 约束", "XSD schema"),
    ("格式化结果", "Formatted result"),
    (
        "粘贴 JSON（或 XML / YAML / TOML / JSON5 / Properties / URL 参数）…",
        "Paste JSON (or XML / YAML / TOML / JSON5 / Properties / URL params)…",
    ),
    ("缩进", "Indent"),
    ("使用 Tab", "Use tabs"),
    ("键排序", "Sort keys"),
    ("处理结果", "Result"),
    ("粘贴要处理的文本…", "Paste text to process…"),
    ("处理方式", "Transform"),
    ("粘贴 SQL 语句…", "Paste SQL statements…"),
    ("方言", "Dialect"),
    ("关键字大小写", "Keyword case"),
    ("粘贴 XML 文档…", "Paste an XML document…"),
    ("属性换行", "Newline attributes"),
    ("粘贴 YAML 文档…", "Paste a YAML document…"),
    ("粘贴 TOML 文档…", "Paste a TOML document…"),
    ("对齐等号", "Align entries"),
    ("重排键", "Reorder keys"),
    ("哈希值", "Hash"),
    ("输入要计算哈希的文本…", "Enter text to hash…"),
    ("算法", "Algorithm"),
    ("说明", "Description"),
    (
        "无需输入，点击执行生成…",
        "No input needed; click Run to generate…",
    ),
    ("粒度", "Granularity"),
    ("数量", "Count"),
    ("以 Lorem ipsum 开头", "Start with Lorem ipsum"),
    ("随机密码", "Random password"),
    ("长度", "Length"),
    ("小写字母", "Lowercase letters"),
    ("大写字母", "Uppercase letters"),
    ("数字", "Digits"),
    ("符号", "Symbols"),
    ("排除易混淆字符", "Exclude ambiguous characters"),
    ("内容 / 图片", "Content / image"),
    ("二维码 SVG / 解码文本", "QR SVG / decoded text"),
    (
        "生成：输入要编码的文本；读取：输入 PNG Base64…",
        "Generate: enter text; read: enter PNG Base64…",
    ),
    ("包含连字符", "Include hyphens"),
    ("字母表", "Alphabet"),
    ("URL 安全字符集", "URL-safe alphabet"),
    ("消息", "Message"),
    ("HMAC 摘要", "HMAC digest"),
    ("输入消息文本…", "Enter the message…"),
    ("输入密钥…", "Enter the secret key…"),
    ("动态口令", "One-time password"),
    (
        "无需输入，填写 Base32 密钥后执行…",
        "No input needed; fill the Base32 secret and run…",
    ),
    ("Base32 密钥", "Base32 secret"),
    ("位数", "Digits"),
    ("周期（秒）", "Period (s)"),
    ("HOTP 计数器", "HOTP counter"),
    ("AES-256-GCM 结果", "AES-256-GCM result"),
    (
        "加密：明文；解密：Base64 信封…",
        "Encrypt: plaintext; decrypt: Base64 envelope…",
    ),
    ("密钥模式", "Key mode"),
    ("口令 / 密钥", "Passphrase / key"),
    ("口令或 256-bit 密钥", "Passphrase or 256-bit key"),
    ("图片路径或 Base64", "Image path or Base64"),
    ("模拟结果（PNG Base64）", "Simulation result (PNG Base64)"),
    (
        "输入 PNG/JPEG 文件路径或 Base64…",
        "Enter a PNG/JPEG path or Base64…",
    ),
    ("色盲类型", "Deficiency type"),
    ("转换结果（Base64）", "Converted result (Base64)"),
    (
        "输入图片文件路径或 Base64…",
        "Enter an image path or Base64…",
    ),
    ("目标格式", "Target format"),
    ("JPEG 质量", "JPEG quality"),
    ("PNG 路径或 Base64", "PNG path or Base64"),
    ("压缩结果（PNG Base64）", "Compressed result (PNG Base64)"),
    ("输入 PNG 文件路径或 Base64…", "Enter a PNG path or Base64…"),
    ("无损优化", "Lossless optimization"),
    ("图片元数据", "Image metadata"),
    ("视频路径", "Video path"),
    ("GIF 输出路径 / 说明", "GIF output path / notes"),
    (
        "输入视频文件路径（需要本机 ffmpeg 或受支持编码）…",
        "Enter a video path (Media Foundation on Windows or GIF input)…",
    ),
    ("开始时间（秒）", "Start (seconds)"),
    ("时长（秒）", "Duration (seconds)"),
    ("帧率", "Frame rate"),
    ("宽度", "Width"),
    ("输出路径", "Output path"),
    (
        "A / B 文本（用单独一行 --- 分隔）",
        "Text A / B (separate with a line containing ---)",
    ),
    ("差异结果", "Diff result"),
    ("左侧文本\n---\n右侧文本", "Left text\n---\nRight text"),
    ("HTML 导出", "HTML export"),
    ("输入 Markdown 源文本…", "Enter Markdown source…"),
    (
        "列表 A / B（用单独一行 --- 分隔）",
        "List A / B (separate with a line containing ---)",
    ),
    ("比对结果", "Comparison result"),
    ("A 列表\n---\nB 列表", "List A\n---\nList B"),
    ("区分大小写", "Case sensitive"),
    ("去除首尾空白", "Trim whitespace"),
    ("重复行结果", "Duplicate result"),
    ("粘贴多行文本…", "Paste multi-line text…"),
    ("动作", "Action"),
    ("文件夹路径", "Folder path"),
    ("分析结果", "Analysis result"),
    (
        "输入文件夹路径（如 D:\\DevTools\\project\\qraft）…",
        "Enter a folder path (e.g. D:\\DevTools\\project\\qraft)…",
    ),
    ("包含隐藏文件", "Include hidden files"),
    ("文本内容", "Text content"),
    ("文件内容 / 状态", "File content / status"),
    (
        "输入文本，配合下方路径打开或保存…",
        "Enter text and use the path below to open or save…",
    ),
    ("文件路径", "File path"),
    ("PDF 路径或 Base64", "PDF path or Base64"),
    ("PDF 结果", "PDF result"),
    (
        "读取：单个 PDF 路径/Base64；合并：每行一个路径…",
        "Read: one PDF path/Base64; merge: one path per line…",
    ),
    ("页码范围", "Page range"),
    ("输出文件", "Output file"),
    ("Office 文件路径或 Base64", "Office file path or Base64"),
    ("文档文本 / 表格", "Document text / tables"),
    (
        "输入 docx / xlsx / pptx 路径或 Base64…",
        "Enter a docx / xlsx / pptx path or Base64…",
    ),
    ("扩展名", "Extension"),
    ("Cron 表达式", "Cron expression"),
    ("执行计划", "Schedule"),
    ("包含秒（6 段）", "Include seconds (6 fields)"),
    ("未来次数", "Upcoming runs"),
    ("子网信息", "Subnet information"),
    ("转换结果", "Converted result"),
    ("JSON 数组或 CSV 文本…", "JSON array or CSV text…"),
    ("分隔符", "Delimiter"),
    ("CSV 首行是表头", "First CSV row is a header"),
    ("数字/布尔推断", "Infer numbers/booleans"),
    ("深度扁平化", "Deep flatten"),
    ("IP 信息", "IP information"),
    ("时间戳 / 日期", "Timestamp / date"),
    ("日期信息", "Date details"),
    (
        "1700000000 或 2026-12-16T12:00:00Z",
        "1700000000 or 2026-12-16T12:00:00Z",
    ),
    ("时区", "Time zone"),
    (
        "输入数字（如 255 / ff / 1010）…",
        "Enter a number (e.g. 255 / ff / 1010)…",
    ),
    ("源进制", "Source base"),
    ("目标进制", "Target base"),
    ("分组显示", "Grouped display"),
    ("JSON 数组", "JSON array"),
    ("颜色值", "Color value"),
    ("颜色格式", "Color formats"),
    ("#4cc2ff 或 rgb(76,194,255)…", "#4cc2ff or rgb(76,194,255)…"),
    ("输入格式", "Input format"),
    ("在这里输入内容…", "Type content here…"),
    ("清空输出", "Clear output"),
    ("打开工具", "Open a tool"),
    ("选择文件夹", "Choose folder"),
    ("文件过大", "File too large"),
    ("未命名.txt", "Untitled.txt"),
    ("新建", "New"),
    ("查找替换", "Find & Replace"),
    ("自动换行", "Word Wrap"),
    ("字号 -", "Font -"),
    ("字号 +", "Font +"),
    ("已选", "selected"),
    ("未保存", "Unsaved"),
    ("匹配", "matches"),
    ("查找", "Find"),
    ("替换为", "Replace with"),
    ("上一个", "Previous"),
    ("下一个", "Next"),
    ("替换", "Replace"),
    ("全部替换", "Replace All"),
    ("保存并关闭", "Save & Close"),
    ("不保存", "Don't Save"),
    ("未命名.md", "Untitled.md"),
    ("已复制 HTML", "HTML copied"),
    ("已导出 HTML", "HTML exported"),
    ("已导出 Markdown", "Markdown exported"),
    ("源码", "Source"),
    ("分屏", "Split"),
    ("预览", "Preview"),
    ("重命名", "Rename"),
    ("隐藏大纲", "Hide outline"),
    ("显示大纲", "Show outline"),
    ("分钟阅读", "min read"),
    ("标题", "Headings"),
    ("Markdown 源码", "Markdown source"),
    ("加粗", "Bold"),
    ("斜体", "Italic"),
    ("代码", "Code"),
    ("引用", "Quote"),
    ("复制 HTML", "Copy HTML"),
    ("导出 HTML", "Export HTML"),
    ("导出 Markdown", "Export Markdown"),
    ("暂无标题", "No headings"),
    ("大纲", "Outline"),
    ("文档名称", "Document name"),
    ("不支持的 Office 格式", "Unsupported Office format"),
    ("旧版二进制 Office 格式", "Legacy binary Office format"),
    (
        "请使用 Office 或 LibreOffice 另存为 docx / xlsx / pptx 后再打开；当前仅展示文本信息。",
        "Save it as docx / xlsx / pptx with Office or LibreOffice before opening; only text information is shown for now.",
    ),
    ("打开 Office 文件", "Open an Office file"),
    (
        "支持 docx / xlsx / pptx 等文档，可编辑段落与单元格并导出",
        "Supports docx / xlsx / pptx; edit paragraphs and cells, then export",
    ),
    ("未打开文档", "No document open"),
    ("复制文本", "Copy text"),
    ("导出文本", "Export text"),
    ("导出当前表 CSV", "Export sheet CSV"),
    ("工作表", "sheets"),
    ("幻灯片", "slides"),
    ("只读", "Read-only"),
    (
        "当前格式仅支持只读文本；docx / docm 可直接编辑段落并保存。",
        "This format is read-only; docx / docm paragraphs can be edited and saved.",
    ),
    ("空段落", "Empty paragraph"),
    ("工作簿没有工作表", "Workbook has no sheets"),
    ("单元格内容", "Cell content"),
    ("仅显示前", "Showing first"),
    ("列", "columns"),
    (
        "幻灯片数量超过上限，仅显示前部分。",
        "Too many slides; showing the first ones.",
    ),
    ("请输入标注文本", "Enter annotation text"),
    ("请选择至少两个 PDF 文件", "Select at least two PDF files"),
    ("打开 PDF 文件", "Open a PDF file"),
    (
        "支持多文档标签、页面渲染、表单与标注；也可将文件拖入窗口",
        "Multiple document tabs, page rendering, forms and annotations; drop files into the window",
    ),
    ("合并 PDF", "Merge PDFs"),
    ("缩小", "Zoom out"),
    ("放大", "Zoom in"),
    ("适合宽度", "Fit width"),
    ("上一页", "Previous page"),
    ("下一页", "Next page"),
    ("页面", "Page"),
    ("页", "pages"),
    ("表单域", "form fields"),
    ("标注", "annotations"),
    ("无法读取文本", "Unable to read text"),
    ("渲染中…", "Rendering…"),
    ("作者", "Author"),
    ("页面操作", "Page actions"),
    ("页码范围，如 1-3,5", "Page range, e.g. 1-3,5"),
    ("提取", "Extract"),
    ("导出当前页 PNG", "Export page PNG"),
    ("复制全文", "Copy all text"),
    ("表单", "Form"),
    ("便签", "Note"),
    ("高亮", "Highlight"),
    ("删除线", "Strikethrough"),
    ("标注文本", "Annotation text"),
    ("添加", "Add"),
    ("删除", "Delete"),
    ("在新窗口打开", "Open in new window"),
    ("样例", "Sample"),
    ("保存结果", "Save result"),
    ("没有可保存的输出", "Nothing to save"),
    ("界面缩放", "Interface scale"),
    ("字号档位", "Text size preset"),
    ("紧凑", "Compact"),
    ("标准", "Standard"),
    ("较大", "Large"),
    ("特大", "Extra large"),
    ("文件关联", "File associations"),
    ("已注册", "Registered"),
    ("未注册", "Not registered"),
    (
        "仅写入当前用户 HKCU\\Software\\Classes，不抢占默认打开方式，可随时撤销",
        "Only writes HKCU\\Software\\Classes for the current user; does not hijack defaults and can be undone",
    ),
    ("已注册文件关联", "File associations registered"),
    ("注册文件关联", "Register file associations"),
    ("已撤销文件关联", "File associations removed"),
    ("撤销文件关联", "Remove file associations"),
    ("当前版本", "Current version"),
    ("正在检查更新…", "Checking for updates…"),
    ("打开发布页", "Open releases page"),
    ("重新检查", "Check again"),
    (
        "仅访问 GitHub Releases latest.json",
        "Only requests GitHub Releases latest.json",
    ),
    ("已替换 {{count}} 处", "Replaced {{count}} occurrences"),
    (
        "是否保存对 {{count}} 的更改？",
        "Save changes to {{count}}?",
    ),
    (
        "Native Shell 0.10 · 无 WebView · 单进程",
        "Native Shell 0.10 · no WebView · single process",
    ),
    ("文件", "File"),
    ("调整分栏", "Resize panels"),
    ("文件分析", "File inspect"),
    ("图片", "Image"),
    ("音频", "Audio"),
    ("视频", "Video"),
    ("不限", "Unlimited"),
    ("8 位", "8-bit"),
    ("16 位", "16-bit"),
    ("32 位", "32-bit"),
    ("64 位", "64-bit"),
    ("CSS 名称", "CSS name"),
    ("有损量化", "Lossy"),
    ("快速（1）", "Fast (1)"),
    ("标准（2）", "Standard (2)"),
    ("高质量（4）", "High quality (4)"),
    ("极限（6）", "Extreme (6)"),
    ("255（最大）", "255 (max)"),
    ("URL 编码（URI）", "Encode URI"),
    ("自然排序行", "Natural sort lines"),
    ("打乱行序", "Shuffle lines"),
    ("本地时区", "Local timezone"),
    ("字母升序", "Alphabetical A→Z"),
    ("字母降序", "Alphabetical Z→A"),
    ("字母忽略大小写升序", "A→Z (ignore case)"),
    ("字母忽略大小写降序", "Z→A (ignore case)"),
    ("自然升序", "Natural ascending"),
    ("自然降序", "Natural descending"),
    ("长度升序", "Length ascending"),
    ("长度降序", "Length descending"),
    ("十六进制升序", "Hex ascending"),
    ("十六进制降序", "Hex descending"),
    ("反转键序", "Reverse keys"),
    ("随机键序", "Random keys"),
    ("整行", "Line"),
    ("子串（偏移/长度）", "Substring (offset/length)"),
    ("保留首个", "Keep first"),
    ("保留最后", "Keep last"),
    ("全部移除", "Remove all"),
    ("URL 安全", "URL-safe"),
    ("十六进制大小写", "Hex case"),
    ("Data URL 前缀", "Data URL prefix"),
    ("输入源", "Input source"),
    ("替换模板", "Replacement"),
    ("$1 / $& 等分组引用", "$1 / $& group references"),
    ("排序方式", "Sort mode"),
    ("转换为", "Convert to"),
    (
        "输入要计算哈希的文本（文件模式填路径）…",
        "Text to hash (or a file path in file mode)…",
    ),
    ("二维码 SVG / PNG / 解码文本", "QR SVG / PNG / decoded text"),
    (
        "生成：输入要编码的文本；读取：输入 PNG Base64 或文件路径…",
        "Generate: text to encode; Read: PNG Base64 or file path…",
    ),
    ("输出格式", "Output format"),
    ("校验码", "Verification code"),
    ("输入验证码进行校验", "Enter a code to verify"),
    ("JPEG / WebP 质量", "JPEG / WebP quality"),
    ("缩放比例（%）", "Scale (%)"),
    ("指定宽度（0=自动）", "Exact width (0 = auto)"),
    ("0 = 按比例", "0 = use scale"),
    ("背景合成", "Background composite"),
    ("背景色", "Background color"),
    ("压缩模式", "Compress mode"),
    ("压缩级别", "Compression level"),
    ("调色板颜色数", "Palette colors"),
    ("抖动", "Dithering"),
    ("忽略空白", "Ignore whitespace"),
    ("忽略大小写", "Ignore case"),
    ("忽略换行符", "Ignore line endings"),
    ("显示出现次数", "Show occurrence counts"),
    ("匹配模式", "Match mode"),
    ("子串偏移", "Substring offset"),
    ("子串长度", "Substring length"),
    ("去重策略", "Dedupe strategy"),
    ("包含唯一项", "Include uniques"),
    ("文件夹 / 文件路径", "Folder / file path"),
    ("使用正则", "Use regular expression"),
    ("位宽", "Bit width"),
    ("表格 / CSV / TSV", "Table / CSV / TSV"),
    ("首行作为表头", "First row as header"),
    (
        "检测到二进制文件，可能无法按文本正常显示",
        "Binary file detected; it may not display correctly as text",
    ),
];

/// nsh 侧使用、但 GPUI 生成表尚未收录的 dotted key（中英成对）。
const EXTRA_KEYS: &[(&str, &str, &str)] = &[
    ("settings.theme_mode", "主题模式", "Theme mode"),
    ("settings.accent_label", "自定义强调色", "Custom accent"),
    ("settings.accent_placeholder", "#RRGGBB", "#RRGGBB"),
    (
        "settings.font_family_hint",
        "留空使用系统字体",
        "Leave empty to use the system font",
    ),
    ("chrome.titlebar.tool", "当前工具", "Current tool"),
    (
        "tools.ip_parser.scope_ipv4_mapped",
        "IPv4 映射",
        "IPv4-mapped",
    ),
    ("tools.ip_parser.scope_unspecified", "未指定", "Unspecified"),
    (
        "tools.ip_parser.scope_unique_local",
        "唯一本地",
        "Unique local",
    ),
    (
        "tools.ip_parser.scope_documentation",
        "文档示例",
        "Documentation",
    ),
    ("tools.ip_parser.scope_teredo", "Teredo", "Teredo"),
    ("上移", "上移", "Move up"),
    ("下移", "下移", "Move down"),
    ("已恢复默认设置", "已恢复默认设置", "Defaults restored"),
];

fn lookup_extra_key(key: &str, lang: Lang) -> Option<&'static str> {
    EXTRA_KEYS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, zh, en)| match lang {
            Lang::ZhCn => *zh,
            Lang::EnUs => *en,
        })
}

/// 解析运行期字符串 key（TSX 传字符串，未命中回退原文）。
pub fn tr_key(key: &str) -> &str {
    match current() {
        Lang::ZhCn => lookup(zh_cn::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::ZhCn))
            .unwrap_or(key),
        Lang::EnUs => lookup(en_us::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::EnUs))
            .or_else(|| EXTRA.iter().find(|(zh, _)| *zh == key).map(|(_, en)| *en))
            .unwrap_or(key),
    }
}

/// 解析静态 key / 中文原文；en 模式逐级查表，未命中回退原文。
pub fn tr(key: &'static str) -> &'static str {
    match current() {
        Lang::ZhCn => lookup(zh_cn::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::ZhCn))
            .unwrap_or(key),
        Lang::EnUs => lookup(en_us::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::EnUs))
            .or_else(|| EXTRA.iter().find(|(zh, _)| *zh == key).map(|(_, en)| *en))
            .unwrap_or(key),
    }
}

/// 解析动态文案：`{{name}}` 占位符按顺序替换为参数。
pub fn tr_fmt(key: &'static str, args: &[&str]) -> String {
    let mut out = tr(key).to_owned();
    for arg in args {
        for marker in ["{{count}}", "{{query}}", "{{message}}", "{}"] {
            if let Some(index) = out.find(marker) {
                out.replace_range(index..index + marker.len(), arg);
                break;
            }
        }
    }
    out
}

/// 运行期字符串（错误/工具输出）：en 模式查表，未命中按 `{}` 模板匹配。
pub fn tr_dynamic(text: &str) -> String {
    if current() != Lang::EnUs {
        return text.to_owned();
    }
    if let Some(value) = lookup(en_us::KEYS, text) {
        return value.to_owned();
    }
    for (zh, en) in EXTRA {
        if *zh == text {
            return (*en).to_owned();
        }
    }
    text.to_owned()
}

/// 工具目录的本地化辅助。
pub fn pick<'a>(zh: &'a str, en: &'a str) -> &'a str {
    match current() {
        Lang::ZhCn => zh,
        Lang::EnUs => en,
    }
}

/// 指定语言的查表 + `{{name}}` 插值（供共享纯逻辑 `json_entity` 等调用）。
pub fn t_with(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = match lang {
        Lang::ZhCn => lookup(zh_cn::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::ZhCn))
            .unwrap_or(key)
            .to_owned(),
        Lang::EnUs => lookup(en_us::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::EnUs))
            .or_else(|| EXTRA.iter().find(|(zh, _)| *zh == key).map(|(_, en)| *en))
            .unwrap_or(key)
            .to_owned(),
    };
    for (name, value) in args {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// 语言是进程级全局标志：读写语言的用例串行执行，避免并行测试互相覆盖。
    static LANG_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn zh_table_has_gpui_keys() {
        assert!(lookup(zh_cn::KEYS, "chrome.welcome.greeting").is_some());
        assert!(lookup(en_us::KEYS, "chrome.welcome.greeting").is_some());
    }

    #[test]
    fn language_switch_changes_lookup() {
        let _guard = LANG_LOCK.lock().unwrap();
        set_language_flag(Lang::EnUs);
        assert_eq!(tr("chrome.welcome.greeting"), "Welcome to Qraft");
        set_language_flag(Lang::ZhCn);
        assert_ne!(tr("chrome.welcome.greeting"), "Welcome to Qraft");
    }

    #[test]
    fn extra_keys_are_bilingual() {
        let _guard = LANG_LOCK.lock().unwrap();
        set_language_flag(Lang::EnUs);
        assert_eq!(tr("执行"), "Run");
        set_language_flag(Lang::ZhCn);
        assert_eq!(tr("执行"), "执行");
    }

    #[test]
    fn fmt_replaces_first_placeholder() {
        let _guard = LANG_LOCK.lock().unwrap();
        set_language_flag(Lang::ZhCn);
        let out = tr_fmt("chrome.sidebar.search_empty", &["json"]);
        assert!(out.contains("json"));
    }
}
