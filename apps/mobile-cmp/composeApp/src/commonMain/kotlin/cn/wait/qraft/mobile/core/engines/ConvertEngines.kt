package cn.wait.qraft.mobile.core.engines

import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.atStartOfDayIn
import kotlinx.datetime.isoDayNumber
import kotlinx.datetime.plus
import kotlinx.datetime.toInstant
import kotlinx.datetime.toLocalDateTime
import kotlin.math.pow

/**
 * 进制、颜色、网络、时间与表格转换引擎。全部纯函数，非法输入返回 Result.failure
 * 并附带可直接展示给用户的中文/英文原因。
 */

object NumberBaseConverter {
    private const val DIGITS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"

    fun convert(raw: String, from: Int, to: Int): Result<String> = runCatching {
        require(from in 2..36 && to in 2..36) { "进制需在 2–36 之间" }
        var text = raw.trim().replace("_", "").replace(" ", "").replace(",", "")
        require(text.isNotEmpty()) { "请输入数字" }
        var negative = false
        if (text.startsWith('-')) {
            negative = true
            text = text.drop(1)
        } else if (text.startsWith('+')) {
            text = text.drop(1)
        }
        text = text.lowercase()
        val prefix = when (from) {
            16 -> "0x"
            2 -> "0b"
            8 -> "0o"
            else -> ""
        }
        if (prefix.isNotEmpty() && text.startsWith(prefix)) text = text.removePrefix(prefix)
        require(text.isNotEmpty()) { "请输入数字" }

        // 先转为十进制字符串，再转为目标进制，避免 Long 溢出。
        var decimal = "0"
        for (c in text) {
            val digit = DIGITS.indexOf(c.uppercaseChar())
            require(digit in 0 until from) { "字符 '$c' 不是 $from 进制的有效数字" }
            decimal = mulSmall(decimal, from)
            decimal = addSmall(decimal, digit)
        }
        var result = if (decimal == "0") "0" else decimalToBase(decimal, to)
        if (negative && result != "0") result = "-$result"
        result
    }

    /**
     * 指定位宽的补码转换：把输入按数值解析后截断/补码为 [bits] 位无符号位模式，再以 [to] 进制输出。
     * 例：-1 在 8 位补码下为 FF；负数按 modulus - |value| 计算，正数不允许超出位宽。
     */
    fun twosComplement(raw: String, from: Int, to: Int, bits: Int): Result<String> = runCatching {
        require(from in 2..36 && to in 2..36) { "进制需在 2–36 之间" }
        require(bits == 8 || bits == 16 || bits == 32 || bits == 64) { "位宽需为 8 / 16 / 32 / 64" }
        var text = raw.trim().replace("_", "").replace(" ", "").replace(",", "")
        require(text.isNotEmpty()) { "请输入数字" }
        var negative = false
        if (text.startsWith('-')) {
            negative = true
            text = text.drop(1)
        } else if (text.startsWith('+')) {
            text = text.drop(1)
        }
        text = text.lowercase()
        val prefix = when (from) {
            16 -> "0x"
            2 -> "0b"
            8 -> "0o"
            else -> ""
        }
        if (prefix.isNotEmpty() && text.startsWith(prefix)) text = text.removePrefix(prefix)
        require(text.isNotEmpty()) { "请输入数字" }
        val modulus = if (bits == 64) 0uL else 1uL shl bits
        val limit = modulus - 1uL
        var acc = 0uL
        for (c in text) {
            val digit = DIGITS.indexOf(c.uppercaseChar())
            require(digit in 0 until from) { "字符 '$c' 不是 $from 进制的有效数字" }
            val d = digit.toULong()
            require(acc <= (limit - d) / from.toULong()) { "数值超出 $bits 位范围" }
            acc = acc * from.toULong() + d
        }
        val value = if (negative) {
            if (acc == 0uL) 0uL else {
                require(acc <= limit) { "数值超出 $bits 位范围" }
                modulus - acc
            }
        } else {
            acc
        }
        formatUnsigned(value, to)
    }

    private fun formatUnsigned(value: ULong, base: Int): String {
        if (value == 0uL) return "0"
        var current = value
        val out = StringBuilder()
        while (current > 0uL) {
            out.append(DIGITS[(current % base.toULong()).toInt()])
            current /= base.toULong()
        }
        return out.reverse().toString()
    }

    private fun mulSmall(number: String, factor: Int): String {
        val out = StringBuilder()
        var carry = 0
        for (i in number.indices.reversed()) {
            val value = (number[i] - '0') * factor + carry
            out.append(('0' + value % 10))
            carry = value / 10
        }
        while (carry > 0) {
            out.append(('0' + carry % 10))
            carry /= 10
        }
        return out.reverse().toString().trimStart('0').ifEmpty { "0" }
    }

    private fun addSmall(number: String, add: Int): String {
        val out = StringBuilder(number)
        var carry = add
        var i = out.length - 1
        while (i >= 0 && carry > 0) {
            val value = (out[i] - '0') + carry
            out.setCharAt(i, '0' + value % 10)
            carry = value / 10
            i--
        }
        if (carry > 0) out.insert(0, carry.toString())
        return out.toString().trimStart('0').ifEmpty { "0" }
    }

    private fun decimalToBase(decimal: String, base: Int): String {
        var value = decimal
        val out = StringBuilder()
        while (value != "0") {
            var remainder = 0
            val quotient = StringBuilder()
            for (c in value) {
                val current = remainder * 10 + (c - '0')
                quotient.append('0' + current / base)
                remainder = current % base
            }
            out.append(DIGITS[remainder])
            value = quotient.toString().trimStart('0').ifEmpty { "0" }
        }
        return out.reverse().toString()
    }
}

