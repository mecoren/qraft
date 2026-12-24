package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import cn.wait.qraft.mobile.core.engines.CodeLanguage
import cn.wait.qraft.mobile.core.engines.HighlightKind
import cn.wait.qraft.mobile.core.engines.SyntaxHighlighter
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.basic.TextFieldDefaults

/**
 * 带语法高亮的等宽编辑区。
 *
 * 以不可变 [TextFieldValue] 承载选区与组合输入，文本变化时按 [language] 重算高亮 token；
 * 计算只依赖纯词法区间，界面颜色跟随当前 Linear 外观。
 */
@Composable
fun HighlightedCodeArea(
    value: String,
    onValueChange: (String) -> Unit,
    language: CodeLanguage,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    readOnly: Boolean = false,
    textStyle: TextStyle = Linear.CodeArea,
) {
    var selection by remember { mutableStateOf(TextRange(value.length)) }
    var composition by remember { mutableStateOf<TextRange?>(null) }

    LaunchedEffect(value) {
        if (selection.max > value.length) selection = TextRange(value.length)
        if ((composition?.max ?: 0) > value.length) composition = null
    }

    val palette = Linear.scheme
    val highlighted = remember(value, language, palette) { highlight(value, language) }
    val plain = remember(value) { AnnotatedString(value) }
    val visualTransformation = remember(highlighted) {
        VisualTransformation { TransformedText(highlighted, OffsetMapping.Identity) }
    }

    TextField(
        value = TextFieldValue(
            annotatedString = plain,
            selection = selection,
            composition = composition,
        ),
        onValueChange = { updated ->
            selection = updated.selection
            composition = updated.composition
            if (updated.text != value) onValueChange(updated.text)
        },
        modifier = modifier,
        insideMargin = DpSize(0.dp, 0.dp),
        colors = TextFieldDefaults.textFieldColors(
            backgroundColor = Color.Transparent,
            labelColor = Linear.Ink3,
            borderColor = Color.Transparent,
        ),
        cornerRadius = 0.dp,
        label = placeholder,
        useLabelAsPlaceholder = placeholder.isNotEmpty(),
        readOnly = readOnly,
        textStyle = textStyle.copy(color = if (readOnly) Linear.Ink2 else Linear.Ink),
        cursorBrush = SolidColor(Linear.AccentInk),
        keyboardOptions = KeyboardOptions(
            capitalization = KeyboardCapitalization.None,
            autoCorrectEnabled = false,
            imeAction = ImeAction.Default,
        ),
        singleLine = false,
        visualTransformation = visualTransformation,
    )
}

private fun highlight(text: String, language: CodeLanguage): AnnotatedString {
    val tokens = SyntaxHighlighter.tokenize(text, language)
    if (tokens.isEmpty()) return AnnotatedString(text)
    return buildAnnotatedString {
        var cursor = 0
        tokens.forEach { token ->
            val start = token.start.coerceAtLeast(cursor).coerceAtMost(text.length)
            val end = token.end.coerceAtMost(text.length)
            if (end <= start) return@forEach
            if (start > cursor) append(text.substring(cursor, start))
            withStyle(styleFor(token.kind)) {
                append(text.substring(start, end))
            }
            cursor = end
        }
        if (cursor < text.length) append(text.substring(cursor))
    }
}

private fun styleFor(kind: HighlightKind): SpanStyle = when (kind) {
    HighlightKind.Keyword -> SpanStyle(color = Linear.AccentInk, fontWeight = FontWeight.SemiBold)
    HighlightKind.StringLiteral -> SpanStyle(color = Linear.Ok)
    HighlightKind.NumberLiteral -> SpanStyle(color = Linear.Warn)
    HighlightKind.Comment -> SpanStyle(color = Linear.Ink3, fontStyle = FontStyle.Italic)
    HighlightKind.PropertyKey -> SpanStyle(color = Linear.Ink, fontWeight = FontWeight.Medium)
    HighlightKind.Tag -> SpanStyle(color = Linear.AccentInk)
    HighlightKind.Heading -> SpanStyle(color = Linear.Ink, fontWeight = FontWeight.Bold)
    HighlightKind.Punctuation -> SpanStyle(color = Linear.Ink2)
    HighlightKind.CodeBlock -> SpanStyle(color = Linear.Ink, fontFamily = FontFamily.Monospace)
}
