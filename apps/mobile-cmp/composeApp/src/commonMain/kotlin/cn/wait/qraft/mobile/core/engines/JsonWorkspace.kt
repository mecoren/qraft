package cn.wait.qraft.mobile.core.engines

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.round

/**
 * JMESPath 查询引擎（纯 Kotlin 子集）：字段、索引、切片、通配、展开、过滤、管道、
 * 多选列表/哈希、比较与布尔运算、表达式引用，以及常用内置函数。
 * 支持反引号 JSON 字面量、单引号原始字符串与双引号字段标识符。
 */
object JmespathEngine {
    private enum class TokenType {
        Ident, Quoted, Raw, JsonLiteral, Number,
        Dot, Star, LBracket, RBracket, LBrace, RBrace, LParen, RParen,
        Comma, Colon, Pipe, Or, And, Bang, Eq, Ne, Lt, Le, Gt, Ge,
        Question, At, Amp,
    }

    private data class Token(val type: TokenType, val text: String, val position: Int)

    private sealed interface Expr {
        data object Current : Expr
        data class GetField(val base: Expr, val name: String) : Expr
        data class Index(val base: Expr, val index: Int) : Expr
        data class Slice(val base: Expr, val start: Int?, val stop: Int?, val step: Int?) : Expr
        data class MultiList(val base: Expr, val items: List<Expr>) : Expr
        data class MultiHash(val base: Expr, val entries: List<Pair<String, Expr>>) : Expr
        data class Projection(val base: Expr, val rhs: Expr) : Expr
        data class ObjectValues(val base: Expr) : Expr
        data class Flatten(val base: Expr) : Expr
        data class Filter(val base: Expr, val condition: Expr) : Expr
        data class Pipe(val left: Expr, val right: Expr) : Expr
        data class OrExpr(val left: Expr, val right: Expr) : Expr
        data class AndExpr(val left: Expr, val right: Expr) : Expr
        data class NotExpr(val value: Expr) : Expr
        data class Compare(val op: TokenType, val left: Expr, val right: Expr) : Expr
        data class Literal(val value: JsonElement) : Expr
        data class FunctionCall(val name: String, val args: List<Expr>) : Expr
        data class ExprRef(val expr: Expr) : Expr
    }

    fun search(root: JsonElement, expression: String): JsonElement? {
        val expr = parse(expression)
        return eval(expr, root)
    }

    fun searchString(root: JsonElement, expression: String): String {
        val value = search(root, expression) ?: return "null"
        return JsonFormatConverters.render(value)
    }

    private fun parse(expression: String): Expr {
        if (expression.isBlank()) throw IllegalArgumentException("查询表达式不能为空")
        val tokens = tokenize(expression)
        if (tokens.isEmpty()) throw IllegalArgumentException("查询表达式不能为空")
        val parser = Parser(tokens)
        val expr = parser.parsePipe()
        if (!parser.atEnd()) {
            throw IllegalArgumentException("表达式包含无法解析的内容：${parser.peek()?.text}")
        }
        return expr
    }

    private fun tokenize(text: String): List<Token> {
        val tokens = mutableListOf<Token>()
        var i = 0
        while (i < text.length) {
            val ch = text[i]
            when {
                ch.isWhitespace() -> i++
                ch.isLetter() || ch == '_' -> {
                    val start = i
                    while (i < text.length && (text[i].isLetterOrDigit() || text[i] == '_')) i++
                    tokens.add(Token(TokenType.Ident, text.substring(start, i), start))
                }
                ch.isDigit() || (ch == '-' && i + 1 < text.length && text[i + 1].isDigit()) -> {
                    val start = i
                    if (ch == '-') i++
                    while (i < text.length && text[i].isDigit()) i++
                    tokens.add(Token(TokenType.Number, text.substring(start, i), start))
                }
                ch == '"' -> {
                    val start = i
                    val sb = StringBuilder()
                    i++
                    var closed = false
                    while (i < text.length) {
                        val c = text[i]
                        if (c == '\\' && i + 1 < text.length) {
                            val next = text[i + 1]
                            sb.append(
                                when (next) {
                                    '"' -> '"'
                                    '\\' -> '\\'
                                    'n' -> '\n'
                                    'r' -> '\r'
                                    't' -> '\t'
                                    else -> next
                                },
                            )
                            i += 2
                        } else if (c == '"') {
                            i++
                            closed = true
                            break
                        } else {
                            sb.append(c)
                            i++
                        }
                    }
                    if (!closed) throw IllegalArgumentException("引号未闭合（位置 $start）")
                    tokens.add(Token(TokenType.Quoted, sb.toString(), start))
                }
                ch == '\'' -> {
                    val start = i
                    val sb = StringBuilder()
                    i++
                    var closed = false
                    while (i < text.length) {
                        val c = text[i]
                        if (c == '\\' && i + 1 < text.length && (text[i + 1] == '\'' || text[i + 1] == '\\')) {
                            sb.append(text[i + 1])
                            i += 2
                        } else if (c == '\'') {
                            i++
                            closed = true
                            break
                        } else {
                            sb.append(c)
                            i++
                        }
                    }
                    if (!closed) throw IllegalArgumentException("原始字符串未闭合（位置 $start）")
                    tokens.add(Token(TokenType.Raw, sb.toString(), start))
                }
                ch == '`' -> {
                    val start = i
                    val sb = StringBuilder()
                    i++
                    var closed = false
                    while (i < text.length) {
                        val c = text[i]
                        if (c == '\\' && i + 1 < text.length && (text[i + 1] == '`' || text[i + 1] == '\\')) {
                            sb.append(text[i + 1])
                            i += 2
                        } else if (c == '`') {
                            i++
                            closed = true
                            break
                        } else {
                            sb.append(c)
                            i++
                        }
                    }
                    if (!closed) throw IllegalArgumentException("反引号字面量未闭合（位置 $start）")
                    tokens.add(Token(TokenType.JsonLiteral, sb.toString().trim(), start))
                }
                else -> {
                    val pos = i
                    val two = if (i + 1 < text.length) text.substring(i, i + 2) else ""
                    val matched = when (two) {
                        "||" -> Token(TokenType.Or, two, pos)
                        "&&" -> Token(TokenType.And, two, pos)
                        "==" -> Token(TokenType.Eq, two, pos)
                        "!=" -> Token(TokenType.Ne, two, pos)
                        "<=" -> Token(TokenType.Le, two, pos)
                        ">=" -> Token(TokenType.Ge, two, pos)
                        else -> null
                    }
                    if (matched != null) {
                        tokens.add(matched)
                        i += 2
                    } else {
                        val single = when (ch) {
                            '.' -> Token(TokenType.Dot, ".", pos)
                            '*' -> Token(TokenType.Star, "*", pos)
                            '[' -> Token(TokenType.LBracket, "[", pos)
                            ']' -> Token(TokenType.RBracket, "]", pos)
                            '{' -> Token(TokenType.LBrace, "{", pos)
                            '}' -> Token(TokenType.RBrace, "}", pos)
                            '(' -> Token(TokenType.LParen, "(", pos)
                            ')' -> Token(TokenType.RParen, ")", pos)
                            ',' -> Token(TokenType.Comma, ",", pos)
                            ':' -> Token(TokenType.Colon, ":", pos)
                            '|' -> Token(TokenType.Pipe, "|", pos)
                            '!' -> Token(TokenType.Bang, "!", pos)
                            '<' -> Token(TokenType.Lt, "<", pos)
                            '>' -> Token(TokenType.Gt, ">", pos)
                            '?' -> Token(TokenType.Question, "?", pos)
                            '@' -> Token(TokenType.At, "@", pos)
                            '&' -> Token(TokenType.Amp, "&", pos)
                            else -> throw IllegalArgumentException("无法识别的字符 '$ch'（位置 $pos）")
                        }
                        tokens.add(single)
                        i++
                    }
                }
            }
        }
        return tokens
    }

