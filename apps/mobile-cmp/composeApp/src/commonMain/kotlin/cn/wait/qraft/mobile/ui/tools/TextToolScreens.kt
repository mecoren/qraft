package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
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
import cn.wait.qraft.mobile.core.engines.applyTextOp
import cn.wait.qraft.mobile.core.engines.textStats
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun TextProcessorToolScreen() {
    var op by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var spaceAsPlus by remember { mutableStateOf(false) }
    val ops = TextOp.entries
    val result = remember(input, op, spaceAsPlus) {
        runCatching { applyTextOp(input, ops[op], spaceAsPlus) }
    }
    val stats = remember(input) { textStats(input) }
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
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("空格转 +", "Space as +"), fontSize = 12.sp)
                Switch(checked = spaceAsPlus, onCheckedChange = { spaceAsPlus = it })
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
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Stat(tr("字符", "Chars"), stats.chars.toString())
            Stat(tr("单词", "Words"), stats.words.toString())
            Stat(tr("行", "Lines"), stats.lines.toString())
            Stat(tr("字节", "Bytes"), stats.bytes.toString())
        }
    }
    Spacer(Modifier.height(10.dp))
    val output = result.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result.exceptionOrNull()?.let { ErrorCard(it.message ?: "处理失败") }
}

@Composable
private fun Stat(label: String, value: String) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text(value, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
        Text(label, fontSize = 10.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
    }
}

@Composable
fun TextCompareToolScreen() {
    var left by remember { mutableStateOf("") }
    var right by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var ignoreWhitespace by remember { mutableStateOf(false) }
    val diff = remember(left, right, ignoreCase, ignoreWhitespace) {
        DiffEngine.diffLines(left, right, ignoreCase, ignoreWhitespace)
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("忽略大小写", "Ignore case"), fontSize = 12.sp)
                    Switch(checked = ignoreCase, onCheckedChange = { ignoreCase = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("忽略空白", "Ignore whitespace"), fontSize = 12.sp)
                    Switch(checked = ignoreWhitespace, onCheckedChange = { ignoreWhitespace = it })
                }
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
            Text(tr("差异", "Differences"), fontSize = 13.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            cn.wait.qraft.mobile.ui.components.SmallPill("+$added", Color(0xFF219653))
            Spacer(Modifier.padding(3.dp))
            cn.wait.qraft.mobile.ui.components.SmallPill("-$removed", Color(0xFFEB5757))
            CopyAction(DiffEngine.unified(diff))
        }
        DiffPanel(diff)
    }
}

@Composable
private fun DiffPanel(diff: List<cn.wait.qraft.mobile.core.engines.DiffLine>) {
    val shown = diff.take(300)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 360.dp)
            .verticalScroll(rememberScrollState())
            .clip(RoundedCornerShape(10.dp)),
    ) {
        shown.forEach { line ->
            val background = when (line.kind) {
                DiffKind.Added -> Color(0x33219653)
                DiffKind.Removed -> Color(0x33EB5757)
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
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    color = when (line.kind) {
                        DiffKind.Added -> Color(0xFF219653)
                        DiffKind.Removed -> Color(0xFFEB5757)
                        DiffKind.Same -> MiuixTheme.colorScheme.onBackgroundVariant
                    },
                )
                Text(
                    text = line.text.ifEmpty { " " },
                    fontSize = 11.sp,
                    lineHeight = 16.sp,
                    fontFamily = FontFamily.Monospace,
                    color = MiuixTheme.colorScheme.onSurface,
                    modifier = Modifier.padding(start = 6.dp),
                )
            }
        }
        if (diff.size > shown.size) {
            Text(
                tr("仅显示前 300 行…", "Showing first 300 lines…"),
                fontSize = 11.sp,
                color = MiuixTheme.colorScheme.onBackgroundVariant,
                modifier = Modifier.padding(8.dp),
            )
        }
    }
}

@Composable
fun ListComparerToolScreen() {
    var left by remember { mutableStateOf("") }
    var right by remember { mutableStateOf("") }
    var ignoreCase by remember { mutableStateOf(false) }
    var sort by remember { mutableStateOf(false) }
    val result = remember(left, right, ignoreCase, sort) {
        ListComparer.compare(left, right, ignoreCase = ignoreCase, sort = sort)
    }
    ToolConfig {
        ConfigLine(tr("选项", "Options")) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("忽略大小写", "Ignore case"), fontSize = 12.sp)
                    Switch(checked = ignoreCase, onCheckedChange = { ignoreCase = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("排序结果", "Sort results"), fontSize = 12.sp)
                    Switch(checked = sort, onCheckedChange = { sort = it })
                }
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
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("忽略大小写", "Ignore case"), fontSize = 12.sp)
                    Switch(checked = ignoreCase, onCheckedChange = { ignoreCase = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("忽略首尾空白", "Trim lines"), fontSize = 12.sp)
                    Switch(checked = trim, onCheckedChange = { trim = it })
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("保留首次出现", "Keep first"), fontSize = 12.sp)
                    Switch(checked = keepFirst, onCheckedChange = { keepFirst = it })
                }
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
    val html = remember(input) { MarkdownEngine.renderHtml(input) }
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
                Text(tr("预览", "Preview"), fontSize = 13.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                CopyAction(html, )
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
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 420.dp)
            .verticalScroll(rememberScrollState()),
    ) {
        MarkdownEngine.parse(markdown).forEach { block ->
            when (block) {
                is MdBlock.Heading -> Text(
                    text = MarkdownEngine.annotated(block.text),
                    fontSize = when (block.level) { 1 -> 24.sp; 2 -> 20.sp; 3 -> 17.sp; else -> 15.sp },
                    fontWeight = FontWeight.Bold,
                    lineHeight = 30.sp,
                    modifier = Modifier.padding(top = 8.dp, bottom = 4.dp),
                )
                is MdBlock.Paragraph -> Text(
                    text = MarkdownEngine.annotated(block.text),
                    fontSize = 13.sp,
                    lineHeight = 20.sp,
                    modifier = Modifier.padding(vertical = 4.dp),
                )
                is MdBlock.Quote -> Text(
                    text = MarkdownEngine.annotated(block.text),
                    fontSize = 13.sp,
                    lineHeight = 20.sp,
                    color = MiuixTheme.colorScheme.onBackgroundVariant,
                    modifier = Modifier
                        .padding(vertical = 4.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(MiuixTheme.colorScheme.surface)
                        .padding(horizontal = 10.dp, vertical = 8.dp),
                )
                is MdBlock.Bullet -> Column(Modifier.padding(vertical = 2.dp)) {
                    block.items.forEach { item ->
                        Text(
                            text = (if (block.ordered) "• " else "• ") + MarkdownEngine.annotated(item),
                            fontSize = 13.sp,
                            lineHeight = 20.sp,
                            modifier = Modifier.padding(start = 8.dp, top = 2.dp),
                        )
                    }
                }
                is MdBlock.Code -> Text(
                    text = block.code,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace,
                    lineHeight = 18.sp,
                    color = MiuixTheme.colorScheme.onSurface,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 4.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(MiuixTheme.colorScheme.surface)
                        .padding(10.dp),
                )
                MdBlock.Divider -> {}
            }
        }
    }
}