data class RgbColor(val r: Int, val g: Int, val b: Int, val a: Double = 1.0)

object ColorConverter {
    fun parse(input: String): Result<RgbColor> = runCatching {
        val text = input.trim().lowercase()
        when {
            text.startsWith("#") -> parseHex(text)
            text.startsWith("rgb") -> parseRgb(text)
            text.startsWith("hsl") -> parseHsl(text)
            text.startsWith("hsv") -> parseHsv(text)
            text.startsWith("cmyk") -> parseCmyk(text)
            text in CSS_COLOR_NAMES -> parseHex(CSS_COLOR_NAMES.getValue(text).lowercase())
            else -> throw IllegalArgumentException("无法识别的颜色格式")
        }
    }

    private fun cssParts(text: String): List<String> {
        val body = text.substringAfter('(', "").substringBefore(')')
            .replace('/', ' ')
            .replace(',', ' ')
        return body.split(Regex("\\s+")).map { it.trim() }.filter { it.isNotEmpty() }
    }

    private fun parseAlpha(raw: String): Double = if (raw.endsWith("%")) {
        raw.dropLast(1).toDouble() / 100.0
    } else {
        raw.toDouble()
    }.coerceIn(0.0, 1.0)

    private fun parseHex(text: String): RgbColor {
        val hex = text.removePrefix("#")
        require(hex.length == 3 || hex.length == 4 || hex.length == 6 || hex.length == 8) {
            "HEX 长度需为 3、4、6 或 8"
        }
        fun part(start: Int, length: Int): Int {
            val raw = hex.substring(start, start + length)
            return if (length == 1) raw.repeat(2).toInt(16) else raw.toInt(16)
        }
        return when (hex.length) {
            3 -> RgbColor(part(0, 1), part(1, 1), part(2, 1))
            4 -> RgbColor(part(0, 1), part(1, 1), part(2, 1), part(3, 1) / 255.0)
            6 -> RgbColor(part(0, 2), part(2, 2), part(4, 2))
            else -> RgbColor(part(2, 2), part(4, 2), part(6, 2), part(0, 2) / 255.0)
        }
    }

    private fun parseRgb(text: String): RgbColor {
        val parts = cssParts(text)
        require(parts.size == 3 || parts.size == 4) { "RGB 需要 3 或 4 个分量" }
        fun channel(raw: String): Int = if (raw.endsWith("%")) {
            (raw.dropLast(1).toDouble() * 255 / 100).toInt().coerceIn(0, 255)
        } else {
            raw.toDouble().toInt().coerceIn(0, 255)
        }
        val alpha = if (parts.size == 4) parseAlpha(parts[3]) else 1.0
        return RgbColor(channel(parts[0]), channel(parts[1]), channel(parts[2]), alpha)
    }

    private fun parseHsl(text: String): RgbColor {
        val parts = cssParts(text)
        require(parts.size == 3 || parts.size == 4) { "HSL 需要 3 或 4 个分量" }
        val h = parts[0].removeSuffix("deg").toDouble().mod(360.0)
        val s = parts[1].removeSuffix("%").toDouble() / 100.0
        val l = parts[2].removeSuffix("%").toDouble() / 100.0
        val alpha = if (parts.size == 4) parseAlpha(parts[3]) else 1.0
        return hslToRgb(h, s, l, alpha)
    }

    private fun parseHsv(text: String): RgbColor {
        val parts = cssParts(text)
        require(parts.size == 3 || parts.size == 4) { "HSV 需要 3 或 4 个分量" }
        val h = parts[0].removeSuffix("deg").toDouble().mod(360.0)
        val s = parts[1].removeSuffix("%").toDouble() / 100.0
        val v = parts[2].removeSuffix("%").toDouble() / 100.0
        val alpha = if (parts.size == 4) parseAlpha(parts[3]) else 1.0
        val c = v * s
        val hp = h / 60.0
        val x = c * (1 - kotlin.math.abs(hp.mod(2.0) - 1))
        val (r1, g1, b1) = when {
            hp < 1 -> Triple(c, x, 0.0)
            hp < 2 -> Triple(x, c, 0.0)
            hp < 3 -> Triple(0.0, c, x)
            hp < 4 -> Triple(0.0, x, c)
            hp < 5 -> Triple(x, 0.0, c)
            else -> Triple(c, 0.0, x)
        }
        val m = v - c
        return RgbColor(
            ((r1 + m) * 255).toInt().coerceIn(0, 255),
            ((g1 + m) * 255).toInt().coerceIn(0, 255),
            ((b1 + m) * 255).toInt().coerceIn(0, 255),
            alpha,
        )
    }

    private fun parseCmyk(text: String): RgbColor {
        val parts = cssParts(text)
        require(parts.size == 4) { "CMYK 需要 4 个分量" }
        fun channel(raw: String): Double = if (raw.endsWith("%")) raw.dropLast(1).toDouble() / 100.0 else raw.toDouble()
        val c = channel(parts[0]).coerceIn(0.0, 1.0)
        val m = channel(parts[1]).coerceIn(0.0, 1.0)
        val y = channel(parts[2]).coerceIn(0.0, 1.0)
        val k = channel(parts[3]).coerceIn(0.0, 1.0)
        return RgbColor(
            ((1 - c) * (1 - k) * 255).toInt().coerceIn(0, 255),
            ((1 - m) * (1 - k) * 255).toInt().coerceIn(0, 255),
            ((1 - y) * (1 - k) * 255).toInt().coerceIn(0, 255),
        )
    }

