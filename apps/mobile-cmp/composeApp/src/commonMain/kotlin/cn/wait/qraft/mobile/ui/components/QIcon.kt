package cn.wait.qraft.mobile.ui.components

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import top.yukonga.miuix.kmp.basic.Icon

/**
 * 应用统一图标入口，全部映射到 Miuix 原生符号，保持与系统控件同一套图标语言。
 */
enum class QIconKind {
    Back, Close, Search, Star, Clock, Settings, Info, Copy, Check, ChevronRight,
    Trash, Folder, Play, Share, Refresh, Home, More, Paste, Download, Image,
}

private fun QIconKind.vector(filled: Boolean): ImageVector = when (this) {
    QIconKind.Back -> QraftIcons.chevronBackward
    QIconKind.Close -> QraftIcons.close1
    QIconKind.Search -> QraftIcons.search
    QIconKind.Star -> if (filled) QraftIcons.favoritesFill else QraftIcons.favorites
    QIconKind.Clock -> QraftIcons.recent
    QIconKind.Settings -> QraftIcons.settings
    QIconKind.Info -> QraftIcons.info
    QIconKind.Copy -> QraftIcons.copy
    QIconKind.Check -> QraftIcons.ok
    QIconKind.ChevronRight -> QraftIcons.chevronForward
    QIconKind.Trash -> QraftIcons.delete
    QIconKind.Folder -> QraftIcons.folder
    QIconKind.Play -> QraftIcons.play
    QIconKind.Share -> QraftIcons.share
    QIconKind.Refresh -> QraftIcons.refresh
    QIconKind.Home -> QraftIcons.homeScreen
    QIconKind.More -> QraftIcons.more
    QIconKind.Paste -> QraftIcons.paste
    QIconKind.Download -> QraftIcons.download
    QIconKind.Image -> QraftIcons.image
}

@Composable
fun QIcon(
    kind: QIconKind,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
    filled: Boolean = false,
) {
    Icon(
        imageVector = kind.vector(filled),
        contentDescription = null,
        modifier = modifier.size(size),
        tint = tint,
    )
}
