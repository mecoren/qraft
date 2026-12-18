package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text
import java.io.ByteArrayOutputStream

@Composable
fun VideoToGifToolScreenImpl(strings: Strings) {
    val context = LocalContext.current
    var uri by remember { mutableStateOf<Uri?>(null) }
    var name by remember { mutableStateOf("") }
    var durationMs by remember { mutableStateOf(0L) }
    var width by remember { mutableStateOf(1) }
    var fps by remember { mutableStateOf(1) }
    var seconds by remember { mutableStateOf(1) }
    var start by remember { mutableStateOf(0) }
    var preview by remember { mutableStateOf<Bitmap?>(null) }
    var gif by remember { mutableStateOf<ByteArray?>(null) }
    var frameCount by remember { mutableStateOf(0) }
    var resultFps by remember { mutableStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val saver = rememberSaveFile { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val startOptions = remember(durationMs) {
        listOf(0, 1, 2, 5, 10).filter { it == 0 || it * 1000L < durationMs }
    }
    val startIndex = start.coerceIn(0, startOptions.lastIndex)
    val invalidateGif = {
        gif = null
        frameCount = 0
        resultFps = 0
        message = null
    }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { picked ->
        if (picked != null) {
            uri = picked
            invalidateGif()
            preview = null
            start = 0
            error = null
            scope.launch {
                val info = withContext(Dispatchers.IO) {
                    runCatching {
                        val displayName = context.contentResolver.query(
                            picked,
                            arrayOf(android.provider.OpenableColumns.DISPLAY_NAME),
                            null,
                            null,
                            null,
                        )?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "video"
                        val retriever = MediaMetadataRetriever()
                        try {
                            retriever.setDataSource(context, picked)
                            val duration = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)
                                ?.toLongOrNull() ?: 0L
                            displayName to duration
                        } finally {
                            retriever.release()
                        }
                    }
                }
                info.onSuccess { (displayName, duration) ->
                    name = displayName
                    durationMs = duration
                }.onFailure { error = it.message ?: strings.t("无法读取视频", "Cannot read video") }
            }
        }
    }
    LaunchedEffect(uri, startIndex, durationMs) {
        val current = uri ?: return@LaunchedEffect
        val atMs = startOptions.getOrElse(startIndex) { 0 } * 1000L
        preview = withContext(Dispatchers.IO) {
            runCatching {
                val retriever = MediaMetadataRetriever()
                try {
                    retriever.setDataSource(context, current)
                    retriever.getFrameAtTime(atMs * 1000L, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                } finally {
                    retriever.release()
                }
            }.getOrNull()
        }
    }

    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("选择视频", "Pick video"), { picker.launch(arrayOf("video/*")) })
        }
        if (uri != null) {
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("宽度", "Width")) {
                    OptionChips(listOf("240", "320", "480"), width, onSelect = { width = it; invalidateGif() })
                }
                ConfigLine(strings.t("帧率", "FPS")) {
                    OptionChips(listOf("6", "8", "10"), fps, onSelect = { fps = it; invalidateGif() })
                }
                ConfigLine(strings.t("起始", "Start")) {
                    OptionChips(startOptions.map { "${it}s" }, startIndex, onSelect = { start = it; invalidateGif() })
                }
                ConfigLine(strings.t("时长", "Duration")) {
                    OptionChips(
                        options = listOf("1s", "2s", "3s", "5s"),
                        selectedIndex = seconds,
                        onSelect = { seconds = it; invalidateGif() },
                    )
                }
            }
            preview?.let { frame ->
                QraftCard(Modifier.fillMaxWidth()) {
                    Image(
                        bitmap = frame.asImageBitmap(),
                        contentDescription = strings.t("视频预览帧", "Video preview frame"),
                        modifier = Modifier.fillMaxWidth().height(180.dp).clip(Linear.PanelShape),
                        contentScale = ContentScale.Fit,
                    )
                    Text(
                        "${name.ifEmpty { "video" }} · ${durationMs / 1000}s",
                        fontSize = 12.sp,
                        color = Linear.Ink2,
                    )
                }
            }
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(
                    text = if (busy) strings.t("编码中…", "Encoding…") else strings.t("生成 GIF", "Generate GIF"),
                    onClick = {
                        val videoUri = uri
                        if (!busy && videoUri != null) {
                            busy = true
                            error = null
                            message = null
                            val startMs = startOptions.getOrElse(startIndex) { 0 } * 1000L
                            val targetWidth = listOf(240, 320, 480)[width]
                            val targetFps = listOf(6, 8, 10)[fps]
                            val targetSeconds = listOf(1, 2, 3, 5)[seconds]
                            scope.launch {
                                val result = withContext(Dispatchers.IO) {
                                    runCatching {
                                        encodeGif(
                                            context = context,
                                            uri = videoUri,
                                            startMs = startMs,
                                            requestedWidth = targetWidth,
                                            fps = targetFps,
                                            seconds = targetSeconds,
                                        )
                                    }
                                }
                                result.onSuccess {
                                    gif = it.first
                                    frameCount = it.second
                                    resultFps = targetFps
                                }.onFailure { error = it.message ?: strings.t("GIF 编码失败", "GIF encoding failed") }
                                busy = false
                            }
                        }
                    },
                    enabled = !busy,
                )
                SecondaryButton(
                    strings.t("导出", "Export"),
                    {
                        gif?.let { bytes ->
                            saver.save(name.substringBeforeLast('.', "video") + "-qraft.gif", "image/gif", bytes)
                        }
                    },
                    enabled = gif != null,
                )
            }
            gif?.let { bytes ->
                Spacer(Modifier.height(10.dp))
                ResultCard(
                    strings.t("GIF", "GIF"),
                    listOf(
                        strings.t("帧数", "Frames") to frameCount.toString(),
                        strings.t("体积", "Size") to String.format(java.util.Locale.US, "%.2f MB", bytes.size / 1024.0 / 1024.0),
                        strings.t("帧率", "FPS") to resultFps.toString(),
                    ),
                )
            }
            message?.let {
                Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(top = 6.dp))
            }
        } else {
            InfoCard(
                strings.t(
                    "视频在本机解码与编码，不上传。默认截取前 2 秒，可调宽度、帧率与时长。",
                    "Video is decoded and encoded locally. The first 2 seconds are used by default; width, FPS and duration are adjustable.",
                ),
            )
        }
        error?.let { ErrorCard(it) }
    }
}

