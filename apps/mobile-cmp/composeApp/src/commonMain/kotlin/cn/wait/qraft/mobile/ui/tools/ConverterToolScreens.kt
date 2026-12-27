package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.ColorConverter
import cn.wait.qraft.mobile.core.engines.ContrastResult
import cn.wait.qraft.mobile.core.engines.RgbColor
import cn.wait.qraft.mobile.core.engines.EpochUnit
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.core.engines.CronParser
import cn.wait.qraft.mobile.core.engines.IpGeoInfo
import cn.wait.qraft.mobile.core.engines.IpGeoLookup
import cn.wait.qraft.mobile.core.engines.extractGeoQuery
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.Ipv6Calculator
import cn.wait.qraft.mobile.core.engines.JsonCsvEngine
import kotlinx.coroutines.launch
import cn.wait.qraft.mobile.core.engines.NumberBaseConverter
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.nowMillis
import kotlin.time.Instant
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.rememberComputation
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun CronToolScreen() {
    var input by remember { mutableStateOf("*/5 * * * *") }
    var count by remember { mutableStateOf(5) }
    var withSeconds by remember { mutableStateOf(false) }
    var zoneIndex by remember { mutableStateOf(0) }
    val zones = remember { CronParser.timezoneOptions() }
    val zone = zones[zoneIndex.coerceIn(0, zones.lastIndex)].second
    val now = remember(zoneIndex) {
        Instant.fromEpochMilliseconds(nowMillis()).toLocalDateTime(zone)
    }
    val result = rememberComputation(120, input, count, withSeconds, zoneIndex) {
        CronParser.parse(input, now, count, withSeconds, zone)
    }
    ConfigCardSimple {
        LabeledField(
            tr("Cron 表达式", "Cron expression"),
            input,
            { input = it },
            if (withSeconds) "0 */5 * * * *" else "*/5 * * * *",
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("次数", "Runs"), fontSize = 12.sp)
            Spacer(Modifier.size(8.dp))
            OptionChips(
                options = listOf("5", "10", "20"),
                selectedIndex = when (count) {
                    10 -> 1
                    20 -> 2
                    else -> 0
                },
                onSelect = { count = listOf(5, 10, 20)[it] },
            )
        }
        ToggleLine(tr("包含秒（6 字段）", "Include seconds (6 fields)"), withSeconds) { withSeconds = it }
        ConfigLine(tr("时区", "Time zone")) {
            OptionChips(
                options = zones.mapIndexed { index, pair ->
                    if (index == 0) tr("本地", "Local") else pair.first
                },
                selectedIndex = zoneIndex.coerceIn(0, zones.lastIndex),
                onSelect = { zoneIndex = it },
            )
        }
    }
    val cron = result?.getOrNull()
    if (cron != null) {
        ResultCard(tr("解析结果", "Parsed"), listOf(tr("说明", "Description") to cron.description))
        Spacer(Modifier.height(10.dp))
        val fieldLabels = if (withSeconds) {
            listOf(tr("秒", "Second"), tr("分", "Minute"), tr("时", "Hour"), tr("日", "Day"), tr("月", "Month"), tr("周", "Weekday"))
        } else {
            listOf(tr("分", "Minute"), tr("时", "Hour"), tr("日", "Day"), tr("月", "Month"), tr("周", "Weekday"))
        }
        ResultCard(
            title = tr("字段", "Fields"),
            rows = cron.fields.zip(fieldLabels).map { (value, label) -> label to value },
        )
        Spacer(Modifier.height(10.dp))
        ResultCard(
            title = tr("下次执行", "Next runs"),
            rows = cron.nextRuns.mapIndexed { index, run -> "${index + 1}" to run },
            copyAll = true,
        )
        if (cron.previousRuns.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            ResultCard(
                title = tr("上次执行", "Previous runs"),
                rows = cron.previousRuns.mapIndexed { index, run -> "${index + 1}" to run },
                copyAll = true,
            )
        }
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "Cron 解析失败") }
}

