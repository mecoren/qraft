package cn.wait.qraft.mobile.ui.tools

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import cn.wait.qraft.mobile.core.engines.AesEngine
import cn.wait.qraft.mobile.core.engines.BasicAuthEngine
import cn.wait.qraft.mobile.core.engines.Base64Codec
import cn.wait.qraft.mobile.core.engines.GzipCodec
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import cn.wait.qraft.mobile.core.engines.TimestampEngine
import cn.wait.qraft.mobile.core.engines.bytesToHex
import cn.wait.qraft.mobile.core.engines.nowMillis
import cn.wait.qraft.mobile.ui.components.OptionChips
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.Switch
import cn.wait.qraft.mobile.ui.components.rememberComputation
import cn.wait.qraft.mobile.ui.theme.Linear
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun Base64ToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var urlSafe by remember { mutableStateOf(false) }
    var padding by remember { mutableStateOf(true) }
    var textOutput by remember { mutableStateOf(true) }
    var pickedFile by remember { mutableStateOf<PickedFileData?>(null) }
    var pickedDecodeFile by remember { mutableStateOf<PickedFileData?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val readFailedText = tr("读取失败", "Read failed")
    val savedText = tr("已保存解码文件", "Decoded file saved")
    val cancelledText = tr("已取消保存", "Save cancelled")
    val openFile = rememberFilePicker(
        maxBytes = 8L * 1024 * 1024,
        onError = { message = it.message ?: readFailedText },
    ) { file ->
        if (file != null) {
            pickedFile = file
            message = null
        }
    }
    val openDecodeFile = rememberFilePicker(
        maxBytes = 12L * 1024 * 1024,
        onError = { message = it.message ?: readFailedText },
    ) { file ->
        if (file != null) {
            pickedDecodeFile = file
            message = null
        }
    }
    val saver = rememberTextSaver { ok ->
        message = if (ok) savedText else cancelledText
    }
    val computed = rememberComputation(
        40,
        input,
        direction,
        urlSafe,
        padding,
        textOutput,
        pickedFile,
        pickedDecodeFile,
    ) {
        var decoded: ByteArray? = null
        val output = runCatching {
            if (direction == 0) {
                val data = pickedFile?.bytes ?: input.encodeToByteArray()
                Base64Codec.encode(data, urlSafe, padding)
            } else {
                val source = pickedDecodeFile?.bytes?.decodeToString(throwOnInvalidSequence = false) ?: input
                val bytes = Base64Codec.decode(source, urlSafe)
                decoded = bytes
                if (textOutput) bytes.decodeToString(throwOnInvalidSequence = false) else bytesToHex(bytes, " ")
            }
        }
        Base64Computation(input, direction, urlSafe, pickedFile, pickedDecodeFile, output, decoded)
    }
    val result = computed?.result
    val decodedBytes = computed
        ?.takeIf {
            it.input == input && it.direction == direction && it.urlSafe == urlSafe &&
                it.encodeFile === pickedFile && it.decodeFile === pickedDecodeFile
        }
        ?.decodedBytes
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(
                listOf(tr("编码", "Encode"), tr("解码", "Decode")),
                direction,
            ) { direction = it }
        }
        if (direction == 0) {
            ConfigLine(tr("选项", "Options")) {
                Column {
                    ToggleLine(tr("URL 安全", "URL-safe"), urlSafe) { urlSafe = it }
                    ToggleLine(tr("补齐 =", "Padding"), padding) { padding = it }
                }
            }
        } else {
            ConfigLine(tr("输出", "Output")) {
                ToggleLine(tr("文本输出（关闭则 Hex）", "Text output (off = Hex)"), textOutput) { textOutput = it }
            }
        }
    }
    ToolActionRow {
        if (direction == 0) {
            ActionChip(text = tr("从文件编码", "Encode file"), onClick = { openFile() })
            if (pickedFile != null) {
                ActionChip(text = tr("移除文件", "Remove file"), onClick = { pickedFile = null })
            }
        } else {
            ActionChip(text = tr("从文件解码", "Decode file"), onClick = { openDecodeFile() })
            if (pickedDecodeFile != null) {
                ActionChip(text = tr("移除文件", "Remove file"), onClick = { pickedDecodeFile = null })
            }
            val bytes = decodedBytes
            if (bytes != null && bytes.isNotEmpty()) {
                ActionChip(
                    text = tr("保存为文件", "Save as file"),
                    onClick = { saver.saveBytes("decoded.bin", "application/octet-stream", bytes) },
                )
            }
        }
    }
    message?.let {
        Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(bottom = 8.dp))
    }
    val activeFile = if (direction == 0) pickedFile else pickedDecodeFile
    if (activeFile != null) {
        QraftCard(Modifier.fillMaxWidth()) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(activeFile.name, style = Linear.BodyMedium, color = Linear.Ink, maxLines = 1)
                Text(
                    tr(
                        "${formatByteSize(activeFile.bytes.size)} · 文件内容${if (direction == 0) "编码" else "解码"}",
                        "${formatByteSize(activeFile.bytes.size)} · file ${if (direction == 0) "encoding" else "decoding"}",
                    ),
                    style = Linear.Caption,
                    color = Linear.Ink3,
                )
            }
        }
    } else {
        EditorPanel(
            title = if (direction == 0) tr("原文", "Plain text") else tr("Base64", "Base64"),
            value = input,
            onValueChange = { input = it },
            placeholder = if (direction == 0) tr("输入要编码的文本", "Text to encode") else tr("粘贴 Base64", "Paste Base64"),
            actions = {
                if (input.isNotEmpty()) ClearAction { input = "" }
            },
        )
    }
    Spacer12()
    val output = result?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        placeholder = tr("结果会实时出现在这里", "The result appears here"),
        actions = { CopyAction(output) },
    )
    result?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "解码失败") }
}

