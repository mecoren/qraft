package cn.wait.qraft.mobile.core.engines

/**
 * 图片容器元数据解析（纯 Kotlin，不依赖 Bitmap）：
 * PNG chunk（含 tEXt/zTXt/iTXt/pHYs/eXIf）、JPEG SOF/APP0/APP1 EXIF/GPS/COM、
 * WebP（VP8/VP8L/VP8X/EXIF/ANMF）、GIF 块扫描与 BMP 头。
 * 与桌面端 `image-metadata-utils.ts` 的字段口径一致，并额外解析 GPS/海拔/UTC 时间。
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
    private const val MAX_CHUNKS = 200

    fun inspect(bytes: ByteArray): ImageMetadata {
        require(bytes.size >= 8) { "文件太小，无法识别为图片" }
        return when {
            bytes.startsWith(0x89, 0x50, 0x4E, 0x47) -> png(bytes)
            bytes.startsWith(0xFF, 0xD8) -> jpeg(bytes)
            bytes.startsWith('G'.code, 'I'.code, 'F'.code, '8'.code, '7'.code, 'a'.code) ||
                bytes.startsWith('G'.code, 'I'.code, 'F'.code, '8'.code, '9'.code, 'a'.code) -> gif(bytes)
            bytes.startsWith('R'.code, 'I'.code, 'F'.code, 'F'.code) && ascii(bytes, 8, 4) == "WEBP" -> webp(bytes)
            bytes.startsWith('B'.code, 'M'.code) -> bmp(bytes)
            else -> error("不支持的图片格式（支持 PNG / JPEG / WebP / GIF / BMP）")
        }
    }

    /** 读取 JPEG APP1 / PNG eXIf / WebP EXIF 中的 Orientation（1–8），无法识别时返回 1（正向）。 */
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
        if (bytes.startsWith(0xFF, 0xD8)) {
            var offset = 2
            while (offset + 4 <= bytes.size) {
                if ((bytes[offset].toInt() and 0xFF) != 0xFF) {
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
            return null
        }
        if (bytes.startsWith('R'.code, 'I'.code, 'F'.code, 'F'.code) && ascii(bytes, 8, 4) == "WEBP") {
            var offset = 12
            while (offset + 8 <= bytes.size) {
                val length = u32le(bytes, offset + 4).toInt()
                if (length < 0 || offset + 8L + length > bytes.size) break
                val type = ascii(bytes, offset, 4)
                if (type == "EXIF") return offset + 8
                offset += 8 + length + (length and 1)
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
        var dpi: Int? = null
        val chunks = mutableListOf<Pair<String, String>>()
        val texts = mutableListOf<Pair<String, String>>()
        val exif = mutableListOf<Pair<String, String>>()
        var truncated = false
        var offset = 8
        while (offset + 8 <= bytes.size) {
            val lengthLong = u32be(bytes, offset)
            if (lengthLong < 0 || lengthLong > Int.MAX_VALUE) {
                truncated = true
                break
            }
            val length = lengthLong.toInt()
            val type = ascii(bytes, offset + 4, 4)
            if (offset + 12L + length > bytes.size) {
                truncated = true
                break
            }
            if (chunks.size < MAX_CHUNKS) chunks.add(type to "$length B")
            val dataStart = offset + 8
            when (type) {
                "IHDR" -> if (length >= 13) {
                    width = u32be(bytes, dataStart).toInt()
                    height = u32be(bytes, dataStart + 4).toInt()
                    bitDepth = bytes[dataStart + 8].toInt() and 0xFF
                    colorType = bytes[dataStart + 9].toInt() and 0xFF
                    interlace = bytes[dataStart + 12].toInt() and 0xFF
                }
                "pHYs" -> if (length >= 9 && (bytes[dataStart + 8].toInt() and 0xFF) == 1) {
                    val ppm = u32be(bytes, dataStart)
                    if (ppm > 0) dpi = kotlin.math.round(ppm * 0.0254).toInt()
                }
                "tEXt" -> {
                    val nul = findNull(bytes, dataStart, dataStart + length)
                    if (nul >= dataStart) {
                        val keyword = ascii(bytes, dataStart, nul - dataStart)
                        val value = decodeUtf8(bytes, nul + 1, dataStart + length - nul - 1)
                        if (keyword.isNotEmpty()) texts.add(keyword to value)
                    }
                }
                "zTXt" -> {
                    val nul = findNull(bytes, dataStart, dataStart + length)
                    if (nul >= dataStart) {
                        val keyword = ascii(bytes, dataStart, nul - dataStart)
                        if (keyword.isNotEmpty()) texts.add(keyword to "(compressed)")
                    }
                }
                "iTXt" -> {
                    val nul = findNull(bytes, dataStart, dataStart + length)
                    if (nul >= dataStart && nul + 3 <= dataStart + length) {
                        val keyword = ascii(bytes, dataStart, nul - dataStart)
                        var cursor = nul + 1
                        val compressed = (bytes[cursor].toInt() and 0xFF) == 1
                        cursor += 2
                        val languageEnd = findNull(bytes, cursor, dataStart + length)
                        val language = if (languageEnd > cursor) ascii(bytes, cursor, languageEnd - cursor) else ""
                        cursor = if (languageEnd >= cursor) languageEnd + 1 else dataStart + length
                        val translatedEnd = findNull(bytes, cursor, dataStart + length)
                        val textStart = if (translatedEnd >= cursor) translatedEnd + 1 else dataStart + length
                        val value = if (compressed) {
                            "(compressed)"
                        } else {
                            decodeUtf8(bytes, textStart, dataStart + length - textStart)
                        }
                        if (keyword.isNotEmpty()) {
                            texts.add((if (language.isEmpty()) keyword else "$keyword ($language)") to value)
                        }
                    }
                }
                "eXIf" -> exif.addAll(runCatching { parseExif(bytes, dataStart, length) }.getOrDefault(emptyList()))
                "IEND" -> {
                    offset += 12 + length
                    break
                }
            }
            if (chunks.size >= MAX_CHUNKS) break
            offset += 12 + length
        }
        if (width <= 0 || height <= 0) error("PNG IHDR 缺失或损坏")
        val color = when (colorType) {
            0 -> "灰度"
            2 -> "RGB"
            3 -> "索引色"
            4 -> "灰度 + Alpha"
            6 -> "RGBA"
            else -> "未知 ($colorType)"
        }
        val details = mutableListOf<Pair<String, String>>()
        details.add("位深" to "$bitDepth bit")
        details.add("颜色类型" to color)
        details.add("隔行扫描" to if (interlace == 1) "Adam7" else "否")
        if (colorType == 4 || colorType == 6) details.add("透明" to "是")
        dpi?.let { details.add("DPI" to it.toString()) }
        details.add("Chunks" to chunks.joinToString(", ") { "${it.first}(${it.second})" })
        texts.forEach { details.add("文本·${it.first}" to it.second) }
        exif.forEach { details.add("EXIF·${it.first}" to it.second) }
        if (truncated) details.add("警告" to "PNG 数据截断（chunk 越界）")
        return ImageMetadata("PNG", "image/png", width, height, bytes.size, details)
    }

    private fun jpeg(bytes: ByteArray): ImageMetadata {
        var width = 0
        var height = 0
        var components: Int? = null
        var dpi: Int? = null
        var truncated = false
        val exif = mutableListOf<Pair<String, String>>()
        val comments = mutableListOf<String>()
        var offset = 2
        while (offset + 2 <= bytes.size) {
            if ((bytes[offset].toInt() and 0xFF) != 0xFF) {
                offset++
                continue
            }
            var markerPos = offset
            while (markerPos + 1 < bytes.size &&
                (bytes[markerPos].toInt() and 0xFF) == 0xFF &&
                (bytes[markerPos + 1].toInt() and 0xFF) == 0xFF
            ) {
                markerPos++
            }
            if (markerPos + 1 >= bytes.size) break
            val marker = bytes[markerPos + 1].toInt() and 0xFF
            if (marker == 0x00) {
                offset = markerPos + 2
                continue
            }
            if (marker == 0xD8 || marker == 0x01 || marker in 0xD0..0xD7) {
                offset = markerPos + 2
                continue
            }
            if (marker == 0xD9 || marker == 0xDA) break
            val lenPos = markerPos + 2
            if (lenPos + 2 > bytes.size) {
                truncated = true
                break
            }
            val length = u16be(bytes, lenPos)
            if (length < 2 || lenPos + length > bytes.size) {
                truncated = true
                break
            }
            val segStart = lenPos + 2
            val segLen = length - 2
            when (marker) {
                0xE0 -> if (segLen >= 14 && ascii(bytes, segStart, 5) == "JFIF\u0000") {
                    val unit = bytes[segStart + 7].toInt() and 0xFF
                    val density = u16be(bytes, segStart + 8)
                    if (density > 0) {
                        if (unit == 1) dpi = density
                        else if (unit == 2) dpi = kotlin.math.round(density * 2.54).toInt()
                    }
                }
                0xE1 -> if (segLen > 6 && ascii(bytes, segStart, 4) == "Exif" &&
                    bytes[segStart + 4].toInt() == 0 && bytes[segStart + 5].toInt() == 0
                ) {
                    exif.addAll(
                        runCatching { parseExif(bytes, segStart + 6, segLen - 6) }.getOrDefault(emptyList()),
                    )
                }
                0xFE -> {
                    val comment = decodeUtf8(bytes, segStart, segLen).trim()
                    if (comment.isNotEmpty()) comments.add(comment)
                }
                in 0xC0..0xCF -> if (marker != 0xC4 && marker != 0xC8 && marker != 0xCC && segLen >= 6) {
                    height = u16be(bytes, segStart + 1)
                    width = u16be(bytes, segStart + 3)
                    components = bytes[segStart + 5].toInt() and 0xFF
                }
            }
            offset = lenPos + length
        }
        val details = mutableListOf<Pair<String, String>>()
        components?.let { details.add("颜色分量" to "$it") }
        dpi?.let { details.add("DPI" to it.toString()) }
        details.addAll(exif)
        comments.forEach { details.add("注释" to it) }
        if (width <= 0 || height <= 0) details.add("警告" to "未找到 JPEG 帧头（SOF）")
        if (truncated) details.add("警告" to "JPEG 数据截断")
        return ImageMetadata("JPEG", "image/jpeg", width, height, bytes.size, details)
    }

    private fun gif(bytes: ByteArray): ImageMetadata {
        require(bytes.size >= 13) { "GIF 头截断" }
        val version = ascii(bytes, 0, 6)
        val width = u16le(bytes, 6)
        val height = u16le(bytes, 8)
        val flags = bytes[10].toInt() and 0xFF
        val gctSize = if (flags and 0x80 != 0) 2 shl (flags and 7) else 0
        val bgIndex = bytes[11].toInt() and 0xFF
        var frames = 0
        var transparent = false
        var interlaced = false
        var firstFrame = true
        var loopCount: Int? = null
        val comments = mutableListOf<String>()
        var truncated = false

        fun readSubBlocks(start: Int, collect: Boolean): Pair<Int, ByteArray> {
            var pos = start
            val out = ByteArrayOutput()
            while (pos < bytes.size) {
                val size = bytes[pos].toInt() and 0xFF
                pos++
                if (size == 0) break
                if (pos + size > bytes.size) {
                    truncated = true
                    return pos to out.toByteArray()
                }
                if (collect) out.write(bytes, pos, size)
                pos += size
            }
            return pos to out.toByteArray()
        }

        var pos = 13 + gctSize * 3
        if (pos > bytes.size) truncated = true
        while (pos < bytes.size) {
            val block = bytes[pos].toInt() and 0xFF
            when (block) {
                0x3B -> {
                    pos = bytes.size
                    break
                }
                0x21 -> {
                    if (pos + 2 > bytes.size) {
                        truncated = true
                        break
                    }
                    val label = bytes[pos + 1].toInt() and 0xFF
                    pos += 2
                    if (label == 0xF9 && pos < bytes.size && (bytes[pos].toInt() and 0xFF) >= 4) {
                        if (pos + 2 < bytes.size && ((bytes[pos + 1].toInt() and 0xFF) and 1) == 1) transparent = true
                    }
                    if (label == 0xFF && pos + 12 <= bytes.size && (bytes[pos].toInt() and 0xFF) == 11) {
                        val identifier = ascii(bytes, pos + 1, 11)
                        pos += 12
                        if (identifier == "NETSCAPE2.0" && pos + 3 <= bytes.size && (bytes[pos].toInt() and 0xFF) == 3) {
                            if ((bytes[pos + 1].toInt() and 0xFF) == 1) {
                                loopCount = u16le(bytes, pos + 2)
                            }
                            pos += 4
                        }
                    }
                    val (next, data) = readSubBlocks(pos, label == 0xFE)
                    if (label == 0xFE && data.isNotEmpty()) {
                        comments.add(data.decodeToString().trim())
                    }
                    pos = next
                }
                0x2C -> {
                    frames++
                    if (pos + 10 > bytes.size) {
                        truncated = true
                        break
                    }
                    val descFlags = bytes[pos + 9].toInt() and 0xFF
                    if (firstFrame) {
                        interlaced = descFlags and 0x40 != 0
                        firstFrame = false
                    }
                    pos += 10
                    if (descFlags and 0x80 != 0) pos += 3 * (2 shl (descFlags and 7))
                    if (pos >= bytes.size) {
                        truncated = true
                        break
                    }
                    pos++
                    val (next, _) = readSubBlocks(pos, false)
                    pos = next
                }
                else -> {
                    truncated = true
                    pos = bytes.size
                }
            }
        }
        val details = mutableListOf<Pair<String, String>>()
        details.add("版本" to version)
        details.add("全局色表" to if (gctSize > 0) "$gctSize 色" else "无全局色表")
        if (gctSize > 0 && bgIndex < gctSize) {
            val tableStart = 13 + bgIndex * 3
            if (tableStart + 3 <= bytes.size) {
                val r = bytes[tableStart].toInt() and 0xFF
                val g = bytes[tableStart + 1].toInt() and 0xFF
                val b = bytes[tableStart + 2].toInt() and 0xFF
                details.add("背景色" to "#" + ((r shl 16) or (g shl 8) or b).toString(16).padStart(6, '0'))
            }
        }
        details.add("帧数" to frames.toString())
        if (frames > 1) details.add("动画" to "是")
        if (transparent) details.add("透明" to "是")
        if (interlaced) details.add("隔行扫描" to "是")
        loopCount?.let { details.add("循环" to if (it == 0) "无限" else "$it 次") }
        comments.forEach { details.add("注释" to it) }
        if (truncated) details.add("警告" to "GIF 数据不完整")
        return ImageMetadata("GIF", "image/gif", width, height, bytes.size, details)
    }

    private fun webp(bytes: ByteArray): ImageMetadata {
        require(bytes.size >= 20) { "WebP 文件不完整" }
        var width = 0
        var height = 0
        var alpha = false
        var animated = false
        var frames = 0
        var truncated = false
        var kind: String? = null
        val exif = mutableListOf<Pair<String, String>>()
        val chunks = mutableListOf<String>()
        var pos = 12
        while (pos + 8 <= bytes.size) {
            val fourcc = ascii(bytes, pos, 4)
            val lenLong = u32le(bytes, pos + 4)
            if (lenLong < 0 || lenLong > Int.MAX_VALUE || pos + 8L + lenLong > bytes.size) {
                truncated = true
                break
            }
            val len = lenLong.toInt()
            val dataStart = pos + 8
            if (chunks.size < 32) chunks.add(fourcc.trim())
            when (fourcc) {
                "VP8X" -> {
                    if (len < 10) {
                        truncated = true
                        break
                    }
                    val flags = bytes[dataStart].toInt() and 0xFF
                    if (flags and 0x10 != 0) alpha = true
                    if (flags and 0x02 != 0) animated = true
                    if (width == 0 && height == 0) {
                        width = 1 + (bytes[dataStart + 4].toInt() and 0xFF) +
                            ((bytes[dataStart + 5].toInt() and 0xFF) shl 8) +
                            ((bytes[dataStart + 6].toInt() and 0xFF) shl 16)
                        height = 1 + (bytes[dataStart + 7].toInt() and 0xFF) +
                            ((bytes[dataStart + 8].toInt() and 0xFF) shl 8) +
                            ((bytes[dataStart + 9].toInt() and 0xFF) shl 16)
                    }
                    kind = "扩展 (VP8X)"
                }
                "VP8 " -> {
                    if (len < 10) {
                        truncated = true
                        break
                    }
                    if ((bytes[dataStart + 3].toInt() and 0xFF) == 0x9D &&
                        (bytes[dataStart + 4].toInt() and 0xFF) == 0x01 &&
                        (bytes[dataStart + 5].toInt() and 0xFF) == 0x2A
                    ) {
                        val v = u32le(bytes, dataStart + 6).toInt()
                        width = v and 0x3FFF
                        height = (v ushr 16) and 0x3FFF
                    }
                    if (kind == null) kind = "有损 (VP8)"
                }
                "VP8L" -> {
                    if (len < 5) {
                        truncated = true
                        break
                    }
                    if ((bytes[dataStart].toInt() and 0xFF) == 0x2F) {
                        val v = u32le(bytes, dataStart + 1).toInt()
                        width = (v and 0x3FFF) + 1
                        height = ((v ushr 14) and 0x3FFF) + 1
                        if (((v ushr 28) and 1) == 1) alpha = true
                    }
                    if (kind == null) kind = "无损 (VP8L)"
                }
                "EXIF" -> exif.addAll(
                    runCatching { parseExif(bytes, dataStart, len) }.getOrDefault(emptyList()),
                )
                "ANMF" -> {
                    frames++
                    animated = true
                }
            }
            val padded = len + (len and 1)
            pos += 8 + padded
        }
        if (width <= 0 || height <= 0) error("未找到 WebP 图像数据（VP8/VP8L/VP8X）")
        val details = mutableListOf<Pair<String, String>>()
        kind?.let { details.add("类型" to it) }
        if (alpha) details.add("透明" to "是")
        if (animated) details.add("动画" to "是")
        if (frames > 0) details.add("帧数" to frames.toString())
        if (chunks.isNotEmpty()) details.add("Chunks" to chunks.joinToString(", "))
        details.addAll(exif)
        if (truncated) details.add("警告" to "WebP 数据截断（chunk 越界）")
        return ImageMetadata("WebP", "image/webp", width, height, bytes.size, details)
    }

    private fun bmp(bytes: ByteArray): ImageMetadata {
        require(bytes.size >= 54) { "BMP 文件不完整" }
        val dibSize = u32le(bytes, 14)
        val width = i32le(bytes, 18)
        val heightRaw = i32le(bytes, 22)
        val height = kotlin.math.abs(heightRaw)
        val bpp = u16le(bytes, 28)
        val compression = u32le(bytes, 30).toInt()
        val compressionName = when (compression) {
            0 -> "BI_RGB"
            1 -> "BI_RLE8"
            2 -> "BI_RLE4"
            3 -> "BI_BITFIELDS"
            4 -> "BI_JPEG"
            5 -> "BI_PNG"
            else -> "Unknown ($compression)"
        }
        return ImageMetadata(
            format = "BMP",
            mime = "image/bmp",
            width = width,
            height = height,
            fileSize = bytes.size,
            details = listOf(
                "位深" to "$bpp bit",
                "压缩" to compressionName,
                "方向" to if (heightRaw < 0) "自顶向下" else "自底向上",
                "DIB 头" to "$dibSize B",
            ),
        )
    }

    private fun parseExif(bytes: ByteArray, offset: Int, length: Int): List<Pair<String, String>> {
        if (length < 8 || offset < 0 || offset + 8 > bytes.size) return emptyList()
        val little = when (ascii(bytes, offset, 2)) {
            "II" -> true
            "MM" -> false
            else -> return emptyList()
        }
        if (u16(bytes, offset + 2, little) != 42) return emptyList()
        val tiffStart = offset
        val result = mutableListOf<Pair<String, String>>()
        val visited = mutableSetOf<Int>()
        var gpsPointer = -1

        fun readIfd(ifdOffset: Int, depth: Int) {
            if (ifdOffset <= 0 || depth > 2 || !visited.add(ifdOffset)) return
            val start = tiffStart + ifdOffset
            if (start < 0 || start + 2 > bytes.size) return
            val count = u16(bytes, start, little)
            if (count > 512) return
            for (i in 0 until count) {
                val entry = start + 2 + i * 12
                if (entry + 12 > bytes.size) break
                val tag = u16(bytes, entry, little)
                val type = u16(bytes, entry + 2, little)
                val countValue = u32(bytes, entry + 4, little).toInt()
                val valueOffset = u32(bytes, entry + 8, little).toInt()
                when (tag) {
                    0x8769 -> if (type == 4) {
                        readIfd(valueOffset, depth + 1)
                        continue
                    }
                    0x8825 -> {
                        gpsPointer = valueOffset
                        continue
                    }
                }
                val label = exifLabel(tag) ?: continue
                val value = readExifValue(bytes, tiffStart, tag, type, countValue, entry + 8, valueOffset, little)
                if (value.isNotEmpty()) result.add(label to value)
            }
        }

        val ifd0 = u32(bytes, offset + 4, little).toInt()
        readIfd(ifd0, 0)
        if (gpsPointer > 0) parseGpsIfd(bytes, tiffStart, gpsPointer, little, result)
        return result
    }

    private fun exifLabel(tag: Int): String? = when (tag) {
        0x0100 -> "宽度"
        0x0101 -> "高度"
        0x010D -> "文档名"
        0x010E -> "描述"
        0x010F -> "厂商"
        0x0110 -> "机型"
        0x0112 -> "方向"
        0x011A -> "水平分辨率"
        0x011B -> "垂直分辨率"
        0x0128 -> "分辨率单位"
        0x0131 -> "软件"
        0x0132 -> "修改时间"
        0x013B -> "作者"
        0x8298 -> "版权"
        0x829A -> "曝光时间"
        0x829D -> "光圈"
        0x8822 -> "曝光程序"
        0x8827 -> "ISO"
        0x9000 -> "Exif 版本"
        0x9003 -> "拍摄时间"
        0x9004 -> "数字化时间"
        0x9201 -> "快门速度"
        0x9202 -> "光圈值"
        0x9204 -> "曝光补偿"
        0x9205 -> "最大光圈"
        0x9206 -> "主体距离"
        0x9207 -> "测光模式"
        0x9209 -> "闪光灯"
        0x920A -> "焦距"
        0x9286 -> "用户注释"
        0x9C9B -> "标题"
        0xA001 -> "色彩空间"
        0xA002 -> "宽度"
        0xA003 -> "高度"
        0xA405 -> "等效焦距"
        0xA433 -> "镜头厂商"
        0xA434 -> "镜头型号"
        else -> null
    }

    private fun readExifValue(
        bytes: ByteArray,
        tiffStart: Int,
        tag: Int,
        type: Int,
        count: Int,
        inline: Int,
        offset: Int,
        little: Boolean,
    ): String {
        if (count < 0 || count > 4096) return ""
        val unitSize = when (type) {
            1, 2, 7 -> 1
            3 -> 2
            4, 9 -> 4
            5, 10 -> 8
            else -> return ""
        }
        val total = unitSize.toLong() * count
        if (total > Int.MAX_VALUE) return ""
        val dataStart = if (total <= 4) inline else tiffStart + offset
        if (dataStart < 0 || dataStart.toLong() + total > bytes.size) return ""
        return when (type) {
            2 -> {
                var end = dataStart
                val limit = dataStart + count
                while (end < limit && bytes[end].toInt() != 0) end++
                decodeUtf8(bytes, dataStart, end - dataStart).trim()
            }
            1 -> if (count == 1) (bytes[dataStart].toInt() and 0xFF).toString() else "$count bytes"
            3 -> {
                if (count == 1) {
                    val value = u16(bytes, dataStart, little)
                    when (tag) {
                        0x0112 -> orientationText(value)
                        0x0128 -> when (value) {
                            2 -> "2（英寸）"
                            3 -> "3（厘米）"
                            else -> value.toString()
                        }
                        else -> value.toString()
                    }
                } else if (count == 2) {
                    "${u16(bytes, dataStart, little)}/${u16(bytes, dataStart + 2, little)}"
                } else {
                    (0 until minOf(count, 8)).joinToString("/") { u16(bytes, dataStart + it * 2, little).toString() }
                }
            }
            4 -> if (count == 1) {
                val value = u32(bytes, dataStart, little)
                when (tag) {
                    0xA001 -> when (value) {
                        1L -> "1（sRGB）"
                        65535L -> "65535（未校准）"
                        else -> value.toString()
                    }
                    else -> value.toString()
                }
            } else if (count == 2) {
                "${u32(bytes, dataStart, little)}/${u32(bytes, dataStart + 4, little)}"
            } else {
                (0 until minOf(count, 8)).joinToString(",") { u32(bytes, dataStart + it * 4, little).toString() }
            }
            5, 10 -> {
                val signed = type == 10
                val parts = (0 until minOf(count, 8)).map { index ->
                    val p = dataStart + index * 8
                    if (signed) {
                        i32(bytes, p, little).toLong() to i32(bytes, p + 4, little).toLong()
                    } else {
                        u32(bytes, p, little) to u32(bytes, p + 4, little)
                    }
                }
                if (parts.size == 1) {
                    rationalValue(tag, parts[0].first, parts[0].second, signed)
                } else {
                    parts.joinToString(", ") { rationalValue(tag, it.first, it.second, signed) }
                }
            }
            7 -> {
                if (tag == 0x9000) {
                    val len = minOf(count, 4)
                    String(bytes, dataStart, len, Charsets.US_ASCII).trimEnd('\u0000')
                } else {
                    val printable = (0 until minOf(count, 32)).all {
                        val v = bytes[dataStart + it].toInt() and 0xFF
                        v == 0 || v in 0x20..0x7E
                    }
                    if (printable && count <= 32) {
                        var end = dataStart
                        while (end < dataStart + count && bytes[end].toInt() != 0) end++
                        ascii(bytes, dataStart, end - dataStart).trim()
                    } else {
                        "[$count bytes]"
                    }
                }
            }
            9 -> i32(bytes, dataStart, little).toString()
            else -> ""
        }
    }

    private fun rationalValue(tag: Int, numerator: Long, denominator: Long, signed: Boolean): String {
        if (denominator == 0L) return "0"
        val value = numerator.toDouble() / denominator.toDouble()
        return when (tag) {
            0x829A -> {
                if (signed) {
                    "${fixed(value, 3)} s"
                } else if (numerator == 1L) {
                    "1/$denominator s"
                } else if (numerator > 0 && denominator % numerator == 0L) {
                    "1/${denominator / numerator} s"
                } else if (denominator == 1L) {
                    "${fixed(value, 1)} s"
                } else {
                    "${fixed(value, 3)} s"
                }
            }
            0x829D -> "f/${fixed(value, 1)}"
            0x9201, 0x9202, 0x9205 -> fixed(value, 2)
            0x9204 -> "${if (value > 0) "+" else ""}${fixed(value, 2)} EV"
            0x9206 -> "${fixed(value, 2)} m"
            0x920A, 0xA405 -> "${fixed(value, 1)} mm"
            else -> if (signed || value < 0) fixed(value, 3) else {
                if (denominator == 1L) "$numerator" else fixed(value, 3)
            }
        }
    }

    private fun orientationText(value: Int): String = when (value) {
        1 -> "1（正常）"
        2 -> "2（水平镜像）"
        3 -> "3（旋转 180°）"
        4 -> "4（垂直镜像）"
        5 -> "5（水平镜像 + 旋转 270°）"
        6 -> "6（顺时针旋转 90°）"
        7 -> "7（水平镜像 + 旋转 90°）"
        8 -> "8（旋转 270°）"
        else -> value.toString()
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
                5 -> altRef = if ((bytes[entry + 8].toInt() and 0xFF) == 0) "" else "-"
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
        if (start < 0 || start + count * 8L > bytes.size) return emptyList()
        return (0 until count).map { index ->
            val numerator = u32(bytes, start + index * 8, little)
            val denominator = u32(bytes, start + index * 8 + 4, little)
            if (denominator == 0L) 0.0 else numerator.toDouble() / denominator.toDouble()
        }
    }

    private class ByteArrayOutput {
        private var buffer = ByteArray(32)
        private var size = 0

        fun write(source: ByteArray, offset: Int, length: Int) {
            if (size + length > buffer.size) {
                buffer = buffer.copyOf(maxOf(buffer.size * 2, size + length))
            }
            source.copyInto(buffer, size, offset, offset + length)
            size += length
        }

        fun toByteArray(): ByteArray = buffer.copyOf(size)
    }

    private fun ByteArray.startsWith(vararg values: Int): Boolean =
        size >= values.size && values.indices.all { (this[it].toInt() and 0xFF) == values[it] }

    private fun ascii(bytes: ByteArray, offset: Int, length: Int): String {
        if (offset < 0 || length <= 0 || offset + length > bytes.size) return ""
        return String(bytes, offset, length, Charsets.US_ASCII)
    }

    private fun decodeUtf8(bytes: ByteArray, offset: Int, length: Int): String {
        if (offset < 0 || length <= 0 || offset + length > bytes.size) return ""
        return bytes.decodeToString(offset, offset + length, throwOnInvalidSequence = false)
    }

    private fun findNull(bytes: ByteArray, start: Int, end: Int): Int {
        val limit = minOf(end, bytes.size)
        var index = start.coerceAtLeast(0)
        while (index < limit) {
            if (bytes[index].toInt() == 0) return index
            index++
        }
        return -1
    }

    private fun u16be(bytes: ByteArray, offset: Int): Int {
        if (offset < 0 || offset + 2 > bytes.size) return 0
        return ((bytes[offset].toInt() and 0xFF) shl 8) or (bytes[offset + 1].toInt() and 0xFF)
    }

    private fun u16le(bytes: ByteArray, offset: Int): Int {
        if (offset < 0 || offset + 2 > bytes.size) return 0
        return (bytes[offset].toInt() and 0xFF) or ((bytes[offset + 1].toInt() and 0xFF) shl 8)
    }

    private fun u32be(bytes: ByteArray, offset: Int): Long {
        if (offset < 0 || offset + 4 > bytes.size) return 0
        return ((bytes[offset].toLong() and 0xFF) shl 24) or
            ((bytes[offset + 1].toLong() and 0xFF) shl 16) or
            ((bytes[offset + 2].toLong() and 0xFF) shl 8) or
            (bytes[offset + 3].toLong() and 0xFF)
    }

    private fun u32le(bytes: ByteArray, offset: Int): Long {
        if (offset < 0 || offset + 4 > bytes.size) return 0
        return (bytes[offset].toLong() and 0xFF) or
            ((bytes[offset + 1].toLong() and 0xFF) shl 8) or
            ((bytes[offset + 2].toLong() and 0xFF) shl 16) or
            ((bytes[offset + 3].toLong() and 0xFF) shl 24)
    }

    private fun i32le(bytes: ByteArray, offset: Int): Int = u32le(bytes, offset).toInt()

    private fun i32(bytes: ByteArray, offset: Int, little: Boolean): Int {
        if (offset < 0 || offset + 4 > bytes.size) return 0
        val raw = if (little) u32le(bytes, offset) else u32be(bytes, offset)
        return raw.toInt()
    }

    private fun u16(bytes: ByteArray, offset: Int, little: Boolean): Int =
        if (little) u16le(bytes, offset) else u16be(bytes, offset)

    private fun u32(bytes: ByteArray, offset: Int, little: Boolean): Long =
        if (little) u32le(bytes, offset) else u32be(bytes, offset)
}
