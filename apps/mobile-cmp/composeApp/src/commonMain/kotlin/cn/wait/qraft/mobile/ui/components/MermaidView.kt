package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.MermaidDiagram
import cn.wait.qraft.mobile.core.engines.MermaidFlowNode
import cn.wait.qraft.mobile.core.engines.MermaidFlowchart
import cn.wait.qraft.mobile.core.engines.MermaidPie
import cn.wait.qraft.mobile.core.engines.MermaidSeqMessage
import cn.wait.qraft.mobile.core.engines.MermaidSequence
import cn.wait.qraft.mobile.core.engines.MermaidShape
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.round
import kotlin.math.sin

/**
 * Mermaid 流程图/时序图/饼图/状态图/类图/ER 图 Compose 自绘预览（不引入 JS 引擎）。
 * 布局为简洁的分层网格，支持方向、节点形状、实线/虚线箭头、边标签与参与者/消息/备注。
 */
@Composable
fun MermaidDiagramView(diagram: MermaidDiagram, modifier: Modifier = Modifier) {
    when (diagram) {
        is MermaidDiagram.Flowchart -> FlowchartDiagramView(diagram.chart, modifier)
        is MermaidDiagram.Sequence -> SequenceDiagramView(diagram.sequence, modifier)
        is MermaidDiagram.Pie -> PieDiagramView(diagram.pie, modifier)
        is MermaidDiagram.Relation -> FlowchartDiagramView(diagram.graph.toFlowchart(), modifier)
        is MermaidDiagram.Unsupported -> Box(modifier)
    }
}

@Composable
private fun PieDiagramView(pie: MermaidPie, modifier: Modifier = Modifier) {
    val palette = listOf(Linear.Accent, Linear.Ok, Linear.Warn, Linear.Urgent, Linear.Ink3, Linear.AccentInk)
    val total = pie.slices.sumOf { it.value }.coerceAtLeast(0.0001)
    val description = "Mermaid pie: " + pie.slices.joinToString(", ") { "${it.label} ${it.value}" }
    Column(
        modifier.fillMaxWidth().semantics { contentDescription = description }.padding(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        pie.title?.takeIf { it.isNotBlank() }?.let {
            Text(it, style = Linear.Meta, color = Linear.Ink2)
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Canvas(Modifier.size(140.dp)) {
                var start = -90f
                pie.slices.forEachIndexed { index, slice ->
                    val sweep = (slice.value / total * 360.0).toFloat()
                    drawArc(
                        color = palette[index % palette.size],
                        startAngle = start,
                        sweepAngle = sweep,
                        useCenter = true,
                    )
                    start += sweep
                }
                drawCircle(color = Linear.Surface1, radius = size.minDimension * 0.26f)
            }
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                pie.slices.forEachIndexed { index, slice ->
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Box(Modifier.size(10.dp).background(palette[index % palette.size]))
                        val percent = round(slice.value / total * 1000.0) / 10.0
                        Text("${slice.label} · $percent%", style = Linear.Caption, color = Linear.Ink2)
                    }
                }
            }
        }
    }
}

private data class FlowBox(
    val node: MermaidFlowNode,
    val cx: Float,
    val cy: Float,
    val width: Float,
    val height: Float,
    val text: TextLayoutResult,
)

private data class FlowArrow(
    val from: Offset,
    val to: Offset,
    val dashed: Boolean,
    val label: String?,
    val labelPos: Offset,
    val labelLayout: TextLayoutResult?,
    val selfLoop: Boolean = false,
    val loopFrom: Offset = Offset.Zero,
    val loopTo: Offset = Offset.Zero,
)

private data class FlowLayout(
    val width: Float,
    val height: Float,
    val boxes: List<FlowBox>,
    val arrows: List<FlowArrow>,
)

