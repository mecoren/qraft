package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppInfo
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.ui.components.ConfigCard
import cn.wait.qraft.mobile.ui.components.PageTopBar
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.SectionHeader
import cn.wait.qraft.mobile.ui.theme.QraftBrand
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun AboutScreen(state: QraftState, strings: Strings) {
    Column(Modifier.fillMaxSize()) {
        PageTopBar(
            title = strings.t("关于 Qraft", "About Qraft"),
            onBack = { state.back() },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 6.dp, bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item {
                QraftCard {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(56.dp)
                                .clip(CircleShape)
                                .background(
                                    Brush.linearGradient(
                                        listOf(QraftBrand, QraftBrand.copy(alpha = 0.58f)),
                                    ),
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("Q", color = Color.White, fontSize = 26.sp, fontWeight = FontWeight.Bold)
                        }
                        Column(Modifier.padding(start = 14.dp)) {
                            Text("Qraft", fontSize = 20.sp, fontWeight = FontWeight.Bold)
                            Text(
                                strings.t(
                                    "本地优先的开发者工具箱",
                                    "A local-first developer toolbox",
                                ),
                                fontSize = 12.sp,
                                color = MiuixTheme.colorScheme.onBackgroundVariant,
                            )
                            Text(
                                strings.t(
                                    "版本 ${AppInfo.VERSION_NAME} (${AppInfo.VERSION_CODE})",
                                    "Version ${AppInfo.VERSION_NAME} (${AppInfo.VERSION_CODE})",
                                ),
                                fontSize = 11.sp,
                                color = MiuixTheme.colorScheme.onBackgroundVariant,
                            )
                        }
                    }
                }
            }

            item {
                SectionHeader(
                    title = strings.t("设计原则", "Design principles"),
                    subtitle = strings.t("与桌面端一致", "Shared with the desktop app"),
                )
            }
            item {
                QraftCard {
                    PrincipleRow("01", strings.t("本地优先", "Local-first"), strings.t("无遥测、无账号，数据不离开设备", "No telemetry, no account, data stays on device"))
                    PrincipleRow("02", strings.t("纯函数工具引擎", "Pure tool engines"), strings.t("相同输入得到相同输出，便于测试与复现", "Same input, same output — testable and reproducible"))
                    PrincipleRow("03", strings.t("双语与无障碍", "Bilingual & accessible"), strings.t("中文为源语言，英文同步维护", "Chinese source, English kept in sync"))
                }
            }

            item {
                SectionHeader(
                    title = strings.t("开源许可", "Open source licenses"),
                    subtitle = strings.t("本应用站在这些项目之上", "Built on these projects"),
                )
            }
            item {
                ConfigCard(strings.t("依赖", "Dependencies")) {
                    LicenseRow("Compose Multiplatform", "JetBrains · Apache-2.0")
                    LicenseRow("Miuix", "compose-miuix-ui · Apache-2.0")
                    LicenseRow("SaltUI", "Moriafly · Apache-2.0")
                    LicenseRow("Kotlin & kotlinx", "JetBrains · Apache-2.0")
                }
            }

            item {
                QraftCard {
                    Text(
                        text = strings.t(
                            "Qraft 不会上传你的文本、图片或文件。唯一的联网能力是用户主动发起的 IP 归属地查询，域名白名单与桌面端一致。",
                            "Qraft never uploads your text, images or files. The only network feature is an IP geolocation lookup you explicitly trigger, using the same domain allowlist as the desktop app.",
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
private fun PrincipleRow(index: String, title: String, body: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
        Text(
            text = index,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            color = QraftBrand,
            modifier = Modifier.padding(end = 10.dp, top = 2.dp),
        )
        Column {
            Text(title, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Text(body, fontSize = 11.sp, lineHeight = 16.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
        }
    }
}

@Composable
private fun LicenseRow(name: String, license: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(name, fontSize = 13.sp, modifier = Modifier.weight(1f))
        Text(license, fontSize = 11.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
    }
}
