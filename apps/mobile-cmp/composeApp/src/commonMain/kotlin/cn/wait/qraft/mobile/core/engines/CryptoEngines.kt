package cn.wait.qraft.mobile.core.engines

/** 平台加密与压缩能力；Android 实现走 JCA，桌面端可复用同一 JVM 实现。 */
data class CertInfo(
    val subject: String,
    val issuer: String,
    val serialNumber: String,
    val notBefore: String,
    val notAfter: String,
    val signatureAlgorithm: String,
    val publicKeyAlgorithm: String,
    val publicKeySize: Int,
    val sha256Fingerprint: String,
    val version: Int,
    val subjectAlternativeNames: List<String> = emptyList(),
    val keyUsage: List<String> = emptyList(),
    val extendedKeyUsage: List<String> = emptyList(),
    val subjectKeyIdentifier: String? = null,
    val authorityKeyIdentifier: String? = null,
    val asn1: String = "",
    val isCertificateAuthority: Boolean = false,
    val chainLength: Int = 1,
)

data class KeyInfo(
    val kind: String,
    val algorithm: String,
    val format: String,
    val keySize: Int,
    val sha256Fingerprint: String,
    val rsaModulus: String? = null,
    val rsaPublicExponent: String? = null,
    val ecCurve: String? = null,
    val ecPublicPoint: String? = null,
    val edPublicKey: String? = null,
)

expect object PlatformCrypto {
    fun digest(algorithm: String, data: ByteArray): ByteArray
    fun hmac(algorithm: String, key: ByteArray, data: ByteArray): ByteArray
    fun crc32(data: ByteArray): Long
    fun aesGcmEncrypt(key: ByteArray, iv: ByteArray, plain: ByteArray): ByteArray
    fun aesGcmDecrypt(key: ByteArray, iv: ByteArray, cipher: ByteArray): ByteArray
    fun pbkdf2(password: ByteArray, salt: ByteArray, iterations: Int, keyLengthBytes: Int): ByteArray
    fun parseCertificate(pem: String): CertInfo
    fun parsePemKey(pem: String, password: String? = null): KeyInfo
    fun gzip(data: ByteArray): ByteArray
    fun gunzip(data: ByteArray): ByteArray
    fun randomBytes(size: Int): ByteArray

    /** 为 JWT 的 RS 与 ES 算法签名；[algorithm] 为 RS256/RS384/RS512/ES256/ES384/ES512。 */
    fun signJwt(algorithm: String, keyPem: String, data: ByteArray): ByteArray

    /** 验证 JWT 的 RS 与 ES 签名；签名格式为 JWT 约定（RSA 为原始字节，ECDSA 为 R||S）。 */
    fun verifyJwt(algorithm: String, keyPem: String, data: ByteArray, signature: ByteArray): Boolean
}

fun bytesToHex(bytes: ByteArray, separator: String = ""): String =
    bytes.joinToString(separator) { (it.toInt() and 0xFF).toString(16).padStart(2, '0') }

fun formatFingerprint(bytes: ByteArray): String =
    bytes.joinToString(":") { (it.toInt() and 0xFF).toString(16).uppercase().padStart(2, '0') }

fun hashText(algorithm: String, text: String, uppercase: Boolean = false): String {
    val hex = bytesToHex(PlatformCrypto.digest(algorithm, text.encodeToByteArray()))
    return if (uppercase) hex.uppercase() else hex
}

fun hmacHex(algorithm: String, key: String, text: String): String =
    bytesToHex(PlatformCrypto.hmac(algorithm, key.encodeToByteArray(), text.encodeToByteArray()))

/** HMAC 输出格式：0=十六进制，1=Base64，2=Base64URL（无填充）。 */
fun hmacFormatted(algorithm: String, key: String, text: String, format: Int = 0, uppercase: Boolean = false): String {
    val bytes = PlatformCrypto.hmac(algorithm, key.encodeToByteArray(), text.encodeToByteArray())
    return when (format) {
        1 -> Base64Codec.encode(bytes)
        2 -> Base64Codec.encode(bytes, urlSafe = true, padding = false)
        else -> bytesToHex(bytes).let { if (uppercase) it.uppercase() else it }
    }
}

fun crc32Hex(text: String): String =
    PlatformCrypto.crc32(text.encodeToByteArray()).toString(16).padStart(8, '0')

