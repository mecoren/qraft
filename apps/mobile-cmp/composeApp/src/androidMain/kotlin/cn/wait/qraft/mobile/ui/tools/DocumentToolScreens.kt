package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.core.engines.PdfOverlayKind
import cn.wait.qraft.mobile.core.engines.PdfOverlayItem
import cn.wait.qraft.mobile.core.engines.PdfEditor
import cn.wait.qraft.mobile.core.engines.PdfEditableField
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.Color as ComposeColor
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Offset
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.Canvas
import cn.wait.qraft.mobile.ui.components.CodeArea
import cn.wait.qraft.mobile.ui.theme.Linear
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.documentfile.provider.DocumentFile
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.engines.CodeLanguage
import cn.wait.qraft.mobile.core.engines.FolderContentSearch
import cn.wait.qraft.mobile.core.engines.FolderFileInspection
import cn.wait.qraft.mobile.core.engines.FolderFileInspector
import cn.wait.qraft.mobile.core.engines.PdfInspection
import cn.wait.qraft.mobile.core.engines.PdfInspector
import cn.wait.qraft.mobile.core.engines.SyntaxHighlighter
import cn.wait.qraft.mobile.ui.components.HighlightedCodeArea
import cn.wait.qraft.mobile.ui.components.LinearInput
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.SmallPill
import cn.wait.qraft.mobile.ui.components.rememberComputation
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import top.yukonga.miuix.kmp.basic.Text

@Serializable
private data class DraftTab(
    val id: String = "",
    val title: String,
    val content: String,
    val uri: String? = null,
)

private val draftsJson = Json
private const val MAX_DRAFT_CHARS = 2_000_000

private fun newTabId(): String = java.util.UUID.randomUUID().toString().take(12)

private fun loadDrafts(context: Context): List<DraftTab> {
    val raw = context.getSharedPreferences("qraft_mobile", Context.MODE_PRIVATE)
        .getString("editor.drafts", null) ?: return emptyList()
    return runCatching {
        draftsJson.decodeFromString(ListSerializer(DraftTab.serializer()), raw)
            .map { it.copy(id = it.id.ifEmpty { newTabId() }) }
    }.getOrDefault(emptyList())
}

private fun saveDrafts(context: Context, tabs: List<DraftTab>) {
    val bounded = tabs.map { it.copy(content = it.content.take(MAX_DRAFT_CHARS)) }
    val raw = runCatching { draftsJson.encodeToString(ListSerializer(DraftTab.serializer()), bounded) }
        .getOrNull() ?: return
    context.getSharedPreferences("qraft_mobile", Context.MODE_PRIVATE).edit()
        .putString("editor.drafts", raw).apply()
}

private data class EditorTab(
    val id: String,
    val title: String,
    val content: String,
    val uri: String? = null,
)

