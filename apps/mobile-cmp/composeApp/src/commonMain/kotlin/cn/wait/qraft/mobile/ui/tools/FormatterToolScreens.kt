package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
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
import cn.wait.qraft.mobile.core.LocalStrings
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.engines.JsonCsvEngine
import cn.wait.qraft.mobile.core.engines.JsonFormatConverters
import cn.wait.qraft.mobile.core.engines.JsonRepair
import cn.wait.qraft.mobile.core.engines.JsonSortMode
import cn.wait.qraft.mobile.core.engines.JsonTools
import cn.wait.qraft.mobile.core.engines.JmespathEngine
import cn.wait.qraft.mobile.core.engines.SqlFormatter
import cn.wait.qraft.mobile.core.engines.TomlFormatter
import cn.wait.qraft.mobile.core.engines.XmlFormatter
import cn.wait.qraft.mobile.core.engines.YamlFormatter
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.rememberComputation
import top.yukonga.miuix.kmp.basic.Text

private fun repairKindLabel(kind: String, strings: Strings): String = when (kind) {
    "strip-fence" -> strings.t("代码围栏", "code fence")
    "strip-comment" -> strings.t("注释", "comments")
    "constants" -> strings.t("Python/JS 常量", "Python/JS constants")
    "ndjson" -> strings.t("NDJSON 合并", "NDJSON merge")
    "wrap-bare" -> strings.t("裸标量包裹", "bare scalar")
    "single-quotes" -> strings.t("单引号", "single quotes")
    "unquoted-key" -> strings.t("裸键", "unquoted keys")
    "trailing-comma" -> strings.t("尾逗号", "trailing commas")
    "missing-comma" -> strings.t("缺逗号", "missing commas")
    "missing-colon" -> strings.t("缺冒号", "missing colons")
    "unclosed-brackets" -> strings.t("未闭合括号", "unclosed brackets")
    "unbalanced-brackets" -> strings.t("尾随垃圾", "trailing garbage")
    else -> kind
}

