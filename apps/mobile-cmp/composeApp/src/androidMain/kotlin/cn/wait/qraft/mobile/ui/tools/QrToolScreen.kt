package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.engines.QRDecodeResult
import cn.wait.qraft.mobile.core.engines.QrSvg
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun QrToolScreenImpl(strings: Strings) {
    var mode by remember { mutableStateOf(0) }
    var content by remember { mutableStateOf("https://qraft.app") }
    var sizeIndex by remember { mutableStateOf(1) }
    var bitmap by remember { mutableStateOf<android.graphics.Bitmap?>(null) }
    var matrix by remember { mutableStateOf<Array<BooleanArray>?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var decoded by remember { mutableStateOf<QRDecodeResult?>(null) }
    var busy by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val openFile = rememberOpenFile(onError = { error = it.message ?: strings.t("读取失败", "Read failed") }) { file ->
        if (file != null) {
            busy = true
            scope.launch {
                val result = withContext(Dispatchers.Default) { runCatching { decodeQr(file.bytes) } }
                result.onSuccess { decoded = it; error = null }
                    .onFailure { decoded = null; error = it.message ?: strings.t("未识别到二维码", "No QR code found") }
                busy = false
            }
        }
    }
    val saver = rememberSaveFile { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val sizes = listOf(384, 512, 768, 1024)
    val generate: () -> Unit = {
        runCatching {
            val encoded = generateQrMatrix(content)
            matrix = encoded
            bitmap = generateQrBitmap(encoded, sizes[sizeIndex.coerceIn(0, sizes.lastIndex)])
        }.onSuccess { error = null; message = null }
            .onFailure { error = it.message ?: strings.t("生成失败", "Generation failed") }
    }

    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        ToolConfig {
            ConfigLine(strings.t("模式", "Mode")) {
                OptionChips(listOf(strings.t("生成", "Generate"), strings.t("识别", "Read")), mode, onSelect = { mode = it })
            }
            if (mode == 0) {
                ConfigLine(strings.t("尺寸", "Size")) {
                    OptionChips(sizes.map { it.toString() }, sizeIndex.coerceIn(0, sizes.lastIndex), onSelect = { sizeIndex = it })
                }
            }
        }
        if (mode == 0) {
            LabeledField(strings.t("内容", "Content"), content, { content = it }, "https://qraft.app")
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.Center) {
                PrimaryButton(strings.t("生成二维码", "Generate"), generate)
            }
            Spacer(Modifier.height(14.dp))
            val qr = bitmap
            if (qr != null) {
                QraftCard(Modifier.fillMaxWidth()) {
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                        Image(
                            bitmap = qr.asImageBitmap(),
                            contentDescription = strings.t("二维码预览", "QR code preview"),
                            modifier = Modifier.size(280.dp).clip(Linear.PanelShape),
                        )
                    }
                    Row(
                        Modifier.fillMaxWidth().padding(top = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                    ) {
                        SecondaryButton(strings.t("导出 PNG", "Export PNG"), {
                            qrBitmapToPng(qr)?.let { bytes ->
                                saver.save("qraft-qr.png", "image/png", bytes)
                            }
                        })
                        SecondaryButton(strings.t("导出 SVG", "Export SVG"), {
                            matrix?.let { encoded ->
                                saver.save("qraft-qr.svg", "image/svg+xml", QrSvg.render(encoded).encodeToByteArray())
                            }
                        }, enabled = matrix != null)
                    }
                    message?.let {
                        Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(top = 8.dp))
                    }
                }
            }
        } else {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                PrimaryButton(
                    text = if (busy) strings.t("识别中…", "Reading…") else strings.t("选择图片", "Pick image"),
                    onClick = { if (!busy) openFile() },
                    enabled = !busy,
                )
            }
            Spacer(Modifier.height(12.dp))
            decoded?.let { result ->
                QraftCard(Modifier.fillMaxWidth()) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            strings.t("识别结果", "Decoded"),
                            style = Linear.Title,
                            color = Linear.Ink,
                            modifier = Modifier.weight(1f),
                        )
                        CopyAction(result.text)
                    }
                    Text(
                        result.text,
                        style = if (result.text.all { it.code < 128 }) Linear.CodeArea else Linear.Body,
                        color = Linear.Ink,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    Text(
                        "${result.format} · ${result.width}×${result.height}",
                        style = Linear.Caption,
                        color = Linear.Ink3,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
            }
        }
        error?.let { ErrorCard(it) }
    }
}


private const val QR_MARGIN_MODULES = 4

private fun generateQrMatrix(content: String): Array<BooleanArray> {
    require(content.isNotBlank()) { "请输入二维码内容" }
    val hints = mapOf(com.google.zxing.EncodeHintType.MARGIN to 0)
    val matrix = com.google.zxing.qrcode.QRCodeWriter()
        .encode(content, com.google.zxing.BarcodeFormat.QR_CODE, 0, 0, hints)
    return Array(matrix.height) { y -> BooleanArray(matrix.width) { x -> matrix[x, y] } }
}

private fun generateQrBitmap(matrix: Array<BooleanArray>, requestedSize: Int): android.graphics.Bitmap {
    val modules = matrix.size + QR_MARGIN_MODULES * 2
    val scale = (requestedSize / modules).coerceAtLeast(1)
    val size = modules * scale
    val pixels = IntArray(size * size) { android.graphics.Color.WHITE }
    for (y in matrix.indices) {
        for (x in matrix[y].indices) {
            if (!matrix[y][x]) continue
            val left = (x + QR_MARGIN_MODULES) * scale
            val top = (y + QR_MARGIN_MODULES) * scale
            for (py in top until top + scale) {
                val rowOffset = py * size
                for (px in left until left + scale) {
                    pixels[rowOffset + px] = android.graphics.Color.BLACK
                }
            }
        }
    }
    return android.graphics.Bitmap.createBitmap(pixels, size, size, android.graphics.Bitmap.Config.ARGB_8888)
}

private fun qrBitmapToPng(bitmap: android.graphics.Bitmap): ByteArray? {
    val out = java.io.ByteArrayOutputStream()
    return if (bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, out)) out.toByteArray() else null
}

private fun decodeQr(bytes: ByteArray): QRDecodeResult {
    val options = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
    android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    var scale = 1
    while (options.outWidth / scale > 1600 || options.outHeight / scale > 1600) scale *= 2
    val bitmap = android.graphics.BitmapFactory.decodeByteArray(
        bytes, 0, bytes.size,
        android.graphics.BitmapFactory.Options().apply { inSampleSize = scale },
    ) ?: error("无法解码图片")
    val width = bitmap.width
    val height = bitmap.height
    val pixels = IntArray(width * height)
    bitmap.getPixels(pixels, 0, width, 0, 0, width, height)
    val source = com.google.zxing.RGBLuminanceSource(width, height, pixels)
    val binary = com.google.zxing.common.HybridBinarizer(source)
    val result = com.google.zxing.MultiFormatReader().decode(com.google.zxing.BinaryBitmap(binary))
    bitmap.recycle()
    val originalWidth = options.outWidth.takeIf { it > 0 } ?: width
    val originalHeight = options.outHeight.takeIf { it > 0 } ?: height
    return QRDecodeResult(result.text, result.barcodeFormat.name, originalWidth, originalHeight)
}