@Composable
fun GzipToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var file by remember { mutableStateOf<PickedFileData?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val readFailedText = tr("读取失败", "Read failed")
    val savedText = tr("已保存文件", "File saved")
    val cancelledText = tr("已取消保存", "Save cancelled")
    val openFile = rememberFilePicker(
        maxBytes = 16L * 1024 * 1024,
        onError = { message = it.message ?: readFailedText },
    ) { picked ->
        if (picked != null) {
            file = picked
            message = null
        }
    }
    val saver = rememberTextSaver { ok ->
        message = if (ok) savedText else cancelledText
    }
    val result = rememberComputation(40, input, direction) {
        runCatching {
            if (direction == 0) {
                Base64Codec.encode(GzipCodec.compress(input.encodeToByteArray()))
            } else {
                GzipCodec.decompressAuto(input.encodeToByteArray()).decodeToString()
            }
        }
    }
    val fileOutcome = rememberComputation<GzipFileOutcome?>(60, direction, file) {
        val picked = file ?: return@rememberComputation null
        runCatching {
            if (direction == 0) GzipCodec.compress(picked.bytes) else GzipCodec.decompressAuto(picked.bytes)
        }.fold(
            onSuccess = { GzipFileOutcome(direction, picked, it, null) },
            onFailure = { GzipFileOutcome(direction, picked, null, it.message ?: "处理失败") },
        )
    }
    val activeOutcome = fileOutcome?.takeIf { it.direction == direction && it.file === file && file != null }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("压缩", "Compress"), tr("解压", "Decompress")), direction) { direction = it }
        }
    }
    ToolActionRow {
        if (file == null) {
            ActionChip(
                text = if (direction == 0) tr("选择文件压缩", "Compress file") else tr("读取 .gz 文件", "Read .gz file"),
                onClick = { openFile() },
            )
        } else {
            ActionChip(text = tr("移除文件", "Remove file"), onClick = { file = null })
            val bytes = activeOutcome?.bytes
            if (bytes != null) {
                val name = if (direction == 0) {
                    if (file!!.name.endsWith(".gz", ignoreCase = true)) file!!.name else "${file!!.name}.gz"
                } else {
                    GzipCodec.suggestedDecompressedName(file!!.name)
                }
                val mime = if (direction == 0) "application/gzip" else "application/octet-stream"
                ActionChip(
                    text = if (direction == 0) tr("保存 .gz", "Save .gz") else tr("保存解压文件", "Save decoded file"),
                    onClick = { saver.saveBytes(name, mime, bytes) },
                )
            }
        }
    }
    message?.let {
        Text(it, style = Linear.Caption, color = Linear.AccentInk, modifier = Modifier.padding(bottom = 8.dp))
    }
    val picked = file
    if (picked == null) {
        EditorPanel(
            title = if (direction == 0) tr("原文", "Plain text") else tr("GZip Base64", "GZip Base64"),
            value = input,
            onValueChange = { input = it },
            placeholder = if (direction == 0) tr("输入要压缩的文本", "Text to compress") else tr("粘贴 Base64 GZip", "Paste Base64 GZip"),
        )
        Spacer12()
        val output = result?.getOrNull().orEmpty()
        EditorPanel(
            title = if (direction == 0) tr("压缩结果", "Compressed") else tr("解压结果", "Decompressed"),
            value = output,
            onValueChange = {},
            readOnly = true,
            placeholder = tr("结果会实时出现在这里", "The result appears here"),
            actions = { CopyAction(output) },
        )
        result?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
    } else {
        QraftCard(Modifier.fillMaxWidth()) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(picked.name, style = Linear.BodyMedium, color = Linear.Ink, maxLines = 1)
                Text(
                    tr(
                        "${formatByteSize(picked.bytes.size)} · ${if (direction == 0) "待压缩文件" else "待解压文件"}",
                        "${formatByteSize(picked.bytes.size)} · file to ${if (direction == 0) "compress" else "decompress"}",
                    ),
                    style = Linear.Caption,
                    color = Linear.Ink3,
                )
            }
        }
        Spacer12()
        when {
            activeOutcome == null -> InfoCard(tr("正在处理文件…", "Processing file…"))
            activeOutcome.error != null -> ErrorCard(activeOutcome.error)
            activeOutcome.bytes != null -> {
                val bytes = activeOutcome.bytes
                ResultCard(
                    title = if (direction == 0) tr("压缩结果", "Compressed") else tr("解压结果", "Decompressed"),
                    rows = listOf(
                        tr("原文件", "Source") to formatByteSize(picked.bytes.size),
                        tr("结果", "Result") to formatByteSize(bytes.size),
                    ),
                    copyAll = false,
                )
                if (direction == 1 && bytes.isNotEmpty() && bytes.size <= 100_000) {
                    val preview = remember(bytes) { bytes.decodeToString(throwOnInvalidSequence = false) }
                    if (preview.none { it == '\uFFFD' }) {
                        Spacer12()
                        EditorPanel(
                            title = tr("解压文本预览", "Decompressed preview"),
                            value = preview,
                            onValueChange = {},
                            readOnly = true,
                            minLines = 4,
                            maxLines = 10,
                            actions = { CopyAction(preview) },
                        )
                    }
                }
            }
        }
    }
}

