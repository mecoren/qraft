package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.AppInfo
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Screen
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.ThemeMode
import cn.wait.qraft.mobile.core.ThemeType
import cn.wait.qraft.mobile.ui.components.ConfirmDialog
import cn.wait.qraft.mobile.ui.components.QraftIcons
import cn.wait.qraft.mobile.ui.components.QraftScaffold
import cn.wait.qraft.mobile.ui.components.QraftToolbarIconButton
import cn.wait.qraft.mobile.ui.components.QraftTopBar
import top.yukonga.miuix.kmp.basic.Icon

/** 独立设置页（带返回顶栏），用于从其他页面跳转进入。 */
@Composable
fun SettingsScreen(state: QraftState, strings: Strings) {
    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = strings.t("设置", "Settings"),
                navigationIcon = {
                    QraftToolbarIconButton(onClick = { state.back() }) {
                        Icon(
                            imageVector = QraftIcons.chevronBackward,
                            contentDescription = strings.t("返回", "Back"),
                            modifier = Modifier.size(24.dp),
                        )
                    }
                },
            )
        },
    ) { padding ->
        SettingsBody(
            state = state,
            strings = strings,
            contentPadding = PaddingValues(
                top = padding.calculateTopPadding(),
                bottom = padding.calculateBottomPadding() + 24.dp,
            ),
        )
    }
}

/** 设置列表内容；根页签与独立设置页共用同一份分组卡片布局。 */
@Composable
fun SettingsContent(
    state: QraftState,
    strings: Strings,
    embedded: Boolean,
    contentPadding: PaddingValues = PaddingValues(bottom = if (embedded) 112.dp else 24.dp),
) {
    SettingsBody(state = state, strings = strings, contentPadding = contentPadding)
}

@Composable
private fun SettingsBody(
    state: QraftState,
    strings: Strings,
    contentPadding: PaddingValues,
) {
    val settings = state.settings
    var confirm by remember { mutableStateOf<String?>(null) }
    PreferenceSpacing(horizontal = 12.dp, spacing = 12.dp) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = contentPadding,
        ) {
            item {
                PreferenceGroup(title = strings.t("个性化", "Personalization")) {
                    SelectionListItem(
                        title = strings.t("界面语言", "Interface language"),
                        value = settings.language,
                        selections = listOf(
                            SelectionItem("简体中文", AppLanguage.Zh),
                            SelectionItem("English", AppLanguage.En),
                        ),
                        leadingImageVector = QraftIcons.translate,
                        onSelected = { language ->
                            state.updateSettings { it.copy(language = language) }
                        },
                    )
                    BasicListItem(
                        headlineText = strings.t("主题设置", "Theme settings"),
                        supportingText = appearanceSummary(state, strings),
                        leadingImageVector = QraftIcons.theme,
                        onClick = { state.open(Screen.ThemeSettings) },
                    )
                }
            }
            item {
                PreferenceGroup(title = strings.t("数据", "Data")) {
                    BasicListItem(
                        headlineText = strings.t("清空最近使用", "Clear recent history"),
                        supportingText = strings.t("${state.recents.size} 条记录", "${state.recents.size} entries"),
                        leadingImageVector = QraftIcons.delete,
                        onClick = { confirm = "clear" },
                    )
                    BasicListItem(
                        headlineText = strings.t("恢复默认收藏", "Restore default favorites"),
                        supportingText = strings.t(
                            "重置为 Base64、JSON、哈希、二维码",
                            "Reset to Base64, JSON, Hash, QR",
                        ),
                        leadingImageVector = QraftIcons.reset,
                        onClick = { confirm = "reset" },
                    )
                    BasicListItem(
                        headlineText = strings.t("管理扩展", "Manage extensions"),
                        supportingText = strings.t(
                            "查看扩展能力与移动端支持状态",
                            "Inspect extension capabilities and mobile support",
                        ),
                        leadingImageVector = QraftIcons.more,
                        onClick = { state.open(Screen.Extensions) },
                    )
                }
            }
            item {
                PreferenceGroup(title = strings.t("关于", "About")) {
                    BasicListItem(
                        headlineText = strings.t("更新日志", "Changelog"),
                        supportingText = strings.t("查看各版本新增、修复与变更", "Browse what changed in each release"),
                        leadingImageVector = QraftIcons.document,
                        onClick = { state.open(Screen.Changelog) },
                    )
                    BasicListItem(
                        headlineText = "Qraft",
                        supportingText = strings.t(
                            "版本 ${AppInfo.VERSION_NAME}",
                            "Version ${AppInfo.VERSION_NAME}",
                        ),
                        leadingImageVector = QraftIcons.info,
                        onClick = { state.open(Screen.About) },
                    )
                }
            }
        }
    }
    when (confirm) {
        "clear" -> ConfirmDialog(
            title = strings.t("清空最近使用？", "Clear recent history?"),
            body = strings.t(
                "将移除最近使用记录，收藏与设置不受影响。",
                "Recent history will be cleared; favorites and settings are kept.",
            ),
            confirmText = strings.t("清空", "Clear"),
            dismissText = strings.t("取消", "Cancel"),
            onConfirm = {
                state.clearRecents()
                confirm = null
            },
            onDismiss = { confirm = null },
        )
        "reset" -> ConfirmDialog(
            title = strings.t("恢复默认收藏？", "Restore default favorites?"),
            body = strings.t(
                "当前收藏列表将重置为 Base64、JSON、哈希与二维码。",
                "Your favorites will be reset to Base64, JSON, Hash and QR.",
            ),
            confirmText = strings.t("恢复默认", "Restore"),
            dismissText = strings.t("取消", "Cancel"),
            onConfirm = {
                state.resetFavorites()
                confirm = null
            },
            onDismiss = { confirm = null },
        )
    }
}

private fun appearanceSummary(state: QraftState, strings: Strings): String {
    val settings = state.settings
    val language = settings.language
    val color = when {
        settings.materialYou -> strings.t("系统主题色", "System theme color")
        else -> settings.themeType.label(language)
    }
    val mode = when (settings.themeMode) {
        ThemeMode.System -> strings.t("跟随系统", "Follow system")
        ThemeMode.Light -> strings.t("浅色", "Light")
        ThemeMode.Dark -> strings.t("深色", "Dark")
    }
    val seedNote = if (!settings.materialYou && settings.themeType == ThemeType.Custom) {
        " #${settings.customSeedColor}"
    } else {
        ""
    }
    return "$color$seedNote · $mode"
}
