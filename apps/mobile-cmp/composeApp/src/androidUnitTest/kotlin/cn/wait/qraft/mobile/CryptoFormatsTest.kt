package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Base64

class CryptoFormatsTest {
    @Test
    fun ecSec1PrivateKeyIsParsed() {
        val info = PlatformCrypto.parsePemKey(EC_SEC1_KEY)
        assertTrue(info.kind.contains("私钥"))
        assertEquals("EC", info.algorithm)
        assertEquals(256, info.keySize)
        assertTrue(info.format.contains("SEC1"))
        assertTrue(info.ecCurve!!.contains("P-256"))
        assertTrue(info.ecPublicPoint!!.startsWith("04"))
    }

    @Test
    fun encryptedPkcs8RequiresPassphraseAndDecrypts() {
        val missing = runCatching { PlatformCrypto.parsePemKey(ENCRYPTED_PKCS8_KEY) }
        assertTrue(missing.isFailure)
        assertTrue(missing.exceptionOrNull()?.message?.contains("加密") == true)

        val wrong = runCatching { PlatformCrypto.parsePemKey(ENCRYPTED_PKCS8_KEY, "wrong-pass") }
        assertTrue(wrong.isFailure)

        val info = PlatformCrypto.parsePemKey(ENCRYPTED_PKCS8_KEY, "qraft-pass")
        assertTrue(info.kind.contains("私钥"))
        assertEquals("EC", info.algorithm)
        assertEquals(256, info.keySize)
        assertTrue(info.format.contains("加密"))
    }

    @Test
    fun legacyEncryptedRsaPemDecryptsWithPassphrase() {
        val info = PlatformCrypto.parsePemKey(ENCRYPTED_LEGACY_RSA_KEY, "qraft-pass")
        assertTrue(info.kind.contains("私钥"))
        assertEquals("RSA", info.algorithm)
        assertEquals(2048, info.keySize)
        assertTrue(info.format.contains("加密"))
        assertEquals("65537", info.rsaPublicExponent)
        assertEquals(512, info.rsaModulus!!.length)
    }

    @Test
    fun certificateIncludesExtensionsAndPkcs7Chain() {
        val cert = PlatformCrypto.parseCertificate(CERTIFICATE)
        assertEquals("V3", "V${cert.version}")
        assertTrue(cert.subject.contains("CN=qraft.test"))
        assertTrue(cert.subjectAlternativeNames.contains("DNS:qraft.test"))
        assertTrue(cert.subjectAlternativeNames.contains("IP:127.0.0.1"))
        assertTrue(cert.keyUsage.contains("digitalSignature"))
        assertTrue(cert.keyUsage.contains("keyEncipherment"))
        assertTrue(cert.isCertificateAuthority)
        assertEquals(1, cert.chainLength)
        assertEquals("EC", cert.publicKeyAlgorithm.replace("ECDSA", "EC"))
        assertEquals(256, cert.publicKeySize)
        assertFalse(cert.sha256Fingerprint.isBlank())
        assertTrue(cert.asn1.contains("Sequence"))
        assertTrue(cert.asn1.length > 100)
        assertTrue(cert.subjectKeyIdentifier != null)
        assertTrue(cert.authorityKeyIdentifier != null)

        val pkcs7Base64 = Base64.getEncoder().encodeToString(PKCS7_DER)
        val fromBundle = PlatformCrypto.parseCertificate(pkcs7Base64)
        assertTrue(fromBundle.subject.contains("CN=qraft.test"))
        assertEquals(1, fromBundle.chainLength)
    }

    @Test
    fun certificateDecodesExtendedUsageAndKeyIdentifiers() {
        val cert = PlatformCrypto.parseCertificate(CERT_WITH_EKU)
        assertEquals(listOf("serverAuth", "clientAuth", "codeSigning"), cert.extendedKeyUsage)
        assertTrue(cert.keyUsage.contains("digitalSignature"))
        assertTrue(cert.keyUsage.contains("keyAgreement"))
        assertTrue(cert.isCertificateAuthority)
        assertTrue(cert.subjectKeyIdentifier!!.isNotBlank())
        assertTrue(cert.authorityKeyIdentifier!!.isNotBlank())
        assertTrue(cert.subjectAlternativeNames.contains("DNS:eku.qraft.test"))
        assertTrue(cert.asn1.contains("Sequence"))
    }

