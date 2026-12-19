package cn.wait.qraft.mobile.core.engines

enum class MermaidShape { Rect, Round, Circle, Diamond, Parallelogram }

data class MermaidFlowNode(
    val id: String,
    val label: String,
    val shape: MermaidShape = MermaidShape.Rect,
)

data class MermaidFlowEdge(
    val from: String,
    val to: String,
    val label: String? = null,
    val dashed: Boolean = false,
)

data class MermaidFlowchart(
    val direction: String,
    val nodes: List<MermaidFlowNode>,
    val edges: List<MermaidFlowEdge>,
)

data class MermaidParticipant(val id: String, val label: String)

data class MermaidSeqMessage(
    val from: String,
    val to: String,
    val text: String,
    val dashed: Boolean = false,
)

data class MermaidSeqNote(
    val placement: String,
    val participants: List<String>,
    val text: String,
)

data class MermaidSequence(
    val participants: List<MermaidParticipant>,
    val messages: List<MermaidSeqMessage>,
    val notes: List<MermaidSeqNote>,
)

/** Mermaid 图表常用子集解析（流程图与时序图），纯 Kotlin，无 JS 引擎依赖。 */
sealed interface MermaidDiagram {
    data class Flowchart(val chart: MermaidFlowchart) : MermaidDiagram
    data class Sequence(val sequence: MermaidSequence) : MermaidDiagram
    data class Unsupported(val kind: String, val reason: String) : MermaidDiagram
}

