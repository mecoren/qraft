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
import cn.wait.qraft.mobile.core.engines.HtmlCodec
import cn.wait.qraft.mobile.core.engines.JwtEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import cn.wait.qraft.mobile.core.engines.bytesToHex
import cn.wait.qraft.mobile.ui.components.Switch
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun Base64ToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var urlSafe by remember { mutableStateOf(false) }
    var padding by remember { mutableStateOf(true) }
    var textOutput by remember { mutableStateOf(true) }
    val result = remember(input, direction, urlSafe, padding, textOutput) {
        runCatching {
            if (direction == 0) {
                Base64Codec.encode(input.encodeToByteArray(), urlSafe, padding)
            } else {
                val bytes = Base64Codec.decode(input, urlSafe)
                if (textOutput) bytes.decodeToString(throwOnInvalidSequence = false) else bytesToHex(bytes, " ")
            }
        }
    }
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
    EditorPanel(
        title = if (direction == 0) tr("原文", "Plain text") else tr("Base64", "Base64"),
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) tr("输入要编码的文本", "Text to encode") else tr("粘贴 Base64", "Paste Base64"),
        actions = {
            if (input.isNotEmpty()) ClearAction { input = "" }
        },
    )
    Spacer12()
    val output = result.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = output,
        onValueChange = {},
        readOnly = true,
        placeholder = tr("结果会实时出现在这里", "The result appears here"),
        actions = { CopyAction(output) },
    )
    result.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "解码失败") }
}

@Composable
fun GzipToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    val result = remember(input, direction) {
        runCatching {
            if (direction == 0) {
                val gz = PlatformCrypto.gzip(input.encodeToByteArray())
                Base64Codec.encode(gz)
            } else {
                PlatformCrypto.gunzip(Base64Codec.decode(input)).decodeToString()
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("压缩", "Compress"), tr("解压", "Decompress")), direction) { direction = it }
        }
    }
    EditorPanel(
        title = if (direction == 0) tr("原文", "Plain text") else tr("GZip Base64", "GZip Base64"),
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) tr("输入要压缩的文本", "Text to compress") else tr("粘贴 Base64 GZip", "Paste Base64 GZip"),
    )
    Spacer12()
    val output = result.getOrNull().orEmpty()
    EditorPanel(
        title = if (direction == 0) tr("压缩结果", "Compressed") else tr("解压结果", "Decompressed"),
        value = output,
        onValueChange = {},
        readOnly = true,
        placeholder = tr("结果会实时出现在这里", "The result appears here"),
        actions = { CopyAction(output) },
    )
    result.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
}

@Composable
fun HtmlToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    val output = remember(input, direction) {
        runCatching { if (direction == 0) HtmlCodec.encode(input) else HtmlCodec.decode(input) }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("编码", "Encode"), tr("解码", "Decode")), direction) { direction = it }
        }
    }
    EditorPanel(
        title = if (direction == 0) tr("原始 HTML", "Raw HTML") else tr("HTML 实体", "HTML entities"),
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) "<div>Hello & welcome</div>" else "&lt;div&gt;Hello",
    )
    Spacer12()
    val text = output.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
}

@Composable
fun JwtToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var input by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    var verify by remember { mutableStateOf(true) }
    val output = remember(input, secret, direction, verify) {
        runCatching {
            if (direction == 0) {
                val decoded = JwtEngine.decode(input)
                val verified = if (secret.isNotEmpty() && verify) JwtEngine.verify(input, secret) else null
                buildString {
                    append("Header\n").append(decoded.header).append("\n\n")
                    append("Payload\n").append(decoded.payload).append("\n\n")
                    append("Signature\n").append(decoded.signature)
                    if (verified != null) append("\n\nSignature: ").append(if (verified) "✓ valid" else "✗ invalid")
                }
            } else {
                JwtEngine.encode(input, secret)
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("解码", "Decode"), tr("生成", "Sign")), direction) { direction = it }
        }
        LabeledField(
            label = if (direction == 0) tr("签名密钥（可选）", "Secret (optional)") else tr("签名密钥", "Secret"),
            value = secret,
            onValueChange = { secret = it },
            placeholder = "secret",
        )
    }
    EditorPanel(
        title = if (direction == 0) tr("JWT", "JWT") else tr("Payload JSON", "Payload JSON"),
        value = input,
        onValueChange = { input = it },
        placeholder = if (direction == 0) "eyJhbGciOi…" else "{\"sub\":\"1234567890\"}",
    )
    Spacer12()
    val text = output.getOrNull().orEmpty()
    EditorPanel(
        title = tr("结果", "Result"),
        value = text,
        onValueChange = {},
        readOnly = true,
        actions = { CopyAction(text) },
    )
    output.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "JWT 处理失败") }
}

