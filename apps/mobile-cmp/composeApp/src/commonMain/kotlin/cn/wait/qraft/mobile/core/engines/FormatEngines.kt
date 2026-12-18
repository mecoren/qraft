package cn.wait.qraft.mobile.core.engines

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

/**
 * JSON / SQL / XML / YAML / TOML 格式化引擎。
 * 除 JSON 使用 kotlinx-serialization 外，其余为轻量语法感知格式化器，
 * 保留注释与结构，不引入额外解析库。
 */

object JsonTools {
    private val json = Json { isLenient = true }

    fun parse(text: String): JsonElement {
        require(text.isNotBlank()) { "JSON 不能为空" }
        return json.parseToJsonElement(text)
    }

    fun format(text: String, indent: Int = 2, sortKeys: Boolean = false): String {
        var element = parse(text)
        if (sortKeys) element = sortRecursively(element)
        val pretty = Json {
            prettyPrint = true
            prettyPrintIndent = " ".repeat(indent.coerceIn(1, 8))
        }
        return pretty.encodeToString(JsonElement.serializer(), element)
    }

    fun minify(text: String): String =
        Json.encodeToString(JsonElement.serializer(), parse(text))

    fun sortRecursively(element: JsonElement): JsonElement = when (element) {
        is JsonObject -> JsonObject(
            element.entries.sortedBy { it.key }.associate { it.key to sortRecursively(it.value) },
        )
        is JsonArray -> JsonArray(element.map { sortRecursively(it) })
        else -> element
    }

    /** 生成 TypeScript 接口；数组元素合并为联合类型。 */
    fun toTypeScript(text: String, rootName: String = "Root"): String {
        val root = parse(text)
        val builders = LinkedHashMap<String, StringBuilder>()
        fun typeOf(value: JsonElement, suggestedName: String): String = when (value) {
            is JsonObject -> {
                val name = suggestedName.replaceFirstChar { it.uppercaseChar() }
                val sb = StringBuilder()
                sb.append("export interface $name {\n")
                value.entries.forEach { (key, child) ->
                    val safeKey = if (Regex("[A-Za-z_$][A-Za-z0-9_$]*").matches(key)) key else "'$key'"
                    sb.append("  $safeKey: ${typeOf(child, key.replaceFirstChar { it.uppercaseChar() })};\n")
                }
                sb.append("}\n\n")
                builders[name] = sb
                name
            }
            is JsonArray -> {
                val elementType = value.firstOrNull()?.let { typeOf(it, suggestedName) } ?: "unknown"
                "$elementType[]"
            }
            is JsonNull -> "null"
            is JsonPrimitive -> when {
                value.isString -> "string"
                value.booleanOrNull != null -> "boolean"
                else -> "number"
            }
        }
        val rootType = typeOf(root, rootName)
        return buildString {
            append(builders.values.reversed().joinToString(""))
            if (builders.isEmpty()) append("export type $rootName = $rootType;\n")
            else append("export type $rootName = $rootType;\n")
        }
    }

    fun escape(text: String): String = TextCodec.jsonEscape(text)

    fun unescape(text: String): String = TextCodec.jsonUnescape(text)

    /** 支持 $.a.b、$['a']、$[0]、$[*]、$..key 的轻量 JSONPath。 */
    fun query(root: JsonElement, path: String): List<JsonElement> {
        val trimmed = path.trim()
        require(trimmed.startsWith("$")) { "JSONPath 需以 $ 开头" }
        var current = listOf(root)
        var i = 1
        while (i < trimmed.length) {
            when {
                trimmed.startsWith("..", i) -> {
                    i += 2
                    val start = i
                    while (i < trimmed.length && (trimmed[i].isLetterOrDigit() || trimmed[i] == '_')) i++
                    val key = trimmed.substring(start, i)
                    require(key.isNotEmpty()) { "递归查询缺少字段名" }
                    current = current.flatMap { descendants(it) }.mapNotNull { (it as? JsonObject)?.get(key) }
                }
                trimmed[i] == '.' -> {
                    i++
                    val start = i
                    while (i < trimmed.length && (trimmed[i].isLetterOrDigit() || trimmed[i] == '_')) i++
                    val key = trimmed.substring(start, i)
                    current = current.mapNotNull { (it as? JsonObject)?.get(key) }
                }
                trimmed[i] == '[' -> {
                    val end = trimmed.indexOf(']', i)
                    require(end > i) { "JSONPath 方括号未闭合" }
                    val body = trimmed.substring(i + 1, end).trim().removeSurrounding("'").removeSurrounding("\"")
                    current = if (body == "*") {
                        current.flatMap {
                            when (it) {
                                is JsonArray -> it
                                is JsonObject -> it.values.toList()
                                else -> emptyList()
                            }
                        }
                    } else {
                        val index = body.toIntOrNull()
                        current.mapNotNull {
                            if (index != null) (it as? JsonArray)?.getOrNull(index)
                            else (it as? JsonObject)?.get(body)
                        }
                    }
                    i = end + 1
                }
                else -> i++
            }
        }
        return current
    }

