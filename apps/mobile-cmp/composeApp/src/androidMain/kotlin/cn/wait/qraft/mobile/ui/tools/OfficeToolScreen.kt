package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.engines.DocxBlock
import cn.wait.qraft.mobile.core.engines.DocxEditor
import cn.wait.qraft.mobile.core.engines.DocxPageItem
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.ui.components.LinearInput
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.theme.Linear
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

private const val MAX_XLSX_ROWS = 2_000
private const val MAX_XLSX_COLUMNS = 100
private const val MAX_ZIP_ENTRIES = 2_048
private const val MAX_ZIP_TOTAL_BYTES = 64L * 1024 * 1024
private const val MAX_ZIP_ENTRY_BYTES = 32L * 1024 * 1024

internal data class OfficeCell(
    val text: String = "",
    val formula: String? = null,
)

internal data class OfficeSheet(
    val name: String,
    val rows: List<List<OfficeCell>>,
)

internal data class OfficeSlide(
    val title: String,
    val body: String,
    val notes: String = "",
    val imageCount: Int = 0,
)

private data class OfficeDocument(
    val kind: String,
    val title: String,
    val text: String = "",
    val docxBlocks: List<DocxBlock> = emptyList(),
    val slides: List<OfficeSlide> = emptyList(),
    val sheets: List<OfficeSheet> = emptyList(),
    val truncated: Boolean = false,
)

private data class CellEdit(
    val sheetIndex: Int,
    val row: Int,
    val column: Int,
    val cell: OfficeCell,
)

private fun parseOfficeDocument(file: PickedFile, strings: Strings): OfficeDocument {
    val extension = file.name.substringAfterLast('.', "").lowercase()
    return when (extension) {
        "docx" -> {
            val blocks = DocxEditor.blocks(file.bytes)
            OfficeDocument(
                kind = "docx",
                title = file.name,
                text = DocxEditor.plainText(blocks),
                docxBlocks = blocks,
            )
        }
        "pptx" -> OfficeDocument("pptx", file.name, slides = extractPptx(file.bytes))
        "xlsx" -> {
            val (sheets, truncated) = extractXlsxWorkbook(file.bytes)
            OfficeDocument("xlsx", file.name, sheets = sheets, truncated = truncated)
        }
        "doc", "xls", "ppt" -> error(
            strings.t(
                "旧版二进制格式暂不支持，请先用 WPS / Office 另存为 ${extension}x。",
                "Legacy binary format is not supported; save as ${extension}x first.",
            ),
        )
        else -> error(strings.t("请选择 docx / xlsx / pptx 文件", "Pick a docx / xlsx / pptx file"))
    }
}

