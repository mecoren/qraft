package cn.wait.qraft.mobile.core.engines

/**
 * TOML 文档格式化器（TOML 1.0 常用子集）：
 * 保留注释/空行/多行字符串/数组换行与表头结构，支持 2/4 空格缩进、键对齐与键排序；
 * 语法错误携带行列位置。
 */

private val TomlBareKeyPattern = Regex("[A-Za-z0-9_-]+")

object TomlFormatter {
    fun format(
        input: String,
        indentSize: Int = 2,
        alignEntries: Boolean = false,
        reorderKeys: Boolean = false,
    ): String {
        if (input.isBlank()) return ""
        val indent = indentSize.coerceIn(1, 8)
        val statements = TomlParser(input).parse()
        val ordered = if (reorderKeys) reorderStatements(statements) else statements
        val rendered = renderStatements(ordered, indent, alignEntries, minify = false)
        return rendered.trimEnd() + "\n"
    }

    fun minify(input: String): String {
        if (input.isBlank()) return ""
        val statements = TomlParser(input).parse()
        return renderStatements(statements, 2, alignEntries = false, minify = true).trim()
    }

    private fun reorderStatements(statements: List<TomlStmt>): List<TomlStmt> {
        val result = statements.toMutableList()
        var sectionStart = 0
        var index = 0
        fun sortRange(start: Int, end: Int) {
            val slots = mutableListOf<Int>()
            val entries = mutableListOf<TomlKeyValue>()
            for (i in start until end) {
                val stmt = result[i]
                if (stmt is TomlKeyValue) {
                    slots.add(i)
                    entries.add(stmt)
                }
            }
            if (entries.size <= 1) return
            val sorted = entries.sortedWith(
                compareBy<TomlKeyValue> { sortKey(it.key).lowercase() }.thenBy { sortKey(it.key) },
            )
            slots.forEachIndexed { slotIndex, slot -> result[slot] = sorted[slotIndex] }
        }
        while (index < result.size) {
            if (result[index] is TomlHeader) {
                sortRange(sectionStart, index)
                sectionStart = index + 1
            }
            index++
        }
        sortRange(sectionStart, result.size)
        return result
    }

    private fun sortKey(key: String): String {
        val parts = splitKeyPath(key)
        return parts.joinToString(".") { part ->
            val trimmed = part.trim()
            when {
                trimmed.length >= 2 && trimmed.startsWith("\"") && trimmed.endsWith("\"") ->
                    trimmed.substring(1, trimmed.length - 1)
                trimmed.length >= 2 && trimmed.startsWith("'") && trimmed.endsWith("'") ->
                    trimmed.substring(1, trimmed.length - 1)
                else -> trimmed
            }
        }
    }

    private fun renderStatements(
        statements: List<TomlStmt>,
        indentSize: Int,
        alignEntries: Boolean,
        minify: Boolean,
    ): String {
        val lines = mutableListOf<String>()
        val alignWidths = IntArray(statements.size)
        if (alignEntries && !minify) {
            var runStart = -1
            fun finishRun(end: Int) {
                if (runStart < 0) return
                val width = (runStart until end).filter { statements[it] is TomlKeyValue }
                    .maxOfOrNull { (statements[it] as TomlKeyValue).key.length } ?: 0
                for (j in runStart until end) if (statements[j] is TomlKeyValue) alignWidths[j] = width
                runStart = -1
            }
            for (i in statements.indices) {
                when (statements[i]) {
                    is TomlKeyValue -> if (runStart < 0) runStart = i
                    is TomlBlank, is TomlComment, is TomlHeader -> finishRun(i)
                }
            }
            finishRun(statements.size)
        }
        var lastWasBlank = true
        statements.forEachIndexed { index, stmt ->
            when (stmt) {
                is TomlBlank -> if (!minify && !lastWasBlank) {
                    lines.add("")
                    lastWasBlank = true
                }
                is TomlComment -> if (!minify) {
                    if (stmt.text.isNotEmpty()) {
                        lines.add(stmt.text)
                        lastWasBlank = false
                    }
                }
                is TomlHeader -> if (!minify) {
                    stmt.leadingComments.forEach { lines.add(it) }
                    val brackets = if (stmt.arrayTable) "[[" else "["
                    val close = if (stmt.arrayTable) "]]" else "]"
                    val suffix = if (stmt.inlineComment != null) " ${stmt.inlineComment}" else ""
                    lines.add(brackets + stmt.path.joinToString(".") + close + suffix)
                    lastWasBlank = false
                }
                is TomlKeyValue -> {
                    if (!minify) stmt.leadingComments.forEach { lines.add(it) }
                    val key = if (alignWidths[index] > 0) stmt.key.padEnd(alignWidths[index]) else stmt.key
                    val kvComment = if (stmt.inlineComment != null) " ${stmt.inlineComment}" else ""
                    when (val value = stmt.value) {
                        is TomlScalar -> {
                            lines.add("$key = ${value.raw}$kvComment")
                        }
                        is TomlMultiline -> {
                            lines.add("$key = ${value.rawLines.first()}$kvComment")
                            value.rawLines.drop(1).forEach { lines.add(it) }
                        }
                        is TomlArray -> {
                            if (minify) {
                                val body = value.elements.joinToString(", ") { collapseElement(it.raw) }
                                lines.add("$key = [$body]$kvComment")
                            } else if (!value.multiline) {
                                val body = value.elements.joinToString(", ") { collapseElement(it.raw) }
                                lines.add("$key = [$body]$kvComment")
                            } else {
                                lines.add("$key = [$kvComment")
                                val pad = " ".repeat(indentSize)
                                value.elements.forEach { element ->
                                    element.leadingComments.forEach { lines.add(pad + it) }
                                    val comment = if (element.inlineComment != null) " ${element.inlineComment}" else ""
                                    lines.add("$pad${collapseElement(element.raw)},$comment")
                                }
                                lines.add("]")
                            }
                        }
                        is TomlInlineTable -> {
                            lines.add("$key = ${renderInlineTable(value)}$kvComment")
                        }
                    }
                    lastWasBlank = false
                }
            }
        }
        return lines.joinToString("\n")
    }

