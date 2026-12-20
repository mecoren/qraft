package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.components.DividerLine
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.QraftIcons
import cn.wait.qraft.mobile.ui.components.QraftScaffold
import cn.wait.qraft.mobile.ui.components.QraftToolbarIconButton
import cn.wait.qraft.mobile.ui.components.QraftTopBar
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun ExtensionsScreen(state: QraftState, strings: Strings) {
    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = strings.t("管理扩展", "Manage Extensions"),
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
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = Linear.Gutter,
                end = Linear.Gutter,
                top = padding.calculateTopPadding() + 8.dp,
                bottom = padding.calculateBottomPadding() + 28.dp,
            ),
        ) {
            item {
                Text(
                    strings.t("扩展能力", "Extension capabilities"),
                    style = Linear.Meta,
                    color = Linear.Ink3,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
                QraftCard(contentPadding = PaddingValues(14.dp)) {
                    Text(
                        text = strings.t(
                            "桌面端扩展运行在 Rust 工具引擎的隔离沙箱中。移动端首版不加载第三方二进制扩展，所有工具均为内置实现，避免在 Android 上执行未签名代码。",
                            "Desktop extensions run inside the Rust engine sandbox. The first mobile release does not load third-party binary extensions; every tool is built in, avoiding unsigned code execution on Android.",
                        ),
                        style = Linear.Subtitle,
                        color = Linear.Ink2,
                    )
                }
            }
            item {
                Text(
                    strings.t("支持的扩展点", "Supported extension points"),
                    style = Linear.Meta,
                    color = Linear.Ink3,
                    modifier = Modifier.padding(top = Linear.GroupGap, bottom = 6.dp),
                )
                QraftCard(contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp)) {
                    Column(Modifier.fillMaxWidth()) {
                        ExtensionRow("JSON 格式", strings.t("自定义规则与实体命名", "Custom rules and entity naming"))
                        DividerLine()
                        ExtensionRow("文本处理", strings.t("自定义替换管道", "Custom replacement pipelines"))
                        DividerLine()
                        ExtensionRow("颜色主题", strings.t("导入调色板（后续版本）", "Import palettes (future)"))
                    }
                }
            }
            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(top = Linear.GroupGap),
                    contentPadding = PaddingValues(14.dp),
                ) {
                    Text(
                        text = strings.t(
                            "如果你需要某个扩展，请在桌面端使用；移动端会优先内置高频能力。",
                            "If you need an extension, use it on desktop; mobile prioritizes built-in high-frequency tools.",
                        ),
                        style = Linear.Subtitle,
                        color = Linear.Ink2,
                    )
                }
            }
        }
    }
}

@Composable
private fun ExtensionRow(name: String, body: String) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(vertical = Linear.RowV),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(name, style = Linear.Title, color = Linear.Ink)
        Text(body, style = Linear.Subtitle, color = Linear.Ink2)
    }
}