    private fun descendants(element: JsonElement): List<JsonElement> = when (element) {
        is JsonObject -> listOf(element) + element.values.flatMap { descendants(it) }
        is JsonArray -> listOf(element) + element.flatMap { descendants(it) }
        else -> listOf(element)
    }

}

object SqlFormatter {
    private val keywords = setOf(
        "SELECT", "FROM", "WHERE", "GROUP", "BY", "ORDER", "HAVING", "LIMIT", "OFFSET",
        "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE", "TABLE", "ALTER",
        "DROP", "INDEX", "VIEW", "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "OUTER", "CROSS",
        "ON", "AS", "AND", "OR", "NOT", "NULL", "IS", "IN", "EXISTS", "BETWEEN", "LIKE",
        "CASE", "WHEN", "THEN", "ELSE", "END", "UNION", "ALL", "DISTINCT", "WITH", "RECURSIVE",
        "PRIMARY", "KEY", "FOREIGN", "REFERENCES", "DEFAULT", "CONSTRAINT", "ASC", "DESC",
    )
    private val newlineBefore = setOf(
        "SELECT", "FROM", "WHERE", "GROUP", "ORDER", "HAVING", "LIMIT", "OFFSET",
        "INSERT", "UPDATE", "DELETE", "VALUES", "SET", "UNION", "LEFT", "RIGHT", "INNER",
        "FULL", "CROSS", "JOIN", "CREATE", "ALTER", "DROP", "WITH",
    )

    private val spaceBeforeParen = setOf("IN", "VALUES", "EXISTS", "AS", "ON", "USING", "FROM", "WHERE", "AND", "OR", "NOT")
    private val comparisonOperators = setOf("=", "<>", "!=", "<=", ">=", "<", ">")

    fun format(input: String, uppercaseKeywords: Boolean = true, indent: Int = 2): String {
        val tokens = tokenize(input)
        val out = StringBuilder()
        var indentLevel = 0
        var parenDepth = 0
        var lineStart = true
        var pendingSpace = false

        fun trimTrailingSpace() {
            while (out.isNotEmpty() && out.last() == ' ') out.deleteCharAt(out.lastIndex)
        }

        fun newline() {
            trimTrailingSpace()
            if (out.isNotEmpty()) out.append('\n')
            out.append(" ".repeat(indentLevel * indent))
            lineStart = true
            pendingSpace = false
        }

        fun appendText(text: String, spaceBefore: Boolean = pendingSpace) {
            if (spaceBefore && !lineStart) out.append(' ')
            out.append(text)
            lineStart = false
            pendingSpace = true
        }

        var index = 0
        while (index < tokens.size) {            val token = tokens[index]
            val upper = token.uppercase()
            val isKeyword = upper in keywords
            val text = if (isKeyword && uppercaseKeywords) upper else token

            if (token == "(") {
                val prev = tokens.getOrNull(index - 1)?.uppercase()
                val functionCall = prev != null && prev !in keywords && prev !in spaceBeforeParen
                if (!functionCall) trimTrailingSpace()
                if (pendingSpace && !lineStart && !functionCall) out.append(' ')
                out.append('(')
                parenDepth++
                lineStart = false
                pendingSpace = false
                index++
                continue
            }
            if (token == ")") {
                parenDepth = (parenDepth - 1).coerceAtLeast(0)
                trimTrailingSpace()
                out.append(')')
                lineStart = false
                pendingSpace = true
                index++
                continue
            }
            if (token == ",") {
                trimTrailingSpace()
                out.append(',')
                lineStart = false
                if (parenDepth > 0) {
                    out.append(' ')
                    pendingSpace = false
                } else {
                    newline()
                }
                index++
                continue
            }
            if (token == ";") {
                trimTrailingSpace()
                out.append(';')
                lineStart = false
                newline()
                index++
                continue
            }
            if (token == ".") {
                trimTrailingSpace()
                out.append('.')
                lineStart = false
                pendingSpace = false
                index++
                continue
            }
            if (token in comparisonOperators) {
                trimTrailingSpace()
                if (out.isNotEmpty() && !lineStart) out.append(' ')
                out.append(token).append(' ')
                lineStart = false
                pendingSpace = false
                index++
                continue
            }
            if (isKeyword && (upper == "GROUP" || upper == "ORDER")) {
                val next = tokens.getOrNull(index + 1)?.uppercase()
                if (next == "BY") {
                    if (!lineStart) newline()
                    out.append(if (uppercaseKeywords) upper else token)
                    out.append(' ')
                    out.append(if (uppercaseKeywords) "BY" else tokens[index + 1])
                    lineStart = false
                    pendingSpace = true
                    index += 2
                    continue
                }
            }
            val joinPrefix = upper in setOf("LEFT", "RIGHT", "INNER", "FULL", "CROSS", "OUTER")
            if (isKeyword && joinPrefix && tokens.getOrNull(index + 1)?.uppercase() == "JOIN") {
                if (!lineStart) newline()
                out.append(text).append(' ')
                out.append(if (uppercaseKeywords) "JOIN" else tokens[index + 1])
                lineStart = false
                pendingSpace = true
                index += 2
                continue
            }
            if (isKeyword && upper in newlineBefore) {
                if (!lineStart) newline()
                appendText(text, spaceBefore = false)
                index++
                continue
            }
            if (token.startsWith("--") || token.startsWith("/*")) {
                appendText(text)
                if (token.startsWith("--")) newline()
                index++
                continue
            }
            appendText(text)
            index++
        }
        return out.toString().trim()
    }

