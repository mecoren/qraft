package cn.wait.qraft.mobile.core.engines

import kotlin.random.Random

expect fun nowMillis(): Long

private const val CROCKFORD = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
private const val NANO_ALPHABET = "_-0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"

object IdEngine {
    fun uuidV4(): String {
        val bytes = PlatformCrypto.randomBytes(16)
        bytes[6] = ((bytes[6].toInt() and 0x0F) or 0x40).toByte()
        bytes[8] = ((bytes[8].toInt() and 0x3F) or 0x80).toByte()
        return formatUuid(bytes)
    }

    fun uuidV1(): String {
        val timestamp = nowMillis() * 10_000L + 0x01B21DD213814000L
        val node = PlatformCrypto.randomBytes(6).also {
            it[0] = (it[0].toInt() or 0x01).toByte()
        }
        val clockSeq = PlatformCrypto.randomBytes(2)
        val bytes = ByteArray(16)
        bytes[0] = (timestamp shr 24).toByte()
        bytes[1] = (timestamp shr 16).toByte()
        bytes[2] = (timestamp shr 8).toByte()
        bytes[3] = timestamp.toByte()
        bytes[4] = (timestamp shr 40).toByte()
        bytes[5] = (timestamp shr 32).toByte()
        bytes[6] = ((timestamp shr 56).toByte().toInt() and 0x0F or 0x10).toByte()
        bytes[7] = (timestamp shr 48).toByte()
        bytes[8] = ((clockSeq[0].toInt() and 0x3F) or 0x80).toByte()
        bytes[9] = clockSeq[1]
        node.copyInto(bytes, 10)
        return formatUuid(bytes)
    }

    fun uuidV7(): String {
        val timestamp = nowMillis() and 0xFFFFFFFFFFFFL
        val random = PlatformCrypto.randomBytes(16)
        val bytes = ByteArray(16)
        bytes[0] = (timestamp shr 40).toByte()
        bytes[1] = (timestamp shr 32).toByte()
        bytes[2] = (timestamp shr 24).toByte()
        bytes[3] = (timestamp shr 16).toByte()
        bytes[4] = (timestamp shr 8).toByte()
        bytes[5] = timestamp.toByte()
        bytes[6] = ((random[6].toInt() and 0x0F) or 0x70).toByte()
        for (i in 7..15) bytes[i] = random[i]
        bytes[8] = ((bytes[8].toInt() and 0x3F) or 0x80).toByte()
        return formatUuid(bytes)
    }

    fun ulid(epochMillis: Long = nowMillis()): String {
        val bytes = ByteArray(16)
        val timestamp = epochMillis and 0xFFFFFFFFFFFFL
        bytes[0] = (timestamp shr 40).toByte()
        bytes[1] = (timestamp shr 32).toByte()
        bytes[2] = (timestamp shr 24).toByte()
        bytes[3] = (timestamp shr 16).toByte()
        bytes[4] = (timestamp shr 8).toByte()
        bytes[5] = timestamp.toByte()
        val random = PlatformCrypto.randomBytes(10)
        random.copyInto(bytes, 6)
        return encodeCrockford(bytes)
    }

    fun nanoId(size: Int = 21, alphabet: String = NANO_ALPHABET): String {
        require(size in 1..256) { "长度需在 1–256 之间" }
        require(alphabet.length >= 2) { "字母表至少需要 2 个字符" }
        val bytes = PlatformCrypto.randomBytes(size)
        return buildString { bytes.forEach { append(alphabet[(it.toInt() and 0xFF) % alphabet.length]) } }
    }

    private fun encodeCrockford(bytes: ByteArray): String = buildString {
        var buffer = 0
        var bits = 0
        for (byte in bytes) {
            buffer = (buffer shl 8) or (byte.toInt() and 0xFF)
            bits += 8
            while (bits >= 5) {
                bits -= 5
                append(CROCKFORD[(buffer shr bits) and 0x1F])
            }
        }
        if (bits > 0) append(CROCKFORD[(buffer shl (5 - bits)) and 0x1F])
    }

    private fun formatUuid(bytes: ByteArray): String {
        fun hex(i: Int) = (bytes[i].toInt() and 0xFF).toString(16).padStart(2, '0')
        return buildString {
            for (i in 0..15) {
                append(hex(i))
                if (i == 3 || i == 5 || i == 7 || i == 9) append('-')
            }
        }
    }
}

object PasswordEngine {
    private const val LOWER = "abcdefghijklmnopqrstuvwxyz"
    private const val UPPER = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    private const val DIGITS = "0123456789"
    private const val SYMBOLS = "!@#$%^&*()-_=+[]{};:,.?/~"
    private const val AMBIGUOUS = "0O1lI|`'\""