@Composable
fun Ipv4ToolScreen() {
    var input by remember { mutableStateOf("192.168.1.10/24") }
    val result = remember(input) { if (input.isBlank()) null else Ipv4Calculator.calculate(input) }
    LabeledField(tr("IP / CIDR", "IP / CIDR"), input, { input = it }, "192.168.1.10/24")
    val info = result?.getOrNull()
    if (info != null) {
        Spacer(Modifier.height(10.dp))
        ResultCard(
            title = tr("子网信息", "Subnet"),
            rows = listOf(
                tr("地址", "Address") to info.address,
                tr("前缀", "Prefix") to "/${info.prefix}",
                tr("网络地址", "Network") to info.network,
                tr("子网掩码", "Netmask") to info.netmask,
                tr("反掩码", "Wildcard") to info.wildcard,
                tr("广播地址", "Broadcast") to info.broadcast,
                tr("可用范围", "Host range") to "${info.firstHost} – ${info.lastHost}",
                tr("可用主机", "Usable hosts") to info.usableHosts.toString(),
                tr("总地址", "Total") to info.totalAddresses.toString(),
                tr("类别", "Class") to info.ipClass,
                tr("范围", "Scope") to info.scope,
                tr("私有", "Private") to if (info.isPrivate) "是 / Yes" else "否 / No",
            ),
        )
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "IPv4 解析失败") }
}

@Composable
fun IpParserToolScreen() {
    var input by remember { mutableStateOf("8.8.8.8/32") }
    var geo by remember { mutableStateOf<IpGeoInfo?>(null) }
    var geoBusy by remember { mutableStateOf(false) }
    var geoError by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val language = cn.wait.qraft.mobile.core.LocalStrings.current.language
    val isV6 = input.contains(':')
    val v6 = remember(input) { if (input.isBlank() || !isV6) null else Ipv6Calculator.calculate(input) }
    val v4 = remember(input) { if (input.isBlank() || isV6) null else Ipv4Calculator.calculate(input) }

    val lookupFailedText = tr("归属地查询失败", "Geolocation lookup failed")
    val invalidIpText = tr("请输入合法的 IPv4 / IPv6 地址", "Enter a valid IPv4 / IPv6 address")

    fun runLookup(ip: String?) {
        if (geoBusy) return
        geoBusy = true
        geoError = null
        scope.launch {
            IpGeoLookup.lookup(ip, language)
                .onSuccess {
                    geo = it
                    geoError = null
                }
                .onFailure {
                    geo = null
                    geoError = it.message ?: lookupFailedText
                }
            geoBusy = false
        }
    }

    LabeledField(
        tr("IP / CIDR", "IP / CIDR"),
        input,
        {
            input = it
            geo = null
            geoError = null
        },
        "8.8.8.8/32 或 2001:db8::1/64",
    )
    InfoCard(
        tr(
            "地址解析完全离线。点击「查询归属地」时才会向白名单域名 ip-api.com 发送当前 IP（或查询本机公网 IP），不携带其它数据。",
            "Address parsing is offline. Only tapping Lookup sends the current IP (or queries your public IP) to the whitelisted ip-api.com domain, with no other data.",
        ),
    )
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        PrimaryButton(
            text = if (geoBusy) tr("查询中…", "Looking up…") else tr("查询归属地", "Lookup geo"),
            onClick = {
                val query = extractGeoQuery(input)
                if (query == null) {
                    geoError = invalidIpText
                } else {
                    runLookup(query)
                }
            },
            enabled = !geoBusy,
        )
        SecondaryButton(
            text = tr("本机公网 IP", "My public IP"),
            onClick = { runLookup(null) },
            enabled = !geoBusy,
        )
    }
    geoError?.let { ErrorCard(it) }
    geo?.let { info ->
        val flag = info.flagEmoji()
        ResultCard(
            title = tr("归属地信息", "Geolocation"),
            rows = buildList {
                add(tr("IP", "IP") to (info.queryIp ?: "—"))
                add(
                    tr("国家 / 地区", "Country / Region") to listOfNotNull(
                        flag,
                        info.country,
                        info.countryCode?.let { "($it)" },
                    ).joinToString(" ").ifEmpty { "—" },
                )
                info.region?.let { add(tr("省 / 州", "Region") to it) }
                info.city?.let { add(tr("城市", "City") to it) }
                info.orgIsp?.let { add(tr("运营商 / ISP", "ISP") to it) }
                info.asnNumber?.let { add("ASN" to "AS$it") }
                info.asnOrg?.let { add(tr("AS 组织", "AS org") to it) }
                info.timezone?.let { add(tr("时区", "Timezone") to it) }
                info.postalCode?.let { add(tr("邮编", "Postal code") to it) }
                if (info.latitude != null && info.longitude != null) {
                    add(tr("坐标", "Coordinates") to "${info.latitude}, ${info.longitude}")
                }
                val traits = buildList {
                    if (info.mobile) add(tr("移动网络", "mobile"))
                    if (info.proxy) add(tr("代理", "proxy"))
                    if (info.hosting) add(tr("数据中心/托管", "hosting"))
                }
                if (traits.isNotEmpty()) add(tr("网络特征", "Network traits") to traits.joinToString(" · "))
                info.reverse?.let { add(tr("反向 DNS", "Reverse DNS") to it) }
            },
        )
    }
    val info = v6?.getOrNull()
    if (info != null) {
        ResultCard(
            title = tr("IPv6 解析", "IPv6"),
            rows = buildList {
                add(tr("版本", "Version") to "IPv6")
                add(tr("标准形式", "Expanded") to info.normalized)
                add(tr("压缩形式", "Compressed") to info.compressed)
                add(tr("前缀", "Prefix") to "/${info.prefix}")
                add(tr("网络", "Network") to info.network)
                add(tr("最后地址", "Last address") to info.lastAddress)
                add(tr("地址总数", "Total") to info.totalAddresses)
                info.mappedIpv4?.let { add(tr("映射 IPv4", "Mapped IPv4") to it) }
                add(tr("范围", "Scope") to info.scope)
                add("PTR" to info.ptr)
            },
        )
    }
    val info4 = v4?.getOrNull()
    if (info4 != null) {
        ResultCard(
            title = tr("IPv4 解析", "IPv4"),
            rows = listOf(
                tr("版本", "Version") to "IPv4",
                tr("地址", "Address") to info4.address,
                tr("前缀", "Prefix") to "/${info4.prefix}",
                tr("网络", "Network") to info4.network,
                tr("掩码", "Netmask") to info4.netmask,
                tr("广播", "Broadcast") to info4.broadcast,
                tr("主机范围", "Host range") to "${info4.firstHost} – ${info4.lastHost}",
                tr("范围", "Scope") to info4.scope,
                tr("类别", "Class") to info4.ipClass,
                tr("整数", "Integer") to info4.intValue.toString(),
                "HEX" to info4.hex,
                tr("二进制", "Binary") to info4.binary,
                "PTR" to info4.ptr,
            ),
        )
    }
    (v6?.exceptionOrNull() ?: v4?.exceptionOrNull())?.let { ErrorCard(it.message ?: "IP 解析失败") }
}

