package cn.wait.qraft.mobile.core

/**
 * 工具引擎错误文案的双语映射。
 *
 * 引擎保持纯函数、不感知界面语言，异常消息统一用中文源语言；界面在英文模式下通过
 * [localizeError] 映射为英文，未命中映射且仍含中文的错误降级为通用英文提示，避免中英混排。
 */
fun localizeError(message: String, language: AppLanguage): String {
    if (language != AppLanguage.En || message.none { it in '\u4e00'..'\u9fff' }) return message
    errorTranslations[message]?.let { return it }
    dynamicRules.firstNotNullOfOrNull { rule -> rule.match(message) }?.let { return it }
    return "Operation failed: check your input and try again."
}

private data class ErrorRule(val pattern: Regex, val translate: (MatchResult) -> String) {
    fun match(message: String): String? = pattern.matchEntire(message)?.let(translate)
}

private val dynamicRules = listOf(
    ErrorRule(Regex("^非法 Base64 字符：(.)$")) { "Invalid Base64 character: ${it.groupValues[1]}" },
    ErrorRule(Regex("^非法 Base32 字符：(.)$")) { "Invalid Base32 character: ${it.groupValues[1]}" },
    ErrorRule(Regex("^字符 '(.+)' 不是 (\\d+) 进制的有效数字$")) {
        "'${it.groupValues[1]}' is not a valid base-${it.groupValues[2]} digit"
    },
    ErrorRule(Regex("^数值超出 (\\d+) 位范围$")) { "Value exceeds the ${it.groupValues[1]}-bit range" },
    ErrorRule(Regex("^子网掩码不连续：(.+)$")) { "Non-contiguous subnet mask: ${it.groupValues[1]}" },
    ErrorRule(Regex("^'(.+)' 不是合法十进制数$")) { "'${it.groupValues[1]}' is not a valid decimal number" },
    ErrorRule(Regex("^IPv4 段不允许前导零：(.+)$")) {
        "IPv4 octets must not have leading zeros: ${it.groupValues[1]}"
    },
    ErrorRule(Regex("^'(.+)' 不是合法十六进制组$")) { "'${it.groupValues[1]}' is not a valid hex group" },
    ErrorRule(Regex("^'(.+)' 超出 16 位范围$")) { "'${it.groupValues[1]}' exceeds the 16-bit range" },
    ErrorRule(Regex("^非法的步进语法：(.+)$")) { "Invalid step syntax: ${it.groupValues[1]}" },
    ErrorRule(Regex("^非法步进：(.+)$")) { "Invalid step: ${it.groupValues[1]}" },
    ErrorRule(Regex("^范围起点大于终点：(.+)$")) { "Range start is after its end: ${it.groupValues[1]}" },
    ErrorRule(Regex("^Cron 字段没有有效值：(.+)$")) {
        "Cron field has no valid values: ${it.groupValues[1]}"
    },
    ErrorRule(Regex("^非法值：(.+)$")) { "Invalid value: ${it.groupValues[1]}" },
    ErrorRule(Regex("^(.+) 超出范围 (-?\\d+)–(-?\\d+)$")) {
        "${it.groupValues[1]} is outside the ${it.groupValues[2]}–${it.groupValues[3]} range"
    },
    ErrorRule(Regex("^不支持的 OTP 算法：(.+)$")) { "Unsupported OTP algorithm: ${it.groupValues[1]}" },
    ErrorRule(Regex("^不支持的 JWT 算法：(.+)$")) { "Unsupported JWT algorithm: ${it.groupValues[1]}" },
    ErrorRule(Regex("^正则表达式无效：(.+)$")) { "Invalid regular expression: ${it.groupValues[1]}" },
    ErrorRule(Regex("^文件超过检查上限（(\\d+) 字节）$")) {
        "File exceeds the inspection limit (${it.groupValues[1]} bytes)"
    },
    ErrorRule(Regex("^文件过大，超过 (.+) MB 读取上限$")) {
        "File is too large; the read limit is ${it.groupValues[1]} MB"
    },
    ErrorRule(Regex("^图片尺寸 (\\d+)×(\\d+) 超过 (\\d+)px 上限，请先缩小后再处理$")) {
        "Image size ${it.groupValues[1]}×${it.groupValues[2]} exceeds the ${it.groupValues[3]}px limit; resize it first"
    },
    ErrorRule(Regex("^表达式包含无法解析的内容：(.+)$")) {
        "Expression contains unparseable content: ${it.groupValues[1]}"
    },
    ErrorRule(Regex("^引号未闭合（位置 (\\d+)）$")) { "Unterminated quote (at ${it.groupValues[1]})" },
    ErrorRule(Regex("^原始字符串未闭合（位置 (\\d+)）$")) {
        "Unterminated raw string (at ${it.groupValues[1]})"
    },
    ErrorRule(Regex("^反引号字面量未闭合（位置 (\\d+)）$")) {
        "Unterminated backtick literal (at ${it.groupValues[1]})"
    },
    ErrorRule(Regex("^无法识别的字符 '(.+)'（位置 (\\d+)）$")) {
        "Unrecognized character '${it.groupValues[1]}' (at ${it.groupValues[2]})"
    },
    ErrorRule(Regex("^无效的 JSON 字面量：(.+)$")) { "Invalid JSON literal: ${it.groupValues[1]}" },
    ErrorRule(Regex("^无效的数字：(.+)$")) { "Invalid number: ${it.groupValues[1]}" },
    ErrorRule(Regex("^无法解析的表达式片段：(.+)（位置 (\\d+)）$")) {
        "Unparseable expression fragment: ${it.groupValues[1]} (at ${it.groupValues[2]})"
    },
    ErrorRule(Regex("^未知的 JMESPath 函数：(.+)$")) { "Unknown JMESPath function: ${it.groupValues[1]}" },
    ErrorRule(Regex("^([A-Za-z_][A-Za-z0-9_]*)\\(\\) 参数必须是字符串$")) {
        "${it.groupValues[1]}() expects a string argument"
    },
    ErrorRule(Regex("^([A-Za-z_][A-Za-z0-9_]*)\\(\\) 参数必须是数字$")) {
        "${it.groupValues[1]}() expects a numeric argument"
    },
    ErrorRule(Regex("^非法键名：(.+)$")) { "Invalid key name: ${it.groupValues[1]}" },
    ErrorRule(Regex("^第 (\\d+) 行第 (\\d+) 列：(.+)$")) {
        val detail = localizeError(it.groupValues[3], AppLanguage.En)
        "Line ${it.groupValues[1]}, column ${it.groupValues[2]}: $detail"
    },
    ErrorRule(Regex("^不支持的 PEM 证书块：(.+)$")) {
        "Unsupported PEM certificate block: ${it.groupValues[1]}"
    },
    ErrorRule(Regex("^ECDSA 签名长度应为 (\\d+) 字节$")) {
        "ECDSA signature must be ${it.groupValues[1]} bytes"
    },
    ErrorRule(Regex("^归属地服务返回 HTTP (\\d+)$")) {
        "Geolocation service returned HTTP ${it.groupValues[1]}"
    },
    ErrorRule(Regex("^不支持的调色板档位：(.+)$")) { "Unsupported palette profile: ${it.groupValues[1]}" },
    ErrorRule(Regex("^第 (\\d+) 行：(.+)$")) {
        "Line ${it.groupValues[1]}: ${localizeError(it.groupValues[2], AppLanguage.En)}"
    },
    ErrorRule(Regex("^未知错误：(.+)$")) { "Unknown error: ${it.groupValues[1]}" },
)

