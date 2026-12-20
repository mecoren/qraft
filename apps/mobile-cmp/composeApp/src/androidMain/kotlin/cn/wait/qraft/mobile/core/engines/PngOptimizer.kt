package cn.wait.qraft.mobile.core.engines

import java.io.ByteArrayOutputStream
import java.util.zip.CRC32
import java.util.zip.Deflater

/**
 * 纯 JVM PNG 无损重编码器：逐行尝试 5 种 PNG 滤波器取启发式最优，Deflate level 9 压缩。
 *
 * 不依赖 Android Bitmap.compress 的默认策略，输出标准 PNG（不透明图用 RGB，带透明用 RGBA），
 * 会丢弃原始附加 chunk（iTXt/tEXt 等）以换取更小体积。
 */
object PngOptimizer {
    private val signature = byteArrayOf(
        0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,
    )

    fun encode(width: Int, height: Int, argb: IntArray, level: Int = 9): ByteArray {
        require(width > 0 && height > 0) { "图片尺寸无效" }
        require(argb.size >= width * height) { "像素数量不足" }

        var opaque = true
        for (index in 0 until width * height) {
            if ((argb[index] ushr 24) != 0xFF) {
                opaque = false
                break
            }
        }
        val bpp = if (opaque) 3 else 4
        val rowBytes = width * bpp
        val filtered = ByteArrayOutputStream(height * (rowBytes + 1) + 16)
        val current = ByteArray(rowBytes)
        val previous = ByteArray(rowBytes)
        val candidate = ByteArray(rowBytes)
        val best = ByteArray(rowBytes)

        for (y in 0 until height) {
            var pixelIndex = y * width
            var offset = 0
            for (x in 0 until width) {
                val color = argb[pixelIndex++]
                current[offset++] = (color shr 16).toByte()
                current[offset++] = (color shr 8).toByte()
                current[offset++] = color.toByte()
                if (!opaque) current[offset++] = (color ushr 24).toByte()
            }

            var bestFilter = 0
            var bestScore = Long.MAX_VALUE
            for (filter in 0..4) {
                var score = 0L
                for (i in 0 until rowBytes) {
                    val left = if (i >= bpp) current[i - bpp].toInt() and 0xFF else 0
                    val up = if (y > 0) previous[i].toInt() and 0xFF else 0
                    val upLeft = if (y > 0 && i >= bpp) previous[i - bpp].toInt() and 0xFF else 0
                    val predictor = when (filter) {
                        0 -> 0
                        1 -> left
                        2 -> up
                        3 -> (left + up) ushr 1
                        else -> paeth(left, up, upLeft)
                    }
                    val value = ((current[i].toInt() and 0xFF) - predictor) and 0xFF
                    candidate[i] = value.toByte()
                    score += if (value < 128) value else 256 - value
                }
                if (score < bestScore) {
                    bestScore = score
                    bestFilter = filter
                    candidate.copyInto(best)
                }
            }
            filtered.write(bestFilter)
            filtered.write(best)

            current.copyInto(previous)
        }

        val idat = deflate(filtered.toByteArray(), level)
        val ihdr = ByteArray(13)
        writeIntBe(ihdr, 0, width)
        writeIntBe(ihdr, 4, height)
        ihdr[8] = 8
        ihdr[9] = if (opaque) 2 else 6
        ihdr[10] = 0
        ihdr[11] = 0
        ihdr[12] = 0

        val out = ByteArrayOutputStream(idat.size + 64)
        out.write(signature)
        writeChunk(out, "IHDR", ihdr)
        writeChunk(out, "IDAT", idat)
        writeChunk(out, "IEND", ByteArray(0))
        return out.toByteArray()
    }

    /** OxiPNG 风格无损优化档位（1/2/4/6）映射到 Deflate 压缩级别。 */
    fun deflateLevelForLossless(level: Int): Int = when (level) {
        1 -> 3
        2 -> 6
        4 -> 8
        6 -> 9
        else -> level.coerceIn(1, 9)
    }