object MermaidEngine {
    fun parse(source: String): MermaidDiagram {
        val lines = source.lines().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("%%") }
        if (lines.isEmpty()) return MermaidDiagram.Unsupported("", "图表内容为空")
        val header = lines.first().split(Regex("\\s+"))
        return when (header.first().lowercase()) {
            "graph", "flowchart" -> MermaidDiagram.Flowchart(
                parseFlowchart(lines.drop(1), normalizeDirection(header.getOrNull(1))),
            )
            "sequencediagram" -> parseSequence(lines.drop(1))
            else -> MermaidDiagram.Unsupported(header.first(), "暂不支持 ${header.first()} 图表预览")
        }
    }

    private fun normalizeDirection(raw: String?): String = when (raw?.uppercase()) {
        "TD", "TB", "BT", "LR", "RL" -> if (raw.equals("td", true)) "TB" else raw.uppercase()
        else -> "TB"
    }

    private data class LinkMatch(val start: Int, val end: Int, val label: String?, val dashed: Boolean)

    private fun parseFlowchart(lines: List<String>, direction: String): MermaidFlowchart {
        val nodes = LinkedHashMap<String, MermaidFlowNode>()
        val edges = mutableListOf<MermaidFlowEdge>()

        fun addNode(node: MermaidFlowNode) {
            val existing = nodes[node.id]
            when {
                existing == null -> nodes[node.id] = node
                existing.label == existing.id && node.label != node.id -> nodes[node.id] = node
            }
        }

        for (raw in lines) {
            for (statementRaw in raw.split(';')) {
                val statement = statementRaw.trim()
                if (statement.isEmpty()) continue
                val keyword = statement.substringBefore(' ').substringBefore('[').substringBefore('(')
                if (keyword.lowercase() in setOf(
                        "subgraph", "end", "classdef", "class", "style", "linkstyle", "click", "direction",
                    )
                ) {
                    continue
                }
                val links = findLinks(statement)
                if (links.isEmpty()) {
                    parseNodeToken(statement)?.let(::addNode)
                    continue
                }
                val segments = mutableListOf<String>()
                var cursor = 0
                for (link in links) {
                    segments.add(statement.substring(cursor, link.start).trim())
                    cursor = link.end
                }
                segments.add(statement.substring(cursor).trim())
                if (segments.size != links.size + 1) continue
                val parsedNodes = segments.map { parseNodeToken(it) }.toMutableList()
                if (parsedNodes.any { it == null }) continue
                parsedNodes.filterNotNull().forEach(::addNode)
                for (index in links.indices) {
                    val from = parsedNodes[index] ?: continue
                    val to = parsedNodes[index + 1] ?: continue
                    val link = links[index]
                    edges.add(MermaidFlowEdge(from.id, to.id, link.label, link.dashed))
                }
            }
        }
        return MermaidFlowchart(direction, nodes.values.toList(), edges)
    }

    private fun findLinks(line: String): List<LinkMatch> {
        val links = mutableListOf<LinkMatch>()
        var i = 0
        var bracketDepth = 0
        var quote: Char? = null
        while (i < line.length) {
            val c = line[i]
            if (quote != null) {
                if (c == '\\' && i + 1 < line.length) {
                    i += 2
                    continue
                }
                if (c == quote) quote = null
                i++
                continue
            }
            when (c) {
                '"', '\'' -> {
                    quote = c
                    i++
                }
                '[', '{', '(' -> {
                    bracketDepth++
                    i++
                }
                ']', '}', ')' -> {
                    bracketDepth = (bracketDepth - 1).coerceAtLeast(0)
                    i++
                }
                else -> {
                    if (bracketDepth == 0 && (c == '-' || c == '=' || c == '<' || c == '~')) {
                        val link = matchLink(line, i)
                        if (link != null) {
                            links.add(link)
                            i = link.end
                            continue
                        }
                    }
                    i++
                }
            }
        }
        return links
    }

    private fun matchLink(line: String, start: Int): LinkMatch? {
        val rest = line.substring(start)
        val simple = Regex("^(<-->|<==>|-->|---|==>|===|-\\.->|-\\.-|~~~|--x|--o)(\\|[^|\\n]*\\|)?").find(rest)
        if (simple != null) {
            val base = simple.groupValues[1]
            val pipeLabel = simple.groupValues[2].takeIf { it.isNotEmpty() }
                ?.removeSurrounding("|")?.trim()?.takeIf { it.isNotEmpty() }
            return LinkMatch(start, start + simple.value.length, pipeLabel, base.startsWith("-."))
        }
        val labeled = Regex("^(--|==|-\\.)\\s+(.+?)\\s+(-->|---|==>|===|\\.->|\\.-)(\\|[^|\\n]*\\|)?")
            .find(rest)
        if (labeled != null) {
            val textLabel = labeled.groupValues[2].trim().takeIf { it.isNotEmpty() }
            val pipeLabel = labeled.groupValues[4].takeIf { it.isNotEmpty() }
                ?.removeSurrounding("|")?.trim()?.takeIf { it.isNotEmpty() }
            return LinkMatch(
                start,
                start + labeled.value.length,
                pipeLabel ?: textLabel,
                labeled.groupValues[1].startsWith("-."),
            )
        }
        return null
    }

    private val nodeIdRegex = Regex("^([A-Za-z0-9_]+)")

    private fun parseNodeToken(token: String): MermaidFlowNode? {
        val trimmed = token.trim()
        if (trimmed.isEmpty()) return null
        val match = nodeIdRegex.find(trimmed) ?: return null
        val id = match.groupValues[1]
        var rest = trimmed.substring(match.range.last + 1).trim()
        if (rest.contains(":::")) rest = rest.substringBefore(":::").trim()
        if (rest.isEmpty()) return MermaidFlowNode(id, id)
        val shape: MermaidShape
        val label: String
        when {
            rest.startsWith("([") && rest.endsWith("])") -> {
                shape = MermaidShape.Round
                label = rest.substring(2, rest.length - 2)
            }
            rest.startsWith("((") && rest.endsWith("))") -> {
                shape = MermaidShape.Circle
                label = rest.substring(2, rest.length - 2)
            }
            rest.startsWith("(") && rest.endsWith(")") -> {
                shape = MermaidShape.Round
                label = rest.substring(1, rest.length - 1)
            }
            rest.startsWith("{") && rest.endsWith("}") -> {
                shape = MermaidShape.Diamond
                label = rest.substring(1, rest.length - 1)
            }
            rest.startsWith("[/") && rest.endsWith("/]") -> {
                shape = MermaidShape.Parallelogram
                label = rest.substring(2, rest.length - 2)
            }
            rest.startsWith(">") && rest.endsWith("]") -> {
                shape = MermaidShape.Parallelogram
                label = rest.substring(1, rest.length - 1)
            }
            rest.startsWith("[") && rest.endsWith("]") -> {
                shape = MermaidShape.Rect
                label = rest.substring(1, rest.length - 1)
            }
            else -> {
                shape = MermaidShape.Rect
                label = rest
            }
        }
        val cleaned = label.trim().removeSurrounding("\"").ifEmpty { id }
        return MermaidFlowNode(id, cleaned, shape)
    }

    private fun parseSequence(lines: List<String>): MermaidDiagram {
        val participants = LinkedHashMap<String, MermaidParticipant>()
        val messages = mutableListOf<MermaidSeqMessage>()
        val notes = mutableListOf<MermaidSeqNote>()

        fun ensure(id: String, label: String? = null) {
            val existing = participants[id]
            when {
                existing == null -> participants[id] = MermaidParticipant(id, label?.ifBlank { id } ?: id)
                label != null && existing.label == id -> participants[id] = existing.copy(label = label)
            }
        }

        val participantRegex = Regex("^(?:participant|actor)\\s+([A-Za-z0-9_]+)(?:\\s+as\\s+(.+))?$")
        val messageRegex = Regex(
            "^([A-Za-z0-9_]+)\\s*(-->>|->>|-->|->|--x|-x|--\\)|-\\))\\s*[+-]?\\s*([A-Za-z0-9_]+)\\s*:\\s*(.*)$",
        )
        val noteRegex = Regex("^Note\\s+(left of|right of|over)\\s+([^:]+):\\s*(.*)$", RegexOption.IGNORE_CASE)
        for (line in lines) {
            participantRegex.matchEntire(line)?.let { match ->
                ensure(match.groupValues[1], match.groupValues[2].trim().removeSurrounding("\""))
                continue
            }
            if (line.startsWith("Note", ignoreCase = true)) {
                noteRegex.matchEntire(line)?.let { match ->
                    val placement = match.groupValues[1].lowercase()
                    val ids = match.groupValues[2].split(',').map { it.trim() }.filter { it.isNotEmpty() }
                    ids.forEach { ensure(it) }
                    if (ids.isNotEmpty()) notes.add(MermaidSeqNote(placement, ids, match.groupValues[3].trim()))
                }
                continue
            }
            messageRegex.matchEntire(line)?.let { match ->
                val from = match.groupValues[1]
                val arrow = match.groupValues[2]
                val to = match.groupValues[3]
                val text = match.groupValues[4].trim()
                ensure(from)
                ensure(to)
                messages.add(MermaidSeqMessage(from, to, text, arrow.startsWith("--")))
            }
        }
        if (participants.isEmpty()) {
            return MermaidDiagram.Unsupported("sequenceDiagram", "时序图缺少参与者")
        }
        return MermaidDiagram.Sequence(MermaidSequence(participants.values.toList(), messages, notes))
    }
}