private fun encodeGif(
    context: android.content.Context,
    uri: Uri,
    startMs: Long,
    requestedWidth: Int,
    fps: Int,
    seconds: Int,
): Pair<ByteArray, Int> {
    val retriever = MediaMetadataRetriever()
    try {
        retriever.setDataSource(context, uri)
        val durationMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
        val times = gifFrameTimes(startMs, durationMs, seconds, fps)
        val first = retriever.getFrameAtTime(times.first(), MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
            ?: error("无法读取视频帧")
        val width = minOf(requestedWidth, first.width)
        val height = (first.height.toFloat() * width / first.width).toInt().coerceAtLeast(2).let { it - (it % 2) }
        first.recycle()

        val pixelFrames = ArrayList<IntArray>(times.size)
        for (timeUs in times) {
            val frame = retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST) ?: continue
            val scaled = Bitmap.createScaledBitmap(frame, width, height, true)
            if (scaled !== frame) frame.recycle()
            try {
                pixelFrames.add(IntArray(width * height).also { scaled.getPixels(it, 0, width, 0, 0, width, height) })
            } finally {
                scaled.recycle()
            }
        }
        if (pixelFrames.isEmpty()) error("未提取到视频帧")
        return buildGif(width, height, pixelFrames, fps) to pixelFrames.size
    } finally {
        retriever.release()
    }
}

/** 计算 GIF 采样时间戳（微秒），自动裁剪到视频时长与请求时长内。 */
internal fun gifFrameTimes(startMs: Long, durationMs: Long, seconds: Int, fps: Int): List<Long> {
    val safeFps = fps.coerceAtLeast(1)
    val safeDuration = durationMs.coerceAtLeast(1L)
    val safeStart = startMs.coerceIn(0L, safeDuration - 1L)
    val endMs = minOf(safeDuration, safeStart + seconds.coerceAtLeast(1) * 1000L)
    val stepUs = 1_000_000L / safeFps
    val maxFrames = safeFps * seconds.coerceAtLeast(1)
    val result = ArrayList<Long>(maxFrames)
    var timeUs = safeStart * 1000L
    val endUs = endMs * 1000L
    while (timeUs < endUs && result.size < maxFrames) {
        result.add(timeUs)
        timeUs += stepUs
    }
    return result
}