private data class GzipFileOutcome(
    val direction: Int,
    val file: PickedFileData?,
    val bytes: ByteArray?,
    val error: String?,
)

@Composable
fun HtmlToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var allAscii by remember { mutableStateOf(false) }
    val output = rememberComputation(40, input, direction, allAscii) {
        runCatching { if (direction == 0) HtmlCodec.encode(input, allAscii) else HtmlCodec.decode(input) }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("编码", "Encode"), tr("解码", "Decode")), direction) { direction = it }
        }
        if (direction == 0) {
            ConfigLine(tr("选项", "Options")) {
                ToggleLine(tr("非 ASCII 转十六进制实体", "Non-ASCII to hex entities"), allAscii) { allAscii = it }
            }
        }
    }
    EditorPanel(
        title = if (direction == 0) tr("原始 HTML", "Raw HTML") else tr("HTML 实体", "HTML entities"),
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) "<div>Hello & welcome</div>" else "&lt;div&gt;Hello",
    )
    Spacer12()
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
}

@Composable
fun JwtToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    var verify by remember { mutableStateOf(true) }
    var algorithm by remember { mutableStateOf(0) }
    val algorithms = listOf("HS256", "HS384", "HS512", "RS256", "RS384", "RS512", "ES256", "ES384", "ES512", "EdDSA")
    val output = rememberComputation(80, input, secret, direction, verify, algorithm) {
        runCatching {
            if (direction == 0) {
                val decoded = JwtEngine.decode(input)
                val verified = if (secret.isNotEmpty() && verify) JwtEngine.verify(input, secret) else null
                val claims = JwtEngine.claimTimes(decoded.payload)
                val nowSeconds = nowMillis() / 1000
                buildString {
                    append("Header\n").append(decoded.header).append("\n\n")
                    append("Payload\n").append(decoded.payload).append("\n\n")
                    append("Signature\n").append(decoded.signature)
                    if (verified != null) append("\n\nSignature: ").append(if (verified) "✓ valid" else "✗ invalid")
                    claims.issuedAt?.let { append("\n\nIssued at: ").append(TimestampEngine.fromEpoch(it, false).readable) }
                    claims.notBefore?.let { append("\nNot before: ").append(TimestampEngine.fromEpoch(it, false).readable) }
                    claims.expiresAt?.let { append("\nExpires at: ").append(TimestampEngine.fromEpoch(it, false).readable) }
                    JwtEngine.validity(claims, nowSeconds)?.let { append("\nStatus: ").append(it) }
                }
            } else {
                JwtEngine.encode(input, secret, algorithms[algorithm])
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("解码", "Decode"), tr("生成", "Sign")), direction) { direction = it }
        }
        if (direction == 1) {
            ConfigLine(tr("算法", "Algorithm")) {
                OptionChips(algorithms, algorithm, onSelect = { algorithm = it })
            }
        }
        LabeledField(
            label = if (direction == 0) {
                tr("密钥 / 公钥 PEM（可选）", "Secret / public key PEM (optional)")
            } else {
                tr("密钥 / 私钥 PEM", "Secret / private key PEM")
            },
            value = secret,
            onValueChange = { secret = it },
            placeholder = "secret",
            secret = true,
        )
    }
    EditorPanel(
        title = if (direction == 0) tr("JWT", "JWT") else tr("Payload JSON", "Payload JSON"),
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) "eyJhbGciOi…" else "{\"sub\":\"1234567890\"}",
    )
    Spacer12()
    val text = output?.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "JWT 处理失败") }
}