    private class Parser(private val tokens: List<Token>) {
        private var pos = 0

        fun atEnd(): Boolean = pos >= tokens.size
        fun peek(offset: Int = 0): Token? = tokens.getOrNull(pos + offset)

        private fun advance(): Token = tokens[pos++]

        private fun match(type: TokenType): Boolean {
            if (peek()?.type == type) {
                pos++
                return true
            }
            return false
        }

        private fun expect(type: TokenType, message: String): Token =
            peek()?.takeIf { it.type == type }?.also { pos++ } ?: throw IllegalArgumentException(message)

        fun parsePipe(): Expr {
            var left = parseOr()
            while (match(TokenType.Pipe)) {
                left = Expr.Pipe(left, parseOr())
            }
            return left
        }

        private fun parseOr(): Expr {
            var left = parseAnd()
            while (match(TokenType.Or)) {
                left = Expr.OrExpr(left, parseAnd())
            }
            return left
        }

        private fun parseAnd(): Expr {
            var left = parseNot()
            while (match(TokenType.And)) {
                left = Expr.AndExpr(left, parseNot())
            }
            return left
        }

        private fun parseNot(): Expr = if (match(TokenType.Bang)) Expr.NotExpr(parseNot()) else parseComparison()

        private fun parseComparison(): Expr {
            val left = parsePostfix()
            val op = peek()?.type
            if (op in setOf(TokenType.Eq, TokenType.Ne, TokenType.Lt, TokenType.Le, TokenType.Gt, TokenType.Ge)) {
                advance()
                return Expr.Compare(op!!, left, parsePostfix())
            }
            return left
        }

        private fun parsePostfix(): Expr {
            var expr = parseAtom()
            while (true) {
                when (peek()?.type) {
                    TokenType.Dot -> {
                        advance()
                        when (peek()?.type) {
                            TokenType.Star -> {
                                advance()
                                expr = appendStep(expr) { inner -> Expr.Projection(Expr.ObjectValues(inner), Expr.Current) }
                            }
                            TokenType.LBracket -> {
                                advance()
                                expr = appendStep(expr) { inner -> parseMultiSelectList(inner) }
                            }
                            TokenType.LBrace -> {
                                advance()
                                expr = appendStep(expr) { inner -> parseMultiSelectHash(inner) }
                            }
                            TokenType.Ident, TokenType.Quoted -> {
                                val name = advance().text
                                expr = appendStep(expr) { inner -> Expr.GetField(inner, name) }
                            }
                            else -> throw IllegalArgumentException("'.' 后缺少字段名")
                        }
                    }
                    TokenType.LBracket -> {
                        advance()
                        expr = parseBracketStep(expr)
                    }
                    else -> return expr
                }
            }
        }

        private fun parseAtom(): Expr {
            val token = peek() ?: throw IllegalArgumentException("表达式不完整")
            return when (token.type) {
                TokenType.Ident -> {
                    advance()
                    if (match(TokenType.LParen)) {
                        val args = mutableListOf<Expr>()
                        if (!match(TokenType.RParen)) {
                            while (true) {
                                if (match(TokenType.Amp)) {
                                    args.add(Expr.ExprRef(parsePipe()))
                                } else {
                                    args.add(parsePipe())
                                }
                                if (match(TokenType.Comma)) continue
                                expect(TokenType.RParen, "函数 ${token.text} 缺少右括号")
                                break
                            }
                        }
                        Expr.FunctionCall(token.text, args)
                    } else {
                        Expr.GetField(Expr.Current, token.text)
                    }
                }
                TokenType.Quoted -> {
                    advance()
                    Expr.GetField(Expr.Current, token.text)
                }
                TokenType.Raw -> {
                    advance()
                    Expr.Literal(JsonPrimitive(token.text))
                }
                TokenType.JsonLiteral -> {
                    advance()
                    val parsed = runCatching { Json.parseToJsonElement(token.text) }.getOrElse {
                        throw IllegalArgumentException("无效的 JSON 字面量：${token.text}")
                    }
                    Expr.Literal(parsed)
                }
                TokenType.Number -> {
                    advance()
                    val value = token.text.toLongOrNull()?.let { JsonPrimitive(it) }
                        ?: token.text.toDoubleOrNull()?.let { JsonPrimitive(it) }
                        ?: throw IllegalArgumentException("无效的数字：${token.text}")
                    Expr.Literal(value)
                }
                TokenType.At -> {
                    advance()
                    Expr.Current
                }
                TokenType.Star -> {
                    advance()
                    Expr.Projection(Expr.ObjectValues(Expr.Current), Expr.Current)
                }
                TokenType.LBracket -> {
                    advance()
                    parseBracketStep(Expr.Current)
                }
                TokenType.LBrace -> {
                    advance()
                    parseMultiSelectHash(Expr.Current)
                }
                TokenType.LParen -> {
                    advance()
                    val inner = parsePipe()
                    expect(TokenType.RParen, "缺少右括号")
                    inner
                }
                else -> throw IllegalArgumentException("无法解析的表达式片段：${token.text}（位置 ${token.position}）")
            }
        }