    fun hslToRgb(h: Double, s: Double, l: Double, alpha: Double = 1.0): RgbColor {
        val c = (1 - kotlin.math.abs(2 * l - 1)) * s
        val hp = h / 60.0
        val x = c * (1 - kotlin.math.abs(hp.mod(2.0) - 1))
        val (r1, g1, b1) = when {
            hp < 1 -> Triple(c, x, 0.0)
            hp < 2 -> Triple(x, c, 0.0)
            hp < 3 -> Triple(0.0, c, x)
            hp < 4 -> Triple(0.0, x, c)
            hp < 5 -> Triple(x, 0.0, c)
            else -> Triple(c, 0.0, x)
        }
        val m = l - c / 2
        return RgbColor(
            ((r1 + m) * 255).toInt().coerceIn(0, 255),
            ((g1 + m) * 255).toInt().coerceIn(0, 255),
            ((b1 + m) * 255).toInt().coerceIn(0, 255),
            alpha,
        )
    }

    fun toHex(c: RgbColor): String = buildString {
        append('#')
        append(c.r.toString(16).padStart(2, '0'))
        append(c.g.toString(16).padStart(2, '0'))
        append(c.b.toString(16).padStart(2, '0'))
        if (c.a < 1.0) append((c.a * 255).toInt().toString(16).padStart(2, '0'))
    }.uppercase()

    fun toRgb(c: RgbColor): String =
        if (c.a < 1.0) "rgba(${c.r}, ${c.g}, ${c.b}, ${"%.2f".format(c.a)})" else "rgb(${c.r}, ${c.g}, ${c.b})"

    fun toHsl(c: RgbColor): String {
        val r = c.r / 255.0
        val g = c.g / 255.0
        val b = c.b / 255.0
        val max = maxOf(r, g, b)
        val min = minOf(r, g, b)
        val l = (max + min) / 2
        val d = max - min
        val s = if (d == 0.0) 0.0 else d / (1 - kotlin.math.abs(2 * l - 1))
        val h = when {
            d == 0.0 -> 0.0
            max == r -> 60 * ((g - b) / d).mod(6.0)
            max == g -> 60 * ((b - r) / d + 2)
            else -> 60 * ((r - g) / d + 4)
        }
        val alpha = if (c.a < 1.0) " / ${(c.a * 100).toInt()}%" else ""
        return "hsl(${h.toInt()} ${(s * 100).toInt()}% ${(l * 100).toInt()}%$alpha)"
    }

    fun toHsv(c: RgbColor): String {
        val r = c.r / 255.0
        val g = c.g / 255.0
        val b = c.b / 255.0
        val max = maxOf(r, g, b)
        val min = minOf(r, g, b)
        val d = max - min
        val s = if (max == 0.0) 0.0 else d / max
        val h = when {
            d == 0.0 -> 0.0
            max == r -> 60 * ((g - b) / d).mod(6.0)
            max == g -> 60 * ((b - r) / d + 2)
            else -> 60 * ((r - g) / d + 4)
        }
        return "hsv(${h.toInt()} ${(s * 100).toInt()}% ${(max * 100).toInt()}%)"
    }

    fun toCmyk(c: RgbColor): String {
        val r = c.r / 255.0
        val g = c.g / 255.0
        val b = c.b / 255.0
        val k = 1 - maxOf(r, g, b)
        if (k >= 1.0) return "cmyk(0% 0% 0% 100%)"
        val cy = (1 - r - k) / (1 - k)
        val m = (1 - g - k) / (1 - k)
        val y = (1 - b - k) / (1 - k)
        return "cmyk(${(cy * 100).toInt()}% ${(m * 100).toInt()}% ${(y * 100).toInt()}% ${(k * 100).toInt()}%)"
    }

    /** 返回与给定颜色完全一致的 CSS 命名色（含 transparent）；未命中返回 null。 */
    fun nameOf(c: RgbColor): String? {
        val hex = toHex(c)
        return CSS_COLOR_NAMES.entries.firstOrNull { (_, value) ->
            parseHex(value.lowercase()).let { parsed ->
                parsed.r == c.r && parsed.g == c.g && parsed.b == c.b &&
                    kotlin.math.abs(parsed.a - c.a) < 0.005
            }
        }?.key ?: if (hex == "#00000000") "transparent" else null
    }

    /** 明暗梯度：5 阶变暗 + 原色 + 5 阶变亮，与桌面端 shadeScale 一致。 */
    fun shadeScale(c: RgbColor): List<String> {
        fun mix(target: Int, ratio: Double): String {
            fun channel(value: Int): Int = kotlin.math.round(value + (target - value) * ratio).toInt().coerceIn(0, 255)
            return toHex(RgbColor(channel(c.r), channel(c.g), channel(c.b)))
        }
        val shades = (1..5).map { mix(0, it / 6.0) }.reversed()
        val tints = (1..5).map { mix(255, it / 6.0) }
        return shades + toHex(RgbColor(c.r, c.g, c.b)) + tints
    }
}

data class Ipv4Info(
    val cidr: String,
    val address: String,
    val prefix: Int,
    val network: String,
    val netmask: String,
    val wildcard: String,
    val broadcast: String,
    val firstHost: String,
    val lastHost: String,
    val totalAddresses: Long,
    val usableHosts: Long,
    val ipClass: String,
    val scope: String,
    val isPrivate: Boolean,
    val intValue: Long,
    val hex: String,
    val binary: String,
    val ptr: String,
)

