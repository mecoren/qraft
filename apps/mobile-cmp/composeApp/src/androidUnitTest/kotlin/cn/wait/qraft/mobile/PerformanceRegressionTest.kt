package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.NumberBaseConverter
import cn.wait.qraft.mobile.core.engines.TextCodec
import cn.wait.qraft.mobile.core.engines.TextWorkspace
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class PerformanceRegressionTest {
    @Test
    fun largeBaseConversionRoundTripsQuickly() {
        val binary = "1".repeat(100_000)
        val start = System.nanoTime()
        val decimal = NumberBaseConverter.convert(binary, 2, 10).getOrThrow()
        val elapsedMs = (System.nanoTime() - start) / 1_000_000
        println("BENCH convert 100k base2->base10: ${elapsedMs}ms len=${decimal.length}")
        assertEquals(30_103, decimal.length)
        assertEquals(binary, NumberBaseConverter.convert(decimal, 10, 2).getOrThrow())
        assertTrue("100k 位进制转换耗时 ${elapsedMs}ms，疑似退化回二次实现", elapsedMs < 3_000)
    }

    @Test
    fun baseConversionKeepsPrefixesSignsAndValidation() {
        assertEquals("-1010", NumberBaseConverter.convert("-10", 10, 2).getOrThrow())
        assertEquals("FF", NumberBaseConverter.convert("0xff", 16, 16).getOrThrow())
        assertEquals("FF", NumberBaseConverter.convert("0xFF", 16, 16).getOrThrow())
        assertEquals("11111111", NumberBaseConverter.convert("255", 10, 2).getOrThrow())
        assertEquals("1024", NumberBaseConverter.convert("1,024", 10, 10).getOrThrow())
        assertTrue(NumberBaseConverter.convert("12", 2, 10).isFailure)
        assertTrue(NumberBaseConverter.convert("z", 10, 2).isFailure)
        assertTrue(NumberBaseConverter.convert("", 10, 2).isFailure)
    }

    @Test
    fun base64DecodeHandlesWhitespaceAndPaddingWithoutCopyingSemanticsChanges() {
        val raw = Random(7).nextBytes(256 * 1024)
        val encoded = Base64Codec.encode(raw)
        val spaced = buildString {
            encoded.forEachIndexed { index, ch ->
                append(ch)
                if (index % 61 == 0) append("\n ")
            }
        } + "  ===".take(0)
        val decoded = Base64Codec.decode(spaced)
        assertTrue(raw.contentEquals(decoded))

        val unpadded = Base64Codec.encode(raw, urlSafe = true, padding = false)
        assertTrue(raw.contentEquals(Base64Codec.decode(unpadded)))

        val padded = Base64Codec.encode(raw.copyOf(31), padding = true)
        assertTrue(raw.copyOf(31).contentEquals(Base64Codec.decode("  $padded \n")))
        assertTrue(runCatching { Base64Codec.decode("A") }.isFailure)
        assertTrue(runCatching { Base64Codec.decode("A*AA") }.isFailure)
    }

    @Test
    fun urlEncodeUriEncodesSupplementaryCharactersAsUtf8Bytes() {
        assertEquals("a%20b%E4%B8%AD/:?&=#%F0%9F%98%80", TextCodec.urlEncodeUri("a b中/:?&=#😀"))
        assertEquals("https://qraft.app/a%20b", TextCodec.urlEncodeUri("https://qraft.app/a b"))
    }

    @Test
    fun findReplaceCacheKeepsOptionsIsolated() {
        assertEquals("QRAFT", TextWorkspace.findReplace("qraft", "qraft", "QRAFT", caseSensitive = true).getOrThrow())
        assertEquals("QRAFT", TextWorkspace.findReplace("qraft", "qraft", "QRAFT", caseSensitive = false).getOrThrow())
        assertEquals("XRAFT", TextWorkspace.findReplace("QRaft", "qraft", "XRAFT", caseSensitive = false).getOrThrow())
        assertEquals("aQa", TextWorkspace.findReplace("a.a", ".", "Q", regex = false).getOrThrow())
    }
}
