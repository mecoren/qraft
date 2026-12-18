package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.DiffEngine
import cn.wait.qraft.mobile.core.engines.DiffKind
import cn.wait.qraft.mobile.core.engines.DuplicateDetector
import cn.wait.qraft.mobile.core.engines.ListComparer
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MdBlock
import cn.wait.qraft.mobile.core.engines.TextOp
import cn.wait.qraft.mobile.core.engines.TextStats
import cn.wait.qraft.mobile.core.engines.applyTextOp
import cn.wait.qraft.mobile.core.engines.textStats
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.Switch
import cn.wait.qraft.mobile.ui.components.rememberComputation
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun TextProcessorToolScreen() {
    var op by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var spaceAsPlus by remember { mutableStateOf(false) }
    val ops = TextOp.entries
    val result = rememberComputation(70, input, op, spaceAsPlus) {
        runCatching { applyTextOp(input, ops[op], spaceAsPlus) }
    }
    val stats = rememberComputation(70, input) { textStats(input) } ?: TextStats(0, 0, 0, 0, 0, 0, 0)
    val language = cn.wait.qraft.mobile.core.LocalStrings.current.language
    ToolConfig {
        ConfigLine(tr("操作", "Operation")) {
            OptionChips(
                options = ops.map { if (language == cn.wait.qraft.mobile.core.AppLanguage.En) it.en else it.zh },
                selectedIndex = op,
                onSelect = { op = it },
            )
        }
        ConfigLine(tr("URL", "URL")) {
            ToggleLine(tr("空格转 +", "Space as +"), spaceAsPlus) { spaceAsPlus = it }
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
            Stat(tr("字符", "Chars"), stats.chars.toString())
            Stat(tr("无空格", "No spaces"), stats.charsNoSpaces.toString())
            Stat(tr("单词", "Words"), stats.words.toString())
            Stat(tr("字节", "Bytes"), stats.bytes.toString())
        }
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Stat(tr("行", "Lines"), stats.lines.toString())
            Stat(tr("句", "Sentences"), stats.sentences.toString())
            Stat(tr("段落", "Paragraphs"), stats.paragraphs.toString())
        }
    }
    Spacer(Modifier.height(10.dp))
    val output = result?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "处理失败") }
}

@Composable
private fun Stat(label: String, value: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(value, style = Linear.Title, color = Linear.Ink)
        Text(label, style = Linear.Caption, color = Linear.Ink3)
    }
}

@Composable
fun TextCompareToolScreen() {
    var left by remember { mutableStateOf("") }
    var right by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var ignoreWhitespace by remember { mutableStateOf(false) }
    val diffResult = rememberComputation(90, left, right, ignoreCase, ignoreWhitespace) {
        runCatching { DiffEngine.diffLines(left, right, ignoreCase, ignoreWhitespace) }
    }
    val diff = diffResult?.getOrNull().orEmpty()
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine(tr("忽略空白", "Ignore whitespace"), ignoreWhitespace) { ignoreWhitespace = it }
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
        DiffPanel(diff)
    }
    diffResult?.exceptionOrNull()?.let { ErrorCard(it.message ?: tr("比较失败", "Comparison failed")) }
}

@Composable
private fun DiffPanel(diff: List<cn.wait.qraft.mobile.core.engines.DiffLine>) {
    val shown = diff.take(300)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 360.dp)
            .verticalScroll(rememberScrollState())
            .clip(Linear.ChipShape),
    ) {
        shown.forEach { line ->
            val background = when (line.kind) {
                DiffKind.Added -> Linear.OkSoft
                DiffKind.Removed -> Linear.UrgentSoft
                DiffKind.Same -> Color.Transparent
            }
            Row(
                modifier = Modifier.fillMaxWidth().background(background).padding(horizontal = 6.dp, vertical = 2.dp),
            ) {
                Text(
                    text = when (line.kind) {
                        DiffKind.Added -> "+"
                        DiffKind.Removed -> "-"
                        DiffKind.Same -> " "
                    },
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace,
                    color = when (line.kind) {
                        DiffKind.Added -> Linear.Ok
                        DiffKind.Removed -> Linear.Urgent
                        DiffKind.Same -> Linear.Ink2
                    },
                )
                Text(
                    text = line.text.ifEmpty { " " },
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                    fontFamily = FontFamily.Monospace,
                    color = Linear.Ink,
                    modifier = Modifier.padding(start = 6.dp),
                )
            }
        }
        if (diff.size > shown.size) {
            Text(
                tr("仅显示前 300 行…", "Showing first 300 lines…"),
                fontSize = 12.sp,
                color = Linear.Ink2,
                modifier = Modifier.padding(8.dp),
            )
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
    val result = remember(left, right, ignoreCase, sort, trim) {
        ListComparer.compare(left, right, ignoreCase = ignoreCase, sort = sort, trim = trim)
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine(tr("忽略首尾空白", "Trim lines"), trim) { trim = it }
                ToggleLine(tr("排序结果", "Sort results"), sort) { sort = it }
            }
        }
    }
    EditorPanel(tr("列表 A", "List A"), left, { left = it }, minLines = 5, maxLines = 8)
    Spacer(Modifier.height(10.dp))
    EditorPanel(tr("列表 B", "List B"), right, { right = it }, minLines = 5, maxLines = 8)
    Spacer(Modifier.height(10.dp))
    ResultCard(
        tr("对比结果", "Comparison"),
        listOf(
            tr("仅 A", "Only A") to result.onlyA.joinToString(", ").ifEmpty { "—" },
            tr("仅 B", "Only B") to result.onlyB.joinToString(", ").ifEmpty { "—" },
            tr("共有", "Common") to result.common.joinToString(", ").ifEmpty { "—" },
        ),
    )
}

