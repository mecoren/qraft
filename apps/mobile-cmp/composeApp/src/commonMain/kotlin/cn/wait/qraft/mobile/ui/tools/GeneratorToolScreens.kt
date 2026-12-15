package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.engines.IdEngine
import cn.wait.qraft.mobile.core.engines.LoremEngine
import cn.wait.qraft.mobile.core.engines.OtpEngine
import cn.wait.qraft.mobile.core.engines.PasswordEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import cn.wait.qraft.mobile.core.engines.bytesToHex
import cn.wait.qraft.mobile.core.engines.crc32Hex
import cn.wait.qraft.mobile.core.engines.hmacHex
import cn.wait.qraft.mobile.core.engines.nowMillis
import cn.wait.qraft.mobile.ui.components.OptionChips
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun HashToolScreen() {
    var input by remember { mutableStateOf("") }
    var uppercase by remember { mutableStateOf(false) }
    val rows = remember(input, uppercase) {
        runCatching {
            val data = input.encodeToByteArray()
            val algorithms = listOf("MD5", "SHA-1", "SHA-256", "SHA-384", "SHA-512")
            algorithms.map { algorithm ->
                val hex = bytesToHex(PlatformCrypto.digest(algorithm, data))
                algorithm to if (uppercase) hex.uppercase() else hex
            } + ("CRC32" to crc32Hex(input))
        }
    }
    ToolConfig {
        ConfigLine(tr("输出", "Output")) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("大写", "Uppercase"), fontSize = 12.sp)
                Switch(checked = uppercase, onCheckedChange = { uppercase = it })
            }
        }
    }
    LabeledField(
        label = tr("输入文本", "Input text"),
        value = input,
        onValueChange = { input = it },
        placeholder = tr("输入要计算哈希的文本", "Text to hash"),
    )
    Spacer(Modifier.height(10.dp))
    rows.getOrNull()?.let { ResultCard(tr("哈希结果", "Digests"), it) }
    rows.exceptionOrNull()?.let { ErrorCard(it.message ?: "哈希计算失败") }
}

@Composable
fun HmacToolScreen() {
    var input by remember { mutableStateOf("") }
    var key by remember { mutableStateOf("") }
    var algorithm by remember { mutableStateOf(2) }
    val algorithms = listOf("HmacSHA1", "HmacSHA224", "HmacSHA256", "HmacSHA384", "HmacSHA512")
    val labels = listOf("SHA-1", "SHA-224", "SHA-256", "SHA-384", "SHA-512")
    val output = remember(input, key, algorithm) {
        if (input.isEmpty() || key.isEmpty()) null else runCatching { hmacHex(algorithms[algorithm], key, input) }
    }
    ToolConfig {
        ConfigLine(tr("算法", "Algorithm")) {
            OptionChips(labels, algorithm, onSelect = { algorithm = it })
        }
    }
    LabeledField(tr("密钥", "Secret key"), key, { key = it }, "secret")
    LabeledField(tr("消息", "Message"), input, { input = it }, tr("要签名的文本", "Message to sign"))
    Spacer(Modifier.height(10.dp))
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = "HMAC",
        value = text,
        onValueChange = {},
        readOnly = true,
        minLines = 3,
        maxLines = 5,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorCard(it.message ?: "HMAC 计算失败") }
}

@Composable
fun LoremToolScreen() {
    var paragraphs by remember { mutableStateOf(2) }
    var sentences by remember { mutableStateOf(3) }
    var startWithLorem by remember { mutableStateOf(true) }
    var output by remember { mutableStateOf(LoremEngine.generate(2, 3, true)) }
    ToolConfig {
        ConfigLine(tr("段落", "Paragraphs")) {
            OptionChips(listOf("1", "2", "3", "5"), paragraphs, onSelect = { paragraphs = it })
        }
        ConfigLine(tr("每段句子", "Sentences")) {
            OptionChips(listOf("2", "3", "4", "6"), sentences, onSelect = { sentences = it })
        }
        ConfigLine(tr("选项", "Options")) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(tr("以 Lorem 开头", "Start with Lorem"), fontSize = 12.sp)
                Switch(checked = startWithLorem, onCheckedChange = { startWithLorem = it })
            }
        }
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
        PrimaryButton(tr("生成", "Generate"), {
            val p = listOf(1, 2, 3, 5)[paragraphs]
            val s = listOf(2, 3, 4, 6)[sentences]
            output = LoremEngine.generate(p, s, startWithLorem)
        })
    }
    Spacer(Modifier.height(12.dp))
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        minLines = 8,
        maxLines = 14,
        actions = { CopyAction(output) },
    )
}

