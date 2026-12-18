package cn.wait.qraft.mobile.core.engines

/**
 * 编解码与文本处理引擎：全部为纯函数，可在 JVM 单测中直接验证。
 * 不使用平台 API，保证相同输入得到相同输出。
 */

object Base64Codec {
    private const val STD = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    private const val URL = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"

    fun encode(data: ByteArray, urlSafe: Boolean = false, padding: Boolean = true): String {
        val alphabet = if (urlSafe) URL else STD
        val out = StringBuilder((data.size + 2) / 3 * 4)
        var i = 0
        while (i < data.size) {
            val b0 = data[i].toInt() and 0xFF
            val b1 = if (i + 1 < data.size) data[i + 1].toInt() and 0xFF else 0
            val b2 = if (i + 2 < data.size) data[i + 2].toInt() and 0xFF else 0
            out.append(alphabet[b0 shr 2])
            out.append(alphabet[((b0 and 0x03) shl 4) or (b1 shr 4)])
            if (i + 1 < data.size) {
                out.append(alphabet[((b1 and 0x0F) shl 2) or (b2 shr 6)])
            } else if (padding) {
                out.append('=')
            }
            if (i + 2 < data.size) {
                out.append(alphabet[b2 and 0x3F])
            } else if (padding) {
                out.append('=')
            }
            i += 3
        }
        return out.toString()
    }

    fun decode(text: String, urlSafe: Boolean = false): ByteArray {
        val cleaned = text.filterNot { it.isWhitespace() }.trimEnd('=')
        require(cleaned.length % 4 != 1) { "Base64 长度非法" }
        val alphabet = if (urlSafe || '-' in cleaned || '_' in cleaned) URL else STD
        val out = ByteArray(cleaned.length * 6 / 8)
        var buffer = 0
        var bits = 0
        var index = 0
        for (c in cleaned) {
            val value = alphabet.indexOf(c)
            require(value >= 0) { "非法 Base64 字符：$c" }
            buffer = (buffer shl 6) or value
            bits += 6
            if (bits >= 8) {
                bits -= 8
                out[index++] = ((buffer shr bits) and 0xFF).toByte()
            }
        }
        return out.copyOf(index)
    }

    fun isLikelyBase64(text: String): Boolean {
        val trimmed = text.trim()
        if (trimmed.length < 4) return false
        return trimmed.all { it.isLetterOrDigit() || it == '+' || it == '/' || it == '=' || it == '-' || it == '_' || it.isWhitespace() }
    }
}

object HtmlCodec {
    private val named = mapOf(
        "amp" to "&", "lt" to "<", "gt" to ">", "quot" to "\"", "apos" to "'",
        "nbsp" to "\u00A0", "copy" to "©", "reg" to "®", "hellip" to "…",
        "mdash" to "—", "ndash" to "–", "laquo" to "«", "raquo" to "»",
        "times" to "×", "divide" to "÷", "plusmn" to "±",
    )

    fun encode(text: String): String = buildString {
        for (c in text) {
            when (c) {
                '&' -> append("&amp;")
                '<' -> append("&lt;")
                '>' -> append("&gt;")
                '"' -> append("&quot;")
                '\'' -> append("&#39;")
                else -> append(c)
            }
        }
    }

    fun decode(text: String): String {
        val regex = Regex("&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);")
        return regex.replace(text) { match ->
            val body = match.groupValues[1]
            when {
                body.startsWith("#x", ignoreCase = true) ->
                    body.drop(2).toIntOrNull(16)?.let { code -> codePointToString(code) } ?: match.value
                body.startsWith("#") ->
                    body.drop(1).toIntOrNull()?.let { code -> codePointToString(code) } ?: match.value
                else -> named[body] ?: match.value
            }
        }
    }

    private fun codePointToString(code: Int): String = when {
        code < 0 || code > 0x10FFFF -> "\uFFFD"
        code <= 0xFFFF -> code.toChar().toString()
        else -> {
            val offset = code - 0x10000
            val hi = 0xD800 + (offset shr 10)
            val lo = 0xDC00 + (offset and 0x3FF)
            "${hi.toChar()}${lo.toChar()}"
        }
    }
}

