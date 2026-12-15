package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import top.yukonga.miuix.kmp.basic.Button
import top.yukonga.miuix.kmp.basic.ButtonDefaults
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.theme.MiuixTheme
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

private data class OfficeDocument(
    val kind: String,
    val title: String,
    val text: String = "",
    val slides: List<Pair<String, String>> = emptyList(),
    var table: List<List<String>> = emptyList(),
)

@Composable
fun OfficeToolScreenImpl(strings: Strings) {
    var document by remember { mutableStateOf<OfficeDocument?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var editing by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var editValue by remember { mutableStateOf("") }
    var saved by remember { mutableStateOf<String?>(null) }
    val open = rememberOpenFile { file ->
        if (file == null) return@rememberOpenFile
        val extension = file.name.substringAfterLast('.', "").lowercase()
        runCatching {
            when (extension) {
                "docx" -> OfficeDocument("docx", file.name, text = extractDocx(file.bytes))
                "pptx" -> OfficeDocument("pptx", file.name, slides = extractPptx(file.bytes))
                "xlsx" -> OfficeDocument("xlsx", file.name, table = extractXlsx(file.bytes))
                "doc", "xls", "ppt" -> error(
                    strings.t(
                        "旧版二进制格式暂不支持，请先用 WPS / Office 另存为 ${extension}x。",
                        "Legacy binary format is not supported; save as ${extension}x first.",
                    ),
                )
                else -> error(strings.t("请选择 docx / xlsx / pptx 文件", "Pick a docx / xlsx / pptx file"))
            }
        }.onSuccess { document = it; error = null; saved = null }
            .onFailure { error = it.message }
    }
    val saver = rememberSaveFile { ok ->
        saved = if (ok) strings.t("已导出", "Exported") else strings.t("已取消", "Cancelled")
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("打开 Office 文件", "Open Office file"), { open() })
        }
        Spacer(Modifier.height(8.dp))
        val doc = document
        if (doc != null) {
            when (doc.kind) {
                "xlsx" -> XlsxTable(doc, onEdit = { row, column, value ->
                    editing = row to column
                    editValue = value
                })
                "pptx" -> Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                    doc.slides.forEachIndexed { index, (title, text) ->
                        QraftCard(Modifier.fillMaxWidth().padding(bottom = 10.dp)) {
                            Text("${index + 1}. ${title.ifEmpty { "Slide" }}", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            Text(text.ifEmpty { "—" }, fontSize = 12.sp, lineHeight = 18.sp, modifier = Modifier.padding(top = 6.dp))
                        }
                    }
                }
                else -> QraftCard(Modifier.fillMaxSize().padding(bottom = 10.dp)) {
                    Text(doc.text.ifEmpty { "—" }, fontSize = 13.sp, lineHeight = 21.sp)
                }
            }
            Row(
                Modifier.fillMaxWidth().padding(vertical = 6.dp),
                horizontalArrangement = Arrangement.Center,
            ) {
                if (doc.kind == "xlsx") {
                    PrimaryButton(strings.t("导出 XLSX", "Export XLSX"), {
                        val bytes = buildXlsx(doc.table)
                        saver.save(doc.title.substringBeforeLast('.') + "-qraft.xlsx", XLSX_MIME, bytes)
                    })
                }
            }
            Text(
                doc.title + " · " + when (doc.kind) {
                    "xlsx" -> "${doc.table.size} 行 × ${doc.table.maxOfOrNull { it.size } ?: 0} 列"
                    "pptx" -> "${doc.slides.size} 页"
                    else -> "${doc.text.length} 字符"
                },
                fontSize = 11.sp,
                color = MiuixTheme.colorScheme.onBackgroundVariant,
            )
            saved?.let { Text(it, fontSize = 11.sp, color = MiuixTheme.colorScheme.primary) }
        } else {
            InfoCard(
                strings.t(
                    "docx 提取正文、pptx 提取每页文字、xlsx 表格可点选单元格编辑并导出新文件；旧版 doc/xls/ppt 会提示转换。",
                    "docx extracts text, pptx extracts per-slide text, xlsx cells can be tapped, edited and exported; legacy doc/xls/ppt shows a conversion hint.",
                ),
            )
        }
        error?.let { ErrorCard(it) }
    }

    editing?.let { (row, column) ->
        Dialog(onDismissRequest = { editing = null }) {
            QraftCard(Modifier.fillMaxWidth()) {
                Text(
                    "${strings.t("编辑单元格", "Edit cell")} ${columnName(column)}${row + 1}",
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                )
                TextField(
                    value = editValue,
                    onValueChange = { editValue = it },
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                    singleLine = true,
                    insideMargin = androidx.compose.ui.unit.DpSize(12.dp, 8.dp),
                    cornerRadius = 12.dp,
                )
                Row(
                    Modifier.fillMaxWidth().padding(top = 10.dp),
                    horizontalArrangement = Arrangement.End,
                ) {
                    Button(
                        onClick = { editing = null },
                        colors = ButtonDefaults.buttonColors(),
                        insideMargin = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                    ) { Text(strings.t("取消", "Cancel"), fontSize = 12.sp) }
                    Spacer(Modifier.width(8.dp))
                    Button(
                        onClick = {
                            document?.let { doc ->
                                val rows = doc.table.map { it.toMutableList() }.toMutableList()
                                while (rows.size <= row) rows.add(mutableListOf())
                                val cells = rows[row]
                                while (cells.size <= column) cells.add("")
                                cells[column] = editValue
                                document = doc.copy(table = rows)
                            }
                            editing = null
                        },
                        colors = ButtonDefaults.buttonColorsPrimary(),
                        insideMargin = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                    ) { Text(strings.t("保存", "Save"), fontSize = 12.sp) }
                }
            }
        }
    }
}