@Composable
fun TextEditorToolScreenImpl(strings: Strings) {
    val appContext = LocalContext.current.applicationContext
    val initial = remember {
        loadDrafts(appContext).ifEmpty { listOf(DraftTab(newTabId(), strings.t("未命名", "Untitled"), "")) }
    }
    val tabs = remember {
        mutableStateListOf<EditorTab>().apply {
            addAll(initial.map { EditorTab(it.id.ifEmpty { newTabId() }, it.title, it.content, it.uri) })
        }
    }
    var active by remember { mutableStateOf(0) }
    var languageChoice by remember { mutableStateOf(0) }
    var showFind by remember { mutableStateOf(false) }
    var findQuery by remember { mutableStateOf("") }
    var replaceText by remember { mutableStateOf("") }
    var message by remember { mutableStateOf<String?>(null) }
    var saveTargetId by remember { mutableStateOf("") }
    val scope = rememberCoroutineScope()
    val latestTabs = rememberUpdatedState(tabs.toList())

    DisposableEffect(Unit) {
        onDispose {
            val snapshot = latestTabs.value.map { DraftTab(it.id, it.title, it.content, it.uri) }
            saveDrafts(appContext, snapshot)
        }
    }

    val open = rememberOpenFile(
        onError = { message = it.message ?: strings.t("打开失败", "Open failed") },
        persistable = true,
    ) { file ->
        if (file != null) {
            val text = file.bytes.decodeToString(throwOnInvalidSequence = false)
            val existing = file.uri?.let { uri -> tabs.indexOfFirst { it.uri == uri } } ?: -1
            if (existing >= 0) {
                tabs[existing] = tabs[existing].copy(content = text)
                active = existing
            } else {
                tabs.add(EditorTab(newTabId(), file.name, text, file.uri))
                active = tabs.lastIndex
            }
            message = null
        }
    }
    val saveAs = rememberSaveDocumentFile { uri ->
        if (uri == null) {
            message = strings.t("已取消保存", "Save cancelled")
        } else {
            val index = tabs.indexOfFirst { it.id == saveTargetId }
            if (index >= 0) {
                tabs[index] = tabs[index].copy(uri = uri.toString())
                message = strings.t("已保存", "Saved")
            }
        }
    }

    LaunchedEffect(tabs.toList()) {
        delay(300)
        val snapshot = tabs.map { DraftTab(it.id, it.title, it.content, it.uri) }
        withContext(Dispatchers.IO) { saveDrafts(appContext, snapshot) }
    }

    val safeActive = active.coerceIn(0, tabs.lastIndex.coerceAtLeast(0))
    val activeTab = tabs[safeActive]
    val activeContent = activeTab.content
    val languageChoices: List<CodeLanguage?> = listOf(null) + CodeLanguage.entries
    val safeLanguageChoice = languageChoice.coerceIn(0, languageChoices.lastIndex)
    val language = remember(activeTab.title, activeContent, safeLanguageChoice) {
        languageChoices[safeLanguageChoice] ?: SyntaxHighlighter.detectLanguage(activeTab.title, activeContent)
    }
    val matchCount = rememberComputation(80, activeContent, findQuery) {
        SyntaxHighlighter.countMatches(activeContent, findQuery)
    } ?: 0
    val statText = remember(activeContent) {
        val lines = if (activeContent.isEmpty()) 0 else activeContent.count { it == '\n' } + 1
        activeContent.length to lines
    }

    fun addTab() {
        tabs.add(EditorTab(newTabId(), strings.t("未命名", "Untitled"), ""))
        active = tabs.lastIndex
        message = null
    }

    fun saveTab() {
        val tab = tabs[safeActive]
        if (tab.uri != null) {
            val id = tab.id
            val content = tab.content
            val uri = tab.uri
            scope.launch {
                val ok = withContext(Dispatchers.IO) {
                    runCatching {
                        appContext.contentResolver.openOutputStream(Uri.parse(uri))?.use {
                            it.write(content.encodeToByteArray())
                        } ?: error("无法写入")
                    }.isSuccess
                }
                val index = tabs.indexOfFirst { it.id == id }
                if (index >= 0) {
                    message = if (ok) strings.t("已保存", "Saved") else strings.t("保存失败", "Save failed")
                }
            }
        } else {
            saveTargetId = tab.id
            val name = if ('.' in tab.title) tab.title else "${tab.title}.txt"
            saveAs(name, "text/plain", tab.content.encodeToByteArray())
        }
    }

    Column(Modifier.fillMaxSize().imePadding().padding(horizontal = Linear.Gutter)) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tabs.forEachIndexed { index, tab ->
                val selected = index == safeActive
                Row(
                    modifier = Modifier
                        .clip(Linear.ChipShape)
                        .background(if (selected) Linear.Surface2 else androidx.compose.ui.graphics.Color.Transparent)
                        .border(1.dp, if (selected) Linear.HairlineStrong else Linear.Hairline, Linear.ChipShape)
                        .clickable { active = index }
                        .padding(start = 12.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = tab.title,
                        style = Linear.Meta,
                        color = if (selected) Linear.Ink else Linear.Ink2,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.width(96.dp),
                    )
                    if (tabs.size > 1) {
                        QIcon(
                            kind = QIconKind.Close,
                            tint = if (selected) Linear.Ink else Linear.Ink2,
                            size = 14.dp,
                            modifier = Modifier
                                .clip(Linear.ChipShape)
                                .clickable {
                                    val wasActive = index == safeActive
                                    tabs.removeAt(index)
                                    active = when {
                                        wasActive -> index.coerceAtMost(tabs.lastIndex)
                                        index < safeActive -> safeActive - 1
                                        else -> safeActive
                                    }
                                }
                                .padding(6.dp),
                        )
                    }
                }
            }
            Text(
                text = "+",
                style = Linear.Title,
                color = Linear.Ink2,
                modifier = Modifier
                    .clip(Linear.ChipShape)
                    .background(Linear.Surface1)
                    .border(1.dp, Linear.Hairline, Linear.ChipShape)
                    .clickable { addTab() }
                    .padding(horizontal = 14.dp, vertical = 6.dp),
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(bottom = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SmallAction(strings.t("打开", "Open")) { open() }
            SmallAction(strings.t("保存", "Save")) { saveTab() }
            SmallAction(strings.t("新建", "New")) { addTab() }
            SmallAction(if (showFind) strings.t("收起查找", "Hide find") else strings.t("查找替换", "Find & replace")) {
                showFind = !showFind
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(strings.t("高亮", "Highlight"), style = Linear.MetaSmall, color = Linear.Ink2)
            Box(Modifier.weight(1f)) {
                OptionChips(
                    options = languageChoices.map { lang ->
                        when {
                            lang == null -> strings.t("自动", "Auto")
                            strings.language == cn.wait.qraft.mobile.core.AppLanguage.En -> lang.labelEn
                            else -> lang.labelZh
                        }
                    },
                    selectedIndex = safeLanguageChoice,
                    onSelect = { languageChoice = it; message = null },
                )
            }
        }
        if (showFind) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    LinearInput(
                        value = findQuery,
                        onValueChange = { findQuery = it },
                        modifier = Modifier.weight(1f),
                        placeholder = strings.t("查找", "Find"),
                    )
                    LinearInput(
                        value = replaceText,
                        onValueChange = { replaceText = it },
                        modifier = Modifier.weight(1f),
                        placeholder = strings.t("替换为", "Replace with"),
                    )
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        strings.t("$matchCount 处匹配", "$matchCount matches"),
                        style = Linear.Caption,
                        color = Linear.Ink3,
                    )
                    SmallAction(strings.t("全部替换", "Replace all")) {
                        if (findQuery.isEmpty()) {
                            message = strings.t("请输入查找内容", "Enter search text")
                        } else {
                            val id = activeTab.id
                            val query = findQuery
                            val replacement = replaceText
                            val count = matchCount
                            val source = activeContent
                            scope.launch {
                                val updated = withContext(Dispatchers.Default) {
                                    SyntaxHighlighter.replaceAll(source, query, replacement)
                                }
                                val index = tabs.indexOfFirst { it.id == id }
                                if (index >= 0) {
                                    tabs[index] = tabs[index].copy(content = updated)
                                    message = strings.t("已替换 $count 处", "Replaced $count matches")
                                }
                            }
                        }
                    }
                }
            }
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .clip(Linear.PanelShape)
                .background(Linear.Surface1)
                .border(1.dp, Linear.Hairline, Linear.PanelShape),
        ) {
            HighlightedCodeArea(
                value = activeContent,
                onValueChange = { value ->
                    val index = tabs.indexOfFirst { it.id == activeTab.id }
                    if (index >= 0) tabs[index] = tabs[index].copy(content = value)
                },
                language = language,
                modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 10.dp),
                placeholder = strings.t("开始输入…", "Start typing…"),
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("${statText.first} ${strings.t("字符", "chars")}", style = Linear.Caption, color = Linear.Ink3)
            Text("${statText.second} ${strings.t("行", "lines")}", style = Linear.Caption, color = Linear.Ink3)
            message?.let {
                Text(
                    it,
                    style = Linear.Caption,
                    color = Linear.AccentInk,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

@Composable
private fun SmallAction(label: String, onClick: () -> Unit) {
    ActionChip(text = label, onClick = onClick)
}

private data class FolderReport(
    val files: Int,
    val folders: Int,
    val totalBytes: Long,
    val textLines: Long,
    val textWords: Long,
    val extensions: List<Pair<String, Long>>,
    val searchHits: List<String>,
    val contentHits: List<String>,
    val truncated: Boolean,
    val error: String? = null,
)

private fun folderCategoryLabel(category: String, strings: Strings): String = when (category) {
    "code" -> strings.t("代码", "Code")
    "document" -> strings.t("文档", "Document")
    "image" -> strings.t("图像", "Image")
    "video" -> strings.t("视频", "Video")
    "audio" -> strings.t("音频", "Audio")
    "archive" -> strings.t("压缩包", "Archive")
    "binary" -> strings.t("二进制", "Binary")
    else -> strings.t("其他", "Other")
}

private fun humanSize(bytes: Long): String = when {
    bytes >= 1024L * 1024L * 1024L -> "%.2f GB".format(bytes / 1024.0 / 1024.0 / 1024.0)
    bytes >= 1024L * 1024L -> "%.2f MB".format(bytes / 1024.0 / 1024.0)
    bytes >= 1024L -> "%.1f KB".format(bytes / 1024.0)
    else -> "$bytes B"
}

@Composable
fun FolderAnalyzerToolScreenImpl(strings: Strings) {
    val context = LocalContext.current
    var mode by remember { mutableStateOf(0) }
    var query by remember { mutableStateOf("") }
    var searchInContent by remember { mutableStateOf(false) }
    var regexSearch by remember { mutableStateOf(false) }
    var report by remember { mutableStateOf<FolderReport?>(null) }
    var loading by remember { mutableStateOf(false) }
    var treeUri by remember { mutableStateOf<Uri?>(null) }
    var inspection by remember { mutableStateOf<FolderFileInspection?>(null) }
    var inspectError by remember { mutableStateOf<String?>(null) }
    var inspecting by remember { mutableStateOf(false) }
    val inspectScope = rememberCoroutineScope()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) treeUri = uri
    }
    val openFile = rememberOpenFile(
        onError = { inspectError = it.message ?: strings.t("读取失败", "Read failed") },
    ) { file ->
        if (file != null) {
            inspecting = true
            inspectScope.launch {
                val result = withContext(Dispatchers.Default) {
                    runCatching { FolderFileInspector.inspect(file.name, file.bytes) }
                }
                result.onSuccess { inspection = it; inspectError = null }
                    .onFailure { inspectError = it.message ?: strings.t("解析失败", "Parse failed") }
                inspecting = false
            }
        }
    }
    LaunchedEffect(treeUri, query, searchInContent, regexSearch, mode) {
        val uri = treeUri ?: return@LaunchedEffect
        if (mode != 0) return@LaunchedEffect
        loading = true
        delay(250)
        report = withContext(Dispatchers.IO) { analyzeFolder(context, uri, query, searchInContent, regexSearch) }
        loading = false
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter)) {
        OptionChips(
            options = listOf(
                strings.t("扫描文件夹", "Scan folder"),
                strings.t("检查单文件", "Inspect file"),
            ),
            selectedIndex = mode,
            onSelect = { mode = it },
            modifier = Modifier.padding(top = 4.dp, bottom = 8.dp),
        )
        if (mode == 0) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                PrimaryButton(strings.t("选择文件夹", "Pick folder"), { picker.launch(null) })
            }
            Spacer(Modifier.height(10.dp))
            LabeledField(
                label = strings.t("关键词搜索", "Keyword search"),
                value = query,
                onValueChange = { query = it },
                placeholder = strings.t("例如 config", "e.g. config"),
            )
            ToggleLine(
                label = strings.t("搜索文件内容", "Search file contents"),
                checked = searchInContent,
                onChange = { searchInContent = it },
            )
            if (searchInContent) {
                ToggleLine(
                    label = strings.t("正则搜索", "Regex search"),
                    checked = regexSearch,
                    onChange = { regexSearch = it },
                )
            }
            if (loading) {
                Text(strings.t("分析中…", "Analyzing…"), fontSize = 12.sp, color = Linear.Ink2)
            }
            report?.let { data ->
                Spacer(Modifier.height(12.dp))
                ResultCard(
                    strings.t("分析结果", "Report"),
                    listOf(
                        strings.t("文件", "Files") to data.files.toString(),
                        strings.t("文件夹", "Folders") to data.folders.toString(),
                        strings.t("总大小", "Total size") to "%.2f MB".format(data.totalBytes / 1024.0 / 1024.0),
                        strings.t("文本行数", "Text lines") to data.textLines.toString(),
                        strings.t("文本词数", "Text words") to data.textWords.toString(),
                        strings.t("截断", "Truncated") to if (data.truncated) strings.t("是", "Yes") else strings.t("否", "No"),
                    ) + data.extensions.map { (ext, size) -> ext to "%.2f MB".format(size / 1024.0 / 1024.0) },
                )
                if (data.searchHits.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    ResultCard(strings.t("文件名命中", "File name hits"), data.searchHits.take(100).map { strings.t("文件", "File") to it })
                }
                if (data.contentHits.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    ResultCard(strings.t("内容命中", "Content hits"), data.contentHits.take(100).map { strings.t("位置", "Location") to it })
                }
                data.error?.let { ErrorCard(it) }
            }
        } else {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                PrimaryButton(
                    text = if (inspecting) strings.t("解析中…", "Parsing…") else strings.t("选择文件", "Pick file"),
                    onClick = { if (!inspecting) openFile() },
                    enabled = !inspecting,
                )
            }
            Spacer(Modifier.height(10.dp))
            if (inspection == null && inspectError == null) {
                InfoCard(
                    strings.t(
                        "检查单个文件的类型、编码、行数/词数、SHA-256 与前 30 行预览。",
                        "Inspect a single file for type, encoding, lines/words, SHA-256 and a 30-line preview.",
                    ),
                )
            }
            inspection?.let { info ->
                Spacer(Modifier.height(4.dp))
                ResultCard(
                    strings.t("文件信息", "File"),
                    buildList {
                        add(strings.t("文件名", "File name") to info.fileName)
                        add(strings.t("扩展名", "Extension") to info.ext.ifEmpty { "—" })
                        add(strings.t("分类", "Category") to folderCategoryLabel(info.category, strings))
                        add(strings.t("魔数", "Magic") to (info.magic ?: "—"))
                        add(strings.t("大小", "Size") to humanSize(info.sizeBytes.toLong()))
                        add(strings.t("文本", "Text") to if (info.isText) strings.t("是", "Yes") else strings.t("否", "No"))
                        add(strings.t("编码", "Encoding") to (info.encoding ?: "—"))
                        info.lines?.let { add(strings.t("行数", "Lines") to it.toString()) }
                        info.words?.let { add(strings.t("词数", "Words") to it.toString()) }
                        info.chars?.let { add(strings.t("字符数", "Chars") to it.toString()) }
                        add("SHA-256" to info.sha256)
                    },
                )
                if (info.preview.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    QraftCard(Modifier.fillMaxWidth()) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                strings.t("预览（前 ${info.preview.size} 行）", "Preview (first ${info.preview.size} lines)"),
                                style = Linear.Meta,
                                color = Linear.Ink2,
                                modifier = Modifier.weight(1f),
                            )
                            CopyAction(info.preview.joinToString("\n"))
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = info.preview.joinToString("\n"),
                            style = Linear.CodeArea,
                            color = Linear.Ink,
                        )
                    }
                }
            }
            inspectError?.let { ErrorCard(it) }
        }
    }
}

