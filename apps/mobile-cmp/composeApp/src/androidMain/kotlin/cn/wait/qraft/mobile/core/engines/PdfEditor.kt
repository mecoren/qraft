package cn.wait.qraft.mobile.core.engines

import com.tom_roush.pdfbox.pdmodel.PDDocument
import com.tom_roush.pdfbox.pdmodel.PDPage
import com.tom_roush.pdfbox.pdmodel.PDPageContentStream
import com.tom_roush.pdfbox.pdmodel.font.PDType1Font
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDCheckBox
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDComboBox
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDField
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDListBox
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDPushButton
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDRadioButton
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDSignatureField
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDTextField
import java.io.ByteArrayOutputStream

/** 可填写的 PDF 表单域（PDFBox 解析的完整类型/选项）。 */
data class PdfEditableField(
    val name: String,
    val type: String,
    val value: String,
    val readOnly: Boolean,
    val options: List<String> = emptyList(),
    val checked: Boolean = false,
)

/** 叠加批注类型，与桌面端一致的四种。 */
enum class PdfOverlayKind { Text, Note, Highlight, Strike }

/** 单个叠加对象；坐标/尺寸为页内归一化比例 0..1（原点左上，与桌面端同口径）。 */
data class PdfOverlayItem(
    val id: String,
    val kind: PdfOverlayKind,
    val page: Int,
    val x: Float,
    val y: Float,
    val text: String = "",
    val fontSize: Float = 0.02f,
    val width: Float = 0.2f,
    val height: Float = 0.03f,
    val colorHex: String? = null,
)

data class PdfEditResult(
    val bytes: ByteArray,
    val errors: List<String>,
    val updatedFields: Int,
    val drawnOverlays: Int,
)

/**
 * PDF 表单填写与叠加批注写回（Android 侧基于 PDFBox-Android）。
 *
 * 表单域通过 AcroForm API 写值并尝试刷新外观流，遇到 CJK 字体限制时退回
 * `NeedAppearances=true` 交由阅读器排版；批注以 Helvetica 标准字体追加到页面内容流，
 * 支持文本/便签/高亮/删除线，非拉丁文本跳过并逐项记入 errors，不中断整体导出。
 */
object PdfEditor {
    fun formFields(bytes: ByteArray): Result<List<PdfEditableField>> = runCatching {
        cn.wait.qraft.mobile.AndroidRuntime.preparePdf()
        PDDocument.load(bytes).use { doc ->
            if (doc.isEncrypted) error("加密 PDF 暂不支持填写")
            val form = doc.documentCatalog.acroForm ?: return@use emptyList()
            collectFields(form.fieldTree.toList())
        }
    }

    fun apply(
        bytes: ByteArray,
        values: Map<String, String>,
        overlays: List<PdfOverlayItem>,
    ): Result<PdfEditResult> = runCatching {
        cn.wait.qraft.mobile.AndroidRuntime.preparePdf()
        PDDocument.load(bytes).use { doc ->
            if (doc.isEncrypted) error("加密 PDF 暂不支持编辑")
            val errors = mutableListOf<String>()
            var updatedFields = 0

            val form = doc.documentCatalog.acroForm
            if (form != null && values.isNotEmpty()) {
                for (field in collectRawFields(form.fieldTree.toList())) {
                    if (field.isReadOnly) continue
                    val name = field.fullyQualifiedName
                    val value = values[name] ?: continue
                    runCatching {
                        when (field) {
                            is PDCheckBox -> if (value == "true" || value.equals("on", true) || value == "Yes") {
                                field.check()
                            } else {
                                field.unCheck()
                            }
                            is PDRadioButton -> field.setValue(value)
                            is PDComboBox -> field.setValue(value)
                            is PDListBox -> field.setValue(listOf(value))
                            is PDTextField -> field.setValue(value)
                            else -> return@runCatching
                        }
                        updatedFields++
                    }.onFailure { errors += "$name: ${it.message ?: "写入失败"}" }
                }
                if (updatedFields > 0) {
                    form.needAppearances = true
                    runCatching { form.refreshAppearances() }
                        .onFailure { form.needAppearances = true }
                }
            }

            val drawn = drawOverlays(doc, overlays, errors)
            val out = ByteArrayOutputStream()
            doc.save(out)
            PdfEditResult(out.toByteArray(), errors, updatedFields, drawn)
        }
    }

