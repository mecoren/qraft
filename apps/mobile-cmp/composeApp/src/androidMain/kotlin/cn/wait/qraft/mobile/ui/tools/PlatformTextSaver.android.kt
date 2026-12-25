package cn.wait.qraft.mobile.ui.tools

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember

@Composable
actual fun rememberTextSaver(onResult: (Boolean) -> Unit): TextSaver {
    val saver = rememberSaveFile(onResult)
    return remember(saver) {
        TextSaver { name, mime, bytes -> saver.save(name, mime, bytes) }
    }
}

@Composable
actual fun rememberTextOpener(
    onError: (Throwable) -> Unit,
    onOpened: (String, String) -> Unit,
): () -> Unit = rememberOpenFile(
    onError = onError,
    maxBytes = 4L * 1024 * 1024,
) { file ->
    if (file != null) {
        onOpened(file.name, file.bytes.decodeToString(throwOnInvalidSequence = false))
    }
}

@Composable
actual fun rememberFilePicker(
    onError: (Throwable) -> Unit,
    maxBytes: Long,
    onPicked: (PickedFileData?) -> Unit,
): () -> Unit = rememberOpenFile(
    onError = onError,
    maxBytes = maxBytes,
) { file ->
    onPicked(file?.let { PickedFileData(name = it.name, bytes = it.bytes, mime = it.mime) })
}