@Composable
fun JsonFormatterToolScreen() {
    val strings = LocalStrings.current
    var mode by remember { mutableStateOf(0) }
    var indent by remember { mutableStateOf(0) }
    var sortMode by remember { mutableStateOf(0) }
    var query by remember { mutableStateOf("$") }
    var queryEngine by remember { mutableStateOf(0) }
    var convertFormat by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var repairMessage by remember { mutableStateOf<String?>(null) }
    var repairOk by remember { mutableStateOf(true) }
    val convertFormats = listOf(
        "YAML",
        "XML",
        "TOML",
        "JSON5",
        "Properties",
        strings.t("URL 参数", "URL params"),
        "CSV",
    )
    val sortModes = listOf(
        strings.t("默认", "Default"),
        "A→Z",
        strings.t("自然", "Natural"),
        strings.t("长度", "Length"),
        "Hex",
        strings.t("逆序", "Reverse"),
    )
    val result = rememberComputation(
        70,
        input,
        mode,
        indent,
        sortMode,
        query,
        queryEngine,
        convertFormat,
    ) {
        runCatching {
            if (input.isBlank()) {
                ""
            } else when (mode) {
                0 -> JsonTools.format(
                    input,
                    if (indent == 0) 2 else 4,
                    sortMode = JsonSortMode.entries.getOrNull(sortMode - 1),
                )
                1 -> JsonTools.minify(input)
                2 -> JsonTools.toTypeScript(input)
                3 -> {
                    val root = JsonTools.parse(input)
                    if (queryEngine == 0) {
                        JsonTools.query(root, query).joinToString("\n\n") { it.toString() }
                    } else {
                        JmespathEngine.searchString(root, query)
                    }
                }
                5 -> {
                    val root = JsonTools.parse(input)
                    when (convertFormat) {
                        0 -> JsonFormatConverters.toYaml(root)
                        1 -> JsonFormatConverters.toXml(root)
                        2 -> JsonFormatConverters.toToml(root)
                        3 -> JsonFormatConverters.toJson5(root)
                        4 -> JsonFormatConverters.toProperties(root)
                        5 -> JsonFormatConverters.toUrlParams(root)
                        else -> JsonCsvEngine.jsonToCsv(input)
                    }
                }
                else -> ""
            }
        }
    }
    val treeResult = rememberComputation(70, input, mode) {
        if (mode == 4) runCatching { JsonTools.parse(input) } else null
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(
                    tr("格式化", "Format"),
                    tr("压缩", "Minify"),
                    "TypeScript",
                    "查询",
                    tr("树视图", "Tree"),
                    tr("转换", "Convert"),
                ),
                selectedIndex = mode,
                onSelect = { mode = it },
            )
        }
        if (mode == 0) {
            ConfigLine(tr("缩进", "Indent")) {
                OptionChips(listOf("2", "4"), indent, onSelect = { indent = it })
            }
            ConfigLine(tr("键排序", "Sort keys")) {
                OptionChips(sortModes, sortMode, onSelect = { sortMode = it })
            }
        }
        if (mode == 3) {
            ConfigLine(tr("引擎", "Engine")) {
                OptionChips(
                    options = listOf("JSONPath", "JMESPath"),
                    selectedIndex = queryEngine,
                    onSelect = { next ->
                        if (next != queryEngine) query = if (next == 1) "@" else "$"
                        queryEngine = next
                    },
                )
            }
            LabeledField(
                label = if (queryEngine == 0) "JSONPath" else "JMESPath",
                value = query,
                onValueChange = { query = it },
                placeholder = if (queryEngine == 0) {
                    "items[0].name 或 $.items[0].name"
                } else {
                    "items[?price < `10`].name"
                },
            )
        }
        if (mode == 5) {
            ConfigLine(tr("目标格式", "Target format")) {
                OptionChips(convertFormats, convertFormat, onSelect = { convertFormat = it })
            }
        }
    }
    EditorPanel(
        title = "JSON",
        value = input,
        onValueChange = {
            input = it
            repairMessage = null
        },
        placeholder = "{\"name\":\"Qraft\",\"tools\":46}",
        actions = {
            ActionChip(
                text = tr("修复 JSON", "Repair JSON"),
                onClick = {
                    val repaired = JsonRepair.repair(input)
                if (repaired.fixed) {
                    input = repaired.text
                    repairOk = true
                    repairMessage = if (repaired.actions.isEmpty()) {
                        strings.t("输入已是合法 JSON，无需修复。", "Input is already valid JSON; nothing to repair.")
                    } else {
                        val summary = repaired.actions.joinToString(" · ") { action ->
                            "${repairKindLabel(action.kind, strings)}×${action.count}"
                        }
                        strings.t("已修复：$summary", "Repaired: $summary")
                    }
                } else {
                    repairOk = false
                    repairMessage = strings.t(
                        "未能自动修复：存在需要人工判断的语法问题（如字符串内裸换行或坏转义）。",
                        "Could not repair automatically: the input contains syntax that needs manual judgment (such as raw newlines inside strings or bad escapes).",
                    )
                }
                },
            )
        },
    )
    repairMessage?.let { message ->
        Spacer(Modifier.height(10.dp))
        if (repairOk) InfoCard(message) else ErrorCard(message)
    }
    val sniffed = rememberComputation(100, input, mode) {
        if (mode == 0 && input.isNotBlank()) JsonTools.sniffFormat(input) else "json"
    }
    if (mode == 0 && sniffed != null && sniffed != "json" && sniffed != "empty") {
        Spacer(Modifier.height(10.dp))
        InfoCard(
            strings.t(
                "输入看起来是 $sniffed 格式；JSON 格式化仅接受严格 JSON，可先转换为 JSON 或使用「修复 JSON」。",
                "Input looks like $sniffed; JSON formatting accepts strict JSON only. Convert it or use Repair JSON first.",
            ),
        )
    }
    Spacer(Modifier.height(12.dp))
    if (mode == 4) {
        val tree = treeResult
        when {
            input.isBlank() -> InfoCard(tr("输入 JSON 后在此展开对象与数组。", "Enter JSON to browse objects and arrays here."))
            tree == null -> InfoCard(tr("正在构建树视图…", "Building tree view…"))
            tree.isSuccess -> JsonTreePanel(tree.getOrThrow())
            else -> ErrorCard(tree.exceptionOrNull()?.message ?: tr("JSON 解析失败", "JSON parse failed"))
        }
    } else {
        val output = result?.getOrNull().orEmpty()
        val outputTitle = when (mode) {
            3 -> if (queryEngine == 0) "JSONPath" else "JMESPath"
            5 -> "${convertFormats[convertFormat]} · ${tr("转换结果", "Converted")}"
            else -> tr("结果", "Result")
        }
        EditorPanel(
            title = outputTitle,
            value = output,
            onValueChange = {},
            readOnly = true,
            actions = { CopyAction(output) },
        )
        result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "JSON 处理失败") }
    }
}