@Composable
fun OfficeToolScreenImpl(strings: Strings) {
    var document by remember { mutableStateOf<OfficeDocument?>(null) }
    var activeSheet by remember { mutableStateOf(0) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<CellEdit?>(null) }
    var editValue by remember { mutableStateOf("") }
    var officeBytes by remember { mutableStateOf<ByteArray?>(null) }
    var docxEdits by remember { mutableStateOf<Map<Int, String>>(emptyMap()) }
    var editingParagraph by remember { mutableStateOf<Int?>(null) }
    var saved by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val open = rememberOpenFile(onError = { error = it.message ?: strings.t("读取失败", "Read failed") }) { file ->
        if (file == null) return@rememberOpenFile
        busy = true
        error = null
        scope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { parseOfficeDocument(file, strings) } }
            result.onSuccess {
                officeBytes = file.bytes
                document = it
                activeSheet = 0
                docxEdits = emptyMap()
                editingParagraph = null
                saved = null
                error = null
            }.onFailure { error = it.message ?: strings.t("解析 Office 文件失败", "Failed to parse Office file") }
            busy = false
        }
    }
    val saver = rememberSaveFile { ok ->
        saved = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    Column(Modifier.fillMaxSize().padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(
                text = if (busy) strings.t("解析中…", "Parsing…") else strings.t("打开 Office 文件", "Open Office file"),
                onClick = { if (!busy) open() },
                enabled = !busy,
            )
        }
        Spacer(Modifier.height(8.dp))
        val doc = document
        if (doc != null) {
            Box(Modifier.fillMaxWidth().weight(1f)) {
                when (doc.kind) {
                    "xlsx" -> {
                        val sheets = doc.sheets
                        val sheetIndex = activeSheet.coerceIn(0, sheets.lastIndex.coerceAtLeast(0))
                        Column(Modifier.fillMaxSize()) {
                            if (sheets.size > 1) {
                                OptionChips(
                                    options = sheets.map { it.name },
                                    selectedIndex = sheetIndex,
                                    onSelect = { activeSheet = it },
                                    modifier = Modifier.padding(bottom = 6.dp),
                                )
                            }
                            val sheet = sheets.getOrNull(sheetIndex)
                            if (sheet != null) {
                                XlsxTable(
                                    sheet = sheet,
                                    modifier = Modifier.fillMaxWidth().weight(1f),
                                    onEdit = { row, column, cell ->
                                        editing = CellEdit(sheetIndex, row, column, cell)
                                        editValue = cell.text
                                    },
                                )
                            }
                        }
                    }
                    "pptx" -> Column(
                        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                    ) {
                        doc.slides.forEachIndexed { index, slide ->
                            QraftCard(Modifier.fillMaxWidth().padding(bottom = 10.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        "${index + 1}. ${slide.title.ifEmpty { "Slide" }}",
                                        style = Linear.Title,
                                        color = Linear.Ink,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (slide.imageCount > 0) {
                                        Text(
                                            strings.t("${slide.imageCount} 张图片", "${slide.imageCount} images"),
                                            style = Linear.Caption,
                                            color = Linear.Ink3,
                                        )
                                    }
                                }
                                Text(
                                    slide.body.ifEmpty { "—" },
                                    style = Linear.Subtitle,
                                    color = Linear.Ink2,
                                    modifier = Modifier.padding(top = 6.dp),
                                )
                                if (slide.notes.isNotBlank()) {
                                    Text(
                                        strings.t("备注", "Notes"),
                                        style = Linear.MetaSmall,
                                        color = Linear.Ink3,
                                        modifier = Modifier.padding(top = 8.dp),
                                    )
                                    Text(
                                        slide.notes,
                                        style = Linear.Subtitle,
                                        color = Linear.Ink2,
                                        modifier = Modifier.padding(top = 2.dp),
                                    )
                                }
                            }
                        }
                    }
                    "docx" -> {
                        val docxPages = remember(doc.docxBlocks, docxEdits) {
                            DocxEditor.paginate(doc.docxBlocks, docxEdits)
                        }
                        Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                        ) {
                            if (docxPages.isEmpty() || docxPages.all { it.items.isEmpty() }) {
                                QraftCard(Modifier.fillMaxWidth()) {
                                    Text(
                                        strings.t("此文档没有可显示的正文。", "This document has no body text."),
                                        style = Linear.Subtitle,
                                        color = Linear.Ink2,
                                    )
                                }
                            }
                            docxPages.forEachIndexed { pageIndex, page ->
                                QraftCard(
                                    modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp),
                                    contentPadding = PaddingValues(16.dp),
                                ) {
                                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                        page.items.forEach { item ->
                                            when (item) {
                                                is DocxPageItem.ParagraphItem -> {
                                                    val style = when (item.heading) {
                                                        1 -> Linear.PageTitle.copy(fontSize = 22.sp, lineHeight = 28.sp)
                                                        2 -> Linear.Title.copy(fontSize = 19.sp, lineHeight = 25.sp)
                                                        3 -> Linear.Title.copy(fontSize = 17.sp, lineHeight = 23.sp)
                                                        else -> Linear.Body
                                                    }
                                                    Text(
                                                        text = if (item.list) "• ${item.text}" else item.text,
                                                        style = style,
                                                        color = Linear.Ink,
                                                        modifier = Modifier.clickable {
                                                            editingParagraph = item.paragraphIndex
                                                            editValue = item.text
                                                        },
                                                    )
                                                }
                                                is DocxPageItem.TableItem -> Column(
                                                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                                    verticalArrangement = Arrangement.spacedBy(4.dp),
                                                ) {
                                                    item.rows.forEachIndexed { rowIndex, row ->
                                                        Text(
                                                            text = row.joinToString("  |  "),
                                                            style = if (rowIndex == 0) Linear.Meta else Linear.MetaRegular,
                                                            color = if (rowIndex == 0) Linear.Ink else Linear.Ink2,
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                        Text(
                                            "${pageIndex + 1} / ${docxPages.size}",
                                            style = Linear.Caption,
                                            color = Linear.Ink3,
                                            modifier = Modifier.fillMaxWidth(),
                                            textAlign = androidx.compose.ui.text.style.TextAlign.End,
                                        )
                                    }
                                }
                            }
                        }
                    }
                    else -> QraftCard(
                        modifier = Modifier.fillMaxWidth().heightIn(max = 520.dp),
                        contentPadding = PaddingValues(14.dp),
                    ) {
                        Text(
                            doc.text.ifEmpty { "—" },
                            style = Linear.Body,
                            color = Linear.Ink,
                            modifier = Modifier.verticalScroll(rememberScrollState()),
                        )
                    }
                }
            }
            if (doc.kind == "xlsx") {
                Row(
                    Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    SecondaryButton(strings.t("导出 XLSX", "Export XLSX"), {
                        val bytes = buildXlsxWorkbook(doc.sheets)
                        val base = doc.title.substringBeforeLast('.', "workbook")
                        saver.save("$base-qraft.xlsx", XLSX_MIME, bytes)
                    })
                }
            } else if (doc.kind == "docx") {
                Row(
                    Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    SecondaryButton(strings.t("导出 DOCX", "Export DOCX"), {
                        val bytes = officeBytes ?: return@SecondaryButton
                        scope.launch {
                            val edited = withContext(Dispatchers.IO) {
                                runCatching { DocxEditor.rewrite(bytes, docxEdits) }
                            }
                            edited.onSuccess { out ->
                                val base = doc.title.substringBeforeLast('.', "document")
                                saver.save("$base-qraft.docx", DOCX_MIME, out)
                            }.onFailure { error = it.message ?: strings.t("导出 DOCX 失败", "DOCX export failed") }
                        }
                    })
                }
            }
            if (doc.truncated) {
                Text(
                    strings.t(
                        "表格超过 $MAX_XLSX_ROWS 行或 $MAX_XLSX_COLUMNS 列，超出部分未载入。",
                        "Sheet exceeds $MAX_XLSX_ROWS rows or $MAX_XLSX_COLUMNS columns; the rest was not loaded.",
                    ),
                    style = Linear.Caption,
                    color = Linear.Warn,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            Text(
                doc.title + " · " + when (doc.kind) {
                    "xlsx" -> strings.t(
                        "${doc.sheets.size} 个工作表 · ${doc.sheets.sumOf { it.rows.size }} 行",
                        "${doc.sheets.size} sheets · ${doc.sheets.sumOf { it.rows.size }} rows",
                    )
                    "pptx" -> strings.t("${doc.slides.size} 页", "${doc.slides.size} slides")
                    "docx" -> strings.t(
                        "${doc.docxBlocks.count { it is DocxBlock.Paragraph }} 段 · 已编辑 ${docxEdits.size} 段",
                        "${doc.docxBlocks.count { it is DocxBlock.Paragraph }} paragraphs · ${docxEdits.size} edited",
                    )
                    else -> strings.t("${doc.text.length} 字符", "${doc.text.length} chars")
                },
                fontSize = 12.sp,
                color = Linear.Ink2,
                modifier = Modifier.padding(top = 6.dp),
            )
            saved?.let {
                Text(it, style = Linear.MetaSmall, color = Linear.AccentInk, modifier = Modifier.padding(top = 2.dp))
            }
        } else {
            InfoCard(
                strings.t(
                    "docx 分页纸张预览与段落编辑写回（保留段落/字体样式）、pptx 提取每页文字/备注/图片数、xlsx 支持多工作表与公式并保留公式导出；旧版 doc/xls/ppt 会提示转换。",
                    "docx offers paginated paper preview and paragraph editing with style-preserving writeback, pptx extracts slide text/notes/image counts, and xlsx supports multiple sheets and formulas on export; legacy doc/xls/ppt shows a conversion hint.",
                ),
            )
        }
        error?.let { ErrorCard(it) }
    }

    editing?.let { edit ->
        Dialog(onDismissRequest = { editing = null }) {
            QraftCard(Modifier.fillMaxWidth()) {
                Text(
                    "${strings.t("编辑单元格", "Edit cell")} ${columnName(edit.column)}${edit.row + 1}",
                    style = Linear.Title,
                    color = Linear.Ink,
                )
                edit.cell.formula?.let { formula ->
                    Text(
                        strings.t("原公式 =$formula（保存后将被替换）", "Formula =$formula (will be replaced on save)"),
                        style = Linear.Caption,
                        color = Linear.Ink3,
                        modifier = Modifier.padding(top = 2.dp),
                    )
                }
                Spacer(Modifier.height(8.dp))
                LinearInput(
                    value = editValue,
                    onValueChange = { editValue = it },
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(
                    Modifier.fillMaxWidth().padding(top = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    ActionChip(strings.t("取消", "Cancel"), { editing = null })
                    PrimaryButton(
                        text = strings.t("保存", "Save"),
                        onClick = {
                            document?.let { doc ->
                                val sheets = doc.sheets.mapIndexed { sheetIndex, sheet ->
                                    if (sheetIndex != edit.sheetIndex) {
                                        sheet
                                    } else {
                                        val rows = sheet.rows.map { it.toMutableList() }.toMutableList()
                                        while (rows.size <= edit.row) rows.add(mutableListOf())
                                        val cells = rows[edit.row]
                                        while (cells.size <= edit.column) cells.add(OfficeCell())
                                        cells[edit.column] = OfficeCell(editValue, null)
                                        sheet.copy(rows = rows.map { it.toList() })
                                    }
                                }
                                document = doc.copy(sheets = sheets)
                            }
                            editing = null
                        },
                    )
                }
            }
        }
    }

    editingParagraph?.let { index ->
        Dialog(onDismissRequest = { editingParagraph = null }) {
            QraftCard(Modifier.fillMaxWidth()) {
                Text(
                    strings.t("编辑段落", "Edit paragraph"),
                    style = Linear.Title,
                    color = Linear.Ink,
                )
                Text(
                    strings.t("保存后按段落写回 DOCX，保留段落属性与首个 run 样式。", "Saved back to the DOCX paragraph, keeping paragraph properties and the first run style."),
                    style = Linear.Caption,
                    color = Linear.Ink3,
                    modifier = Modifier.padding(top = 2.dp),
                )
                Spacer(Modifier.height(8.dp))
                LinearInput(
                    value = editValue,
                    onValueChange = { editValue = it },
                    singleLine = false,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 96.dp),
                )
                Row(
                    Modifier.fillMaxWidth().padding(top = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    ActionChip(strings.t("取消", "Cancel"), { editingParagraph = null })
                    PrimaryButton(
                        text = strings.t("保存", "Save"),
                        onClick = {
                            docxEdits = docxEdits + (index to editValue)
                            editingParagraph = null
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun XlsxTable(
    sheet: OfficeSheet,
    modifier: Modifier = Modifier,
    onEdit: (Int, Int, OfficeCell) -> Unit,
) {
    val table = sheet.rows
    val columns = (table.maxOfOrNull { it.size } ?: 0).coerceAtMost(40)
    val horizontal = rememberScrollState()
    val previewRows = table.take(200)
    Column(
        modifier = modifier.clip(Linear.PanelShape).background(Linear.Surface1),
    ) {
        Row(Modifier.horizontalScroll(horizontal)) {
            Box(Modifier.width(40.dp).padding(6.dp)) { Text("#", style = Linear.MetaSmall, color = Linear.Ink3) }
            repeat(columns) { column ->
                Box(Modifier.width(110.dp).padding(6.dp)) {
                    Text(columnName(column), style = Linear.MetaSmall, color = Linear.Ink3)
                }
            }
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            previewRows.forEachIndexed { rowIndex, row ->
                Row(Modifier.horizontalScroll(horizontal)) {
                    Box(Modifier.width(40.dp).padding(6.dp)) {
                        Text("${rowIndex + 1}", style = Linear.MetaSmall, color = Linear.Ink3)
                    }
                    repeat(columns) { column ->
                        val cell = row.getOrNull(column) ?: OfficeCell()
                        Box(
                            Modifier
                                .width(110.dp)
                                .heightIn(min = 32.dp)
                                .padding(2.dp)
                                .clip(Linear.ChipShape)
                                .background(if (cell.formula != null) Linear.AccentSoft else Linear.Surface2)
                                .clickable { onEdit(rowIndex, column, cell) }
                                .padding(horizontal = 6.dp, vertical = 6.dp),
                        ) {
                            Text(
                                cell.text,
                                style = Linear.MetaRegular,
                                color = Linear.Ink,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
            if (table.size > previewRows.size) {
                Text(
                    "仅显示前 ${previewRows.size} 行，共 ${table.size} 行（导出包含全部已载入行）",
                    style = Linear.Caption,
                    color = Linear.Ink3,
                    modifier = Modifier.padding(8.dp),
                )
            }
        }
    }
}

private fun columnName(index: Int): String {
    var value = index
    val out = StringBuilder()
    while (true) {
        out.append(('A' + value % 26))
        value = value / 26 - 1
        if (value < 0) break
    }
    return out.reverse().toString()
}

private const val XLSX_MIME = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
private const val DOCX_MIME = "application/vnd.openxmlformats-officedocument.wordprocessingml.document"

private fun unzip(bytes: ByteArray): Map<String, ByteArray> {
    val result = mutableMapOf<String, ByteArray>()
    var entryCount = 0
    var totalBytes = 0L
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
                    val count = zip.read(buffer)
                    if (count < 0) break
                    entryBytes += count
                    totalBytes += count
                    require(entryBytes <= MAX_ZIP_ENTRY_BYTES) { "压缩包内单个文件过大" }
                    require(totalBytes <= MAX_ZIP_TOTAL_BYTES) { "压缩包解压后体积过大" }
                    out.write(buffer, 0, count)
                }
                result[entry.name] = out.toByteArray()
            }
            entry = zip.nextEntry
        }
    }
    return result
}

private fun attr(attrs: String, name: String): String? =
    Regex("(?:^|\\s)" + Regex.escape(name) + "=\"([^\"]*)\"").find(attrs)
        ?.groupValues?.get(1)?.let { HtmlCodec.decode(it) }

private fun resolveXlTarget(target: String): String {
    val normalized = target.removePrefix("/")
    if (normalized.startsWith("xl/")) return normalized
    val stack = mutableListOf<String>()
    for (part in "xl/$normalized".split('/')) {
        when (part) {
            "", "." -> Unit
            ".." -> if (stack.isNotEmpty()) stack.removeAt(stack.lastIndex)
            else -> stack.add(part)
        }
    }
    return stack.joinToString("/")
}

internal fun extractDocx(bytes: ByteArray): String {
    val xml = unzip(bytes)["word/document.xml"]?.decodeToString() ?: error("docx 缺少 document.xml")
    val out = mutableListOf<String>()
    val token = Regex("<w:tbl\\b.*?</w:tbl>|<w:p\\b[^>]*/>|<w:p\\b.*?</w:p>", RegexOption.DOT_MATCHES_ALL)
    var cursor = 0
    while (cursor < xml.length) {
        val match = token.find(xml, cursor) ?: break
        cursor = match.range.last + 1
        val block = match.value
        if (block.startsWith("<w:tbl")) {
            val rows = Regex("<w:tr\\b.*?</w:tr>", RegexOption.DOT_MATCHES_ALL).findAll(block).map { tr ->
                Regex("<w:tc\\b.*?</w:tc>", RegexOption.DOT_MATCHES_ALL).findAll(tr.value).map { tc ->
                    docxText(tc.value).replace('\n', ' ').trim()
                }.toList()
            }.filter { it.isNotEmpty() }.toList()
            if (rows.isNotEmpty()) {
                rows.forEachIndexed { index, row ->
                    out.add("| " + row.joinToString(" | ") + " |")
                    if (index == 0 && rows.size > 1) {
                        out.add("| " + row.joinToString(" | ") { "---" } + " |")
                    }
                }
            }
        } else {
            val text = docxText(block).trim()
            if (text.isNotEmpty()) out.add(text)
        }
    }
    return out.joinToString("\n")
}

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

internal fun extractPptx(bytes: ByteArray): List<OfficeSlide> {
    val files = unzip(bytes)
    val slideNames = files.keys.filter { it.matches(Regex("ppt/slides/slide\\d+\\.xml")) }
        .sortedBy { it.substringAfterLast("slide").substringBefore('.').toIntOrNull() ?: 0 }
    return slideNames.map { name ->
        val number = name.substringAfterLast("slide").substringBefore('.').toIntOrNull() ?: 1
        val xml = files[name]?.decodeToString().orEmpty()
        var title = ""
        val bodyParts = mutableListOf<String>()
        Regex("<p:sp\\b.*?</p:sp>", RegexOption.DOT_MATCHES_ALL).findAll(xml).forEach { shape ->
            val texts = Regex("<a:t(?:\\s[^>]*)?>(.*?)</a:t>", RegexOption.DOT_MATCHES_ALL)
                .findAll(shape.value).map { HtmlCodec.decode(it.groupValues[1]) }.toList()
            val text = texts.joinToString(" ").trim()
            if (text.isEmpty()) return@forEach
            val isTitle = Regex("<p:ph\\b[^>]*type=\"(?:title|ctrTitle)\"").containsMatchIn(shape.value)
            if (isTitle && title.isEmpty()) title = text else bodyParts.add(text)
        }
        val notesXml = files["ppt/notesSlides/notesSlide$number.xml"]?.decodeToString().orEmpty()
        val notes = extractShapeTexts(notesXml).filterNot { it.toIntOrNull() != null }.joinToString("\n").trim()
        val relsName = "ppt/slides/_rels/slide$number.xml.rels"
        val imageCount = files[relsName]?.decodeToString()
            ?.let { rels -> Regex("Type=\"[^\"]*/image\"").findAll(rels).count() }
            ?: 0
        OfficeSlide(title, bodyParts.joinToString(" "), notes, imageCount)
    }
}

private fun extractShapeTexts(xml: String): List<String> =
    Regex("<p:sp\\b.*?</p:sp>", RegexOption.DOT_MATCHES_ALL).findAll(xml).mapNotNull { shape ->
        val text = Regex("<a:t(?:\\s[^>]*)?>(.*?)</a:t>", RegexOption.DOT_MATCHES_ALL)
            .findAll(shape.value).map { HtmlCodec.decode(it.groupValues[1]) }.joinToString(" ").trim()
        text.takeIf { it.isNotEmpty() }
    }.toList()

internal fun extractXlsx(bytes: ByteArray): List<List<String>> =
    extractXlsxWorkbook(bytes).first.firstOrNull()?.rows?.map { row -> row.map { it.text } }.orEmpty()

internal fun extractXlsxWorkbook(bytes: ByteArray): Pair<List<OfficeSheet>, Boolean> {
    val files = unzip(bytes)
    val shared = files["xl/sharedStrings.xml"]?.decodeToString()?.let { xml ->
        Regex("<si>(.*?)</si>", RegexOption.DOT_MATCHES_ALL).findAll(xml).map { si ->
            Regex("<t(?:\\s[^>]*)?>(.*?)</t>", RegexOption.DOT_MATCHES_ALL).findAll(si.groupValues[1])
                .joinToString("") { HtmlCodec.decode(it.groupValues[1]) }
        }.toList()
    } ?: emptyList()

    val workbook = files["xl/workbook.xml"]?.decodeToString()
    val rels = files["xl/_rels/workbook.xml.rels"]?.decodeToString()
    val relMap = if (rels != null) {
        Regex("<Relationship\\b([^>]*?)/?>").findAll(rels).mapNotNull { match ->
            val attrs = match.groupValues[1]
            val id = attr(attrs, "Id") ?: return@mapNotNull null
            val target = attr(attrs, "Target") ?: return@mapNotNull null
            id to resolveXlTarget(target)
        }.toMap()
    } else {
        emptyMap()
    }
    val sheetEntries = if (workbook != null) {
        Regex("<sheet\\b([^>]*?)/?>").findAll(workbook).mapIndexedNotNull { index, match ->
            val attrs = match.groupValues[1]
            val name = attr(attrs, "name") ?: "Sheet${index + 1}"
            val relId = attr(attrs, "r:id") ?: attr(attrs, "id")
            val path = relMap[relId] ?: "xl/worksheets/sheet${index + 1}.xml"
            path.takeIf { it in files }?.let { name to it }
        }.toList()
    } else {
        emptyList()
    }
    val resolved = sheetEntries.ifEmpty {
        files.keys.filter { it.matches(Regex("xl/worksheets/sheet\\d+\\.xml")) }
            .sortedBy { it.substringAfterLast("sheet").substringBefore('.').toIntOrNull() ?: 0 }
            .mapIndexed { index, path -> "Sheet${index + 1}" to path }
    }
    require(resolved.isNotEmpty()) { "xlsx 缺少工作表" }
    var truncated = false
    val sheets = resolved.map { (name, path) ->
        val parsed = parseWorksheet(files[path]?.decodeToString() ?: error("无法读取工作表"), shared)
        if (parsed.second) truncated = true
        OfficeSheet(name, parsed.first)
    }
    return sheets to truncated
}

private fun parseWorksheet(xml: String, shared: List<String>): Pair<List<List<OfficeCell>>, Boolean> {
    val rows = mutableMapOf<Int, MutableMap<Int, OfficeCell>>()
    var truncated = false
    val cellRegex = Regex("<c\\s+([^>]*?)(?:/>|>(.*?)</c>)", RegexOption.DOT_MATCHES_ALL)
    cellRegex.findAll(xml).forEach { match ->
        val attrs = match.groupValues[1]
        val inner = match.groupValues.getOrNull(2).orEmpty()
        val ref = Regex("r=\"([A-Z]+)(\\d+)\"").find(attrs) ?: return@forEach
        val column = columnIndex(ref.groupValues[1])
        val row = (ref.groupValues[2].toIntOrNull() ?: 1) - 1
        if (row < 0 || column < 0 || row >= MAX_XLSX_ROWS || column >= MAX_XLSX_COLUMNS) {
            truncated = true
            return@forEach
        }
        val type = attr(attrs, "t")
        val formula = Regex("<f(?:\\s[^>]*)?>(.*?)</f>", RegexOption.DOT_MATCHES_ALL).find(inner)
            ?.groupValues?.get(1)?.let { HtmlCodec.decode(it).trim().takeIf(String::isNotEmpty) }
        val raw = Regex("<v>(.*?)</v>", RegexOption.DOT_MATCHES_ALL).find(inner)?.groupValues?.get(1)
        val value = when (type) {
            "s" -> raw?.toIntOrNull()?.let { shared.getOrNull(it) }.orEmpty()
            "inlineStr" -> Regex("<t(?:\\s[^>]*)?>(.*?)</t>", RegexOption.DOT_MATCHES_ALL)
                .findAll(inner).joinToString("") { HtmlCodec.decode(it.groupValues[1]) }
            "b" -> when (raw) {
                "1" -> "TRUE"
                "0" -> "FALSE"
                else -> raw.orEmpty()
            }
            "str", "e", "d" -> raw?.let { HtmlCodec.decode(it) }.orEmpty()
            else -> raw?.let { HtmlCodec.decode(it) }.orEmpty()
        }
        val text = if (value.isEmpty() && formula != null) "=$formula" else value
        if (text.isNotEmpty() || formula != null) {
            rows.getOrPut(row) { mutableMapOf() }[column] = OfficeCell(text, formula)
        }
    }
    val maxRow = rows.keys.maxOrNull() ?: 0
    val table = (0..maxRow).map { row ->
        val cells = rows[row] ?: emptyMap()
        val maxColumn = (cells.keys.maxOrNull() ?: 0).coerceAtMost(MAX_XLSX_COLUMNS - 1)
        (0..maxColumn).map { column -> cells[column] ?: OfficeCell() }
    }
    return table to truncated
}

private fun columnIndex(name: String): Int {
    var value = 0
    for (c in name) value = value * 26 + (c - 'A' + 1)
    return value - 1
}

internal fun buildXlsx(table: List<List<String>>): ByteArray =
    buildXlsxWorkbook(listOf(OfficeSheet("Sheet1", table.map { row -> row.map { OfficeCell(it) } })))

internal fun buildXlsxWorkbook(sheets: List<OfficeSheet>): ByteArray {
    fun escape(text: String) = text
        .replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        .replace("\"", "&quot;")
    val normalizedSheets = sheets.ifEmpty { listOf(OfficeSheet("Sheet1", emptyList())) }
        .mapIndexed { index, sheet -> sheet.name.ifBlank { "Sheet${index + 1}" } to sheet }
        .let { named ->
            val used = mutableSetOf<String>()
            named.mapIndexed { index, (rawName, sheet) ->
                var name = rawName.map { if (it in "[]:*?/\\") '_' else it }.joinToString("").trim().take(31)
                if (name.isEmpty()) name = "Sheet${index + 1}"
                var candidate = name
                var suffix = 2
                while (!used.add(candidate.lowercase())) {
                    val tail = "_$suffix"
                    candidate = name.take((31 - tail.length).coerceAtLeast(1)) + tail
                    suffix++
                }
                candidate to sheet
            }
        }

    fun sheetXml(sheet: OfficeSheet): String = buildString {
        append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>")
        append("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>")
        sheet.rows.forEachIndexed { rowIndex, row ->
            append("<row r=\"").append(rowIndex + 1).append("\">")
            row.forEachIndexed { column, cell ->
                if (cell.text.isEmpty() && cell.formula == null) return@forEachIndexed
                val ref = columnName(column) + (rowIndex + 1)
                if (cell.formula != null) {
                    append("<c r=\"$ref\"")
                    if (cell.text.toDoubleOrNull() == null && cell.text.isNotEmpty()) append(" t=\"str\"")
                    append("><f>").append(escape(cell.formula)).append("</f>")
                    if (cell.text.isNotEmpty() && !cell.text.startsWith("=")) {
                        append("<v>").append(escape(cell.text)).append("</v>")
                    }
                    append("</c>")
                } else if (isStrictNumber(cell.text)) {
                    append("<c r=\"$ref\"><v>").append(cell.text).append("</v></c>")
                } else {
                    append("<c r=\"$ref\" t=\"inlineStr\"><is><t xml:space=\"preserve\">")
                    append(escape(cell.text))
                    append("</t></is></c>")
                }
            }
            append("</row>")
        }
        append("</sheetData></worksheet>")
    }

    val workbook = buildString {
        append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>")
        append("<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" ")
        append("xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>")
        normalizedSheets.forEachIndexed { index, (name, _) ->
            append("<sheet name=\"").append(escape(name)).append("\" sheetId=\"")
                .append(index + 1).append("\" r:id=\"rId").append(index + 1).append("\"/>")
        }
        append("</sheets></workbook>")
    }
    val workbookRels = buildString {
        append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>")
        append("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">")
        normalizedSheets.forEachIndexed { index, _ ->
            append("<Relationship Id=\"rId").append(index + 1)
                .append("\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet")
                .append(index + 1).append(".xml\"/>")
        }
        append("</Relationships>")
    }
    val rootRels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>" +
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">" +
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>" +
        "</Relationships>"
    val contentTypes = buildString {
        append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>")
        append("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">")
        append("<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>")
        append("<Default Extension=\"xml\" ContentType=\"application/xml\"/>")
        append("<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>")
        normalizedSheets.forEachIndexed { index, _ ->
            append("<Override PartName=\"/xl/worksheets/sheet").append(index + 1)
                .append(".xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>")
        }
        append("</Types>")
    }
    val out = ByteArrayOutputStream()
    ZipOutputStream(out).use { zip ->
        fun write(name: String, content: String) {
            zip.putNextEntry(ZipEntry(name))
            zip.write(content.encodeToByteArray())
            zip.closeEntry()
        }
        write("[Content_Types].xml", contentTypes)
        write("_rels/.rels", rootRels)
        write("xl/workbook.xml", workbook)
        write("xl/_rels/workbook.xml.rels", workbookRels)
        normalizedSheets.forEachIndexed { index, (_, sheet) ->
            write("xl/worksheets/sheet${index + 1}.xml", sheetXml(sheet))
        }
    }
    return out.toByteArray()
}

private fun isStrictNumber(text: String): Boolean {
    if (text.isEmpty() || text.length > 64) return false
    if (text != text.trim()) return false
    return Regex("^-?(?:0|[1-9]\\d*)(?:\\.\\d+)?(?:[eE][+-]?\\d+)?$").matches(text)
}
