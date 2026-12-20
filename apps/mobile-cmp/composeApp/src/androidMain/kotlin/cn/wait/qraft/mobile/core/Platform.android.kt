package cn.wait.qraft.mobile.core

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import cn.wait.qraft.mobile.AndroidRuntime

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
actual fun PlatformBackHandler(enabled: Boolean, onBack: () -> Unit) {
    BackHandler(enabled = enabled, onBack = onBack)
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

actual fun barBlurSupported(): Boolean = Build.VERSION.SDK_INT >= 33

actual fun hapticCompatSupported(): Boolean = Build.VERSION.SDK_INT >= 29

@Composable
actual fun rememberQraftHapticController(): QraftHapticController {
    val context = LocalContext.current
    val fallback = LocalHapticFeedback.current
    return remember(context, fallback) {
        object : QraftHapticController {
            override fun perform(strength: HapticStrength, customHaptics: Boolean, reverseHaptics: Boolean) {
                if (!customHaptics || Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
                    fallback.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    return
                }
                val vibrator = context.currentVibrator()
                if (vibrator?.hasVibrator() != true) {
                    fallback.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    return
                }
                val effect = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    VibrationEffect.createPredefined(strength.predefinedEffect(reverseHaptics))
                } else {
                    VibrationEffect.createOneShot(strength.durationMs, VibrationEffect.DEFAULT_AMPLITUDE)
                }
                vibrator.vibrate(effect)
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
