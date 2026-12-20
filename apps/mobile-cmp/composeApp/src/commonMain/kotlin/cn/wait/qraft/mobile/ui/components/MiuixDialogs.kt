package cn.wait.qraft.mobile.ui.components

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import top.yukonga.miuix.kmp.basic.Button
import top.yukonga.miuix.kmp.basic.ButtonColors
import top.yukonga.miuix.kmp.basic.ButtonDefaults
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.window.WindowDialog

internal val LocalDialogClose = staticCompositionLocalOf<((() -> Unit) -> Unit)?> { null }
internal val LocalDialogPrimaryAction = staticCompositionLocalOf { false }

/**
 * Miuix 原生窗口弹窗：居中标题、可滚动正文与底部等宽按钮。
 *
 * 关闭动作延迟到退出动画结束后执行，保留 `WindowDialog` 的原生转场。
 */
@Composable
fun MiuixAlertDialog(
    onDismissRequest: () -> Unit,
    confirmButton: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    dismissButton: (@Composable () -> Unit)? = null,
    icon: (@Composable () -> Unit)? = null,
    title: (@Composable () -> Unit)? = null,
    text: (@Composable () -> Unit)? = null,
    titleActions: (@Composable () -> Unit)? = null,
    dismissEnabled: Boolean = true,
) {
    var visible by remember { mutableStateOf(true) }
    var afterDismiss by remember { mutableStateOf<(() -> Unit)?>(null) }
    val close: (() -> Unit) -> Unit = { action ->
        if (visible) {
            afterDismiss = action
            visible = false
        }
    }
    WindowDialog(
        show = visible,
        modifier = modifier.miuixOverlayInteraction(visible),
        onDismissRequest = { if (dismissEnabled) close(onDismissRequest) },
        onDismissFinished = {
            val action = afterDismiss
            afterDismiss = null
            action?.invoke()
        },
    ) {
        CompositionLocalProvider(LocalDialogClose provides close) {
            Column(Modifier.fillMaxWidth().heightIn(max = 500.dp)) {
                icon?.invoke()
                if (title != null) {
                    MiuixDialogTitle(title, titleActions)
                    Spacer(Modifier.height(12.dp))
                }
                if (text != null) {
                    val scrollState = rememberScrollState()
                    Box(
                        Modifier
                            .weight(1f, fill = false)
                            .fillMaxWidth()
                            .miuixDialogScrollFade(scrollState)
                            .verticalScroll(scrollState),
                    ) {
                        text()
                    }
                    Spacer(Modifier.height(12.dp))
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (dismissButton != null) Box(Modifier.weight(1f)) { dismissButton() }
                    Box(Modifier.weight(1f)) {
                        CompositionLocalProvider(LocalDialogPrimaryAction provides (dismissButton != null)) {
                            confirmButton()
                        }
                    }
                }
            }
        }
    }
}

/** 弹窗居中标题：title3 字号，两侧为可选动作留出 48dp。 */
@Composable
internal fun MiuixDialogTitle(
    title: @Composable () -> Unit,
    actions: (@Composable () -> Unit)? = null,
) {
    Box(
        Modifier.fillMaxWidth().heightIn(min = if (actions != null) 40.dp else 0.dp),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.fillMaxWidth().padding(horizontal = if (actions != null) 48.dp else 0.dp),
            contentAlignment = Alignment.Center,
        ) {
            MiuixTheme(
                textStyles = MiuixTheme.textStyles.copy(
                    main = MiuixTheme.textStyles.title3.copy(textAlign = TextAlign.Center),
                ),
            ) {
                title()
            }
        }
        Box(Modifier.align(Alignment.CenterEnd)) { actions?.invoke() }
    }
}

/** 弹窗按钮：沿用 Miuix Button，主按钮使用主色文字按钮配色。 */
@Composable
fun MiuixDialogButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    destructive: Boolean = false,
    primary: Boolean? = null,
    dismissOnClick: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    val close = LocalDialogClose.current
    val colors = if (primary ?: (LocalDialogPrimaryAction.current || destructive)) {
        ButtonDefaults.textButtonColorsPrimary()
    } else {
        ButtonDefaults.textButtonColors()
    }
    val performClick = rememberQraftClick {
        if (dismissOnClick && close != null) close(onClick) else onClick()
    }
    Button(
        onClick = performClick,
        modifier = modifier.fillMaxWidth(),
        enabled = enabled,
        colors = ButtonColors(colors.color, colors.disabledColor, colors.textColor, colors.disabledTextColor),
    ) {
        MiuixTheme(textStyles = MiuixTheme.textStyles.copy(main = MiuixTheme.textStyles.button)) {
            content()
        }
    }
}

/** 弹层退出动画期间屏蔽触摸与无障碍焦点，避免误触旧目标。 */
internal fun Modifier.miuixOverlayInteraction(isInteractive: Boolean): Modifier =
    if (isInteractive) {
        this
    } else {
        clearAndSetSemantics {}.pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
                }
            }
        }
    }

private val DialogScrollFadeSpec = tween<Float>(
    durationMillis = 150,
    easing = FastOutSlowInEasing,
)

/** 仅淡出滚动正文上下 16dp 边缘，不影响标题与底部按钮。 */
@Composable
internal fun Modifier.miuixDialogScrollFade(state: ScrollableState): Modifier {
    val topAlpha = animateFloatAsState(
        targetValue = if (state.canScrollBackward) 1f else 0f,
        animationSpec = DialogScrollFadeSpec,
        label = "dialogScrollFadeTop",
    )
    val bottomAlpha = animateFloatAsState(
        targetValue = if (state.canScrollForward) 1f else 0f,
        animationSpec = DialogScrollFadeSpec,
        label = "dialogScrollFadeBottom",
    )
    return this
        .graphicsLayer {
            compositingStrategy = if (topAlpha.value > 0f || bottomAlpha.value > 0f) {
                CompositingStrategy.Offscreen
            } else {
                CompositingStrategy.Auto
            }
        }
        .drawWithCache {
            val edge = minOf(16.dp.toPx(), size.height / 2f)
            val topMask = Brush.verticalGradient(
                colors = listOf(Color.White, Color.Transparent),
                startY = 0f,
                endY = edge.coerceAtLeast(1f),
            )
            val bottomMask = Brush.verticalGradient(
                colors = listOf(Color.Transparent, Color.White),
                startY = size.height - edge,
                endY = size.height,
            )
            onDrawWithContent {
                drawContent()
                if (edge > 0f) {
                    if (topAlpha.value > 0f) {
                        drawRect(
                            brush = topMask,
                            size = Size(size.width, edge),
                            alpha = topAlpha.value,
                            blendMode = BlendMode.DstOut,
                        )
                    }
                    if (bottomAlpha.value > 0f) {
                        drawRect(
                            brush = bottomMask,
                            topLeft = Offset(0f, size.height - edge),
                            size = Size(size.width, edge),
                            alpha = bottomAlpha.value,
                            blendMode = BlendMode.DstOut,
                        )
                    }
                }
            }
        }
}
