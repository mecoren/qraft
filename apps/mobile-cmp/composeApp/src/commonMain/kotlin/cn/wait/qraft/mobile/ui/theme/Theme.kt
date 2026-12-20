package cn.wait.qraft.mobile.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppSettings
import cn.wait.qraft.mobile.core.PlatformAppearance
import cn.wait.qraft.mobile.core.ThemeMode
import com.moriafly.salt.ui.SaltColors
import com.moriafly.salt.ui.SaltConfigs
import com.moriafly.salt.ui.SaltDynamicColors
import com.moriafly.salt.ui.SaltTheme
import top.yukonga.miuix.kmp.theme.Colors
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.theme.darkColorScheme
import top.yukonga.miuix.kmp.theme.lightColorScheme

/**
 * Miuix 原生设计语言的色板镜像（与 c001apk 保持同一套色值）。
 *
 * 浅色画布取 Miuix `background`（#F7F7F7）、卡片取 `surfaceContainer`（白）；
 * 暗色画布按 c001apk 口径固定为 #101010，卡片/控件层由 Miuix `darkColorScheme`
 * 的容器色自然抬升。自定义组件只读取本对象，Miuix/SaltUI 控件读取同一份 scheme，
 * 避免出现两套灰度。
 */
data class LinearPalette(
    val isLight: Boolean,
    val canvas: Color,
    val surface1: Color,
    val surface2: Color,
    val hairline: Color,
    val hairlineStrong: Color,
    val ink: Color,
    val ink2: Color,
    val ink3: Color,
    val accent: Color,
    val onAccent: Color,
    val accentInk: Color,
    val urgent: Color,
    val warn: Color,
    val ok: Color,
    val hover: Color,
    val selected: Color,
    val pressed: Color,
    val scrim: Color,
    val accentSoft: Color,
    val urgentSoft: Color,
    val warnSoft: Color,
    val okSoft: Color,
)

/** 首帧/预览兜底色板；运行时由 [paletteFrom] 用真实 Miuix scheme 覆盖。 */
val LinearDark = LinearPalette(
    isLight = false,
    canvas = Color(0xFF101010),
    surface1 = Color(0xFF1C1C1C),
    surface2 = Color(0xFF2A2A2A),
    hairline = Color(0x1FFFFFFF),
    hairlineStrong = Color(0x33FFFFFF),
    ink = Color(0xFFFFFFFF),
    ink2 = Color(0xFFCCCCCC),
    ink3 = Color(0xFF969696),
    accent = Color(0xFF3482FF),
    onAccent = Color(0xFFFFFFFF),
    accentInk = Color(0xFF6FA8FF),
    urgent = Color(0xFFFF6B5A),
    warn = Color(0xFFFFC857),
    ok = Color(0xFF5BD18B),
    hover = Color(0x0DFFFFFF),
    selected = Color(0x14FFFFFF),
    pressed = Color(0x1FFFFFFF),
    scrim = Color(0x73000000),
    accentSoft = Color(0x243482FF),
    urgentSoft = Color(0x24FF6B5A),
    warnSoft = Color(0x24FFC857),
    okSoft = Color(0x245BD18B),
)

val LinearLight = LinearPalette(
    isLight = true,
    canvas = Color(0xFFF7F7F7),
    surface1 = Color(0xFFFFFFFF),
    surface2 = Color(0xFFF0F0F0),
    hairline = Color(0x14000000),
    hairlineStrong = Color(0x26000000),
    ink = Color(0xFF1A1A1A),
    ink2 = Color(0xFF666666),
    ink3 = Color(0xFF999999),
    accent = Color(0xFF3482FF),
    onAccent = Color(0xFFFFFFFF),
    accentInk = Color(0xFF3482FF),
    urgent = Color(0xFFE94634),
    warn = Color(0xFFB26A00),
    ok = Color(0xFF1E8E3E),
    hover = Color(0x0D000000),
    selected = Color(0x14000000),
    pressed = Color(0x1F000000),
    scrim = Color(0x47000000),
    accentSoft = Color(0x243482FF),
    urgentSoft = Color(0x24E94634),
    warnSoft = Color(0x24B26A00),
    okSoft = Color(0x241E8E3E),
)

/** 由 Miuix scheme 派生自定义组件色板，保持与原生控件同源。 */
private fun paletteFrom(base: Colors, dark: Boolean): LinearPalette = LinearPalette(
    isLight = !dark,
    canvas = if (dark) Color(0xFF101010) else base.background,
    surface1 = base.surfaceContainer,
    surface2 = base.surfaceContainerHigh,
    hairline = base.dividerLine,
    hairlineStrong = base.outline,
    ink = base.onBackground,
    ink2 = base.onSurfaceSecondary,
    ink3 = base.onSurfaceVariantSummary,
    accent = base.primary,
    onAccent = base.onPrimary,
    accentInk = base.primary,
    urgent = base.error,
    warn = if (dark) Color(0xFFFFC857) else Color(0xFFB26A00),
    ok = if (dark) Color(0xFF5BD18B) else Color(0xFF1E8E3E),
    hover = base.onBackground.copy(alpha = 0.05f),
    selected = base.onBackground.copy(alpha = 0.08f),
    pressed = base.onBackground.copy(alpha = 0.12f),
    scrim = base.windowDimming,
    accentSoft = base.primary.copy(alpha = 0.14f),
    urgentSoft = base.error.copy(alpha = 0.14f),
    warnSoft = (if (dark) Color(0xFFFFC857) else Color(0xFFB26A00)).copy(alpha = 0.14f),
    okSoft = (if (dark) Color(0xFF5BD18B) else Color(0xFF1E8E3E)).copy(alpha = 0.14f),
)

