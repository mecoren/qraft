package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.IpGeoParser
import cn.wait.qraft.mobile.core.engines.extractGeoQuery
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class IpGeoTest {
    @Test
    fun parsesSuccessfulIpApiResponse() {
        val body = """
            {
              "status":"success",
              "country":"美国",
              "countryCode":"US",
              "regionName":"加利福尼亚州",
              "city":"山景城",
              "zip":"94043",
              "lat":37.4192,
              "lon":-122.0574,
              "timezone":"America/Los_Angeles",
              "isp":"Google LLC",
              "org":"Google Public DNS",
              "as":"AS15169 Google LLC",
              "mobile":false,
              "proxy":false,
              "hosting":true,
              "query":"8.8.8.8"
            }
        """.trimIndent()
        val info = IpGeoParser.parse(body).getOrThrow()
        assertEquals("8.8.8.8", info.queryIp)
        assertEquals("美国", info.country)
        assertEquals("US", info.countryCode)
        assertEquals("加利福尼亚州", info.region)
        assertEquals("山景城", info.city)
        assertEquals("Google LLC", info.orgIsp)
        assertEquals(15169, info.asnNumber)
        assertEquals("Google LLC", info.asnOrg)
        assertEquals("America/Los_Angeles", info.timezone)
        assertEquals("94043", info.postalCode)
        assertEquals(37.4192, info.latitude!!, 0.0001)
        assertEquals(-122.0574, info.longitude!!, 0.0001)
        assertTrue(info.hosting)
        assertFalse(info.proxy)
        assertEquals("\uD83C\uDDFA\uD83C\uDDF8", info.flagEmoji())
        assertEquals(4, info.flagEmoji()!!.length)
    }

    @Test
    fun parsesFailureStatusMessage() {
        val result = IpGeoParser.parse("""{"status":"fail","message":"invalid query","query":"999.1.1.1"}""")
        assertTrue(result.isFailure)
        assertEquals("invalid query", result.exceptionOrNull()?.message)
        val blank = IpGeoParser.parse("""{"status":"fail"}""")
        assertTrue(blank.isFailure)
        assertTrue(blank.exceptionOrNull()?.message!!.isNotBlank())
    }

    @Test
    fun rejectsMalformedResponse() {
        assertTrue(IpGeoParser.parse("not-json").isFailure)
        assertTrue(IpGeoParser.parse("[]").isFailure)
        assertTrue(IpGeoParser.parse("{}").isFailure)
    }

    @Test
    fun extractsQueryIpAndRejectsUnsafeInput() {
        assertEquals("8.8.8.8", extractGeoQuery(" 8.8.8.8/32 "))
        assertEquals("2001:db8::1", extractGeoQuery("2001:db8::1/64"))
        assertEquals("1.1.1.1", extractGeoQuery("1.1.1.1"))
        assertNull(extractGeoQuery(""))
        assertNull(extractGeoQuery("example.com"))
        assertNull(extractGeoQuery("8.8.8.8?x=1"))
        assertNull(extractGeoQuery("8.8.8.8/../../"))
        assertNull(extractGeoQuery("http://8.8.8.8"))
    }

    @Test
    fun handlesMissingOptionalFields() {
        val info = IpGeoParser.parse("""{"status":"success","query":"1.1.1.1"}""").getOrThrow()
        assertEquals("1.1.1.1", info.queryIp)
        assertNull(info.country)
        assertNull(info.flagEmoji())
        assertNull(info.asnNumber)
        assertFalse(info.mobile || info.proxy || info.hosting)
    }
}
