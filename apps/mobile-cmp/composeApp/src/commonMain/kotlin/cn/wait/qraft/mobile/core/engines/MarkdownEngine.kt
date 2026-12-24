package cn.wait.qraft.mobile.core.engines

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle

/** 轻量 Markdown 解析：块级结构用于预览，HTML 导出保持安全转义。 */
sealed interface MdBlock {
    data class Heading(val level: Int, val text: String) : MdBlock
    data class Paragraph(val text: String) : MdBlock
    data class Bullet(
        val items: List<String>,
        val ordered: Boolean,
        val taskStates: List<Boolean?> = emptyList(),
    ) : MdBlock
    data class Quote(val text: String) : MdBlock
    data class Code(val language: String, val code: String) : MdBlock
    data class Table(val headers: List<String>, val rows: List<List<String>>) : MdBlock
    data class Math(val tex: String, val display: Boolean = true) : MdBlock
    data object Divider : MdBlock
}

object MarkdownEngine {
    private val taskPattern = Regex("^\\[([ xX])](?:\\s+(.*))?$")
    private val mathPlaceholderPattern = Regex("\u0001MATH(\\d+)\u0001")
    private val inlineBold = Regex("\\*\\*(.+?)\\*\\*")
    private val inlineCode = Regex("`([^`]+)`")
    private val inlineItalic = Regex("(?<!\\*)\\*(?!\\*)(.+?)(?<!\\*)\\*(?!\\*)")
    private val inlineStrike = Regex("~~(.+?)~~")
    private val inlineImage = Regex("!\\[([^\\]]*)]\\(([^)\\s]+)(?:\\s+&quot;[^&]*&quot;)?\\)")
    private val inlineLink = Regex("(?<!!)\\[([^\\]]+)]\\(([^)\\s]+)(?:\\s+&quot;[^&]*&quot;)?\\)")
    private val inlineImagePlain = Regex("!\\[([^\\]]*)]\\([^)]+\\)")
    private val inlineLinkPlain = Regex("(?<!!)\\[([^\\]]+)]\\([^)]+\\)")

