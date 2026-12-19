package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.JmespathEngine
import cn.wait.qraft.mobile.core.engines.JsonFormatConverters
import cn.wait.qraft.mobile.core.engines.JsonTools
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class JsonWorkspaceCapabilityTest {
    private val sample = JsonTools.parse(
        """{"name":"Qraft","items":[{"id":1,"name":"a","price":5},{"id":2,"name":"b","price":15},{"id":3,"name":"c","price":8}],"nested":{"x":{"y":42}},"tags":["dev","tool"]}""",
    )

    private fun search(expression: String) = JmespathEngine.search(sample, expression)

    private fun text(expression: String): String =
        search(expression)?.let { if (it is JsonPrimitive) it.content else it.toString() } ?: "null"

    @Test
    fun jmespathNavigatesFieldsIndexesSlicesAndWildcards() {
        assertEquals(JsonPrimitive("Qraft"), search("name"))
        assertEquals(JsonPrimitive("b"), search("items[1].name"))
        assertEquals("""["a","b","c"]""", search("items[*].name").toString())
        assertEquals("""["a","b","c"]""", search("items[].name").toString())
        assertEquals("42", search("nested.x.y").toString())
        assertEquals("tool", text("tags[-1]"))
        assertEquals("""["dev"]""", search("tags[:1]").toString())
        assertEquals("""["tool","dev"]""", search("tags[::-1]").toString())
        assertNull(search("missing"))
    }

    @Test
    fun jmespathFiltersPipesComparisonsAndBooleanOperators() {
        assertEquals("[1,3]", search("items[?price < `10`].id").toString())
        assertEquals("b", text("items[?price > `10`] | [0].name"))
        assertEquals("[3]", search("items[?price < `10` && id > `1`].id").toString())
        assertEquals("[1,2]", search("items[?price > `10` || id == `1`].id").toString())
        assertEquals("[2]", search("items[?starts_with(name, 'b')].id").toString())
        assertEquals("""["a","b","c"]""", search("items[*].name | sort(@)").toString())
        assertEquals("true", search("!contains(tags, 'missing')").toString())
    }

    @Test
    fun jmespathFunctionsMultiSelectAndProjections() {
        assertEquals("3", search("length(items)").toString())
        assertEquals("""["x"]""", search("keys(nested)").toString())
        assertEquals("true", search("contains(tags, 'dev')").toString())
        assertEquals("true", search("ends_with(name, 'ft')").toString())
        assertEquals("dev-tool", text("join('-', tags)"))
        assertEquals("[5,8,15]", search("sort(items[].price)").toString())
        assertEquals("""["a","c","b"]""", search("sort_by(items, &price)[*].name").toString())
        assertEquals("15", search("max(items[].price)").toString())
        assertEquals("5", search("min(items[].price)").toString())
        assertEquals("28", search("sum(items[].price)").toString())
        assertEquals(28.0 / 3, (search("avg(items[].price)") as JsonPrimitive).content.toDouble(), 1e-9)
        assertEquals("""["a","b","c"]""", search("map(&name, items)").toString())
        assertEquals("""{"first":"Qraft","count":3}""", search("{first: name, count: length(items)}").toString())
        assertEquals("[[1,\"a\"],[2,\"b\"],[3,\"c\"]]", search("items[*].[id, name]").toString())
        assertEquals("Qraft", text("not_null(missing, name)"))
        assertEquals("1", search("first(items[*].id)").toString())
        assertEquals("[1]", search("items[?id == `1`].id").toString())
        assertEquals("number", text("type(length(items))"))
        assertEquals("3", search("to_number('3')").toString())
        assertEquals("Qraft", text("to_string(name)"))
        assertEquals("[1]", search("to_array(items[0].id)").toString())
        assertEquals("6", search("sum(items[*].id)").toString())
    }

    @Test
    fun jmespathRejectsInvalidExpressions() {
        assertTrue(runCatching { search("items[") }.isFailure)
        assertTrue(runCatching { search("unknown_fn(name)") }.isFailure)
        assertTrue(runCatching { search("") }.isFailure)
        val error = runCatching { search("length(`1` )") }.exceptionOrNull()
        assertTrue(error is IllegalArgumentException)
    }

    @Test
    fun jsonToYamlProducesBlockMappingsAndSequences() {
        val yaml = JsonFormatConverters.toYaml(
            JsonTools.parse("""{"name":"Qraft","tags":["dev","tool"],"nested":{"count":2,"enabled":true},"empty":[],"flag":"true","title":"a: b"}"""),
        )
        val expected = """
            name: Qraft
            tags:
              - dev
              - tool
            nested:
              count: 2
              enabled: true
            empty: []
            flag: "true"
            title: "a: b"
        """.trimIndent()
        assertEquals(expected, yaml)
        assertEquals(
            "- id: 1\n  name: a\n- id: 2\n  name: b",
            JsonFormatConverters.toYaml(JsonTools.parse("""[{"id":1,"name":"a"},{"id":2,"name":"b"}]""")),
        )
    }

    @Test
    fun jsonToXmlEscapesAttributesAndHandlesRoots() {
        val xml = JsonFormatConverters.toXml(
            JsonTools.parse("""{"root":{"@id":"1","#text":"hello & <world>","child":["a","b"],"empty":null}}"""),
        )
        val expected = """
            <?xml version="1.0" encoding="UTF-8"?>
            <root id="1">
              hello &amp; &lt;world&gt;
              <child>a</child>
              <child>b</child>
              <empty/>
            </root>
        """.trimIndent()
        assertEquals(expected, xml)
        val arrayXml = JsonFormatConverters.toXml(JsonTools.parse("""[1,"x"]"""))
        assertTrue(arrayXml.contains("<root>\n  <item>1</item>\n  <item>x</item>\n</root>"))
    }

    @Test
    fun jsonToTomlEmitsTablesAndArrayOfTables() {
        val toml = JsonFormatConverters.toToml(
            JsonTools.parse(
                """{"name":"Qraft","port":8080,"mixed":[1,"x"],"empty":null,"nested":{"flag":true},"items":[{"id":1,"name":"a"},{"id":2,"name":"b"}]}""",
            ),
        )
        val expected = """
            name = "Qraft"
            port = 8080
            mixed = [1, "x"]
            empty = ""

            [[items]]
            id = 1
            name = "a"

            [[items]]
            id = 2
            name = "b"

            [nested]
            flag = true
        """.trimIndent()
        assertEquals(expected, toml)
        assertTrue(runCatching { JsonFormatConverters.toToml(JsonTools.parse("[1,2]")) }.isFailure)
    }

    @Test
    fun jsonToJson5PropertiesAndUrlParams() {
        val json5 = JsonFormatConverters.toJson5(
            JsonTools.parse("""{"name":"Qraft","nested":{"foo_bar":1,"a-b":true},"list":[1,{"x":null}]}"""),
        )
        val expectedJson5 = """
            {
              name: "Qraft",
              nested: {
                foo_bar: 1,
                "a-b": true
              },
              list: [
                1,
                {
                  x: null
                }
              ]
            }
        """.trimIndent()
        assertEquals(expectedJson5, json5)

        val properties = JsonFormatConverters.toProperties(
            JsonTools.parse("""{"server":{"host":"localhost","port":8080},"tags":["a","b"],"nested":[{"x":1}],"a b:c":"x"}"""),
        )
        val expectedProperties = """
            server.host=localhost
            server.port=8080
            tags=a, b
            nested.0.x=1
            a\ b\:c=x
        """.trimIndent()
        assertEquals(expectedProperties, properties)

        val params = JsonFormatConverters.toUrlParams(
            JsonTools.parse("""{"q":"a b","tags":["x","y"],"filter":{"page":1},"empty":null}"""),
        )
        assertEquals("q=a+b&tags=x&tags=y&filter.page=1&empty=", params)
    }
}