@Composable
fun BasicAuthToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var user by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var header by remember { mutableStateOf("") }
    val encoded = remember(direction, user, password) {
        if (direction != 0 || user.isEmpty() || password.isEmpty()) null
        else runCatching { BasicAuthEngine.header(user, password) }
    }
    val decoded = remember(direction, header) {
        if (direction != 1 || header.isBlank()) null
        else runCatching { BasicAuthEngine.decodeHeader(header) ?: error("无法解码 Authorization 头") }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("生成", "Generate"), tr("解码", "Decode")), direction) { direction = it }
        }
        if (direction == 0) {
            LabeledField(tr("用户名", "Username"), user, { user = it }, "user")
            LabeledField(tr("密码", "Password"), password, { password = it }, "password", secret = true)
        } else {
            LabeledField(tr("Authorization", "Authorization"), header, { header = it }, "Basic dXNlcjpwYXNz")
        }
    }
    val auth = encoded?.getOrNull().orEmpty()
    val pair = decoded?.getOrNull()
    val rows = when {
        direction == 0 && encoded?.isSuccess == true -> listOf(
            tr("Authorization", "Authorization") to auth,
            tr("cURL", "cURL") to "curl -H \"$auth\" https://example.com",
        )
        direction == 1 && pair != null -> listOf(
            tr("用户名", "Username") to pair.first,
            tr("密码", "Password") to pair.second,
        )
        else -> emptyList()
    }
    if (rows.isNotEmpty()) {
        ResultCard(title = tr("结果", "Result"), rows = rows)
    } else if (direction == 0) {
        InfoCard(tr("输入用户名与密码后生成 Authorization 头。", "Enter a username and password to build the Authorization header."))
    }
    encoded?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
    decoded?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
}

