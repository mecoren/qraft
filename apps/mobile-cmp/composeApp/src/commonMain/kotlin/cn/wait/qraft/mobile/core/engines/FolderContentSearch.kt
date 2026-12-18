package cn.wait.qraft.mobile.core.engines

data class ContentHit(val line: Int, val text: String)

/** 文件夹分析器的纯文本内容检索：按行匹配、忽略大小写、限制返回条数与行宽。 */
object FolderContentSearch {
    fun find(text: String, query: String, limit: Int = 100): List<ContentHit> {
        if (query.isBlank() || limit <= 0) return emptyList()
        val hits = ArrayList<ContentHit>()
        var lineNumber = 0
        for (line in text.lineSequence()) {
            lineNumber++
            if (hits.size >= limit) break
            if (line.contains(query, ignoreCase = true)) {
                val snippet = line.trim().let { if (it.length > 200) it.take(200) + "…" else it }
                hits.add(ContentHit(lineNumber, snippet))
            }
        }
        return hits
    }
}