    fun parse(markdown: String): List<MdBlock> {
        val lines = markdown.replace("\r\n", "\n").split('\n')
        val blocks = mutableListOf<MdBlock>()
        val paragraph = StringBuilder()
        var i = 0

        fun flushParagraph() {
            if (paragraph.isNotBlank()) {
                blocks.add(MdBlock.Paragraph(paragraph.toString().trim()))
                paragraph.clear()
            }
        }

        while (i < lines.size) {
            val line = lines[i]
            val trimmedMath = line.trim()
            when {
                trimmedMath == "$$" || (trimmedMath.length > 4 && trimmedMath.startsWith("$$") && trimmedMath.endsWith("$$")) -> {
                    flushParagraph()
                    if (trimmedMath.length > 4 && trimmedMath.startsWith("$$") && trimmedMath.endsWith("$$")) {
                        val tex = trimmedMath.substring(2, trimmedMath.length - 2).trim()
                        if (tex.isNotEmpty()) blocks.add(MdBlock.Math(tex))
                    } else {
                        val tex = StringBuilder()
                        i++
                        while (i < lines.size && lines[i].trim() != "$$") {
                            if (tex.isNotEmpty()) tex.append('\n')
                            tex.append(lines[i])
                            i++
                        }
                        if (i < lines.size && lines[i].trim() == "$$") {
                            blocks.add(MdBlock.Math(tex.toString().trim()))
                        } else if (tex.isNotBlank()) {
                            blocks.add(MdBlock.Math(tex.toString().trim()))
                        }
                    }
                }
                line.startsWith("```") -> {
                    flushParagraph()
                    val language = line.removePrefix("```").trim()
                    val code = StringBuilder()
                    i++
                    while (i < lines.size && !lines[i].startsWith("```")) {
                        code.appendLine(lines[i])
                        i++
                    }
                    blocks.add(MdBlock.Code(language, code.toString().trimEnd()))
                }
                isTableStart(lines, i) -> {
                    flushParagraph()
                    val headers = splitTableRow(line)
                    i += 2
                    val rows = mutableListOf<List<String>>()
                    while (i < lines.size && lines[i].isNotBlank() && lines[i].contains('|')) {
                        val cells = splitTableRow(lines[i])
                        rows.add(List(headers.size) { index -> cells.getOrElse(index) { "" } })
                        i++
                    }
                    blocks.add(MdBlock.Table(headers, rows))
                    continue
                }
                isHeadingLine(line) -> {
                    flushParagraph()
                    val level = line.takeWhile { it == '#' }.length
                    blocks.add(MdBlock.Heading(level, line.drop(level).trim()))
                }
                line.trim() == "---" || line.trim() == "***" -> {
                    flushParagraph()
                    blocks.add(MdBlock.Divider)
                }
                line.trimStart().startsWith(">") -> {
                    flushParagraph()
                    blocks.add(MdBlock.Quote(line.trimStart().removePrefix(">").trim()))
                }
                line.trimStart().startsWith("- ") || line.trimStart().startsWith("* ") -> {
                    flushParagraph()
                    val items = mutableListOf<String>()
                    val states = mutableListOf<Boolean?>()
                    while (i < lines.size && (lines[i].trimStart().startsWith("- ") || lines[i].trimStart().startsWith("* "))) {
                        addItem(lines[i].trimStart().drop(2), items, states)
                        i++
                    }
                    blocks.add(
                        MdBlock.Bullet(
                            items = items,
                            ordered = false,
                            taskStates = if (states.any { it != null }) states else emptyList(),
                        ),
                    )
                    continue
                }
                orderedMarkerLength(line) >= 0 -> {
                    flushParagraph()
                    val items = mutableListOf<String>()
                    val states = mutableListOf<Boolean?>()
                    while (i < lines.size && orderedMarkerLength(lines[i]) >= 0) {
                        val trimmed = lines[i].trimStart()
                        addItem(trimmed.substring(orderedMarkerLength(trimmed)), items, states)
                        i++
                    }
                    blocks.add(
                        MdBlock.Bullet(
                            items = items,
                            ordered = true,
                            taskStates = if (states.any { it != null }) states else emptyList(),
                        ),
                    )
                    continue
                }
                line.isBlank() -> flushParagraph()
                else -> {
                    if (paragraph.isNotEmpty()) paragraph.append(' ')
                    paragraph.append(line.trim())
                }
            }
            i++
        }
        flushParagraph()
        return blocks
    }

    fun renderHtml(markdown: String): String = buildString {
        append("<!doctype html>\n<html lang=\"zh-CN\">\n<head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Qraft Markdown</title>\n")
        append("<style>body{font-family:system-ui,-apple-system,'Segoe UI',sans-serif;max-width:760px;margin:40px auto;padding:0 20px;line-height:1.7;color:#1C1C1F;background:#F7F8FA}code,pre{font-family:ui-monospace,Consolas,monospace;background:#EFF0F3;color:#1C1C1F;border-radius:6px}pre{padding:14px;overflow:auto}blockquote{border-left:3px solid #5E6AD2;margin:0;padding-left:16px;color:#5E5F67}a{color:#4F5BC4}img{max-width:100%}del{color:#5E5F67}table{border-collapse:collapse;width:100%;margin:12px 0}th,td{border:1px solid #D9DBE1;padding:6px 10px;text-align:left}th{background:#EFF0F3}.task{list-style:none;margin-left:-1.2em}.math{font-family:Georgia,'Times New Roman',serif;font-style:italic}.math-block{margin:12px 0;text-align:center;font-family:Georgia,'Times New Roman',serif;font-size:1.15em;font-style:italic}pre.mermaid{border:1px solid #D9DBE1}</style></head><body>\n")
        parse(markdown).forEach { block ->
            when (block) {
                is MdBlock.Heading -> append("<h${block.level}>${inlineHtml(block.text)}</h${block.level}>\n")
                is MdBlock.Paragraph -> append("<p>${inlineHtml(block.text)}</p>\n")
                is MdBlock.Quote -> append("<blockquote>${inlineHtml(block.text)}</blockquote>\n")
                is MdBlock.Math -> append("<div class=\"math-block\" data-tex=\"${escape(block.tex)}\">${escape(LatexMath.render(block.tex))}</div>\n")
                is MdBlock.Code -> if (block.language.equals("mermaid", ignoreCase = true)) {
                    append("<pre class=\"mermaid\">${escape(block.code)}</pre>\n")
                } else {
                    append("<pre><code>${escape(block.code)}</code></pre>\n")
                }
                is MdBlock.Bullet -> {
                    val tag = if (block.ordered) "ol" else "ul"
                    append("<$tag>\n")
                    block.items.forEachIndexed { index, item ->
                        val state = block.taskStates.getOrNull(index)
                        if (state != null) {
                            append("<li class=\"task\"><input type=\"checkbox\" disabled")
                            if (state) append(" checked")
                            append("> ${inlineHtml(item)}</li>\n")
                        } else {
                            append("<li>${inlineHtml(item)}</li>\n")
                        }
                    }
                    append("</$tag>\n")
                }
                is MdBlock.Table -> {
                    append("<table>\n<thead><tr>")
                    block.headers.forEach { append("<th>${inlineHtml(it)}</th>") }
                    append("</tr></thead>\n<tbody>\n")
                    block.rows.forEach { row ->
                        append("<tr>")
                        row.forEach { append("<td>${inlineHtml(it)}</td>") }
                        append("</tr>\n")
                    }
                    append("</tbody>\n</table>\n")
                }
                MdBlock.Divider -> append("<hr>\n")
            }
        }
        append("</body></html>")
    }

