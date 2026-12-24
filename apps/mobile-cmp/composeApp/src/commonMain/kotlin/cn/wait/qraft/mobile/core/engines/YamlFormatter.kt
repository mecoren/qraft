package cn.wait.qraft.mobile.core.engines

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive

private val BlockScalarIndicatorPattern = Regex("[|>][+-]?([0-9])")
private val BlockScalarHeaderPattern = Regex("^[|>](?:[+-]?[1-9]?|[1-9]?[+-])$")

/**
 * 文档级 YAML 格式化器（YAML 1.2 常用子集）：
 * 保留注释、锚点/别名、标签、块标量（`|` / `>`）、流式集合与多文档（`---` / `...`）；
 * 支持 2/4 空格缩进、递归键排序与单行 flow 压缩。语法错误带行列位置。
 * 解析与输出均为纯 Kotlin，无额外依赖。
 */
object YamlFormatter {
    fun format(input: String, indentSize: Int = 2, sortKeys: Boolean = false): String {
        if (input.isBlank()) return ""
        val indent = indentSize.coerceIn(1, 8)
        val parsed = YamlCodec.parseAll(input)
        if (parsed.isEmpty()) return ""
        if (sortKeys) parsed.forEach { YamlCodec.sortKeys(it.root) }
        val multiple = parsed.size > 1
        return buildString {
            parsed.forEach { doc ->
                if (multiple || doc.explicitMarker) {
                    doc.directives.forEach { append(it).append('\n') }
                    append("---\n")
                } else if (doc.directives.isNotEmpty()) {
                    doc.directives.forEach { append(it).append('\n') }
                }
                val lines = mutableListOf<String>()
                doc.root?.let { YamlCodec.emitRoot(it, indent, lines) }
                doc.trailingComments.forEach { lines.add(it.trim()) }
                if (lines.isNotEmpty()) {
                    append(lines.joinToString("\n")).append('\n')
                }
            }
        }
    }

    fun minify(input: String): String {
        if (input.isBlank()) return ""
        val parsed = YamlCodec.parseAll(input)
        if (parsed.isEmpty()) return ""
        val parts = parsed.mapNotNull { doc -> doc.root?.let { YamlCodec.flowText(it) } }
        if (parts.isEmpty()) return ""
        return parts.joinToString("\n---\n") + "\n"
    }
}

private sealed class YNode {
    val decorations: MutableList<String> = mutableListOf()
    val leadingComments: MutableList<String> = mutableListOf()
    var inlineComment: String? = null
}

private class YScalar(var raw: String) : YNode()

private class YAlias(val name: String) : YNode()

private class YBlockScalar(
    val header: String,
    val content: List<String>,
) : YNode()

private class YMap(
    val entries: MutableList<YEntry>,
    val flow: Boolean = false,
) : YNode() {
    val trailingComments: MutableList<String> = mutableListOf()
}

private class YSeq(
    val items: MutableList<YItem>,
    val flow: Boolean = false,
) : YNode() {
    val trailingComments: MutableList<String> = mutableListOf()
}

private class YEntry(
    val key: String,
    val value: YNode,
    val leadingComments: List<String>,
    val inlineComment: String?,
)

private class YItem(
    val value: YNode,
    val leadingComments: List<String>,
    val inlineComment: String?,
)

private class YDoc(
    val root: YNode?,
    val directives: List<String>,
    val explicitMarker: Boolean,
    val trailingComments: List<String>,
)

private object YamlCodec {
    private data class SrcLine(val number: Int, val text: String)

