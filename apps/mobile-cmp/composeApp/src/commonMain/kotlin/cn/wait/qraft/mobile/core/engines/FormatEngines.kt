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

/** JSON 对象键排序模式，与桌面端 JsonKeySortMode 的常用子集对齐（数组顺序始终不变）。 */
enum class JsonSortMode(val zh: String, val en: String) {
    Alpha("A→Z", "A→Z"),
    Natural("自然排序", "Natural"),
    Length("键长度", "Length"),
    Hex("十六进制", "Hex"),
    Reverse("逆序", "Reverse"),
}

object JsonTools {
    // 严格解析对齐桌面端 JSON.parse：裸键、单引号等语法错误交由显式「修复」处理。
    private val json = Json

    fun parse(text: String): JsonElement {
        require(text.isNotBlank()) { "JSON 不能为空" }
        return json.parseToJsonElement(text)
    }

    @OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
    fun format(
        text: String,
        indent: Int = 2,
        sortKeys: Boolean = false,
        sortMode: JsonSortMode? = null,
    ): String {
        var element = parse(text)
        val mode = sortMode ?: if (sortKeys) JsonSortMode.Alpha else null
        if (mode != null) element = sortWithMode(element, mode)
        val pretty = Json {
            prettyPrint = true
            prettyPrintIndent = " ".repeat(indent.coerceIn(1, 8))
        }
        return pretty.encodeToString(JsonElement.serializer(), element)
    }

    fun minify(text: String): String =
        Json.encodeToString(JsonElement.serializer(), parse(text))

    fun sortRecursively(element: JsonElement): JsonElement = sortWithMode(element, JsonSortMode.Alpha)

    /** 按指定模式递归排序对象键；数组保持原顺序，仅递归处理元素。 */
    fun sortWithMode(element: JsonElement, mode: JsonSortMode, descending: Boolean = false): JsonElement =
        when (element) {
            is JsonObject -> {
                val keys = element.keys.toList()
                val ordered = when (mode) {
                    JsonSortMode.Reverse -> keys.reversed()
                    else -> keys.sortedWith(keyComparator(mode, descending))
                }
                JsonObject(ordered.associateWith { sortWithMode(element.getValue(it), mode, descending) })
            }
            is JsonArray -> JsonArray(element.map { sortWithMode(it, mode, descending) })
            else -> element
        }

    private fun keyComparator(mode: JsonSortMode, descending: Boolean): Comparator<String> {
        val flip = if (descending) -1 else 1
        return Comparator { a, b ->
            val diff = when (mode) {
                JsonSortMode.Natural -> naturalCompare(a, b).let { if (it != 0) it else a.compareTo(b) }
                JsonSortMode.Length -> a.length.compareTo(b.length).let { if (it != 0) it else a.compareTo(b) }
                JsonSortMode.Hex -> {
                    val ha = hexValueOf(a)
                    val hb = hexValueOf(b)
                    when {
                        ha != null && hb != null && ha != hb -> ha.compareTo(hb)
                        ha != null && hb == null -> -1
                        ha == null && hb != null -> 1
                        else -> a.compareTo(b)
                    }
                }
                else -> a.compareTo(b)
            }
            diff * flip
        }
    }

    private fun hexValueOf(key: String): Long? {
        val match = Regex("0x[0-9a-fA-F]+|[0-9a-fA-F]{2,}").find(key) ?: return null
        return match.value.removePrefix("0x").removePrefix("0X").toLongOrNull(16)
    }

    private fun naturalCompare(a: String, b: String): Int {
        val sa = Regex("\\d+|\\D+").findAll(a).map { it.value }.toList()
        val sb = Regex("\\d+|\\D+").findAll(b).map { it.value }.toList()
        val len = minOf(sa.size, sb.size)
        for (i in 0 until len) {
            val x = sa[i]
            val y = sb[i]
            if (x == y) continue
            val bothDigits = x.first().isDigit() && y.first().isDigit()
            if (bothDigits) {
                val nx = x.trimStart('0')
                val ny = y.trimStart('0')
                if (nx.length != ny.length) return nx.length.compareTo(ny.length)
                val cmp = nx.compareTo(ny)
                if (cmp != 0) return cmp
                return x.length.compareTo(y.length)
            }
            val cmp = x.compareTo(y)
            if (cmp != 0) return cmp
        }
        return sa.size.compareTo(sb.size)
    }