    private companion object {
        val CERT_WITH_EKU = """
            -----BEGIN CERTIFICATE-----
            MIIB/DCCAaOgAwIBAgIUE+Qn8ngdsskc/GD5k0FWfZ19eQYwCgYIKoZIzj0EAwIw
            KTEXMBUGA1UEAwwOZWt1LnFyYWZ0LnRlc3QxDjAMBgNVBAoMBVFyYWZ0MB4XDTI2
            MTIyNzA2NTAxMFoXDTM2MTIyNDA2NTAxMFowKTEXMBUGA1UEAwwOZWt1LnFyYWZ0
            LnRlc3QxDjAMBgNVBAoMBVFyYWZ0MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE
            JHyySe3zsuhjWb02r3wU6Mb5nGqmLb3P5Fp/5RI2Z4Avhctz9ArT2SkYhiBqNpg+
            eeXeeV1f6OWWtJW81ZllEaOBqDCBpTAdBgNVHQ4EFgQUJBopVmR4INc1Z8k3CFoi
            ILE8rSswHwYDVR0jBBgwFoAUJBopVmR4INc1Z8k3CFoiILE8rSswDwYDVR0TAQH/
            BAUwAwEB/zAOBgNVHQ8BAf8EBAMCA4gwJwYDVR0lBCAwHgYIKwYBBQUHAwEGCCsG
            AQUFBwMCBggrBgEFBQcDAzAZBgNVHREEEjAQgg5la3UucXJhZnQudGVzdDAKBggq
            hkjOPQQDAgNHADBEAiAyC6+fPWiV4+Ae2FugJ5UtPerZm7P3ozQ/YrGD9pOKiwIg
            P4zM28SEZbYZ73oLEvBKAF49Mlv6FI1fGoG9zlUzxWg=
            -----END CERTIFICATE-----
        """.trimIndent()
        val EC_SEC1_KEY = """
            -----BEGIN EC PRIVATE KEY-----
            MHcCAQEEIB+FciamMylhg+4Wqbq1LAsAJ6bQq57I1vn8tUQwo2luoAoGCCqGSM49
            AwEHoUQDQgAEZ/7NTtZYwVjudYg8ERL+BpKtpLhvBsK/Mu6pt6e1ZqrSvrOCF2Y6
            RBeyT6mOLMiiFavKLHxCFlGoWuRSsF/jyw==
            -----END EC PRIVATE KEY-----
        """.trimIndent()

        val ENCRYPTED_PKCS8_KEY = """
            -----BEGIN ENCRYPTED PRIVATE KEY-----
            MIH0MF8GCSqGSIb3DQEFDTBSMDEGCSqGSIb3DQEFDDAkBBAl1zMbXHRvnlx6MvE8
            gJWJAgIIADAMBggqhkiG9w0CCQUAMB0GCWCGSAFlAwQBKgQQSO675hHi1dAjG+rf
            9b+TcgSBkOj5Q9x0iWdHuTRonwQr6y8x69i/AcBFR1aSpxy1HlNtHIuvmMTl++yR
            1kySaXbgC1xg6qddIuGzoOLE6AhayDyuLURdn1/O4Q8siZY0DGgtHDw56kBJrIR8
            SQLZYRZi1ehOzCGpq033Yae71vnmIKaTrFortgfY0Mu2dO3eSj6sNaK6KMxgzRDE
            dRfk5jnW4A==
            -----END ENCRYPTED PRIVATE KEY-----
        """.trimIndent()

        val ENCRYPTED_LEGACY_RSA_KEY = """
            -----BEGIN RSA PRIVATE KEY-----
            Proc-Type: 4,ENCRYPTED
            DEK-Info: AES-256-CBC,868D5724FBA13D97E0748A59BECE421C

            /WkyrEmke4c5x4+cItkVJOz05XOhd6v8ijktY2qPBeaGQy9JiMCaoRb0/CGB9VVS
            QZ8D8X1OBMvxVdhA8nObckO9z6ErFpJgXIfhc4z3fpt+BvoaK/jCRvtPN2DWHjZz
            iHiiSsJrDKYETBuSKUdsDvuWuLYVLFGktqoggOhOSMlOOQPEqK3rYQrjnhhToJ3z
            R2bX6iHFIt8OsubXTKpTgbFexxkBdxcYdOytA7GLJeWIvFsdeBN4LetsTIkFiPs1
            FWWPfPRxyRz2NJKDSMPxlWDGN7PKdYtFHWwrUCf8+7N70AyIxvxq66m3J1PeblQE
            ympHJhT8FWH4F/0gPC19XzXkQWqJLg3P8G3IHHWpddtg4BNxxeN+NAGKkGjx87By
            vyQxieMeEIkjA8jMXA0hUI9NpxdU8pmKza7GjP6mwmiD75Eq5Pt1IXHy44uuqqot
            QbDcSiCUr5knc/95Jt3n8Aw7CarrKF2+ks41xFhjIG7xEcO5rdqCarvLH1v5nq3y
            nNo0RRG1g2BJYOSv0yrSurg8vM7JYqv7UgqQNamHP2uzejJVWsJ31iJusinj7hVZ
            gMvu7s+A1JlEDWai66FlJB2gAuqGTx39N/56QyV2f8b0p+Qg93B1zajF3WplErQH
            zBQWA+TN2eoqSg2Qx4GZyYX5sQub6QzpTprO9K//3knU/u5NF0viuACQX8X13HP0
            nuG5uL5ZfTaS/CwSp5IlgjrbWqlWcdLLoYuyHdZ2Ch14DQ5MM0psH1X1qJ9qp+Jf
            6IEr8nLBSIq8z1w0x8uraZzxlsEroK/qLOFTscwigRKRgkALgk3P48SyYd4k9oPo
            Ykyq0MnVOXTbKYS4H6meC6yP/1/93uxuFu+3zLdYAR2EcrvyKQcsFMOEY8vEfHO5
            Ue1+IKwRVEwU1LMD4dDVQxl+GB1r+UOvaAioDc2iLH9QlH/GYuOjpg4XQ9dHtaiv
            TmRV2JaBXiGkVRlwt+dVyJQ7/2O7W2HlO4Qrjxq26V8okYevyRzhiwz0r1xqqLSg
            8XCaQto24Mb+9XsQp336iP83uqpFsEGGwLsdc52Vj2L6TIcTaJic4U1vNqDgiOf1
            DTMB6tYe5NBOjuO7FALJmgU5kFbt3UKLPqrjz+3KvoGOg0x8LejJFYTrT4YnUkLi
            OBQCWi1zPsT+UIfG5BL53KFeHmhyQ1coonha8f2p1MZ4/5F/Gakfdrt0Pn9gKAqe
            8pRuPBU9Ebp+s2/wSKq6dF6BQKFu3vp4PxCxc20CulcSf1znR50YkjzLtS86+OVa
            rBkaBoVLZFSS4PnsANBybWBnHIrq6Qs2d55/V7lLxzUINr/c6iMniy4HF4C9yHpi
            3tg7Hu8E5UAhK+2SYw8EJqPe3oyCypJmRmz09scB5ivXD8yN5jE593SCcEt1c4hF
            RpUjC6YB2+otv/8pIcT48PNa5fJYXEgNqs/jGRyCUvSkQaoBCh4dQkKEAlgpUnEr
            9vG+HyJVVys6vlQSAiEU/ShqhIYWLk9G6NBOg+hrqcdVSZ1N8f5qyVfs/JXzI4Ce
            d/aJbPDrHOMgdt5ZjArPdl9gaLc1LBqGvN7BmJoivJC6fOkUVXk+lBL+TZi7ekou
            -----END RSA PRIVATE KEY-----
        """.trimIndent()

        val CERTIFICATE = """
            -----BEGIN CERTIFICATE-----
            MIIByTCCAW+gAwIBAgIUGpfL1O0Qlq8yW69ApNI83mjSXEowCgYIKoZIzj0EAwIw
            JTETMBEGA1UEAwwKcXJhZnQudGVzdDEOMAwGA1UECgwFUXJhZnQwHhcNMjYxMjE4
            MjExNDA0WhcNMzYxMjE1MjExNDA0WjAlMRMwEQYDVQQDDApxcmFmdC50ZXN0MQ4w
            DAYDVQQKDAVRcmFmdDBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABB3Y9x6JNAgc
            FF5l2ys998Zne4VkmYzONthI38Kw6ol15kFvgWMQKZ4a6mJYbEJZUORsDvyR2+2N
            j5ROkAGrbG6jfTB7MB0GA1UdDgQWBBS8OBRdpLKxxqPcY73yGjnLhE2r5DAfBgNV
            HSMEGDAWgBS8OBRdpLKxxqPcY73yGjnLhE2r5DAbBgNVHREEFDASggpxcmFmdC50
            ZXN0hwR/AAABMAsGA1UdDwQEAwIFoDAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49
            BAMCA0gAMEUCIDS/Q7yZt2qN9QZvQswiBjNiZ2PRubNPiaLuM3edNIBAAiEAoFHW
            24ry6edVmlXGlEgL1tS6fn7AABU72tFU5xYLUDk=
            -----END CERTIFICATE-----
        """.trimIndent()

        val PKCS7_DER: ByteArray = Base64.getDecoder().decode(
            "MIIB+AYJKoZIhvcNAQcCoIIB6TCCAeUCAQExADALBgkqhkiG9w0BBwGgggHNMIIByTCCAW+gAwIBAgIUGpfL1O0Qlq8yW69ApNI83mjSXEowCgYIKoZIzj0EAwIwJTETMBEGA1UEAwwKcXJhZnQudGVzdDEOMAwGA1UECgwFUXJhZnQwHhcNMjYxMjE4MjExNDA0WhcNMzYxMjE1MjExNDA0WjAlMRMwEQYDVQQDDApxcmFmdC50ZXN0MQ4wDAYDVQQKDAVRcmFmdDBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABB3Y9x6JNAgcFF5l2ys998Zne4VkmYzONthI38Kw6ol15kFvgWMQKZ4a6mJYbEJZUORsDvyR2+2Nj5ROkAGrbG6jfTB7MB0GA1UdDgQWBBS8OBRdpLKxxqPcY73yGjnLhE2r5DAfBgNVHSMEGDAWgBS8OBRdpLKxxqPcY73yGjnLhE2r5DAbBgNVHREEFDASggpxcmFmdC50ZXN0hwR/AAABMAsGA1UdDwQEAwIFoDAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCIDS/Q7yZt2qN9QZvQswiBjNiZ2PRubNPiaLuM3edNIBAAiEAoFHW24ry6edVmlXGlEgL1tS6fn7AABU72tFU5xYLUDkxAA==",
        )
    }
}