/** 计算一段字节的 MD5 / SHA 族 / BLAKE3 / CRC32 摘要行，文本输入与文件输入共用同一口径。 */
fun hashRows(data: ByteArray, uppercase: Boolean = false): List<Pair<String, String>> {
    val algorithms = listOf("MD5", "SHA-1", "SHA-256", "SHA-384", "SHA-512")
    return algorithms.map { algorithm ->
        val hex = bytesToHex(PlatformCrypto.digest(algorithm, data))
        algorithm to if (uppercase) hex.uppercase() else hex
    } + ("BLAKE3" to bytesToHex(Blake3.hash(data)).let { if (uppercase) it.uppercase() else it }) +
        ("CRC32" to PlatformCrypto.crc32(data).toString(16).padStart(8, '0').let { if (uppercase) it.uppercase() else it })
}

/** GZip 文件/文本共用的格式辅助：魔数判定、自动识别原始 GZip 与 Base64 文本、保存名推导。 */
object GzipCodec {
    fun isGzip(data: ByteArray): Boolean =
        data.size >= 2 && data[0] == 0x1F.toByte() && data[1] == 0x8B.toByte()

    fun compress(data: ByteArray): ByteArray = PlatformCrypto.gzip(data)

    fun decompress(data: ByteArray): ByteArray = PlatformCrypto.gunzip(data)

    /** 输入既可以是原始 .gz 字节，也可以是 GZip 数据的 Base64 文本（可含空白）。 */
    fun decompressAuto(data: ByteArray): ByteArray {
        if (isGzip(data)) return decompress(data)
        val text = data.decodeToString(throwOnInvalidSequence = false).trim()
        require(text.isNotEmpty()) { "GZip 输入为空" }
        return decompress(Base64Codec.decode(text))
    }

    fun suggestedDecompressedName(name: String): String {
        val clean = name.substringAfterLast('/').substringAfterLast('\\')
        val base = when {
            clean.endsWith(".gz", ignoreCase = true) -> clean.dropLast(3)
            clean.endsWith(".gzip", ignoreCase = true) -> clean.dropLast(5)
            else -> clean
        }
        return base.ifEmpty { "decompressed.bin" }
    }
}

/** RFC 4648 Base32，用于 OTP 密钥。 */
object Base32 {
    private const val ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"

    fun decode(input: String): ByteArray {
        val cleaned = input.trim().replace(" ", "").replace("-", "").trimEnd('=')
        var buffer = 0
        var bits = 0
        val out = ByteArray(cleaned.length * 5 / 8)
        var index = 0
        for (c in cleaned.uppercase()) {
            val value = ALPHABET.indexOf(c)
            require(value >= 0) { "非法 Base32 字符：$c" }
            buffer = (buffer shl 5) or value
            bits += 5
            if (bits >= 8) {
                bits -= 8
                out[index++] = ((buffer shr bits) and 0xFF).toByte()
            }
        }
        return out.copyOf(index)
    }

    fun encode(data: ByteArray): String = buildString {
        var buffer = 0
        var bits = 0
        for (byte in data) {
            buffer = (buffer shl 8) or (byte.toInt() and 0xFF)
            bits += 8
            while (bits >= 5) {
                bits -= 5
                append(ALPHABET[(buffer shr bits) and 0x1F])
            }
        }
        if (bits > 0) append(ALPHABET[(buffer shl (5 - bits)) and 0x1F])
        while (length % 8 != 0) append('=')
    }
}

/** PBKDF2-HMAC-SHA256（RFC 2898），与 WebCrypto 的 UTF-8 口令派生一致。 */
fun pbkdf2HmacSha256(password: ByteArray, salt: ByteArray, iterations: Int, keyLengthBytes: Int): ByteArray {
    require(iterations > 0) { "迭代次数必须大于 0" }
    require(keyLengthBytes > 0) { "密钥长度必须大于 0" }
    val blockCount = (keyLengthBytes + 31) / 32
    val out = ByteArray(blockCount * 32)
    for (block in 1..blockCount) {
        val saltBlock = salt + byteArrayOf(
            (block shr 24).toByte(),
            (block shr 16).toByte(),
            (block shr 8).toByte(),
            block.toByte(),
        )
        var u = PlatformCrypto.hmac("HmacSHA256", password, saltBlock)
        val t = u.copyOf()
        repeat(iterations - 1) {
            u = PlatformCrypto.hmac("HmacSHA256", password, u)
            for (i in t.indices) t[i] = (t[i].toInt() xor u[i].toInt()).toByte()
        }
        t.copyInto(out, (block - 1) * 32)
    }
    return out.copyOf(keyLengthBytes)
}

data class OtpAuthParams(
    val type: String,
    val secret: String,
    val digits: Int,
    val period: Int,
    val counter: Long,
    val algorithm: String,
    val issuer: String?,
    val account: String?,
)

