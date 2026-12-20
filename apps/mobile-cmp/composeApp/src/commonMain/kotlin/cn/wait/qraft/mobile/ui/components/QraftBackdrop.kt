package cn.wait.qraft.mobile.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import top.yukonga.miuix.kmp.blur.Backdrop

/**
 * 页面级背景记录器：把内容层录制成离屏图层，供 OS4 顶/底栏的玻璃材质采样。
 */
interface QraftBarBackdrop {
    val rawBackdrop: Backdrop

    fun recordModifier(): Modifier

    @Composable
    fun blurModifier(shape: Shape): Modifier

    @Composable
    fun progressiveBlurModifier(shape: Shape): Modifier
}

/** Android 13+ 且运行时着色器可用时创建背景记录器，否则返回 null（降级为纯色背景）。 */
@Composable
expect fun rememberQraftBarBackdrop(enabled: Boolean): QraftBarBackdrop?