@Composable
fun JsonCsvToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var delimiter by remember { mutableStateOf(0) }
    var header by remember { mutableStateOf(true) }
    var infer by remember { mutableStateOf(true) }
    var deepFlatten by remember { mutableStateOf(false) }
    val delimiters = listOf(',', ';', '\t', '|')
    val delimiterChar = delimiters[delimiter.coerceIn(0, delimiters.lastIndex)]
    val result = rememberComputation(80, input, direction, delimiter, header, infer, deepFlatten) {
        if (input.isBlank()) {
            Result.success("")
        } else {
            runCatching {
                if (direction == 0) {
                    JsonCsvEngine.jsonToCsv(input, delimiterChar, deepFlatten)
                } else {
                    JsonCsvEngine.csvToJson(input, delimiterChar, header, infer)
                }
            }
        }
    }
    ConfigCardSimple {
        ConfigLine(tr("方向", "Direction")) {
            OptionChips(listOf("JSON → CSV", "CSV → JSON"), direction, onSelect = { direction = it })
        }
        ConfigLine(tr("分隔符", "Delimiter")) {
            OptionChips(
                listOf(tr("逗号", "Comma"), tr("分号", "Semicolon"), tr("制表符", "Tab"), tr("竖线", "Pipe")),
                delimiter.coerceIn(0, 3),
                onSelect = { delimiter = it },
            )
        }
        if (direction == 0) {
            ConfigLine(tr("选项", "Options")) {
                ToggleLine(tr("深展平嵌套对象（点路径）", "Deep flatten nested objects"), deepFlatten) { deepFlatten = it }
            }
        } else {
            ConfigLine(tr("选项", "Options")) {
                Column {
                    ToggleLine(tr("首行为表头", "First row is header"), header) { header = it }
                    ToggleLine(tr("推断数字 / 布尔 / null", "Infer numbers / booleans / null"), infer) { infer = it }
                }
            }
        }
    }
    EditorPanel(
        title = if (direction == 0) "JSON" else "CSV",
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) {
            "[{\"id\":1,\"user\":{\"name\":\"Qraft\"}}]"
        } else {
            "id,name\n1,Qraft"
        },
    )
    Spacer(Modifier.height(12.dp))
    val output = result?.getOrNull().orEmpty()
    EditorPanel(
        title = if (direction == 0) "CSV" else "JSON",
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "转换失败") }
}