object Ipv4Calculator {
    fun calculate(input: String): Result<Ipv4Info> = runCatching {
        val (addressText, prefix) = splitCidr(input)
        val ip = parseIp(addressText)
        val mask = if (prefix == 0) 0 else (0xFFFFFFFFL shl (32 - prefix)) and 0xFFFFFFFFL
        val network = ip and mask
        val broadcast = network or (mask.inv() and 0xFFFFFFFFL)
        val total = 1L shl (32 - prefix)
        val usable = when {
            prefix >= 31 -> total
            else -> total - 2
        }
        val first = if (prefix >= 31) network else network + 1
        val last = if (prefix >= 31) broadcast else broadcast - 1
        Ipv4Info(
            cidr = "${formatIp(ip)}/$prefix",
            address = formatIp(ip),
            prefix = prefix,
            network = formatIp(network),
            netmask = formatIp(mask),
            wildcard = formatIp(mask.inv() and 0xFFFFFFFFL),
            broadcast = formatIp(broadcast),
            firstHost = formatIp(first),
            lastHost = formatIp(last),
            totalAddresses = total,
            usableHosts = usable,
            ipClass = ipClass(ip),
            scope = scope(ip),
            isPrivate = isPrivate(ip),
            intValue = ip,
            hex = "0x" + ip.toString(16).uppercase().padStart(8, '0'),
            binary = listOf(
                (ip shr 24) and 0xFF,
                (ip shr 16) and 0xFF,
                (ip shr 8) and 0xFF,
                ip and 0xFF,
            ).joinToString(".") { part -> part.toString(2).padStart(8, '0') },
            ptr = "${(ip and 0xFF)}.${(ip shr 8) and 0xFF}.${(ip shr 16) and 0xFF}.${(ip shr 24) and 0xFF}.in-addr.arpa",
        )
    }

    private fun splitCidr(input: String): Pair<String, Int> {
        val text = input.trim()
        require(text.isNotEmpty()) { "请输入 IPv4 地址" }
        val slashParts = text.split('/')
        if (slashParts.size == 2) {
            val address = slashParts[0].trim()
            val suffix = slashParts[1].trim()
            if ('.' in suffix) {
                return address to maskToPrefix(parseIp(suffix), suffix)
            }
            val prefix = suffix.toIntOrNull()
                ?: throw IllegalArgumentException("CIDR 前缀必须是 0–32 的整数")
            require(prefix in 0..32) { "CIDR 前缀必须在 0–32 之间" }
            return address to prefix
        }
        if (slashParts.size == 1) {
            val spaceParts = text.split(Regex("\\s+")).filter { it.isNotEmpty() }
            if (spaceParts.size == 2) {
                val address = spaceParts[0]
                val suffix = spaceParts[1]
                val prefix = if ('.' in suffix) {
                    maskToPrefix(parseIp(suffix), suffix)
                } else {
                    suffix.toIntOrNull() ?: throw IllegalArgumentException("CIDR 前缀必须是 0–32 的整数")
                }
                require(prefix in 0..32) { "CIDR 前缀必须在 0–32 之间" }
                return address to prefix
            }
            return text to 32
        }
        throw IllegalArgumentException("无法解析 IPv4 / CIDR")
    }

    private fun maskToPrefix(mask: Long, text: String): Int {
        var count = 0
        var value = mask
        while (value != 0L) {
            count += (value and 1L).toInt()
            value = value ushr 1
        }
        val expected = if (count == 0) 0L else (0xFFFFFFFFL shl (32 - count)) and 0xFFFFFFFFL
        require(expected == mask) { "子网掩码不连续：$text" }
        return count
    }

    fun parseIp(text: String): Long {
        val parts = text.trim().split('.')
        require(parts.size == 4) { "IPv4 地址需要 4 段" }
        var value = 0L
        for (part in parts) {
            require(part.isNotEmpty() && part.length <= 3) { "IPv4 每段需为 1–3 位数字" }
            require(part.all { it.isDigit() }) { "'$part' 不是合法十进制数" }
            require(!(part.length > 1 && part.startsWith('0'))) { "IPv4 段不允许前导零：$part" }
            val n = part.toIntOrNull() ?: throw IllegalArgumentException("'$part' 不是合法十进制数")
            require(n in 0..255) { "每段必须在 0–255 之间" }
            value = (value shl 8) or n.toLong()
        }
        return value
    }

    fun formatIp(value: Long): String =
        "${(value shr 24) and 0xFF}.${(value shr 16) and 0xFF}.${(value shr 8) and 0xFF}.${value and 0xFF}"

    private fun ipClass(ip: Long): String = when ((ip shr 24) and 0xFF) {
        in 0..127 -> "A"
        in 128..191 -> "B"
        in 192..223 -> "C"
        in 224..239 -> "D (组播)"
        else -> "E (保留)"
    }

    private fun scope(ip: Long): String = when {
        ip shr 24 == 10L -> "私有网络"
        ip shr 20 == 0xAC1L -> "私有网络"
        ip shr 16 == 0xC0A8L -> "私有网络"
        ip shr 24 == 127L -> "环回"
        ip shr 16 == 0xA9FEL -> "链路本地"
        ip shr 24 == 0xE0L -> "组播"
        else -> "公网"
    }

    fun isPrivate(ip: Long): Boolean =
        ip shr 24 == 10L || ip shr 20 == 0xAC1L || ip shr 16 == 0xC0A8L || ip shr 24 == 127L
}

data class Ipv6Info(
    val normalized: String,
    val compressed: String,
    val prefix: Int,
    val network: String,
    val lastAddress: String,
    val totalAddresses: String,
    val mappedIpv4: String? = null,
    val ptr: String = "",
    val scope: String = "",
)

