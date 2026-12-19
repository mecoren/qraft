package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.DiffEngine
import cn.wait.qraft.mobile.core.engines.DiffKind
import cn.wait.qraft.mobile.core.engines.DiffSpan
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DiffWorkspaceTest {
    @Test
    fun wordSpansHighlightOnlyChangedTokens() {
        val diff = DiffEngine.diffLines("hello world", "hello qraft")
        val removed = diff.single { it.kind == DiffKind.Removed }
        val added = diff.single { it.kind == DiffKind.Added }
        assertEquals(listOf(DiffSpan(6, 11)), removed.spans)
        assertEquals(listOf(DiffSpan(6, 11)), added.spans)
        assertEquals("world", removed.text.substring(removed.spans.single().start, removed.spans.single().end))
        assertEquals("qraft", added.text.substring(added.spans.single().start, added.spans.single().end))
    }

    @Test
    fun wordSpansTreatCjkPerCharacterAndKeepPunctuation() {
        val cjk = DiffEngine.diffLines("你好世界", "你好Qraft")
        val oldCjk = cjk.single { it.kind == DiffKind.Removed }
        val newCjk = cjk.single { it.kind == DiffKind.Added }
        assertEquals(listOf(DiffSpan(2, 4)), oldCjk.spans)
        assertEquals(listOf(DiffSpan(2, 7)), newCjk.spans)

        val punctuation = DiffEngine.diffLines("a, b!", "a, c!")
        val oldPunctuation = punctuation.single { it.kind == DiffKind.Removed }
        val newPunctuation = punctuation.single { it.kind == DiffKind.Added }
        assertEquals(listOf(DiffSpan(3, 4)), oldPunctuation.spans)
        assertEquals(listOf(DiffSpan(3, 4)), newPunctuation.spans)
    }

    @Test
    fun identicalTextsProduceNoPatch() {
        val diff = DiffEngine.diffLines("same\nlines", "same\nlines")
        assertTrue(diff.all { it.kind == DiffKind.Same && it.spans.isEmpty() })
        assertEquals("", DiffEngine.unified(diff))
    }

    @Test
    fun unifiedPatchIncludesHeadersHunksAndContext() {
        val diff = DiffEngine.diffLines(
            "a\nb\nc\nd\ne\nf",
            "a\nb\nc\nD\ne\nf",
        )
        val expected = """
            --- a
            +++ b
            @@ -2,5 +2,5 @@
             b
             c
            -d
            +D
             e
             f
        """.trimIndent()
        assertEquals(expected, DiffEngine.unified(diff, context = 2))
        assertEquals(
            "--- old.txt\n+++ new.txt\n@@ -4,1 +4,1 @@\n-d\n+D",
            DiffEngine.unified(diff, context = 0, oldName = "old.txt", newName = "new.txt"),
        )
    }

    @Test
    fun unifiedPatchHandlesPureInsertionAndDeletion() {
        val insertion = DiffEngine.unified(DiffEngine.diffLines("a", "a\nb"), context = 1)
        assertEquals(
            "--- a\n+++ b\n@@ -1,1 +1,2 @@\n a\n+b",
            insertion,
        )
        val deletion = DiffEngine.unified(DiffEngine.diffLines("a\nb", "a"), context = 1)
        assertEquals(
            "--- a\n+++ b\n@@ -1,2 +1,1 @@\n a\n-b",
            deletion,
        )
    }

    @Test
    fun unifiedPatchSplitsDistantChangesIntoSeparateHunks() {
        val old = (1..20).joinToString("\n") { "line $it" }
        val new = (1..20).joinToString("\n") {
            when (it) {
                2 -> "line two"
                18 -> "line eighteen"
                else -> "line $it"
            }
        }
        val patch = DiffEngine.unified(DiffEngine.diffLines(old, new), context = 1)
        assertEquals(2, patch.lines().count { it.startsWith("@@") })
        assertTrue(patch.contains("-line 2\n+line two"))
        assertTrue(patch.contains("-line 18\n+line eighteen"))
        assertFalse(patch.contains("line 10"))
    }

    @Test
    fun ignoreFlagsNormalizeMatching() {
        val diff = DiffEngine.diffLines(
            "Hello   World",
            "hello world",
            ignoreCase = true,
            ignoreWhitespace = true,
        )
        assertEquals(1, diff.size)
        assertEquals(DiffKind.Same, diff.single().kind)
        assertTrue(diff.single().spans.isEmpty())
        assertEquals("", DiffEngine.unified(diff))

        val strict = DiffEngine.diffLines("Hello   World", "hello world")
        assertEquals(1, strict.count { it.kind == DiffKind.Removed })
        assertEquals(1, strict.count { it.kind == DiffKind.Added })
    }

    @Test
    fun largeDiffKeepsAllLinesWithoutTruncation() {
        val old = (0 until 500).joinToString("\n") { "line $it" }
        val new = (0 until 500).joinToString("\n") { if (it == 250) "line 250 changed" else "line $it" }
        val diff = DiffEngine.diffLines(old, new)
        assertEquals(501, diff.size)
        assertEquals(1, diff.count { it.kind == DiffKind.Removed })
        assertEquals(1, diff.count { it.kind == DiffKind.Added })
        val added = diff.single { it.kind == DiffKind.Added }
        assertEquals(listOf(DiffSpan(8, 16)), added.spans)
        assertEquals(1, DiffEngine.unified(diff, context = 1).lines().count { it.startsWith("@@") })
    }
}
