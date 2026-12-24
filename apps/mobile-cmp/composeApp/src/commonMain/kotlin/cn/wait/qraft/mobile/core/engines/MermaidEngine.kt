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

/** Mermaid 图表常用子集解析（流程图/时序图/饼图/状态图/类图/ER 图），纯 Kotlin，无 JS 引擎依赖。 */
sealed interface MermaidDiagram {
    data class Flowchart(val chart: MermaidFlowchart) : MermaidDiagram
    data class Sequence(val sequence: MermaidSequence) : MermaidDiagram
    data class Pie(val pie: MermaidPie) : MermaidDiagram
    data class Relation(val graph: MermaidRelationGraph) : MermaidDiagram
    data class Unsupported(val kind: String, val reason: String) : MermaidDiagram
}

data class MermaidPieSlice(val label: String, val value: Double)

data class MermaidPie(val title: String?, val slices: List<MermaidPieSlice>)

/** 状态图/类图/ER 图共用关系图模型，渲染时转换为分层流程图。 */
data class MermaidRelationGraph(
    val kind: String,
    val direction: String,
    val nodes: List<MermaidFlowNode>,
    val edges: List<MermaidFlowEdge>,
) {
    fun toFlowchart(): MermaidFlowchart = MermaidFlowchart(direction, nodes, edges)
}

object MermaidEngine {
    private val whitespacePattern = Regex("\\s+")
    private val pieSlicePattern = Regex("^\"?(.+?)\"?\\s*:\\s*([0-9]+(?:\\.[0-9]+)?)\$")
    private val stateArrowPattern = Regex(
        "^(\\[\\*\\]|[A-Za-z0-9_]+)\\s*-->\\s*(\\[\\*\\]|[A-Za-z0-9_]+)(?:\\s*:\\s*(.+))?\$",
    )
    private val classArrowPattern = Regex(
        "^([A-Za-z0-9_]+)\\s*(?:<\\|--|--\\|>|\\*--|--\\*|o--|--o|<--|-->|\\.\\.>|<\\.\\.|\\.\\.\\|>|<\\|\\.\\.|--)\\s*([A-Za-z0-9_]+)(?:\\s*:\\s*(.+))?\$",
    )
    private val erArrowPattern = Regex("^([A-Za-z0-9_-]+)\\s+(\\S*--\\S*)\\s+([A-Za-z0-9_-]+)\\s*:\\s*(.+)\$")
    private val stateAliasPattern = Regex("^state\\s+\"(.+?)\"\\s+as\\s+([A-Za-z0-9_]+)\$")
    private val classBlockPattern = Regex("^class\\s+([A-Za-z0-9_]+)(?:\\s*\\{\\s*)?\$")
    private val classMemberPattern = Regex("^([A-Za-z0-9_]+)\\s*:\\s*(.+)\$")
    private val erEntityPattern = Regex("^([A-Za-z0-9_-]+)\\s*\\{\\s*\$")
    private val simpleLinkPattern = Regex("^(<-->|<==>|-->|---|==>|===|-\\.->|-\\.-|~~~|--x|--o)(\\|[^|\\n]*\\|)?")
    private val labeledLinkPattern = Regex("^(--|==|-\\.)\\s+(.+?)\\s+(-->|---|==>|===|\\.->|\\.-)(\\|[^|\\n]*\\|)?")
    private val participantPattern = Regex("^(?:participant|actor)\\s+([A-Za-z0-9_]+)(?:\\s+as\\s+(.+))?$")
    private val messagePattern = Regex(
        "^([A-Za-z0-9_]+)\\s*(-->>|->>|-->|->|--x|-x|--\\)|-\\))\\s*[+-]?\\s*([A-Za-z0-9_]+)\\s*:\\s*(.*)$",
    )
    private val notePattern = Regex("^Note\\s+(left of|right of|over)\\s+([^:]+):\\s*(.*)$", RegexOption.IGNORE_CASE)