    private fun renderInlineTable(table: TomlInlineTable): String {
        val parts = table.entries.map { (key, value) ->
            when (value) {
                is TomlScalar -> "$key = ${value.raw}"
                is TomlArray -> "$key = [${value.elements.joinToString(", ") { collapseElement(it.raw) }}]"
                is TomlInlineTable -> "$key = ${renderInlineTable(value)}"
                is TomlMultiline -> "$key = ${value.rawLines.joinToString(" ")}"
            }
        }
        return "{ " + parts.joinToString(", ") + " }"
    }

    private fun collapseElement(raw: String): String {
        val trimmed = raw.trim()
        if (!trimmed.contains('\n')) return trimmed
        return collapseWhitespaceOutsideStrings(trimmed)
    }

    private fun collapseWhitespaceOutsideStrings(text: String): String {
        val sb = StringBuilder()
        var quote: Char? = null
        var lastSpace = false
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (quote != null) {
                sb.append(c)
                if (quote == '"' && c == '\\' && i + 1 < text.length) {
                    sb.append(text[i + 1])
                    i += 2
                    continue
                }
                if (c == quote) quote = null
                lastSpace = false
            } else {
                when {
                    c == '"' || c == '\'' -> {
                        quote = c
                        sb.append(c)
                        lastSpace = false
                    }
                    c.isWhitespace() -> {
                        if (!lastSpace && sb.isNotEmpty()) sb.append(' ')
                        lastSpace = true
                    }
                    else -> {
                        sb.append(c)
                        lastSpace = false
                    }
                }
            }
            i++
        }
        return sb.toString().trim()
    }

    private sealed interface TomlStmt
    private class TomlBlank : TomlStmt
    private class TomlComment(val text: String) : TomlStmt
    private class TomlHeader(
        val path: List<String>,
        val arrayTable: Boolean,
        val inlineComment: String?,
        val leadingComments: List<String> = emptyList(),
    ) : TomlStmt

    private class TomlKeyValue(
        val key: String,
        val value: TomlValue,
        val inlineComment: String?,
        val leadingComments: List<String> = emptyList(),
    ) : TomlStmt

    private sealed interface TomlValue
    private class TomlScalar(val raw: String) : TomlValue
    private class TomlMultiline(val rawLines: List<String>) : TomlValue
    private class TomlArray(val elements: List<TomlArrayElement>, val multiline: Boolean) : TomlValue
    private class TomlInlineTable(val entries: List<Pair<String, TomlValue>>) : TomlValue
    private data class TomlArrayElement(
        val raw: String,
        val leadingComments: List<String> = emptyList(),
        val inlineComment: String? = null,
    )

    private class TomlParser(input: String) {
        private val lines: List<String>
        private var pos = 0

        init {
            val raw = input.replace("\r\n", "\n").replace('\r', '\n').split('\n').toMutableList()
            if (raw.isNotEmpty() && raw.last().isEmpty()) raw.removeAt(raw.lastIndex)
            lines = raw
        }

        fun parse(): List<TomlStmt> {
            val statements = mutableListOf<TomlStmt>()
            var pendingComments = mutableListOf<String>()
            var lastWasBlank = true
            while (pos < lines.size) {
                val line = lines[pos]
                val lineNumber = pos + 1
                val trimmed = line.trim()
                if (trimmed.isEmpty()) {
                    if (!lastWasBlank) {
                        statements.add(TomlBlank())
                        lastWasBlank = true
                    }
                    pos++
                    continue
                }
                if (trimmed.startsWith("#")) {
                    pendingComments.add(trimmed)
                    lastWasBlank = false
                    pos++
                    continue
                }
                lastWasBlank = false
                if (trimmed.startsWith("[")) {
                    statements.add(parseHeader(line, lineNumber, pendingComments))
                    pendingComments = mutableListOf()
                    pos++
                    continue
                }
                val (splitCode, splitComment) = splitTomlComment(line)
                val eq = findTopLevelEqual(splitCode, lineNumber)
                if (eq < 0) throw TomlFormatException(lineNumber, 1, "缺少等号 '='")
                val keyRaw = splitCode.substring(0, eq).trim()
                if (keyRaw.isEmpty()) throw TomlFormatException(lineNumber, 1, "键不能为空")
                val key = normalizeKey(keyRaw, lineNumber)
                val valueText = splitCode.substring(eq + 1).trim()
                pos++
                if (valueText.isEmpty()) throw TomlFormatException(lineNumber, eq + 2, "值不能为空")
                var inlineComment = splitComment
                val value: TomlValue = when {
                    valueText.startsWith("\"\"\"") || valueText.startsWith("'''") -> {
                        val (multiline, comment) = parseMultiline(valueText, lineNumber, inlineComment)
                        inlineComment = comment
                        TomlMultiline(multiline)
                    }
                    valueText.startsWith("[") || valueText.startsWith("{") -> {
                        val (combined, trailingComment) = collectCompound(valueText, lineNumber)
                        inlineComment = trailingComment ?: inlineComment
                        parseCompoundValue(combined, lineNumber)
                    }
                    else -> {
                        validateScalarValue(valueText, lineNumber)
                        TomlScalar(valueText)
                    }
                }
                statements.add(TomlKeyValue(key, value, inlineComment, pendingComments))
                pendingComments = mutableListOf()
            }
            pendingComments.forEach { statements.add(TomlComment(it)) }
            return statements
        }

        private fun parseHeader(line: String, lineNumber: Int, leadingComments: List<String>): TomlHeader {
            val (code, comment) = splitTomlComment(line)
            val trimmed = code.trim()
            val arrayTable = trimmed.startsWith("[[")
            val open = if (arrayTable) 2 else 1
            val closeToken = if (arrayTable) "]]" else "]"
            val close = trimmed.lastIndexOf(closeToken)
            if (close < open) throw TomlFormatException(lineNumber, 1, "表头缺少右括号")
            val rest = trimmed.substring(close + closeToken.length).trim()
            if (rest.isNotEmpty()) throw TomlFormatException(lineNumber, close + closeToken.length + 1, "表头存在多余内容")
            val pathText = trimmed.substring(open, close).trim()
            if (pathText.isEmpty()) throw TomlFormatException(lineNumber, 1, "表头路径不能为空")
            val normalized = normalizeKey(pathText, lineNumber)
            return TomlHeader(splitKeyPath(normalized), arrayTable, comment, leadingComments)
        }

        private fun parseMultiline(
            firstValue: String,
            lineNumber: Int,
            initialComment: String?,
        ): Pair<List<String>, String?> {
            val delimiter = if (firstValue.startsWith("\"\"\"")) "\"\"\"" else "'''"
            val rawLines = mutableListOf<String>()
            var current = firstValue
            while (true) {
                val closeIndex = findMultilineClose(current, delimiter)
                if (closeIndex >= 0) {
                    val after = current.substring(closeIndex + 3).trim()
                    if (after.isNotEmpty() && !after.startsWith("#")) {
                        throw TomlFormatException(lineNumber, 1, "多行字符串存在多余内容")
                    }
                    val comment = if (after.startsWith("#")) after else initialComment
                    rawLines.add(current)
                    return rawLines to comment
                }
                rawLines.add(current)
                if (pos >= lines.size) throw TomlFormatException(lineNumber, 1, "多行字符串未闭合")
                current = lines[pos]
                pos++
            }
        }

        private fun findMultilineClose(text: String, delimiter: String): Int {
            var index = 3
            while (index <= text.length - 3) {
                if (text.startsWith(delimiter, index)) {
                    if (delimiter == "\"\"\"" && index > 0) {
                        var backslashes = 0
                        var look = index - 1
                        while (look >= 0 && text[look] == '\\') {
                            backslashes++
                            look--
                        }
                        if (backslashes % 2 == 1) {
                            index++
                            continue
                        }
                    }
                    return index
                }
                index++
            }
            return -1
        }

        private fun collectCompound(firstValue: String, lineNumber: Int): Pair<String, String?> {
            val sb = StringBuilder(firstValue)
            var depth = bracketDeltaOutside(firstValue)
            var inlineComment: String? = null
            while (depth > 0) {
                if (pos >= lines.size) throw TomlFormatException(lineNumber, 1, "括号或花括号未闭合")
                val raw = lines[pos]
                pos++
                val (newDepth, closeIndex) = scanLineForClose(raw, depth)
                if (closeIndex >= 0) {
                    sb.append('\n').append(raw.substring(0, closeIndex + 1))
                    val rest = raw.substring(closeIndex + 1).trim()
                    if (rest.isNotEmpty()) {
                        if (rest.startsWith("#")) inlineComment = rest else {
                            throw TomlFormatException(lineNumber, 1, "闭合括号后存在多余内容")
                        }
                    }
                    depth = 0
                } else {
                    sb.append('\n').append(raw)
                    depth = newDepth
                }
            }
            return sb.toString() to inlineComment
        }

        private fun bracketDeltaOutside(text: String): Int {
            var depth = 0
            var quote: Char? = null
            var i = 0
            while (i < text.length) {
                val c = text[i]
                if (quote != null) {
                    if (quote == '"' && c == '\\') {
                        i += 2
                        continue
                    }
                    if (c == quote) quote = null
                } else {
                    when (c) {
                        '"', '\'' -> quote = c
                        '#' -> break
                        '[', '{' -> depth++
                        ']', '}' -> depth--
                    }
                }
                i++
            }
            return depth
        }

        private fun scanLineForClose(line: String, startDepth: Int): Pair<Int, Int> {
            var depth = startDepth
            var quote: Char? = null
            var i = 0
            while (i < line.length) {
                val c = line[i]
                if (quote != null) {
                    if (quote == '"' && c == '\\') {
                        i += 2
                        continue
                    }
                    if (c == quote) quote = null
                } else {
                    when (c) {
                        '"', '\'' -> quote = c
                        '#' -> return depth to -1
                        '[', '{' -> depth++
                        ']', '}' -> {
                            depth--
                            if (depth == 0) return 0 to i
                        }
                    }
                }
                i++
            }
            return depth to -1
        }

        private fun parseCompoundValue(text: String, lineNumber: Int): TomlValue {
            val trimmed = text.trim()
            return when {
                trimmed.startsWith("[") -> parseArray(trimmed, lineNumber)
                trimmed.startsWith("{") -> parseInlineTable(trimmed, lineNumber)
                else -> {
                    validateScalarValue(trimmed, lineNumber)
                    TomlScalar(trimmed)
                }
            }
        }

        private fun parseArray(rawInput: String, lineNumber: Int): TomlArray {
            val trimmedRaw = rawInput.trim()
            if (!trimmedRaw.startsWith("[") || !trimmedRaw.endsWith("]")) {
                throw TomlFormatException(lineNumber, 1, "数组缺少右方括号")
            }
            val inner = trimmedRaw.substring(1, trimmedRaw.length - 1)
            val elements = mutableListOf<TomlArrayElement>()
            var current = StringBuilder()
            var pendingComments = mutableListOf<String>()
            var pendingInlineComment: String? = null
            var quote: Char? = null
            var nested = 0
            var lineHasCode = false
            var multiline = inner.contains('\n')
            var i = 0
            fun flushElement() {
                val code = current.toString().trim()
                if (code.isNotEmpty()) {
                    elements.add(TomlArrayElement(code, pendingComments, pendingInlineComment))
                    pendingComments = mutableListOf()
                    pendingInlineComment = null
                }
                current = StringBuilder()
                lineHasCode = false
            }
            while (i < inner.length) {
                val c = inner[i]
                if (quote != null) {
                    current.append(c)
                    if (quote == '"' && c == '\\' && i + 1 < inner.length) {
                        current.append(inner[i + 1])
                        i += 2
                        continue
                    }
                    if (c == quote) quote = null
                    i++
                    continue
                }
                when (c) {
                    '"', '\'' -> {
                        quote = c
                        current.append(c)
                        lineHasCode = true
                        i++
                    }
                    '[', '{' -> {
                        nested++
                        current.append(c)
                        lineHasCode = true
                        i++
                    }
                    ']', '}' -> {
                        nested--
                        current.append(c)
                        lineHasCode = true
                        i++
                    }
                    '#' -> {
                        val end = inner.indexOf('\n', i).let { if (it < 0) inner.length else it }
                        val comment = inner.substring(i, end).trimEnd()
                        if (lineHasCode) {
                            pendingInlineComment = comment
                        } else {
                            pendingComments.add(comment)
                        }
                        i = end
                    }
                    ',' -> {
                        if (nested == 0) {
                            flushElement()
                            var j = i + 1
                            while (j < inner.length && (inner[j] == ' ' || inner[j] == '\t')) j++
                            if (j < inner.length && inner[j] == '#') {
                                val end = inner.indexOf('\n', j).let { if (it < 0) inner.length else it }
                                val comment = inner.substring(j, end).trimEnd()
                                if (elements.isNotEmpty()) {
                                    val last = elements.removeAt(elements.lastIndex)
                                    elements.add(
                                        last.copy(
                                            inlineComment = listOfNotNull(last.inlineComment, comment).joinToString(" "),
                                        ),
                                    )
                                } else {
                                    pendingComments.add(comment)
                                }
                                i = end
                                continue
                            }
                            multiline = true
                            i++
                        } else {
                            current.append(c)
                            i++
                        }
                    }
                    '\n' -> {
                        if (current.isNotEmpty() && !current.endsWith(" ")) current.append(' ')
                        multiline = true
                        lineHasCode = false
                        i++
                    }
                    else -> {
                        current.append(c)
                        if (!c.isWhitespace()) lineHasCode = true
                        i++
                    }
                }
            }
            flushElement()
            if (pendingComments.isNotEmpty() && elements.isNotEmpty()) {
                val last = elements.removeAt(elements.lastIndex)
                elements.add(
                    last.copy(
                        inlineComment = listOfNotNull(last.inlineComment, pendingComments.joinToString(" "))
                            .joinToString(" "),
                    ),
                )
            }
            if (elements.any { it.leadingComments.isNotEmpty() || it.inlineComment != null }) multiline = true
            return TomlArray(elements, multiline)
        }

        private fun parseInlineTable(rawInput: String, lineNumber: Int): TomlInlineTable {
            val trimmedRaw = rawInput.trim()
            if (!trimmedRaw.startsWith("{") || !trimmedRaw.endsWith("}")) {
                throw TomlFormatException(lineNumber, 1, "内联表缺少右花括号")
            }
            val inner = trimmedRaw.substring(1, trimmedRaw.length - 1).trim()
            if (inner.isEmpty()) return TomlInlineTable(emptyList())
            val parts = splitTopLevel(inner, ',').filter { it.isNotBlank() }
            val entries = parts.map { part ->
                val eq = findTopLevelEqual(part, lineNumber)
                if (eq < 0) throw TomlFormatException(lineNumber, 1, "内联表缺少等号")
                val key = normalizeKey(part.substring(0, eq).trim(), lineNumber)
                val valueRaw = part.substring(eq + 1).trim()
                if (valueRaw.isEmpty()) throw TomlFormatException(lineNumber, 1, "内联表缺少值")
                val value = when {
                    valueRaw.startsWith("{") -> parseInlineTable(valueRaw, lineNumber)
                    valueRaw.startsWith("[") -> parseArray(valueRaw, lineNumber)
                    else -> {
                        validateScalarValue(valueRaw, lineNumber)
                        TomlScalar(valueRaw)
                    }
                }
                key to value
            }
            return TomlInlineTable(entries)
        }

        private fun splitTomlComment(line: String): Pair<String, String?> {
            var quote: Char? = null
            var i = 0
            while (i < line.length) {
                val c = line[i]
                if (quote != null) {
                    if (quote == '"' && c == '\\' && i + 1 < line.length) {
                        i += 2
                        continue
                    }
                    if (c == quote) quote = null
                } else {
                    when (c) {
                        '"', '\'' -> quote = c
                        '#' -> return line.substring(0, i).trimEnd() to line.substring(i).trimEnd()
                    }
                }
                i++
            }
            return line to null
        }

        private fun findTopLevelEqual(text: String, lineNumber: Int): Int {
            var quote: Char? = null
            var i = 0
            while (i < text.length) {
                val c = text[i]
                if (quote != null) {
                    if (quote == '"' && c == '\\') {
                        i += 2
                        continue
                    }
                    if (c == quote) quote = null
                } else if (c == '"' || c == '\'') {
                    quote = c
                } else if (c == '=') {
                    return i
                }
                i++
            }
            if (quote != null) throw TomlFormatException(lineNumber, 1, "引号未闭合")
            return -1
        }

        private fun normalizeKey(raw: String, lineNumber: Int): String {
            val parts = splitKeyPath(raw)
            if (parts.isEmpty()) throw TomlFormatException(lineNumber, 1, "键不能为空")
            val normalized = parts.map { partRaw ->
                val part = partRaw.trim()
                if (part.isEmpty()) throw TomlFormatException(lineNumber, 1, "键路径为空")
                if (part.startsWith("\"") || part.startsWith("'")) {
                    if (part.length < 2 || part.last() != part.first()) {
                        throw TomlFormatException(lineNumber, 1, "引号键未闭合")
                    }
                    part
                } else {
                    if (!TomlBareKeyPattern.matches(part)) {
                        throw TomlFormatException(lineNumber, 1, "非法键名：$part")
                    }
                    part
                }
            }
            return normalized.joinToString(".")
        }

        private fun validateScalarValue(raw: String, lineNumber: Int) {
            val trimmed = raw.trim()
            if (trimmed.isEmpty()) throw TomlFormatException(lineNumber, 1, "值不能为空")
            if (trimmed.startsWith("\"") || trimmed.startsWith("'")) {
                val quote = trimmed[0]
                var i = 1
                while (i < trimmed.length) {
                    val c = trimmed[i]
                    if (quote == '"' && c == '\\') {
                        i += 2
                        continue
                    }
                    if (c == quote) {
                        if (i != trimmed.length - 1) throw TomlFormatException(lineNumber, 1, "字符串后存在多余内容")
                        return
                    }
                    i++
                }
                throw TomlFormatException(lineNumber, 1, "字符串未闭合")
            }
            if (trimmed.startsWith("[") || trimmed.startsWith("{")) return
            if (trimmed.contains('=')) throw TomlFormatException(lineNumber, 1, "值包含非法字符 '='")
        }
    }

    private fun splitKeyPath(raw: String): List<String> {
        val parts = mutableListOf<String>()
        val current = StringBuilder()
        var quote: Char? = null
        var i = 0
        while (i < raw.length) {
            val c = raw[i]
            if (quote != null) {
                current.append(c)
                if (quote == '"' && c == '\\' && i + 1 < raw.length) {
                    current.append(raw[i + 1])
                    i += 2
                    continue
                }
                if (c == quote) quote = null
            } else {
                when (c) {
                    '"', '\'' -> {
                        quote = c
                        current.append(c)
                    }
                    '.' -> {
                        parts.add(current.toString())
                        current.clear()
                    }
                    else -> current.append(c)
                }
            }
            i++
        }
        parts.add(current.toString())
        return parts
    }

    private fun splitTopLevel(text: String, delimiter: Char): List<String> {
        val parts = mutableListOf<String>()
        val current = StringBuilder()
        var quote: Char? = null
        var depth = 0
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (quote != null) {
                current.append(c)
                if (quote == '"' && c == '\\' && i + 1 < text.length) {
                    current.append(text[i + 1])
                    i += 2
                    continue
                }
                if (c == quote) quote = null
            } else {
                when (c) {
                    '"', '\'' -> {
                        quote = c
                        current.append(c)
                    }
                    '[', '{' -> {
                        depth++
                        current.append(c)
                    }
                    ']', '}' -> {
                        depth--
                        current.append(c)
                    }
                    delimiter -> if (depth == 0) {
                        parts.add(current.toString())
                        current.clear()
                    } else {
                        current.append(c)
                    }
                    else -> current.append(c)
                }
            }
            i++
        }
        parts.add(current.toString())
        return parts.filter { it.isNotBlank() }
    }
}

/** TOML 格式错误，携带 1 起始行列。 */
class TomlFormatException(val line: Int, val column: Int, detail: String) :
    IllegalArgumentException("第 $line 行第 $column 列：$detail")
