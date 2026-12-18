package cn.wait.qraft.mobile.ui.tools

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext

data class PickedFile(
    val name: String,
    val bytes: ByteArray,
    val mime: String?,
)

/** 通过 SAF 打开任意文件并读入内存；无需存储权限。读取失败经 [onError] 回传，不静默吞错。 */
@Composable
fun rememberOpenFile(
    onError: (Throwable) -> Unit = {},
    onPicked: (PickedFile?) -> Unit,
): () -> Unit {
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri == null) {
            onPicked(null)
            return@rememberLauncherForActivityResult
        }
        runCatching {
            val resolver = context.contentResolver
            val bytes = resolver.openInputStream(uri)?.use { it.readBytes() } ?: error("无法读取文件")
            val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            } ?: "file"
            val mime = resolver.getType(uri)
            PickedFile(name, bytes, mime)
        }.onSuccess(onPicked).onFailure {
            onError(it)
            onPicked(null)
        }
    }
    return { launcher.launch(arrayOf("*/*")) }
}

/** 通过 SAF 创建文件并写入字节；回调 true 表示已保存。 */
class SaveLauncher internal constructor(
    private val launch: (String, String, ByteArray) -> Unit,
) {
    fun save(name: String, mime: String, bytes: ByteArray) = launch(name, mime, bytes)
}

@Composable
fun rememberSaveFile(onResult: (Boolean) -> Unit = {}): SaveLauncher {
    val context = LocalContext.current
    var pending by remember { mutableStateOf<Pair<String, ByteArray>?>(null) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val request = pending
        pending = null
        if (result.resultCode == Activity.RESULT_OK && request != null) {
            val uri = result.data?.data
            val ok = uri != null && runCatching {
                context.contentResolver.openOutputStream(uri)?.use { it.write(request.second) } ?: error("无法写入")
            }.isSuccess
            onResult(ok)
        } else {
            onResult(false)
        }
    }
    return SaveLauncher { name, mime, bytes ->
        pending = name to bytes
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = mime
            putExtra(Intent.EXTRA_TITLE, name)
        }
        launcher.launch(intent)
    }
}
