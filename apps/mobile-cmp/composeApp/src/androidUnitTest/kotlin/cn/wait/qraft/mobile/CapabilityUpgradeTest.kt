package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.Base32
import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.FolderContentSearch
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.NumberBaseConverter
import cn.wait.qraft.mobile.core.engines.OtpEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import cn.wait.qraft.mobile.core.engines.PngOptimizer
import cn.wait.qraft.mobile.core.engines.RegexCodegen
import cn.wait.qraft.mobile.core.engines.RegexSupport
import cn.wait.qraft.mobile.core.engines.SqlFormatter
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.bytesToHex
import cn.wait.qraft.mobile.core.engines.hmacFormatted
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec
import java.util.Base64

class CapabilityUpgradeTest {
    @Test
    fun hmacSupportsHexBase64AndUrlSafeFormats() {
        val message = "The quick brown fox jumps over the lazy dog"
        val expectedHex = "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        assertEquals(expectedHex, hmacFormatted("HmacSHA256", "key", message))
        assertEquals(expectedHex.uppercase(), hmacFormatted("HmacSHA256", "key", message, 0, uppercase = true))
        val base64 = hmacFormatted("HmacSHA256", "key", message, 1)
        assertEquals(expectedHex, bytesToHex(Base64Codec.decode(base64)))
        val urlSafe = hmacFormatted("HmacSHA256", "key", message, 2)
        assertFalse(urlSafe.contains('='))
        assertFalse(urlSafe.contains('+'))
        assertFalse(urlSafe.contains('/'))
        assertEquals(expectedHex, bytesToHex(Base64Codec.decode(urlSafe, urlSafe = true)))
    }

    @Test
    fun otpSupportsSha256AndSha512Rfc6238Vectors() {
        val secret20 = Base32.encode("12345678901234567890".encodeToByteArray())
        val secret32 = Base32.encode("12345678901234567890123456789012".encodeToByteArray())
        val secret64 = Base32.encode("1234567890123456789012345678901234567890123456789012345678901234".encodeToByteArray())
        assertEquals("94287082", OtpEngine.totp(secret20, 59, 30, 8, "SHA1"))
        assertEquals("46119246", OtpEngine.totp(secret32, 59, 30, 8, "SHA256"))
        assertEquals("90693936", OtpEngine.totp(secret64, 59, 30, 8, "SHA512"))
        assertEquals("SHA-256", OtpEngine.normalizeAlgorithm("sha-256").let { "SHA-" + it.removePrefix("SHA") })
        assertTrue(runCatching { OtpEngine.normalizeAlgorithm("MD5") }.isFailure)
        val hotpSha256 = OtpEngine.hotp(secret32, 1, 6, "SHA256")
        assertEquals(6, hotpSha256.length)
        assertTrue(hotpSha256.all { it.isDigit() })
    }

    @Test
    fun jwtSupportsHs384Hs512AndRejectsTampering() {
        val payload = """{"sub":"qraft","admin":true}"""
        for (alg in listOf("HS256", "HS384", "HS512")) {
            val token = JwtEngine.encode(payload, "secret", alg)
            val header = Base64Codec.decode(token.split('.')[0], urlSafe = true).decodeToString()
            assertTrue(header.contains("\"alg\":\"$alg\""))
            assertTrue(JwtEngine.verify(token, "secret"))
            assertFalse(JwtEngine.verify(token, "wrong"))
            val parts = token.split('.')
            val tampered = parts[0] + "." + Base64Codec.encode("""{"sub":"evil"}""".encodeToByteArray(), urlSafe = true, padding = false) + "." + parts[2]
            assertFalse(JwtEngine.verify(tampered, "secret"))
        }
    }

