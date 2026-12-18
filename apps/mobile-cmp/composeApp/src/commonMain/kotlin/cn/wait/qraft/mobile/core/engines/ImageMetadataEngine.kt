package cn.wait.qraft.mobile.core.engines

/**
 * 图片容器元数据解析（纯 Kotlin，不依赖 Bitmap）：
 * PNG chunk / JPEG SOF+EXIF / GIF / WebP / BMP 头。
 */
data class ImageMetadata(
    val format: String,
    val mime: String,
    val width: Int,
    val height: Int,
    val fileSize: Int,
    val details: List<Pair<String, String>>,
)

object ImageMetadataEngine {
    fun inspect(bytes: ByteArray): ImageMetadata {
        require(bytes.size >= 16) { "文件太小，无法识别为图片" }
        return when {
            bytes.startsWith(0x89, 0x50, 0x4E, 0x47) -> png(bytes)
            bytes.startsWith(0xFF, 0xD8, 0xFF) -> jpeg(bytes)
            bytes.startsWith('G'.code, 'I'.code, 'F'.code) -> gif(bytes)
            bytes.startsWith('R'.code, 'I'.code, 'F'.code, 'F'.code) && ascii(bytes, 8, 4) == "WEBP" -> webp(bytes)
            bytes.startsWith('B'.code, 'M'.code) -> bmp(bytes)
            else -> error("暂不支持该图片格式")
        }
    }

    /** 读取 JPEG APP1 / PNG eXIf 中的 EXIF Orientation（1–8），无法识别时返回 1（正向）。 */
    fun orientation(bytes: ByteArray): Int {
        val tiffStart = exifTiffStart(bytes) ?: return 1
        if (tiffStart < 0 || tiffStart + 8 > bytes.size) return 1
        val little = when (ascii(bytes, tiffStart, 2)) {
            "II" -> true
            "MM" -> false
            else -> return 1
        }
        if (u16(bytes, tiffStart + 2, little) != 42) return 1
        val ifd0 = u32(bytes, tiffStart + 4, little).toInt()
        val start = tiffStart + ifd0
        if (start < 0 || start + 2 > bytes.size) return 1
        val count = u16(bytes, start, little)
        if (count > 512) return 1
        for (i in 0 until count) {
            val entry = start + 2 + i * 12
            if (entry + 12 > bytes.size) break
            val tag = u16(bytes, entry, little)
            if (tag != 0x0112) continue
            val type = u16(bytes, entry + 2, little)
            val value = if (type == 3) u16(bytes, entry + 8, little) else u32(bytes, entry + 8, little).toInt()
            return value.takeIf { it in 1..8 } ?: 1
        }
        return 1
    }

    private fun exifTiffStart(bytes: ByteArray): Int? {
        if (bytes.startsWith(0xFF, 0xD8, 0xFF)) {
            var offset = 2
            while (offset + 4 <= bytes.size) {
                if (bytes[offset].toInt() and 0xFF != 0xFF) {
                    offset++
                    continue
                }
                val marker = bytes[offset + 1].toInt() and 0xFF
                if (marker == 0xD8 || marker == 0x01 || marker in 0xD0..0xD7) {
                    offset += 2
                    continue
                }
                if (marker == 0xD9 || marker == 0xDA) break
                val length = u16be(bytes, offset + 2)
                if (length < 2 || offset + 2 + length > bytes.size) break
                if (marker == 0xE1 && length > 8 && ascii(bytes, offset + 4, 4) == "Exif") {
                    return offset + 10
                }
                offset += 2 + length
            }
            return null
        }
        if (bytes.startsWith(0x89, 0x50, 0x4E, 0x47)) {
            var offset = 8
            while (offset + 8 <= bytes.size) {
                val length = u32be(bytes, offset).toInt()
                if (length < 0 || offset + 12L + length > bytes.size) break
                val type = ascii(bytes, offset + 4, 4)
                if (type == "eXIf") return offset + 8
                if (type == "IEND") break
                offset += 12 + length
            }
        }
        return null
    }