object Ipv6Calculator {
    fun calculate(input: String): Result<Ipv6Info> = runCatching {
        val text = input.trim()
        val addressText = text.substringBefore('/')
        val prefix = if ('/' in text) {
            text.substringAfter('/').toIntOrNull()?.also {
                require(it in 0..128) { "IPv6 前缀必须在 0–128 之间" }
            } ?: throw IllegalArgumentException("CIDR 前缀必须是 0–128 的整数")
        } else {
            128
        }
        val groups = parse(addressText)
        val normalized = groups.joinToString(":") { it.toString(16) }
        val compressed = compress(groups)
        val networkGroups = groups.copyOf()
        for (i in 0 until 8) {
            val bitsInGroup = (i + 1) * 16
            if (bitsInGroup <= prefix) continue
            val hostBits = minOf(16, (i + 1) * 16 - prefix)
            val mask = if (hostBits == 16) 0 else (0xFFFF shl hostBits) and 0xFFFF
            networkGroups[i] = networkGroups[i] and mask
        }
        val lastGroups = networkGroups.copyOf()
        for (i in 0 until 8) {
            val bitsInGroup = (i + 1) * 16
            if (bitsInGroup <= prefix) continue
            val hostBits = minOf(16, (i + 1) * 16 - prefix)
            val hostMask = if (hostBits == 16) 0xFFFF else (1 shl hostBits) - 1
            lastGroups[i] = lastGroups[i] or hostMask
        }
        val mappedIpv4 = if (groups.slice(0..4).all { it == 0 } && groups[5] == 0xFFFF) {
            "${(groups[6] shr 8) and 0xFF}.${groups[6] and 0xFF}.${(groups[7] shr 8) and 0xFF}.${groups[7] and 0xFF}"
        } else {
            null
        }
        val fullHex = groups.joinToString("") { it.toString(16).padStart(4, '0') }
        val ptr = fullHex.reversed().toList().joinToString(".") + ".ip6.arpa"
        val scope = when {
            groups.all { it == 0 } -> "未指定"
            groups.slice(0..6).all { it == 0 } && groups[7] == 1 -> "环回"
            mappedIpv4 != null -> "IPv4 映射"
            (groups[0] and 0xFE00) == 0xFC00 -> "唯一本地"
            (groups[0] and 0xFFC0) == 0xFE80 -> "链路本地"
            (groups[0] and 0xFF00) == 0xFF00 -> "组播"
            else -> "公网"
        }
        Ipv6Info(
            normalized = normalized,
            compressed = compressed,
            prefix = prefix,
            network = compress(networkGroups) + "/$prefix",
            lastAddress = compress(lastGroups),
            totalAddresses = powerOfTwo(128 - prefix),
            mappedIpv4 = mappedIpv4,
            ptr = ptr,
            scope = scope,
        )
    }

    private fun parse(text: String): IntArray {
        require(':' in text) { "IPv6 地址需要包含冒号" }
        val parts = text.split("::")
        require(parts.size <= 2) { "IPv6 地址只能包含一个 '::'" }
        fun groupsOf(segment: String): List<Int> {
            if (segment.isEmpty()) return emptyList()
            val result = mutableListOf<Int>()
            for (part in segment.split(':')) {
                if ('.' in part) {
                    val ipv4 = Ipv4Calculator.parseIp(part)
                    result += ((ipv4 shr 16) and 0xFFFF).toInt()
                    result += (ipv4 and 0xFFFF).toInt()
                } else {
                    val value = part.toIntOrNull(16)
                        ?: throw IllegalArgumentException("'$part' 不是合法十六进制组")
                    require(value in 0..0xFFFF) { "'$part' 超出 16 位范围" }
                    result += value
                }
            }
            return result
        }

        return if (parts.size == 1) {
            val groups = groupsOf(parts[0])
            require(groups.size == 8) { "IPv6 地址需要 8 组" }
            groups.toIntArray()
        } else {
            val head = groupsOf(parts[0])
            val tail = groupsOf(parts[1])
            val zeros = 8 - head.size - tail.size
            require(zeros >= 1) { "'::' 必须代表至少一组 0" }
            (head + List(zeros) { 0 } + tail).toIntArray()
        }
    }

    private fun compress(groups: IntArray): String {
        var bestStart = -1
        var bestLength = 0
        var i = 0
        while (i < 8) {
            if (groups[i] == 0) {
                var j = i
                while (j < 8 && groups[j] == 0) j++
                if (j - i > bestLength) {
                    bestStart = i
                    bestLength = j - i
                }
                i = j
            } else {
                i++
            }
        }
        if (bestLength < 2) return groups.joinToString(":") { it.toString(16) }
        val head = groups.take(bestStart).joinToString(":") { it.toString(16) }
        val tail = groups.drop(bestStart + bestLength).joinToString(":") { it.toString(16) }
        return "$head::$tail"
    }

    private fun powerOfTwo(exponent: Int): String {
        var digits = mutableListOf(1)
        repeat(exponent) {
            var carry = 0
            digits = digits.map { digit ->
                val value = digit * 2 + carry
                carry = value / 10
                value % 10
            }.toMutableList()
            if (carry > 0) digits.add(carry)
        }
        return digits.reversed().joinToString("")
    }
}

data class CronResult(
    val description: String,
    val nextRuns: List<String>,
    val previousRuns: List<String> = emptyList(),
    val fields: List<String> = emptyList(),
)

object CronParser {
    private val names = mapOf(
        "JAN" to 1, "FEB" to 2, "MAR" to 3, "APR" to 4, "MAY" to 5, "JUN" to 6,
        "JUL" to 7, "AUG" to 8, "SEP" to 9, "OCT" to 10, "NOV" to 11, "DEC" to 12,
        "SUN" to 0, "MON" to 1, "TUE" to 2, "WED" to 3, "THU" to 4, "FRI" to 5, "SAT" to 6,
    )

    private data class CronSpec(
        val fields: List<String>,
        val seconds: Set<Int>,
        val minutes: Set<Int>,
        val hours: Set<Int>,
        val days: Set<Int>,
        val months: Set<Int>,
        val weekdays: Set<Int>,
        val dayRestricted: Boolean,
        val weekdayRestricted: Boolean,
    )