    private fun tokenize(input: String): List<String> {
        val tokens = mutableListOf<String>()
        var i = 0
        while (i < input.length) {
            val c = input[i]
            when {
                c.isWhitespace() -> i++
                c == '-' && i + 1 < input.length && input[i + 1] == '-' -> {
                    val end = input.indexOf('\n', i).let { if (it < 0) input.length else it }
                    tokens.add(input.substring(i, end).trimEnd())
                    i = end
                }
                c == '/' && i + 1 < input.length && input[i + 1] == '*' -> {
                    val end = input.indexOf("*/", i + 2)
                    val stop = if (end < 0) input.length else end + 2
                    tokens.add(input.substring(i, stop))
                    i = stop
                }
                c == '\'' || c == '"' || c == '`' -> {
                    val quote = c
                    val sb = StringBuilder().append(c)
                    i++
                    while (i < input.length) {
                        sb.append(input[i])
                        if (input[i] == quote) {
                            if (i + 1 < input.length && input[i + 1] == quote) {
                                sb.append(input[i + 1])
                                i += 2
                                continue
                            }
                            i++
                            break
                        }
                        i++
                    }
                    tokens.add(sb.toString())
                }
                c.isLetterOrDigit() || c == '_' || c == '@' -> {
                    val start = i
                    while (i < input.length && (input[i].isLetterOrDigit() || input[i] == '_' || input[i] == '@')) i++
                    tokens.add(input.substring(start, i))
                }
                c in "<>!=" && i + 1 < input.length &&
                    (input[i + 1] == '=' || (c == '<' && input[i + 1] == '>')) -> {
                    tokens.add(input.substring(i, i + 2))
                    i += 2
                }
                else -> {
                    tokens.add(c.toString())
                    i++
                }
            }
        }
        return tokens
    }
}

object XmlFormatter {
    fun format(input: String, indent: String = "  "): String {
        val trimmed = input.trim()
        require(trimmed.isNotEmpty()) { "XML 不能为空" }
        val out = StringBuilder()
        var depth = 0
        var i = 0
        while (i < trimmed.length) {
            if (trimmed[i] != '<') {
                val end = trimmed.indexOf('<', i).let { if (it < 0) trimmed.length else it }
                val text = trimmed.substring(i, end).trim()
                if (text.isNotEmpty()) {
                    if (out.isNotEmpty() && out.last() != '\n') out.append('\n')
                    out.append(indent.repeat(depth)).append(text)
                }
                i = end
                continue
            }
            val end = findTagEnd(trimmed, i)
            val tag = trimmed.substring(i, end + 1)
            val closing = tag.startsWith("</")
            val declaration = tag.startsWith("<?") || tag.startsWith("<!")
            val selfClosing = tag.endsWith("/>")
            if (closing) depth = (depth - 1).coerceAtLeast(0)
            if (out.isNotEmpty()) out.append('\n')
            out.append(indent.repeat(depth)).append(tag)
            if (!closing && !declaration && !selfClosing) depth++
            i = end + 1
        }
        return out.toString()
    }

