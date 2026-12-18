package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.engines.ImageMetadataEngine
import cn.wait.qraft.mobile.core.engines.PngOptimizer
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text
import java.io.ByteArrayOutputStream

private fun decodeSampled(bytes: ByteArray, maxDimension: Int = 1600): Bitmap {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    var sample = 1
    while (bounds.outWidth / sample > maxDimension || bounds.outHeight / sample > maxDimension) sample *= 2
    return BitmapFactory.decodeByteArray(
        bytes, 0, bytes.size,
        BitmapFactory.Options().apply { inSampleSize = sample },
    ) ?: error("无法解码图片")
}

private fun Bitmap.toBytes(format: Bitmap.CompressFormat, quality: Int = 100): ByteArray {
    val out = ByteArrayOutputStream()
    check(compress(format, quality, out)) { "图片编码失败" }
    return out.toByteArray()
}

private fun formatBytes(size: Int): String = when {
    size >= 1024 * 1024 -> "%.2f MB".format(size / 1024.0 / 1024.0)
    size >= 1024 -> "%.1f KB".format(size / 1024.0)
    else -> "$size B"
}

@Composable
fun ImageConverterToolScreenImpl(strings: Strings) {
    var picked by remember { mutableStateOf<PickedFile?>(null) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var format by remember { mutableStateOf(0) }
    var quality by remember { mutableStateOf(2) }
    var output by remember { mutableStateOf<ByteArray?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val open = rememberOpenFile(onError = { error = it.message }) { file ->
        if (file != null) {
            runCatching { decodeSampled(file.bytes) }
                .onSuccess { bitmap = it; picked = file; output = null; error = null }
                .onFailure { error = it.message }
        }
    }
    val saver = rememberSaveFile()
    val formats = listOf("PNG", "JPEG", "WebP")
    val mimes = listOf("image/png", "image/jpeg", "image/webp")
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("选择图片", "Pick image"), { open() })
        }
        if (bitmap == null) {
            Spacer(Modifier.height(10.dp))
            InfoCard(strings.t("图片只在本机解码与编码，不上传。支持 PNG / JPEG / WebP。", "Images are decoded and encoded locally. PNG / JPEG / WebP are supported."))
        }
        bitmap?.let { image ->
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Image(
                    bitmap = image.asImageBitmap(),
                    contentDescription = null,
                    modifier = Modifier.fillMaxWidth().height(220.dp).clip(Linear.PanelShape),
                    contentScale = ContentScale.Fit,
                )
                Text(
                    "${picked?.name ?: ""} · ${image.width}×${image.height} · ${formatBytes(picked?.bytes?.size ?: 0)}",
                    fontSize = 12.sp,
                    color = Linear.Ink2,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("格式", "Format")) {
                    OptionChips(formats, format, onSelect = { format = it; output = null })
                }
                if (format == 1) {
                    ConfigLine(strings.t("质量", "Quality")) {
                        OptionChips(listOf("70", "85", "95"), quality, onSelect = { quality = it; output = null })
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(strings.t("转换", "Convert"), {
                    runCatching {
                        val fmt = when (format) {
                            0 -> Bitmap.CompressFormat.PNG
                            1 -> Bitmap.CompressFormat.JPEG
                            else -> Bitmap.CompressFormat.WEBP
                        }
                        val q = if (format == 1) listOf(70, 85, 95)[quality] else 100
                        image.toBytes(fmt, q)
                    }.onSuccess { output = it; error = null }
                        .onFailure { error = it.message }
                })
                SecondaryButton(
                    strings.t("导出", "Export"),
                    {
                        output?.let { bytes ->
                            val name = (picked?.name ?: "image").substringBeforeLast('.') + "." +
                                formats[format].lowercase()
                            saver.save(name, mimes[format], bytes)
                        }
                    },
                    enabled = output != null,
                )
            }
            output?.let { bytes ->
                Spacer(Modifier.height(12.dp))
                ResultCard(
                    strings.t("转换结果", "Result"),
                    listOf(
                        strings.t("格式", "Format") to formats[format],
                        strings.t("体积", "Size") to formatBytes(bytes.size),
                        strings.t("尺寸", "Dimensions") to "${image.width}×${image.height}",
                    ),
                )
            }
        }
        error?.let { ErrorCard(it) }
    }
}