        private fun appendStep(expr: Expr, build: (Expr) -> Expr): Expr =
            if (expr is Expr.Projection) expr.copy(rhs = build(expr.rhs)) else build(expr)

        private fun parseBracketStep(base: Expr): Expr {
            when {
                match(TokenType.Star) -> {
                    expect(TokenType.RBracket, "通配符缺少右括号")
                    return appendStep(base) { inner -> Expr.Projection(inner, Expr.Current) }
                }
                match(TokenType.RBracket) -> {
                    return appendStep(base) { inner -> Expr.Projection(Expr.Flatten(inner), Expr.Current) }
                }
                match(TokenType.Question) -> {
                    val condition = parsePipe()
                    expect(TokenType.RBracket, "过滤表达式缺少右括号")
                    return appendStep(base) { inner -> Expr.Projection(Expr.Filter(inner, condition), Expr.Current) }
                }
                peek()?.type == TokenType.Number || peek()?.type == TokenType.Colon -> {
                    var start: Int? = null
                    var stop: Int? = null
                    var step: Int? = null
                    if (peek()?.type == TokenType.Number) {
                        start = advance().text.toIntOrNull() ?: throw IllegalArgumentException("无效的索引")
                    }
                    if (match(TokenType.Colon)) {
                        if (peek()?.type == TokenType.Number) {
                            stop = advance().text.toIntOrNull() ?: throw IllegalArgumentException("无效的切片")
                        }
                        if (match(TokenType.Colon)) {
                            if (peek()?.type == TokenType.Number) {
                                step = advance().text.toIntOrNull() ?: throw IllegalArgumentException("无效的切片步长")
                            }
                        }
                        expect(TokenType.RBracket, "切片缺少右括号")
                        val safeStart = start
                        val safeStop = stop
                        val safeStep = step
                        return appendStep(base) { inner ->
                            Expr.Projection(Expr.Slice(inner, safeStart, safeStop, safeStep), Expr.Current)
                        }
                    }
                    val index = start ?: throw IllegalArgumentException("索引缺失")
                    expect(TokenType.RBracket, "索引缺少右括号")
                    return appendStep(base) { inner -> Expr.Index(inner, index) }
                }
                peek()?.type == TokenType.Quoted || peek()?.type == TokenType.Raw -> {
                    val saved = pos
                    val keyToken = advance()
                    if (peek()?.type == TokenType.RBracket) {
                        advance()
                        return appendStep(base) { inner -> Expr.GetField(inner, keyToken.text) }
                    }
                    pos = saved
                    val items = parseExprList()
                    expect(TokenType.RBracket, "多选列表缺少右括号")
                    return appendStep(base) { inner -> Expr.MultiList(inner, items) }
                }
                else -> {
                    val items = parseExprList()
                    expect(TokenType.RBracket, "多选列表缺少右括号")
                    return appendStep(base) { inner -> Expr.MultiList(inner, items) }
                }
            }
        }

        private fun parseExprList(): List<Expr> {
            val items = mutableListOf<Expr>()
            if (peek()?.type == TokenType.RBracket) return items
            while (true) {
                items.add(parsePipe())
                if (match(TokenType.Comma)) {
                    if (peek()?.type == TokenType.RBracket) break
                    continue
                }
                break
            }
            return items
        }

        private fun parseMultiSelectList(base: Expr): Expr {
            val items = parseExprList()
            expect(TokenType.RBracket, "多选列表缺少右括号")
            return Expr.MultiList(base, items)
        }

        private fun parseMultiSelectHash(base: Expr): Expr {
            val entries = mutableListOf<Pair<String, Expr>>()
            if (!match(TokenType.RBrace)) {
                while (true) {
                    val keyToken = peek()
                    val key = when (keyToken?.type) {
                        TokenType.Ident, TokenType.Quoted, TokenType.Raw -> advance().text
                        else -> throw IllegalArgumentException("对象投影缺少字段名")
                    }
                    expect(TokenType.Colon, "对象投影 $key 后缺少冒号")
                    entries.add(key to parsePipe())
                    if (match(TokenType.Comma)) continue
                    expect(TokenType.RBrace, "对象投影缺少右花括号")
                    break
                }
            }
            return Expr.MultiHash(base, entries)
        }
    }

