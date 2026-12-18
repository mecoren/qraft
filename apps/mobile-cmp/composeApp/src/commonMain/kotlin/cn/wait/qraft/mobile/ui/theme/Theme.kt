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
 * Linear 设计语言（iter3）的色板实例：暗色为规范原始值，亮色为同一语言的白昼调校。
 *
 * 亮色不使用纯白画布与暖灰，避免 `ink-3` 在白底发脏；面板用白色，层级靠 7% 墨色
 * 发丝线与 `#EFF0F3` 抬升面表达。两套外观共用同一套字体、圆角与间距。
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

val LinearDark = LinearPalette(
    isLight = false,
    canvas = Color(0xFF0E0E10),
    surface1 = Color(0xFF161618),
    surface2 = Color(0xFF1D1D20),
    hairline = Color(0x12FFFFFF), // #FFFFFF12，7% 白
    hairlineStrong = Color(0x24FFFFFF),
    ink = Color(0xFFEDEDEF),
    ink2 = Color(0xFFA0A0A8),
    ink3 = Color(0xFF75757D),
    accent = Color(0xFF5E6AD2),
    onAccent = Color(0xFFEDEDEF),
    accentInk = Color(0xFF8F98F5),
    urgent = Color(0xFFF2784B),
    warn = Color(0xFFF0BF4C),
    ok = Color(0xFF4CB782),
    hover = Color(0x0DFFFFFF), // 5% 白
    selected = Color(0x14FFFFFF), // 8% 白
    pressed = Color(0x1FFFFFFF), // 12% 白
    scrim = Color(0x73000000),
    accentSoft = Color(0x245E6AD2),
    urgentSoft = Color(0x1FF2784B),
    warnSoft = Color(0x1FF0BF4C),
    okSoft = Color(0x1F4CB782),
)

val LinearLight = LinearPalette(
    isLight = true,
    canvas = Color(0xFFF7F8FA), // 冷中性纸白，非纯白、不偏暖
    surface1 = Color(0xFFFFFFFF),
    surface2 = Color(0xFFEFF0F3),
    hairline = Color(0x120E0E10), // 7% 墨色
    hairlineStrong = Color(0x240E0E10),
    ink = Color(0xFF1C1C1F),
    ink2 = Color(0xFF5E5F67),
    ink3 = Color(0xFF73757F), // 去暖调，避免白底发脏
    accent = Color(0xFF5E6AD2),
    onAccent = Color(0xFFFAFAFB),
    accentInk = Color(0xFF4F5BC4),
    urgent = Color(0xFFD14A20),
    warn = Color(0xFFB7791F),
    ok = Color(0xFF178F5F),
    hover = Color(0x0D0E0E10), // 5% 墨色
    selected = Color(0x140E0E10), // 8% 墨色
    pressed = Color(0x1F0E0E10), // 12% 墨色
    scrim = Color(0x47000000),
    accentSoft = Color(0x245E6AD2),
    urgentSoft = Color(0x1FD14A20),
    warnSoft = Color(0x1FB7791F),
    okSoft = Color(0x1F178F5F),
)