@Composable
fun PasswordToolScreen() {
    var length by remember { mutableStateOf(2) }
    var lower by remember { mutableStateOf(true) }
    var upper by remember { mutableStateOf(true) }
    var digits by remember { mutableStateOf(true) }
    var symbols by remember { mutableStateOf(true) }
    var avoidAmbiguous by remember { mutableStateOf(false) }
    var output by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    val lengths = listOf(12, 16, 20, 24, 32)
    val generate: () -> Unit = {
        runCatching {
            PasswordEngine.generate(lengths[length], lower, upper, digits, symbols, avoidAmbiguous)
        }.onSuccess {
            output = it
            error = null
        }.onFailure {
            error = it.message ?: "生成失败"
        }
    }
    LaunchedEffect(Unit) { generate() }
    ToolConfig {
        ConfigLine(tr("长度", "Length")) {
            OptionChips(lengths.map { it.toString() }, length, onSelect = { length = it })
        }
        ConfigLine(tr("字符集", "Characters")) {
            Column {
                ToggleRow(tr("小写字母 a-z", "Lowercase a-z"), lower) { lower = it }
                ToggleRow(tr("大写字母 A-Z", "Uppercase A-Z"), upper) { upper = it }
                ToggleRow(tr("数字 0-9", "Digits 0-9"), digits) { digits = it }
                ToggleRow(tr("符号 !@#", "Symbols !@#"), symbols) { symbols = it }
                ToggleRow(tr("排除易混淆字符", "Avoid ambiguous"), avoidAmbiguous) { avoidAmbiguous = it }
            }
        }
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        PrimaryButton(tr("重新生成", "Regenerate"), generate)
        cn.wait.qraft.mobile.ui.components.SmallPill(
            PasswordEngine.strength(lengths[length], (26 + 26 + 10 + 24).coerceAtLeast(1)),
            MiuixTheme.colorScheme.primary,
        )
    }
    Spacer(Modifier.height(12.dp))
    EditorPanel(
        title = tr("密码", "Password"),
        value = output,
        onValueChange = {},
        readOnly = true,
        minLines = 2,
        maxLines = 3,
        monospace = true,
        actions = { CopyAction(output) },
    )
    error?.let { ErrorCard(it) }
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(label, fontSize = 12.sp)
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

@Composable
fun UuidToolScreen() {
    var version by remember { mutableStateOf(1) }
    var count by remember { mutableStateOf(1) }
    var output by remember { mutableStateOf("") }
    val versions = listOf("v1", "v4", "v7")
    val generate: () -> Unit = {
        output = buildString {
            repeat(listOf(1, 5, 10, 20)[count]) {
                append(
                    when (version) {
                        0 -> IdEngine.uuidV1()
                        2 -> IdEngine.uuidV7()
                        else -> IdEngine.uuidV4()
                    },
                )
                append('\n')
            }
        }.trimEnd()
    }
    LaunchedEffect(version, count) { generate() }
    ToolConfig {
        ConfigLine(tr("版本", "Version")) {
            OptionChips(versions, version, onSelect = { version = it })
        }
        ConfigLine(tr("数量", "Count")) {
            OptionChips(listOf("1", "5", "10", "20"), count, onSelect = { count = it })
        }
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
        PrimaryButton(tr("生成", "Generate"), generate)
    }
    Spacer(Modifier.height(12.dp))
    EditorPanel(
        title = "UUID",
        value = output,
        onValueChange = {},
        readOnly = true,
        minLines = 6,
        maxLines = 12,
        actions = { CopyAction(output) },
    )
}

@Composable
fun UlidToolScreen() {
    var count by remember { mutableStateOf(1) }
    var output by remember { mutableStateOf(IdEngine.ulid()) }
    val generate: () -> Unit = {
        output = List(listOf(1, 5, 10, 20)[count]) { IdEngine.ulid() }.joinToString("\n")
    }
    ToolConfig {
        ConfigLine(tr("数量", "Count")) {
            OptionChips(listOf("1", "5", "10", "20"), count, onSelect = { count = it })
        }
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
        PrimaryButton(tr("生成", "Generate"), generate)
    }
    Spacer(Modifier.height(12.dp))
    EditorPanel(
        title = "ULID",
        value = output,
        onValueChange = {},
        readOnly = true,
        minLines = 5,
        maxLines = 10,
        actions = { CopyAction(output) },
    )
}

@Composable
fun NanoIdToolScreen() {
    var length by remember { mutableStateOf(1) }
    var alphabet by remember { mutableStateOf("_-0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ") }
    var output by remember { mutableStateOf(IdEngine.nanoId()) }
    var error by remember { mutableStateOf<String?>(null) }
    val generate: () -> Unit = {
        runCatching { IdEngine.nanoId(listOf(10, 16, 21, 32)[length], alphabet) }
            .onSuccess { output = it; error = null }
            .onFailure { error = it.message }
    }
    ToolConfig {
        ConfigLine(tr("长度", "Length")) {
            OptionChips(listOf("10", "16", "21", "32"), length, onSelect = { length = it })
        }
    }
    LabeledField(tr("字母表", "Alphabet"), alphabet, { alphabet = it }, "a-zA-Z0-9_-")
    Spacer(Modifier.height(10.dp))
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
        PrimaryButton(tr("生成", "Generate"), generate)
    }
    Spacer(Modifier.height(12.dp))
    EditorPanel(
        title = "NanoID",
        value = output,
        onValueChange = {},
        readOnly = true,
        minLines = 3,
        maxLines = 5,
        actions = { CopyAction(output) },
    )
    error?.let { ErrorCard(it) }
}

