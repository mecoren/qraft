package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.MathNode
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text

/**
 * 块级公式二维排版视图：分式上下堆叠 + 横线、根号覆盖线、上下标错位、矩阵方括号。
 * 仅依赖 Compose/Miuix，不引入 KaTeX/WebView。
 */
@Composable
fun MathBlockView(node: MathNode, modifier: Modifier = Modifier) {
    Box(modifier, contentAlignment = Alignment.Center) {
        RenderMathNode(node, scale = 1f)
    }
}

@Composable
private fun RenderMathNode(node: MathNode, scale: Float, modifier: Modifier = Modifier) {
    when (node) {
        is MathNode.Symbol -> {
            if (node.text.isEmpty()) return
            Text(
                text = node.text,
                style = mathStyle(scale, node.italic),
                color = Linear.Ink,
                modifier = modifier,
                maxLines = 1,
            )
        }
        is MathNode.Row -> Row(
            modifier = modifier,
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy((2 * scale).dp),
        ) {
            node.children.forEach { RenderMathNode(it, scale) }
        }
        is MathNode.Fraction -> Column(
            modifier = modifier.width(IntrinsicSize.Max).padding(horizontal = (3 * scale).dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            RenderMathNode(node.numerator, scale)
            Box(
                Modifier
                    .padding(vertical = (2 * scale).dp)
                    .fillMaxWidth()
                    .height((1.2f * scale).dp)
                    .background(Linear.Ink),
            )
            RenderMathNode(node.denominator, scale)
        }
        is MathNode.Sqrt -> Row(
            modifier = modifier,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            node.index?.let { RenderMathNode(it, scale * 0.55f) }
            Text(
                text = "√",
                style = mathStyle(scale * 1.15f, italic = false),
                color = Linear.Ink,
            )
            Box(
                Modifier
                    .padding(start = (1 * scale).dp)
                    .drawBehind {
                        drawLine(
                            color = Linear.Ink,
                            start = Offset(0f, 0f),
                            end = Offset(size.width, 0f),
                            strokeWidth = 1.4.dp.toPx(),
                        )
                    }
                    .padding(top = (1 * scale).dp),
            ) {
                RenderMathNode(node.radicand, scale)
            }
        }
        is MathNode.Script -> Row(
            modifier = modifier,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            RenderMathNode(node.base, scale)
            Column(verticalArrangement = Arrangement.Center) {
                node.superscript?.let {
                    Box(Modifier.padding(bottom = if (node.subscript != null) (2 * scale).dp else 0.dp)) {
                        RenderMathNode(it, scale * 0.62f)
                    }
                }
                node.subscript?.let { RenderMathNode(it, scale * 0.62f) }
            }
        }
        is MathNode.Matrix -> Row(
            modifier = modifier,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val bracketSize = (20 * scale * node.rows.size.coerceAtLeast(1) * 0.72f).coerceAtLeast(20 * scale)
            Text("[", style = mathStyle(bracketSize, italic = false), color = Linear.Ink)
            Column(
                verticalArrangement = Arrangement.spacedBy((3 * scale).dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                node.rows.forEach { row ->
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy((10 * scale).dp),
                    ) {
                        row.forEach { cell -> RenderMathNode(cell, scale) }
                    }
                }
            }
            Text("]", style = mathStyle(bracketSize, italic = false), color = Linear.Ink)
        }
    }
}

private fun mathStyle(scale: Float, italic: Boolean): TextStyle = Linear.Title.copy(
    fontFamily = FontFamily.Serif,
    fontStyle = if (italic) FontStyle.Italic else FontStyle.Normal,
    fontWeight = FontWeight.Normal,
    fontSize = (17 * scale).sp,
    lineHeight = (22 * scale).sp,
)
