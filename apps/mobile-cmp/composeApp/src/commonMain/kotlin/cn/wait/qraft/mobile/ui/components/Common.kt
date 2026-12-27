package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.animation.animateColorAsState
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
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.LText
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.ui.theme.Linear
import cn.wait.qraft.mobile.ui.theme.LocalAppSettings
import cn.wait.qraft.mobile.ui.theme.categoryAccent
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.CardDefaults
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.basic.TextFieldDefaults

/** 图片预览按「压暗图片」设置叠加轻微暗化层。 */
@Composable
fun Modifier.qraftDimImage(): Modifier {
    val dim = LocalAppSettings.current.dimImages
    return if (dim) {
        drawWithContent {
            drawContent()
            drawRect(Color.Black.copy(alpha = 0.12f))
        }
    } else {
        this
    }
}

@Composable
fun toolTitle(text: LText, language: cn.wait.qraft.mobile.core.AppLanguage): String =
    if (language == cn.wait.qraft.mobile.core.AppLanguage.En) text.en else text.zh

/** 工具行图标：圆角方块 + 分类识别色渐变淡底 + 同色系细描边，glyph 用同色系强调。 */
@Composable
fun ToolGlyph(spec: ToolSpec, size: Dp = 40.dp) {
    val accent = categoryAccent(spec.category)
    val light = Linear.isLight
    val glyphBackground = remember(accent, light) {
        Brush.linearGradient(
            listOf(
                accent.ink.copy(alpha = if (light) 0.18f else 0.26f),
                accent.ink.copy(alpha = if (light) 0.06f else 0.10f),
            ),
        )
    }
    Box(
        modifier = Modifier
            .size(size)
            .clip(Linear.RowIconShape)
            .background(glyphBackground)
            .border(1.dp, accent.ink.copy(alpha = if (light) 0.16f else 0.24f), Linear.RowIconShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = spec.glyph,
            color = accent.ink,
            fontSize = (size.value * 0.30f).sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
    }
}

/** 分组标题：无背景、无整宽色带；由留白分隔（规范 5.4）。 */
@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    action: (@Composable RowScope.() -> Unit)? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth().padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            text = title,
            style = Linear.Meta,
            color = Linear.Ink2,
            modifier = Modifier.weight(1f),
        )
        if (subtitle != null) {
            Text(
                text = subtitle,
                style = Linear.Meta,
                color = Linear.Ink3,
                maxLines = 1,
            )
        }
        action?.invoke(this)
    }
}

/** 数据面板：Miuix 原生卡片承载 surfaceContainer 与圆角。 */
@Composable
fun QraftCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(Linear.PanelPadding),
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = CardDefaults.defaultColors(color = Linear.Surface1)
    if (onClick != null) {
        Card(
            modifier = modifier,
            insideMargin = contentPadding,
            colors = colors,
            onClick = onClick,
            content = content,
        )
    } else {
        Card(
            modifier = modifier,
            insideMargin = contentPadding,
            colors = colors,
            content = content,
        )
    }
}

/** 工具页配置区：统一「配置」微标签 + 行式布局，不额外嵌套卡片。 */
@Composable
fun ConfigCard(
    title: String,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    QraftCard(modifier = modifier) {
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
fun ConfigRow(
    label: String,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Row(
        modifier = modifier.fillMaxWidth().padding(vertical = 7.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = label,
            style = Linear.MetaSmall,
            color = Linear.Ink2,
            modifier = Modifier.width(88.dp).padding(top = 8.dp),
        )
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            content()
        }
    }
}

/** 开关委托 Miuix 原生实现：弹性滑块、拖拽与触感反馈随主题主色。 */
@Composable
fun Switch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    top.yukonga.miuix.kmp.basic.Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        modifier = modifier,
        enabled = enabled,
    )
}

