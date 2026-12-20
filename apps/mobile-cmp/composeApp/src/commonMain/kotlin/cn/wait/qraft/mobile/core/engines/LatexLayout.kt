package cn.wait.qraft.mobile.core.engines

/** 块级公式二维排版节点：分式、根号、上下标、矩阵与符号。 */
sealed interface MathNode {
    data class Symbol(val text: String, val italic: Boolean = true) : MathNode
    data class Row(val children: List<MathNode>) : MathNode
    data class Fraction(val numerator: MathNode, val denominator: MathNode) : MathNode
    data class Sqrt(val radicand: MathNode, val index: MathNode? = null) : MathNode
    data class Script(
        val base: MathNode,
        val superscript: MathNode? = null,
        val subscript: MathNode? = null,
    ) : MathNode
    data class Matrix(val rows: List<List<MathNode>>) : MathNode
}

/**
 * LaTeX 常用子集的二维排版解析器（纯函数，无 Android 依赖）。
 *
 * 支持分式、根号（含可选次数）、上下标、矩阵/括号环境、\text 与常用希腊字母/运算符；
 * 与线性 [LatexMath.render] 并存：块级公式用本解析器做分式/矩阵二维排版，行内公式继续线性渲染。
 */
object LatexLayout {
    private val symbols = mapOf(
        "alpha" to "α", "beta" to "β", "gamma" to "γ", "delta" to "δ", "epsilon" to "ε",
        "zeta" to "ζ", "eta" to "η", "theta" to "θ", "lambda" to "λ", "mu" to "μ",
        "nu" to "ν", "xi" to "ξ", "pi" to "π", "rho" to "ρ", "sigma" to "σ", "tau" to "τ",
        "phi" to "φ", "chi" to "χ", "psi" to "ψ", "omega" to "ω",
        "Gamma" to "Γ", "Delta" to "Δ", "Theta" to "Θ", "Lambda" to "Λ", "Xi" to "Ξ",
        "Pi" to "Π", "Sigma" to "Σ", "Phi" to "Φ", "Psi" to "Ψ", "Omega" to "Ω",
        "times" to "×", "div" to "÷", "pm" to "±", "mp" to "∓", "cdot" to "·",
        "le" to "≤", "leq" to "≤", "ge" to "≥", "geq" to "≥", "ne" to "≠", "neq" to "≠",
        "approx" to "≈", "equiv" to "≡", "infty" to "∞", "sum" to "∑", "prod" to "∏",
        "int" to "∫", "partial" to "∂", "nabla" to "∇", "to" to "→", "rightarrow" to "→",
        "leftarrow" to "←", "Rightarrow" to "⇒", "in" to "∈", "notin" to "∉",
        "subset" to "⊂", "subseteq" to "⊆", "cup" to "∪", "cap" to "∩", "forall" to "∀",
        "exists" to "∃", "angle" to "∠", "degree" to "°", "quad" to " ", "qquad" to "  ",
        "left" to "", "right" to "", "displaystyle" to "", "limits" to "",
    )

    fun parse(tex: String): MathNode = Parser(tex).parseAll()

    fun plain(node: MathNode): String = when (node) {
        is MathNode.Symbol -> node.text
        is MathNode.Row -> node.children.joinToString("") { plain(it) }
        is MathNode.Fraction -> "(${plain(node.numerator)})/(${plain(node.denominator)})"
        is MathNode.Sqrt -> (node.index?.let { "√[$it]" } ?: "√") + "(${plain(node.radicand)})"
        is MathNode.Script -> buildString {
            append(plain(node.base))
            node.superscript?.let { append("^(").append(plain(it)).append(')') }
            node.subscript?.let { append("_(").append(plain(it)).append(')') }
        }
        is MathNode.Matrix -> node.rows.joinToString("; ", "[", "]") { row ->
            row.joinToString(", ") { plain(it) }
        }
    }

    private class Parser(private val src: String) {
        private var pos = 0

        fun parseAll(): MathNode {
            val nodes = parseSequence(stop = null)
            return collapse(nodes)
        }

