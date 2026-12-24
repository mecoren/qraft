package cn.wait.qraft.mobile.core.engines

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive

/** JSON 修复动作类别与累计次数，UI 据此展示修复报告。 */
data class RepairAction(val kind: String, val count: Int)

/** JSON 修复结果：`text` 在未修复成功时保持原文，避免把坏数据写回输入框。 */
data class RepairResult(
    val text: String,
    val fixed: Boolean,
    val actions: List<RepairAction>,
)

/**
 * 纯 Kotlin JSON 修复器（对齐桌面端 json-repair 的显式修复语义）。
 *
 * 只做语法上确定的变换：剥离 Markdown 围栏/注释、单引号串、裸键、Python/JS 常量、
 * 尾逗号、缺逗号/缺冒号、未闭合括号、顶层尾随垃圾与 NDJSON；不做猜测式数据改写。
 * 修复入口必须由用户显式触发，失败时原样返回输入。
 */
object JsonRepair {
    private val strict = Json
    private val fenceRegex = Regex("^```[A-Za-z0-9_-]*\\s*\\r?\\n([\\s\\S]*?)\\r?\\n?```\\s*$")
    private val trailingCommaRegex = Regex(",(\\s*)([}\\]])")
    private val lineBreakRegex = Regex("\\r?\\n")
    private val blockCommentRegex = Regex("/\\*[\\s\\S]*?\\*/")
    private val lineCommentRegex = Regex("//[^\\n]*")
    private val noneRegex = Regex("\\b(?:None|undefined)\\b")
    private val trueRegex = Regex("\\bTrue\\b")
    private val falseRegex = Regex("\\bFalse\\b")
    private val singleQuotedRegex = Regex("'(?:[^'\\\\\\n]|\\\\.)*'")
    private val bareKeyRegex = Regex("(?<![A-Za-z0-9_$])([A-Za-z_$][A-Za-z0-9_$]*)(\\s*:)")
    private const val MAX_ROUNDS = 20

    private data class Segment(val text: String, val isString: Boolean)

    private enum class TokenKind { StringLit, Word, LBrace, RBrace, LBracket, RBracket, Colon, Comma, Other }

    private data class Token(val kind: TokenKind, val start: Int, val end: Int)

    private enum class Expect {
        RootValue, RootDone, ObjKeyOrEnd, ObjColon, ObjValue, ObjCommaOrEnd, ArrValueOrEnd, ArrCommaOrEnd,
    }

    private data class Frame(val isObject: Boolean, var expect: Expect)

    fun repair(input: String): RepairResult {
        if (input.isBlank()) return RepairResult(input, false, emptyList())
        val actions = mutableListOf<Pair<String, Int>>()
        fun record(kind: String, count: Int = 1) {
            if (count > 0) actions.add(kind to count)
        }

        var text = input
        val trimmed = text.trim()
        fenceRegex.find(trimmed)?.let { match ->
            text = match.groupValues[1].trim()
            record("strip-fence")
        }

        val withoutComments = stripComments(text)
        if (withoutComments != text) {
            text = withoutComments
            record("strip-comment")
        }

        val withConstants = replaceConstants(text)
        if (withConstants != text) {
            text = withConstants
            record("constants")
        }

        if (isNdjson(text)) {
            val lines = text.trim().split(lineBreakRegex).map { it.trim() }.filter { it.isNotEmpty() }
            text = lines.joinToString(",", prefix = "[", postfix = "]")
            record("ndjson")
            return RepairResult(text, parses(text), mergeActions(actions))
        }

        val bare = text.trim()
        if (bare.isNotEmpty() && bare.none { it in "{}[]\",:" } && !parses(bare)) {
            text = JsonPrimitive(bare).toString()
            record("wrap-bare")
        }

        if (parses(text)) return RepairResult(text, true, mergeActions(actions))

        for (round in 0 until MAX_ROUNDS) {
            var changed = false

            val quoted = requoteSingles(text)
            if (quoted != text) {
                text = quoted
                record("single-quotes")
                changed = true
            }

            val keys = quoteBareKeys(text)
            if (keys != text) {
                text = keys
                record("unquoted-key")
                changed = true
            }

            val trailing = stripTrailingCommas(text)
            if (trailing != text) {
                text = trailing
                record("trailing-comma")
                changed = true
            }

            val punctuation = insertMissingPunctuation(text)
            if (punctuation.first != text) {
                text = punctuation.first
                record("missing-comma", punctuation.second)
                record("missing-colon", punctuation.third)
                changed = true
            }

            val trimmedGarbage = trimTrailingGarbage(text)
            if (trimmedGarbage != text) {
                text = trimmedGarbage
                record("unbalanced-brackets")
                changed = true
            }

            val closed = closeUnclosed(text)
            if (closed != text) {
                text = closed
                record("unclosed-brackets")
                changed = true
            }

            if (parses(text)) break
            if (!changed) break
        }

        val fixed = parses(text)
        return RepairResult(if (fixed) text else input, fixed, mergeActions(actions))
    }