    private fun inlineHtml(text: String): String {
        val maths = mutableListOf<String>()
        val protectedText = transformInlineMath(text) { tex ->
            val index = maths.size
            maths.add(tex)
            "\u0001MATH$index\u0001"
        }
        var html = escape(protectedText)
        html = html.replace(inlineImage) { match ->
            val alt = match.groupValues[1]
            val url = safeUrl(match.groupValues[2])
            if (url != null) "<img src=\"$url\" alt=\"$alt\">" else alt
        }
        html = html.replace(inlineLink) { match ->
            val label = match.groupValues[1]
            val url = safeUrl(match.groupValues[2])
            if (url != null) "<a href=\"$url\">$label</a>" else label
        }
        html = html.replace(inlineStrike, "<del>$1</del>")
        html = html.replace(inlineBold, "<strong>$1</strong>")
        html = html.replace(inlineItalic, "<em>$1</em>")
        html = html.replace(inlineCode, "<code>$1</code>")
        html = mathPlaceholderPattern.replace(html) { match ->
            val tex = maths[match.groupValues[1].toInt()]
            "<span class=\"math\">${escape(LatexMath.render(tex))}</span>"
        }
        return html
    }

    /** 跳过行内代码片段，把 `$...$` 数学片段交给 [transform] 处理。 */
    private fun transformInlineMath(text: String, transform: (String) -> String): String {
        if (!text.contains('$')) return text
        val out = StringBuilder()
        var i = 0
        var inCode = false
        while (i < text.length) {
            val ch = text[i]
            if (ch == '`') {
                inCode = !inCode
                out.append(ch)
                i++
                continue
            }
            if (!inCode && ch == '$' && (i + 1 >= text.length || text[i + 1] != '$')) {
                var end = i + 1
                while (end < text.length && text[end] != '$' && text[end] != '\n' && text[end] != '`') end++
                if (end < text.length && text[end] == '$' && end > i + 1) {
                    out.append(transform(text.substring(i + 1, end)))
                    i = end + 1
                    continue
                }
            }
            out.append(ch)
            i++
        }
        return out.toString()
    }

    /** 仅允许显式安全协议与相对地址，阻断 javascript:/data: 等脚本链接。 */
    private fun safeUrl(raw: String): String? {
        val url = raw.trim()
        if (url.isEmpty()) return null
        val lower = url.lowercase()
        if (lower.startsWith("http://") || lower.startsWith("https://") || lower.startsWith("mailto:") ||
            lower.startsWith("#") || lower.startsWith("/") || lower.startsWith("./") || lower.startsWith("../")
        ) {
            return url
        }
        val schemeEnd = url.indexOf(':')
        val pathEnd = url.indexOfAny(charArrayOf('/', '?', '#'))
        return if (schemeEnd < 0 || (pathEnd in 0 until schemeEnd)) url else null
    }

