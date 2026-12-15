package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.LText
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.ui.theme.categoryAccent
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun toolTitle(text: LText, language: cn.wait.qraft.mobile.core.AppLanguage): String =
    if (language == cn.wait.qraft.mobile.core.AppLanguage.En) text.en else text.zh

/** 工具磁贴：分类强调色渐变 + 字形，替代图标库。 */
@Composable
fun ToolGlyph(spec: ToolSpec, size: Dp = 44.dp) {
    val accent = categoryAccent(spec.category.key)
    Box(
        modifier = Modifier
            .size(size)
            .clip(RoundedCornerShape(size * 0.3f))
            .background(
                Brush.linearGradient(
                    listOf(accent, accent.copy(alpha = 0.64f)),
                ),
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = spec.glyph,
            color = Color.White,
            fontSize = (size.value * 0.28f).sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
    }
}

@Composable
fun SectionHeader(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    action: (@Composable RowScope.() -> Unit)? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                text = title,
                fontSize = 17.sp,
                fontWeight = FontWeight.SemiBold,
                color = MiuixTheme.colorScheme.onBackground,
            )
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    fontSize = 12.sp,
                    color = MiuixTheme.colorScheme.onBackgroundVariant,
                )
            }
        }
        action?.invoke(this)
    }
}

@Composable
fun QraftCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    contentPadding: PaddingValues = PaddingValues(14.dp),
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = MiuixTheme.colorScheme
    if (onClick != null) {
        Card(
            modifier = modifier,
            cornerRadius = 20.dp,
            insideMargin = contentPadding,
            onClick = onClick,
            content = content,
        )
    } else {
        Card(
            modifier = modifier,
            cornerRadius = 20.dp,
            insideMargin = contentPadding,
            content = content,
        )
    }
}

/** 工具页配置区：统一「配置」标题 + 行式布局。 */
@Composable
fun ConfigCard(
    title: String,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    QraftCard(modifier = modifier) {
        Text(
            text = title,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
            color = MiuixTheme.colorScheme.onBackgroundVariant,
            modifier = Modifier.padding(bottom = 2.dp),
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
        modifier = modifier.fillMaxWidth().padding(vertical = 6.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = label,
            fontSize = 13.sp,
            color = MiuixTheme.colorScheme.onBackgroundVariant,
            modifier = Modifier.width(88.dp).padding(top = 7.dp),
        )
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            content()
        }
    }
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
        modifier = modifier.fillMaxWidth().clickable { onCheckedChange(!checked) }.padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, fontSize = 14.sp, color = MiuixTheme.colorScheme.onBackground)
            if (hint != null) {
                Text(hint, fontSize = 11.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
            }
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

/** 选项胶囊：用于互斥模式与算法选择，横向滚动，避免原生下拉。 */
@Composable
fun OptionChips(
    options: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        options.forEachIndexed { index, option ->
            val selected = index == selectedIndex
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(
                        if (selected) MiuixTheme.colorScheme.primary else MiuixTheme.colorScheme.surfaceVariant,
                    )
                    .clickable { onSelect(index) }
                    .padding(horizontal = 14.dp, vertical = 7.dp),
            ) {
                Text(
                    text = option,
                    fontSize = 12.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    color = if (selected) MiuixTheme.colorScheme.onPrimary else MiuixTheme.colorScheme.onSurface,
                    maxLines = 1,
                )
            }
        }
    }
}

/**
 * 等宽编辑区。
 *
 * 使用 Miuix TextField 承载文本，保证选择、复制、IME 行为与系统一致；
 * 通过 minLines/maxLines 约束高度，长文本在框内滚动，不撑破页面。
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
    val colors = MiuixTheme.colorScheme
    val style = TextStyle(
        color = if (readOnly) colors.onSurfaceVariantSummary else colors.onSurface,
        fontSize = 13.sp,
        lineHeight = 20.sp,
        fontFamily = if (monospace) FontFamily.Monospace else FontFamily.Default,
    )
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth().heightIn(min = 180.dp),
        label = placeholder,
        useLabelAsPlaceholder = true,
        readOnly = readOnly,
        textStyle = style,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Default),
        singleLine = false,
        minLines = minLines,
        maxLines = maxLines,
        insideMargin = androidx.compose.ui.unit.DpSize(14.dp, 14.dp),
        cornerRadius = 16.dp,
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
    Text(
        text = label,
        fontSize = 12.sp,
        color = MiuixTheme.colorScheme.onBackgroundVariant,
        modifier = modifier.padding(bottom = 4.dp),
    )
    if (secret) {
        TextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.fillMaxWidth(),
            label = placeholder,
            useLabelAsPlaceholder = true,
            singleLine = true,
            textStyle = MiuixTheme.textStyles.main,
            insideMargin = androidx.compose.ui.unit.DpSize(14.dp, 10.dp),
            cornerRadius = 14.dp,
        )
    } else {
        TextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.fillMaxWidth(),
            label = placeholder,
            useLabelAsPlaceholder = true,
            singleLine = singleLine,
            insideMargin = androidx.compose.ui.unit.DpSize(14.dp, 10.dp),
            cornerRadius = 14.dp,
        )
    }
}

@Composable
fun IconAction(
    icon: QIconKind,
    onClick: () -> Unit,
    contentDescription: String,
    tint: Color = MiuixTheme.colorScheme.onBackgroundVariant,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .size(36.dp)
            .clip(CircleShape)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        QIcon(icon, tint, size = 19.dp)
    }
}

@Composable
fun CopyTextButton(text: String, modifier: Modifier = Modifier, label: String = "") {
    val clipboard = LocalClipboardManager.current
    Row(
        modifier = modifier
            .clip(CircleShape)
            .clickable { clipboard.setText(AnnotatedString(text)) }
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        QIcon(QIconKind.Copy, MiuixTheme.colorScheme.primary, size = 14.dp)
        if (label.isNotEmpty()) {
            Text(label, fontSize = 12.sp, color = MiuixTheme.colorScheme.primary)
        }
    }
}

@Composable
fun SmallPill(text: String, color: Color = MiuixTheme.colorScheme.onBackgroundVariant) {
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(color.copy(alpha = 0.12f))
            .padding(horizontal = 8.dp, vertical = 3.dp),
    ) {
        Text(text, fontSize = 10.sp, color = color, maxLines = 1)
    }
}

@Composable
fun DividerLine(modifier: Modifier = Modifier) {
    Spacer(
        modifier = modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(MiuixTheme.colorScheme.dividerLine),
    )
}

/** 页面顶栏：返回 + 标题 + 右侧动作，供工具页 / 设置 / 关于共用。 */
@Composable
fun PageTopBar(
    title: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    actions: (@Composable RowScope.() -> Unit)? = null,
) {
    Row(
        modifier = modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(QIconKind.Back, onBack, "返回")
        Column(Modifier.weight(1f).padding(horizontal = 4.dp)) {
            Text(
                text = title,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
                color = MiuixTheme.colorScheme.onBackground,
                maxLines = 1,
            )
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    fontSize = 11.sp,
                    color = MiuixTheme.colorScheme.onBackgroundVariant,
                    maxLines = 1,
                )
            }
        }
        actions?.invoke(this)
    }
}