    @Test
    fun jwtSupportsRsaAndEcdsaKeys() {
        val payload = """{"sub":"qraft"}"""
        val rsa = KeyPairGenerator.getInstance("RSA").apply { initialize(2048) }.generateKeyPair()
        val rsaToken = JwtEngine.encode(payload, pem("PRIVATE KEY", rsa.private.encoded), "RS256")
        assertTrue(JwtEngine.verify(rsaToken, pem("PUBLIC KEY", rsa.public.encoded)))
        assertFalse(JwtEngine.verify(rsaToken, pem("PUBLIC KEY", generateEcKeyPair().public.encoded)))
        val rsaParts = rsaToken.split('.')
        assertFalse(JwtEngine.verify(rsaParts[0] + "." + rsaParts[1] + ".AAAA", pem("PUBLIC KEY", rsa.public.encoded)))

        val ec = generateEcKeyPair()
        val ecPrivate = pem("PRIVATE KEY", ec.private.encoded)
        val ecPublic = pem("PUBLIC KEY", ec.public.encoded)
        val esToken = JwtEngine.encode(payload, ecPrivate, "ES256")
        val signature = Base64Codec.decode(esToken.split('.')[2], urlSafe = true)
        assertEquals(64, signature.size)
        assertTrue(JwtEngine.verify(esToken, ecPublic))
        assertFalse(JwtEngine.verify(esToken, pem("PUBLIC KEY", rsa.public.encoded)))
        assertTrue(runCatching { JwtEngine.encode(payload, "not a pem", "RS256") }.isFailure)
    }

    @Test
    fun jwtSupportsEddsaKeysAndRfc8037Vector() {
        val payload = """{"sub":"qraft"}"""
        if (java.security.Security.getProvider("BC") == null) {
            java.security.Security.addProvider(org.bouncycastle.jce.provider.BouncyCastleProvider())
        }
        val ed = KeyPairGenerator.getInstance("Ed25519", "BC").generateKeyPair()
        val edPrivate = pem("PRIVATE KEY", ed.private.encoded)
        val edPublic = pem("PUBLIC KEY", ed.public.encoded)
        val token = JwtEngine.encode(payload, edPrivate, "EdDSA")
        val header = Base64Codec.decode(token.split('.')[0], urlSafe = true).decodeToString()
        assertTrue(header.contains("\"alg\":\"EdDSA\""))
        assertEquals(64, Base64Codec.decode(token.split('.')[2], urlSafe = true).size)
        assertTrue(JwtEngine.verify(token, edPublic))
        assertFalse(JwtEngine.verify(token, pem("PUBLIC KEY", generateEcKeyPair().public.encoded)))
        val parts = token.split('.')
        assertFalse(JwtEngine.verify(parts[0] + "." + parts[1] + ".AAAA", edPublic))

        val rfcPublicDer = hex("302a300506032b6570032100") +
            Base64Codec.decode("11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo", urlSafe = true)
        val rfcPublic = pem("PUBLIC KEY", rfcPublicDer)
        val rfcToken = "eyJhbGciOiJFZERTQSJ9.RXhhbXBsZSBvZiBFZDI1NTE5IHNpZ25pbmc." +
            "hgyY0il_MGCjP0JzlnLWG1PPOt7-09PGcvMg3AIbQR6dWbhijcNR4ki4iylGjg5BhVsPt9g7sVvpAr_MuM0KAg"
        assertTrue(JwtEngine.verify(rfcToken, rfcPublic))
        val rfcParts = rfcToken.split('.')
        assertFalse(JwtEngine.verify(rfcParts[0] + "." + rfcParts[1] + ".AAAA", rfcPublic))
        val edKeyInfo = PlatformCrypto.parsePemKey(edPublic)
        assertEquals("ED25519", edKeyInfo.algorithm)
        assertEquals(256, edKeyInfo.keySize)
    }

