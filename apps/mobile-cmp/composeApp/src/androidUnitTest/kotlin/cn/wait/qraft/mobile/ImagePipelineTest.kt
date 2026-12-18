package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.ImageMetadataEngine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream

class ImagePipelineTest {
    @Test
    fun jpegOrientationTagIsParsed() {
        assertEquals(6, ImageMetadataEngine.orientation(jpegWithOrientation(6)))
        assertEquals(1, ImageMetadataEngine.orientation(jpegWithOrientation(1)))
        assertEquals(1, ImageMetadataEngine.orientation(byteArrayOf(1, 2, 3, 4)))
    }

    @Test
    fun pngExifChunkOrientationIsParsed() {
        val tiff = tiffWithOrientation(8)
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))
        out.write(byteArrayOf(0, 0, 0, tiff.size.toByte()))
        out.write("eXIf".toByteArray())
        out.write(tiff)
        out.write(ByteArray(4))
        assertEquals(8, ImageMetadataEngine.orientation(out.toByteArray()))
    }

    @Test
    fun truncatedBmpAndWebpFailCleanly() {
        val shortBmp = "BM".toByteArray() + ByteArray(20)
        assertTrue(runCatching { ImageMetadataEngine.inspect(shortBmp) }.isFailure)
        val shortWebp = "RIFF".toByteArray() + ByteArray(4) + "WEBP".toByteArray() + "VP8X".toByteArray() + ByteArray(4)
        assertTrue(runCatching { ImageMetadataEngine.inspect(shortWebp) }.isFailure)
    }

    private fun jpegWithOrientation(orientation: Int): ByteArray {
        val tiff = tiffWithOrientation(orientation)
        val exif = "Exif".toByteArray() + byteArrayOf(0, 0) + tiff
        val out = ByteArrayOutputStream()
        out.write(byteArrayOf(0xFF.toByte(), 0xD8.toByte()))
        out.write(byteArrayOf(0xFF.toByte(), 0xE1.toByte()))
        val length = exif.size + 2
        out.write(byteArrayOf((length shr 8).toByte(), length.toByte()))
        out.write(exif)
        out.write(byteArrayOf(0xFF.toByte(), 0xD9.toByte()))
        return out.toByteArray()
    }

    private fun tiffWithOrientation(orientation: Int): ByteArray {
        val out = ByteArrayOutputStream()
        out.write("II".toByteArray())
        out.write(byteArrayOf(42, 0))
        out.write(byteArrayOf(8, 0, 0, 0))
        out.write(byteArrayOf(1, 0)) // one IFD entry
        out.write(byteArrayOf(0x12, 0x01)) // tag 0x0112
        out.write(byteArrayOf(3, 0)) // SHORT
        out.write(byteArrayOf(1, 0, 0, 0)) // count 1
        out.write(byteArrayOf(orientation.toByte(), 0, 0, 0)) // inline value
        out.write(ByteArray(4)) // next IFD
        return out.toByteArray()
    }
}