    private fun mergeActions(raw: List<Pair<String, Int>>): List<RepairAction> {
        val order = mutableListOf<String>()
        val counts = LinkedHashMap<String, Int>()
        raw.forEach { (kind, count) ->
            if (kind !in counts) order.add(kind)
            counts[kind] = (counts[kind] ?: 0) + count
        }
        return order.map { RepairAction(it, counts.getValue(it)) }
    }

    private fun parses(text: String): Boolean = runCatching {
        strict.parseToJsonElement(text.trim())
    }.isSuccess

    private fun isNdjson(text: String): Boolean {
        val lines = text.trim().split(lineBreakRegex).map { it.trim() }.filter { it.isNotEmpty() }
        if (lines.size < 2) return false
        return lines.all { line -> runCatching { strict.parseToJsonElement(line) }.isSuccess }
    }

    private fun segments(text: String, singleAsString: Boolean = true): List<Segment> {
        val out = mutableListOf<Segment>()
        val code = StringBuilder()
        fun flush() {
            if (code.isNotEmpty()) {
                out.add(Segment(code.toString(), false))
                code.clear()
            }
        }
        var i = 0
        while (i < text.length) {
            val ch = text[i]
            if (ch == '"' || (ch == '\'' && singleAsString)) {
                val quote = ch
                var j = i + 1
                var closed = false
                while (j < text.length) {
                    if (text[j] == '\\') {
                        j += 2
                        continue
                    }
                    if (text[j] == quote) {
                        closed = true
                        break
                    }
                    if (text[j] == '\n') break
                    j++
                }
                flush()
                if (closed) {
                    out.add(Segment(text.substring(i, j + 1), true))
                    i = j + 1
                } else {
                    out.add(Segment(text.substring(i), true))
                    i = text.length
                }
                continue
            }
            code.append(ch)
            i++
        }
        flush()
        return out
    }

    private fun mapCode(text: String, singleAsString: Boolean = true, transform: (String) -> String): String =
        buildString {
            segments(text, singleAsString).forEach { segment ->
                append(if (segment.isString) segment.text else transform(segment.text))
            }
        }

    private fun stripComments(text: String): String = mapCode(text) { code ->
        var out = blockCommentRegex.replace(code, " ")
        out = lineCommentRegex.replace(out, "")
        out
    }

    private fun replaceConstants(text: String): String = mapCode(text) { code ->
        noneRegex.replace(code, "null")
            .let { trueRegex.replace(it, "true") }
            .let { falseRegex.replace(it, "false") }
    }

    private fun decodeSingleQuoted(inner: String): String = buildString {
        var i = 0
        while (i < inner.length) {
            val c = inner[i]
            if (c != '\\' || i + 1 >= inner.length) {
                append(c)
                i++
                continue
            }
            val next = inner[i + 1]
            when (next) {
                'n' -> append('\n')
                'r' -> append('\r')
                't' -> append('\t')
                'b' -> append('\b')
                'f' -> append('\u000C')
                '\\' -> append('\\')
                '\'' -> append('\'')
                '"' -> append('"')
                '/' -> append('/')
                'u' -> {
                    val hex = inner.substring(i + 2, (i + 6).coerceAtMost(inner.length))
                    val code = hex.toIntOrNull(16)
                    if (code != null && hex.length == 4) {
                        append(code.toChar())
                        i += 6
                        continue
                    }
                    append("\\u")
                }
                else -> {
                    append(next)
                }
            }
            i += 2
        }
    }

    private fun requoteSingles(text: String): String = mapCode(text, singleAsString = false) { code ->
        singleQuotedRegex.replace(code) { match ->
            val raw = match.value
            val inner = raw.substring(1, raw.length - 1)
            JsonPrimitive(decodeSingleQuoted(inner)).toString()
        }
    }

    private fun quoteBareKeys(text: String): String = mapCode(text) { code ->
        bareKeyRegex.replace(code) { match ->
            val (key, suffix) = match.destructured
            JsonPrimitive(key).toString() + suffix
        }
    }