    @Test
    fun htmlCodecCanEscapeAllNonAscii() {
        val raw = "你好 & <tag>"
        val encoded = HtmlCodec.encode(raw, allNonAscii = true)
        assertEquals("&#x4f60;&#x597d; &amp; &lt;tag&gt;", encoded)
        assertEquals(raw, HtmlCodec.decode(encoded))
        assertEquals("你好 &amp; &lt;tag&gt;", HtmlCodec.encode(raw, allNonAscii = false))
    }

    @Test
    fun regexExtendedModeAndCodeGeneration() {
        val pattern = "a b # comment\n[ #]\\ c"
        val stripped = RegexSupport.stripExtended(pattern)
        assertEquals("ab[ #]\\ c", stripped)
        assertTrue(Regex(stripped).containsMatchIn("ab# c"))
        assertTrue(Regex(RegexSupport.stripExtended("\\d+  # digits\n - \\w+")).matches("12-abc"))

        val options = RegexCodegen.Options(ignoreCase = true, multiline = true, dotAll = true)
        val kotlin = RegexCodegen.generate("\\w+", "qraft", "[$0]", 0, options)
        assertTrue(kotlin.startsWith("val regex = Regex("))
        assertTrue(kotlin.contains("RegexOption.IGNORE_CASE"))
        assertTrue(kotlin.contains("RegexOption.DOT_MATCHES_ALL"))
        val java = RegexCodegen.generate("\\w+", "qraft", "[$0]", 1, options)
        assertTrue(java.contains("Pattern.compile("))
        assertTrue(java.contains("Pattern.MULTILINE"))
        val js = RegexCodegen.generate("\\w+", "qraft", "[$0]", 2, options)
        assertTrue(js.contains("new RegExp("))
        assertTrue(js.contains("\"ims\""))
        val python = RegexCodegen.generate("\\w+", "qraft", "[$0]", 3, RegexCodegen.Options(replaceMode = true))
        assertTrue(python.contains("re.compile"))
        assertTrue(python.contains("pattern.sub"))
        val replaceKotlin = RegexCodegen.generate("\\w+", "qraft", "[$0]", 0, RegexCodegen.Options(replaceMode = true))
        assertTrue(replaceKotlin.contains("regex.replace"))
    }

    @Test
    fun numberBaseTwosComplementHandlesWidthsAndOverflow() {
        assertEquals("FF", NumberBaseConverter.twosComplement("-1", 10, 16, 8).getOrThrow())
        assertEquals("FFFFFFFF", NumberBaseConverter.twosComplement("-1", 10, 16, 32).getOrThrow())
        assertEquals("18446744073709551615", NumberBaseConverter.twosComplement("-1", 10, 10, 64).getOrThrow())
        assertEquals("11111110", NumberBaseConverter.twosComplement("-2", 10, 2, 8).getOrThrow())
        assertEquals("FF", NumberBaseConverter.twosComplement("0xFF", 16, 16, 8).getOrThrow())
        assertEquals("16", NumberBaseConverter.twosComplement("0x10", 16, 10, 8).getOrThrow())
        assertTrue(NumberBaseConverter.twosComplement("256", 10, 16, 8).isFailure)
        assertTrue(NumberBaseConverter.twosComplement("1", 10, 16, 7).isFailure)
    }

    @Test
    fun timestampZoneOptionsCoverMajorRegions() {
        val zones = TimestampEngine.zoneOptions()
        assertTrue(zones.size >= 16)
        assertTrue(zones.any { it.first == "UTC+8" })
        assertTrue(zones.any { it.first == "UTC-8" })
        assertTrue(zones.any { it.first == "UTC+12" })
        assertEquals(zones.size, zones.map { it.first }.distinct().size)
    }

    @Test
    fun folderContentSearchSupportsRegexAndRejectsInvalidPattern() {
        val text = "alpha 123\nBeta 456\nqraft-789"
        val hits = FolderContentSearch.find(text, "\\d{3}", regex = true)
        assertEquals(listOf(1, 2, 3), hits.map { it.line })
        assertEquals(listOf(2), FolderContentSearch.find(text, "^beta", regex = true).map { it.line })
        assertTrue(runCatching { FolderContentSearch.find(text, "(", regex = true) }.isFailure)
    }