    private fun png(bytes: ByteArray): ImageMetadata {
        var width = 0
        var height = 0
        var bitDepth = 0
        var colorType = 0
        var interlace = 0
        val chunks = mutableListOf<Pair<String, String>>()
        var offset = 8
        while (offset + 8 <= bytes.size) {
            val length = u32be(bytes, offset).toInt()
            if (length < 0 || offset + 12L + length > bytes.size) break
            val type = ascii(bytes, offset + 4, 4)
            if (type == "IHDR" && length >= 13) {
                width = u32be(bytes, offset + 8).toInt()
                height = u32be(bytes, offset + 12).toInt()
                bitDepth = bytes[offset + 16].toInt() and 0xFF
                colorType = bytes[offset + 17].toInt() and 0xFF
                interlace = bytes[offset + 20].toInt() and 0xFF
            }
            if (chunks.size < 16) chunks.add(type to "$length B")
            if (type == "IEND") break
            offset += 12 + length
        }
        val color = when (colorType) {
            0 -> "灰度"
            2 -> "RGB"
            3 -> "索引色"
            4 -> "灰度 + Alpha"
            6 -> "RGBA"
            else -> "未知 ($colorType)"
        }
        return ImageMetadata(
            format = "PNG",
            mime = "image/png",
            width = width,
            height = height,
            fileSize = bytes.size,
            details = listOf(
                "位深" to "$bitDepth bit",
                "颜色类型" to color,
                "隔行扫描" to if (interlace == 1) "Adam7" else "否",
                "Chunks" to chunks.joinToString(", ") { "${it.first}(${it.second})" },
            ),
        )
    }

    private fun jpeg(bytes: ByteArray): ImageMetadata {
        var width = 0
        var height = 0
        var offset = 2
        var exifOffset = -1
        var exifLength = 0
        while (offset + 4 <= bytes.size) {
            if (bytes[offset].toInt() and 0xFF != 0xFF) {
                offset++
                continue
            }
            val marker = bytes[offset + 1].toInt() and 0xFF
            if (marker == 0xD8 || marker == 0x01 || marker in 0xD0..0xD7) {
                offset += 2
                continue
            }
            if (marker == 0xD9 || marker == 0xDA) break
            val length = u16be(bytes, offset + 2)
            if (length < 2 || offset + 2 + length > bytes.size) break
            if (marker in 0xC0..0xCF && marker != 0xC4 && marker != 0xC8 && marker != 0xCC) {
                height = u16be(bytes, offset + 5)
                width = u16be(bytes, offset + 7)
            }
            if (marker == 0xE1 && length > 8 && ascii(bytes, offset + 4, 4) == "Exif") {
                exifOffset = offset + 10
                exifLength = length - 8
            }
            offset += 2 + length
        }
        val exif = if (exifOffset > 0) runCatching { parseExif(bytes, exifOffset, exifLength) }.getOrDefault(emptyList()) else emptyList()
        return ImageMetadata(
            format = "JPEG",
            mime = "image/jpeg",
            width = width,
            height = height,
            fileSize = bytes.size,
            details = exif,
        )
    }

    private fun gif(bytes: ByteArray): ImageMetadata {
        val version = ascii(bytes, 0, 6)
        val width = u16le(bytes, 6)
        val height = u16le(bytes, 8)
        return ImageMetadata(
            format = "GIF",
            mime = "image/gif",
            width = width,
            height = height,
            fileSize = bytes.size,
            details = listOf("版本" to version),
        )
    }

    private fun webp(bytes: ByteArray): ImageMetadata {
        val chunk = ascii(bytes, 12, 4)
        var width = 0
        var height = 0
        val details = mutableListOf<Pair<String, String>>()
        when (chunk) {
            "VP8X" -> {
                require(bytes.size >= 30) { "WebP 文件不完整" }
                width = 1 + u24le(bytes, 24)
                height = 1 + u24le(bytes, 27)
                details.add("类型" to "扩展 (VP8X)")
            }
            "VP8L" -> {
                require(bytes.size >= 25) { "WebP 文件不完整" }
                val b0 = bytes[21].toInt() and 0xFF
                val b1 = bytes[22].toInt() and 0xFF
                val b2 = bytes[23].toInt() and 0xFF
                val b3 = bytes[24].toInt() and 0xFF
                width = 1 + (((b1 and 0x3F) shl 8) or b0)
                height = 1 + (((b3 and 0x0F) shl 10) or (b2 shl 2) or ((b1 and 0xC0) shr 6))
                details.add("类型" to "无损 (VP8L)")
            }
            "VP8 " -> {
                require(bytes.size >= 30) { "WebP 文件不完整" }
                width = u16le(bytes, 26) and 0x3FFF
                height = u16le(bytes, 28) and 0x3FFF
                details.add("类型" to "有损 (VP8)")
            }
            else -> error("未知的 WebP 块：$chunk")
        }
        return ImageMetadata(
            format = "WebP",
            mime = "image/webp",
            width = width,
            height = height,
            fileSize = bytes.size,
            details = details,
        )
    }

