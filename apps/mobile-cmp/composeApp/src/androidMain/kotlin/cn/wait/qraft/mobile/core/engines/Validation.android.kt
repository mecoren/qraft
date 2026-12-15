package cn.wait.qraft.mobile.core.engines

import java.io.StringReader
import javax.xml.XMLConstants
import javax.xml.transform.stream.StreamSource
import javax.xml.validation.SchemaFactory

actual fun validateXmlAgainstXsd(xml: String, xsd: String): Result<Unit> = runCatching {
    require(xml.isNotBlank()) { "XML 不能为空" }
    require(xsd.isNotBlank()) { "XSD 不能为空" }
    val factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
    runCatching { factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true) }
    runCatching {
        factory.setProperty("http://javax.xml.XMLConstants/property/accessExternalSchema", "")
        factory.setProperty("http://javax.xml.XMLConstants/property/accessExternalDTD", "")
    }
    val schema = factory.newSchema(StreamSource(StringReader(xsd)))
    val validator = schema.newValidator()
    validator.validate(StreamSource(StringReader(xml)))
}