    @Test
    fun jsonQueryAcceptsJmesPathStyleAndSniffsFormats() {
        val root = JsonTools.parse("""{"items":[{"name":"a"},{"name":"b"}]}""")
        assertEquals(
            JsonTools.query(root, "$.items[*].name"),
            JsonTools.query(root, "items[*].name"),
        )
        assertEquals(listOf("\"b\""), JsonTools.query(root, "items[1].name").map { it.toString() })
        assertEquals("$.a[0]", JsonTools.normalizeQuery("a[0]"))
        assertEquals("$[0]", JsonTools.normalizeQuery("[0]"))
        assertTrue(runCatching { JsonTools.query(root, "  ") }.isFailure)

        assertEquals("json", JsonTools.sniffFormat("{\"a\":1}"))
        assertEquals("ndjson", JsonTools.sniffFormat("{\"a\":1}\n{\"b\":2}"))
        assertEquals("xml", JsonTools.sniffFormat("<root><a/></root>"))
        assertEquals("csv", JsonTools.sniffFormat("a,b\n1,2"))
        assertEquals("tsv", JsonTools.sniffFormat("a\tb\n1\t2"))
        assertEquals("toml", JsonTools.sniffFormat("[server]\nport = 8080"))
        assertEquals("yaml", JsonTools.sniffFormat("name: qraft\nitems:\n  - a"))
        assertEquals("empty", JsonTools.sniffFormat("   "))
    }

    @Test
    fun sqlFormatterUsesDialectKeywordSets() {
        val mysql = SqlFormatter.format("select sql_calc_found_rows id from t limit 1", true, 2, "mysql")
        assertTrue(mysql.contains("SQL_CALC_FOUND_ROWS"))
        val postgres = SqlFormatter.format("select id from t returning id", true, 2, "postgres")
        assertTrue(postgres.contains("RETURNING"))
        val standard = SqlFormatter.format("select id from t returning id", true, 2, "standard")
        assertFalse(standard.contains("RETURNING"))
        assertTrue(standard.lowercase().contains("returning"))
    }

    @Test
    fun pngOptimizerQuantizesTo64ColorProfileAndPreservesAlpha() {
        val pixels = intArrayOf(0xFF123456.toInt(), 0x8010F080.toInt(), 0x00ABCDEF.toInt())
        val q256 = PngOptimizer.quantize(pixels, 3, 1, dither = false, profile = 0)
        val q64 = PngOptimizer.quantize(pixels, 3, 1, dither = false, profile = 1)
        assertEquals(0xFF000000.toInt(), q256[0] and -0x1000000)
        assertEquals(0xFF000000.toInt(), q64[0] and -0x1000000)
        assertEquals(0x80000000.toInt(), q64[1] and -0x10000000)
        for (c in listOf(q64[0], q64[1], q64[2])) {
            assertTrue(((c shr 16) and 0xFF) % 0x55 == 0)
            assertTrue(((c shr 8) and 0xFF) % 0x55 == 0)
            assertTrue((c and 0xFF) % 0x55 == 0)
        }
        assertTrue(runCatching { PngOptimizer.quantize(pixels, 3, 1, false, 2) }.isFailure)
    }

    private fun generateEcKeyPair() = KeyPairGenerator.getInstance("EC").apply {
        initialize(ECGenParameterSpec("secp256r1"))
    }.generateKeyPair()

    private fun pem(label: String, der: ByteArray): String {
        val body = Base64.getMimeEncoder(64, "\n".encodeToByteArray()).encodeToString(der)
        return "-----BEGIN $label-----\n$body\n-----END $label-----"
    }

    private fun hex(text: String): ByteArray =
        ByteArray(text.length / 2) { index -> text.substring(index * 2, index * 2 + 2).toInt(16).toByte() }
}
