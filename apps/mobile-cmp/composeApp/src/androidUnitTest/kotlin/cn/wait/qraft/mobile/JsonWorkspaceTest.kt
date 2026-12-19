package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.JsonRepair
import cn.wait.qraft.mobile.core.engines.JsonSortMode
import cn.wait.qraft.mobile.core.engines.JsonTools
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class JsonWorkspaceTest {
    @Test
    fun repairStripsFenceCommentsSingleQuotesAndBareKeys() {
        val input = """
            ```json
            {
              // name
              name: 'Qraft',
              enabled: True,
              items: [1, 2, 3,],
            }
            ```
        """.trimIndent()
        val result = JsonRepair.repair(input)
        assertTrue(result.fixed)
        val root = JsonTools.parse(result.text) as JsonObject
        assertEquals(JsonPrimitive("Qraft"), root["name"])
        assertEquals(JsonPrimitive(true), root["enabled"])
        assertEquals(3, (root["items"] as JsonArray).size)
        val kinds = result.actions.map { it.kind }
        assertTrue("strip-fence" in kinds)
        assertTrue("strip-comment" in kinds)
        assertTrue("single-quotes" in kinds)
        assertTrue("unquoted-key" in kinds)
        assertTrue("trailing-comma" in kinds)
    }

    @Test
    fun repairInsertsMissingCommasAndColons() {
        val comma = JsonRepair.repair("{\"a\":1 \"b\":2}")
        assertTrue(comma.fixed)
        assertEquals("{\"a\":1,\"b\":2}", JsonTools.minify(comma.text))
        assertTrue(comma.actions.any { it.kind == "missing-comma" })

        val colon = JsonRepair.repair("{\"a\" 1}")
        assertTrue(colon.fixed)
        assertEquals("{\"a\":1}", JsonTools.minify(colon.text))
        assertTrue(colon.actions.any { it.kind == "missing-colon" })

        val array = JsonRepair.repair("[1 2 3]")
        assertTrue(array.fixed)
        assertEquals("[1,2,3]", JsonTools.minify(array.text))
    }

    @Test
    fun repairClosesBracketsAndMergesNdjson() {
        val unclosed = JsonRepair.repair("{\"a\":[1,2")
        assertTrue(unclosed.fixed)
        assertEquals("{\"a\":[1,2]}", JsonTools.minify(unclosed.text))
        assertTrue(unclosed.actions.any { it.kind == "unclosed-brackets" })

        val ndjson = JsonRepair.repair("{\"id\":1}\n{\"id\":2}")
        assertTrue(ndjson.fixed)
        val array = JsonTools.parse(ndjson.text) as JsonArray
        assertEquals(2, array.size)
        assertTrue(ndjson.actions.any { it.kind == "ndjson" })
    }

    @Test
    fun repairTrimsTrailingGarbageAndWrapsBareScalar() {
        val garbage = JsonRepair.repair("{\"a\":1} trailing")
        assertTrue(garbage.fixed)
        assertEquals("{\"a\":1}", JsonTools.minify(garbage.text))
        assertTrue(garbage.actions.any { it.kind == "unbalanced-brackets" })

        val bare = JsonRepair.repair("Qraft mobile")
        assertTrue(bare.fixed)
        assertEquals("\"Qraft mobile\"", JsonTools.minify(bare.text))
        assertTrue(bare.actions.any { it.kind == "wrap-bare" })
    }

    @Test
    fun repairLeavesUnrecoverableInputUntouched() {
        val input = "{\"a\":\"unterminated}"
        val result = JsonRepair.repair(input)
        assertFalse(result.fixed)
        assertEquals(input, result.text)

        val alreadyValid = JsonRepair.repair("{\"a\":1}")
        assertTrue(alreadyValid.fixed)
        assertEquals("{\"a\":1}", alreadyValid.text)
        assertTrue(alreadyValid.actions.isEmpty())
    }

    @Test
    fun strictParsingMatchesDesktopJsonParse() {
        assertTrue(runCatching { JsonTools.parse("{a:1}") }.isFailure)
        assertTrue(runCatching { JsonTools.parse("{'a':1}") }.isFailure)
        assertTrue(runCatching { JsonTools.parse("{\"a\":1,}") }.isFailure)
    }

    @Test
    fun sortModesAreRecursiveAndPreserveArrayOrder() {
        val input = "{\"a10\":1,\"a2\":2,\"ccc\":3,\"b\":[{\"z\":1,\"a\":2}]}"
        val natural = JsonTools.minify(JsonTools.format(input, sortMode = JsonSortMode.Natural))
        assertTrue(natural.indexOf("\"a2\"") < natural.indexOf("\"a10\""))
        assertTrue(natural.indexOf("\"a10\"") < natural.indexOf("\"b\""))
        assertTrue(natural.indexOf("\"b\"") < natural.indexOf("\"ccc\""))
        assertTrue(natural.indexOf("\"a\":2") < natural.indexOf("\"z\":1"))

        val length = JsonTools.format(input, sortMode = JsonSortMode.Length)
        assertTrue(length.indexOf("\"b\"") < length.indexOf("\"ccc\""))

        val hex = JsonTools.minify(JsonTools.format("{\"0x10\":1,\"0x2\":2}", sortMode = JsonSortMode.Hex))
        assertTrue(hex.indexOf("0x2") < hex.indexOf("0x10"))

        val reverse = JsonTools.format("{\"a\":1,\"b\":2,\"c\":3}", sortMode = JsonSortMode.Reverse)
        assertTrue(reverse.indexOf("\"c\"") < reverse.indexOf("\"b\""))
        assertTrue(reverse.indexOf("\"b\"") < reverse.indexOf("\"a\""))

        val arrayOrder = JsonTools.format("[{\"b\":1,\"a\":2},{\"d\":3,\"c\":4}]", sortMode = JsonSortMode.Alpha)
        assertEquals("[{\"a\":2,\"b\":1},{\"c\":4,\"d\":3}]", JsonTools.minify(arrayOrder))
    }
}