    private fun eval(expr: Expr, current: JsonElement): JsonElement? {
        return when (expr) {
        Expr.Current -> current
        is Expr.GetField -> {
            val base = eval(expr.base, current) as? JsonObject ?: return null
            base[expr.name]
        }
        is Expr.Index -> {
            val array = eval(expr.base, current) as? JsonArray ?: return null
            val index = if (expr.index < 0) array.size + expr.index else expr.index
            array.getOrNull(index)
        }
        is Expr.Slice -> {
            val array = eval(expr.base, current) as? JsonArray ?: return null
            slice(array, expr.start, expr.stop, expr.step)
        }
        is Expr.MultiList -> {
            val base = eval(expr.base, current)
            if (expr.base != Expr.Current && base == null) return null
            val context = base ?: JsonNull
            JsonArray(expr.items.map { eval(it, context) ?: JsonNull })
        }
        is Expr.MultiHash -> {
            val base = eval(expr.base, current)
            if (expr.base != Expr.Current && base == null) return null
            val context = base ?: JsonNull
            buildJsonObject {
                expr.entries.forEach { (key, value) ->
                    put(key, eval(value, context) ?: JsonNull)
                }
            }
        }
        is Expr.Projection -> {
            val base = eval(expr.base, current) as? JsonArray ?: return null
            val out = mutableListOf<JsonElement>()
            for (item in base) {
                val value = eval(expr.rhs, item) ?: continue
                if (value is JsonNull) continue
                out.add(value)
            }
            JsonArray(out)
        }
        is Expr.ObjectValues -> {
            val obj = eval(expr.base, current) as? JsonObject ?: return null
            JsonArray(obj.values.toList())
        }
        is Expr.Flatten -> {
            val array = eval(expr.base, current) as? JsonArray ?: return null
            val out = mutableListOf<JsonElement>()
            for (item in array) {
                if (item is JsonArray) out.addAll(item) else out.add(item)
            }
            JsonArray(out)
        }
        is Expr.Filter -> {
            val array = eval(expr.base, current) as? JsonArray ?: return null
            JsonArray(array.filter { item -> truthy(eval(expr.condition, item)) })
        }
        is Expr.Pipe -> {
            val left = eval(expr.left, current) ?: JsonNull
            eval(expr.right, left)
        }
        is Expr.OrExpr -> {
            val left = eval(expr.left, current)
            if (truthy(left)) left else eval(expr.right, current)
        }
        is Expr.AndExpr -> {
            val left = eval(expr.left, current)
            if (!truthy(left)) left else eval(expr.right, current)
        }
        is Expr.NotExpr -> JsonPrimitive(!truthy(eval(expr.value, current)))
        is Expr.Compare -> {
            val left = eval(expr.left, current) ?: JsonNull
            val right = eval(expr.right, current) ?: JsonNull
            JsonPrimitive(compare(expr.op, left, right))
        }
        is Expr.Literal -> expr.value
        is Expr.ExprRef -> null
        is Expr.FunctionCall -> callFunction(expr.name, expr.args, current)
    }
    }

    private fun slice(array: JsonArray, startRaw: Int?, stopRaw: Int?, stepRaw: Int?): JsonArray {
        val step = stepRaw ?: 1
        require(step != 0) { "切片步长不能为 0" }
        val size = array.size
        val out = mutableListOf<JsonElement>()
        if (step > 0) {
            var start = startRaw ?: 0
            if (start < 0) start += size
            var stop = stopRaw ?: size
            if (stop < 0) stop += size
            start = start.coerceIn(0, size)
            stop = stop.coerceIn(0, size)
            var index = start
            while (index < stop) {
                array.getOrNull(index)?.let { out.add(it) }
                index += step
            }
        } else {
            var start = startRaw ?: (size - 1)
            if (start < 0) start += size
            var stop = stopRaw ?: -1
            if (stop < 0 && stopRaw != null) stop += size
            start = start.coerceIn(-1, size - 1)
            stop = stop.coerceIn(-1, size - 1)
            var index = start
            while (index > stop && index >= 0) {
                array.getOrNull(index)?.let { out.add(it) }
                index += step
            }
        }
        return JsonArray(out)
    }

    private fun truthy(value: JsonElement?): Boolean = when (value) {
        null, JsonNull -> false
        is JsonArray -> value.isNotEmpty()
        is JsonObject -> value.isNotEmpty()
        is JsonPrimitive -> when {
            value.isString -> value.content.isNotEmpty()
            else -> value.booleanOrNull ?: true
        }
    }

    private fun compare(op: TokenType, left: JsonElement, right: JsonElement): Boolean {
        if (op == TokenType.Eq) return jsonEquals(left, right)
        if (op == TokenType.Ne) return !jsonEquals(left, right)
        val lp = left as? JsonPrimitive ?: return false
        val rp = right as? JsonPrimitive ?: return false
        val cmp = when {
            lp.isString && rp.isString -> lp.content.compareTo(rp.content)
            !lp.isString && !rp.isString -> {
                val ln = lp.content.toDoubleOrNull() ?: return false
                val rn = rp.content.toDoubleOrNull() ?: return false
                ln.compareTo(rn)
            }
            else -> return false
        }
        return when (op) {
            TokenType.Lt -> cmp < 0
            TokenType.Le -> cmp <= 0
            TokenType.Gt -> cmp > 0
            TokenType.Ge -> cmp >= 0
            else -> false
        }
    }

    private fun jsonEquals(left: JsonElement?, right: JsonElement?): Boolean {
        val a = left ?: JsonNull
        val b = right ?: JsonNull
        if (a is JsonPrimitive && b is JsonPrimitive && !a.isString && !b.isString) {
            val an = a.content.toDoubleOrNull()
            val bn = b.content.toDoubleOrNull()
            if (an != null && bn != null) return an == bn
        }
        return a == b
    }

