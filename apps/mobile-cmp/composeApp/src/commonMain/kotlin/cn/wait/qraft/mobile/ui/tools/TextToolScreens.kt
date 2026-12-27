package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateIntAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.DiffEngine
import cn.wait.qraft.mobile.core.engines.DiffKind
import cn.wait.qraft.mobile.core.engines.DiffLine
import cn.wait.qraft.mobile.core.engines.DuplicateDetector
import cn.wait.qraft.mobile.core.engines.DuplicateMatchMode
import cn.wait.qraft.mobile.core.engines.DuplicateResult
import cn.wait.qraft.mobile.core.engines.ExtractPreset
import cn.wait.qraft.mobile.core.engines.LatexLayout
import cn.wait.qraft.mobile.core.engines.LatexMath
import cn.wait.qraft.mobile.core.engines.ListCompareMode
import cn.wait.qraft.mobile.core.engines.ListComparer
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MdBlock
import cn.wait.qraft.mobile.core.engines.MermaidDiagram
import cn.wait.qraft.mobile.core.engines.MermaidEngine
import cn.wait.qraft.mobile.core.engines.TextOp
import cn.wait.qraft.mobile.core.engines.TextStats
import cn.wait.qraft.mobile.core.engines.TextWorkspace
import cn.wait.qraft.mobile.core.engines.UnduplicateMode
import cn.wait.qraft.mobile.core.engines.applyTextOp
import cn.wait.qraft.mobile.core.engines.textStats
import cn.wait.qraft.mobile.ui.components.LinearInput
import cn.wait.qraft.mobile.ui.components.MathBlockView
import cn.wait.qraft.mobile.ui.components.MermaidDiagramView
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.Switch
import cn.wait.qraft.mobile.ui.components.rememberComputation
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun TextProcessorToolScreen() {
    var panel by remember { mutableStateOf(0) }
    var op by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var spaceAsPlus by remember { mutableStateOf(false) }
    var findText by remember { mutableStateOf("") }
    var replaceText by remember { mutableStateOf("") }
    var regexMode by remember { mutableStateOf(true) }
    var caseSensitive by remember { mutableStateOf(false) }
    var extractPreset by remember { mutableStateOf(0) }
    val ops = TextOp.entries
    val presets = ExtractPreset.entries
    val language = cn.wait.qraft.mobile.core.LocalStrings.current.language
    val result = rememberComputation(
        70,
        input,
        panel,
        op,
        spaceAsPlus,
        findText,
        replaceText,
        regexMode,
        caseSensitive,
        extractPreset,
    ) {
        runCatching {
            when (panel) {
                0 -> applyTextOp(input, ops[op], spaceAsPlus && ops[op] == TextOp.UrlEncode)
                1 -> TextWorkspace.findReplace(input, findText, replaceText, regexMode, caseSensitive).getOrThrow()
                2 -> TextWorkspace.extract(input, presets[extractPreset])
                else -> TextWorkspace.wordFrequency(input).joinToString("\n") { "${it.value}\t${it.count}" }
            }
        }
    }
    val stats = rememberComputation(70, input) { textStats(input) } ?: TextStats(0, 0, 0, 0, 0, 0, 0)
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = listOf(
                    tr("转换", "Transform"),
                    tr("查找替换", "Find & replace"),
                    tr("提取", "Extract"),
                    tr("词频", "Word frequency"),
                ),
                selectedIndex = panel,
                onSelect = { panel = it },
            )
        }
        when (panel) {
            0 -> {
                ConfigLine(tr("操作", "Operation")) {
                    OptionChips(
                        options = ops.map { if (language == cn.wait.qraft.mobile.core.AppLanguage.En) it.en else it.zh },
                        selectedIndex = op,
                        onSelect = { op = it },
                    )
                }
                if (ops[op] == TextOp.UrlEncode) {
                    ConfigLine("URL") {
                        ToggleLine(tr("空格转 +", "Space as +"), spaceAsPlus) { spaceAsPlus = it }
                    }
                }
            }
            1 -> {
                LabeledField(tr("查找", "Find"), findText, { findText = it }, tr("要查找的文本或正则", "Text or regex to find"))
                LabeledField(tr("替换为", "Replace with"), replaceText, { replaceText = it }, tr("支持 $1 捕获组", "Supports $1 capture groups"))
                ConfigLine(tr("选项", "Options")) {
                    Column {
                        ToggleLine(tr("正则表达式", "Regular expression"), regexMode) { regexMode = it }
                        ToggleLine(tr("区分大小写", "Case sensitive"), caseSensitive) { caseSensitive = it }
                    }
                }
            }
            2 -> {
                ConfigLine(tr("类型", "Preset")) {
                    OptionChips(
                        options = presets.map { if (language == cn.wait.qraft.mobile.core.AppLanguage.En) it.en else it.zh },
                        selectedIndex = extractPreset,
                        onSelect = { extractPreset = it },
                    )
                }
            }
            else -> {
                InfoCard(
                    tr(
                        "按空白切分输入并统计词频，结果按「次数降序、首次出现顺序」排列，格式为 值<TAB>次数。",
                        "Splits input on whitespace and ranks words by count (then first appearance), as value<TAB>count.",
                    ),
                )
            }
        }
    }
    EditorPanel(
        title = tr("输入", "Input"),
        value = input,
        onValueChange = { input = it },
        placeholder = tr("粘贴或输入文本", "Paste or type text"),
    )
    Spacer(Modifier.height(10.dp))
    QraftCard(Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Stat(tr("字符", "Chars"), stats.chars)
            Stat(tr("无空格", "No spaces"), stats.charsNoSpaces)
            Stat(tr("单词", "Words"), stats.words)
            Stat(tr("字节", "Bytes"), stats.bytes)
        }
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Stat(tr("行", "Lines"), stats.lines)
            Stat(tr("句", "Sentences"), stats.sentences)
            Stat(tr("段落", "Paragraphs"), stats.paragraphs)
        }
    }
    Spacer(Modifier.height(10.dp))
    val output = result?.getOrNull().orEmpty()
    val outputTitle = when (panel) {
        1 -> tr("替换结果", "Replaced")
        2 -> tr("提取结果", "Extracted")
        3 -> tr("词频（值 / 次数）", "Word frequency (value / count)")
        else -> tr("结果", "Result")
    }
    EditorPanel(
        title = outputTitle,
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: tr("处理失败", "Processing failed")) }
}

