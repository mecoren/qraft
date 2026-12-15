package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.components.ConfigCard
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.SectionHeader
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun ExtensionsScreen(state: QraftState, strings: Strings) {
    Column(Modifier.fillMaxSize()) {
        PageTopBar(
            title = strings.t("管理扩展", "Manage Extensions"),
            onBack = { state.back() },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 6.dp, bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item {
                SectionHeader(
                    title = strings.t("扩展能力", "Extension capabilities"),
                    subtitle = strings.t("移动端安全模型说明", "Mobile safety model"),
                )
            }
            item {
                QraftCard {
                    Text(
                        text = strings.t(
                            "桌面端扩展运行在 Rust 工具引擎的隔离沙箱中。移动端首版不加载第三方二进制扩展，所有工具均为内置实现，避免在 Android 上执行未签名代码。",
                            "Desktop extensions run inside the Rust engine sandbox. The first mobile release does not load third-party binary extensions; every tool is built in, avoiding unsigned code execution on Android.",
                        ),
                        fontSize = 12.sp,
                        lineHeight = 18.sp,
                        color = MiuixTheme.colorScheme.onBackgroundVariant,
                    )
                }
            }
            item {
                ConfigCard(strings.t("支持的扩展点", "Supported extension points")) {
                    ExtensionRow("JSON 格式化", strings.t("自定义规则与实体命名", "Custom rules and entity naming"))
                    ExtensionRow("文本处理", strings.t("自定义替换管道", "Custom replacement pipelines"))
                    ExtensionRow("颜色主题", strings.t("导入调色板（后续版本）", "Import palettes (future)"))
                }
            }
            item {
                QraftCard {
                    Text(
                        text = strings.t(
                            "如果你需要某个扩展，请在桌面端使用；移动端会优先内置高频能力。",
                            "If you need an extension, use it on desktop; mobile prioritizes built-in high-frequency tools.",
                        ),
                        fontSize = 12.sp,
                        lineHeight = 18.sp,
                        color = MiuixTheme.colorScheme.onBackgroundVariant,
                    )
                }
            }
        }
    }
}

@Composable
private fun ExtensionRow(name: String, body: String) {
    Column(Modifier.fillMaxWidth().padding(vertical = 7.dp)) {
        Text(name, fontSize = 13.sp, fontWeight = FontWeight.Medium)
        Text(body, fontSize = 11.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
    }
}