object TextCodec {
    fun jsonEscape(text: String): String = buildString {
        for (c in text) {
            when (c) {
                '"' -> append("\\\"")
                '\\' -> append("\\\\")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                '\t' -> append("\\t")
                '\b' -> append("\\b")
                '\u000C' -> append("\\f")
                else -> if (c.code < 0x20) append("\\u").append(c.code.formatHex()) else append(c)
            }
        }
    }

    fun jsonUnescape(text: String): String {
        val out = StringBuilder(text.length)
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (c != '\\' || i + 1 >= text.length) {
                out.append(c)
                i++
                continue
            }
            val next = text[i + 1]
            when (next) {
                '"' -> out.append('"')
                '\\' -> out.append('\\')
                '/' -> out.append('/')
                'n' -> out.append('\n')
                'r' -> out.append('\r')
                't' -> out.append('\t')
                'b' -> out.append('\b')
                'f' -> out.append('\u000C')
                'u' -> {
                    val hex = text.substring(i + 2, minOf(i + 6, text.length))
                    val code = hex.toIntOrNull(16)
                    if (code != null && hex.length == 4) {
                        out.append(code.toChar())
                        i += 4
                    } else {
                        out.append(c)
                    }
                }
                else -> out.append(c)
            }
            i += 2
        }
        return out.toString()
    }

    fun unicodeEncode(text: String): String = buildString {
        for (c in text) {
            if (c.code in 0x20..0x7E) {
                append(c)
            } else {
                append("\\u").append(c.code.toString(16).padStart(4, '0'))
            }
        }
    }

    fun unicodeDecode(text: String): String =
        Regex("\\\\u([0-9a-fA-F]{4})").replace(text) { match ->
            match.groupValues[1].toIntOrNull(16)?.toChar()?.toString() ?: match.value
        }

    fun urlEncode(text: String, spaceAsPlus: Boolean = false): String = buildString {
        for (byte in text.encodeToByteArray()) {
            val value = byte.toInt() and 0xFF
            val c = value.toChar()
            if (c.isLetterOrDigit() && value < 0x80 || c == '-' || c == '_' || c == '.' || c == '~') {
                append(c)
            } else if (c == ' ' && spaceAsPlus) {
                append('+')
            } else {
                append('%').append(value.toString(16).uppercase().padStart(2, '0'))
            }
        }
    }

    fun urlDecode(text: String): String {
        val bytes = ArrayList<Byte>(text.length)
        var i = 0
        while (i < text.length) {
            val c = text[i]
            when {
                c == '%' && i + 2 < text.length -> {
                    val value = text.substring(i + 1, i + 3).toIntOrNull(16)
                    if (value == null) {
                        bytes.add(c.code.toByte())
                        i++
                    } else {
                        bytes.add(value.toByte())
                        i += 3
                    }
                }
                c == '+' -> {
                    bytes.add(' '.code.toByte())
                    i++
                }
                else -> {
                    c.toString().encodeToByteArray().forEach { bytes.add(it) }
                    i++
                }
            }
        }
        val arr = bytes.toByteArray()
        return arr.decodeToString(throwOnInvalidSequence = false)
    }

    fun chinesePunctuationToEnglish(text: String): String {
        val map = mapOf(
            '，' to ',', '。' to '.', '！' to '!', '？' to '?', '：' to ':',
            '；' to ';', '“' to '"', '”' to '"', '‘' to '\'', '’' to '\'',
            '（' to '(', '）' to ')', '【' to '[', '】' to ']', '《' to '<',
            '》' to '>', '、' to ',', '～' to '~', '—' to '-', '…' to '.',
        )
        return buildString { for (c in text) append(map[c] ?: c) }
    }
}

