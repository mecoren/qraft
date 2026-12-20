package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.LatexLayout
import cn.wait.qraft.mobile.core.engines.MarkdownEngine
import cn.wait.qraft.mobile.core.engines.MathNode
import cn.wait.qraft.mobile.core.engines.MermaidDiagram
import cn.wait.qraft.mobile.core.engines.MermaidEngine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MarkdownDeepTest {
    @Test
    fun latexLayoutParsesFractionSqrtScriptsAndMatrix() {
        val fraction = LatexLayout.parse("\\frac{a+b}{2}")
        assertTrue(fraction is MathNode.Fraction)
        assertEquals("(a+b)/(2)", LatexLayout.plain(fraction))

        val sqrt = LatexLayout.parse("\\sqrt{x^2+y^2}")
        assertTrue(sqrt is MathNode.Sqrt)
        val radicand = (sqrt as MathNode.Sqrt).radicand as MathNode.Row
        assertTrue(radicand.children.any { it is MathNode.Script })
        assertEquals("√((x)^(2)+y^(2))".replace("(x)^(2)", "x^(2)"), LatexLayout.plain(sqrt))

        val matrix = LatexLayout.parse("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}")
        assertTrue(matrix is MathNode.Matrix)
        val m = matrix as MathNode.Matrix
        assertEquals(2, m.rows.size)
        assertEquals(2, m.rows[0].size)
        assertEquals("[a, b; c, d]", LatexLayout.plain(m))

        val nested = LatexLayout.parse("\\frac{\\sqrt{2}}{\\alpha}")
        assertEquals("(√(2))/(α)", LatexLayout.plain(nested))
    }

    @Test
    fun latexLayoutHandlesTextAndSubscripts() {
        val node = LatexLayout.parse("x_1 + \\text{distance} \\le 10")
        val plain = LatexLayout.plain(node)
        assertTrue(plain.contains("x_(1)"))
        assertTrue(plain.contains("distance"))
        assertTrue(plain.contains("≤"))
        assertTrue(plain.contains("10"))
    }

    @Test
    fun parsesPieChart() {
        val diagram = MermaidEngine.parse(
            """
            pie showData title 浏览器份额
            "Chrome" : 65.5
            "Safari" : 18.2
            "Firefox" : 3.1
            """.trimIndent(),
        )
        assertTrue(diagram is MermaidDiagram.Pie)
        val pie = (diagram as MermaidDiagram.Pie).pie
        assertEquals("浏览器份额", pie.title)
        assertEquals(3, pie.slices.size)
        assertEquals("Chrome", pie.slices[0].label)
        assertEquals(65.5, pie.slices[0].value, 0.001)
        assertTrue(MermaidEngine.parse("pie title 空\n%% 无数据") is MermaidDiagram.Unsupported)
    }

    @Test
    fun parsesStateClassAndErDiagrams() {
        val state = MermaidEngine.parse(
            """
            stateDiagram-v2
            [*] --> Idle
            Idle --> Running : start
            Running --> [*]
            """.trimIndent(),
        )
        assertTrue(state is MermaidDiagram.Relation)
        val stateGraph = (state as MermaidDiagram.Relation).graph
        assertEquals("stateDiagram", stateGraph.kind)
        assertEquals(3, stateGraph.nodes.size)
        assertEquals(3, stateGraph.edges.size)
        assertEquals("start", stateGraph.edges[1].label)

        val cls = MermaidEngine.parse(
            """
            classDiagram
            class Animal {
              +String name
            }
            class Dog
            Animal <|-- Dog : inherits
            """.trimIndent(),
        )
        assertTrue(cls is MermaidDiagram.Relation)
        val classGraph = (cls as MermaidDiagram.Relation).graph
        assertEquals("classDiagram", classGraph.kind)
        assertEquals(2, classGraph.nodes.size)
        assertEquals("inherits", classGraph.edges.single().label)

        val er = MermaidEngine.parse(
            """
            erDiagram
            CUSTOMER ||--o{ ORDER : places
            ORDER ||--|{ LINE_ITEM : contains
            """.trimIndent(),
        )
        assertTrue(er is MermaidDiagram.Relation)
        val erGraph = (er as MermaidDiagram.Relation).graph
        assertEquals("erDiagram", erGraph.kind)
        assertEquals(3, erGraph.nodes.size)
        assertEquals(2, erGraph.edges.size)
        assertEquals("places", erGraph.edges[0].label)
        assertEquals("LR", erGraph.direction)
        // 关系图可转为统一流程图模型供 Canvas 渲染
        assertEquals(3, erGraph.toFlowchart().nodes.size)
    }

    @Test
    fun markdownHtmlExportKeepsMermaidAndMath() {
        val html = MarkdownEngine.renderHtml(
            """
            $$\frac{a}{b}$$

            ```mermaid
            pie title Demo
            "A" : 1
            "B" : 3
            ```
            """.trimIndent(),
        )
        assertTrue(html.contains("class=\"math-block\""))
        assertTrue(html.contains("class=\"mermaid\""))
        assertTrue(html.contains("pie title Demo"))
    }
}