@Composable
fun TimestampToolScreen() {
    var input by remember { mutableStateOf((nowMillis() / 1000).toString()) }
    var unit by remember { mutableStateOf(0) }
    var zoneIndex by remember { mutableStateOf(0) }
    val zones = remember { TimestampEngine.zoneOptions() }
    val zone = zones[zoneIndex].second
    val units = listOf(EpochUnit.Auto, EpochUnit.Seconds, EpochUnit.Millis)
    val result = remember(input, unit, zoneIndex) {
        runCatching {
            val trimmed = input.trim()
            val number = trimmed.toLongOrNull()
            if (number != null) {
                TimestampEngine.fromNumber(number, units[unit], zone)
            } else {
                val instant = TimestampEngine.fromText(trimmed, zone)
                TimestampEngine.fromNumber(instant.toEpochMilliseconds(), EpochUnit.Millis, zone)
            }
        }
    }
    ConfigCardSimple {
        ConfigLine(tr("单位", "Unit")) {
            OptionChips(
                listOf(tr("自动", "Auto"), tr("秒", "Seconds"), tr("毫秒", "Millis")),
                unit,
                onSelect = { unit = it },
            )
        }
        ConfigLine(tr("时区", "Zone")) {
            OptionChips(zones.map { it.first }, zoneIndex, onSelect = { zoneIndex = it })
        }
    }
    LabeledField(
        label = tr("时间戳或日期", "Timestamp or date"),
        value = input,
        onValueChange = { input = it },
        placeholder = "1700000000 / 2024-01-01 12:00:00",
    )
    val info = result.getOrNull()
    if (info != null) {
        Spacer(Modifier.height(10.dp))
        ResultCard(
            title = tr("转换结果", "Converted"),
            rows = listOf(
                tr("ISO 8601", "ISO 8601") to info.iso,
                tr("可读", "Readable") to info.readable,
                tr("秒", "Seconds") to info.seconds.toString(),
                tr("毫秒", "Millis") to info.millis.toString(),
                tr("时区", "Zone") to zones[zoneIndex].first,
            ),
        )
    }
    result.exceptionOrNull()?.let { ErrorCard(it.message ?: "日期解析失败") }
}

@Composable
fun NumberBaseToolScreen() {
    var input by remember { mutableStateOf("255") }
    var from by remember { mutableStateOf(2) }
    var mode by remember { mutableStateOf(0) }
    val bases = listOf(2, 8, 10, 16, 36)
    val widths = listOf(0, 8, 16, 32, 64)
    val rows = rememberComputation(40, input, from, mode) {
        runCatching {
            bases.map { base ->
                val value = if (mode == 0) {
                    NumberBaseConverter.convert(input, from, base).getOrThrow()
                } else {
                    NumberBaseConverter.twosComplement(input, from, base, widths[mode]).getOrThrow()
                }
                "Base $base" to value
            }
        }
    }
    ConfigCardSimple {
        ConfigLine(tr("输入进制", "Input base")) {
            OptionChips(bases.map { "Base $it" }, bases.indexOf(from), onSelect = { from = bases[it] })
        }
        ConfigLine(tr("位宽", "Width")) {
            OptionChips(listOf(tr("自然", "Natural"), "8", "16", "32", "64"), mode, onSelect = { mode = it })
        }
    }
    LabeledField(tr("数值", "Value"), input, { input = it }, "255")
    rows?.getOrNull()?.let { resultRows ->
        Spacer(Modifier.height(10.dp))
        ResultCard(tr("转换结果", "Converted"), resultRows)
    }
    rows?.exceptionOrNull()?.let { ErrorCard(it.message ?: "进制转换失败") }
}

