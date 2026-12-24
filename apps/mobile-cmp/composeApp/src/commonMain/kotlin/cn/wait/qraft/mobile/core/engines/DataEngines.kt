package cn.wait.qraft.mobile.core.engines

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull

/** JSON 数组 ↔ CSV / 表格，遵循 RFC 4180，支持表头、类型推断与深展平。 */
object JsonCsvEngine {
    private val integerPattern = Regex("^-?\\d{1,15}$")
    private val decimalPattern = Regex("^-?(\\d+\\.\\d*|\\.\\d+)([eE][+-]?\\d+)?$")

    @OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
    private val pretty = Json {
        prettyPrint = true
        prettyPrintIndent = "  "
    }

    /** JSON → CSV：数组元素展平后取键并集；[deepFlatten] 时嵌套对象展开为点路径键。 */
    fun jsonToCsv(jsonText: String, delimiter: Char = ',', deepFlatten: Boolean = false): String {
        val rows = buildRows(jsonText, deepFlatten)
        return if (rows.isEmpty()) "" else CsvCodec.write(rows, delimiter)
    }

    /** CSV → JSON：默认首行为表头；[header] 为 false 时输出二维数组；默认沿用移动端既有行为开启推断。 */
    fun csvToJson(csvText: String, delimiter: Char = ',', header: Boolean = true, infer: Boolean = true): String {
        val rows = CsvCodec.parse(csvText, delimiter)
        require(rows.isNotEmpty()) { "CSV 为空" }
        val result: JsonElement = if (!header) {
            buildJsonArray {
                rows.forEach { row ->
                    add(buildJsonArray { row.forEach { cell -> add(JsonPrimitive(cell)) } })
                }
            }
        } else {
            val head = rows.first()
            val data = rows.drop(1)
            buildJsonArray {
                data.forEach { row ->
                    add(
                        buildJsonObject {
                            head.forEachIndexed { index, key ->
                                val raw = row.getOrNull(index).orEmpty()
                                put(key, if (infer) inferValue(raw) else JsonPrimitive(raw))
                            }
                        },
                    )
                }
            }
        }
        return pretty.encodeToString(JsonElement.serializer(), result)
    }

    fun tableRows(jsonText: String): List<List<String>> {
        val rows = buildRows(jsonText, deepFlatten = false)
        require(rows.isNotEmpty()) { "JSON 数组为空" }
        return rows
    }

    fun tableText(jsonText: String, delimiter: Char = '\t'): String {
        val rows = tableRows(jsonText)
        val widths = rows.first().indices.map { column ->
            rows.maxOf { it.getOrNull(column).orEmpty().length }.coerceIn(3, 40)
        }
        return rows.joinToString("\n") { row ->
            row.mapIndexed { index, cell ->
                val value = if (cell.length > widths[index]) cell.take(widths[index] - 1) + "…" else cell
                value.padEnd(widths[index])
            }.joinToString(if (delimiter == '\t') "  " else delimiter.toString() + " ")
        }
    }

    private fun buildRows(jsonText: String, deepFlatten: Boolean): List<List<String>> {
        val root = JsonTools.parse(jsonText)
        val items: List<JsonObject> = when (root) {
            is JsonArray -> root.map { element ->
                element as? JsonObject ?: error("数组元素必须是对象")
            }
            is JsonObject -> listOf(root)
            else -> error("JSON 根节点必须是数组或对象")
        }
        if (items.isEmpty()) return emptyList()
        val flattened = items.map { flattenObject(it, deepFlatten) }
        val header = LinkedHashSet<String>()
        flattened.forEach { entry -> header.addAll(entry.keys) }
        val columns = header.toList()
        val rows = mutableListOf<List<String>>()
        rows.add(columns)
        flattened.forEach { entry ->
            rows.add(columns.map { key -> entry[key].orEmpty() })
        }
        return rows
    }

    private fun flattenObject(obj: JsonObject, deep: Boolean): Map<String, String> {
        val out = LinkedHashMap<String, String>()
        fun walk(current: JsonObject, prefix: String) {
            current.forEach { (key, value) ->
                val path = if (prefix.isEmpty()) key else "$prefix.$key"
                if (deep && value is JsonObject) {
                    walk(value, path)
                } else {
                    out[path] = stringifyValue(value)
                }
            }
        }
        walk(obj, "")
        return out
    }

    private fun stringifyValue(element: JsonElement?): String = when (element) {
        null, JsonNull -> ""
        is JsonPrimitive -> element.contentOrNull ?: element.toString()
        else -> element.toString()
    }

    private fun inferValue(raw: String): JsonElement {
        val value = raw.trim()
        return when {
            value.isEmpty() -> JsonNull
            value.equals("null", true) -> JsonNull
            value.equals("true", true) -> JsonPrimitive(true)
            value.equals("false", true) -> JsonPrimitive(false)
            integerPattern.matches(value) -> JsonPrimitive(value.toLong())
            decimalPattern.matches(value) -> JsonPrimitive(value.toDouble())
            else -> JsonPrimitive(raw)
        }
    }
}
