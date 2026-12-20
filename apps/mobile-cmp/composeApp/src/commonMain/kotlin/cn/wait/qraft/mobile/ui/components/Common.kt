package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.text.BasicTextField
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.LText
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.ui.theme.Linear
import com.moriafly.salt.ui.Card
import com.moriafly.salt.ui.UnstableSaltUiApi
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun toolTitle(text: LText, language: cn.wait.qraft.mobile.core.AppLanguage): String =
    if (language == cn.wait.qraft.mobile.core.AppLanguage.En) text.en else text.zh

/** 工具行图标：28pt、7pt 圆角、中性 surface-2 底 + 7% 发丝描边（不使用分类彩色渐变）。 */
@Composable
fun ToolGlyph(spec: ToolSpec, size: Dp = 28.dp) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(Linear.RowIconShape)
            .background(Linear.Surface2)
            .border(1.dp, Linear.Hairline, Linear.RowIconShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = spec.glyph,
            color = Linear.Ink2,
            fontSize = (size.value * 0.34f).sp,
            fontWeight = FontWeight.Medium,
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

/** 数据面板：SaltUI Card 承载 surface-1、14pt 圆角与发丝描边；扁平无投影。 */
@OptIn(UnstableSaltUiApi::class)
@Composable
fun QraftCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(Linear.PanelPadding),
    content: @Composable ColumnScope.() -> Unit,
) {
    val base = modifier
        .clip(Linear.PanelShape)
        .then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
    Card(
        modifier = base,
        shape = Linear.PanelShape,
        color = Linear.Surface1,
        border = BorderStroke(1.dp, Linear.Hairline),
    ) {
        Column(Modifier.padding(contentPadding), content = content)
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
        modifier = modifier.fillMaxWidth().clickable { onCheckedChange(!checked) }.padding(vertical = 10.dp),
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

/** 互斥分段/过滤 chip：6pt 圆角、发丝描边；选中用表面抬升而非彩色；窄屏自动换行而非裁切。 */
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
                targetValue = if (selected) Linear.Surface2 else Color.Transparent,
                label = "chip-bg",
            )
            val borderColor by animateColorAsState(
                targetValue = if (selected) Linear.HairlineStrong else Linear.Hairline,
                label = "chip-border",
            )
            val textColor by animateColorAsState(
                targetValue = if (selected) Linear.Ink else Linear.Ink2,
                label = "chip-text",
            )
            Box(
                modifier = Modifier
                    .height(34.dp)
                    .clip(Linear.ChipShape)
                    .background(background)
                    .border(1.dp, borderColor, Linear.ChipShape)
                    .selectable(selected = selected, role = Role.RadioButton, onClick = { onSelect(index) })
                    .padding(horizontal = 10.dp),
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

/** 单行/多行文本输入：6pt 圆角、surface-2 表面、7% 发丝描边。 */
@Composable
fun LinearInput(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    singleLine: Boolean = true,
    secret: Boolean = false,
    textStyle: TextStyle = Linear.Body,
    minHeight: Dp = 36.dp,
) {
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = minHeight)
            .clip(Linear.ChipShape)
            .background(Linear.Surface2)
            .border(1.dp, Linear.Hairline, Linear.ChipShape)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        singleLine = singleLine,
        textStyle = textStyle.copy(color = Linear.Ink),
        cursorBrush = SolidColor(Linear.AccentInk),
        visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.None,
            autoCorrectEnabled = false,
            keyboardType = if (secret) KeyboardType.Password else KeyboardType.Text,
            imeAction = if (singleLine) ImeAction.Done else ImeAction.Default,
        ),
        decorationBox = { inner ->
            Box(contentAlignment = Alignment.CenterStart) {
                if (value.isEmpty() && placeholder.isNotEmpty()) {
                    Text(
                        text = placeholder,
                        style = textStyle,
                        color = Linear.Ink3,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                inner()
            }
        },
    )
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
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = (minLines * 20 + 24).dp)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        readOnly = readOnly,
        textStyle = style.copy(color = if (readOnly) Linear.Ink2 else Linear.Ink),
        cursorBrush = SolidColor(Linear.AccentInk),
        maxLines = maxLines,
        decorationBox = { inner ->
            Box {
                if (value.isEmpty() && placeholder.isNotEmpty()) {
                    Text(
                        text = placeholder,
                        style = style,
                        color = Linear.Ink3,
                    )
                }
                inner()
            }
        },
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
    Box(
        modifier = modifier
            .size(44.dp)
            .clip(Linear.ChipShape)
            .clickable(role = Role.Button, onClick = onClick)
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
    LaunchedEffect(copied) {
        if (copied) {
            delay(1200)
            copied = false
        }
    }
    Row(
        modifier = modifier
            .clip(Linear.ChipShape)
            .clickable(enabled = text.isNotEmpty(), role = Role.Button) {
                clipboard.setText(AnnotatedString(text))
                copied = true
            }
            .padding(horizontal = 8.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        QIcon(if (copied) QIconKind.Check else QIconKind.Copy, Linear.AccentInk, size = 14.dp)
        if (label.isNotEmpty()) {
            Text(label, style = Linear.Meta, color = Linear.AccentInk)
        }
    }
}

/** 属性/状态 chip：高 26、6pt 圆角、发丝描边（规范 5.5）。 */
@Composable
fun SmallPill(text: String, color: Color = Linear.Ink2) {
    Box(
        modifier = Modifier
            .height(26.dp)
            .clip(Linear.ChipShape)
            .border(1.dp, Linear.Hairline, Linear.ChipShape)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, style = Linear.Meta, color = color, maxLines = 1)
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

/** 页面顶栏：返回 + 标题 + 右侧动作，供工具页 / 设置 / 关于共用。 */
@Composable
fun PageTopBar(
    title: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    backDescription: String = "返回",
    actions: (@Composable RowScope.() -> Unit)? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(QIconKind.Back, onBack, backDescription)
        Column(Modifier.weight(1f).padding(horizontal = 4.dp)) {
            Text(
                text = title,
                style = Linear.Title,
                color = Linear.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    style = Linear.MetaSmall,
                    color = Linear.Ink3,
                    maxLines = 1,
                )
            }
        }
        actions?.invoke(this)
    }
}
