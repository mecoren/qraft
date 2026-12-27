package cn.wait.qraft.mobile.core.engines

/**
 * 轻量代码高亮词法引擎：只产出与平台/主题无关的 token 区间，由 UI 层映射样式。
 * 面向编辑器常用场景，不追求完整语法解析；所有 token 按起点排序且互不重叠。
 */
enum class CodeLanguage(val key: String, val labelZh: String, val labelEn: String) {
    Plain("plain", "纯文本", "Plain"),
    Json("json", "JSON", "JSON"),
    Xml("xml", "XML / HTML", "XML / HTML"),
    Kotlin("kotlin", "Kotlin", "Kotlin"),
    JavaScript("javascript", "JavaScript / TS", "JavaScript / TS"),
    Sql("sql", "SQL", "SQL"),
    Markdown("markdown", "Markdown", "Markdown"),
    Yaml("yaml", "YAML", "YAML"),
    Toml("toml", "TOML", "TOML"),
}

enum class HighlightKind {
    Keyword, StringLiteral, NumberLiteral, Comment, PropertyKey, Tag, Heading, Punctuation, CodeBlock,
}

data class HighlightToken(val start: Int, val end: Int, val kind: HighlightKind)

private val SqlDetectPattern = Regex("(?m)^\\s*(SELECT|INSERT|UPDATE|DELETE|CREATE)\\b")
private val KotlinDetectPattern = Regex("(?m)^\\s*(fun|val|var|class|object)\\b")
private val JsDetectPattern = Regex("(?m)^\\s*(function|const|let|import)\\b")
private val YamlDetectPattern = Regex("(?m)^[\\w.-]+\\s*:")
private val JsonLiterals = setOf("true", "false", "null")
private val YamlLiterals = arrayOf("true", "false", "null", "yes", "no")

object SyntaxHighlighter {
    private val kotlinKeywords = setOf(
        "package", "import", "class", "interface", "object", "fun", "val", "var", "if", "else",
        "when", "for", "while", "do", "return", "break", "continue", "try", "catch", "finally",
        "throw", "in", "is", "as", "null", "true", "false", "this", "super", "override", "private",
        "public", "internal", "protected", "suspend", "data", "sealed", "enum", "companion", "const",
        "lateinit", "by", "where", "typealias", "init", "constructor",
    )
    private val jsKeywords = setOf(
        "const", "let", "var", "function", "return", "if", "else", "for", "while", "do", "switch",
        "case", "default", "break", "continue", "class", "extends", "new", "this", "super", "import",
        "export", "from", "as", "async", "await", "try", "catch", "finally", "throw", "typeof",
        "instanceof", "in", "of", "true", "false", "null", "undefined", "interface", "type", "enum",
        "public", "private", "protected", "readonly", "implements", "yield", "static",
    )
    private val sqlKeywords = setOf(
        "SELECT", "FROM", "WHERE", "GROUP", "BY", "ORDER", "HAVING", "LIMIT", "OFFSET", "INSERT",
        "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE", "TABLE", "ALTER", "DROP", "INDEX",
        "VIEW", "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "OUTER", "CROSS", "ON", "AS", "AND", "OR",
        "NOT", "NULL", "IS", "IN", "EXISTS", "BETWEEN", "LIKE", "CASE", "WHEN", "THEN", "ELSE", "END",
        "UNION", "ALL", "DISTINCT", "WITH", "RECURSIVE", "PRIMARY", "KEY", "FOREIGN", "REFERENCES",
        "DEFAULT", "CONSTRAINT", "ASC", "DESC", "TRUE", "FALSE",
    )

    private val sqlKeywordsByIgnoreCaseHash: Map<Int, List<String>> =
        sqlKeywords.groupBy(::caseInsensitiveHash)