@Composable
fun CertificateToolScreen() {
    var input by remember { mutableStateOf("") }
    var showAsn1 by remember { mutableStateOf(false) }
    val result = rememberComputation(70, input) {
        if (input.isBlank()) null else runCatching { PlatformCrypto.parseCertificate(input) }
    }
    EditorPanel(
        title = tr("X.509 PEM", "X.509 PEM"),
        value = input,
        onValueChange = { input = it },
        placeholder = "-----BEGIN CERTIFICATE-----",
        actions = { if (input.isNotEmpty()) ClearAction { input = "" } },
    )
    Spacer12()
    val cert = result?.getOrNull()
    if (cert != null) {
        ResultCard(
            title = tr("证书信息", "Certificate"),
            rows = buildList {
                add(tr("版本", "Version") to "V${cert.version}")
                if (cert.chainLength > 1) add(tr("证书链", "Chain") to tr("${cert.chainLength} 张证书", "${cert.chainLength} certificates"))
                add(tr("主体", "Subject") to cert.subject)
                add(tr("签发者", "Issuer") to cert.issuer)
                add(tr("序列号", "Serial") to cert.serialNumber)
                add(tr("生效", "Not before") to cert.notBefore)
                add(tr("过期", "Not after") to cert.notAfter)
                add(tr("签名算法", "Signature") to cert.signatureAlgorithm)
                add(tr("公钥", "Public key") to "${cert.publicKeyAlgorithm} ${cert.publicKeySize} bit")
                add(tr("CA", "CA") to if (cert.isCertificateAuthority) tr("是", "Yes") else tr("否", "No"))
                if (cert.subjectAlternativeNames.isNotEmpty()) {
                    add(tr("SAN", "SAN") to cert.subjectAlternativeNames.joinToString("\n"))
                }
                if (cert.keyUsage.isNotEmpty()) {
                    add(tr("用途", "Key usage") to cert.keyUsage.joinToString(", "))
                }
                if (cert.extendedKeyUsage.isNotEmpty()) {
                    add(tr("扩展用途", "Extended key usage") to cert.extendedKeyUsage.joinToString(", "))
                }
                cert.subjectKeyIdentifier?.let { add(tr("SKI", "Subject key ID") to it) }
                cert.authorityKeyIdentifier?.let { add(tr("AKI", "Authority key ID") to it) }
                add("SHA-256" to cert.sha256Fingerprint)
            },
        )
        if (cert.asn1.isNotBlank()) {
            Spacer12()
            ToolActionRow {
                ActionChip(
                    text = if (showAsn1) tr("隐藏 ASN.1 结构", "Hide ASN.1 structure") else tr("查看 ASN.1 结构", "View ASN.1 structure"),
                    onClick = { showAsn1 = !showAsn1 },
                    selected = showAsn1,
                )
            }
            if (showAsn1) {
                EditorPanel(
                    title = "ASN.1",
                    value = cert.asn1,
                    onValueChange = {},
                    readOnly = true,
                    minLines = 6,
                    maxLines = 12,
                    actions = { CopyAction(cert.asn1) },
                )
            }
        }
    } else if (input.isBlank()) {
        InfoCard(
            tr(
                "粘贴 PEM 或 BASE64 证书/证书链（支持 PKCS#7）后自动解析，全程本地计算。",
                "Paste a PEM or BASE64 certificate/chain (PKCS#7 supported) to decode it locally.",
            ),
        )
    }
    result?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "证书解析失败") }
}

