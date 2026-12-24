package cn.wait.qraft.mobile

import cn.wait.qraft.mobile.core.engines.Blake3
import org.junit.Assert.assertEquals
import org.junit.Test

class Blake3Test {
    private fun pattern(length: Int): ByteArray = ByteArray(length) { (it % 251).toByte() }

    @Test
    fun matchesOfficialSingleBlockVectors() {
        assertEquals(
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
            Blake3.hashHex(""),
        )
        assertEquals(
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
            Blake3.hashHex("abc"),
        )
        assertEquals(
            "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
            bytesToHex(Blake3.hash(pattern(1))),
        )
    }

    @Test
    fun matchesOfficialChunkAndTreeVectors() {
        val expected = mapOf(
            0 to "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
            1 to "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
            3 to "e1be4d7a8ab5560aa4199eea339849ba8e293d55ca0a81006726d184519e647f",
            63 to "e9bc37a594daad83be9470df7f7b3798297c3d834ce80ba85d6e207627b7db7b",
            64 to "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98",
            65 to "de1e5fa0be70df6d2be8fffd0e99ceaa8eb6e8c93a63f2d8d1c30ecb6b263dee",
            1025 to "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
            2048 to "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a",
            3072 to "b98cb0ff3623be03326b373de6b9095218513e64f1ee2edd2525c7ad1e5cffd2",
            4096 to "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969",
            102400 to "bc3e3d41a1146b069abffad3c0d44860cf664390afce4d9661f7902e7943e085",
        )
        expected.forEach { (length, hash) ->
            assertEquals("length=$length", hash, bytesToHex(Blake3.hash(pattern(length))))
        }
    }

    @Test
    fun extendedOutputMatchesOfficialVector() {
        val expected = "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7" +
            "1cf8107265ecdaf8505b95d8fcec83a98a6a96ea5109d2c179c47a387ffbb4047" +
            "56f6eeae7883b446b70ebb144527c2075ab8ab204c0086bb22b7c93d465efc57f" +
            "8d917f0b385c6df265e77003b85102967486ed57db5c5ca170ba441427ed9afa684e"
        assertEquals(expected, bytesToHex(Blake3.hash(pattern(1024), outLength = 131)))
    }

    @Test
    fun incrementalUpdatesAcrossChunkBoundariesMatchOneShot() {
        val input = pattern(5000)
        val hasher = Blake3.hasher()
        var offset = 0
        val steps = listOf(1, 63, 64, 512, 1024, 7, 2048, 5000)
        for (step in steps) {
            val take = minOf(step, input.size - offset)
            if (take <= 0) break
            hasher.update(input, offset, take)
            offset += take
        }
        if (offset < input.size) hasher.update(input, offset, input.size - offset)
        assertEquals(bytesToHex(Blake3.hash(input)), bytesToHex(hasher.finalize()))
    }

    private fun bytesToHex(bytes: ByteArray): String =
        bytes.joinToString("") { (it.toInt() and 0xFF).toString(16).padStart(2, '0') }
}
