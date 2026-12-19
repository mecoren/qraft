package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.YamlFormatter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class YamlFormatterDeepTest {
    @Test
    fun formatsWithIndentTwoAndFourAndIsIdempotent() {
        val input = "root:\n  child: 1\n  list:\n    - a\n    - b\n"
        assertEquals(
            "root:\n  child: 1\n  list:\n    - a\n    - b\n",
            YamlFormatter.format(input, 2),
        )
        val indent4 = YamlFormatter.format(input, 4)
        assertEquals(
            "root:\n    child: 1\n    list:\n        - a\n        - b\n",
            indent4,
        )
        assertEquals(indent4, YamlFormatter.format(indent4, 4))
        assertEquals("root:\n  child: 1\n", YamlFormatter.format("root:\n    child: 1"))
    }

    @Test
    fun preservesCommentsInlineAndStandalone() {
        val input = "# top\nname: Qraft # inline\n# before items\nitems:\n  - one # item\n  - two\n# trailing\n"
        val expected = "# top\nname: Qraft # inline\n# before items\nitems:\n  - one # item\n  - two\n# trailing\n"
        assertEquals(expected, YamlFormatter.format(input))
    }

    @Test
    fun sortsMappingKeysRecursivelyWhenRequested() {
        val input = "b: 2\na:\n  z: 1\n  m: 2\nlist:\n  - y: 1\n    x: 2\n"
        val sorted = YamlFormatter.format(input, sortKeys = true)
        assertEquals(
            "a:\n  m: 2\n  z: 1\nb: 2\nlist:\n  - x: 2\n    y: 1\n",
            sorted,
        )
        assertEquals(input, YamlFormatter.format(input, sortKeys = false))
    }

    @Test
    fun preservesAnchorsAliasesAndTags() {
        val input = "defaults: &def\n  timeout: 30\nservice:\n  <<: *def\n  port: !!str 8080\n"
        val formatted = YamlFormatter.format(input)
        assertEquals(input, formatted)
        assertTrue(formatted.contains("defaults: &def"))
        assertTrue(formatted.contains("<<: *def"))
        assertTrue(formatted.contains("port: !!str 8080"))
    }

    @Test
    fun normalizesBlockScalarIndentation() {
        val input = "text: |-\n      line1\n      line2\nfold: >\n - a\n - b\n"
        val formatted = YamlFormatter.format(input)
        assertEquals(
            "text: |-\n  line1\n  line2\nfold: >\n  - a\n  - b\n",
            formatted,
        )
        assertEquals(formatted, YamlFormatter.format(formatted))
    }

    @Test
    fun handlesMultiDocumentAndFlowCollections() {
        val single = "name: one\n"
        assertEquals(single, YamlFormatter.format(single))
        val multi = "---\nname: one\n---\nname: two\n"
        assertEquals(multi, YamlFormatter.format(multi))
        val flow = "flow: {b: 2, a: [1, 2, {c: 3}]}\n"
        assertEquals(flow, YamlFormatter.format(flow))
        assertEquals("flow: {a: [1, 2, {c: 3}], b: 2}\n", YamlFormatter.format(flow, sortKeys = true))
    }

    @Test
    fun minifyProducesSingleLineFlowWithoutComments() {
        val input = "# top\nroot:\n  # note\n  script: |\n    echo # keep\n    echo y\n  after: true\n"
        val minified = YamlFormatter.minify(input)
        assertFalse(minified.contains("# top"))
        assertFalse(minified.contains("# note"))
        assertTrue(minified.contains("echo # keep"))
        assertTrue(minified.startsWith("{root: {"))
        assertTrue(minified.endsWith("}}\n"))
        val multi = YamlFormatter.minify("---\na: 1\n---\nb: 2\n")
        assertEquals("{a: 1}\n---\n{b: 2}\n", multi)
    }

    @Test
    fun reportsSyntaxErrorsWithLinePositions() {
        val tab = runCatching { YamlFormatter.format("a:\n\tb: 1") }.exceptionOrNull()
        assertTrue(tab?.message?.contains("第 2 行") == true)
        val unclosedFlow = runCatching { YamlFormatter.format("a: [1, 2") }.exceptionOrNull()
        assertTrue(unclosedFlow?.message?.contains("未闭合") == true)
        val badIndent = runCatching { YamlFormatter.format("a:\n  b: 1\n c: 2") }.exceptionOrNull()
        assertTrue(badIndent?.message?.contains("第 3 行") == true)
        val unclosedQuote = runCatching { YamlFormatter.format("a: \"unterminated") }.exceptionOrNull()
        assertTrue(unclosedQuote?.message?.contains("第 1 行") == true)
    }
}
