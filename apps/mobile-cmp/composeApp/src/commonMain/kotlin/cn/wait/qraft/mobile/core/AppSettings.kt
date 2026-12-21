package cn.wait.qraft.mobile.core

/**
 * 外观与语言设置。
 *
 * 主题种子色、调色风格、纯黑背景与顶/底栏样式沿用统一的持久化 schema；
 * 早期版本的 `settings.dynamicColor` 键在读取时仍被兼容为 [materialYou]。
 */
enum class AppLanguage(val tag: String) {
    Zh("zh-CN"),
    En("en-US"),
}

enum class ThemeMode { System, Light, Dark }

/** 触感强度；数值与效果沿用统一的映射，兼容模式使用备用预定义效果。 */
enum class HapticStrength(
    val durationMs: Long,
    val standardEffect: Int,
    val compatibleEffect: Int,
    val labelZh: String,
    val labelEn: String,
) {
    Light(6L, 2, 5, "轻", "Light"),
    Medium(10L, 0, 0, "标准", "Standard"),
    Strong(16L, 5, 2, "强", "Strong"),
    ;

    fun predefinedEffect(compatibilityMode: Boolean): Int =
        if (compatibilityMode) compatibleEffect else standardEffect

    fun label(language: AppLanguage): String = if (language == AppLanguage.En) labelEn else labelZh
}

/** 主题种子色；[seedArgb] 为 null 表示使用 Miuix 原生明暗色板或自定义色值。 */
enum class ThemeType(
    val seedArgb: Long?,
    val labelZh: String,
    val labelEn: String,
) {
    Default(null, "默认", "Default"),
    Red(0xFFF44336, "红色", "Red"),
    Pink(0xFFE91E63, "粉色", "Pink"),
    Purple(0xFF9C27B0, "紫色", "Purple"),
    Indigo(0xFF3F51B5, "靛蓝", "Indigo"),
    Blue(0xFF2196F3, "蓝色", "Blue"),
    LightBlue(0xFF03A9F4, "浅蓝", "Light blue"),
    Cyan(0xFF00BCD4, "青色", "Cyan"),
    Teal(0xFF009688, "蓝绿", "Teal"),
    Green(0xFF4FAF50, "绿色", "Green"),
    LightGreen(0xFF8BC3A4, "浅绿", "Light green"),
    Lime(0xFFCDDC39, "酸橙", "Lime"),
    Yellow(0xFFFFEB3B, "黄色", "Yellow"),
    Amber(0xFFFFC107, "琥珀", "Amber"),
    Orange(0xFFFF9800, "橙色", "Orange"),
    DeepOrange(0xFFFF5722, "深橙", "Deep orange"),
    Brown(0xFF795548, "棕色", "Brown"),
    BlueGrey(0xFF607D8F, "蓝灰", "Blue grey"),
    Sakura(0xFFFF9CA8, "樱花", "Sakura"),
    Custom(null, "自定义", "Custom"),
    ;

    fun label(language: AppLanguage): String = if (language == AppLanguage.En) labelEn else labelZh
}

/** 调色风格，顺序与持久化索引一一对应。 */
enum class PaletteStyleOption(
    val labelZh: String,
    val labelEn: String,
) {
    TonalSpot("色调聚焦", "Tonal spot"),
    Neutral("中性", "Neutral"),
    Vibrant("鲜艳", "Vibrant"),
    Expressive("表现力", "Expressive"),
    Rainbow("彩虹", "Rainbow"),
    FruitSalad("水果沙拉", "Fruit salad"),
    Monochrome("单色", "Monochrome"),
    Fidelity("忠实", "Fidelity"),
    Content("内容", "Content"),
    ;

    fun label(language: AppLanguage): String = if (language == AppLanguage.En) labelEn else labelZh
}

enum class TopBarStyle(val labelZh: String, val labelEn: String) {
    Classic("经典", "Classic"),
    ClassicContour("经典轮廓", "Classic contour"),
    Os4("OS4", "OS4"),
    ;

    fun label(language: AppLanguage): String = if (language == AppLanguage.En) labelEn else labelZh
}

enum class BottomBarStyle(val labelZh: String, val labelEn: String) {
    Classic("经典", "Classic"),
    Floating("悬浮", "Floating"),
    Os4("OS4", "OS4"),
    LiquidGlass("液态玻璃", "Liquid glass"),
    ;

    fun label(language: AppLanguage): String = if (language == AppLanguage.En) labelEn else labelZh
}