    fun detectLanguage(fileName: String, content: String = ""): CodeLanguage {
        val ext = fileName.substringAfterLast('.', "").lowercase()
        val byExt = when (ext) {
            "json", "jsonc", "geojson" -> CodeLanguage.Json
            "xml", "html", "htm", "svg", "xhtml", "xsd", "xsl" -> CodeLanguage.Xml
            "kt", "kts" -> CodeLanguage.Kotlin
            "js", "mjs", "cjs", "jsx", "ts", "tsx" -> CodeLanguage.JavaScript
            "sql" -> CodeLanguage.Sql
            "md", "markdown" -> CodeLanguage.Markdown
            "yaml", "yml" -> CodeLanguage.Yaml
            "toml" -> CodeLanguage.Toml
            else -> null
        }
        if (byExt != null) return byExt
        var start = 0
        while (start < content.length && content[start].isWhitespace()) start++
        val sample = if (start == 0 && content.length <= 4096) {
            content
        } else {
            content.substring(start, minOf(content.length, start + 4096))
        }
        return when {
            sample.startsWith("{") || sample.startsWith("[") -> CodeLanguage.Json
            sample.startsWith("<?xml") || sample.startsWith("<") && sample.contains(">") -> CodeLanguage.Xml
            sample.startsWith("# ") || sample.startsWith("## ") -> CodeLanguage.Markdown
            SqlDetectPattern.containsMatchIn(sample) -> CodeLanguage.Sql
            KotlinDetectPattern.containsMatchIn(sample) -> CodeLanguage.Kotlin
            JsDetectPattern.containsMatchIn(sample) -> CodeLanguage.JavaScript
            YamlDetectPattern.containsMatchIn(sample) -> CodeLanguage.Yaml
            else -> CodeLanguage.Plain
        }
    }

    fun tokenize(text: String, language: CodeLanguage): List<HighlightToken> {
        if (text.isEmpty() || language == CodeLanguage.Plain) return emptyList()
        val tokens = when (language) {
            CodeLanguage.Json -> scanJson(text)
            CodeLanguage.Xml -> scanXml(text)
            CodeLanguage.Markdown -> scanMarkdown(text)
            CodeLanguage.Yaml -> scanYamlToml(text, toml = false)
            CodeLanguage.Toml -> scanYamlToml(text, toml = true)
            CodeLanguage.Kotlin -> scanCode(text, kotlinKeywords, caseInsensitive = false, slashComments = true, sqlComments = false)
            CodeLanguage.JavaScript -> scanCode(text, jsKeywords, caseInsensitive = false, slashComments = true, sqlComments = false)
            CodeLanguage.Sql -> scanCode(text, sqlKeywords, caseInsensitive = true, slashComments = false, sqlComments = true)
            CodeLanguage.Plain -> emptyList()
        }
        if (tokens.size < 2) return tokens
        for (i in 1 until tokens.size) {
            if (tokens[i].start < tokens[i - 1].start) return tokens.sortedBy { it.start }
        }
        return tokens
    }

    /** 字面量查找（不解释正则），返回出现次数。 */
    fun countMatches(text: String, query: String, ignoreCase: Boolean = false): Int {
        if (query.isEmpty()) return 0
        var count = 0
        var index = 0
        while (true) {
            val found = text.indexOf(query, index, ignoreCase)
            if (found < 0) break
            count++
            index = found + query.length
        }
        return count
    }

    /** 字面量全部替换，替换串中的 `$` 与反斜杠按普通字符处理。 */
    fun replaceAll(text: String, query: String, replacement: String, ignoreCase: Boolean = false): String {
        if (query.isEmpty()) return text
        if (ignoreCase) {
            val regex = Regex(Regex.escape(query), setOf(RegexOption.IGNORE_CASE))
            return regex.replace(text) { replacement }
        }
        val first = text.indexOf(query)
        if (first < 0) return text
        val out = StringBuilder(text.length - query.length + replacement.length)
        var cursor = 0
        var index = first
        while (index >= 0) {
            out.append(text, cursor, index).append(replacement)
            cursor = index + query.length
            index = text.indexOf(query, cursor)
        }
        out.append(text, cursor, text.length)
        return out.toString()
    }

