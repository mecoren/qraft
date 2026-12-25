package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.horizontalScroll
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.core.description
import cn.wait.qraft.mobile.core.label
import cn.wait.qraft.mobile.core.name
import cn.wait.qraft.mobile.core.toolById
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.QraftIcons
import cn.wait.qraft.mobile.ui.components.QraftScaffold
import cn.wait.qraft.mobile.ui.components.QraftToolbarIconButton
import cn.wait.qraft.mobile.ui.components.QraftTopBar
import cn.wait.qraft.mobile.ui.components.SmallPill
import cn.wait.qraft.mobile.ui.components.ToolGlyph
import cn.wait.qraft.mobile.ui.theme.Linear
import cn.wait.qraft.mobile.ui.theme.categoryAccent
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun ToolScreen(state: QraftState, strings: Strings, toolId: String) {
    val tool = toolById(toolId)
    if (tool == null) {
        QraftScaffold(
            topBar = {
                QraftTopBar(
                    title = strings.t("工具不存在", "Tool not found"),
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
            Box(Modifier.fillMaxSize().padding(top = padding.calculateTopPadding()), contentAlignment = Alignment.TopCenter) {
                MissingTool(strings)
            }
        }
        return
    }
    val favorite = tool.id in state.favorites
    val accent = categoryAccent(tool.category)
    val favoriteTint by animateColorAsState(
        targetValue = if (favorite) MiuixTheme.colorScheme.primary else MiuixTheme.colorScheme.onBackground,
        label = "favorite-tint",
    )
    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = tool.name(state.settings.language),
                navigationIcon = {
                    QraftToolbarIconButton(onClick = { state.back() }) {
                        Icon(
                            imageVector = QraftIcons.chevronBackward,
                            contentDescription = strings.t("返回", "Back"),
                            modifier = Modifier.size(24.dp),
                        )
                    }
                },
                actions = {
                    QraftToolbarIconButton(onClick = { state.toggleFavorite(tool.id) }) {
                        Icon(
                            imageVector = if (favorite) QraftIcons.favoritesFill else QraftIcons.favorites,
                            contentDescription = if (favorite) {
                                strings.t("取消收藏", "Remove favorite")
                            } else {
                                strings.t("收藏", "Favorite")
                            },
                            modifier = Modifier.size(24.dp),
                            tint = favoriteTint,
                        )
                    }
                },
            )
        },
    ) { padding ->
        Box(
            Modifier.fillMaxSize().padding(top = padding.calculateTopPadding()),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(Modifier.widthIn(max = 840.dp).fillMaxSize()) {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 4.dp, bottom = 8.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        ToolGlyph(tool, size = 44.dp)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Text(
                                text = strings.label(tool.category),
                                style = Linear.MetaSmall,
                                color = accent.ink,
                            )
                            Text(
                                text = tool.description(state.settings.language),
                                style = Linear.Subtitle,
                                color = Linear.Ink2,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        SmallPill(strings.label(tool.category), color = accent.ink)
                        if (tool.id == "ip_parser") {
                            SmallPill(strings.t("按需联网", "On-demand network"))
                        } else {
                            SmallPill(strings.t("本地处理", "On-device"))
                            SmallPill(strings.t("离线可用", "Offline"))
                        }
                    }
                }
                ToolHost(state, strings, tool)
            }
        }
    }
}

@Composable
fun ToolHost(state: QraftState, strings: Strings, tool: ToolSpec) {
    if (PlatformToolHost(tool.id, strings)) return
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .imePadding()
            .padding(start = Linear.Gutter, end = Linear.Gutter, top = 2.dp, bottom = 28.dp),
    ) {
        when (tool.id) {
            "base64_codec" -> Base64ToolScreen()
            "gzip_codec" -> GzipToolScreen()
            "html_codec" -> HtmlToolScreen()
            "jwt_parser" -> JwtToolScreen()
            "basic_auth_generator" -> BasicAuthToolScreen()
            "certificate_decoder" -> CertificateToolScreen()
            "public_key_decoder" -> PublicKeyToolScreen()
            "aes_crypto" -> AesToolScreen()
            "cron_parser" -> CronToolScreen()
            "ipv4_subnet_calculator" -> Ipv4ToolScreen()
            "ip_parser" -> IpParserToolScreen()
            "json_csv_converter" -> JsonCsvToolScreen()
            "timestamp_converter" -> TimestampToolScreen()
            "number_base_converter" -> NumberBaseToolScreen()
            "json_array_table" -> JsonArrayTableToolScreen()
            "color_converter" -> ColorToolScreen()
            "json_formatter" -> JsonFormatterToolScreen()
            "sql_formatter" -> SqlFormatterToolScreen()
            "xml_formatter" -> XmlFormatterToolScreen()
            "yaml_formatter" -> YamlFormatterToolScreen()
            "toml_formatter" -> TomlFormatterToolScreen()
            "json_minifier" -> TextProcessorToolScreen()
            "text_compare" -> TextCompareToolScreen()
            "list_comparer" -> ListComparerToolScreen()
            "duplicate_detector" -> DuplicateDetectorToolScreen()
            "markdown_editor" -> MarkdownToolScreen()
            "hash_calculator" -> HashToolScreen()
            "hmac_generator" -> HmacToolScreen()
            "lorem_ipsum" -> LoremToolScreen()
            "password_generator" -> PasswordToolScreen()
            "uuid_generator" -> UuidToolScreen()
            "ulid_generator" -> UlidToolScreen()
            "nanoid_generator" -> NanoIdToolScreen()
            "otp_generator" -> OtpToolScreen()
            "regex_tester" -> RegexToolScreen()
            "xml_xsd_tester" -> XmlXsdToolScreen()
            else -> MissingTool(strings)
        }
    }
}

@Composable
private fun MissingTool(strings: Strings) {
    ErrorCard(
        strings.t(
            "未找到该工具的实现，请返回重试。",
            "No implementation is registered for this tool. Go back and try again.",
        ),
    )
}

@Composable
fun ToolSection(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(bottom = 14.dp),
        verticalArrangement = Arrangement.spacedBy(Linear.RowV),
        content = content,
    )
}
