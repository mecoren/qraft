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
    private val whitespaceRun = Regex("\\s+")

    /** 单次中段搜索的最大编辑深度：超过后按整段替换处理，避免超大且几乎完全不同的文本退化到 O(n²)。 */
    private const val MAX_BISECT_D = 2048

    /** 差异任务：range 表示待比较区间，suffix 表示递归后要补发的公共尾行。 */
    private sealed interface Task {
        class Range(val aStart: Int, val aEnd: Int, val bStart: Int, val bEnd: Int) : Task
        class Suffix(val aStart: Int, val bStart: Int, val count: Int) : Task
    }

    fun diffLines(
        oldText: String,
        newText: String,
        ignoreCase: Boolean = false,
        ignoreWhitespace: Boolean = false,
    ): List<DiffLine> {
        val normalizeNeeded = ignoreCase || ignoreWhitespace
        val oldLines = oldText.lines()
        val newLines = newText.lines()
        val a = if (normalizeNeeded) oldLines.map { normalizeLine(it, ignoreCase, ignoreWhitespace) } else oldLines
        val b = if (normalizeNeeded) newLines.map { normalizeLine(it, ignoreCase, ignoreWhitespace) } else newLines
        val lineIds = HashMap<String, Int>(a.size + b.size)
        val aIds = internIds(a, lineIds)
        val bIds = internIds(b, lineIds)
        val result = ArrayList<DiffLine>(a.size + b.size)
        myers(
            aIds,
            0,
            aIds.size,
            bIds,
            0,
            bIds.size,
            onSame = { i, j -> result.add(DiffLine(DiffKind.Same, oldLines[i], i + 1, j + 1)) },
            onDelete = { i -> result.add(DiffLine(DiffKind.Removed, oldLines[i], i + 1, null)) },
            onInsert = { j -> result.add(DiffLine(DiffKind.Added, newLines[j], null, j + 1)) },
        )
        return annotateWordSpans(result, ignoreCase, ignoreWhitespace)
    }

    private fun normalizeLine(line: String, ignoreCase: Boolean, ignoreWhitespace: Boolean): String {
        var value = line
        if (ignoreWhitespace) value = whitespaceRun.replace(value.trim(), " ")
        if (ignoreCase) value = value.lowercase()
        return value
    }

    /** 新旧两侧共用同一张符号表，把行文本压缩为整数 id，Myers 内层只需比较整数。 */
    private fun internIds(lines: List<String>, ids: HashMap<String, Int>): IntArray {
        val out = IntArray(lines.size)
        for (index in lines.indices) {
            val line = lines[index]
            val existing = ids[line]
            out[index] = if (existing != null) {
                existing
            } else {
                val assigned = ids.size
                ids[line] = assigned
                assigned
            }
        }
        return out
    }

    /**
     * 线性空间 Myers 最短编辑脚本。
     *
     * 每层只保留 O(n+m) 的前向/后向对角向量，通过二分中点递归（显式栈避免深递归），
     * 时间复杂度 O((n+m)·D)，D 为编辑距离；常见小改动与整段替换都远快于 O(n·m) DP 表，
     * 且不再需要单元格数上限导致的粗粒度退化。
     */
    private inline fun myers(
        a: IntArray,
        aStart: Int,
        aEnd: Int,
        b: IntArray,
        bStart: Int,
        bEnd: Int,
        onSame: (Int, Int) -> Unit,
        onDelete: (Int) -> Unit,
        onInsert: (Int) -> Unit,
    ) {
        val stack = ArrayList<Task>()
        stack.add(Task.Range(aStart, aEnd, bStart, bEnd))
        while (stack.isNotEmpty()) {
            when (val task = stack.removeAt(stack.lastIndex)) {
                is Task.Suffix -> {
                    for (k in 0 until task.count) onSame(task.aStart + k, task.bStart + k)
                }
                is Task.Range -> {
                    var a0 = task.aStart
                    var a1 = task.aEnd
                    var b0 = task.bStart
                    var b1 = task.bEnd
                    while (a0 < a1 && b0 < b1 && a[a0] == b[b0]) {
                        onSame(a0, b0)
                        a0++
                        b0++
                    }
                    var suffix = 0
                    while (a0 < a1 - suffix && b0 < b1 - suffix && a[a1 - 1 - suffix] == b[b1 - 1 - suffix]) {
                        suffix++
                    }
                    val midAEnd = a1 - suffix
                    val midBEnd = b1 - suffix
                    val split = if (a0 < midAEnd && b0 < midBEnd) {
                        bisect(a, a0, midAEnd, b, b0, midBEnd)
                    } else {
                        null
                    }
                    val splitA = if (split != null) a0 + split[0] else -1
                    val splitB = if (split != null) b0 + split[1] else -1
                    if (split == null || (splitA == a0 && splitB == b0) || (splitA == midAEnd && splitB == midBEnd)) {
                        for (i in a0 until midAEnd) onDelete(i)
                        for (j in b0 until midBEnd) onInsert(j)
                        for (k in 0 until suffix) onSame(midAEnd + k, midBEnd + k)
                    } else {
                        if (suffix > 0) stack.add(Task.Suffix(midAEnd, midBEnd, suffix))
                        stack.add(Task.Range(splitA, midAEnd, splitB, midBEnd))
                        stack.add(Task.Range(a0, splitA, b0, splitB))
                    }
                }
            }
        }
    }

    /**
     * Myers 双向中段搜索：前向与后向编辑路径首次相交处即合法分割点（相对区间起点的坐标）。
     * 找不到相交（理论边界）时返回 null，由调用方退化为整段删除 + 插入。
     */
    private fun bisect(a: IntArray, aStart: Int, aEnd: Int, b: IntArray, bStart: Int, bEnd: Int): IntArray? {
        val n = aEnd - aStart
        val m = bEnd - bStart
        if (n == 0 || m == 0) return null
        val maxD = (n + m + 1) / 2
        val vOffset = maxD
        val vLength = 2 * maxD + 3
        val v1 = IntArray(vLength) { -1 }
        val v2 = IntArray(vLength) { -1 }
        v1[vOffset + 1] = 0
        v2[vOffset + 1] = 0
        val delta = n - m
        val front = delta % 2 != 0
        var k1Start = 0
        var k1End = 0
        var k2Start = 0
        var k2End = 0
        val depthLimit = minOf(maxD, MAX_BISECT_D)
        for (d in 0 until depthLimit) {
            var k1 = -d + k1Start
            while (k1 <= d - k1End) {
                val k1Offset = vOffset + k1
                var x1 = if (k1 == -d || (k1 != d && v1[k1Offset - 1] < v1[k1Offset + 1])) {
                    v1[k1Offset + 1]
                } else {
                    v1[k1Offset - 1] + 1
                }
                var y1 = x1 - k1
                while (x1 < n && y1 < m && a[aStart + x1] == b[bStart + y1]) {
                    x1++
                    y1++
                }
                v1[k1Offset] = x1
                if (x1 > n) {
                    k1End += 2
                } else if (y1 > m) {
                    k1Start += 2
                } else if (front) {
                    val k2Offset = vOffset + delta - k1
                    if (k2Offset in 0 until vLength && v2[k2Offset] != -1) {
                        val x2 = n - v2[k2Offset]
                        if (x1 >= x2) return intArrayOf(x1, y1)
                    }
                }
                k1 += 2
            }
            var k2 = -d + k2Start
            while (k2 <= d - k2End) {
                val k2Offset = vOffset + k2
                var x2 = if (k2 == -d || (k2 != d && v2[k2Offset - 1] < v2[k2Offset + 1])) {
                    v2[k2Offset + 1]
                } else {
                    v2[k2Offset - 1] + 1
                }
                var y2 = x2 - k2
                while (x2 < n && y2 < m && a[aEnd - x2 - 1] == b[bEnd - y2 - 1]) {
                    x2++
                    y2++
                }
                v2[k2Offset] = x2
                if (x2 > n) {
                    k2End += 2
                } else if (y2 > m) {
                    k2Start += 2
                } else if (!front) {
                    val k1Offset = vOffset + delta - k2
                    if (k1Offset in 0 until vLength && v1[k1Offset] != -1) {
                        val x1 = v1[k1Offset]
                        val y1 = x1 - (k1Offset - vOffset)
                        if (x1 >= n - x2) return intArrayOf(x1, y1)
                    }
                }
                k2 += 2
            }
        }
        return null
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
        val tokenIds = HashMap<String, Int>(oldTokens.size + newTokens.size)
        val aIds = internIds(oldTokens.map { normalized(it.text) }, tokenIds)
        val bIds = internIds(newTokens.map { normalized(it.text) }, tokenIds)
        val keepOld = BooleanArray(oldTokens.size)
        val keepNew = BooleanArray(newTokens.size)
        myers(
            aIds,
            0,
            aIds.size,
            bIds,
            0,
            bIds.size,
            onSame = { i, j ->
                keepOld[i] = true
                keepNew[j] = true
            },
            onDelete = {},
            onInsert = {},
        )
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