@Composable
private fun FlowchartDiagramView(chart: MermaidFlowchart, modifier: Modifier = Modifier) {
    if (chart.nodes.isEmpty()) return
    val textMeasurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val ink = Linear.Ink
    val surface = Linear.Surface1
    val border = Linear.HairlineStrong
    val edgeColor = Linear.Ink3
    val nodeStyle = remember(ink) {
        TextStyle(color = ink, fontSize = 12.sp, fontWeight = FontWeight.Medium, lineHeight = 16.sp)
    }
    val edgeStyle = remember(ink, surface) {
        TextStyle(color = ink, fontSize = 11.sp, lineHeight = 14.sp)
    }
    val layout = remember(chart, density, ink, surface) {
        computeFlowLayout(chart, textMeasurer, density, nodeStyle, edgeStyle)
    }
    val stroke = with(density) { 1.2.dp.toPx() }
    val arrowSize = with(density) { 7.dp.toPx() }
    val dash = PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f)
    val widthDp = with(density) { layout.width.toDp() }
    val heightDp = with(density) { layout.height.toDp() }
    val description = "Mermaid flowchart: ${chart.nodes.size} nodes, ${chart.edges.size} edges"
    Box(
        modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .semantics { contentDescription = description },
    ) {
        Canvas(Modifier.size(widthDp, heightDp)) {
            for (arrow in layout.arrows) {
                if (arrow.selfLoop) {
                    val path = Path().apply {
                        moveTo(arrow.loopFrom.x, arrow.loopFrom.y)
                        cubicTo(
                            arrow.loopFrom.x + arrowSize * 6,
                            arrow.loopFrom.y - arrowSize,
                            arrow.loopTo.x + arrowSize * 6,
                            arrow.loopTo.y + arrowSize,
                            arrow.loopTo.x,
                            arrow.loopTo.y,
                        )
                    }
                    drawPath(path, edgeColor, style = Stroke(stroke, pathEffect = if (arrow.dashed) dash else null))
                    drawArrowHead(arrow.loopTo, Offset(arrow.loopTo.x + arrowSize, arrow.loopTo.y), arrowSize, edgeColor)
                } else {
                    drawLine(
                        color = edgeColor,
                        start = arrow.from,
                        end = arrow.to,
                        strokeWidth = stroke,
                        pathEffect = if (arrow.dashed) dash else null,
                    )
                    drawArrowHead(arrow.from, arrow.to, arrowSize, edgeColor)
                }
            }
            val corner = with(density) { 6.dp.toPx() }
            for (box in layout.boxes) {
                val left = box.cx - box.width / 2f
                val top = box.cy - box.height / 2f
                when (box.node.shape) {
                    MermaidShape.Diamond -> {
                        val path = Path().apply {
                            moveTo(box.cx, top)
                            lineTo(left + box.width, box.cy)
                            lineTo(box.cx, top + box.height)
                            lineTo(left, box.cy)
                            close()
                        }
                        drawPath(path, surface)
                        drawPath(path, border, style = Stroke(stroke))
                    }
                    MermaidShape.Circle -> {
                        drawOval(surface, Offset(left, top), Size(box.width, box.height))
                        drawOval(border, Offset(left, top), Size(box.width, box.height), style = Stroke(stroke))
                    }
                    MermaidShape.Round -> {
                        val radius = CornerRadius(box.height / 2f, box.height / 2f)
                        drawRoundRect(surface, Offset(left, top), Size(box.width, box.height), radius)
                        drawRoundRect(border, Offset(left, top), Size(box.width, box.height), radius, style = Stroke(stroke))
                    }
                    MermaidShape.Parallelogram -> {
                        val skew = box.height * 0.22f
                        val path = Path().apply {
                            moveTo(left + skew, top)
                            lineTo(left + box.width, top)
                            lineTo(left + box.width - skew, top + box.height)
                            lineTo(left, top + box.height)
                            close()
                        }
                        drawPath(path, surface)
                        drawPath(path, border, style = Stroke(stroke))
                    }
                    MermaidShape.Rect -> {
                        val radius = CornerRadius(corner, corner)
                        drawRoundRect(surface, Offset(left, top), Size(box.width, box.height), radius)
                        drawRoundRect(border, Offset(left, top), Size(box.width, box.height), radius, style = Stroke(stroke))
                    }
                }
                drawText(
                    textLayoutResult = box.text,
                    topLeft = Offset(box.cx - box.text.size.width / 2f, box.cy - box.text.size.height / 2f),
                )
            }
            val labelPad = with(density) { 3.dp.toPx() }
            for (arrow in layout.arrows) {
                val labelLayout = arrow.labelLayout ?: continue
                val lw = labelLayout.size.width.toFloat()
                val lh = labelLayout.size.height.toFloat()
                drawRoundRect(
                    color = surface,
                    topLeft = Offset(arrow.labelPos.x - lw / 2f - labelPad, arrow.labelPos.y - lh / 2f - labelPad / 2f),
                    size = Size(lw + labelPad * 2f, lh + labelPad),
                    cornerRadius = CornerRadius(labelPad, labelPad),
                )
                drawText(
                    textLayoutResult = labelLayout,
                    topLeft = Offset(arrow.labelPos.x - lw / 2f, arrow.labelPos.y - lh / 2f),
                )
            }
        }
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawArrowHead(
    from: Offset,
    tip: Offset,
    size: Float,
    color: Color,
) {
    val angle = atan2(tip.y - from.y, tip.x - from.x)
    val p1 = Offset(tip.x - size * cos(angle - 0.45f), tip.y - size * sin(angle - 0.45f))
    val p2 = Offset(tip.x - size * cos(angle + 0.45f), tip.y - size * sin(angle + 0.45f))
    val path = Path().apply {
        moveTo(tip.x, tip.y)
        lineTo(p1.x, p1.y)
        lineTo(p2.x, p2.y)
        close()
    }
    drawPath(path, color)
}

private fun computeFlowLayout(
    chart: MermaidFlowchart,
    measurer: TextMeasurer,
    density: Density,
    nodeStyle: TextStyle,
    edgeStyle: TextStyle,
): FlowLayout {
    val ids = chart.nodes.map { it.id }
    val incoming = ids.associateWith { mutableListOf<String>() }
    for (edge in chart.edges) {
        if (edge.to in incoming && edge.from in incoming) incoming.getValue(edge.to).add(edge.from)
    }
    val levels = mutableMapOf<String, Int>()
    fun levelOf(id: String, visiting: MutableSet<String>): Int {
        levels[id]?.let { return it }
        if (!visiting.add(id)) return 0
        val preds = incoming[id].orEmpty()
        val value = if (preds.isEmpty()) 0 else preds.maxOf { levelOf(it, visiting) + 1 }
        visiting.remove(id)
        levels[id] = value
        return value
    }
    for (id in ids) levelOf(id, mutableSetOf())
    val maxLevel = levels.values.maxOrNull() ?: 0

    val padH = with(density) { 14.dp.toPx() }
    val padV = with(density) { 7.dp.toPx() }
    val minWidth = with(density) { 56.dp.toPx() }
    val minHeight = with(density) { 34.dp.toPx() }
    val maxTextWidth = with(density) { 180.dp.toPx() }
    val nodeGap = with(density) { 28.dp.toPx() }
    val layerGap = with(density) { 46.dp.toPx() }
    val margin = with(density) { 12.dp.toPx() }

    val measured = LinkedHashMap<String, TextLayoutResult>()
    val sizes = LinkedHashMap<String, Pair<Float, Float>>()
    for (node in chart.nodes) {
        val display = node.label
            .replace("<br/>", "\n", ignoreCase = true)
            .replace("<br />", "\n", ignoreCase = true)
            .replace("<br>", "\n", ignoreCase = true)
        val layout = measurer.measure(
            AnnotatedString(display),
            nodeStyle,
            constraints = Constraints(maxWidth = maxTextWidth.toInt().coerceAtLeast(1)),
        )
        measured[node.id] = layout
        var width = max(minWidth, layout.size.width + padH * 2f)
        var height = max(minHeight, layout.size.height + padV * 2f)
        when (node.shape) {
            MermaidShape.Diamond -> {
                width *= 1.36f
                height *= 1.25f
            }
            MermaidShape.Circle -> {
                val side = max(width, height) * 1.12f
                width = side
                height = side
            }
            MermaidShape.Parallelogram -> width *= 1.12f
            else -> Unit
        }
        sizes[node.id] = width to height
    }

    val grouped = (0..maxLevel).map { level ->
        chart.nodes.filter { (levels[it.id] ?: 0) == level }
    }
    val vertical = chart.direction == "TB" || chart.direction == "BT"
    val reverse = chart.direction == "BT" || chart.direction == "RL"
    val order = if (reverse) grouped.reversed() else grouped
    val boxes = LinkedHashMap<String, FlowBox>()
    val totalWidth: Float
    val totalHeight: Float

    if (vertical) {
        val levelWidths = order.map { level ->
            val widthSum = level.sumOf { (sizes[it.id]?.first ?: 0f).toDouble() }.toFloat()
            widthSum + nodeGap * (level.size - 1).coerceAtLeast(0)
        }
        val contentWidth = levelWidths.maxOrNull() ?: 0f
        var y = margin
        for ((index, level) in order.withIndex()) {
            var x = margin + (contentWidth - levelWidths[index]) / 2f
            var levelHeight = 0f
            for (node in level) {
                val (w, h) = sizes.getValue(node.id)
                boxes[node.id] = FlowBox(node, x + w / 2f, y + h / 2f, w, h, measured.getValue(node.id))
                x += w + nodeGap
                levelHeight = max(levelHeight, h)
            }
            y += levelHeight + layerGap
        }
        totalWidth = contentWidth + margin * 2f
        totalHeight = (if (order.isEmpty()) margin * 2f else y - layerGap + margin)
    } else {
        val columnHeights = order.map { level ->
            val heightSum = level.sumOf { (sizes[it.id]?.second ?: 0f).toDouble() }.toFloat()
            heightSum + nodeGap * (level.size - 1).coerceAtLeast(0)
        }
        val contentHeight = columnHeights.maxOrNull() ?: 0f
        var x = margin
        for ((index, level) in order.withIndex()) {
            var y = margin + (contentHeight - columnHeights[index]) / 2f
            var columnWidth = 0f
            for (node in level) {
                val (w, h) = sizes.getValue(node.id)
                boxes[node.id] = FlowBox(node, x + w / 2f, y + h / 2f, w, h, measured.getValue(node.id))
                y += h + nodeGap
                columnWidth = max(columnWidth, w)
            }
            x += columnWidth + layerGap
        }
        totalWidth = (if (order.isEmpty()) margin * 2f else x - layerGap + margin)
        totalHeight = contentHeight + margin * 2f
    }

    val arrows = mutableListOf<FlowArrow>()
    for (edge in chart.edges) {
        val from = boxes[edge.from] ?: continue
        val to = boxes[edge.to] ?: continue
        val labelLayout = edge.label?.takeIf { it.isNotBlank() }?.let { measurer.measure(AnnotatedString(it), edgeStyle) }
        if (edge.from == edge.to) {
            val loopPad = with(density) { 14.dp.toPx() }
            val start = Offset(from.cx + from.width / 2f, from.cy - loopPad / 2f)
            val end = Offset(from.cx + from.width / 2f, from.cy + loopPad / 2f)
            arrows.add(
                FlowArrow(
                    from = start,
                    to = end,
                    dashed = edge.dashed,
                    label = edge.label,
                    labelPos = Offset(start.x + with(density) { 34.dp.toPx() }, from.cy),
                    labelLayout = labelLayout,
                    selfLoop = true,
                    loopFrom = start,
                    loopTo = end,
                ),
            )
            continue
        }
        val dx = to.cx - from.cx
        val dy = to.cy - from.cy
        val start: Offset
        val end: Offset
        if (abs(dy) >= abs(dx) && vertical) {
            val sign = if (dy >= 0f) 1f else -1f
            start = Offset(from.cx, from.cy + sign * from.height / 2f)
            end = Offset(to.cx, to.cy - sign * to.height / 2f)
        } else {
            val sign = if (dx >= 0f) 1f else -1f
            start = Offset(from.cx + sign * from.width / 2f, from.cy)
            end = Offset(to.cx - sign * to.width / 2f, to.cy)
        }
        arrows.add(
            FlowArrow(
                from = start,
                to = end,
                dashed = edge.dashed,
                label = edge.label,
                labelPos = Offset((start.x + end.x) / 2f, (start.y + end.y) / 2f),
                labelLayout = labelLayout,
            ),
        )
    }
    return FlowLayout(totalWidth, totalHeight, boxes.values.toList(), arrows)
}

private data class SeqParticipantBox(
    val cx: Float,
    val width: Float,
    val text: TextLayoutResult,
)

private data class SeqMessageRow(
    val y: Float,
    val fromX: Float,
    val toX: Float,
    val dashed: Boolean,
    val text: TextLayoutResult,
    val selfLoop: Boolean,
)

private data class SeqNoteRow(
    val y: Float,
    val left: Float,
    val width: Float,
    val text: TextLayoutResult,
)

private data class SequenceLayout(
    val width: Float,
    val height: Float,
    val participants: List<SeqParticipantBox>,
    val lifelineTop: Float,
    val lifelineBottom: Float,
    val messages: List<SeqMessageRow>,
    val notes: List<SeqNoteRow>,
)

@Composable
private fun SequenceDiagramView(sequence: MermaidSequence, modifier: Modifier = Modifier) {
    if (sequence.participants.isEmpty()) return
    val textMeasurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val ink = Linear.Ink
    val surface = Linear.Surface1
    val border = Linear.HairlineStrong
    val edgeColor = Linear.Ink3
    val accent = Linear.Accent
    val ink2 = Linear.Ink2
    val warnSoft = Linear.WarnSoft
    val participantStyle = remember(ink) {
        TextStyle(color = ink, fontSize = 12.sp, fontWeight = FontWeight.Medium, lineHeight = 16.sp)
    }
    val messageStyle = remember(ink) { TextStyle(color = ink2, fontSize = 11.sp, lineHeight = 14.sp) }
    val noteStyle = remember(ink) { TextStyle(color = ink, fontSize = 11.sp, lineHeight = 14.sp) }
    val layout = remember(sequence, density, ink, ink2, surface) {
        computeSequenceLayout(sequence, textMeasurer, density, participantStyle, messageStyle, noteStyle)
    }
    val stroke = with(density) { 1.2.dp.toPx() }
    val arrowSize = with(density) { 7.dp.toPx() }
    val dash = PathEffect.dashPathEffect(floatArrayOf(7f, 5f), 0f)
    val corner = with(density) { 6.dp.toPx() }
    val boxHeight = with(density) { 32.dp.toPx() }
    val pad = with(density) { 16.dp.toPx() }
    val description = "Mermaid sequence diagram: ${sequence.participants.size} participants, ${sequence.messages.size} messages"
    Box(
        modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .semantics { contentDescription = description },
    ) {
        Canvas(
            Modifier.size(
                with(density) { layout.width.toDp() },
                with(density) { layout.height.toDp() },
            ),
        ) {
            for (participant in layout.participants) {
                drawLine(
                    color = border,
                    start = Offset(participant.cx, layout.lifelineTop),
                    end = Offset(participant.cx, layout.lifelineBottom),
                    strokeWidth = stroke,
                    pathEffect = dash,
                )
                drawRoundRect(
                    color = surface,
                    topLeft = Offset(participant.cx - participant.width / 2f, pad),
                    size = Size(participant.width, boxHeight),
                    cornerRadius = CornerRadius(corner, corner),
                )
                drawRoundRect(
                    color = accent,
                    topLeft = Offset(participant.cx - participant.width / 2f, pad),
                    size = Size(participant.width, boxHeight),
                    cornerRadius = CornerRadius(corner, corner),
                    style = Stroke(stroke),
                )
                drawText(
                    textLayoutResult = participant.text,
                    topLeft = Offset(
                        participant.cx - participant.text.size.width / 2f,
                        pad + boxHeight / 2f - participant.text.size.height / 2f,
                    ),
                )
            }
            for (message in layout.messages) {
                val y = message.y
                if (message.selfLoop) {
                    val loopWidth = with(density) { 22.dp.toPx() }
                    val loopHeight = with(density) { 12.dp.toPx() }
                    val path = Path().apply {
                        moveTo(message.fromX, y - loopHeight / 2f)
                        lineTo(message.fromX + loopWidth, y - loopHeight / 2f)
                        lineTo(message.fromX + loopWidth, y + loopHeight / 2f)
                        lineTo(message.fromX, y + loopHeight / 2f)
                    }
                    drawPath(path, edgeColor, style = Stroke(stroke, pathEffect = if (message.dashed) dash else null))
                    drawArrowHead(
                        Offset(message.fromX + loopWidth, y + loopHeight / 2f),
                        Offset(message.fromX, y + loopHeight / 2f),
                        arrowSize,
                        edgeColor,
                    )
                    drawText(
                        textLayoutResult = message.text,
                        topLeft = Offset(message.fromX + loopWidth + 4f, y - message.text.size.height / 2f),
                    )
                } else {
                    drawLine(
                        color = edgeColor,
                        start = Offset(message.fromX, y),
                        end = Offset(message.toX, y),
                        strokeWidth = stroke,
                        pathEffect = if (message.dashed) dash else null,
                    )
                    drawArrowHead(Offset(message.fromX, y), Offset(message.toX, y), arrowSize, edgeColor)
                    val labelX = (message.fromX + message.toX) / 2f - message.text.size.width / 2f
                    val labelY = y - message.text.size.height - 2f
                    val labelPad = with(density) { 3.dp.toPx() }
                    drawRoundRect(
                        color = surface,
                        topLeft = Offset(labelX - labelPad, labelY - 1f),
                        size = Size(message.text.size.width + labelPad * 2f, message.text.size.height + 2f),
                        cornerRadius = CornerRadius(labelPad, labelPad),
                    )
                    drawText(textLayoutResult = message.text, topLeft = Offset(labelX, labelY))
                }
            }
            for (note in layout.notes) {
                val padV = with(density) { 5.dp.toPx() }
                val boxHeightNote = note.text.size.height + padV * 2f
                drawRoundRect(
                    color = warnSoft,
                    topLeft = Offset(note.left, note.y - boxHeightNote / 2f),
                    size = Size(note.width, boxHeightNote),
                    cornerRadius = CornerRadius(corner, corner),
                )
                drawRoundRect(
                    color = border,
                    topLeft = Offset(note.left, note.y - boxHeightNote / 2f),
                    size = Size(note.width, boxHeightNote),
                    cornerRadius = CornerRadius(corner, corner),
                    style = Stroke(stroke),
                )
                drawText(
                    textLayoutResult = note.text,
                    topLeft = Offset(
                        note.left + note.width / 2f - note.text.size.width / 2f,
                        note.y - note.text.size.height / 2f,
                    ),
                )
            }
        }
    }
}

private fun computeSequenceLayout(
    sequence: MermaidSequence,
    measurer: TextMeasurer,
    density: Density,
    participantStyle: TextStyle,
    messageStyle: TextStyle,
    noteStyle: TextStyle,
): SequenceLayout {
    val pad = with(density) { 16.dp.toPx() }
    val boxHeight = with(density) { 32.dp.toPx() }
    val rowHeight = with(density) { 38.dp.toPx() }
    val colMin = with(density) { 110.dp.toPx() }
    val gap = with(density) { 18.dp.toPx() }
    val labelPads = with(density) { 30.dp.toPx() }
    val participantLayouts = sequence.participants.map {
        measurer.measure(AnnotatedString(it.label), participantStyle)
    }
    val colWidths = sequence.participants.mapIndexed { index, _ ->
        max(colMin, participantLayouts[index].size.width + labelPads)
    }
    val xs = FloatArray(sequence.participants.size)
    var x = pad
    for (index in sequence.participants.indices) {
        xs[index] = x + colWidths[index] / 2f
        x += colWidths[index] + gap
    }
    val totalWidth = if (sequence.participants.isEmpty()) pad * 2f else x - gap + pad
    val indexOf = sequence.participants.withIndex().associate { it.value.id to it.index }
    val messages = mutableListOf<SeqMessageRow>()
    val notes = mutableListOf<SeqNoteRow>()
    var y = pad + boxHeight + with(density) { 20.dp.toPx() }
    for (message in sequence.messages) {
        val fromIdx = indexOf[message.from] ?: 0
        val toIdx = indexOf[message.to] ?: 0
        val textLayout = measurer.measure(AnnotatedString(message.text), messageStyle)
        messages.add(
            SeqMessageRow(
                y = y,
                fromX = xs[fromIdx],
                toX = xs[toIdx],
                dashed = message.dashed,
                text = textLayout,
                selfLoop = fromIdx == toIdx,
            ),
        )
        y += rowHeight
    }
    for (note in sequence.notes) {
        val indices = note.participants.mapNotNull { indexOf[it] }
        if (indices.isEmpty()) continue
        var minX = Float.MAX_VALUE
        var maxX = -Float.MAX_VALUE
        for (idx in indices) {
            minX = minOf(minX, xs[idx] - colWidths[idx] / 2f)
            maxX = maxOf(maxX, xs[idx] + colWidths[idx] / 2f)
        }
        val boxWidth = max(with(density) { 120.dp.toPx() }, maxX - minX)
        val center = (minX + maxX) / 2f
        val textLayout = measurer.measure(
            AnnotatedString(note.text),
            noteStyle,
            constraints = Constraints(maxWidth = (boxWidth - with(density) { 16.dp.toPx() }).toInt().coerceAtLeast(1)),
        )
        val left = when (note.placement) {
            "left of" -> (center - boxWidth)
            "right of" -> center
            else -> center - boxWidth / 2f
        }.coerceIn(pad, max(pad, totalWidth - pad - boxWidth))
        notes.add(SeqNoteRow(y = y, left = left, width = boxWidth, text = textLayout))
        y += rowHeight
    }
    val totalHeight = y + pad - rowHeight + with(density) { 12.dp.toPx() }
    val participants = sequence.participants.mapIndexed { index, _ ->
        SeqParticipantBox(xs[index], colWidths[index], participantLayouts[index])
    }
    return SequenceLayout(
        width = totalWidth,
        height = max(totalHeight, pad * 2f + boxHeight),
        participants = participants,
        lifelineTop = pad + boxHeight,
        lifelineBottom = max(totalHeight, pad * 2f + boxHeight) - pad,
        messages = messages,
        notes = notes,
    )
}