@Composable
fun BasicAuthToolScreen() {
    var direction by remember { mutableStateOf(0) }
    var user by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var header by remember { mutableStateOf("") }
    val output = remember(direction, user, password, header) {
        runCatching {
            if (direction == 0) {
                BasicAuthEngine.header(user, password)
            } else {
                val pair = BasicAuthEngine.decodeHeader(header) ?: error("无法解码 Authorization 头")
                "用户名: ${pair.first}\n密码: ${pair.second}"
            }
        }
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("生成", "Generate"), tr("解码", "Decode")), direction) { direction = it }
        }
        if (direction == 0) {
            LabeledField(tr("用户名", "Username"), user, { user = it }, "user")
            LabeledField(tr("密码", "Password"), password, { password = it }, "password")
        } else {
            LabeledField(tr("Authorization", "Authorization"), header, { header = it }, "Basic dXNlcjpwYXNz")
        }
    }
    val text = output.getOrNull().orEmpty()
    ResultCard(
        title = tr("结果", "Result"),
        rows = if (direction == 0) {
            listOf(
                tr("Authorization", "Authorization") to text,
                tr("cURL", "cURL") to "curl -H \"$text\" https://example.com",
            )
        } else {
            text.lines().filter { ':' in it }.map { it.substringBefore(':') to it.substringAfter(':').trim() }
        },
    )
    output.exceptionOrNull()?.let { ErrorSpacer(it.message ?: "处理失败") }
}

@Composable
fun CertificateToolScreen() {
    var input by remember { mutableStateOf("") }
    val result = remember(input) {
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
                add("SHA-256" to cert.sha256Fingerprint)
            },
        )
    } else {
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
    val result = remember(input, password) {
        if (input.isBlank()) null else runCatching { PlatformCrypto.parsePemKey(input, password.takeIf { it.isNotEmpty() }) }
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
            rows = listOf(
                tr("类型", "Kind") to key.kind,
                tr("算法", "Algorithm") to key.algorithm,
                tr("格式", "Format") to key.format,
                tr("长度", "Size") to "${key.keySize} bit",
                "SHA-256" to key.sha256Fingerprint,
            ),
        )
    } else {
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
    var error by remember { mutableStateOf<String?>(null) }
    val run: () -> Unit = {
        runCatching {
            if (direction == 0) AesEngine.encrypt(passphrase, input, rawKey)
            else AesEngine.decrypt(passphrase, input, rawKey)
        }.onSuccess {
            output = it
            error = null
        }.onFailure {
            error = it.message ?: "AES 处理失败"
        }
        Unit
    }
    ToolConfig {
        ConfigLine(tr("方向", "Direction")) {
            OptionRow(listOf(tr("加密", "Encrypt"), tr("解密", "Decrypt")), direction) { direction = it }
        }
        LabeledField(
            label = if (rawKey) tr("原始密钥（Base64）", "Raw key (Base64)") else tr("口令", "Passphrase"),
            value = passphrase,
            onValueChange = { passphrase = it },
            secret = true,
        )
        ToggleLine(tr("使用原始密钥", "Use raw key"), rawKey) { rawKey = it }
    }
    EditorPanel(
        title = if (direction == 0) tr("明文", "Plain text") else tr("密文", "Ciphertext"),
        value = input,
        onValueChange = { input = it },
    )
    Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.Center) {
        PrimaryButton(tr("执行", "Run"), run, enabled = passphrase.isNotEmpty() && input.isNotEmpty())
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

@Composable
private fun ErrorSpacer(message: String) {
    Spacer(Modifier.height(8.dp))
    ErrorCard(message)
}
