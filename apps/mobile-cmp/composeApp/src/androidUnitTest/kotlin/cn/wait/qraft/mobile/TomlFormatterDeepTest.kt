package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.TomlFormatter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TomlFormatterDeepTest {
    @Test
    fun formatsHeadersAssignmentsArraysAndMultilineStrings() {
        val input = "[ a . b ] # table\n\"a=b\"=1 # note\narr = [\n  1,\n  2,\n]\nmultiline = \"\"\"\n# not comment\nname = keep\"\"\"\nplain = 'x=y' # inline\n\n# standalone\n"
        val expected = "[a.b] # table\n\"a=b\" = 1 # note\narr = [\n  1,\n  2,\n]\nmultiline = \"\"\"\n# not comment\nname = keep\"\"\"\nplain = 'x=y' # inline\n\n# standalone\n"
        val formatted = TomlFormatter.format(input)
        assertEquals(expected, formatted)
        assertEquals(formatted, TomlFormatter.format(formatted))
        val minified = TomlFormatter.minify(formatted)
        assertFalse(minified.contains("# standalone"))
        assertTrue(minified.contains("# not comment"))
        assertTrue(minified.contains("\"a=b\" = 1 # note"))
        assertTrue(minified.contains("arr = [1, 2]"))
    }

    @Test
    fun alignsEntriesAndReordersKeysPerSection() {
        val input = "[server]\ntimeout = 30\nhost = \"localhost\"\nport=8080\n\n[client]\nzeta = 1\nalpha = 2\n"
        val aligned = TomlFormatter.format(input, 2, alignEntries = true)
        assertEquals(
            "[server]\ntimeout = 30\nhost    = \"localhost\"\nport    = 8080\n\n[client]\nzeta  = 1\nalpha = 2\n",
            aligned,
        )
        val reordered = TomlFormatter.format(input, 2, alignEntries = true, reorderKeys = true)
        assertEquals(
            "[server]\nhost    = \"localhost\"\nport    = 8080\ntimeout = 30\n\n[client]\nalpha = 2\nzeta  = 1\n",
            reordered,
        )
        val rootSorted = TomlFormatter.format("b=2\na=1\n", reorderKeys = true)
        assertEquals("a = 1\nb = 2\n", rootSorted)
    }

    @Test
    fun arrayIndentHonorsIndentSizeAndPreservesComments() {
        val input = "nums = [ # header\n  1, # one\n  # before two\n  2\n]\n"
        val formatted = TomlFormatter.format(input, 4)
        assertEquals(
            "nums = [ # header\n    1, # one\n    # before two\n    2,\n]\n",
            formatted,
        )
        assertEquals(formatted, TomlFormatter.format(formatted, 4))
        val minified = TomlFormatter.minify(formatted)
        assertEquals("nums = [1, 2] # header", minified)
    }

    @Test
    fun normalizesInlineTablesDottedKeysAndArrayOfTables() {
        val input = "point = {  x=1 , y=2 }\nserver . port = 8080\n[[ a . b ]]\nname = \"x\"\n[a.b.c]\nflag=true\n"
        val expected = "point = { x = 1, y = 2 }\nserver.port = 8080\n[[a.b]]\nname = \"x\"\n[a.b.c]\nflag = true\n"
        assertEquals(expected, TomlFormatter.format(input))
        assertEquals(expected, TomlFormatter.format(expected))
    }

    @Test
    fun reportsSyntaxErrorsWithLinePositions() {
        val missingEquals = runCatching { TomlFormatter.format("foo bar\n") }.exceptionOrNull()
        assertTrue(missingEquals?.message?.contains("第 1 行") == true)
        val emptyValue = runCatching { TomlFormatter.format("a =\n") }.exceptionOrNull()
        assertTrue(emptyValue?.message?.contains("值不能为空") == true)
        val unclosedArray = runCatching { TomlFormatter.format("a = [1, 2\n") }.exceptionOrNull()
        assertTrue(unclosedArray?.message?.contains("未闭合") == true)
        val unclosedMultiline = runCatching { TomlFormatter.format("a = \"\"\"\nhello\n") }.exceptionOrNull()
        assertTrue(unclosedMultiline?.message?.contains("多行字符串未闭合") == true)
        val badHeader = runCatching { TomlFormatter.format("[a.b\n") }.exceptionOrNull()
        assertTrue(badHeader?.message?.contains("表头缺少右括号") == true)
        val badKey = runCatching { TomlFormatter.format("a b = 1\n") }.exceptionOrNull()
        assertTrue(badKey?.message?.contains("非法键名") == true)
        val unclosedString = runCatching { TomlFormatter.format("a = \"x\n") }.exceptionOrNull()
        assertTrue(unclosedString?.message?.contains("字符串未闭合") == true)
    }

    @Test
    fun handlesCrlfAndEmptyInput() {
        assertEquals("a = 1\nb = 2\n", TomlFormatter.format("a=1\r\nb=2\r\n"))
        assertEquals("", TomlFormatter.format("   \n\n"))
        assertEquals("", TomlFormatter.minify("   \n"))
    }
}
