package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.AesEngine
import cn.wait.qraft.mobile.core.engines.Base32
import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.BasicAuthEngine
import cn.wait.qraft.mobile.core.engines.ColorConverter
import cn.wait.qraft.mobile.core.engines.CronParser
import cn.wait.qraft.mobile.core.engines.CsvCodec
import cn.wait.qraft.mobile.core.engines.DiffEngine
import cn.wait.qraft.mobile.core.engines.DiffKind
import cn.wait.qraft.mobile.core.engines.DuplicateDetector
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.core.engines.IdEngine
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.Ipv6Calculator
import cn.wait.qraft.mobile.core.engines.JsonCsvEngine
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.ListComparer
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.NumberBaseConverter
import cn.wait.qraft.mobile.core.engines.OtpEngine
import cn.wait.qraft.mobile.core.engines.PasswordEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import cn.wait.qraft.mobile.core.engines.TextOp
import cn.wait.qraft.mobile.core.engines.TextCodec
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.applyTextOp
import cn.wait.qraft.mobile.core.engines.textStats
import kotlinx.datetime.LocalDateTime
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class EngineTest {
    @Test
    fun base64_roundTripAndVariants() {
        val data = "Qraft 本地优先 🚀".encodeToByteArray()
        val encoded = Base64Codec.encode(data)
        assertTrue(encoded.endsWith("=") || encoded.endsWith("=="))
        assertEquals("Qraft 本地优先 🚀", Base64Codec.decode(encoded).decodeToString())
        val urlSafe = Base64Codec.encode(byteArrayOf(-1, -2, -3), urlSafe = true, padding = false)
        assertTrue(urlSafe.none { it == '+' || it == '/' || it == '=' })
        assertEquals(listOf<Byte>(-1, -2, -3), Base64Codec.decode(urlSafe).toList())
    }

    @Test
    fun htmlCodec_roundTrip() {
        val raw = "<div class=\"a\">Qraft & you</div>"
        val encoded = HtmlCodec.encode(raw)
        assertTrue(encoded.contains("&lt;div"))
        assertEquals(raw, HtmlCodec.decode(encoded))
        assertEquals("© 2026 — Qraft", HtmlCodec.decode("&copy; 2026 &mdash; Qraft"))
        assertEquals("A", HtmlCodec.decode("&#65;"))
    }

    @Test
    fun textOps_and_stats() {
        assertEquals("a,b", applyTextOp("a，b", TextOp.PunctuationToEnglish))
        assertEquals("a%20b%2Fc", applyTextOp("a b/c", TextOp.UrlEncode))
        assertEquals("a b/c", applyTextOp("a%20b%2Fc", TextOp.UrlDecode))
        assertEquals("a\nb", applyTextOp("b\na", TextOp.ReverseLines))
        assertEquals("b\na", applyTextOp("b\na\na", TextOp.DeduplicateLines))
        assertEquals("Qraft Tool", applyTextOp("qraft tool", TextOp.TitleCase))
        val stats = textStats("Hello world\n\n第二段。")
        assertEquals(17, stats.chars)
        assertEquals(3, stats.lines)
        assertEquals(2, stats.paragraphs)
        assertEquals(3, stats.words)
    }

    @Test
    fun numberBase_conversions() {
        assertEquals("11111111", NumberBaseConverter.convert("255", 10, 2).getOrThrow())
        assertEquals("FF", NumberBaseConverter.convert("255", 10, 16).getOrThrow())
        assertEquals("255", NumberBaseConverter.convert("ff", 16, 10).getOrThrow())
        assertEquals("-1010", NumberBaseConverter.convert("-10", 10, 2).getOrThrow())
        assertTrue(NumberBaseConverter.convert("12", 2, 10).isFailure)
        assertTrue(NumberBaseConverter.convert("z", 10, 2).isFailure)
    }

    @Test
    fun color_conversions() {
        val color = ColorConverter.parse("#3D6AF2").getOrThrow()
        assertEquals(61, color.r)
        assertEquals(106, color.g)
        assertEquals(242, color.b)
        assertEquals("#3D6AF2", ColorConverter.toHex(color))
        val rgb = ColorConverter.parse("rgb(61, 106, 242)").getOrThrow()
        assertEquals(color.r, rgb.r)
        assertTrue(ColorConverter.toHsl(color).startsWith("hsl(225"))
        assertTrue(ColorConverter.parse("nope").isFailure)
        assertEquals(255, ColorConverter.parse("#fff").getOrThrow().r)
    }

    @Test
    fun ipv4_subnet() {
        val info = Ipv4Calculator.calculate("192.168.1.10/24").getOrThrow()
        assertEquals("192.168.1.0", info.network)
        assertEquals("255.255.255.0", info.netmask)
        assertEquals("192.168.1.255", info.broadcast)
        assertEquals("192.168.1.1", info.firstHost)
        assertEquals("192.168.1.254", info.lastHost)
        assertEquals(256L, info.totalAddresses)
        assertEquals(254L, info.usableHosts)
        val p2p = Ipv4Calculator.calculate("10.0.0.0/31").getOrThrow()
        assertEquals(2, p2p.usableHosts)
        assertTrue(Ipv4Calculator.calculate("10.0.0.0/33").isFailure)
        assertTrue(Ipv4Calculator.calculate("300.1.1.1").isFailure)
    }

    @Test
    fun ipv6_normalizeAndCompress() {
        val info = Ipv6Calculator.calculate("2001:0db8:0000:0000:0000:0000:0000:0001/64").getOrThrow()
        assertEquals("2001:db8::1", info.compressed)
        assertEquals("2001:db8::/64", info.network)
        assertEquals("2001:db8::ffff:ffff:ffff:ffff", info.lastAddress)
        assertEquals("2", Ipv6Calculator.calculate("2001:db8::1/127").getOrThrow().totalAddresses)
    }

    @Test
    fun timestamp_knownEpoch() {
        val info = TimestampEngine.fromEpoch(0, millis = false)
        assertEquals(0L, info.seconds)
        assertTrue(info.iso.startsWith("1970-01-01"))
        val parsed = TimestampEngine.fromText("2024-01-01T00:00:00Z")
        assertEquals(1704067200L, parsed.epochSeconds)
    }

    @Test
    fun cron_nextRuns() {
        val now = LocalDateTime(2026, 12, 15, 10, 0, 0)
        val everyFive = CronParser.parse("*/5 * * * *", now, 3).getOrThrow()
        assertEquals("2026-12-15 10:05:00", everyFive.nextRuns[0])
        assertEquals("2026-12-15 10:10:00", everyFive.nextRuns[1])
        val weekdays = CronParser.parse("0 9 * * 1-5", now, 1).getOrThrow()
        assertEquals("2026-12-16 09:00:00", weekdays.nextRuns[0])
        assertTrue(CronParser.parse("* * *", now).isFailure)
        assertTrue(CronParser.parse("61 * * * *", now).isFailure)
    }

    @Test
    fun csv_rfc4180() {
        val rows = listOf(listOf("id", "name"), listOf("1", "Qraft, Inc."), listOf("2", "line\nbreak"))
        val text = CsvCodec.write(rows)
        val parsed = CsvCodec.parse(text)
        assertEquals(rows, parsed)
        assertEquals("say \"hi\"", CsvCodec.parse("\"say \"\"hi\"\"\"")[0][0])
    }

    @Test
    fun json_formatMinifyQueryAndTypescript() {
        val input = "{\"b\":1,\"a\":[1,2],\"nested\":{\"x\":true}}"
        val formatted = JsonTools.format(input, sortKeys = true)
        assertTrue(formatted.indexOf("\"a\"") < formatted.indexOf("\"b\""))
        assertEquals("{\"b\":1,\"a\":[1,2],\"nested\":{\"x\":true}}", JsonTools.minify(input))
        val root = JsonTools.parse(input)
        assertEquals("2", JsonTools.query(root, "$.a[1]").single().toString())
        assertEquals(1, JsonTools.query(root, "$..x").size)
        val ts = JsonTools.toTypeScript(input, "Root")
        assertTrue(ts.contains("export interface"))
        assertTrue(ts.contains("b: number"))
    }

    @Test
    fun diff_and_listTools() {
        val diff = DiffEngine.diffLines("a\nb\nc", "a\nc\nd")
        assertEquals(1, diff.count { it.kind == DiffKind.Added })
        assertEquals(1, diff.count { it.kind == DiffKind.Removed })
        val compare = ListComparer.compare("a\nb\nc", "b\nc\nd", sort = true)
        assertEquals(listOf("a"), compare.onlyA)
        assertEquals(listOf("d"), compare.onlyB)
        assertEquals(listOf("b", "c"), compare.common)
        val dup = DuplicateDetector.analyze("a\nb\na\nc\nb")
        assertEquals(2, dup.groups.size)
        assertEquals(3, dup.uniqueLines)
        assertEquals("a\nb\nc", dup.deduped)
    }

    @Test
    fun ids_haveExpectedShape() {
        assertTrue(IdEngine.uuidV4().matches(Regex("[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")))
        assertTrue(IdEngine.uuidV7().matches(Regex("[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")))
        assertEquals(26, IdEngine.ulid().length)
        assertEquals(21, IdEngine.nanoId().length)
        val password = PasswordEngine.generate(24, true, true, true, true)
        assertEquals(24, password.length)
        assertTrue(password.any { it.isUpperCase() })
        assertTrue(password.any { it.isLowerCase() })
        assertTrue(password.any { it.isDigit() })
    }

    @Test
    fun otp_rfc6238Vector() {
        val secret = Base32.encode("12345678901234567890".encodeToByteArray())
        assertEquals("94287082", OtpEngine.totp(secret, 59, 30, 8))
        assertEquals("07081804", OtpEngine.totp(secret, 1111111109, 30, 8))
        assertTrue(secret.startsWith("GEZD"))
    }

    @Test
    fun jwt_basicAuthAndAes() {
        val token = JwtEngine.encode("{\"sub\":\"qraft\"}", "secret")
        val decoded = JwtEngine.decode(token)
        assertTrue(decoded.payload.contains("\"qraft\""))
        assertTrue(JwtEngine.verify(token, "secret"))
        assertTrue(!JwtEngine.verify(token, "wrong"))

        val header = BasicAuthEngine.header("user", "päss")
        assertTrue(header.startsWith("Basic "))
        assertEquals("user" to "päss", BasicAuthEngine.decodeHeader(header))

        val encrypted = AesEngine.encrypt("passphrase", "secret text")
        assertEquals("secret text", AesEngine.decrypt("passphrase", encrypted))
        val rawKey = Base64Codec.encode(ByteArray(32) { it.toByte() })
        val encryptedRaw = AesEngine.encrypt(rawKey, "raw text", keyMode = true)
        assertEquals("raw text", AesEngine.decrypt(rawKey, encryptedRaw, keyMode = true))
    }

    @Test
    fun hashAndHmacVectors() {
        assertEquals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", hex(PlatformCrypto.digest("SHA-256", "abc".encodeToByteArray())))
        assertEquals("900150983cd24fb0d6963f7d28e17f72", hex(PlatformCrypto.digest("MD5", "abc".encodeToByteArray())))
        assertEquals("f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8", hex(PlatformCrypto.hmac("HmacSHA256", "key".encodeToByteArray(), "The quick brown fox jumps over the lazy dog".encodeToByteArray())))
        assertEquals(0xCBF43926L, PlatformCrypto.crc32("123456789".encodeToByteArray()))
    }

    @Test
    fun jsonCsv_roundTrip() {
        val json = "[{\"id\":1,\"name\":\"Qraft\"},{\"id\":2,\"name\":\"Salt\"}]"
        val csv = JsonCsvEngine.jsonToCsv(json)
        assertEquals("id,name", csv.lines()[0])
        val back = JsonCsvEngine.csvToJson(csv)
        assertTrue(back.contains("\"id\": 1"))
        assertTrue(JsonCsvEngine.tableRows(json).size == 3)
    }

    @Test
    fun markdown_htmlIsEscapedAndStructured() {
        val html = MarkdownEngine.renderHtml("# Title\n\n**bold** <script>\n\n- a\n- b")
        assertTrue(html.contains("<h1>Title</h1>"))
        assertTrue(html.contains("<strong>bold</strong>"))
        assertTrue(html.contains("&lt;script&gt;"))
        assertTrue(html.contains("<li>a</li>"))
    }

    @Test
    fun encryptionErrorsAreReadable() {
        assertNotNull(Base64Codec.decode("aGVsbG8="))
        val failure = runCatching { Base64Codec.decode("!!!") }
        assertTrue(failure.exceptionOrNull()?.message?.contains("Base64") == true)
        assertNull(BasicAuthEngine.decodeHeader("nope"))
        try {
            OtpEngine.totp("not base32!", 0)
            fail("expected failure")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("Base32"))
        }
    }
}

