package cn.wait.qraft.mobile.core.engines

import cn.wait.qraft.mobile.core.AppLanguage
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** ip-api.com 归属地结果（与桌面端 `ip_lookup` 字段口径一致，离线解析为纯函数）。 */
data class IpGeoInfo(
    val queryIp: String? = null,
    val country: String? = null,
    val countryCode: String? = null,
    val region: String? = null,
    val city: String? = null,
    val orgIsp: String? = null,
    val asnNumber: Int? = null,
    val asnOrg: String? = null,
    val timezone: String? = null,
    val postalCode: String? = null,
    val latitude: Double? = null,
    val longitude: Double? = null,
    val mobile: Boolean = false,
    val proxy: Boolean = false,
    val hosting: Boolean = false,
    val reverse: String? = null,
) {
    /** 旗帜 emoji 由国家码本地推导，不额外请求 flagcdn。 */
    fun flagEmoji(): String? {
        val code = countryCode?.trim()?.uppercase() ?: return null
        if (code.length != 2 || code.any { it !in 'A'..'Z' }) return null
        val base = 0x1F1E6 - 'A'.code
        return buildString(4) {
            for (letter in code) {
                val cp = base + letter.code - 0x10000
                append((0xD800 + (cp shr 10)).toChar())
                append((0xDC00 + (cp and 0x3FF)).toChar())
            }
        }
    }
}

/** 解析 ip-api.com 响应；失败状态与非 JSON 响应均返回可展示错误。 */
object IpGeoParser {
    private val asRegex = Regex("^AS(\\d+)\\s+(.+)$", RegexOption.IGNORE_CASE)

    fun parse(body: String): Result<IpGeoInfo> = runCatching {
        val root = Json.parseToJsonElement(body).jsonObject
        val status = root.string("status")
        require(status.equals("success", ignoreCase = true)) {
            root.string("message")?.takeIf { it.isNotBlank() } ?: "IP 归属地查询失败"
        }
        val asText = root.string("as")
        val asMatch = asText?.let { asRegex.find(it.trim()) }
        IpGeoInfo(
            queryIp = root.string("query"),
            country = root.string("country"),
            countryCode = root.string("countryCode"),
            region = root.string("regionName"),
            city = root.string("city"),
            orgIsp = root.string("isp") ?: root.string("org"),
            asnNumber = asMatch?.groupValues?.getOrNull(1)?.toIntOrNull()
                ?: root.string("asn")?.toIntOrNull(),
            asnOrg = asMatch?.groupValues?.getOrNull(2)?.trim()
                ?: root.string("asname")
                ?: root.string("org"),
            timezone = root.string("timezone"),
            postalCode = root.string("zip"),
            latitude = root.double("lat"),
            longitude = root.double("lon"),
            mobile = root.bool("mobile"),
            proxy = root.bool("proxy"),
            hosting = root.bool("hosting"),
            reverse = root.string("reverse"),
        )
    }

    private fun JsonObject.string(key: String): String? =
        this[key]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() }

    private fun JsonObject.double(key: String): Double? = this[key]?.jsonPrimitive?.doubleOrNull

    private fun JsonObject.bool(key: String): Boolean = this[key]?.jsonPrimitive?.booleanOrNull == true
}

/** 从用户输入提取可查询 IP：去除空白并校验可选 CIDR 前缀；非法字符返回 null。 */
fun extractGeoQuery(raw: String): String? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null
    val parts = trimmed.split('/', limit = 2)
    if (parts.size == 2 && !parts[1].matches(Regex("\\d{1,3}"))) return null
    val ip = parts[0].trim()
    if (ip.isEmpty()) return null
    if (!ip.matches(Regex("[0-9A-Fa-f:.]+"))) return null
    return ip
}

/** ip-api.com 的 `lang` 参数：中文界面请求中文地名，英文界面请求英文。 */
fun ipGeoLanguageParam(language: AppLanguage): String =
    if (language == AppLanguage.En) "en" else "zh-CN"

/** 跨平台按需查询入口；仅 Android 实现真实请求（域名白名单 ip-api.com）。 */
expect object IpGeoLookup {
    suspend fun lookup(ip: String?, language: AppLanguage): Result<IpGeoInfo>
}
