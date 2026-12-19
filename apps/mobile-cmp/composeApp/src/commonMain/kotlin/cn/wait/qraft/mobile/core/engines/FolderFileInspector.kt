package cn.wait.qraft.mobile.core.engines

/** 单文件文本指标（与桌面端 folder_analyzer 口径一致）。 */
data class TextMetrics(
    val lines: Long,
    val words: Long,
    val chars: Long,
)

/** 单文件检查结果：类型、魔数、编码、文本指标、SHA-256 与预览。 */
data class FolderFileInspection(
    val fileName: String,
    val ext: String,
    val category: String,
    val magic: String?,
    val sizeBytes: Int,
    val isText: Boolean,
    val encoding: String?,
    val lines: Long?,
    val words: Long?,
    val chars: Long?,
    val sha256: String,
    val preview: List<String>,
)

/**
 * 文件夹分析器的单文件检查引擎（对应桌面端 `folder_analyzer` 的 file 模式）。
 * 口径与 Rust `classify` / `text_metrics` / `inspect` 对齐：扩展名分类、魔数嗅探、
 * NUL 二进制判定、BOM/UTF-8/GBK 解码、CJK 逐字计词与 SHA-256。
 */
object FolderFileInspector {
    const val MAX_INSPECT_BYTES: Int = 64 * 1024 * 1024
    const val PREVIEW_LINES: Int = 30

    private val codeExts = setOf(
        "js", "mjs", "cjs", "ts", "tsx", "jsx", "rs", "py", "go", "java", "kt", "kts",
        "swift", "c", "h", "cpp", "hpp", "cc", "hh", "cs", "rb", "php", "sh", "bash",
        "zsh", "fish", "ps1", "bat", "cmd", "sql", "css", "scss", "less", "html", "htm",
        "vue", "svelte", "json", "json5", "yaml", "yml", "toml", "xml", "proto", "graphql",
        "ini", "cfg", "conf", "env", "gradle", "cmake", "makefile", "dockerfile", "lock",
    )
    private val docTextExts = setOf(
        "txt", "md", "markdown", "rst", "adoc", "log", "csv", "tsv", "tex",
        "gitignore", "editorconfig",
    )
    private val docBinaryExts = setOf(
        "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "epub",
    )
    private val imageExts = setOf(
        "png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "ico", "tiff", "avif",
    )
    private val videoExts = setOf("mp4", "mkv", "avi", "mov", "webm", "flv", "wmv", "m4v")
    private val audioExts = setOf("mp3", "wav", "flac", "aac", "ogg", "m4a", "wma")
    private val archiveExts = setOf(
        "zip", "gz", "tgz", "bz2", "xz", "7z", "rar", "tar", "zst", "jar",
    )
    private val binaryExts = setOf(
        "exe", "dll", "so", "dylib", "bin", "o", "a", "lib", "wasm", "class", "pyc", "pdb",
    )

    fun extensionOf(fileName: String): String {
        val base = fileName.substringAfterLast('/').substringAfterLast('\\')
        val dot = base.lastIndexOf('.')
        if (dot <= 0 || dot == base.lastIndex) return ""
        return base.substring(dot + 1).lowercase()
    }

    fun categoryOf(ext: String): String = when {
        ext in codeExts -> "code"
        ext in docTextExts || ext in docBinaryExts -> "document"
        ext in imageExts -> "image"
        ext in videoExts -> "video"
        ext in audioExts -> "audio"
        ext in archiveExts -> "archive"
        ext in binaryExts -> "binary"
        else -> "other"
    }

    fun isTextExtension(ext: String): Boolean = ext in codeExts || ext in docTextExts

