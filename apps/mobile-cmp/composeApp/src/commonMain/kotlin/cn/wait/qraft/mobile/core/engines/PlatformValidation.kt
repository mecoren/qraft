package cn.wait.qraft.mobile.core.engines

/** XML 对 XSD 校验；平台实现使用 JAXP，开启安全处理以禁用外部实体。 */
expect fun validateXmlAgainstXsd(xml: String, xsd: String): Result<Unit>
