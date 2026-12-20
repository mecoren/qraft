package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.PngIndexedEncoder
import cn.wait.qraft.mobile.core.engines.PngOptimizer
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.util.zip.Inflater

class PngIndexedTest {
    @Test
    fun medianCutPaletteLimitAndExactColors() {
        val pixels = intArrayOf(
            0xFFFF0000.toInt(), 0xFF00FF00.toInt(), 0xFF0000FF.toInt(), 0xFFFFFFFF.toInt(),
        )
        val image = PngIndexedEncoder.quantize(pixels, 4, 1, maxColors = 4, dither = false)
        assertEquals(4, image.palette.size)
        assertEquals(4, image.indices.size)
        val decoded = decodePng(PngIndexedEncoder.encode(image))
        assertArrayEquals(pixels, decoded.argb)
    }

    @Test
    fun indexedPngWritesPlteAndTrns() {
        val pixels = intArrayOf(
            0xFFFF0000.toInt(), 0xFF00FF00.toInt(),
            0x800000FF.toInt(), 0x00000000,
        )
        val image = PngIndexedEncoder.quantize(pixels, 2, 2, maxColors = 4)
        val png = PngIndexedEncoder.encode(image)
        val chunks = chunks(png)
        assertNotNull(chunks["PLTE"])
        assertNotNull(chunks["tRNS"])
        assertNotNull(chunks["IDAT"])
        val ihdr = chunks.getValue("IHDR")
        assertEquals(2, readInt(ihdr, 0))
        assertEquals(2, readInt(ihdr, 4))
        assertEquals(8, ihdr[8].toInt())
        assertEquals(3, ihdr[9].toInt())
        val decoded = decodePng(png)
        assertEquals(2, decoded.width)
        assertEquals(2, decoded.height)
        assertEquals(0xFFFF0000.toInt(), decoded.argb[0])
        assertEquals(0xFF00FF00.toInt(), decoded.argb[1])
        // 半透明蓝与全透明像素保留 alpha 维度
        assertTrue((decoded.argb[2] ushr 24) in 0x40..0xC0)
        assertEquals(0, decoded.argb[3] ushr 24)
    }

    @Test
    fun quantizeGradientBoundedAndDeterministic() {
        val width = 32
        val height = 8
        val pixels = IntArray(width * height) { i ->
            val x = i % width
            val y = i / width
            val r = x * 255 / (width - 1)
            val g = y * 255 / (height - 1)
            val b = (x * 7 + y * 13) and 0xFF
            (0xFF shl 24) or (r shl 16) or (g shl 8) or b
        }
        val a = PngIndexedEncoder.quantize(pixels, width, height, maxColors = 64, dither = false)
        val b = PngIndexedEncoder.quantize(pixels, width, height, maxColors = 64, dither = false)
        assertTrue(a.palette.size in 2..64)
        assertArrayEquals(a.palette, b.palette)
        assertArrayEquals(a.indices, b.indices)
        assertTrue(a.indices.all { (it.toInt() and 0xFF) < a.palette.size })
        val dithered = PngIndexedEncoder.quantize(pixels, width, height, maxColors = 64, dither = true)
        assertEquals(width * height, dithered.indices.size)
        assertTrue(dithered.indices.all { (it.toInt() and 0xFF) < dithered.palette.size })
        assertFalse(a.indices.contentEquals(dithered.indices))
        val decoded = decodePng(PngIndexedEncoder.encode(a))
        assertEquals(width, decoded.width)
        assertEquals(height, decoded.height)
        assertEquals(width * height, decoded.argb.size)
        // 量化后所有像素 alpha 必须保持不透明
        assertTrue(decoded.argb.all { (it ushr 24) == 0xFF })
    }

    @Test
    fun indexedEncodingSupportsOpaqueAndAdaptiveFilters() {
        val width = 12
        val height = 6
        val pixels = IntArray(width * height) { i -> if ((i / width) % 2 == 0) 0xFF102030.toInt() else 0xFFF0E0D0.toInt() }
        val image = PngIndexedEncoder.quantize(pixels, width, height, maxColors = 4)
        val png = PngIndexedEncoder.encode(image, deflateLevel = 6)
        val chunks = chunks(png)
        assertFalse(chunks.containsKey("tRNS"))
        assertTrue(png.size < width * height * 4)
        assertArrayEquals(pixels, decodePng(png).argb)
    }