@Composable
fun PngCompressorToolScreenImpl(strings: Strings) {
    var picked by remember { mutableStateOf<PickedFile?>(null) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var lossy by remember { mutableStateOf(false) }
    var output by remember { mutableStateOf<ByteArray?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val open = rememberOpenFile(onError = { error = it.message }) { file ->
        if (file != null) {
            runCatching { decodeSampled(file.bytes) }
                .onSuccess { bitmap = it; picked = file; output = null; error = null }
                .onFailure { error = it.message }
        }
    }
    val saver = rememberSaveFile()
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("选择 PNG", "Pick PNG"), { open() })
        }
        if (bitmap == null) {
            Spacer(Modifier.height(10.dp))
            InfoCard(
                strings.t(
                    "自适应滤波 + Deflate 9 无损重编码，或 3-3-2 调色板量化；展示压缩前后体积。",
                    "Adaptive-filter + Deflate 9 lossless re-encode, or 3-3-2 palette quantization with before/after sizes.",
                ),
            )
        }
        bitmap?.let { image ->
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Image(
                    bitmap = image.asImageBitmap(),
                    contentDescription = null,
                    modifier = Modifier.fillMaxWidth().height(200.dp).clip(Linear.PanelShape),
                    contentScale = ContentScale.Fit,
                )
            }
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("模式", "Mode")) {
                    OptionChips(
                        listOf(strings.t("无损重编码", "Lossless"), strings.t("调色板量化", "Quantize")),
                        if (lossy) 1 else 0,
                        onSelect = { lossy = it == 1; output = null },
                    )
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(
                    text = if (busy) strings.t("压缩中…", "Compressing…") else strings.t("压缩", "Compress"),
                    onClick = {
                        if (busy) return@PrimaryButton
                        busy = true
                        scope.launch {
                            val result = withContext(Dispatchers.Default) {
                                runCatching {
                                    val target = if (lossy) quantize(image) else image
                                    try {
                                        val pixels = IntArray(target.width * target.height)
                                        target.getPixels(pixels, 0, target.width, 0, 0, target.width, target.height)
                                        PngOptimizer.encode(target.width, target.height, pixels)
                                    } finally {
                                        if (target !== image) target.recycle()
                                    }
                                }
                            }
                            result.onSuccess { output = it; error = null }
                                .onFailure { error = it.message }
                            busy = false
                        }
                    },
                    enabled = !busy,
                )
                SecondaryButton(strings.t("导出", "Export"), {
                    output?.let { bytes ->
                        saver.save((picked?.name ?: "image").substringBeforeLast('.') + "-qraft.png", "image/png", bytes)
                    }
                }, enabled = output != null)
            }
            val original = picked?.bytes?.size ?: 0
            val compressed = output?.size
            if (compressed != null) {
                Spacer(Modifier.height(12.dp))
                val saved = if (original > 0) (100.0 * (original - compressed) / original) else 0.0
                ResultCard(
                    strings.t("压缩结果", "Result"),
                    listOf(
                        strings.t("原始", "Original") to formatBytes(original),
                        strings.t("压缩后", "Compressed") to formatBytes(compressed),
                        strings.t("节省", "Saved") to "%.1f%%".format(saved),
                        strings.t("模式", "Mode") to if (lossy) strings.t("有损量化", "Lossy quantize") else strings.t("无损", "Lossless"),
                    ),
                )
            }
        }
        error?.let { ErrorCard(it) }
    }
}

/** 3-3-2 位均匀调色板量化，接近 pngquant 的观感但实现极简。 */
private fun quantize(source: Bitmap): Bitmap {
    val width = source.width
    val height = source.height
    val pixels = IntArray(width * height)
    source.getPixels(pixels, 0, width, 0, 0, width, height)
    for (i in pixels.indices) {
        val c = pixels[i]
        val a = c and -0x1000000
        val r = (c shr 16) and 0xFF
        val g = (c shr 8) and 0xFF
        val b = c and 0xFF
        val qr = (r and 0xE0) or ((r and 0xE0) shr 3) or ((r and 0xE0) shr 6)
        val qg = (g and 0xE0) or ((g and 0xE0) shr 3) or ((g and 0xE0) shr 6)
        val qb = (b and 0xC0) or ((b and 0xC0) shr 2) or ((b and 0xC0) shr 4) or ((b and 0xC0) shr 6)
        pixels[i] = a or (qr.coerceAtMost(255) shl 16) or (qg.coerceAtMost(255) shl 8) or qb.coerceAtMost(255)
    }
    return Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888)
}