/**
 * Linear 设计语言的全局 token 入口。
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

    // —— 间距 ——
    val Gutter = 16.dp
    val RowV = 10.dp
    val GroupGap = 22.dp
    val PanelPadding = 14.dp

    // —— 圆角 ——
    val ChipShape = RoundedCornerShape(6.dp)
    val RowIconShape = RoundedCornerShape(7.dp)
    val PanelShape = RoundedCornerShape(14.dp)
    val CapsuleShape = RoundedCornerShape(percent = 50)

    // —— 字体层级 ——
    val PageTitle = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 26.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 32.sp,
        letterSpacing = (-0.4).sp,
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
        fontSize = 15.sp,
        fontWeight = FontWeight.SemiBold,
        lineHeight = 20.sp,
    )
    val Body = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 15.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 20.sp,
    )
    val BodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 15.sp,
        fontWeight = FontWeight.Medium,
        lineHeight = 20.sp,
    )
    val Subtitle = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontSize = 14.sp,
        fontWeight = FontWeight.Normal,
        lineHeight = 19.sp,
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

/** Miuix 控件内部读取的配色：与当前 Linear 色板逐项对齐。 */
private fun linearMiuixColors(p: LinearPalette, dark: Boolean): Colors {
    val base = if (dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = p.accent,
        onPrimary = p.onAccent,
        primaryVariant = p.accentInk,
        onPrimaryVariant = p.canvas,
        primaryContainer = p.surface2,
        onPrimaryContainer = p.ink,
        secondary = p.surface2,
        onSecondary = p.ink,
        secondaryVariant = p.surface2,
        onSecondaryVariant = p.ink2,
        secondaryContainer = p.surface1,
        onSecondaryContainer = p.ink,
        secondaryContainerVariant = p.surface2,
        onSecondaryContainerVariant = p.ink,
        tertiaryContainer = p.surface1,
        onTertiaryContainer = p.ink,
        tertiaryContainerVariant = p.surface2,
        error = p.urgent,
        onError = p.canvas,
        errorContainer = p.urgentSoft,
        onErrorContainer = p.urgent,
        disabledPrimary = p.surface2,
        disabledOnPrimary = p.ink3,
        disabledPrimaryButton = p.surface2,
        disabledOnPrimaryButton = p.ink3,
        disabledPrimarySlider = p.surface2,
        disabledSecondary = p.surface1,
        disabledOnSecondary = p.ink3,
        disabledSecondaryVariant = p.surface1,
        disabledOnSecondaryVariant = p.ink3,
        background = p.canvas,
        onBackground = p.ink,
        onBackgroundVariant = p.ink2,
        surface = p.surface1,
        onSurface = p.ink,
        surfaceVariant = p.surface2,
        onSurfaceSecondary = p.ink2,
        onSurfaceVariantSummary = p.ink3,
        onSurfaceVariantActions = p.ink2,
        disabledOnSurface = p.ink3,
        surfaceContainer = p.surface1,
        onSurfaceContainer = p.ink,
        onSurfaceContainerVariant = p.ink2,
        surfaceContainerHigh = p.surface2,
        onSurfaceContainerHigh = p.ink,
        surfaceContainerHighest = p.surface2,
        onSurfaceContainerHighest = p.ink,
        outline = p.hairlineStrong,
        dividerLine = p.hairline,
        windowDimming = p.scrim,
        sliderKeyPoint = p.accent,
        sliderKeyPointForeground = p.onAccent,
        sliderBackground = p.surface2,
    )
}

/** SaltUI 控件读取的配色：与 Linear 色板同源，让 SaltUI 卡片/列表融入整体表面层级。 */
private fun linearSaltColors(p: LinearPalette): SaltColors = SaltColors(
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

private val linearSaltDynamicColors = SaltDynamicColors(
    light = linearSaltColors(LinearLight),
    dark = linearSaltColors(LinearDark),
)

/**
 * 应用主题：Linear 暗色 / 亮色，跟随 `settings.themeMode`（跟随系统 / 浅色 / 深色）。
 * 旧 `dynamicColor` 字段继续持久化但不再覆盖 Linear 色板。
 *
 * SaltUI 负责页面表面与卡片材质，Miuix 负责控件配色与原生动效；两套主题共用同一份
 * Linear 色板，避免控件与容器出现两套灰度。
 */
@Composable
fun QraftTheme(settings: AppSettings, content: @Composable () -> Unit) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (settings.themeMode) {
        ThemeMode.System -> systemDark
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val palette = if (dark) LinearDark else LinearLight
    Linear.scheme = palette
    PlatformAppearance(dark = dark)
    val colors = remember(dark) { linearMiuixColors(palette, dark) }
    val saltConfigs = remember(dark) { SaltConfigs.default(isDarkTheme = dark) }
    if (Linear.scheme !== palette) Linear.scheme = palette
    SaltTheme(configs = saltConfigs, dynamicColors = linearSaltDynamicColors) {
        MiuixTheme(colors) {
            content()
        }
    }
}

/** 兼容旧调用的品牌色别名；值与 Linear.Accent 一致。 */
val QraftBrand = Linear.Accent
