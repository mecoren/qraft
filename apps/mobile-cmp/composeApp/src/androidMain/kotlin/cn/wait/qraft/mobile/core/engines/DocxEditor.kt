package cn.wait.qraft.mobile.core.engines

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream
import kotlin.math.ceil

/** docx 顶层内容块；段落索引与 document.xml 中非自闭合 `<w:p>` 顺序一一对应。 */
sealed interface DocxBlock {
    data class Paragraph(
        val index: Int,
        val text: String,
        val heading: Int = 0,
        val list: Boolean = false,
    ) : DocxBlock

    data class Table(val rows: List<List<String>>) : DocxBlock

    data object PageBreak : DocxBlock
}

sealed interface DocxPageItem {
    val lineCount: Int

    data class ParagraphItem(
        val paragraphIndex: Int,
        val text: String,
        val heading: Int = 0,
        val list: Boolean = false,
        override val lineCount: Int,
    ) : DocxPageItem

    data class TableItem(
        val rows: List<List<String>>,
        override val lineCount: Int,
    ) : DocxPageItem
}

data class DocxPage(val items: List<DocxPageItem>)

/**
 * docx 段落编辑与分页引擎（纯 Kotlin，无 Android 依赖）。
 *
 * 写回口径与桌面端 `docxEdit.ts` 一致：按段落序替换 runs，保留 `<w:pPr>` 与原段首个
 * `<w:rPr>`，文本做 OOXML 转义；表格/列表外的段落同样参与索引，确保编辑不错位。
 * 分页为 A4 纸张近似拍版（按显示宽度估算行数，每页约 30 行），用于手机端分页预览。
 */
object DocxEditor {
    private const val MAX_ZIP_ENTRIES = 2048
    private const val MAX_ZIP_TOTAL_BYTES = 64L * 1024 * 1024
    private const val PAGE_LINES = 30
    private const val LINE_WIDTH_UNITS = 62 // 半角单位：ASCII=1，CJK/全角=2

    private val paragraphOpen = Regex("<w:p(?:\\s[^>]*)?>")
    private val bodyRegex = Regex("<w:body\\b[^>]*>(.*)</w:body>", RegexOption.DOT_MATCHES_ALL)
    private val blockToken = Regex(
        "<w:tbl\\b.*?</w:tbl>|<w:p\\b[^>]*/>|<w:p\\b.*?</w:p>",
        RegexOption.DOT_MATCHES_ALL,
    )
    private val pStyle = Regex("<w:pStyle\\b[^>]*w:val=\"([^\"]+)\"")
    private val tableRow = Regex("<w:tr\\b.*?</w:tr>", RegexOption.DOT_MATCHES_ALL)
    private val tableCell = Regex("<w:tc\\b.*?</w:tc>", RegexOption.DOT_MATCHES_ALL)

    fun blocks(bytes: ByteArray): List<DocxBlock> {
        val xml = documentXml(bytes)
        return parseBlocks(xml)
    }

    fun plainText(blocks: List<DocxBlock>): String = buildString {
        blocks.forEach { block ->
            when (block) {
                is DocxBlock.Paragraph -> if (block.text.isNotBlank()) appendLine(block.text)
                is DocxBlock.Table -> block.rows.forEach { row ->
                    appendLine("| " + row.joinToString(" | ") + " |")
                }
                DocxBlock.PageBreak -> appendLine("\n---\n")
            }
        }
    }.trim()

    fun rewriteXml(xml: String, edits: Map<Int, String>): String {
        if (edits.isEmpty()) return xml
        val out = StringBuilder(xml.length + edits.size * 64)
        var cursor = 0
        var index = 0
        for (match in paragraphOpen.findAll(xml)) {
            if (match.value.endsWith("/>")) continue
            val start = match.range.first
            if (start < cursor) continue
            val close = xml.indexOf("</w:p>", match.range.last + 1)
            if (close < 0) break
            val end = close + "</w:p>".length
            val currentIndex = index++
            val replacement = edits[currentIndex]
            out.append(xml, cursor, start)
            if (replacement == null) {
                out.append(xml, start, end)
            } else {
                val original = xml.substring(start, end)
                val openTagEnd = original.indexOf('>') + 1
                val openTag = original.substring(0, openTagEnd)
                val body = original.substring(openTagEnd)
                val pPr = Regex("<w:pPr(?:\\s[^>]*)?>.*?</w:pPr>|<w:pPr(?:\\s[^>]*)?/>", RegexOption.DOT_MATCHES_ALL)
                    .find(body)?.value.orEmpty()
                val rPr = Regex("<w:rPr(?:\\s[^>]*)?>.*?</w:rPr>", RegexOption.DOT_MATCHES_ALL)
                    .find(body)?.value.orEmpty()
                val escaped = escapeXml(replacement)
                out.append(openTag)
                out.append(pPr)
                out.append("<w:r>")
                out.append(rPr)
                out.append("<w:t xml:space=\"preserve\">")
                out.append(escaped)
                out.append("</w:t></w:r></w:p>")
            }
            cursor = end
        }
        out.append(xml, cursor, xml.length)
        return out.toString()
    }

