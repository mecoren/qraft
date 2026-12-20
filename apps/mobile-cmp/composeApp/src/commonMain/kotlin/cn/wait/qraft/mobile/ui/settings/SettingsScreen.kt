package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppInfo
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Screen
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.TOOL_ONLY_CATALOG
import cn.wait.qraft.mobile.core.ThemeMode
import cn.wait.qraft.mobile.ui.components.ConfirmDialog
import cn.wait.qraft.mobile.ui.components.DividerLine
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun SettingsScreen(state: QraftState, strings: Strings) {
    Column(Modifier.fillMaxSize().background(Linear.Canvas)) {
        PageTopBar(
            title = strings.t("设置", "Settings"),
            onBack = { state.back() },
            backDescription = strings.t("返回", "Back"),
        )
        SettingsContent(state, strings, embedded = false)
    }
}

@Composable
fun SettingsContent(state: QraftState, strings: Strings, embedded: Boolean) {
    val settings = state.settings
    var confirm by remember { mutableStateOf<String?>(null) }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
            start = Linear.Gutter,
            end = Linear.Gutter,
            top = if (embedded) 12.dp else 4.dp,
            bottom = if (embedded) 112.dp else 28.dp,
        ),
    ) {
        if (embedded) {
            item {
                Box(
                    modifier = Modifier.fillMaxWidth().height(48.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = strings.t("设置", "Settings"),
                        style = Linear.Title.copy(fontSize = 18.sp),
                        color = Linear.Ink,
                    )
                }
            }
        }
        item {
            WorkspaceIdentity(strings)
        }
        item {
            SettingsSectionLabel(strings.t("外观", "Appearance"))
            LinearThemePanel(state, strings)
        }
        item {
            SettingsSectionLabel(strings.t("语言", "Language"))
            QraftCard(
                modifier = Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        text = strings.t("界面语言", "Interface language"),
                        style = Linear.Body,
                        color = Linear.Ink,
                        modifier = Modifier.weight(1f),
                    )
                    OptionChips(
                        options = listOf("简体中文", "English"),
                        selectedIndex = if (settings.language == AppLanguage.Zh) 0 else 1,
                        onSelect = { index ->
                            state.updateSettings {
                                it.copy(language = if (index == 0) AppLanguage.Zh else AppLanguage.En)
                            }
                        },
                        modifier = Modifier.weight(1.4f),
                    )
                }
            }
        }
        item {
            SettingsSectionLabel(strings.t("数据", "Data"))
            QraftCard(
                modifier = Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
            ) {
                SettingActionRow(
                    title = strings.t("清空最近使用", "Clear recent history"),
                    subtitle = strings.t("${state.recents.size} 条记录", "${state.recents.size} entries"),
                    icon = QIconKind.Trash,
                ) { confirm = "clear" }
                DividerLine(startIndent = 34.dp)
                SettingActionRow(
                    title = strings.t("恢复默认收藏", "Restore default favorites"),
                    subtitle = strings.t("重置为 Base64、JSON、哈希、二维码", "Reset to Base64, JSON, Hash, QR"),
                    icon = QIconKind.Refresh,
                ) { confirm = "reset" }
                DividerLine(startIndent = 34.dp)
                SettingActionRow(
                    title = strings.t("管理扩展", "Manage extensions"),
                    subtitle = strings.t("查看扩展能力与移动端支持状态", "Inspect extension capabilities and mobile support"),
                    icon = QIconKind.More,
                ) { state.open(Screen.Extensions) }
            }
        }
        item {
            SettingsSectionLabel(strings.t("关于", "About"))
            QraftCard(
                modifier = Modifier.fillMaxWidth(),
                onClick = { state.open(Screen.About) },
                contentPadding = PaddingValues(16.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(Linear.RowIconShape)
                            .background(Linear.AccentSoft),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("Q", style = Linear.Meta, color = Linear.AccentInk)
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text("Qraft", style = Linear.Title, color = Linear.Ink)
                        Text(
                            strings.t("版本 ${AppInfo.VERSION_NAME}", "Version ${AppInfo.VERSION_NAME}"),
                            style = Linear.Caption,
                            color = Linear.Ink2,
                        )
                    }
                    Text(
                        text = strings.t("关于", "About"),
                        style = Linear.Meta,
                        color = Linear.AccentInk,
                    )
                    QIcon(QIconKind.ChevronRight, Linear.Ink3, size = 14.dp)
                }
            }
        }
    }
    when (confirm) {
        "clear" -> ConfirmDialog(
            title = strings.t("清空最近使用？", "Clear recent history?"),
            body = strings.t("将移除最近使用记录，收藏与设置不受影响。", "Recent history will be cleared; favorites and settings are kept."),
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
            body = strings.t("当前收藏列表将重置为 Base64、JSON、哈希与二维码。", "Your favorites will be reset to Base64, JSON, Hash and QR."),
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

/** 身份头：40pt 品牌方块 + 名称 + 工作区副文；不单独放一个大「我的」标题。 */
@Composable
private fun WorkspaceIdentity(strings: Strings) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(Linear.RowIconShape)
                .background(Linear.AccentSoft),
            contentAlignment = Alignment.Center,
        ) {
            Text("Q", style = Linear.Title, color = Linear.AccentInk)
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text("Qraft", style = Linear.Title, color = Linear.Ink)
            Text(
                text = strings.t(
                    "本地优先 · ${TOOL_ONLY_CATALOG.size} 个工具",
                    "Local-first · ${TOOL_ONLY_CATALOG.size} tools",
                ),
                style = Linear.MetaSmall,
                color = Linear.Ink2,
            )
        }
    }
}

