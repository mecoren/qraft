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

enum class ListCompareMode(val zh: String, val en: String) {
    Intersection("交集", "Intersection"),
    Union("并集", "Union"),
    OnlyA("仅 A", "Only A"),
    OnlyB("仅 B", "Only B"),
}

data class ListCountRow(val value: String, val count: Int)

data class ListCompareResult(
    val onlyA: List<String>,
    val onlyB: List<String>,
    val common: List<String>,
)

object ListComparer {
    private data class ParsedList(
        val order: List<String>,
        val items: Map<String, String>,
        val counts: Map<String, Int>,
    )

    private fun parse(text: String, ignoreCase: Boolean, trim: Boolean, keepEmpty: Boolean): ParsedList {
        val order = mutableListOf<String>()
        val items = LinkedHashMap<String, String>()
        val counts = LinkedHashMap<String, Int>()
        val lines = if (text.isEmpty()) emptyList() else text.replace("\r\n", "\n").split('\n')
        lines.forEach { line ->
            val raw = if (trim) line.trim() else line
            if (raw.isEmpty() && !keepEmpty) return@forEach
            val key = if (ignoreCase) raw.lowercase() else raw
            if (key !in items) {
                order.add(key)
                items[key] = raw
            }
            counts[key] = (counts[key] ?: 0) + 1
        }
        return ParsedList(order, items, counts)
    }

    /** 按模式输出交集/并集/单侧差集，并附带来源侧出现次数；大小写/首尾空白归一化后保留原始显示值。 */
    fun compareWithCounts(
        a: String,
        b: String,
        mode: ListCompareMode,
        ignoreCase: Boolean = false,
        trim: Boolean = true,
        keepEmpty: Boolean = false,
        sort: Boolean = false,
    ): List<ListCountRow> {
        val left = parse(a, ignoreCase, trim, keepEmpty)
        val right = parse(b, ignoreCase, trim, keepEmpty)
        val rows = when (mode) {
            ListCompareMode.Intersection -> left.order
                .filter { it in right.items }
                .map { ListCountRow(left.items.getValue(it), left.counts.getValue(it)) }
            ListCompareMode.Union -> {
                val merged = LinkedHashMap<String, ListCountRow>()
                left.order.forEach { key ->
                    merged[key] = ListCountRow(left.items.getValue(key), left.counts.getValue(key))
                }
                right.order.forEach { key ->
                    if (key !in merged) {
                        merged[key] = ListCountRow(right.items.getValue(key), right.counts.getValue(key))
                    }
                }
                merged.values.toList()
            }
            ListCompareMode.OnlyA -> left.order
                .filter { it !in right.items }
                .map { ListCountRow(left.items.getValue(it), left.counts.getValue(it)) }
            ListCompareMode.OnlyB -> right.order
                .filter { it !in left.items }
                .map { ListCountRow(right.items.getValue(it), right.counts.getValue(it)) }
        }
        return if (sort) rows.sortedBy { it.value.lowercase() } else rows
    }

    fun compare(
        a: String,
        b: String,
        ignoreCase: Boolean = false,
        trim: Boolean = true,
        keepEmpty: Boolean = false,
        sort: Boolean = false,
    ): ListCompareResult = ListCompareResult(
        onlyA = compareWithCounts(a, b, ListCompareMode.OnlyA, ignoreCase, trim, keepEmpty, sort).map { it.value },
        onlyB = compareWithCounts(a, b, ListCompareMode.OnlyB, ignoreCase, trim, keepEmpty, sort).map { it.value },
        common = compareWithCounts(a, b, ListCompareMode.Intersection, ignoreCase, trim, keepEmpty, sort).map { it.value },
    )
}

enum class DuplicateMatchMode(val zh: String, val en: String) {
    Line("整行", "Whole line"),
    Substring("子串", "Substring"),
}

enum class UnduplicateMode(val zh: String, val en: String) {
    KeepFirst("保留首次出现", "Keep first"),
    KeepLast("保留末次出现", "Keep last"),
    RemoveAll("全部移除", "Remove all"),
}

data class DuplicateGroup(val line: String, val count: Int)

data class DuplicateResult(
    val totalLines: Int,
    val uniqueLines: Int,
    val duplicateLineCount: Int,
    val groups: List<DuplicateGroup>,
    val deduped: String,
    val tableRows: List<DuplicateGroup> = emptyList(),
    val orphanLines: Int = 0,
)

