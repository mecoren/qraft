package cn.wait.qraft.mobile.core.engines

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.StringReader
import java.math.BigInteger
import java.security.Key
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.Security
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.RSAPrivateCrtKeySpec
import java.security.spec.RSAPublicKeySpec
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
import org.bouncycastle.asn1.ASN1Encodable
import org.bouncycastle.asn1.ASN1Integer
import org.bouncycastle.asn1.ASN1Sequence
import org.bouncycastle.asn1.DERSequence
import org.bouncycastle.asn1.pkcs.PrivateKeyInfo
import org.bouncycastle.asn1.pkcs.RSAPrivateKey as BcRsaPrivateKey
import org.bouncycastle.asn1.pkcs.RSAPublicKey as BcRsaPublicKey
import org.bouncycastle.asn1.x509.SubjectPublicKeyInfo
import org.bouncycastle.jce.provider.BouncyCastleProvider
import org.bouncycastle.openssl.PEMEncryptedKeyPair
import org.bouncycastle.openssl.PEMKeyPair
import org.bouncycastle.openssl.PEMParser
import org.bouncycastle.openssl.jcajce.JcaPEMKeyConverter
import org.bouncycastle.openssl.jcajce.JceOpenSSLPKCS8DecryptorProviderBuilder
import org.bouncycastle.openssl.jcajce.JcePEMDecryptorProviderBuilder
import org.bouncycastle.pkcs.PKCS8EncryptedPrivateKeyInfo

