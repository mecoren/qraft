package cn.wait.qraft.mobile.core.engines

import java.io.StringReader
import javax.xml.XMLConstants
import javax.xml.transform.stream.StreamSource
import javax.xml.validation.SchemaFactory

actual fun validateXmlAgainstXsd(xml: String, xsd: String): Result<Unit> = runCatching {
    require(xml.isNotBlank()) { "XML 不能为空" }
    require(xsd.isNotBlank()) { "XSD 不能为空" }
    val factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
    try {
        factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
    } catch (_: Exception) {
        // 某些厂商解析器不支持该 feature，继续后续校验
    }
    try {
        factory.setProperty("http://javax.xml.XMLConstants/property/accessExternalSchema", "")
        factory.setProperty("http://javax.xml.XMLConstants/property/accessExternalDTD", "")
    } catch (_: Exception) {
        // 不支持外部资源限制属性时忽略，输入本身来自本地
    }
    val schema = factory.newSchema(StreamSource(StringReader(xsd)))
    val validator = schema.newValidator()
    validator.validate(StreamSource(StringReader(xml)))
}
