package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * 轻量线性图标。仓库仅允许 Miuix 与 SaltUI 两套 UI 库，
 * 因此不引入图标库：所有图标用 24×24 画布自绘，线宽与圆角统一。
 */
enum class QIconKind {
    Back, Close, Search, Star, Clock, Settings, Info, Copy, Check, ChevronRight,
    Trash, Folder, Play, Share, Refresh, Home, More, Paste, Download, Image,
}

@Composable
fun QIcon(
    kind: QIconKind,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
    filled: Boolean = false,
) {
    Canvas(modifier = modifier.size(size)) {
        val s = this.size.minDimension / 24f
        val stroke = Stroke(width = 2f * s, cap = StrokeCap.Round)
        fun p(x: Float, y: Float) = Offset(x * s, y * s)
        fun line(x1: Float, y1: Float, x2: Float, y2: Float) =
            drawLine(tint, p(x1, y1), p(x2, y2), strokeWidth = 2f * s, cap = StrokeCap.Round)

        when (kind) {
            QIconKind.Back -> {
                line(15f, 4f, 7f, 12f)
                line(7f, 12f, 15f, 20f)
                line(7f, 12f, 21f, 12f)
            }
            QIconKind.Close -> {
                line(6f, 6f, 18f, 18f)
                line(18f, 6f, 6f, 18f)
            }
            QIconKind.Search -> {
                drawCircle(tint, 6.5f * s, p(10.5f, 10.5f), style = stroke)
                line(15.5f, 15.5f, 20f, 20f)
            }
            QIconKind.Star -> {
                val path = starPath(s)
                if (filled) drawPath(path, tint) else drawPath(path, tint, style = stroke)
            }
            QIconKind.Clock -> {
                drawCircle(tint, 8.5f * s, p(12f, 12f), style = stroke)
                line(12f, 7f, 12f, 12f)
                line(12f, 12f, 16f, 14f)
            }
            QIconKind.Settings -> {
                drawCircle(tint, 3f * s, p(12f, 12f), style = stroke)
                drawCircle(tint, 7.5f * s, p(12f, 12f), style = stroke)
                repeat(8) {
                    rotate(it * 45f, p(12f, 12f)) {
                        line(12f, 2.5f, 12f, 5f)
                    }
                }
            }
            QIconKind.Info -> {
                drawCircle(tint, 8.5f * s, p(12f, 12f), style = stroke)
                line(12f, 10.5f, 12f, 16.5f)
                drawCircle(tint, 1.1f * s, p(12f, 7.5f))
            }
            QIconKind.Copy -> {
                drawRoundRect(
                    tint,
                    topLeft = p(8f, 8f),
                    size = Size(11f * s, 12f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(2f * s),
                    style = stroke,
                )
                drawRoundRect(
                    tint,
                    topLeft = p(5f, 4f),
                    size = Size(10f * s, 10f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(2f * s),
                    style = stroke,
                )
            }
            QIconKind.Check -> {
                line(5f, 12.5f, 10f, 17.5f)
                line(10f, 17.5f, 19f, 6.5f)
            }
            QIconKind.ChevronRight -> {
                line(9f, 5f, 16f, 12f)
                line(16f, 12f, 9f, 19f)
            }
            QIconKind.Trash -> {
                line(5f, 7f, 19f, 7f)
                line(9f, 7f, 10f, 4f)
                line(15f, 7f, 14f, 4f)
                drawRoundRect(
                    tint,
                    topLeft = p(7f, 7f),
                    size = Size(10f * s, 13f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(2f * s),
                    style = stroke,
                )
                line(10.5f, 11f, 10.5f, 16.5f)
                line(13.5f, 11f, 13.5f, 16.5f)
            }
            QIconKind.Folder -> {
                val path = Path().apply {
                    moveTo(3f * s, 7f * s)
                    lineTo(10f * s, 7f * s)
                    lineTo(12f * s, 9.5f * s)
                    lineTo(21f * s, 9.5f * s)
                    lineTo(21f * s, 19f * s)
                    lineTo(3f * s, 19f * s)
                    close()
                }
                drawPath(path, tint, style = stroke)
            }
            QIconKind.Play -> {
                val path = Path().apply {
                    moveTo(8f * s, 5f * s)
                    lineTo(19f * s, 12f * s)
                    lineTo(8f * s, 19f * s)
                    close()
                }
                drawPath(path, tint)
            }
            QIconKind.Share -> {
                drawCircle(tint, 2.5f * s, p(18f, 5f))
                drawCircle(tint, 2.5f * s, p(6f, 12f))
                drawCircle(tint, 2.5f * s, p(18f, 19f))
                line(8.2f, 10.8f, 15.8f, 6.2f)
                line(8.2f, 13.2f, 15.8f, 17.8f)
            }
            QIconKind.Refresh -> {
                drawArc(
                    tint,
                    startAngle = 40f,
                    sweepAngle = 280f,
                    useCenter = false,
                    topLeft = p(4f, 4f),
                    size = Size(16f * s, 16f * s),
                    style = stroke,
                )
                line(18f, 4f, 18f, 9f)
                line(18f, 9f, 13f, 9f)
            }
            QIconKind.Home -> {
                val path = Path().apply {
                    moveTo(3.5f * s, 11f * s)
                    lineTo(12f * s, 4f * s)
                    lineTo(20.5f * s, 11f * s)
                    moveTo(6f * s, 9.5f * s)
                    lineTo(6f * s, 20f * s)
                    lineTo(18f * s, 20f * s)
                    lineTo(18f * s, 9.5f * s)
                    moveTo(10f * s, 20f * s)
                    lineTo(10f * s, 14f * s)
                    lineTo(14f * s, 14f * s)
                    lineTo(14f * s, 20f * s)
                }
                drawPath(path, tint, style = stroke)
            }
            QIconKind.More -> {
                drawCircle(tint, 1.6f * s, p(5f, 12f))
                drawCircle(tint, 1.6f * s, p(12f, 12f))
                drawCircle(tint, 1.6f * s, p(19f, 12f))
            }
            QIconKind.Paste -> {
                drawRoundRect(
                    tint,
                    topLeft = p(5f, 5f),
                    size = Size(14f * s, 16f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(2f * s),
                    style = stroke,
                )
                drawRoundRect(
                    tint,
                    topLeft = p(8.5f, 3f),
                    size = Size(7f * s, 4f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(1.5f * s),
                    style = stroke,
                )
            }
            QIconKind.Download -> {
                line(12f, 4f, 12f, 15f)
                line(7.5f, 10.5f, 12f, 15f)
                line(16.5f, 10.5f, 12f, 15f)
                drawRoundRect(
                    tint,
                    topLeft = p(4f, 17f),
                    size = Size(16f * s, 3f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(1.5f * s),
                    style = stroke,
                )
            }
            QIconKind.Image -> {
                drawRoundRect(
                    tint,
                    topLeft = p(3f, 4f),
                    size = Size(18f * s, 16f * s),
                    cornerRadius = androidx.compose.ui.geometry.CornerRadius(2f * s),
                    style = stroke,
                )
                drawCircle(tint, 1.8f * s, p(8f, 9f))
                val path = Path().apply {
                    moveTo(5f * s, 17f * s)
                    lineTo(10f * s, 12f * s)
                    lineTo(14f * s, 16f * s)
                    lineTo(16.5f * s, 13.5f * s)
                    lineTo(20f * s, 17f * s)
                }
                drawPath(path, tint, style = stroke)
            }
        }
    }
}

private fun starPath(s: Float): Path = Path().apply {
    val cx = 12f * s
    val cy = 12.5f * s
    val outer = 8.5f * s
    val inner = 3.8f * s
    for (i in 0 until 10) {
        val r = if (i % 2 == 0) outer else inner
        val angle = (-90f + i * 36f) * kotlin.math.PI.toFloat() / 180f
        val x = cx + r * kotlin.math.cos(angle)
        val y = cy + r * kotlin.math.sin(angle)
        if (i == 0) moveTo(x, y) else lineTo(x, y)
    }
    close()
}
