package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.core.engines.hashRows
import cn.wait.qraft.mobile.ui.tools.formatByteSize
import org.junit.Assert.assertEquals
import org.junit.Test

class FileCapabilityTest {
    @Test
    fun hashRowsMatchesKnownVectorsForBytes() {
        val empty = hashRows(ByteArray(0)).toMap()
        assertEquals("d41d8cd98f00b204e9800998ecf8427e", empty["MD5"])
        assertEquals("da39a3ee5e6b4b0d3255bfef95601890afd80709", empty["SHA-1"])
        assertEquals("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", empty["SHA-256"])
        assertEquals("af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262", empty["BLAKE3"])
        assertEquals("00000000", empty["CRC32"])

        val abc = hashRows("abc".encodeToByteArray(), uppercase = true).toMap()
        assertEquals("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD", abc["SHA-256"])
        assertEquals("352441C2", abc["CRC32"])
        assertEquals(7, abc.size)
    }

    @Test
    fun htmlCodecDecodesExtendedNamedEntities() {
        assertEquals(
            "€ → β Ω … — ≤",
            HtmlCodec.decode("&euro; &rarr; &beta; &Omega; &hellip; &mdash; &le;"),
        )
        assertEquals("&unknown; &", HtmlCodec.decode("&unknown; &amp;"))
        assertEquals("A © ® ±", HtmlCodec.decode("A &copy; &reg; &plusmn;"))
    }

    @Test
    fun base64BinaryRoundTripKeepsAllByteValues() {
        val bytes = ByteArray(256) { it.toByte() }
        val encoded = Base64Codec.encode(bytes)
        assertEquals(bytes.toList(), Base64Codec.decode(encoded).toList())
    }

    @Test
    fun byteSizeFormattingUsesCompactUnits() {
        assertEquals("512 B", formatByteSize(512))
        assertEquals("1.0 KB", formatByteSize(1024))
        assertEquals("1.5 KB", formatByteSize(1536))
        assertEquals("2.0 MB", formatByteSize(2 * 1024 * 1024))
    }
}
