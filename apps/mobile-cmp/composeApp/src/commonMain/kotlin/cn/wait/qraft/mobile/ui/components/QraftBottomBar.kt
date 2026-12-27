package cn.wait.qraft.mobile.ui.components

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.BottomBarStyle
import cn.wait.qraft.mobile.core.HomeTab
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.theme.LocalAppSettings
import top.yukonga.miuix.kmp.basic.FloatingNavigationBar
import top.yukonga.miuix.kmp.basic.FloatingNavigationBarDefaults
import top.yukonga.miuix.kmp.basic.FloatingNavigationBarItem
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.NavigationBar
import top.yukonga.miuix.kmp.basic.NavigationBarItem
import top.yukonga.miuix.kmp.glass.GlassNavigationBar
import top.yukonga.miuix.kmp.glass.GlassNavigationBarDefaults
import top.yukonga.miuix.kmp.glass.GlassNavigationItem
import top.yukonga.miuix.kmp.material.GlassShadows
import top.yukonga.miuix.kmp.theme.MiuixTheme

/**
 * 底部菜单：默认 OS4 玻璃胶囊样式，支持经典、悬浮与液态玻璃（复用 OS4 玻璃材质）。
 */
@Composable
fun QraftBottomBar(
    selected: HomeTab,
    strings: Strings,
    onSelect: (HomeTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val style = LocalAppSettings.current.bottomBarStyle
    val items = listOf(
        BottomItem(HomeTab.Home, QraftIcons.homeScreen, strings.t("首页", "Home")),
        BottomItem(HomeTab.Favorites, QraftIcons.favoritesFill, strings.t("收藏", "Favorites")),
        BottomItem(HomeTab.Recent, QraftIcons.recent, strings.t("最近", "Recent")),
        BottomItem(HomeTab.Settings, QraftIcons.appSettings, strings.t("设置", "Settings")),
    )
    val backdrop = LocalBarBackdrop.current
    when (style) {
        BottomBarStyle.Classic -> {
            NavigationBar(
                modifier = modifier,
                color = MiuixTheme.colorScheme.surfaceContainer,
            ) {
                items.forEach { item ->
                    NavigationBarItem(
                        selected = selected == item.tab,
                        onClick = { onSelect(item.tab) },
                        icon = item.icon,
                        label = item.label,
                    )
                }
            }
        }
        BottomBarStyle.Floating -> {
            val spacing = FloatingNavigationBarDefaults.ItemSpacing * (items.size - 1)
            val preferredItemWidth = FloatingNavigationBarDefaults.IconSize +
                FloatingNavigationBarDefaults.IconPadding * 2
            CapsuleNavigationBar(
                modifier = modifier,
                preferredWidth = preferredItemWidth * items.size + spacing +
                    FloatingNavigationBarDefaults.HorizontalPadding * 2,
            ) { barModifier, width ->
                val itemWidth = ((width - FloatingNavigationBarDefaults.HorizontalPadding * 2 - spacing) /
                    items.size).coerceAtLeast(0.dp)
                FloatingNavigationBar(
                    color = MiuixTheme.colorScheme.surfaceContainer,
                    modifier = barModifier,
                    defaultWindowInsetsPadding = false,
                ) {
                    items.forEach { item ->
                        FloatingNavigationBarItem(
                            selected = selected == item.tab,
                            onClick = { onSelect(item.tab) },
                            icon = item.icon,
                            label = item.label,
                            modifier = Modifier.width(itemWidth),
                        )
                    }
                }
            }
        }
        BottomBarStyle.Os4, BottomBarStyle.LiquidGlass -> {
            val density = LocalDensity.current
            val navigationItems = remember(items) {
                items.map { item ->
                    GlassNavigationItem(
                        icon = item.icon,
                        label = item.label,
                        contentDescription = item.label,
                    )
                }
            }
            val labelSize = with(density) {
                if (fontScale >= 1.6f) {
                    GlassNavigationBarDefaults.LargeLabelSize.toSp()
                } else {
                    GlassNavigationBarDefaults.LabelSize.toSp()
                }
            }
            val labelStyle = MiuixTheme.textStyles.footnote2.copy(fontSize = labelSize)
            val container = MiuixTheme.colorScheme.surfaceContainer
            CapsuleNavigationBar(
                modifier = modifier,
                preferredWidth = capsuleNavigationBarWidth(
                    labels = items.map { it.label },
                    labelStyle = labelStyle,
                    minItemWidth = 72.dp,
                    itemHorizontalPadding = GlassNavigationBarDefaults.IndicatorOverhang + 8.dp,
                    horizontalPadding = GlassNavigationBarDefaults.ContentPaddingHorizontal,
                ),
            ) { barModifier, _ ->
                MiuixTheme(colors = MiuixTheme.colorScheme.copy(surfaceContainer = container.copy(alpha = 1f))) {
                    GlassNavigationBar(
                        items = navigationItems,
                        selectedIndex = items.indexOfFirst { it.tab == selected }.coerceAtLeast(0),
                        onSelect = { index -> onSelect(items[index].tab) },
                        backdrop = backdrop?.rawBackdrop,
                        modifier = barModifier,
                        defaultWindowInsetsPadding = false,
                        stroke = if (backdrop != null) GlassNavigationBarDefaults.stroke() else null,
                        shadow = if (backdrop != null) GlassShadows.Float else null,
                    )
                }
            }
        }
    }
}

private data class BottomItem(
    val tab: HomeTab,
    val icon: androidx.compose.ui.graphics.vector.ImageVector,
    val label: String,
)

/** 胶囊底栏容器：水平 24dp 外边距，避让系统导航栏，宽度随标签自适应且不超过可用宽度。 */
@Composable
private fun CapsuleNavigationBar(
    preferredWidth: Dp,
    modifier: Modifier = Modifier,
    content: @Composable (Modifier, Dp) -> Unit,
) {
    val bottomInset = WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)
        .asPaddingValues()
        .calculateBottomPadding()
    val bottomPadding = if (bottomInset == 0.dp) 32.dp else bottomInset + 16.dp
    BoxWithConstraints(
        modifier = modifier.fillMaxWidth()
            .padding(horizontal = 24.dp)
            .padding(bottom = bottomPadding),
        contentAlignment = Alignment.BottomCenter,
    ) {
        val animatedWidth by animateDpAsState(
            targetValue = preferredWidth.coerceIn(0.dp, maxWidth),
            animationSpec = spring(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = Spring.StiffnessMediumLow),
            label = "navigationCapsuleWidth",
        )
        val contentWidth = animatedWidth.coerceIn(0.dp, maxWidth)
        Box(Modifier.width(contentWidth), propagateMinConstraints = true) {
            content(Modifier.fillMaxWidth(), contentWidth)
        }
    }
}

@Composable
private fun capsuleNavigationBarWidth(
    labels: List<String>,
    labelStyle: TextStyle,
    minItemWidth: Dp,
    itemHorizontalPadding: Dp,
    horizontalPadding: Dp,
): Dp {
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer()
    val labelWidth = remember(labels, labelStyle, measurer, density) {
        with(density) {
            labels.maxOf { measurer.measure(it, labelStyle, maxLines = 1).size.width }.toDp()
        }
    }
    val itemWidth = maxOf(minItemWidth, labelWidth + itemHorizontalPadding * 2)
    return itemWidth * labels.size + horizontalPadding * 2
}