    fun parseAll(input: String): List<YDoc> {
        val normalized = input.replace("\r\n", "\n").replace('\r', '\n')
        val raw = normalized.split('\n').toMutableList()
        if (raw.isNotEmpty() && raw.last().isEmpty()) raw.removeAt(raw.lastIndex)
        val docs = mutableListOf<YDoc>()
        var buffer = mutableListOf<SrcLine>()
        var directives = mutableListOf<String>()
        var explicit = false
        var sawContent = false

        fun flush() {
            if (buffer.isEmpty() && directives.isEmpty() && !explicit) return
            if (buffer.any { it.text.isNotBlank() } || explicit || directives.isNotEmpty()) {
                docs.add(DocParser(buffer, explicit, directives).parse(directives))
            } else if (buffer.isNotEmpty()) {
                docs.add(YDoc(null, emptyList(), false, buffer.map { it.text.trim() }.filter { it.startsWith("#") }))
            }
            buffer = mutableListOf()
            directives = mutableListOf()
            explicit = false
        }

        for ((index, line) in raw.withIndex()) {
            val number = index + 1
            val trimmedEnd = line.trimEnd()
            if (trimmedEnd.startsWith("---") && (trimmedEnd.length == 3 || trimmedEnd[3].isWhitespace())) {
                if (sawContent || explicit || directives.isNotEmpty() || buffer.any { it.text.isNotBlank() }) flush()
                explicit = true
                val rest = trimmedEnd.drop(3).trim()
                if (rest.isNotEmpty() && !rest.startsWith("#")) {
                    buffer.add(SrcLine(number, rest))
                    sawContent = true
                }
                continue
            }
            if (trimmedEnd.startsWith("...") && (trimmedEnd.length == 3 || trimmedEnd[3].isWhitespace())) {
                flush()
                sawContent = false
                continue
            }
            if (buffer.isEmpty() && trimmedEnd.startsWith("%")) {
                directives.add(trimmedEnd)
                continue
            }
            if (trimmedEnd.isNotBlank()) sawContent = true
            buffer.add(SrcLine(number, line))
        }
        flush()
        return docs
    }

    fun sortKeys(node: YNode?) {
        when (node) {
            is YMap -> {
                val sorted = node.entries.sortedWith(
                    compareBy<YEntry> { sortableKey(it.key).lowercase() }.thenBy { sortableKey(it.key) },
                )
                node.entries.clear()
                node.entries.addAll(sorted)
                node.entries.forEach { sortKeys(it.value) }
            }
            is YSeq -> node.items.forEach { sortKeys(it.value) }
            else -> Unit
        }
    }

