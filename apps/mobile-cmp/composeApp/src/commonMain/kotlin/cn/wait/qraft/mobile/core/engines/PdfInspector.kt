package cn.wait.qraft.mobile.core.engines

/**
 * PDF 容器的轻量只读检查。
 *
 * 不依赖 Android PdfRenderer，纯 Kotlin 解析 `%PDF-` 头、`/Encrypt`、页数、
 * `/AcroForm` 与表单字段字典（`/T`、`/FT`、`/V`、`/Ff`）。用于在渲染前给出
 * 文档元数据，并在无法渲染的加密 PDF 上仍能展示只读字段信息。
 */
data class PdfFormField(
    val name: String,
    val type: String,
    val value: String? = null,
    val readOnly: Boolean = false,
)

data class PdfInspection(
    val version: String,
    val encrypted: Boolean,
    val pageCount: Int,
    val hasAcroForm: Boolean,
    val formFields: List<PdfFormField>,
)

object PdfInspector {
    private val headerRegex = Regex("%PDF-(\\d\\.\\d)")
    private val pageRegex = Regex("/Type\\s*/Page(?![a-zA-Z])")
    private val countRegex = Regex("/Count\\s+(\\d+)")
    private val encryptRegex = Regex("/Encrypt(?:\\s+\\d+\\s+\\d+\\s+R|\\s*<<)")
    private val objectRegex = Regex("\\d+\\s+\\d+\\s+obj\\b(.*?)endobj", RegexOption.DOT_MATCHES_ALL)
    private val fieldTypeRegex = Regex("/FT\\s*/(Tx|Btn|Ch|Sig)")
    private val nameRegex = Regex("/T\\s*(\\((?:\\\\.|[^\\\\()])*\\)|<[0-9A-Fa-f\\s]+>)")
    private val valueRegex = Regex("/V\\s*(\\((?:\\\\.|[^\\\\()])*\\)|<[0-9A-Fa-f\\s]+>|/[^\\s/<>\\[\\]()]+)")
    private val flagsRegex = Regex("/Ff\\s+(\\d+)")

    fun inspect(bytes: ByteArray): Result<PdfInspection> = runCatching { inspectOrThrow(bytes) }

    private fun inspectOrThrow(bytes: ByteArray): PdfInspection {
        val text = latin1(bytes)
        val header = headerRegex.find(text.take(1024))
            ?: error("不是有效的 PDF 文件（缺少 %PDF- 头）")
        val version = header.groupValues[1]
        val encrypted = encryptRegex.containsMatchIn(text)
        val pages = pageRegex.findAll(text).count().takeIf { it > 0 }
            ?: countRegex.findAll(text).mapNotNull { it.groupValues[1].toIntOrNull() }.maxOrNull()
            ?: 0
        val hasAcroForm = Regex("/AcroForm\\b").containsMatchIn(text)
        val fields = mutableListOf<PdfFormField>()
        val seen = mutableSetOf<String>()

        for (match in objectRegex.findAll(text)) {
            val body = match.groupValues[1]
            val typeMatch = fieldTypeRegex.find(body) ?: continue
            val nameMatch = nameRegex.find(body) ?: continue
            val name = decodePdfText(nameMatch.groupValues[1]).trim()
            if (name.isEmpty() || !seen.add(name)) continue
            val value = valueRegex.find(body)?.groupValues?.get(1)?.let(::decodePdfText)
            val flags = flagsRegex.find(body)?.groupValues?.get(1)?.toIntOrNull() ?: 0
            fields += PdfFormField(
                name = name,
                type = when (typeMatch.groupValues[1]) {
                    "Tx" -> "Text"
                    "Btn" -> "Button"
                    "Ch" -> "Choice"
                    "Sig" -> "Signature"
                    else -> typeMatch.groupValues[1]
                },
                value = value?.takeIf { it.isNotEmpty() },
                readOnly = flags and 1 == 1,
            )
        }

        return PdfInspection(
            version = version,
            encrypted = encrypted,
            pageCount = pages,
            hasAcroForm = hasAcroForm,
            formFields = fields,
        )
    }

    private fun latin1(bytes: ByteArray): String = buildString(bytes.size) {
        for (byte in bytes) append((byte.toInt() and 0xFF).toChar())
    }

    private fun decodePdfText(token: String): String {
        if (token.startsWith("/")) return token.substring(1)
        val raw: ByteArray = when {
            token.startsWith("(") && token.endsWith(")") -> decodeLiteral(token.substring(1, token.length - 1))
            token.startsWith("<") && token.endsWith(">") -> decodeHex(token.substring(1, token.length - 1))
            else -> token.encodeToByteArray()
        }
        return when {
            raw.size >= 2 && raw[0] == 0xFE.toByte() && raw[1] == 0xFF.toByte() -> utf16be(raw.copyOfRange(2, raw.size))
            else -> buildString(raw.size) { raw.forEach { append((it.toInt() and 0xFF).toChar()) } }
        }
    }

    private fun decodeLiteral(input: String): ByteArray {
        val out = mutableListOf<Byte>()
        var i = 0
        while (i < input.length) {
            val c = input[i]
            if (c != '\\') {
                out += c.code.toByte()
                i++
                continue
            }
            i++
            if (i >= input.length) break
            when (val esc = input[i]) {
                'n' -> { out += '\n'.code.toByte(); i++ }
                'r' -> { out += '\r'.code.toByte(); i++ }
                't' -> { out += '\t'.code.toByte(); i++ }
                'b' -> { out += '\b'.code.toByte(); i++ }
                'f' -> { out += 0x0C.toByte(); i++ }
                '(', ')', '\\' -> { out += esc.code.toByte(); i++ }
                '\r' -> {
                    i++
                    if (i < input.length && input[i] == '\n') i++
                }
                '\n' -> i++
                in '0'..'7' -> {
                    var value = 0
                    var digits = 0
                    while (i < input.length && digits < 3 && input[i] in '0'..'7') {
                        value = value * 8 + (input[i] - '0')
                        i++
                        digits++
                    }
                    out += (value and 0xFF).toByte()
                }
                else -> { out += esc.code.toByte(); i++ }
            }
        }
        return out.toByteArray()
    }

    private fun decodeHex(input: String): ByteArray {
        val cleaned = input.filter { !it.isWhitespace() }
        val bytes = mutableListOf<Byte>()
        var i = 0
        while (i < cleaned.length) {
            val hi = cleaned[i].digitToIntOrNull(16) ?: break
            val lo = cleaned.getOrNull(i + 1)?.digitToIntOrNull(16) ?: 0
            bytes += ((hi shl 4) or lo).toByte()
            i += 2
        }
        return bytes.toByteArray()
    }

    private fun utf16be(bytes: ByteArray): String = buildString(bytes.size / 2) {
        var i = 0
        while (i + 1 < bytes.size) {
            val code = ((bytes[i].toInt() and 0xFF) shl 8) or (bytes[i + 1].toInt() and 0xFF)
            append(code.toChar())
            i += 2
        }
    }
}