    private fun callFunction(name: String, argExprs: List<Expr>, current: JsonElement): JsonElement? {
        fun arg(index: Int): JsonElement? = argExprs.getOrNull(index)?.let { eval(it, current) }

        return when (name) {
            "length" -> when (val value = arg(0)) {
                is JsonArray -> JsonPrimitive(value.size)
                is JsonObject -> JsonPrimitive(value.size)
                is JsonPrimitive -> if (value.isString) JsonPrimitive(codePointLength(value.content))
                else throw IllegalArgumentException("length() 参数必须是字符串、数组或对象")
                else -> throw IllegalArgumentException("length() 参数必须是字符串、数组或对象")
            }
            "keys" -> {
                val obj = arg(0) as? JsonObject ?: throw IllegalArgumentException("keys() 参数必须是对象")
                JsonArray(obj.keys.map { JsonPrimitive(it) })
            }
            "values" -> {
                val obj = arg(0) as? JsonObject ?: throw IllegalArgumentException("values() 参数必须是对象")
                JsonArray(obj.values.toList())
            }
            "contains" -> {
                val subject = arg(0) ?: JsonNull
                val search = arg(1) ?: JsonNull
                when (subject) {
                    is JsonArray -> JsonPrimitive(subject.any { jsonEquals(it, search) })
                    is JsonPrimitive -> if (subject.isString) {
                        val needle = (search as? JsonPrimitive)?.content ?: throw IllegalArgumentException("contains() 字符串查找值必须是字符串")
                        JsonPrimitive(subject.content.contains(needle))
                    } else {
                        throw IllegalArgumentException("contains() 第一参数必须是数组或字符串")
                    }
                    else -> throw IllegalArgumentException("contains() 第一参数必须是数组或字符串")
                }
            }
            "starts_with" -> {
                val s = requireString(arg(0), "starts_with")
                val prefix = requireString(arg(1), "starts_with")
                JsonPrimitive(s.startsWith(prefix))
            }
            "ends_with" -> {
                val s = requireString(arg(0), "ends_with")
                val suffix = requireString(arg(1), "ends_with")
                JsonPrimitive(s.endsWith(suffix))
            }
            "join" -> {
                val glue = requireString(arg(0), "join")
                val array = arg(1) as? JsonArray ?: throw IllegalArgumentException("join() 第二参数必须是字符串数组")
                val parts = array.map {
                    val p = it as? JsonPrimitive
                    if (p == null || !p.isString) throw IllegalArgumentException("join() 数组元素必须是字符串")
                    p.content
                }
                JsonPrimitive(parts.joinToString(glue))
            }
            "type" -> JsonPrimitive(
                when (val value = arg(0)) {
                    null, JsonNull -> "null"
                    is JsonArray -> "array"
                    is JsonObject -> "object"
                    is JsonPrimitive -> when {
                        value.isString -> "string"
                        value.booleanOrNull != null -> "boolean"
                        else -> "number"
                    }
                },
            )
            "to_string" -> {
                val value = arg(0) ?: JsonNull
                if (value is JsonPrimitive && value.isString) value else JsonPrimitive(compactJson(value))
            }
            "to_number" -> when (val value = arg(0)) {
                is JsonPrimitive -> if (value.isString) {
                    val parsed = value.content.trim().toDoubleOrNull()
                    parsed?.let { numberElement(it) }
                } else {
                    value
                }
                else -> null
            }
            "to_boolean" -> when (val value = arg(0)) {
                is JsonPrimitive -> {
                    val bool = value.booleanOrNull
                    when {
                        bool != null -> JsonPrimitive(bool)
                        value.isString -> null
                        else -> JsonPrimitive(value.content.toDoubleOrNull()?.let { it != 0.0 } ?: false)
                    }
                }
                else -> null
            }
            "to_array" -> when (val value = arg(0)) {
                is JsonArray -> value
                null, JsonNull -> JsonNull
                else -> JsonArray(listOf(value))
            }
            "sort" -> sortArray(arg(0))
            "sort_by" -> sortBy(arg(0), (argExprs.getOrNull(1) as? Expr.ExprRef)?.expr)
            "max" -> maxMin(arg(0), max = true)
            "min" -> maxMin(arg(0), max = false)
            "max_by" -> maxMinBy(arg(0), (argExprs.getOrNull(1) as? Expr.ExprRef)?.expr, max = true)
            "min_by" -> maxMinBy(arg(0), (argExprs.getOrNull(1) as? Expr.ExprRef)?.expr, max = false)
            "sum" -> {
                val array = arg(0) as? JsonArray ?: throw IllegalArgumentException("sum() 参数必须是数字数组")
                numberElement(array.sumOf { numberValue(it, "sum") })
            }
            "avg" -> {
                val array = arg(0) as? JsonArray ?: throw IllegalArgumentException("avg() 参数必须是数字数组")
                require(array.isNotEmpty()) { "avg() 不能对空数组求平均" }
                JsonPrimitive(array.sumOf { numberValue(it, "avg") } / array.size)
            }
            "reverse" -> when (val value = arg(0)) {
                is JsonArray -> JsonArray(value.reversed())
                is JsonPrimitive -> if (value.isString) JsonPrimitive(reverseCodePoints(value.content))
                else throw IllegalArgumentException("reverse() 参数必须是数组或字符串")
                else -> throw IllegalArgumentException("reverse() 参数必须是数组或字符串")
            }
            "merge" -> buildJsonObject {
                argExprs.forEach { expr ->
                    val value = eval(expr, current) as? JsonObject
                        ?: throw IllegalArgumentException("merge() 参数必须是对象")
                    value.forEach { (key, item) -> put(key, item) }
                }
            }
            "map" -> {
                val ref = (argExprs.getOrNull(0) as? Expr.ExprRef)?.expr
                    ?: throw IllegalArgumentException("map() 第一参数必须是表达式引用 &expr")
                val array = arg(1) as? JsonArray ?: throw IllegalArgumentException("map() 第二参数必须是数组")
                JsonArray(array.map { eval(ref, it) ?: JsonNull })
            }
            "abs" -> JsonPrimitive(abs(numberValue(arg(0), "abs")))
            "ceil" -> JsonPrimitive(ceil(numberValue(arg(0), "ceil")).toLong())
            "floor" -> JsonPrimitive(floor(numberValue(arg(0), "floor")).toLong())
            "round" -> JsonPrimitive(round(numberValue(arg(0), "round")).toLong())
            "not_null" -> argExprs.asSequence().map { eval(it, current) }.firstOrNull { it != null && it !is JsonNull }
            "first" -> when (val value = arg(0)) {
                is JsonArray -> value.firstOrNull()
                else -> throw IllegalArgumentException("first() 参数必须是数组")
            }
            "last" -> when (val value = arg(0)) {
                is JsonArray -> value.lastOrNull()
                else -> throw IllegalArgumentException("last() 参数必须是数组")
            }
            else -> throw IllegalArgumentException("未知的 JMESPath 函数：$name")
        }
    }

    private fun requireString(value: JsonElement?, function: String): String {
        val primitive = value as? JsonPrimitive
        if (primitive == null || !primitive.isString) {
            throw IllegalArgumentException("$function() 参数必须是字符串")
        }
        return primitive.content
    }

    private fun numberElement(value: Double): JsonPrimitive =
        if (value == floor(value) && abs(value) < 1e15) JsonPrimitive(value.toLong()) else JsonPrimitive(value)

    private fun numberValue(value: JsonElement?, function: String): Double {
        val primitive = value as? JsonPrimitive
        if (primitive == null || primitive.isString) throw IllegalArgumentException("$function() 参数必须是数字")
        return primitive.content.toDoubleOrNull() ?: throw IllegalArgumentException("$function() 参数必须是数字")
    }

