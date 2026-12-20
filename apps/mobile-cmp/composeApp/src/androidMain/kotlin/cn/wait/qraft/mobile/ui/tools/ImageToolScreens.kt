package cn.wait.qraft.mobile.ui.tools

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.os.Build
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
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
import cn.wait.qraft.mobile.core.engines.PngIndexedEncoder
import cn.wait.qraft.mobile.core.engines.PngOptimizer
import cn.wait.qraft.mobile.ui.components.LinearInput
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.qraftDimImage
import cn.wait.qraft.mobile.ui.theme.Linear
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text
import java.io.ByteArrayOutputStream
import java.util.Locale
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.math.roundToInt

/** 解码图片并应用 EXIF 方向；未显式允许时不降采样，避免“无损”处理悄悄改变尺寸。 */
private fun decodeSampled(bytes: ByteArray, maxDimension: Int = 4096, allowDownsample: Boolean = false): Bitmap {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    require(bounds.outWidth > 0 && bounds.outHeight > 0) { "无法解码图片" }
    var sample = 1
    while (bounds.outWidth / sample > maxDimension || bounds.outHeight / sample > maxDimension) sample *= 2
    if (sample > 1 && !allowDownsample) {
        error("图片尺寸 ${bounds.outWidth}×${bounds.outHeight} 超过 ${maxDimension}px 上限，请先缩小后再处理")
    }
    val decoded = BitmapFactory.decodeByteArray(
        bytes, 0, bytes.size,
        BitmapFactory.Options().apply { inSampleSize = sample },
    ) ?: error("无法解码图片")
    return applyExifOrientation(decoded, ImageMetadataEngine.orientation(bytes))
}

internal fun applyExifOrientation(bitmap: Bitmap, orientation: Int): Bitmap {
    if (orientation !in 2..8) return bitmap
    val matrix = Matrix()
    when (orientation) {
        2 -> matrix.setScale(-1f, 1f)
        3 -> matrix.setRotate(180f)
        4 -> matrix.setScale(1f, -1f)
        5 -> {
            matrix.setRotate(90f)
            matrix.postScale(-1f, 1f)
        }
        6 -> matrix.setRotate(90f)
        7 -> {
            matrix.setRotate(-90f)
            matrix.postScale(-1f, 1f)
        }
        else -> matrix.setRotate(-90f)
    }
    val rotated = Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
    if (rotated !== bitmap) bitmap.recycle()
    return rotated
}

private fun Bitmap.toBytes(format: Bitmap.CompressFormat, quality: Int = 100): ByteArray {
    val out = ByteArrayOutputStream()
    check(compress(format, quality, out)) { "图片编码失败" }
    return out.toByteArray()
}

private fun Bitmap.flattenOnColor(background: Int): Bitmap {
    val result = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(result)
    canvas.drawColor(background)
    canvas.drawBitmap(this, 0f, 0f, null)
    return result
}

private fun encodeImage(
    source: Bitmap,
    format: Int,
    quality: Int,
    losslessWebp: Boolean,
    background: Int,
    useBackground: Boolean,
): ByteArray = when (format) {
    0 -> source.toBytes(Bitmap.CompressFormat.PNG, 100)
    1 -> {
        val flat = source.flattenOnColor(background)
        try {
            flat.toBytes(Bitmap.CompressFormat.JPEG, quality)
        } finally {
            if (flat !== source) flat.recycle()
        }
    }
    else -> {
        val compressFormat = if (Build.VERSION.SDK_INT >= 30) {
            if (losslessWebp) Bitmap.CompressFormat.WEBP_LOSSLESS else Bitmap.CompressFormat.WEBP_LOSSY
        } else {
            @Suppress("DEPRECATION")
            Bitmap.CompressFormat.WEBP
        }
        val flatten = useBackground && format == 2 && !losslessWebp
        if (flatten) {
            val flat = source.flattenOnColor(background)
            try {
                flat.toBytes(compressFormat, quality)
            } finally {
                if (flat !== source) flat.recycle()
            }
        } else {
            source.toBytes(compressFormat, if (losslessWebp) 100 else quality)
        }
    }
}

