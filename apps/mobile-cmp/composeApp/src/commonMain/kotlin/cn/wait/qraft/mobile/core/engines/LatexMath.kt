package cn.wait.qraft.mobile.core.engines

/**
 * LaTeX 数学公式常用子集渲染为 Unicode 线性文本（纯 Kotlin，不引入 KaTeX/JS 引擎）。
 * 支持上下标、分数、根号、文本、常用希腊字母/运算符/箭头、矩阵与 `cases` 环境。
 */
object LatexMath {
    private val symbols = mapOf(
        "alpha" to "α", "beta" to "β", "gamma" to "γ", "delta" to "δ", "epsilon" to "ε",
        "varepsilon" to "ε", "zeta" to "ζ", "eta" to "η", "theta" to "θ", "vartheta" to "ϑ",
        "iota" to "ι", "kappa" to "κ", "lambda" to "λ", "mu" to "μ", "nu" to "ν", "xi" to "ξ",
        "pi" to "π", "rho" to "ρ", "sigma" to "σ", "tau" to "τ", "upsilon" to "υ", "phi" to "φ",
        "varphi" to "φ", "chi" to "χ", "psi" to "ψ", "omega" to "ω",
        "Gamma" to "Γ", "Delta" to "Δ", "Theta" to "Θ", "Lambda" to "Λ", "Xi" to "Ξ",
        "Pi" to "Π", "Sigma" to "Σ", "Phi" to "Φ", "Psi" to "Ψ", "Omega" to "Ω",
        "times" to "×", "div" to "÷", "pm" to "±", "mp" to "∓", "cdot" to "·",
        "cdots" to "⋯", "ldots" to "…", "dots" to "…", "leq" to "≤", "le" to "≤",
        "geq" to "≥", "ge" to "≥", "neq" to "≠", "ne" to "≠", "approx" to "≈",
        "equiv" to "≡", "sim" to "∼", "propto" to "∝", "infty" to "∞", "sum" to "∑",
        "prod" to "∏", "int" to "∫", "oint" to "∮", "partial" to "∂", "nabla" to "∇",
        "to" to "→", "rightarrow" to "→", "leftarrow" to "←", "leftrightarrow" to "↔",
        "Rightarrow" to "⇒", "Leftarrow" to "⇐", "Leftrightarrow" to "⇔",
        "in" to "∈", "notin" to "∉", "subset" to "⊂", "subseteq" to "⊆", "supset" to "⊃",
        "cup" to "∪", "cap" to "∩", "forall" to "∀", "exists" to "∃", "emptyset" to "∅",
        "degree" to "°", "angle" to "∠", "perp" to "⊥", "parallel" to "∥", "triangle" to "△",
        "Re" to "ℜ", "Im" to "ℑ", "hbar" to "ℏ", "ell" to "ℓ",
        "sin" to "sin", "cos" to "cos", "tan" to "tan", "cot" to "cot", "sec" to "sec",
        "csc" to "csc", "log" to "log", "ln" to "ln", "exp" to "exp", "lim" to "lim",
        "det" to "det", "max" to "max", "min" to "min", "gcd" to "gcd",
    )

    private val superscripts = mapOf(
        '0' to '⁰', '1' to '¹', '2' to '²', '3' to '³', '4' to '⁴', '5' to '⁵', '6' to '⁶',
        '7' to '⁷', '8' to '⁸', '9' to '⁹', '+' to '⁺', '-' to '⁻', '=' to '⁼', '(' to '⁽',
        ')' to '⁾', 'n' to 'ⁿ', 'i' to 'ⁱ',
    )

    private val subscripts = mapOf(
        '0' to '₀', '1' to '₁', '2' to '₂', '3' to '₃', '4' to '₄', '5' to '₅', '6' to '₆',
        '7' to '₇', '8' to '₈', '9' to '₉', '+' to '₊', '-' to '₋', '=' to '₌', '(' to '₍',
        ')' to '₎', 'a' to 'ₐ', 'e' to 'ₑ', 'o' to 'ₒ', 'x' to 'ₓ', 'h' to 'ₕ', 'k' to 'ₖ',
        'l' to 'ₗ', 'm' to 'ₘ', 'n' to 'ₙ', 'p' to 'ₚ', 's' to 'ₛ', 't' to 'ₜ',
    )

