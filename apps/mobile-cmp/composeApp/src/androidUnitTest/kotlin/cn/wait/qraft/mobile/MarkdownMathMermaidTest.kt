package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.LatexMath
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MdBlock
import cn.wait.qraft.mobile.core.engines.MermaidDiagram
import cn.wait.qraft.mobile.core.engines.MermaidEngine
import cn.wait.qraft.mobile.core.engines.MermaidShape
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MarkdownMathMermaidTest {
    @Test
    fun parsesMathBlocksAndRendersInlineAndBlockHtml() {
        val doc = "# Title\n\n$$\nE = mc^2\n$$\n\ninline \$a^2 + b^2 = c^2\$ and `\$notmath\$` end\n\n$$\n\\frac{a}{b}\n$$\n"
        val blocks = MarkdownEngine.parse(doc)
        val mathBlocks = blocks.filterIsInstance<MdBlock.Math>()
        assertEquals(2, mathBlocks.size)
        assertEquals("E = mc^2", mathBlocks[0].tex)
        assertEquals("\\frac{a}{b}", mathBlocks[1].tex)
        val html = MarkdownEngine.renderHtml(doc)
        assertTrue(html.contains("<div class=\"math-block\""))
        assertTrue(html.contains("E = mc²"))
        assertTrue(html.contains("<span class=\"math\">a² + b² = c²</span>"))
        assertTrue(html.contains("<code>\$notmath\$</code>"))
        assertFalse(html.contains("<span class=\"math\">\$notmath\$</span>"))
        val annotated = MarkdownEngine.annotated("inline \$x^2\$ end")
        assertTrue(annotated.text.contains("x²"))
        assertTrue(MarkdownEngine.annotated("`\$x^2\$`").text.contains("\$x^2\$"))
    }

    @Test
    fun latexRendersCommonCommandsFractionsRootsAndMatrices() {
        assertEquals("x²", LatexMath.render("x^2"))
        assertEquals("√(x²+1)", LatexMath.render("\\sqrt{x^2+1}"))
        assertTrue(LatexMath.render("\\frac{a+b}{2}").contains("a+b)/2"))
        assertEquals("α × β ≤ ∞", LatexMath.render("\\alpha \\times \\beta \\leq \\infty"))
        assertEquals("A → B", LatexMath.render("A \\to B"))
        assertEquals("[1, 2; 3, 4]", LatexMath.render("\\begin{bmatrix}1 & 2 \\\\ 3 & 4\\end{bmatrix}"))
        assertTrue(LatexMath.render("\\text{速度} = \\frac{d}{t}").contains("速度"))
    }

    @Test
    fun parsesFlowchartNodesShapesEdgesAndLabels() {
        val source = """
            graph TD
              A[Start] --> B{Is it?}
              B -->|Yes| C(OK)
              B -->|No| D((Stop))
              C -.-> E[/Done/]
              A -- wait --> F["End"]
        """.trimIndent()
        val diagram = MermaidEngine.parse(source) as MermaidDiagram.Flowchart
        assertEquals("TB", diagram.chart.direction)
        assertEquals(6, diagram.chart.nodes.size)
        val shapes = diagram.chart.nodes.associate { it.id to it.shape }
        assertEquals(MermaidShape.Rect, shapes["A"])
        assertEquals(MermaidShape.Diamond, shapes["B"])
        assertEquals(MermaidShape.Round, shapes["C"])
        assertEquals(MermaidShape.Circle, shapes["D"])
        assertEquals(MermaidShape.Parallelogram, shapes["E"])
        assertEquals(MermaidShape.Rect, shapes["F"])
        val labels = diagram.chart.nodes.associate { it.id to it.label }
        assertEquals("Start", labels["A"])
        assertEquals("Is it?", labels["B"])
        assertEquals("End", labels["F"])
        assertEquals(5, diagram.chart.edges.size)
        val yes = diagram.chart.edges.first { it.label == "Yes" }
        assertEquals("B", yes.from)
        assertEquals("C", yes.to)
        assertTrue(diagram.chart.edges.first { it.from == "C" && it.to == "E" }.dashed)
        assertEquals("wait", diagram.chart.edges.first { it.from == "A" && it.to == "F" }.label)

        val lr = MermaidEngine.parse("flowchart LR\nA --> B --> C") as MermaidDiagram.Flowchart
        assertEquals("LR", lr.chart.direction)
        assertEquals(2, lr.chart.edges.size)
    }

    @Test
    fun parsesSequenceDiagramMessagesAndNotes() {
        val source = """
            sequenceDiagram
              participant A as Alice
              participant B as Bob
              A->>B: Hello Bob
              B-->>A: Hi Alice
              A->>A: Think
              Note right of A: Thinking
        """.trimIndent()
        val diagram = MermaidEngine.parse(source) as MermaidDiagram.Sequence
        assertEquals(listOf("Alice", "Bob"), diagram.sequence.participants.map { it.label })
        assertEquals(3, diagram.sequence.messages.size)
        assertEquals("Hello Bob", diagram.sequence.messages[0].text)
        assertFalse(diagram.sequence.messages[0].dashed)
        assertTrue(diagram.sequence.messages[1].dashed)
        assertEquals("A", diagram.sequence.messages[2].from)
        assertEquals("A", diagram.sequence.messages[2].to)
        assertEquals(1, diagram.sequence.notes.size)
        assertEquals("right of", diagram.sequence.notes[0].placement)
        assertEquals("Thinking", diagram.sequence.notes[0].text)
    }

    @Test
    fun htmlKeepsMermaidPlaceholderAndUnsupportedTypeIsReported() {
        val markdown = "```mermaid\ngraph TD\n  A --> B\n```\n"
        val html = MarkdownEngine.renderHtml(markdown)
        assertTrue(html.contains("<pre class=\"mermaid\">"))
        assertTrue(html.contains("graph TD"))
        val supported = MermaidEngine.parse("pie title Pets\n\"Dogs\": 386")
        assertTrue(supported is MermaidDiagram.Pie)
        val unsupported = MermaidEngine.parse("gantt\ntitle Plan")
        assertTrue(unsupported is MermaidDiagram.Unsupported)
        assertTrue((unsupported as MermaidDiagram.Unsupported).reason.contains("gantt"))
    }
}
