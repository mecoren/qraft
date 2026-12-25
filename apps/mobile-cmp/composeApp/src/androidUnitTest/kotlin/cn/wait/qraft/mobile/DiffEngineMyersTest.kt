package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.DiffEngine
import cn.wait.qraft.mobile.core.engines.DiffKind
import cn.wait.qraft.mobile.core.engines.DiffLine
import kotlin.random.Random
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DiffEngineMyersTest {
    private fun lcsLength(a: List<String>, b: List<String>): Int {
        val dp = Array(a.size + 1) { IntArray(b.size + 1) }
        for (i in a.indices.reversed()) {
            for (j in b.indices.reversed()) {
                dp[i][j] = if (a[i] == b[j]) dp[i + 1][j + 1] + 1 else maxOf(dp[i + 1][j], dp[i][j + 1])
            }
        }
        return dp[0][0]
    }

    private fun assertValidDiff(oldLines: List<String>, newLines: List<String>, diff: List<DiffLine>) {
        assertEquals(oldLines, diff.filter { it.kind != DiffKind.Added }.map { it.text })
        assertEquals(newLines, diff.filter { it.kind != DiffKind.Removed }.map { it.text })
        assertEquals(lcsLength(oldLines, newLines), diff.count { it.kind == DiffKind.Same })
        var oldCursor = 1
        var newCursor = 1
        diff.forEach { line ->
            when (line.kind) {
                DiffKind.Same -> {
                    assertEquals(oldCursor, line.oldLine)
                    assertEquals(newCursor, line.newLine)
                    oldCursor++
                    newCursor++
                }
                DiffKind.Removed -> {
                    assertEquals(oldCursor, line.oldLine)
                    assertEquals(null, line.newLine)
                    oldCursor++
                }
                DiffKind.Added -> {
                    assertEquals(null, line.oldLine)
                    assertEquals(newCursor, line.newLine)
                    newCursor++
                }
            }
        }
        assertEquals(oldLines.size + 1, oldCursor)
        assertEquals(newLines.size + 1, newCursor)
    }

    @Test
    fun myersScriptIsMinimalAndReconstructsBothSides() {
        val random = Random(20261225)
        val alphabet = listOf("alpha", "beta", "gamma", "delta", "epsilon", "zeta", "", "same")
        repeat(300) {
            val n = random.nextInt(1, 28)
            val m = random.nextInt(1, 28)
            val oldLines = List(n) { alphabet[random.nextInt(alphabet.size)] }
            val newLines = List(m) { alphabet[random.nextInt(alphabet.size)] }
            val diff = DiffEngine.diffLines(oldLines.joinToString("\n"), newLines.joinToString("\n"))
            assertValidDiff(oldLines, newLines, diff)
        }
    }

    @Test
    fun myersScriptMatchesReferenceWhenBlocksAreReordered() {
        val random = Random(77)
        val alphabet = listOf("a", "b", "c", "d", "e")
        repeat(120) {
            val oldLines = List(random.nextInt(1, 24)) { alphabet[random.nextInt(alphabet.size)] }
            val newLines = oldLines.shuffled(random)
            val diff = DiffEngine.diffLines(oldLines.joinToString("\n"), newLines.joinToString("\n"))
            assertValidDiff(oldLines, newLines, diff)
        }
    }

    @Test(timeout = 10_000)
    fun largeReorderedBlockKeepsLineLevelDiffInsteadOfDegrading() {
        val oldLines = List(3000) { "line $it" }
        val newLines = oldLines.drop(400) + oldLines.take(400)
        val diff = DiffEngine.diffLines(oldLines.joinToString("\n"), newLines.joinToString("\n"))
        assertValidDiff(oldLines, newLines, diff)
        assertEquals(2600, diff.count { it.kind == DiffKind.Same })
        assertEquals(400, diff.count { it.kind == DiffKind.Removed })
        assertEquals(400, diff.count { it.kind == DiffKind.Added })
    }

    @Test(timeout = 10_000)
    fun largeUniqueBlockReplacementDoesNotAllocateQuadraticTable() {
        val oldLines = List(4000) { "old $it" }
        val newLines = List(4000) { "new $it" }
        val diff = DiffEngine.diffLines(oldLines.joinToString("\n"), newLines.joinToString("\n"))
        assertEquals(8000, diff.size)
        assertEquals(4000, diff.count { it.kind == DiffKind.Removed })
        assertEquals(4000, diff.count { it.kind == DiffKind.Added })
        assertEquals(0, diff.count { it.kind == DiffKind.Same })
    }

    @Test(timeout = 10_000)
    fun longLineWordSpansUseMyersBeyondOldDpLimit() {
        val oldTokens = List(1500) { "w$it" }
        val newTokens = oldTokens.drop(100) + oldTokens.take(100)
        val oldLine = oldTokens.joinToString(" ")
        val newLine = newTokens.joinToString(" ")
        val diff = DiffEngine.diffLines(oldLine, newLine)
        val removed = diff.single { it.kind == DiffKind.Removed }
        val added = diff.single { it.kind == DiffKind.Added }
        assertEquals(1, removed.spans.size)
        assertEquals(
            oldTokens.take(100).joinToString(" "),
            oldLine.substring(removed.spans.single().start, removed.spans.single().end).trim(),
        )
        assertEquals(1, added.spans.size)
        assertEquals(
            newTokens.takeLast(100).joinToString(" "),
            newLine.substring(added.spans.single().start, added.spans.single().end).trim(),
        )
        assertEquals(100, removed.spans.single().let { oldLine.substring(it.start, it.end).trim().split(" ").size })
    }

    @Test(timeout = 5_000)
    fun veryLargeReorderedFileKeepsLineLevelDiffWithinBudget() {
        val oldLines = List(20000) { "line $it" }
        val newLines = oldLines.drop(500) + oldLines.take(500)
        val diff = DiffEngine.diffLines(oldLines.joinToString("\n"), newLines.joinToString("\n"))
        assertEquals(19500, diff.count { it.kind == DiffKind.Same })
        assertEquals(500, diff.count { it.kind == DiffKind.Removed })
        assertEquals(500, diff.count { it.kind == DiffKind.Added })
        assertEquals(20500, diff.size)
    }

    @Test
    fun identicalTextWithIgnoreFlagsProducesSingleSameLine() {
        val diff = DiffEngine.diffLines("a  b", "A B", ignoreCase = true, ignoreWhitespace = true)
        assertEquals(1, diff.size)
        assertEquals(DiffKind.Same, diff.single().kind)
        assertTrue(diff.single().spans.isEmpty())
    }
}