    fun rewrite(bytes: ByteArray, edits: Map<Int, String>): ByteArray {
        if (edits.isEmpty()) return bytes
        val entries = unzip(bytes)
        val xml = entries["word/document.xml"]?.decodeToString()
            ?: error("docx 缺少 word/document.xml")
        entries["word/document.xml"] = rewriteXml(xml, edits).encodeToByteArray()
        return zip(entries)
    }

    /** 按约 30 行/页分页；过长段落按页容量拆块并保持同一段落索引。 */
    fun paginate(blocks: List<DocxBlock>, edits: Map<Int, String> = emptyMap()): List<DocxPage> {
        val pages = mutableListOf<DocxPage>()
        var current = mutableListOf<DocxPageItem>()
        var used = 0

        fun flush() {
            pages.add(DocxPage(current))
            current = mutableListOf()
            used = 0
        }

        fun addItem(item: DocxPageItem) {
            val lines = item.lineCount.coerceAtLeast(1)
            if (current.isNotEmpty() && used + lines > PAGE_LINES) flush()
            current.add(item)
            used += lines
            if (used >= PAGE_LINES) flush()
        }

        for (block in blocks) {
            when (block) {
                is DocxBlock.Paragraph -> {
                    val text = edits[block.index] ?: block.text
                    if (text.isBlank()) continue
                    val lineWidth = when {
                        block.heading > 0 -> LINE_WIDTH_UNITS * 2 / 3
                        else -> LINE_WIDTH_UNITS
                    }
                    val totalLines = estimateLines(text, lineWidth)
                    if (totalLines <= PAGE_LINES) {
                        addItem(
                            DocxPageItem.ParagraphItem(
                                paragraphIndex = block.index,
                                text = text,
                                heading = block.heading,
                                list = block.list,
                                lineCount = totalLines + if (block.heading > 0 || block.list) 1 else 0,
                            ),
                        )
                    } else {
                        val chunks = splitText(text, lineWidth * PAGE_LINES)
                        chunks.forEach { chunk ->
                            addItem(
                                DocxPageItem.ParagraphItem(
                                    paragraphIndex = block.index,
                                    text = chunk,
                                    heading = block.heading,
                                    list = block.list,
                                    lineCount = estimateLines(chunk, lineWidth),
                                ),
                            )
                        }
                    }
                }
                is DocxBlock.Table -> {
                    if (block.rows.isEmpty()) continue
                    val lines = block.rows.sumOf { row ->
                        row.maxOfOrNull { estimateLines(it, LINE_WIDTH_UNITS / 2) }?.coerceAtLeast(1) ?: 1
                    } + 1
                    addItem(DocxPageItem.TableItem(block.rows, lines.coerceAtMost(PAGE_LINES)))
                }
                DocxBlock.PageBreak -> if (current.isNotEmpty()) flush() else if (pages.isEmpty()) {
                    pages.add(DocxPage(emptyList()))
                }
            }
        }
        if (current.isNotEmpty() || pages.isEmpty()) flush()
        return pages
    }

    private fun parseBlocks(xml: String): List<DocxBlock> {
        val body = bodyRegex.find(xml)?.groupValues?.get(1) ?: xml
        val blocks = mutableListOf<DocxBlock>()
        var paragraphIndex = 0
        var cursor = 0
        while (cursor < body.length) {
            val match = blockToken.find(body, cursor) ?: break
            cursor = match.range.last + 1
            val token = match.value
            if (token.startsWith("<w:tbl")) {
                // 表格内段落同样占用文档段落序，保证编辑索引不错位。
                paragraphIndex += countParagraphs(token)
                val rows = parseTable(token)
                if (rows.isNotEmpty()) blocks.add(DocxBlock.Table(rows))
                continue
            }
            val selfClosing = token.endsWith("/>")
            if (selfClosing) continue
            val index = paragraphIndex++
            val text = docxText(token).trim()
            val pageBreak = Regex("<w:br\\b[^>]*w:type=\"page\"").containsMatchIn(token) ||
                Regex("<w:pageBreakBefore\\b").containsMatchIn(token)
            val style = pStyle.find(token)?.groupValues?.get(1).orEmpty()
            val heading = when {
                style.startsWith("Heading", ignoreCase = true) ->
                    style.removePrefix("Heading").removePrefix("heading").toIntOrNull()?.coerceIn(1, 6) ?: 1
                style.equals("Title", ignoreCase = true) -> 1
                else -> 0
            }
            val list = Regex("<w:numPr\\b").containsMatchIn(token)
            if (pageBreak && text.isEmpty()) {
                blocks.add(DocxBlock.PageBreak)
                continue
            }
            if (pageBreak) blocks.add(DocxBlock.PageBreak)
            if (text.isNotEmpty()) {
                blocks.add(DocxBlock.Paragraph(index, text, heading, list))
            }
        }
        return blocks
    }

