package cn.wait.qraft.mobile.ui.tools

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
import top.yukonga.miuix.kmp.theme.MiuixTheme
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
    var preview by remember { mutableStateOf<Bitmap?>(null) }
    var gif by remember { mutableStateOf<ByteArray?>(null) }
    var frameCount by remember { mutableStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val saver = rememberSaveFile()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { picked ->
        if (picked != null) {
            uri = picked
            gif = null
            preview = null
            runCatching {
                context.contentResolver.query(picked, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                    if (it.moveToFirst()) name = it.getString(0)
                }
                val retriever = MediaMetadataRetriever()
                try {
                    retriever.setDataSource(context, picked)
                    durationMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
                    preview = retriever.getFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                } finally {
                    retriever.release()
                }
            }.onFailure { error = it.message }
        }
    }

    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("选择视频", "Pick video"), { picker.launch(arrayOf("video/*")) })
        }
        if (uri != null) {
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("宽度", "Width")) {
                    OptionChips(listOf("240", "320", "480"), width, onSelect = { width = it })
                }
                ConfigLine(strings.t("帧率", "FPS")) {
                    OptionChips(listOf("6", "8", "10"), fps, onSelect = { fps = it })
                }
                ConfigLine(strings.t("时长", "Duration")) {
                    OptionChips(
                        options = listOf("1s", "2s", "3s", "5s"),
                        selectedIndex = seconds,
                        onSelect = { seconds = it },
                    )
                }
            }
            preview?.let { frame ->
                QraftCard(Modifier.fillMaxWidth()) {
                    Image(
                        bitmap = frame.asImageBitmap(),
                        contentDescription = null,
                        modifier = Modifier.fillMaxWidth().height(180.dp).clip(RoundedCornerShape(12.dp)),
                        contentScale = ContentScale.Fit,
                    )
                    Text(
                        "${name.ifEmpty { "video" }} · ${durationMs / 1000}s",
                        fontSize = 11.sp,
                        color = MiuixTheme.colorScheme.onBackgroundVariant,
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
                            scope.launch {
                            val result = withContext(Dispatchers.IO) {
                                runCatching {
                                    encodeGif(
                                        context = context,
                                        uri = videoUri,
                                        requestedWidth = listOf(240, 320, 480)[width],
                                        fps = listOf(6, 8, 10)[fps],
                                        seconds = listOf(1, 2, 3, 5)[seconds].coerceAtMost((durationMs / 1000).toInt().coerceAtLeast(1)),
                                    )
                                }
                            }
                            result.onSuccess {
                                gif = it.first
                                frameCount = it.second
                            }.onFailure { error = it.message }
                            busy = false
                            }
                        }
                    },
                    enabled = !busy,
                )
                PrimaryButton(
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
                        strings.t("体积", "Size") to "%.2f MB".format(bytes.size / 1024.0 / 1024.0),
                        strings.t("帧率", "FPS") to listOf(6, 8, 10)[fps].toString(),
                    ),
                )
            }
        } else {
            InfoCard(
                strings.t(
                    "视频在本机解码与编码，不上传。默认截取前 5 秒，可调宽度、帧率与时长。",
                    "Video is decoded and encoded locally. The first 5 seconds are used by default; width, FPS and duration are adjustable.",
                ),
            )
        }
        error?.let { ErrorCard(it) }
    }
}

private fun encodeGif(
    context: android.content.Context,
    uri: Uri,
    requestedWidth: Int,
    fps: Int,
    seconds: Int,
): Pair<ByteArray, Int> {
    val retriever = MediaMetadataRetriever()
    try {
        retriever.setDataSource(context, uri)
        val durationMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
        val endMs = minOf(durationMs, seconds * 1000L)
        if (endMs <= 0) error("视频时长无效")
        val first = retriever.getFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
            ?: error("无法读取视频帧")
        val width = minOf(requestedWidth, first.width)
        val height = (first.height.toFloat() * width / first.width).toInt().coerceAtLeast(2).let { it - (it % 2) }
        val frameDurationUs = 1_000_000L / fps
        val frames = mutableListOf<Bitmap>()
        var timeUs = 0L
        while (timeUs < endMs * 1000L && frames.size < fps * seconds) {
            val frame = retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST)
            if (frame != null) {
                frames.add(
                    Bitmap.createScaledBitmap(
                        frame,
                        width,
                        height,
                        true,
                    ),
                )
            }
            timeUs += frameDurationUs
        }
        if (frames.isEmpty()) error("未提取到视频帧")
        val palette = ByteArray(256 * 3)
        for (i in 0 until 256) {
            val r = ((i shr 5) and 0x07) * 255 / 7
            val g = ((i shr 2) and 0x07) * 255 / 7
            val b = (i and 0x03) * 255 / 3
            palette[i * 3] = r.toByte()
            palette[i * 3 + 1] = g.toByte()
            palette[i * 3 + 2] = b.toByte()
        }
        val out = ByteArrayOutputStream()
        out.write("GIF89a".encodeToByteArray())
        writeShort(out, width)
        writeShort(out, height)
        out.write(0xF7) // global color table, 256 colors, 8-bit
        out.write(0)
        out.write(0)
        out.write(palette)
        // NETSCAPE loop forever
        out.write(0x21); out.write(0xFF); out.write(0x0B)
        out.write("NETSCAPE2.0".encodeToByteArray())
        out.write(0x03); out.write(0x01); out.write(0x00); out.write(0x00); out.write(0x00)
        val delay = (100 / fps).coerceAtLeast(2)
        frames.forEach { bitmap ->
            val pixels = IntArray(width * height)
            bitmap.getPixels(pixels, 0, width, 0, 0, width, height)
            val indexed = ByteArray(width * height)
            for (i in pixels.indices) {
                val c = pixels[i]
                val r = (c shr 16) and 0xFF
                val g = (c shr 8) and 0xFF
                val b = c and 0xFF
                val ri = (r * 7 / 255) shl 5
                val gi = (g * 7 / 255) shl 2
                val bi = b * 3 / 255
                indexed[i] = (ri or gi or bi).toByte()
            }
            // Graphic control extension
            out.write(0x21); out.write(0xF9); out.write(0x04); out.write(0x04)
            writeShort(out, delay)
            out.write(0); out.write(0)
            // Image descriptor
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
        return out.toByteArray() to frames.size
    } finally {
        retriever.release()
    }
}

private fun writeShort(out: ByteArrayOutputStream, value: Int) {
    out.write(value and 0xFF)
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