    private fun sortableKey(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.length >= 2) {
            if (trimmed.startsWith("\"") && trimmed.endsWith("\"")) return trimmed.substring(1, trimmed.length - 1)
            if (trimmed.startsWith("'") && trimmed.endsWith("'")) {
                return trimmed.substring(1, trimmed.length - 1).replace("''", "'")
            }
        }
        return trimmed
    }

    fun emitRoot(node: YNode, indentSize: Int, lines: MutableList<String>) {
        emitLeading(node.leadingComments, 0, lines)
        when (node) {
            is YMap -> {
                if (node.flow || node.entries.isEmpty()) {
                    lines.add(flowText(node) + commentSuffix(node.inlineComment))
                } else {
                    emitMap(node, 0, indentSize, lines)
                }
            }
            is YSeq -> {
                if (node.flow || node.items.isEmpty()) {
                    lines.add(flowText(node) + commentSuffix(node.inlineComment))
                } else {
                    emitSeq(node, 0, indentSize, lines)
                }
            }
            is YBlockScalar -> {
                lines.add(decoText(node) + node.header + commentSuffix(node.inlineComment))
                emitBlockContent(node, indentSize, lines)
            }
            is YScalar -> lines.add(decoText(node) + node.raw + commentSuffix(node.inlineComment))
            is YAlias -> lines.add("*${node.name}" + commentSuffix(node.inlineComment))
        }
    }

    private fun emitLeading(comments: List<String>, indent: Int, lines: MutableList<String>) {
        val pad = " ".repeat(indent)
        comments.forEach { comment -> lines.add(pad + comment.trim()) }
    }

    private fun emitMap(map: YMap, indent: Int, indentSize: Int, lines: MutableList<String>, firstPrefix: String? = null) {
        val pad = " ".repeat(indent)
        map.entries.forEachIndexed { index, entry ->
            val prefix = if (index == 0 && firstPrefix != null) firstPrefix else pad
            if (!(index == 0 && firstPrefix != null)) {
                emitLeading(entry.leadingComments, indent, lines)
            }
            val key = entry.key
            val value = entry.value
            val suffix = commentSuffix(entry.inlineComment)
            val deco = decoText(value)
            when {
                value is YScalar || value is YAlias -> {
                    val raw = if (value is YScalar) value.raw else "*${(value as YAlias).name}"
                    lines.add(prefix + key + ": " + deco + raw + suffix)
                }
                value is YBlockScalar -> {
                    lines.add(prefix + key + ": " + deco + value.header + suffix)
                    emitBlockContent(value, indent + indentSize, lines)
                }
                value is YMap && (value.flow || value.entries.isEmpty()) -> {
                    lines.add(prefix + key + ": " + deco + flowText(value) + suffix)
                }
                value is YSeq && (value.flow || value.items.isEmpty()) -> {
                    lines.add(prefix + key + ": " + deco + flowText(value) + suffix)
                }
                value is YMap -> {
                    lines.add(prefix + key + ":" + decoPrefix(deco) + suffix)
                    emitLeading(value.leadingComments, indent + indentSize, lines)
                    emitMap(value, indent + indentSize, indentSize, lines)
                }
                value is YSeq -> {
                    lines.add(prefix + key + ":" + decoPrefix(deco) + suffix)
                    emitLeading(value.leadingComments, indent + indentSize, lines)
                    emitSeq(value, indent + indentSize, indentSize, lines)
                }
            }
        }
        emitLeading(map.trailingComments, indent, lines)
    }

    private fun emitSeq(seq: YSeq, indent: Int, indentSize: Int, lines: MutableList<String>) {
        val pad = " ".repeat(indent)
        seq.items.forEach { item ->
            emitLeading(item.leadingComments, indent, lines)
            val value = item.value
            val suffix = commentSuffix(item.inlineComment)
            val deco = decoText(value)
            val innerIndent = indent + indentSize
            when {
                value is YScalar || value is YAlias -> {
                    val raw = if (value is YScalar) value.raw else "*${(value as YAlias).name}"
                    lines.add("$pad- $deco$raw$suffix")
                }
                value is YBlockScalar -> {
                    lines.add("$pad- $deco${value.header}$suffix")
                    emitBlockContent(value, innerIndent, lines)
                }
                value is YMap && (value.flow || value.entries.isEmpty()) -> {
                    lines.add("$pad- $deco${flowText(value)}$suffix")
                }
                value is YSeq && (value.flow || value.items.isEmpty()) -> {
                    lines.add("$pad- $deco${flowText(value)}$suffix")
                }
                value is YMap -> {
                    val first = value.entries.firstOrNull()
                    val canInline = deco.isEmpty() && suffix.isEmpty() && value.leadingComments.isEmpty() &&
                        first != null && first.leadingComments.isEmpty() && isInlineValue(first.value)
                    if (canInline) {
                        emitMap(value, innerIndent, indentSize, lines, firstPrefix = "$pad- ")
                    } else {
                        lines.add("$pad-${decoPrefix(deco)}$suffix")
                        emitLeading(value.leadingComments, innerIndent, lines)
                        emitMap(value, innerIndent, indentSize, lines)
                    }
                }
                value is YSeq -> {
                    if (deco.isEmpty() && suffix.isEmpty() && value.leadingComments.isEmpty()) {
                        lines.add("$pad-")
                        emitSeq(value, innerIndent, indentSize, lines)
                    } else {
                        lines.add("$pad-${decoPrefix(deco)}$suffix")
                        emitLeading(value.leadingComments, innerIndent, lines)
                        emitSeq(value, innerIndent, indentSize, lines)
                    }
                }
            }
        }
        emitLeading(seq.trailingComments, indent, lines)
    }

    private fun isInlineValue(value: YNode): Boolean = when {
        value is YScalar || value is YAlias -> true
        value is YMap && (value.flow || value.entries.isEmpty()) -> true
        value is YSeq && (value.flow || value.items.isEmpty()) -> true
        value is YBlockScalar -> true
        else -> false
    }

    private fun emitBlockContent(block: YBlockScalar, indent: Int, lines: MutableList<String>) {
        val pad = " ".repeat(indent)
        block.content.forEach { line ->
            if (line.isEmpty()) lines.add("") else lines.add(pad + line)
        }
    }

    private fun commentSuffix(comment: String?): String =
        if (comment.isNullOrBlank()) "" else " $comment"

    private fun decoText(node: YNode): String =
        if (node.decorations.isEmpty()) "" else node.decorations.joinToString(" ") + " "

    private fun decoPrefix(deco: String): String = if (deco.isEmpty()) "" else " " + deco.trim()

    fun flowText(node: YNode): String {
        val deco = if (node.decorations.isEmpty()) "" else node.decorations.joinToString(" ") + " "
        return when (node) {
            is YScalar -> deco + node.raw
            is YAlias -> deco + "*${node.name}"
            is YBlockScalar -> {
                val text = buildString {
                    node.content.forEachIndexed { index, line ->
                        if (index > 0) append('\n')
                        append(line)
                    }
                    if (!node.header.contains('-')) append('\n')
                }
                deco + Json.encodeToString(JsonElement.serializer(), JsonPrimitive(text))
            }
            is YSeq -> deco + "[" + node.items.joinToString(", ") { flowText(it.value) } + "]"
            is YMap -> deco + "{" + node.entries.joinToString(", ") { "${it.key}: ${flowText(it.value)}" } + "}"
        }
    }

    private class DocParser(
        private val lines: List<SrcLine>,
        private val explicitMarker: Boolean,
        private val directives: List<String>,
    ) {
        private var pos = 0
        private var trailingComments = mutableListOf<String>()

        fun parse(directives: List<String>): YDoc {
            val leading = mutableListOf<String>()
            skipTrivia(leading)
            if (pos >= lines.size) {
                return YDoc(null, directives, explicitMarker, leading)
            }
            val first = lines[pos]
            val indent = leadingSpaces(first)
            val root = parseNode(indent, leading)
            val rest = mutableListOf<String>()
            skipTrivia(rest)
            if (pos < lines.size) {
                val line = lines[pos]
                throw YamlFormatException(line.number, 1, "缩进不一致或存在多余内容")
            }
            trailingComments = rest
            return YDoc(root, directives, explicitMarker, trailingComments)
        }

        private fun skipTrivia(comments: MutableList<String>) {
            while (pos < lines.size) {
                val text = lines[pos].text
                if (text.isBlank()) {
                    pos++
                    continue
                }
                val indent = indentWidth(text)
                val trimmed = text.trimStart()
                if (trimmed.startsWith("#")) {
                    comments.add(trimmed.trimEnd())
                    pos++
                    continue
                }
                break
            }
        }

        private fun indentWidth(text: String): Int {
            var count = 0
            while (count < text.length && text[count] == ' ') count++
            if (count < text.length && text[count] == '\t') {
                throw YamlFormatException(lines[pos].number, count + 1, "不允许使用 Tab 缩进")
            }
            return count
        }

        private fun leadingSpaces(line: SrcLine): Int {
            var count = 0
            while (count < line.text.length && line.text[count] == ' ') count++
            if (count < line.text.length && line.text[count] == '\t') {
                throw YamlFormatException(line.number, count + 1, "不允许使用 Tab 缩进")
            }
            return count
        }

        private fun parseNode(indent: Int, initialComments: List<String>): YNode {
            val line = lines[pos]
            val text = line.text
            val content = text.substring(indent)
            val trimmed = content.trimEnd()
            val node = when {
                trimmed == "-" || trimmed.startsWith("- ") -> parseSequence(indent, initialComments)
                trimmed.startsWith("[") || trimmed.startsWith("{") -> parseFlowRoot(indent, initialComments)
                looksLikeMapping(content) -> parseMapping(indent, initialComments)
                else -> {
                    val (body, comment) = splitInlineComment(content)
                    val (deco, value) = parseDecorations(body.trim())
                    validateScalar(value, line.number)
                    pos++
                    YScalar(value.trim()).also {
                        it.decorations.addAll(deco)
                        it.inlineComment = comment
                        it.leadingComments.addAll(initialComments)
                    }
                }
            }
            return node
        }

        private fun parseFlowRoot(indent: Int, initialComments: List<String>): YNode {
            val line = lines[pos]
            val (body, comment) = splitInlineComment(line.text.substring(indent))
            pos++
            val fullText = readFlowContinuation(body.trim(), line.number)
            val node = FlowParser(fullText, line.number).parse()
            node.leadingComments.addAll(initialComments)
            node.inlineComment = comment
            return node
        }

        private fun parseMapping(indent: Int, initialComments: List<String>): YMap {
            val entries = mutableListOf<YEntry>()
            var pending = initialComments.toMutableList()
            while (pos < lines.size) {
                val saved = pos
                val trivia = mutableListOf<String>()
                skipTrivia(trivia)
                if (pos >= lines.size) {
                    pos = saved
                    break
                }
                val line = lines[pos]
                val lineIndent = leadingSpaces(line)
                val content = line.text.substring(lineIndent)
                if (lineIndent != indent || content == "-" || content.startsWith("- ")) {
                    pos = saved
                    break
                }
                if (!looksLikeMapping(content)) {
                    pos = saved
                    break
                }
                val entry = parseMappingEntry(indent, pending + trivia)
                pending = mutableListOf()
                entries.add(entry)
            }
            val map = YMap(entries)
            pending.forEach { map.trailingComments.add(it) }
            return map
        }

        private fun parseMappingEntry(indent: Int, leadingComments: List<String>): YEntry {
            val line = lines[pos]
            val content = line.text.substring(indent)
            val (bodyWithValue, comment) = splitInlineComment(content)
            val colon = findMappingColon(bodyWithValue)
            if (colon < 0) throw YamlFormatException(line.number, indent + 1, "缺少冒号")
            val key = bodyWithValue.substring(0, colon).trim()
            if (key.isEmpty()) throw YamlFormatException(line.number, indent + 1, "键不能为空")
            val restRaw = bodyWithValue.substring(colon + 1).trim()
            val lineNumber = line.number
            pos++
            val value = parseValueAfterColon(indent, restRaw, lineNumber)
            return YEntry(key, value, leadingComments, comment)
        }

        private fun parseValueAfterColon(indent: Int, restRaw: String, lineNumber: Int): YNode {
            val (deco, valueText) = parseDecorations(restRaw)
            if (valueText.isEmpty()) {
                val saved = pos
                val peekComments = mutableListOf<String>()
                skipTrivia(peekComments)
                if (pos < lines.size) {
                    val next = lines[pos]
                    val nextIndent = leadingSpaces(next)
                    val nextContent = next.text.substring(nextIndent)
                    val nested = nextIndent > indent ||
                        (nextIndent == indent && (nextContent == "-" || nextContent.startsWith("- ")))
                    if (nested) {
                        val node = if (nextContent == "-" || nextContent.startsWith("- ")) {
                            parseSequence(nextIndent, peekComments)
                        } else {
                            parseNode(nextIndent, peekComments)
                        }
                        node.decorations.addAll(0, deco)
                        return node
                    }
                }
                pos = saved
                return YScalar("").also { it.decorations.addAll(deco) }
            }
            if (isBlockScalarHeader(valueText)) {
                val block = parseBlockScalar(valueText, indent, lineNumber)
                block.decorations.addAll(0, deco)
                return block
            }
            if (valueText.startsWith("[") || valueText.startsWith("{")) {
                val full = readFlowContinuation(valueText, lineNumber)
                val node = FlowParser(full, lineNumber).parse()
                node.decorations.addAll(0, deco)
                return node
            }
            validateScalar(valueText, lineNumber)
            return YScalar(valueText.trim()).also { it.decorations.addAll(0, deco) }
        }

        private fun parseSequence(indent: Int, initialComments: List<String>): YSeq {
            val items = mutableListOf<YItem>()
            var pending = initialComments.toMutableList()
            while (pos < lines.size) {
                val saved = pos
                val trivia = mutableListOf<String>()
                skipTrivia(trivia)
                if (pos >= lines.size) {
                    pos = saved
                    break
                }
                val line = lines[pos]
                val lineIndent = leadingSpaces(line)
                val content = line.text.substring(lineIndent)
                if (lineIndent != indent || !(content == "-" || content.startsWith("- "))) {
                    pos = saved
                    break
                }
                val itemComments = pending + trivia
                pending = mutableListOf()
                items.add(parseSequenceItem(indent, lineIndent, content, itemComments))
            }
            val seq = YSeq(items)
            pending.forEach { seq.trailingComments.add(it) }
            return seq
        }

        private fun parseSequenceItem(
            seqIndent: Int,
            lineIndent: Int,
            content: String,
            leadingComments: List<String>,
        ): YItem {
            val line = lines[pos]
            val remainder = content.drop(1)
            var spaces = 0
            while (spaces < remainder.length && remainder[spaces] == ' ') spaces++
            val itemColumn = lineIndent + 1 + spaces
            val restRaw = remainder.trimStart()
            val lineNumber = line.number
            if (restRaw.isEmpty()) {
                pos++
                val saved = pos
                val comments = mutableListOf<String>()
                skipTrivia(comments)
                if (pos < lines.size && leadingSpaces(lines[pos]) > seqIndent) {
                    val next = lines[pos]
                    val nextIndent = leadingSpaces(next)
                    val value = parseNode(nextIndent, comments)
                    return YItem(value, leadingComments, null)
                }
                pos = saved
                return YItem(YScalar(""), leadingComments, null)
            }
            if (restRaw.startsWith("#")) {
                pos++
                return YItem(YScalar(""), leadingComments, restRaw)
            }
            val (bodyWithComment, comment) = splitInlineComment(restRaw)
            val (deco, valueText) = parseDecorations(bodyWithComment.trim())
            if (valueText.isEmpty()) {
                pos++
                val saved = pos
                val comments = mutableListOf<String>()
                skipTrivia(comments)
                if (pos < lines.size && leadingSpaces(lines[pos]) > seqIndent) {
                    val next = lines[pos]
                    val value = parseNode(leadingSpaces(next), comments)
                    value.decorations.addAll(0, deco)
                    return YItem(value, leadingComments, comment)
                }
                pos = saved
                return YItem(YScalar("").also { it.decorations.addAll(deco) }, leadingComments, comment)
            }
            if (isBlockScalarHeader(valueText)) {
                pos++
                val block = parseBlockScalar(valueText, seqIndent, lineNumber)
                block.decorations.addAll(0, deco)
                return YItem(block, leadingComments, comment)
            }
            if (valueText.startsWith("[") || valueText.startsWith("{")) {
                pos++
                val full = readFlowContinuation(valueText, lineNumber)
                val node = FlowParser(full, lineNumber).parse()
                node.decorations.addAll(0, deco)
                return YItem(node, leadingComments, comment)
            }
            if (looksLikeMapping(valueText)) {
                // 紧凑映射：把 "- key: value" 改写为缩进块后递归解析。
                val subLines = mutableListOf<SrcLine>()
                val firstLineRest = if (comment != null) bodyWithComment.trimEnd() + " " + comment else bodyWithComment
                subLines.add(SrcLine(lineNumber, " ".repeat(itemColumn) + firstLineRest.trimStart()))
                pos++
                while (pos < lines.size) {
                    val next = lines[pos]
                    if (next.text.isBlank()) {
                        val look = nextNonTriviaIndex(pos + 1)
                        if (look != null && leadingSpaces(lines[look]) > seqIndent) {
                            subLines.add(next)
                            pos++
                            continue
                        }
                        break
                    }
                    val trimmed = next.text.trimStart()
                    if (trimmed.startsWith("#")) {
                        val look = nextNonTriviaIndex(pos + 1)
                        if (look != null && leadingSpaces(lines[look]) > seqIndent) {
                            subLines.add(next)
                            pos++
                            continue
                        }
                        break
                    }
                    if (leadingSpaces(next) > seqIndent) {
                        subLines.add(next)
                        pos++
                    } else {
                        break
                    }
                }
                val subDoc = DocParser(subLines, false, emptyList()).parse(emptyList())
                val map = subDoc.root as? YMap ?: throw YamlFormatException(lineNumber, itemColumn, "紧凑映射解析失败")
                map.decorations.addAll(0, deco)
                return YItem(map, leadingComments, null)
            }
            validateScalar(valueText, lineNumber)
            pos++
            return YItem(YScalar(valueText.trim()).also { it.decorations.addAll(0, deco) }, leadingComments, comment)
        }

        private fun nextNonTriviaIndex(start: Int): Int? {
            var index = start
            while (index < lines.size) {
                val t = lines[index].text.trimStart()
                if (lines[index].text.isNotBlank() && !t.startsWith("#")) return index
                index++
            }
            return null
        }

        private fun parseBlockScalar(header: String, parentIndent: Int, lineNumber: Int): YBlockScalar {
            var baseIndent: Int? = null
            val digit = BlockScalarIndicatorPattern.find(header)?.groupValues?.get(1)?.toIntOrNull()
            val collected = mutableListOf<SrcLine>()
            while (pos < lines.size) {
                val line = lines[pos]
                if (line.text.isBlank()) {
                    collected.add(line)
                    pos++
                    continue
                }
                val ind = leadingSpaces(line)
                if (ind <= parentIndent) break
                if (baseIndent == null) {
                    baseIndent = if (digit != null) (parentIndent + digit).coerceAtLeast(1) else ind
                }
                if (ind < baseIndent) {
                    throw YamlFormatException(line.number, ind + 1, "块标量缩进不足")
                }
                collected.add(line)
                pos++
            }
            val base = baseIndent ?: (parentIndent + 1)
            val content = collected.map { line ->
                if (line.text.isBlank()) "" else line.text.drop(base.coerceAtMost(line.text.length)).trimEnd()
            }.toMutableList()
            while (content.isNotEmpty() && content.last().isEmpty()) {
                // 保留块标量的尾随空行语义（由 chomp 指示符决定）
                break
            }
            return YBlockScalar(header.trim(), content)
        }

        private fun readFlowContinuation(first: String, lineNumber: Int): String {
            val sb = StringBuilder(first)
            var depth = bracketDelta(first)
            while (depth > 0 && pos < lines.size) {
                val next = lines[pos]
                pos++
                val (body, _) = splitInlineComment(next.text)
                val trimmed = body.trim()
                if (trimmed.isNotEmpty()) {
                    sb.append(' ').append(trimmed)
                    depth += bracketDelta(trimmed)
                }
            }
            if (depth != 0) throw YamlFormatException(lineNumber, first.length.coerceAtLeast(1), "流式集合括号未闭合")
            return sb.toString()
        }

        private fun bracketDelta(text: String): Int {
            var delta = 0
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
                        '[', '{' -> delta++
                        ']', '}' -> delta--
                    }
                }
                i++
            }
            return delta
        }

        private fun looksLikeMapping(content: String): Boolean = findMappingColon(content) >= 0

        private fun findMappingColon(text: String): Int {
            var quote: Char? = null
            var depth = 0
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
                        '[', '{' -> depth++
                        ']', '}' -> depth--
                        '#' -> if (i == 0 || text[i - 1].isWhitespace()) return -1
                        ':' -> if (depth == 0 && (i + 1 >= text.length || text[i + 1].isWhitespace())) return i
                    }
                }
                i++
            }
            return -1
        }

        private fun splitInlineComment(text: String): Pair<String, String?> {
            var quote: Char? = null
            var i = 0
            while (i < text.length) {
                val c = text[i]
                if (quote != null) {
                    if (quote == '"' && c == '\\') {
                        i += 2
                        continue
                    }
                    if (c == quote) {
                        if (quote == '\'' && i + 1 < text.length && text[i + 1] == '\'') {
                            i += 2
                            continue
                        }
                        quote = null
                    }
                } else {
                    when (c) {
                        '"', '\'' -> quote = c
                        '#' -> if (i == 0 || text[i - 1].isWhitespace()) {
                            return text.substring(0, i).trimEnd() to text.substring(i).trimEnd()
                        }
                    }
                }
                i++
            }
            return text to null
        }

        private fun parseDecorations(text: String): Pair<List<String>, String> {
            val tokens = mutableListOf<String>()
            var rest = text.trimStart()
            while (rest.isNotEmpty()) {
                val ch = rest[0]
                if (ch != '&' && ch != '!') break
                var end = 1
                while (end < rest.length && !rest[end].isWhitespace()) end++
                tokens.add(rest.substring(0, end))
                rest = rest.substring(end).trimStart()
            }
            return tokens to rest
        }

        private fun isBlockScalarHeader(text: String): Boolean =
            BlockScalarHeaderPattern.matches(text.trim())

        private fun validateScalar(text: String, lineNumber: Int) {
            val trimmed = text.trim()
            if (trimmed.isEmpty()) return
            if (trimmed.startsWith("\"") && !endsWithBalancedDoubleQuote(trimmed)) {
                throw YamlFormatException(lineNumber, 1, "双引号未闭合")
            }
            if (trimmed.startsWith("'") && !endsWithBalancedSingleQuote(trimmed)) {
                throw YamlFormatException(lineNumber, 1, "单引号未闭合")
            }
        }

        private fun endsWithBalancedDoubleQuote(text: String): Boolean {
            if (text.length < 2 || !text.endsWith("\"")) return false
            var i = 1
            while (i < text.length - 1) {
                if (text[i] == '\\') {
                    i += 2
                    continue
                }
                if (text[i] == '"') return false
                i++
            }
            return true
        }

        private fun endsWithBalancedSingleQuote(text: String): Boolean {
            if (text.length < 2 || !text.endsWith("'")) return false
            var i = 1
            while (i < text.length - 1) {
                if (text[i] == '\'') {
                    if (i + 1 < text.length - 1 && text[i + 1] == '\'') {
                        i += 2
                        continue
                    }
                    return false
                }
                i++
            }
            return true
        }
    }

    private class FlowParser(private val text: String, private val lineNumber: Int) {
        private var i = 0

        fun parse(): YNode {
            skipWs()
            val node = parseValue()
            skipWs()
            if (i < text.length) {
                throw YamlFormatException(lineNumber, i + 1, "流式集合存在多余内容")
            }
            return node
        }

        private fun skipWs() {
            while (i < text.length && text[i].isWhitespace()) i++
        }

        private fun parseValue(): YNode {
            skipWs()
            if (i >= text.length) throw YamlFormatException(lineNumber, i + 1, "流式集合缺少值")
            val decorations = mutableListOf<String>()
            while (i < text.length && (text[i] == '&' || text[i] == '!')) {
                val start = i
                while (i < text.length && !text[i].isWhitespace() && text[i] !in ",[]{}") i++
                decorations.add(text.substring(start, i))
                skipWs()
            }
            val c = text[i]
            val node = when (c) {
                '{' -> parseFlowMap()
                '[' -> parseFlowSeq()
                '\'' -> parseQuoted('\'')
                '"' -> parseQuoted('"')
                '*' -> {
                    val start = i
                    i++
                    while (i < text.length && !text[i].isWhitespace() && text[i] !in ",[]{}") i++
                    YAlias(text.substring(start + 1, i))
                }
                else -> parsePlainScalar(inKey = false)
            }
            node.decorations.addAll(0, decorations)
            return node
        }

        private fun parseFlowMap(): YMap {
            i++ // {
            skipWs()
            val entries = mutableListOf<YEntry>()
            if (i < text.length && text[i] == '}') {
                i++
                return YMap(entries, flow = true)
            }
            if (i >= text.length) throw YamlFormatException(lineNumber, i + 1, "流式映射未闭合")
            while (i < text.length) {
                skipWs()
                val keyRaw = parseFlowKey()
                skipWs()
                if (i >= text.length || text[i] != ':') {
                    throw YamlFormatException(lineNumber, i + 1, "流式映射缺少冒号")
                }
                i++
                val value = parseValue()
                entries.add(YEntry(keyRaw, value, emptyList(), null))
                skipWs()
                if (i < text.length && text[i] == ',') {
                    i++
                    skipWs()
                    if (i < text.length && text[i] == '}') {
                        i++
                        break
                    }
                    continue
                }
                if (i < text.length && text[i] == '}') {
                    i++
                    break
                }
                throw YamlFormatException(lineNumber, i + 1, "流式映射缺少逗号或右花括号")
            }
            if (i > text.length) throw YamlFormatException(lineNumber, text.length, "流式映射未闭合")
            return YMap(entries, flow = true)
        }

        private fun parseFlowKey(): String {
            skipWs()
            if (i >= text.length) throw YamlFormatException(lineNumber, i + 1, "流式映射缺少键")
            if (text[i] == '"' || text[i] == '\'') {
                val node = parseQuoted(text[i]) as YScalar
                return node.raw
            }
            val start = i
            while (i < text.length && text[i] != ':' && text[i] != ',' && text[i] != '}' && text[i] != ']') i++
            val key = text.substring(start, i).trim()
            if (key.isEmpty()) throw YamlFormatException(lineNumber, start + 1, "流式映射键为空")
            return key
        }

        private fun parseFlowSeq(): YSeq {
            i++ // [
            skipWs()
            val items = mutableListOf<YItem>()
            if (i < text.length && text[i] == ']') {
                i++
                return YSeq(items, flow = true)
            }
            if (i >= text.length) throw YamlFormatException(lineNumber, i + 1, "流式序列未闭合")
            while (i < text.length) {
                val value = parseValue()
                items.add(YItem(value, emptyList(), null))
                skipWs()
                if (i < text.length && text[i] == ',') {
                    i++
                    skipWs()
                    if (i < text.length && text[i] == ']') {
                        i++
                        break
                    }
                    continue
                }
                if (i < text.length && text[i] == ']') {
                    i++
                    break
                }
                throw YamlFormatException(lineNumber, i + 1, "流式序列缺少逗号或右方括号")
            }
            if (i > text.length) throw YamlFormatException(lineNumber, text.length, "流式序列未闭合")
            return YSeq(items, flow = true)
        }

        private fun parseQuoted(quote: Char): YScalar {
            val start = i
            i++
            while (i < text.length) {
                val c = text[i]
                if (quote == '"' && c == '\\') {
                    i += 2
                    continue
                }
                if (c == quote) {
                    if (quote == '\'' && i + 1 < text.length && text[i + 1] == '\'') {
                        i += 2
                        continue
                    }
                    i++
                    return YScalar(text.substring(start, i))
                }
                i++
            }
            throw YamlFormatException(lineNumber, start + 1, "引号未闭合")
        }

        private fun parsePlainScalar(inKey: Boolean): YScalar {
            val start = i
            while (i < text.length) {
                val c = text[i]
                if (c == ',' || c == ']' || c == '}' || c == '\n') break
                if (c == ':' && (i + 1 >= text.length || text[i + 1].isWhitespace() || text[i + 1] in ",]}" )) break
                i++
            }
            val raw = text.substring(start, i).trim()
            if (raw.isEmpty()) throw YamlFormatException(lineNumber, start + 1, "流式集合缺少标量")
            return YScalar(raw)
        }
    }
}

/** YAML 格式错误，携带 1 起始行列。 */
class YamlFormatException(val line: Int, val column: Int, detail: String) :
    IllegalArgumentException("第 $line 行第 $column 列：$detail")
