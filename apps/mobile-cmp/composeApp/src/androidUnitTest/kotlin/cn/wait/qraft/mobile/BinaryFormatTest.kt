package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.ui.tools.buildGif
import cn.wait.qraft.mobile.ui.tools.buildXlsx
import cn.wait.qraft.mobile.ui.tools.extractXlsx
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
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
