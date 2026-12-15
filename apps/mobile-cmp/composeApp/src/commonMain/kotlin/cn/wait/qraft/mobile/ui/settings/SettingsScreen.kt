package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppInfo
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.AppSettings
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Screen
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.ThemeMode
import cn.wait.qraft.mobile.ui.components.ConfigCard
import cn.wait.qraft.mobile.ui.components.ConfigRow
import cn.wait.qraft.mobile.ui.components.DividerLine
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.SectionHeader
import cn.wait.qraft.mobile.ui.components.SwitchRow
import cn.wait.qraft.mobile.ui.theme.QraftBrand
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun SettingsScreen(state: QraftState, strings: Strings) {
    Column(Modifier.fillMaxSize()) {
        PageTopBar(
            title = strings.t("设置", "Settings"),
            onBack = { state.back() },
        )
        SettingsContent(state, strings, embedded = false)
    }
}

@Composable
fun SettingsContent(state: QraftState, strings: Strings, embedded: Boolean) {
    val settings = state.settings
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
            start = 18.dp,
            end = 18.dp,
            top = if (embedded) 18.dp else 4.dp,
            bottom = if (embedded) 108.dp else 28.dp,
        ),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item {
            SectionHeader(
                title = strings.t("外观", "Appearance"),
                subtitle = strings.t("主题、动效与取色", "Theme, motion and color"),
            )
        }
        item {
            ConfigCard(strings.t("主题", "Theme")) {
                ConfigRow(strings.t("模式", "Mode")) {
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
                            state.updateSettings {
                                it.copy(
                                    themeMode = when (index) {
                                        1 -> ThemeMode.Light
                                        2 -> ThemeMode.Dark
                                        else -> ThemeMode.System
                                    },
                                )
                            }
                        },
                    )
                }
                DividerLine()
                SwitchRow(
                    label = strings.t("动态取色", "Dynamic color"),
                    hint = strings.t("Android 12+ 跟随壁纸生成配色", "Follows wallpaper colors on Android 12+"),
                    checked = settings.dynamicColor,
                    onCheckedChange = { value ->
                        state.updateSettings { it.copy(dynamicColor = value) }
                    },
                )
            }
        }

        item {
            SectionHeader(
                title = strings.t("语言", "Language"),
                subtitle = strings.t("界面与工具目录双语", "Bilingual UI and tool catalog"),
            )
        }
        item {
            ConfigCard(strings.t("界面语言", "Interface language")) {
                ConfigRow(strings.t("语言", "Language")) {
                    OptionChips(
                        options = listOf("简体中文", "English"),
                        selectedIndex = if (settings.language == AppLanguage.Zh) 0 else 1,
                        onSelect = { index ->
                            state.updateSettings {
                                it.copy(language = if (index == 0) AppLanguage.Zh else AppLanguage.En)
                            }
                        },
                    )
                }
            }
        }

        item {
            SectionHeader(
                title = strings.t("数据", "Data"),
                subtitle = strings.t("所有数据都留在本机", "Everything stays on this device"),
            )
        }
        item {
            ConfigCard(strings.t("本地数据", "Local data")) {
                SettingActionRow(
                    title = strings.t("清空最近使用", "Clear recent history"),
                    subtitle = strings.t("${state.recents.size} 条记录", "${state.recents.size} entries"),
                    icon = QIconKind.Trash,
                ) { state.clearRecents() }
                DividerLine()
                SettingActionRow(
                    title = strings.t("恢复默认收藏", "Restore default favorites"),
                    subtitle = strings.t("重置为 Base64、JSON、哈希、二维码", "Reset to Base64, JSON, Hash, QR"),
                    icon = QIconKind.Refresh,
                ) { state.resetFavorites() }
                DividerLine()
                SettingActionRow(
                    title = strings.t("管理扩展", "Manage extensions"),
                    subtitle = strings.t("查看扩展能力与移动端支持状态", "Inspect extension capabilities and mobile support"),
                    icon = QIconKind.More,
                ) { state.open(Screen.Extensions) }
            }
        }

        item {
            SectionHeader(
                title = strings.t("关于", "About"),
                subtitle = strings.t("版本、许可与隐私", "Version, licenses and privacy"),
            )
        }
        item {
            QraftCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(Brush.linearGradient(listOf(QraftBrand, QraftBrand.copy(alpha = 0.6f))))
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                    ) {
                        Text("Q", color = androidx.compose.ui.graphics.Color.White, fontWeight = FontWeight.Bold, fontSize = 18.sp)
                    }
                    Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                        Text("Qraft", fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                        Text(
                            strings.t("版本 ${AppInfo.VERSION_NAME}", "Version ${AppInfo.VERSION_NAME}"),
                            fontSize = 12.sp,
                            color = MiuixTheme.colorScheme.onBackgroundVariant,
                        )
                    }
                    Text(
                        text = strings.t("关于", "About"),
                        fontSize = 13.sp,
                        color = MiuixTheme.colorScheme.primary,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable { state.open(Screen.About) }
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                    )
                }
            }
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
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        QIcon(icon, MiuixTheme.colorScheme.onBackgroundVariant, size = 18.dp)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Text(title, fontSize = 14.sp)
            Text(subtitle, fontSize = 11.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
        }
        QIcon(QIconKind.ChevronRight, MiuixTheme.colorScheme.onBackgroundVariant, size = 16.dp)
    }
}