private fun analyzeFolder(
    context: Context,
    uri: Uri,
    query: String,
    searchInContent: Boolean,
    regexSearch: Boolean = false,
): FolderReport {
    if (searchInContent && regexSearch && query.isNotBlank()) {
        runCatching { Regex(query) }.onFailure {
            return FolderReport(
                0, 0, 0, 0, 0, emptyList(), emptyList(), emptyList(), false,
                "正则表达式无效：${it.message ?: query}",
            )
        }
    }
    val root = DocumentFile.fromTreeUri(context, uri) ?: return FolderReport(0, 0, 0, 0, 0, emptyList(), emptyList(), emptyList(), false, "无法打开文件夹")
    var files = 0
    var folders = 0
    var totalBytes = 0L
    var lines = 0L
    var words = 0L
    var truncated = false
    val extensionSizes = mutableMapOf<String, Long>()
    val hits = mutableListOf<String>()
    val contentHits = mutableListOf<String>()
    var textFiles = 0
    val stack = ArrayDeque<Pair<DocumentFile, String>>().apply { add(root to "") }
    while (stack.isNotEmpty()) {
        if (files > 20_000) {
            truncated = true
            break
        }
        val (dir, prefix) = stack.removeLast()
        val children = runCatching { dir.listFiles() }.getOrElse {
            continue
        }
        for (child in children) {
            val name = child.name ?: continue
            val path = if (prefix.isEmpty()) name else "$prefix/$name"
            if (child.isDirectory) {
                folders++
                stack.add(child to path)
            } else {
                files++
                val size = child.length()
                totalBytes += size
                val ext = name.substringAfterLast('.', "").lowercase().ifEmpty { "(无扩展名)" }
                extensionSizes[ext] = (extensionSizes[ext] ?: 0) + size
                if (query.isNotBlank() && name.contains(query, ignoreCase = true) && hits.size < 100) hits.add(path)
                if (textFiles < 500 && size in 1..1_048_576 && isTextExtension(ext)) {
                    textFiles++
                    try {
                        val text = context.contentResolver.openInputStream(child.uri)?.use { it.readBytes() }
                            ?.decodeToString(throwOnInvalidSequence = false)
                        if (text != null) {
                            lines += text.lines().size
                            words += Regex("\\S+").findAll(text).count()
                            if (searchInContent && query.isNotBlank() && contentHits.size < 100) {
                                FolderContentSearch.find(text, query, 100 - contentHits.size, regexSearch).forEach { hit ->
                                    contentHits.add("$path:${hit.line}: ${hit.text}")
                                }
                            }
                        }
                    } catch (_: Throwable) {
                        // 单个文件读取失败不阻断目录遍历
                    }
                }
            }
        }
    }
    return FolderReport(
        files = files,
        folders = folders,
        totalBytes = totalBytes,
        textLines = lines,
        textWords = words,
        extensions = extensionSizes.entries.sortedByDescending { it.value }.take(12).map { it.key to it.value },
        searchHits = hits,
        contentHits = contentHits,
        truncated = truncated,
    )
}

