package cn.wait.qraft.mobile.core.engines

/** 文本比较、列表比对与重复行检测。 */

enum class DiffKind { Same, Added, Removed }

data class DiffLine(
    val kind: DiffKind,
    val text: String,
    val oldLine: Int?,
    val newLine: Int?,
)

object DiffEngine {
    private const val MAX_DP_CELLS = 2_500_000

    fun diffLines(
        oldText: String,
        newText: String,
        ignoreCase: Boolean = false,
        ignoreWhitespace: Boolean = false,
    ): List<DiffLine> {
        fun normalize(line: String): String {
            var value = line
            if (ignoreWhitespace) value = value.trim().replace(Regex("\\s+"), " ")
            if (ignoreCase) value = value.lowercase()
            return value
        }
        val oldLines = oldText.lines()
        val newLines = newText.lines()
        if (oldLines.size.toLong() * newLines.size > MAX_DP_CELLS) {
            return fallback(oldLines, newLines)
        }
        val a = oldLines.map(::normalize)
        val b = newLines.map(::normalize)
        val n = a.size
        val m = b.size
        val dp = Array(n + 1) { IntArray(m + 1) }
        for (i in n - 1 downTo 0) {
            for (j in m - 1 downTo 0) {
                dp[i][j] = if (a[i] == b[j]) dp[i + 1][j + 1] + 1 else maxOf(dp[i + 1][j], dp[i][j + 1])
            }
        }
        val result = mutableListOf<DiffLine>()
        var i = 0
        var j = 0
        while (i < n && j < m) {
            when {
                a[i] == b[j] -> {
                    result.add(DiffLine(DiffKind.Same, oldLines[i], i + 1, j + 1))
                    i++
                    j++
                }
                dp[i + 1][j] >= dp[i][j + 1] -> {
                    result.add(DiffLine(DiffKind.Removed, oldLines[i], i + 1, null))
                    i++
                }
                else -> {
                    result.add(DiffLine(DiffKind.Added, newLines[j], null, j + 1))
                    j++
                }
            }
        }
        while (i < n) {
            result.add(DiffLine(DiffKind.Removed, oldLines[i], i + 1, null))
            i++
        }
        while (j < m) {
            result.add(DiffLine(DiffKind.Added, newLines[j], null, j + 1))
            j++
        }
        return result
    }

    /** 超大文本退化为前缀/后缀相同的行对齐，中间区域整体替换。 */
    private fun fallback(oldLines: List<String>, newLines: List<String>): List<DiffLine> {
        val result = mutableListOf<DiffLine>()
        var prefix = 0
        while (prefix < oldLines.size && prefix < newLines.size && oldLines[prefix] == newLines[prefix]) {
            result.add(DiffLine(DiffKind.Same, oldLines[prefix], prefix + 1, prefix + 1))
            prefix++
        }
        var suffix = 0
        while (
            suffix < oldLines.size - prefix &&
            suffix < newLines.size - prefix &&
            oldLines[oldLines.lastIndex - suffix] == newLines[newLines.lastIndex - suffix]
        ) {
            suffix++
        }
        for (i in prefix until oldLines.size - suffix) {
            result.add(DiffLine(DiffKind.Removed, oldLines[i], i + 1, null))
        }
        for (j in prefix until newLines.size - suffix) {
            result.add(DiffLine(DiffKind.Added, newLines[j], null, j + 1))
        }
        for (k in suffix - 1 downTo 0) {
            val oi = oldLines.size - 1 - k
            val ni = newLines.size - 1 - k
            result.add(DiffLine(DiffKind.Same, oldLines[oi], oi + 1, ni + 1))
        }
        return result
    }

    fun unified(diff: List<DiffLine>, context: Int = 2): String = buildString {
        var lastShown = -1
        diff.forEachIndexed { index, line ->
            val interesting = line.kind != DiffKind.Same
            if (interesting && index - lastShown > context + 1) {
                append("@@ … @@\n")
            }
            if (interesting) {
                append(if (line.kind == DiffKind.Added) "+ " else "- ")
                append(line.text)
                append('\n')
                lastShown = index
            }
        }
    }
}

data class ListCompareResult(
    val onlyA: List<String>,
    val onlyB: List<String>,
    val common: List<String>,
)

object ListComparer {
    fun compare(
        a: String,
        b: String,
        ignoreCase: Boolean = false,
        trim: Boolean = true,
        keepEmpty: Boolean = false,
        sort: Boolean = false,
    ): ListCompareResult {
        fun parse(text: String): List<String> = text.lines()
            .map { if (trim) it.trim() else it }
            .filter { keepEmpty || it.isNotEmpty() }
            .map { if (ignoreCase) it.lowercase() else it }

        val listA = parse(a)
        val listB = parse(b)
        val setA = listA.toSet()
        val setB = listB.toSet()
        val onlyA = listA.filter { it !in setB }.distinct()
        val onlyB = listB.filter { it !in setA }.distinct()
        val common = listA.filter { it in setB }.distinct()
        return ListCompareResult(
            onlyA = if (sort) onlyA.sorted() else onlyA,
            onlyB = if (sort) onlyB.sorted() else onlyB,
            common = if (sort) common.sorted() else common,
        )
    }
}

data class DuplicateGroup(val line: String, val count: Int)

data class DuplicateResult(
    val totalLines: Int,
    val uniqueLines: Int,
    val duplicateLineCount: Int,
    val groups: List<DuplicateGroup>,
    val deduped: String,
)

object DuplicateDetector {
    fun analyze(
        text: String,
        ignoreCase: Boolean = false,
        trim: Boolean = true,
        keepFirst: Boolean = true,
    ): DuplicateResult {
        val lines = text.lines()
        val keys = lines.map { line ->
            var value = line
            if (trim) value = value.trim()
            if (ignoreCase) value = value.lowercase()
            value
        }
        val counts = LinkedHashMap<String, Int>()
        keys.forEach { counts[it] = (counts[it] ?: 0) + 1 }
        val groups = counts.filter { it.value > 1 }
            .map { DuplicateGroup(it.key, it.value) }
            .sortedByDescending { it.count }
        val seen = HashSet<String>()
        val deduped = if (keepFirst) {
            lines.filterIndexed { index, _ -> seen.add(keys[index]) }
        } else {
            lines.indices.reversed().filter { seen.add(keys[it]) }.reversed().map { lines[it] }
        }
        return DuplicateResult(
            totalLines = lines.size,
            uniqueLines = counts.size,
            duplicateLineCount = lines.size - counts.size,
            groups = groups,
            deduped = deduped.joinToString("\n"),
        )
    }
}
