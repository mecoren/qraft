package cn.wait.qraft.mobile.ui.settings

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.AppSettings
import cn.wait.qraft.mobile.core.BottomBarStyle
import cn.wait.qraft.mobile.core.HapticStrength
import cn.wait.qraft.mobile.core.PaletteStyleOption
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.ThemeMode
import cn.wait.qraft.mobile.core.ThemeType
import cn.wait.qraft.mobile.core.TopBarStyle
import cn.wait.qraft.mobile.core.barBlurSupported
import cn.wait.qraft.mobile.core.hapticCompatSupported
import cn.wait.qraft.mobile.ui.components.LocalDialogClose
import cn.wait.qraft.mobile.ui.components.MiuixAlertDialog
import cn.wait.qraft.mobile.ui.components.MiuixDialogButton
import cn.wait.qraft.mobile.ui.components.QraftIcons
import cn.wait.qraft.mobile.ui.components.QraftScaffold
import cn.wait.qraft.mobile.ui.components.QraftToolbarIconButton
import cn.wait.qraft.mobile.ui.components.QraftTopBar
import cn.wait.qraft.mobile.ui.components.rememberQraftClick
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.CardDefaults
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.IconButton
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.preference.RadioButtonLocation
import top.yukonga.miuix.kmp.preference.RadioButtonPreference
import top.yukonga.miuix.kmp.preference.SliderPreference
import top.yukonga.miuix.kmp.squircle.squircleBorder
import top.yukonga.miuix.kmp.squircle.squircleClip
import top.yukonga.miuix.kmp.theme.MiuixTheme
import kotlin.math.roundToInt

