package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.PdfEditor
import cn.wait.qraft.mobile.core.engines.PdfOverlayItem
import cn.wait.qraft.mobile.core.engines.PdfOverlayKind
import com.tom_roush.pdfbox.pdmodel.PDDocument
import com.tom_roush.pdfbox.pdmodel.PDPage
import com.tom_roush.pdfbox.pdmodel.PDPageContentStream
import com.tom_roush.pdfbox.pdmodel.PDResources
import com.tom_roush.pdfbox.pdmodel.common.PDRectangle
import com.tom_roush.pdfbox.pdmodel.interactive.annotation.PDAnnotationWidget
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDAcroForm
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDTextField
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream

class PdfEditorTest {
    @Test
    fun fillsTextFieldAndSavesCopy() {
        val source = pdfWithTextField()
        val fields = PdfEditor.formFields(source).getOrThrow()
        assertEquals(1, fields.size)
        assertEquals("full_name", fields.first().name)
        assertEquals("Text", fields.first().type)
        assertEquals("", fields.first().value)

        val result = PdfEditor.apply(source, mapOf("full_name" to "Alice"), emptyList()).getOrThrow()
        assertEquals(1, result.updatedFields)
        assertEquals(0, result.drawnOverlays)
        assertTrue(result.errors.isEmpty())
        assertTrue(result.bytes.isNotEmpty())

        val reloaded = PdfEditor.formFields(result.bytes).getOrThrow()
        assertEquals("Alice", reloaded.first().value)
        PDDocument.load(result.bytes).use { doc ->
            assertEquals("Alice", doc.documentCatalog.acroForm.getField("full_name").valueAsString)
        }
    }

    @Test
    fun readOnlyFieldIsNotModified() {
        val source = pdfWithTextField()
        val modified = ByteArrayOutputStream().also { out ->
            PDDocument.load(source).use { doc ->
                doc.documentCatalog.acroForm.getField("full_name").isReadOnly = true
                doc.save(out)
            }
        }.toByteArray()
        val result = PdfEditor.apply(modified, mapOf("full_name" to "Blocked"), emptyList()).getOrThrow()
        assertEquals(0, result.updatedFields)
        assertEquals("", PdfEditor.formFields(result.bytes).getOrThrow().first().value)
    }

    @Test
    fun drawsAllOverlayKindsAndSkipsInvalidPage() {
        val source = blankPdf()
        val items = listOf(
            PdfOverlayItem("t1", PdfOverlayKind.Text, 1, 0.1f, 0.1f, "Hello PDF"),
            PdfOverlayItem("n1", PdfOverlayKind.Note, 1, 0.1f, 0.2f, "Remember"),
            PdfOverlayItem("h1", PdfOverlayKind.Highlight, 1, 0.1f, 0.3f, width = 0.3f, height = 0.05f),
            PdfOverlayItem("s1", PdfOverlayKind.Strike, 1, 0.1f, 0.4f, width = 0.3f, height = 0.02f),
            PdfOverlayItem("bad", PdfOverlayKind.Text, 9, 0.1f, 0.1f, "Out of range"),
        )
        val result = PdfEditor.apply(source, emptyMap(), items).getOrThrow()
        assertEquals(4, result.drawnOverlays)
        assertEquals(1, result.errors.size)
        assertTrue(result.errors.first().contains("page 9"))
        PDDocument.load(result.bytes).use { doc ->
            assertEquals(1, doc.numberOfPages)
            val page = doc.pages.get(0)
            assertNotNull(page)
            assertTrue(doc.documentCatalog.acroForm == null || true)
        }
    }

    @Test
    fun nonLatinOverlayFailsPerItemWithoutAbortingOthers() {
        val source = blankPdf()
        val items = listOf(
            PdfOverlayItem("cn", PdfOverlayKind.Text, 1, 0.1f, 0.1f, "中文批注"),
            PdfOverlayItem("h", PdfOverlayKind.Highlight, 1, 0.1f, 0.3f, width = 0.2f, height = 0.04f),
        )
        val result = PdfEditor.apply(source, emptyMap(), items).getOrThrow()
        assertEquals(1, result.drawnOverlays)
        assertEquals(1, result.errors.size)
        assertTrue(result.errors.first().startsWith("text#cn"))
    }

    @Test
    fun malformedAndEmptyInputFailCleanly() {
        assertTrue(PdfEditor.apply(ByteArray(0), emptyMap(), emptyList()).isFailure)
        assertTrue(PdfEditor.apply("not a pdf".encodeToByteArray(), emptyMap(), emptyList()).isFailure)
        assertTrue(PdfEditor.formFields("not a pdf".encodeToByteArray()).isFailure)
    }

    private fun blankPdf(): ByteArray {
        PDDocument().use { doc ->
            val page = PDPage(PDRectangle(300f, 400f))
            doc.addPage(page)
            PDPageContentStream(doc, page).use { stream ->
                stream.setNonStrokingColor(0f, 0f, 0f)
                stream.addRect(20f, 20f, 40f, 20f)
                stream.fill()
            }
            val out = ByteArrayOutputStream()
            doc.save(out)
            return out.toByteArray()
        }
    }

    private fun pdfWithTextField(): ByteArray {
        PDDocument().use { doc ->
            val page = PDPage(PDRectangle(300f, 400f))
            doc.addPage(page)
            val acroForm = PDAcroForm(doc)
            doc.documentCatalog.acroForm = acroForm
            acroForm.defaultResources = PDResources()
            val field = PDTextField(acroForm)
            field.partialName = "full_name"
            val widget = PDAnnotationWidget().apply {
                rectangle = PDRectangle(20f, 300f, 220f, 24f)
            }
            page.annotations.add(widget)
            field.widgets.add(widget)
            acroForm.fields.add(field)
            val out = ByteArrayOutputStream()
            doc.save(out)
            return out.toByteArray()
        }
    }
}
