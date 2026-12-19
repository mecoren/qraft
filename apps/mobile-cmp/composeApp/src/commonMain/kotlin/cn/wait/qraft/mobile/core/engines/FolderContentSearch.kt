package cn.wait.qraft.mobile.core.engines

data class ContentHit(val line: Int, val text: String)

/** 文件夹分析器的纯文本内容检索：按行匹配（可选正则）、忽略大小写、限制返回条数与行宽。 */
object FolderContentSearch {
    fun find(text: String, query: String, limit: Int = 100, regex: Boolean = false): List<ContentHit> {
        if (query.isBlank() || limit <= 0) return emptyList()
        val pattern = if (regex) {
            runCatching { Regex(query, RegexOption.IGNORE_CASE) }.getOrElse {
                throw IllegalArgumentException("正则表达式无效：${it.message ?: query}")
            }
        } else {
            null
        }
        val hits = ArrayList<ContentHit>()
        var lineNumber = 0
        for (line in text.lineSequence()) {
            lineNumber++
            if (hits.size >= limit) break
            val matched = if (pattern != null) pattern.containsMatchIn(line) else line.contains(query, ignoreCase = true)
            if (matched) {
                val snippet = line.trim().let { if (it.length > 200) it.take(200) + "…" else it }
                hits.add(ContentHit(lineNumber, snippet))
            }
        }
        return hits
    }
}
