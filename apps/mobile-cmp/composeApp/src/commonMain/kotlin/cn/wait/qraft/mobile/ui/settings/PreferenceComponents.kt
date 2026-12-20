package cn.wait.qraft.mobile.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.ui.components.rememberQraftClick
import top.yukonga.miuix.kmp.basic.BasicComponent
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.CardDefaults
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.SmallTitle
import top.yukonga.miuix.kmp.glass.GlassDropdownPreference
import top.yukonga.miuix.kmp.preference.ArrowPreference
import top.yukonga.miuix.kmp.preference.SwitchPreference
import top.yukonga.miuix.kmp.theme.MiuixTheme

private val LocalPreferenceInGroup = staticCompositionLocalOf { false }
private val LocalPreferenceHorizontalPadding = staticCompositionLocalOf { 12.dp }
private val LocalPreferenceSpacing = staticCompositionLocalOf { 12.dp }

/** 统一偏好卡片外边距：根页面 12dp/8dp，子页与外观页 16dp/12dp。 */
@Composable
fun PreferenceSpacing(
    horizontal: Dp,
    spacing: Dp,
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(
        LocalPreferenceHorizontalPadding provides horizontal,
        LocalPreferenceSpacing provides spacing,
        content = content,
    )
}

/** 一组共享圆角与裁剪的偏好项，外观为 Miuix 原生卡片。 */
@Composable
fun PreferenceGroup(
    title: String? = null,
    modifier: Modifier = Modifier,
    containerColor: Color = MiuixTheme.colorScheme.surfaceContainer,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier.fillMaxWidth()) {
        title?.let { SmallTitle(text = it) }
        Card(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = LocalPreferenceHorizontalPadding.current)
                .padding(bottom = LocalPreferenceSpacing.current),
            colors = CardDefaults.defaultColors(containerColor),
        ) {
            CompositionLocalProvider(LocalPreferenceInGroup provides true) { content() }
        }
    }
}

@Composable
fun PreferenceCard(
    modifier: Modifier = Modifier,
    containerColor: Color = MiuixTheme.colorScheme.surfaceContainer,
    content: @Composable ColumnScope.() -> Unit,
) {
    if (LocalPreferenceInGroup.current) {
        Column(modifier.fillMaxWidth(), content = content)
    } else {
        PreferenceGroup(modifier = modifier, containerColor = containerColor, content = content)
    }
}

@Composable
internal fun PreferenceLeadingIcon(icon: ImageVector, enabled: Boolean = true) {
    Icon(
        imageVector = icon,
        contentDescription = null,
        modifier = Modifier.padding(end = 8.dp).size(28.dp),
        tint = if (enabled) {
            MiuixTheme.colorScheme.onBackground
        } else {
            MiuixTheme.colorScheme.disabledOnSecondaryVariant
        },
    )
}

public data class SelectionItem<T>(
    val label: String,
    val value: T,
)

@Composable
fun BasicListItem(
    modifier: Modifier = Modifier,
    headlineText: String? = null,
    supportingText: String? = null,
    leadingImageVector: ImageVector? = null,
    trailingContent: (@Composable () -> Unit)? = null,
    enabled: Boolean = true,
    onClick: (() -> Unit)? = null,
) {
    val leading: (@Composable () -> Unit)? = leadingImageVector?.let { icon ->
        { PreferenceLeadingIcon(icon, enabled) }
    }
    val performClick = rememberQraftClick(enabled = enabled) { onClick?.invoke() }
    PreferenceCard(modifier) {
        if (onClick != null && trailingContent == null) {
            ArrowPreference(
                title = headlineText.orEmpty(),
                summary = supportingText,
                enabled = enabled,
                onClick = performClick,
                startAction = leading,
            )
        } else {
            BasicComponent(
                title = headlineText,
                summary = supportingText,
                enabled = enabled,
                onClick = if (onClick != null) performClick else null,
                startAction = leading,
                endActions = trailingContent?.let { trailing -> { trailing() } },
            )
        }
    }
}

@Composable
fun SwitchListItem(
    value: Boolean,
    leadingImageVector: ImageVector? = null,
    headlineText: String,
    supportingText: String? = null,
    enabled: Boolean = true,
    onValueChanged: (Boolean) -> Unit,
) {
    PreferenceCard {
        SwitchPreference(
            enabled = enabled,
            checked = value,
            onCheckedChange = onValueChanged,
            title = headlineText,
            summary = supportingText,
            startAction = leadingImageVector?.let { icon ->
                { PreferenceLeadingIcon(icon, enabled) }
            },
        )
    }
}

@Composable
fun <T> SelectionListItem(
    title: String,
    value: T?,
    selections: List<SelectionItem<T>>,
    onSelected: (T) -> Unit,
    leadingImageVector: ImageVector? = null,
    enabled: Boolean = true,
) {
    val canSelect = enabled && selections.isNotEmpty()
    val selectedIndex = selections.indexOfFirst { it.value == value }
    PreferenceCard {
        GlassDropdownPreference(
            items = selections.map { it.label },
            selectedIndex = selectedIndex,
            backdrop = null,
            modifier = if (canSelect) Modifier else Modifier.semantics(mergeDescendants = true) { disabled() },
            title = title,
            enabled = canSelect,
            startAction = leadingImageVector?.let { icon ->
                { PreferenceLeadingIcon(icon, canSelect) }
            },
            onSelectedIndexChange = { index ->
                selections.getOrNull(index)?.let { item -> onSelected(item.value) }
            },
        )
    }
}