    private fun scanJson(text: String): List<HighlightToken> {
        val tokens = mutableListOf<HighlightToken>()
        var i = 0
        while (i < text.length) {
            val c = text[i]
            when {
                c == '"' -> {
                    val end = scanQuoted(text, i, '"')
                    var look = end
                    while (look < text.length && text[look].isWhitespace()) look++
                    val kind = if (look < text.length && text[look] == ':') HighlightKind.PropertyKey else HighlightKind.StringLiteral
                    tokens += HighlightToken(i, end, kind)
                    i = end
                }
                c == '/' && i + 1 < text.length && text[i + 1] == '/' -> {
                    val end = text.indexOf('\n', i).let { if (it < 0) text.length else it }
                    tokens += HighlightToken(i, end, HighlightKind.Comment)
                    i = end
                }
                c == '/' && i + 1 < text.length && text[i + 1] == '*' -> {
                    val end = text.indexOf("*/", i + 2).let { if (it < 0) text.length else it + 2 }
                    tokens += HighlightToken(i, end, HighlightKind.Comment)
                    i = end
                }
                c == '-' || c.isDigit() -> {
                    val end = scanNumber(text, i)
                    if (end > i && (c != '-' || end > i + 1)) {
                        tokens += HighlightToken(i, end, HighlightKind.NumberLiteral)
                        i = end
                    } else {
                        i++
                    }
                }
                c.isLetter() -> {
                    var end = i + 1
                    while (end < text.length && (text[end].isLetterOrDigit() || text[end] == '_')) end++
                    if (text.substring(i, end) in JsonLiterals) {
                        tokens += HighlightToken(i, end, HighlightKind.Keyword)
                    }
                    i = end
                }
                c in "{}[]:," -> {
                    tokens += HighlightToken(i, i + 1, HighlightKind.Punctuation)
                    i++
                }
                else -> i++
            }
        }
        return tokens
    }

    private fun scanXml(text: String): List<HighlightToken> {
        val tokens = mutableListOf<HighlightToken>()
        var i = 0
        while (i < text.length) {
            if (text.startsWith("<!--", i)) {
                val end = text.indexOf("-->", i + 4).let { if (it < 0) text.length else it + 3 }
                tokens += HighlightToken(i, end, HighlightKind.Comment)
                i = end
                continue
            }
            if (text.startsWith("<![CDATA[", i)) {
                val end = text.indexOf("]]>", i + 9).let { if (it < 0) text.length else it + 3 }
                tokens += HighlightToken(i, end, HighlightKind.CodeBlock)
                i = end
                continue
            }
            if (text[i] == '<') {
                val end = findTagEnd(text, i)
                if (end < 0) {
                    tokens += HighlightToken(i, text.length, HighlightKind.Tag)
                    break
                }
                var j = i + 1
                tokens += HighlightToken(i, minOf(i + 1 + (if (j < end && (text[j] == '/' || text[j] == '?' || text[j] == '!')) 1 else 0), end), HighlightKind.Punctuation)
                if (j < end && (text[j] == '/' || text[j] == '?' || text[j] == '!')) j++
                val nameStart = j
                while (j < end && (text[j].isLetterOrDigit() || text[j] in ":_-.")) j++
                if (j > nameStart) tokens += HighlightToken(nameStart, j, HighlightKind.Tag)
                while (j < end) {
                    val c = text[j]
                    when {
                        c.isWhitespace() -> j++
                        c == '"' || c == '\'' -> {
                            val close = scanQuoted(text, j, c, end)
                            tokens += HighlightToken(j, close, HighlightKind.StringLiteral)
                            j = close
                        }
                        c == '=' -> {
                            tokens += HighlightToken(j, j + 1, HighlightKind.Punctuation)
                            j++
                        }
                        c.isLetter() || c == '_' || c == ':' || c == '@' -> {
                            val start = j
                            while (j < end && (text[j].isLetterOrDigit() || text[j] in "_:.@-")) j++
                            tokens += HighlightToken(start, j, HighlightKind.PropertyKey)
                        }
                        else -> j++
                    }
                }
                tokens += HighlightToken(end, end + 1, HighlightKind.Punctuation)
                i = end + 1
                continue
            }
            if (text[i] == '&') {
                val end = text.indexOf(';', i + 1)
                if (end in (i + 1)..minOf(text.length - 1, i + 12)) {
                    tokens += HighlightToken(i, end + 1, HighlightKind.StringLiteral)
                    i = end + 1
                    continue
                }
            }
            i++
        }
        return tokens
    }