data class AppSettings(
    val themeMode: ThemeMode = ThemeMode.System,
    val language: AppLanguage = AppLanguage.Zh,
    val materialYou: Boolean = false,
    val themeType: ThemeType = ThemeType.Default,
    val customSeedColor: String = "",
    val paletteStyle: Int = 0,
    val pureBlack: Boolean = false,
    val dimImages: Boolean = true,
    val blurBars: Boolean = true,
    val fontScale: Float = 1f,
    val contentScale: Float = 1f,
    val predictiveBack: Boolean = true,
    val hapticFeedback: Boolean = true,
    val customHaptics: Boolean = false,
    val hapticStrength: HapticStrength = HapticStrength.Medium,
    val reverseHapticEffects: Boolean = false,
    val topBarStyle: TopBarStyle = TopBarStyle.Os4,
    val bottomBarStyle: BottomBarStyle = BottomBarStyle.Os4,
) {
    companion object {
        const val DEFAULT_SEED_HEX = "6650A4"
        const val MIN_SCALE = 0.8f
        const val MAX_SCALE = 1.3f
    }
}

/** 跨平台键值存储；Android 实现落在 SharedPreferences，桌面端可换 Preferences。 */
interface KeyValueStore {
    fun getString(key: String): String?
    fun putString(key: String, value: String?)
}

expect fun platformStore(): KeyValueStore

class SettingsRepository(private val store: KeyValueStore) {
    fun load(): AppSettings {
        val theme = runCatching {
            ThemeMode.valueOf(store.getString(KEY_THEME) ?: ThemeMode.System.name)
        }.getOrDefault(ThemeMode.System)
        val language = runCatching {
            AppLanguage.valueOf(store.getString(KEY_LANGUAGE) ?: AppLanguage.Zh.name)
        }.getOrDefault(AppLanguage.Zh)
        // 旧版本以 dynamicColor 保存同一语义，读取时继续兼容。
        val materialYou = (store.getString(KEY_MATERIAL_YOU) ?: store.getString(KEY_DYNAMIC_COLOR))
            ?.toBooleanStrictOrNull() ?: false
        val themeType = runCatching {
            ThemeType.valueOf(store.getString(KEY_THEME_TYPE) ?: ThemeType.Default.name)
        }.getOrDefault(ThemeType.Default)
        val customSeed = store.getString(KEY_CUSTOM_SEED)
            ?.trim()
            ?.removePrefix("#")
            ?.takeIf { value ->
                value.length == 6 && value.all { ch -> ch in '0'..'9' || ch.lowercaseChar() in 'a'..'f' }
            }
            .orEmpty()
        val paletteStyle = (store.getString(KEY_PALETTE_STYLE)?.toIntOrNull() ?: 0)
            .coerceIn(0, PaletteStyleOption.entries.lastIndex)
        val pureBlack = store.getString(KEY_PURE_BLACK)?.toBooleanStrictOrNull() ?: false
        val dimImages = store.getString(KEY_DIM_IMAGES)?.toBooleanStrictOrNull() ?: true
        // 栏模糊默认开启后，旧版本保存的 false 来自旧默认值，首次读取时按新默认升级。
        val blurBars = if (store.getString(KEY_BLUR_BARS_SCHEMA) == "1") {
            store.getString(KEY_BLUR_BARS)?.toBooleanStrictOrNull() ?: true
        } else {
            true
        }
        val fontScale = store.getString(KEY_FONT_SCALE)?.toFloatOrNull()
            ?.takeIf { it.isFinite() }
            ?.coerceIn(AppSettings.MIN_SCALE, AppSettings.MAX_SCALE) ?: 1f
        val contentScale = store.getString(KEY_CONTENT_SCALE)?.toFloatOrNull()
            ?.takeIf { it.isFinite() }
            ?.coerceIn(AppSettings.MIN_SCALE, AppSettings.MAX_SCALE) ?: 1f
        val predictiveBack = store.getString(KEY_PREDICTIVE_BACK)?.toBooleanStrictOrNull() ?: true
        val hapticFeedback = store.getString(KEY_HAPTIC)?.toBooleanStrictOrNull() ?: true
        val customHaptics = store.getString(KEY_CUSTOM_HAPTICS)?.toBooleanStrictOrNull() ?: false
        val hapticStrength = runCatching {
            HapticStrength.valueOf(store.getString(KEY_HAPTIC_STRENGTH) ?: HapticStrength.Medium.name)
        }.getOrDefault(HapticStrength.Medium)
        val reverseHapticEffects = store.getString(KEY_REVERSE_HAPTIC)?.toBooleanStrictOrNull() ?: false
        val topBar = runCatching {
            TopBarStyle.valueOf(store.getString(KEY_TOP_BAR) ?: TopBarStyle.Os4.name)
        }.getOrDefault(TopBarStyle.Os4)
        val bottomBar = runCatching {
            BottomBarStyle.valueOf(store.getString(KEY_BOTTOM_BAR) ?: BottomBarStyle.Os4.name)
        }.getOrDefault(BottomBarStyle.Os4)
        return AppSettings(
            themeMode = theme,
            language = language,
            materialYou = materialYou,
            themeType = themeType,
            customSeedColor = customSeed,
            paletteStyle = paletteStyle,
            pureBlack = pureBlack,
            dimImages = dimImages,
            blurBars = blurBars,
            fontScale = fontScale,
            contentScale = contentScale,
            predictiveBack = predictiveBack,
            hapticFeedback = hapticFeedback,
            customHaptics = customHaptics,
            hapticStrength = hapticStrength,
            reverseHapticEffects = reverseHapticEffects,
            topBarStyle = topBar,
            bottomBarStyle = bottomBar,
        )
    }