object OtpAuthUri {
    /** 解析标准 `otpauth://totp/Issuer:account?secret=...` URI。 */
    fun parse(uri: String): OtpAuthParams {
        val trimmed = uri.trim()
        require(trimmed.startsWith("otpauth://", ignoreCase = true)) { "不是 otpauth:// URI" }
        val rest = trimmed.substringAfter("://")
        val type = rest.substringBefore('/', "").lowercase()
        require(type == "totp" || type == "hotp") { "仅支持 totp / hotp" }
        val path = percentDecode(rest.substringAfter('/', "").substringBefore('?'))
        val query = rest.substringAfter('?', "").split('&').filter { '=' in it }.associate { part ->
            val key = part.substringBefore('=').uppercase()
            val value = percentDecode(part.substringAfter('='))
            key to value
        }
        val secret = query["SECRET"]?.trim()?.replace(" ", "")?.uppercase()
            ?: error("otpauth URI 缺少 secret")
        require(secret.isNotEmpty()) { "otpauth URI 缺少 secret" }
        val digits = query["DIGITS"]?.toIntOrNull() ?: 6
        require(digits in 6..8) { "otpauth digits 需在 6–8 之间" }
        val period = query["PERIOD"]?.toIntOrNull() ?: 30
        require(period > 0) { "otpauth period 必须大于 0" }
        val counter = query["COUNTER"]?.toLongOrNull() ?: 0L
        require(counter >= 0) { "otpauth counter 不能为负" }
        val algorithm = query["ALGORITHM"]?.uppercase() ?: "SHA1"
        val label = path.trim('/')
        val issuer = query["ISSUER"]?.takeIf { it.isNotBlank() } ?: label.substringBefore(':', "").trim().takeIf { it.isNotEmpty() }
        val account = label.substringAfter(':', label).trim().takeIf { it.isNotEmpty() }
        return OtpAuthParams(type, secret, digits, period, counter, algorithm, issuer, account)
    }

    private fun percentDecode(input: String): String {
        val bytes = ArrayList<Byte>(input.length)
        var i = 0
        while (i < input.length) {
            val c = input[i]
            if (c == '%' && i + 2 < input.length) {
                val value = input.substring(i + 1, i + 3).toIntOrNull(16)
                if (value != null) {
                    bytes.add(value.toByte())
                    i += 3
                    continue
                }
            }
            if (c == '+') {
                bytes.add(' '.code.toByte())
            } else {
                c.toString().encodeToByteArray().forEach { bytes.add(it) }
            }
            i++
        }
        return bytes.toByteArray().decodeToString()
    }
}

object OtpEngine {
    /** 归一化 otpauth / 界面中的算法名（SHA1 / SHA256 / SHA512）。 */
    fun normalizeAlgorithm(name: String): String = when (name.uppercase().replace("-", "")) {
        "SHA1" -> "SHA1"
        "SHA256" -> "SHA256"
        "SHA512" -> "SHA512"
        else -> throw IllegalArgumentException("不支持的 OTP 算法：$name")
    }

    private fun hmacAlgorithm(name: String): String = when (normalizeAlgorithm(name)) {
        "SHA1" -> "HmacSHA1"
        "SHA256" -> "HmacSHA256"
        else -> "HmacSHA512"
    }

    fun hotp(secret: String, counter: Long, digits: Int = 6, algorithm: String = "SHA1"): String {
        require(counter >= 0) { "HOTP 计数器不能为负" }
        require(digits in 6..8) { "OTP 位数需在 6–8 之间" }
        val key = Base32.decode(secret)
        val message = ByteArray(8) { i ->
            ((counter shr (56 - i * 8)) and 0xFF).toByte()
        }
        val hash = PlatformCrypto.hmac(hmacAlgorithm(algorithm), key, message)
        val offset = hash.last().toInt() and 0x0F
        val binary = ((hash[offset].toInt() and 0x7F) shl 24) or
            ((hash[offset + 1].toInt() and 0xFF) shl 16) or
            ((hash[offset + 2].toInt() and 0xFF) shl 8) or
            (hash[offset + 3].toInt() and 0xFF)
        val modulo = when (digits) {
            7 -> 10_000_000
            8 -> 100_000_000
            else -> 1_000_000
        }
        return (binary % modulo).toString().padStart(digits, '0')
    }

    fun totp(
        secret: String,
        epochSeconds: Long,
        period: Int = 30,
        digits: Int = 6,
        algorithm: String = "SHA1",
    ): String = hotp(secret, epochSeconds / period, digits, algorithm)