    private fun scanMarkdown(text: String): List<HighlightToken> {
        val tokens = mutableListOf<HighlightToken>()
        var lineStart = 0
        var inFence = false
        while (lineStart <= text.length) {
            val lineEnd = text.indexOf('\n', lineStart).let { if (it < 0) text.length else it }
            val line = text.substring(lineStart, lineEnd)
            val trimmed = line.trimStart()
            val indent = line.length - trimmed.length
            if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
                tokens += HighlightToken(lineStart + indent, lineEnd, HighlightKind.Punctuation)
                inFence = !inFence
            } else if (inFence) {
                if (lineEnd > lineStart) tokens += HighlightToken(lineStart, lineEnd, HighlightKind.CodeBlock)
            } else if (isMarkdownHeading(trimmed)) {
                tokens += HighlightToken(lineStart + indent, lineEnd, HighlightKind.Heading)
            } else if (trimmed.startsWith(">")) {
                tokens += HighlightToken(lineStart + indent, lineEnd, HighlightKind.Comment)
            } else {
                val markerEnd = markdownListMarkerEnd(trimmed)
                if (markerEnd > 0) {
                    val start = lineStart + indent
                    tokens += HighlightToken(start, start + markerEnd, HighlightKind.Punctuation)
                }
                var search = 0
                while (search < line.length) {
                    val open = line.indexOf('`', search)
                    if (open < 0) break
                    val close = line.indexOf('`', open + 1)
                    if (close < 0) break
                    if (close > open + 1) {
                        tokens += HighlightToken(lineStart + open, lineStart + close + 1, HighlightKind.StringLiteral)
                    }
                    search = close + 1
                }
            }
            if (lineEnd >= text.length) break
            lineStart = lineEnd + 1
        }
        return tokens
    }

    private fun isMarkdownHeading(trimmed: String): Boolean {
        var count = 0
        while (count < trimmed.length && trimmed[count] == '#') count++
        return count in 1..6 && count < trimmed.length && trimmed[count].isWhitespace()
    }

    /** 匹配 `- `/`* `/`+ `/`1. ` 列表标记，返回到标记末尾的长度。 */
    private fun markdownListMarkerEnd(trimmed: String): Int {
        if (trimmed.length >= 2 && trimmed[0] in "-*+" && trimmed[1].isWhitespace()) return 2
        var i = 0
        while (i < trimmed.length && trimmed[i] in '0'..'9') i++
        if (i == 0 || i + 1 >= trimmed.length || trimmed[i] != '.' || !trimmed[i + 1].isWhitespace()) return -1
        return i + 2
    }

    private fun scanYamlToml(text: String, toml: Boolean): List<HighlightToken> {
        val tokens = mutableListOf<HighlightToken>()
        var lineStart = 0
        while (lineStart <= text.length) {
            val lineEnd = text.indexOf('\n', lineStart).let { if (it < 0) text.length else it }
            val line = text.substring(lineStart, lineEnd)
            val trimmed = line.trimStart()
            val indent = line.length - trimmed.length
            val commentIndex = indexOutsideQuotes(line, '#')
            val codeEnd = if (commentIndex >= 0) commentIndex else line.length
            if (commentIndex >= 0) {
                tokens += HighlightToken(lineStart + commentIndex, lineEnd, HighlightKind.Comment)
            }
            val code = line.substring(0, codeEnd)
            val codeTrimmed = code.trim()
            if (codeTrimmed.isEmpty()) {
                if (lineEnd >= text.length) break
                lineStart = lineEnd + 1
                continue
            }
            val codeStart = lineStart + indent
            if (toml && codeTrimmed.startsWith("[")) {
                tokens += HighlightToken(codeStart, lineStart + codeTrimmed.length + indent, HighlightKind.Tag)
            } else if (!toml && (codeTrimmed.startsWith("---") || codeTrimmed.startsWith("..."))) {
                tokens += HighlightToken(codeStart, lineStart + codeTrimmed.length + indent, HighlightKind.Punctuation)
            } else {
                val separator = if (toml) '=' else ':'
                val sepIndex = indexOutsideQuotes(code, separator)
                if (sepIndex >= 0) {
                    val keyEnd = lineStart + code.take(sepIndex).trimEnd().length
                    if (keyEnd > codeStart) tokens += HighlightToken(codeStart, keyEnd, HighlightKind.PropertyKey)
                    tokens += HighlightToken(lineStart + sepIndex, lineStart + sepIndex + 1, HighlightKind.Punctuation)
                    scanInlineValue(text, lineStart + sepIndex + 1, lineStart + codeEnd, tokens)
                } else {
                    scanInlineValue(text, codeStart, lineStart + codeEnd, tokens)
                }
            }
            if (lineEnd >= text.length) break
            lineStart = lineEnd + 1
        }
        return tokens
    }

    private fun scanInlineValue(text: String, start: Int, end: Int, tokens: MutableList<HighlightToken>) {
        var i = start
        while (i < end) {
            val c = text[i]
            when {
                c == '"' || c == '\'' -> {
                    val close = scanQuoted(text, i, c, end)
                    tokens += HighlightToken(i, close, HighlightKind.StringLiteral)
                    i = close
                }
                c == '-' && i + 1 < end && text[i + 1].isDigit() || c.isDigit() -> {
                    val numberEnd = minOf(scanNumber(text, i), end)
                    if (numberEnd > i) {
                        tokens += HighlightToken(i, numberEnd, HighlightKind.NumberLiteral)
                        i = numberEnd
                    } else {
                        i++
                    }
                }
                c.isLetter() -> {
                    var wordEnd = i + 1
                    while (wordEnd < end && (text[wordEnd].isLetterOrDigit() || text[wordEnd] == '_')) wordEnd++
                    if (isYamlLiteralAt(text, i, wordEnd)) {
                        tokens += HighlightToken(i, wordEnd, HighlightKind.Keyword)
                    }
                    i = wordEnd
                }
                else -> i++
            }
        }
    }

    private fun scanCode(
        text: String,
        keywords: Set<String>,
        caseInsensitive: Boolean,
        slashComments: Boolean,
        sqlComments: Boolean,
    ): List<HighlightToken> {
        val tokens = mutableListOf<HighlightToken>()
        var i = 0
        while (i < text.length) {
            val c = text[i]
            when {
                slashComments && c == '/' && i + 1 < text.length && text[i + 1] == '/' -> {
                    val end = text.indexOf('\n', i).let { if (it < 0) text.length else it }
                    tokens += HighlightToken(i, end, HighlightKind.Comment)
                    i = end
                }
                sqlComments && c == '-' && i + 1 < text.length && text[i + 1] == '-' -> {
                    val end = text.indexOf('\n', i).let { if (it < 0) text.length else it }
                    tokens += HighlightToken(i, end, HighlightKind.Comment)
                    i = end
                }
                c == '/' && i + 1 < text.length && text[i + 1] == '*' -> {
                    val end = text.indexOf("*/", i + 2).let { if (it < 0) text.length else it + 2 }
                    tokens += HighlightToken(i, end, HighlightKind.Comment)
                    i = end
                }
                c == '"' && text.startsWith("\"\"\"", i) -> {
                    val end = text.indexOf("\"\"\"", i + 3).let { if (it < 0) text.length else it + 3 }
                    tokens += HighlightToken(i, end, HighlightKind.StringLiteral)
                    i = end
                }
                c == '"' || c == '\'' || (c == '`' && !caseInsensitive) -> {
                    val end = if (caseInsensitive && c == '\'') scanSqlQuoted(text, i) else scanQuoted(text, i, c)
                    tokens += HighlightToken(i, end, HighlightKind.StringLiteral)
                    i = end
                }
                c.isDigit() -> {
                    val end = scanNumber(text, i)
                    tokens += HighlightToken(i, end, HighlightKind.NumberLiteral)
                    i = end
                }
                c.isLetter() || c == '_' || c == '$' -> {
                    var end = i + 1
                    while (end < text.length && (text[end].isLetterOrDigit() || text[end] == '_' || text[end] == '$')) end++
                    val word = text.substring(i, end)
                    val keyword = if (caseInsensitive) isSqlKeyword(word) else word in keywords
                    if (keyword) tokens += HighlightToken(i, end, HighlightKind.Keyword)
                    i = end
                }
                c in "{}()[].,;:+-*/%=<>!&|?@" -> {
                    tokens += HighlightToken(i, i + 1, HighlightKind.Punctuation)
                    i++
                }
                else -> i++
            }
        }
        return tokens
    }

    private fun isYamlLiteralAt(text: String, start: Int, end: Int): Boolean {
        val length = end - start
        for (candidate in YamlLiterals) {
            if (candidate.length != length) continue
            var matches = true
            for (offset in 0 until length) {
                if (!text[start + offset].equals(candidate[offset], ignoreCase = true)) {
                    matches = false
                    break
                }
            }
            if (matches) return true
        }
        return false
    }

    private fun isSqlKeyword(word: String): Boolean {
        val bucket = sqlKeywordsByIgnoreCaseHash[caseInsensitiveHash(word)] ?: return false
        for (candidate in bucket) {
            if (candidate.equals(word, ignoreCase = true)) return true
        }
        return false
    }

    /** ASCII 大小写无关的 FNV-1a 哈希，避免为每个单词创建大写副本。 */
    private fun caseInsensitiveHash(word: String): Int {
        var hash = -2128831035
        for (c in word) {
            val upper = if (c in 'a'..'z') c - 32 else c
            hash = (hash xor upper.code) * 16777619
        }
        return hash
    }

    private fun scanQuoted(text: String, start: Int, quote: Char, limit: Int = text.length): Int {
        var i = start + 1
        while (i < limit) {
            val c = text[i]
            if (c == '\\') {
                i += 2
                continue
            }
            if (c == quote) return i + 1
            if (c == '\n' && quote != '`') return i
            i++
        }
        return minOf(limit, text.length)
    }

    private fun scanSqlQuoted(text: String, start: Int): Int {
        var i = start + 1
        while (i < text.length) {
            if (text[i] == '\'') {
                if (i + 1 < text.length && text[i + 1] == '\'') {
                    i += 2
                    continue
                }
                return i + 1
            }
            i++
        }
        return text.length
    }

    private fun scanNumber(text: String, start: Int): Int {
        var i = start
        if (i < text.length && text[i] == '-') i++
        while (i < text.length && (text[i].isDigit() || text[i] == '.' || text[i] == '_')) i++
        if (i < text.length && (text[i] == 'e' || text[i] == 'E') && i + 1 < text.length) {
            var j = i + 1
            if (j < text.length && (text[j] == '+' || text[j] == '-')) j++
            if (j < text.length && text[j].isDigit()) {
                i = j + 1
                while (i < text.length && text[i].isDigit()) i++
            }
        }
        if (i < text.length && (text[i].isLetter() || text[i] == '_')) return start
        return i
    }

    private fun findTagEnd(text: String, start: Int): Int {
        var quote: Char? = null
        var i = start + 1
        while (i < text.length) {
            val c = text[i]
            if (quote != null) {
                if (c == quote) quote = null
            } else {
                when (c) {
                    '\'', '"' -> quote = c
                    '>' -> return i
                }
            }
            i++
        }
        return -1
    }

    private fun indexOutsideQuotes(line: String, target: Char): Int {
        var quote: Char? = null
        var escaped = false
        for (i in line.indices) {
            val c = line[i]
            if (quote != null) {
                if (escaped) escaped = false
                else if (c == '\\' && quote == '"') escaped = true
                else if (c == quote) quote = null
            } else if (c == '"' || c == '\'') {
                quote = c
            } else if (c == target) {
                return i
            }
        }
        return -1
    }
}
