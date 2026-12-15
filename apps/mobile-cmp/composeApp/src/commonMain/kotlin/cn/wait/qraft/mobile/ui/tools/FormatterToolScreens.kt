package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.SqlFormatter
import cn.wait.qraft.mobile.core.engines.TomlFormatter
import cn.wait.qraft.mobile.core.engines.XmlFormatter
import cn.wait.qraft.mobile.core.engines.YamlFormatter
import cn.wait.qraft.mobile.ui.components.OptionChips
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun JsonFormatterToolScreen() {
    var mode by remember { mutableStateOf(0) }
    var indent by remember { mutableStateOf(0) }
    var sortKeys by remember { mutableStateOf(false) }
    var query by remember { mutableStateOf("$") }
    var input by remember { mutableStateOf("") }
    val result = remember(input, mode, indent, sortKeys, query) {
        runCatching {
            when (mode) {
                0 -> JsonTools.format(input, if (indent == 0) 2 else 4, sortKeys)
                1 -> JsonTools.minify(input)
                2 -> JsonTools.toTypeScript(input)
                else -> {
                    val root = JsonTools.parse(input)
                    JsonTools.query(root, query).joinToString("\n\n") { it.toString() }
                }
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(tr("格式化", "Format"), tr("压缩", "Minify"), "TypeScript", "JSONPath"),
                selectedIndex = mode,
                onSelect = { mode = it },
            )
        }
        if (mode == 0) {
            ConfigLine(tr("缩进", "Indent")) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OptionChips(listOf("2", "4"), indent, onSelect = { indent = it })
                    Text(tr("键排序", "Sort keys"), fontSize = 12.sp, modifier = Modifier.padding(start = 12.dp))
                    Switch(checked = sortKeys, onCheckedChange = { sortKeys = it })
                }
            }
        }
        if (mode == 3) {
            LabeledField(tr("JSONPath", "JSONPath"), query, { query = it }, "$.items[0].name")
        }
    }
    EditorPanel(
        title = "JSON",
        value = input,
        onValueChange = { input = it },
        placeholder = "{\"name\":\"Qraft\",\"tools\":46}",
    )
    Spacer(Modifier.height(12.dp))
    val output = result.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result.exceptionOrNull()?.let { ErrorCard(it.message ?: "JSON 处理失败") }
}

@Composable
fun SqlFormatterToolScreen() {
    var uppercase by remember { mutableStateOf(false) }
    var indent by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    val output = remember(input, uppercase, indent) {
        runCatching { SqlFormatter.format(input, uppercase, if (indent == 0) 2 else 4) }
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("关键字大写", "Uppercase keywords"), fontSize = 12.sp)
                Switch(checked = uppercase, onCheckedChange = { uppercase = it })
            }
        }
        ConfigLine(tr("缩进", "Indent")) {
            OptionChips(listOf("2", "4"), indent, onSelect = { indent = it })
        }
    }
    EditorPanel(
        title = "SQL",
        value = input,
        onValueChange = { input = it },
        placeholder = "select id,name from users where id=1",
    )
    Spacer(Modifier.height(12.dp))
    val text = output.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output.exceptionOrNull()?.let { ErrorCard(it.message ?: "SQL 格式化失败") }
}

@Composable
fun XmlFormatterToolScreen() {
    var minify by remember { mutableStateOf(false) }
    var input by remember { mutableStateOf("") }
    val output = remember(input, minify) {
        runCatching { if (minify) XmlFormatter.minify(input) else XmlFormatter.format(input) }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(tr("格式化", "Format"), tr("压缩", "Minify")),
                selectedIndex = if (minify) 1 else 0,
                onSelect = { minify = it == 1 },
            )
        }
    }
    EditorPanel(
        title = "XML",
        value = input,
        onValueChange = { input = it },
        placeholder = "<root><item id=\"1\">Qraft</item></root>",
    )
    Spacer(Modifier.height(12.dp))
    val text = output.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output.exceptionOrNull()?.let { ErrorCard(it.message ?: "XML 格式化失败") }
}

@Composable
fun YamlFormatterToolScreen() {
    var minify by remember { mutableStateOf(false) }
    var input by remember { mutableStateOf("") }
    val output = remember(input, minify) {
        runCatching { if (minify) YamlFormatter.minify(input) else YamlFormatter.format(input) }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(tr("格式化", "Format"), tr("压缩", "Minify")),
                selectedIndex = if (minify) 1 else 0,
                onSelect = { minify = it == 1 },
            )
        }
    }
    EditorPanel(
        title = "YAML",
        value = input,
        onValueChange = { input = it },
        placeholder = "name: Qraft\nfeatures:\n  - local-first\n  - bilingual",
    )
    Spacer(Modifier.height(12.dp))
    val text = output.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output.exceptionOrNull()?.let { ErrorCard(it.message ?: "YAML 格式化失败") }
}

@Composable
fun TomlFormatterToolScreen() {
    var minify by remember { mutableStateOf(false) }
    var input by remember { mutableStateOf("") }
    val output = remember(input, minify) {
        runCatching { if (minify) TomlFormatter.minify(input) else TomlFormatter.format(input) }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(tr("格式化", "Format"), tr("压缩", "Minify")),
                selectedIndex = if (minify) 1 else 0,
                onSelect = { minify = it == 1 },
            )
        }
    }
    EditorPanel(
        title = "TOML",
        value = input,
        onValueChange = { input = it },
        placeholder = "[app]\nname=\"Qraft\"\nversion=\"0.1.0\"",
    )
    Spacer(Modifier.height(12.dp))
    val text = output.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output.exceptionOrNull()?.let { ErrorCard(it.message ?: "TOML 格式化失败") }
}
