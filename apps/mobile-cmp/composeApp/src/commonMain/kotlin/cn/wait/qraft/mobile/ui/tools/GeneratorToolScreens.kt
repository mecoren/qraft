package cn.wait.qraft.mobile.ui.tools

import cn.wait.qraft.mobile.ui.theme.Linear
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
import cn.wait.qraft.mobile.core.engines.OtpAuthUri
import cn.wait.qraft.mobile.core.engines.OtpEngine
import cn.wait.qraft.mobile.core.engines.PasswordEngine
import cn.wait.qraft.mobile.core.engines.hashRows
import cn.wait.qraft.mobile.core.engines.hmacFormatted
import cn.wait.qraft.mobile.core.engines.nowMillis
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.rememberComputation
import kotlinx.coroutines.delay
import cn.wait.qraft.mobile.ui.components.Switch
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun HashToolScreen() {
    var input by remember { mutableStateOf("") }
    var uppercase by remember { mutableStateOf(false) }
    var pickedFile by remember { mutableStateOf<PickedFileData?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val readFailedText = tr("读取失败", "Read failed")
    val openFile = rememberFilePicker(
        maxBytes = 32L * 1024 * 1024,
        onError = { message = it.message ?: readFailedText },
    ) { file ->
        if (file != null) {
            pickedFile = file
            message = null
        }
    }
    val rows = rememberComputation(90, input, uppercase, pickedFile) {
        runCatching {
            val data = pickedFile?.bytes ?: input.encodeToByteArray()
            hashRows(data, uppercase)
        }
    }
    ToolConfig {
        ConfigLine(tr("输出", "Output")) {
            ToggleLine(tr("大写", "Uppercase"), uppercase) { uppercase = it }
        }
    }
    ToolActionRow {
        ActionChip(text = tr("选择文件", "Choose file"), onClick = { openFile() })
        if (pickedFile != null) {
            ActionChip(text = tr("移除文件", "Remove file"), onClick = { pickedFile = null })
        }
    }
    message?.let {
        Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(bottom = 8.dp))
    }
    val file = pickedFile
    if (file != null) {
        QraftCard(Modifier.fillMaxWidth()) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(file.name, style = Linear.BodyMedium, color = Linear.Ink, maxLines = 1)
                Text(
                    tr("${formatByteSize(file.bytes.size)} · 文件哈希", "${formatByteSize(file.bytes.size)} · file digest"),
                    style = Linear.Caption,
                    color = Linear.Ink3,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
    } else {
        LabeledField(
            label = tr("输入文本", "Input text"),
            value = input,
            onValueChange = { input = it },
            placeholder = tr("输入要计算哈希的文本", "Text to hash"),
        )
        Spacer(Modifier.height(10.dp))
    }
    val title = if (file != null) tr("文件哈希结果", "File digests") else tr("哈希结果", "Digests")
    rows?.getOrNull()?.let { ResultCard(title, it) }
    rows?.exceptionOrNull()?.let { ErrorCard(it.message ?: "哈希计算失败") }
}

@Composable
fun HmacToolScreen() {
    var input by remember { mutableStateOf("") }
    var key by remember { mutableStateOf("") }
    var algorithm by remember { mutableStateOf(2) }
    var format by remember { mutableStateOf(0) }
    var uppercase by remember { mutableStateOf(false) }
    val algorithms = listOf("HmacSHA1", "HmacSHA224", "HmacSHA256", "HmacSHA384", "HmacSHA512")
    val labels = listOf("SHA-1", "SHA-224", "SHA-256", "SHA-384", "SHA-512")
    val output = rememberComputation(50, input, key, algorithm, format, uppercase) {
        if (input.isEmpty() || key.isEmpty()) null else runCatching {
            hmacFormatted(algorithms[algorithm], key, input, format, uppercase)
        }
    }
    ToolConfig {
        ConfigLine(tr("算法", "Algorithm")) {
            OptionChips(labels, algorithm, onSelect = { algorithm = it })
        }
        ConfigLine(tr("输出", "Output")) {
            Column {
                OptionChips(listOf("Hex", "Base64", "Base64URL"), format, onSelect = { format = it })
                if (format == 0) {
                    ToggleLine(tr("大写", "Uppercase"), uppercase) { uppercase = it }
                }
            }
        }
    }
    LabeledField(tr("密钥", "Secret key"), key, { key = it }, "secret", secret = true)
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
            ToggleLine(tr("以 Lorem 开头", "Start with Lorem"), startWithLorem) { startWithLorem = it }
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
            output = ""
            error = it.message ?: "生成失败"
        }
    }
    LaunchedEffect(length, lower, upper, digits, symbols, avoidAmbiguous) { generate() }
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
        val rawStrength = PasswordEngine.strength(
            lengths[length],
            PasswordEngine.poolSize(lower, upper, digits, symbols, avoidAmbiguous),
        )
        val strength = if (cn.wait.qraft.mobile.core.LocalStrings.current.language == cn.wait.qraft.mobile.core.AppLanguage.En) {
            rawStrength.substringAfter("/ ")
        } else {
            rawStrength.substringBefore(" /")
        }
        cn.wait.qraft.mobile.ui.components.SmallPill(strength, Linear.AccentInk)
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
    ToggleLine(label = label, checked = checked, onChange = onChange)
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
    LaunchedEffect(count) { generate() }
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
    var output by remember { mutableStateOf(IdEngine.nanoId(16, alphabet)) }
    var error by remember { mutableStateOf<String?>(null) }
    val generate: () -> Unit = {
        runCatching { IdEngine.nanoId(listOf(10, 16, 21, 32)[length], alphabet) }
            .onSuccess { output = it; error = null }
            .onFailure { output = ""; error = it.message ?: "生成失败" }
    }
    LaunchedEffect(length, alphabet) { generate() }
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
    var period by remember { mutableStateOf(0) }
    var counter by remember { mutableStateOf("0") }
    var digits by remember { mutableStateOf(0) }
    var algorithm by remember { mutableStateOf(0) }
    var now by remember { mutableStateOf(nowMillis() / 1000) }
    var verifyInput by remember { mutableStateOf("") }
    LaunchedEffect(Unit) {
        while (true) {
            now = nowMillis() / 1000
            delay(1000)
        }
    }
    val isUri = secret.trim().startsWith("otpauth://")
    val uriResult = remember(secret) { if (isUri) runCatching { OtpAuthUri.parse(secret) } else null }
    val uri = uriResult?.getOrNull()
    val effectiveMode = uri?.type ?: if (mode == 0) "totp" else "hotp"
    val effectivePeriod = uri?.period ?: listOf(30, 60)[period]
    val effectiveDigits = uri?.digits ?: listOf(6, 7, 8)[digits]
    val effectiveCounter = uri?.counter ?: counter.trim().toLongOrNull()
    val algorithmNames = listOf("SHA1", "SHA256", "SHA512")
    val effectiveAlgorithm = uri?.let { runCatching { OtpEngine.normalizeAlgorithm(it.algorithm) }.getOrNull() }
        ?: algorithmNames[algorithm]
    val result = remember(secret, mode, period, counter, digits, algorithm, now) {
        if (secret.isBlank()) null else runCatching {
            val parsed = if (isUri) uriResult!!.getOrThrow() else null
            val secretText = parsed?.secret ?: secret
            if (effectiveMode == "totp") {
                OtpEngine.totp(secretText, now, effectivePeriod, effectiveDigits, effectiveAlgorithm)
            } else {
                val ctr = parsed?.counter ?: counter.trim().toLongOrNull()
                    ?: error("HOTP 计数器需为非负整数")
                OtpEngine.hotp(secretText, ctr, effectiveDigits, effectiveAlgorithm)
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("模式", "Mode")) {
            OptionChips(listOf("TOTP", "HOTP"), if (effectiveMode == "hotp") 1 else 0, onSelect = { mode = it })
        }
        if (effectiveMode == "totp") {
            ConfigLine(tr("周期", "Period")) {
                OptionChips(listOf("30s", "60s"), if (effectivePeriod == 30) 0 else 1, onSelect = { period = it })
            }
        } else {
            LabeledField(tr("计数器", "Counter"), counter, { counter = it }, "0")
        }
        ConfigLine(tr("位数", "Digits")) {
            OptionChips(
                listOf("6", "7", "8"),
                effectiveDigits - 6,
                onSelect = { digits = it },
            )
        }
        ConfigLine(tr("算法", "Algorithm")) {
            OptionChips(
                listOf("SHA-1", "SHA-256", "SHA-512"),
                algorithmNames.indexOf(effectiveAlgorithm).coerceAtLeast(0),
                onSelect = { algorithm = it },
            )
        }
    }
    LabeledField(tr("Base32 密钥或 otpauth:// URI", "Base32 secret or otpauth:// URI"), secret, { secret = it }, "JBSWY3DPEHPK3PXP", secret = true)
    val code = result?.getOrNull()
    if (code != null) {
        Spacer(Modifier.height(12.dp))
        QraftCardLargeCode(code, if (effectiveMode == "totp") OtpEngine.remainingSeconds(now, effectivePeriod) else null)
        Spacer(Modifier.height(10.dp))
        val matched = OtpEngine.verify(verifyInput.trim(), code)
        ResultCard(
            title = tr("校验", "Verify"),
            rows = listOf(
                tr("输入验证码", "Enter code") to verifyInput,
                tr("结果", "Result") to when {
                    verifyInput.isBlank() -> "—"
                    matched -> "✓ " + tr("匹配", "Match")
                    else -> "✗ " + tr("不匹配", "No match")
                },
            ),
            copyAll = false,
        )
        LabeledField(tr("验证码", "Code"), verifyInput, { verifyInput = it }, "123456")
    }
    result?.exceptionOrNull()?.let { ErrorCard(it.message ?: "OTP 生成失败") }
}

@Composable
private fun QraftCardLargeCode(code: String, remaining: Int?) {
    cn.wait.qraft.mobile.ui.components.QraftCard(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(
                    text = code.chunked(if (code.length > 6) 4 else 3).joinToString(" "),
                    style = Linear.Stat,
                    color = Linear.Ink,
                )
                if (remaining != null) {
                    Text(
                        tr("剩余 $remaining 秒", "$remaining seconds left"),
                        fontSize = 12.sp,
                        color = Linear.Ink2,
                    )
                }
            }
            CopyAction(code)
        }
    }
}
