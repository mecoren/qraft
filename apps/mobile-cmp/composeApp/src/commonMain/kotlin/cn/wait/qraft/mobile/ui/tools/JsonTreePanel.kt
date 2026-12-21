package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.qraftClickable
import cn.wait.qraft.mobile.ui.theme.Linear
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import top.yukonga.miuix.kmp.basic.Text

private const val MAX_VISIBLE_CHILDREN = 500
private const val MAX_TOTAL_ROWS = 2500

private data class TreeRow(
    val path: String,
    val label: String?,
    val value: JsonElement?,
    val depth: Int,
    val isContainer: Boolean,
    val isArrayContainer: Boolean,
    val isOpen: Boolean,
    val childCount: Int,
    val isArrayItem: Boolean,
    val note: String? = null,
)

private fun childPath(parent: String, key: String, isArray: Boolean): String =
    if (isArray) "$parent[$key]"
    else if (Regex("[A-Za-z_$][A-Za-z0-9_$]*").matches(key)) "$parent.$key"
    else "$parent['${key.replace("'", "\\'")}']"

private fun containerEntries(value: JsonElement): List<Pair<String, JsonElement>> = when (value) {
    is JsonObject -> value.entries.map { it.key to it.value }
    is JsonArray -> value.mapIndexed { index, item -> index.toString() to item }
    else -> emptyList()
}

private fun defaultExpandedPaths(root: JsonElement, maxDepth: Int): Set<String> {
    val out = mutableSetOf<String>()
    fun walk(element: JsonElement, path: String, depth: Int) {
        if (element !is JsonObject && element !is JsonArray) return
        if (depth <= maxDepth) out.add(path)
        if (depth >= maxDepth) return
        containerEntries(element).forEach { (key, child) ->
            walk(child, childPath(path, key, element is JsonArray), depth + 1)
        }
    }
    walk(root, "$", 1)
    return out
}

private fun collectContainerPaths(root: JsonElement): List<String> {
    val out = mutableListOf<String>()
    fun walk(element: JsonElement, path: String) {
        if (out.size >= 5000) return
        if (element !is JsonObject && element !is JsonArray) return
        out.add(path)
        containerEntries(element).forEach { (key, child) ->
            walk(child, childPath(path, key, element is JsonArray))
        }
    }
    walk(root, "$")
    return out
}

private fun flattenTree(root: JsonElement, expanded: Set<String>): List<TreeRow> {
    val rows = mutableListOf<TreeRow>()
    fun walk(
        element: JsonElement,
        label: String?,
        path: String,
        depth: Int,
        isArrayItem: Boolean,
    ) {
        if (rows.size >= MAX_TOTAL_ROWS) return
        val isContainer = element is JsonObject || element is JsonArray
        if (!isContainer) {
            rows.add(TreeRow(path, label, element, depth, false, false, false, 0, isArrayItem))
            return
        }
        val entries = containerEntries(element)
        val open = path in expanded
        rows.add(
            TreeRow(
                path = path,
                label = label,
                value = null,
                depth = depth,
                isContainer = true,
                isArrayContainer = element is JsonArray,
                isOpen = open,
                childCount = entries.size,
                isArrayItem = isArrayItem,
            ),
        )
        if (!open) return
        val visible = entries.take(MAX_VISIBLE_CHILDREN)
        visible.forEach { (key, child) ->
            walk(
                child,
                key,
                childPath(path, key, element is JsonArray),
                depth + 1,
                element is JsonArray,
            )
        }
        if (entries.size > visible.size && rows.size < MAX_TOTAL_ROWS) {
            rows.add(
                TreeRow(
                    path = "$path#hidden",
                    label = null,
                    value = null,
                    depth = depth + 1,
                    isContainer = false,
                    isArrayContainer = false,
                    isOpen = false,
                    childCount = 0,
                    isArrayItem = false,
                    note = "… +${entries.size - visible.size}",
                ),
            )
        }
    }
    walk(root, null, "$", 0, false)
    return rows
}

private fun previewValue(element: JsonElement): String = when (element) {
    is JsonNull -> "null"
    is JsonPrimitive -> if (element.isString) "\"${element.content}\"" else element.content
    is JsonArray -> "[${element.size}]"
    is JsonObject -> "{${element.size}}"
}

/**
 * JSON 可折叠树视图：默认展开前两层，容器可点击折叠/展开；
 * 单容器最多渲染 500 个子节点、整树 2500 行，超出显式提示，避免超大文档卡死 UI。
 */
