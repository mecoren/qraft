package cn.wait.qraft.mobile.core.engines

import java.io.ByteArrayOutputStream
import java.util.zip.CRC32
import java.util.zip.Deflater
import kotlin.math.roundToInt

/** 自适应调色板量化结果：调色板为 ARGB，索引每像素一字节。 */
data class QuantizedImage(
    val width: Int,
    val height: Int,
    val palette: IntArray,
    val indices: ByteArray,
)

/**
 * pngquant 思路的 Indexed PNG 引擎：5-bit 颜色直方图 + 加权中位切分生成 2–256 色调色板，
 * 4-bit RGBA 最近色缓存映射，支持 Floyd–Steinberg 误差扩散；输出 color type 3 PNG
 * （PLTE + 可选 tRNS），与桌面端调色板量化档位对齐。
 */
object PngIndexedEncoder {
    private val signature = byteArrayOf(
        0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,
    )

    private data class ColorBin(
        val count: Int,
        val r: Int,
        val g: Int,
        val b: Int,
        val a: Int,
    )

    private class ColorBox(val items: MutableList<ColorBin>) {
        var rRange = 0
        var gRange = 0
        var bRange = 0
        var aRange = 0
        var population = 0L

        init {
            recompute()
        }

        fun recompute() {
            var minR = 255
            var maxR = 0
            var minG = 255
            var maxG = 0
            var minB = 255
            var maxB = 0
            var minA = 255
            var maxA = 0
            var total = 0L
            for (bin in items) {
                if (bin.r < minR) minR = bin.r
                if (bin.r > maxR) maxR = bin.r
                if (bin.g < minG) minG = bin.g
                if (bin.g > maxG) maxG = bin.g
                if (bin.b < minB) minB = bin.b
                if (bin.b > maxB) maxB = bin.b
                if (bin.a < minA) minA = bin.a
                if (bin.a > maxA) maxA = bin.a
                total += bin.count
            }
            rRange = maxR - minR
            gRange = maxG - minG
            bRange = maxB - minB
            aRange = maxA - minA
            population = total
        }

        fun score(): Long = maxOf(rRange * 2, gRange * 2, bRange * 2, aRange).toLong() * 65536L + population

        fun splitChannel(): Int {
            val ranges = intArrayOf(aRange, bRange, gRange, rRange)
            var best = 0
            for (i in 1..3) if (ranges[i] > ranges[best]) best = i
            return best
        }

        fun channel(bin: ColorBin, channel: Int): Int = when (channel) {
            0 -> bin.a
            1 -> bin.b
            2 -> bin.g
            else -> bin.r
        }
    }

