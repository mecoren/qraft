package cn.wait.qraft.mobile.ui.tools

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.LocalStrings
import cn.wait.qraft.mobile.core.localizeError
import cn.wait.qraft.mobile.ui.components.CodeArea
import cn.wait.qraft.mobile.ui.components.LinearInput
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.qraftClickable
import cn.wait.qraft.mobile.ui.components.qraftSelectable
import cn.wait.qraft.mobile.ui.components.qraftPressScale
import cn.wait.qraft.mobile.ui.components.qraftToggleable
import cn.wait.qraft.mobile.ui.components.rememberQraftClick
import cn.wait.qraft.mobile.ui.theme.Linear
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun tr(zh: String, en: String): String = LocalStrings.current.t(zh, en)

@Composable
fun ToolConfig(
    title: String = tr("配置", "Configuration"),
    content: @Composable ColumnScope.() -> Unit,
) {
    QraftCard(Modifier.fillMaxWidth().padding(bottom = 12.dp)) {
        Text(
            text = title,
            style = Linear.MetaSmall,
            color = Linear.Ink3,
            modifier = Modifier.padding(bottom = 4.dp),
        )
        content()
    }
}

@Composable
fun ConfigLine(
    label: String,
    content: @Composable () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = label,
            style = Linear.MetaSmall,
            color = Linear.Ink2,
            modifier = Modifier.width(80.dp),
        )
        Box(Modifier.weight(1f)) { content() }
    }
}

/**
 * 编辑面板：26px 标题栏（标题 + 动作）+ 等宽文本区。
 *
 * 外壳沿用 surface-1、14pt 圆角、发丝描边；内部不再嵌套卡片。
 */
@Composable
fun EditorPanel(
    title: String,
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    readOnly: Boolean = false,
    minLines: Int = 7,
    maxLines: Int = 12,
    monospace: Boolean = true,
    actions: (@Composable RowScope.() -> Unit)? = null,
) {
    QraftCard(
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(0.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(30.dp)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = title,
                style = Linear.Meta,
                color = Linear.Ink2,
                modifier = Modifier.weight(1f),
            )
            actions?.invoke(this)
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(Linear.Hairline))
        CodeArea(
            value = value,
            onValueChange = onValueChange,
            placeholder = placeholder,
            readOnly = readOnly,
            minLines = minLines,
            maxLines = maxLines,
            monospace = monospace,
        )
    }
}

@Composable
fun CopyAction(text: String) {
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    val interactionSource = remember { MutableInteractionSource() }
    val feedbackScale by animateFloatAsState(
        targetValue = if (copied) 1.08f else 1f,
        animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMedium),
        label = "copy-feedback-scale",
    )
    val feedbackColor by animateColorAsState(
        targetValue = if (copied) Linear.Ok else if (text.isNotEmpty()) Linear.AccentInk else Linear.Ink3,
        label = "copy-feedback-color",
    )
    LaunchedEffect(copied) {
        if (copied) {
            delay(1200)
            copied = false
        }
    }
    Row(
        modifier = Modifier
            .qraftPressScale(interactionSource)
            .graphicsLayer {
                scaleX = feedbackScale
                scaleY = feedbackScale
            }
            .clip(Linear.ChipShape)
            .qraftClickable(
                enabled = text.isNotEmpty(),
                role = Role.Button,
                interactionSource = interactionSource,
            ) {
                clipboard.setText(AnnotatedString(text))
                copied = true
            }
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (copied) {
            QIcon(QIconKind.Check, Linear.Ok, size = 13.dp)
            Spacer(Modifier.width(3.dp))
        }
        Text(
            text = if (copied) tr("已复制", "Copied") else tr("复制", "Copy"),
            style = Linear.Meta,
            color = feedbackColor,
        )
    }
}

@Composable
fun ClearAction(onClick: () -> Unit) {
    val description = tr("清空", "Clear")
    val interactionSource = remember { MutableInteractionSource() }
    QIcon(
        kind = QIconKind.Close,
        tint = Linear.Ink2,
        size = 16.dp,
        modifier = Modifier
            .qraftPressScale(interactionSource, pressedScale = 0.9f)
            .clip(Linear.ChipShape)
            .qraftClickable(role = Role.Button, interactionSource = interactionSource, onClick = onClick)
            .semantics { contentDescription = description }
            .padding(8.dp),
    )
}

/** 唯一主按钮：Miuix 主色按钮，全屏最多一处。 */
@Composable
fun PrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val performClick = rememberQraftClick(enabled = enabled, onClick = onClick)
    top.yukonga.miuix.kmp.basic.Button(
        onClick = performClick,
        modifier = modifier,
        enabled = enabled,
        minHeight = 44.dp,
        insideMargin = PaddingValues(horizontal = 20.dp, vertical = 10.dp),
        colors = top.yukonga.miuix.kmp.basic.ButtonDefaults.buttonColorsPrimary(),
    ) {
        Text(
            text = text,
            style = Linear.BodyMedium,
        )
    }
}

