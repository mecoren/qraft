package cn.wait.qraft.mobile

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import cn.wait.qraft.mobile.core.HomeTab
import cn.wait.qraft.mobile.core.LocalStrings
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Screen
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.platformStore
import cn.wait.qraft.mobile.ui.home.HomeScreen
import cn.wait.qraft.mobile.ui.settings.AboutScreen
import cn.wait.qraft.mobile.ui.settings.ChangelogScreen
import cn.wait.qraft.mobile.ui.settings.ExtensionsScreen
import cn.wait.qraft.mobile.ui.settings.SettingsScreen
import cn.wait.qraft.mobile.ui.settings.ThemeSettingsScreen
import cn.wait.qraft.mobile.ui.theme.Linear
import cn.wait.qraft.mobile.ui.theme.QraftTheme
import cn.wait.qraft.mobile.ui.tools.ToolScreen

@Composable
fun App() {
    val state = remember { QraftState(platformStore()) }
    val strings = remember(state.settings.language) { Strings(state.settings.language) }
    var backProgress by remember { mutableStateOf(0f) }

    QraftTheme(state.settings) {
        CompositionLocalProvider(LocalStrings provides strings) {
            cn.wait.qraft.mobile.core.PlatformBackHandler(
                enabled = state.screens.size > 1 || state.activeTab != HomeTab.Home,
                predictiveBack = state.settings.predictiveBack,
                onBackProgress = { backProgress = it.coerceIn(0f, 1f) },
            ) {
                if (state.screens.size > 1) {
                    state.back()
                } else {
                    state.activeTab = HomeTab.Home
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Linear.Canvas),
            ) {
                AnimatedContent(
                    targetState = state.current,
                    modifier = Modifier.graphicsLayer {
                        val progress = backProgress
                        translationX = progress * size.width * 0.12f
                        scaleX = 1f - progress * 0.02f
                        scaleY = 1f - progress * 0.02f
                        alpha = 1f - progress * 0.08f
                    },
                    transitionSpec = {
                        (slideInHorizontally { it / 5 } + fadeIn()) togetherWith
                            (slideOutHorizontally { -it / 8 } + fadeOut())
                    },
                    label = "screen",
                ) { screen ->
                    when (screen) {
                        Screen.Home -> HomeScreen(
                            state = state,
                            strings = strings,
                            onOpenTool = state::openTool,
                        )
                        is Screen.Tool -> ToolScreen(
                            state = state,
                            strings = strings,
                            toolId = screen.id,
                        )
                        Screen.Settings -> SettingsScreen(state, strings)
                        Screen.ThemeSettings -> ThemeSettingsScreen(state, strings)
                        Screen.About -> AboutScreen(state, strings)
                        Screen.Changelog -> ChangelogScreen(state, strings)
                        Screen.Extensions -> ExtensionsScreen(state, strings)
                    }
                }
            }
        }
    }
}