    private const val MAX_STEPS = 500_000

    fun timezoneOptions(): List<Pair<String, TimeZone>> = listOf(
        "本地" to TimeZone.currentSystemDefault(),
        "UTC" to TimeZone.UTC,
        "Asia/Shanghai" to TimeZone.of("Asia/Shanghai"),
        "Asia/Hong_Kong" to TimeZone.of("Asia/Hong_Kong"),
        "Asia/Taipei" to TimeZone.of("Asia/Taipei"),
        "Asia/Singapore" to TimeZone.of("Asia/Singapore"),
        "Asia/Tokyo" to TimeZone.of("Asia/Tokyo"),
        "Asia/Seoul" to TimeZone.of("Asia/Seoul"),
        "Asia/Kolkata" to TimeZone.of("Asia/Kolkata"),
        "Asia/Dubai" to TimeZone.of("Asia/Dubai"),
        "Europe/London" to TimeZone.of("Europe/London"),
        "Europe/Paris" to TimeZone.of("Europe/Paris"),
        "Europe/Berlin" to TimeZone.of("Europe/Berlin"),
        "Europe/Moscow" to TimeZone.of("Europe/Moscow"),
        "America/New_York" to TimeZone.of("America/New_York"),
        "America/Chicago" to TimeZone.of("America/Chicago"),
        "America/Denver" to TimeZone.of("America/Denver"),
        "America/Los_Angeles" to TimeZone.of("America/Los_Angeles"),
        "America/Sao_Paulo" to TimeZone.of("America/Sao_Paulo"),
        "Australia/Sydney" to TimeZone.of("Australia/Sydney"),
        "Pacific/Auckland" to TimeZone.of("Pacific/Auckland"),
    )

    /**
     * 解析 Cron 表达式并计算未来/过去执行时间。
     * 5 字段（分 时 日 月 周）为默认；[withSeconds] 时采用 6 字段（秒 分 时 日 月 周）。
     * 时间按 [zone] 的本地时间计算与展示；[now] 需为同一时区的本地时间。
     */
    fun parse(
        expression: String,
        now: LocalDateTime,
        count: Int = 5,
        withSeconds: Boolean = false,
        zone: TimeZone = TimeZone.currentSystemDefault(),
    ): Result<CronResult> = runCatching {
        require(count in 1..100) { "执行次数需在 1–100 之间" }
        val spec = parseSpec(expression, withSeconds)
        val start = now.toInstant(zone)
        val next = collectNext(start, spec, count, zone)
        require(next.isNotEmpty()) { "未来 5 年内没有匹配的执行时间" }
        val previous = collectPrevious(start, spec, count, zone)
        CronResult(
            description = describe(spec.fields, withSeconds),
            nextRuns = next,
            previousRuns = previous,
            fields = spec.fields,
        )
    }

    private fun parseSpec(expression: String, withSeconds: Boolean): CronSpec {
        val raw = expression.trim().lowercase()
        val macro = when (raw) {
            "@yearly", "@annually" -> "0 0 1 1 *"
            "@monthly" -> "0 0 1 * *"
            "@weekly" -> "0 0 * * 0"
            "@daily", "@midnight" -> "0 0 * * *"
            "@hourly" -> "0 * * * *"
            "@reboot" -> throw IllegalArgumentException("@reboot 不是时间调度表达式")
            else -> null
        }
        val normalized = when {
            macro == null -> expression.trim()
            withSeconds -> "0 $macro"
            else -> macro
        }
        val fields = normalized.split(Regex("\\s+")).filter { it.isNotEmpty() }
        val expected = if (withSeconds) 6 else 5
        require(fields.size == expected) {
            if (withSeconds) "Cron 表达式需要 6 个字段（秒 分 时 日 月 周）"
            else "Cron 表达式需要 5 个字段（分 时 日 月 周）"
        }
        val offset = if (withSeconds) 1 else 0
        val seconds = if (withSeconds) parseField(fields[0], 0, 59) else setOf(0)
        val minutes = parseField(fields[offset], 0, 59)
        val hours = parseField(fields[offset + 1], 0, 23)
        val days = parseField(fields[offset + 2], 1, 31)
        val months = parseField(fields[offset + 3], 1, 12)
        val weekdays = parseField(fields[offset + 4], 0, 7).map { if (it == 7) 0 else it }.toSet()
        return CronSpec(
            fields = fields,
            seconds = seconds,
            minutes = minutes,
            hours = hours,
            days = days,
            months = months,
            weekdays = weekdays,
            dayRestricted = fields[offset + 2].trim() != "*",
            weekdayRestricted = fields[offset + 4].trim() != "*",
        )
    }

    private fun dateMatches(local: LocalDateTime, spec: CronSpec): Boolean {
        val cronWeekday = local.dayOfWeek.isoDayNumber % 7
        val weekdayMatch = cronWeekday in spec.weekdays
        val dayMatch = local.day in spec.days
        return when {
            spec.dayRestricted && spec.weekdayRestricted -> dayMatch || weekdayMatch
            spec.dayRestricted -> dayMatch
            spec.weekdayRestricted -> weekdayMatch
            else -> true
        }
    }

    private fun nextMonthStart(local: LocalDateTime, zone: TimeZone): kotlinx.datetime.Instant {
        val nextMonth = local.month.ordinal + 2
        val year = if (nextMonth > 12) local.year + 1 else local.year
        val month = if (nextMonth > 12) 1 else nextMonth
        return LocalDateTime(year, month, 1, 0, 0, 0).toInstant(zone)
    }