private fun hex(bytes: ByteArray): String =
    bytes.joinToString("") { (it.toInt() and 0xFF).toString(16).padStart(2, '0') }

class ImageMetadataTest {
    @Test
    fun pngHeaderAndChunks() {
        val png = buildPng(320, 240)
        val meta = cn.wait.qraft.mobile.core.engines.ImageMetadataEngine.inspect(png)
        assertEquals("PNG", meta.format)
        assertEquals(320, meta.width)
        assertEquals(240, meta.height)
        assertTrue(meta.details.any { it.first == "Chunks" })
    }

    @Test
    fun gifAndBmpHeaders() {
        val gif = ByteArray(32).also {
            "GIF89a".encodeToByteArray().copyInto(it, 0)
            it[6] = 0x40.toByte(); it[7] = 0x01.toByte() // 320
            it[8] = 0xF0.toByte(); it[9] = 0x00.toByte() // 240
        }
        val gifMeta = cn.wait.qraft.mobile.core.engines.ImageMetadataEngine.inspect(gif)
        assertEquals(320, gifMeta.width)
        assertEquals(240, gifMeta.height)

        val bmp = ByteArray(54).also {
            it[0] = 'B'.code.toByte(); it[1] = 'M'.code.toByte()
            it[18] = 100.toByte(); it[22] = 50.toByte()
            it[28] = 32.toByte()
        }
        val bmpMeta = cn.wait.qraft.mobile.core.engines.ImageMetadataEngine.inspect(bmp)
        assertEquals("BMP", bmpMeta.format)
        assertEquals(100, bmpMeta.width)
        assertEquals(50, bmpMeta.height)
    }

