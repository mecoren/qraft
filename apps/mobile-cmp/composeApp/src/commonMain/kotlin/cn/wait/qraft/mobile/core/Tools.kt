package cn.wait.qraft.mobile.core

/**
 * 工具目录与分类。
 *
 * 目录与桌面端 `apps/desktop-tauri/src/lib/tool-catalog.ts` 保持同一 id、同一分类、
 * 同一中英文名称。id 是收藏/最近使用的持久化引用，发布后不得改名。
 */

data class LText(val zh: String, val en: String)

enum class ToolCategory(
    val key: String,
    val label: LText,
    val glyph: String,
) {
    Encoder("encoder", LText("编解码", "Codec"), "64"),
    Tester("tester", LText("测试", "Tester"), "Rx"),
    Formatter("formatter", LText("格式化", "Format"), "{ }"),
    Generator("generator", LText("生成器", "Generate"), "#"),
    Graphic("graphic", LText("图像", "Image"), "IMG"),
    Editor("editor", LText("编辑器", "Editor"), "TXT"),
    Text("text", LText("文本", "Text"), "Aa"),
    Converter("converter", LText("转换", "Convert"), "↔"),
}

data class ToolSpec(
    val id: String,
    val name: LText,
    val description: LText,
    val category: ToolCategory,
    val glyph: String,
    val keywords: List<String> = emptyList(),
) {
    val isSpecial: Boolean get() = id == "settings" || id == "extensions"
}

val CATEGORIES: List<ToolCategory> = ToolCategory.entries