private fun isTextExtension(ext: String): Boolean = ext in setOf(
    "txt", "md", "json", "xml", "yaml", "yml", "toml", "ini", "conf", "csv", "tsv",
    "kt", "kts", "java", "rs", "ts", "tsx", "js", "jsx", "html", "css", "sql", "sh", "py", "go", "c", "h", "cpp",
)

@Composable
fun PdfViewerToolScreenImpl(strings: Strings) {
    val context = LocalContext.current
    var uri by remember { mutableStateOf<Uri?>(null) }
    var name by remember { mutableStateOf("") }
    var fileSize by remember { mutableStateOf(0) }
    var pageCount by remember { mutableStateOf(0) }
    var page by remember { mutableStateOf(0) }
    var zoom by remember { mutableStateOf(1) }
    var bitmap by remember { mutableStateOf<Bitmap?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var inspection by remember { mutableStateOf<PdfInspection?>(null) }
    var pdfBytes by remember { mutableStateOf<ByteArray?>(null) }
    var editableFields by remember { mutableStateOf<List<PdfEditableField>>(emptyList()) }
    val fieldValues = remember { mutableStateMapOf<String, String>() }
    val overlays = remember { mutableStateListOf<PdfOverlayItem>() }
    var overlayKind by remember { mutableStateOf(0) }
    var overlayText by remember { mutableStateOf("") }
    var placing by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }
    var editSummary by remember { mutableStateOf<String?>(null) }
    var editErrors by remember { mutableStateOf<List<String>>(emptyList()) }
    var exporting by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val overlayKinds = listOf(
        PdfOverlayKind.Text,
        PdfOverlayKind.Note,
        PdfOverlayKind.Highlight,
        PdfOverlayKind.Strike,
    )
    val overlayLabels = listOf(
        strings.t("文本", "Text"),
        strings.t("便签", "Note"),
        strings.t("高亮", "Highlight"),
        strings.t("删除线", "Strike"),
    )

    fun failureMessage(throwable: Throwable, meta: PdfInspection?): String = if (meta?.encrypted == true) {
        strings.t("加密 PDF：仅展示元数据，渲染需要密码。", "Encrypted PDF: metadata is available, rendering requires a password.")
    } else {
        throwable.message ?: strings.t("PDF 处理失败", "PDF processing failed")
    }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { picked ->
        if (picked != null) {
            uri = picked
            page = 0
            bitmap = null
            error = null
            message = null
            editSummary = null
            editErrors = emptyList()
            placing = false
            inspection = null
            pageCount = 0
            overlays.clear()
            fieldValues.clear()
            editableFields = emptyList()
            scope.launch {
                val loaded = withContext(Dispatchers.IO) {
                    val bytes = runCatching {
                        context.contentResolver.openInputStream(picked)?.use { it.readBytes() }
                    }.getOrNull()
                    val meta = bytes?.let { PdfInspector.inspect(it).getOrNull() }
                    val fields = bytes?.let { PdfEditor.formFields(it).getOrNull() }.orEmpty()
                    val displayName = runCatching {
                        context.contentResolver.query(
                            picked,
                            arrayOf(android.provider.OpenableColumns.DISPLAY_NAME),
                            null,
                            null,
                            null,
                        )?.use { if (it.moveToFirst()) it.getString(0) else null }
                    }.getOrNull().orEmpty()
                    val pagesResult = runCatching {
                        context.contentResolver.openFileDescriptor(picked, "r")?.use { pfd ->
                            PdfRenderer(pfd).use { renderer -> renderer.pageCount }
                        } ?: error("无法打开 PDF 文件")
                    }
                    Triple(meta, bytes, Triple(displayName, pagesResult, fields))
                }
                val meta = loaded.first
                pdfBytes = loaded.second
                inspection = meta
                fileSize = loaded.second?.size ?: 0
                name = loaded.third.first
                pageCount = loaded.third.second.getOrNull() ?: meta?.pageCount ?: 0
                editableFields = loaded.third.third
                editableFields.forEach { field ->
                    if (field.type != "Button" && field.type != "Signature") {
                        fieldValues[field.name] = when (field.type) {
                            "CheckBox" -> if (field.checked) "true" else "false"
                            else -> field.value
                        }
                    }
                }
                loaded.third.second.exceptionOrNull()?.let { error = failureMessage(it, meta) }
            }
        }
    }
    val saver = rememberSaveFile { ok ->
        message = if (ok) strings.t("已导出", "Exported") else strings.t("已取消导出", "Export cancelled")
    }
    LaunchedEffect(uri, page, zoom) {
        val current = uri ?: return@LaunchedEffect
        runCatching {
            withContext(Dispatchers.IO) {
                val pfd = context.contentResolver.openFileDescriptor(current, "r")
                    ?: error("无法打开 PDF 文件")
                pfd.use { descriptor ->
                    PdfRenderer(descriptor).use { renderer ->
                        val safePage = page.coerceIn(0, renderer.pageCount - 1)
                        renderer.openPage(safePage).use { pdfPage ->
                            val scale = listOf(1f, 1.5f, 2f)[zoom]
                            val width = (pdfPage.width * scale).toInt().coerceAtLeast(1)
                            val height = (pdfPage.height * scale).toInt().coerceAtLeast(1)
                            val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
                            android.graphics.Canvas(bmp).drawColor(Color.WHITE)
                            pdfPage.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                            bmp
                        }
                    }
                }
            }
        }.onSuccess { bitmap = it; error = null }.onFailure {
            bitmap = null
            error = failureMessage(it, inspection)
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = Linear.Gutter),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
            PrimaryButton(strings.t("打开 PDF", "Open PDF"), { picker.launch(arrayOf("application/pdf")) })
        }
        if (uri != null) {
            Row(
                Modifier.fillMaxWidth().padding(vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SmallAction("−") { if (page > 0) page -= 1 }
                Text(
                    if (pageCount > 0) "${page + 1} / $pageCount" else "— / —",
                    style = Linear.Meta,
                    color = Linear.Ink,
                )
                SmallAction("+") { if (page < pageCount - 1) page += 1 }
                Spacer(Modifier.weight(1f))
                SmallAction(strings.t("导出副本", "Export")) {
                    val current = uri ?: return@SmallAction
                    scope.launch {
                        val bytes = withContext(Dispatchers.IO) {
                            runCatching { context.contentResolver.openInputStream(current)?.use { it.readBytes() } }.getOrNull()
                        }
                        if (bytes != null) {
                            saver.save(name.ifEmpty { "document.pdf" }, "application/pdf", bytes)
                        } else {
                            error = strings.t("读取 PDF 失败", "Failed to read PDF")
                        }
                    }
                }
            }
            OptionChips(listOf("100%", "150%", "200%"), zoom, onSelect = { zoom = it })
            Spacer(Modifier.height(6.dp))
            Text(
                "${name.ifEmpty { "PDF" }} · " + String.format(java.util.Locale.US, "%.1f KB", fileSize / 1024.0),
                fontSize = 12.sp,
                color = Linear.Ink2,
                modifier = Modifier.padding(bottom = 6.dp),
            )
            message?.let {
                Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(bottom = 6.dp))
            }
            inspection?.let { meta ->
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(bottom = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    SmallPill("PDF ${meta.version}")
                    SmallPill(strings.t("${pageCount.coerceAtLeast(meta.pageCount)} 页", "${pageCount.coerceAtLeast(meta.pageCount)} pages"))
                    if (meta.encrypted) SmallPill(strings.t("加密", "Encrypted"), Linear.Warn)
                    if (editableFields.isNotEmpty()) {
                        SmallPill(strings.t("表单字段 ${editableFields.size}", "Form fields ${editableFields.size}"))
                    }
                }
            }

            if (editableFields.any { !it.readOnly && it.type != "Signature" }) {
                QraftCard(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
                    Text(strings.t("表单填写", "Fill form"), style = Linear.Title, color = Linear.Ink)
                    editableFields.forEach { field ->
                        if (field.type == "Button" || field.type == "Signature" || field.readOnly) {
                            Row(
                                Modifier.fillMaxWidth().padding(top = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(field.name, style = Linear.MetaSmall, color = Linear.Ink2)
                                    field.value.takeIf { it.isNotBlank() }?.let {
                                        Text(it, style = Linear.Body, color = Linear.Ink2)
                                    }
                                }
                                if (field.readOnly) SmallPill(strings.t("只读", "Read-only"))
                            }
                        } else {
                            Column(Modifier.fillMaxWidth().padding(top = 8.dp)) {
                                Text(field.name, style = Linear.MetaSmall, color = Linear.Ink2)
                                Spacer(Modifier.height(4.dp))
                                when {
                                    field.type == "CheckBox" -> ToggleLine(
                                        strings.t("勾选", "Checked"),
                                        fieldValues[field.name] == "true",
                                    ) { fieldValues[field.name] = if (it) "true" else "false" }
                                    field.options.isNotEmpty() -> {
                                        val current = fieldValues[field.name].orEmpty()
                                        val selectedIndex = field.options.indexOf(current).coerceAtLeast(0)
                                        OptionChips(field.options, selectedIndex, onSelect = { index ->
                                            fieldValues[field.name] = field.options[index]
                                        })
                                    }
                                    else -> LinearInput(
                                        value = fieldValues[field.name].orEmpty(),
                                        onValueChange = { fieldValues[field.name] = it },
                                        placeholder = strings.t("输入内容", "Enter value"),
                                    )
                                }
                            }
                        }
                    }
                }
            }

            val bmp = bitmap
            if (bmp != null) {
                val ratio = bmp.width.toFloat() / bmp.height.toFloat()
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                    contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp),
                ) {
                    Box(
                        Modifier.fillMaxWidth().aspectRatio(ratio).clip(Linear.RowIconShape),
                    ) {
                        Image(
                            bitmap = bmp.asImageBitmap(),
                            contentDescription = strings.t("PDF 页面", "PDF page"),
                            contentScale = ContentScale.Fit,
                            modifier = Modifier.fillMaxSize(),
                        )
                        Canvas(Modifier.fillMaxSize()) {
                            overlays.filter { it.page == page + 1 }.forEach { item ->
                                val color = when (item.kind) {
                                    PdfOverlayKind.Text -> ComposeColor(0xFF1F2937)
                                    PdfOverlayKind.Note -> ComposeColor(0xFFF59E0B)
                                    PdfOverlayKind.Highlight -> ComposeColor(0xFFFFF176)
                                    PdfOverlayKind.Strike -> ComposeColor(0xFFEF4444)
                                }
                                when (item.kind) {
                                    PdfOverlayKind.Highlight -> drawRect(
                                        color.copy(alpha = 0.35f),
                                        topLeft = Offset(item.x * size.width, item.y * size.height),
                                        size = Size(item.width * size.width, item.height * size.height),
                                    )
                                    PdfOverlayKind.Strike -> {
                                        val y = (item.y + item.height / 2f) * size.height
                                        drawLine(
                                            color,
                                            Offset(item.x * size.width, y),
                                            Offset((item.x + item.width) * size.width, y),
                                            strokeWidth = 3f,
                                        )
                                    }
                                    PdfOverlayKind.Text, PdfOverlayKind.Note -> {
                                        val w = item.width * size.width
                                        val h = item.height * size.height
                                        drawRoundRect(
                                            color.copy(alpha = 0.18f),
                                            topLeft = Offset(item.x * size.width, item.y * size.height),
                                            size = Size(w, h),
                                            cornerRadius = androidx.compose.ui.geometry.CornerRadius(8f),
                                        )
                                        drawRoundRect(
                                            color,
                                            topLeft = Offset(item.x * size.width, item.y * size.height),
                                            size = Size(w, h),
                                            cornerRadius = androidx.compose.ui.geometry.CornerRadius(8f),
                                            style = Stroke(1.5f),
                                        )
                                    }
                                }
                            }
                        }
                        Box(
                            Modifier.fillMaxSize().pointerInput(placing, overlayKind, overlayText, page) {
                                detectTapGestures { offset ->
                                    if (placing) {
                                        val x = (offset.x / size.width).coerceIn(0f, 0.92f)
                                        val y = (offset.y / size.height).coerceIn(0f, 0.92f)
                                        val kind = overlayKinds[overlayKind]
                                        val text = overlayText.trim().ifEmpty {
                                            if (kind == PdfOverlayKind.Note) "Note" else "Text"
                                        }
                                        overlays.add(
                                            PdfOverlayItem(
                                                id = "ov${overlays.size + 1}",
                                                kind = kind,
                                                page = page + 1,
                                                x = x,
                                                y = y,
                                                text = text,
                                                width = 0.28f,
                                                height = 0.045f,
                                            ),
                                        )
                                        placing = false
                                    }
                                }
                            },
                        )
                    }
                }
            } else if (error == null && pageCount > 0) {
                Box(Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                    Text(strings.t("渲染中…", "Rendering…"), fontSize = 12.sp, color = Linear.Ink2)
                }
            }

            QraftCard(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
                Text(strings.t("批注叠加", "Annotations"), style = Linear.Title, color = Linear.Ink)
                Spacer(Modifier.height(6.dp))
                OptionChips(overlayLabels, overlayKind, onSelect = {
                    overlayKind = it
                    placing = false
                })
                if (overlayKinds[overlayKind] == PdfOverlayKind.Text || overlayKinds[overlayKind] == PdfOverlayKind.Note) {
                    Spacer(Modifier.height(6.dp))
                    LinearInput(
                        value = overlayText,
                        onValueChange = { overlayText = it },
                        placeholder = strings.t("批注文字（英文/数字；导出用 Helvetica）", "Annotation text (Latin; Helvetica on export)"),
                    )
                }
                Spacer(Modifier.height(8.dp))
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    PrimaryButton(
                        text = if (placing) strings.t("取消放置", "Cancel placing") else strings.t("点按页面放置", "Tap page to place"),
                        onClick = { placing = !placing },
                    )
                    Text(
                        strings.t("第 ${page + 1} 页已有 ${overlays.count { it.page == page + 1 }} 条", "${overlays.count { it.page == page + 1 }} on page ${page + 1}"),
                        style = Linear.Caption,
                        color = Linear.Ink2,
                    )
                }
                if (overlays.isNotEmpty()) {
                    Spacer(Modifier.height(6.dp))
                    overlays.forEachIndexed { index, item ->
                        Row(
                            Modifier.fillMaxWidth().padding(vertical = 3.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                "P${item.page} · ${overlayLabels[overlayKinds.indexOf(item.kind)]} · ${item.text}",
                                style = Linear.Caption,
                                color = Linear.Ink2,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            SmallAction(strings.t("移除", "Remove")) { overlays.removeAt(index) }
                        }
                    }
                }
            }

            Row(
                Modifier.fillMaxWidth().padding(bottom = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                PrimaryButton(
                    text = if (exporting) strings.t("正在应用…", "Applying…") else strings.t("应用并导出", "Apply & export"),
                    enabled = !exporting && pdfBytes != null && !inspection?.encrypted.orFalse(),
                    onClick = {
                        val bytes = pdfBytes ?: return@PrimaryButton
                        if (exporting) return@PrimaryButton
                        exporting = true
                        editErrors = emptyList()
                        scope.launch {
                            val result = withContext(Dispatchers.IO) {
                                PdfEditor.apply(bytes, fieldValues.toMap(), overlays.toList())
                            }
                            result.onSuccess { applied ->
                                editSummary = strings.t(
                                    "已写回 ${applied.updatedFields} 个表单字段、${applied.drawnOverlays} 条批注",
                                    "Wrote ${applied.updatedFields} form fields and ${applied.drawnOverlays} annotations",
                                )
                                editErrors = applied.errors
                                val base = name.substringBeforeLast('.', "document").ifEmpty { "document" }
                                saver.save("$base-edited.pdf", "application/pdf", applied.bytes)
                            }.onFailure {
                                error = it.message ?: strings.t("PDF 导出失败", "PDF export failed")
                            }
                            exporting = false
                        }
                    },
                )
            }
            editSummary?.let {
                Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(bottom = 4.dp))
            }
            if (editErrors.isNotEmpty()) {
                ResultCard(
                    strings.t("部分条目未写入", "Some items were skipped"),
                    editErrors.mapIndexed { index, msg -> "${index + 1}" to msg },
                )
            }
        } else {
            Spacer(Modifier.height(16.dp))
            InfoCard(
                strings.t(
                    "支持阅读、翻页、缩放、AcroForm 表单填写（文本/复选/单选/下拉/列表）与文本/便签/高亮/删除线叠加批注，并可另存为副本。加密 PDF 仅展示元数据。",
                    "Read, paginate, zoom, fill AcroForm fields (text/checkbox/radio/dropdown/list) and overlay text/note/highlight/strike annotations, then save a copy. Encrypted PDFs show metadata only.",
                ),
            )
        }
        error?.let { ErrorCard(it) }
    }
}

private fun Boolean?.orFalse(): Boolean = this == true