    /**
     * 均匀调色板量化；[profile] 0 = 3-3-2（256 色），1 = 2-2-2（64 色）。
     * [dither] 为 true 时使用 Floyd–Steinberg 误差扩散，保留透明通道。输入/输出均为 ARGB_8888 像素数组。
     */
    fun quantize(argb: IntArray, width: Int, height: Int, dither: Boolean = false, profile: Int = 0): IntArray {
        require(width > 0 && height > 0) { "图片尺寸无效" }
        require(argb.size >= width * height) { "像素数量不足" }
        require(profile == 0 || profile == 1) { "不支持的调色板档位：$profile" }
        val rBits = if (profile == 1) 2 else 3
        val gBits = if (profile == 1) 2 else 3
        val out = IntArray(width * height)
        if (!dither) {
            for (i in 0 until width * height) {
                val c = argb[i]
                val r = quantizeBits((c shr 16) and 0xFF, rBits)
                val g = quantizeBits((c shr 8) and 0xFF, gBits)
                val b = quantizeBits(c and 0xFF, 2)
                out[i] = (c and -0x1000000) or (r shl 16) or (g shl 8) or b
            }
            return out
        }
        var curR = FloatArray(width + 2)
        var curG = FloatArray(width + 2)
        var curB = FloatArray(width + 2)
        var nextR = FloatArray(width + 2)
        var nextG = FloatArray(width + 2)
        var nextB = FloatArray(width + 2)
        for (y in 0 until height) {
            for (x in 0 until width) {
                val c = argb[y * width + x]
                val r = ((c shr 16) and 0xFF) + curR[x + 1]
                val g = ((c shr 8) and 0xFF) + curG[x + 1]
                val b = (c and 0xFF) + curB[x + 1]
                val qr = quantizeBitsFloat(r, rBits)
                val qg = quantizeBitsFloat(g, gBits)
                val qb = quantizeBitsFloat(b, 2)
                out[y * width + x] = (c and -0x1000000) or (qr shl 16) or (qg shl 8) or qb
                val er = r - qr
                val eg = g - qg
                val eb = b - qb
                curR[x + 2] += er * 7f / 16f
                curG[x + 2] += eg * 7f / 16f
                curB[x + 2] += eb * 7f / 16f
                nextR[x] += er * 3f / 16f
                nextG[x] += eg * 3f / 16f
                nextB[x] += eb * 3f / 16f
                nextR[x + 1] += er * 5f / 16f
                nextG[x + 1] += eg * 5f / 16f
                nextB[x + 1] += eb * 5f / 16f
                nextR[x + 2] += er * 1f / 16f
                nextG[x + 2] += eg * 1f / 16f
                nextB[x + 2] += eb * 1f / 16f
            }
            val tr = curR
            curR = nextR
            nextR = tr
            nextR.fill(0f)
            val tg = curG
            curG = nextG
            nextG = tg
            nextG.fill(0f)
            val tb = curB
            curB = nextB
            nextB = tb
            nextB.fill(0f)
        }
        return out
    }

    private fun quantizeBits(value: Int, bits: Int): Int {
        val mask = (0xFF shl (8 - bits)) and 0xFF
        val top = value and mask
        var out = 0
        var shift = 0
        while (shift < 8) {
            out = out or (top ushr shift)
            shift += bits
        }
        return out and 0xFF
    }

    private fun quantizeBitsFloat(value: Float, bits: Int): Int =
        quantizeBits(kotlin.math.round(value).toInt().coerceIn(0, 255), bits)

    private fun deflate(data: ByteArray, level: Int): ByteArray {
        val deflater = Deflater(level.coerceIn(1, 9))
        try {
            deflater.setInput(data)
            deflater.finish()
            val out = ByteArrayOutputStream(data.size / 2)
            val buffer = ByteArray(64 * 1024)
            while (!deflater.finished()) {
                val count = deflater.deflate(buffer)
                if (count <= 0) break
                out.write(buffer, 0, count)
            }
            return out.toByteArray()
        } finally {
            deflater.end()
        }
    }

    private fun writeChunk(out: ByteArrayOutputStream, type: String, data: ByteArray) {
        writeIntBe(out, data.size)
        val typeBytes = type.toByteArray(Charsets.US_ASCII)
        out.write(typeBytes)
        out.write(data)
        val crc = CRC32()
        crc.update(typeBytes)
        crc.update(data)
        writeIntBe(out, crc.value.toInt())
    }

    private fun writeIntBe(out: ByteArrayOutputStream, value: Int) {
        out.write((value ushr 24) and 0xFF)
        out.write((value ushr 16) and 0xFF)
        out.write((value ushr 8) and 0xFF)
        out.write(value and 0xFF)
    }

    private fun writeIntBe(target: ByteArray, offset: Int, value: Int) {
        target[offset] = (value ushr 24).toByte()
        target[offset + 1] = (value ushr 16).toByte()
        target[offset + 2] = (value ushr 8).toByte()
        target[offset + 3] = value.toByte()
    }

    private fun paeth(left: Int, up: Int, upLeft: Int): Int {
        val p = left + up - upLeft
        val pa = kotlin.math.abs(p - left)
        val pb = kotlin.math.abs(p - up)
        val pc = kotlin.math.abs(p - upLeft)
        return when {
            pa <= pb && pa <= pc -> left
            pb <= pc -> up
            else -> upLeft
        }
    }
}
