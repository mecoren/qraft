package cn.wait.qraft.mobile.core.engines

/**
 * 编解码与文本处理引擎：全部为纯函数，可在 JVM 单测中直接验证。
 * 不使用平台 API，保证相同输入得到相同输出。
 */

private val UnicodeEscapePattern = Regex("\\\\u([0-9a-fA-F]{4})")
private val NamingSeparatorPattern = Regex("[\\s_-]+")
private val LowerUpperBoundaryPattern = Regex("([a-z0-9])([A-Z])")
private val UpperWordBoundaryPattern = Regex("([A-Z]+)([A-Z][a-z0-9]+)")
private val HorizontalSpaceRunPattern = Regex("[ \\t]+")
private val SpaceAroundNewlinePattern = Regex(" *\\n *")
private val NewlineRunPattern = Regex("\\n+")
private val TitleWordPattern = Regex("\\b([a-z\\u00DF-\\u00FF]+)\\b")
private val SentenceStartPattern = Regex("(^|[.!?。！？\\n]\\s*)([a-z\\u00DF-\\u00FF])")
private val DigitRunPattern = Regex("\\d+")

private const val HexUpper = "0123456789ABCDEF"

private fun hexValue(c: Char): Int = when (c) {
    in '0'..'9' -> c - '0'
    in 'a'..'f' -> c - 'a' + 10
    in 'A'..'F' -> c - 'A' + 10
    else -> -1
}

private fun StringBuilder.appendPercentHex(value: Int) {
    append('%').append(HexUpper[value shr 4]).append(HexUpper[value and 0x0F])
}