@Composable
private fun Stat(label: String, value: Int) {
    val animated by animateIntAsState(
        targetValue = value,
        animationSpec = tween(240, easing = FastOutSlowInEasing),
        label = "text-stat-$label",
    )
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(animated.toString(), style = Linear.Title, color = Linear.Ink)
        Text(label, style = Linear.Caption, color = Linear.Ink3)
    }
}

@Composable
fun TextCompareToolScreen() {
    var left by remember { mutableStateOf("") }
    var right by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var ignoreWhitespace by remember { mutableStateOf(false) }
    var onlyChanges by remember { mutableStateOf(false) }
    val diffResult = rememberComputation(90, left, right, ignoreCase, ignoreWhitespace) {
        runCatching { DiffEngine.diffLines(left, right, ignoreCase, ignoreWhitespace) }
    }
    val diff = diffResult?.getOrNull().orEmpty()
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine(tr("忽略空白", "Ignore whitespace"), ignoreWhitespace) { ignoreWhitespace = it }
                ToggleLine(tr("仅显示变更行", "Changed lines only"), onlyChanges) { onlyChanges = it }
            }
        }
    }
    EditorPanel(tr("原文 A", "Original A"), left, { left = it }, minLines = 5, maxLines = 8)
    Spacer(Modifier.height(10.dp))
    EditorPanel(tr("原文 B", "Original B"), right, { right = it }, minLines = 5, maxLines = 8)
    Spacer(Modifier.height(10.dp))
    val added = diff.count { it.kind == DiffKind.Added }
    val removed = diff.count { it.kind == DiffKind.Removed }
    QraftCard(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("差异", "Differences"), style = Linear.Title, color = Linear.Ink, modifier = Modifier.weight(1f))
            cn.wait.qraft.mobile.ui.components.SmallPill("+$added", Linear.Ok)
            Spacer(Modifier.padding(3.dp))
            cn.wait.qraft.mobile.ui.components.SmallPill("-$removed", Linear.Urgent)
            CopyAction(DiffEngine.unified(diff))
        }
        DiffPanel(diff, onlyChanges)
    }
    diffResult?.exceptionOrNull()?.let { ErrorCard(it.message ?: tr("比较失败", "Comparison failed")) }
}

