package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.DocxBlock
import cn.wait.qraft.mobile.core.engines.DocxEditor
import cn.wait.qraft.mobile.core.engines.DocxPageItem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

class DocxEditorTest {
    @Test
    fun parsesParagraphsTablesPageBreaksAndIndices() {
        val blocks = DocxEditor.blocks(docxWith(structuredXml()))
        assertEquals(5, blocks.size)
        val heading = blocks[0] as DocxBlock.Paragraph
        assertEquals(0, heading.index)
        assertEquals("标题", heading.text)
        assertEquals(1, heading.heading)

        val body = blocks[1] as DocxBlock.Paragraph
        assertEquals(1, body.index)
        assertEquals("Hello world", body.text)

        val table = blocks[2] as DocxBlock.Table
        assertEquals(listOf(listOf("Cell A", "Cell B")), table.rows)

        val after = blocks[3] as DocxBlock.Paragraph
        assertEquals(4, after.index)
        assertEquals("After", after.text)

        assertEquals(DocxBlock.PageBreak, blocks[4])
        assertTrue(DocxEditor.plainText(blocks).contains("| Cell A | Cell B |"))
    }

    @Test
    fun rewriteXmlPreservesParagraphAndRunProperties() {
        val xml = structuredXml()
        val rewritten = DocxEditor.rewriteXml(xml, mapOf(1 to "Hi & <there>"))
        val blocks = DocxEditor.blocks(docxWith(rewritten))
        assertEquals("Hi & <there>", (blocks[1] as DocxBlock.Paragraph).text)
        assertTrue(rewritten.contains("<w:pStyle w:val=\"Heading1\"/>"))
        assertTrue(rewritten.contains("<w:rPr><w:b/></w:rPr>"))
        assertTrue(rewritten.contains("Hi &amp; &lt;there&gt;"))
        // 未编辑段落保持原样
        assertEquals("After", (blocks[3] as DocxBlock.Paragraph).text)
    }

    @Test
    fun rewriteDocxRoundTripsEditsAcrossParagraphs() {
        val source = docxWith(structuredXml())
        val result = DocxEditor.rewrite(
            source,
            mapOf(0 to "新标题", 1 to "Updated body", 4 to "After edited"),
        )
        val blocks = DocxEditor.blocks(result)
        assertEquals("新标题", (blocks[0] as DocxBlock.Paragraph).text)
        assertEquals("Updated body", (blocks[1] as DocxBlock.Paragraph).text)
        assertEquals("After edited", (blocks[3] as DocxBlock.Paragraph).text)
        assertEquals(DocxBlock.PageBreak, blocks[4])
        // 其他 zip 条目保留
        assertTrue(zipNames(result).contains("[Content_Types].xml"))
    }

    @Test
    fun selfClosingParagraphDoesNotShiftIndices() {
        val xml = """
            <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
              <w:body>
                <w:p/>
                <w:p><w:r><w:t>Second</w:t></w:r></w:p>
              </w:body>
            </w:document>
        """.trimIndent()
        val blocks = DocxEditor.blocks(docxWith(xml))
        assertEquals(1, blocks.size)
        assertEquals(0, (blocks[0] as DocxBlock.Paragraph).index)
        val rewritten = DocxEditor.rewriteXml(xml, mapOf(0 to "Changed"))
        assertTrue(rewritten.contains("Changed"))
        assertTrue(rewritten.contains("<w:p/>"))
    }

    @Test
    fun paginateHonorsExplicitBreaksAndLongParagraphs() {
        val longText = "长段落内容".repeat(500)
        val blocks = listOf(
            DocxBlock.Paragraph(0, "第一页"),
            DocxBlock.PageBreak,
            DocxBlock.Paragraph(1, longText),
        )
        val pages = DocxEditor.paginate(blocks)
        assertTrue(pages.size >= 3)
        assertEquals("第一页", (pages[0].items.single() as DocxPageItem.ParagraphItem).text)
        val longItems = pages.drop(1).flatMap { page -> page.items.map { it as DocxPageItem.ParagraphItem } }
        assertTrue(longItems.size >= 2)
        assertTrue(longItems.all { it.paragraphIndex == 1 })
        assertTrue(longItems.joinToString("") { it.text } == longText)
        assertTrue(pages.all { page -> page.items.sumOf { it.lineCount } <= 30 })
        // 编辑覆盖层生效
        val editedPages = DocxEditor.paginate(blocks, mapOf(0 to "修改后"))
        assertEquals("修改后", (editedPages[0].items.single() as DocxPageItem.ParagraphItem).text)
    }

    @Test
    fun malformedZipAndMissingDocumentXmlFail() {
        assertTrue(runCatching { DocxEditor.blocks(ByteArray(4)) }.isFailure)
        val emptyZip = ByteArrayOutputStream().also { out ->
            ZipOutputStream(out).use { zip ->
                zip.putNextEntry(ZipEntry("word/other.xml"))
                zip.write("<x/>".encodeToByteArray())
                zip.closeEntry()
            }
        }.toByteArray()
        assertTrue(runCatching { DocxEditor.blocks(emptyZip) }.isFailure)
    }

    private fun structuredXml(): String = """
        <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
          <w:body>
            <w:p>
              <w:pPr><w:pStyle w:val="Heading1"/></w:pPr>
              <w:r><w:rPr><w:b/></w:rPr><w:t>标题</w:t></w:r>
            </w:p>
            <w:p>
              <w:pPr><w:jc w:val="left"/></w:pPr>
              <w:r><w:rPr><w:b/></w:rPr><w:t>Hello</w:t></w:r>
              <w:r><w:t xml:space="preserve"> world</w:t></w:r>
            </w:p>
            <w:tbl>
              <w:tr>
                <w:tc><w:p><w:r><w:t>Cell A</w:t></w:r></w:p></w:tc>
                <w:tc><w:p><w:r><w:t>Cell B</w:t></w:r></w:p></w:tc>
              </w:tr>
            </w:tbl>
            <w:p><w:r><w:t>After</w:t></w:r></w:p>
            <w:p><w:r><w:br w:type="page"/></w:r></w:p>
          </w:body>
        </w:document>
    """.trimIndent()

    private fun docxWith(xml: String): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            entry(zip, "[Content_Types].xml", "<Types/>")
            entry(zip, "word/document.xml", xml)
        }
        return out.toByteArray()
    }

    private fun entry(zip: ZipOutputStream, name: String, content: String) {
        zip.putNextEntry(ZipEntry(name))
        zip.write(content.encodeToByteArray())
        zip.closeEntry()
    }

    private fun zipNames(bytes: ByteArray): Set<String> {
        val names = mutableSetOf<String>()
        ZipInputStream(ByteArrayInputStream(bytes)).use { zip ->
            var entry = zip.nextEntry
            while (entry != null) {
                names.add(entry.name)
                entry = zip.nextEntry
            }
        }
        return names
    }
}