@Composable
fun DuplicateDetectorToolScreen() {
    var input by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var trim by remember { mutableStateOf(true) }
    var keepFirst by remember { mutableStateOf(true) }
    val result = remember(input, ignoreCase, trim, keepFirst) {
        DuplicateDetector.analyze(input, ignoreCase, trim, keepFirst)
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                ToggleLine(tr("忽略大小写", "Ignore case"), ignoreCase) { ignoreCase = it }
                ToggleLine(tr("忽略首尾空白", "Trim lines"), trim) { trim = it }
                ToggleLine(tr("保留首次出现", "Keep first"), keepFirst) { keepFirst = it }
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
    ResultCard(
        title = tr("统计", "Statistics"),
        rows = listOf(
            tr("总行数", "Total lines") to result.totalLines.toString(),
            tr("唯一行", "Unique lines") to result.uniqueLines.toString(),
            tr("重复行", "Duplicate lines") to result.duplicateLineCount.toString(),
        ),
    )
    if (result.groups.isNotEmpty()) {
        Spacer(Modifier.height(10.dp))
        ResultCard(
            title = tr("重复分组（前 50）", "Duplicate groups (top 50)"),
            rows = result.groups.take(50).map { group ->
                group.line.ifEmpty { tr("(空行)", "(empty line)") } to "×${group.count}"
            },
        )
    }
    Spacer(Modifier.height(10.dp))
    val output = result.deduped
    EditorPanel(
        title = tr("去重结果", "Deduplicated"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
}

@Composable
fun MarkdownToolScreen() {
    var input by remember {
        mutableStateOf("# Qraft\n\n本地优先的**开发者工具箱**。\n\n- 46 个工具\n- 中英双语\n\n> 数据不离开设备。\n")
    }
    var mode by remember { mutableStateOf(0) }
    val html = rememberComputation(90, input) { MarkdownEngine.renderHtml(input) } ?: ""
    ToolConfig {
        ConfigLine(tr("视图", "View")) {
            OptionChips(listOf(tr("预览", "Preview"), tr("HTML", "HTML")), mode, onSelect = { mode = it })
        }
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
    val outline = blocks.mapIndexedNotNull { index, block ->
        if (block is MdBlock.Heading) Triple(index, block.level, block.text) else null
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
                    is MdBlock.Heading -> Text(
                        text = MarkdownEngine.annotated(block.text),
                        style = if (block.level == 1) Linear.PageTitle else Linear.Title.copy(
                            fontSize = if (block.level == 2) 20.sp else 17.sp,
                            lineHeight = if (block.level == 2) 28.sp else 24.sp,
                        ),
                        color = Linear.Ink,
                        modifier = positionModifier.padding(top = 8.dp, bottom = 4.dp),
                    )
                    is MdBlock.Paragraph -> Text(
                        text = MarkdownEngine.annotated(block.text),
                        style = Linear.Body,
                        color = Linear.Ink,
                        modifier = Modifier.padding(vertical = 4.dp),
                    )
                    is MdBlock.Quote -> Text(
                        text = MarkdownEngine.annotated(block.text),
                        style = Linear.Subtitle,
                        color = Linear.Ink2,
                        modifier = Modifier
                            .padding(vertical = 4.dp)
                            .clip(Linear.ChipShape)
                            .background(Linear.Surface1)
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                    )
                    is MdBlock.Bullet -> Column(Modifier.padding(vertical = 2.dp)) {
                        block.items.forEachIndexed { itemIndex, item ->
                            val state = block.taskStates.getOrNull(itemIndex)
                            val prefix = when (state) {
                                true -> "☑ "
                                false -> "☐ "
                                null -> if (block.ordered) "${itemIndex + 1}. " else "• "
                            }
                            Text(
                                text = prefix + MarkdownEngine.annotated(item),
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
                    is MdBlock.Code -> Column(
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
                            Text(
                                block.language.ifEmpty { "code" },
                                style = Linear.MetaSmall,
                                color = Linear.Ink3,
                                modifier = Modifier.weight(1f),
                            )
                            CopyAction(block.code)
                        }
                        Text(
                            text = block.code,
                            style = Linear.CodeArea.copy(fontSize = 12.sp, lineHeight = 18.sp),
                            color = Linear.Ink,
                            modifier = Modifier.padding(start = 10.dp, end = 10.dp, bottom = 10.dp, top = 2.dp),
                        )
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
    Row(
        modifier = Modifier.background(if (header) Linear.Surface2 else Linear.Surface1),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        cells.forEach { cell ->
            Text(
                text = MarkdownEngine.annotated(cell),
                style = if (header) Linear.MetaSmall else Linear.MetaRegular,
                color = if (header) Linear.Ink else Linear.Ink2,
                modifier = Modifier.width(136.dp).padding(horizontal = 8.dp, vertical = 3.dp),
            )
        }
    }
}