    private fun collectFields(fields: List<PDField>): List<PdfEditableField> =
        collectRawFields(fields).mapNotNull { field ->
            when (field) {
                is PDTextField -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "Text",
                    value = field.value.orEmpty(),
                    readOnly = field.isReadOnly,
                )
                is PDCheckBox -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "CheckBox",
                    value = if (field.isChecked) "Yes" else "Off",
                    readOnly = field.isReadOnly,
                    checked = field.isChecked,
                )
                is PDRadioButton -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "Radio",
                    value = field.valueAsString.orEmpty(),
                    readOnly = field.isReadOnly,
                    options = runCatching { field.onValues.toList() }.getOrDefault(emptyList()),
                )
                is PDComboBox -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "Dropdown",
                    value = field.valueAsString.orEmpty(),
                    readOnly = field.isReadOnly,
                    options = runCatching { field.options }.getOrDefault(emptyList()),
                )
                is PDListBox -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "OptionList",
                    value = field.valueAsString.orEmpty(),
                    readOnly = field.isReadOnly,
                    options = runCatching { field.options }.getOrDefault(emptyList()),
                )
                is PDPushButton -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "Button",
                    value = "",
                    readOnly = field.isReadOnly,
                )
                is PDSignatureField -> PdfEditableField(
                    name = field.fullyQualifiedName,
                    type = "Signature",
                    value = "",
                    readOnly = true,
                )
                else -> null
            }
        }

    private fun collectRawFields(fields: List<PDField>): List<PDField> =
        fields.filter { it !is com.tom_roush.pdfbox.pdmodel.interactive.form.PDNonTerminalField }

    private fun drawOverlays(
        doc: PDDocument,
        overlays: List<PdfOverlayItem>,
        errors: MutableList<String>,
    ): Int {
        if (overlays.isEmpty()) return 0
        val pages = doc.pages
        val font = PDType1Font.HELVETICA
        var drawn = 0
        overlays.groupBy { it.page }.toSortedMap().forEach { (pageNumber, items) ->
            val page = if (pageNumber in 1..pages.count) pages.get(pageNumber - 1) else null
            if (page == null) {
                errors += "page $pageNumber: 不存在"
                return@forEach
            }
            val box = page.mediaBox
            val pageW = box.width
            val pageH = box.height
            PDPageContentStream(
                doc,
                page,
                PDPageContentStream.AppendMode.APPEND,
                true,
                true,
            ).use { stream ->
                for (item in items) {
                    runCatching {
                        drawItem(stream, font, item, pageW, pageH)
                        drawn++
                    }.onFailure {
                        errors += "${item.kind.name.lowercase()}#${item.id}: ${it.message ?: "绘制失败"}"
                    }
                }
            }
        }
        return drawn
    }

    private fun drawItem(
        stream: PDPageContentStream,
        font: PDType1Font,
        item: PdfOverlayItem,
        pageW: Float,
        pageH: Float,
    ) {
        val (r, g, b) = parseColor(item.colorHex, defaultColor(item.kind))
        val x = item.x * pageW
        when (item.kind) {
            PdfOverlayKind.Text, PdfOverlayKind.Note -> {
                val fontSize = (item.fontSize.coerceIn(0.005f, 0.2f)) * pageW
                val text = if (item.kind == PdfOverlayKind.Note) "Note: ${item.text}" else item.text
                require(text.isNotBlank()) { "文本为空" }
                // 标准 Helvetica 仅覆盖 WinAnsi；不可编码字符在此快速失败。
                font.getStringWidth(text)
                val baselineFromTop = item.y * pageH + fontSize * 0.8f
                stream.beginText()
                stream.setFont(font, fontSize)
                stream.setNonStrokingColor(r, g, b)
                stream.newLineAtOffset(x, pageH - baselineFromTop)
                stream.showText(text)
                stream.endText()
            }
            PdfOverlayKind.Highlight -> {
                val w = (item.width.coerceIn(0.01f, 1f)) * pageW
                val h = (item.height.coerceIn(0.005f, 1f)) * pageH
                stream.setNonStrokingColor(r, g, b)
                stream.addRect(x, pageH - item.y * pageH - h, w, h)
                stream.fill()
            }
            PdfOverlayKind.Strike -> {
                val w = (item.width.coerceIn(0.01f, 1f)) * pageW
                val h = (item.height.coerceIn(0.005f, 1f)) * pageH
                val lineWidth = maxOf(h * 0.08f, 1.2f)
                stream.setStrokingColor(r, g, b)
                stream.setLineWidth(lineWidth)
                val y = pageH - item.y * pageH - h / 2f
                stream.moveTo(x, y)
                stream.lineTo(x + w, y)
                stream.stroke()
            }
        }
    }

    private fun defaultColor(kind: PdfOverlayKind): String = when (kind) {
        PdfOverlayKind.Text -> "#1f2937"
        PdfOverlayKind.Note -> "#f59e0b"
        PdfOverlayKind.Highlight -> "#fff176"
        PdfOverlayKind.Strike -> "#ef4444"
    }

    private fun parseColor(hex: String?, fallback: String): Triple<Float, Float, Float> {
        val cleaned = (hex ?: fallback).trim().removePrefix("#")
        if (!cleaned.matches(Regex("[0-9a-fA-F]{6}"))) return parseColor(fallback, "#000000")
        val value = cleaned.toInt(16)
        return Triple(
            ((value shr 16) and 0xFF) / 255f,
            ((value shr 8) and 0xFF) / 255f,
            (value and 0xFF) / 255f,
        )
    }
}
