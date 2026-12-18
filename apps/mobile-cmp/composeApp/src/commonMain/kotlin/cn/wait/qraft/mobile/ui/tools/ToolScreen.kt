package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.QraftState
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
import cn.wait.qraft.mobile.ui.components.SmallPill
import cn.wait.qraft.mobile.ui.components.ToolGlyph
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun ToolScreen(state: QraftState, strings: Strings, toolId: String) {
    val tool = toolById(toolId)
    if (tool == null) {
        Column(Modifier.fillMaxSize().background(Linear.Canvas)) {
            PageTopBar(
                strings.t("工具不存在", "Tool not found"),
                onBack = { state.back() },
                backDescription = strings.t("返回", "Back"),
            )
        }
        return
    }
    val favorite = tool.id in state.favorites
    androidx.compose.foundation.layout.Box(
        Modifier.fillMaxSize().background(Linear.Canvas),
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(Modifier.widthIn(max = 840.dp).fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            IconAction(QIconKind.Back, { state.back() }, strings.t("返回", "Back"))
            Text(
                text = strings.label(tool.category) + " · " + strings.t("工具", "Tool"),
                style = Linear.MetaSmall,
                color = Linear.Ink3,
                modifier = Modifier.weight(1f),
            )
            IconAction(
                icon = QIconKind.Star,
                onClick = { state.toggleFavorite(tool.id) },
                contentDescription = if (favorite) strings.t("取消收藏", "Remove favorite") else strings.t("收藏", "Favorite"),
                tint = if (favorite) Linear.AccentInk else Linear.Ink2,
                filled = favorite,
                selected = favorite,
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ToolGlyph(tool, size = 32.dp)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = tool.name(state.settings.language),
                    style = Linear.Title,
                    color = Linear.Ink,
                )
                Text(
                    text = tool.description(state.settings.language),
                    style = Linear.Subtitle,
                    color = Linear.Ink2,
                    maxLines = 2,
                )
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(start = 16.dp, end = 16.dp, bottom = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            SmallPill(strings.label(tool.category))
            SmallPill(strings.t("本地处理", "On-device"))
            SmallPill(strings.t("离线可用", "Offline"))
        }
        ToolHost(state, strings, tool)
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
            .padding(start = 16.dp, end = 16.dp, top = 2.dp, bottom = 28.dp),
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
            else -> PlaceholderTool(strings)
        }
    }
}

@Composable
private fun PlaceholderTool(strings: Strings) {
    QraftCard(contentPadding = PaddingValues(14.dp)) {
        Text(
            text = strings.t("该工具正在迁移中", "This tool is being ported"),
            style = Linear.Title,
            color = Linear.Ink,
        )
        Spacer(Modifier.padding(top = 4.dp))
        Text(
            text = strings.t(
                "移动端将逐步对齐桌面端功能，当前版本先完成框架与目录。",
                "Mobile parity is being implemented incrementally; this build ships the shell and catalog first.",
            ),
            style = Linear.Subtitle,
            color = Linear.Ink2,
        )
    }
}

@Composable
fun ToolSection(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(bottom = 14.dp),
        verticalArrangement = Arrangement.spacedBy(Linear.RowV),
        content = content,
    )
}