    private fun escape(text: String): String {
        if (text.none { it == '&' || it == '<' || it == '>' || it == '"' }) return text
        return buildString(text.length + 16) {
            for (c in text) {
                when (c) {
                    '&' -> append("&amp;")
                    '<' -> append("&lt;")
                    '>' -> append("&gt;")
                    '"' -> append("&quot;")
                    else -> append(c)
                }
            }
        }
    }

    private fun isHeadingLine(line: String): Boolean {
        var count = 0
        while (count < line.length && line[count] == '#') count++
        return count in 1..6 && count < line.length && line[count].isWhitespace()
    }

    /** 匹配 `^\s*\d+\.\s+`，返回前缀长度；不匹配返回 -1。 */
    private fun orderedMarkerLength(line: String): Int {
        var i = 0
        while (i < line.length && line[i].isWhitespace()) i++
        val digitsStart = i
        while (i < line.length && line[i] in '0'..'9') i++
        if (i == digitsStart || i >= line.length || line[i] != '.') return -1
        val wsStart = i + 1
        var end = wsStart
        while (end < line.length && line[end].isWhitespace()) end++
        return if (end > wsStart) end else -1
    }

    private fun isTableSeparatorCell(cell: String): Boolean {
        var start = 0
        var end = cell.length
        if (start < end && cell[start] == ':') start++
        if (end > start && cell[end - 1] == ':') end--
        if (end - start < 3) return false
        for (i in start until end) {
            if (cell[i] != '-') return false
        }
        return true
    }

    fun annotated(text: String): AnnotatedString = buildAnnotatedString {
        val prepared = transformInlineMath(text) { tex -> LatexMath.render(tex) }
        var i = 0
        val spans = mutableListOf<Triple<IntRange, SpanStyle, String>>()
        inlineBold.findAll(prepared).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontWeight = FontWeight.Bold), m.groupValues[1]))
        }
        inlineCode.findAll(prepared).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontFamily = FontFamily.Monospace), m.groupValues[1]))
        }
        inlineItalic.findAll(prepared).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontStyle = FontStyle.Italic), m.groupValues[1]))
        }
        inlineStrike.findAll(prepared).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(textDecoration = TextDecoration.LineThrough), m.groupValues[1]))
        }
        inlineImagePlain.findAll(prepared).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontStyle = FontStyle.Italic), m.groupValues[1].ifEmpty { "image" }))
        }
        inlineLinkPlain.findAll(prepared).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontWeight = FontWeight.Medium), m.groupValues[1]))
        }
        spans.sortedBy { it.first.first }.forEach { (range, style, value) ->
            if (range.first >= i) {
                append(prepared.substring(i, range.first))
                withStyle(style) { append(value) }
                i = range.last + 1
            }
        }
        if (i < prepared.length) append(prepared.substring(i))
    }

    private fun addItem(raw: String, items: MutableList<String>, states: MutableList<Boolean?>) {
        val task = taskPattern.matchEntire(raw.trim())
        if (task != null) {
            states.add(task.groupValues[1] != " ")
            items.add(task.groupValues[2])
        } else {
            states.add(null)
            items.add(raw.trim())
        }
    }

    private fun isTableStart(lines: List<String>, index: Int): Boolean {
        if (index + 1 >= lines.size) return false
        if (!lines[index].contains('|') || !lines[index + 1].contains('-')) return false
        val headers = splitTableRow(lines[index])
        val separator = splitTableRow(lines[index + 1])
        if (headers.size < 2 || separator.size != headers.size) return false
        return separator.all(::isTableSeparatorCell)
    }

    private fun splitTableRow(line: String): List<String> {
        var text = line.trim()
        if (text.startsWith('|')) text = text.drop(1)
        if (text.endsWith('|') && !text.endsWith("\\|")) text = text.dropLast(1)
        val cells = mutableListOf<String>()
        val current = StringBuilder()
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (c == '\\' && i + 1 < text.length && text[i + 1] == '|') {
                current.append('|')
                i += 2
                continue
            }
            if (c == '|') {
                cells.add(current.toString().trim())
                current.clear()
            } else {
                current.append(c)
            }
            i++
        }
        cells.add(current.toString().trim())
        return cells
    }
}
