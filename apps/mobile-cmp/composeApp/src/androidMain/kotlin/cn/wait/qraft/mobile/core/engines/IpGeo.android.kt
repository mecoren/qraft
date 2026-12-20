package cn.wait.qraft.mobile.core.engines

import cn.wait.qraft.mobile.core.AppLanguage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * ip-api.com 归属地查询（仅用户显式点击时触发）。
 *
 * 本地优先约束：只访问白名单域名 `ip-api.com`，不携带任何应用数据；输入仅限合法 IP 字符。
 * 请求与解析均在 IO 调度器执行，响应解析复用纯函数 [IpGeoParser]。
 */
actual object IpGeoLookup {
    private const val FIELDS =
        "status,message,query,country,countryCode,regionName,city,zip,lat,lon,timezone,isp,org,as,asname,reverse,mobile,proxy,hosting"

    actual suspend fun lookup(ip: String?, language: AppLanguage): Result<IpGeoInfo> = withContext(Dispatchers.IO) {
        runCatching {
            val query = ip?.trim().orEmpty()
            if (query.isNotEmpty()) {
                require(query.matches(Regex("[0-9A-Fa-f:.]+"))) { "IP 地址格式无效" }
            }
            val encoded = if (query.isEmpty()) "" else URLEncoder.encode(query, "UTF-8")
            val lang = ipGeoLanguageParam(language)
            val url = URL("http://ip-api.com/json/$encoded?fields=$FIELDS&lang=$lang")
            val connection = url.openConnection() as HttpURLConnection
            try {
                connection.requestMethod = "GET"
                connection.connectTimeout = 8_000
                connection.readTimeout = 8_000
                connection.setRequestProperty("User-Agent", "Qraft-Mobile")
                connection.setRequestProperty("Accept", "application/json")
                val code = connection.responseCode
                val stream = if (code in 200..299) connection.inputStream else connection.errorStream
                val body = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
                if (code !in 200..299) {
                    error("归属地服务返回 HTTP $code")
                }
                IpGeoParser.parse(body).getOrThrow()
            } finally {
                connection.disconnect()
            }
        }
    }
}
