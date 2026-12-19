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
