package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role

/**
 * 统一的点击触感包装：触发配置好的 [LocalHapticFeedback] 后执行点击逻辑。
 *
 * 关闭触感时注入的实现本身为 no-op，因此调用方无需重复判断设置。
 */
@Composable
fun rememberQraftClick(enabled: Boolean = true, onClick: () -> Unit): () -> Unit {
    val haptic = LocalHapticFeedback.current
    val currentOnClick by rememberUpdatedState(onClick)
    return remember(haptic, enabled) {
        {
            if (enabled) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            currentOnClick()
        }
    }
}

@Composable
fun Modifier.qraftClickable(
    enabled: Boolean = true,
    role: Role? = null,
    onClick: () -> Unit,
): Modifier = clickable(
    enabled = enabled,
    role = role,
    onClick = rememberQraftClick(enabled = enabled, onClick = onClick),
)

@Composable
fun Modifier.qraftSelectable(
    selected: Boolean,
    enabled: Boolean = true,
    role: Role? = null,
    onClick: () -> Unit,
): Modifier = selectable(
    selected = selected,
    enabled = enabled,
    role = role,
    onClick = rememberQraftClick(enabled = enabled, onClick = onClick),
)

@Composable
fun Modifier.qraftToggleable(
    value: Boolean,
    enabled: Boolean = true,
    role: Role? = null,
    onValueChange: (Boolean) -> Unit,
): Modifier {
    val haptic = LocalHapticFeedback.current
    val currentOnValueChange by rememberUpdatedState(onValueChange)
    return toggleable(
        value = value,
        enabled = enabled,
        role = role,
        onValueChange = { changed ->
            if (enabled) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            currentOnValueChange(changed)
        },
    )
}