    fun save(settings: AppSettings) {
        store.putString(KEY_THEME, settings.themeMode.name)
        store.putString(KEY_LANGUAGE, settings.language.name)
        store.putString(KEY_MATERIAL_YOU, settings.materialYou.toString())
        store.putString(KEY_DYNAMIC_COLOR, settings.materialYou.toString())
        store.putString(KEY_THEME_TYPE, settings.themeType.name)
        store.putString(KEY_CUSTOM_SEED, settings.customSeedColor)
        store.putString(KEY_PALETTE_STYLE, settings.paletteStyle.toString())
        store.putString(KEY_PURE_BLACK, settings.pureBlack.toString())
        store.putString(KEY_DIM_IMAGES, settings.dimImages.toString())
        store.putString(KEY_BLUR_BARS, settings.blurBars.toString())
        store.putString(KEY_BLUR_BARS_SCHEMA, "1")
        store.putString(KEY_FONT_SCALE, settings.fontScale.toString())
        store.putString(KEY_CONTENT_SCALE, settings.contentScale.toString())
        store.putString(KEY_PREDICTIVE_BACK, settings.predictiveBack.toString())
        store.putString(KEY_HAPTIC, settings.hapticFeedback.toString())
        store.putString(KEY_CUSTOM_HAPTICS, settings.customHaptics.toString())
        store.putString(KEY_HAPTIC_STRENGTH, settings.hapticStrength.name)
        store.putString(KEY_REVERSE_HAPTIC, settings.reverseHapticEffects.toString())
        store.putString(KEY_TOP_BAR, settings.topBarStyle.name)
        store.putString(KEY_BOTTOM_BAR, settings.bottomBarStyle.name)
    }

    private companion object {
        const val KEY_THEME = "settings.theme"
        const val KEY_LANGUAGE = "settings.language"
        const val KEY_MATERIAL_YOU = "settings.materialYou"
        const val KEY_DYNAMIC_COLOR = "settings.dynamicColor"
        const val KEY_THEME_TYPE = "settings.themeType"
        const val KEY_CUSTOM_SEED = "settings.customSeedColor"
        const val KEY_PALETTE_STYLE = "settings.paletteStyle"
        const val KEY_PURE_BLACK = "settings.pureBlack"
        const val KEY_DIM_IMAGES = "settings.dimImages"
        const val KEY_BLUR_BARS = "settings.blurBars"
        const val KEY_BLUR_BARS_SCHEMA = "settings.blurBarsSchema"
        const val KEY_FONT_SCALE = "settings.fontScale"
        const val KEY_CONTENT_SCALE = "settings.contentScale"
        const val KEY_PREDICTIVE_BACK = "settings.predictiveBack"
        const val KEY_HAPTIC = "settings.hapticFeedback"
        const val KEY_CUSTOM_HAPTICS = "settings.customHaptics"
        const val KEY_HAPTIC_STRENGTH = "settings.hapticStrength"
        const val KEY_REVERSE_HAPTIC = "settings.reverseHapticEffects"
        const val KEY_TOP_BAR = "settings.topBarStyle"
        const val KEY_BOTTOM_BAR = "settings.bottomBarStyle"
    }
}
