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

    fun format(input: String, uppercaseKeywords: Boolean = true, indent: Int = 2): String {
        val tokens = tokenize(input)
        val out = StringBuilder()
        var depth = 0
        var lineStart = true
        var pendingSpace = false
        fun newline() {
            while (out.isNotEmpty() && out.last() == ' ') out.deleteCharAt(out.lastIndex)
            if (out.isNotEmpty()) out.append('\n')
            out.append(" ".repeat(depth * indent))
            lineStart = true
            pendingSpace = false
        }
        tokens.forEachIndexed { index, token ->
            val upper = token.uppercase()
            val isKeyword = upper in keywords
            val text = if (isKeyword && uppercaseKeywords) upper else token
            when {
                token == "(" -> {
                    if (pendingSpace && !lineStart) out.append(' ')
                    out.append('(')
                    depth++
                    pendingSpace = true
                }
                token == ")" -> {
                    depth = (depth - 1).coerceAtLeast(0)
                    if (out.isNotEmpty() && out.last() == '\n') Unit else if (out.isNotEmpty() && out.last() == ' ') out.deleteCharAt(out.lastIndex)
                    out.append(')')
                    pendingSpace = true
                }
                token == "," -> {
                    out.append(',')
                    newline()
                }
                token == ";" -> {
                    out.append(';')
                    newline()
                }
                isKeyword && upper in newlineBefore && !lineStart -> {
                    // GROUP BY / ORDER BY 作为整体处理
                    if (upper == "BY") {
                        out.append(' ').append(text)
                        pendingSpace = true
                    } else {
                        newline()
                        out.append(text)
                        pendingSpace = true
                    }
                }
                isKeyword && upper == "BY" -> {
                    out.append(' ').append(text)
                    pendingSpace = true
                }
                else -> {
                    if (pendingSpace && !lineStart) out.append(' ')
                    out.append(text)
                    pendingSpace = true
                }
            }
            lineStart = false
            if (index == tokens.lastIndex) Unit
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

    fun minify(input: String): String =
        input.trim()
            .replace(Regex(">\\s+<"), "><")
            .replace(Regex(">\\s+"), ">")
            .replace(Regex("\\s+<"), "<")
            .replace(Regex("\\s{2,}"), " ")

    private fun findTagEnd(text: String, start: Int): Int {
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
    fun format(input: String, indentSize: Int = 2): String {
        val lines = input.replace("\r\n", "\n").split('\n')
        val output = mutableListOf<String>()
        val indentStack = mutableListOf(0)
        var previousBlank = false
        for (raw in lines) {
            if (raw.isBlank()) {
                if (!previousBlank) output.add("")
                previousBlank = true
                continue
            }
            previousBlank = false
            val leading = raw.takeWhile { it == ' ' }.length
            val content = raw.trim()
            while (indentStack.size > 1 && leading < indentStack.last()) indentStack.removeAt(indentStack.lastIndex)
            if (leading > indentStack.last()) indentStack.add(leading)
            val level = indentStack.indexOfLast { it <= leading }
            output.add(" ".repeat(level * indentSize) + content.trimEnd())
        }
        while (output.isNotEmpty() && output.first().isEmpty()) output.removeAt(0)
        while (output.isNotEmpty() && output.last().isEmpty()) output.removeAt(output.lastIndex)
        return output.joinToString("\n")
    }

    fun minify(input: String): String = input.replace("\r\n", "\n").split('\n')
        .filter { it.isNotBlank() && !it.trimStart().startsWith("#") }
        .joinToString("\n") { it.trimEnd() }
}

object TomlFormatter {
    fun format(input: String): String {
        var inMultiline = false
        return input.replace("\r\n", "\n").split('\n').map { raw ->
            val line = raw.trimEnd()
            if (!inMultiline && line.count { it == '"' } % 2 != 0) inMultiline = true
            else if (inMultiline && line.count { it == '"' } % 2 != 0) inMultiline = false
            if (inMultiline) return@map line
            val content = line.trimStart()
            when {
                content.startsWith("#") || content.isEmpty() -> line
                content.startsWith("[") -> content.replace(Regex("\\s*\\[\\s*"), "[")
                    .replace(Regex("\\s*]"), "]")
                else -> normalizeAssignment(content)
            }
        }.joinToString("\n").trimEnd() + "\n"
    }

    fun minify(input: String): String = input.replace("\r\n", "\n").split('\n')
        .map { it.trim() }
        .filter { it.isNotEmpty() && !it.startsWith("#") }
        .joinToString("\n") { normalizeAssignment(it) }

    private fun normalizeAssignment(line: String): String {
        var inString = false
        var i = 0
        while (i < line.length) {
            val c = line[i]
            if (c == '"' && (i == 0 || line[i - 1] != '\\')) inString = !inString
            if (c == '=' && !inString) {
                val key = line.substring(0, i).trim()
                val value = line.substring(i + 1).trim()
                return "$key = $value"
            }
            i++
        }
        return line
    }
}
