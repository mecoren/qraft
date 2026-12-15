package cn.wait.qraft.mobile.core

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

enum class AppLanguage(val tag: String) {
    Zh("zh-CN"),
    En("en-US"),
}

enum class ThemeMode { System, Light, Dark }

data class AppSettings(
    val themeMode: ThemeMode = ThemeMode.System,
    val language: AppLanguage = AppLanguage.Zh,
    val dynamicColor: Boolean = true,
)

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
        val dynamic = store.getString(KEY_DYNAMIC_COLOR)?.toBooleanStrictOrNull() ?: true
        return AppSettings(theme, language, dynamic)
    }

    fun save(settings: AppSettings) {
        store.putString(KEY_THEME, settings.themeMode.name)
        store.putString(KEY_LANGUAGE, settings.language.name)
        store.putString(KEY_DYNAMIC_COLOR, settings.dynamicColor.toString())
    }

    private companion object {
        const val KEY_THEME = "settings.theme"
        const val KEY_LANGUAGE = "settings.language"
        const val KEY_DYNAMIC_COLOR = "settings.dynamicColor"
    }
}
