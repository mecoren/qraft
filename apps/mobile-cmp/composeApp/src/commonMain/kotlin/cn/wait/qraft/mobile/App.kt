package cn.wait.qraft.mobile

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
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
import cn.wait.qraft.mobile.ui.theme.QraftTheme
import cn.wait.qraft.mobile.ui.tools.ToolScreen
import cn.wait.qraft.mobile.ui.theme.Linear

@Composable
fun App() {
    val state = remember { QraftState(platformStore()) }
    val strings = remember(state.settings.language) { Strings(state.settings.language) }

    QraftTheme(state.settings) {
        CompositionLocalProvider(LocalStrings provides strings) {
            cn.wait.qraft.mobile.core.PlatformBackHandler(enabled = state.screens.size > 1) {
                state.back()
            }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Linear.Canvas)
                    .windowInsetsPadding(WindowInsets.safeDrawing),
            ) {
                AnimatedContent(
                    targetState = state.current,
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
                        Screen.About -> AboutScreen(state, strings)
                        Screen.Changelog -> ChangelogScreen(state, strings)
                        Screen.Extensions -> ExtensionsScreen(state, strings)
                    }
                }
            }
        }
    }
}