    fun parse(source: String): MermaidDiagram {
        val lines = source.lines().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("%%") }
        if (lines.isEmpty()) return MermaidDiagram.Unsupported("", "图表内容为空")
        val header = lines.first().split(whitespacePattern)
        return when (header.first().lowercase()) {
            "graph", "flowchart" -> MermaidDiagram.Flowchart(
                parseFlowchart(lines.drop(1), normalizeDirection(header.getOrNull(1))),
            )
            "sequencediagram" -> parseSequence(lines.drop(1))
            "pie" -> parsePie(lines)
            "statediagram", "statediagram-v2" -> parseRelation("stateDiagram", lines.drop(1), relationArrowRegex = stateArrowPattern)
            "classdiagram" -> parseRelation("classDiagram", lines.drop(1), relationArrowRegex = classArrowPattern)
            "erdiagram" -> parseRelation("erDiagram", lines.drop(1), relationArrowRegex = erArrowPattern)
            else -> MermaidDiagram.Unsupported(header.first(), "暂不支持 ${header.first()} 图表预览")
        }
    }

    private fun parsePie(lines: List<String>): MermaidDiagram {
        var title: String? = null
        val slices = mutableListOf<MermaidPieSlice>()
        val sliceRegex = pieSlicePattern
        for (line in lines) {
            val lower = line.lowercase()
            when {
                lower.startsWith("pie") -> {
                    val afterTitle = line.substringAfter("title", "").trim()
                    if (line.contains("title", ignoreCase = true) && afterTitle.isNotEmpty()) title = afterTitle
                }
                lower.startsWith("title") -> {
                    val rest = line.substring(5).trim()
                    if (rest.isNotEmpty()) title = rest
                }
                lower.startsWith("showdata") -> Unit
                else -> sliceRegex.matchEntire(line)?.let { match ->
                    val label = match.groupValues[1].trim().removeSurrounding("\"")
                    val value = match.groupValues[2].toDoubleOrNull() ?: 0.0
                    if (label.isNotEmpty() && value > 0) slices.add(MermaidPieSlice(label, value))
                }
            }
        }
        if (slices.isEmpty()) return MermaidDiagram.Unsupported("pie", "饼图缺少数据")
        return MermaidDiagram.Pie(MermaidPie(title, slices))
    }

    private fun parseRelation(
        kind: String,
        lines: List<String>,
        relationArrowRegex: Regex,
    ): MermaidDiagram {
        val nodes = LinkedHashMap<String, MermaidFlowNode>()
        val edges = mutableListOf<MermaidFlowEdge>()
        fun ensure(id: String, label: String? = null) {
            if (id.isEmpty()) return
            val existing = nodes[id]
            when {
                existing == null -> nodes[id] = MermaidFlowNode(id, label?.ifBlank { id } ?: id)
                label != null && existing.label == id -> nodes[id] = existing.copy(label = label)
            }
        }
        val stateAliasRegex = stateAliasPattern
        val classBlockRegex = classBlockPattern
        val erEntityRegex = erEntityPattern
        for (line in lines) {
            if (kind == "stateDiagram") {
                val alias = stateAliasRegex.matchEntire(line)
                if (alias != null) {
                    ensure(alias.groupValues[2], alias.groupValues[1])
                    continue
                }
            }
            if (kind == "classDiagram") {
                val cls = classBlockRegex.matchEntire(line)
                if (cls != null) {
                    ensure(cls.groupValues[1])
                    continue
                }
                val member = classMemberPattern.matchEntire(line)
                if (member != null && !relationArrowRegex.containsMatchIn(line)) {
                    ensure(member.groupValues[1])
                    continue
                }
                if (line == "}" || line.startsWith("<<") || line.startsWith("direction")) continue
            }
            if (kind == "erDiagram") {
                val entity = erEntityRegex.matchEntire(line)
                if (entity != null) {
                    ensure(entity.groupValues[1])
                    continue
                }
                if (line == "}" || line.startsWith("direction")) continue
            }
            val match = relationArrowRegex.matchEntire(line) ?: continue
            val from: String
            val to: String
            val label: String?
            if (kind == "erDiagram") {
                from = match.groupValues[1]
                to = match.groupValues[3]
                label = match.groupValues[4].trim().removeSurrounding("\"").ifBlank { null }
            } else {
                from = match.groupValues[1]
                to = match.groupValues[2]
                label = match.groupValues[3].trim().removeSurrounding("\"").ifBlank { null }
            }
            ensure(from)
            ensure(to)
            val arrow = if (kind == "erDiagram") match.groupValues[2] else match.groupValues[0]
            edges.add(
                MermaidFlowEdge(
                    from = from,
                    to = to,
                    label = label,
                    dashed = arrow.contains("..") || arrow.contains("..>"),
                ),
            )
        }
        if (nodes.isEmpty()) {
            return MermaidDiagram.Unsupported(kind, "$kind 缺少节点或关系")
        }
        return MermaidDiagram.Relation(
            MermaidRelationGraph(kind, if (kind == "erDiagram") "LR" else "TB", nodes.values.toList(), edges),
        )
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
        val simple = simpleLinkPattern.find(rest)
        if (simple != null) {
            val base = simple.groupValues[1]
            val pipeLabel = simple.groupValues[2].takeIf { it.isNotEmpty() }
                ?.removeSurrounding("|")?.trim()?.takeIf { it.isNotEmpty() }
            return LinkMatch(start, start + simple.value.length, pipeLabel, base.startsWith("-."))
        }
        val labeled = labeledLinkPattern.find(rest)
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

        val participantRegex = participantPattern
        val messageRegex = messagePattern
        val noteRegex = notePattern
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