    /** 生成 TypeScript 类型；对象数组合并字段并标注可选属性，根数组/原始值输出类型别名。 */
    fun toTypeScript(text: String, rootName: String = "Root"): String =
        TypeScriptBuilder().render(parse(text), rootName)

    fun escape(text: String): String = TextCodec.jsonEscape(text)

    fun unescape(text: String): String = TextCodec.jsonUnescape(text)

    /** 允许省略 `$` 的 JMESPath 风格路径（如 `items[0].name`），内部转为等价 JSONPath。 */
    fun normalizeQuery(path: String): String {
        val trimmed = path.trim()
        require(trimmed.isNotEmpty()) { "查询表达式不能为空" }
        return when {
            trimmed.startsWith("$") -> trimmed
            trimmed.startsWith("[") -> "$$trimmed"
            else -> "$.$trimmed"
        }
    }

    /** 粗粒度输入格式嗅探，用于在 JSON 工具中提示非 JSON 输入；不替代严格解析。 */
    fun sniffFormat(text: String): String {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return "empty"
        if (trimmed.startsWith("<") && trimmed.contains('>')) return "xml"
        val looksJson = (trimmed.startsWith("{") && trimmed.endsWith("}")) ||
            (trimmed.startsWith("[") && trimmed.endsWith("]")) ||
            trimmed.startsWith("\"")
        if (looksJson && runCatching { parse(trimmed) }.isSuccess) return "json"
        val lines = trimmed.lines().map { it.trim() }.filter { it.isNotEmpty() }
        if (lines.size >= 2 && lines.all { it.startsWith("{") && it.endsWith("}") } &&
            lines.all { runCatching { parse(it) }.isSuccess }
        ) {
            return "ndjson"
        }
        if (looksJson) return "json"
        if (lines.any { it.startsWith("[") && it.endsWith("]") } &&
            lines.any { Regex("^[\\w.-]+\\s*=").containsMatchIn(it) }
        ) {
            return "toml"
        }
        for (delimiter in listOf(',', '\t', ';')) {
            if (lines.size >= 2 && lines.all { it.contains(delimiter) }) {
                val counts = lines.map { row -> row.count { it == delimiter } }
                if (counts.distinct().size == 1) return if (delimiter == '\t') "tsv" else "csv"
            }
        }
        if (lines.any { Regex("^[\\w.-]+\\s*:\\s").containsMatchIn(it) || it.startsWith("- ") }) return "yaml"
        return "text"
    }

    /** 支持 $.a.b、$['a']、$[0]、$[*]、$..key、$[1:4:2] 与 [?(...)] 轻量过滤的 JSONPath，兼容省略 `$` 的 JMESPath 路径。 */
    fun query(root: JsonElement, path: String): List<JsonElement> {
        val trimmed = normalizeQuery(path)
        var current = listOf(root)
        var i = 1
        while (i < trimmed.length) {
            when {
                trimmed.startsWith("..", i) -> {
                    i += 2
                    if (i < trimmed.length && trimmed[i] == '*') {
                        current = current.flatMap { descendants(it) }.distinct()
                        i++
                        continue
                    }
                    val start = i
                    while (i < trimmed.length && (trimmed[i].isLetterOrDigit() || trimmed[i] == '_')) i++
                    val key = trimmed.substring(start, i)
                    require(key.isNotEmpty()) { "递归查询缺少字段名" }
                    current = current.flatMap { descendants(it) }.mapNotNull { (it as? JsonObject)?.get(key) }
                }
                trimmed[i] == '.' -> {
                    i++
                    if (i < trimmed.length && trimmed[i] == '*') {
                        current = current.flatMap { node ->
                            when (node) {
                                is JsonArray -> node.toList()
                                is JsonObject -> node.values.toList()
                                else -> emptyList()
                            }
                        }
                        i++
                        continue
                    }
                    val start = i
                    while (i < trimmed.length && (trimmed[i].isLetterOrDigit() || trimmed[i] == '_' || trimmed[i] == '-')) i++
                    val key = trimmed.substring(start, i)
                    require(key.isNotEmpty()) { "JSONPath 字段名为空" }
                    current = current.mapNotNull { (it as? JsonObject)?.get(key) }
                }
                trimmed[i] == '[' -> {
                    val end = findBracketEnd(trimmed, i)
                    require(end > i) { "JSONPath 方括号未闭合" }
                    val body = trimmed.substring(i + 1, end).trim()
                    current = when {
                        body == "*" -> current.flatMap { node ->
                            when (node) {
                                is JsonArray -> node.toList()
                                is JsonObject -> node.values.toList()
                                else -> emptyList()
                            }
                        }
                        body.startsWith("?(") && body.endsWith(")") -> {
                            val expr = body.substring(2, body.length - 1).trim()
                            current.flatMap { node ->
                                val items = when (node) {
                                    is JsonArray -> node.toList()
                                    is JsonObject -> node.values.toList()
                                    else -> emptyList()
                                }
                                items.filter { matchesFilter(it, expr) }
                            }
                        }
                        ':' in body && !body.startsWith("'") && !body.startsWith("\"") -> {
                            current.flatMap { node -> if (node is JsonArray) slice(node, body) else emptyList() }
                        }
                        else -> {
                            val key = body.removeSurrounding("'").removeSurrounding("\"")
                            val index = key.toIntOrNull()
                            current.mapNotNull { node ->
                                when {
                                    index != null && node is JsonArray -> {
                                        val safe = if (index < 0) node.size + index else index
                                        node.getOrNull(safe)
                                    }
                                    node is JsonObject -> node[key]
                                    else -> null
                                }
                            }
                        }
                    }
                    i = end + 1
                }
                else -> i++
            }
        }
        return current
    }

