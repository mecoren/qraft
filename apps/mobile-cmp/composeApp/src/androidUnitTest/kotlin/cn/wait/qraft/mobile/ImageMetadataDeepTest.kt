package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.ImageMetadataEngine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream

class ImageMetadataDeepTest {
    @Test
    fun pngReadsTextPhysExifAndReportsTruncation() {
        val png = buildPng()
        val meta = ImageMetadataEngine.inspect(png)
        assertEquals("PNG", meta.format)
        assertEquals(32, meta.width)
        assertEquals(24, meta.height)
        val details = meta.details.toMap()
        assertEquals("72", details["DPI"])
        assertEquals("Qraft", details["文本·Author"])
        assertEquals("Hello 世界", details["文本·Description (zh)"])
        assertEquals("Qraft", details["EXIF·厂商"])
        assertEquals("6（顺时针旋转 90°）", details["EXIF·方向"])
        assertEquals(6, ImageMetadataEngine.orientation(png))

        val truncated = ByteArrayOutputStream().apply {
            write(png.copyOfRange(0, 8 + 12 + 13))
            write(be32(100))
            write("tEXt".toByteArray(Charsets.US_ASCII))
            write(byteArrayOf(1, 2, 3))
        }.toByteArray()
        val partial = ImageMetadataEngine.inspect(truncated)
        assertEquals(32, partial.width)
        assertEquals(24, partial.height)
        assertTrue(partial.details.toMap()["警告"]?.contains("截断") == true)

        val noHeader = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A) +
            chunk("IEND", ByteArray(0))
        assertTrue(runCatching { ImageMetadataEngine.inspect(noHeader) }.isFailure)
    }

    @Test
    fun jpegReadsJfifSofExifSubIfdAndComment() {
        val jpeg = buildJpeg()
        val meta = ImageMetadataEngine.inspect(jpeg)
        assertEquals("JPEG", meta.format)
        assertEquals(640, meta.width)
        assertEquals(480, meta.height)
        val details = meta.details.toMap()
        assertEquals("3", details["颜色分量"])
        assertEquals("300", details["DPI"])
        assertEquals("Qraft", details["厂商"])
        assertEquals("Mobile X", details["机型"])
        assertEquals("6（顺时针旋转 90°）", details["方向"])
        assertEquals("0232", details["Exif 版本"])
        assertEquals("1/125 s", details["曝光时间"])
        assertEquals("f/2.8", details["光圈"])
        assertEquals("100", details["ISO"])
        assertEquals("50.0 mm", details["焦距"])
        assertEquals("2026:12:19 10:30:00", details["拍摄时间"])
        assertEquals("Qraft comment", details["注释"])
        assertEquals(6, ImageMetadataEngine.orientation(jpeg))
    }

    @Test
    fun webpHandlesVp8xExifAnimationAndChunkPadding() {
        val tiff = simpleTiffOrientation(6)
        val out = ByteArrayOutputStream()
        out.write("RIFF".toByteArray(Charsets.US_ASCII))
        out.write(le32(0))
        out.write("WEBP".toByteArray(Charsets.US_ASCII))
        val vp8x = ByteArray(10).apply {
            this[0] = 0x1A // EXIF + animation + alpha
            this[4] = 31 // width - 1 = 31
            this[7] = 23 // height - 1 = 23
        }
        out.write(riffChunk("VP8X", vp8x))
        out.write(riffChunk("JUNK", byteArrayOf(1, 2, 3)))
        out.write(riffChunk("EXIF", tiff))
        out.write(riffChunk("ANMF", ByteArray(16)))
        val bytes = out.toByteArray()
        le32(bytes.size - 8).copyInto(bytes, 4)

        val meta = ImageMetadataEngine.inspect(bytes)
        assertEquals("WebP", meta.format)
        assertEquals(32, meta.width)
        assertEquals(24, meta.height)
        val details = meta.details.toMap()
        assertEquals("扩展 (VP8X)", details["类型"])
        assertEquals("是", details["透明"])
        assertEquals("是", details["动画"])
        assertEquals("1", details["帧数"])
        assertEquals("6（顺时针旋转 90°）", details["方向"])
        assertEquals(6, ImageMetadataEngine.orientation(bytes))
    }

    @Test
    fun webpDecodesLosslessAndLossyDimensions() {
        val lossy = riff("VP8 ", byteArrayOf(0, 0, 0, 0x9D.toByte(), 0x01, 0x2A, 0x40, 0x01, 0xC8.toByte(), 0x00))
        val lossyMeta = ImageMetadataEngine.inspect(lossy)
        assertEquals("有损 (VP8)", lossyMeta.details.toMap()["类型"])
        assertEquals(320, lossyMeta.width)
        assertEquals(200, lossyMeta.height)

        val v = (1 shl 28) or (4 shl 14) or 9
        val losslessData = byteArrayOf(0x2F) + le32(v)
        val lossless = riff("VP8L", losslessData)
        val losslessMeta = ImageMetadataEngine.inspect(lossless)
        assertEquals("无损 (VP8L)", losslessMeta.details.toMap()["类型"])
        assertEquals(10, losslessMeta.width)
        assertEquals(5, losslessMeta.height)
        assertEquals("是", losslessMeta.details.toMap()["透明"])
    }

    @Test
    fun gifScansBlocksForFramesTransparencyLoopAndComments() {
        val out = ByteArrayOutputStream()
        out.write("GIF89a".toByteArray(Charsets.US_ASCII))
        out.write(le16(8))
        out.write(le16(6))
        out.write(0x81) // global color table (4 colors) + color resolution
        out.write(0) // background index
        out.write(0)
        out.write(byteArrayOf(0xFF.toByte(), 0, 0, 0, 0xFF.toByte(), 0, 0, 0, 0xFF.toByte(), 0xFF.toByte(), 0xFF.toByte(), 0xFF.toByte()))
        out.write(byteArrayOf(0x21, 0xF9.toByte(), 0x04, 0x01, 0x00, 0x00, 0x00, 0x00))
        out.write(byteArrayOf(0x2C, 0, 0, 0, 0, 8, 0, 6, 0, 0x40, 0x02, 0x02, 0x4C, 0x01, 0x00))
        val comment = "Qraft comment".toByteArray(Charsets.US_ASCII)
        out.write(byteArrayOf(0x21, 0xFE.toByte(), comment.size.toByte()))
        out.write(comment)
        out.write(0)
        out.write(byteArrayOf(0x21, 0xFF.toByte(), 0x0B))
        out.write("NETSCAPE2.0".toByteArray(Charsets.US_ASCII))
        out.write(byteArrayOf(0x03, 0x01, 0x00, 0x00, 0x00))
        out.write(0x3B)

        val meta = ImageMetadataEngine.inspect(out.toByteArray())
        assertEquals("GIF", meta.format)
        assertEquals(8, meta.width)
        assertEquals(6, meta.height)
        val details = meta.details.toMap()
        assertEquals("GIF89a", details["版本"])
        assertEquals("4 色", details["全局色表"])
        assertEquals("#ff0000", details["背景色"])
        assertEquals("1", details["帧数"])
        assertEquals("是", details["透明"])
        assertEquals("是", details["隔行扫描"])
        assertEquals("无限", details["循环"])
        assertEquals("Qraft comment", details["注释"])
        assertFalse(details.containsKey("警告"))
    }

    @Test
    fun bmpReadsCompressionDirectionAndRejectsUnsupported() {
        val bmp = ByteArray(54)
        bmp[0] = 'B'.code.toByte()
        bmp[1] = 'M'.code.toByte()
        le32(40).copyInto(bmp, 14)
        le32(100).copyInto(bmp, 18)
        le32(-50).copyInto(bmp, 22)
        le16(1).copyInto(bmp, 26)
        le16(24).copyInto(bmp, 28)
        le32(3).copyInto(bmp, 30)
        val meta = ImageMetadataEngine.inspect(bmp)
        assertEquals("BMP", meta.format)
        assertEquals(100, meta.width)
        assertEquals(50, meta.height)
        val details = meta.details.toMap()
        assertEquals("24 bit", details["位深"])
        assertEquals("BI_BITFIELDS", details["压缩"])
        assertEquals("自顶向下", details["方向"])
        assertEquals("40 B", details["DIB 头"])

        assertTrue(runCatching { ImageMetadataEngine.inspect(ByteArray(7)) }.isFailure)
        val unsupported = "hello world!!".encodeToByteArray()
        val failure = runCatching { ImageMetadataEngine.inspect(unsupported) }.exceptionOrNull()
        assertTrue(failure?.message?.contains("不支持") == true)
    }

    private fun buildPng(): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))
        val ihdr = ByteArrayOutputStream().apply {
            write(be32(32))
            write(be32(24))
            write(byteArrayOf(8, 6, 0, 0, 0))
        }.toByteArray()
        out.write(chunk("IHDR", ihdr))
        val phys = ByteArrayOutputStream().apply {
            write(be32(2835))
            write(be32(2835))
            write(1)
        }.toByteArray()
        out.write(chunk("pHYs", phys))
        out.write(chunk("tEXt", "Author\u0000Qraft".encodeToByteArray()))
        val itxt = ByteArrayOutputStream().apply {
            write("Description\u0000".encodeToByteArray())
            write(byteArrayOf(0, 0))
            write("zh\u0000".encodeToByteArray())
            write("说明\u0000".encodeToByteArray())
            write("Hello 世界".encodeToByteArray())
        }.toByteArray()
        out.write(chunk("iTXt", itxt))
        out.write(chunk("eXIf", tiffWithMakeAndOrientation()))
        out.write(chunk("IEND", ByteArray(0)))
        return out.toByteArray()
    }

    private fun chunk(type: String, data: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(be32(data.size))
        out.write(type.toByteArray(Charsets.US_ASCII))
        out.write(data)
        out.write(ByteArray(4))
        return out.toByteArray()
    }

    private fun tiffWithMakeAndOrientation(): ByteArray {
        val out = ByteArrayOutputStream()
        out.write("II".toByteArray(Charsets.US_ASCII))
        out.write(le16(42))
        out.write(le32(8))
        out.write(le16(2))
        // Make -> offset 38
        out.write(le16(0x010F))
        out.write(le16(2))
        out.write(le32(6))
        out.write(le32(38))
        // Orientation = 6 inline
        out.write(le16(0x0112))
        out.write(le16(3))
        out.write(le32(1))
        out.write(le16(6))
        out.write(le16(0))
        out.write(le32(0))
        out.write("Qraft\u0000".encodeToByteArray())
        return out.toByteArray()
    }

    private fun simpleTiffOrientation(orientation: Int): ByteArray {
        val out = ByteArrayOutputStream()
        out.write("II".toByteArray(Charsets.US_ASCII))
        out.write(le16(42))
        out.write(le32(8))
        out.write(le16(1))
        out.write(le16(0x0112))
        out.write(le16(3))
        out.write(le32(1))
        out.write(le16(orientation))
        out.write(le16(0))
        out.write(le32(0))
        return out.toByteArray()
    }

    private fun buildJpeg(): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(0xFF.toByte(), 0xD8.toByte()))

        val jfif = ByteArrayOutputStream().apply {
            write("JFIF\u0000".toByteArray(Charsets.US_ASCII))
            write(byteArrayOf(1, 1, 1))
            write(be16(300))
            write(be16(300))
            write(byteArrayOf(0, 0))
        }.toByteArray()
        writeSegment(out, 0xE0, jfif)

        val exifBody = "Exif\u0000\u0000".encodeToByteArray() + buildTiffWithSubIfd()
        writeSegment(out, 0xE1, exifBody)

        writeSegment(out, 0xFE, "Qraft comment".encodeToByteArray())

        val sof = ByteArrayOutputStream().apply {
            write(8)
            write(be16(480))
            write(be16(640))
            write(3)
            repeat(3) { index ->
                write(index + 1)
                write(0x11)
                write(0)
            }
        }.toByteArray()
        writeSegment(out, 0xC0, sof)

        out.write(byteArrayOf(0xFF.toByte(), 0xD9.toByte()))
        return out.toByteArray()
    }

    private fun buildTiffWithSubIfd(): ByteArray {
        val make = "Qraft\u0000".encodeToByteArray()
        val model = "Mobile X\u0000".encodeToByteArray()
        val exifVersion = "0232".encodeToByteArray()
        val dateTime = "2026:12:19 10:30:00\u0000".encodeToByteArray()
        val exposure = rational(1, 125)
        val aperture = rational(28, 10)
        val focal = rational(50, 1)

        val ifd0Count = 4
        val ifd0Start = 8
        val ifd0Size = 2 + ifd0Count * 12 + 4
        var cursor = ifd0Start + ifd0Size
        val makeOffset = cursor
        cursor += make.size
        val modelOffset = cursor
        cursor += model.size
        if (cursor % 2 == 1) cursor++
        val exifIfdOffset = cursor
        val exifCount = 6
        val exifIfdSize = 2 + exifCount * 12 + 4
        cursor = exifIfdOffset + exifIfdSize
        val exposureOffset = cursor
        cursor += exposure.size
        val apertureOffset = cursor
        cursor += aperture.size
        val focalOffset = cursor
        cursor += focal.size
        val dateOffset = cursor
        cursor += dateTime.size

        val out = ByteArray(cursor)
        fun put(offset: Int, bytes: ByteArray) {
            bytes.copyInto(out, offset)
        }
        put(0, "II".toByteArray(Charsets.US_ASCII))
        put(2, le16(42))
        put(4, le32(8))

        var p = ifd0Start
        put(p, le16(ifd0Count))
        p += 2
        fun entry(
            pos: Int,
            tag: Int,
            type: Int,
            count: Int,
            inline: ByteArray? = null,
            offset: Int? = null,
        ) {
            put(pos, le16(tag))
            put(pos + 2, le16(type))
            put(pos + 4, le32(count))
            if (offset != null) {
                put(pos + 8, le32(offset))
            } else {
                put(pos + 8, (inline ?: ByteArray(0)).copyOf(4))
            }
        }
        entry(p, 0x010F, 2, make.size, offset = makeOffset)
        entry(p + 12, 0x0110, 2, model.size, offset = modelOffset)
        entry(p + 24, 0x0112, 3, 1, inline = le16(6))
        entry(p + 36, 0x8769, 4, 1, offset = exifIfdOffset)
        put(p + 48, le32(0))
        put(makeOffset, make)
        put(modelOffset, model)

        var e = exifIfdOffset
        put(e, le16(exifCount))
        e += 2
        entry(e, 0x9000, 7, exifVersion.size, inline = exifVersion)
        entry(e + 12, 0x829A, 5, 1, offset = exposureOffset)
        entry(e + 24, 0x829D, 5, 1, offset = apertureOffset)
        entry(e + 36, 0x8827, 3, 1, inline = le16(100))
        entry(e + 48, 0x920A, 5, 1, offset = focalOffset)
        entry(e + 60, 0x9003, 2, dateTime.size, offset = dateOffset)
        put(e + 72, le32(0))
        put(exposureOffset, exposure)
        put(apertureOffset, aperture)
        put(focalOffset, focal)
        put(dateOffset, dateTime)
        return out
    }

    private fun writeSegment(out: ByteArrayOutputStream, marker: Int, payload: ByteArray) {
        out.write(0xFF)
        out.write(marker)
        out.write(be16(payload.size + 2))
        out.write(payload)
    }

    private fun rational(numerator: Int, denominator: Int): ByteArray = le32(numerator) + le32(denominator)

    private fun riff(fourcc: String, data: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        out.write("RIFF".toByteArray(Charsets.US_ASCII))
        out.write(le32(0))
        out.write("WEBP".toByteArray(Charsets.US_ASCII))
        out.write(riffChunk(fourcc, data))
        val bytes = out.toByteArray()
        le32(bytes.size - 8).copyInto(bytes, 4)
        return bytes
    }

    private fun riffChunk(fourcc: String, data: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        out.write(fourcc.toByteArray(Charsets.US_ASCII))
        out.write(le32(data.size))
        out.write(data)
        if (data.size % 2 == 1) out.write(0)
        return out.toByteArray()
    }

    private fun be16(value: Int): ByteArray =
        byteArrayOf(((value shr 8) and 0xFF).toByte(), (value and 0xFF).toByte())

    private fun be32(value: Int): ByteArray =
        byteArrayOf(
            ((value ushr 24) and 0xFF).toByte(),
            ((value ushr 16) and 0xFF).toByte(),
            ((value ushr 8) and 0xFF).toByte(),
            (value and 0xFF).toByte(),
        )

    private fun le16(value: Int): ByteArray =
        byteArrayOf((value and 0xFF).toByte(), ((value shr 8) and 0xFF).toByte())

    private fun le32(value: Int): ByteArray =
        byteArrayOf(
            (value and 0xFF).toByte(),
            ((value ushr 8) and 0xFF).toByte(),
            ((value ushr 16) and 0xFF).toByte(),
            ((value ushr 24) and 0xFF).toByte(),
        )
}
