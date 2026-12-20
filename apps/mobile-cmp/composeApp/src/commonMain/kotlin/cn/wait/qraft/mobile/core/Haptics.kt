package cn.wait.qraft.mobile.core

import androidx.compose.runtime.Composable
import androidx.compose.ui.hapticfeedback.HapticFeedback

/** 触感反馈实际执行模式：关闭、系统默认或按应用配置自定义强度。 */
enum class HapticMode { Off, System, Custom }

/**
 * 根据用户设置与系统版本选择触感模式。
 *
 * 关闭总开关后所有触感静默；未开启自定义触感或 API < 26 时走系统反馈；
 * 其余情况按用户选择的强度与反向效果直接驱动 Vibrator。
 */
fun AppSettings.hapticMode(sdkInt: Int): HapticMode = when {
    !hapticFeedback -> HapticMode.Off
    !customHaptics || sdkInt < 26 -> HapticMode.System
    else -> HapticMode.Custom
}

/** 系统返回处理模式：开启预测返回时由手势进度驱动转场，否则沿用传统返回回调。 */
enum class BackNavigationMode { Legacy, Predictive }

fun backNavigationMode(predictiveBack: Boolean): BackNavigationMode =
    if (predictiveBack) BackNavigationMode.Predictive else BackNavigationMode.Legacy

/** 注入到 `LocalHapticFeedback` 的配置化实现，供 Miuix 控件与自定义点击共用。 */
@Composable
expect fun rememberConfiguredHapticFeedback(settings: AppSettings): HapticFeedback