    private fun bmp(bytes: ByteArray): ImageMetadata {
        require(bytes.size >= 30) { "BMP 文件不完整" }
        val width = i32le(bytes, 18)
        val height = kotlin.math.abs(i32le(bytes, 22))
        val bpp = u16le(bytes, 28)
        return ImageMetadata(
            format = "BMP",
            mime = "image/bmp",
            width = width,
            height = height,
            fileSize = bytes.size,
            details = listOf("位深" to "$bpp bit"),
        )
    }

    private fun parseExif(bytes: ByteArray, offset: Int, length: Int): List<Pair<String, String>> {
        if (offset + 8 > bytes.size) return emptyList()
        val little = when (ascii(bytes, offset, 2)) {
            "II" -> true
            "MM" -> false
            else -> return emptyList()
        }
        if (u16(bytes, offset + 2, little) != 42) return emptyList()
        val tiffStart = offset
        val ifd0 = u32(bytes, offset + 4, little).toInt()
        val result = mutableListOf<Pair<String, String>>()
        val pointers = parseIfd(bytes, tiffStart, ifd0, little, result)
        if (pointers[0] > 0) parseIfd(bytes, tiffStart, pointers[0], little, result)
        if (pointers[1] > 0) parseGpsIfd(bytes, tiffStart, pointers[1], little, result)
        return result
    }

    private fun parseIfd(
        bytes: ByteArray,
        tiffStart: Int,
        ifdOffset: Int,
        little: Boolean,
        result: MutableList<Pair<String, String>>,
    ): IntArray {
        val pointers = intArrayOf(-1, -1)
        val start = tiffStart + ifdOffset
        if (start < 0 || start + 2 > bytes.size) return pointers
        val count = u16(bytes, start, little)
        if (count > 512) return pointers
        for (i in 0 until count) {
            val entry = start + 2 + i * 12
            if (entry + 12 > bytes.size) break
            val tag = u16(bytes, entry, little)
            val type = u16(bytes, entry + 2, little)
            val countValue = u32(bytes, entry + 4, little).toInt()
            val valueOffset = u32(bytes, entry + 8, little).toInt()
            val inlineValue = entry + 8
            val label = when (tag) {
                0x010D -> "文档名"
                0x010E -> "描述"
                0x010F -> "厂商"
                0x0110 -> "机型"
                0x0112 -> "方向"
                0x011A -> "水平分辨率"
                0x011B -> "垂直分辨率"
                0x0131 -> "软件"
                0x0132, 0x9003 -> "拍摄时间"
                0x013B -> "作者"
                0x8298 -> "版权"
                0x829A -> "曝光时间"
                0x829D -> "光圈"
                0x8827 -> "ISO"
                0x9204 -> "曝光补偿"
                0x9207 -> "测光模式"
                0x9209 -> "闪光灯"
                0x920A -> "焦距"
                0xA001 -> "色彩空间"
                0xA002, 0x0100 -> "宽度"
                0xA003, 0x0101 -> "高度"
                0xA433 -> "镜头厂商"
                0xA434 -> "镜头型号"
                0x9C9B -> "标题"
                else -> null
            }
            if (tag == 0x8769) {
                pointers[0] = valueOffset
            } else if (tag == 0x8825) {
                pointers[1] = valueOffset
            }
            if (label != null) {
                val value = readValue(bytes, tiffStart, type, countValue, inlineValue, valueOffset, little)
                if (value.isNotEmpty()) result.add(label to value)
            }
        }
        return pointers
    }

