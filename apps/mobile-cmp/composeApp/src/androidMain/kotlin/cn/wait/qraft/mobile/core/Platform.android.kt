package cn.wait.qraft.mobile.core

import android.content.Context
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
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
