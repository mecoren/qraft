package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import cn.wait.qraft.mobile.ui.theme.Linear
import cn.wait.qraft.mobile.ui.tools.PrimaryButton
import cn.wait.qraft.mobile.ui.tools.SecondaryButton
import top.yukonga.miuix.kmp.basic.Text

/** 破坏性操作确认弹窗：沿用 Linear 面板与胶囊按钮，避免误触清空本地数据。 */
@Composable
fun ConfirmDialog(
    title: String,
    body: String,
    confirmText: String,
    dismissText: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        QraftCard(Modifier.fillMaxWidth(), contentPadding = androidx.compose.foundation.layout.PaddingValues(16.dp)) {
            Text(title, style = Linear.Title, color = Linear.Ink)
            Spacer(Modifier.height(6.dp))
            Text(body, style = Linear.Subtitle, color = Linear.Ink2)
            Spacer(Modifier.height(16.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp, androidx.compose.ui.Alignment.End),
            ) {
                SecondaryButton(dismissText, onDismiss)
                PrimaryButton(confirmText, onConfirm)
            }
        }
    }
}