@Composable
fun SwitchRow(
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    hint: String? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth().qraftClickable { onCheckedChange(!checked) }.padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(label, style = Linear.Body, color = Linear.Ink)
            if (hint != null) {
                Text(hint, style = Linear.Caption, color = Linear.Ink2)
            }
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

/** 互斥分段/过滤 chip：Miuix 胶囊、无描边；选中用主色淡底与主色文字；窄屏自动换行而非裁切。 */
@Composable
fun OptionChips(
    options: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    FlowRow(
        modifier = modifier.fillMaxWidth().selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        options.forEachIndexed { index, option ->
            val selected = index == selectedIndex
            val background by animateColorAsState(
                targetValue = if (selected) Linear.AccentSoft else Linear.Surface2.copy(alpha = 0.72f),
                label = "chip-bg",
            )
            val textColor by animateColorAsState(
                targetValue = if (selected) Linear.AccentInk else Linear.Ink2,
                label = "chip-text",
            )
            val selectedScale by animateFloatAsState(
                targetValue = if (selected) 1.03f else 1f,
                animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMediumLow),
                label = "chip-scale",
            )
            Box(
                modifier = Modifier
                    .height(34.dp)
                    .graphicsLayer {
                        scaleX = selectedScale
                        scaleY = selectedScale
                    }
                    .clip(Linear.CapsuleShape)
                    .background(background)
                    .qraftSelectable(selected = selected, role = Role.RadioButton) { onSelect(index) }
                    .padding(horizontal = 14.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = option,
                    style = Linear.Meta,
                    color = textColor,
                    maxLines = 1,
                )
            }
        }
    }
}

/** 单行/多行文本输入：Miuix 原生 TextField，跟随主题配色与聚焦描边。 */
@Composable
fun LinearInput(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    singleLine: Boolean = true,
    secret: Boolean = false,
    textStyle: TextStyle = Linear.Body,
    minHeight: Dp = 44.dp,
) {
    Box(
        modifier = modifier.fillMaxWidth().heightIn(min = minHeight),
        contentAlignment = Alignment.CenterStart,
    ) {
        TextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.fillMaxWidth().heightIn(min = minHeight),
            insideMargin = DpSize(14.dp, 10.dp),
            cornerRadius = 12.dp,
            singleLine = singleLine,
            textStyle = textStyle,
            visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(
                capitalization = KeyboardCapitalization.None,
                autoCorrectEnabled = false,
                keyboardType = if (secret) KeyboardType.Password else KeyboardType.Text,
                imeAction = if (singleLine) ImeAction.Done else ImeAction.Default,
            ),
        )
        if (value.isEmpty() && placeholder.isNotEmpty()) {
            Text(
                text = placeholder,
                style = textStyle,
                color = Linear.Ink3,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 14.dp),
            )
        }
    }
}

/**
 * 等宽编辑区（工具输入/输出）。
 *
 * 承载代码与结构化文本，使用等宽正文；chips、标签等 UI chrome 不走 mono。
 */
@Composable
fun CodeArea(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    readOnly: Boolean = false,
    minLines: Int = 8,
    maxLines: Int = 14,
    monospace: Boolean = true,
) {
    val style = if (monospace) Linear.CodeArea else Linear.Body
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = (minLines * 20 + 24).dp),
        insideMargin = DpSize(12.dp, 10.dp),
        colors = TextFieldDefaults.textFieldColors(
            backgroundColor = Color.Transparent,
            labelColor = Linear.Ink3,
            borderColor = Color.Transparent,
        ),
        cornerRadius = 0.dp,
        label = placeholder,
        useLabelAsPlaceholder = placeholder.isNotEmpty(),
        readOnly = readOnly,
        textStyle = style.copy(color = if (readOnly) Linear.Ink2 else Linear.Ink),
        cursorBrush = SolidColor(Linear.AccentInk),
        singleLine = false,
        maxLines = maxLines,
        minLines = minLines,
    )
}

