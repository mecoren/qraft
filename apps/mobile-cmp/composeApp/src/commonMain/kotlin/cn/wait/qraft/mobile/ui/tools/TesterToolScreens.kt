package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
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
import cn.wait.qraft.mobile.core.engines.RegexCodegen
import cn.wait.qraft.mobile.core.engines.RegexSupport
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.Switch
import cn.wait.qraft.mobile.ui.components.rememberComputation
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun RegexToolScreen() {
    var pattern by remember { mutableStateOf("") }
    var input by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var multiline by remember { mutableStateOf(false) }
    var dotAll by remember { mutableStateOf(false) }
    var extended by remember { mutableStateOf(false) }
    var replacement by remember { mutableStateOf("") }
    var showReplace by remember { mutableStateOf(false) }
    var codeLang by remember { mutableStateOf(0) }
    val effectivePattern = remember(pattern, extended) {
        if (extended) RegexSupport.stripExtended(pattern) else pattern
    }
    val result = rememberComputation(120, pattern, input, ignoreCase, multiline, dotAll, extended, replacement, showReplace) {
        runCatching {
            if (pattern.isEmpty()) return@runCatching ""
            require(input.length <= 200_000) { "测试文本过长（上限 200000 字符）" }
            val options = buildSet {
                if (ignoreCase) add(RegexOption.IGNORE_CASE)
                if (multiline) add(RegexOption.MULTILINE)
                if (dotAll) add(RegexOption.DOT_MATCHES_ALL)
            }
            val regex = Regex(effectivePattern, options)
            if (showReplace) {
                "替换结果\n\n" + regex.replace(input, replacement)
            } else {
                val matches = regex.findAll(input).take(201).toList()
                val shown = matches.take(200)
                buildString {
                    append("匹配数: ").append(shown.size)
                    if (matches.size > 200) append("+ (仅显示前 200 条)")
                    append("\n\n")
                    shown.forEachIndexed { index, match ->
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
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine("^ $ 多行", multiline) { multiline = it }
                ToggleLine(". 匹配换行", dotAll) { dotAll = it }
                ToggleLine(tr("扩展模式 x（忽略空白与注释）", "Extended x (ignore whitespace/comments)"), extended) { extended = it }
                ToggleLine(tr("替换模式", "Replace mode"), showReplace) { showReplace = it }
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
    val output = result?.getOrNull().orEmpty()
    QraftCard(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                tr("匹配结果", "Matches"),
                style = Linear.Title,
                color = Linear.Ink,
                modifier = Modifier.weight(1f),
            )
            CopyAction(output)
        }
        Text(
            text = output.ifEmpty { tr("输入正则与文本后实时匹配", "Matches appear here") },
            style = Linear.CodeArea.copy(fontSize = 12.sp, lineHeight = 18.sp),
            color = if (output.isEmpty()) Linear.Ink2 else Linear.Ink,
        )
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "正则无效") }
    val snippet = remember(pattern, input, replacement, showReplace, ignoreCase, multiline, dotAll, extended, codeLang) {
        if (pattern.isEmpty()) "" else runCatching {
            RegexCodegen.generate(
                effectivePattern,
                input,
                replacement,
                codeLang,
                RegexCodegen.Options(ignoreCase, multiline, dotAll, showReplace),
            )
        }.getOrElse { "" }
    }
    if (snippet.isNotEmpty()) {
        Spacer(Modifier.height(12.dp))
        QraftCard(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    tr("代码生成", "Code generation"),
                    style = Linear.Title,
                    color = Linear.Ink,
                    modifier = Modifier.weight(1f),
                )
                CopyAction(snippet)
            }
            Spacer(Modifier.height(6.dp))
            OptionChips(RegexCodegen.LANGUAGES, codeLang, onSelect = { codeLang = it })
            Spacer(Modifier.height(8.dp))
            Text(
                text = snippet,
                style = Linear.CodeArea.copy(fontSize = 12.sp, lineHeight = 18.sp),
                color = Linear.Ink,
            )
        }
    }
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
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Dot(Linear.Ok)
                    Text(tr("XML 通过校验", "XML is valid"), style = Linear.Body, color = Linear.Ink)
                }
            }
        },
        onFailure = { ErrorCard(it.message ?: "校验失败") },
    )
}