    private fun sortArray(value: JsonElement?): JsonArray {
        val array = value as? JsonArray ?: throw IllegalArgumentException("sort() 参数必须是数组")
        val items = array.toList()
        if (items.isEmpty()) return JsonArray(emptyList())
        val allNumbers = items.all { it is JsonPrimitive && !it.isString && it.content.toDoubleOrNull() != null }
        val allStrings = items.all { it is JsonPrimitive && it.isString }
        require(allNumbers || allStrings) { "sort() 仅支持同质的数字或字符串数组" }
        val sorted = if (allNumbers) {
            items.sortedBy { (it as JsonPrimitive).content.toDouble() }
        } else {
            items.sortedBy { (it as JsonPrimitive).content }
        }
        return JsonArray(sorted)
    }

    private fun sortBy(value: JsonElement?, refExpr: Expr?): JsonArray {
        val array = value as? JsonArray ?: throw IllegalArgumentException("sort_by() 第一参数必须是数组")
        val ref = refExpr ?: throw IllegalArgumentException("sort_by() 第二参数必须是表达式引用 &expr")
        if (array.isEmpty()) return JsonArray(emptyList())
        val keys = array.map { eval(ref, it) ?: throw IllegalArgumentException("sort_by() 键值不能为空") }
        val allNumbers = keys.all { it is JsonPrimitive && !it.isString && it.content.toDoubleOrNull() != null }
        val allStrings = keys.all { it is JsonPrimitive && it.isString }
        require(allNumbers || allStrings) { "sort_by() 键值必须是同质数字或字符串" }
        val order = array.indices.sortedWith(
            Comparator { a, b ->
                if (allNumbers) {
                    (keys[a] as JsonPrimitive).content.toDouble().compareTo((keys[b] as JsonPrimitive).content.toDouble())
                } else {
                    (keys[a] as JsonPrimitive).content.compareTo((keys[b] as JsonPrimitive).content)
                }
            },
        )
        return JsonArray(order.map { array[it] })
    }

    private fun maxMin(value: JsonElement?, max: Boolean): JsonElement? {
        val array = value as? JsonArray ?: throw IllegalArgumentException("max()/min() 参数必须是数组")
        if (array.isEmpty()) return null
        val allNumbers = array.all { it is JsonPrimitive && !it.isString && it.content.toDoubleOrNull() != null }
        val allStrings = array.all { it is JsonPrimitive && it.isString }
        require(allNumbers || allStrings) { "max()/min() 仅支持同质数字或字符串数组" }
        return if (allNumbers) {
            if (max) array.maxByOrNull { (it as JsonPrimitive).content.toDouble() }
            else array.minByOrNull { (it as JsonPrimitive).content.toDouble() }
        } else {
            if (max) array.maxByOrNull { (it as JsonPrimitive).content }
            else array.minByOrNull { (it as JsonPrimitive).content }
        }
    }

    private fun maxMinBy(value: JsonElement?, refExpr: Expr?, max: Boolean): JsonElement? {
        val array = value as? JsonArray ?: throw IllegalArgumentException("max_by()/min_by() 第一参数必须是数组")
        val ref = refExpr ?: throw IllegalArgumentException("max_by()/min_by() 第二参数必须是表达式引用 &expr")
        if (array.isEmpty()) return null
        val keys = array.map { eval(ref, it) ?: throw IllegalArgumentException("max_by()/min_by() 键值不能为空") }
        val allNumbers = keys.all { it is JsonPrimitive && !it.isString && it.content.toDoubleOrNull() != null }
        val allStrings = keys.all { it is JsonPrimitive && it.isString }
        require(allNumbers || allStrings) { "max_by()/min_by() 键值必须是同质数字或字符串" }
        val candidate = if (allNumbers) {
            val pairs = array.indices.map { (keys[it] as JsonPrimitive).content.toDouble() to array[it] }
            if (max) pairs.maxByOrNull { it.first } else pairs.minByOrNull { it.first }
        } else {
            val pairs = array.indices.map { (keys[it] as JsonPrimitive).content to array[it] }
            if (max) pairs.maxByOrNull { it.first } else pairs.minByOrNull { it.first }
        }
        return candidate?.second
    }

    private fun codePointLength(text: String): Int {
        var count = 0
        var i = 0
        while (i < text.length) {
            i += if (text[i].isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()) 2 else 1
            count++
        }
        return count
    }

    private fun reverseCodePoints(text: String): String {
        val points = mutableListOf<String>()
        var i = 0
        while (i < text.length) {
            val pair = text[i].isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()
            points.add(text.substring(i, i + if (pair) 2 else 1))
            i += if (pair) 2 else 1
        }
        return points.reversed().joinToString("")
    }

    private fun compactJson(value: JsonElement): String {
        if (value is JsonPrimitive && value.isString) return value.content
        return Json.encodeToString(JsonElement.serializer(), value)
    }
}

/** JSON → YAML / XML / TOML / JSON5 / Properties / URL 参数（与桌面端 json-formats.ts 同口径）。 */
object JsonFormatConverters {
    private val invalidXmlTagCharPattern = Regex("[^A-Za-z0-9_.-]")
    private val tomlBareKeyPattern = Regex("[A-Za-z0-9_-]+")
    private val json5BareKeyPattern = Regex("[A-Za-z_$][A-Za-z0-9_$]*")
    private val pretty = Json {
        prettyPrint = true
        prettyPrintIndent = "  "
    }

    fun render(value: JsonElement): String =
        if (value is JsonNull) "null" else pretty.encodeToString(JsonElement.serializer(), value)

    // —— YAML ——

    fun toYaml(value: JsonElement): String {
        val lines = mutableListOf<String>()
        when {
            value is JsonObject && value.isNotEmpty() -> emitYamlMapping(value, 0, lines)
            value is JsonArray && value.isNotEmpty() -> emitYamlSequence(value, 0, lines)
            else -> lines.add(yamlInline(value))
        }
        return lines.joinToString("\n")
    }

