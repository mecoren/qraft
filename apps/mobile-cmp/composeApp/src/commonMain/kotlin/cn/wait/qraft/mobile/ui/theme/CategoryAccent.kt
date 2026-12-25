package cn.wait.qraft.mobile.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import cn.wait.qraft.mobile.core.ToolCategory

/** 分类识别色：内容色 + 同色系淡底，随明暗外观切换并在各页面复用。 */
data class CategoryAccent(val ink: Color, val soft: Color)

private val LightCategoryArgb: Map<ToolCategory, Long> = mapOf(
    ToolCategory.Encoder to 0xFF1B5FC9,
    ToolCategory.Tester to 0xFF6B3FC4,
    ToolCategory.Formatter to 0xFF0B6E6E,
    ToolCategory.Generator to 0xFF96590A,
    ToolCategory.Graphic to 0xFFB42A5C,
    ToolCategory.Editor to 0xFF3B4DB5,
    ToolCategory.Text to 0xFF1F7A3E,
    ToolCategory.Converter to 0xFFA84A0B,
)

private val DarkCategoryArgb: Map<ToolCategory, Long> = mapOf(
    ToolCategory.Encoder to 0xFF8FBAFF,
    ToolCategory.Tester to 0xFFC9B2FF,
    ToolCategory.Formatter to 0xFF7FE0DC,
    ToolCategory.Generator to 0xFFFFD07A,
    ToolCategory.Graphic to 0xFFFF9DBB,
    ToolCategory.Editor to 0xFFA9B4FF,
    ToolCategory.Text to 0xFF8FE0A8,
    ToolCategory.Converter to 0xFFFFB98A,
)

/** 分类内容色（ARGB），纯函数便于单测校验明暗两套识别色互不重复。 */
fun categoryAccentArgb(category: ToolCategory, isLight: Boolean): Long =
    (if (isLight) LightCategoryArgb else DarkCategoryArgb).getValue(category)

fun categoryAccentOf(category: ToolCategory, isLight: Boolean): CategoryAccent {
    val ink = Color(categoryAccentArgb(category, isLight))
    return CategoryAccent(ink = ink, soft = ink.copy(alpha = if (isLight) 0.12f else 0.18f))
}

/** 读取当前 Linear 外观下的分类识别色；外观切换时自动重组。 */
@Composable
fun categoryAccent(category: ToolCategory): CategoryAccent {
    val palette = Linear.scheme
    return remember(category, palette) { categoryAccentOf(category, palette.isLight) }
}