    fun generate(
        length: Int = 20,
        lower: Boolean = true,
        upper: Boolean = true,
        digits: Boolean = true,
        symbols: Boolean = true,
        avoidAmbiguous: Boolean = false,
    ): String {
        require(length in 4..128) { "密码长度需在 4–128 之间" }
        val pools = pools(lower, upper, digits, symbols, avoidAmbiguous)
        require(pools.isNotEmpty()) { "至少选择一种字符类型" }
        require(length >= pools.size) { "长度不足以覆盖所选字符类型" }
        val all = pools.joinToString("")
        val chars = MutableList(length) { all[secureIndex(all.length)] }
        pools.forEachIndexed { index, pool -> chars[index] = pool[secureIndex(pool.length)] }
        for (i in chars.indices.reversed()) {
            val j = secureIndex(i + 1)
            val tmp = chars[i]
            chars[i] = chars[j]
            chars[j] = tmp
        }
        return chars.joinToString("")
    }

    /** 当前字符集选项对应的实际可选字符总数，用于熵强度评估。 */
    fun poolSize(
        lower: Boolean = true,
        upper: Boolean = true,
        digits: Boolean = true,
        symbols: Boolean = true,
        avoidAmbiguous: Boolean = false,
    ): Int = pools(lower, upper, digits, symbols, avoidAmbiguous).sumOf { it.length }

    fun strength(length: Int, poolSize: Int): String {
        val entropy = length * kotlin.math.log2(poolSize.coerceAtLeast(2).toDouble())
        return when {
            entropy >= 100 -> "极强 / Very strong"
            entropy >= 75 -> "强 / Strong"
            entropy >= 50 -> "中等 / Fair"
            else -> "弱 / Weak"
        }
    }

    private fun pools(
        lower: Boolean,
        upper: Boolean,
        digits: Boolean,
        symbols: Boolean,
        avoidAmbiguous: Boolean,
    ): List<String> {
        fun pool(base: String) = if (avoidAmbiguous) base.filterNot { it in AMBIGUOUS } else base
        return buildList {
            if (lower) add(pool(LOWER))
            if (upper) add(pool(UPPER))
            if (digits) add(pool(DIGITS))
            if (symbols) add(pool(SYMBOLS))
        }
    }

    private fun secureIndex(bound: Int): Int {
        require(bound > 0)
        val bytes = PlatformCrypto.randomBytes(4)
        val value = ((bytes[0].toInt() and 0x7F) shl 24) or
            ((bytes[1].toInt() and 0xFF) shl 16) or
            ((bytes[2].toInt() and 0xFF) shl 8) or
            (bytes[3].toInt() and 0xFF)
        return value % bound
    }
}

object LoremEngine {
    private val words = listOf(
        "lorem", "ipsum", "dolor", "sit", "amet", "consectetur", "adipiscing", "elit",
        "sed", "do", "eiusmod", "tempor", "incididunt", "ut", "labore", "et", "dolore",
        "magna", "aliqua", "enim", "ad", "minim", "veniam", "quis", "nostrud",
        "exercitation", "ullamco", "laboris", "nisi", "aliquip", "ex", "ea", "commodo",
        "consequat", "duis", "aute", "irure", "in", "reprehenderit", "voluptate",
        "velit", "esse", "cillum", "eu", "fugiat", "nulla", "pariatur", "excepteur",
        "sint", "occaecat", "cupidatat", "non", "proident", "sunt", "culpa", "qui",
        "officia", "deserunt", "mollit", "anim", "id", "est", "laborum",
    )

    fun generate(
        paragraphs: Int = 3,
        sentencesPerParagraph: Int = 4,
        startWithLorem: Boolean = true,
        seed: Long? = null,
    ): String {
        require(paragraphs in 1..20) { "段落数需在 1–20 之间" }
        require(sentencesPerParagraph in 1..12) { "每段句子数需在 1–12 之间" }
        val random = seed?.let { Random(it) } ?: Random.Default
        fun sentence(wordCount: Int): String {
            val list = MutableList(wordCount) { words[random.nextInt(words.size)] }
            list[0] = list[0].replaceFirstChar { it.uppercaseChar() }
            return list.joinToString(" ") + "."
        }
        val result = buildString {
            repeat(paragraphs) { p ->
                if (p > 0) append("\n\n")
                repeat(sentencesPerParagraph) { s ->
                    if (s > 0) append(' ')
                    val text = whenever(p == 0 && s == 0 && startWithLorem, "Lorem ipsum dolor sit amet, consectetur adipiscing elit.") {
                        sentence(6 + random.nextInt(10))
                    }
                    append(text)
                }
            }
        }
        return result
    }

    private inline fun <T> whenever(condition: Boolean, value: T, otherwise: () -> T): T =
        if (condition) value else otherwise()
}