/** 生成 GIF89a：全局 252 色 6×7×6 均匀调色板 + NETSCAPE 循环；提取帧后立即回收位图降低峰值内存。 */
internal fun buildGif(width: Int, height: Int, frames: List<IntArray>, fps: Int): ByteArray {
    require(frames.isNotEmpty()) { "GIF 至少需要一帧" }
    val palette = ByteArray(256 * 3)
    for (i in 0 until PALETTE_SIZE) {
        val r = i / (PALETTE_G * PALETTE_B)
        val g = (i / PALETTE_B) % PALETTE_G
        val b = i % PALETTE_B
        palette[i * 3] = (r * 255 / (PALETTE_R - 1)).toByte()
        palette[i * 3 + 1] = (g * 255 / (PALETTE_G - 1)).toByte()
        palette[i * 3 + 2] = (b * 255 / (PALETTE_B - 1)).toByte()
    }
    val out = ByteArrayOutputStream()
    out.write("GIF89a".encodeToByteArray())
    writeShort(out, width)
    writeShort(out, height)
    out.write(0xF7)
    out.write(0)
    out.write(0)
    out.write(palette)
    out.write(0x21); out.write(0xFF); out.write(0x0B)
    out.write("NETSCAPE2.0".encodeToByteArray())
    out.write(0x03); out.write(0x01); out.write(0x00); out.write(0x00); out.write(0x00)
    val delay = (100 / fps.coerceAtLeast(1)).coerceAtLeast(2)
    frames.forEach { pixels ->
        val indexed = ByteArray(width * height)
        for (i in pixels.indices) {
            val c = pixels[i]
            val r = ((c shr 16) and 0xFF) * (PALETTE_R - 1) / 255
            val g = ((c shr 8) and 0xFF) * (PALETTE_G - 1) / 255
            val b = (c and 0xFF) * (PALETTE_B - 1) / 255
            indexed[i] = ((r * PALETTE_G + g) * PALETTE_B + b).toByte()
        }
        out.write(0x21); out.write(0xF9); out.write(0x04); out.write(0x04)
        writeShort(out, delay)
        out.write(0); out.write(0)
        out.write(0x2C)
        writeShort(out, 0); writeShort(out, 0)
        writeShort(out, width); writeShort(out, height)
        out.write(0)
        out.write(8)
        val data = lzwEncode(indexed, 8)
        var offset = 0
        while (offset < data.size) {
            val chunk = minOf(255, data.size - offset)
            out.write(chunk)
            out.write(data, offset, chunk)
            offset += chunk
        }
        out.write(0)
    }
    out.write(0x3B)
    return out.toByteArray()
}

private const val PALETTE_R = 6
private const val PALETTE_G = 7
private const val PALETTE_B = 6
private const val PALETTE_SIZE = PALETTE_R * PALETTE_G * PALETTE_B

private fun writeShort(out: ByteArrayOutputStream, value: Int) {    out.write(value and 0xFF)
    out.write((value shr 8) and 0xFF)
}

private fun lzwEncode(indices: ByteArray, minCodeSize: Int): ByteArray {
    val clear = 1 shl minCodeSize
    val eoi = clear + 1
    var codeSize = minCodeSize + 1
    var nextCode = eoi + 1
    val dictionary = HashMap<Long, Int>()
    val out = ByteArrayOutputStream()
    var bitBuffer = 0
    var bitCount = 0
    fun writeCode(code: Int) {
        bitBuffer = bitBuffer or (code shl bitCount)
        bitCount += codeSize
        while (bitCount >= 8) {
            out.write(bitBuffer and 0xFF)
            bitBuffer = bitBuffer ushr 8
            bitCount -= 8
        }
    }
    writeCode(clear)
    var prefix = indices[0].toInt() and 0xFF
    for (i in 1 until indices.size) {
        val next = indices[i].toInt() and 0xFF
        val key = (prefix.toLong() shl 8) or next.toLong()
        val existing = dictionary[key]
        if (existing != null) {
            prefix = existing
        } else {
            writeCode(prefix)
            if (nextCode < 4096) {
                dictionary[key] = nextCode++
                if (nextCode == (1 shl codeSize) && codeSize < 12) codeSize++
            } else {
                writeCode(clear)
                dictionary.clear()
                codeSize = minCodeSize + 1
                nextCode = eoi + 1
            }
            prefix = next
        }
    }
    writeCode(prefix)
    writeCode(eoi)
    if (bitCount > 0) out.write(bitBuffer and 0xFF)
    return out.toByteArray()
}