object Base64Codec {
    private const val STD = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    private const val URL = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    private val stdLookup = IntArray(128) { -1 }.also { table ->
        for (i in STD.indices) table[STD[i].code] = i
    }
    private val urlLookup = IntArray(128) { -1 }.also { table ->
        for (i in URL.indices) table[URL[i].code] = i
    }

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
        val table = if (urlSafe || '-' in cleaned || '_' in cleaned) urlLookup else stdLookup
        val out = ByteArray(cleaned.length * 6 / 8)
        var buffer = 0
        var bits = 0
        var index = 0
        for (c in cleaned) {
            val value = if (c.code < 128) table[c.code] else -1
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
    private val entityPattern = Regex("&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);")
    private val named = mapOf(
        "amp" to "&", "lt" to "<", "gt" to ">", "quot" to "\"", "apos" to "'",
        "nbsp" to "\u00A0", "copy" to "©", "reg" to "®", "hellip" to "…",
        "mdash" to "—", "ndash" to "–", "laquo" to "«", "raquo" to "»",
        "times" to "×", "divide" to "÷", "plusmn" to "±",
    )

    /** [allNonAscii] 为 true 时把 U+007F 以上的字符编码为十六进制实体（对应桌面端全部非 ASCII 档位）。 */
    fun encode(text: String, allNonAscii: Boolean = false): String = buildString {
        for (c in text) {
            when {
                c == '&' -> append("&amp;")
                c == '<' -> append("&lt;")
                c == '>' -> append("&gt;")
                c == '"' -> append("&quot;")
                c == '\'' -> append("&#39;")
                allNonAscii && c.code > 0x7E -> append("&#x").append(c.code.toString(16)).append(';')
                else -> append(c)
            }
        }
    }

    fun decode(text: String): String = entityPattern.replace(text) { match ->
        val body = match.groupValues[1]
        when {
            body.startsWith("#x", ignoreCase = true) ->
                body.drop(2).toIntOrNull(16)?.let { code -> codePointToString(code) } ?: match.value
            body.startsWith("#") ->
                body.drop(1).toIntOrNull()?.let { code -> codePointToString(code) } ?: match.value
            else -> named[body] ?: match.value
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
        UnicodeEscapePattern.replace(text) { match ->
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
                appendPercentHex(value)
            }
        }
    }

    /** 整 URL 编码（encodeURI 语义）：保留 : / ? # & = @ 等结构字符，只编码不安全字符。 */
    fun urlEncodeUri(text: String): String = buildString {
        val keep = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789;,/?:@&=+\$-_.!~*'()#"
        for (ch in text) {
            if (ch in keep) {
                append(ch)
            } else {
                val value = ch.code
                if (value < 0x80) {
                    appendPercentHex(value)
                } else {
                    for (byte in ch.toString().encodeToByteArray()) {
                        appendPercentHex(byte.toInt() and 0xFF)
                    }
                }
            }
        }
    }

    fun urlDecode(text: String): String {
        if ('%' !in text && '+' !in text) return text
        var bytes = ByteArray(text.length)
        var size = 0
        fun add(byte: Byte) {
            if (size == bytes.size) bytes = bytes.copyOf(maxOf(8, bytes.size * 2))
            bytes[size++] = byte
        }
        var i = 0
        while (i < text.length) {
            val c = text[i]
            when {
                c == '%' && i + 2 < text.length -> {
                    val high = hexValue(text[i + 1])
                    val low = hexValue(text[i + 2])
                    if (high < 0 || low < 0) {
                        add('%'.code.toByte())
                        i++
                    } else {
                        add(((high shl 4) or low).toByte())
                        i += 3
                    }
                }
                c == '+' -> {
                    add(' '.code.toByte())
                    i++
                }
                c.code < 0x80 -> {
                    add(c.code.toByte())
                    i++
                }
                else -> {
                    val encoded = c.toString().encodeToByteArray()
                    for (byte in encoded) add(byte)
                    i++
                }
            }
        }
        return bytes.decodeToString(0, size, throwOnInvalidSequence = false)
    }

    private val punctuationMap = mapOf(
        '，' to ",", '。' to ".", '、' to ",", '；' to ";", '：' to ":", '！' to "!", '？' to "?",
        '（' to "(", '）' to ")", '【' to "[", '】' to "]", '「' to "[", '」' to "]",
        '『' to "[", '』' to "]", '《' to "<", '》' to ">", '〈' to "<", '〉' to ">",
        '“' to "\"", '”' to "\"", '‘' to "'", '’' to "'", '…' to "...", '—' to "-",
        '·' to ".", '～' to "~", '\u3000' to " ",
    )

    fun chinesePunctuationToEnglish(text: String): String = buildString(text.length) {
        for (c in text) {
            val replacement = punctuationMap[c]
            if (replacement == null) append(c) else append(replacement)
        }
    }
}

enum class TextOp(val zh: String, val en: String) {
    EscapeJson("JSON 转义", "Escape JSON"),
    UnescapeJson("JSON 反转义", "Unescape JSON"),
    EscapeHtml("HTML 转义", "Escape HTML"),
    UnescapeHtml("HTML 反转义", "Unescape HTML"),
    UrlEncode("URL 编码", "URL encode"),
    UrlEncodeUri("URL 整链编码", "URL encode URI"),
    UrlDecode("URL 解码", "URL decode"),
    UnicodeEncode("Unicode 转义", "Unicode escape"),
    UnicodeDecode("Unicode 还原", "Unicode unescape"),
    CollapseSpaces("合并空格", "Collapse spaces"),
    StripWhitespace("删除全部空白", "Strip whitespace"),
    TrimLines("去除行首尾空白", "Trim lines"),
    RemoveEmptyLines("删除空行", "Remove empty lines"),
    RemoveLineBreaks("移除换行", "Remove line breaks"),
    ToCrlf("转换为 CRLF", "To CRLF"),
    ToLf("转换为 LF", "To LF"),
    PunctuationToEnglish("中文标点转英文", "CJK punctuation to ASCII"),
    LowerCase("转小写", "Lowercase"),
    UpperCase("转大写", "Uppercase"),
    TitleCase("词首大写", "Capitalize words"),
    SentenceCase("句首大写", "Capitalize sentences"),
    SwapCase("大小写互换", "Swap case"),
    ReverseText("反转文本", "Reverse text"),
    ReverseLines("行反转", "Reverse lines"),
    DeduplicateLines("行去重", "Deduplicate lines"),
    RemoveConsecutiveDuplicates("相邻重复行去重", "Remove consecutive duplicates"),
    SortLinesAsc("行升序", "Sort lines A→Z"),
    SortLinesDesc("行降序", "Sort lines Z→A"),
    NaturalSortLines("自然排序行", "Natural sort lines"),
    ShuffleLines("行洗牌", "Shuffle lines"),
    CamelCase("camelCase", "camelCase"),
    PascalCase("PascalCase", "PascalCase"),
    SnakeCase("snake_case", "snake_case"),
    KebabCase("kebab-case", "kebab-case"),
    ConstantCase("CONSTANT_CASE", "CONSTANT_CASE"),
    FullWidthToAscii("全角转半角", "Full-width to ASCII"),
}

private data class LinesShape(val lines: List<String>, val endsWithNewline: Boolean)

private fun splitLinesKeepShape(text: String): LinesShape {
    if (text.isEmpty()) return LinesShape(emptyList(), false)
    val lines = text.replace("\r\n", "\n").split('\n').toMutableList()
    val ends = lines.isNotEmpty() && lines.last().isEmpty()
    if (ends) lines.removeAt(lines.lastIndex)
    return LinesShape(lines, ends)
}

private fun joinLinesKeepShape(lines: List<String>, endsWithNewline: Boolean): String =
    if (endsWithNewline) lines.joinToString("\n") + "\n" else lines.joinToString("\n")

private fun naturalTextCompare(a: String, b: String): Int {
    val ca = DigitRunPattern.replace(a) { "\u0000${it.value}\u0000" }.split('\u0000')
    val cb = DigitRunPattern.replace(b) { "\u0000${it.value}\u0000" }.split('\u0000')
    val n = minOf(ca.size, cb.size)
    for (i in 0 until n) {
        val x = ca[i]
        val y = cb[i]
        if (x == y) continue
        val xn = x.toLongOrNull()
        val yn = y.toLongOrNull()
        if (xn != null && yn != null) {
            val cmp = xn.compareTo(yn)
            if (cmp != 0) return cmp
            val byLen = x.length.compareTo(y.length)
            if (byLen != 0) return byLen
        } else {
            val cmp = x.compareTo(y)
            if (cmp != 0) return cmp
        }
    }
    return ca.size.compareTo(cb.size)
}

private fun capitalizeWord(word: String): String =
    if (word.isEmpty()) word else word.first().uppercaseChar() + word.drop(1).lowercase()

private fun splitNamingWords(text: String): List<String> = text
    .split(NamingSeparatorPattern)
    .flatMap { segment ->
        segment
            .replace(LowerUpperBoundaryPattern, "$1 $2")
            .replace(UpperWordBoundaryPattern, "$1 $2")
            .split(' ')
    }
    .filter { it.isNotEmpty() }

private fun shuffleLines(input: String): String {
    val shape = splitLinesKeepShape(input)
    if (shape.lines.size <= 1) return input
    val list = shape.lines.toMutableList()
    var seed = 1125899906842597L
    for (c in input) seed = 31 * seed + c.code
    for (i in list.lastIndex downTo 1) {
        seed = seed * 6364136223846793005L + 1442695040888963407L
        val j = ((seed ushr 33).toInt() and Int.MAX_VALUE) % (i + 1)
        val tmp = list[i]
        list[i] = list[j]
        list[j] = tmp
    }
    return joinLinesKeepShape(list, shape.endsWithNewline)
}

private fun removeConsecutiveDuplicateLines(input: String): String {
    val shape = splitLinesKeepShape(input)
    val out = shape.lines.filterIndexed { index, line -> index == 0 || line != shape.lines[index - 1] }
    return joinLinesKeepShape(out, shape.endsWithNewline)
}

private fun uniqueLinesKeepShape(input: String): String {
    val seen = mutableSetOf<String>()
    val out = mutableListOf<String>()
    for (line in input.split('\n')) {
        val key = line.trim()
        if (key.isEmpty()) {
            out.add(line)
            continue
        }
        if (seen.add(key)) out.add(line)
    }
    return out.joinToString("\n")
}

fun applyTextOp(input: String, op: TextOp, spaceAsPlus: Boolean = false): String {
    val shape = splitLinesKeepShape(input)
    return when (op) {
        TextOp.EscapeJson -> TextCodec.jsonEscape(input)
        TextOp.UnescapeJson -> TextCodec.jsonUnescape(input)
        TextOp.EscapeHtml -> HtmlCodec.encode(input)
        TextOp.UnescapeHtml -> HtmlCodec.decode(input)
        TextOp.UrlEncode -> TextCodec.urlEncode(input, spaceAsPlus)
        TextOp.UrlEncodeUri -> TextCodec.urlEncodeUri(input)
        TextOp.UrlDecode -> TextCodec.urlDecode(input)
        TextOp.UnicodeEncode -> TextCodec.unicodeEncode(input)
        TextOp.UnicodeDecode -> TextCodec.unicodeDecode(input)
        TextOp.CollapseSpaces -> HorizontalSpaceRunPattern.replace(input, " ").let { SpaceAroundNewlinePattern.replace(it, "\n") }.trim()
        TextOp.StripWhitespace -> input.filterNot { it.isWhitespace() }
        TextOp.TrimLines -> joinLinesKeepShape(shape.lines.map { it.trim() }, shape.endsWithNewline)
        TextOp.RemoveEmptyLines -> joinLinesKeepShape(shape.lines.filter { it.isNotBlank() }, shape.endsWithNewline)
        TextOp.RemoveLineBreaks -> NewlineRunPattern.replace(input.replace("\r\n", "\n"), " ").trim()
        TextOp.ToCrlf -> input.replace("\r\n", "\n").replace("\n", "\r\n")
        TextOp.ToLf -> input.replace("\r\n", "\n")
        TextOp.PunctuationToEnglish -> TextCodec.chinesePunctuationToEnglish(input)
        TextOp.LowerCase -> input.lowercase()
        TextOp.UpperCase -> input.uppercase()
        TextOp.TitleCase -> TitleWordPattern.replace(input) { match ->
            match.value.replaceFirstChar { it.uppercaseChar() }
        }
        TextOp.SentenceCase -> SentenceStartPattern.replace(input) { match ->
            match.groupValues[1] + match.groupValues[2].uppercase()
        }
        TextOp.SwapCase -> buildString {
            for (c in input) {
                append(
                    when {
                        c.isUpperCase() -> c.lowercaseChar()
                        c.isLowerCase() -> c.uppercaseChar()
                        else -> c
                    },
                )
            }
        }
        TextOp.ReverseText -> input.reversedCodePoints()
        TextOp.ReverseLines -> joinLinesKeepShape(shape.lines.reversed(), shape.endsWithNewline)
        TextOp.DeduplicateLines -> uniqueLinesKeepShape(input)
        TextOp.RemoveConsecutiveDuplicates -> removeConsecutiveDuplicateLines(input)
        TextOp.SortLinesAsc -> joinLinesKeepShape(shape.lines.sorted(), shape.endsWithNewline)
        TextOp.SortLinesDesc -> joinLinesKeepShape(shape.lines.sortedDescending(), shape.endsWithNewline)
        TextOp.NaturalSortLines -> joinLinesKeepShape(shape.lines.sortedWith(::naturalTextCompare), shape.endsWithNewline)
        TextOp.ShuffleLines -> shuffleLines(input)
        TextOp.CamelCase -> splitNamingWords(input).mapIndexed { index, word ->
            if (index == 0) word.lowercase() else capitalizeWord(word)
        }.joinToString("").ifEmpty { input }
        TextOp.PascalCase -> splitNamingWords(input).joinToString("") { capitalizeWord(it) }.ifEmpty { input }
        TextOp.SnakeCase -> splitNamingWords(input).joinToString("_") { it.lowercase() }.ifEmpty { input }
        TextOp.KebabCase -> splitNamingWords(input).joinToString("-") { it.lowercase() }.ifEmpty { input }
        TextOp.ConstantCase -> splitNamingWords(input).joinToString("_") { it.uppercase() }.ifEmpty { input }
        TextOp.FullWidthToAscii -> buildString {
            for (c in input) {
                when (c.code) {
                    in 0xFF01..0xFF5E -> append((c.code - 0xFEE0).toChar())
                    0x3000 -> append(' ')
                    else -> append(c)
                }
            }
        }
    }
}

private fun codePointAt(text: String, index: Int): Int {
    val c = text[index]
    return if (c.isHighSurrogate() && index + 1 < text.length && text[index + 1].isLowSurrogate()) {
        0x10000 + ((c.code - 0xD800) shl 10) + (text[index + 1].code - 0xDC00)
    } else {
        c.code
    }
}

private fun String.reversedCodePoints(): String {
    val codePoints = ArrayList<Int>(length)
    var i = 0
    while (i < length) {
        val cp = codePointAt(this, i)
        codePoints.add(cp)
        i += if (cp > 0xFFFF) 2 else 1
    }
    return buildString {
        for (index in codePoints.lastIndex downTo 0) appendCodePoint(codePoints[index])
    }
}

private fun StringBuilder.appendCodePoint(cp: Int) {
    if (cp <= 0xFFFF) append(cp.toChar()) else {
        val offset = cp - 0x10000
        append((0xD800 + (offset shr 10)).toChar())
        append((0xDC00 + (offset and 0x3FF)).toChar())
    }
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
    if (input.isEmpty()) return TextStats(0, 0, 0, 0, 0, 0, 0)
    var chars = 0
    var noSpaces = 0
    var index = 0
    while (index < input.length) {
        val cp = codePointAt(input, index)
        chars++
        if (!cp.toChar().isWhitespace()) noSpaces++
        index += if (cp > 0xFFFF) 2 else 1
    }
    val words = Regex("\\S+").findAll(input).count()
    val lines = input.split('\n').size
    val bytes = input.encodeToByteArray().size
    val sentences = Regex("[^.!?。！？]+[.!?。！？]+").findAll(input).count()
    val paragraphs = input.split(Regex("\\n{2,}")).count { it.isNotBlank() }
    return TextStats(chars, noSpaces, words, lines, bytes, sentences, paragraphs)
}

private fun Int.formatHex(): String = toString(16).padStart(4, '0')