@Composable
fun FieldRow(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String = "",
    modifier: Modifier = Modifier,
    singleLine: Boolean = true,
    secret: Boolean = false,
) {
    Column(modifier = modifier.fillMaxWidth()) {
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

@Composable
fun IconAction(
    icon: QIconKind,
    onClick: () -> Unit,
    contentDescription: String,
    tint: Color = Linear.Ink2,
    modifier: Modifier = Modifier,
    filled: Boolean = false,
    selected: Boolean? = null,
) {
    val interactionSource = remember { MutableInteractionSource() }
    Box(
        modifier = modifier
            .size(44.dp)
            .qraftPressScale(interactionSource)
            .clip(Linear.ChipShape)
            .qraftClickable(role = Role.Button, interactionSource = interactionSource, onClick = onClick)
            .semantics {
                this.contentDescription = contentDescription
                if (selected != null) this.selected = selected
            },
        contentAlignment = Alignment.Center,
    ) {
        QIcon(icon, tint, size = 18.dp, filled = filled)
    }
}

@Composable
fun CopyTextButton(text: String, modifier: Modifier = Modifier, label: String = "") {
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    val feedbackScale by animateFloatAsState(
        targetValue = if (copied) 1.08f else 1f,
        animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMedium),
        label = "copy-text-scale",
    )
    val tint by animateColorAsState(targetValue = if (copied) Linear.Ok else Linear.AccentInk, label = "copy-text-tint")
    LaunchedEffect(copied) {
        if (copied) {
            delay(1200)
            copied = false
        }
    }
    Row(
        modifier = modifier
            .graphicsLayer {
                scaleX = feedbackScale
                scaleY = feedbackScale
            }
            .clip(Linear.ChipShape)
            .qraftClickable(enabled = text.isNotEmpty(), role = Role.Button) {
                clipboard.setText(AnnotatedString(text))
                copied = true
            }
            .padding(horizontal = 8.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        QIcon(if (copied) QIconKind.Check else QIconKind.Copy, tint, size = 14.dp)
        if (label.isNotEmpty()) {
            Text(label, style = Linear.Meta, color = tint)
        }
    }
}

/** 属性/状态 chip：高 26、Miuix 胶囊、surfaceContainerHigh 表面。 */
@Composable
fun SmallPill(text: String, color: Color = Linear.Ink2) {
    Box(
        modifier = Modifier
            .height(26.dp)
            .clip(Linear.CapsuleShape)
            .background(Linear.Surface2)
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = Linear.MetaSmall, color = color, maxLines = 1)
    }
}

@Composable
fun DividerLine(modifier: Modifier = Modifier, startIndent: Dp = 0.dp) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(start = startIndent)
            .height(1.dp)
            .background(Linear.Hairline),
    )
}

/** 空态：双向居中（水平 + 垂直），图标与文案保持安静。 */
@Composable
fun EmptyState(icon: QIconKind, title: String, hint: String) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(vertical = 64.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(Linear.RowIconShape)
                .background(Linear.Surface2)
                .border(1.dp, Linear.Hairline, Linear.RowIconShape),
            contentAlignment = Alignment.Center,
        ) {
            QIcon(icon, Linear.Ink3, size = 20.dp)
        }
        Text(title, style = Linear.BodyMedium, color = Linear.Ink)
        Text(hint, style = Linear.MetaSmall, color = Linear.Ink2)
    }
}

/** 页面顶栏：OS4 居中标题 + 玻璃返回按钮 + 右侧动作，供设置 / 关于等二级页共用。 */
@Composable
fun PageTopBar(
    title: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    backDescription: String = "返回",
    actions: (@Composable RowScope.() -> Unit)? = null,
) {
    QraftTopBar(
        title = title,
        subtitle = subtitle.orEmpty(),
        modifier = modifier,
        navigationIcon = {
            QraftToolbarIconButton(onClick = onBack) {
                Icon(
                    imageVector = QraftIcons.chevronBackward,
                    contentDescription = backDescription,
                    modifier = Modifier.size(24.dp),
                )
            }
        },
        actions = {
            if (actions != null) actions.invoke(this)
        },
    )
}
