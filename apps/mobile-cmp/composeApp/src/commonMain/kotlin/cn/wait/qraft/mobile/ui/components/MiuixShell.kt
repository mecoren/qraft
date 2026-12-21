package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.TopBarStyle
import cn.wait.qraft.mobile.ui.theme.LocalAppSettings
import top.yukonga.miuix.kmp.basic.IconButton
import top.yukonga.miuix.kmp.basic.IconButtonDefaults
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TopAppBarDefaults
import top.yukonga.miuix.kmp.glass.GlassIconButton
import top.yukonga.miuix.kmp.glass.GlassTopAppBarDefaults
import top.yukonga.miuix.kmp.glass.glassShadow
import top.yukonga.miuix.kmp.material.GlassShape
import top.yukonga.miuix.kmp.material.GlassShadows
import top.yukonga.miuix.kmp.theme.MiuixTheme

private val ToolbarButtonShadow = GlassShadows.Float.copy(
    color = Color.Black.copy(alpha = 0.025f),
    offsetY = 1f,
)

/** 栏背景色：背景记录启用时为透明（由玻璃材质绘制），否则为页面容器色。 */
val LocalBarColor = compositionLocalOf { Color.Transparent }

/** 页面级背景记录器，供顶栏与玻璃按钮采样。 */
val LocalBarBackdrop = staticCompositionLocalOf<QraftBarBackdrop?> { null }

private val LocalCompactBar = staticCompositionLocalOf { false }

/** 把栏内几何按 0.95 缩放，保持文字与原生栏高度一致。 */
@Composable
internal fun CompactBar(content: @Composable () -> Unit) {
    if (LocalCompactBar.current) {
        content()
        return
    }
    val density = LocalDensity.current
    val scale = 0.95f
    CompositionLocalProvider(
        LocalCompactBar provides true,
        LocalDensity provides Density(density.density * scale, density.fontScale / scale),
        content = content,
    )
}

/**
 * 带玻璃背景记录的页面骨架。
 *
 * 内容层通过 [QraftBarBackdrop.recordModifier] 录制成离屏图层；顶栏与底栏按当前栏样式
 * 选择渐变模糊、整体模糊或纯色背景，并通过 [LocalBarColor] / [LocalBarBackdrop] 共享给子组件。
 */
@Composable
fun QraftScaffold(
    modifier: Modifier = Modifier,
    topBar: (@Composable () -> Unit)? = null,
    bottomBar: (@Composable () -> Unit)? = null,
    containerColor: Color = MiuixTheme.colorScheme.surface,
    topBarColor: Color = containerColor,
    contentWindowInsets: WindowInsets = WindowInsets.systemBars.union(WindowInsets.displayCutout),
    content: @Composable (PaddingValues) -> Unit,
) {
    val backdrop = rememberQraftBarBackdrop(
        enabled = LocalAppSettings.current.blurBars && (topBar != null || bottomBar != null),
    )
    val topBarStyle = LocalAppSettings.current.topBarStyle
    Scaffold(
        modifier = modifier.windowInsetsPadding(
            WindowInsets.displayCutout
                .union(WindowInsets.navigationBars)
                .only(WindowInsetsSides.Horizontal),
        ),
        topBar = {
            if (topBar != null) {
                val background = when {
                    topBarColor != containerColor || backdrop == null -> Modifier.background(topBarColor)
                    topBarStyle == TopBarStyle.Os4 -> backdrop.progressiveBlurModifier(RectangleShape)
                    else -> backdrop.blurModifier(RectangleShape)
                }
                val barContent: @Composable () -> Unit = {
                    CompositionLocalProvider(
                        LocalBarColor provides if (backdrop != null && topBarColor == containerColor) {
                            Color.Transparent
                        } else {
                            topBarColor
                        },
                        LocalBarBackdrop provides backdrop,
                    ) {
                        CompactBar { topBar() }
                    }
                }
                if (backdrop != null && topBarColor == containerColor && topBarStyle == TopBarStyle.Os4) {
                    TopBarBlurBand(background, barContent)
                } else {
                    Box {
                        Box(Modifier.matchParentSize().then(background))
                        barContent()
                    }
                }
            }
        },
        bottomBar = {
            if (bottomBar != null) {
                Box {
                    val background = if (backdrop != null) {
                        backdrop.blurModifier(RectangleShape)
                    } else {
                        Modifier.background(containerColor)
                    }
                    Box(Modifier.matchParentSize().then(background))
                    CompositionLocalProvider(
                        LocalBarColor provides if (backdrop != null) Color.Transparent else containerColor,
                        LocalBarBackdrop provides backdrop,
                    ) {
                        CompactBar { bottomBar() }
                    }
                }
            }
        },
        containerColor = containerColor,
        contentWindowInsets = contentWindowInsets,
    ) { padding ->
        Box(
            Modifier.fillMaxSize().then(backdrop?.recordModifier() ?: Modifier),
        ) {
            content(padding)
        }
    }
}

/**
 * OS4 渐变模糊顶栏：模糊带向下多延展 [GlassTopAppBarDefaults.BandOverhang] 并渐隐，避免底边硬切。
 */
