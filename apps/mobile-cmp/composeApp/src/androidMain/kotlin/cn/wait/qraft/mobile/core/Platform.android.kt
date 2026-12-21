package cn.wait.qraft.mobile.core

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import cn.wait.qraft.mobile.AndroidRuntime
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.collect
import top.yukonga.miuix.kmp.material.isRuntimeShaderSupported

actual fun platformStore(): KeyValueStore = object : KeyValueStore {
    private val prefs = AndroidRuntime.appContext.getSharedPreferences("qraft_mobile", Context.MODE_PRIVATE)

    override fun getString(key: String): String? = prefs.getString(key, null)

    override fun putString(key: String, value: String?) {
        prefs.edit().apply {
            if (value == null) remove(key) else putString(key, value)
        }.apply()
    }
}

@Composable
actual fun PlatformBackHandler(
    enabled: Boolean,
    predictiveBack: Boolean,
    onBackProgress: (Float) -> Unit,
    onBack: () -> Unit,
) {
    val predictive = enabled && backNavigationMode(predictiveBack) == BackNavigationMode.Predictive
    PredictiveBackHandler(enabled = predictive) { progress ->
        try {
            progress.collect { event -> onBackProgress(event.progress) }
            onBack()
        } catch (error: CancellationException) {
            onBackProgress(0f)
            throw error
        } finally {
            onBackProgress(0f)
        }
    }
    BackHandler(enabled = enabled && !predictive, onBack = onBack)
}

@Composable
actual fun PlatformAppearance(dark: Boolean) {
    val view = LocalView.current
    if (view.isInEditMode) return
    SideEffect {
        val window = (view.context as? Activity)?.window ?: return@SideEffect
        @Suppress("DEPRECATION")
        window.statusBarColor = Color.TRANSPARENT
        @Suppress("DEPRECATION")
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= 29) {
            @Suppress("DEPRECATION")
            run {
                window.isStatusBarContrastEnforced = false
                window.isNavigationBarContrastEnforced = false
            }
        }
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }
}

actual fun barBlurSupported(): Boolean = Build.VERSION.SDK_INT >= 33 && isRuntimeShaderSupported()

actual fun hapticCompatSupported(): Boolean = Build.VERSION.SDK_INT >= 29

@Composable
actual fun rememberConfiguredHapticFeedback(settings: AppSettings): HapticFeedback {
    val context = LocalContext.current
    val system = LocalHapticFeedback.current
    val sdkInt = Build.VERSION.SDK_INT
    return remember(
        context,
        system,
        sdkInt,
        settings.hapticFeedback,
        settings.customHaptics,
        settings.hapticStrength,
        settings.reverseHapticEffects,
    ) {
        object : HapticFeedback {
            override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
                when (settings.hapticMode(sdkInt)) {
                    HapticMode.Off -> Unit
                    HapticMode.System -> system.performHapticFeedback(hapticFeedbackType)
                    HapticMode.Custom -> {
                        val vibrator = context.currentVibrator()
                        if (vibrator?.hasVibrator() != true) {
                            system.performHapticFeedback(hapticFeedbackType)
                            return
                        }
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                            val effect = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                                VibrationEffect.createPredefined(
                                    settings.hapticStrength.predefinedEffect(settings.reverseHapticEffects),
                                )
                            } else {
                                VibrationEffect.createOneShot(
                                    settings.hapticStrength.durationMs,
                                    VibrationEffect.DEFAULT_AMPLITUDE,
                                )
                            }
                            vibrator.vibrate(effect)
                        }
                    }
                }
            }
        }
    }
}

private fun Context.currentVibrator(): Vibrator? =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        val manager = getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager
        manager?.defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
    }