/** 按比例或精确宽度缩放并编码；返回字节、输出宽高，临时缩放位图会即时回收。 */
private fun convertBitmap(
    source: Bitmap,
    format: Int,
    quality: Int,
    losslessWebp: Boolean,
    scale: Float,
    exactWidth: Int?,
    background: Int,
    useBackground: Boolean,
): Triple<ByteArray, Int, Int> {
    val targetWidth: Int
    val targetHeight: Int
    if (exactWidth != null && exactWidth > 0) {
        targetWidth = exactWidth.coerceIn(1, 4096)
        targetHeight = (source.height.toDouble() * targetWidth / source.width)
            .roundToInt().coerceAtLeast(1).coerceAtMost(4096)
    } else {
        targetWidth = (source.width * scale).roundToInt().coerceAtLeast(1)
        targetHeight = (source.height * scale).roundToInt().coerceAtLeast(1)
    }
    val sized = if (targetWidth == source.width && targetHeight == source.height) {
        source
    } else {
        Bitmap.createScaledBitmap(source, targetWidth, targetHeight, true)
    }
    return try {
        val bytes = encodeImage(sized, format, quality, losslessWebp, background, useBackground)
        Triple(bytes, targetWidth, targetHeight)
    } finally {
        if (sized !== source) sized.recycle()
    }
}

private data class BatchConvertResult(
    val file: PickedFile,
    val output: ByteArray? = null,
    val dim: Pair<Int, Int>? = null,
    val format: Int = 0,
    val error: String? = null,
)

private fun formatBytes(size: Int): String = when {
    size >= 1024 * 1024 -> String.format(Locale.US, "%.2f MB", size / 1024.0 / 1024.0)
    size >= 1024 -> String.format(Locale.US, "%.1f KB", size / 1024.0)
    else -> "$size B"
}

/** 把批量转换结果打包为 ZIP（仅包含转换成功的条目，重名自动追加序号）。 */
private fun buildBatchZip(files: List<PickedFile>, results: List<BatchConvertResult>, formats: List<String>): ByteArray {
    val out = ByteArrayOutputStream()
    ZipOutputStream(out).use { zip ->
        val used = mutableSetOf<String>()
        files.forEachIndexed { index, file ->
            val result = results.getOrNull(index) ?: return@forEachIndexed
            val bytes = result.output ?: return@forEachIndexed
            val base = file.name.substringBeforeLast('.', "image")
            val ext = formats.getOrNull(result.format)?.lowercase() ?: "png"
            var name = "$base.$ext"
            var suffix = 2
            while (!used.add(name)) {
                name = "$base-${suffix++}.$ext"
            }
            zip.putNextEntry(ZipEntry(name))
            zip.write(bytes)
            zip.closeEntry()
        }
    }
    return out.toByteArray()
}