@Composable
private fun XlsxTable(document: OfficeDocument, onEdit: (Int, Int, String) -> Unit) {
    val table = document.table
    val columns = (table.maxOfOrNull { it.size } ?: 0).coerceAtMost(30)
    val horizontal = rememberScrollState()
    Column(
        modifier = Modifier.fillMaxSize().clip(RoundedCornerShape(12.dp)).background(MiuixTheme.colorScheme.surface),
    ) {
        Row(Modifier.horizontalScroll(horizontal)) {
            Box(Modifier.width(40.dp).padding(6.dp)) { Text("#", fontSize = 10.sp) }
            repeat(columns) { column ->
                Box(Modifier.width(110.dp).padding(6.dp)) {
                    Text(columnName(column), fontSize = 10.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
                }
            }
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            table.take(200).forEachIndexed { rowIndex, row ->
                Row(Modifier.horizontalScroll(horizontal)) {
                    Box(Modifier.width(40.dp).padding(6.dp)) {
                        Text("${rowIndex + 1}", fontSize = 10.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
                    }
                    repeat(columns) { column ->
                        val value = row.getOrNull(column).orEmpty()
                        Box(
                            Modifier
                                .width(110.dp)
                                .heightIn(min = 32.dp)
                                .padding(2.dp)
                                .clip(RoundedCornerShape(6.dp))
                                .background(MiuixTheme.colorScheme.surfaceVariant)
                                .clickable { onEdit(rowIndex, column, value) }
                                .padding(horizontal = 6.dp, vertical = 6.dp),
                        ) {
                            Text(
                                value,
                                fontSize = 11.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                fontFamily = FontFamily.Default,
                            )
                        }
                    }
                }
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

private fun unzip(bytes: ByteArray): Map<String, ByteArray> {
    val result = mutableMapOf<String, ByteArray>()
    ZipInputStream(ByteArrayInputStream(bytes)).use { zip ->
        var entry: ZipEntry? = zip.nextEntry
        while (entry != null) {
            if (!entry.isDirectory) result[entry.name] = zip.readBytes()
            entry = zip.nextEntry
        }
    }
    return result
}

private fun extractDocx(bytes: ByteArray): String {
    val xml = unzip(bytes)["word/document.xml"]?.decodeToString() ?: error("docx 缺少 document.xml")
    val paragraphs = Regex("<w:p[ >].*?</w:p>", RegexOption.DOT_MATCHES_ALL).findAll(xml)
    return paragraphs.mapNotNull { paragraph ->
        val texts = Regex("<w:t[^>]*>(.*?)</w:t>", RegexOption.DOT_MATCHES_ALL)
            .findAll(paragraph.value).map { HtmlCodec.decode(it.groupValues[1]) }.toList()
        texts.joinToString("").ifBlank { null }
    }.joinToString("\n")
}

private fun extractPptx(bytes: ByteArray): List<Pair<String, String>> {
    val files = unzip(bytes)
    return files.keys.filter { it.matches(Regex("ppt/slides/slide\\d+\\.xml")) }
        .sortedBy { it.substringAfterLast("slide").substringBefore('.').toIntOrNull() ?: 0 }
        .mapIndexed { index, name ->
            val xml = files[name]?.decodeToString().orEmpty()
            val texts = Regex("<a:t[^>]*>(.*?)</a:t>", RegexOption.DOT_MATCHES_ALL)
                .findAll(xml).map { HtmlCodec.decode(it.groupValues[1]) }.toList()
            "Slide ${index + 1}" to texts.joinToString(" ")
        }
}

internal fun extractXlsx(bytes: ByteArray): List<List<String>> {
    val files = unzip(bytes)
    val shared = files["xl/sharedStrings.xml"]?.decodeToString()?.let { xml ->
        Regex("<si>(.*?)</si>", RegexOption.DOT_MATCHES_ALL).findAll(xml).map { si ->
            Regex("<t[^>]*>(.*?)</t>", RegexOption.DOT_MATCHES_ALL).findAll(si.groupValues[1])
                .joinToString("") { HtmlCodec.decode(it.groupValues[1]) }
        }.toList()
    } ?: emptyList()
    val sheetName = files.keys.filter { it.startsWith("xl/worksheets/sheet") && it.endsWith(".xml") }.minOrNull()
        ?: error("xlsx 缺少工作表")
    val xml = files[sheetName]?.decodeToString() ?: error("无法读取工作表")
    val rows = mutableMapOf<Int, MutableMap<Int, String>>()
    Regex("<c\\s+([^>]*?)(?:/>|>(.*?)</c>)", RegexOption.DOT_MATCHES_ALL).findAll(xml).forEach { match ->
        val attrs = match.groupValues[1]
        val inner = match.groupValues.getOrNull(2).orEmpty()
        val ref = Regex("r=\"([A-Z]+)(\\d+)\"").find(attrs) ?: return@forEach
        val column = columnIndex(ref.groupValues[1])
        val row = (ref.groupValues[2].toIntOrNull() ?: 1) - 1
        val type = Regex("t=\"([^\"]+)\"").find(attrs)?.groupValues?.get(1)
        val raw = Regex("<v>(.*?)</v>", RegexOption.DOT_MATCHES_ALL).find(inner)?.groupValues?.get(1)
        val value = when (type) {
            "s" -> raw?.toIntOrNull()?.let { shared.getOrNull(it) }.orEmpty()
            "inlineStr" -> Regex("<t[^>]*>(.*?)</t>", RegexOption.DOT_MATCHES_ALL)
                .findAll(inner).joinToString("") { HtmlCodec.decode(it.groupValues[1]) }
            "b" -> if (raw == "1") "TRUE" else "FALSE"
            else -> raw?.let { HtmlCodec.decode(it) }.orEmpty()
        }
        if (value.isNotEmpty()) rows.getOrPut(row) { mutableMapOf() }[column] = value
    }
    val maxRow = (rows.keys.maxOrNull() ?: 0).coerceAtMost(500)
    return (0..maxRow).map { row ->
        val cells = rows[row] ?: emptyMap()
        val maxColumn = (cells.keys.maxOrNull() ?: 0).coerceAtMost(40)
        (0..maxColumn).map { cells[it].orEmpty() }
    }
}

private fun columnIndex(name: String): Int {
    var value = 0
    for (c in name) value = value * 26 + (c - 'A' + 1)
    return value - 1
}

internal fun buildXlsx(table: List<List<String>>): ByteArray {
    fun escape(text: String) = text
        .replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        .replace("\"", "&quot;")

    val sheet = buildString {
        append("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>")
        append("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>")
        table.forEachIndexed { rowIndex, row ->
            append("<row r=\"").append(rowIndex + 1).append("\">")
            row.forEachIndexed { column, value ->
                if (value.isEmpty()) return@forEachIndexed
                val ref = columnName(column) + (rowIndex + 1)
                if (value.toDoubleOrNull() != null) {
                    append("<c r=\"$ref\"><v>$value</v></c>")
                } else {
                    append("<c r=\"$ref\" t=\"inlineStr\"><is><t xml:space=\"preserve\">")
                    append(escape(value))
                    append("</t></is></c>")
                }
            }
            append("</row>")
        }
        append("</sheetData></worksheet>")
    }
    val workbook = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>" +
        "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" " +
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">" +
        "<sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"
    val workbookRels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>" +
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">" +
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>" +
        "</Relationships>"
    val rootRels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>" +
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">" +
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>" +
        "</Relationships>"
    val contentTypes = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>" +
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">" +
        "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>" +
        "<Default Extension=\"xml\" ContentType=\"application/xml\"/>" +
        "<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>" +
        "<Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>" +
        "</Types>"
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
        write("xl/worksheets/sheet1.xml", sheet)
    }
    return out.toByteArray()
}
