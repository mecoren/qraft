package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.FolderFileInspector
import cn.wait.qraft.mobile.core.engines.decodeTextBestEffort
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FolderInspectTest {
    @Test
    fun pureTextFileReportsMetricsEncodingAndSha256() {
        val bytes = "hello world\n".encodeToByteArray()
        val report = FolderFileInspector.inspect("note.txt", bytes)
        assertEquals("note.txt", report.fileName)
        assertEquals("txt", report.ext)
        assertEquals("document", report.category)
        assertNull(report.magic)
        assertEquals(bytes.size, report.sizeBytes)
        assertTrue(report.isText)
        assertEquals("UTF-8", report.encoding)
        assertEquals(1L, report.lines)
        assertEquals(2L, report.words)
        assertEquals(11L, report.chars)
        assertEquals("a948904f2f0f479b8f8197694b30184b0d2ed1c1cd2a1ec0fb85d299a192a447", report.sha256)
        assertEquals(listOf("hello world"), report.preview)
    }

    @Test
    fun sourceFileCountsLinesAndCjkWords() {
        val code = "fn main() {}\nprintln!(\"hi\");\n"
        val report = FolderFileInspector.inspect("hello.rs", code.encodeToByteArray())
        assertEquals("rs", report.ext)
        assertEquals("code", report.category)
        assertTrue(report.isText)
        assertEquals(2L, report.lines)
        assertEquals(4L, report.words)
        assertEquals(code.length.toLong() - 2, report.chars)
        assertEquals(listOf("fn main() {}", "println!(\"hi\");"), report.preview)

        val metrics = FolderFileInspector.measureText("你好世界 hello\n")
        assertEquals(1L, metrics.lines)
        assertEquals(5L, metrics.words)
        assertEquals(10L, metrics.chars)
    }

    @Test
    fun crlfAndEmptyMetricsMatchDesktopContract() {
        assertEquals(0L, FolderFileInspector.measureText("").lines)
        val crlf = FolderFileInspector.measureText("aa\r\nbb\r\n")
        assertEquals(2L, crlf.lines)
        assertEquals(4L, crlf.chars)
        assertEquals(2L, crlf.words)
        assertEquals(2L, FolderFileInspector.measureText("a\nb").lines)
        assertEquals(1L, FolderFileInspector.measureText("a\n").lines)
        assertEquals(2L, FolderFileInspector.measureText("abc\ndef\n").words)
        assertEquals(2L, FolderFileInspector.measureText("x{\ny};").words)
    }

    @Test
    fun gbkAndBomFilesDecodeBestEffort() {
        val gbkBytes = byteArrayOf(0xC4.toByte(), 0xE3.toByte(), 0xBA.toByte(), 0xC3.toByte())
        val gbk = FolderFileInspector.inspect("gbk.txt", gbkBytes)
        assertTrue(gbk.isText)
        assertEquals("GBK", gbk.encoding)
        assertEquals(1L, gbk.lines)
        assertEquals(2L, gbk.words)
        assertEquals(2L, gbk.chars)
        assertEquals(listOf("你好"), gbk.preview)

        val bom = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte()) + "hi".encodeToByteArray()
        val decodedBom = FolderFileInspector.inspect("bom.txt", bom)
        assertEquals("UTF-8", decodedBom.encoding)
        assertEquals(listOf("hi"), decodedBom.preview)
        assertEquals(2L, decodedBom.chars)

        val (utf16Text, utf16Label) = decodeTextBestEffort(
            byteArrayOf(0xFF.toByte(), 0xFE.toByte(), 0x60, 0x4F, 0x41, 0x00),
        )
        assertEquals("UTF-16LE", utf16Label)
        assertEquals("你A", utf16Text)

        val (unknownText, unknownLabel) = decodeTextBestEffort(byteArrayOf(0xFF.toByte(), 0xFF.toByte()))
        assertEquals("unknown", unknownLabel)
        assertTrue(unknownText.contains('\uFFFD'))
    }

    @Test
    fun magicSniffingMarksBinaryContainersAndCategories() {
        val png = FolderFileInspector.inspect(
            "pic.png",
            byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0),
        )
        assertEquals("image", png.category)
        assertEquals("png", png.magic)
        assertFalse(png.isText)
        assertNull(png.encoding)
        assertNull(png.lines)
        assertTrue(png.preview.isEmpty())

        assertEquals("jpeg", FolderFileInspector.sniffMagic(byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte())))
        assertEquals("gif", FolderFileInspector.sniffMagic("GIF89a".encodeToByteArray()))
        assertEquals("pdf", FolderFileInspector.sniffMagic("%PDF-1.7".encodeToByteArray()))
        val zip = FolderFileInspector.inspect("archive.zip", byteArrayOf(0x50, 0x4B, 0x03, 0x04, 1))
        assertEquals("archive", zip.category)
        assertEquals("zip", zip.magic)
        assertFalse(zip.isText)
        assertEquals("gzip", FolderFileInspector.sniffMagic(byteArrayOf(0x1F, 0x8B.toByte(), 0x08)))
        assertEquals("elf", FolderFileInspector.sniffMagic(byteArrayOf(0x7F, 0x45, 0x4C, 0x46)))
        assertEquals("pe", FolderFileInspector.sniffMagic("MZ".encodeToByteArray()))
        assertEquals("java-class", FolderFileInspector.sniffMagic(byteArrayOf(0xCA.toByte(), 0xFE.toByte(), 0xBA.toByte(), 0xBE.toByte())))
        assertEquals("ogg", FolderFileInspector.sniffMagic("OggS".encodeToByteArray()))
        assertEquals("riff", FolderFileInspector.sniffMagic("RIFF".encodeToByteArray()))
        assertEquals("sqlite", FolderFileInspector.sniffMagic("SQLite format 3".encodeToByteArray()))
        assertNull(FolderFileInspector.sniffMagic("plain text".encodeToByteArray()))

        val nul = FolderFileInspector.inspect("data.bin", byteArrayOf(1, 2, 0, 3))
        assertEquals("binary", nul.category)
        assertNull(nul.magic)
        assertFalse(nul.isText)
    }

    @Test
    fun extensionCategoryAndTextClassificationMatchDesktop() {
        assertEquals("code", FolderFileInspector.categoryOf("rs"))
        assertEquals("code", FolderFileInspector.categoryOf("tsx"))
        assertEquals("document", FolderFileInspector.categoryOf("md"))
        assertEquals("document", FolderFileInspector.categoryOf("pdf"))
        assertEquals("image", FolderFileInspector.categoryOf("png"))
        assertEquals("video", FolderFileInspector.categoryOf("mp4"))
        assertEquals("audio", FolderFileInspector.categoryOf("flac"))
        assertEquals("archive", FolderFileInspector.categoryOf("zip"))
        assertEquals("binary", FolderFileInspector.categoryOf("dll"))
        assertEquals("other", FolderFileInspector.categoryOf("xyzabc"))
        assertEquals("other", FolderFileInspector.categoryOf(""))
        assertTrue(FolderFileInspector.isTextExtension("json"))
        assertTrue(FolderFileInspector.isTextExtension("log"))
        assertFalse(FolderFileInspector.isTextExtension("png"))
        assertFalse(FolderFileInspector.isTextExtension(""))

        assertEquals("txt", FolderFileInspector.extensionOf("a/b/c.TXT"))
        assertEquals("", FolderFileInspector.extensionOf("noext"))
        assertEquals("gz", FolderFileInspector.extensionOf("x.tar.gz"))
        assertEquals("", FolderFileInspector.extensionOf(".gitignore"))
    }

    @Test
    fun previewIsLimitedToThirtyLinesAndOversizeIsRejected() {
        val text = (40 until 80).joinToString("\n") { "line $it" } + "\n"
        val report = FolderFileInspector.inspect("big.txt", text.encodeToByteArray())
        assertEquals(40L, report.lines)
        assertEquals(FolderFileInspector.PREVIEW_LINES, report.preview.size)
        assertEquals("line 40", report.preview.first())
        assertEquals("line 69", report.preview.last())

        assertTrue(runCatching { FolderFileInspector.inspect("x.txt", ByteArray(5), maxBytes = 4) }.isFailure)
    }
}
