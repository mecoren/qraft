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
import java.security.spec.RSAPrivateCrtKeySpec
import java.security.spec.RSAPublicKeySpec
import java.security.spec.X509EncodedKeySpec
import org.bouncycastle.asn1.pkcs.RSAPrivateKey as BcRsaPrivateKey
import org.bouncycastle.asn1.pkcs.RSAPublicKey as BcRsaPublicKey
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
        val label = pem.lineSequence()
            .firstOrNull { it.trim().startsWith("-----BEGIN ") }
            ?.trim()
            ?.removePrefix("-----BEGIN ")
            ?.removeSuffix("-----")
            ?.trim()
            .orEmpty()
        if (label == "ENCRYPTED PRIVATE KEY") {
            error("暂不支持口令加密的 PKCS#8 私钥，请先解密或导出为未加密 PEM")
        }
        if (label == "RSA PRIVATE KEY") {
            val rsa = BcRsaPrivateKey.getInstance(der)
            val spec = RSAPrivateCrtKeySpec(
                rsa.modulus,
                rsa.publicExponent,
                rsa.privateExponent,
                rsa.prime1,
                rsa.prime2,
                rsa.exponent1,
                rsa.exponent2,
                rsa.coefficient,
            )
            val key = KeyFactory.getInstance("RSA").generatePrivate(spec)
            return KeyInfo(
                kind = "私钥 / Private key",
                algorithm = "RSA",
                format = "PKCS#1 (RSA)",
                keySize = keySize(key),
                sha256Fingerprint = formatFingerprint(digest("SHA-256", der)),
            )
        }
        if (label == "RSA PUBLIC KEY") {
            val rsa = BcRsaPublicKey.getInstance(der)
            val spec = RSAPublicKeySpec(rsa.modulus, rsa.publicExponent)
            val key = KeyFactory.getInstance("RSA").generatePublic(spec)
            return KeyInfo(
                kind = "公钥 / Public key",
                algorithm = "RSA",
                format = "PKCS#1 (RSA)",
                keySize = keySize(key),
                sha256Fingerprint = formatFingerprint(digest("SHA-256", der)),
            )
        }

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
        error("无法解析 PEM 密钥；支持 X.509 SPKI、PKCS#8 私钥与 PKCS#1 RSA 公私钥")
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