@Composable
fun JsonArrayTableToolScreen() {
    var input by remember { mutableStateOf("") }
    var delimiter by remember { mutableStateOf(0) }
    val char = if (delimiter == 0) '\t' else ','
    val result = rememberComputation(60, input, delimiter) {
        runCatching {
            val text = JsonCsvEngine.tableText(input, char)
            text
        }
    }
    ConfigCardSimple {
        ConfigLine(tr("导出格式", "Export format")) {
            OptionChips(listOf("TSV", "CSV"), delimiter, onSelect = { delimiter = it })
        }
    }
    EditorPanel(
        title = "JSON Array",
        value = input,
        onValueChange = { input = it },
        placeholder = "[{\"id\":1,\"name\":\"Qraft\"}]",
    )
    Spacer(Modifier.height(12.dp))
    val output = result?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("表格预览", "Table preview"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "生成表格失败") }
}

@Composable
fun ColorToolScreen() {
    var input by remember { mutableStateOf("#3D6AF2") }
    val result = remember(input) { if (input.isBlank()) null else ColorConverter.parse(input) }
    val color = result?.getOrNull()
    if (color != null) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(96.dp)
                .clip(Linear.PanelShape)
                .background(Color(color.r, color.g, color.b, (color.a * 255).toInt())),
        )
    }
    Spacer(Modifier.height(12.dp))
    LabeledField(tr("颜色", "Color"), input, { input = it }, "#3D6AF2 / rgb(61,106,242) / hsl(222 88% 59%)")
    val c = result?.getOrNull()
    if (c != null) {
        Spacer(Modifier.height(10.dp))
        val name = ColorConverter.nameOf(c)
        val rows = buildList {
            add("HEX" to ColorConverter.toHex(c))
            add("RGB" to ColorConverter.toRgb(c))
            add("HSL" to ColorConverter.toHsl(c))
            add("HSV" to ColorConverter.toHsv(c))
            add("CMYK" to ColorConverter.toCmyk(c))
            if (name != null) add(tr("CSS 名称", "CSS name") to name)
            fun contrastSummary(result: ContrastResult): String {
                val ratio = kotlin.math.round(result.ratio * 100) / 100.0
                val aa = if (result.aaNormal) "AA✓" else "AA✗"
                val aaa = if (result.aaaNormal) "AAA✓" else "AAA✗"
                return "$ratio:1 · $aa · $aaa"
            }
            add(tr("白底对比", "On white") to contrastSummary(ColorConverter.contrast(c, RgbColor(255, 255, 255))))
            add(tr("黑底对比", "On black") to contrastSummary(ColorConverter.contrast(c, RgbColor(0, 0, 0))))
        }
        ResultCard(title = tr("颜色转换", "Conversions"), rows = rows)
        Spacer(Modifier.height(10.dp))
        val scale = remember(c) { ColorConverter.shadeScale(c) }
        QraftCard(Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    tr("明暗色阶", "Shade scale"),
                    style = Linear.Meta,
                    color = Linear.Ink2,
                    modifier = Modifier.weight(1f),
                )
                CopyAction(scale.joinToString(", "))
            }
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                scale.forEach { hex ->
                    val swatch = ColorConverter.parse(hex).getOrNull()
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(
                            modifier = Modifier
                                .size(40.dp)
                                .clip(Linear.ChipShape)
                                .background(
                                    if (swatch != null) {
                                        Color(
                                            red = swatch.r / 255f,
                                            green = swatch.g / 255f,
                                            blue = swatch.b / 255f,
                                            alpha = 1f,
                                        )
                                    } else {
                                        Linear.Surface2
                                    },
                                ),
                        )
                        Text(
                            text = hex.removePrefix("#"),
                            style = Linear.Code,
                            color = Linear.Ink3,
                            modifier = Modifier.padding(top = 2.dp),
                        )
                    }
                }
            }
        }
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "颜色解析失败") }
}

@Composable
private fun ConfigCardSimple(content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    ToolConfig(content = content)
}