    fun render(tex: String): String = Renderer(tex).render().trim()

    private class Renderer(private val source: String) {
        private var pos = 0

        fun render(): String = parseSequence(inGroup = false)

        private fun parseSequence(inGroup: Boolean): String {
            val sb = StringBuilder()
            while (pos < source.length) {
                when (val c = source[pos]) {
                    '}' -> {
                        if (inGroup) {
                            pos++
                            return sb.toString()
                        }
                        pos++
                    }
                    '\\' -> sb.append(parseCommand())
                    '{' -> {
                        pos++
                        sb.append(parseSequence(inGroup = true))
                    }
                    '^' -> {
                        pos++
                        sb.append(superscript(parseArgument()))
                    }
                    '_' -> {
                        pos++
                        sb.append(subscript(parseArgument()))
                    }
                    '&' -> {
                        pos++
                        sb.append(' ')
                    }
                    '~' -> {
                        pos++
                        sb.append(' ')
                    }
                    '\n' -> {
                        pos++
                        sb.append(' ')
                    }
                    else -> {
                        sb.append(c)
                        pos++
                    }
                }
            }
            return sb.toString()
        }

        private fun skipSpaces() {
            while (pos < source.length && source[pos].isWhitespace()) pos++
        }

        private fun parseArgument(): String {
            skipSpaces()
            if (pos >= source.length) return ""
            return when (source[pos]) {
                '{' -> {
                    pos++
                    parseSequence(inGroup = true)
                }
                '\\' -> parseCommand()
                else -> source[pos++].toString()
            }
        }

        private fun parseTextGroup(): String {
            skipSpaces()
            if (pos < source.length && source[pos] == '{') {
                pos++
                return parseSequence(inGroup = true)
            }
            return parseArgument()
        }

        private fun parseDelimiter(): String {
            skipSpaces()
            if (pos >= source.length) return ""
            if (source[pos] == '\\') return parseCommand()
            val delimiter = source[pos++]
            return if (delimiter == '.') "" else delimiter.toString()
        }

        private fun parseCommand(): String {
            pos++ // 跳过反斜杠
            if (pos >= source.length) return "\\"
            val c = source[pos]
            if (!c.isLetter()) {
                pos++
                return when (c) {
                    ',', ';', ':', ' ' -> " "
                    '!' -> ""
                    '\\' -> "\n"
                    else -> c.toString()
                }
            }
            val start = pos
            while (pos < source.length && source[pos].isLetter()) pos++
            val name = source.substring(start, pos)
            return when (name) {
                "frac", "dfrac", "tfrac" -> {
                    val numerator = parseArgument()
                    val denominator = parseArgument()
                    "${wrapCompound(numerator)}/${wrapCompound(denominator)}"
                }
                "sqrt" -> {
                    skipSpaces()
                    var index = ""
                    if (pos < source.length && source[pos] == '[') {
                        pos++
                        val sb = StringBuilder()
                        var depth = 0
                        while (pos < source.length) {
                            val ch = source[pos]
                            if (ch == '[') depth++
                            if (ch == ']') {
                                if (depth == 0) {
                                    pos++
                                    break
                                }
                                depth--
                            }
                            sb.append(ch)
                            pos++
                        }
                        index = Renderer(sb.toString()).render()
                    }
                    val body = parseArgument()
                    if (index.isEmpty()) "√${wrapRoot(body)}" else "${superscript(index)}√${wrapRoot(body)}"
                }
                "text", "textrm", "mathrm", "mathbf", "mathit", "operatorname", "mathsf", "mathtt" ->
                    parseTextGroup()
                "left", "right", "big", "Big", "bigg", "Bigg", "middle" -> parseDelimiter()
                "begin" -> parseEnvironment()
                "end" -> {
                    parseTextGroup()
                    ""
                }
                "overline", "underline", "widehat", "widetilde" -> parseArgument()
                "vec" -> parseArgument() + "\u20D7"
                "hat" -> parseArgument() + "\u0302"
                "bar" -> parseArgument() + "\u0304"
                "tilde" -> parseArgument() + "\u0303"
                "dot" -> parseArgument() + "\u0307"
                "ddot" -> parseArgument() + "\u0308"
                "displaystyle", "textstyle", "limits", "nolimits", "mathstrut" -> ""
                "quad" -> "  "
                "qquad" -> "    "
                else -> symbols[name] ?: name
            }
        }