    private fun findBracketEnd(path: String, start: Int): Int {
        var quote: Char? = null
        var depth = 0
        var i = start + 1
        while (i < path.length) {
            val c = path[i]
            if (quote != null) {
                if (c == quote) quote = null
            } else {
                when (c) {
                    '\'', '"' -> quote = c
                    '(' -> depth++
                    ')' -> depth = (depth - 1).coerceAtLeast(0)
                    ']' -> if (depth == 0) return i
                }
            }
            i++
        }
        return -1
    }

    private fun slice(array: JsonArray, body: String): List<JsonElement> {
        val parts = body.split(':')
        val n = array.size
        val step = parts.getOrNull(2)?.trim()?.takeIf { it.isNotEmpty() }?.toIntOrNull() ?: 1
        require(step != 0) { "JSONPath 切片步长不能为 0" }
        var start = parts.getOrNull(0)?.trim()?.takeIf { it.isNotEmpty() }?.toIntOrNull() ?: if (step > 0) 0 else n - 1
        var end = parts.getOrNull(1)?.trim()?.takeIf { it.isNotEmpty() }?.toIntOrNull() ?: if (step > 0) n else -n - 1
        if (start < 0) start += n
        if (end < 0 && parts.getOrNull(1)?.trim()?.isNotEmpty() == true) end += n
        val out = mutableListOf<JsonElement>()
        var index = start
        if (step > 0) {
            index = index.coerceAtLeast(0)
            val limit = end.coerceAtMost(n)
            while (index < limit) {
                array.getOrNull(index)?.let { out.add(it) }
                index += step
            }
        } else {
            index = index.coerceAtMost(n - 1)
            val limit = if (end < -1) end else end.coerceAtLeast(-1)
            while (index > limit && index >= 0) {
                array.getOrNull(index)?.let { out.add(it) }
                index += step
            }
        }
        return out
    }

    private fun matchesFilter(element: JsonElement, expression: String): Boolean {
        val comparator = Regex("^@\\.?([\\w.\\-]+)\\s*(==|!=|<=|>=|<|>)\\s*(.+)$").find(expression)
        if (comparator != null) {
            val field = resolveField(element, comparator.groupValues[1])
            val expected = parseOperand(comparator.groupValues[3].trim())
            return compareValues(field, expected, comparator.groupValues[2])
        }
        val exists = Regex("^@\\.?([\\w.\\-]+)$").find(expression) ?: return false
        return resolveField(element, exists.groupValues[1]) != null
    }

    private fun resolveField(element: JsonElement, path: String): JsonElement? {
        var current: JsonElement? = element
        for (part in path.split('.')) {
            if (part.isEmpty()) continue
            current = when (val node = current) {
                is JsonObject -> node[part]
                is JsonArray -> part.toIntOrNull()?.let { node.getOrNull(if (it < 0) node.size + it else it) }
                else -> null
            }
            if (current == null) return null
        }
        return current
    }