/**
 * 设计 token 全局入口。
 *
 * 色板保存在 Compose 快照状态中：读取 `Linear.Canvas` 等 token 的可组合项会订阅外观变化并
 * 自动重组，无需重建整棵内容树，因此切换主题不会清空工具输入与滚动位置。
 */
object Linear {
    internal var scheme: LinearPalette by mutableStateOf(LinearDark)

    val isLight: Boolean get() = scheme.isLight

    // —— 色彩（随外观切换）——
    val Canvas: Color get() = scheme.canvas
    val Surface1: Color get() = scheme.surface1
    val Surface2: Color get() = scheme.surface2
    val Hairline: Color get() = scheme.hairline
    val HairlineStrong: Color get() = scheme.hairlineStrong
    val Ink: Color get() = scheme.ink
    val Ink2: Color get() = scheme.ink2
    val Ink3: Color get() = scheme.ink3
    val Accent: Color get() = scheme.accent
    val OnAccent: Color get() = scheme.onAccent
    val AccentInk: Color get() = scheme.accentInk
    val Urgent: Color get() = scheme.urgent
    val Warn: Color get() = scheme.warn
    val Ok: Color get() = scheme.ok
    val Hover: Color get() = scheme.hover
    val Selected: Color get() = scheme.selected
    val Pressed: Color get() = scheme.pressed
    val Scrim: Color get() = scheme.scrim
    val AccentSoft: Color get() = scheme.accentSoft
    val UrgentSoft: Color get() = scheme.urgentSoft
    val WarnSoft: Color get() = scheme.warnSoft
    val OkSoft: Color get() = scheme.okSoft

    // —— 间距（c001apk 页面 12dp 边距 + Salt Player 卡片内 16dp）——
    val Gutter = 12.dp
    val RowV = 10.dp
    val GroupGap = 20.dp
    val PanelPadding = 16.dp

    // —— 圆角（Miuix 卡片 16dp，列表图标 12dp，胶囊 50%）——
    val ChipShape = RoundedCornerShape(10.dp)
    val RowIconShape = RoundedCornerShape(12.dp)
    val PanelShape = RoundedCornerShape(18.dp)
    val CapsuleShape = RoundedCornerShape(percent = 50)

    // —— 字体层级（Miuix 原生字号阶梯）——
    val PageTitle = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 28.sp,
        fontWeight = FontWeight.Bold,
        lineHeight = 34.sp,
    )
    val Stat = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 42.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 48.sp,
        fontFeatureSettings = "tnum",
    )
    val Title = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 16.sp,
        fontWeight = FontWeight.SemiBold,
        lineHeight = 22.sp,
    )
    val Body = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 15.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 21.sp,
    )
    val BodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 15.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 21.sp,
    )
    val Subtitle = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 13.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 18.sp,
    )
    val Meta = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 13.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 18.sp,
        fontFeatureSettings = "tnum",
    )
    val MetaRegular = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 13.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 18.sp,
    )
    val MetaSmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 12.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 16.sp,
    )
    val Caption = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 12.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 16.sp,
    )
    /** 11pt SF Mono：只用于纯 ASCII 编号、坐标轴刻度与短标识。 */
    val Code = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontSize = 11.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 16.sp,
    )
    /** 代码/输入输出区的等宽正文（非 UI chrome 文案）。 */
    val CodeArea = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontSize = 13.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 20.sp,
    )
}

/** SaltUI 控件读取的配色：与 Miuix scheme 同源，卡片与列表融入同一表面层级。 */
private fun saltColors(p: LinearPalette): SaltColors = SaltColors(
    highlight = p.accent,
    text = p.ink,
    subText = p.ink2,
    background = p.canvas,
    subBackground = p.surface1,
    popup = p.surface1,
    stroke = p.hairlineStrong,
    onHighlight = p.onAccent,
    success = p.ok,
    warning = p.warn,
    error = p.urgent,
)

/**
 * 应用主题：Miuix 原生明暗色板，跟随 `settings.themeMode`（跟随系统 / 浅色 / 深色）。
 * 旧 `dynamicColor` 字段继续持久化但不再覆盖色板。
 *
 * SaltUI 负责页面表面与卡片材质，Miuix 负责控件配色与原生动效；两套主题共用同一份
 * Miuix scheme，浅色为系统默认白卡 + #F7F7F7 画布，暗色为 #101010 画布。
 */
@Composable
fun QraftTheme(settings: AppSettings, content: @Composable () -> Unit) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (settings.themeMode) {
        ThemeMode.System -> systemDark
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val base = if (dark) {
        darkColorScheme().copy(
            background = Color(0xFF101010),
            surface = Color(0xFF101010),
        )
    } else {
        lightColorScheme()
    }
    val palette = remember(base, dark) { paletteFrom(base, dark) }
    Linear.scheme = palette
    PlatformAppearance(dark = dark)
    val saltConfigs = remember(dark) { SaltConfigs.default(isDarkTheme = dark) }
    val saltColors = remember(palette) { saltColors(palette) }
    val saltDynamic = remember(saltColors) { SaltDynamicColors(light = saltColors, dark = saltColors) }
    SaltTheme(configs = saltConfigs, dynamicColors = saltDynamic) {
        MiuixTheme(base) {
            content()
        }
    }
}

/** 兼容旧调用的品牌色别名；值与 Miuix primary 一致。 */
val QraftBrand = Linear.Accent
