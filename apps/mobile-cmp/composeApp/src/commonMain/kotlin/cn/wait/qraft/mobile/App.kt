package cn.wait.qraft.mobile

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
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
                        val forward = screenDepth(targetState) >= screenDepth(initialState)
                        if (forward) {
                            (slideInHorizontally(tween(280, easing = FastOutSlowInEasing)) { it / 4 } +
                                fadeIn(tween(220, easing = FastOutSlowInEasing))) togetherWith
                                (slideOutHorizontally(tween(220, easing = FastOutSlowInEasing)) { -it / 10 } +
                                    fadeOut(tween(180)))
                        } else {
                            (slideInHorizontally(tween(260, easing = FastOutSlowInEasing)) { -it / 5 } +
                                fadeIn(tween(220, easing = FastOutSlowInEasing))) togetherWith
                                (slideOutHorizontally(tween(220, easing = FastOutSlowInEasing)) { it / 6 } +
                                    fadeOut(tween(180)))
                        }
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

/** 页面层级：前进时从右侧进入，返回时从左侧退回。 */
private fun screenDepth(screen: Screen): Int = when (screen) {
    Screen.Home -> 0
    is Screen.Tool -> 1
    Screen.Settings -> 1
    Screen.ThemeSettings, Screen.Extensions, Screen.About, Screen.Changelog -> 2
}
