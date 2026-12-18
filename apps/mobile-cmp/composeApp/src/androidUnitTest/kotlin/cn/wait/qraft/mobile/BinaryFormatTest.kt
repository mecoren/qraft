package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.PngOptimizer
import cn.wait.qraft.mobile.core.engines.QrSvg
import cn.wait.qraft.mobile.ui.tools.buildGif
import cn.wait.qraft.mobile.ui.tools.buildXlsx
import cn.wait.qraft.mobile.ui.tools.extractXlsx
import cn.wait.qraft.mobile.ui.tools.gifFrameTimes
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.Inflater
import javax.imageio.ImageIO

class BinaryFormatTest {
    @Test
    fun gifIsReadableByStandardDecoder() {
        val width = 8
        val height = 6
        val red = IntArray(width * height) { 0xFFFF0000.toInt() }
        val green = IntArray(width * height) { 0xFF00FF00.toInt() }
        val gif = buildGif(width, height, listOf(red, green), fps = 8)
        val image = ImageIO.read(ByteArrayInputStream(gif))
        assertNotNull(image)
        assertEquals(width, image.width)
        assertEquals(height, image.height)

        val reader = ImageIO.getImageReadersByFormatName("gif").next()
        ImageIO.createImageInputStream(ByteArrayInputStream(gif)).use { input ->
            reader.input = input
            assertEquals(2, reader.getNumImages(true))
            val first = reader.read(0)
            val color = first.getRGB(0, 0)
            assertEquals(255, (color shr 16) and 0xFF)
        }
        reader.dispose()
    }

    @Test
    fun gifFrameTimesRespectStartDurationAndBounds() {
        assertEquals(
            listOf(2_000_000L, 2_200_000L, 2_400_000L, 2_600_000L, 2_800_000L, 3_000_000L, 3_200_000L, 3_400_000L, 3_600_000L, 3_800_000L),
            gifFrameTimes(startMs = 2_000, durationMs = 10_000, seconds = 2, fps = 5),
        )
        assertEquals(listOf(9_000_000L, 9_200_000L, 9_400_000L, 9_600_000L, 9_800_000L), gifFrameTimes(9_000, 10_000, 5, 5))
        assertEquals(listOf(0L), gifFrameTimes(0, 1, 1, 10))
        assertTrue(gifFrameTimes(50_000, 10_000, 2, 8).all { it in 9_000_000L until 10_000_000L })
    }

    @Test
    fun qrSvgRendersCrispModulesWithMargin() {
        val matrix = arrayOf(
            booleanArrayOf(true, false),
            booleanArrayOf(false, true),
        )
        val svg = QrSvg.render(matrix, margin = 4, moduleSize = 8)
        assertTrue(svg.startsWith("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"))
        assertTrue(svg.contains("width=\"80\" height=\"80\" viewBox=\"0 0 80 80\""))
        assertTrue(svg.contains("shape-rendering=\"crispEdges\""))
        assertEquals(2, Regex("M").findAll(svg.substringAfter("<path")).count())
        assertTrue(svg.contains("M32 32h8v8h-8z"))
        assertTrue(runCatching { QrSvg.render(emptyArray()) }.isFailure)
    }

    @Test
    fun pngOptimizerRoundTripsOpaqueAndAlphaWithAdaptiveFilters() {
        val width = 24
        val height = 16
        val opaque = IntArray(width * height) { index ->
            val x = index % width
            val y = index / width
            (0xFF shl 24) or (((x * 10) and 0xFF) shl 16) or (((y * 15) and 0xFF) shl 8) or (((x + y) * 5) and 0xFF)
        }
        val opaquePng = PngOptimizer.encode(width, height, opaque)
        assertTrue(opaquePng.size < width * height * 4)
        val opaqueDecoded = decodePng(opaquePng)
        assertEquals(2, opaqueDecoded.colorType)
        assertArrayEquals(opaque, opaqueDecoded.pixels)
        assertTrue(opaqueDecoded.filters.all { it in 0..4 })
        assertTrue(opaqueDecoded.filters.any { it != 0 })

        val alpha = opaque.copyOf().also { pixels ->
            for (i in pixels.indices) pixels[i] = (pixels[i] and 0x00FFFFFF) or (((i * 7) and 0xFF) shl 24)
        }
        val alphaPng = PngOptimizer.encode(width, height, alpha)
        val alphaDecoded = decodePng(alphaPng)
        assertEquals(6, alphaDecoded.colorType)
        assertArrayEquals(alpha, alphaDecoded.pixels)

        assertTrue(runCatching { PngOptimizer.encode(0, 1, IntArray(1)) }.isFailure)
        assertTrue(runCatching { PngOptimizer.encode(2, 2, IntArray(3)) }.isFailure)
    }