enum class TextOp(val zh: String, val en: String) {
    EscapeJson("JSON 转义", "Escape JSON"),
    UnescapeJson("JSON 反转义", "Unescape JSON"),
    EscapeHtml("HTML 转义", "Escape HTML"),
    UnescapeHtml("HTML 反转义", "Unescape HTML"),
    UrlEncode("URL 编码", "URL encode"),
    UrlDecode("URL 解码", "URL decode"),
    UnicodeEncode("Unicode 转义", "Unicode escape"),
    UnicodeDecode("Unicode 还原", "Unicode unescape"),
    CollapseSpaces("合并空格", "Collapse spaces"),
    TrimLines("去除行首尾空白", "Trim lines"),
    RemoveEmptyLines("删除空行", "Remove empty lines"),
    PunctuationToEnglish("中文标点转英文", "CJK punctuation to ASCII"),
    LowerCase("转小写", "Lowercase"),
    UpperCase("转大写", "Uppercase"),
    TitleCase("首字母大写", "Title case"),
    ReverseLines("行反转", "Reverse lines"),
    DeduplicateLines("行去重", "Deduplicate lines"),
    SortLinesAsc("行升序", "Sort lines A→Z"),
    SortLinesDesc("行降序", "Sort lines Z→A"),
}

fun applyTextOp(input: String, op: TextOp, spaceAsPlus: Boolean = false): String = when (op) {
    TextOp.EscapeJson -> TextCodec.jsonEscape(input)
    TextOp.UnescapeJson -> TextCodec.jsonUnescape(input)
    TextOp.EscapeHtml -> HtmlCodec.encode(input)
    TextOp.UnescapeHtml -> HtmlCodec.decode(input)
    TextOp.UrlEncode -> TextCodec.urlEncode(input, spaceAsPlus)
    TextOp.UrlDecode -> TextCodec.urlDecode(input)
    TextOp.UnicodeEncode -> TextCodec.unicodeEncode(input)
    TextOp.UnicodeDecode -> TextCodec.unicodeDecode(input)
    TextOp.CollapseSpaces -> input.replace(Regex("[ \\t]+"), " ").replace(Regex(" *\\n *"), "\n").trim()
    TextOp.TrimLines -> input.lines().joinToString("\n") { it.trim() }
    TextOp.RemoveEmptyLines -> input.lines().filter { it.isNotBlank() }.joinToString("\n")
    TextOp.PunctuationToEnglish -> TextCodec.chinesePunctuationToEnglish(input)
    TextOp.LowerCase -> input.lowercase()
    TextOp.UpperCase -> input.uppercase()
    TextOp.TitleCase -> input.split(Regex("(\\s+)")).joinToString(" ") { word ->
        word.replaceFirstChar { it.uppercaseChar() }
    }
    TextOp.ReverseLines -> input.lines().reversed().joinToString("\n")
    TextOp.DeduplicateLines -> input.lines().distinct().joinToString("\n")
    TextOp.SortLinesAsc -> input.lines().sorted().joinToString("\n")
    TextOp.SortLinesDesc -> input.lines().sortedDescending().joinToString("\n")
}

data class TextStats(
    val chars: Int,
    val charsNoSpaces: Int,
    val words: Int,
    val lines: Int,
    val bytes: Int,
    val sentences: Int,
    val paragraphs: Int,
)

fun textStats(input: String): TextStats {
    val chars = input.length
    val noSpaces = input.count { !it.isWhitespace() }
    val words = Regex("\\S+").findAll(input).count()
    val lines = if (input.isEmpty()) 0 else input.lines().size
    val bytes = input.encodeToByteArray().size
    val sentences = Regex("[.!?。！？]+").findAll(input).count().coerceAtLeast(if (input.isBlank()) 0 else 1)
    val paragraphs = input.split(Regex("\\n\\s*\\n")).count { it.isNotBlank() }
    return TextStats(chars, noSpaces, words, lines, bytes, sentences, paragraphs)
}

private fun Int.formatHex(): String = toString(16).padStart(4, '0')