object DuplicateDetector {
    fun analyze(
        text: String,
        ignoreCase: Boolean = false,
        trim: Boolean = true,
        keepFirst: Boolean = true,
    ): DuplicateResult = analyzeDetailed(
        text = text,
        ignoreCase = ignoreCase,
        trim = trim,
        mode = DuplicateMatchMode.Line,
        uniqMode = if (keepFirst) UnduplicateMode.KeepFirst else UnduplicateMode.KeepLast,
    )

    private fun substringCodePoints(text: String, offset: Int, length: Int): String {
        val safeOffset = offset.coerceAtLeast(0)
        if (length <= 0) return ""
        val codePoints = ArrayList<Int>(text.length)
        var i = 0
        while (i < text.length) {
            val c = text[i]
            val cp = if (c.isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()) {
                0x10000 + ((c.code - 0xD800) shl 10) + (text[i + 1].code - 0xDC00)
            } else {
                c.code
            }
            codePoints.add(cp)
            i += if (cp > 0xFFFF) 2 else 1
        }
        if (safeOffset >= codePoints.size) return ""
        val end = (safeOffset + length).coerceAtMost(codePoints.size)
        return buildString {
            for (index in safeOffset until end) {
                val cp = codePoints[index]
                if (cp <= 0xFFFF) append(cp.toChar()) else {
                    val v = cp - 0x10000
                    append((0xD800 + (v shr 10)).toChar())
                    append((0xDC00 + (v and 0x3FF)).toChar())
                }
            }
        }
    }

    /**
     * 整行/子串匹配 + 保留首次/保留末次/全部移除三种去重策略。
     * 子串模式下无有效子串的行为 orphan，不参与重复统计且去重时始终保留。
     */
    fun analyzeDetailed(
        text: String,
        ignoreCase: Boolean = false,
        trim: Boolean = true,
        mode: DuplicateMatchMode = DuplicateMatchMode.Line,
        offset: Int = 0,
        length: Int = 1,
        uniqMode: UnduplicateMode = UnduplicateMode.KeepFirst,
        includeUnique: Boolean = false,
    ): DuplicateResult {
        val lines = if (text.isEmpty()) emptyList() else text.replace("\r\n", "\n").split('\n')
        val grouped = LinkedHashMap<String, MutableList<Int>>()
        val orphan = mutableListOf<Int>()

        fun keyOf(line: String): String {
            var value = line
            if (trim) value = value.trim()
            if (ignoreCase) value = value.lowercase()
            return if (mode == DuplicateMatchMode.Substring) {
                substringCodePoints(value, offset, length)
            } else {
                value
            }
        }

        lines.forEachIndexed { index, line ->
            val key = keyOf(line)
            if (mode == DuplicateMatchMode.Substring && key.isEmpty()) {
                orphan.add(index)
                return@forEachIndexed
            }
            grouped.getOrPut(key) { mutableListOf() }.add(index)
        }

        val duplicates = grouped.entries
            .filter { it.value.size > 1 }
            .map { (key, indices) ->
                DuplicateGroup(
                    line = if (mode == DuplicateMatchMode.Substring) lines[indices.first()] else key,
                    count = indices.size,
                )
            }
            .sortedByDescending { it.count }
        val table = grouped.entries
            .filter { includeUnique || it.value.size > 1 }
            .map { (key, indices) ->
                DuplicateGroup(
                    line = if (mode == DuplicateMatchMode.Substring) lines[indices.first()] else key,
                    count = indices.size,
                )
            }

        val keep = mutableSetOf<Int>()
        keep.addAll(orphan)
        grouped.values.forEach { indices ->
            when {
                indices.size == 1 -> keep.add(indices.first())
                uniqMode == UnduplicateMode.KeepFirst -> keep.add(indices.first())
                uniqMode == UnduplicateMode.KeepLast -> keep.add(indices.last())
                else -> Unit
            }
        }
        val deduped = lines.indices.filter { it in keep }.map { lines[it] }
        val counted = grouped.values.sumOf { it.size }
        return DuplicateResult(
            totalLines = lines.size,
            uniqueLines = grouped.size,
            duplicateLineCount = counted - grouped.size,
            groups = duplicates,
            deduped = deduped.joinToString("\n"),
            tableRows = table,
            orphanLines = orphan.size,
        )
    }
}