@Composable
private fun TopBarBlurBand(
    background: Modifier,
    content: @Composable () -> Unit,
) {
    val overhang = with(LocalDensity.current) { GlassTopAppBarDefaults.BandOverhang.roundToPx() }
    Layout(
        modifier = Modifier.fillMaxWidth(),
        content = {
            Box(Modifier.fillMaxWidth().then(background))
            Box(Modifier.fillMaxWidth()) { content() }
        },
    ) { measurables, constraints ->
        val foreground = measurables[1].measure(constraints.copy(minWidth = 0, minHeight = 0))
        val width = constraints.constrainWidth(foreground.width)
        val height = constraints.constrainHeight(foreground.height)
        val band = measurables[0].measure(Constraints.fixed(width, height + overhang))
        layout(width, height) {
            band.placeRelative(0, 0)
            foreground.placeRelative(0, 0)
        }
    }
}

/**
 * 居中标题顶栏：左侧导航、右侧动作、中间标题 + 副标题。
 */
@Composable
fun QraftTopBar(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String = "",
    color: Color = LocalBarColor.current,
    windowInsets: WindowInsets = WindowInsets.statusBars.union(WindowInsets.displayCutout),
    navigationIcon: @Composable () -> Unit = {},
    actions: @Composable RowScope.() -> Unit = {},
) {
    Layout(
        modifier = modifier.fillMaxWidth().background(color).windowInsetsPadding(windowInsets),
        content = {
            Row(
                modifier = Modifier.padding(start = TopAppBarDefaults.NavigationIconPadding),
                verticalAlignment = Alignment.CenterVertically,
            ) { navigationIcon() }
            Row(
                modifier = Modifier.padding(end = TopAppBarDefaults.ActionIconPadding),
                verticalAlignment = Alignment.CenterVertically,
            ) { actions() }
            Box(
                modifier = Modifier.clipToBounds().padding(horizontal = TopAppBarDefaults.TitlePadding),
                contentAlignment = Alignment.Center,
            ) {
                MiuixTheme(textStyles = MiuixTheme.textStyles.copy(main = MiuixTheme.textStyles.title3)) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text = title,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (subtitle.isNotEmpty()) {
                            Text(
                                text = subtitle,
                                style = MiuixTheme.textStyles.subtitle,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        },
    ) { measurables, constraints ->
        val available = constraints.copy(minWidth = 0, minHeight = 0)
        val navigation = measurables[0].measure(available)
        val actionsWidth = if (available.hasBoundedWidth) available.maxWidth - navigation.width else Constraints.Infinity
        val actions = measurables[1].measure(available.copy(maxWidth = actionsWidth))
        val sideWidth = maxOf(navigation.width, actions.width) * 2
        val titleConstraints = if (available.hasBoundedWidth) {
            val width = (available.maxWidth - sideWidth).coerceAtLeast(0)
            available.copy(minWidth = width, maxWidth = width)
        } else {
            available
        }
        val title = measurables[2].measure(titleConstraints)
        val height = constraints.constrainHeight(
            maxOf(TopAppBarDefaults.CollapsedHeight.roundToPx(), navigation.height, title.height, actions.height),
        )
        val width = if (constraints.hasBoundedWidth) {
            constraints.maxWidth
        } else {
            constraints.constrainWidth(sideWidth + title.width)
        }
        layout(width, height) {
            navigation.placeRelative(0, (height - navigation.height) / 2)
            actions.placeRelative(width - actions.width, (height - actions.height) / 2)
            title.placeRelative((width - title.width) / 2, (height - title.height) / 2)
        }
    }
}

/** OS4 顶栏动作按钮：玻璃圆形按钮；经典样式回退到 Miuix 原生 IconButton。 */
@Composable
fun QraftToolbarIconButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable () -> Unit,
) {
    val style = LocalAppSettings.current.topBarStyle
    val spacedModifier = modifier.padding(horizontal = 4.dp)
    val performClick = rememberQraftClick(enabled = enabled, onClick = onClick)
    if (style != TopBarStyle.Os4) {
        IconButton(
            onClick = performClick,
            modifier = spacedModifier,
            enabled = enabled,
            content = content,
        )
        return
    }
    val backdrop = LocalBarBackdrop.current?.rawBackdrop
    val size = maxOf(IconButtonDefaults.MinHeight, IconButtonDefaults.MinWidth)
    val shape = remember(size) { GlassShape(IconButtonDefaults.CornerRadius.coerceAtMost(size / 2)) }
    val fill = MiuixTheme.colorScheme.surfaceContainer.copy(alpha = 1f)
    if (!enabled) {
        IconButton(
            onClick = performClick,
            modifier = spacedModifier.glassShadow(shape, ToolbarButtonShadow, 0.38f),
            enabled = false,
            backgroundColor = fill,
            cornerRadius = IconButtonDefaults.CornerRadius,
            minHeight = size,
            minWidth = size,
            content = content,
        )
        return
    }
    GlassIconButton(
        onClick = performClick,
        modifier = spacedModifier.glassShadow(shape, ToolbarButtonShadow, 1f),
        inheritTopBarMaterial = false,
        backdrop = backdrop,
        size = size,
        shape = shape,
        fill = fill,
        stroke = if (backdrop != null) GlassTopAppBarDefaults.buttonStroke() else null,
        shadow = null,
        content = content,
    )
}
