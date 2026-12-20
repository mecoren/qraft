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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.AppInfo
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Screen
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.components.DividerLine
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun AboutScreen(state: QraftState, strings: Strings) {
    Column(Modifier.fillMaxSize().background(Linear.Canvas)) {
        PageTopBar(
            title = strings.t("关于", "About"),
            onBack = { state.back() },
            backDescription = strings.t("返回", "Back"),
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = Linear.Gutter, end = Linear.Gutter, top = 8.dp, bottom = 28.dp),
        ) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(44.dp)
                            .clip(Linear.RowIconShape)
                            .background(Linear.Surface2)
                            .border(1.dp, Linear.Hairline, Linear.RowIconShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("Q", style = Linear.Title, color = Linear.Ink)
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text("Qraft", style = Linear.PageTitle, color = Linear.Ink)
                        Text(
                            strings.t("本地优先的开发者工具箱", "A local-first developer toolbox"),
                            style = Linear.Subtitle,
                            color = Linear.Ink2,
                        )
                        Text(
                            strings.t(
                                "版本 ${AppInfo.VERSION_NAME} (${AppInfo.VERSION_CODE})",
                                "Version ${AppInfo.VERSION_NAME} (${AppInfo.VERSION_CODE})",
                            ),
                            style = Linear.MetaSmall,
                            color = Linear.Ink3,
                        )
                    }
                }
            }

            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 4.dp),
                    onClick = { state.open(Screen.Changelog) },
                    contentPadding = PaddingValues(14.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                strings.t("更新日志", "Changelog"),
                                style = Linear.Title,
                                color = Linear.Ink,
                            )
                            Text(
                                strings.t("查看各版本新增、修复与变更", "Browse what changed in each release"),
                                style = Linear.Caption,
                                color = Linear.Ink2,
                            )
                        }
                        QIcon(QIconKind.ChevronRight, Linear.Ink3, size = 14.dp)
                    }
                }
            }

            item {
                AboutSectionLabel(strings.t("设计原则", "Design principles"))
                Column(Modifier.fillMaxWidth()) {
                    PrincipleRow(
                        "01",
                        strings.t("本地优先", "Local-first"),
                        strings.t("无遥测、无账号，数据不离开设备", "No telemetry, no account, data stays on device"),
                    )
                    DividerLine()
                    PrincipleRow(
                        "02",
                        strings.t("纯函数工具引擎", "Pure tool engines"),
                        strings.t("相同输入得到相同输出，便于测试与复现", "Same input, same output — testable and reproducible"),
                    )
                    DividerLine()
                    PrincipleRow(
                        "03",
                        strings.t("双语与无障碍", "Bilingual & accessible"),
                        strings.t("中文为源语言，英文同步维护", "Chinese source, English kept in sync"),
                    )
                }
            }

            item {
                AboutSectionLabel(strings.t("开源许可", "Open source licenses"))
                Column(Modifier.fillMaxWidth()) {
                    LicenseRow("Compose Multiplatform", "JetBrains · Apache-2.0")
                    DividerLine()
                    LicenseRow("Miuix", "compose-miuix-ui · Apache-2.0")
                    DividerLine()
                    LicenseRow("SaltUI", "Moriafly · Apache-2.0")
                    DividerLine()
                    LicenseRow("PDFBox-Android", "Tom Roush · Apache-2.0（PDF 表单/批注）")
                    DividerLine()
                    LicenseRow("Kotlin & kotlinx", "JetBrains · Apache-2.0")
                }
            }

            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(top = Linear.GroupGap),
                    contentPadding = PaddingValues(14.dp),
                ) {
                    Text(
                        text = strings.t(
                            "Qraft 不会上传你的文本、图片或文件。除用户显式点击 IP 归属地查询（仅访问白名单域名 ip-api.com）外，所有工具均在本机完成。",
                            "Qraft never uploads your text, images or files. Except for an explicit IP geolocation lookup (whitelisted ip-api.com only), every tool runs on device.",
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
private fun AboutSectionLabel(text: String) {
    Text(
        text = text,
        style = Linear.Meta,
        color = Linear.Ink3,
        modifier = Modifier.padding(top = Linear.GroupGap, bottom = 6.dp),
    )
}

@Composable
private fun PrincipleRow(index: String, title: String, body: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = Linear.RowV),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = index,
            style = Linear.Code,
            color = Linear.Ink3,
            modifier = Modifier.padding(top = 3.dp),
        )
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, style = Linear.Title, color = Linear.Ink)
            Text(body, style = Linear.Subtitle, color = Linear.Ink2)
        }
    }
}

@Composable
private fun LicenseRow(name: String, license: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = Linear.RowV),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(name, style = Linear.Body, color = Linear.Ink, modifier = Modifier.weight(1f))
        Text(license, style = Linear.MetaSmall, color = Linear.Ink3)
    }
}
