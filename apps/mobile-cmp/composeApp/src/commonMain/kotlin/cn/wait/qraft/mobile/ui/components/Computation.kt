package cn.wait.qraft.mobile.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * 把输入驱动的重计算移出主线程：按键变化防抖后在 Default 调度器执行，旧任务随 key 变化取消。
 * 计算期间保留上一次结果，避免界面闪烁；首帧为 null。
 */
@Composable
fun <T> rememberComputation(
    debounceMs: Long = 80,
    vararg keys: Any?,
    compute: () -> T,
): T? {
    var value by remember { mutableStateOf<T?>(null) }
    LaunchedEffect(*keys) {
        if (debounceMs > 0) delay(debounceMs)
        val next = withContext(Dispatchers.Default) { compute() }
        value = next
    }
    return value
}