        private fun parseSequence(stop: Char?): List<MathNode> {
            val nodes = mutableListOf<MathNode>()
            while (pos < src.length) {
                skipSpaces()
                if (pos >= src.length) break
                val ch = src[pos]
                if (stop != null && ch == stop) break
                when (ch) {
                    '}' -> break
                    '^', '_' -> {
                        pos++
                        skipSpaces()
                        val script = parseAtom()
                        val base = nodes.removeLastOrNull() ?: MathNode.Symbol("", italic = false)
                        val prev = base as? MathNode.Script
                        nodes.add(
                            if (ch == '^') {
                                (prev ?: MathNode.Script(base)).copy(superscript = script)
                            } else {
                                (prev ?: MathNode.Script(base)).copy(subscript = script)
                            },
                        )
                    }
                    '&' -> {
                        pos++
                        nodes.add(MathNode.Symbol(" "))
                    }
                    '\\' -> {
                        val command = readCommand()
                        when (command) {
                            "frac" -> {
                                val num = parseArgument()
                                val den = parseArgument()
                                nodes.add(MathNode.Fraction(num, den))
                            }
                            "sqrt" -> {
                                skipSpaces()
                                val index = if (pos < src.length && src[pos] == '[') {
                                    pos++
                                    val start = pos
                                    while (pos < src.length && src[pos] != ']') pos++
                                    val raw = src.substring(start, pos)
                                    if (pos < src.length) pos++
                                    parse(raw)
                                } else {
                                    null
                                }
                                val radicand = parseArgument()
                                nodes.add(MathNode.Sqrt(radicand, index))
                            }
                            "text", "mathrm", "operatorname" -> nodes.add(readRawGroup(italic = false))
                            "mathbf", "boldsymbol", "mathit" -> nodes.add(readRawGroup(italic = true))
                            "begin" -> nodes.add(parseEnvironment())
                            "end" -> {
                                // 容错：跳过环境名
                                if (pos < src.length && src[pos] == '{') readRawText()
                            }
                            else -> {
                                val mapped = symbols[command]
                                if (mapped != null) {
                                    if (mapped.isNotEmpty()) {
                                        nodes.add(MathNode.Symbol(mapped, italic = command.first().isLowerCase() && command.length > 1 && mapped.first().isLetter() && mapped.first().code < 0x2000))
                                    }
                                } else {
                                    nodes.add(MathNode.Symbol(LatexMath.render("\\$command"), italic = false))
                                }
                            }
                        }
                    }
                    '{' -> {
                        pos++
                        val inner = parseSequence('}')
                        if (pos < src.length && src[pos] == '}') pos++
                        nodes.add(collapse(inner))
                    }
                    else -> nodes.add(parseLiteralRun(stop))
                }
            }
            return nodes
        }

        private fun parseAtom(): MathNode {
            skipSpaces()
            if (pos >= src.length) return MathNode.Symbol("", italic = false)
            return when (src[pos]) {
                '{' -> {
                    pos++
                    val inner = parseSequence('}')
                    if (pos < src.length && src[pos] == '}') pos++
                    collapse(inner)
                }
                '\\' -> {
                    val command = readCommand()
                    when (command) {
                        "frac" -> MathNode.Fraction(parseArgument(), parseArgument())
                        "sqrt" -> {
                            skipSpaces()
                            val index = if (pos < src.length && src[pos] == '[') {
                                pos++
                                val start = pos
                                while (pos < src.length && src[pos] != ']') pos++
                                val raw = src.substring(start, pos)
                                if (pos < src.length) pos++
                                parse(raw)
                            } else null
                            MathNode.Sqrt(parseArgument(), index)
                        }
                        "text", "mathrm", "operatorname" -> readRawGroup(italic = false)
                        "mathbf", "boldsymbol", "mathit" -> readRawGroup(italic = true)
                        "begin" -> parseEnvironment()
                        else -> parseCommandSymbol(command)
                    }
                }
                else -> MathNode.Symbol(src[pos++].toString(), italic = false)
            }
        }

        private fun parseArgument(): MathNode {
            skipSpaces()
            if (pos < src.length && src[pos] == '{') {
                pos++
                val inner = parseSequence('}')
                if (pos < src.length && src[pos] == '}') pos++
                return collapse(inner)
            }
            return parseAtom()
        }

