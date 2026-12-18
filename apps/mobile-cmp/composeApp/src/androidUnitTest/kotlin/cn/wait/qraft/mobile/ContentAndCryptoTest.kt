package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.APP_CHANGELOG
import cn.wait.qraft.mobile.core.AppInfo
import cn.wait.qraft.mobile.core.engines.ContentHit
import cn.wait.qraft.mobile.core.engines.FolderContentSearch
import cn.wait.qraft.mobile.core.engines.ImageMetadataEngine
import cn.wait.qraft.mobile.core.engines.PasswordEngine
import cn.wait.qraft.mobile.core.engines.PlatformCrypto
import org.bouncycastle.asn1.pkcs.PrivateKeyInfo
import org.bouncycastle.asn1.x509.SubjectPublicKeyInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.security.KeyPairGenerator
import java.util.Base64

class ContentAndCryptoTest {
    @Test
    fun inAppChangelogStartsWithBuildVersion() {
        assertEquals(AppInfo.VERSION_NAME, APP_CHANGELOG.first().version)
        assertEquals(3, APP_CHANGELOG.count { it.version == "1.2.0" || it.version == "1.1.0" || it.version == "1.0.0" })
    }

    @Test
    fun passwordPoolSizeTracksSelectedCharsetsAndAmbiguousFilter() {
        assertEquals(87, PasswordEngine.poolSize())
        assertEquals(36, PasswordEngine.poolSize(lower = true, upper = false, digits = true, symbols = false))
        assertEquals(82, PasswordEngine.poolSize(avoidAmbiguous = true))
        val generated = PasswordEngine.generate(16, lower = true, upper = false, digits = false, symbols = false)
        assertTrue(generated.all { it in 'a'..'z' })
        assertTrue(runCatching { PasswordEngine.generate(8, false, false, false, false) }.isFailure)
    }

    @Test
    fun folderContentSearchMatchesLinesIgnoringCaseAndRespectsLimit() {
        val text = "alpha\nBeta TODO\n" + "x".repeat(260) + "TODO\nqraft qraft"
        val hits = FolderContentSearch.find(text, "todo")
        assertEquals(2, hits.size)
        assertEquals(ContentHit(2, "Beta TODO"), hits[0])
        assertTrue(hits[1].text.endsWith("…"))
        assertEquals(1, FolderContentSearch.find(text, "qraft", limit = 1).size)
        assertTrue(FolderContentSearch.find(text, " ").isEmpty())
    }

    @Test
    fun jpegExifReadsCameraFieldsAndGpsCoordinates() {
        val jpeg = buildExifJpeg()
        val meta = ImageMetadataEngine.inspect(jpeg)
        assertEquals("JPEG", meta.format)
        val details = meta.details.toMap()
        assertEquals("Qraft", details["厂商"])
        assertEquals("47.500000, 8.500000", details["GPS"])
        assertEquals("100.0 m", details["海拔"])
        assertEquals("2026:12:19 12:34:56.000 UTC", details["GPS 时间"])
    }

    @Test
    fun pkcs1RsaKeysAreParsedAndEncryptedPemIsRejectedClearly() {
        val pair = KeyPairGenerator.getInstance("RSA").apply { initialize(1024) }.generateKeyPair()
        val pkcs1Private = PrivateKeyInfo.getInstance(pair.private.encoded).parsePrivateKey().toASN1Primitive().encoded
        val pkcs1Public = SubjectPublicKeyInfo.getInstance(pair.public.encoded).parsePublicKey().toASN1Primitive().encoded

        val privateInfo = PlatformCrypto.parsePemKey(pem("RSA PRIVATE KEY", pkcs1Private))
        assertTrue(privateInfo.kind.contains("私钥"))
        assertEquals("RSA", privateInfo.algorithm)
        assertTrue(privateInfo.format.contains("PKCS#1"))
        assertEquals(1024, privateInfo.keySize)

        val publicInfo = PlatformCrypto.parsePemKey(pem("RSA PUBLIC KEY", pkcs1Public))
        assertTrue(publicInfo.kind.contains("公钥"))
        assertEquals("RSA", publicInfo.algorithm)
        assertTrue(publicInfo.format.contains("PKCS#1"))
        assertEquals(1024, publicInfo.keySize)

        val encrypted = runCatching { PlatformCrypto.parsePemKey(pem("ENCRYPTED PRIVATE KEY", byteArrayOf(1, 2, 3))) }
        assertTrue(encrypted.isFailure)
        assertTrue(encrypted.exceptionOrNull()?.message?.contains("加密") == true)
    }