    private fun stripTrailingCommas(text: String): String = mapCode(text) { code ->
        code.replace(trailingCommaRegex, "$1$2")
    }

    private data class Tokens(val list: List<Token>, val unterminatedString: Boolean)

    private fun tokenize(text: String): Tokens {
        val tokens = mutableListOf<Token>()
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (c.isWhitespace()) {
                i++
                continue
            }
            when (c) {
                '{' -> { tokens.add(Token(TokenKind.LBrace, i, i + 1)); i++ }
                '}' -> { tokens.add(Token(TokenKind.RBrace, i, i + 1)); i++ }
                '[' -> { tokens.add(Token(TokenKind.LBracket, i, i + 1)); i++ }
                ']' -> { tokens.add(Token(TokenKind.RBracket, i, i + 1)); i++ }
                ':' -> { tokens.add(Token(TokenKind.Colon, i, i + 1)); i++ }
                ',' -> { tokens.add(Token(TokenKind.Comma, i, i + 1)); i++ }
                '"', '\'' -> {
                    val quote = c
                    var j = i + 1
                    var closed = false
                    while (j < text.length) {
                        if (text[j] == '\\') {
                            j += 2
                            continue
                        }
                        if (text[j] == quote) {
                            closed = true
                            break
                        }
                        j++
                    }
                    if (!closed) {
                        tokens.add(Token(TokenKind.StringLit, i, text.length))
                        return Tokens(tokens, true)
                    }
                    tokens.add(Token(TokenKind.StringLit, i, j + 1))
                    i = j + 1
                }
                else -> {
                    var j = i
                    while (j < text.length && !text[j].isWhitespace() && text[j] !in "{}[]:,\"'") j++
                    if (j == i) j++
                    val word = text.substring(i, j)
                    val kind = if (word.any { it.isLetter() || it in "_$" } || word.toDoubleOrNull() != null) {
                        TokenKind.Word
                    } else {
                        TokenKind.Other
                    }
                    tokens.add(Token(kind, i, j))
                    i = j
                }
            }
        }
        return Tokens(tokens, false)
    }

    /** 在 token 流中按容器状态插入缺失的逗号/冒号；返回新文本与两类修正计数。 */
    private fun insertMissingPunctuation(text: String): Triple<String, Int, Int> {
        val tokens = tokenize(text)
        if (tokens.unterminatedString) return Triple(text, 0, 0)
        if (tokens.list.isEmpty()) return Triple(text, 0, 0)

        val stack = ArrayDeque<Frame>()
        var rootExpect = Expect.RootValue
        val output = StringBuilder()
        var copiedUntil = 0
        var commas = 0
        var colons = 0

        fun expect(): Expect = stack.lastOrNull()?.expect ?: rootExpect
        fun setExpect(value: Expect) {
            if (stack.isEmpty()) rootExpect = value else stack.last().expect = value
        }
        fun markScalarValue() {
            if (stack.isEmpty()) {
                rootExpect = Expect.RootDone
            } else {
                stack.last().expect = if (stack.last().isObject) Expect.ObjCommaOrEnd else Expect.ArrCommaOrEnd
            }
        }
        fun popContainer(isObject: Boolean) {
            if (stack.isEmpty() || stack.last().isObject != isObject) return
            stack.removeLast()
            if (stack.isEmpty()) {
                rootExpect = Expect.RootDone
            } else {
                stack.last().expect = if (stack.last().isObject) Expect.ObjCommaOrEnd else Expect.ArrCommaOrEnd
            }
        }

        // 用可变的插入位置参数避免在局部函数里隐藏 token 依赖
        fun insertBefore(start: Int, literal: String) {
            output.append(text, copiedUntil, start)
            output.append(literal)
            copiedUntil = start
        }
        fun handleContainer(token: Token, isObject: Boolean) {
            when (expect()) {
                Expect.ObjColon -> {
                    insertBefore(token.start, ": ")
                    colons++
                    stack.last().expect = Expect.ObjValue
                }
                Expect.ArrCommaOrEnd -> {
                    insertBefore(token.start, ", ")
                    commas++
                    stack.last().expect = Expect.ArrValueOrEnd
                }
                else -> Unit
            }
            when (expect()) {
                Expect.ObjValue, Expect.ArrValueOrEnd, Expect.RootValue -> {
                    stack.addLast(Frame(isObject, if (isObject) Expect.ObjKeyOrEnd else Expect.ArrValueOrEnd))
                }
                else -> Unit
            }
        }

        tokens.list.forEach { token ->
            when (token.kind) {
                TokenKind.LBrace -> handleContainer(token, isObject = true)
                TokenKind.LBracket -> handleContainer(token, isObject = false)
                TokenKind.RBrace -> popContainer(isObject = true)
                TokenKind.RBracket -> popContainer(isObject = false)
                TokenKind.Colon -> {
                    if (expect() == Expect.ObjColon) setExpect(Expect.ObjValue)
                }
                TokenKind.Comma -> {
                    when (expect()) {
                        Expect.ObjCommaOrEnd -> setExpect(Expect.ObjKeyOrEnd)
                        Expect.ArrCommaOrEnd -> setExpect(Expect.ArrValueOrEnd)
                        else -> Unit
                    }
                }
                TokenKind.StringLit -> {
                    when (expect()) {
                        Expect.ObjKeyOrEnd -> setExpect(Expect.ObjColon)
                        Expect.ObjColon -> {
                            insertBefore(token.start, ": ")
                            colons++
                            setExpect(Expect.ObjValue)
                            markScalarValue()
                        }
                        Expect.ObjValue -> markScalarValue()
                        Expect.ObjCommaOrEnd -> {
                            insertBefore(token.start, ", ")
                            commas++
                            setExpect(Expect.ObjColon)
                        }
                        Expect.ArrValueOrEnd -> markScalarValue()
                        Expect.ArrCommaOrEnd -> {
                            insertBefore(token.start, ", ")
                            commas++
                        }
                        Expect.RootValue -> rootExpect = Expect.RootDone
                        else -> Unit
                    }
                }
                TokenKind.Word, TokenKind.Other -> {
                    when (expect()) {
                        Expect.ObjKeyOrEnd -> {
                            if (token.kind == TokenKind.Word) {
                                output.append(text, copiedUntil, token.start)
                                output.append('"').append(text, token.start, token.end).append('"')
                                copiedUntil = token.end
                                setExpect(Expect.ObjColon)
                            }
                        }
                        Expect.ObjColon -> {
                            insertBefore(token.start, ": ")
                            colons++
                            setExpect(Expect.ObjValue)
                            markScalarValue()
                        }
                        Expect.ObjValue -> markScalarValue()
                        Expect.ArrValueOrEnd -> markScalarValue()
                        Expect.ObjCommaOrEnd -> {
                            insertBefore(token.start, ", ")
                            commas++
                            setExpect(Expect.ObjColon)
                        }
                        Expect.ArrCommaOrEnd -> {
                            insertBefore(token.start, ", ")
                            commas++
                        }
                        Expect.RootValue -> rootExpect = Expect.RootDone
                        else -> Unit
                    }
                }
            }
        }

        if (output.isEmpty()) return Triple(text, 0, 0)
        output.append(text, copiedUntil, text.length)
        return Triple(output.toString(), commas, colons)
    }

    private fun closeUnclosed(text: String): String {
        val tokens = tokenize(text)
        if (tokens.unterminatedString) return text
        val stack = ArrayDeque<Char>()
        tokens.list.forEach { token ->
            when (token.kind) {
                TokenKind.LBrace -> stack.addLast('{')
                TokenKind.LBracket -> stack.addLast('[')
                TokenKind.RBrace -> if (stack.isNotEmpty() && stack.last() == '{') stack.removeLast()
                TokenKind.RBracket -> if (stack.isNotEmpty() && stack.last() == '[') stack.removeLast()
                else -> Unit
            }
        }
        if (stack.isEmpty()) return text
        val closers = buildString {
            while (stack.isNotEmpty()) append(if (stack.removeLast() == '{') '}' else ']')
        }
        return text + closers
    }

    private fun trimTrailingGarbage(text: String): String {
        val tokens = tokenize(text).list
        if (tokens.isEmpty()) return text
        val first = tokens.first()
        val end = when (first.kind) {
            TokenKind.LBrace, TokenKind.LBracket -> {
                val openKind = first.kind
                var depth = 0
                var found = -1
                for (token in tokens) {
                    when (token.kind) {
                        TokenKind.LBrace, TokenKind.LBracket -> depth++
                        TokenKind.RBrace, TokenKind.RBracket -> {
                            depth--
                            if (depth == 0) {
                                found = token.end
                                break
                            }
                        }
                        else -> Unit
                    }
                }
                found
            }
            TokenKind.StringLit, TokenKind.Word, TokenKind.Other -> first.end
            else -> -1
        }
        if (end < 0 || end >= text.length) return text
        return text.substring(0, end)
    }
}
