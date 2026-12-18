package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MdBlock
import cn.wait.qraft.mobile.core.engines.SqlFormatter
import cn.wait.qraft.mobile.core.engines.TomlFormatter
import cn.wait.qraft.mobile.core.engines.XmlFormatter
import cn.wait.qraft.mobile.core.engines.YamlFormatter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FormatAndMarkdownTest {
    @Test
    fun xmlMinifyKeepsTextWhitespaceCommentsAndCdata() {
        val input = "<root>\n  <a> x  y </a>\n  <!-- keep -->\n  <![CDATA[ a > b ]]>\n  <b/>\n</root>"
        val minified = XmlFormatter.minify(input)
        assertEquals("<root><a> x  y </a><!-- keep --><![CDATA[ a > b ]]><b/></root>", minified)
    }

    @Test
    fun sqlFormatterKeepsFunctionArgsInlineAndSpacesOperators() {
        val formatted = SqlFormatter.format(
            "select coalesce(a,b), c from t where id=1 and name<>'x' group by id order by id",
        )
        assertEquals(
            "SELECT coalesce(a, b),\nc\nFROM t\nWHERE id = 1 AND name <> 'x'\nGROUP BY id\nORDER BY id",
            formatted,
        )
        val insert = SqlFormatter.format("insert into t(a,b) values(1,2);")
        assertEquals("INSERT INTO t(a, b)\nVALUES (1, 2);", insert)
        val joins = SqlFormatter.format("select a from t left join u on t.id=u.id inner join v on v.id=t.id")
        assertTrue(joins.contains("\nLEFT JOIN u"))
        assertTrue(joins.contains("\nINNER JOIN v"))
        assertTrue(joins.contains("ON t.id = u.id"))
    }

    @Test
    fun yamlFormatterPreservesBlockScalarsAndIsIdempotent() {
        val input = "root:\n    child: 1\n    script: |\n        echo hi\n        echo # keep\n    after: true\n"
        val formatted = YamlFormatter.format(input)
        assertEquals(
            "root:\n  child: 1\n  script: |\n      echo hi\n      echo # keep\n  after: true",
            formatted,
        )
        assertEquals(formatted, YamlFormatter.format(formatted))
        val minified = YamlFormatter.minify("# top\n\nroot:\n  # note\n  script: |\n    echo # keep\n    echo y\n  after: true\n")
        assertFalse(minified.contains("# top"))
        assertFalse(minified.contains("# note"))
        assertTrue(minified.contains("echo # keep"))
    }

    @Test
    fun tomlFormatterNormalizesHeadersAssignmentsAndMultilineStrings() {
        val input = "[ a . b ] # table\n\"a=b\"=1 # note\narr = [\n  1,\n  2,\n]\nmultiline = \"\"\"\n# not comment\nname = keep\"\"\"\nplain = 'x=y' # inline\n\n# standalone\n"
        val formatted = TomlFormatter.format(input)
        assertTrue(formatted.startsWith("[a.b] # table\n\"a=b\" = 1 # note\n"))
        assertTrue(formatted.contains("multiline = \"\"\"\n# not comment\nname = keep\"\"\""))
        assertTrue(formatted.contains("plain = 'x=y' # inline"))
        assertEquals(formatted, TomlFormatter.format(formatted))
        val minified = TomlFormatter.minify(formatted)
        assertFalse(minified.contains("# standalone"))
        assertTrue(minified.contains("# not comment"))
        assertTrue(minified.contains("\"a=b\" = 1 # note"))
    }

    @Test
    fun markdownTablesTasksStrikethroughAndSafeLinks() {
        val markdown = """
            | Name | Value |
            | --- | ---: |
            | a | **1** |
            | b \| c | 2 |

            - [x] done
            - [ ] todo

            ~~gone~~ and [site](https://example.com) ![logo](https://example.com/a.png)
        """.trimIndent()
        val blocks = MarkdownEngine.parse(markdown)
        val table = blocks.filterIsInstance<MdBlock.Table>().single()
        assertEquals(listOf("Name", "Value"), table.headers)
        assertEquals(listOf("a", "**1**"), table.rows[0])
        assertEquals(listOf("b | c", "2"), table.rows[1])
        val tasks = blocks.filterIsInstance<MdBlock.Bullet>().single()
        assertEquals(listOf("done", "todo"), tasks.items)
        assertEquals(listOf(true, false), tasks.taskStates)

        val html = MarkdownEngine.renderHtml(markdown)
        assertTrue(html.contains("<table>"))
        assertTrue(html.contains("<th>Name</th>"))
        assertTrue(html.contains("<strong>1</strong>"))
        assertTrue(html.contains("<del>gone</del>"))
        assertTrue(html.contains("href=\"https://example.com\""))
        assertTrue(html.contains("src=\"https://example.com/a.png\""))
        assertTrue(html.contains("type=\"checkbox\" disabled checked"))
        assertTrue(html.contains("type=\"checkbox\" disabled>"))

        val unsafe = MarkdownEngine.renderHtml("[click](javascript:alert(1))")
        assertFalse(unsafe.contains("javascript:"))
        assertTrue(unsafe.contains("<p>click"))
        assertEquals("gone", MarkdownEngine.annotated("~~gone~~").text)
    }
}
