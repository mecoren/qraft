package cn.wait.qraft.mobile.ui.tools

import androidx.compose.runtime.Composable

/** 平台文本保存器：把 UTF-8 文本写入用户选择的位置（Android 走 SAF，其它平台可替换实现）。 */
class TextSaver internal constructor(
    private val saveBytes: (String, String, ByteArray) -> Unit,
) {
    fun save(name: String, mime: String, text: String) {
        saveBytes(name, mime, text.encodeToByteArray())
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