    private fun emitYamlMapping(
        obj: JsonObject,
        indent: Int,
        lines: MutableList<String>,
        firstPrefix: String? = null,
    ) {
        val pad = " ".repeat(indent)
        obj.entries.forEachIndexed { index, (key, child) ->
            val prefix = if (firstPrefix != null && index == 0) firstPrefix else pad
            val keyText = yamlString(key)
            when {
                child is JsonObject && child.isNotEmpty() -> {
                    lines.add("$prefix$keyText:")
                    emitYamlMapping(child, indent + 2, lines)
                }
                child is JsonArray && child.isNotEmpty() -> {
                    lines.add("$prefix$keyText:")
                    emitYamlSequence(child, indent + 2, lines)
                }
                else -> lines.add("$prefix$keyText: ${yamlInline(child)}")
            }
        }
    }

    private fun emitYamlSequence(array: JsonArray, indent: Int, lines: MutableList<String>) {
        val pad = " ".repeat(indent)
        for (item in array) {
            when {
                item is JsonObject && item.isNotEmpty() -> {
                    emitYamlMapping(item, indent + 2, lines, firstPrefix = "$pad- ")
                }
                item is JsonArray && item.isNotEmpty() -> {
                    lines.add("$pad-")
                    emitYamlSequence(item, indent + 2, lines)
                }
                else -> lines.add("$pad- ${yamlInline(item)}")
            }
        }
    }

    private fun yamlInline(value: JsonElement): String = when (value) {
        JsonNull -> "null"
        is JsonPrimitive -> if (value.isString) yamlString(value.content) else value.content
        is JsonArray -> if (value.isEmpty()) "[]" else compactJson(value)
        is JsonObject -> if (value.isEmpty()) "{}" else compactJson(value)
    }

    private fun yamlString(text: String): String {
        if (text.isEmpty()) return "\"\""
        val reserved = text.lowercase() in setOf("true", "false", "null", "~", "yes", "no", "on", "off")
        val plain = !reserved &&
            text == text.trim() &&
            text.first() !in "-?:,[]{}#&*!|>'\"%@`" &&
            !text.contains(": ") &&
            !text.contains(" #") &&
            text.none { it == '\n' || it == '\r' || it == '\t' || it.code < 0x20 } &&
            text.toDoubleOrNull() == null
        return if (plain) text else quoteJson(text)
    }

    private fun quoteJson(text: String): String =
        Json.encodeToString(JsonElement.serializer(), JsonPrimitive(text))

    // —— XML ——

    fun toXml(value: JsonElement): String {
        val lines = mutableListOf<String>()
        fun emit(tag: String, node: JsonElement, indent: Int) {
            val pad = "  ".repeat(indent)
            when (node) {
                JsonNull -> lines.add("$pad<$tag/>")
                is JsonPrimitive -> lines.add("$pad<$tag>${escapeXmlText(node.content)}</$tag>")
                is JsonArray -> node.forEach { emit(tag, it, indent) }
                is JsonObject -> {
                    val attributes = node.entries.filter { it.key.startsWith("@") }
                    val children = node.entries.filterNot { it.key.startsWith("@") }
                    val textEntry = children.firstOrNull { it.key == "#text" }
                    val elements = children.filterNot { it.key == "#text" }
                    val attrPart = attributes.joinToString("") { (key, attr) ->
                        val text = (attr as? JsonPrimitive)?.content ?: if (attr is JsonNull) "" else compactJson(attr)
                        " ${xmlTagName(key.removePrefix("@"))}=\"${escapeXmlAttr(text)}\""
                    }
                    val innerText = textEntry?.let { entry ->
                        val v = entry.value
                        (v as? JsonPrimitive)?.content ?: if (v is JsonNull) "" else compactJson(v)
                    }.orEmpty()
                    when {
                        elements.isEmpty() && innerText.isEmpty() -> lines.add("$pad<$tag$attrPart/>")
                        elements.isEmpty() -> lines.add("$pad<$tag$attrPart>${escapeXmlText(innerText)}</$tag>")
                        else -> {
                            lines.add("$pad<$tag$attrPart>")
                            if (innerText.isNotEmpty()) lines.add("${"  ".repeat(indent + 1)}${escapeXmlText(innerText)}")
                            elements.forEach { (key, child) -> emit(xmlTagName(key), child, indent + 1) }
                            lines.add("$pad</$tag>")
                        }
                    }
                }
            }
        }
        when (value) {
            is JsonObject -> if (value.isNotEmpty()) {
                value.forEach { (key, child) -> emit(xmlTagName(key), child, 0) }
            } else {
                emit("root", value, 0)
            }
            is JsonArray -> {
                lines.add("<root>")
                value.forEach { emit("item", it, 1) }
                lines.add("</root>")
            }
            else -> emit("root", value, 0)
        }
        return (listOf("<?xml version=\"1.0\" encoding=\"UTF-8\"?>") + lines).joinToString("\n")
    }

    private fun xmlTagName(key: String): String {
        val cleaned = invalidXmlTagCharPattern.replace(key, "_")
        if (cleaned.isEmpty() || cleaned.first().let { it.isDigit() || it == '.' || it == '-' }) {
            val prefixed = "_$cleaned"
            val trimmed = prefixed.trimStart('_', '.', '-')
            return if (trimmed.isEmpty()) "item" else "_$trimmed"
        }
        return cleaned
    }

    private fun escapeXmlText(text: String): String =
        text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    private fun escapeXmlAttr(text: String): String =
        escapeXmlText(text).replace("\"", "&quot;")

    // —— TOML ——

    fun toToml(value: JsonElement): String {
        require(value is JsonObject) { "TOML 根节点必须是对象" }
        val lines = mutableListOf<String>()
        emitTomlTable(lines, emptyList(), value)
        return lines.joinToString("\n")
    }

    private fun tomlKey(key: String): String =
        if (tomlBareKeyPattern.matches(key)) key else quoteJson(key)

    private fun tomlScalar(value: JsonElement): String = when (value) {
        JsonNull -> "\"\""
        is JsonPrimitive -> if (value.isString) quoteJson(value.content) else value.content
        else -> quoteJson(compactJson(value))
    }

    private fun tomlInlineArray(array: JsonArray): String? {
        if (array.any { it is JsonObject || it is JsonArray }) return null
        return "[" + array.joinToString(", ") { tomlScalar(it) } + "]"
    }