@Composable
fun OtpToolScreen() {
    var secret by remember { mutableStateOf("") }
    var mode by remember { mutableStateOf(0) }
    var period by remember { mutableStateOf(1) }
    var counter by remember { mutableStateOf("0") }
    var digits by remember { mutableStateOf(0) }
    var now by remember { mutableStateOf(nowMillis() / 1000) }
    var verifyInput by remember { mutableStateOf("") }
    LaunchedEffect(mode, period) {
        while (true) {
            now = nowMillis() / 1000
            delay(1000)
        }
    }
    val result = remember(secret, mode, period, counter, digits, now) {
        if (secret.isBlank()) null else runCatching {
            val seconds = listOf(30, 60)[period]
            val code = if (mode == 0) {
                OtpEngine.totp(secret, now, seconds, listOf(6, 8)[digits])
            } else {
                OtpEngine.hotp(secret, counter.toLongOrNull() ?: 0, listOf(6, 8)[digits])
            }
            code
        }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(listOf("TOTP", "HOTP"), mode, onSelect = { mode = it })
        }
        if (mode == 0) {
            ConfigLine(tr("周期", "Period")) {
                OptionChips(listOf("30s", "60s"), period, onSelect = { period = it })
            }
        } else {
            LabeledField(tr("计数器", "Counter"), counter, { counter = it }, "0")
        }
        ConfigLine(tr("位数", "Digits")) {
            OptionChips(listOf("6", "8"), digits, onSelect = { digits = it })
        }
    }
    LabeledField(tr("Base32 密钥", "Base32 secret"), secret, { secret = it }, "JBSWY3DPEHPK3PXP")
    val code = result?.getOrNull()
    if (code != null) {
        Spacer(Modifier.height(12.dp))
        QraftCardLargeCode(code, if (mode == 0) OtpEngine.remainingSeconds(now, listOf(30, 60)[period]) else null)
        if (mode == 0) {
            Spacer(Modifier.height(10.dp))
            ResultCard(
                title = tr("校验", "Verify"),
                rows = listOf(
                    tr("输入验证码", "Enter code") to verifyInput,
                    tr("结果", "Result") to when {
                        verifyInput.isBlank() -> "—"
                        verifyInput == code -> "✓ " + tr("匹配", "Match")
                        else -> "✗ " + tr("不匹配", "No match")
                    },
                ),
                copyAll = false,
            )
            LabeledField(tr("验证码", "Code"), verifyInput, { verifyInput = it }, "123456")
        }
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "OTP 生成失败") }
}

@Composable
private fun QraftCardLargeCode(code: String, remaining: Int?) {
    cn.wait.qraft.mobile.ui.components.QraftCard(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(
                    text = code.chunked(3).joinToString(" "),
                    fontSize = 32.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    letterSpacing = 2.sp,
                )
                if (remaining != null) {
                    Text(
                        tr("剩余 $remaining 秒", "$remaining seconds left"),
                        fontSize = 11.sp,
                        color = MiuixTheme.colorScheme.onBackgroundVariant,
                    )
                }
            }
            CopyAction(code)
        }
    }
}
