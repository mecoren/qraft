package cn.wait.qraft.mobile.core.engines

/** 文本比较、列表比对与重复行检测。 */

enum class DiffKind { Same, Added, Removed }

/** 行内词级差异区间（以原行字符索引计，`end` 不含）。 */
data class DiffSpan(val start: Int, val end: Int)

data class DiffLine(
    val kind: DiffKind,
    val text: String,
    val oldLine: Int?,
    val newLine: Int?,
    val spans: List<DiffSpan> = emptyList(),
)

object DiffEngine {
    private const val MAX_DP_CELLS = 2_500_000
    private val whitespaceRun = Regex("\\s+")

    fun diffLines(
        oldText: String,
        newText: String,
        ignoreCase: Boolean = false,
        ignoreWhitespace: Boolean = false,
    ): List<DiffLine> {
        val normalizeNeeded = ignoreCase || ignoreWhitespace
        fun normalize(line: String): String {
            var value = line
            if (ignoreWhitespace) value = whitespaceRun.replace(value.trim(), " ")
            if (ignoreCase) value = value.lowercase()
            return value
        }
        val oldLines = oldText.lines()
        val newLines = newText.lines()
        val a = if (normalizeNeeded) oldLines.map(::normalize) else oldLines
        val b = if (normalizeNeeded) newLines.map(::normalize) else newLines
        val n = a.size
        val m = b.size

        // 先剥离公共前后缀，只对真正变化的中段做 LCS，常见小改动的 DP 规模大幅缩小。
        var prefix = 0
        while (prefix < n && prefix < m && a[prefix] == b[prefix]) prefix++
        var suffix = 0
        while (suffix < n - prefix && suffix < m - prefix && a[n - 1 - suffix] == b[m - 1 - suffix]) suffix++
        val midN = n - prefix - suffix
        val midM = m - prefix - suffix
        if (midN.toLong() * midM > MAX_DP_CELLS) {
            return annotateWordSpans(fallback(oldLines, newLines), ignoreCase, ignoreWhitespace)
        }
        val dp = Array(midN + 1) { IntArray(midM + 1) }
        for (i in midN - 1 downTo 0) {
            val left = a[prefix + i]
            val row = dp[i]
            val next = dp[i + 1]
            for (j in midM - 1 downTo 0) {
                row[j] = if (left == b[prefix + j]) next[j + 1] + 1 else maxOf(next[j], row[j + 1])
            }
        }
        val result = ArrayList<DiffLine>(n + m)
        for (k in 0 until prefix) {
            result.add(DiffLine(DiffKind.Same, oldLines[k], k + 1, k + 1))
        }
        var i = 0
        var j = 0
        while (i < midN && j < midM) {
            when {
                a[prefix + i] == b[prefix + j] -> {
                    result.add(DiffLine(DiffKind.Same, oldLines[prefix + i], prefix + i + 1, prefix + j + 1))
                    i++
                    j++
                }
                dp[i + 1][j] >= dp[i][j + 1] -> {
                    result.add(DiffLine(DiffKind.Removed, oldLines[prefix + i], prefix + i + 1, null))
                    i++
                }
                else -> {
                    result.add(DiffLine(DiffKind.Added, newLines[prefix + j], null, prefix + j + 1))
                    j++
                }
            }
        }
        while (i < midN) {
            result.add(DiffLine(DiffKind.Removed, oldLines[prefix + i], prefix + i + 1, null))
            i++
        }
        while (j < midM) {
            result.add(DiffLine(DiffKind.Added, newLines[prefix + j], null, prefix + j + 1))
            j++
        }
        for (k in 0 until suffix) {
            val oldIndex = n - suffix + k
            val newIndex = m - suffix + k
            result.add(DiffLine(DiffKind.Same, oldLines[oldIndex], oldIndex + 1, newIndex + 1))
        }
        return annotateWordSpans(result, ignoreCase, ignoreWhitespace)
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

    /**
     * 生成标准 unified patch（`---`/`+++` 头、`@@` hunk 头与上下文行），无差异时返回空串。
     */
    fun unified(
        diff: List<DiffLine>,
        context: Int = 3,
        oldName: String = "a",
        newName: String = "b",
    ): String {
        if (diff.isEmpty()) return ""
        val changed = diff.indices.filter { diff[it].kind != DiffKind.Same }
        if (changed.isEmpty()) return ""
        val safeContext = context.coerceAtLeast(0)

        val oldBefore = IntArray(diff.size + 1)
        val newBefore = IntArray(diff.size + 1)
        var oldCursor = 1
        var newCursor = 1
        for (index in diff.indices) {
            oldBefore[index] = oldCursor
            newBefore[index] = newCursor
            when (diff[index].kind) {
                DiffKind.Same -> {
                    oldCursor++
                    newCursor++
                }
                DiffKind.Removed -> oldCursor++
                DiffKind.Added -> newCursor++
            }
        }
        oldBefore[diff.size] = oldCursor
        newBefore[diff.size] = newCursor

        val hunks = mutableListOf<IntRange>()
        for (index in changed) {
            val start = (index - safeContext).coerceAtLeast(0)
            val end = (index + safeContext).coerceAtMost(diff.lastIndex)
            val last = hunks.lastOrNull()
            if (last != null && start <= last.last + 1) {
                hunks[hunks.lastIndex] = last.first..maxOf(last.last, end)
            } else {
                hunks.add(start..end)
            }
        }

        return buildString {
            append("--- ").append(oldName).append('\n')
            append("+++ ").append(newName).append('\n')
            for (hunk in hunks) {
                val oldCount = hunk.count { diff[it].kind != DiffKind.Added }
                val newCount = hunk.count { diff[it].kind != DiffKind.Removed }
                val oldStart = if (oldCount == 0) oldBefore[hunk.first] - 1 else oldBefore[hunk.first]
                val newStart = if (newCount == 0) newBefore[hunk.first] - 1 else newBefore[hunk.first]
                append("@@ -").append(oldStart).append(',').append(oldCount)
                    .append(" +").append(newStart).append(',').append(newCount).append(" @@\n")
                for (index in hunk) {
                    val line = diff[index]
                    when (line.kind) {
                        DiffKind.Same -> append(' ').append(line.text)
                        DiffKind.Removed -> append('-').append(line.text)
                        DiffKind.Added -> append('+').append(line.text)
                    }
                    append('\n')
                }
            }
        }.trimEnd('\n')
    }

    /** 把连续变更块内成对的删除/新增行配对，计算行内词级差异区间。 */
    private fun annotateWordSpans(
        lines: List<DiffLine>,
        ignoreCase: Boolean,
        ignoreWhitespace: Boolean,
    ): List<DiffLine> {
        if (lines.isEmpty()) return lines
        val out = lines.toMutableList()
        var index = 0
        while (index < out.size) {
            if (out[index].kind == DiffKind.Same) {
                index++
                continue
            }
            val blockStart = index
            while (index < out.size && out[index].kind != DiffKind.Same) index++
            val removed = (blockStart until index).filter { out[it].kind == DiffKind.Removed }
            val added = (blockStart until index).filter { out[it].kind == DiffKind.Added }
            val pairs = minOf(removed.size, added.size)
            for (pair in 0 until pairs) {
                val oldIndex = removed[pair]
                val newIndex = added[pair]
                val (oldSpans, newSpans) = wordSpans(
                    out[oldIndex].text,
                    out[newIndex].text,
                    ignoreCase,
                    ignoreWhitespace,
                )
                if (oldSpans.isNotEmpty()) out[oldIndex] = out[oldIndex].copy(spans = oldSpans)
                if (newSpans.isNotEmpty()) out[newIndex] = out[newIndex].copy(spans = newSpans)
            }
        }
        return out
    }

    private data class WordToken(val text: String, val start: Int, val end: Int)

    /** 词级对比：字母/数字/下划线连成词，CJK 按字切分，空白按段，符号逐字符。 */
    private fun tokenizeLine(text: String): List<WordToken> {
        val tokens = mutableListOf<WordToken>()
        var i = 0
        while (i < text.length) {
            val ch = text[i]
            val start = i
            when {
                ch.isWhitespace() -> while (i < text.length && text[i].isWhitespace()) i++
                isWordChar(ch) -> while (i < text.length && isWordChar(text[i])) i++
                else -> i++
            }
            tokens.add(WordToken(text.substring(start, i), start, i))
        }
        return tokens
    }

    private fun isWordChar(ch: Char): Boolean =
        (Character.isLetterOrDigit(ch) || ch == '_') && !isCjk(ch)

    private fun isCjk(ch: Char): Boolean {
        val block = Character.UnicodeBlock.of(ch)
        return block == Character.UnicodeBlock.CJK_UNIFIED_IDEOGRAPHS ||
            block == Character.UnicodeBlock.CJK_UNIFIED_IDEOGRAPHS_EXTENSION_A ||
            block == Character.UnicodeBlock.HIRAGANA ||
            block == Character.UnicodeBlock.KATAKANA ||
            block == Character.UnicodeBlock.HANGUL_SYLLABLES
    }

    private fun wordSpans(
        oldText: String,
        newText: String,
        ignoreCase: Boolean,
        ignoreWhitespace: Boolean,
    ): Pair<List<DiffSpan>, List<DiffSpan>> {
        if (oldText == newText) return emptyList<DiffSpan>() to emptyList()
        val oldTokens = tokenizeLine(oldText)
        val newTokens = tokenizeLine(newText)
        fun normalized(text: String): String {
            var value = text
            if (ignoreWhitespace && value.isBlank()) value = " "
            if (ignoreCase) value = value.lowercase()
            return value
        }
        val a = oldTokens.map { normalized(it.text) }
        val b = newTokens.map { normalized(it.text) }
        val keepOld = BooleanArray(oldTokens.size)
        val keepNew = BooleanArray(newTokens.size)
        val n = a.size
        val m = b.size
        if (n.toLong() * m <= 250_000L) {
            val dp = Array(n + 1) { IntArray(m + 1) }
            for (i in n - 1 downTo 0) {
                for (j in m - 1 downTo 0) {
                    dp[i][j] = if (a[i] == b[j]) dp[i + 1][j + 1] + 1 else maxOf(dp[i + 1][j], dp[i][j + 1])
                }
            }
            var i = 0
            var j = 0
            while (i < n && j < m) {
                when {
                    a[i] == b[j] -> {
                        keepOld[i] = true
                        keepNew[j] = true
                        i++
                        j++
                    }
                    dp[i + 1][j] >= dp[i][j + 1] -> i++
                    else -> j++
                }
            }
        } else {
            var prefix = 0
            while (prefix < n && prefix < m && a[prefix] == b[prefix]) {
                keepOld[prefix] = true
                keepNew[prefix] = true
                prefix++
            }
            var suffix = 0
            while (suffix < n - prefix && suffix < m - prefix && a[n - 1 - suffix] == b[m - 1 - suffix]) {
                keepOld[n - 1 - suffix] = true
                keepNew[m - 1 - suffix] = true
                suffix++
            }
        }
        fun spans(tokens: List<WordToken>, keep: BooleanArray): List<DiffSpan> {
            val result = mutableListOf<DiffSpan>()
            var runStart = -1
            var runEnd = -1
            for (index in tokens.indices) {
                if (!keep[index]) {
                    if (runStart < 0) {
                        runStart = tokens[index].start
                        runEnd = tokens[index].end
                    } else if (tokens[index].start == runEnd) {
                        runEnd = tokens[index].end
                    } else {
                        result.add(DiffSpan(runStart, runEnd))
                        runStart = tokens[index].start
                        runEnd = tokens[index].end
                    }
                }
            }
            if (runStart >= 0) result.add(DiffSpan(runStart, runEnd))
            return result
        }
        return spans(oldTokens, keepOld) to spans(newTokens, keepNew)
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
    ): ListCompareResult {
        val left = parse(a, ignoreCase, trim, keepEmpty)
        val right = parse(b, ignoreCase, trim, keepEmpty)
        fun rows(keys: List<String>, source: ParsedList): List<String> {
            val values = keys.map { source.items.getValue(it) }
            return if (sort) values.sortedBy { it.lowercase() } else values
        }
        return ListCompareResult(
            onlyA = rows(left.order.filter { it !in right.items }, left),
            onlyB = rows(right.order.filter { it !in left.items }, right),
            common = rows(left.order.filter { it in right.items }, left),
        )
    }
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

        val keep = BooleanArray(lines.size)
        orphan.forEach { keep[it] = true }
        grouped.values.forEach { indices ->
            when {
                indices.size == 1 -> keep[indices.first()] = true
                uniqMode == UnduplicateMode.KeepFirst -> keep[indices.first()] = true
                uniqMode == UnduplicateMode.KeepLast -> keep[indices.last()] = true
                else -> Unit
            }
        }
        val deduped = ArrayList<String>(lines.size)
        for (index in lines.indices) {
            if (keep[index]) deduped.add(lines[index])
        }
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