        private fun parseCommandSymbol(command: String): MathNode {
            val mapped = symbols[command]
            if (mapped != null) {
                return MathNode.Symbol(
                    mapped,
                    italic = command.firstOrNull()?.isLowerCase() == true && command.length > 1 &&
                        mapped.firstOrNull()?.isLetter() == true && mapped.first().code < 0x2000,
                )
            }
            return MathNode.Symbol(LatexMath.render("\\$command"), italic = false)
        }

        private fun readRawGroup(italic: Boolean): MathNode {
            skipSpaces()
            if (pos < src.length && src[pos] == '{') {
                val text = readRawText()
                return MathNode.Symbol(text, italic = italic)
            }
            return MathNode.Symbol(if (pos < src.length) src[pos++].toString() else "", italic = italic)
        }

        private fun readRawText(): String {
            if (pos >= src.length || src[pos] != '{') return ""
            pos++
            var depth = 1
            val out = StringBuilder()
            while (pos < src.length && depth > 0) {
                val c = src[pos++]
                when (c) {
                    '{' -> {
                        depth++
                        out.append(c)
                    }
                    '}' -> {
                        depth--
                        if (depth > 0) out.append(c)
                    }
                    else -> out.append(c)
                }
            }
            return out.toString()
        }

        private fun parseEnvironment(): MathNode {
            skipSpaces()
            val env = readRawText().trim()
            val endMarker = "\\end{$env}"
            val endIndex = src.indexOf(endMarker, pos)
            val content = if (endIndex >= 0) src.substring(pos, endIndex) else src.substring(pos)
            pos = if (endIndex >= 0) endIndex + endMarker.length else src.length
            val rows = content.split("\\\\").map { row ->
                splitCells(row).map { cell -> parse(cell.trim()) }
            }.filter { row -> row.any { plain(it).isNotBlank() } }
            return if (rows.isNotEmpty()) MathNode.Matrix(rows) else MathNode.Symbol("")
        }

        private fun splitCells(row: String): List<String> {
            val cells = mutableListOf<String>()
            val current = StringBuilder()
            var depth = 0
            var i = 0
            while (i < row.length) {
                val c = row[i]
                when {
                    c == '\\' && i + 1 < row.length && row[i + 1] == '&' -> {
                        current.append("\\&")
                        i += 2
                        continue
                    }
                    c == '{' -> {
                        depth++
                        current.append(c)
                    }
                    c == '}' -> {
                        depth--
                        current.append(c)
                    }
                    c == '&' && depth == 0 -> {
                        cells.add(current.toString())
                        current.clear()
                    }
                    else -> current.append(c)
                }
                i++
            }
            cells.add(current.toString())
            return cells
        }

        private fun readCommand(): String {
            if (pos >= src.length || src[pos] != '\\') return ""
            pos++
            if (pos >= src.length) return ""
            val first = src[pos]
            if (!first.isLetter()) {
                pos++
                return when (first) {
                    ',', ';', ':', ' ', '!' -> "quad"
                    else -> first.toString()
                }
            }
            val start = pos
            while (pos < src.length && src[pos].isLetter()) pos++
            return src.substring(start, pos)
        }

        private fun parseLiteralRun(stop: Char?): MathNode {
            val start = pos
            while (pos < src.length) {
                val c = src[pos]
                if (c == '\\' || c == '{' || c == '}' || c == '^' || c == '_' || c == '&') break
                if (stop != null && c == stop) break
                pos++
            }
            val raw = src.substring(start, pos)
            val trimmed = raw.trim()
            if (trimmed.isEmpty()) return MathNode.Symbol(if (raw.isNotEmpty()) " " else "", italic = false)
            val text = trimmed.map { c ->
                when (c) {
                    '-' -> "−"
                    '*' -> "∗"
                    '\'' -> "′"
                    else -> c
                }
            }.joinToString("")
            val italic = text.any { it.isLetter() && it.code < 0x2000 }
            return MathNode.Symbol(text, italic = italic)
        }

        private fun skipSpaces() {
            while (pos < src.length && src[pos].isWhitespace()) pos++
        }
    }

    private fun collapse(nodes: List<MathNode>): MathNode = when (nodes.size) {
        0 -> MathNode.Symbol("", italic = false)
        1 -> nodes.first()
        else -> MathNode.Row(nodes)
    }
}
