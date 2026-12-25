package cn.wait.qraft.mobile.ui.tools

import androidx.compose.runtime.Composable

/** 平台文本/字节保存器：把内容写入用户选择的位置（Android 走 SAF，其它平台可替换实现）。 */
class TextSaver internal constructor(
    private val writeBytes: (String, String, ByteArray) -> Unit,
) {
    fun save(name: String, mime: String, text: String) {
        writeBytes(name, mime, text.encodeToByteArray())
    }

    fun saveBytes(name: String, mime: String, bytes: ByteArray) {
        writeBytes(name, mime, bytes)
    }
}

@Composable
expect fun rememberTextSaver(onResult: (Boolean) -> Unit = {}): TextSaver

/** 平台文本文件选择器：读取 UTF-8 文本并回传（文件名与内容）。 */
@Composable
expect fun rememberTextOpener(
    onError: (Throwable) -> Unit = {},
    onOpened: (String, String) -> Unit,
): () -> Unit

/** 平台二进制文件选择结果；[bytes] 已读入内存，[name] 为显示名。 */
class PickedFileData(
    val name: String,
    val bytes: ByteArray,
    val mime: String?,
)

/** 平台二进制文件选择器：读取原始字节并回传，不进行文本解码。 */
@Composable
expect fun rememberFilePicker(
    onError: (Throwable) -> Unit = {},
    maxBytes: Long = 16L * 1024 * 1024,
    onPicked: (PickedFileData?) -> Unit,
): () -> Unit

/** 人类可读的字节大小，用于文件信息卡片。 */
fun formatByteSize(bytes: Int): String = when {
    bytes >= 1024 * 1024 -> {
        val tenths = (bytes.toLong() * 10 / (1024 * 1024)).toInt()
        "${tenths / 10}.${tenths % 10} MB"
    }
    bytes >= 1024 -> {
        val tenths = bytes * 10 / 1024
        "${tenths / 10}.${tenths % 10} KB"
    }
    else -> "$bytes B"
}