actual object PlatformCrypto {
    private val bcProvider: BouncyCastleProvider by lazy {
        val existing = Security.getProvider("BC")
        if (existing is BouncyCastleProvider) {
            existing
        } else {
            BouncyCastleProvider().also { Security.addProvider(it) }
        }
    }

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
        require(iterations > 0) { "迭代次数必须大于 0" }
        require(keyLengthBytes > 0) { "密钥长度必须大于 0" }
        // 复用单个 Mac 实例执行 RFC 2898 PBKDF2-HMAC-SHA256，避免每轮重新初始化 JCA 带来的数量级开销。
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(password, "HmacSHA256"))
        val blockCount = (keyLengthBytes + 31) / 32
        val out = ByteArray(blockCount * 32)
        for (block in 1..blockCount) {
            val saltBlock = salt + byteArrayOf(
                (block shr 24).toByte(),
                (block shr 16).toByte(),
                (block shr 8).toByte(),
                block.toByte(),
            )
            var u = mac.doFinal(saltBlock)
            val t = u.copyOf()
            repeat(iterations - 1) {
                u = mac.doFinal(u)
                for (i in t.indices) t[i] = (t[i].toInt() xor u[i].toInt()).toByte()
            }
            t.copyInto(out, (block - 1) * 32)
        }
        return out.copyOf(keyLengthBytes)
    }

    actual fun parseCertificate(pem: String): CertInfo {
        val certificates = parseCertificates(pem)
        val certificate = certificates.first()
        val der = certificate.encoded
        val df = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US)
        val usageNames = listOf(
            "digitalSignature", "nonRepudiation", "keyEncipherment", "dataEncipherment",
            "keyAgreement", "keyCertSign", "cRLSign", "encipherOnly", "decipherOnly",
        )
        return CertInfo(
            subject = certificate.subjectX500Principal.name,
            issuer = certificate.issuerX500Principal.name,
            serialNumber = certificate.serialNumber.toString(16).uppercase(),
            notBefore = df.format(certificate.notBefore),
            notAfter = df.format(certificate.notAfter),
            signatureAlgorithm = certificate.sigAlgName,
            publicKeyAlgorithm = certificate.publicKey.algorithm,
            publicKeySize = keySize(certificate.publicKey),
            sha256Fingerprint = formatFingerprint(digest("SHA-256", der)),
            version = certificate.version,
            subjectAlternativeNames = certificate.subjectAlternativeNames.orEmpty()
                .mapNotNull { entry ->
                    val type = entry.getOrNull(0)?.toString() ?: return@mapNotNull null
                    val value = entry.getOrNull(1)?.toString() ?: return@mapNotNull null
                    val label = when (type) {
                        "1" -> "EMAIL"
                        "2" -> "DNS"
                        "6" -> "URI"
                        "7" -> "IP"
                        else -> "OTHER:$type"
                    }
                    "$label:$value"
                },
            keyUsage = certificate.keyUsage?.toList()?.mapIndexedNotNull { index, enabled ->
                if (enabled) usageNames.getOrNull(index) else null
            }.orEmpty(),
            isCertificateAuthority = certificate.basicConstraints >= 0,
            chainLength = certificates.size,
        )
    }

    actual fun parsePemKey(pem: String, password: String?): KeyInfo {
        val label = pemLabel(pem)
        val encryptedLabel = label == "ENCRYPTED PRIVATE KEY" || label == "ENCRYPTED EC PRIVATE KEY" ||
            "ENCRYPTED" in label || pem.contains("Proc-Type: 4,ENCRYPTED")
        if (encryptedLabel && password.isNullOrEmpty()) {
            error("私钥已加密，请输入口令后重试")
        }
        val parsed = runCatching { parseKeyWithBouncyCastle(pem, password) }.getOrNull()
        if (parsed != null) return parsed
        if (encryptedLabel) {
            error("无法解密私钥：口令错误或 PEM 已损坏")
        }
        return parseUnencryptedKeyWithJca(pem, label)
    }

    actual fun signJwt(algorithm: String, keyPem: String, data: ByteArray): ByteArray {
        val alg = algorithm.uppercase()
        val privateKey = parsePrivateKeyObject(keyPem)
        val signer = java.security.Signature.getInstance(jwtSignatureAlgorithm(alg, privateKey.algorithm), bcProvider)
        signer.initSign(privateKey)
        signer.update(data)
        val signature = signer.sign()
        return if (alg.startsWith("ES")) derToRawEcdsa(signature, ecdsaSignatureLength(alg)) else signature
    }

    actual fun verifyJwt(algorithm: String, keyPem: String, data: ByteArray, signature: ByteArray): Boolean {
        val alg = algorithm.uppercase()
        val publicKey = parsePublicKeyObject(keyPem)
        val verifier = java.security.Signature.getInstance(jwtSignatureAlgorithm(alg, publicKey.algorithm), bcProvider)
        verifier.initVerify(publicKey)
        verifier.update(data)
        val bytes = if (alg.startsWith("ES")) {
            runCatching { rawToDerEcdsa(signature, ecdsaSignatureLength(alg)) }.getOrNull() ?: return false
        } else {
            signature
        }
        return runCatching { verifier.verify(bytes) }.getOrDefault(false)
    }

    private fun jwtSignatureAlgorithm(alg: String, keyAlgorithm: String = ""): String = when (alg) {
        "RS256" -> "SHA256withRSA"
        "RS384" -> "SHA384withRSA"
        "RS512" -> "SHA512withRSA"
        "ES256" -> "SHA256withECDSA"
        "ES384" -> "SHA384withECDSA"
        "ES512" -> "SHA512withECDSA"
        "EDDSA" -> if (keyAlgorithm.uppercase().contains("448")) "Ed448" else "Ed25519"
        else -> error("不支持的 JWT 算法：$alg")
    }

    /** JWT 约定 ECDSA 签名为定长 R||S，长度按曲线取半段。 */
    private fun ecdsaSignatureLength(alg: String): Int = when (alg) {
        "ES256" -> 64
        "ES384" -> 96
        "ES512" -> 132
        else -> error("不支持的 JWT 算法：$alg")
    }

    private fun parsePrivateKeyObject(pem: String): java.security.PrivateKey {
        val converter = JcaPEMKeyConverter().setProvider(bcProvider)
        return when (val obj = PEMParser(StringReader(pem.trim())).readObject()) {
            is PEMKeyPair -> converter.getKeyPair(obj).private
            is PrivateKeyInfo -> converter.getPrivateKey(obj)
            is PKCS8EncryptedPrivateKeyInfo, is PEMEncryptedKeyPair -> error("签名私钥不能带口令加密，请使用未加密 PKCS#8")
            null -> error("无法解析 PEM 私钥")
            else -> error("不支持的私钥 PEM 类型，请使用 PKCS#8 或 SEC1")
        }
    }

    private fun parsePublicKeyObject(pem: String): java.security.PublicKey {
        val converter = JcaPEMKeyConverter().setProvider(bcProvider)
        return when (val obj = PEMParser(StringReader(pem.trim())).readObject()) {
            is SubjectPublicKeyInfo -> converter.getPublicKey(obj)
            is PEMKeyPair -> converter.getKeyPair(obj).public
            null -> error("无法解析 PEM 公钥")
            else -> error("不支持的公钥 PEM 类型，请使用 X.509 SubjectPublicKeyInfo")
        }
    }

    private fun derToRawEcdsa(der: ByteArray, length: Int): ByteArray {
        val sequence = ASN1Sequence.getInstance(der)
        require(sequence.size() == 2) { "ECDSA 签名结构无效" }
        val r = ASN1Integer.getInstance(sequence.getObjectAt(0)).value
        val s = ASN1Integer.getInstance(sequence.getObjectAt(1)).value
        val half = length / 2
        return bigIntToFixed(r, half) + bigIntToFixed(s, half)
    }

    private fun bigIntToFixed(value: BigInteger, size: Int): ByteArray {
        val raw = value.toByteArray()
        val out = ByteArray(size)
        val body = if (raw.size > size) raw.copyOfRange(raw.size - size, raw.size) else raw
        body.copyInto(out, size - body.size)
        return out
    }

    private fun rawToDerEcdsa(signature: ByteArray, length: Int): ByteArray {
        require(signature.size == length) { "ECDSA 签名长度应为 $length 字节" }
        val half = length / 2
        val r = BigInteger(1, signature.copyOfRange(0, half))
        val s = BigInteger(1, signature.copyOfRange(half, length))
        val elements = arrayOf<ASN1Encodable>(ASN1Integer(r), ASN1Integer(s))
        return DERSequence(elements).encoded
    }

    private fun parseCertificates(input: String): List<X509Certificate> {
        val trimmed = input.trim()
        require(trimmed.isNotEmpty()) { "证书内容为空" }
        val factory = CertificateFactory.getInstance("X.509")
        val blockRegex = Regex("-----BEGIN ([A-Z0-9 ]+)-----([\\s\\S]*?)-----END \\1-----")
        val blocks = blockRegex.findAll(trimmed).toList()
        val certificates = mutableListOf<X509Certificate>()
        if (blocks.isNotEmpty()) {
            blocks.forEach { block ->
                val label = block.groupValues[1].trim()
                val body = block.groupValues[2].filterNot { it.isWhitespace() }
                val der = Base64Codec.decode(body)
                when (label) {
                    "CERTIFICATE", "X509 CERTIFICATE", "TRUSTED CERTIFICATE" -> {
                        certificates += factory.generateCertificate(ByteArrayInputStream(der)) as X509Certificate
                    }
                    "PKCS7", "CMS" -> {
                        certificates += factory.generateCertificates(ByteArrayInputStream(der))
                            .filterIsInstance<X509Certificate>()
                    }
                    else -> error("不支持的 PEM 证书块：$label")
                }
            }
        } else {
            val body = trimmed.filterNot { it.isWhitespace() }
            val der = runCatching { Base64Codec.decode(body) }.getOrElse {
                error("不是有效的 PEM / BASE64 证书")
            }
            val parsed = runCatching {
                factory.generateCertificates(ByteArrayInputStream(der)).filterIsInstance<X509Certificate>()
            }.getOrDefault(emptyList())
            if (parsed.isNotEmpty()) {
                certificates += parsed
            } else {
                certificates += factory.generateCertificate(ByteArrayInputStream(der)) as X509Certificate
            }
        }
        require(certificates.isNotEmpty()) { "未找到 X.509 证书" }
        return certificates
    }

    private fun parseKeyWithBouncyCastle(pem: String, password: String?): KeyInfo? {
        val reader = PEMParser(StringReader(pem))
        val converter = JcaPEMKeyConverter().setProvider(bcProvider)
        var key: Key? = null
        var kind = ""
        var format = pemLabel(pem).ifEmpty { "PEM" }
        while (true) {
            val obj = reader.readObject() ?: break
            when (obj) {
                is PEMKeyPair -> {
                    key = converter.getKeyPair(obj).private
                    kind = "私钥 / Private key"
                    format = legacyFormat(format)
                    break
                }
                is PrivateKeyInfo -> {
                    key = converter.getPrivateKey(obj)
                    kind = "私钥 / Private key"
                    format = "PKCS#8"
                    break
                }
                is SubjectPublicKeyInfo -> {
                    key = converter.getPublicKey(obj)
                    kind = "公钥 / Public key"
                    format = if (format == "RSA PUBLIC KEY") "PKCS#1 (RSA)" else "X.509 SubjectPublicKeyInfo"
                    break
                }
                is PEMEncryptedKeyPair -> {
                    val pass = password?.toCharArray() ?: error("私钥已加密，请输入口令后重试")
                    val decryptor = JcePEMDecryptorProviderBuilder().setProvider(bcProvider).build(pass)
                    key = converter.getKeyPair(obj.decryptKeyPair(decryptor)).private
                    kind = "私钥 / Private key"
                    format = "PEM 加密 (${pemLabel(pem).removePrefix("ENCRYPTED ").ifEmpty { "PKCS#1" }})"
                    break
                }
                is PKCS8EncryptedPrivateKeyInfo -> {
                    val pass = password?.toCharArray() ?: error("私钥已加密，请输入口令后重试")
                    val decryptor = JceOpenSSLPKCS8DecryptorProviderBuilder()
                        .setProvider(bcProvider)
                        .build(pass)
                    key = converter.getPrivateKey(obj.decryptPrivateKeyInfo(decryptor))
                    kind = "私钥 / Private key"
                    format = "PKCS#8 (加密)"
                    break
                }
            }
        }
        val resolved = key ?: return null
        val der: ByteArray = runCatching { pemToDer(pem) }.getOrNull() ?: resolved.encoded
            ?: return null
        return KeyInfo(
            kind = kind,
            algorithm = normalizeAlgorithm(resolved.algorithm),
            format = format,
            keySize = keySize(resolved),
            sha256Fingerprint = formatFingerprint(digest("SHA-256", der)),
        )
    }

    private fun normalizeAlgorithm(name: String): String = when (name.uppercase()) {
        "ECDSA", "EC" -> "EC"
        "ED25519", "ED448" -> name.uppercase()
        else -> name.uppercase()
    }

    private fun parseUnencryptedKeyWithJca(pem: String, label: String): KeyInfo {
        val der = pemToDer(pem)
        if (label == "RSA PRIVATE KEY") {
            val rsa = BcRsaPrivateKey.getInstance(der)
            val spec = RSAPrivateCrtKeySpec(
                rsa.modulus, rsa.publicExponent, rsa.privateExponent,
                rsa.prime1, rsa.prime2, rsa.exponent1, rsa.exponent2, rsa.coefficient,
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
        val isPrivate = "PRIVATE KEY" in label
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
        error("无法解析 PEM 密钥；支持 X.509 SPKI、PKCS#8、EC SEC1 与 PKCS#1 RSA 公私钥")
    }

    private fun legacyFormat(label: String?): String = when {
        label == null -> "PEM"
        "EC PRIVATE KEY" in label -> "SEC1 (EC)"
        "RSA PRIVATE KEY" in label -> "PKCS#1 (RSA)"
        "PRIVATE KEY" in label -> "PKCS#8"
        else -> label
    }

    private fun pemLabel(pem: String): String = pem.lineSequence()
        .firstOrNull { it.trim().startsWith("-----BEGIN ") }
        ?.trim()
        ?.removePrefix("-----BEGIN ")
        ?.removeSuffix("-----")
        ?.trim()
        .orEmpty()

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
        else -> when (key.algorithm.uppercase()) {
            "ED25519" -> 256
            "ED448" -> 456
            else -> key.encoded?.size?.times(8) ?: 0
        }
    }
}