@Composable
fun ImageMetadataToolScreenImpl(strings: Strings) {
    var metadata by remember { mutableStateOf<cn.wait.qraft.mobile.core.engines.ImageMetadata?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val open = rememberOpenFile(onError = { error = it.message }) { file ->
        if (file != null) {
            runCatching { ImageMetadataEngine.inspect(file.bytes) }
                .onSuccess { metadata = it; error = null }
                .onFailure { error = it.message }
        }
    }
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("选择图片", "Pick image"), { open() })
        }
        if (metadata == null) {
            Spacer(Modifier.height(10.dp))
            InfoCard(strings.t("解析 PNG chunk、JPEG EXIF、GIF / WebP / BMP 头，全部本地完成。", "Parses PNG chunks, JPEG EXIF, GIF / WebP / BMP headers locally."))
        }
        metadata?.let { meta ->
            Spacer(Modifier.height(12.dp))
            ResultCard(
                strings.t("容器信息", "Container"),
                listOf(
                    strings.t("格式", "Format") to meta.format,
                    strings.t("尺寸", "Dimensions") to "${meta.width}×${meta.height}",
                    strings.t("文件大小", "File size") to formatBytes(meta.fileSize),
                    "MIME" to meta.mime,
                ) + meta.details,
            )
        }
        error?.let { ErrorCard(it) }
    }
}

@Composable
fun ColorBlindnessToolScreenImpl(strings: Strings) {
    var picked by remember { mutableStateOf<PickedFile?>(null) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var mode by remember { mutableStateOf(0) }
    var simulated by remember { mutableStateOf<Bitmap?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val open = rememberOpenFile(onError = { error = it.message }) { file ->
        if (file != null) {
            runCatching { decodeSampled(file.bytes) }
                .onSuccess { bitmap = it; picked = file; simulated = null; error = null }
                .onFailure { error = it.message }
        }
    }
    val saver = rememberSaveFile()
    val modes = listOf(
        strings.t("红色盲", "Protanopia"),
        strings.t("绿色盲", "Deuteranopia"),
        strings.t("蓝黄色盲", "Tritanopia"),
        strings.t("全色盲", "Achromatopsia"),
    )
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("选择图片", "Pick image"), { open() })
        }
        bitmap?.let { image ->
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("类型", "Type")) {
                    OptionChips(modes, mode, onSelect = { mode = it; simulated = null })
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(strings.t("模拟", "Simulate"), {
                    simulated = runCatching { applyColorBlindness(image, mode) }.getOrElse { error = it.message; null }
                })
                SecondaryButton(strings.t("导出", "Export"), {
                    simulated?.let { result ->
                        saver.save((picked?.name ?: "image").substringBeforeLast('.') + "-cvd.png", "image/png", result.toBytes(Bitmap.CompressFormat.PNG))
                    }
                }, enabled = simulated != null)
            }
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Text(strings.t("原图", "Original"), fontSize = 12.sp, color = Linear.Ink2)
                Image(
                    bitmap = image.asImageBitmap(),
                    contentDescription = null,
                    modifier = Modifier.fillMaxWidth().height(180.dp).padding(top = 4.dp).clip(Linear.ChipShape),
                    contentScale = ContentScale.Fit,
                )
                simulated?.let { result ->
                    Text(strings.t("模拟结果", "Simulated"), fontSize = 12.sp, color = Linear.Ink2, modifier = Modifier.padding(top = 8.dp))
                    Image(
                        bitmap = result.asImageBitmap(),
                        contentDescription = null,
                        modifier = Modifier.fillMaxWidth().height(180.dp).padding(top = 4.dp).clip(Linear.ChipShape),
                        contentScale = ContentScale.Fit,
                    )
                }
            }
        }
        error?.let { ErrorCard(it) }
    }
}

private fun applyColorBlindness(source: Bitmap, mode: Int): Bitmap {
    val matrix = when (mode) {
        0 -> floatArrayOf(
            0.567f, 0.433f, 0f, 0f, 0f,
            0.558f, 0.442f, 0f, 0f, 0f,
            0f, 0.242f, 0.758f, 0f, 0f,
            0f, 0f, 0f, 1f, 0f,
        )
        1 -> floatArrayOf(
            0.625f, 0.375f, 0f, 0f, 0f,
            0.7f, 0.3f, 0f, 0f, 0f,
            0f, 0.3f, 0.7f, 0f, 0f,
            0f, 0f, 0f, 1f, 0f,
        )
        2 -> floatArrayOf(
            0.95f, 0.05f, 0f, 0f, 0f,
            0f, 0.433f, 0.567f, 0f, 0f,
            0f, 0.475f, 0.525f, 0f, 0f,
            0f, 0f, 0f, 1f, 0f,
        )
        else -> floatArrayOf(
            0.299f, 0.587f, 0.114f, 0f, 0f,
            0.299f, 0.587f, 0.114f, 0f, 0f,
            0.299f, 0.587f, 0.114f, 0f, 0f,
            0f, 0f, 0f, 1f, 0f,
        )
    }
    val result = Bitmap.createBitmap(source.width, source.height, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(result)
    val paint = Paint().apply { colorFilter = ColorMatrixColorFilter(ColorMatrix(matrix)) }
    canvas.drawBitmap(source, 0f, 0f, paint)
    return result
}