    private fun buildPng(width: Int, height: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        out.write(byteArrayOf(0x89.toByte(), 0x50.toByte(), 0x4E.toByte(), 0x47.toByte(), 0x0D.toByte(), 0x0A.toByte(), 0x1A.toByte(), 0x0A.toByte()))
        val ihdr = java.nio.ByteBuffer.allocate(13)
            .putInt(width).putInt(height).put(8).put(6).put(0).put(0).put(0).array()
        fun chunk(type: String, data: ByteArray) {
            val length = java.nio.ByteBuffer.allocate(4).putInt(data.size).array()
            out.write(length); out.write(type.encodeToByteArray()); out.write(data)
            out.write(ByteArray(4))
        }
        chunk("IHDR", ihdr)
        chunk("IDAT", ByteArray(8))
        chunk("IEND", ByteArray(0))
        return out.toByteArray()
    }
}

class CatalogSearchTest {
    @Test
    fun nameMatchesRankFirst() {
        val results = cn.wait.qraft.mobile.core.searchTools("png", cn.wait.qraft.mobile.core.AppLanguage.Zh)
        assertEquals("png_compressor", results.first().id)
        assertTrue(results.size >= 3)
    }

    @Test
    fun shortQueriesDoNotNoiseMatch() {
        assertTrue(cn.wait.qraft.mobile.core.searchTools("imim", cn.wait.qraft.mobile.core.AppLanguage.Zh).isEmpty())
        assertEquals("base64_codec", cn.wait.qraft.mobile.core.searchTools("base64", cn.wait.qraft.mobile.core.AppLanguage.Zh).first().id)
        val editorResults = cn.wait.qraft.mobile.core.searchTools("editor", cn.wait.qraft.mobile.core.AppLanguage.En)
        assertTrue(editorResults.isNotEmpty())
        assertTrue(editorResults.none { it.id == "base64_codec" })
        assertTrue(editorResults.any { it.id == "text_editor" })
    }
}