private val errorTranslations = mapOf(
    // —— 通用/窗口外的兜底提示 ——
    "保存失败" to "Save failed",
    "正则无效" to "Invalid regular expression",
    "请输入查找内容" to "Enter text to find",
    "处理失败" to "Operation failed",
    "读取失败" to "Read failed",
    "打开失败" to "Open failed",
    "解析失败" to "Parse failed",
    "转换失败" to "Conversion failed",
    "生成失败" to "Generation failed",
    "解码失败" to "Decode failed",
    "压缩失败" to "Compression failed",
    "打包失败" to "Packaging failed",
    "写入失败" to "Write failed",
    "校验失败" to "Validation failed",
    "比较失败" to "Comparison failed",
    "去重失败" to "Deduplication failed",
    "模拟失败" to "Simulation failed",
    "日期解析失败" to "Date parsing failed",
    "进制转换失败" to "Base conversion failed",
    "生成表格失败" to "Failed to build table",
    "颜色解析失败" to "Color parsing failed",
    "Cron 解析失败" to "Cron parsing failed",
    "IPv4 解析失败" to "IPv4 parsing failed",
    "IP 解析失败" to "IP parsing failed",
    "JSON 解析失败" to "JSON parsing failed",
    "JSON 处理失败" to "JSON processing failed",
    "SQL 格式化失败" to "SQL formatting failed",
    "XML 格式化失败" to "XML formatting failed",
    "YAML 格式化失败" to "YAML formatting failed",
    "TOML 格式化失败" to "TOML formatting failed",
    "哈希计算失败" to "Hash calculation failed",
    "HMAC 计算失败" to "HMAC calculation failed",
    "输出长度不能为负数" to "Output length must not be negative",
    "OTP 生成失败" to "OTP generation failed",
    "JWT 处理失败" to "JWT processing failed",
    "证书解析失败" to "Certificate parsing failed",
    "密钥解析失败" to "Key parsing failed",
    "AES 处理失败" to "AES operation failed",
    "图片解码失败" to "Image decode failed",
    "批量压缩失败" to "Batch compression failed",
    "PDF 处理失败" to "PDF processing failed",
    "读取 PDF 失败" to "Failed to read PDF",
    "解析 Office 文件失败" to "Failed to parse Office file",
    "导出 DOCX 失败" to "DOCX export failed",
    "PDF 导出失败" to "PDF export failed",
    "GIF 编码失败" to "GIF encoding failed",
    "无法读取视频" to "Cannot read video",
    "归属地查询失败" to "Geolocation lookup failed",
    "请输入合法的 IPv4 / IPv6 地址" to "Enter a valid IPv4 / IPv6 address",
    "无法读取文件" to "Cannot read file",
    "无法写入" to "Cannot write",
    "无法解码图片" to "Cannot decode image",
    "无法读取视频帧" to "Cannot read video frame",
    "未提取到视频帧" to "No video frames extracted",
    "未识别到二维码" to "No QR code found",
    "不是 otpauth:// URI" to "Not an otpauth:// URI",

    // —— 编解码/加密 ——
    "Base64 长度非法" to "Invalid Base64 length",
    "GZip 输入为空" to "GZip input is empty",
    "十六进制密钥长度必须为偶数" to "Hex key length must be even",
    "原始密钥不能为空" to "Raw key cannot be empty",
    "无法解析原始密钥：需为 64 位 hex 或 Base64" to "Cannot parse raw key: use 64-char hex or Base64",
    "原始密钥需为 256-bit（64 位 hex 或 32 字节 Base64）" to "Raw key must be 256-bit (64-char hex or 32-byte Base64)",
    "密文长度不足" to "Ciphertext is too short",
    "密钥/口令不能为空" to "Key or passphrase cannot be empty",
    "密钥长度必须大于 0" to "Key length must be greater than 0",
    "迭代次数必须大于 0" to "Iteration count must be greater than 0",
    "JWT 需要 header.payload.signature 三段" to "JWT must have header.payload.signature segments",
    "JWT header 不是合法 JSON" to "JWT header is not valid JSON",
    "JWT payload 不是合法 JSON" to "JWT payload is not valid JSON",
    "JWT header 必须是 JSON 对象" to "JWT header must be a JSON object",
    "JWT payload 必须是 JSON 对象" to "JWT payload must be a JSON object",
    "Payload 不是合法 JSON" to "Payload is not valid JSON",
    "Payload 必须是 JSON 对象" to "Payload must be a JSON object",
    "仅支持 totp / hotp" to "Only totp / hotp are supported",
    "otpauth URI 缺少 secret" to "otpauth URI is missing a secret",
    "otpauth digits 需在 6–8 之间" to "otpauth digits must be between 6 and 8",
    "otpauth period 必须大于 0" to "otpauth period must be greater than 0",
    "otpauth counter 不能为负" to "otpauth counter cannot be negative",
    "HOTP 计数器不能为负" to "HOTP counter cannot be negative",
    "HOTP 计数器需为非负整数" to "HOTP counter must be a non-negative integer",
    "OTP 位数需在 6–8 之间" to "OTP digits must be between 6 and 8",
    "证书内容为空" to "Certificate content is empty",
    "PEM 内容为空" to "PEM content is empty",
    "不是有效的 PEM / BASE64 证书" to "Not a valid PEM / BASE64 certificate",
    "未找到 X.509 证书" to "No X.509 certificate found",
    "私钥已加密，请输入口令后重试" to "Private key is encrypted; enter its passphrase and retry",
    "无法解密私钥：口令错误或 PEM 已损坏" to "Cannot decrypt private key: wrong passphrase or corrupted PEM",
    "签名私钥不能带口令加密，请使用未加密 PKCS#8" to "Signing key cannot be passphrase-encrypted; use unencrypted PKCS#8",
    "无法解析 PEM 私钥" to "Cannot parse PEM private key",
    "无法解析 PEM 公钥" to "Cannot parse PEM public key",
    "不支持的私钥 PEM 类型，请使用 PKCS#8 或 SEC1" to "Unsupported private key PEM type; use PKCS#8 or SEC1",
    "不支持的公钥 PEM 类型，请使用 X.509 SubjectPublicKeyInfo" to "Unsupported public key PEM type; use X.509 SubjectPublicKeyInfo",
    "无法解析 PEM 密钥；支持 X.509 SPKI、PKCS#8、EC SEC1 与 PKCS#1 RSA 公私钥" to "Cannot parse PEM key; supports X.509 SPKI, PKCS#8, EC SEC1 and PKCS#1 RSA keys",
    "ECDSA 签名结构无效" to "Invalid ECDSA signature structure",
    "无法解码 Authorization 头" to "Cannot decode Authorization header",

    // —— 转换器 ——
    "进制需在 2–36 之间" to "Base must be between 2 and 36",
    "位宽需为 8 / 16 / 32 / 64" to "Bit width must be 8 / 16 / 32 / 64",
    "无法识别的颜色格式" to "Unrecognized color format",
    "RGB 需要 3 或 4 个分量" to "RGB requires 3 or 4 components",
    "HSL 需要 3 或 4 个分量" to "HSL requires 3 or 4 components",
    "HSV 需要 3 或 4 个分量" to "HSV requires 3 or 4 components",
    "CMYK 需要 4 个分量" to "CMYK requires 4 components",
    "无法解析 IPv4 / CIDR" to "Cannot parse IPv4 / CIDR",
    "CIDR 前缀必须在 0–32 之间" to "CIDR prefix must be between 0 and 32",
    "CIDR 前缀必须是 0–32 的整数" to "CIDR prefix must be an integer between 0 and 32",
    "CIDR 前缀必须是 0–128 的整数" to "CIDR prefix must be an integer between 0 and 128",
    "IPv6 前缀必须在 0–128 之间" to "IPv6 prefix must be between 0 and 128",
    "IPv4 地址需要 4 段" to "IPv4 address requires 4 octets",
    "IPv4 每段需为 1–3 位数字" to "Each IPv4 octet must have 1–3 digits",
    "每段必须在 0–255 之间" to "Each octet must be between 0 and 255",
    "IPv6 地址需要包含冒号" to "IPv6 address must contain a colon",
    "IPv6 地址只能包含一个 '::'" to "IPv6 address can contain only one '::'",
    "IPv6 地址需要 8 组" to "IPv6 address requires 8 groups",
    "IP 地址格式无效" to "Invalid IP address format",
    "'::' 必须代表至少一组 0" to "'::' must represent at least one zero group",
    "执行次数需在 1–100 之间" to "Occurrence count must be between 1 and 100",
    "@reboot 不是时间调度表达式" to "@reboot is not a time-based schedule",
    "Cron 字段为空" to "Cron field is empty",
    "步进必须大于 0" to "Step must be greater than 0",
    "未来 5 年内没有匹配的执行时间" to "No matching execution time in the next 5 years",
    "请输入时间" to "Enter a time",
    "请输入数字" to "Enter a number",
    "请输入 IPv4 地址" to "Enter an IPv4 address",
    "请输入二维码内容" to "Enter QR code content",
    "请输入正则表达式" to "Enter a regular expression",

    // —— 格式化与文本 ——
    "'.' 后缺少字段名" to "Missing field name after '.'",
    "JSON 不能为空" to "JSON cannot be empty",
    "JSON 数组为空" to "JSON array is empty",
    "JSON 根节点必须是数组或对象" to "JSON root must be an array or object",
    "JSONPath 切片步长不能为 0" to "JSONPath slice step cannot be 0",
    "JSONPath 字段名为空" to "JSONPath field name is empty",
    "JSONPath 方括号未闭合" to "JSONPath bracket is not closed",
    "切片步长不能为 0" to "Slice step cannot be 0",
    "递归查询缺少字段名" to "Recursive query is missing a field name",
    "键路径为空" to "Key path is empty",
    "键不能为空" to "Key cannot be empty",
    "值不能为空" to "Value cannot be empty",
    "值包含非法字符 '='" to "Value contains an illegal '=' character",
    "XML 不能为空" to "XML cannot be empty",
    "XML 标签未闭合" to "XML tag is not closed",
    "XML 注释未闭合" to "XML comment is not closed",
    "XML CDATA 未闭合" to "XML CDATA is not closed",
    "XSD 不能为空" to "XSD cannot be empty",
    "CSV 为空" to "CSV is empty",
    "文本为空" to "Text is empty",
    "测试文本过长（上限 200000 字符）" to "Test text is too long (limit: 200000 characters)",
    "不允许使用 Tab 缩进" to "Tab indentation is not allowed",
    "缺少冒号" to "Missing colon",
    "缺少等号 '='" to "Missing '='",
    "缺少等号" to "Missing '='",
    "缩进不一致或存在多余内容" to "Inconsistent indentation or trailing content",
    "字符串未闭合" to "Unterminated string",
    "双引号未闭合" to "Unterminated double quote",
    "单引号未闭合" to "Unterminated single quote",
    "引号未闭合" to "Unterminated quote",
    "引号键未闭合" to "Unterminated quoted key",
    "多行字符串未闭合" to "Unterminated multiline string",
    "多行字符串存在多余内容" to "Trailing content after multiline string",
    "字符串后存在多余内容" to "Trailing content after string",
    "表头存在多余内容" to "Trailing content after table header",
    "表头缺少右括号" to "Table header is missing a closing bracket",
    "表头路径不能为空" to "Table header path is empty",
    "索引数量不足" to "Not enough indices",
    "括号或花括号未闭合" to "Unclosed parenthesis or brace",
    "闭合括号后存在多余内容" to "Trailing content after closing bracket",
    "数组缺少右方括号" to "Array is missing a closing bracket",
    "数组元素必须是对象" to "Array elements must be objects",
    "块标量缩进不足" to "Block scalar has insufficient indentation",
    "流式序列未闭合" to "Unclosed flow sequence",
    "流式序列缺少逗号或右方括号" to "Flow sequence is missing a comma or closing bracket",
    "流式映射未闭合" to "Unclosed flow mapping",
    "流式映射缺少冒号" to "Flow mapping is missing a colon",
    "流式映射缺少逗号或右花括号" to "Flow mapping is missing a comma or closing brace",
    "流式映射缺少键" to "Flow mapping is missing a key",
    "流式映射键为空" to "Flow mapping key is empty",
    "流式集合存在多余内容" to "Trailing content in flow collection",
    "流式集合括号未闭合" to "Flow collection bracket is not closed",
    "流式集合缺少值" to "Flow collection is missing a value",
    "流式集合缺少标量" to "Flow collection is missing a scalar",
    "内联表缺少值" to "Inline table is missing a value",
    "内联表缺少右花括号" to "Inline table is missing a closing brace",
    "内联表缺少等号" to "Inline table is missing '='",
    "紧凑映射解析失败" to "Failed to parse compact mapping",
    "表达式不完整" to "Expression is incomplete",
    "对象投影缺少字段名" to "Object projection is missing a field name",
    "无效的切片" to "Invalid slice",
    "无效的切片步长" to "Invalid slice step",
    "无效的索引" to "Invalid index",
    "索引缺失" to "Index is missing",
    "查询表达式不能为空" to "Query expression cannot be empty",

    // —— JSON/JMESPath ——
    "avg() 不能对空数组求平均" to "avg() cannot average an empty array",
    "avg() 参数必须是数字数组" to "avg() expects an array of numbers",
    "contains() 字符串查找值必须是字符串" to "contains() search value must be a string",
    "contains() 第一参数必须是数组或字符串" to "contains() first argument must be an array or string",
    "first() 参数必须是数组" to "first() expects an array",
    "join() 数组元素必须是字符串" to "join() array elements must be strings",
    "join() 第二参数必须是字符串数组" to "join() second argument must be an array of strings",
    "keys() 参数必须是对象" to "keys() expects an object",
    "last() 参数必须是数组" to "last() expects an array",
    "length() 参数必须是字符串、数组或对象" to "length() expects a string, array or object",
    "map() 第一参数必须是表达式引用 &expr" to "map() first argument must be an expression reference &expr",
    "map() 第二参数必须是数组" to "map() second argument must be an array",
    "max()/min() 仅支持同质数字或字符串数组" to "max()/min() support only homogeneous numeric or string arrays",
    "max()/min() 参数必须是数组" to "max()/min() expects an array",
    "max_by()/min_by() 第一参数必须是数组" to "max_by()/min_by() first argument must be an array",
    "max_by()/min_by() 第二参数必须是表达式引用 &expr" to "max_by()/min_by() second argument must be an expression reference &expr",
    "max_by()/min_by() 键值不能为空" to "max_by()/min_by() key value cannot be empty",
    "max_by()/min_by() 键值必须是同质数字或字符串" to "max_by()/min_by() key values must be homogeneous numbers or strings",
    "merge() 参数必须是对象" to "merge() expects objects",
    "reverse() 参数必须是数组或字符串" to "reverse() expects an array or string",
    "sort() 仅支持同质的数字或字符串数组" to "sort() supports only homogeneous numeric or string arrays",
    "sort() 参数必须是数组" to "sort() expects an array",
    "sort_by() 第一参数必须是数组" to "sort_by() first argument must be an array",
    "sort_by() 第二参数必须是表达式引用 &expr" to "sort_by() second argument must be an expression reference &expr",
    "sort_by() 键值不能为空" to "sort_by() key value cannot be empty",
    "sort_by() 键值必须是同质数字或字符串" to "sort_by() key values must be homogeneous numbers or strings",
    "sum() 参数必须是数字数组" to "sum() expects an array of numbers",
    "values() 参数必须是对象" to "values() expects an object",
    "Properties 根节点必须是对象" to "Properties root must be an object",
    "TOML 根节点必须是对象" to "TOML root must be an object",

    // —— 生成器 ——
    "长度需在 1–256 之间" to "Length must be between 1 and 256",
    "字母表至少需要 2 个字符" to "Alphabet must contain at least 2 characters",
    "密码长度需在 4–128 之间" to "Password length must be between 4 and 128",
    "长度不足以覆盖所选字符类型" to "Length is too short to include every selected character type",
    "至少选择一种字符类型" to "Select at least one character type",
    "段落数需在 1–20 之间" to "Paragraph count must be between 1 and 20",
    "每段句子数需在 1–12 之间" to "Sentences per paragraph must be between 1 and 12",

    // —— 图像/PDF/Office ——
    "文件太小，无法识别为图片" to "File is too small to be recognized as an image",
    "不支持的图片格式（支持 PNG / JPEG / WebP / GIF / BMP）" to "Unsupported image format (PNG / JPEG / WebP / GIF / BMP supported)",
    "PNG IHDR 缺失或损坏" to "PNG IHDR is missing or corrupted",
    "GIF 头截断" to "GIF header is truncated",
    "GIF 至少需要一帧" to "GIF requires at least one frame",
    "WebP 文件不完整" to "WebP file is incomplete",
    "未找到 WebP 图像数据（VP8/VP8L/VP8X）" to "No WebP image data found (VP8/VP8L/VP8X)",
    "BMP 文件不完整" to "BMP file is incomplete",
    "图片尺寸无效" to "Invalid image dimensions",
    "像素数量不足" to "Not enough pixels",
    "调色板数量无效" to "Invalid palette count",
    "调色板颜色数需在 2–256 之间" to "Palette color count must be between 2 and 256",
    "请选择 PNG 文件" to "Select PNG files",
    "请选择 docx / xlsx / pptx 文件" to "Select a docx / xlsx / pptx file",
    "不是有效的 PDF 文件（缺少 %PDF- 头）" to "Not a valid PDF (missing %PDF- header)",
    "无法打开 PDF 文件" to "Cannot open PDF file",
    "加密 PDF 暂不支持填写" to "Encrypted PDFs cannot be filled yet",
    "加密 PDF 暂不支持编辑" to "Encrypted PDFs cannot be edited yet",
    "docx 缺少 document.xml" to "docx is missing document.xml",
    "docx 缺少 word/document.xml" to "docx is missing word/document.xml",
    "xlsx 缺少工作表" to "xlsx has no worksheets",
    "无法读取工作表" to "Cannot read worksheet",
    "二维码矩阵不能为空" to "QR matrix cannot be empty",
    "二维码矩阵行宽不一致" to "QR matrix rows have inconsistent width",
    "二维码边距与模块尺寸非法" to "Invalid QR margin or module size",
    "压缩包内单个文件过大" to "A single archive entry is too large",
    "压缩包条目过多" to "Archive has too many entries",
    "压缩包解压后体积过大" to "Archive expands beyond the size limit",
    "偏移与长度必须是非负整数。" to "Offset and length must be non-negative integers.",
)
