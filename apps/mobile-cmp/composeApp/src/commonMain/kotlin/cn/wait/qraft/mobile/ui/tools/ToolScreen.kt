package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Screen
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.core.description
import cn.wait.qraft.mobile.core.label
import cn.wait.qraft.mobile.core.name
import cn.wait.qraft.mobile.core.toolById
import cn.wait.qraft.mobile.ui.components.IconAction
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun ToolScreen(state: QraftState, strings: Strings, toolId: String) {
    val tool = toolById(toolId)
    if (tool == null) {
        Column(Modifier.fillMaxSize()) {
            PageTopBar(strings.t("工具不存在", "Tool not found"), onBack = { state.back() })
        }
        return
    }
    Column(Modifier.fillMaxSize()) {
        PageTopBar(
            title = tool.name(state.settings.language),
            subtitle = strings.label(tool.category),
            onBack = { state.back() },
            actions = {
                IconAction(
                    icon = QIconKind.Star,
                    onClick = { state.toggleFavorite(tool.id) },
                    contentDescription = strings.t("收藏", "Favorite"),
                    tint = if (tool.id in state.favorites) {
                        MiuixTheme.colorScheme.primary
                    } else {
                        MiuixTheme.colorScheme.onBackgroundVariant
                    },
                )
            },
        )
        ToolHost(state, strings, tool)
    }
}

@Composable
fun ToolHost(state: QraftState, strings: Strings, tool: ToolSpec) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .imePadding()
            .padding(start = 18.dp, end = 18.dp, top = 4.dp, bottom = 28.dp),
    ) {
        Text(
            text = tool.description(state.settings.language),
            fontSize = 12.sp,
            lineHeight = 17.sp,
            color = MiuixTheme.colorScheme.onBackgroundVariant,
            modifier = Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, bottom = 10.dp),
        )
        Spacer(Modifier.height(2.dp))
        QraftCard {
            Text(
                text = strings.t("该工具正在迁移中", "This tool is being ported"),
                fontSize = 15.sp,
                fontWeight = FontWeight.Medium,
            )
            Text(
                text = strings.t(
                    "移动端将逐步对齐桌面端功能，当前版本先完成框架与目录。",
                    "Mobile parity is being implemented incrementally; this build ships the shell and catalog first.",
                ),
                fontSize = 12.sp,
                color = MiuixTheme.colorScheme.onBackgroundVariant,
            )
        }
    }
}

@Composable
fun ToolSection(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
        verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(10.dp),
        content = content,
    )
}