@Composable
fun SqlFormatterToolScreen() {
    var uppercase by remember { mutableStateOf(false) }
    var indent by remember { mutableStateOf(0) }
    var dialect by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    val dialects = listOf("standard", "mysql", "postgres")
    val output = rememberComputation(70, input, uppercase, indent, dialect) {
        runCatching {
            if (input.isBlank()) "" else SqlFormatter.format(input, uppercase, if (indent == 0) 2 else 4, dialects[dialect])
        }
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            ToggleLine(tr("关键字大写", "Uppercase keywords"), uppercase) { uppercase = it }
        }
        ConfigLine(tr("缩进", "Indent")) {
            OptionChips(listOf("2", "4"), indent, onSelect = { indent = it })
        }
        ConfigLine(tr("方言", "Dialect")) {
            OptionChips(listOf(tr("标准", "Standard"), "MySQL", "PostgreSQL"), dialect, onSelect = { dialect = it })
        }
    }
    EditorPanel(
        title = "SQL",
        value = input,
        onValueChange = { input = it },
        placeholder = "select id,name from users where id=1",
    )
    Spacer(Modifier.height(12.dp))
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorCard(it.message ?: "SQL 格式化失败") }
}

@Composable
fun XmlFormatterToolScreen() {
    var minify by remember { mutableStateOf(false) }
    var input by remember { mutableStateOf("") }
    val output = rememberComputation(70, input, minify) {
        runCatching { if (input.isBlank()) "" else if (minify) XmlFormatter.minify(input) else XmlFormatter.format(input) }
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
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorCard(it.message ?: "XML 格式化失败") }
}

@Composable
fun YamlFormatterToolScreen() {
    var minify by remember { mutableStateOf(false) }
    var indent by remember { mutableStateOf(0) }
    var sortKeys by remember { mutableStateOf(false) }
    var input by remember { mutableStateOf("") }
    val output = rememberComputation(70, input, minify, indent, sortKeys) {
        runCatching {
            if (input.isBlank()) {
                ""
            } else if (minify) {
                YamlFormatter.minify(input)
            } else {
                YamlFormatter.format(input, if (indent == 0) 2 else 4, sortKeys)
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(tr("格式化", "Format"), tr("压缩", "Minify")),
                selectedIndex = if (minify) 1 else 0,
                onSelect = { minify = it == 1 },
            )
        }
        if (!minify) {
            ConfigLine(tr("缩进", "Indent")) {
                OptionChips(listOf("2", "4"), indent, onSelect = { indent = it })
            }
            ConfigLine(tr("选项", "Options")) {
                ToggleLine(tr("键排序", "Sort keys"), sortKeys) { sortKeys = it }
            }
        }
    }
    EditorPanel(
        title = "YAML",
        value = input,
        onValueChange = { input = it },
        placeholder = "name: Qraft\nfeatures:\n  - local-first\n  - bilingual",
    )
    Spacer(Modifier.height(12.dp))
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorCard(it.message ?: "YAML 格式化失败") }
}

@Composable
fun TomlFormatterToolScreen() {
    var minify by remember { mutableStateOf(false) }
    var indent by remember { mutableStateOf(0) }
    var alignEntries by remember { mutableStateOf(false) }
    var reorderKeys by remember { mutableStateOf(false) }
    var input by remember { mutableStateOf("") }
    val output = rememberComputation(70, input, minify, indent, alignEntries, reorderKeys) {
        runCatching {
            if (input.isBlank()) {
                ""
            } else if (minify) {
                TomlFormatter.minify(input)
            } else {
                TomlFormatter.format(
                    input,
                    if (indent == 0) 2 else 4,
                    alignEntries = alignEntries,
                    reorderKeys = reorderKeys,
                )
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(tr("格式化", "Format"), tr("压缩", "Minify")),
                selectedIndex = if (minify) 1 else 0,
                onSelect = { minify = it == 1 },
            )
        }
        if (!minify) {
            ConfigLine(tr("缩进", "Indent")) {
                OptionChips(listOf("2", "4"), indent, onSelect = { indent = it })
            }
            ConfigLine(tr("选项", "Options")) {
                Column {
                    ToggleLine(tr("等号对齐", "Align entries"), alignEntries) { alignEntries = it }
                    ToggleLine(tr("键排序", "Reorder keys"), reorderKeys) { reorderKeys = it }
                }
            }
        }
    }
    EditorPanel(
        title = "TOML",
        value = input,
        onValueChange = { input = it },
        placeholder = "[app]\nname=\"Qraft\"\nversion=\"0.1.0\"",
    )
    Spacer(Modifier.height(12.dp))
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorCard(it.message ?: "TOML 格式化失败") }
}