    @Test
    fun paletteValidationAndLosslessLevels() {
        assertTrue(runCatching { PngIndexedEncoder.quantize(IntArray(4), 2, 2, maxColors = 1) }.isFailure)
        assertTrue(runCatching { PngIndexedEncoder.quantize(IntArray(4), 2, 2, maxColors = 257) }.isFailure)
        assertTrue(runCatching { PngIndexedEncoder.quantize(IntArray(3), 2, 2) }.isFailure)
        assertEquals(3, PngOptimizer.deflateLevelForLossless(1))
        assertEquals(6, PngOptimizer.deflateLevelForLossless(2))
        assertEquals(8, PngOptimizer.deflateLevelForLossless(4))
        assertEquals(9, PngOptimizer.deflateLevelForLossless(6))
    }

    private data class Decoded(val width: Int, val height: Int, val argb: IntArray)

    private fun decodePng(png: ByteArray): Decoded {
        val chunks = chunks(png)
        val ihdr = chunks.getValue("IHDR")
        val width = readInt(ihdr, 0)
        val height = readInt(ihdr, 4)
        val colorType = ihdr[9].toInt() and 0xFF
        assertTrue("仅解码 Indexed PNG", colorType == 3)
        val plte = chunks.getValue("PLTE")
        val paletteCount = plte.size / 3
        val trns = chunks["tRNS"]
        val palette = IntArray(paletteCount) { i ->
            val alpha = if (trns != null && i < trns.size) trns[i].toInt() and 0xFF else 0xFF
            (alpha shl 24) or ((plte[i * 3].toInt() and 0xFF) shl 16) or
                ((plte[i * 3 + 1].toInt() and 0xFF) shl 8) or (plte[i * 3 + 2].toInt() and 0xFF)
        }
        val raw = inflate(chunks.getValue("IDAT"))
        val indices = ByteArray(width * height)
        val previous = ByteArray(width)
        var offset = 0
        for (y in 0 until height) {
            val filter = raw[offset++].toInt() and 0xFF
            val row = ByteArray(width)
            for (x in 0 until width) {
                val value = raw[offset++].toInt() and 0xFF
                val left = if (x > 0) row[x - 1].toInt() and 0xFF else 0
                val up = previous[x].toInt() and 0xFF
                val upLeft = if (x > 0) previous[x - 1].toInt() and 0xFF else 0
                row[x] = when (filter) {
                    0 -> value
                    1 -> value + left
                    2 -> value + up
                    3 -> value + ((left + up) ushr 1)
                    4 -> value + paeth(left, up, upLeft)
                    else -> error("未知过滤类型 $filter")
                }.toByte()
            }
            row.copyInto(indices, y * width)
            row.copyInto(previous)
        }
        val argb = IntArray(width * height) { i -> palette[indices[i].toInt() and 0xFF] }
        return Decoded(width, height, argb)
    }

    private fun paeth(left: Int, up: Int, upLeft: Int): Int {
        val p = left + up - upLeft
        val pa = kotlin.math.abs(p - left)
        val pb = kotlin.math.abs(p - up)
        val pc = kotlin.math.abs(p - upLeft)
        return if (pa <= pb && pa <= pc) left else if (pb <= pc) up else upLeft
    }

    private fun inflate(data: ByteArray): ByteArray {
        val inflater = Inflater()
        try {
            inflater.setInput(data)
            val out = ByteArrayOutputStream()
            val buffer = ByteArray(4096)
            while (!inflater.finished()) {
                val n = inflater.inflate(buffer)
                if (n <= 0) break
                out.write(buffer, 0, n)
            }
            return out.toByteArray()
        } finally {
            inflater.end()
        }
    }

    private fun chunks(png: ByteArray): Map<String, ByteArray> {
        val signature = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A)
        assertArrayEquals(signature, png.copyOfRange(0, 8))
        val result = LinkedHashMap<String, ByteArray>()
        var pos = 8
        while (pos + 12 <= png.size) {
            val length = readInt(png, pos)
            val type = png.copyOfRange(pos + 4, pos + 8).decodeToString()
            val data = png.copyOfRange(pos + 8, pos + 8 + length)
            if (type == "IDAT" && result.containsKey("IDAT")) {
                val joined = result.getValue("IDAT") + data
                result["IDAT"] = joined
            } else {
                result[type] = data
            }
            pos += 12 + length
        }
        return result
    }

    private fun readInt(data: ByteArray, offset: Int): Int =
        ((data[offset].toInt() and 0xFF) shl 24) or
            ((data[offset + 1].toInt() and 0xFF) shl 16) or
            ((data[offset + 2].toInt() and 0xFF) shl 8) or
            (data[offset + 3].toInt() and 0xFF)
}
