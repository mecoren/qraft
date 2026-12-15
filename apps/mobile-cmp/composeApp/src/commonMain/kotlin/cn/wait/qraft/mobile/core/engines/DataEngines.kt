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

/** JSON 数组 ↔ CSV / 表格，遵循 RFC 4180。 */
object JsonCsvEngine {
    private val compact = Json

    fun jsonToCsv(jsonText: String, delimiter: Char = ','): String {
        val rows = tableRows(jsonText)
        return CsvCodec.write(rows, delimiter)
    }

    fun csvToJson(csvText: String, delimiter: Char = ','): String {
        val rows = CsvCodec.parse(csvText, delimiter)
        require(rows.isNotEmpty()) { "CSV 为空" }
        val header = rows.first()
        val data = rows.drop(1)
        val array = buildJsonArray {
            data.forEach { row ->
                add(
                    buildJsonObject {
                        header.forEachIndexed { index, key ->
                            val raw = row.getOrNull(index).orEmpty()
                            put(key, infer(raw))
                        }
                    },
                )
            }
        }
        return Json { prettyPrint = true; prettyPrintIndent = "  " }
            .encodeToString(JsonElement.serializer(), array)
    }

    fun tableRows(jsonText: String): List<List<String>> {
        val root = JsonTools.parse(jsonText)
        val array = when (root) {
            is JsonArray -> root
            is JsonObject -> JsonArray(listOf(root))
            else -> error("JSON 根节点必须是数组或对象")
        }
        require(array.isNotEmpty()) { "JSON 数组为空" }
        require(array.all { it is JsonObject }) { "数组元素必须是对象" }
        val keys = LinkedHashSet<String>()
        array.forEach { element ->
            (element as JsonObject).keys.forEach { keys.add(it) }
        }
        val header = keys.toList()
        val rows = mutableListOf<List<String>>()
        rows.add(header)
        array.forEach { element ->
            val obj = element as JsonObject
            rows.add(header.map { key -> stringify(obj[key]) })
        }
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

    private fun infer(raw: String): JsonElement {
        val value = raw.trim()
        return when {
            value.isEmpty() -> JsonNull
            value.equals("null", true) -> JsonNull
            value.equals("true", true) -> JsonPrimitive(true)
            value.equals("false", true) -> JsonPrimitive(false)
            value.toLongOrNull() != null -> JsonPrimitive(value.toLong())
            value.toDoubleOrNull() != null -> JsonPrimitive(value.toDouble())
            else -> JsonPrimitive(raw)
        }
    }

    private fun stringify(element: JsonElement?): String = when (element) {
        null, JsonNull -> ""
        is JsonPrimitive -> element.contentOrNull ?: element.toString()
        else -> element.toString()
    }
}