val TOOL_CATALOG: List<ToolSpec> = listOf(
    // —— 编解码器 ——
    ToolSpec(
        id = "base64_codec",
        name = LText("Base64 转换器", "Base64 Converter"),
        description = LText(
            "文本 / 文件与 Base64 互转，支持 Hex、ASCII、URL 安全与 Basic Auth 解码",
            "Convert text / files to and from Base64, with Hex, ASCII, URL-safe and Basic Auth decoding",
        ),
        category = ToolCategory.Encoder,
        glyph = "64",
        keywords = listOf("base64", "encode", "decode", "hex", "ascii", "url", "编码", "解码"),
    ),
    ToolSpec(
        id = "certificate_decoder",
        name = LText("证书解码", "Certificate Decoder"),
        description = LText("解析 X.509 证书的主体、签发者、有效期与指纹", "Decode an X.509 certificate"),
        category = ToolCategory.Encoder,
        glyph = "X5",
        keywords = listOf("certificate", "x509", "pem", "证书", "ssl"),
    ),
    ToolSpec(
        id = "public_key_decoder",
        name = LText("公钥解析器", "Public Key Decoder"),
        description = LText("解析 PEM 公钥/私钥的结构信息与指纹", "Inspect PEM public/private keys and fingerprints"),
        category = ToolCategory.Encoder,
        glyph = "PK",
        keywords = listOf("public key", "private key", "rsa", "ec", "ed25519", "pem", "公钥", "私钥"),
    ),
    ToolSpec(
        id = "gzip_codec",
        name = LText("GZip 压缩 / 解压", "GZip Compress / Decompress"),
        description = LText("把文本压缩为 GZip 或解压 Base64 形式的 GZip 数据", "Compress or decompress GZip text"),
        category = ToolCategory.Encoder,
        glyph = "Gz",
        keywords = listOf("gzip", "zip", "压缩", "解压"),
    ),
    ToolSpec(
        id = "html_codec",
        name = LText("HTML 编解码器", "HTML Encoder / Decoder"),
        description = LText(
            "编码和解码 HTML 命名/数字实体（约 190 个命名实体，支持非 ASCII 转十六进制）",
            "Encode and decode HTML named / numeric entities (about 190 named entities, ASCII hex escaping)",
        ),
        category = ToolCategory.Encoder,
        glyph = "<",
        keywords = listOf("html", "entity", "实体", "转义", "html5"),
    ),
    ToolSpec(
        id = "jwt_parser",
        name = LText("JWT 编解码器", "JWT Encoder / Decoder"),
        description = LText(
            "解码、校验或签名 JSON Web Token（HS / RS / ES / EdDSA）",
            "Decode, verify or sign JSON Web Tokens (HS / RS / ES / EdDSA)",
        ),
        category = ToolCategory.Encoder,
        glyph = "JWT",
        keywords = listOf("jwt", "token", "令牌", "eddsa"),
    ),
    ToolSpec(
        id = "basic_auth_generator",
        name = LText("Basic Auth 生成器", "Basic Auth Generator"),
        description = LText("由用户名密码生成 Authorization 请求头（UTF-8 安全）", "Build an Authorization header from credentials"),
        category = ToolCategory.Encoder,
        glyph = "BA",
        keywords = listOf("basic auth", "authorization", "认证", "请求头"),
    ),
    ToolSpec(
        id = "aes_crypto",
        name = LText("AES 加解密", "AES Encrypt / Decrypt"),
        description = LText("AES-256-GCM 文本加解密，支持口令派生或原始密钥", "AES-256-GCM with PBKDF2 passphrase or raw key"),
        category = ToolCategory.Encoder,
        glyph = "AES",
        keywords = listOf("aes", "gcm", "encrypt", "decrypt", "加密", "解密"),
    ),

    // —— 测试工具 ——
    ToolSpec(
        id = "regex_tester",
        name = LText("正则表达式测试", "Regex Tester"),
        description = LText("验证正则表达式，高亮匹配与捕获组", "Validate regex patterns with matches and groups"),
        category = ToolCategory.Tester,
        glyph = ".*",
        keywords = listOf("regex", "regexp", "正则"),
    ),
    ToolSpec(
        id = "xml_xsd_tester",
        name = LText("XML / XSD 校验", "XML / XSD Tester"),
        description = LText("通过 XSD 约束校验 XML 数据", "Validate XML against an XSD schema"),
        category = ToolCategory.Tester,
        glyph = "XSD",
        keywords = listOf("xml", "xsd", "schema", "校验"),
    ),

    // —— 格式化工具 ——
    ToolSpec(
        id = "json_formatter",
        name = LText("JSON 格式化器", "JSON Formatter"),
        description = LText("格式化、压缩、排序、转义 JSON，生成 TypeScript 接口", "Format, minify, sort JSON and generate TypeScript types"),
        category = ToolCategory.Formatter,
        glyph = "{ }",
        keywords = listOf("json", "format", "beautify", "minify", "排序", "typescript"),
    ),
    ToolSpec(
        id = "sql_formatter",
        name = LText("SQL 格式化器", "SQL Formatter"),
        description = LText("格式化 SQL 语句，关键字大写与缩进可调", "Format SQL statements"),
        category = ToolCategory.Formatter,
        glyph = "SQL",
        keywords = listOf("sql", "format", "数据库"),
    ),
    ToolSpec(
        id = "xml_formatter",
        name = LText("XML 格式化器", "XML Formatter"),
        description = LText("格式化或精简 XML 数据", "Format or minify XML data"),
        category = ToolCategory.Formatter,
        glyph = "XML",
        keywords = listOf("xml", "format", "beautify"),
    ),
    ToolSpec(
        id = "yaml_formatter",
        name = LText("YAML 格式化器", "YAML Formatter"),
        description = LText("格式化或压缩 YAML，保留注释与多文档结构", "Format or minify YAML, preserving comments"),
        category = ToolCategory.Formatter,
        glyph = "YML",
        keywords = listOf("yaml", "yml", "format", "配置文件"),
    ),
    ToolSpec(
        id = "toml_formatter",
        name = LText("TOML 格式化器", "TOML Formatter"),
        description = LText("格式化 TOML，保留注释与表的层级结构", "Format TOML, preserving comments and tables"),
        category = ToolCategory.Formatter,
        glyph = "TML",
        keywords = listOf("toml", "format", "配置文件"),
    ),

    // —— 生成器 ——
    ToolSpec(
        id = "hash_calculator",
        name = LText("哈希 / 校验和", "Hash / Checksum"),
        description = LText(
            "计算文本或文件的 MD5、SHA-1/256/384/512、BLAKE3 与 CRC32",
            "Compute MD5, SHA-1/256/384/512, BLAKE3 and CRC32 for text or files",
        ),
        category = ToolCategory.Generator,
        glyph = "#",
        keywords = listOf("hash", "md5", "sha", "blake3", "checksum", "哈希", "校验"),
    ),
    ToolSpec(
        id = "hmac_generator",
        name = LText("HMAC 生成器", "HMAC Generator"),
        description = LText("以密钥计算 HMAC 摘要（SHA-1/224/256/384/512）", "Compute HMAC digests with a secret key"),
        category = ToolCategory.Generator,
        glyph = "HM",
        keywords = listOf("hmac", "signature", "签名", "摘要"),
    ),
    ToolSpec(
        id = "lorem_ipsum",
        name = LText("乱数假文生成器", "Lorem Ipsum Generator"),
        description = LText("生成段落、句子或单词形式的占位文本", "Generate placeholder filler text"),
        category = ToolCategory.Generator,
        glyph = "Li",
        keywords = listOf("lorem", "ipsum", "占位", "假文"),
    ),
    ToolSpec(
        id = "password_generator",
        name = LText("密码生成器", "Password Generator"),
        description = LText("按长度与字符集生成高强度随机密码", "Generate strong random passwords"),
        category = ToolCategory.Generator,
        glyph = "***",
        keywords = listOf("password", "密码", "随机"),
    ),
    ToolSpec(
        id = "qrcode_tool",
        name = LText("二维码工具", "QR Code Tool"),
        description = LText("从文本生成二维码并导出 PNG / SVG；可识别图片中的二维码", "Generate QR codes, export PNG / SVG, or read them from images"),
        category = ToolCategory.Generator,
        glyph = "QR",
        keywords = listOf("qrcode", "qr", "svg", "二维码"),
    ),
    ToolSpec(
        id = "uuid_generator",
        name = LText("UUID 生成器", "UUID Generator"),
        description = LText("生成 v1、v4（GUID）与 v7 版本 UUID", "Generate UUID v1, v4 and v7"),
        category = ToolCategory.Generator,
        glyph = "ID",
        keywords = listOf("uuid", "guid"),
    ),
    ToolSpec(
        id = "ulid_generator",
        name = LText("ULID 生成器", "ULID Generator"),
        description = LText("生成按时间排序的 26 位 ULID", "Generate time-sortable 26-character ULIDs"),
        category = ToolCategory.Generator,
        glyph = "UL",
        keywords = listOf("ulid", "sortable id", "有序 id"),
    ),
    ToolSpec(
        id = "nanoid_generator",
        name = LText("NanoID 生成器", "NanoID Generator"),
        description = LText("生成 URL 安全的短标识符，字母表与长度可调", "Generate URL-safe NanoIDs with custom alphabet and size"),
        category = ToolCategory.Generator,
        glyph = "NID",
        keywords = listOf("nanoid", "标识符", "随机 id"),
    ),
    ToolSpec(
        id = "otp_generator",
        name = LText("OTP 动态口令", "OTP Tool"),
        description = LText("由 Base32 密钥生成 TOTP / HOTP 动态口令并校验", "Generate and verify TOTP / HOTP codes"),
        category = ToolCategory.Generator,
        glyph = "OTP",
        keywords = listOf("otp", "totp", "hotp", "2fa", "动态口令"),
    ),

    // —— 图像处理 ——
    ToolSpec(
        id = "color_blindness_simulator",
        name = LText("色盲模拟器", "Color Blindness Simulator"),
        description = LText("在图片上模拟红色盲、绿色盲、蓝黄色盲与全色盲", "Simulate color blindness on images"),
        category = ToolCategory.Graphic,
        glyph = "CB",
        keywords = listOf("color", "blind", "色盲", "色弱", "无障碍"),
    ),
    ToolSpec(
        id = "image_converter",
        name = LText("图片格式转换器", "Image Converter"),
        description = LText("在 PNG / JPEG / WebP 之间转换图片", "Convert images between PNG / JPEG / WebP"),
        category = ToolCategory.Graphic,
        glyph = "IMG",
        keywords = listOf("image", "png", "jpeg", "webp", "转换"),
    ),
    ToolSpec(
        id = "png_compressor",
        name = LText("PNG 压缩器", "PNG Compressor"),
        description = LText("自适应滤波无损重编码与调色板量化，展示前后体积", "Adaptive-filter lossless re-encode and palette quantization with before/after sizes"),
        category = ToolCategory.Graphic,
        glyph = "PNG",
        keywords = listOf("png", "compress", "压缩", "图片优化"),
    ),
    ToolSpec(
        id = "image_metadata",
        name = LText("图片元数据", "Image Metadata"),
        description = LText("查看 PNG / JPEG / WebP / GIF / BMP 容器与 EXIF / GPS 元数据", "Inspect PNG / JPEG / WebP / GIF / BMP metadata including EXIF and GPS"),
        category = ToolCategory.Graphic,
        glyph = "EXIF",
        keywords = listOf("image", "metadata", "exif", "元数据"),
    ),
    ToolSpec(
        id = "video_to_gif",
        name = LText("视频转 GIF", "Video to GIF"),
        description = LText("把视频片段转为 GIF，起始、时长、帧率与宽度可调", "Convert a video clip to GIF with start, duration, FPS and width"),
        category = ToolCategory.Graphic,
        glyph = "GIF",
        keywords = listOf("video", "gif", "视频", "动图"),
    ),

    // —— 文本处理 ——
    ToolSpec(
        id = "json_minifier",
        name = LText("文本处理工具", "Text Utilities"),
        description = LText("转义、去空格、URL 编解码、大小写与排序去重，并统计字符/单词/行", "Escape, trim, URL codec, case conversion, sort/dedupe and statistics"),
        category = ToolCategory.Text,
        glyph = "Aa",
        keywords = listOf("text", "文本", "escape", "url encode", "unicode", "统计", "大小写"),
    ),
    ToolSpec(
        id = "text_compare",
        name = LText("文本比较", "Text Comparer"),
        description = LText("逐行比较两段文本，高亮增删", "Compare two texts line by line"),
        category = ToolCategory.Text,
        glyph = "≠",
        keywords = listOf("diff", "compare", "比较", "对比"),
    ),
    ToolSpec(
        id = "markdown_editor",
        name = LText("Markdown 编辑器", "Markdown Editor"),
        description = LText("编辑 Markdown 并实时预览，导出 HTML", "Edit Markdown with live preview and HTML export"),
        category = ToolCategory.Text,
        glyph = "MD",
        keywords = listOf("markdown", "md", "编辑", "预览"),
    ),
    ToolSpec(
        id = "list_comparer",
        name = LText("列表比对器", "List Comparer"),
        description = LText("比较两个列表，输出交集、差集与并集", "Compare two lists: intersection, difference, union"),
        category = ToolCategory.Text,
        glyph = "≡",
        keywords = listOf("list", "compare", "列表", "比对"),
    ),
    ToolSpec(
        id = "duplicate_detector",
        name = LText("重复行检测器", "Duplicate Line Detector"),
        description = LText("检测重复行并按策略去重", "Find duplicate lines and deduplicate"),
        category = ToolCategory.Text,
        glyph = "Dup",
        keywords = listOf("duplicate", "dedupe", "去重", "重复行"),
    ),
    ToolSpec(
        id = "folder_analyzer",
        name = LText("文件夹分析器", "Folder Analyzer"),
        description = LText("统计文件夹类型分布与文本行数，支持文件名与内容搜索（只读）", "Analyze folder types and text counts, search file names and contents"),
        category = ToolCategory.Text,
        glyph = "DIR",
        keywords = listOf("folder", "file", "stats", "search", "grep", "分析", "统计"),
    ),

    // —— 编辑器 ——
    ToolSpec(
        id = "text_editor",
        name = LText("文本编辑器", "Text Editor"),
        description = LText("多标签文本编辑，打开与保存本地文件", "Multi-tab text editing with local file support"),
        category = ToolCategory.Editor,
        glyph = "TXT",
        keywords = listOf("editor", "text", "编辑器", "代码", "tab"),
    ),
    ToolSpec(
        id = "pdf_editor",
        name = LText("PDF 编辑器", "PDF Editor"),
        description = LText("阅读、缩放 PDF，填写 AcroForm 表单、叠加文本/便签/高亮/删除线批注并另存副本", "Read and zoom PDFs, fill AcroForm fields, overlay text/note/highlight/strike annotations and save a copy"),
        category = ToolCategory.Editor,
        glyph = "PDF",
        keywords = listOf("pdf", "表单", "acroform", "批注", "annotate", "阅读", "文档", "编辑"),
    ),
    ToolSpec(
        id = "office_editor",
        name = LText("Office 工具", "Office Viewer"),
        description = LText("docx 分页预览与段落编辑导出、xlsx 表格编辑导出与 pptx 文本预览", "docx paginated preview with paragraph editing/export, xlsx sheet editing/export and pptx preview"),
        category = ToolCategory.Editor,
        glyph = "DOC",
        keywords = listOf("office", "word", "excel", "docx", "xlsx", "pptx", "文档", "表格"),
    ),

    // —— 转换器 ——
    ToolSpec(
        id = "cron_parser",
        name = LText("Cron 表达式解析器", "Cron Parser"),
        description = LText("解析 Cron 表达式并计算下次执行时间", "Parse cron expressions and next run times"),
        category = ToolCategory.Converter,
        glyph = "Cron",
        keywords = listOf("cron", "schedule", "定时", "计划"),
    ),
    ToolSpec(
        id = "ipv4_subnet_calculator",
        name = LText("IPv4 子网计算器", "IPv4 Subnet Calculator"),
        description = LText("由 IP/CIDR 计算网络、掩码、广播地址与主机范围", "Compute network, netmask, broadcast and host range"),
        category = ToolCategory.Converter,
        glyph = "/24",
        keywords = listOf("subnet", "cidr", "netmask", "子网掩码"),
    ),
    ToolSpec(
        id = "json_csv_converter",
        name = LText("JSON ↔ CSV 转换器", "JSON ↔ CSV Converter"),
        description = LText("JSON 数组与 CSV 表格双向转换（RFC 4180）", "Convert between JSON arrays and CSV (RFC 4180)"),
        category = ToolCategory.Converter,
        glyph = "CSV",
        keywords = listOf("csv", "excel", "表格", "tsv"),
    ),
    ToolSpec(
        id = "ip_parser",
        name = LText("IP 地址解析器", "IP Address Parser"),
        description = LText("解析 IPv4/IPv6 与 CIDR，并可手动查询归属地、运营商、ASN 与时区", "Analyze IPv4/IPv6 and CIDR, with on-demand geolocation, ISP, ASN and timezone lookup"),
        category = ToolCategory.Converter,
        glyph = "IP",
        keywords = listOf("ip", "ipv4", "ipv6", "cidr", "子网"),
    ),
    ToolSpec(
        id = "timestamp_converter",
        name = LText("日期转换器", "Date Converter"),
        description = LText("时间戳与可读日期互转，支持时区与毫秒", "Convert timestamps and readable dates"),
        category = ToolCategory.Converter,
        glyph = "TS",
        keywords = listOf("timestamp", "date", "时间戳", "日期"),
    ),
    ToolSpec(
        id = "number_base_converter",
        name = LText("进制转换器", "Number Base Converter"),
        description = LText("在 2–36 进制之间转换整数，显示分组结果", "Convert integers between bases 2 and 36"),
        category = ToolCategory.Converter,
        glyph = "0x",
        keywords = listOf("number", "base", "进制", "二进制", "十六进制"),
    ),
    ToolSpec(
        id = "json_array_table",
        name = LText("JSON 数组到表格", "JSON Array to Table"),
        description = LText("将 JSON 数组转成表格，导出 CSV 或 TSV", "Convert a JSON array into a table"),
        category = ToolCategory.Converter,
        glyph = "Tbl",
        keywords = listOf("json", "table", "csv", "tsv", "表格"),
    ),
    ToolSpec(
        id = "color_converter",
        name = LText("颜色转换器", "Color Converter"),
        description = LText("HEX / RGB / HSL / HSV / CMYK 颜色互转", "Convert between HEX / RGB / HSL / HSV / CMYK"),
        category = ToolCategory.Converter,
        glyph = "RGB",
        keywords = listOf("color", "hex", "rgb", "hsl", "颜色"),
    ),

    // —— 应用页面 ——
    ToolSpec(
        id = "extensions",
        name = LText("管理扩展", "Manage Extensions"),
        description = LText("查看 Qraft 扩展能力与移动端支持状态", "Inspect extension capabilities and mobile support"),
        category = ToolCategory.Generator,
        glyph = "Ext",
        keywords = listOf("extension", "扩展", "插件"),
    ),
    ToolSpec(
        id = "settings",
        name = LText("设置", "Settings"),
        description = LText("自定义外观、语言与本地数据", "Customize appearance, language and local data"),
        category = ToolCategory.Generator,
        glyph = "⚙",
        keywords = listOf("settings", "设置", "主题"),
    ),
)

