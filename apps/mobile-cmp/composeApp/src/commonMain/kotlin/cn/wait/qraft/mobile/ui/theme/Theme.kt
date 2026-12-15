package cn.wait.qraft.mobile.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import com.moriafly.salt.ui.SaltConfigs
import com.moriafly.salt.ui.SaltTheme
import cn.wait.qraft.mobile.core.AppSettings
import cn.wait.qraft.mobile.core.ThemeMode
import top.yukonga.miuix.kmp.theme.ColorSchemeMode
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.theme.ThemeController

/** Qraft 品牌种子色：靛蓝，用于动态取色不可用时的语义强调。 */
val QraftBrand = Color(0xFF3D6AF2)

/**
 * Miuix 提供控件与动效，SaltUI 提供主题与材质；两者嵌套顺序固定为
 * SaltTheme 外层、MiuixTheme 内层，避免 SaltUI 的 Surface 覆盖 Miuix 颜色。
 */
@Composable
fun QraftTheme(settings: AppSettings, content: @Composable () -> Unit) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (settings.themeMode) {
        ThemeMode.System -> systemDark
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val controller = remember(settings.themeMode, settings.dynamicColor, systemDark) {
        ThemeController(
            colorSchemeMode = if (settings.dynamicColor) {
                ColorSchemeMode.MonetSystem
            } else {
                ColorSchemeMode.System
            },
            keyColor = QraftBrand,
            isDark = when (settings.themeMode) {
                ThemeMode.System -> null
                else -> dark
            },
        )
    }

    SaltTheme(configs = SaltConfigs.default(isDarkTheme = dark)) {
        MiuixTheme(controller = controller) {
            content()
        }
    }
}

/** 分类强调色：用于图标磁贴与分类标识，不参与控件状态色。 */
fun categoryAccent(key: String): Color = when (key) {
    "encoder" -> Color(0xFF3D6AF2)
    "tester" -> Color(0xFF9B51E0)
    "formatter" -> Color(0xFF219653)
    "generator" -> Color(0xFFF2994A)
    "graphic" -> Color(0xFFEB5757)
    "editor" -> Color(0xFF2D9CDB)
    "text" -> Color(0xFF6C63FF)
    "converter" -> Color(0xFF00A3A3)
    else -> QraftBrand
}