@Composable
private fun SettingsSectionLabel(text: String) {
    Text(
        text = text,
        style = Linear.Meta,
        color = Linear.Ink3,
        modifier = Modifier.padding(start = 4.dp, top = Linear.GroupGap, bottom = 8.dp),
    )
}

/** 外观：Miuix 原生色板按「跟随系统 / 浅色 / 深色」切换，并实时展示当前色板。 */
@Composable
private fun LinearThemePanel(state: QraftState, strings: Strings) {
    val settings = state.settings
    val title = when {
        settings.themeMode == ThemeMode.Light -> strings.t("亮色", "Light")
        settings.themeMode == ThemeMode.Dark -> strings.t("暗色", "Dark")
        Linear.isLight -> strings.t("跟随系统 · 亮色", "System · Light")
        else -> strings.t("跟随系统 · 暗色", "System · Dark")
    }
    val subtitle = if (Linear.isLight) {
        strings.t(
            "Miuix 原生浅色 · #F7F7F7 画布 · 白卡容器",
            "Native Miuix light · #F7F7F7 canvas · white cards",
        )
    } else {
        strings.t(
            "Miuix 原生暗色 · #101010 画布 · 抬升容器",
            "Native Miuix dark · #101010 canvas · elevated containers",
        )
    }

    QraftCard(Modifier.fillMaxWidth()) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(Linear.Canvas, Linear.Surface2, Linear.Ink2, Linear.Accent).forEach { color ->
                        Box(
                            Modifier
                                .size(14.dp)
                                .clip(Linear.RowIconShape)
                                .background(color)
                                .border(1.dp, Linear.Hairline, Linear.RowIconShape),
                        )
                    }
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(title, style = Linear.BodyMedium, color = Linear.Ink)
                    Text(subtitle, style = Linear.Caption, color = Linear.Ink2)
                }
            }
            OptionChips(
                options = listOf(
                    strings.t("跟随系统", "System"),
                    strings.t("浅色", "Light"),
                    strings.t("深色", "Dark"),
                ),
                selectedIndex = when (settings.themeMode) {
                    ThemeMode.System -> 0
                    ThemeMode.Light -> 1
                    ThemeMode.Dark -> 2
                },
                onSelect = { index ->
                    val mode = when (index) {
                        1 -> ThemeMode.Light
                        2 -> ThemeMode.Dark
                        else -> ThemeMode.System
                    }
                    state.updateSettings { it.copy(themeMode = mode) }
                },
            )
        }
    }
}

@Composable
private fun SettingActionRow(
    title: String,
    subtitle: String,
    icon: QIconKind,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = Linear.RowV),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        QIcon(icon, Linear.Ink3, size = 18.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, style = Linear.Body, color = Linear.Ink)
            Text(subtitle, style = Linear.Caption, color = Linear.Ink2)
        }
        QIcon(QIconKind.ChevronRight, Linear.Ink3, size = 14.dp)
    }
}