        private fun readRawGroup(): String {
            skipSpaces()
            if (pos >= source.length || source[pos] != '{') return ""
            pos++
            var depth = 1
            val sb = StringBuilder()
            while (pos < source.length && depth > 0) {
                val ch = source[pos]
                when (ch) {
                    '{' -> {
                        depth++
                        sb.append(ch)
                    }
                    '}' -> {
                        depth--
                        if (depth > 0) sb.append(ch)
                    }
                    else -> sb.append(ch)
                }
                pos++
            }
            return sb.toString()
        }

        private fun parseEnvironment(): String {
            val envName = readRawGroup().trim()
            val endMarker = "\\end{$envName}"
            val endIndex = source.indexOf(endMarker, pos)
            if (endIndex < 0) {
                pos = source.length
                return ""
            }
            val body = source.substring(pos, endIndex)
            pos = endIndex + endMarker.length
            return when (envName) {
                "matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix", "cases" -> {
                    val rows = splitTopLevel(body, "\\\\")
                    val rendered = rows.map { row ->
                        splitTopLevel(row, "&").joinToString(if (envName == "cases") "  " else ", ") { cell ->
                            Renderer(cell).render().trim()
                        }
                    }
                    val joined = rendered.joinToString("; ")
                    when (envName) {
                        "pmatrix" -> "($joined)"
                        "bmatrix" -> "[$joined]"
                        "Bmatrix" -> "{$joined}"
                        "vmatrix" -> "|$joined|"
                        "Vmatrix" -> "‖$joined‖"
                        "cases" -> "{ $joined"
                        else -> "[$joined]"
                    }
                }
                else -> {
                    val normalized = body.replace("&", " ").replace("\\\\", "; ")
                    Renderer(normalized).render().trim()
                }
            }
        }
    }

    private fun superscript(text: String): String {
        if (text.isEmpty()) return ""
        val mapped = text.map { superscripts[it] }
        return if (mapped.all { it != null }) mapped.joinToString("") { it.toString() } else "^($text)"
    }

    private fun subscript(text: String): String {
        if (text.isEmpty()) return ""
        val mapped = text.map { subscripts[it] }
        return if (mapped.all { it != null }) mapped.joinToString("") { it.toString() } else "_($text)"
    }

    private fun wrapCompound(text: String): String {
        val trimmed = text.trim()
        if (trimmed.length <= 1) return trimmed
        if (trimmed.startsWith("(") && trimmed.endsWith(")") && balanced(trimmed)) return trimmed
        if (trimmed.any { it.isWhitespace() || it == '+' || it == '-' || it == '=' || it == '/' }) {
            return "($trimmed)"
        }
        return trimmed
    }

    private fun wrapRoot(body: String): String {
        val trimmed = body.trim()
        if (trimmed.length <= 1) return trimmed
        if (trimmed.startsWith("(") && trimmed.endsWith(")")) return trimmed
        return "($trimmed)"
    }

    private fun balanced(text: String): Boolean {
        var depth = 0
        for (ch in text) {
            if (ch == '(') depth++
            if (ch == ')') {
                depth--
                if (depth < 0) return false
            }
        }
        return depth == 0
    }

    private fun splitTopLevel(text: String, delimiter: String): List<String> {
        val parts = mutableListOf<String>()
        var depth = 0
        var start = 0
        var i = 0
        while (i < text.length) {
            val ch = text[i]
            when {
                ch == '{' -> {
                    depth++
                    i++
                }
                ch == '}' -> {
                    depth--
                    i++
                }
                depth == 0 && delimiter.length == 1 && ch == delimiter[0] -> {
                    parts.add(text.substring(start, i))
                    start = i + 1
                    i++
                }
                depth == 0 && delimiter == "\\\\" && ch == '\\' && i + 1 < text.length && text[i + 1] == '\\' -> {
                    parts.add(text.substring(start, i))
                    start = i + 2
                    i += 2
                }
                else -> i++
            }
        }
        parts.add(text.substring(start))
        return parts.filter { it.isNotBlank() }
    }
}
