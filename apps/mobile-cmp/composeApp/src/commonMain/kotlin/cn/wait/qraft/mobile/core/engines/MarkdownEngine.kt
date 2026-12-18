package cn.wait.qraft.mobile.core.engines

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle

/** 轻量 Markdown 解析：块级结构用于预览，HTML 导出保持安全转义。 */
sealed interface MdBlock {
    data class Heading(val level: Int, val text: String) : MdBlock
    data class Paragraph(val text: String) : MdBlock
    data class Bullet(val items: List<String>, val ordered: Boolean) : MdBlock
    data class Quote(val text: String) : MdBlock
    data class Code(val language: String, val code: String) : MdBlock
    data object Divider : MdBlock
}

object MarkdownEngine {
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
                line.matches(Regex("^#{1,6}\\s+.*")) -> {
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
                    while (i < lines.size && (lines[i].trimStart().startsWith("- ") || lines[i].trimStart().startsWith("* "))) {
                        items.add(lines[i].trimStart().drop(2))
                        i++
                    }
                    blocks.add(MdBlock.Bullet(items, ordered = false))
                    continue
                }
                line.matches(Regex("^\\s*\\d+\\.\\s+.*")) -> {
                    flushParagraph()
                    val items = mutableListOf<String>()
                    while (i < lines.size && lines[i].matches(Regex("^\\s*\\d+\\.\\s+.*"))) {
                        items.add(lines[i].trimStart().replaceFirst(Regex("^\\d+\\.\\s+"), ""))
                        i++
                    }
                    blocks.add(MdBlock.Bullet(items, ordered = true))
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
        append("<style>body{font-family:system-ui,-apple-system,'Segoe UI',sans-serif;max-width:760px;margin:40px auto;padding:0 20px;line-height:1.7;color:#1C1C1F;background:#F7F8FA}code,pre{font-family:ui-monospace,Consolas,monospace;background:#EFF0F3;color:#1C1C1F;border-radius:6px}pre{padding:14px;overflow:auto}blockquote{border-left:3px solid #5E6AD2;margin:0;padding-left:16px;color:#5E5F67}a{color:#4F5BC4}img{max-width:100%}</style></head><body>\n")
        parse(markdown).forEach { block ->
            when (block) {
                is MdBlock.Heading -> append("<h${block.level}>${inlineHtml(block.text)}</h${block.level}>\n")
                is MdBlock.Paragraph -> append("<p>${inlineHtml(block.text)}</p>\n")
                is MdBlock.Quote -> append("<blockquote>${inlineHtml(block.text)}</blockquote>\n")
                is MdBlock.Code -> append("<pre><code>${escape(block.code)}</code></pre>\n")
                is MdBlock.Bullet -> {
                    val tag = if (block.ordered) "ol" else "ul"
                    append("<$tag>\n")
                    block.items.forEach { append("<li>${inlineHtml(it)}</li>\n") }
                    append("</$tag>\n")
                }
                MdBlock.Divider -> append("<hr>\n")
            }
        }
        append("</body></html>")
    }

    private fun inlineHtml(text: String): String {
        var html = escape(text)
        html = html.replace(Regex("\\*\\*(.+?)\\*\\*"), "<strong>$1</strong>")
        html = html.replace(Regex("(?<!\\*)\\*(?!\\*)(.+?)(?<!\\*)\\*(?!\\*)"), "<em>$1</em>")
        html = html.replace(Regex("`([^`]+)`"), "<code>$1</code>")
        html = html.replace(Regex("\\[([^]]+)]\\(([^)]+)\\)"), "<a href=\"$2\">$1</a>")
        return html
    }

    private fun escape(text: String): String =
        text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")

    fun annotated(text: String): AnnotatedString = buildAnnotatedString {
        var i = 0
        val bold = Regex("\\*\\*(.+?)\\*\\*")
        val code = Regex("`([^`]+)`")
        val italic = Regex("(?<!\\*)\\*(?!\\*)(.+?)(?<!\\*)\\*(?!\\*)")
        val spans = mutableListOf<Triple<IntRange, SpanStyle, String>>()
        bold.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontWeight = FontWeight.Bold), m.groupValues[1]))
        }
        code.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontFamily = FontFamily.Monospace), m.groupValues[1]))
        }
        italic.findAll(text).forEach { m ->
            spans.add(Triple(m.range, SpanStyle(fontStyle = FontStyle.Italic), m.groupValues[1]))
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
}
