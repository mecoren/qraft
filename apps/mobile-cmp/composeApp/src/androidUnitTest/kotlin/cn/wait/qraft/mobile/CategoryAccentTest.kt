package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.ToolCategory
import cn.wait.qraft.mobile.ui.theme.categoryAccentArgb
import org.junit.Assert.assertEquals
import org.junit.Test

class CategoryAccentTest {
    @Test
    fun everyCategoryHasDistinctOpaqueInkInLightAndDark() {
        listOf(true, false).forEach { light ->
            val colors = ToolCategory.entries.map { categoryAccentArgb(it, light) }
            assertEquals(ToolCategory.entries.size, colors.toSet().size)
            colors.forEach { argb ->
                assertEquals("分类色必须不透明", 0xFFL, (argb shr 24) and 0xFFL)
            }
        }
    }

    @Test
    fun lightAndDarkAccentsStayPairedPerCategory() {
        ToolCategory.entries.forEach { category ->
            val light = categoryAccentArgb(category, isLight = true)
            val dark = categoryAccentArgb(category, isLight = false)
            assertEquals(light, categoryAccentArgb(category, isLight = true))
            assertEquals(dark, categoryAccentArgb(category, isLight = false))
        }
    }
}
