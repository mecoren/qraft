package cn.wait.qraft.mobile.core.engines

/** 文本查找替换 / 模式提取 / 词频统计与行级杂项，口径对齐桌面端 text-ops。 */

enum class ExtractPreset(
    val zh: String,
    val en: String,
    val source: String,
    val group: Int = 0,
) {
    Url("URL", "URL", "https?://[A-Za-z0-9._~:/?#@!$&()*+,;=%-]+[A-Za-z0-9_~:/?#@!$&*+,;=%-]"),
    Email("邮箱", "Email", "[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,}"),
    Ip("IP 地址", "IP", "\\b(?:\\d{1,3}\\.){3}\\d{1,3}\\b"),
    Date("日期", "Date", "\\b\\d{4}[-/]\\d{2}[-/]\\d{2}\\b"),
    Quoted("引号内容", "Quoted", "\"([^\"\\n]*)\"", group = 1),
}

data class WordFrequencyRow(val value: String, val count: Int)

object TextWorkspace {
    private val wordPattern = Regex("\\S+")
    private val presetPatterns: Map<ExtractPreset, Regex> = ExtractPreset.entries.associateWith { Regex(it.source) }

    private data class CachedRegex(val source: String, val options: Set<RegexOption>, val regex: Regex)

    @kotlin.concurrent.Volatile
    private var lastRegex: CachedRegex? = null

    /**
     * 查找替换：regex 模式支持 `$1` 捕获组模板；非 regex 模式按字面量匹配。
     * 空 pattern 原样返回；非法正则返回 failure 并带可读错误。
     */
    fun findReplace(
        input: String,
        pattern: String,
        replacement: String,
        regex: Boolean = true,
        caseSensitive: Boolean = false,
    ): Result<String> = runCatching {
        if (pattern.isEmpty()) return@runCatching input
        val options = if (caseSensitive) emptySet() else setOf(RegexOption.IGNORE_CASE)
        val source = if (regex) pattern else Regex.escape(pattern)
        val cached = lastRegex
        val compiled = if (cached != null && cached.source == source && cached.options == options) {
            cached.regex
        } else {
            Regex(source, options).also { lastRegex = CachedRegex(source, options, it) }
        }
        compiled.replace(input, replacement)
    }

    /** 按预设提取匹配项，每项一行，按首次出现顺序去重；quoted 取引号内内容。 */
    fun extract(input: String, preset: ExtractPreset): String {
        if (input.isEmpty()) return ""
        val seen = LinkedHashSet<String>()
        presetPatterns.getValue(preset).findAll(input).forEach { match ->
            val raw = match.groupValues.getOrNull(preset.group).orEmpty()
            val value = if (preset == ExtractPreset.Url) {
                raw.trimEnd('.', ',', ';', ':', '!', '?', ')', ']')
            } else {
                raw
            }
            if (value.isNotEmpty()) seen.add(value)
        }
        return seen.joinToString("\n")
    }

    /** 词频统计：按空白切分，按次数降序、首次出现顺序升序排列。 */
    fun wordFrequency(input: String): List<WordFrequencyRow> {
        val counts = LinkedHashMap<String, Int>()
        wordPattern.findAll(input).forEach { match ->
            val value = match.value
            if (value.isEmpty()) return@forEach
            counts[value] = (counts[value] ?: 0) + 1
        }
        return counts.entries
            .sortedByDescending { it.value }
            .map { WordFrequencyRow(it.key, it.value) }
    }

    /** 删除包含关键字的行（大小写不敏感），保留行尾换行形态。 */
    fun removeLinesContaining(input: String, keyword: String): String {
        if (keyword.isEmpty()) return input
        val lines = input.replace("\r\n", "\n").split('\n').toMutableList()
        val trailing = lines.isNotEmpty() && lines.last().isEmpty()
        if (trailing) lines.removeAt(lines.lastIndex)
        val needle = keyword.lowercase()
        val out = lines.filterNot { it.lowercase().contains(needle) }
        return if (trailing) out.joinToString("\n") + "\n" else out.joinToString("\n")
    }

    /** 为每行添加前缀/后缀，保留行尾换行形态。 */
    fun addPrefixSuffix(input: String, prefix: String, suffix: String): String {
        if (prefix.isEmpty() && suffix.isEmpty()) return input
        val lines = input.replace("\r\n", "\n").split('\n').toMutableList()
        val trailing = lines.isNotEmpty() && lines.last().isEmpty()
        if (trailing) lines.removeAt(lines.lastIndex)
        val out = lines.map { prefix + it + suffix }
        return if (trailing) out.joinToString("\n") + "\n" else out.joinToString("\n")
    }

    /** 为每行添加行号（默认从 1 开始、步长 1、分隔符 ". "）。 */
    fun numberLines(input: String, start: Int = 1, step: Int = 1, separator: String = ". "): String {
        val lines = input.replace("\r\n", "\n").split('\n').toMutableList()
        val trailing = lines.isNotEmpty() && lines.last().isEmpty()
        if (trailing) lines.removeAt(lines.lastIndex)
        val out = lines.mapIndexed { index, line -> "${start + index * step}$separator$line" }
        return if (trailing) out.joinToString("\n") + "\n" else out.joinToString("\n")
    }
}
