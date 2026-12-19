package cn.wait.qraft.mobile.core.engines

/**
 * 正则测试器的扩展模式与代码生成：
 * - 扩展模式（x）去除字符类外的空白与 # 注释，等价常见正则引擎的 verbose 语义；
 * - 代码生成把当前正则/标志/模式转成 Kotlin、Java、JavaScript、Python 可复制片段。
 */
object RegexSupport {
    /** 去除字符类之外的空白与 `#` 行注释；转义字符与字符类内容保持原样。 */
    fun stripExtended(pattern: String): String {
        val out = StringBuilder(pattern.length)
        var escaped = false
        var inClass = false
        var inComment = false
        var i = 0
        while (i < pattern.length) {
            val c = pattern[i]
            if (inComment) {
                if (c == '\n' || c == '\r') inComment = false
                i++
                continue
            }
            if (escaped) {
                out.append(c)
                escaped = false
                i++
                continue
            }
            when {
                c == '\\' -> {
                    out.append(c)
                    escaped = true
                }
                c == '[' && !inClass -> {
                    inClass = true
                    out.append(c)
                }
                c == ']' && inClass -> {
                    inClass = false
                    out.append(c)
                }
                !inClass && c == '#' -> inComment = true
                !inClass && c.isWhitespace() -> Unit
                else -> out.append(c)
            }
            i++
        }
        return out.toString()
    }
}

object RegexCodegen {
    val LANGUAGES = listOf("Kotlin", "Java", "JavaScript", "Python")

    data class Options(
        val ignoreCase: Boolean = false,
        val multiline: Boolean = false,
        val dotAll: Boolean = false,
        val replaceMode: Boolean = false,
    )

    fun generate(
        pattern: String,
        input: String,
        replacement: String,
        languageIndex: Int,
        options: Options,
    ): String {
        require(pattern.isNotEmpty()) { "请输入正则表达式" }
        val sample = input.ifEmpty { "hello@qraft.app" }
        val escapedPattern = escape(pattern)
        val escapedInput = escape(sample.take(200))
        val escapedReplacement = escape(replacement)
        return when (languageIndex) {
            1 -> javaSnippet(escapedPattern, escapedInput, escapedReplacement, options)
            2 -> jsSnippet(escapedPattern, escapedInput, escapedReplacement, options)
            3 -> pythonSnippet(escapedPattern, escapedInput, escapedReplacement, options)
            else -> kotlinSnippet(escapedPattern, escapedInput, escapedReplacement, options)
        }
    }

    private fun escape(value: String): String = buildString {
        for (c in value) {
            when (c) {
                '\\' -> append("\\\\")
                '"' -> append("\\\"")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                '\t' -> append("\\t")
                else -> append(c)
            }
        }
    }

    private fun kotlinSnippet(pattern: String, input: String, replacement: String, options: Options): String {
        val flags = buildList {
            if (options.ignoreCase) add("RegexOption.IGNORE_CASE")
            if (options.multiline) add("RegexOption.MULTILINE")
            if (options.dotAll) add("RegexOption.DOT_MATCHES_ALL")
        }
        val regex = if (flags.isEmpty()) "Regex(\"$pattern\")" else "Regex(\"$pattern\", setOf(${flags.joinToString(", ")}))"
        return buildString {
            append("val regex = ").append(regex).append('\n')
            append("val input = \"").append(input).append("\"\n")
            if (options.replaceMode) {
                append("val result = regex.replace(input, \"").append(replacement).append("\")\n")
            } else {
                append("val matches = regex.findAll(input).map { it.value }.toList()\n")
            }
        }.trimEnd()
    }

    private fun javaSnippet(pattern: String, input: String, replacement: String, options: Options): String {
        val flags = buildList {
            if (options.ignoreCase) add("Pattern.CASE_INSENSITIVE")
            if (options.multiline) add("Pattern.MULTILINE")
            if (options.dotAll) add("Pattern.DOTALL")
        }
        val flagText = if (flags.isEmpty()) "" else ", ${flags.joinToString(" | ")}"
        return buildString {
            append("Pattern pattern = Pattern.compile(\"").append(pattern).append("\"").append(flagText).append(");\n")
            append("Matcher matcher = pattern.matcher(\"").append(input).append("\");\n")
            if (options.replaceMode) {
                append("String result = matcher.replaceAll(\"").append(replacement).append("\");")
            } else {
                append("while (matcher.find()) {\n")
                append("    System.out.println(matcher.group());\n")
                append("}")
            }
        }
    }

    private fun jsSnippet(pattern: String, input: String, replacement: String, options: Options): String {
        val flags = buildString {
            if (options.ignoreCase) append('i')
            if (options.multiline) append('m')
            if (options.dotAll) append('s')
        }
        return buildString {
            append("const regex = new RegExp(\"").append(pattern).append("\", \"").append(flags).append("\");\n")
            if (options.replaceMode) {
                append("const result = \"").append(input).append("\".replace(regex, \"").append(replacement).append("\");")
            } else {
                append("const matches = [...\"").append(input).append("\".matchAll(regex)].map(m => m[0]);")
            }
        }
    }

    private fun pythonSnippet(pattern: String, input: String, replacement: String, options: Options): String {
        val flags = buildList {
            if (options.ignoreCase) add("re.IGNORECASE")
            if (options.multiline) add("re.MULTILINE")
            if (options.dotAll) add("re.DOTALL")
        }
        val flagText = if (flags.isEmpty()) "" else ", ${flags.joinToString(" | ")}"
        return buildString {
            append("import re\n")
            append("pattern = re.compile(r\"").append(pattern).append("\"").append(flagText).append(")\n")
            if (options.replaceMode) {
                append("result = pattern.sub(\"").append(replacement).append("\", \"").append(input).append("\")")
            } else {
                append("matches = pattern.findall(\"").append(input).append("\")")
            }
        }
    }
}
