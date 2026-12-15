package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.validateXmlAgainstXsd
import cn.wait.qraft.mobile.ui.components.QraftCard
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun RegexToolScreen() {
    var pattern by remember { mutableStateOf("") }
    var input by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var multiline by remember { mutableStateOf(false) }
    var dotAll by remember { mutableStateOf(false) }
    var replacement by remember { mutableStateOf("") }
    var showReplace by remember { mutableStateOf(false) }
    val result = remember(pattern, input, ignoreCase, multiline, dotAll, replacement, showReplace) {
        runCatching {
            val options = buildSet {
                if (ignoreCase) add(RegexOption.IGNORE_CASE)
                if (multiline) add(RegexOption.MULTILINE)
                if (dotAll) add(RegexOption.DOT_MATCHES_ALL)
            }
            val regex = Regex(pattern, options)
            if (showReplace) {
                "替换结果\n\n" + regex.replace(input, replacement)
            } else {
                val matches = regex.findAll(input).take(200).toList()
                buildString {
                    append("匹配数: ").append(matches.size)
                    if (matches.size >= 200) append(" (仅显示前 200 条)")
                    append("\n\n")
                    matches.forEachIndexed { index, match ->
                        append("#${index + 1}  [${match.range.first}..${match.range.last}]\n")
                        append(match.value.ifEmpty { "(空匹配)" }).append('\n')
                        if (match.groupValues.size > 1) {
                            match.groupValues.drop(1).forEachIndexed { groupIndex, value ->
                                append("  $${groupIndex + 1} = ").append(value).append('\n')
                            }
                        }
                        append('\n')
                    }
                }
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("忽略大小写", "Ignore case"), fontSize = 12.sp)
                    Switch(checked = ignoreCase, onCheckedChange = { ignoreCase = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("^ $ 多行", fontSize = 12.sp)
                    Switch(checked = multiline, onCheckedChange = { multiline = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(". 匹配换行", fontSize = 12.sp)
                    Switch(checked = dotAll, onCheckedChange = { dotAll = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("替换模式", "Replace mode"), fontSize = 12.sp)
                    Switch(checked = showReplace, onCheckedChange = { showReplace = it })
                }
            }
        }
        LabeledField(tr("正则表达式", "Pattern"), pattern, { pattern = it }, "(\\w+)@(\\w+\\.\\w+)")
        if (showReplace) {
            LabeledField(tr("替换为", "Replacement"), replacement, { replacement = it }, "[$1]")
        }
    }
    EditorPanel(
        title = tr("测试文本", "Test text"),
        value = input,
        onValueChange = { input = it },
        placeholder = "hello@qraft.app",
    )
    Spacer(Modifier.height(12.dp))
    val output = result.getOrNull().orEmpty()
    QraftCard(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                tr("匹配结果", "Matches"),
                fontSize = 13.sp,
                fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            CopyAction(output)
        }
        Text(
            text = output.ifEmpty { tr("输入正则与文本后实时匹配", "Matches appear here") },
            fontSize = 11.sp,
            lineHeight = 16.sp,
            fontFamily = FontFamily.Monospace,
            color = if (output.isEmpty()) MiuixTheme.colorScheme.onBackgroundVariant else MiuixTheme.colorScheme.onSurface,
        )
    }
    result.exceptionOrNull()?.let { ErrorCard(it.message ?: "正则无效") }
}

@Composable
fun XmlXsdToolScreen() {
    var xml by remember { mutableStateOf("") }
    var xsd by remember { mutableStateOf("") }
    var result by remember { mutableStateOf<Result<Unit>?>(null) }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        EditorPanel(
            title = "XML",
            value = xml,
            onValueChange = { xml = it },
            placeholder = "<book id=\"1\"><title>Qraft</title></book>",
            minLines = 5,
            maxLines = 9,
        )
        EditorPanel(
            title = "XSD",
            value = xsd,
            onValueChange = { xsd = it },
            placeholder = "<xs:schema …>",
            minLines = 6,
            maxLines = 10,
        )
    }
    Row(
        Modifier.fillMaxWidth().padding(top = 12.dp),
        horizontalArrangement = Arrangement.Center,
    ) {
        PrimaryButton(tr("校验", "Validate"), {
            result = validateXmlAgainstXsd(xml, xsd)
        }, enabled = xml.isNotBlank() && xsd.isNotBlank())
    }
    Spacer(Modifier.height(12.dp))
    result?.fold(
        onSuccess = {
            QraftCard(Modifier.fillMaxWidth()) {
                Text(tr("✓ XML 通过校验", "✓ XML is valid"), fontSize = 14.sp, color = MiuixTheme.colorScheme.primary)
            }
        },
        onFailure = { ErrorCard(it.message ?: "校验失败") },
    )
}
