package cn.wait.qraft.mobile.core.engines

/**
 * 纯 Kotlin BLAKE3（默认 256 位输出，支持任意长度 XOF）。
 *
 * 按 BLAKE3 规范实现 1 KiB 分块与二叉梅克尔树合并；不依赖平台加密库，
 * 可在 commonMain 与 JVM 单测中直接使用。
 */
object Blake3 {
    private const val BLOCK_LEN = 64
    private const val CHUNK_LEN = 1024
    private const val CHUNK_START = 1
    private const val CHUNK_END = 2
    private const val PARENT = 4
    private const val ROOT = 8

    private val IV = intArrayOf(
        0x6A09E667,
        0xBB67AE85.toInt(),
        0x3C6EF372,
        0xA54FF53A.toInt(),
        0x510E527F,
        0x9B05688C.toInt(),
        0x1F83D9AB,
        0x5BE0CD19,
    )

    private val MSG_PERMUTATION = intArrayOf(2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8)

    fun hash(input: ByteArray, outLength: Int = 32): ByteArray {
        require(outLength >= 0) { "输出长度不能为负数" }
        val hasher = Hasher(IV, 0)
        hasher.update(input, 0, input.size)
        return hasher.finalize(outLength)
    }

    fun hasher(): Hasher = Hasher(IV, 0)

    fun hashHex(text: String, uppercase: Boolean = false): String {
        val hex = bytesToHex(hash(text.encodeToByteArray()))
        return if (uppercase) hex.uppercase() else hex
    }

    private class ChunkState(
        val keyWords: IntArray,
        val chunkCounter: Long,
        val flags: Int,
    ) {
        var chainingValue: IntArray = keyWords.copyOf()
        private val block = ByteArray(BLOCK_LEN)
        var blockLen: Int = 0
        var blocksCompressed: Int = 0

        fun length(): Int = blocksCompressed * BLOCK_LEN + blockLen

        private fun startFlag(): Int = if (blocksCompressed == 0) CHUNK_START else 0

        fun update(input: ByteArray, offset: Int, length: Int) {
            var position = offset
            val end = offset + length
            while (position < end) {
                if (blockLen == BLOCK_LEN) {
                    val words = IntArray(16)
                    loadWords(block, BLOCK_LEN, words)
                    val compressed = compress(chainingValue, words, chunkCounter, BLOCK_LEN, flags or startFlag())
                    chainingValue = compressed.copyOfRange(0, 8)
                    blocksCompressed++
                    block.fill(0)
                    blockLen = 0
                }
                val take = minOf(BLOCK_LEN - blockLen, end - position)
                input.copyInto(block, blockLen, position, position + take)
                blockLen += take
                position += take
            }
        }

        fun output(): Output {
            val words = IntArray(16)
            loadWords(block, blockLen, words)
            return Output(
                inputChainingValue = chainingValue.copyOf(),
                blockWords = words,
                counter = chunkCounter,
                blockLen = blockLen,
                flags = flags or startFlag() or CHUNK_END,
            )
        }
    }

    private class Output(
        val inputChainingValue: IntArray,
        val blockWords: IntArray,
        val counter: Long,
        val blockLen: Int,
        val flags: Int,
    ) {
        fun chainingValue(): IntArray =
            compress(inputChainingValue, blockWords, counter, blockLen, flags).copyOfRange(0, 8)

        fun rootOutputBytes(outLength: Int): ByteArray {
            val out = ByteArray(outLength)
            var outputBlockCounter = 0L
            var offset = 0
            while (offset < outLength) {
                val words = compress(
                    inputChainingValue,
                    blockWords,
                    outputBlockCounter,
                    blockLen,
                    flags or ROOT,
                )
                for (word in words) {
                    for (shift in 0 until 32 step 8) {
                        if (offset >= outLength) break
                        out[offset++] = ((word ushr shift) and 0xFF).toByte()
                    }
                    if (offset >= outLength) break
                }
                outputBlockCounter++
            }
            return out
        }
    }

    class Hasher internal constructor(private val keyWords: IntArray, private val flags: Int) {
        private var chunkState = ChunkState(keyWords, 0L, flags)
        private val cvStack = ArrayList<IntArray>(54)