@Composable
fun ThemeSettingsScreen(state: QraftState, strings: Strings) {
    val settings = state.settings
    var showCustomColor by remember { mutableStateOf(false) }
    var showFontScaleDialog by remember { mutableStateOf(false) }
    var showContentScaleDialog by remember { mutableStateOf(false) }
    var showHapticStrengthDialog by remember { mutableStateOf(false) }
    val systemDark = isSystemInDarkTheme()
    val language = settings.language

    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = strings.t("主题设置", "Theme settings"),
                navigationIcon = {
                    QraftToolbarIconButton(onClick = { state.back() }) {
                        Icon(
                            imageVector = QraftIcons.chevronBackward,
                            contentDescription = strings.t("返回", "Back"),
                            modifier = Modifier.size(24.dp),
                        )
                    }
                },
            )
        },
    ) { padding ->
        PreferenceSpacing(horizontal = 12.dp, spacing = 12.dp) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    top = padding.calculateTopPadding() + 10.dp,
                    bottom = padding.calculateBottomPadding() + 24.dp,
                ),
            ) {
                item {
                    ThemeModeSelector(
                        themeMode = settings.themeMode,
                        systemDark = systemDark,
                        strings = strings,
                        onThemeModeChange = { mode ->
                            state.updateSettings { it.copy(themeMode = mode) }
                        },
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                    )
                }
                item {
                    PreferenceGroup {
                        SwitchListItem(
                            value = settings.themeMode == ThemeMode.System,
                            leadingImageVector = QraftIcons.background,
                            headlineText = strings.t("跟随系统", "Follow system"),
                            onValueChanged = { checked ->
                                state.updateSettings {
                                    it.copy(themeMode = themeModeFollowingSystem(checked, systemDark))
                                }
                            },
                        )
                    }
                }
                item {
                    PreferenceGroup(title = strings.t("外观", "Appearance")) {
                        SwitchListItem(
                            value = settings.materialYou,
                            leadingImageVector = QraftIcons.theme,
                            headlineText = strings.t("系统主题色", "System theme color"),
                            onValueChanged = { checked ->
                                state.updateSettings { it.copy(materialYou = checked) }
                            },
                        )
                        if (!settings.materialYou) {
                            SelectionListItem(
                                title = strings.t("主题颜色", "Theme color"),
                                value = settings.themeType,
                                selections = ThemeType.entries.map { type ->
                                    SelectionItem(type.label(language), type)
                                },
                                leadingImageVector = QraftIcons.highlighterPen,
                                onSelected = { type ->
                                    if (type == ThemeType.Custom) {
                                        showCustomColor = true
                                    } else {
                                        state.updateSettings { it.copy(themeType = type) }
                                    }
                                },
                            )
                            if (settings.themeType != ThemeType.Default) {
                                SelectionListItem(
                                    title = strings.t("调色风格", "Palette style"),
                                    value = settings.paletteStyle,
                                    selections = PaletteStyleOption.entries.mapIndexed { index, option ->
                                        SelectionItem(option.label(language), index)
                                    },
                                    leadingImageVector = QraftIcons.custom,
                                    onSelected = { index ->
                                        state.updateSettings { it.copy(paletteStyle = index) }
                                    },
                                )
                            }
                        }
                        SelectionListItem(
                            title = strings.t("深色主题", "Dark theme"),
                            value = settings.themeMode,
                            selections = listOf(ThemeMode.System, ThemeMode.Dark, ThemeMode.Light).map { mode ->
                                SelectionItem(themeModeLabel(mode, language), mode)
                            },
                            leadingImageVector = QraftIcons.displayBrightness,
                            onSelected = { mode ->
                                state.updateSettings { it.copy(themeMode = mode) }
                            },
                        )
                        if (settings.themeMode != ThemeMode.Light) {
                            SwitchListItem(
                                value = settings.pureBlack,
                                leadingImageVector = QraftIcons.background,
                                headlineText = strings.t("纯黑背景", "Pure black background"),
                                onValueChanged = { checked ->
                                    state.updateSettings { it.copy(pureBlack = checked) }
                                },
                            )
                            SwitchListItem(
                                value = settings.dimImages,
                                leadingImageVector = QraftIcons.eyeProtection,
                                headlineText = strings.t("压暗图片", "Dim images"),
                                onValueChanged = { checked ->
                                    state.updateSettings { it.copy(dimImages = checked) }
                                },
                            )
                        }
                    }
                }
                item {
                    PreferenceGroup(title = strings.t("界面栏", "Bars")) {
                        SelectionListItem(
                            title = strings.t("顶栏样式", "Top bar style"),
                            value = settings.topBarStyle,
                            selections = TopBarStyle.entries.map { style ->
                                SelectionItem(style.label(language), style)
                            },
                            leadingImageVector = QraftIcons.topSplitScreen1,
                            onSelected = { style ->
                                state.updateSettings { it.copy(topBarStyle = style) }
                            },
                        )
                        SelectionListItem(
                            title = strings.t("底栏样式", "Bottom bar style"),
                            value = settings.bottomBarStyle,
                            selections = BottomBarStyle.entries.map { style ->
                                SelectionItem(style.label(language), style)
                            },
                            leadingImageVector = QraftIcons.bottomSplitScreen1,
                            onSelected = { style ->
                                state.updateSettings { it.copy(bottomBarStyle = style) }
                            },
                        )
                        SwitchListItem(
                            value = settings.blurBars && barBlurSupported(),
                            enabled = barBlurSupported(),
                            leadingImageVector = QraftIcons.layers,
                            headlineText = strings.t("栏背景模糊", "Blur bar backgrounds"),
                            supportingText = if (!barBlurSupported()) {
                                strings.t("需要 Android 13 及以上", "Requires Android 13 or later")
                            } else {
                                null
                            },
                            onValueChanged = { checked ->
                                state.updateSettings { it.copy(blurBars = checked) }
                            },
                        )
                    }
                }
                item {
                    PreferenceGroup(title = strings.t("显示比例", "Scale")) {
                        BasicListItem(
                            headlineText = strings.t("字体大小", "Font size"),
                            leadingImageVector = QraftIcons.rename,
                            onClick = { showFontScaleDialog = true },
                        )
                        BasicListItem(
                            headlineText = strings.t("内容大小", "Content size"),
                            leadingImageVector = QraftIcons.screenSize,
                            onClick = { showContentScaleDialog = true },
                        )
                    }
                }
                item {
                    PreferenceGroup(title = strings.t("手势与触感", "Gestures & haptics")) {
                        SwitchListItem(
                            value = settings.predictiveBack,
                            leadingImageVector = QraftIcons.chevronBackward,
                            headlineText = strings.t("预测返回手势", "Predictive back"),
                            onValueChanged = { checked ->
                                state.updateSettings { it.copy(predictiveBack = checked) }
                            },
                        )
                        SwitchListItem(
                            value = settings.hapticFeedback,
                            leadingImageVector = QraftIcons.soundVibration,
                            headlineText = strings.t("触感反馈", "Haptic feedback"),
                            onValueChanged = { checked ->
                                state.updateSettings { it.copy(hapticFeedback = checked) }
                            },
                        )
                        if (settings.hapticFeedback) {
                            SwitchListItem(
                                value = settings.customHaptics,
                                leadingImageVector = QraftIcons.tune,
                                headlineText = strings.t("自定义触感", "Custom haptics"),
                                onValueChanged = { checked ->
                                    state.updateSettings { it.copy(customHaptics = checked) }
                                },
                            )
                            if (settings.customHaptics) {
                                BasicListItem(
                                    headlineText = strings.t("触感强度", "Haptic strength"),
                                    supportingText = settings.hapticStrength.label(language),
                                    leadingImageVector = QraftIcons.hapticIntensity,
                                    onClick = { showHapticStrengthDialog = true },
                                )
                                if (hapticCompatSupported()) {
                                    SwitchListItem(
                                        value = settings.reverseHapticEffects,
                                        leadingImageVector = QraftIcons.rotateLeft,
                                        headlineText = strings.t("触感兼容模式", "Haptic compatibility mode"),
                                        onValueChanged = { checked ->
                                            state.updateSettings { it.copy(reverseHapticEffects = checked) }
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showCustomColor) {
        CustomSeedColorDialog(
            initial = settings.customSeedColor,
            strings = strings,
            onDismiss = { showCustomColor = false },
            onConfirm = { hex ->
                state.updateSettings { it.copy(themeType = ThemeType.Custom, customSeedColor = hex) }
                showCustomColor = false
            },
        )
    }
    if (showFontScaleDialog) {
        SliderDialog(
            data = settings.fontScale,
            title = strings.t("字体大小", "Font size"),
            hint = strings.t("比例", "Scale"),
            strings = strings,
            onDismiss = { showFontScaleDialog = false },
            onConfirm = { value ->
                state.updateSettings { it.copy(fontScale = value) }
                showFontScaleDialog = false
            },
        )
    }
    if (showContentScaleDialog) {
        SliderDialog(
            data = settings.contentScale,
            title = strings.t("内容大小", "Content size"),
            hint = strings.t("比例", "Scale"),
            strings = strings,
            onDismiss = { showContentScaleDialog = false },
            onConfirm = { value ->
                state.updateSettings { it.copy(contentScale = value) }
                showContentScaleDialog = false
            },
        )
    }
    if (showHapticStrengthDialog) {
        HapticStrengthDialog(
            selected = settings.hapticStrength,
            language = language,
            strings = strings,
            onDismiss = { showHapticStrengthDialog = false },
            onSelect = { strength ->
                state.updateSettings { it.copy(hapticStrength = strength) }
                showHapticStrengthDialog = false
            },
        )
    }
}

@Composable
private fun ThemeModeSelector(
    themeMode: ThemeMode,
    systemDark: Boolean,
    strings: Strings,
    onThemeModeChange: (ThemeMode) -> Unit,
    modifier: Modifier = Modifier,
) {
    val effectiveMode = effectiveThemeMode(themeMode, systemDark)
    Box(modifier = modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Row(
            modifier = Modifier.fillMaxWidth().selectableGroup(),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            for (mode in listOf(ThemeMode.Light, ThemeMode.Dark)) {
                ThemeModePreview(
                    dark = mode == ThemeMode.Dark,
                    isSelected = effectiveMode == mode,
                    label = if (mode == ThemeMode.Dark) {
                        strings.t("深色模式", "Dark mode")
                    } else {
                        strings.t("浅色模式", "Light mode")
                    },
                    onClick = { onThemeModeChange(mode) },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

@Composable
private fun ThemeModePreview(
    dark: Boolean,
    isSelected: Boolean,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val performClick = rememberQraftClick(onClick = onClick)
    val selectedScale by animateFloatAsState(
        targetValue = if (isSelected) 1f else 0.97f,
        animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMediumLow),
        label = "theme-preview-scale",
    )
    val borderColor by animateColorAsState(
        targetValue = if (isSelected) MiuixTheme.colorScheme.primary else Color.Transparent,
        label = "theme-preview-border",
    )
    val labelColor by animateColorAsState(
        targetValue = if (isSelected) MiuixTheme.colorScheme.primary else MiuixTheme.colorScheme.onSurfaceSecondary,
        label = "theme-preview-label",
    )
    Card(
        modifier = modifier
            .graphicsLayer {
                scaleX = selectedScale
                scaleY = selectedScale
            }
            .semantics(mergeDescendants = true) {
                role = Role.RadioButton
                selected = isSelected
            },
        cornerRadius = 26.dp,
        insideMargin = PaddingValues(vertical = 6.dp),
        colors = CardDefaults.defaultColors(color = Color.Transparent),
        onClick = performClick,
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .squircleBorder(
                    width = 3.dp,
                    color = borderColor,
                    cornerRadius = 26.dp,
                )
                .padding(6.dp),
        ) {
            ThemeModeIllustration(dark = dark)
        }
        Text(
            text = label,
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            color = labelColor,
            style = MiuixTheme.textStyles.body2,
            fontWeight = FontWeight.Medium,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun ThemeModeIllustration(
    dark: Boolean,
    modifier: Modifier = Modifier,
) {
    Canvas(
        modifier = modifier.fillMaxWidth().aspectRatio(1f).squircleClip(20.dp),
    ) {
        drawRect(
            brush = Brush.verticalGradient(listOf(Color(0xFF406EFF), Color(0xFF55B9FA))),
        )
        val unitX = size.width / 680f
        val unitY = size.height / 680f
        val cornerUnit = minOf(unitX, unitY)
        val panelColor = if (dark) Color.Black.copy(alpha = 0.2f) else Color.White.copy(alpha = 0.2f)
        val lineColor = if (dark) Color.White.copy(alpha = 0.35f) else Color(0xFF285ABC).copy(alpha = 0.6f)
        for (top in listOf(148f, 356f)) {
            drawRoundRect(
                color = panelColor,
                topLeft = Offset(48f * unitX, top * unitY),
                size = Size(584f * unitX, 176f * unitY),
                cornerRadius = CornerRadius(44f * cornerUnit),
            )
            for ((offset, width) in listOf(52f to 460f, 100f to 312f)) {
                drawRoundRect(
                    color = lineColor,
                    topLeft = Offset(112f * unitX, (top + offset) * unitY),
                    size = Size(width * unitX, 24f * unitY),
                    cornerRadius = CornerRadius(12f * cornerUnit),
                )
            }
        }
    }
}

private fun effectiveThemeMode(mode: ThemeMode, systemDark: Boolean): ThemeMode = when (mode) {
    ThemeMode.System -> if (systemDark) ThemeMode.Dark else ThemeMode.Light
    else -> mode
}

private fun themeModeFollowingSystem(followSystem: Boolean, systemDark: Boolean): ThemeMode =
    if (followSystem) ThemeMode.System else effectiveThemeMode(ThemeMode.System, systemDark)

private fun themeModeLabel(mode: ThemeMode, language: AppLanguage): String = when (mode) {
    ThemeMode.System -> if (language == AppLanguage.En) "Follow system" else "跟随系统"
    ThemeMode.Light -> if (language == AppLanguage.En) "Always off" else "总是关闭"
    ThemeMode.Dark -> if (language == AppLanguage.En) "Always on" else "总是开启"
}

@Composable
private fun CustomSeedColorDialog(
    initial: String,
    strings: Strings,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var value by remember(initial) { mutableStateOf(initial.uppercase()) }
    MiuixAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(strings.t("自定义主题颜色", "Custom theme color")) },
        text = {
            Column {
                TextField(
                    value = value,
                    onValueChange = { input ->
                        value = input.filter { ch -> ch in '0'..'9' || ch.lowercaseChar() in 'a'..'f' }
                            .take(6)
                            .uppercase()
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = "6650A4",
                    useLabelAsPlaceholder = true,
                    singleLine = true,
                )
                Text(
                    text = strings.t("输入 6 位十六进制色值，如 6650A4", "Enter a 6-digit hex color, e.g. 6650A4"),
                    style = MiuixTheme.textStyles.footnote2,
                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
        },
        dismissButton = {
            MiuixDialogButton(onClick = onDismiss) { Text(strings.t("取消", "Cancel")) }
        },
        confirmButton = {
            MiuixDialogButton(
                onClick = { onConfirm(value) },
                enabled = value.length == 6,
            ) { Text(strings.t("确定", "OK")) }
        },
    )
}

private fun formatScale(value: Float): String {
    val hundredths = (value * 100f).roundToInt()
    val fraction = (hundredths % 100).toString().padStart(2, '0')
    return "${hundredths / 100}.${fraction}x"
}

@Composable
private fun SliderDialog(
    data: Float,
    title: String,
    hint: String,
    strings: Strings,
    onDismiss: () -> Unit,
    onConfirm: (Float) -> Unit,
) {
    var progress by remember(data) { mutableStateOf(data) }
    MiuixAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        titleActions = {
            IconButton(
                onClick = rememberQraftClick { progress = 1f },
                modifier = Modifier.size(40.dp),
            ) {
                Icon(
                    imageVector = QraftIcons.reset,
                    contentDescription = strings.t("重置", "Reset"),
                    modifier = Modifier.size(24.dp),
                )
            }
        },
        text = {
            Column(Modifier.fillMaxWidth()) {
                SliderPreference(
                    title = hint,
                    value = progress,
                    valueText = formatScale(progress),
                    onValueChange = { progress = it },
                    valueRange = AppSettings.MIN_SCALE..AppSettings.MAX_SCALE,
                    insideMargin = PaddingValues(vertical = 12.dp),
                )
                Text(
                    text = "$hint: ${formatScale(progress)}",
                    modifier = Modifier.fillMaxWidth(),
                    fontSize = 15.sp * progress,
                    textAlign = TextAlign.Center,
                )
            }
        },
        dismissButton = {
            MiuixDialogButton(onClick = onDismiss) { Text(strings.t("取消", "Cancel")) }
        },
        confirmButton = {
            MiuixDialogButton(onClick = { onConfirm(progress) }) { Text(strings.t("确定", "OK")) }
        },
    )
}

@Composable
private fun HapticStrengthDialog(
    selected: HapticStrength,
    language: AppLanguage,
    strings: Strings,
    onDismiss: () -> Unit,
    onSelect: (HapticStrength) -> Unit,
) {
    MiuixAlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(strings.t("触感强度", "Haptic strength")) },
        text = {
            val close = checkNotNull(LocalDialogClose.current)
            Card {
                HapticStrength.entries.forEach { strength ->
                    RadioButtonPreference(
                        title = strength.label(language),
                        selected = selected == strength,
                        onClick = { close { onSelect(strength) } },
                        radioButtonLocation = RadioButtonLocation.End,
                        modifier = Modifier.squircleClip(16.dp),
                    )
                }
            }
        },
        confirmButton = {
            MiuixDialogButton(primary = false, onClick = onDismiss) {
                Text(strings.t("取消", "Cancel"))
            }
        },
    )
}
