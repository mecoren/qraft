package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.CodeLanguage
import cn.wait.qraft.mobile.core.engines.HighlightKind
import cn.wait.qraft.mobile.core.engines.SyntaxHighlighter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SyntaxHighlighterTest {
    @Test
    fun jsonHighlightsKeysStringsNumbersAndKeywords() {
        val text = "{\"name\": \"Qraft\", \"count\": 46, \"ok\": true, \"none\": null}"
        val tokens = SyntaxHighlighter.tokenize(text, CodeLanguage.Json)
        assertTrue(tokens.any { it.kind == HighlightKind.PropertyKey && text.substring(it.start, it.end) == "\"name\"" })
        assertTrue(tokens.any { it.kind == HighlightKind.StringLiteral && text.substring(it.start, it.end) == "\"Qraft\"" })
        assertTrue(tokens.any { it.kind == HighlightKind.NumberLiteral && text.substring(it.start, it.end) == "46" })
        assertTrue(tokens.any { it.kind == HighlightKind.Keyword && text.substring(it.start, it.end) == "true" })
        assertTrue(tokens.any { it.kind == HighlightKind.Keyword && text.substring(it.start, it.end) == "null" })
        assertValidTokens(text, tokens)
    }

    @Test
    fun xmlHighlightsTagsAttributesCommentsAndEntities() {
        val text = "<!-- note -->\n<root id=\"1\">A &amp; B</root>"
        val tokens = SyntaxHighlighter.tokenize(text, CodeLanguage.Xml)
        assertTrue(tokens.any { it.kind == HighlightKind.Comment })
        assertTrue(tokens.any { it.kind == HighlightKind.Tag && text.substring(it.start, it.end) == "root" })
        assertTrue(tokens.any { it.kind == HighlightKind.PropertyKey && text.substring(it.start, it.end) == "id" })
        assertTrue(tokens.any { it.kind == HighlightKind.StringLiteral && text.substring(it.start, it.end) == "\"1\"" })
        assertTrue(tokens.any { it.kind == HighlightKind.StringLiteral && text.substring(it.start, it.end) == "&amp;" })
        assertValidTokens(text, tokens)
    }

    @Test
    fun codeLanguagesHighlightCommentsStringsAndKeywords() {
        val kotlin = "// note\nfun main() { val x = \"hi\"; println(42) }"
        val ktTokens = SyntaxHighlighter.tokenize(kotlin, CodeLanguage.Kotlin)
        assertTrue(ktTokens.any { it.kind == HighlightKind.Comment })
        assertTrue(ktTokens.any { it.kind == HighlightKind.Keyword && kotlin.substring(it.start, it.end) == "fun" })
        assertTrue(ktTokens.any { it.kind == HighlightKind.StringLiteral })
        assertTrue(ktTokens.any { it.kind == HighlightKind.NumberLiteral && kotlin.substring(it.start, it.end) == "42" })
        assertValidTokens(kotlin, ktTokens)

        val sql = "select * from users -- all\nwhere id >= 10 and name = 'a''b'"
        val sqlTokens = SyntaxHighlighter.tokenize(sql, CodeLanguage.Sql)
        assertTrue(sqlTokens.any { it.kind == HighlightKind.Keyword && sql.substring(it.start, it.end) == "select" })
        assertTrue(sqlTokens.any { it.kind == HighlightKind.Comment })
        assertTrue(sqlTokens.any { it.kind == HighlightKind.StringLiteral && sql.substring(it.start, it.end) == "'a''b'" })
        assertValidTokens(sql, sqlTokens)
    }

    @Test
    fun markdownAndYamlHighlightStructure() {
        val markdown = "# Title\n\n- item `code`\n\n```kotlin\nfun x() = 1\n```"
        val mdTokens = SyntaxHighlighter.tokenize(markdown, CodeLanguage.Markdown)
        assertTrue(mdTokens.any { it.kind == HighlightKind.Heading && markdown.substring(it.start, it.end) == "# Title" })
        assertTrue(mdTokens.any { it.kind == HighlightKind.Punctuation })
        assertTrue(mdTokens.any { it.kind == HighlightKind.StringLiteral && markdown.substring(it.start, it.end) == "`code`" })
        assertTrue(mdTokens.any { it.kind == HighlightKind.CodeBlock })
        assertValidTokens(markdown, mdTokens)

        val yaml = "name: Qraft # comment\nport: 8080\nenabled: true"
        val yamlTokens = SyntaxHighlighter.tokenize(yaml, CodeLanguage.Yaml)
        assertTrue(yamlTokens.any { it.kind == HighlightKind.PropertyKey && yaml.substring(it.start, it.end) == "name" })
        assertTrue(yamlTokens.any { it.kind == HighlightKind.Comment })
        assertTrue(yamlTokens.any { it.kind == HighlightKind.NumberLiteral && yaml.substring(it.start, it.end) == "8080" })
        assertTrue(yamlTokens.any { it.kind == HighlightKind.Keyword && yaml.substring(it.start, it.end) == "true" })
        assertValidTokens(yaml, yamlTokens)
    }

    @Test
    fun detectsLanguageFromFileExtensionAndContent() {
        assertEquals(CodeLanguage.Json, SyntaxHighlighter.detectLanguage("data.json"))
        assertEquals(CodeLanguage.Kotlin, SyntaxHighlighter.detectLanguage("Main.kt"))
        assertEquals(CodeLanguage.Markdown, SyntaxHighlighter.detectLanguage("README.md"))
        assertEquals(CodeLanguage.Json, SyntaxHighlighter.detectLanguage("Untitled", "  {\"a\":1}"))
        assertEquals(CodeLanguage.Sql, SyntaxHighlighter.detectLanguage("Untitled", "SELECT * FROM t"))
        assertEquals(CodeLanguage.Plain, SyntaxHighlighter.detectLanguage("Untitled", "hello world"))
    }

    @Test
    fun literalFindAndReplaceHandlesSpecialReplacementCharacters() {
        val text = "foo Foo bar foo"
        assertEquals(3, SyntaxHighlighter.countMatches(text, "foo", ignoreCase = true))
        assertEquals(2, SyntaxHighlighter.countMatches(text, "foo"))
        assertEquals(0, SyntaxHighlighter.countMatches(text, ""))
        val replaced = SyntaxHighlighter.replaceAll(text, "foo", "$1 \\n")
        assertEquals("$1 \\n Foo bar $1 \\n", replaced)
        val caseReplaced = SyntaxHighlighter.replaceAll(text, "foo", "x", ignoreCase = true)
        assertEquals("x x bar x", caseReplaced)
        val original = "abc"
        assertEquals(original, SyntaxHighlighter.replaceAll(original, "", "x"))
    }

    private fun assertValidTokens(text: String, tokens: List<cn.wait.qraft.mobile.core.engines.HighlightToken>) {
        var lastEnd = 0
        tokens.forEach { token ->
            assertTrue("start out of range: $token", token.start in 0..text.length)
            assertTrue("end out of range: $token", token.end in token.start..text.length)
            assertFalse("empty token: $token", token.start == token.end)
            assertTrue("overlapping token: $token after $lastEnd", token.start >= lastEnd)
            lastEnd = token.end
        }
    }
}
