package cn.wait.qraft.mobile.core

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

sealed interface Screen {
    data object Home : Screen
    data class Tool(val id: String) : Screen
    data object Settings : Screen
    data object ThemeSettings : Screen
    data object About : Screen
    data object Changelog : Screen
    data object Extensions : Screen
}

enum class HomeTab { Home, Favorites, Recent, Settings }

/**
 * 单 Activity、单返回栈的界面状态。
 *
 * 不引入第三方导航库：移动端只有「首页 → 工具/设置/关于」两级，
 * List<Screen> 足以表达返回语义，也便于测试与恢复。
 */
class QraftState(private val store: KeyValueStore) {
    private val settingsRepository = SettingsRepository(store)

    var settings by mutableStateOf(settingsRepository.load())
        private set

    var favorites by mutableStateOf(loadSet(KEY_FAVORITES, DEFAULT_FAVORITES))
        private set

    var recents by mutableStateOf(loadList(KEY_RECENTS))
        private set

    var query by mutableStateOf("")
    var selectedCategory by mutableStateOf<ToolCategory?>(null)
    var activeTab by mutableStateOf(HomeTab.Home)

    val screens = mutableStateListOf<Screen>(Screen.Home)
    val current: Screen get() = screens.last()

    var showSearch by mutableStateOf(false)

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        settings = transform(settings)
        settingsRepository.save(settings)
    }

    fun openTool(id: String) {
        val tool = toolById(id) ?: return
        if (tool.isSpecial) return
        recents = (listOf(id) + recents.filterNot { it == id }).take(MAX_RECENTS)
        store.putString(KEY_RECENTS, recents.joinToString(","))
        screens.add(Screen.Tool(id))
    }

    fun open(screen: Screen) {
        screens.add(screen)
    }

    fun back(): Boolean {
        if (screens.size <= 1) return false
        screens.removeAt(screens.lastIndex)
        return true
    }

    fun home() {
        while (screens.size > 1) screens.removeAt(screens.lastIndex)
        activeTab = HomeTab.Home
    }

    fun toggleFavorite(id: String) {
        val tool = toolById(id) ?: return
        if (tool.isSpecial) return
        favorites = if (id in favorites) favorites - id else favorites + id
        store.putString(KEY_FAVORITES, favorites.joinToString(","))
    }

    fun clearRecents() {
        recents = emptyList()
        store.putString(KEY_RECENTS, "")
    }

    fun resetFavorites() {
        favorites = DEFAULT_FAVORITES
        store.putString(KEY_FAVORITES, favorites.joinToString(","))
    }

    private fun loadSet(key: String, fallback: Set<String>): Set<String> {
        val raw = store.getString(key) ?: return fallback
        // 兼容旧版本或外部写入的脏数据：丢弃已不存在的 toolId 与特殊页面 id。
        return raw.split(',').map { it.trim() }
            .filter { id -> id.isNotEmpty() && toolById(id)?.isSpecial == false }
            .toSet()
    }

    private fun loadList(key: String): List<String> {
        val raw = store.getString(key) ?: return emptyList()
        return raw.split(',').map { it.trim() }
            .filter { id -> id.isNotEmpty() && toolById(id)?.isSpecial == false }
            .distinct()
            .take(MAX_RECENTS)
    }

    private companion object {
        const val KEY_FAVORITES = "favorites"
        const val KEY_RECENTS = "recents"
        const val MAX_RECENTS = 12
        val DEFAULT_FAVORITES = setOf("base64_codec", "json_formatter", "hash_calculator", "qrcode_tool")
    }
}

@Composable
expect fun PlatformBackHandler(enabled: Boolean, onBack: () -> Unit)

/** 应用外观切换后同步系统状态栏/导航栏图标明暗（Android 实现，桌面端可 no-op）。 */
@Composable
expect fun PlatformAppearance(dark: Boolean)

/** Android 13+ 支持栏背景模糊；低版本禁用该开关。 */
expect fun barBlurSupported(): Boolean

/** Android 10+ 支持系统预定义触感效果；低版本不展示触感兼容模式开关。 */
expect fun hapticCompatSupported(): Boolean

/** 应用统一的触感反馈入口，按设置选择系统默认反馈或自定义振动强度。 */
interface QraftHapticController {
    fun perform(strength: HapticStrength, customHaptics: Boolean, reverseHaptics: Boolean)
}

@Composable
expect fun rememberQraftHapticController(): QraftHapticController