    fun quantize(
        argb: IntArray,
        width: Int,
        height: Int,
        maxColors: Int = 256,
        dither: Boolean = false,
    ): QuantizedImage {
        require(width > 0 && height > 0) { "图片尺寸无效" }
        require(argb.size >= width * height) { "像素数量不足" }
        require(maxColors in 2..256) { "调色板颜色数需在 2–256 之间" }

        val counts = IntArray(32768)
        val rSum = LongArray(32768)
        val gSum = LongArray(32768)
        val bSum = LongArray(32768)
        val aSum = LongArray(32768)
        for (i in 0 until width * height) {
            val c = argb[i]
            val r = (c shr 16) and 0xFF
            val g = (c shr 8) and 0xFF
            val b = c and 0xFF
            val a = (c ushr 24) and 0xFF
            val key = ((r shr 3) shl 10) or ((g shr 3) shl 5) or (b shr 3)
            counts[key]++
            rSum[key] += r.toLong()
            gSum[key] += g.toLong()
            bSum[key] += b.toLong()
            aSum[key] += a.toLong()
        }

        val bins = ArrayList<ColorBin>()
        for (key in 0 until 32768) {
            val n = counts[key]
            if (n > 0) {
                bins.add(
                    ColorBin(
                        count = n,
                        r = (rSum[key] / n).toInt(),
                        g = (gSum[key] / n).toInt(),
                        b = (bSum[key] / n).toInt(),
                        a = (aSum[key] / n).toInt(),
                    ),
                )
            }
        }

        val palette = medianCut(bins, maxColors)
        val indices = ByteArray(width * height)
        val cache = IntArray(65536) { -1 }

        if (!dither) {
            for (i in 0 until width * height) {
                val c = argb[i]
                val idx = nearestIndex(
                    (c shr 16) and 0xFF,
                    (c shr 8) and 0xFF,
                    c and 0xFF,
                    (c ushr 24) and 0xFF,
                    palette,
                    cache,
                )
                indices[i] = idx.toByte()
            }
            return QuantizedImage(width, height, palette, indices)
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
                val a = (c ushr 24) and 0xFF
                val rf = ((c shr 16) and 0xFF) + curR[x + 1]
                val gf = ((c shr 8) and 0xFF) + curG[x + 1]
                val bf = (c and 0xFF) + curB[x + 1]
                val r = rf.roundToInt().coerceIn(0, 255)
                val g = gf.roundToInt().coerceIn(0, 255)
                val b = bf.roundToInt().coerceIn(0, 255)
                val idx = nearestIndex(r, g, b, a, palette, cache)
                indices[y * width + x] = idx.toByte()
                val chosen = palette[idx]
                val er = rf - ((chosen shr 16) and 0xFF)
                val eg = gf - ((chosen shr 8) and 0xFF)
                val eb = bf - (chosen and 0xFF)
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
        return QuantizedImage(width, height, palette, indices)
    }

    fun encode(image: QuantizedImage, deflateLevel: Int = 9): ByteArray {
        val width = image.width
        val height = image.height
        require(width > 0 && height > 0) { "图片尺寸无效" }
        require(image.palette.isNotEmpty() && image.palette.size <= 256) { "调色板数量无效" }
        require(image.indices.size >= width * height) { "索引数量不足" }

        val raw = ByteArray(height * (width + 1))
        val current = ByteArray(width)
        val previous = ByteArray(width)
        val candidate = ByteArray(width)
        val best = ByteArray(width)
        for (y in 0 until height) {
            for (x in 0 until width) current[x] = image.indices[y * width + x]
            var bestFilter = 0
            var bestScore = Long.MAX_VALUE
            for (filter in 0..4) {
                var score = 0L
                for (i in 0 until width) {
                    val left = if (i >= 1) current[i - 1].toInt() and 0xFF else 0
                    val up = if (y > 0) previous[i].toInt() and 0xFF else 0
                    val upLeft = if (y > 0 && i >= 1) previous[i - 1].toInt() and 0xFF else 0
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
            raw[y * (width + 1)] = bestFilter.toByte()
            best.copyInto(raw, y * (width + 1) + 1)
            current.copyInto(previous)
        }
        val idat = deflate(raw, deflateLevel)

        val plte = ByteArray(image.palette.size * 3)
        val alphas = ByteArray(image.palette.size)
        var lastAlpha = -1
        image.palette.forEachIndexed { index, color ->
            plte[index * 3] = (color shr 16).toByte()
            plte[index * 3 + 1] = (color shr 8).toByte()
            plte[index * 3 + 2] = color.toByte()
            val alpha = (color ushr 24) and 0xFF
            alphas[index] = alpha.toByte()
            if (alpha != 255) lastAlpha = index
        }

        val ihdr = ByteArray(13)
        writeIntBe(ihdr, 0, width)
        writeIntBe(ihdr, 4, height)
        ihdr[8] = 8
        ihdr[9] = 3
        ihdr[10] = 0
        ihdr[11] = 0
        ihdr[12] = 0

        val out = ByteArrayOutputStream(idat.size + plte.size + 96)
        out.write(signature)
        writeChunk(out, "IHDR", ihdr)
        writeChunk(out, "PLTE", plte)
        if (lastAlpha >= 0) writeChunk(out, "tRNS", alphas.copyOf(lastAlpha + 1))
        writeChunk(out, "IDAT", idat)
        writeChunk(out, "IEND", ByteArray(0))
        return out.toByteArray()
    }

    private fun medianCut(bins: List<ColorBin>, maxColors: Int): IntArray {
        if (bins.isEmpty()) return intArrayOf(0xFF000000.toInt())
        val boxes = mutableListOf(ColorBox(bins.toMutableList()))
        while (boxes.size < maxColors) {
            val target = boxes.filter { it.items.size > 1 }.maxByOrNull { it.score() } ?: break
            val channel = target.splitChannel()
            val sorted = target.items.sortedBy { target.channel(it, channel) }
            val half = (target.population / 2).coerceAtLeast(1)
            var acc = 0L
            var split = 1
            for (i in 0 until sorted.size - 1) {
                acc += sorted[i].count
                if (acc >= half) {
                    split = i + 1
                    break
                }
            }
            split = split.coerceIn(1, sorted.size - 1)
            val left = sorted.subList(0, split).toMutableList()
            val right = sorted.subList(split, sorted.size).toMutableList()
            boxes.remove(target)
            boxes.add(ColorBox(left))
            boxes.add(ColorBox(right))
        }
        return IntArray(boxes.size) { index ->
            val box = boxes[index]
            var n = 0L
            var r = 0L
            var g = 0L
            var b = 0L
            var a = 0L
            for (bin in box.items) {
                n += bin.count
                r += bin.r.toLong() * bin.count
                g += bin.g.toLong() * bin.count
                b += bin.b.toLong() * bin.count
                a += bin.a.toLong() * bin.count
            }
            val rr = (r / n).toInt().coerceIn(0, 255)
            val gg = (g / n).toInt().coerceIn(0, 255)
            val bb = (b / n).toInt().coerceIn(0, 255)
            val aa = (a / n).toInt().coerceIn(0, 255)
            (aa shl 24) or (rr shl 16) or (gg shl 8) or bb
        }
    }

    private fun nearestIndex(
        r: Int,
        g: Int,
        b: Int,
        a: Int,
        palette: IntArray,
        cache: IntArray,
    ): Int {
        val key = ((r shr 4) shl 12) or ((g shr 4) shl 8) or ((b shr 4) shl 4) or (a shr 4)
        val cached = cache[key]
        if (cached >= 0) return cached
        var best = 0
        var bestDistance = Long.MAX_VALUE
        for (i in palette.indices) {
            val color = palette[i]
            val dr = r - ((color shr 16) and 0xFF)
            val dg = g - ((color shr 8) and 0xFF)
            val db = b - (color and 0xFF)
            val da = a - ((color ushr 24) and 0xFF)
            val distance = dr.toLong() * dr + dg.toLong() * dg + db.toLong() * db + da.toLong() * da * 3
            if (distance < bestDistance) {
                bestDistance = distance
                best = i
            }
        }
        cache[key] = best
        return best
    }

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
