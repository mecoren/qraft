package cn.wait.qraft.mobile.ui.tools

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.InputStream

data class PickedFile(
    val name: String,
    val bytes: ByteArray,
    val mime: String?,
    val uri: String? = null,
)

private data class OpenedDocument(val uri: Uri, val flags: Int)

/** 打开文档并保留原始授权 flags，供需要持久化 URI 的编辑器使用。 */
private class OpenDocumentWithFlags : ActivityResultContract<Array<String>, OpenedDocument?>() {
    override fun createIntent(context: android.content.Context, input: Array<String>): Intent {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
            )
            if (input.size > 1) {
                type = "*/*"
                putExtra(Intent.EXTRA_MIME_TYPES, input)
            } else {
                type = input.firstOrNull() ?: "*/*"
            }
        }
        return intent
    }

    override fun parseResult(resultCode: Int, intent: Intent?): OpenedDocument? {
        if (resultCode != Activity.RESULT_OK) return null
        val data = intent?.data ?: return null
        return OpenedDocument(data, intent.flags)
    }
}

/** 通过 SAF 打开任意文件并读入内存；无需存储权限。读取在 IO 线程执行，失败经 [onError] 回传。 */
@Composable
fun rememberOpenFile(
    onError: (Throwable) -> Unit = {},
    persistable: Boolean = false,
    maxBytes: Long = 64L * 1024 * 1024,
    onPicked: (PickedFile?) -> Unit,
): () -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val launcher = rememberLauncherForActivityResult(OpenDocumentWithFlags()) { document ->
        if (document == null) {
            onPicked(null)
            return@rememberLauncherForActivityResult
        }
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val resolver = context.contentResolver
                    if (persistable) {
                        val mode = document.flags and (
                            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                            )
                        if (mode != 0) {
                            try {
                                resolver.takePersistableUriPermission(document.uri, mode)
                            } catch (_: SecurityException) {
                                // 授权不可持久化时仍可本次读取
                            }
                        }
                    }
                    val bytes = resolver.openInputStream(document.uri)?.use { readLimited(it, maxBytes) }
                        ?: error("无法读取文件")
                    val name = resolver.query(
                        document.uri,
                        arrayOf(OpenableColumns.DISPLAY_NAME),
                        null,
                        null,
                        null,
                    )?.use { cursor ->
                        if (cursor.moveToFirst()) cursor.getString(0) else null
                    } ?: "file"
                    val mime = resolver.getType(document.uri)
                    PickedFile(name, bytes, mime, document.uri.toString())
                }
            }
            result.onSuccess(onPicked).onFailure {
                onError(it)
                onPicked(null)
            }
        }
    }
    return { launcher.launch(arrayOf("*/*")) }
}

private fun readPickedFile(context: android.content.Context, uri: Uri, maxBytes: Long): PickedFile {
    val resolver = context.contentResolver
    val bytes = resolver.openInputStream(uri)?.use { readLimited(it, maxBytes) }
        ?: error("无法读取文件")
    val name = resolver.query(
        uri,
        arrayOf(OpenableColumns.DISPLAY_NAME),
        null,
        null,
        null,
    )?.use { cursor ->
        if (cursor.moveToFirst()) cursor.getString(0) else null
    } ?: "file"
    val mime = resolver.getType(uri)
    return PickedFile(name, bytes, mime, uri.toString())
}

/** 通过 SAF 一次选择多个文件并读入内存（用于图片批量转换）；无需存储权限。 */
@Composable
fun rememberOpenFiles(
    mimeTypes: Array<String> = arrayOf("*/*"),
    onError: (Throwable) -> Unit = {},
    maxBytes: Long = 64L * 1024 * 1024,
    onPicked: (List<PickedFile>) -> Unit,
): () -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isEmpty()) {
            onPicked(emptyList())
            return@rememberLauncherForActivityResult
        }
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching { uris.map { uri -> readPickedFile(context, uri, maxBytes) } }
            }
            result.onSuccess(onPicked).onFailure {
                onError(it)
                onPicked(emptyList())
            }
        }
    }
    return { launcher.launch(mimeTypes) }
}

private fun readLimited(input: InputStream, maxBytes: Long): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    var total = 0L
    while (true) {
        val count = input.read(buffer)
        if (count < 0) break
        total += count
        require(total <= maxBytes) { "文件过大，超过 ${maxBytes / 1024 / 1024} MB 读取上限" }
        out.write(buffer, 0, count)
    }
    return out.toByteArray()
}

/** 通过 SAF 创建文件并写入字节；回调 true 表示已保存。写入在 IO 线程执行。 */
class SaveLauncher internal constructor(
    private val launch: (String, String, ByteArray) -> Unit,
) {
    fun save(name: String, mime: String, bytes: ByteArray) = launch(name, mime, bytes)
}

/** 创建并写入新文档，成功时回传可持久化访问的 URI；用于文本编辑器等需要二次保存的场景。 */
@Composable
fun rememberSaveDocumentFile(onSaved: (Uri?) -> Unit): (String, String, ByteArray) -> Unit {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<Triple<String, String, ByteArray>?>(null) }
    val launcher = rememberLauncherForActivityResult(OpenDocumentWithFlagsForCreate()) { document ->
        val request = pending
        pending = null
        if (document == null || request == null) {
            onSaved(null)
            return@rememberLauncherForActivityResult
        }
        val mode = document.flags and (
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
        if (mode != 0) {
            try {
                context.contentResolver.takePersistableUriPermission(document.uri, mode)
            } catch (_: SecurityException) {
                // 授权不可持久化时仍可本次写入
            }
        }
        scope.launch {
            val ok = withContext(Dispatchers.IO) {
                runCatching {
                    context.contentResolver.openOutputStream(document.uri)?.use { it.write(request.third) }
                        ?: error("无法写入")
                }.isSuccess
            }
            onSaved(if (ok) document.uri else null)
        }
    }
    return { name, mime, bytes ->
        pending = Triple(name, mime, bytes)
        launcher.launch(name to mime)
    }
}

private class OpenDocumentWithFlagsForCreate : ActivityResultContract<Pair<String, String>, OpenedDocument?>() {
    override fun createIntent(context: android.content.Context, input: Pair<String, String>): Intent {
        return Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = input.second
            putExtra(Intent.EXTRA_TITLE, input.first)
            addFlags(
                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                    Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
            )
        }
    }

    override fun parseResult(resultCode: Int, intent: Intent?): OpenedDocument? {
        if (resultCode != Activity.RESULT_OK) return null
        val data = intent?.data ?: return null
        return OpenedDocument(data, intent.flags)
    }
}

@Composable
fun rememberSaveFile(onResult: (Boolean) -> Unit = {}): SaveLauncher {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<Pair<String, ByteArray>?>(null) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val request = pending
        pending = null
        if (result.resultCode == Activity.RESULT_OK && request != null) {
            val uri = result.data?.data
            if (uri == null) {
                onResult(false)
            } else {
                scope.launch {
                    val ok = withContext(Dispatchers.IO) {
                        runCatching {
                            context.contentResolver.openOutputStream(uri)?.use { it.write(request.second) }
                                ?: error("无法写入")
                        }.isSuccess
                    }
                    onResult(ok)
                }
            }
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
