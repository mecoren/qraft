package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.QrSvg
import cn.wait.qraft.mobile.ui.tools.buildGif
import cn.wait.qraft.mobile.ui.tools.buildXlsx
import cn.wait.qraft.mobile.ui.tools.extractXlsx
import cn.wait.qraft.mobile.ui.tools.gifFrameTimes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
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
