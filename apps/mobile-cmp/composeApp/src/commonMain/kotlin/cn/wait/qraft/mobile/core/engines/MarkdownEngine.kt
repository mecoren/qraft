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
    data object Divider : MdBlock
}

object MarkdownEngine {
    private val headingPattern = Regex("^#{1,6}\\s+.*")
    private val orderedPattern = Regex("^\\s*\\d+\\.\\s+.*")
    private val taskPattern = Regex("^\\[([ xX])](?:\\s+(.*))?$")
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
            when {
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
                line.matches(headingPattern) -> {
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
                line.matches(orderedPattern) -> {
                    flushParagraph()
                    val items = mutableListOf<String>()
                    val states = mutableListOf<Boolean?>()
                    while (i < lines.size && lines[i].matches(orderedPattern)) {
                        addItem(lines[i].trimStart().replaceFirst(Regex("^\\d+\\.\\s+"), ""), items, states)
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
        append("<style>body{font-family:system-ui,-apple-system,'Segoe UI',sans-serif;max-width:760px;margin:40px auto;padding:0 20px;line-height:1.7;color:#1C1C1F;background:#F7F8FA}code,pre{font-family:ui-monospace,Consolas,monospace;background:#EFF0F3;color:#1C1C1F;border-radius:6px}pre{padding:14px;overflow:auto}blockquote{border-left:3px solid #5E6AD2;margin:0;padding-left:16px;color:#5E5F67}a{color:#4F5BC4}img{max-width:100%}del{color:#5E5F67}table{border-collapse:collapse;width:100%;margin:12px 0}th,td{border:1px solid #D9DBE1;padding:6px 10px;text-align:left}th{background:#EFF0F3}.task{list-style:none;margin-left:-1.2em}</style></head><body>\n")
        parse(markdown).forEach { block ->
            when (block) {
                is MdBlock.Heading -> append("<h${block.level}>${inlineHtml(block.text)}</h${block.level}>\n")
                is MdBlock.Paragraph -> append("<p>${inlineHtml(block.text)}</p>\n")
                is MdBlock.Quote -> append("<blockquote>${inlineHtml(block.text)}</blockquote>\n")
                is MdBlock.Code -> append("<pre><code>${escape(block.code)}</code></pre>\n")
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
        var html = escape(text)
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
        return html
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

    private fun escape(text: String): String =
        text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")

    fun annotated(text: String): AnnotatedString = buildAnnotatedString {
        var i = 0
        val spans = mutableListOf<Triple<IntRange, SpanStyle, String>>()
        inlineBold.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontWeight = FontWeight.Bold), m.groupValues[1]))
        }
        inlineCode.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontFamily = FontFamily.Monospace), m.groupValues[1]))
        }
        inlineItalic.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontStyle = FontStyle.Italic), m.groupValues[1]))
        }
        inlineStrike.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(textDecoration = TextDecoration.LineThrough), m.groupValues[1]))
        }
        inlineImagePlain.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontStyle = FontStyle.Italic), m.groupValues[1].ifEmpty { "image" }))
        }
        inlineLinkPlain.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontWeight = FontWeight.Medium), m.groupValues[1]))
        }
        spans.sortedBy { it.first.first }.forEach { (range, style, value) ->
            if (range.first >= i) {
                append(text.substring(i, range.first))
                withStyle(style) { append(value) }
                i = range.last + 1
            }
        }
        if (i < text.length) append(text.substring(i))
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
        return separator.all { Regex("^:?-{3,}:?$").matches(it) }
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