    private fun parseOperand(raw: String): JsonElement {
        val text = raw.trim()
        if ((text.startsWith("'") && text.endsWith("'")) || (text.startsWith("\"") && text.endsWith("\""))) {
            return JsonPrimitive(text.substring(1, text.length - 1))
        }
        return when (text) {
            "true" -> JsonPrimitive(true)
            "false" -> JsonPrimitive(false)
            "null" -> JsonNull
            else -> text.toDoubleOrNull()?.let { JsonPrimitive(it) } ?: JsonPrimitive(text)
        }
    }

    private fun compareValues(left: JsonElement?, right: JsonElement, op: String): Boolean {
        if (left == null) return op == "!="
        val leftValue = when (left) {
            is JsonNull -> null
            is JsonPrimitive -> left.content
            else -> left.toString()
        }
        val rightValue = when (right) {
            is JsonNull -> null
            is JsonPrimitive -> right.content
            else -> right.toString()
        }
        if (op == "==" || op == "!=") {
            val equal = if (left is JsonPrimitive && right is JsonPrimitive) {
                val ln = left.content.toDoubleOrNull()
                val rn = right.content.toDoubleOrNull()
                if (ln != null && rn != null && !left.isString && !right.isString) ln == rn else leftValue == rightValue
            } else {
                leftValue == rightValue
            }
            return if (op == "==") equal else !equal
        }
        val ln = leftValue?.toDoubleOrNull()
        val rn = rightValue?.toDoubleOrNull()
        val cmp = if (ln != null && rn != null) ln.compareTo(rn) else (leftValue ?: "").compareTo(rightValue ?: "")
        return when (op) {
            "<" -> cmp < 0
            "<=" -> cmp <= 0
            ">" -> cmp > 0
            ">=" -> cmp >= 0
            else -> false
        }
    }

    private fun descendants(element: JsonElement): List<JsonElement> = when (element) {
        is JsonObject -> listOf(element) + element.values.flatMap { descendants(it) }
        is JsonArray -> listOf(element) + element.flatMap { descendants(it) }
        else -> listOf(element)
    }

    private class TypeScriptBuilder {
        private val definitions = LinkedHashMap<String, String>()
        private val usedNames = mutableSetOf<String>()

        fun render(root: JsonElement, rootName: String): String {
            val safeRoot = sanitizeTypeName(rootName).ifEmpty { "Root" }
            return when (root) {
                is JsonObject -> {
                    val name = allocate(safeRoot)
                    buildInterface(name, listOf(root))
                    renderDefinitions()
                }
                is JsonArray -> {
                    val element = typeOfValues(root.toList(), "${safeRoot}Item")
                    val type = wrapArray(element)
                    renderDefinitions() + "export type $safeRoot = $type;\n"
                }
                else -> "export type $safeRoot = ${primitiveType(root, safeRoot)};\n"
            }
        }

        private fun renderDefinitions(): String =
            definitions.entries.joinToString("\n") { (name, body) -> "export interface $name {\n$body}\n" }

        private fun allocate(base: String): String {
            val cleaned = sanitizeTypeName(base).ifEmpty { "Item" }
            var candidate = cleaned
            var suffix = 2
            while (!usedNames.add(candidate.lowercase())) {
                candidate = "$cleaned$suffix"
                suffix++
            }
            return candidate
        }

        private fun buildInterface(name: String, objects: List<JsonObject>) {
            definitions[name] = ""
            val keys = LinkedHashSet<String>()
            objects.forEach { keys.addAll(it.keys) }
            val body = StringBuilder()
            keys.forEach { key ->
                val values = objects.filter { it.containsKey(key) }.map { it[key]!! }
                val optional = values.size < objects.size
                val safeKey = if (Regex("[A-Za-z_$][A-Za-z0-9_$]*").matches(key)) {
                    key
                } else {
                    "\"" + key.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n") + "\""
                }
                body.append("  ").append(safeKey).append(if (optional) "?" else "").append(": ")
                    .append(typeOfValues(values, key)).append(";\n")
            }
            definitions[name] = body.toString()
        }