@Composable
private fun DiffPanel(diff: List<DiffLine>, onlyChanges: Boolean = false) {
    val shown = remember(diff, onlyChanges) {
        if (onlyChanges) diff.filter { it.kind != DiffKind.Same } else diff
    }
    if (shown.isEmpty()) {
        Text(
            text = if (onlyChanges) {
                tr("没有变更行。", "No changed lines.")
            } else {
                tr("两个文本完全一致。", "The two texts are identical.")
            },
            style = Linear.Caption,
            color = Linear.Ink2,
            modifier = Modifier.padding(start = 6.dp, top = 8.dp, bottom = 4.dp),
        )
        return
    }
    val panelHeight = (shown.size * 22 + 8).coerceIn(48, 360).dp
    val okHighlight = Linear.Ok.copy(alpha = 0.24f)
    val urgentHighlight = Linear.Urgent.copy(alpha = 0.24f)
    LazyColumn(
        modifier = Modifier
            .fillMaxWidth()
            .height(panelHeight)
            .clip(Linear.ChipShape),
    ) {
        itemsIndexed(shown) { _, line ->
            val background = when (line.kind) {
                DiffKind.Added -> Linear.OkSoft
                DiffKind.Removed -> Linear.UrgentSoft
                DiffKind.Same -> Color.Transparent
            }
            val highlight = when (line.kind) {
                DiffKind.Added -> okHighlight
                DiffKind.Removed -> urgentHighlight
                DiffKind.Same -> Color.Transparent
            }
            Row(
                modifier = Modifier.fillMaxWidth().background(background).padding(horizontal = 6.dp, vertical = 2.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Text(
                    text = line.oldLine?.toString().orEmpty(),
                    fontSize = 10.sp,
                    lineHeight = 16.sp,
                    fontFamily = FontFamily.Monospace,
                    color = Linear.Ink3,
                    modifier = Modifier.width(22.dp),
                )
                Text(
                    text = line.newLine?.toString().orEmpty(),
                    fontSize = 10.sp,
                    lineHeight = 16.sp,
                    fontFamily = FontFamily.Monospace,
                    color = Linear.Ink3,
                    modifier = Modifier.width(22.dp),
                )
                Text(
                    text = when (line.kind) {
                        DiffKind.Added -> "+"
                        DiffKind.Removed -> "-"
                        DiffKind.Same -> " "
                    },
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                    fontFamily = FontFamily.Monospace,
                    color = when (line.kind) {
                        DiffKind.Added -> Linear.Ok
                        DiffKind.Removed -> Linear.Urgent
                        DiffKind.Same -> Linear.Ink2
                    },
                    modifier = Modifier.width(12.dp),
                )
                Text(
                    text = diffAnnotated(line, highlight),
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                    fontFamily = FontFamily.Monospace,
                    color = Linear.Ink,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

/** 把行内词级差异区间渲染为高亮片段的等宽文本。 */
@Composable
private fun diffAnnotated(line: DiffLine, highlight: Color): AnnotatedString {
    return remember(line, highlight) {
        if (line.spans.isEmpty()) {
            AnnotatedString(line.text.ifEmpty { " " })
        } else {
            buildAnnotatedString {
                var cursor = 0
                for (span in line.spans) {
                    val start = span.start.coerceIn(0, line.text.length)
                    val end = span.end.coerceIn(start, line.text.length)
                    if (start > cursor) append(line.text.substring(cursor, start))
                    if (end > start) {
                        withStyle(SpanStyle(background = highlight)) {
                            append(line.text.substring(start, end))
                        }
                        cursor = end
                    }
                }
                if (cursor < line.text.length) append(line.text.substring(cursor))
            }
        }
    }
}

@Composable
fun ListComparerToolScreen() {
    var left by remember { mutableStateOf("") }
    var right by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(true) }
    var trim by remember { mutableStateOf(true) }
    var sort by remember { mutableStateOf(false) }
    var mode by remember { mutableStateOf(0) }
    var withCounts by remember { mutableStateOf(false) }
    val modes = ListCompareMode.entries
    val language = cn.wait.qraft.mobile.core.LocalStrings.current.language
    val rows = rememberComputation(80, left, right, ignoreCase, sort, trim, mode) {
        ListComparer.compareWithCounts(left, right, modes[mode], ignoreCase, trim, sort = sort)
    } ?: emptyList()
    val output = rows.joinToString("\n") { row ->
        if (withCounts) "${row.value}\t${row.count}" else row.value
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(
                options = modes.map { if (language == cn.wait.qraft.mobile.core.AppLanguage.En) it.en else it.zh },
                selectedIndex = mode,
                onSelect = { mode = it },
            )
        }
        ConfigLine(tr("选项", "Options")) {
            Column {
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine(tr("忽略首尾空白", "Trim lines"), trim) { trim = it }
                ToggleLine(tr("排序结果", "Sort results"), sort) { sort = it }
                ToggleLine(tr("显示出现次数", "Show counts"), withCounts) { withCounts = it }
            }
        }
    }
    EditorPanel(tr("列表 A", "List A"), left, { left = it }, minLines = 5, maxLines = 8)
    Spacer(Modifier.height(10.dp))
    EditorPanel(tr("列表 B", "List B"), right, { right = it }, minLines = 5, maxLines = 8)
    Spacer(Modifier.height(10.dp))
    val modeLabel = if (language == cn.wait.qraft.mobile.core.AppLanguage.En) modes[mode].en else modes[mode].zh
    EditorPanel(
        title = "$modeLabel · ${rows.size}",
        value = output,
        onValueChange = {},
        readOnly = true,
        minLines = 6,
        maxLines = 12,
        actions = { CopyAction(output) },
    )
}

@Composable
fun DuplicateDetectorToolScreen() {
    var input by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var trim by remember { mutableStateOf(true) }
    var matchMode by remember { mutableStateOf(0) }
    var offset by remember { mutableStateOf("0") }
    var length by remember { mutableStateOf("1") }
    var uniqMode by remember { mutableStateOf(0) }
    var includeUnique by remember { mutableStateOf(false) }
    var exportMessage by remember { mutableStateOf<String?>(null) }
    val strings = cn.wait.qraft.mobile.core.LocalStrings.current
    val saver = rememberTextSaver { ok ->
        exportMessage = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val matchModes = DuplicateMatchMode.entries
    val uniqModes = UnduplicateMode.entries
    val language = cn.wait.qraft.mobile.core.LocalStrings.current.language
    val offsetNum = offset.toIntOrNull()
    val lengthNum = length.toIntOrNull()
    val configValid = matchMode == 0 || (
        offsetNum != null && offsetNum >= 0 && lengthNum != null && lengthNum >= 0
        )
    val result = rememberComputation<Result<DuplicateResult>?>(
        80,
        input,
        ignoreCase,
        trim,
        matchMode,
        offset,
        length,
        uniqMode,
        includeUnique,
    ) {
        if (!configValid) {
            null
        } else {
            runCatching {
                DuplicateDetector.analyzeDetailed(
                    text = input,
                    ignoreCase = ignoreCase,
                    trim = trim,
                    mode = matchModes[matchMode],
                    offset = offsetNum ?: 0,
                    length = lengthNum ?: 0,
                    uniqMode = uniqModes[uniqMode],
                    includeUnique = includeUnique,
                )
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("匹配", "Match")) {
            OptionChips(
                options = matchModes.map { if (language == cn.wait.qraft.mobile.core.AppLanguage.En) it.en else it.zh },
                selectedIndex = matchMode,
                onSelect = { matchMode = it },
            )
        }
        if (matchMode == 1) {
            ConfigLine(tr("偏移 / 长度", "Offset / length")) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    LinearInput(
                        value = offset,
                        onValueChange = { offset = it.filter { ch -> ch.isDigit() } },
                        placeholder = "0",
                        modifier = Modifier.weight(1f),
                    )
                    LinearInput(
                        value = length,
                        onValueChange = { length = it.filter { ch -> ch.isDigit() } },
                        placeholder = "1",
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
        ConfigLine(tr("去重策略", "Dedupe")) {
            OptionChips(
                options = uniqModes.map { if (language == cn.wait.qraft.mobile.core.AppLanguage.En) it.en else it.zh },
                selectedIndex = uniqMode,
                onSelect = { uniqMode = it },
            )
        }
        ConfigLine(tr("选项", "Options")) {
            Column {
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine(tr("忽略首尾空白", "Trim lines"), trim) { trim = it }
                ToggleLine(tr("统计不重复项", "Include unique rows"), includeUnique) { includeUnique = it }
            }
        }
    }
    EditorPanel(
        title = tr("输入", "Input"),
        value = input,
        onValueChange = { input = it },
        placeholder = tr("每行一条记录", "One entry per line"),
    )
    Spacer(Modifier.height(10.dp))
    val data = result?.getOrNull()
    if (!configValid) {
        ErrorCard(tr("偏移与长度必须是非负整数。", "Offset and length must be non-negative integers."))
    } else if (data != null) {
        val statsRows = buildList {
            add(tr("总行数", "Total lines") to data.totalLines.toString())
            add(tr("唯一键", "Distinct keys") to data.uniqueLines.toString())
            add(tr("多余重复行", "Duplicate lines") to data.duplicateLineCount.toString())
            if (data.orphanLines > 0) add(tr("无有效子串行", "Rows without substring") to data.orphanLines.toString())
        }
        ResultCard(title = tr("统计", "Statistics"), rows = statsRows)
        val table = if (includeUnique) data.tableRows else data.groups
        if (table.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            ResultCard(
                title = if (includeUnique) {
                    tr("全部分组（前 50）", "All groups (top 50)")
                } else {
                    tr("重复分组（前 50）", "Duplicate groups (top 50)")
                },
                rows = table.take(50).map { group ->
                    group.line.ifEmpty { tr("(空行)", "(empty line)") } to "×${group.count}"
                },
                copyAll = false,
            )
            Spacer(Modifier.height(10.dp))
            val tsv = buildString {
                append("value\tcount\n")
                table.forEach { group ->
                    append(group.line.replace("\t", " ").replace("\n", " ")).append('\t').append(group.count).append('\n')
                }
            }
            EditorPanel(
                title = tr("TSV（可复制 / 导出）", "TSV (copy / export)"),
                value = tsv,
                onValueChange = {},
                readOnly = true,
                minLines = 3,
                maxLines = 6,
                actions = { CopyAction(tsv) },
            )
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                SecondaryButton(tr("导出 TSV", "Export TSV"), {
                    saver.save("duplicates.tsv", "text/tab-separated-values", tsv)
                })
                exportMessage?.let { message ->
                    Text(message, style = Linear.Caption, color = Linear.AccentInk)
                }
            }
        }
        Spacer(Modifier.height(10.dp))
        val output = data.deduped
        EditorPanel(
            title = tr("去重结果", "Deduplicated"),
            value = output,
            onValueChange = {},
            readOnly = true,
            actions = { CopyAction(output) },
        )
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: tr("去重失败", "Deduplication failed")) }
}

@Composable
fun MarkdownToolScreen() {
    var input by remember {
        mutableStateOf("# Qraft\n\n本地优先的**开发者工具箱**。\n\n- 46 个工具\n- 中英双语\n\n> 数据不离开设备。\n")
    }
    var mode by remember { mutableStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    val strings = cn.wait.qraft.mobile.core.LocalStrings.current
    val open = rememberTextOpener(
        onError = {
            message = cn.wait.qraft.mobile.core.localizeError(
                it.message ?: strings.t("打开失败", "Open failed"),
                strings.language,
            )
        },
    ) { name, text ->
        input = text
        message = strings.t("已打开 $name", "Opened $name")
    }
    val saver = rememberTextSaver { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    val html = rememberComputation(90, input) { MarkdownEngine.renderHtml(input) } ?: ""
    ToolConfig {
        ConfigLine(tr("视图", "View")) {
            OptionChips(listOf(tr("预览", "Preview"), tr("HTML", "HTML")), mode, onSelect = { mode = it })
        }
    }
    ToolActionRow {
        ActionChip(text = tr("打开", "Open"), onClick = { open() })
        ActionChip(
            text = tr("导出 Markdown", "Export MD"),
            onClick = { saver.save("document.md", "text/markdown", input) },
        )
        ActionChip(
            text = tr("导出 HTML", "Export HTML"),
            onClick = { saver.save("document.html", "text/html", html) },
        )
    }
    message?.let {
        Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(bottom = 8.dp))
    }
    EditorPanel(
        title = "Markdown",
        value = input,
        onValueChange = { input = it },
        minLines = 8,
        maxLines = 14,
    )
    Spacer(Modifier.height(12.dp))
    if (mode == 0) {
        QraftCard(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("预览", "Preview"), style = Linear.Meta, color = Linear.Ink2, modifier = Modifier.weight(1f))
                CopyAction(html)
            }
            MarkdownPreview(input)
        }
    } else {
        EditorPanel(
            title = "HTML",
            value = html,
            onValueChange = {},
            readOnly = true,
            actions = { CopyAction(html) },
        )
    }
}

@Composable
private fun MarkdownPreview(markdown: String) {
    val blocks = remember(markdown) { MarkdownEngine.parse(markdown) }
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    val headingPositions = remember { mutableStateMapOf<Int, Int>() }
    val outline = remember(blocks) {
        blocks.mapIndexedNotNull { index, block ->
            if (block is MdBlock.Heading) Triple(index, block.level, block.text) else null
        }
    }
    Column(Modifier.fillMaxWidth()) {
        if (outline.size > 1) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(top = 6.dp, bottom = 2.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                outline.forEach { (index, level, title) ->
                    val label = "H$level · $title"
                    androidx.compose.foundation.layout.Box(
                        modifier = Modifier
                            .clip(Linear.ChipShape)
                            .background(Linear.Surface2)
                            .clickable {
                                scope.launch {
                                    scroll.animateScrollTo(headingPositions[index]?.coerceAtLeast(0) ?: 0)
                                }
                            }
                            .padding(horizontal = 8.dp, vertical = 5.dp),
                    ) {
                        Text(label, style = Linear.MetaSmall, color = Linear.Ink2, maxLines = 1)
                    }
                }
            }
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 420.dp)
                .verticalScroll(scroll),
        ) {
            blocks.forEachIndexed { index, block ->
                val positionModifier = Modifier.onGloballyPositioned { coordinates ->
                    headingPositions[index] = coordinates.positionInParent().y.toInt()
                }
                when (block) {
                    is MdBlock.Heading -> {
                        val headingText = remember(block.text) { MarkdownEngine.annotated(block.text) }
                        Text(
                            text = headingText,
                            style = if (block.level == 1) Linear.PageTitle else Linear.Title.copy(
                                fontSize = if (block.level == 2) 20.sp else 17.sp,
                                lineHeight = if (block.level == 2) 28.sp else 24.sp,
                            ),
                            color = Linear.Ink,
                            modifier = positionModifier.padding(top = 8.dp, bottom = 4.dp),
                        )
                    }
                    is MdBlock.Paragraph -> {
                        val paragraphText = remember(block.text) { MarkdownEngine.annotated(block.text) }
                        Text(
                            text = paragraphText,
                            style = Linear.Body,
                            color = Linear.Ink,
                            modifier = Modifier.padding(vertical = 4.dp),
                        )
                    }
                    is MdBlock.Math -> Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 6.dp)
                            .clip(Linear.ChipShape)
                            .background(Linear.Surface2)
                            .padding(vertical = 10.dp, horizontal = 12.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        MathBlockView(
                            node = remember(block.tex) { LatexLayout.parse(block.tex) },
                        )
                        Text(
                            text = LatexMath.render(block.tex),
                            style = Linear.Caption,
                            color = Linear.Ink3,
                            modifier = Modifier.padding(top = 4.dp),
                            maxLines = 2,
                        )
                    }
                    is MdBlock.Quote -> {
                        val quoteText = remember(block.text) { MarkdownEngine.annotated(block.text) }
                        Text(
                            text = quoteText,
                            style = Linear.Subtitle,
                            color = Linear.Ink2,
                            modifier = Modifier
                                .padding(vertical = 4.dp)
                                .clip(Linear.ChipShape)
                                .background(Linear.Surface1)
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                        )
                    }
                    is MdBlock.Bullet -> Column(Modifier.padding(vertical = 2.dp)) {
                        block.items.forEachIndexed { itemIndex, item ->
                            val state = block.taskStates.getOrNull(itemIndex)
                            val prefix = when (state) {
                                true -> "☑ "
                                false -> "☐ "
                                null -> if (block.ordered) "${itemIndex + 1}. " else "• "
                            }
                            val itemText = remember(item, prefix) { prefix + MarkdownEngine.annotated(item) }
                            Text(
                                text = itemText,
                                style = Linear.Body,
                                color = Linear.Ink,
                                modifier = Modifier.padding(start = 8.dp, top = 2.dp),
                            )
                        }
                    }
                    is MdBlock.Table -> Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 6.dp)
                            .horizontalScroll(rememberScrollState()),
                    ) {
                        TableRowCells(block.headers, header = true)
                        block.rows.forEach { row -> TableRowCells(row, header = false) }
                    }
                    is MdBlock.Code -> {
                        val isMermaid = block.language.equals("mermaid", ignoreCase = true)
                        val mermaidDiagram = if (isMermaid) {
                            remember(block.code) { MermaidEngine.parse(block.code) }
                        } else {
                            null
                        }
                        val supported = mermaidDiagram is MermaidDiagram.Flowchart ||
                            mermaidDiagram is MermaidDiagram.Sequence ||
                            mermaidDiagram is MermaidDiagram.Pie ||
                            mermaidDiagram is MermaidDiagram.Relation
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 4.dp)
                                .clip(Linear.ChipShape)
                                .background(Linear.Surface1),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(start = 10.dp, end = 4.dp, top = 2.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                val label = when (mermaidDiagram) {
                                    is MermaidDiagram.Flowchart -> tr("mermaid · 流程图", "mermaid · flowchart")
                                    is MermaidDiagram.Sequence -> tr("mermaid · 时序图", "mermaid · sequence")
                                    is MermaidDiagram.Pie -> tr("mermaid · 饼图", "mermaid · pie")
                                    is MermaidDiagram.Relation -> when (mermaidDiagram.graph.kind) {
                                        "stateDiagram" -> tr("mermaid · 状态图", "mermaid · state")
                                        "classDiagram" -> tr("mermaid · 类图", "mermaid · class")
                                        "erDiagram" -> tr("mermaid · ER 图", "mermaid · ER")
                                        else -> "mermaid · ${mermaidDiagram.graph.kind}"
                                    }
                                    else -> block.language.ifEmpty { "code" }
                                }
                                Text(
                                    label,
                                    style = Linear.MetaSmall,
                                    color = Linear.Ink3,
                                    modifier = Modifier.weight(1f),
                                )
                                CopyAction(block.code)
                            }
                            if (mermaidDiagram != null && supported) {
                                MermaidDiagramView(
                                    diagram = mermaidDiagram,
                                    modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp),
                                )
                            } else {
                                if (mermaidDiagram is MermaidDiagram.Unsupported && isMermaid) {
                                    Text(
                                        text = mermaidDiagram.reason + tr("，显示源码。", "; showing source."),
                                        style = Linear.Caption,
                                        color = Linear.Ink3,
                                        modifier = Modifier.padding(start = 10.dp, end = 10.dp, top = 2.dp),
                                    )
                                }
                                Text(
                                    text = block.code,
                                    style = Linear.CodeArea.copy(fontSize = 12.sp, lineHeight = 18.sp),
                                    color = Linear.Ink,
                                    modifier = Modifier.padding(start = 10.dp, end = 10.dp, bottom = 10.dp, top = 2.dp),
                                )
                            }
                        }
                    }
                    MdBlock.Divider -> Box(
                        Modifier.fillMaxWidth().padding(vertical = 8.dp).height(1.dp).background(Linear.Hairline),
                    )
                }
            }
        }
    }
}

@Composable
private fun TableRowCells(cells: List<String>, header: Boolean) {
    val annotatedCells = remember(cells) { cells.map(MarkdownEngine::annotated) }
    Row(
        modifier = Modifier.background(if (header) Linear.Surface2 else Linear.Surface1),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        annotatedCells.forEach { cell ->
            Text(
                text = cell,
                style = if (header) Linear.MetaSmall else Linear.MetaRegular,
                color = if (header) Linear.Ink else Linear.Ink2,
                modifier = Modifier.width(136.dp).padding(horizontal = 8.dp, vertical = 3.dp),
            )
        }
    }
}
