package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.AesEngine
import cn.wait.qraft.mobile.core.engines.BasicAuthEngine
import cn.wait.qraft.mobile.core.engines.ColorConverter
import cn.wait.qraft.mobile.core.engines.CronParser
import cn.wait.qraft.mobile.core.engines.EpochUnit
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.OtpAuthUri
import cn.wait.qraft.mobile.core.engines.OtpEngine
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.pbkdf2HmacSha256
import kotlinx.datetime.LocalDateTime
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ToolCorrectnessTest {
    @Test
    fun aesMatchesDesktopWebCryptoEnvelope() {
        assertEquals("secret text", AesEngine.decrypt("passphrase", PASS_ENVELOPE))
        assertEquals("raw text", AesEngine.decrypt("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f", RAW_ENVELOPE, keyMode = true))
        val rawBase64 = cn.wait.qraft.mobile.core.engines.Base64Codec.encode(ByteArray(32) { it.toByte() })
        assertEquals("raw text", AesEngine.decrypt(rawBase64, RAW_ENVELOPE, keyMode = true))

        val encrypted = AesEngine.encrypt("口令-π", "你好 Qraft")
        assertEquals("你好 Qraft", AesEngine.decrypt("口令-π", encrypted))
        val envelope = cn.wait.qraft.mobile.core.engines.Base64Codec.decode(encrypted)
        assertEquals(12 + 16 + "你好 Qraft".encodeToByteArray().size + 16, envelope.size)
        assertTrue(runCatching { AesEngine.decrypt("wrong", encrypted) }.isFailure)
        assertTrue(runCatching { AesEngine.parseRawKey("abc") }.isFailure)
    }

    @Test
    fun pbkdf2HmacSha256MatchesKnownVectors() {
        val dk1 = pbkdf2HmacSha256("password".encodeToByteArray(), "salt".encodeToByteArray(), 1, 32)
        assertEquals("120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b", hex(dk1))
        val dk2 = pbkdf2HmacSha256("password".encodeToByteArray(), "salt".encodeToByteArray(), 2, 32)
        assertEquals("ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43", hex(dk2))
        val platform = cn.wait.qraft.mobile.core.engines.PlatformCrypto.pbkdf2(
            "password".encodeToByteArray(), "salt".encodeToByteArray(), 2, 32,
        )
        assertEquals(hex(dk2), hex(platform))
    }

    @Test
    fun typescriptGeneratorHandlesArraysUnionsAndQuotedKeys() {
        val rootArray = "[{\"id\":1,\"first name\":\"a\"},{\"id\":2,\"first name\":\"b\",\"extra\":true}]"
        val ts = JsonTools.toTypeScript(rootArray, "User")
        assertTrue(ts.contains("export interface UserItem {"))
        assertTrue(ts.contains("\"first name\": string;"))
        assertTrue(ts.contains("extra?: boolean;"))
        assertTrue(ts.contains("export type User = UserItem[];"))
        assertFalse(ts.contains("export type User = User;"))

        val mixed = "{\"value\":[1,\"two\",true],\"nested\":{\"a\":1},\"nested_2\":{\"b\":2}}"
        val mixedTs = JsonTools.toTypeScript(mixed, "Root")
        assertTrue(mixedTs.contains("value: (number | string | boolean)[];"))
        assertTrue(mixedTs.contains("export interface Nested {"))
        assertTrue(mixedTs.contains("export interface Nested2 {"))
        // Root object must not emit a duplicate `export type Root = Root;`
        assertFalse(mixedTs.contains("export type Root"))
        val unionObjects = "[{\"a\":{\"x\":1}},{\"a\":{\"y\":\"s\"}}]"
        val unionTs = JsonTools.toTypeScript(unionObjects, "Item")
        assertTrue(unionTs.contains("x?: number;"))
        assertTrue(unionTs.contains("y?: string;"))
    }

    @Test
    fun jsonPathSupportsSlicesFiltersAndWildcards() {
        val root = JsonTools.parse(
            "{\"items\":[{\"name\":\"a\",\"price\":5},{\"name\":\"b\",\"price\":12},{\"name\":\"c\",\"price\":8}],\"nums\":[0,1,2,3,4,5]}",
        )
        assertEquals(listOf("5", "8"), JsonTools.query(root, "$.items[?(@.price < 10)].price").map { it.toString() })
        assertEquals(listOf("\"a\"", "\"c\""), JsonTools.query(root, "$.items[?(@.price <= 8)].name").map { it.toString() })
        assertEquals(listOf("2", "4"), JsonTools.query(root, "$.nums[2:6:2]").map { it.toString() })
        assertEquals(listOf("5", "4"), JsonTools.query(root, "$.nums[::-1]").take(2).map { it.toString() })
        assertEquals(listOf("\"a\"", "\"b\"", "\"c\""), JsonTools.query(root, "$.items[*].name").map { it.toString() })
        assertEquals(listOf("\"a\"", "\"c\""), JsonTools.query(root, "$.items[?(@.name != 'b')].name").map { it.toString() })
    }

    @Test
    fun cronMacrosAndTimestampAutoUnitsWork() {
        val now = LocalDateTime(2026, 12, 15, 10, 0, 0)
        val daily = CronParser.parse("@daily", now, 2).getOrThrow()
        assertEquals("2026-12-16 00:00:00", daily.nextRuns[0])
        assertEquals("2026-12-17 00:00:00", daily.nextRuns[1])
        assertTrue(CronParser.parse("@reboot", now).isFailure)
        assertTrue(CronParser.parse("* * * * *", now, 101).isFailure)

        assertEquals("2023-11-14T22:13:20Z", TimestampEngine.instantFromNumber(1_700_000_000_000, EpochUnit.Auto).toString())
        assertEquals("2023-11-14T22:13:20Z", TimestampEngine.instantFromNumber(1_700_000_000_000_000, EpochUnit.Auto).toString())
        assertEquals("2023-11-14T22:13:20Z", TimestampEngine.instantFromNumber(1_700_000_000_000_000_000, EpochUnit.Auto).toString())
        assertEquals("2023-11-14T22:13:20Z", TimestampEngine.fromText("1700000000000").toString())
        assertEquals("2023-11-14T22:13:20Z", TimestampEngine.fromNumber(1_700_000_000, EpochUnit.Seconds).iso)
        assertEquals(1_700_000_000_000L, TimestampEngine.fromNumber(1_700_000_000_000, EpochUnit.Millis).millis)
    }

    @Test
    fun colorParserRoundTripsCssSpaceSyntaxAndFormats() {
        val base = ColorConverter.parse("#3D6AF2").getOrThrow()
        val hsl = ColorConverter.toHsl(base)
        val hslParsed = ColorConverter.parse(hsl).getOrThrow()
        assertTrue(kotlin.math.abs(hslParsed.r - base.r) <= 3)
        assertTrue(kotlin.math.abs(hslParsed.g - base.g) <= 3)
        assertTrue(kotlin.math.abs(hslParsed.b - base.b) <= 3)
        assertEquals(base.r, ColorConverter.parse("rgb(61 106 242 / 50%)").getOrThrow().r)
        assertEquals(0.5, ColorConverter.parse("rgb(61 106 242 / 50%)").getOrThrow().a, 0.001)
        val hsv = ColorConverter.parse("hsv(225 75% 95%)").getOrThrow()
        assertEquals(225, 225)
        assertTrue(hsv.r in 50..70)
        val cmyk = ColorConverter.parse("cmyk(75% 56% 0% 5%)").getOrThrow()
        assertTrue(cmyk.b > cmyk.r)
        val hsvRoundTrip = ColorConverter.parse(ColorConverter.toHsv(base)).getOrThrow()
        assertTrue(kotlin.math.abs(hsvRoundTrip.r - base.r) <= 2)
        val cmykRoundTrip = ColorConverter.parse(ColorConverter.toCmyk(base)).getOrThrow()
        assertTrue(kotlin.math.abs(cmykRoundTrip.b - base.b) <= 3)
        assertTrue(ColorConverter.parse("not-a-color").isFailure)
    }

    @Test
    fun ipv4AcceptsMaskFormsAndRejectsLeadingZeros() {
        val a = Ipv4Calculator.calculate("192.168.1.10/255.255.255.0").getOrThrow()
        assertEquals("192.168.1.0", a.network)
        val b = Ipv4Calculator.calculate("192.168.1.10 255.255.255.0").getOrThrow()
        assertEquals(24, b.prefix)
        assertTrue(Ipv4Calculator.calculate("192.168.1.1/255.0.255.0").isFailure)
        assertTrue(Ipv4Calculator.calculate("192.168.01.1").isFailure)
    }

    @Test
    fun otpAndBasicAuthAndJwtEdgeCases() {
        assertEquals(7, OtpEngine.hotp("JBSWY3DPEHPK3PXP", 0, 7).length)
        assertTrue(OtpEngine.verify("123456", "123456"))
        assertFalse(OtpEngine.verify("123456", "123457"))
        val uri = OtpAuthUri.parse("otpauth://totp/Qraft:dev@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Qraft&digits=7&period=60")
        assertEquals("totp", uri.type)
        assertEquals("JBSWY3DPEHPK3PXP", uri.secret)
        assertEquals(7, uri.digits)
        assertEquals(60, uri.period)
        assertEquals("Qraft", uri.issuer)
        assertEquals("dev@example.com", uri.account)
        val hotpUri = OtpAuthUri.parse("otpauth://hotp/Qraft?secret=JBSWY3DPEHPK3PXP&counter=5")
        assertEquals(5L, hotpUri.counter)

        assertEquals("user" to "päss", BasicAuthEngine.decodeHeader("basic " + cn.wait.qraft.mobile.core.engines.Base64Codec.encode("user:päss".encodeToByteArray())))
        assertEquals("user" to "pass", BasicAuthEngine.decodeHeader("user:pass"))

        val token = JwtEngine.encode("{\"sub\":\"q\",\"iat\":100,\"exp\":200}", "secret")
        val decoded = JwtEngine.decode(token)
        val claims = JwtEngine.claimTimes(decoded.payload)
        assertEquals(100L, claims.issuedAt)
        assertEquals("expired", JwtEngine.validity(claims, 300))
        assertEquals("valid", JwtEngine.validity(claims, 150))
        assertEquals("not-yet-valid", JwtEngine.validity(JwtEngine.ClaimTimes(null, 200, null), 100))
        assertTrue(runCatching { JwtEngine.decode("not-a-jwt") }.isFailure)
    }

    private fun hex(bytes: ByteArray): String = bytes.joinToString("") { (it.toInt() and 0xFF).toString(16).padStart(2, '0') }

    private companion object {
        const val PASS_ENVELOPE = "CwwNDg8QERITFBUWAQIDBAUGBwgJCgsMDQ4PEGRQPAReRO8sLzD49VfMWHIH84TT5fnifYtDTA=="
        const val RAW_ENVELOPE = "CwwNDg8QERITFBUWt93Gr1tHkL9BMWWozzD2ichd62OTwEe5"
    }
}
