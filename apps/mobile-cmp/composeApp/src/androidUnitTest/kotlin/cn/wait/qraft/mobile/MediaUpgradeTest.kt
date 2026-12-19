package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.PngOptimizer
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaUpgradeTest {
    @Test
    fun pngQuantizeMapsTo332PaletteAndKeepsAlpha() {
        val input = intArrayOf(
            0x80FF8040.toInt(),
            0x40010203,
            0x00FEDCBA.toInt(),
            0x7F123456,
        )
        val result = PngOptimizer.quantize(input, 2, 2, dither = false)
        val allowed3 = setOf(0, 36, 73, 109, 146, 182, 219, 255)
        val allowed2 = setOf(0, 85, 170, 255)
        result.forEach { pixel ->
            assertTrue(((pixel shr 16) and 0xFF) in allowed3)
            assertTrue(((pixel shr 8) and 0xFF) in allowed3)
            assertTrue((pixel and 0xFF) in allowed2)
        }
        assertArrayEquals(
            intArrayOf(
                input[0] and -0x1000000,
                input[1] and -0x1000000,
                input[2] and -0x1000000,
                input[3] and -0x1000000,
            ),
            result.map { it and -0x1000000 }.toIntArray(),
        )
    }

    @Test
    fun pngQuantizeDitherPropagatesError() {
        val width = 16
        val height = 4
        val pixels = IntArray(width * height) { index ->
            val x = index % width
            val y = index / width
            val r = (x * 255) / (width - 1)
            val g = (y * 255) / (height - 1)
            val b = 128
            (0xFF shl 24) or (r shl 16) or (g shl 8) or b
        }
        val plain = PngOptimizer.quantize(pixels, width, height, dither = false)
        val dithered = PngOptimizer.quantize(pixels, width, height, dither = true)
        assertArrayEquals(plain, PngOptimizer.quantize(pixels, width, height, dither = false))
        assertNotEquals(plain.toList(), dithered.toList())
        val allowed3 = setOf(0, 36, 73, 109, 146, 182, 219, 255)
        dithered.forEach { pixel ->
            assertTrue((pixel ushr 24) == 0xFF)
            assertTrue(((pixel shr 16) and 0xFF) in allowed3)
            assertTrue(((pixel shr 8) and 0xFF) in allowed3)
        }
        assertTrue(runCatching { PngOptimizer.quantize(IntArray(3), 2, 2) }.isFailure)
    }
}
