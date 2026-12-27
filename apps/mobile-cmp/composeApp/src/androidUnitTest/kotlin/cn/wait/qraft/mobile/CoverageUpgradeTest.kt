package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.ColorConverter
import cn.wait.qraft.mobile.core.engines.GzipCodec
import cn.wait.qraft.mobile.core.engines.RgbColor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CoverageUpgradeTest {
    @Test
    fun gzipFileHelpersDetectRawAndBase64Inputs() {
        val text = "Qraft 本地优先\n".repeat(200)
        val raw = GzipCodec.compress(text.encodeToByteArray())
        assertTrue(GzipCodec.isGzip(raw))
        assertEquals(text, GzipCodec.decompress(raw).decodeToString())
        assertEquals(text, GzipCodec.decompressAuto(raw).decodeToString())
        assertEquals(text, GzipCodec.decompressAuto(cn.wait.qraft.mobile.core.engines.Base64Codec.encode(raw).encodeToByteArray()).decodeToString())
        val spaced = " \n" + cn.wait.qraft.mobile.core.engines.Base64Codec.encode(raw) + "\n"
        assertEquals(text, GzipCodec.decompressAuto(spaced.encodeToByteArray()).decodeToString())
        assertFalse(GzipCodec.isGzip(byteArrayOf(1, 2)))
        assertTrue(runCatching { GzipCodec.decompressAuto(ByteArray(0)) }.isFailure)

        assertEquals("sample.txt", GzipCodec.suggestedDecompressedName("sample.txt.gz"))
        assertEquals("a", GzipCodec.suggestedDecompressedName("dir/a.gzip"))
        assertEquals("plain.bin", GzipCodec.suggestedDecompressedName("plain.bin"))
        assertEquals("decompressed.bin", GzipCodec.suggestedDecompressedName(".gz"))
    }

    @Test
    fun wcagContrastScoresNormalAndLargeTextThresholds() {
        val white = RgbColor(255, 255, 255)
        val black = RgbColor(0, 0, 0)
        assertEquals(21.0, ColorConverter.contrastRatio(white, black), 0.01)
        val full = ColorConverter.contrast(white, black)
        assertTrue(full.aaNormal && full.aaaNormal && full.aaLarge && full.aaaLarge)

        val grey = RgbColor(0x77, 0x77, 0x77)
        val greyOnWhite = ColorConverter.contrast(grey, white)
        assertTrue(greyOnWhite.ratio in 4.0..4.6)
        assertFalse(greyOnWhite.aaNormal)
        assertTrue(greyOnWhite.aaLarge)
        assertFalse(greyOnWhite.aaaNormal)
        assertFalse(greyOnWhite.aaaLarge)

        val brand = ColorConverter.parse("#3D6AF2").getOrThrow()
        val brandOnWhite = ColorConverter.contrast(brand, white)
        assertTrue(brandOnWhite.ratio > 3.0)
        assertEquals(1.0, ColorConverter.contrastRatio(brand, brand), 0.0001)
    }
}
