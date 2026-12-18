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
    val isCertificateAuthority: Boolean = false,
    val chainLength: Int = 1,
)

data class KeyInfo(
    val kind: String,
    val algorithm: String,
    val format: String,
    val keySize: Int,
    val sha256Fingerprint: String,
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

fun crc32Hex(text: String): String =
    PlatformCrypto.crc32(text.encodeToByteArray()).toString(16).padStart(8, '0')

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

object OtpEngine {
    fun hotp(secret: String, counter: Long, digits: Int = 6): String {
        val key = Base32.decode(secret)
        val message = ByteArray(8) { i ->
            ((counter shr (56 - i * 8)) and 0xFF).toByte()
        }
        val hash = PlatformCrypto.hmac("HmacSHA1", key, message)
        val offset = hash.last().toInt() and 0x0F
        val binary = ((hash[offset].toInt() and 0x7F) shl 24) or
            ((hash[offset + 1].toInt() and 0xFF) shl 16) or
            ((hash[offset + 2].toInt() and 0xFF) shl 8) or
            (hash[offset + 3].toInt() and 0xFF)
        val modulo = when (digits) {
            8 -> 100_000_000
            else -> 1_000_000
        }
        return (binary % modulo).toString().padStart(digits, '0')
    }

    fun totp(secret: String, epochSeconds: Long, period: Int = 30, digits: Int = 6): String =
        hotp(secret, epochSeconds / period, digits)

    fun remainingSeconds(epochSeconds: Long, period: Int = 30): Int =
        (period - epochSeconds % period).toInt()
}

object AesEngine {
    data class Payload(val iv: ByteArray, val cipher: ByteArray)

    fun encrypt(passphrase: String, plain: String, keyMode: Boolean = false): String {
        val salt = PlatformCrypto.randomBytes(16)
        val iv = PlatformCrypto.randomBytes(12)
        val key = if (keyMode) {
            val raw = Base64Codec.decode(passphrase)
            require(raw.size == 16 || raw.size == 24 || raw.size == 32) { "原始密钥需为 16/24/32 字节 Base64" }
            raw
        } else {
            PlatformCrypto.pbkdf2(passphrase.encodeToByteArray(), salt, 100_000, 32)
        }
        val cipher = PlatformCrypto.aesGcmEncrypt(key, iv, plain.encodeToByteArray())
        val envelope = if (keyMode) {
            byteArrayOf(0x02) + iv + cipher
        } else {
            byteArrayOf(0x01) + salt + iv + cipher
        }
        return Base64Codec.encode(envelope)
    }

    fun decrypt(passphrase: String, encoded: String, keyMode: Boolean = false): String {
        val envelope = Base64Codec.decode(encoded)
        require(envelope.size > 13) { "密文长度不足" }
        val mode = envelope[0].toInt()
        return when {
            mode == 0x01 && !keyMode -> {
                val salt = envelope.copyOfRange(1, 17)
                val iv = envelope.copyOfRange(17, 29)
                val cipher = envelope.copyOfRange(29, envelope.size)
                val key = PlatformCrypto.pbkdf2(passphrase.encodeToByteArray(), salt, 100_000, 32)
                PlatformCrypto.aesGcmDecrypt(key, iv, cipher).decodeToString()
            }
            mode == 0x02 && keyMode -> {
                val key = Base64Codec.decode(passphrase)
                val iv = envelope.copyOfRange(1, 13)
                val cipher = envelope.copyOfRange(13, envelope.size)
                PlatformCrypto.aesGcmDecrypt(key, iv, cipher).decodeToString()
            }
            else -> throw IllegalArgumentException("密钥模式与密文不匹配")
        }
    }
}

object JwtEngine {
    private val json = kotlinx.serialization.json.Json { prettyPrint = true }

    data class Decoded(val header: String, val payload: String, val signature: String, val valid: Boolean?)

    fun decode(token: String): Decoded {
        val parts = token.trim().split('.')
        require(parts.size == 3) { "JWT 需要 header.payload.signature 三段" }
        val header = Base64Codec.decode(parts[0], urlSafe = true).decodeToString()
        val payload = Base64Codec.decode(parts[1], urlSafe = true).decodeToString()
        return Decoded(json.parseToJsonElement(header).toString(), json.parseToJsonElement(payload).toString(), parts[2], null)
    }

    fun encode(payloadJson: String, secret: String): String {
        val header = Base64Codec.encode("{\"alg\":\"HS256\",\"typ\":\"JWT\"}".encodeToByteArray(), urlSafe = true, padding = false)
        val payload = Base64Codec.encode(payloadJson.trim().encodeToByteArray(), urlSafe = true, padding = false)
        val signature = PlatformCrypto.hmac("HmacSHA256", secret.encodeToByteArray(), "$header.$payload".encodeToByteArray())
        return "$header.$payload.${Base64Codec.encode(signature, urlSafe = true, padding = false)}"
    }

    fun verify(token: String, secret: String): Boolean {
        val parts = token.trim().split('.')
        if (parts.size != 3) return false
        val expected = Base64Codec.encode(
            PlatformCrypto.hmac("HmacSHA256", secret.encodeToByteArray(), "${parts[0]}.${parts[1]}".encodeToByteArray()),
            urlSafe = true,
            padding = false,
        )
        return expected == parts[2]
    }
}

object BasicAuthEngine {
    fun header(user: String, password: String): String =
        "Basic " + Base64Codec.encode("$user:$password".encodeToByteArray())

    fun decodeHeader(header: String): Pair<String, String>? {
        val value = header.trim().removePrefix("Basic ").trim()
        val decoded = runCatching { Base64Codec.decode(value).decodeToString() }.getOrNull() ?: return null
        val index = decoded.indexOf(':')
        if (index < 0) return null
        return decoded.substring(0, index) to decoded.substring(index + 1)
    }
}
