package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.DuplicateDetector
import cn.wait.qraft.mobile.core.engines.DuplicateMatchMode
import cn.wait.qraft.mobile.core.engines.ExtractPreset
import cn.wait.qraft.mobile.core.engines.ListCompareMode
import cn.wait.qraft.mobile.core.engines.ListComparer
import cn.wait.qraft.mobile.core.engines.TextOp
import cn.wait.qraft.mobile.core.engines.TextWorkspace
import cn.wait.qraft.mobile.core.engines.UnduplicateMode
import cn.wait.qraft.mobile.core.engines.applyTextOp
import cn.wait.qraft.mobile.core.engines.textStats
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TextWorkspaceTest {
    @Test
    fun textOpsCoverNamesWhitespaceAndLineShapes() {
        assertEquals("HelloWorld", applyTextOp("hello world", TextOp.PascalCase))
        assertEquals("helloWorld", applyTextOp("hello-world", TextOp.CamelCase))
        assertEquals("hello_world", applyTextOp("Hello World", TextOp.SnakeCase))
        assertEquals("hello-world", applyTextOp("hello_world", TextOp.KebabCase))
        assertEquals("HELLO_WORLD", applyTextOp("hello world", TextOp.ConstantCase))
        assertEquals("Hello world. Next", applyTextOp("hello world. next", TextOp.SentenceCase))
        assertEquals("hELLO wORLD", applyTextOp("Hello World", TextOp.SwapCase))
        assertEquals("olleh", applyTextOp("hello", TextOp.ReverseText))
        assertEquals("🚀a", applyTextOp("a🚀", TextOp.ReverseText))
        assertEquals("abc", applyTextOp(" a\tb\nc ", TextOp.StripWhitespace))
        assertEquals("one two", applyTextOp("one\n\ntwo", TextOp.RemoveLineBreaks))
        assertEquals("a\r\nb", applyTextOp("a\nb", TextOp.ToCrlf))
        assertEquals("a\nb", applyTextOp("a\r\nb", TextOp.ToLf))
        assertEquals("ABC", applyTextOp("ＡＢＣ", TextOp.FullWidthToAscii))
        assertEquals("file2\nfile10", applyTextOp("file10\nfile2", TextOp.NaturalSortLines))
        assertEquals("a\nb\n", applyTextOp("a\na\nb\n", TextOp.RemoveConsecutiveDuplicates))
        assertEquals("a\nb\n", applyTextOp("a\nb\n", TextOp.ReverseLines).let { applyTextOp(it, TextOp.ReverseLines) })
        assertEquals("a%20b%2Fc", applyTextOp("a b/c", TextOp.UrlEncode))
        assertEquals("https://qraft.app/a%20b?x=1&y=2", applyTextOp("https://qraft.app/a b?x=1&y=2", TextOp.UrlEncodeUri))
        assertEquals("a,b,c", applyTextOp("a，b、c", TextOp.PunctuationToEnglish))
    }

    @Test
    fun textStatsCountsCodePoints() {
        val stats = textStats("A🚀 B")
        assertEquals(4, stats.chars)
        assertEquals(3, stats.charsNoSpaces)
        assertEquals(2, stats.words)
        assertEquals(1, stats.lines)
    }

    @Test
    fun findReplaceSupportsRegexGroupsAndPlainEscaping() {
        val regex = TextWorkspace.findReplace("Qraft 2026", "(\\w+) (\\d+)", "$2-$1").getOrThrow()
        assertEquals("2026-Qraft", regex)
        val caseInsensitive = TextWorkspace.findReplace("Foo foo", "foo", "bar", regex = false, caseSensitive = false).getOrThrow()
        assertEquals("bar bar", caseInsensitive)
        val literal = TextWorkspace.findReplace("a.b axb", ".", "-", regex = false).getOrThrow()
        assertEquals("a-b axb", literal)
        assertTrue(TextWorkspace.findReplace("abc", "(", "x", regex = true).isFailure)
        assertEquals("abc", TextWorkspace.findReplace("abc", "", "x").getOrThrow())
    }

    @Test
    fun extractPresetsAndWordFrequency() {
        val text = "See https://qraft.app and https://qraft.app, mail dev@qraft.app or sales@qraft.app on 2026-12-19 at 10.0.0.1 \"hello\""
        val urls = TextWorkspace.extract(text, ExtractPreset.Url)
        assertEquals("https://qraft.app", urls)
        assertEquals("dev@qraft.app\nsales@qraft.app", TextWorkspace.extract(text, ExtractPreset.Email))
        assertEquals("2026-12-19", TextWorkspace.extract(text, ExtractPreset.Date))
        assertEquals("10.0.0.1", TextWorkspace.extract(text, ExtractPreset.Ip))
        assertEquals("hello", TextWorkspace.extract(text, ExtractPreset.Quoted))

        val freq = TextWorkspace.wordFrequency("b a b c a b")
        assertEquals(listOf("b" to 3, "a" to 2, "c" to 1), freq.map { it.value to it.count })
    }

    @Test
    fun lineUtilitiesRespectTrailingNewline() {
        assertEquals("b\nc", TextWorkspace.removeLinesContaining("a x\nb\nc", "X"))
        assertEquals("> a\n> b\n", TextWorkspace.addPrefixSuffix("a\nb\n", "> ", ""))
        assertEquals("1. a\n2. b", TextWorkspace.numberLines("a\nb"))
    }

    @Test
    fun listComparerModesAndCounts() {
        val a = "Apple\nbanana\nbanana\ncherry"
        val b = "banana\nAPPLE\nDate"
        val onlyA = ListComparer.compareWithCounts(a, b, ListCompareMode.OnlyA, ignoreCase = true)
        assertEquals(listOf("cherry"), onlyA.map { it.value })
        val onlyB = ListComparer.compareWithCounts(a, b, ListCompareMode.OnlyB, ignoreCase = true)
        assertEquals(listOf("Date"), onlyB.map { it.value })
        val common = ListComparer.compareWithCounts(a, b, ListCompareMode.Intersection, ignoreCase = true)
        assertEquals(listOf("Apple" to 1, "banana" to 2), common.map { it.value to it.count })
        val union = ListComparer.compareWithCounts(a, b, ListCompareMode.Union, ignoreCase = true)
        assertEquals(listOf("Apple", "banana", "cherry", "Date"), union.map { it.value })
    }

    @Test
    fun duplicateDetectorSupportsSubstringAndDedupeModes() {
        val line = DuplicateDetector.analyze("a\nb\na\nc\nb")
        assertEquals("a\nb\nc", line.deduped)

        val text = "user_001 admin\nuser_002 guest\nuser_003 admin"
        val substring = DuplicateDetector.analyzeDetailed(
            text = text,
            mode = DuplicateMatchMode.Substring,
            offset = 9,
            length = 5,
            includeUnique = true,
        )
        assertEquals(1, substring.groups.size)
        assertEquals(2, substring.groups.single().count)
        assertEquals(2, substring.tableRows.size)
        assertEquals("user_001 admin\nuser_002 guest", substring.deduped)
        assertEquals(0, substring.orphanLines)

        val keepLast = DuplicateDetector.analyzeDetailed(
            text = "x\ny\nx",
            uniqMode = UnduplicateMode.KeepLast,
        )
        assertEquals("y\nx", keepLast.deduped)
        val removeAll = DuplicateDetector.analyzeDetailed(
            text = "x\ny\nx",
            uniqMode = UnduplicateMode.RemoveAll,
        )
        assertEquals("y", removeAll.deduped)
        val orphan = DuplicateDetector.analyzeDetailed(
            text = "ab\ncd",
            mode = DuplicateMatchMode.Substring,
            offset = 5,
            length = 2,
        )
        assertEquals(2, orphan.orphanLines)
        assertEquals("ab\ncd", orphan.deduped)
        assertFalse(orphan.tableRows.isNotEmpty())
    }
}
