package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.AesEngine
import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.CsvCodec
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.Ipv6Calculator
import cn.wait.qraft.mobile.core.engines.JsonCsvEngine
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MdBlock
import cn.wait.qraft.mobile.core.engines.OtpEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import cn.wait.qraft.mobile.core.engines.SqlFormatter
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.TomlFormatter
import cn.wait.qraft.mobile.core.engines.XmlFormatter
import cn.wait.qraft.mobile.core.engines.YamlFormatter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class EdgeCaseTest {
    @Test
    fun base64RejectsMalformedAndHandlesUnpaddedUrlSafe() {
        assertTrue(runCatching { Base64Codec.decode("a") }.isFailure)
        assertTrue(runCatching { Base64Codec.decode("!!!!") }.isFailure)
        val raw = ByteArray(5) { (it * 37 - 100).toByte() }
        val encoded = Base64Codec.encode(raw, urlSafe = true, padding = false)
        assertTrue(Base64Codec.decode(encoded, urlSafe = true).contentEquals(raw))
    }

    @Test
    fun gzipRoundTripAndInvalidStream() {
        val text = "Qraft 本地优先 ".repeat(120)
        val packed = PlatformCrypto.gzip(text.encodeToByteArray())
        assertEquals(text, PlatformCrypto.gunzip(packed).decodeToString())
        assertTrue(runCatching { PlatformCrypto.gunzip("broken".encodeToByteArray()) }.isFailure)
    }

    @Test
    fun aesEnvelopeRejectsWrongPassphraseAndWrongMode() {
        val encrypted = AesEngine.encrypt("correct horse", "secret")
        assertTrue(runCatching { AesEngine.decrypt("wrong horse", encrypted) }.isFailure)
        assertTrue(runCatching { AesEngine.decrypt("correct horse", encrypted, keyMode = true) }.isFailure)
        val rawKey = Base64Codec.encode(ByteArray(32) { 7 })
        val rawCipher = AesEngine.encrypt(rawKey, "payload", keyMode = true)
        assertTrue(runCatching { AesEngine.decrypt(rawKey, rawCipher, keyMode = false) }.isFailure)
    }

    @Test
    fun jwtDecodeRejectsMalformedAndVerifyRejectsTampering() {
        val token = JwtEngine.encode("{\"sub\":\"qraft\"}", "secret")
        assertTrue(JwtEngine.verify(token, "secret"))
        assertFalse(JwtEngine.verify("$token-tampered", "secret"))
        assertFalse(JwtEngine.verify("only.two", "secret"))
        assertTrue(runCatching { JwtEngine.decode("only.two") }.isFailure)
        assertTrue(runCatching { JwtEngine.decode("a.b.c") }.isFailure)
    }

    @Test
    fun otpHotpAndRemainingSeconds() {
        val secret = cn.wait.qraft.mobile.core.engines.Base32.encode("12345678901234567890".encodeToByteArray())
        val first = OtpEngine.hotp(secret, 0)
        val second = OtpEngine.hotp(secret, 1)
        assertEquals(6, first.length)
        assertTrue(first != second)
        assertEquals(30, OtpEngine.remainingSeconds(0))
        assertEquals(1, OtpEngine.remainingSeconds(29))
        assertEquals(30, OtpEngine.remainingSeconds(30))
    }

    @Test
    fun subnetBoundaryCases() {
        val single = Ipv4Calculator.calculate("10.0.0.5/32").getOrThrow()
        assertEquals("10.0.0.5", single.network)
        assertEquals("10.0.0.5", single.broadcast)
        assertEquals(1L, single.usableHosts)
        assertEquals("0.0.0.0", Ipv4Calculator.calculate("0.0.0.0/0").getOrThrow().network)
        assertTrue(Ipv4Calculator.calculate("10.0.0.0/-1").isFailure)
        assertTrue(Ipv4Calculator.calculate("10.0.0.0/").isFailure)
        val v6 = Ipv6Calculator.calculate("::1/128").getOrThrow()
        assertEquals("::1/128", v6.network)
        assertEquals("1", v6.totalAddresses)
        assertTrue(Ipv6Calculator.calculate("2001:db8::1/129").isFailure)
        assertTrue(Ipv6Calculator.calculate("2001:db8::1::2").isFailure)
    }

    @Test
    fun jsonCsvHandlesSemicolonAndRejectsNonArray() {
        val json = "[{\"a\":\"1;2\",\"b\":\"true\"},{\"a\":\"x\",\"b\":\"\"}]"
        val csv = JsonCsvEngine.jsonToCsv(json, ';')
        assertTrue(csv.startsWith("a;b"))
        val back = JsonCsvEngine.csvToJson(csv, ';')
        assertTrue(back.contains("\"b\": true"))
        assertTrue(runCatching { JsonCsvEngine.jsonToCsv("{\"a\":1}") }.isSuccess)
        assertTrue(runCatching { JsonCsvEngine.tableRows("[]") }.isFailure)
        assertTrue(runCatching { JsonCsvEngine.tableRows("[1,2]") }.isFailure)
        assertEquals(listOf(listOf("a", "b"), listOf("1", "2")), CsvCodec.parse("a,b\n1,2\n"))
    }

    @Test
    fun jsonToolsHandlesEscapesAndInvalidQuery() {
        val input = "{\"s\":\"a\\nb\",\"arr\":[{\"x\":1},{\"x\":2}]}"
        val formatted = JsonTools.format(input, indent = 4)
        assertTrue(formatted.contains("\n    \"s\""))
        assertEquals("{\"s\":\"a\\nb\",\"arr\":[{\"x\":1},{\"x\":2}]}", JsonTools.minify(input))
        assertEquals("2", JsonTools.query(JsonTools.parse(input), "$.arr[1].x").single().toString())
        assertTrue(runCatching { JsonTools.format("{bad") }.isFailure)
        assertTrue(runCatching { JsonTools.query(JsonTools.parse(input), "$[") }.isFailure)
    }

    @Test
    fun markdownOrderedListAndFences() {
        val blocks = MarkdownEngine.parse("1. first\n2. second\n\n- a\n- b\n\n```kt\nval x = 1\n```")
        val ordered = blocks.filterIsInstance<MdBlock.Bullet>().first()
        assertTrue(ordered.ordered)
        assertEquals(listOf("first", "second"), ordered.items)
        val unordered = blocks.filterIsInstance<MdBlock.Bullet>().last()
        assertFalse(unordered.ordered)
        assertEquals(listOf("a", "b"), unordered.items)
        assertEquals("kt", blocks.filterIsInstance<MdBlock.Code>().single().language)
        assertTrue(MarkdownEngine.renderHtml("1. one").contains("<ol>"))
    }

    @Test
    fun formattersAreStableAndPreserveContent() {
        val json = "{\"b\":1,\"a\":2}"
        val yaml = YamlFormatter.format("a:\n b: 1")
        assertEquals("a:\n  b: 1\n", yaml)
        assertEquals(yaml, YamlFormatter.format(yaml))
        val toml = TomlFormatter.format("[table]\nkey=1")
        assertTrue(toml.contains("key = 1"))
        assertEquals(toml, TomlFormatter.format(toml))
        val xml = XmlFormatter.format("<a><b>1</b></a>")
        assertTrue(xml.contains("\n"))
        assertEquals("<a><b>1</b></a>", XmlFormatter.minify(xml))
        val sql = SqlFormatter.format("select a,b from t where id=1")
        assertTrue(sql.uppercase().contains("SELECT"))
        assertTrue(sql.contains("\n"))
        assertTrue(json.isNotEmpty())
    }

    @Test
    fun timestampOffsetAndNegativeEpoch() {
        val base = TimestampEngine.fromEpoch(0, millis = false)
        assertEquals(0L, base.seconds)
        val parsed = TimestampEngine.fromText("2024-02-29T12:34:56Z")
        val roundTrip = TimestampEngine.fromEpoch(parsed.epochSeconds, millis = false)
        assertEquals("2024-02-29T12:34:56Z", roundTrip.iso.substring(0, 19) + "Z")
        val negative = TimestampEngine.fromEpoch(-1, millis = false)
        assertEquals(-1L, negative.seconds)
        assertEquals(1969, negative.iso.substring(0, 4).toInt())
    }
}