    private fun emitTomlTable(lines: MutableList<String>, path: List<String>, obj: JsonObject) {
        if (path.isNotEmpty()) {
            if (lines.isNotEmpty()) lines.add("")
            lines.add("[${path.joinToString(".") { tomlKey(it) }}]")
        }
        val inline = obj.entries.filter { (_, v) ->
            v !is JsonObject && (v !is JsonArray || tomlInlineArray(v) != null)
        }
        val arrayOfTables = obj.entries.filter { (_, v) -> v is JsonArray && tomlInlineArray(v) == null }
        val tables = obj.entries.filter { (_, v) -> v is JsonObject }
        for ((key, value) in inline) {
            val rendered = if (value is JsonArray) tomlInlineArray(value) ?: "[]" else tomlScalar(value)
            lines.add("${tomlKey(key)} = $rendered")
        }
        for ((key, value) in arrayOfTables) {
            val items = value as JsonArray
            for (item in items) {
                if (item is JsonObject) emitTomlArrayOfTables(lines, path + key, item)
            }
        }
        for ((key, value) in tables) {
            emitTomlTable(lines, path + key, value as JsonObject)
        }
    }

    private fun emitTomlArrayOfTables(lines: MutableList<String>, path: List<String>, item: JsonObject) {
        if (lines.isNotEmpty()) lines.add("")
        lines.add("[[${path.joinToString(".") { tomlKey(it) }}]]")
        val inline = item.entries.filter { (_, v) ->
            v !is JsonObject && (v !is JsonArray || tomlInlineArray(v) != null)
        }
        val arrayOfTables = item.entries.filter { (_, v) -> v is JsonArray && tomlInlineArray(v) == null }
        val tables = item.entries.filter { (_, v) -> v is JsonObject }
        for ((key, value) in inline) {
            val rendered = if (value is JsonArray) tomlInlineArray(value) ?: "[]" else tomlScalar(value)
            lines.add("${tomlKey(key)} = $rendered")
        }
        for ((key, value) in arrayOfTables) {
            (value as JsonArray).forEach { child ->
                if (child is JsonObject) emitTomlArrayOfTables(lines, path + key, child)
            }
        }
        for ((key, value) in tables) {
            emitTomlTable(lines, path + key, value as JsonObject)
        }
    }

    // —— JSON5 ——

    fun toJson5(value: JsonElement): String = json5Value(value, 0)

    private fun json5Key(key: String): String =
        if (json5BareKeyPattern.matches(key)) key else quoteJson(key)

    private fun json5Value(value: JsonElement, indent: Int): String {
        val pad = "  ".repeat(indent)
        val innerPad = "  ".repeat(indent + 1)
        return when (value) {
            JsonNull -> "null"
            is JsonPrimitive -> if (value.isString) quoteJson(value.content) else value.content
            is JsonArray -> if (value.isEmpty()) {
                "[]"
            } else {
                "[\n" + value.joinToString(",\n") { "$innerPad${json5Value(it, indent + 1)}" } + "\n$pad]"
            }
            is JsonObject -> if (value.isEmpty()) {
                "{}"
            } else {
                "{\n" + value.entries.joinToString(",\n") { (key, child) ->
                    "$innerPad${json5Key(key)}: ${json5Value(child, indent + 1)}"
                } + "\n$pad}"
            }
        }
    }

    // —— Properties ——

    fun toProperties(value: JsonElement): String {
        require(value is JsonObject) { "Properties 根节点必须是对象" }
        val out = mutableListOf<Pair<String, String>>()
        fun flatten(node: JsonElement, prefix: String) {
            when (node) {
                is JsonObject -> if (node.isEmpty()) {
                    out.add(prefix to "")
                } else {
                    node.forEach { (key, child) ->
                        flatten(child, if (prefix.isEmpty()) key else "$prefix.$key")
                    }
                }
                is JsonArray -> if (node.all { it !is JsonObject && it !is JsonArray }) {
                    out.add(prefix to node.joinToString(", ") { scalarText(it) })
                } else {
                    node.forEachIndexed { index, child -> flatten(child, "$prefix.$index") }
                }
                else -> out.add(prefix to escapePropertiesValue(scalarText(node)))
            }
        }
        flatten(value, "")
        return out.joinToString("\n") { (key, v) -> "${escapePropertiesKey(key)}=$v" }
    }

    private fun escapePropertiesKey(key: String): String =
        key.map { ch -> if (ch in "=: #!\\") "\\$ch" else ch.toString() }.joinToString("")

    private fun escapePropertiesValue(value: String): String =
        value.replace("\\", "\\\\").replace("\r", "").replace("\n", "\\n")

    private fun scalarText(value: JsonElement): String = when (value) {
        JsonNull -> ""
        is JsonPrimitive -> if (value.isString) value.content else value.content
        else -> compactJson(value)
    }

    // —— URL 参数 ——

    fun toUrlParams(value: JsonElement): String {
        val pairs = mutableListOf<Pair<String, String>>()
        fun walk(node: JsonElement, prefix: String) {
            when (node) {
                is JsonObject -> node.forEach { (key, child) ->
                    walk(child, if (prefix.isEmpty()) key else "$prefix.$key")
                }
                is JsonArray -> node.forEach { child -> walk(child, prefix) }
                JsonNull -> pairs.add(prefix to "")
                is JsonPrimitive -> pairs.add(prefix to node.content)
            }
        }
        walk(value, "")
        return pairs.joinToString("&") { (key, v) -> "${urlEncode(key)}=${urlEncode(v)}" }
    }

    private fun urlEncode(text: String): String = buildString {
        for (byte in text.encodeToByteArray()) {
            val value = byte.toInt() and 0xFF
            val ch = value.toChar()
            when {
                ch in 'A'..'Z' || ch in 'a'..'z' || ch in '0'..'9' || ch in "-._~" -> append(ch)
                ch == ' ' -> append('+')
                else -> append('%').append(value.toString(16).uppercase().padStart(2, '0'))
            }
        }
    }

    private fun compactJson(value: JsonElement): String =
        Json.encodeToString(JsonElement.serializer(), value)
}