val TOOL_ONLY_CATALOG: List<ToolSpec> = TOOL_CATALOG.filterNot { it.isSpecial }

private val byId = TOOL_CATALOG.associateBy { it.id }

fun toolById(id: String): ToolSpec? = byId[id]

private data class ToolSearchEntry(
    val tool: ToolSpec,
    val nameZh: String,
    val nameEn: String,
    val descZh: String,
    val descEn: String,
    val keywords: List<String>,
    val haystack: String,
)

/** 目录与关键词在首次搜索时预计算一次（避免拖慢冷启动），输入时只做匹配。 */
private val SEARCH_INDEX: List<ToolSearchEntry> by lazy {
    TOOL_CATALOG.map { tool ->
        val haystack = buildString {
            append(tool.name.zh).append(' ').append(tool.name.en).append(' ')
            append(tool.description.zh).append(' ').append(tool.description.en)
            if (tool.keywords.isNotEmpty()) append(' ').append(tool.keywords.joinToString(" "))
        }.lowercase()
        ToolSearchEntry(
            tool = tool,
            nameZh = tool.name.zh.lowercase(),
            nameEn = tool.name.en.lowercase(),
            descZh = tool.description.zh.lowercase(),
            descEn = tool.description.en.lowercase(),
            keywords = tool.keywords.map { it.lowercase() },
            haystack = haystack,
        )
    }
}

fun searchTools(query: String, language: AppLanguage): List<ToolSpec> {
    val q = query.trim().lowercase()
    if (q.isEmpty()) return TOOL_CATALOG
    val english = language == AppLanguage.En
    return SEARCH_INDEX.mapNotNull { entry ->
        val name = if (english) entry.nameEn else entry.nameZh
        val otherName = if (english) entry.nameZh else entry.nameEn
        val description = if (english) entry.descEn else entry.descZh
        val score = when {
            name == q || otherName == q -> 100
            name.startsWith(q) -> 80
            name.contains(q) -> 60
            entry.keywords.any { it.contains(q) } -> 45
            description.contains(q) -> 30
            entry.haystack.contains(q) -> 20
            else -> 0
        }
        if (score > 0) entry.tool to score else null
    }.sortedByDescending { it.second }.map { it.first }
}
