package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.ColorConverter
import cn.wait.qraft.mobile.core.engines.CronParser
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.Ipv6Calculator
import cn.wait.qraft.mobile.core.engines.JsonCsvEngine
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ConverterUpgradeTest {
    @Test
    fun cronSupportsSixFieldsSecondsAndPreviousRuns() {
        val now = LocalDateTime(2026, 12, 15, 10, 0, 0)
        val result = CronParser.parse("0 */10 * * * *", now, 2, withSeconds = true).getOrThrow()
        assertEquals(6, result.fields.size)
        assertEquals("2026-12-15 10:10:00", result.nextRuns[0])
        assertEquals("2026-12-15 10:20:00", result.nextRuns[1])
        assertEquals("2026-12-15 09:50:00", result.previousRuns[0])
        assertEquals("2026-12-15 09:40:00", result.previousRuns[1])
        assertTrue(result.description.startsWith("第 0 秒"))

        val everySecond = CronParser.parse("* * * * * *", now, 2, withSeconds = true).getOrThrow()
        assertEquals("2026-12-15 10:00:01", everySecond.nextRuns[0])
        assertEquals("2026-12-15 10:00:02", everySecond.nextRuns[1])

        assertTrue(CronParser.parse("0 */10 * * * *", now, 2).isFailure)
        assertTrue(CronParser.parse("0 10 * * * *", now, 2, withSeconds = true).isSuccess)
        assertTrue(CronParser.parse("0 0 * * *", now, 1, withSeconds = true).isFailure)
    }

    @Test
    fun cronRespectsTimeZoneAndMacros() {
        val shanghai = TimeZone.of("Asia/Shanghai")
        val utc = TimeZone.UTC
        assertTrue(CronParser.timezoneOptions().any { it.second == utc })
        val macro = CronParser.parse("@daily", LocalDateTime(2026, 12, 15, 10, 0, 0), 1, zone = shanghai).getOrThrow()
        assertEquals("2026-12-16 00:00:00", macro.nextRuns[0])
        val withSecondsMacro = CronParser.parse("@hourly", LocalDateTime(2026, 12, 15, 10, 0, 0), 1, withSeconds = true, zone = utc).getOrThrow()
        assertEquals("0 0 * * * *", withSecondsMacro.fields.joinToString(" "))
        assertEquals("2026-12-15 11:00:00", withSecondsMacro.nextRuns[0])
    }

    @Test
    fun jsonCsvSupportsHeaderInferenceAndDeepFlatten() {
        val nested = """[{"id":1,"user":{"name":"Ada","addr":{"city":"SH"}},"ok":true}]"""
        val flat = JsonCsvEngine.jsonToCsv(nested, ',', deepFlatten = true)
        assertEquals("id,user.name,user.addr.city,ok\r\n1,Ada,SH,true", flat)
        val shallow = JsonCsvEngine.jsonToCsv(nested)
        assertTrue(shallow.startsWith("id,user,ok"))
        assertTrue(shallow.contains("\"{\"\"name\"\":\"\"Ada\"\""))

        val inferred = JsonCsvEngine.csvToJson("id,name,ratio,ok,missing\n42,Ada,1.5,true,", infer = true)
        assertTrue(inferred.contains("\"id\": 42"))
        assertTrue(inferred.contains("\"ratio\": 1.5"))
        assertTrue(inferred.contains("\"ok\": true"))
        assertTrue(inferred.contains("\"missing\": null"))

        val raw = JsonCsvEngine.csvToJson("id,name\n42,Ada", infer = false)
        assertTrue(raw.contains("\"id\": \"42\""))

        val array = JsonCsvEngine.csvToJson("a,b\n1,2", header = false)
        assertTrue(array.trim().startsWith("["))
        assertEquals(3, JsonCsvEngine.tableRows("[{\"a\":1},{\"a\":2}]").size)
        assertEquals("", JsonCsvEngine.jsonToCsv("[]"))
    }

    @Test
    fun colorSupportsNamedColorsAndShadeScale() {
        val purple = ColorConverter.parse("rebeccapurple").getOrThrow()
        assertEquals("#663399", ColorConverter.toHex(purple))
        assertEquals("rebeccapurple", ColorConverter.nameOf(purple))
        assertEquals("red", ColorConverter.nameOf(ColorConverter.parse("#FF0000").getOrThrow()))
        assertEquals("transparent", ColorConverter.nameOf(ColorConverter.parse("transparent").getOrThrow()))
        assertEquals(0.0, ColorConverter.parse("transparent").getOrThrow().a, 0.001)
        assertNull(ColorConverter.nameOf(ColorConverter.parse("#3D6AF2").getOrThrow()))
        assertTrue(ColorConverter.parse("not-a-color").isFailure)

        val base = ColorConverter.parse("#3D6AF2").getOrThrow()
        val scale = ColorConverter.shadeScale(base)
        assertEquals(11, scale.size)
        assertEquals("#3D6AF2", scale[5])
        assertTrue(scale.first() < scale[5])
        assertTrue(scale.last() > scale[5])
    }

    @Test
    fun ipDetailsIncludeIntegerHexBinaryPtrAndMappedIpv4() {
        val v4 = Ipv4Calculator.calculate("192.168.1.10/24").getOrThrow()
        assertEquals(3232235786L, v4.intValue)
        assertEquals("0xC0A8010A", v4.hex)
        assertEquals("11000000.10101000.00000001.00001010", v4.binary)
        assertEquals("10.1.168.192.in-addr.arpa", v4.ptr)

        val mapped = Ipv6Calculator.calculate("::ffff:192.168.0.1").getOrThrow()
        assertEquals("192.168.0.1", mapped.mappedIpv4)
        assertEquals("IPv4 映射", mapped.scope)
        assertTrue(mapped.ptr.endsWith(".ip6.arpa"))
        assertEquals("环回", Ipv6Calculator.calculate("::1").getOrThrow().scope)
        assertNotNull(Ipv6Calculator.calculate("2001:db8::1").getOrThrow().ptr)
        assertFalse(Ipv6Calculator.calculate("fe80::1").getOrThrow().scope.isBlank())
    }
}