    fun remainingSeconds(epochSeconds: Long, period: Int = 30): Int =
        (period - epochSeconds % period).toInt()

    /** 常量时间比较，避免校验路径泄露时序信息。 */
    fun verify(code: String, expected: String): Boolean {
        if (code.length != expected.length) return false
        var diff = 0
        for (i in code.indices) diff = diff or (code[i].code xor expected[i].code)
        return diff == 0
    }
}

object AesEngine {
    data class Payload(val iv: ByteArray, val cipher: ByteArray)

    fun parseRawKey(input: String): ByteArray {
        val trimmed = input.trim()
        require(trimmed.isNotEmpty()) { "原始密钥不能为空" }
        val bytes = if (Regex("^[0-9a-fA-F]+$").matches(trimmed)) {
            require(trimmed.length % 2 == 0) { "十六进制密钥长度必须为偶数" }
            ByteArray(trimmed.length / 2) { index ->
                trimmed.substring(index * 2, index * 2 + 2).toInt(16).toByte()
            }
        } else {
            runCatching { Base64Codec.decode(trimmed, urlSafe = '-' in trimmed || '_' in trimmed) }
                .getOrElse { throw IllegalArgumentException("无法解析原始密钥：需为 64 位 hex 或 Base64") }
        }
        require(bytes.size == 32) { "原始密钥需为 256-bit（64 位 hex 或 32 字节 Base64）" }
        return bytes
    }

    private fun deriveKey(passphrase: String, salt: ByteArray): ByteArray =
        PlatformCrypto.pbkdf2(passphrase.encodeToByteArray(), salt, 100_000, 32)

    /** 与桌面端 WebCrypto 一致的密封信封：base64(iv(12) + [salt(16)] + ciphertext+tag)。 */
    fun encrypt(passphrase: String, plain: String, keyMode: Boolean = false): String {
        require(passphrase.isNotEmpty()) { "密钥/口令不能为空" }
        val iv = PlatformCrypto.randomBytes(12)
        val salt = if (keyMode) ByteArray(0) else PlatformCrypto.randomBytes(16)
        val key = if (keyMode) parseRawKey(passphrase) else deriveKey(passphrase, salt)
        val cipher = PlatformCrypto.aesGcmEncrypt(key, iv, plain.encodeToByteArray())
        return Base64Codec.encode(iv + salt + cipher)
    }

    fun decrypt(passphrase: String, encoded: String, keyMode: Boolean = false): String {
        require(passphrase.isNotEmpty()) { "密钥/口令不能为空" }
        val envelope = Base64Codec.decode(encoded.trim())
        require(envelope.size >= 12 + 16) { "密文长度不足" }
        val iv = envelope.copyOfRange(0, 12)
        return if (keyMode) {
            val cipher = envelope.copyOfRange(12, envelope.size)
            PlatformCrypto.aesGcmDecrypt(parseRawKey(passphrase), iv, cipher).decodeToString()
        } else {
            require(envelope.size >= 12 + 16 + 16) { "密文长度不足" }
            val salt = envelope.copyOfRange(12, 28)
            val cipher = envelope.copyOfRange(28, envelope.size)
            PlatformCrypto.aesGcmDecrypt(deriveKey(passphrase, salt), iv, cipher).decodeToString()
        }
    }
}

object JwtEngine {
    private val json = kotlinx.serialization.json.Json { prettyPrint = true }

    data class Decoded(val header: String, val payload: String, val signature: String, val valid: Boolean?)
    data class ClaimTimes(val issuedAt: Long?, val notBefore: Long?, val expiresAt: Long?)

    fun claimTimes(payloadJson: String): ClaimTimes {
        val obj = runCatching { json.parseToJsonElement(payloadJson) as? kotlinx.serialization.json.JsonObject }.getOrNull()
        fun number(name: String): Long? =
            (obj?.get(name) as? kotlinx.serialization.json.JsonPrimitive)?.content?.toLongOrNull()
        return ClaimTimes(number("iat"), number("nbf"), number("exp"))
    }

    fun validity(claims: ClaimTimes, nowSeconds: Long): String? = when {
        claims.notBefore != null && nowSeconds < claims.notBefore -> "not-yet-valid"
        claims.expiresAt != null && nowSeconds >= claims.expiresAt -> "expired"
        claims.issuedAt != null || claims.expiresAt != null || claims.notBefore != null -> "valid"
        else -> null
    }