/** 次级按钮：Miuix 默认按钮外观，用于取消、导出等辅助动作。 */
@Composable
fun SecondaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val performClick = rememberQraftClick(enabled = enabled, onClick = onClick)
    top.yukonga.miuix.kmp.basic.Button(
        onClick = performClick,
        modifier = modifier,
        enabled = enabled,
        minHeight = 44.dp,
        insideMargin = PaddingValues(horizontal = 20.dp, vertical = 10.dp),
        colors = top.yukonga.miuix.kmp.basic.ButtonDefaults.buttonColors(),
    ) {
        Text(
            text = text,
            style = Linear.BodyMedium,
        )
    }
}

@Composable
fun ErrorCard(message: String) {
    val localized = localizeError(message, LocalStrings.current.language)
    QraftCard(
        modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
        contentPadding = PaddingValues(12.dp),
    ) {
        Row(
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Dot(Linear.Urgent)
            Text(
                text = localized,
                style = Linear.MetaRegular,
                color = Linear.Ink,
                modifier = Modifier.weight(1f),
            )
        }
    }
}

@Composable
fun InfoCard(text: String, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .animateContentSize()
            .padding(bottom = 12.dp)
            .clip(Linear.PanelShape)
            .background(Linear.Surface1)
            .border(1.dp, Linear.Hairline, Linear.PanelShape)
            .padding(12.dp),
    ) {
        Text(
            text = text,
            style = Linear.Subtitle,
            color = Linear.Ink2,
        )
    }
}

/** 键值结果区：surface-1 面板；标签 13pt ink-3，值按内容用等宽（纯 ASCII）或 UI 字体（含中文）。 */
@Composable
fun ResultCard(
    title: String,
    rows: List<Pair<String, String>>,
    modifier: Modifier = Modifier,
    copyAll: Boolean = true,
) {
    QraftCard(modifier = modifier.fillMaxWidth().animateContentSize(), contentPadding = PaddingValues(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = title,
                style = Linear.Meta,
                color = Linear.Ink2,
                modifier = Modifier.weight(1f),
            )
            if (copyAll) {
                CopyAction(rows.joinToString("\n") { "${it.first}: ${it.second}" })
            }
        }
        Spacer(Modifier.height(4.dp))
        rows.forEach { (key, value) ->
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp),
                verticalAlignment = Alignment.Top,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = key,
                    style = Linear.MetaSmall,
                    color = Linear.Ink3,
                    modifier = Modifier.width(92.dp),
                )
                val ascii = value.all { it.code < 128 }
                Text(
                    text = value,
                    style = if (ascii) Linear.Code else Linear.MetaRegular,
                    color = Linear.Ink,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

/** 配置区开关行：左侧 13pt 说明，右侧 Linear 开关，全宽两端对齐。 */
@Composable
fun ToggleLine(
    label: String,
    checked: Boolean,
    modifier: Modifier = Modifier,
    onChange: (Boolean) -> Unit,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .qraftToggleable(value = checked, role = Role.Switch, onValueChange = onChange)
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = label,
            style = Linear.Meta,
            color = Linear.Ink2,
            modifier = Modifier.weight(1f),
        )
        cn.wait.qraft.mobile.ui.components.Switch(
            checked = checked,
            onCheckedChange = onChange,
            modifier = Modifier.semantics { contentDescription = label },
        )
    }
}

@Composable
fun ActionChip(
    text: String,
    onClick: () -> Unit,
    selected: Boolean = false,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val chipBackground by animateColorAsState(
        targetValue = if (selected) Linear.Surface2 else Color.Transparent,
        label = "action-chip-bg",
    )
    val chipBorder by animateColorAsState(
        targetValue = if (selected) Linear.HairlineStrong else Linear.Hairline,
        label = "action-chip-border",
    )
    Box(
        modifier = Modifier
            .height(34.dp)
            .qraftPressScale(interactionSource, pressedScale = 0.94f)
            .clip(Linear.ChipShape)
            .background(chipBackground)
            .border(1.dp, chipBorder, Linear.ChipShape)
            .qraftSelectable(
                selected = selected,
                role = Role.Button,
                interactionSource = interactionSource,
                onClick = onClick,
            )
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = Linear.Meta,
            color = if (selected) Linear.Ink else Linear.Ink2,
            maxLines = 1,
        )
    }
}

@Composable
fun SectionSpacer(height: Int = 12) {
    Box(Modifier.height(height.dp))
}

@Composable
fun ToolActionRow(content: @Composable RowScope.() -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
        content = content,
    )
}

@Composable
fun Dot(color: Color) {
    Box(Modifier.size(7.dp).clip(Linear.ChipShape).background(color))
}

@Composable
fun LabeledField(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String = "",
    secret: Boolean = false,
    singleLine: Boolean = true,
) {
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        Text(
            text = label,
            style = Linear.MetaSmall,
            color = Linear.Ink2,
            modifier = Modifier.padding(bottom = 4.dp),
        )
        LinearInput(
            value = value,
            onValueChange = onValueChange,
            placeholder = placeholder,
            singleLine = singleLine,
            secret = secret,
        )
    }
}