    private fun previousMonthEnd(local: LocalDateTime, zone: TimeZone): kotlinx.datetime.Instant {
        val current = local.month.ordinal + 1
        val prevMonth = if (current == 1) 12 else current - 1
        val year = if (current == 1) local.year - 1 else local.year
        return LocalDateTime(year, prevMonth, daysInMonth(year, prevMonth), 23, 59, 59).toInstant(zone)
    }

    private fun daysInMonth(year: Int, month: Int): Int = when (month) {
        1, 3, 5, 7, 8, 10, 12 -> 31
        4, 6, 9, 11 -> 30
        else -> if ((year % 4 == 0 && year % 100 != 0) || year % 400 == 0) 29 else 28
    }

    private fun collectNext(
        start: kotlinx.datetime.Instant,
        spec: CronSpec,
        count: Int,
        zone: TimeZone,
    ): List<String> {
        val runs = mutableListOf<String>()
        var instant = start.plus(1, DateTimeUnit.SECOND)
        var steps = 0
        while (runs.size < count && steps < MAX_STEPS) {
            val local = instant.toLocalDateTime(zone)
            val month = local.month.ordinal + 1
            when {
                month !in spec.months -> instant = nextMonthStart(local, zone)
                !dateMatches(local, spec) -> {
                    val secondsLeft = local.hour * 3600L + local.minute * 60L + local.second
                    instant = instant.plus(86400L - secondsLeft, DateTimeUnit.SECOND)
                }
                local.hour !in spec.hours -> {
                    instant = instant.plus(3600L - (local.minute * 60L + local.second), DateTimeUnit.SECOND)
                }
                local.minute !in spec.minutes -> {
                    instant = instant.plus(60L - local.second, DateTimeUnit.SECOND)
                }
                local.second !in spec.seconds -> instant = instant.plus(1, DateTimeUnit.SECOND)
                else -> {
                    runs.add(TimestampEngine.format(local))
                    instant = instant.plus(1, DateTimeUnit.SECOND)
                }
            }
            steps++
        }
        return runs
    }

    private fun collectPrevious(
        start: kotlinx.datetime.Instant,
        spec: CronSpec,
        count: Int,
        zone: TimeZone,
    ): List<String> {
        val runs = mutableListOf<String>()
        var instant = start.plus(-1, DateTimeUnit.SECOND)
        var steps = 0
        while (runs.size < count && steps < MAX_STEPS) {
            val local = instant.toLocalDateTime(zone)
            val month = local.month.ordinal + 1
            when {
                month !in spec.months -> instant = previousMonthEnd(local, zone)
                !dateMatches(local, spec) -> {
                    val secondsSinceMidnight = local.hour * 3600L + local.minute * 60L + local.second
                    instant = instant.plus(-(secondsSinceMidnight + 1L), DateTimeUnit.SECOND)
                }
                local.hour !in spec.hours -> {
                    instant = instant.plus(-(local.minute * 60L + local.second + 1L), DateTimeUnit.SECOND)
                }
                local.minute !in spec.minutes -> {
                    instant = instant.plus(-(local.second + 1L), DateTimeUnit.SECOND)
                }
                local.second !in spec.seconds -> instant = instant.plus(-1, DateTimeUnit.SECOND)
                else -> {
                    runs.add(TimestampEngine.format(local))
                    instant = instant.plus(-1, DateTimeUnit.SECOND)
                }
            }
            steps++
        }
        return runs
    }

    private fun parseField(field: String, min: Int, max: Int): Set<Int> {
        val result = sortedSetOf<Int>()
        for (part in field.split(',')) {
            val section = part.trim().uppercase()
            if (section.isEmpty()) throw IllegalArgumentException("Cron 字段为空")
            val stepParts = section.split('/')
            require(stepParts.size <= 2) { "非法的步进语法：$section" }
            val step = if (stepParts.size == 2) {
                stepParts[1].toIntOrNull()?.also { require(it > 0) { "步进必须大于 0" } }
                    ?: throw IllegalArgumentException("非法步进：${stepParts[1]}")
            } else {
                1
            }
            val range = stepParts[0]
            val (start, end) = when {
                range == "*" -> min to max
                '-' in range -> {
                    val a = valueOf(range.substringBefore('-'), min, max)
                    val b = valueOf(range.substringAfter('-'), min, max)
                    require(a <= b) { "范围起点大于终点：$range" }
                    a to b
                }
                else -> {
                    val single = valueOf(range, min, max)
                    single to if (stepParts.size == 2) max else single
                }
            }
            var value = start
            while (value <= end) {
                result.add(value)
                value += step
            }
        }
        require(result.isNotEmpty()) { "Cron 字段没有有效值：$field" }
        return result
    }

    private fun valueOf(text: String, min: Int, max: Int): Int {
        val value = text.toIntOrNull() ?: names[text] ?: throw IllegalArgumentException("非法值：$text")
        require(value in min..max) { "$text 超出范围 $min–$max" }
        return value
    }

    private fun describe(fields: List<String>, withSeconds: Boolean): String = buildString {
        val offset = if (withSeconds) 1 else 0
        if (withSeconds) {
            val second = fields[0]
            when {
                second == "*" -> append("每秒")
                second.startsWith("*/") -> append("每 ${second.drop(2)} 秒")
                else -> append("第 $second 秒")
            }
            append("，")
        }
        val minute = fields[offset]
        val hour = fields[offset + 1]
        val day = fields[offset + 2]
        val month = fields[offset + 3]
        val weekday = fields[offset + 4]
        if (minute == "*") append("每分钟") else if (minute.startsWith("*/")) append("每 ${minute.drop(2)} 分钟")
        else append("第 $minute 分钟")
        if (hour != "*") append("，$hour 时")
        if (day != "*") append("，$day 日")
        if (month != "*") append("，$month 月")
        if (weekday != "*") append("，周 $weekday")
    }
}