    fun decode(token: String): Decoded {
        val parts = token.trim().split('.')
        require(parts.size == 3) { "JWT 需要 header.payload.signature 三段" }
        val headerText = Base64Codec.decode(parts[0], urlSafe = true).decodeToString()
        val payloadText = Base64Codec.decode(parts[1], urlSafe = true).decodeToString()
        val headerElement = runCatching { json.parseToJsonElement(headerText) }.getOrElse { error("JWT header 不是合法 JSON") }
        val payloadElement = runCatching { json.parseToJsonElement(payloadText) }.getOrElse { error("JWT payload 不是合法 JSON") }
        require(headerElement is kotlinx.serialization.json.JsonObject) { "JWT header 必须是 JSON 对象" }
        require(payloadElement is kotlinx.serialization.json.JsonObject) { "JWT payload 必须是 JSON 对象" }
        return Decoded(headerElement.toString(), payloadElement.toString(), parts[2], null)
    }

    private val hmacAlgorithms = mapOf(
        "HS256" to "HmacSHA256",
        "HS384" to "HmacSHA384",
        "HS512" to "HmacSHA512",
    )

    fun encode(payloadJson: String, secret: String, algorithm: String = "HS256"): String {
        val alg = algorithm.uppercase()
        val payloadElement = runCatching { json.parseToJsonElement(payloadJson) }.getOrElse { error("Payload 不是合法 JSON") }
        require(payloadElement is kotlinx.serialization.json.JsonObject) { "Payload 必须是 JSON 对象" }
        require(alg in hmacAlgorithms || alg.startsWith("RS") || alg.startsWith("ES") || alg == "EDDSA") {
            "不支持的 JWT 算法：$algorithm"
        }
        val headerAlg = if (alg == "EDDSA") "EdDSA" else alg
        val header = Base64Codec.encode(
            "{\"alg\":\"$headerAlg\",\"typ\":\"JWT\"}".encodeToByteArray(),
            urlSafe = true,
            padding = false,
        )
        val payload = Base64Codec.encode(payloadJson.trim().encodeToByteArray(), urlSafe = true, padding = false)
        val signingInput = "$header.$payload".encodeToByteArray()
        val signature = when {
            alg.startsWith("HS") -> PlatformCrypto.hmac(
                hmacAlgorithms.getValue(alg),
                secret.encodeToByteArray(),
                signingInput,
            )
            else -> PlatformCrypto.signJwt(alg, secret, signingInput)
        }
        return "$header.$payload.${Base64Codec.encode(signature, urlSafe = true, padding = false)}"
    }

    fun verify(token: String, secret: String): Boolean {
        val parts = token.trim().split('.')
        if (parts.size != 3) return false
        val header = runCatching {
            val text = Base64Codec.decode(parts[0], urlSafe = true).decodeToString()
            json.parseToJsonElement(text) as? kotlinx.serialization.json.JsonObject
        }.getOrNull() ?: return false
        val alg = (header["alg"] as? kotlinx.serialization.json.JsonPrimitive)?.content?.uppercase() ?: return false
        return runCatching {
            val signingInput = "${parts[0]}.${parts[1]}".encodeToByteArray()
            when {
                alg in hmacAlgorithms -> {
                    val expected = Base64Codec.encode(
                        PlatformCrypto.hmac(hmacAlgorithms.getValue(alg), secret.encodeToByteArray(), signingInput),
                        urlSafe = true,
                        padding = false,
                    )
                    OtpEngine.verify(expected, parts[2])
                }
                alg == "EDDSA" || alg.startsWith("RS") || alg.startsWith("ES") -> PlatformCrypto.verifyJwt(
                    alg,
                    secret,
                    signingInput,
                    Base64Codec.decode(parts[2], urlSafe = true),
                )
                else -> false
            }
        }.getOrDefault(false)
    }
}

object BasicAuthEngine {
    fun header(user: String, password: String): String =
        "Basic " + Base64Codec.encode("$user:$password".encodeToByteArray())

    fun decodeHeader(header: String): Pair<String, String>? {
        val trimmed = header.trim()
        if (trimmed.isEmpty()) return null
        val value = if (trimmed.startsWith("Basic ", ignoreCase = true)) trimmed.substring(6).trim() else trimmed
        if (value.isEmpty()) return null
        if (':' in value && !value.all { it.isLetterOrDigit() || it in "+/=_-" }) {
            return value.substringBefore(':') to value.substringAfter(':')
        }
        val decoded = runCatching {
            Base64Codec.decode(value, urlSafe = '-' in value || '_' in value).decodeToString()
        }.getOrNull() ?: return null
        val index = decoded.indexOf(':')
        if (index < 0) return null
        return decoded.substring(0, index) to decoded.substring(index + 1)
    }
}