    private data class DecodedPng(
        val colorType: Int,
        val filters: List<Int>,
        val pixels: IntArray,
    )

    private fun decodePng(bytes: ByteArray): DecodedPng {
        val signature = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A)
        assertArrayEquals(signature, bytes.copyOfRange(0, 8))
        var offset = 8
        var width = 0
        var height = 0
        var colorType = 0
        val idat = ByteArrayOutputStream()
        while (offset < bytes.size) {
            val length = readIntBe(bytes, offset)
            val type = String(bytes, offset + 4, 4, Charsets.US_ASCII)
            val data = bytes.copyOfRange(offset + 8, offset + 8 + length)
            when (type) {
                "IHDR" -> {
                    width = readIntBe(data, 0)
                    height = readIntBe(data, 4)
                    colorType = data[9].toInt() and 0xFF
                }
                "IDAT" -> idat.write(data)
            }
            offset += 12 + length
        }
        val inflater = Inflater()
        inflater.setInput(idat.toByteArray())
        val rawOut = ByteArrayOutputStream()
        val buffer = ByteArray(4096)
        while (!inflater.finished()) {
            val count = inflater.inflate(buffer)
            if (count == 0 && inflater.needsInput()) break
            rawOut.write(buffer, 0, count)
        }
        inflater.end()
        val raw = rawOut.toByteArray()
        val bpp = if (colorType == 6) 4 else 3
        val stride = width * bpp
        val reconstructed = ByteArray(height * stride)
        val filters = ArrayList<Int>(height)
        var pos = 0
        for (y in 0 until height) {
            val filter = raw[pos++].toInt() and 0xFF
            filters.add(filter)
            val rowStart = y * stride
            for (i in 0 until stride) {
                val left = if (i >= bpp) reconstructed[rowStart + i - bpp].toInt() and 0xFF else 0
                val up = if (y > 0) reconstructed[rowStart - stride + i].toInt() and 0xFF else 0
                val upLeft = if (y > 0 && i >= bpp) reconstructed[rowStart - stride + i - bpp].toInt() and 0xFF else 0
                val predictor = when (filter) {
                    0 -> 0
                    1 -> left
                    2 -> up
                    3 -> (left + up) ushr 1
                    else -> paeth(left, up, upLeft)
                }
                reconstructed[rowStart + i] = ((raw[pos++].toInt() and 0xFF) + predictor).toByte()
            }
        }
        val pixels = IntArray(width * height)
        for (y in 0 until height) {
            for (x in 0 until width) {
                val base = y * stride + x * bpp
                val r = reconstructed[base].toInt() and 0xFF
                val g = reconstructed[base + 1].toInt() and 0xFF
                val b = reconstructed[base + 2].toInt() and 0xFF
                val a = if (bpp == 4) reconstructed[base + 3].toInt() and 0xFF else 0xFF
                pixels[y * width + x] = (a shl 24) or (r shl 16) or (g shl 8) or b
            }
        }
        return DecodedPng(colorType, filters, pixels)
    }

    private fun readIntBe(bytes: ByteArray, offset: Int): Int =
        ((bytes[offset].toInt() and 0xFF) shl 24) or
            ((bytes[offset + 1].toInt() and 0xFF) shl 16) or
            ((bytes[offset + 2].toInt() and 0xFF) shl 8) or
            (bytes[offset + 3].toInt() and 0xFF)

    private fun paeth(a: Int, b: Int, c: Int): Int {
        val p = a + b - c
        val pa = kotlin.math.abs(p - a)
        val pb = kotlin.math.abs(p - b)
        val pc = kotlin.math.abs(p - c)
        return when {
            pa <= pb && pa <= pc -> a
            pb <= pc -> b
            else -> c
        }
    }

    @Test
    fun xlsxRoundTripPreservesCellValues() {
        val table = listOf(
            listOf("id", "name", "active"),
            listOf("1", "Qraft", "TRUE"),
            listOf("2", "中文工具箱", "FALSE"),
        )
        val xlsx = buildXlsx(table)
        val parsed = extractXlsx(xlsx)
        assertEquals("id", parsed[0][0])
        assertEquals("Qraft", parsed[1][1])
        assertEquals("中文工具箱", parsed[2][1])
        assertEquals("TRUE", parsed[1][2])
    }
}