@Composable
fun ImageConverterToolScreenImpl(strings: Strings) {
    var picked by remember { mutableStateOf<PickedFile?>(null) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var format by remember { mutableStateOf(0) }
    var quality by remember { mutableStateOf(2) }
    var losslessWebp by remember { mutableStateOf(true) }
    var useBgWebp by remember { mutableStateOf(false) }
    var resize by remember { mutableStateOf(0) }
    var exactWidth by remember { mutableStateOf("") }
    var bgIndex by remember { mutableStateOf(0) }
    var output by remember { mutableStateOf<ByteArray?>(null) }
    var outputDim by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var outputFormat by remember { mutableStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var batchFiles by remember { mutableStateOf<List<PickedFile>>(emptyList()) }
    var batchResults by remember { mutableStateOf<List<BatchConvertResult>>(emptyList()) }
    var batchBusy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val formats = listOf("PNG", "JPEG", "WebP")
    val mimes = listOf("image/png", "image/jpeg", "image/webp")
    val backgroundColors = listOf(0xFFFFFFFF.toInt(), 0xFF000000.toInt(), 0xFFF2F2F7.toInt())
    val background = backgroundColors[bgIndex.coerceIn(0, backgroundColors.lastIndex)]
    val exactWidthValue = exactWidth.toIntOrNull()?.takeIf { it > 0 }
    val clearOutputs = {
        output = null
        outputDim = null
        batchResults = emptyList()
        message = null
    }
    val open = rememberOpenFile(onError = { error = it.message ?: strings.t("读取失败", "Read failed") }) { file ->
        if (file != null) {
            clearOutputs()
            batchFiles = emptyList()
            busy = true
            scope.launch {
                val result = withContext(Dispatchers.Default) { runCatching { decodeSampled(file.bytes) } }
                result.onSuccess { bitmap = it; picked = file; error = null }
                    .onFailure { error = it.message ?: strings.t("图片解码失败", "Image decode failed") }
                busy = false
            }
        }
    }
    val openBatch = rememberOpenFiles(
        mimeTypes = arrayOf("image/*"),
        onError = { error = it.message ?: strings.t("读取失败", "Read failed") },
    ) { files ->
        if (files.isNotEmpty()) {
            bitmap = null
            picked = null
            output = null
            outputDim = null
            batchFiles = files
            batchResults = emptyList()
            error = null
            message = null
        }
    }
    val saver = rememberSaveFile { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val converting = busy || batchBusy
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
        ) {
            PrimaryButton(
                text = if (busy && bitmap == null) strings.t("解码中…", "Decoding…") else strings.t("选择图片", "Pick image"),
                onClick = { if (!converting) open() },
                enabled = !converting,
            )
            SecondaryButton(
                text = strings.t("批量选择", "Batch pick"),
                onClick = { if (!converting) openBatch() },
                enabled = !converting,
            )
        }
        if (bitmap == null && batchFiles.isEmpty()) {
            Spacer(Modifier.height(10.dp))
            InfoCard(
                strings.t(
                    "图片只在本机解码与编码，不上传。支持 PNG / JPEG / WebP、精确宽度与批量转换，自动按 EXIF 方向校正。",
                    "Images are decoded and encoded locally. PNG / JPEG / WebP, exact width and batch conversion are supported with EXIF orientation correction.",
                ),
            )
        }
        bitmap?.let { image ->
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Image(
                    bitmap = image.asImageBitmap(),
                    contentDescription = strings.t("原图预览", "Original preview"),
                    modifier = Modifier.fillMaxWidth().height(220.dp).clip(Linear.PanelShape).qraftDimImage(),
                    contentScale = ContentScale.Fit,
                )
                Text(
                    "${picked?.name ?: ""} · ${image.width}×${image.height} · ${formatBytes(picked?.bytes?.size ?: 0)}",
                    fontSize = 12.sp,
                    color = Linear.Ink2,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
        }
        if (batchFiles.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = strings.t("批量队列 · ${batchFiles.size}", "Batch queue · ${batchFiles.size}"),
                        style = Linear.Title,
                        color = Linear.Ink,
                        modifier = Modifier.weight(1f),
                    )
                    ActionChip(text = strings.t("清空", "Clear"), onClick = {
                        batchFiles = emptyList()
                        batchResults = emptyList()
                        message = null
                    })
                    if (batchResults.any { it.output != null }) {
                        ActionChip(text = strings.t("导出 ZIP", "Export ZIP"), onClick = {
                            scope.launch {
                                val zip = withContext(Dispatchers.IO) {
                                    runCatching { buildBatchZip(batchFiles, batchResults, formats) }
                                }
                                zip.onSuccess { saver.save("qraft-batch-${batchFiles.size}.zip", "application/zip", it) }
                                    .onFailure { error = it.message ?: strings.t("打包失败", "Packaging failed") }
                            }
                        })
                    }
                }
                Spacer(Modifier.height(4.dp))
                batchFiles.forEachIndexed { index, file ->
                    val result = batchResults.getOrNull(index)
                    val exported = result?.output
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = file.name,
                                style = Linear.Meta,
                                color = Linear.Ink,
                                maxLines = 1,
                            )
                            val status = when {
                                result?.error != null -> result.error
                                exported != null -> {
                                    val dim = result.dim
                                    "${formats[result.format]} · " +
                                        (if (dim != null) "${dim.first}×${dim.second} · " else "") +
                                        formatBytes(exported.size)
                                }
                                batchBusy -> strings.t("等待转换…", "Waiting…")
                                else -> "${formatBytes(file.bytes.size)} · ${strings.t("待转换", "Pending")}"
                            }
                            Text(
                                text = status.orEmpty(),
                                style = Linear.Caption,
                                color = if (result?.error != null) Linear.Urgent else Linear.Ink2,
                            )
                        }
                        if (exported != null) {
                            ActionChip(
                                text = strings.t("导出", "Export"),
                                onClick = {
                                    val base = file.name.substringBeforeLast('.', "image")
                                    saver.save(
                                        "$base.${formats[result.format].lowercase()}",
                                        mimes[result.format],
                                        exported,
                                    )
                                },
                            )
                        }
                    }
                }
            }
        }
        if (bitmap != null || batchFiles.isNotEmpty()) {
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("格式", "Format")) {
                    OptionChips(formats, format, onSelect = { format = it; clearOutputs() })
                }
                ConfigLine(strings.t("尺寸", "Size")) {
                    OptionChips(
                        listOf("100%", "75%", "50%"),
                        resize,
                        onSelect = { resize = it; clearOutputs() },
                    )
                }
                ConfigLine(strings.t("精确宽度", "Exact width")) {
                    LinearInput(
                        value = exactWidth,
                        onValueChange = {
                            exactWidth = it.filter { ch -> ch.isDigit() }.take(4)
                            clearOutputs()
                        },
                        placeholder = strings.t("留空使用比例", "Blank uses scale"),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (format == 1 || (format == 2 && !losslessWebp)) {
                    ConfigLine(strings.t("质量", "Quality")) {
                        OptionChips(listOf("70", "85", "95"), quality, onSelect = { quality = it; clearOutputs() })
                    }
                }
                if (format == 2) {
                    ConfigLine(strings.t("WebP", "WebP")) {
                        Column {
                            ToggleLine(strings.t("无损编码（Android 11+）", "Lossless (Android 11+)"), losslessWebp) {
                                losslessWebp = it
                                clearOutputs()
                            }
                            if (!losslessWebp) {
                                ToggleLine(strings.t("有损时填充背景色", "Fill background for lossy"), useBgWebp) {
                                    useBgWebp = it
                                    clearOutputs()
                                }
                            }
                        }
                    }
                }
                if (format == 1 || (format == 2 && !losslessWebp && useBgWebp)) {
                    ConfigLine(strings.t("背景色", "Background")) {
                        OptionChips(
                            listOf(strings.t("白色", "White"), strings.t("黑色", "Black"), strings.t("浅灰", "Light gray")),
                            bgIndex,
                            onSelect = { bgIndex = it; clearOutputs() },
                        )
                    }
                }
            }
        }
        if (bitmap != null) {
            val image = bitmap
            if (image != null) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PrimaryButton(
                        text = if (busy) strings.t("转换中…", "Converting…") else strings.t("转换", "Convert"),
                        onClick = {
                            if (busy) return@PrimaryButton
                            busy = true
                            message = null
                            val targetFormat = format
                            val targetQuality = listOf(70, 85, 95)[quality]
                            val targetLossless = losslessWebp
                            val scale = listOf(1f, 0.75f, 0.5f)[resize]
                            val targetWidth = exactWidthValue
                            val bg = background
                            val useBg = useBgWebp
                            scope.launch {
                                val result = withContext(Dispatchers.Default) {
                                    runCatching {
                                        convertBitmap(
                                            image, targetFormat, targetQuality, targetLossless,
                                            scale, targetWidth, bg, useBg,
                                        )
                                    }
                                }
                                result.onSuccess { (bytes, width, height) ->
                                    output = bytes
                                    outputDim = width to height
                                    outputFormat = targetFormat
                                    error = null
                                }.onFailure { error = it.message ?: strings.t("转换失败", "Conversion failed") }
                                busy = false
                            }
                        },
                        enabled = !busy,
                    )
                    SecondaryButton(
                        strings.t("导出", "Export"),
                        {
                            output?.let { bytes ->
                                val name = (picked?.name ?: "image").substringBeforeLast('.', "image") + "." +
                                    formats[outputFormat].lowercase()
                                saver.save(name, mimes[outputFormat], bytes)
                            }
                        },
                        enabled = output != null && !busy,
                    )
                }
                message?.let {
                    Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(top = 6.dp))
                }
                output?.let { bytes ->
                    Spacer(Modifier.height(12.dp))
                    val dim = outputDim
                    ResultCard(
                        strings.t("转换结果", "Result"),
                        listOf(
                            strings.t("格式", "Format") to formats[outputFormat],
                            strings.t("体积", "Size") to formatBytes(bytes.size),
                            strings.t("尺寸", "Dimensions") to if (dim != null) "${dim.first}×${dim.second}" else "—",
                        ),
                    )
                }
            }
        }
        if (batchFiles.isNotEmpty()) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(
                    text = if (batchBusy) strings.t("批量转换中…", "Converting batch…") else strings.t("批量转换", "Convert batch"),
                    onClick = {
                        if (batchBusy || batchFiles.isEmpty()) return@PrimaryButton
                        batchBusy = true
                        message = null
                        error = null
                        val targetFormat = format
                        val targetQuality = listOf(70, 85, 95)[quality]
                        val targetLossless = losslessWebp
                        val scale = listOf(1f, 0.75f, 0.5f)[resize]
                        val targetWidth = exactWidthValue
                        val bg = background
                        val useBg = useBgWebp
                        val files = batchFiles
                        scope.launch {
                            val results = withContext(Dispatchers.Default) {
                                files.map { file ->
                                    runCatching {
                                        val decoded = decodeSampled(file.bytes)
                                        try {
                                            val (bytes, width, height) = convertBitmap(
                                                decoded, targetFormat, targetQuality, targetLossless,
                                                scale, targetWidth, bg, useBg,
                                            )
                                            BatchConvertResult(file, bytes, width to height, targetFormat)
                                        } finally {
                                            decoded.recycle()
                                        }
                                    }.getOrElse { e ->
                                        BatchConvertResult(
                                            file,
                                            error = e.message ?: strings.t("转换失败", "Conversion failed"),
                                        )
                                    }
                                }
                            }
                            batchResults = results
                            batchBusy = false
                        }
                    },
                    enabled = !batchBusy,
                )
            }
            message?.let {
                Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(top = 6.dp))
            }
            if (batchResults.isNotEmpty()) {
                Spacer(Modifier.height(10.dp))
                val ok = batchResults.count { it.output != null }
                val failed = batchResults.size - ok
                ResultCard(
                    strings.t("批量结果", "Batch result"),
                    listOf(
                        strings.t("成功", "Succeeded") to ok.toString(),
                        strings.t("失败", "Failed") to failed.toString(),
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
    var dither by remember { mutableStateOf(false) }
    val paletteOptions = listOf(64, 128, 192, 255)
    var paletteIndex by remember { mutableStateOf(2) }
    val losslessLevels = listOf(1, 2, 4, 6)
    var losslessLevel by remember { mutableStateOf(2) }
    var output by remember { mutableStateOf<ByteArray?>(null) }
    var outputDim by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var colorCount by remember { mutableStateOf<Int?>(null) }
    var busy by remember { mutableStateOf(false) }
    var loading by remember { mutableStateOf(false) }
    var batchBusy by remember { mutableStateOf(false) }
    var batchSummary by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    fun compressBitmap(
        image: Bitmap,
        quantize: Boolean,
        colors: Int,
        useDither: Boolean,
        optimizeLevel: Int,
    ): Pair<ByteArray, Int?> {
        val pixels = IntArray(image.width * image.height)
        image.getPixels(pixels, 0, image.width, 0, 0, image.width, image.height)
        val deflateLevel = PngOptimizer.deflateLevelForLossless(optimizeLevel)
        return if (quantize) {
            val indexed = PngIndexedEncoder.quantize(pixels, image.width, image.height, colors, useDither)
            PngIndexedEncoder.encode(indexed, deflateLevel) to indexed.palette.size
        } else {
            PngOptimizer.encode(image.width, image.height, pixels, level = deflateLevel) to null
        }
    }

    val saver = rememberSaveFile { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val open = rememberOpenFile(onError = { error = it.message ?: strings.t("读取失败", "Read failed") }) { file ->
        if (file != null) {
            output = null
            outputDim = null
            colorCount = null
            batchSummary = null
            message = null
            loading = true
            scope.launch {
                val result = withContext(Dispatchers.Default) { runCatching { decodeSampled(file.bytes) } }
                result.onSuccess { bitmap = it; picked = file; error = null }
                    .onFailure { error = it.message ?: strings.t("图片解码失败", "Image decode failed") }
                loading = false
            }
        }
    }
    val openBatch = rememberOpenFiles(
        mimeTypes = arrayOf("image/png"),
        onError = { error = it.message ?: strings.t("读取失败", "Read failed") },
    ) { files ->

        val pngs = files.filter { it.name.lowercase().endsWith(".png") || it.mime == "image/png" }
        if (pngs.isEmpty()) {
            if (files.isNotEmpty()) error = strings.t("请选择 PNG 文件", "Pick PNG files")
            return@rememberOpenFiles
        }
        batchBusy = true
        message = null
        val useLossy = lossy
        val useDither = dither
        val colors = paletteOptions[paletteIndex]
        val level = losslessLevels[losslessLevel]
        scope.launch {
            val result = withContext(Dispatchers.Default) {
                runCatching {
                    val zipOut = ByteArrayOutputStream()
                    var succeeded = 0
                    var failed = 0
                    ZipOutputStream(zipOut).use { zip ->
                        pngs.forEachIndexed { index, file ->
                            runCatching {
                                val image = decodeSampled(file.bytes)
                                val (bytes, _) = compressBitmap(image, useLossy, colors, useDither, level)
                                image.recycle()
                                val base = file.name.substringBeforeLast('.', "image").ifEmpty { "image" }
                                zip.putNextEntry(ZipEntry("$base-qraft.png"))
                                zip.write(bytes)
                                zip.closeEntry()
                            }.onSuccess { succeeded++ }.onFailure { failed++ }
                        }
                    }
                    Triple(zipOut.toByteArray(), succeeded, failed)
                }
            }
            result.onSuccess { (bytes, ok, failed) ->
                batchSummary = ok to failed
                error = if (ok == 0) strings.t("批量压缩失败", "Batch compression failed") else null
                if (ok > 0) {
                    saver.save("qraft-png-batch.zip", "application/zip", bytes)
                }
            }.onFailure { error = it.message ?: strings.t("批量压缩失败", "Batch compression failed") }
            batchBusy = false
        }
    }
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
        ) {
            PrimaryButton(
                text = if (loading) strings.t("解码中…", "Decoding…") else strings.t("选择 PNG", "Pick PNG"),
                onClick = { if (!loading && !batchBusy) open() },
                enabled = !loading && !batchBusy,
            )
            SecondaryButton(
                text = if (batchBusy) strings.t("批量中…", "Batching…") else strings.t("批量 ZIP", "Batch ZIP"),
                onClick = { if (!batchBusy && !loading) openBatch() },
                enabled = !batchBusy && !loading,
            )
        }
        if (bitmap == null && batchSummary == null) {
            Spacer(Modifier.height(10.dp))
            InfoCard(
                strings.t(
                    "无损模式提供 1/2/4/6 优化档（自适应滤波 + Deflate）；量化模式使用自适应中位切分调色板（64/128/192/255 色）输出 Indexed PNG，可选 Floyd–Steinberg 抖动。批量选择多个 PNG 会逐项压缩并导出 ZIP。",
                    "Lossless offers 1/2/4/6 levels (adaptive filters + Deflate); quantize uses a median-cut indexed palette (64/128/192/255 colors) with optional Floyd–Steinberg dithering. Multi-select PNGs compresses each file and exports a ZIP.",
                ),
            )
        }
        batchSummary?.let { (ok, failed) ->
            Spacer(Modifier.height(10.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Text(
                    strings.t("批量结果：成功 $ok，失败 $failed", "Batch result: $ok succeeded, $failed failed"),
                    style = Linear.Body,
                    color = Linear.Ink,
                )
            }
        }
        bitmap?.let { image ->
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Image(
                    bitmap = image.asImageBitmap(),
                    contentDescription = strings.t("PNG 预览", "PNG preview"),
                    modifier = Modifier.fillMaxWidth().height(200.dp).clip(Linear.PanelShape).qraftDimImage(),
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
                ConfigLine(strings.t("模式", "Mode")) {
                    OptionChips(
                        listOf(strings.t("无损重编码", "Lossless"), strings.t("调色板量化", "Quantize")),
                        if (lossy) 1 else 0,
                        onSelect = { lossy = it == 1; output = null; outputDim = null; colorCount = null; message = null },
                    )
                }
                ConfigLine(strings.t("优化档", "Level")) {
                    OptionChips(
                        losslessLevels.map { "L$it" },
                        losslessLevel,
                        onSelect = {
                            losslessLevel = it
                            output = null
                            outputDim = null
                            colorCount = null
                            message = null
                        },
                    )
                }
                if (lossy) {
                    ConfigLine(strings.t("调色板", "Palette")) {
                        OptionChips(
                            paletteOptions.map { strings.t("$it 色", "$it colors") },
                            paletteIndex,
                            onSelect = {
                                paletteIndex = it
                                output = null
                                outputDim = null
                                colorCount = null
                                message = null
                            },
                        )
                    }
                    ConfigLine(strings.t("量化", "Quantize")) {
                        ToggleLine(strings.t("误差扩散抖动（Floyd–Steinberg）", "Error-diffusion dithering (Floyd–Steinberg)"), dither) {
                            dither = it
                            output = null
                            outputDim = null
                            colorCount = null
                            message = null
                        }
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(
                    text = if (busy) strings.t("压缩中…", "Compressing…") else strings.t("压缩", "Compress"),
                    onClick = {
                        if (busy) return@PrimaryButton
                        busy = true
                        message = null
                        val useLossy = lossy
                        val useDither = dither
                        val useColors = paletteOptions[paletteIndex]
                        val level = losslessLevels[losslessLevel]
                        scope.launch {
                            val result = withContext(Dispatchers.Default) {
                                runCatching { compressBitmap(image, useLossy, useColors, useDither, level) }
                            }
                            result.onSuccess { (bytes, colors) ->
                                output = bytes
                                outputDim = image.width to image.height
                                colorCount = colors
                                error = null
                            }.onFailure { error = it.message ?: strings.t("压缩失败", "Compression failed") }
                            busy = false
                        }
                    },
                    enabled = !busy,
                )
                SecondaryButton(strings.t("导出", "Export"), {
                    output?.let { bytes ->
                        saver.save((picked?.name ?: "image").substringBeforeLast('.', "image") + "-qraft.png", "image/png", bytes)
                    }
                }, enabled = output != null && !busy)
            }
            message?.let {
                Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(top = 6.dp))
            }
            val original = picked?.bytes?.size ?: 0
            val compressed = output?.size
            if (compressed != null) {
                Spacer(Modifier.height(12.dp))
                val saved = if (original > 0) (100.0 * (original - compressed) / original) else 0.0
                val dim = outputDim
                val level = losslessLevels[losslessLevel]
                val colors = paletteOptions[paletteIndex]
                ResultCard(
                    strings.t("压缩结果", "Result"),
                    buildList {
                        add(strings.t("原始", "Original") to formatBytes(original))
                        add(strings.t("压缩后", "Compressed") to formatBytes(compressed))
                        add(
                            strings.t("节省", "Saved") to if (saved >= 0) {
                                String.format(Locale.US, "%.1f%%", saved)
                            } else {
                                strings.t("增大 ", "Grew ") + String.format(Locale.US, "%.1f%%", -saved)
                            },
                        )
                        add(strings.t("尺寸", "Dimensions") to if (dim != null) "${dim.first}×${dim.second}" else "—")
                        add(
                            strings.t("模式", "Mode") to when {
                                !lossy -> strings.t("无损 L$level", "Lossless L$level")
                                else -> {
                                    val quant = strings.t("$colors 色索引 PNG", "$colors-color indexed PNG")
                                    if (dither) quant + strings.t(" + 抖动", " + dither") else quant
                                }
                            },
                        )
                        colorCount?.let { add(strings.t("实际颜色", "Colors used") to it.toString()) }
                    },
                )
            }
        }
        error?.let { ErrorCard(it) }
    }
}

@Composable
fun ImageMetadataToolScreenImpl(strings: Strings) {
    var metadata by remember { mutableStateOf<cn.wait.qraft.mobile.core.engines.ImageMetadata?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val open = rememberOpenFile(onError = { error = it.message ?: strings.t("读取失败", "Read failed") }) { file ->
        if (file != null) {
            busy = true
            scope.launch {
                val result = withContext(Dispatchers.Default) { runCatching { ImageMetadataEngine.inspect(file.bytes) } }
                result.onSuccess { metadata = it; error = null }
                    .onFailure { error = it.message ?: strings.t("解析失败", "Parse failed") }
                busy = false
            }
        }
    }
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(
                text = if (busy) strings.t("解析中…", "Parsing…") else strings.t("选择图片", "Pick image"),
                onClick = { if (!busy) open() },
                enabled = !busy,
            )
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
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val open = rememberOpenFile(onError = { error = it.message ?: strings.t("读取失败", "Read failed") }) { file ->
        if (file != null) {
            busy = true
            scope.launch {
                val result = withContext(Dispatchers.Default) { runCatching { decodeSampled(file.bytes, 1600, allowDownsample = true) } }
                result.onSuccess { bitmap = it; picked = file; simulated = null; error = null; message = null }
                    .onFailure { error = it.message ?: strings.t("图片解码失败", "Image decode failed") }
                busy = false
            }
        }
    }
    val saver = rememberSaveFile { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val modes = listOf(
        strings.t("红色盲", "Protanopia"),
        strings.t("绿色盲", "Deuteranopia"),
        strings.t("蓝黄色盲", "Tritanopia"),
        strings.t("全色盲", "Achromatopsia"),
    )
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(
                text = if (busy) strings.t("处理中…", "Working…") else strings.t("选择图片", "Pick image"),
                onClick = { if (!busy) open() },
                enabled = !busy,
            )
        }
        bitmap?.let { image ->
            Spacer(Modifier.height(12.dp))
            ToolConfig {
                ConfigLine(strings.t("类型", "Type")) {
                    OptionChips(modes, mode, onSelect = { mode = it; simulated = null; message = null })
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryButton(
                    text = if (busy) strings.t("模拟中…", "Simulating…") else strings.t("模拟", "Simulate"),
                    onClick = {
                        if (busy) return@PrimaryButton
                        busy = true
                        val targetMode = mode
                        scope.launch {
                            val result = withContext(Dispatchers.Default) {
                                runCatching { applyColorBlindness(image, targetMode) }
                            }
                            result.onSuccess { simulated = it; error = null }
                                .onFailure { error = it.message ?: strings.t("模拟失败", "Simulation failed") }
                            busy = false
                        }
                    },
                    enabled = !busy,
                )
                SecondaryButton(strings.t("导出", "Export"), {
                    simulated?.let { result ->
                        saver.save(
                            (picked?.name ?: "image").substringBeforeLast('.', "image") + "-cvd.png",
                            "image/png",
                            result.toBytes(Bitmap.CompressFormat.PNG),
                        )
                    }
                }, enabled = simulated != null && !busy)
            }
            message?.let {
                Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(top = 6.dp))
            }
            Spacer(Modifier.height(12.dp))
            QraftCard(Modifier.fillMaxWidth()) {
                Text(strings.t("原图", "Original"), fontSize = 12.sp, color = Linear.Ink2)
                Image(
                    bitmap = image.asImageBitmap(),
                    contentDescription = strings.t("原图", "Original image"),
                    modifier = Modifier.fillMaxWidth().height(180.dp).padding(top = 4.dp).clip(Linear.ChipShape).qraftDimImage(),
                    contentScale = ContentScale.Fit,
                )
                simulated?.let { result ->
                    Text(strings.t("模拟结果", "Simulated"), fontSize = 12.sp, color = Linear.Ink2, modifier = Modifier.padding(top = 8.dp))
                    Image(
                        bitmap = result.asImageBitmap(),
                        contentDescription = strings.t("模拟结果", "Simulated result"),
                        modifier = Modifier.fillMaxWidth().height(180.dp).padding(top = 4.dp).clip(Linear.ChipShape).qraftDimImage(),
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