    private fun pem(label: String, der: ByteArray): String {
        val body = Base64.getMimeEncoder(64, "\n".toByteArray()).encodeToString(der)
        return "-----BEGIN $label-----\n$body\n-----END $label-----"
    }

    private fun buildExifJpeg(): ByteArray {
        val tiff = ByteArrayOutputStream()
        tiff.write("II".toByteArray())
        writeShortLE(tiff, 42)
        writeIntLE(tiff, 8)
        writeShortLE(tiff, 2)
        writeEntry(tiff, 0x010F, 2, 6, 38)
        writeEntry(tiff, 0x8825, 4, 1, 44)
        writeIntLE(tiff, 0)
        tiff.write("Qraft\u0000".toByteArray())

        writeShortLE(tiff, 8)
        writeInline(tiff, 1, 2, 2, "N\u0000".toByteArray())
        writeEntry(tiff, 2, 5, 3, 146)
        writeInline(tiff, 3, 2, 2, "E\u0000".toByteArray())
        writeEntry(tiff, 4, 5, 3, 170)
        writeInline(tiff, 5, 1, 1, byteArrayOf(0))
        writeEntry(tiff, 6, 5, 1, 194)
        writeEntry(tiff, 7, 5, 3, 202)
        writeEntry(tiff, 29, 2, 11, 226)
        writeIntLE(tiff, 0)

        rational(tiff, 47, 1); rational(tiff, 30, 1); rational(tiff, 0, 1)
        rational(tiff, 8, 1); rational(tiff, 30, 1); rational(tiff, 0, 1)
        rational(tiff, 100, 1)
        rational(tiff, 12, 1); rational(tiff, 34, 1); rational(tiff, 56, 1)
        tiff.write("2026:12:19\u0000".toByteArray())

        val body = "Exif\u0000\u0000".encodeToByteArray() + tiff.toByteArray()
        val out = ByteArrayOutputStream()
        out.write(0xFF); out.write(0xD8)
        out.write(0xFF); out.write(0xE1)
        val length = body.size + 2
        out.write((length shr 8) and 0xFF)
        out.write(length and 0xFF)
        out.write(body)
        out.write(0xFF); out.write(0xD9)
        return out.toByteArray()
    }

    private fun rational(out: ByteArrayOutputStream, numerator: Int, denominator: Int) {
        writeIntLE(out, numerator)
        writeIntLE(out, denominator)
    }

    private fun writeEntry(out: ByteArrayOutputStream, tag: Int, type: Int, count: Int, value: Int) {
        writeShortLE(out, tag)
        writeShortLE(out, type)
        writeIntLE(out, count)
        writeIntLE(out, value)
    }

    private fun writeInline(out: ByteArrayOutputStream, tag: Int, type: Int, count: Int, value: ByteArray) {
        writeShortLE(out, tag)
        writeShortLE(out, type)
        writeIntLE(out, count)
        val padded = ByteArray(4)
        value.copyInto(padded, endIndex = minOf(4, value.size))
        out.write(padded)
    }

    private fun writeShortLE(out: ByteArrayOutputStream, value: Int) {
        out.write(value and 0xFF)
        out.write((value shr 8) and 0xFF)
    }

    private fun writeIntLE(out: ByteArrayOutputStream, value: Int) {
        out.write(value and 0xFF)
        out.write((value shr 8) and 0xFF)
        out.write((value shr 16) and 0xFF)
        out.write((value shr 24) and 0xFF)
    }
}
