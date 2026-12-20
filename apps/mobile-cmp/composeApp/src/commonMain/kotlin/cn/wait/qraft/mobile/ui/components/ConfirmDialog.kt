package cn.wait.qraft.mobile.ui.components

import androidx.compose.runtime.Composable
import top.yukonga.miuix.kmp.basic.Text

/** 破坏性操作确认弹窗：Miuix 原生 WindowDialog，避免误触清空本地数据。 */
@Composable
fun ConfirmDialog(
    title: String,
    body: String,
    confirmText: String,
    dismissText: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    MiuixAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(body) },
        dismissButton = {
            MiuixDialogButton(onClick = onDismiss) { Text(dismissText) }
        },
        confirmButton = {
            MiuixDialogButton(destructive = true, onClick = onConfirm) { Text(confirmText) }
        },
    )
}