    /**
     * 压缩 XML：只移除标签之间的纯空白文本节点，保留元素文本内容与 CDATA 原样。
     * 旧实现用正则 `>\\s+` 会误删 `<a> x </a>` 中有意义的空白。
     */
    fun minify(input: String): String {
        val trimmed = input.trim()
        require(trimmed.isNotEmpty()) { "XML 不能为空" }
        val out = StringBuilder(trimmed.length)
        var i = 0
        while (i < trimmed.length) {
            if (trimmed[i] == '<') {
                val end = findTagEnd(trimmed, i)
                out.append(trimmed, i, end + 1)
                i = end + 1
            } else {
                val next = trimmed.indexOf('<', i).let { if (it < 0) trimmed.length else it }
                val text = trimmed.substring(i, next)
                if (text.isNotBlank()) {
                    // 格式化器展开的缩进文本（含换行）在压缩时去掉首尾空白；单行文本原样保留。
                    out.append(if ('\n' in text || '\r' in text) text.trim() else text)
                }
                i = next
            }
        }
        return out.toString()
    }

    private fun findTagEnd(text: String, start: Int): Int {
        if (text.startsWith("<!--", start)) {
            val end = text.indexOf("-->", start + 4)
            require(end >= 0) { "XML 注释未闭合" }
            return end + 2
        }
        if (text.startsWith("<![CDATA[", start)) {
            val end = text.indexOf("]]>", start + 9)
            require(end >= 0) { "XML CDATA 未闭合" }
            return end + 2
        }
        var quote: Char? = null
        var i = start + 1
        while (i < text.length) {
            val c = text[i]
            if (quote != null) {
                if (c == quote) quote = null
            } else {
                when (c) {
                    '\'', '"' -> quote = c
                    '>' -> return i
                }
            }
            i++
        }
        error("XML 标签未闭合")
    }
}

object YamlFormatter {
    private data class BlockScalar(val originalIndent: Int, val shift: Int)

    /**
     * 规范化 YAML 缩进，保留注释、空行、多文档标记与块标量（`|` / `>`）内容。
     * 块标量子行按父级缩进平移量同步平移，避免规范化父级后破坏语义缩进。
     */
    fun format(input: String, indentSize: Int = 2): String {
        val lines = input.replace("\r\n", "\n").replace("\t", "  ").split('\n')
        val output = mutableListOf<String>()
        val indentStack = mutableListOf(0)
        var block: BlockScalar? = null

        for (raw in lines) {
            val trimmed = raw.trimEnd()
            val leading = trimmed.takeWhile { it == ' ' }.length
            val content = trimmed.trimStart()

            if (block != null) {
                if (trimmed.isBlank()) {
                    output.add("")
                    continue
                }
                if (leading > block.originalIndent) {
                    val adjusted = (leading + block.shift).coerceAtLeast(0)
                    output.add(" ".repeat(adjusted) + content)
                    continue
                }
                block = null
            }

            if (trimmed.isBlank()) {
                if (output.isNotEmpty() && output.last().isNotEmpty()) output.add("")
                continue
            }

            while (indentStack.size > 1 && leading < indentStack.last()) indentStack.removeAt(indentStack.lastIndex)
            if (leading > indentStack.last()) indentStack.add(leading)
            val level = indentStack.indexOfLast { it <= leading }
            val normalized = level * indentSize
            output.add(" ".repeat(normalized) + content)

            if (isBlockScalarHeader(content)) {
                block = BlockScalar(leading, normalized - leading)
            }
        }

        while (output.isNotEmpty() && output.first().isEmpty()) output.removeAt(0)
        while (output.isNotEmpty() && output.last().isEmpty()) output.removeAt(output.lastIndex)
        return output.joinToString("\n")
    }

    fun minify(input: String): String {
        val lines = input.replace("\r\n", "\n").split('\n')
        val output = mutableListOf<String>()
        var inBlock = false
        var blockIndent = 0
        for (raw in lines) {
            val trimmed = raw.trimEnd()
            val leading = raw.takeWhile { it == ' ' }.length
            val content = trimmed.trimStart()
            if (inBlock) {
                if (trimmed.isBlank()) continue
                if (leading > blockIndent) {
                    output.add(raw)
                    continue
                }
                inBlock = false
            }
            if (trimmed.isBlank()) continue
            if (content.startsWith("#")) continue
            output.add(trimmed)
            if (isBlockScalarHeader(content)) {
                inBlock = true
                blockIndent = leading
            }
        }
        return output.joinToString("\n")
    }

    private fun isBlockScalarHeader(content: String): Boolean {
        val withoutComment = content.substringBefore(" #").trimEnd()
        return Regex("^(?:.*?:\\s*|\\s*-\\s*)[|>][+-]?\\d*$").matches(withoutComment)
    }
}