    /** 解析 GPS IFD：经纬度、海拔与 UTC 时间，坐标转十进制度并按 S/W 取负。 */
    private fun parseGpsIfd(
        bytes: ByteArray,
        tiffStart: Int,
        ifdOffset: Int,
        little: Boolean,
        result: MutableList<Pair<String, String>>,
    ) {
        val start = tiffStart + ifdOffset
        if (start < 0 || start + 2 > bytes.size) return
        val count = minOf(u16(bytes, start, little), 64)
        var latRef = ""
        var lonRef = ""
        var lat: List<Double>? = null
        var lon: List<Double>? = null
        var altRef = ""
        var alt: List<Double>? = null
        var gpsTime: List<Double>? = null
        var gpsDate = ""

        fun asciiField(entry: Int, length: Int): String {
            val offset = u32(bytes, entry + 8, little).toInt()
            val fieldStart = if (length <= 4) entry + 8 else tiffStart + offset
            if (fieldStart < 0 || fieldStart >= bytes.size) return ""
            val maxLength = minOf(length, bytes.size - fieldStart)
            val end = (0 until maxLength).firstOrNull { bytes[fieldStart + it].toInt() == 0 } ?: maxLength
            return ascii(bytes, fieldStart, end).trim()
        }

        for (i in 0 until count) {
            val entry = start + 2 + i * 12
            if (entry + 12 > bytes.size) break
            val tag = u16(bytes, entry, little)
            val countValue = u32(bytes, entry + 4, little).toInt().coerceAtMost(64)
            when (tag) {
                1 -> latRef = asciiField(entry, countValue)
                2 -> lat = readRationalList(bytes, tiffStart, entry, countValue, little)
                3 -> lonRef = asciiField(entry, countValue)
                4 -> lon = readRationalList(bytes, tiffStart, entry, countValue, little)
                5 -> altRef = if (bytes[entry + 8].toInt() == 0) "" else "-"
                6 -> alt = readRationalList(bytes, tiffStart, entry, countValue, little)
                7 -> gpsTime = readRationalList(bytes, tiffStart, entry, countValue, little)
                29 -> gpsDate = asciiField(entry, countValue)
            }
        }

        val latValue = lat?.takeIf { it.size >= 3 }?.let { coordinate(it, latRef) }
        val lonValue = lon?.takeIf { it.size >= 3 }?.let { coordinate(it, lonRef) }
        if (latValue != null && lonValue != null) {
            result.add("GPS" to "${fixed(latValue, 6)}, ${fixed(lonValue, 6)}")
        }
        alt?.firstOrNull()?.let { value ->
            result.add("海拔" to "$altRef${fixed(value, 1)} m")
        }
        gpsTime?.takeIf { it.size >= 3 }?.let { parts ->
            val text = "${parts[0].toInt().toString().padStart(2, '0')}:${parts[1].toInt().toString().padStart(2, '0')}:${fixed(parts[2], 3).padStart(6, '0')} UTC"
            result.add("GPS 时间" to if (gpsDate.isNotEmpty()) "$gpsDate $text" else text)
        }
    }

    private fun fixed(value: Double, digits: Int): String {
        var factor = 1L
        repeat(digits) { factor *= 10 }
        val rounded = kotlin.math.round(kotlin.math.abs(value) * factor).toLong()
        val whole = rounded / factor
        val fraction = (rounded % factor).toString().padStart(digits, '0')
        val sign = if (value < 0) "-" else ""
        return "$sign$whole.$fraction"
    }

    private fun coordinate(values: List<Double>, ref: String): Double {
        val absolute = values[0] + values[1] / 60.0 + values[2] / 3600.0
        return if (ref.equals("S", ignoreCase = true) || ref.equals("W", ignoreCase = true)) -absolute else absolute
    }