    /** 魔数嗅探，返回格式标签；无法识别返回 null。 */
    fun sniffMagic(bytes: ByteArray): String? = when {
        bytes.startsWithSignature(0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A) -> "png"
        bytes.startsWithSignature(0xFF, 0xD8, 0xFF) -> "jpeg"
        bytes.startsWithSignature(0x47, 0x49, 0x46, 0x38, 0x37, 0x61) ||
            bytes.startsWithSignature(0x47, 0x49, 0x46, 0x38, 0x39, 0x61) -> "gif"
        bytes.startsWithAscii("%PDF-") -> "pdf"
        bytes.startsWithSignature(0x50, 0x4B, 0x03, 0x04) -> "zip"
        bytes.startsWithSignature(0x1F, 0x8B) -> "gzip"
        bytes.startsWithSignature(0x7F, 0x45, 0x4C, 0x46) -> "elf"
        bytes.startsWithSignature(0x4D, 0x5A) -> "pe"
        bytes.startsWithSignature(0xCA, 0xFE, 0xBA, 0xBE) -> "java-class"
        bytes.startsWithAscii("OggS") -> "ogg"
        bytes.startsWithAscii("RIFF") -> "riff"
        bytes.startsWithAscii("SQLite format 3") -> "sqlite"
        else -> null
    }

    fun measureText(text: String): TextMetrics {
        if (text.isEmpty()) return TextMetrics(0, 0, 0)
        var lines = text.count { it == '\n' }.toLong()
        if (!text.endsWith('\n')) lines += 1
        val body = if (text.endsWith('\n')) text.dropLast(1) else text
        var chars = 0L
        var words = 0L
        for (rawLine in body.split('\n')) {
            val line = if (rawLine.endsWith('\r')) rawLine.dropLast(1) else rawLine
            var index = 0
            var inWord = false
            while (index < line.length) {
                val ch = line[index]
                val pair = ch.isHighSurrogate() && index + 1 < line.length && line[index + 1].isLowSurrogate()
                val codePoint = if (pair) {
                    0x10000 + ((ch.code - 0xD800) shl 10) + (line[index + 1].code - 0xDC00)
                } else {
                    ch.code
                }
                chars += 1
                val cjk = codePoint in 0x3400..0x4DBF || codePoint in 0x4E00..0x9FFF || codePoint in 0xF900..0xFAFF
                if (cjk) {
                    words += 1
                    inWord = false
                } else if (!pair && ch.isWhitespace()) {
                    inWord = false
                } else if (!inWord) {
                    inWord = true
                    words += 1
                }
                index += if (pair) 2 else 1
            }
        }
        return TextMetrics(lines, words, chars)
    }

    fun inspect(
        fileName: String,
        bytes: ByteArray,
        maxBytes: Int = MAX_INSPECT_BYTES,
    ): FolderFileInspection {        require(bytes.size <= maxBytes) { "文件超过检查上限（$maxBytes 字节）" }
        val ext = extensionOf(fileName)
        val magic = sniffMagic(bytes)
        val isText = magic == null && bytes.none { it == 0.toByte() }
        var encoding: String? = null
        var metrics: TextMetrics? = null
        var preview = emptyList<String>()
        if (isText) {
            val (text, label) = decodeTextBestEffort(bytes)
            encoding = label
            metrics = measureText(text)
            preview = previewLines(text)
        }
        return FolderFileInspection(
            fileName = fileName,
            ext = ext,
            category = categoryOf(ext),
            magic = magic,
            sizeBytes = bytes.size,
            isText = isText,
            encoding = encoding,
            lines = metrics?.lines,
            words = metrics?.words,
            chars = metrics?.chars,
            sha256 = bytesToHex(PlatformCrypto.digest("SHA-256", bytes)),
            preview = preview,
        )
    }

    /** 预览行与 Rust `str::lines()` 对齐：末尾单个换行不产生额外空行。 */
    private fun previewLines(text: String): List<String> {
        if (text.isEmpty()) return emptyList()
        val lines = text.lines()
        val trimmed = if (text.endsWith('\n') && lines.isNotEmpty() && lines.last().isEmpty()) {
            lines.dropLast(1)
        } else {
            lines
        }
        return trimmed.take(PREVIEW_LINES)
    }

    private fun ByteArray.startsWithSignature(vararg values: Int): Boolean {
        if (size < values.size) return false
        for (index in values.indices) {
            if ((this[index].toInt() and 0xFF) != values[index]) return false
        }
        return true
    }

    private fun ByteArray.startsWithAscii(prefix: String): Boolean {
        val bytes = prefix.encodeToByteArray()
        if (size < bytes.size) return false
        for (index in bytes.indices) {
            if (this[index] != bytes[index]) return false
        }
        return true
    }
}