enum class EpochUnit { Auto, Seconds, Millis }

object TimestampEngine {
    data class Result(
        val seconds: Long,
        val millis: Long,
        val iso: String,
        val readable: String,
    )

    fun instantFromNumber(value: Long, unit: EpochUnit = EpochUnit.Auto): kotlinx.datetime.Instant {
        val magnitude = kotlin.math.abs(value.toDouble())
        val millis = when (unit) {
            EpochUnit.Seconds -> null
            EpochUnit.Millis -> value
            EpochUnit.Auto -> when {
                magnitude < 1e11 -> null
                magnitude < 1e14 -> value
                magnitude < 1e17 -> value / 1_000L
                else -> value / 1_000_000L
            }
        }
        return if (millis != null) {
            kotlinx.datetime.Instant.fromEpochMilliseconds(millis)
        } else {
            kotlinx.datetime.Instant.fromEpochSeconds(value)
        }
    }

    fun fromNumber(value: Long, unit: EpochUnit, zone: TimeZone = TimeZone.currentSystemDefault()): Result =
        fromInstant(instantFromNumber(value, unit), zone)

    private fun fromInstant(instant: kotlinx.datetime.Instant, zone: TimeZone): Result {
        val local = instant.toLocalDateTime(zone)
        return Result(
            seconds = instant.epochSeconds,
            millis = instant.toEpochMilliseconds(),
            iso = instant.toString(),
            readable = format(local),
        )
    }

    fun fromEpoch(value: Long, millis: Boolean, zone: TimeZone = TimeZone.currentSystemDefault()): Result =
        fromNumber(value, if (millis) EpochUnit.Millis else EpochUnit.Seconds, zone)

    fun fromText(text: String, zone: TimeZone = TimeZone.currentSystemDefault()): kotlinx.datetime.Instant {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) throw IllegalArgumentException("请输入时间")
        trimmed.toLongOrNull()?.let { value -> return instantFromNumber(value, EpochUnit.Auto) }
        runCatching { kotlinx.datetime.Instant.parse(trimmed) }.getOrNull()?.let { return it }
        var normalized = trimmed.replace(' ', 'T')
        if (normalized.length == 16) normalized += ":00"
        return LocalDateTime.parse(normalized).toInstant(zone)
    }

    fun format(local: LocalDateTime): String {
        fun Int.pad() = toString().padStart(2, '0')
        return "${local.year}-${local.month.ordinal + 1}".let { date ->
            "$date-${local.day.toString().padStart(2, '0')} " +
                "${local.hour.toString().padStart(2, '0')}:" +
                "${local.minute.toString().padStart(2, '0')}:" +
                local.second.toString().padStart(2, '0')
        }
    }

    fun zoneOptions(): List<Pair<String, TimeZone>> = listOf(
        "本地" to TimeZone.currentSystemDefault(),
        "UTC" to TimeZone.UTC,
        "UTC+8" to TimeZone.of("Asia/Shanghai"),
        "UTC+8 (台北)" to TimeZone.of("Asia/Taipei"),
        "UTC+9" to TimeZone.of("Asia/Tokyo"),
        "UTC+5:30" to TimeZone.of("Asia/Kolkata"),
        "UTC+4" to TimeZone.of("Asia/Dubai"),
        "UTC+1" to TimeZone.of("Europe/Berlin"),
        "Europe/London" to TimeZone.of("Europe/London"),
        "Europe/Moscow" to TimeZone.of("Europe/Moscow"),
        "UTC-3" to TimeZone.of("America/Sao_Paulo"),
        "UTC-5" to TimeZone.of("America/New_York"),
        "UTC-6" to TimeZone.of("America/Chicago"),
        "UTC-7" to TimeZone.of("America/Denver"),
        "UTC-8" to TimeZone.of("America/Los_Angeles"),
        "UTC+10" to TimeZone.of("Australia/Sydney"),
        "UTC+12" to TimeZone.of("Pacific/Auckland"),
    )
}

/** RFC 4180 CSV 读写，支持引号、转义引号与跨行字段。 */
object CsvCodec {
    fun parse(text: String, delimiter: Char = ','): List<List<String>> {
        val rows = mutableListOf<List<String>>()
        var row = mutableListOf<String>()
        val field = StringBuilder()
        var inQuotes = false
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (inQuotes) {
                when {
                    c == '"' && i + 1 < text.length && text[i + 1] == '"' -> {
                        field.append('"')
                        i++
                    }
                    c == '"' -> inQuotes = false
                    else -> field.append(c)
                }
            } else {
                when (c) {
                    '"' -> inQuotes = true
                    delimiter -> {
                        row.add(field.toString())
                        field.clear()
                    }
                    '\n' -> {
                        row.add(field.toString())
                        field.clear()
                        if (row.any { it.isNotEmpty() } || row.size > 1) rows.add(row)
                        row = mutableListOf()
                    }
                    '\r' -> Unit
                    else -> field.append(c)
                }
            }
            i++
        }
        if (field.isNotEmpty() || row.isNotEmpty()) {
            row.add(field.toString())
            rows.add(row)
        }
        return rows
    }

    fun write(rows: List<List<String>>, delimiter: Char = ','): String = buildString {
        rows.forEachIndexed { index, row ->
            row.forEachIndexed { cellIndex, cell ->
                if (cellIndex > 0) append(delimiter)
                val needsQuote = cell.any { it == delimiter || it == '"' || it == '\n' || it == '\r' }
                if (needsQuote) {
                    append('"').append(cell.replace("\"", "\"\"")).append('"')
                } else {
                    append(cell)
                }
            }
            if (index != rows.lastIndex) append("\r\n")
        }
    }
}
