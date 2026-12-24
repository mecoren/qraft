package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.CodeLanguage
import cn.wait.qraft.mobile.core.engines.DiffEngine
import cn.wait.qraft.mobile.core.engines.DiffKind
import cn.wait.qraft.mobile.core.engines.HighlightKind
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.core.engines.ListComparer
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MdBlock
import cn.wait.qraft.mobile.core.engines.SyntaxHighlighter
import cn.wait.qraft.mobile.core.engines.TextCodec
import cn.wait.qraft.mobile.core.engines.TextWorkspace
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HotPathRegressionTest {
    @Test
    fun markdownHighlighterBoundariesStayOrdered() {
        val md = "####### not heading\n- item `code` tail `x\n1.\tordered `y`\n#\tHeading\n#no"
        val tokens = SyntaxHighlighter.tokenize(md, CodeLanguage.Markdown)
        var lastEnd = 0
        tokens.forEach { token ->
            assertTrue("overlap at $token", token.start >= lastEnd)
            lastEnd = token.end
        }
        val headings = tokens.filter { it.kind == HighlightKind.Heading }
        assertEquals(listOf("#\tHeading"), headings.map { md.substring(it.start, it.end) })
        assertTrue(tokens.any { it.kind == HighlightKind.Punctuation && md.substring(it.start, it.end) == "- " })
        assertTrue(tokens.any { it.kind == HighlightKind.Punctuation && md.substring(it.start, it.end) == "1.\t" })
        assertTrue(tokens.any { it.kind == HighlightKind.StringLiteral && md.substring(it.start, it.end) == "`code`" })
        assertTrue(tokens.any { it.kind == HighlightKind.StringLiteral && md.substring(it.start, it.end) == "`y`" })
        assertTrue(tokens.none { it.kind == HighlightKind.StringLiteral && md.substring(it.start, it.end) == "`x" })
        assertFalse(tokens.any { it.kind == HighlightKind.Heading && md.substring(it.start, it.end).startsWith("#######") })
    }

    @Test
    fun sqlKeywordsMatchIgnoringCaseWithoutMatchingPrefixes() {
        val sql = "SeLeCt value FrOm tbl WhErE x = 'from' selectx"
        val tokens = SyntaxHighlighter.tokenize(sql, CodeLanguage.Sql)
        val keywords = tokens.filter { it.kind == HighlightKind.Keyword }.map { sql.substring(it.start, it.end) }
        assertEquals(listOf("SeLeCt", "FrOm", "WhErE"), keywords)
    }

    @Test
    fun literalReplaceHandlesAdjacentAndMissingMatches() {
        assertEquals("Xa", SyntaxHighlighter.replaceAll("aaa", "aa", "X"))
        assertEquals("abc", SyntaxHighlighter.replaceAll("abc", "zz", "X"))
        assertEquals("$1\\n", SyntaxHighlighter.replaceAll("a", "a", "$1\\n"))
    }

    @Test
    fun markdownParsesOrderedListTabsHeadingsAndTableEdges() {
        val md = "1.\tTab item\n2.  Two spaces\n\n#\tHeading\n\n####### not heading\n\n" +
            "| a | b |\n| :---: | --- |\n| 1 | 2 |\n"
        val blocks = MarkdownEngine.parse(md)
        val bullet = blocks.filterIsInstance<MdBlock.Bullet>().single()
        assertTrue(bullet.ordered)
        assertEquals(listOf("Tab item", "Two spaces"), bullet.items)
        assertEquals(MdBlock.Heading(1, "Heading"), blocks.filterIsInstance<MdBlock.Heading>().single())
        assertEquals(MdBlock.Paragraph("####### not heading"), blocks.filterIsInstance<MdBlock.Paragraph>().single())
        val table = blocks.filterIsInstance<MdBlock.Table>().single()
        assertEquals(listOf("a", "b"), table.headers)
        assertEquals(listOf(listOf("1", "2")), table.rows)

        val invalid = MarkdownEngine.parse("| a | b |\n| - | - |\n")
        assertTrue(invalid.none { it is MdBlock.Table })
    }

    @Test
    fun markdownHtmlEscapesInSinglePass() {
        val html = MarkdownEngine.renderHtml("A & B <tag> \"q\"")
        assertTrue(html.contains("<p>A &amp; B &lt;tag&gt; &quot;q&quot;</p>"))
    }

    @Test
    fun diffKeepsLineNumbersWithCommonPrefixAndSuffix() {
        val old = listOf("alpha", "beta", "gamma", "delta", "epsilon")
        val new = listOf("alpha", "beta", "GAMMA", "delta", "epsilon", "zeta")
        val diff = DiffEngine.diffLines(old.joinToString("\n"), new.joinToString("\n"))
        val same = diff.filter { it.kind == DiffKind.Same }
        assertEquals(
            listOf(1 to 1, 2 to 2, 4 to 4, 5 to 5),
            same.map { it.oldLine to it.newLine },
        )
        val removed = diff.single { it.kind == DiffKind.Removed }
        assertEquals(3, removed.oldLine)
        assertEquals(listOf(3, 6), diff.filter { it.kind == DiffKind.Added }.map { it.newLine })
        assertEquals(DiffKind.Same, diff.first().kind)
        assertEquals(DiffKind.Added, diff.last().kind)
        assertEquals("zeta", diff.last().text)
    }

    @Test
    fun listComparerSingleParseMatchesSortedModes() {
        val result = ListComparer.compare("b\na\nb\nc", "c\nd\na", sort = true)
        assertEquals(listOf("b"), result.onlyA)
        assertEquals(listOf("d"), result.onlyB)
        assertEquals(listOf("a", "c"), result.common)
    }

    @Test
    fun wordFrequencyKeepsFirstAppearanceOrderOnTies() {
        val rows = TextWorkspace.wordFrequency("b a b c a")
        assertEquals(listOf("b" to 2, "a" to 2, "c" to 1), rows.map { it.value to it.count })
    }

    @Test
    fun codecEdgesRoundTripAfterTableOptimizations() {
        assertEquals("中 文", TextCodec.urlDecode("%E4%B8%AD+%E6%96%87"))
        assertEquals("a%2Gb%", TextCodec.urlDecode("a%2Gb%"))
        assertEquals("%E4%B8%AD", TextCodec.urlEncode("中"))
        assertEquals("a+b", TextCodec.urlEncode("a b", spaceAsPlus = true))
        assertEquals("&<>\"", HtmlCodec.decode("&amp;&lt;&gt;&quot;"))
        assertEquals("A", HtmlCodec.decode("&#x41;"))
        assertEquals("中", HtmlCodec.decode("&#20013;"))
        assertEquals("中文,.", TextCodec.chinesePunctuationToEnglish("中文，。"))
    }
}