@Composable
fun JsonTreePanel(value: JsonElement, modifier: Modifier = Modifier) {
    val defaultExpanded = remember(value) { defaultExpandedPaths(value, 2) }
    var expanded by remember(value) { mutableStateOf<Set<String>?>(null) }
    val effective = expanded ?: defaultExpanded
    val allPaths = remember(value) { collectContainerPaths(value) }
    val rows = remember(value, effective) { flattenTree(value, effective) }
    val strings = cn.wait.qraft.mobile.core.LocalStrings.current

    fun toggle(path: String) {
        val base = expanded ?: defaultExpanded
        expanded = if (path in base) base - path else base + path
    }

    QraftCard(modifier = modifier.fillMaxWidth(), contentPadding = PaddingValues(0.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = strings.t("JSON 树", "JSON tree"),
                style = Linear.Meta,
                color = Linear.Ink2,
                modifier = Modifier.weight(1f),
            )
            if (allPaths.isNotEmpty()) {
                Text(
                    text = strings.t("展开全部", "Expand all"),
                    style = Linear.MetaSmall,
                    color = Linear.AccentInk,
                    modifier = Modifier
                        .clip(Linear.ChipShape)
                        .qraftClickable(role = Role.Button) { expanded = allPaths.toSet() }
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                )
                Text(
                    text = strings.t("收起全部", "Collapse"),
                    style = Linear.MetaSmall,
                    color = Linear.AccentInk,
                    modifier = Modifier
                        .clip(Linear.ChipShape)
                        .qraftClickable(role = Role.Button) { expanded = emptySet() }
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                )
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(Linear.Hairline))
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 72.dp, max = 460.dp)
                .verticalScroll(rememberScrollState())
                .padding(vertical = 6.dp),
        ) {
            rows.forEach { row ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .then(
                            if (row.isContainer) {
                                Modifier.qraftClickable(role = Role.Button) { toggle(row.path) }
                            } else {
                                Modifier
                            },
                        )
                        .padding(start = (8 + row.depth * 14).dp, end = 10.dp, top = 3.dp, bottom = 3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    if (row.isContainer) {
                        QIcon(
                            kind = QIconKind.ChevronRight,
                            tint = Linear.Ink3,
                            size = 12.dp,
                            modifier = Modifier.rotate(if (row.isOpen) 90f else 0f),
                        )
                    } else {
                        Spacer(Modifier.width(12.dp))
                    }
                    if (row.note != null) {
                        Text(
                            text = row.note,
                            style = Linear.Code,
                            color = Linear.Ink3,
                        )
                    } else {
                    if (row.label != null) {
                        val label = if (row.isArrayItem) "[${row.label}]" else row.label
                        Text(
                            text = label,
                            color = if (row.isArrayItem) Linear.Ink2 else Linear.Ink,
                            fontSize = 13.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = if (row.isArrayItem) FontWeight.Normal else FontWeight.Medium,
                            maxLines = 1,
                        )
                        Text(":", color = Linear.Ink3, fontSize = 13.sp, fontFamily = FontFamily.Monospace)
                    }
                    if (row.isContainer) {
                        Text(
                            text = if (row.isArrayContainer) "[array]" else "[object]",
                            style = Linear.Code,
                            color = Linear.Ink3,
                            modifier = Modifier
                                .clip(Linear.ChipShape)
                                .background(Linear.Surface2)
                                .padding(horizontal = 4.dp, vertical = 1.dp),
                        )
                        Text(
                            text = row.childCount.toString(),
                            style = Linear.Code,
                            color = Linear.Ink3,
                        )
                    } else {
                        val element = row.value ?: JsonNull
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .horizontalScroll(rememberScrollState()),
                        ) {
                            Text(
                                text = previewValue(element),
                                fontSize = 13.sp,
                                fontFamily = FontFamily.Monospace,
                                fontStyle = if (element is JsonNull) FontStyle.Italic else FontStyle.Normal,
                                color = when {
                                    element is JsonNull -> Linear.Ink3
                                    element is JsonPrimitive && element.isString -> Linear.Warn
                                    element is JsonPrimitive && (element.content == "true" || element.content == "false") -> Linear.Ok
                                    else -> Linear.AccentInk
                                },
                                maxLines = 1,
                            )
                        }
                    }
                    }
                }
            }
            if (rows.size >= MAX_TOTAL_ROWS) {
                Text(
                    text = strings.t(
                        "节点过多，仅显示前 $MAX_TOTAL_ROWS 行；可用文本视图查看完整内容。",
                        "Too many nodes; showing the first $MAX_TOTAL_ROWS rows. Use the text view for full content.",
                    ),
                    style = Linear.Caption,
                    color = Linear.Ink3,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                )
            }
        }
    }
}