    private fun readRationalList(
        bytes: ByteArray,
        tiffStart: Int,
        entry: Int,
        count: Int,
        little: Boolean,
    ): List<Double> {
        if (count <= 0 || count > 64) return emptyList()
        val start = tiffStart + u32(bytes, entry + 8, little).toInt()
        if (start < 0 || start + count * 8 > bytes.size) return emptyList()
        return (0 until count).map { index ->
            val numerator = u32(bytes, start + index * 8, little)
            val denominator = u32(bytes, start + index * 8 + 4, little)
            if (denominator == 0L) 0.0 else numerator.toDouble() / denominator.toDouble()
        }
    }

    private fun readValue(
        bytes: ByteArray,
        tiffStart: Int,
        type: Int,
        count: Int,
        inline: Int,
        offset: Int,
        little: Boolean,
    ): String {
        return when (type) {
            2 -> {
                val start = if (count <= 4) inline else tiffStart + offset
                if (start < 0 || start >= bytes.size) return ""
                val end = minOf(bytes.size, start + count).let { idx ->
                    var p = start
                    while (p < idx && bytes[p].toInt() != 0) p++
                    p
                }
                ascii(bytes, start, end - start).trim()
            }
            3 -> u16(bytes, inline, little).toString()
            4 -> u32(bytes, inline, little).toString()
            5 -> {
                val start = tiffStart + offset
                if (start < 0 || start + 8 > bytes.size) return ""
                val num = u32(bytes, start, little)
                val den = u32(bytes, start + 4, little)
                if (den == 0L) "0" else "%.3f".format(num.toDouble() / den)
            }
            10 -> {
                val start = tiffStart + offset
                if (start < 0 || start + 8 > bytes.size) return ""
                val num = u32(bytes, start, little).toInt()
                val den = u32(bytes, start + 4, little).toInt()
                if (den == 0) "0" else "%.3f".format(num.toDouble() / den)
            }
            else -> ""
        }
    }

    private fun ByteArray.startsWith(vararg values: Int): Boolean =
        size >= values.size && values.indices.all { (this[it].toInt() and 0xFF) == values[it] }

    private fun ascii(bytes: ByteArray, offset: Int, length: Int): String {
        if (offset < 0 || length <= 0 || offset + length > bytes.size) return ""
        return String(bytes, offset, length, Charsets.US_ASCII)
    }

    private fun u16be(bytes: ByteArray, offset: Int): Int =
        ((bytes[offset].toInt() and 0xFF) shl 8) or (bytes[offset + 1].toInt() and 0xFF)

    private fun u16le(bytes: ByteArray, offset: Int): Int =
        (bytes[offset].toInt() and 0xFF) or ((bytes[offset + 1].toInt() and 0xFF) shl 8)

    private fun u24le(bytes: ByteArray, offset: Int): Int =
        (bytes[offset].toInt() and 0xFF) or
            ((bytes[offset + 1].toInt() and 0xFF) shl 8) or
            ((bytes[offset + 2].toInt() and 0xFF) shl 16)

    private fun u32be(bytes: ByteArray, offset: Int): Long =
        ((bytes[offset].toLong() and 0xFF) shl 24) or
            ((bytes[offset + 1].toLong() and 0xFF) shl 16) or
            ((bytes[offset + 2].toLong() and 0xFF) shl 8) or
            (bytes[offset + 3].toLong() and 0xFF)

    private fun i32le(bytes: ByteArray, offset: Int): Int =
        (bytes[offset].toInt() and 0xFF) or
            ((bytes[offset + 1].toInt() and 0xFF) shl 8) or
            ((bytes[offset + 2].toInt() and 0xFF) shl 16) or
            ((bytes[offset + 3].toInt() and 0xFF) shl 24)

    private fun u16(bytes: ByteArray, offset: Int, little: Boolean): Int =
        if (little) u16le(bytes, offset) else u16be(bytes, offset)

    private fun u32(bytes: ByteArray, offset: Int, little: Boolean): Long {
        if (offset < 0 || offset + 4 > bytes.size) return 0
        return if (little) {
            (bytes[offset].toLong() and 0xFF) or
                ((bytes[offset + 1].toLong() and 0xFF) shl 8) or
                ((bytes[offset + 2].toLong() and 0xFF) shl 16) or
                ((bytes[offset + 3].toLong() and 0xFF) shl 24)
        } else {
            u32be(bytes, offset)
        }
    }
}