@Composable
fun PublicKeyToolScreen() {
    var input by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val encrypted = input.contains("ENCRYPTED") || input.contains("Proc-Type: 4,ENCRYPTED")
    val result = rememberComputation(70, input, password) {
        if (input.isBlank()) null else runCatching {
            PlatformCrypto.parsePemKey(input, password.takeIf { it.isNotEmpty() })
        }
    }
    EditorPanel(
        title = tr("PEM 公钥 / 私钥", "PEM key"),
        value = input,
        onValueChange = { input = it },
        placeholder = "-----BEGIN PUBLIC KEY-----",
        actions = { if (input.isNotEmpty()) ClearAction { input = "" } },
    )
    if (encrypted) {
        Spacer12()
        LabeledField(
            label = tr("私钥口令", "Key passphrase"),
            value = password,
            onValueChange = { password = it },
            placeholder = tr("输入加密私钥口令", "Enter passphrase"),
            secret = true,
        )
    }
    Spacer12()
    val key = result?.getOrNull()
    if (key != null) {
        ResultCard(
            title = tr("密钥信息", "Key"),
            rows = buildList {
                add(tr("类型", "Kind") to key.kind)
                add(tr("算法", "Algorithm") to key.algorithm)
                add(tr("格式", "Format") to key.format)
                add(tr("长度", "Size") to "${key.keySize} bit")
                key.ecCurve?.let { add(tr("曲线", "Curve") to it) }
                key.ecPublicPoint?.let { add(tr("公钥点", "Public point") to it) }
                key.rsaPublicExponent?.let { add(tr("公钥指数", "Exponent") to it) }
                key.rsaModulus?.let { add(tr("模数 (hex)", "Modulus (hex)") to it) }
                key.edPublicKey?.let { add(tr("公钥 (hex)", "Public key (hex)") to it) }
                add("SHA-256" to key.sha256Fingerprint)
            },
        )
    } else if (input.isBlank()) {
        InfoCard(
            tr(
                "支持 X.509 SPKI 公钥、PKCS#8 私钥、EC SEC1 与 PKCS#1 RSA 公私钥，以及口令加密的 PKCS#8 / 传统 PEM 私钥。",
                "Supports X.509 SPKI public keys, PKCS#8 private keys, EC SEC1 and PKCS#1 RSA keys, plus passphrase-encrypted PKCS#8 / legacy PEM private keys.",
            ),
        )
    }
    result?.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "密钥解析失败") }
}

@Composable
fun AesToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var passphrase by remember { mutableStateOf("") }
    var input by remember { mutableStateOf("") }
    var rawKey by remember { mutableStateOf(false) }
    var output by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val run: () -> Unit = {
        if (!busy) {
            busy = true
            val targetDirection = direction
            val targetPassphrase = passphrase
            val targetInput = input
            val targetRawKey = rawKey
            scope.launch {
                val result = withContext(Dispatchers.Default) {
                    runCatching {
                        if (targetDirection == 0) AesEngine.encrypt(targetPassphrase, targetInput, targetRawKey)
                        else AesEngine.decrypt(targetPassphrase, targetInput, targetRawKey)
                    }
                }
                result.onSuccess {
                    output = it
                    error = null
                }.onFailure {
                    output = ""
                    error = it.message ?: "AES 处理失败"
                }
                busy = false
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("加密", "Encrypt"), tr("解密", "Decrypt")), direction) {
                direction = it
                output = ""
                error = null
            }
        }
        LabeledField(
            label = if (rawKey) tr("原始密钥（64 位 Hex 或 32 字节 Base64）", "Raw key (64-char hex or 32-byte Base64)") else tr("口令", "Passphrase"),
            value = passphrase,
            onValueChange = { passphrase = it; error = null },
            secret = true,
        )
        ToggleLine(tr("使用原始密钥", "Use raw key"), rawKey) {
            rawKey = it
            output = ""
            error = null
        }
    }
    EditorPanel(
        title = if (direction == 0) tr("明文", "Plain text") else tr("密文（Base64 信封）", "Ciphertext (Base64 envelope)"),
        value = input,
        onValueChange = { input = it; error = null },
    )
    Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.Center) {
        PrimaryButton(
            text = if (busy) tr("处理中…", "Working…") else tr("执行", "Run"),
            onClick = run,
            enabled = !busy && passphrase.isNotEmpty() && input.isNotEmpty(),
        )
    }
    Spacer12()
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(output) },
    )
    error?.let { ErrorSpacer(it) }
}

@Composable
private fun OptionRow(options: List<String>, selected: Int, onSelect: (Int) -> Unit) {
    cn.wait.qraft.mobile.ui.components.OptionChips(options, selected, onSelect)
}

@Composable
private fun Spacer12() {
    Spacer(Modifier.height(12.dp))
}

private data class Base64Computation(
    val input: String,
    val direction: Int,
    val urlSafe: Boolean,
    val encodeFile: PickedFileData?,
    val decodeFile: PickedFileData?,
    val result: Result<String>,
    val decodedBytes: ByteArray?,
)

@Composable
private fun ErrorSpacer(message: String) {
    Spacer(Modifier.height(8.dp))
    ErrorCard(message)
}
