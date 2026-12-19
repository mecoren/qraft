package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.KeyValueStore
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.TOOL_CATALOG
import cn.wait.qraft.mobile.core.TOOL_ONLY_CATALOG
import cn.wait.qraft.mobile.core.engines.DuplicateDetector
import cn.wait.qraft.mobile.core.engines.DuplicateMatchMode
import cn.wait.qraft.mobile.core.engines.JsonRepair
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.TextOp
import cn.wait.qraft.mobile.core.searchTools
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private class EdgeMemoryStore : KeyValueStore {
    val data = mutableMapOf<String, String>()
    override fun getString(key: String): String? = data[key]
    override fun putString(key: String, value: String?) {
        if (value == null) data.remove(key) else data[key] = value
    }
}

class SearchAndEdgeTest {
    @Test
    fun searchToolsMatchesBilingualNamesAndTrimsQuery() {
        val zh = searchTools("  二维码  ", AppLanguage.Zh)
        assertTrue(zh.any { it.id == "qrcode_tool" })
        val en = searchTools("  BASE64 ", AppLanguage.En)
        assertTrue(en.any { it.id == "base64_codec" })
        val keyword = searchTools("aes", AppLanguage.En)
        assertTrue(keyword.any { it.id == "aes_crypto" })
        val noMatch = searchTools("zzzz-not-a-tool", AppLanguage.En)
        assertTrue(noMatch.isEmpty())
    }

    @Test
    fun searchToolsRanksPrefixBeforeDescriptionAndIsStable() {
        val results = searchTools("json", AppLanguage.En)
        assertTrue(results.isNotEmpty())
        val ids = results.map { it.id }
        assertTrue(ids.indexOf("json_formatter") < ids.indexOf("json_csv_converter"))
        assertEquals(TOOL_CATALOG, searchTools("", AppLanguage.Zh))
        assertEquals(TOOL_CATALOG, searchTools("   ", AppLanguage.En))
        assertEquals(results.map { it.id }, searchTools("json", AppLanguage.En).map { it.id })
    }

    @Test
    fun toolOnlyCatalogExcludesSpecialPages() {
        assertTrue(TOOL_ONLY_CATALOG.none { it.isSpecial })
        assertEquals(TOOL_CATALOG.size, TOOL_ONLY_CATALOG.size + 2)
        assertTrue(TOOL_CATALOG.any { it.id == "settings" && it.isSpecial })
        assertTrue(TOOL_CATALOG.any { it.id == "extensions" && it.isSpecial })
    }

    @Test
    fun recentsAreCappedAndMovedToFrontAndPersist() {
        val store = EdgeMemoryStore()
        val state = QraftState(store)
        val ids = TOOL_ONLY_CATALOG.take(15).map { it.id }
        ids.forEach(state::openTool)
        assertEquals(12, state.recents.size)
        assertEquals(ids.last(), state.recents.first())
        state.openTool(ids[5])
        assertEquals(ids[5], state.recents.first())
        assertEquals(12, state.recents.size)
        val reloaded = QraftState(store)
        assertEquals(state.recents, reloaded.recents)
        assertEquals(1, state.recents.count { it == ids[5] })
    }

    @Test
    fun jsonRepairFixesCombinedMalformedDocument() {
        val input = """
            ```json
            {
              // user
              user: 'Ada',
              roles: ['admin', 'dev',],
              active: True
              meta: { level 2
            ```
        """.trimIndent()
        val repaired = JsonRepair.repair(input)
        assertTrue(repaired.fixed)
        val root = JsonTools.parse(repaired.text)
        assertTrue(repaired.actions.any { it.kind == "missing-comma" })
        assertTrue(repaired.actions.any { it.kind == "missing-colon" })
        assertTrue(repaired.actions.any { it.kind == "unclosed-brackets" })
        assertTrue(JsonTools.minify(repaired.text).contains("\"user\":\"Ada\""))
        assertTrue(runCatching { JsonTools.parse("{\"a\":1 \"b\":2}") }.isFailure)
        assertEquals(root.toString(), JsonTools.parse(JsonTools.minify(repaired.text)).toString())
    }

    @Test
    fun allTextOpsHaveUniqueBilingualLabels() {
        val ops = TextOp.entries
        assertTrue(ops.size >= 33)
        assertEquals(ops.size, ops.map { it.zh }.distinct().size)
        assertEquals(ops.size, ops.map { it.en }.distinct().size)
        assertTrue(ops.any { it.en == "camelCase" && it.zh == "camelCase" })
        assertFalse(ops.map { it.en }.any { it.isBlank() })
    }

    @Test
    fun duplicateSubstringOffsetsCountUnicodeCodePoints() {
        val text = "😀ab\n😀ac\n😀ab"
        val result = DuplicateDetector.analyzeDetailed(
            text = text,
            mode = DuplicateMatchMode.Substring,
            offset = 1,
            length = 2,
        )
        assertEquals(1, result.groups.size)
        assertEquals(2, result.groups.single().count)
        assertEquals("😀ab\n😀ac", result.deduped)
    }
}