    private fun countParagraphs(xml: String): Int =
        paragraphOpen.findAll(xml).count { !it.value.endsWith("/>") }

    private fun parseTable(xml: String): List<List<String>> =
        tableRow.findAll(xml).map { row ->
            tableCell.findAll(row.value).map { cell ->
                docxText(cell.value).replace('\n', ' ').trim()
            }.toList()
        }.filter { it.isNotEmpty() }.toList()

    private fun docxText(xml: String): String = buildString {
        val pattern = Regex("<w:t(?:\\s[^>]*)?>(.*?)</w:t>|<w:tab\\s*/>|<w:br\\s*/>", RegexOption.DOT_MATCHES_ALL)
        pattern.findAll(xml).forEach { match ->
            when {
                match.value.startsWith("<w:tab") -> append('\t')
                match.value.startsWith("<w:br") -> append('\n')
                else -> append(HtmlCodec.decode(match.groupValues[1]))
            }
        }
    }

    private fun estimateLines(text: String, widthUnits: Int): Int {
        var lines = 1
        var used = 0
        for (c in text) {
            if (c == '\n') {
                lines++
                used = 0
                continue
            }
            val units = if (c.code < 0x2E80) 1 else 2
            if (used + units > widthUnits) {
                lines++
                used = units
            } else {
                used += units
            }
        }
        return lines
    }

    private fun splitText(text: String, maxUnits: Int): List<String> {
        val chunks = mutableListOf<String>()
        val current = StringBuilder()
        var units = 0
        for (c in text) {
            val u = if (c.code < 0x2E80) 1 else 2
            if (units + u > maxUnits && current.isNotEmpty()) {
                chunks.add(current.toString())
                current.clear()
                units = 0
            }
            current.append(c)
            units += u
        }
        if (current.isNotEmpty()) chunks.add(current.toString())
        return chunks.ifEmpty { listOf(text) }
    }

    private fun documentXml(bytes: ByteArray): String {
        val entries = unzip(bytes)
        return entries["word/document.xml"]?.decodeToString()
            ?: error("docx 缺少 word/document.xml")
    }

    private fun unzip(bytes: ByteArray): LinkedHashMap<String, ByteArray> {
        val result = LinkedHashMap<String, ByteArray>()
        var entryCount = 0
        var total = 0L
        ZipInputStream(ByteArrayInputStream(bytes)).use { zip ->
            var entry: ZipEntry? = zip.nextEntry
            while (entry != null) {
                if (!entry.isDirectory) {
                    entryCount++
                    require(entryCount <= MAX_ZIP_ENTRIES) { "压缩包条目过多" }
                    val out = ByteArrayOutputStream()
                    val buffer = ByteArray(64 * 1024)
                    var entryBytes = 0L
                    while (true) {
                        val n = zip.read(buffer)
                        if (n < 0) break
                        entryBytes += n
                        total += n
                        require(entryBytes <= 32L * 1024 * 1024) { "压缩包内单个文件过大" }
                        require(total <= MAX_ZIP_TOTAL_BYTES) { "压缩包解压后体积过大" }
                        out.write(buffer, 0, n)
                    }
                    result[entry.name] = out.toByteArray()
                }
                entry = zip.nextEntry
            }
        }
        return result
    }

    private fun zip(entries: Map<String, ByteArray>): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            entries.forEach { (name, data) ->
                zip.putNextEntry(ZipEntry(name))
                zip.write(data)
                zip.closeEntry()
            }
        }
        return out.toByteArray()
    }

    private fun escapeXml(text: String): String =
        text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    /** 供外部估算分页容量（测试/UI 展示用）。 */
    fun estimatedLines(text: String): Int = estimateLines(text, LINE_WIDTH_UNITS)

    /** 根据段落文本长度估算页数（与 paginate 同口径的轻量入口）。 */
    fun estimatedPages(blocks: List<DocxBlock>): Int = ceil(blocks.sumOf {
        when (it) {
            is DocxBlock.Paragraph -> (estimateLines(it.text, LINE_WIDTH_UNITS) + 1).toDouble()
            is DocxBlock.Table -> (it.rows.size + 1).toDouble()
            DocxBlock.PageBreak -> PAGE_LINES.toDouble()
        }
    } / PAGE_LINES).toInt().coerceAtLeast(1)
}
