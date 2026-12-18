package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.ui.tools.OfficeCell
import cn.wait.qraft.mobile.ui.tools.OfficeSheet
import cn.wait.qraft.mobile.ui.tools.buildXlsxWorkbook
import cn.wait.qraft.mobile.ui.tools.extractDocx
import cn.wait.qraft.mobile.ui.tools.extractPptx
import cn.wait.qraft.mobile.ui.tools.extractXlsxWorkbook
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

class OfficeFormatsTest {
    @Test
    fun multiSheetWorkbookRoundTripPreservesNamesFormulasAndStrings() {
        val sheets = listOf(
            OfficeSheet(
                "Data",
                listOf(
                    listOf(OfficeCell("name"), OfficeCell("value"), OfficeCell("double")),
                    listOf(OfficeCell("Qraft"), OfficeCell("42"), OfficeCell("84", "B2*2")),
                ),
            ),
            OfficeSheet(
                "Second",
                listOf(
                    listOf(OfficeCell("0123"), OfficeCell("NaN"), OfficeCell("1.5")),
                ),
            ),
        )
        val bytes = buildXlsxWorkbook(sheets)
        val (parsed, truncated) = extractXlsxWorkbook(bytes)
        assertFalse(truncated)
        assertEquals(listOf("Data", "Second"), parsed.map { it.name })
        assertEquals("Qraft", parsed[0].rows[1][0].text)
        assertEquals("84", parsed[0].rows[1][2].text)
        assertEquals("B2*2", parsed[0].rows[1][2].formula)
        assertEquals("0123", parsed[1].rows[0][0].text)
        assertEquals("NaN", parsed[1].rows[0][1].text)
        assertEquals("1.5", parsed[1].rows[0][2].text)

        val xml = readZipEntry(bytes, "xl/worksheets/sheet2.xml")
        assertTrue(xml.contains("t=\"inlineStr\""))
        assertTrue(xml.contains("0123"))
        assertFalse(xml.contains("<v>0123</v>"))
    }

    @Test
    fun docxExtractsParagraphsTablesAndTabs() {
        val document = """
            <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
            <w:p><w:r><w:t>Title</w:t></w:r></w:p>
            <w:tbl>
              <w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr>
              <w:tr><w:tc><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2 &amp; 3</w:t></w:r></w:p></w:tc></w:tr>
            </w:tbl>
            <w:p><w:r><w:t>Hello</w:t><w:tab/><w:t>World</w:t></w:r></w:p>
            </w:body></w:document>
        """.trimIndent()
        val bytes = zipOf("word/document.xml" to document)
        val text = extractDocx(bytes)
        val lines = text.lines()
        assertEquals("Title", lines[0])
        assertEquals("| A | B |", lines[1])
        assertEquals("| --- | --- |", lines[2])
        assertEquals("| 1 | 2 & 3 |", lines[3])
        assertEquals("Hello\tWorld", lines[4])
    }

    @Test
    fun pptxExtractsTitleBodyNotesAndImageCount() {
        val slide = """
            <p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
              <p:cSld><p:spTree>
                <p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Quarterly Review</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:nvPr/></p:nvSpPr><p:txBody><a:p><a:r><a:t>Revenue up 20%</a:t></a:r></a:p></p:txBody></p:sp>
              </p:spTree></p:cSld>
            </p:sld>
        """.trimIndent()
        val notes = """
            <p:notes xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
              <p:cSld><p:spTree>
                <p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Mention margin</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>1</a:t></a:r></a:p></p:txBody></p:sp>
              </p:spTree></p:cSld>
            </p:notes>
        """.trimIndent()
        val rels = """
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/image1.png"/>
              <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide1.xml"/>
            </Relationships>
        """.trimIndent()
        val bytes = zipOf(
            "ppt/slides/slide1.xml" to slide,
            "ppt/notesSlides/notesSlide1.xml" to notes,
            "ppt/slides/_rels/slide1.xml.rels" to rels,
        )
        val slides = extractPptx(bytes)
        assertEquals(1, slides.size)
        assertEquals("Quarterly Review", slides[0].title)
        assertEquals("Revenue up 20%", slides[0].body)
        assertEquals("Mention margin", slides[0].notes)
        assertEquals(1, slides[0].imageCount)
    }

    @Test
    fun oversizedWorksheetIsFlaggedAsTruncated() {
        val sheet = """
            <worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>
              <row r="2001"><c r="A2001" t="inlineStr"><is><t>late</t></is></c></row>
            </sheetData></worksheet>
        """.trimIndent()
        val bytes = zipOf("xl/worksheets/sheet1.xml" to sheet)
        val (sheets, truncated) = extractXlsxWorkbook(bytes)
        assertTrue(truncated)
        assertEquals(1, sheets.size)
    }

    private fun zipOf(vararg entries: Pair<String, String>): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            entries.forEach { (name, content) ->
                zip.putNextEntry(ZipEntry(name))
                zip.write(content.encodeToByteArray())
                zip.closeEntry()
            }
        }
        return out.toByteArray()
    }

    private fun readZipEntry(bytes: ByteArray, name: String): String {
        ZipInputStream(ByteArrayInputStream(bytes)).use { zip ->
            var entry = zip.nextEntry
            while (entry != null) {
                if (entry.name == name) return zip.readBytes().decodeToString()
                entry = zip.nextEntry
            }
        }
        error("entry not found: $name")
    }
}
