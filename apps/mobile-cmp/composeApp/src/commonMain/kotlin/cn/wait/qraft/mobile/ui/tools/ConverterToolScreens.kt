package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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
import cn.wait.qraft.mobile.core.engines.EpochUnit
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.core.engines.CronParser
import cn.wait.qraft.mobile.core.engines.Ipv4Calculator
import cn.wait.qraft.mobile.core.engines.Ipv6Calculator
import cn.wait.qraft.mobile.core.engines.JsonCsvEngine
import cn.wait.qraft.mobile.core.engines.NumberBaseConverter
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.nowMillis
import kotlinx.datetime.Instant
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import cn.wait.qraft.mobile.ui.components.Switch
import cn.wait.qraft.mobile.ui.components.rememberComputation
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun CronToolScreen() {
    var input by remember { mutableStateOf("*/5 * * * *") }
    var count by remember { mutableStateOf(5) }
    val now = remember { Instant.fromEpochMilliseconds(nowMillis()).toLocalDateTime(TimeZone.currentSystemDefault()) }
    val result = rememberComputation(90, input, count) { CronParser.parse(input, now, count) }
    ConfigCardSimple {
        LabeledField(tr("Cron 表达式", "Cron expression"), input, { input = it }, "*/5 * * * *")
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
    }
    val cron = result?.getOrNull()
    if (cron != null) {
        ResultCard(tr("解析结果", "Parsed"), listOf(tr("说明", "Description") to cron.description))
        Spacer(Modifier.height(10.dp))
        ResultCard(
            title = tr("下次执行", "Next runs"),
            rows = cron.nextRuns.mapIndexed { index, run -> "${index + 1}" to run },
            copyAll = true,
        )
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
    val isV6 = input.contains(':')
    val v6 = remember(input) { if (input.isBlank() || !isV6) null else Ipv6Calculator.calculate(input) }
    val v4 = remember(input) { if (input.isBlank() || isV6) null else Ipv4Calculator.calculate(input) }
    LabeledField(tr("IP / CIDR", "IP / CIDR"), input, { input = it }, "8.8.8.8/32 或 2001:db8::1/64")
    InfoCard(tr("IP 解析完全离线，不申请网络权限；归属地查询不在当前版本范围。", "IP parsing is fully offline with no network permission; geolocation lookup is out of scope for this release."))
    val info = v6?.getOrNull()
    if (info != null) {
        ResultCard(
            title = tr("IPv6 解析", "IPv6"),
            rows = listOf(
                tr("版本", "Version") to "IPv6",
                tr("标准形式", "Expanded") to info.normalized,
                tr("压缩形式", "Compressed") to info.compressed,
                tr("前缀", "Prefix") to "/${info.prefix}",
                tr("网络", "Network") to info.network,
                tr("最后地址", "Last address") to info.lastAddress,
                tr("地址总数", "Total") to info.totalAddresses,
            ),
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
    val delimiters = listOf(',', ';', '\t', '|')
    val delimiterChar = delimiters[delimiter.coerceIn(0, delimiters.lastIndex)]
    val result = remember(input, direction, delimiter) {
        runCatching {
            if (direction == 0) JsonCsvEngine.jsonToCsv(input, delimiterChar)
            else JsonCsvEngine.csvToJson(input, delimiterChar)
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
    }
    EditorPanel(
        title = if (direction == 0) "JSON" else "CSV",
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) "[{\"id\":1,\"name\":\"Qraft\"}]" else "id,name\n1,Qraft",
    )
    Spacer(Modifier.height(12.dp))
    val output = result.getOrNull().orEmpty()
    EditorPanel(
        title = if (direction == 0) "CSV" else "JSON",
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result.exceptionOrNull()?.let { ErrorCard(it.message ?: "转换失败") }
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
    val bases = listOf(2, 8, 10, 16, 36)
    val rows = remember(input, from) {
        runCatching {
            bases.map { base ->
                val value = NumberBaseConverter.convert(input, from, base).getOrThrow()
                "Base $base" to value
            }
        }
    }
    ConfigCardSimple {
        ConfigLine(tr("输入进制", "Input base")) {
            OptionChips(bases.map { "Base $it" }, bases.indexOf(from), onSelect = { from = bases[it] })
        }
    }
    LabeledField(tr("数值", "Value"), input, { input = it }, "255")
    rows.getOrNull()?.let { resultRows ->
        Spacer(Modifier.height(10.dp))
        ResultCard(tr("转换结果", "Converted"), resultRows)
    }
    rows.exceptionOrNull()?.let { ErrorCard(it.message ?: "进制转换失败") }
}

@Composable
fun JsonArrayTableToolScreen() {
    var input by remember { mutableStateOf("") }
    var delimiter by remember { mutableStateOf(0) }
    val char = if (delimiter == 0) '\t' else ','
    val result = remember(input, delimiter) {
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
    val output = result.getOrNull().orEmpty()
    EditorPanel(
        title = tr("表格预览", "Table preview"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    result.exceptionOrNull()?.let { ErrorCard(it.message ?: "生成表格失败") }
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
        ResultCard(
            title = tr("颜色转换", "Conversions"),
            rows = listOf(
                "HEX" to ColorConverter.toHex(c),
                "RGB" to ColorConverter.toRgb(c),
                "HSL" to ColorConverter.toHsl(c),
                "HSV" to ColorConverter.toHsv(c),
                "CMYK" to ColorConverter.toCmyk(c),
            ),
        )
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "颜色解析失败") }
}

@Composable
private fun ConfigCardSimple(content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    ToolConfig(content = content)
}