        private fun typeOfValues(values: List<JsonElement>, suggestedName: String): String {
            if (values.isEmpty()) return "unknown"
            val nullable = values.any { it is JsonNull } && values.any { it !is JsonNull }
            val nonNull = values.filterNot { it is JsonNull }
            if (nonNull.isEmpty()) return "null"
            val base = when {
                nonNull.all { it is JsonObject } -> {
                    val objects = nonNull.map { it as JsonObject }
                    val name = allocate(suggestedName)
                    buildInterface(name, objects)
                    name
                }
                nonNull.all { it is JsonArray } -> {
                    val elements = nonNull.flatMap { (it as JsonArray).toList() }
                    wrapArray(typeOfValues(elements, "${suggestedName}Item"))
                }
                else -> nonNull.map { primitiveType(it, suggestedName) }.distinct().joinToString(" | ")
            }
            return if (nullable) "$base | null" else base
        }

        private fun primitiveType(value: JsonElement, suggestedName: String): String = when (value) {
            is JsonObject -> {
                val name = allocate(suggestedName)
                buildInterface(name, listOf(value))
                name
            }
            is JsonArray -> wrapArray(typeOfValues(value.toList(), "${suggestedName}Item"))
            is JsonNull -> "null"
            is JsonPrimitive -> when {
                value.isString -> "string"
                value.booleanOrNull != null -> "boolean"
                else -> "number"
            }
        }

        private fun wrapArray(element: String): String =
            if (" | " in element && !element.startsWith("(")) "($element)[]" else "$element[]"

        private fun sanitizeTypeName(raw: String): String {
            val parts = raw.split(Regex("[^A-Za-z0-9]+")).filter { it.isNotEmpty() }
            val name = parts.joinToString("") { it.replaceFirstChar { c -> c.uppercaseChar() } }
                .filter { it.isLetterOrDigit() || it == '_' || it == '$' }
            return when {
                name.isEmpty() -> ""
                name.first().isDigit() -> "_$name"
                else -> name
            }
        }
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
    private val dialectKeywords = mapOf(
        "mysql" to setOf(
            "AUTO_INCREMENT", "ENGINE", "CHARSET", "COLLATE", "UNSIGNED", "ZEROFILL", "REPLACE",
            "STRAIGHT_JOIN", "SQL_CALC_FOUND_ROWS", "FORCE", "IGNORE", "DUPLICATE", "LOCK",
            "UNLOCK", "SHOW", "DESCRIBE", "EXPLAIN", "DATABASES", "FULLTEXT", "SPATIAL",
        ),
        "postgres" to setOf(
            "RETURNING", "ILIKE", "SIMILAR", "CONFLICT", "DO", "NOTHING", "LATERAL", "MATERIALIZED",
            "SERIAL", "BIGSERIAL", "SMALLSERIAL", "JSONB", "UUID", "ARRAY", "ANY", "SOME",
            "FILTER", "OVER", "PARTITION", "WINDOW", "TRUNCATE", "GENERATED", "ALWAYS",
            "IDENTITY", "NULLS", "FIRST", "LAST",
        ),
    )
    private val newlineBefore = setOf(
        "SELECT", "FROM", "WHERE", "GROUP", "ORDER", "HAVING", "LIMIT", "OFFSET",
        "INSERT", "UPDATE", "DELETE", "VALUES", "SET", "UNION", "LEFT", "RIGHT", "INNER",
        "FULL", "CROSS", "JOIN", "CREATE", "ALTER", "DROP", "WITH",
    )

    private val spaceBeforeParen = setOf("IN", "VALUES", "EXISTS", "AS", "ON", "USING", "FROM", "WHERE", "AND", "OR", "NOT")
    private val comparisonOperators = setOf("=", "<>", "!=", "<=", ">=", "<", ">")

    /** [dialect] 支持 standard / mysql / postgres，额外方言关键字集用于大写与函数调用识别。 */
    fun format(input: String, uppercaseKeywords: Boolean = true, indent: Int = 2, dialect: String = "standard"): String {
        val activeKeywords = when (dialect.lowercase()) {
            "mysql" -> keywords + dialectKeywords.getValue("mysql")
            "postgres", "postgresql" -> keywords + dialectKeywords.getValue("postgres")
            else -> keywords
        }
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
            val isKeyword = upper in activeKeywords
            val text = if (isKeyword && uppercaseKeywords) upper else token

            if (token == "(") {
                val prev = tokens.getOrNull(index - 1)?.uppercase()
                val functionCall = prev != null && prev !in activeKeywords && prev !in spaceBeforeParen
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