object TomlFormatter {
    fun format(input: String): String {
        val lines = input.replace("\r\n", "\n").split('\n')
        val output = mutableListOf<String>()
        var multilineDelimiter: String? = null
        for (raw in lines) {
            val line = raw.trimEnd()
            if (multilineDelimiter != null) {
                output.add(line)
                if (line.contains(multilineDelimiter)) multilineDelimiter = null
                continue
            }
            val content = line.trimStart()
            if (content.isEmpty()) {
                if (output.isNotEmpty() && output.last().isNotEmpty()) output.add("")
                continue
            }
            if (content.startsWith("#")) {
                output.add(content)
                continue
            }
            output.add(
                when {
                    content.startsWith("[[") -> normalizeHeader(content, arrayTable = true)
                    content.startsWith("[") -> normalizeHeader(content, arrayTable = false)
                    else -> normalizeAssignment(content)
                },
            )
            val triple = tripleQuoteDelimiter(content)
            if (triple != null && content.windowed(triple.length).count { it == triple } % 2 == 1) {
                multilineDelimiter = triple
            }
        }
        while (output.isNotEmpty() && output.first().isEmpty()) output.removeAt(0)
        while (output.isNotEmpty() && output.last().isEmpty()) output.removeAt(output.lastIndex)
        return output.joinToString("\n").trimEnd() + "\n"
    }

    fun minify(input: String): String {
        val lines = input.replace("\r\n", "\n").split('\n')
        val output = mutableListOf<String>()
        var multilineDelimiter: String? = null
        for (raw in lines) {
            val line = raw.trimEnd()
            if (multilineDelimiter != null) {
                output.add(line)
                if (line.contains(multilineDelimiter)) multilineDelimiter = null
                continue
            }
            val content = line.trimStart()
            if (content.isEmpty() || content.startsWith("#")) continue
            output.add(
                when {
                    content.startsWith("[[") -> normalizeHeader(content, arrayTable = true)
                    content.startsWith("[") -> normalizeHeader(content, arrayTable = false)
                    else -> normalizeAssignment(content)
                },
            )
            val triple = tripleQuoteDelimiter(content)
            if (triple != null && content.windowed(triple.length).count { it == triple } % 2 == 1) {
                multilineDelimiter = triple
            }
        }
        return output.joinToString("\n") { it.trimEnd() }.trim()
    }

    /** 规范化赋值行：仅处理键值等号两侧空白，保留字符串内 `=` / `#` 与行尾注释。 */
    private fun normalizeAssignment(line: String): String {
        val eq = indexOutsideQuotes(line, '=')
        if (eq < 0) return line.trim()
        val key = line.substring(0, eq).trim()
        val rest = line.substring(eq + 1)
        val hash = indexOutsideQuotes(rest, '#')
        val value = (if (hash >= 0) rest.substring(0, hash) else rest).trim()
        val comment = if (hash >= 0) rest.substring(hash).trim() else ""
        return buildString {
            append(key).append(" = ").append(value)
            if (comment.isNotEmpty()) append(' ').append(comment)
        }
    }

    private fun normalizeHeader(line: String, arrayTable: Boolean): String {
        val hash = indexOutsideQuotes(line, '#')
        val headerPart = (if (hash >= 0) line.substring(0, hash) else line).trim()
        val comment = if (hash >= 0) line.substring(hash).trim() else ""
        val open = if (arrayTable) 2 else 1
        val close = if (arrayTable) 2 else 1
        val inner = if (headerPart.length >= open + close + 1) {
            headerPart.substring(open, headerPart.length - close)
        } else {
            headerPart
        }
        val normalized = inner.split('.').joinToString(".") { it.trim() }
        val brackets = if (arrayTable) "[[" else "["
        val closeBrackets = if (arrayTable) "]]" else "]"
        return buildString {
            append(brackets).append(normalized).append(closeBrackets)
            if (comment.isNotEmpty()) append(' ').append(comment)
        }
    }

    private fun indexOutsideQuotes(text: String, target: Char): Int {
        var quote: Char? = null
        var escaped = false
        for (i in text.indices) {
            val c = text[i]
            if (quote != null) {
                if (escaped) {
                    escaped = false
                } else if (c == '\\' && quote == '"') {
                    escaped = true
                } else if (c == quote) {
                    quote = null
                }
            } else if (c == '"' || c == '\'') {
                quote = c
            } else if (c == target) {
                return i
            }
        }
        return -1
    }

    private fun tripleQuoteDelimiter(content: String): String? = when {
        content.contains("\"\"\"") -> "\"\"\""
        content.contains("'''") -> "'''"
        else -> null
    }
}
