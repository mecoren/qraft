package cn.wait.qraft.mobile.core.engines

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.security.Key
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.PublicKey
import java.security.SecureRandom
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.zip.CRC32
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

actual object PlatformCrypto {
    actual fun digest(algorithm: String, data: ByteArray): ByteArray =
        MessageDigest.getInstance(algorithm).digest(data)

    actual fun hmac(algorithm: String, key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance(algorithm)
        mac.init(SecretKeySpec(key, algorithm))
        return mac.doFinal(data)
    }

    actual fun crc32(data: ByteArray): Long = CRC32().apply { update(data) }.value

    actual fun aesGcmEncrypt(key: ByteArray, iv: ByteArray, plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
        return cipher.doFinal(plain)
    }

    actual fun aesGcmDecrypt(key: ByteArray, iv: ByteArray, cipher: ByteArray): ByteArray {
        val instance = Cipher.getInstance("AES/GCM/NoPadding")
        instance.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
        return instance.doFinal(cipher)
    }

    actual fun pbkdf2(
        password: ByteArray,
        salt: ByteArray,
        iterations: Int,
        keyLengthBytes: Int,
    ): ByteArray {
        val passwordChars = password.decodeToString().toCharArray()
        val spec = PBEKeySpec(passwordChars, salt, iterations, keyLengthBytes * 8)
        val factory = runCatching { SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256") }
            .getOrElse { SecretKeyFactory.getInstance("PBKDF2WithHmacSHA1") }
        return factory.generateSecret(spec).encoded
    }

    actual fun parseCertificate(pem: String): CertInfo {
        val der = pemToDer(pem)
        val certificate = CertificateFactory.getInstance("X.509")
            .generateCertificate(ByteArrayInputStream(der)) as X509Certificate
        val df = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US)
        return CertInfo(
            subject = certificate.subjectX500Principal.name,
            issuer = certificate.issuerX500Principal.name,
            serialNumber = certificate.serialNumber.toString(16),
            notBefore = df.format(certificate.notBefore),
            notAfter = df.format(certificate.notAfter),
            signatureAlgorithm = certificate.sigAlgName,
            publicKeyAlgorithm = certificate.publicKey.algorithm,
            publicKeySize = keySize(certificate.publicKey),
            sha256Fingerprint = formatFingerprint(digest("SHA-256", der)),
            version = certificate.version,
        )
    }

    actual fun parsePemKey(pem: String): KeyInfo {
        val der = pemToDer(pem)
        val isPrivate = pem.contains("PRIVATE KEY")
        val spec = if (isPrivate) PKCS8EncodedKeySpec(der) else X509EncodedKeySpec(der)
        val algorithms = listOf("RSA", "EC", "Ed25519", "Ed448", "DSA")
        for (algorithm in algorithms) {
            val key: Key? = runCatching {
                val factory = KeyFactory.getInstance(algorithm)
                if (isPrivate) factory.generatePrivate(spec) else factory.generatePublic(spec)
            }.getOrNull()
            if (key != null) {
                return KeyInfo(
                    kind = if (isPrivate) "私钥 / Private key" else "公钥 / Public key",
                    algorithm = algorithm,
                    format = if (isPrivate) "PKCS#8" else "X.509 SubjectPublicKeyInfo",
                    keySize = keySize(key),
                    sha256Fingerprint = formatFingerprint(digest("SHA-256", der)),
                )
            }
        }
        error("无法解析 PEM 密钥，可能使用了不支持的 PKCS#1 或加密私钥格式")
    }

    private val secureRandom = SecureRandom()

    actual fun randomBytes(size: Int): ByteArray = ByteArray(size).also { secureRandom.nextBytes(it) }

    actual fun gzip(data: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        GZIPOutputStream(out).use { it.write(data) }
        return out.toByteArray()
    }

    actual fun gunzip(data: ByteArray): ByteArray = GZIPInputStream(ByteArrayInputStream(data)).use {
        it.readBytes()
    }

    private fun pemToDer(pem: String): ByteArray {
        val body = pem.lineSequence()
            .filterNot { it.startsWith("-----") }
            .joinToString("")
            .filterNot { it.isWhitespace() }
        require(body.isNotEmpty()) { "PEM 内容为空" }
        return Base64Codec.decode(body)
    }

    private fun keySize(key: Key): Int = when (key) {
        is java.security.interfaces.RSAPublicKey -> key.modulus.bitLength()
        is java.security.interfaces.RSAPrivateKey -> key.modulus.bitLength()
        is java.security.interfaces.ECPublicKey -> key.params.order.bitLength()
        is java.security.interfaces.ECPrivateKey -> key.params.order.bitLength()
        else -> key.encoded?.size?.times(8) ?: 0
    }
}