        fun update(input: ByteArray, offset: Int = 0, length: Int = input.size - offset) {
            var position = offset
            val end = offset + length
            while (position < end) {
                if (chunkState.length() == CHUNK_LEN) {
                    val chunkCv = chunkState.output().chainingValue()
                    val totalChunks = chunkState.chunkCounter + 1
                    addChunkChainingValue(chunkCv, totalChunks)
                    chunkState = ChunkState(keyWords, totalChunks, flags)
                }
                val take = minOf(CHUNK_LEN - chunkState.length(), end - position)
                chunkState.update(input, position, take)
                position += take
            }
        }

        private fun addChunkChainingValue(newCv: IntArray, totalChunks: Long) {
            var cv = newCv
            var chunks = totalChunks
            while (chunks and 1L == 0L) {
                val left = cvStack.removeAt(cvStack.lastIndex)
                cv = parentOutput(left, cv, keyWords, flags).chainingValue()
                chunks = chunks shr 1
            }
            cvStack.add(cv)
        }

        fun finalize(outLength: Int = 32): ByteArray {
            require(outLength >= 0) { "输出长度不能为负数" }
            var output = chunkState.output()
            var remaining = cvStack.size
            while (remaining > 0) {
                remaining--
                output = parentOutput(cvStack[remaining], output.chainingValue(), keyWords, flags)
            }
            return output.rootOutputBytes(outLength)
        }
    }

    private fun parentOutput(left: IntArray, right: IntArray, keyWords: IntArray, flags: Int): Output {
        val blockWords = IntArray(16)
        left.copyInto(blockWords, 0, 0, 8)
        right.copyInto(blockWords, 8, 0, 8)
        return Output(keyWords, blockWords, 0L, BLOCK_LEN, flags or PARENT)
    }

    private fun loadWords(block: ByteArray, blockLen: Int, out: IntArray) {
        for (i in 0 until 16) {
            val offset = i * 4
            val b0 = if (offset < blockLen) block[offset].toInt() and 0xFF else 0
            val b1 = if (offset + 1 < blockLen) block[offset + 1].toInt() and 0xFF else 0
            val b2 = if (offset + 2 < blockLen) block[offset + 2].toInt() and 0xFF else 0
            val b3 = if (offset + 3 < blockLen) block[offset + 3].toInt() and 0xFF else 0
            out[i] = b0 or (b1 shl 8) or (b2 shl 16) or (b3 shl 24)
        }
    }

    private fun compress(
        chainingValue: IntArray,
        blockWords: IntArray,
        counter: Long,
        blockLen: Int,
        flags: Int,
    ): IntArray {
        val state = IntArray(16)
        chainingValue.copyInto(state, 0, 0, 8)
        state[8] = IV[0]
        state[9] = IV[1]
        state[10] = IV[2]
        state[11] = IV[3]
        state[12] = counter.toInt()
        state[13] = (counter ushr 32).toInt()
        state[14] = blockLen
        state[15] = flags
        val m = blockWords.copyOf()
        val permuted = IntArray(16)
        for (round in 0 until 7) {
            g(state, 0, 4, 8, 12, m[0], m[1])
            g(state, 1, 5, 9, 13, m[2], m[3])
            g(state, 2, 6, 10, 14, m[4], m[5])
            g(state, 3, 7, 11, 15, m[6], m[7])
            g(state, 0, 5, 10, 15, m[8], m[9])
            g(state, 1, 6, 11, 12, m[10], m[11])
            g(state, 2, 7, 8, 13, m[12], m[13])
            g(state, 3, 4, 9, 14, m[14], m[15])
            if (round < 6) {
                for (i in 0 until 16) permuted[i] = m[MSG_PERMUTATION[i]]
                for (i in 0 until 16) m[i] = permuted[i]
            }
        }
        for (i in 0 until 8) {
            state[i] = state[i] xor state[i + 8]
            state[i + 8] = state[i + 8] xor chainingValue[i]
        }
        return state
    }

    private fun g(state: IntArray, a: Int, b: Int, c: Int, d: Int, mx: Int, my: Int) {
        state[a] = state[a] + state[b] + mx
        state[d] = rotateRight(state[d] xor state[a], 16)
        state[c] = state[c] + state[d]
        state[b] = rotateRight(state[b] xor state[c], 12)
        state[a] = state[a] + state[b] + my
        state[d] = rotateRight(state[d] xor state[a], 8)
        state[c] = state[c] + state[d]
        state[b] = rotateRight(state[b] xor state[c], 7)
    }

    private fun rotateRight(value: Int, bits: Int): Int = (value ushr bits) or (value shl (32 - bits))
}
