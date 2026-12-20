package cn.wait.qraft.mobile.ui.components

import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import top.yukonga.miuix.kmp.icon.MiuixIcons
import top.yukonga.miuix.kmp.icon.symbol.AppData
import top.yukonga.miuix.kmp.icon.symbol.AppSettings
import top.yukonga.miuix.kmp.icon.symbol.Background
import top.yukonga.miuix.kmp.icon.symbol.BottomSplitScreen1
import top.yukonga.miuix.kmp.icon.symbol.ChevronBackward
import top.yukonga.miuix.kmp.icon.symbol.ChevronForward
import top.yukonga.miuix.kmp.icon.symbol.Close1
import top.yukonga.miuix.kmp.icon.symbol.CollapseList
import top.yukonga.miuix.kmp.icon.symbol.ContactsCircle
import top.yukonga.miuix.kmp.icon.symbol.Copy
import top.yukonga.miuix.kmp.icon.symbol.Create
import top.yukonga.miuix.kmp.icon.symbol.Custom
import top.yukonga.miuix.kmp.icon.symbol.Delete
import top.yukonga.miuix.kmp.icon.symbol.DisplayBrightness
import top.yukonga.miuix.kmp.icon.symbol.Document
import top.yukonga.miuix.kmp.icon.symbol.Download
import top.yukonga.miuix.kmp.icon.symbol.Edit
import top.yukonga.miuix.kmp.icon.symbol.EyeProtection
import top.yukonga.miuix.kmp.icon.symbol.Favorites
import top.yukonga.miuix.kmp.icon.symbol.FavoritesFill
import top.yukonga.miuix.kmp.icon.symbol.Filter
import top.yukonga.miuix.kmp.icon.symbol.Folder
import top.yukonga.miuix.kmp.icon.symbol.HapticIntensity
import top.yukonga.miuix.kmp.icon.symbol.HighlighterPen
import top.yukonga.miuix.kmp.icon.symbol.HomeScreen
import top.yukonga.miuix.kmp.icon.symbol.HtmlViewer
import top.yukonga.miuix.kmp.icon.symbol.Image
import top.yukonga.miuix.kmp.icon.symbol.Info
import top.yukonga.miuix.kmp.icon.symbol.Layers
import top.yukonga.miuix.kmp.icon.symbol.Link
import top.yukonga.miuix.kmp.icon.symbol.More
import top.yukonga.miuix.kmp.icon.symbol.MyDevice
import top.yukonga.miuix.kmp.icon.symbol.Notes
import top.yukonga.miuix.kmp.icon.symbol.Ok
import top.yukonga.miuix.kmp.icon.symbol.OpenWithOtherApp
import top.yukonga.miuix.kmp.icon.symbol.Paste
import top.yukonga.miuix.kmp.icon.symbol.Play
import top.yukonga.miuix.kmp.icon.symbol.PrivacySecurity
import top.yukonga.miuix.kmp.icon.symbol.Recent
import top.yukonga.miuix.kmp.icon.symbol.Refresh
import top.yukonga.miuix.kmp.icon.symbol.Rename
import top.yukonga.miuix.kmp.icon.symbol.Reset
import top.yukonga.miuix.kmp.icon.symbol.RotateLeft
import top.yukonga.miuix.kmp.icon.symbol.Schedule
import top.yukonga.miuix.kmp.icon.symbol.ScreenSize
import top.yukonga.miuix.kmp.icon.symbol.Search
import top.yukonga.miuix.kmp.icon.symbol.Settings
import top.yukonga.miuix.kmp.icon.symbol.Share
import top.yukonga.miuix.kmp.icon.symbol.Sort1
import top.yukonga.miuix.kmp.icon.symbol.SoundVibration
import top.yukonga.miuix.kmp.icon.symbol.Theme
import top.yukonga.miuix.kmp.icon.symbol.TopSplitScreen1
import top.yukonga.miuix.kmp.icon.symbol.Translate
import top.yukonga.miuix.kmp.icon.symbol.Tune
import top.yukonga.miuix.kmp.icon.symbol.Update
import top.yukonga.miuix.kmp.symbol.VariableSymbol
import top.yukonga.miuix.kmp.symbol.toImageVector

/** Miuix 原生符号的懒加载向量，避免重复构造。 */
internal object QraftIcons {
    private fun vector(symbol: () -> VariableSymbol): Lazy<ImageVector> =
        lazy { symbol().toImageVector(defaultSize = 28.dp) }

    val homeScreen by vector { MiuixIcons.Symbol.HomeScreen }
    val favorites by vector { MiuixIcons.Symbol.Favorites }
    val favoritesFill by vector { MiuixIcons.Symbol.FavoritesFill }
    val recent by vector { MiuixIcons.Symbol.Recent }
    val settings by vector { MiuixIcons.Symbol.Settings }
    val appSettings by vector { MiuixIcons.Symbol.AppSettings }
    val search by vector { MiuixIcons.Symbol.Search }
    val chevronBackward by vector { MiuixIcons.Symbol.ChevronBackward }
    val chevronForward by vector { MiuixIcons.Symbol.ChevronForward }
    val close1 by vector { MiuixIcons.Symbol.Close1 }
    val theme by vector { MiuixIcons.Symbol.Theme }
    val translate by vector { MiuixIcons.Symbol.Translate }
    val background by vector { MiuixIcons.Symbol.Background }
    val displayBrightness by vector { MiuixIcons.Symbol.DisplayBrightness }
    val custom by vector { MiuixIcons.Symbol.Custom }
    val highlighterPen by vector { MiuixIcons.Symbol.HighlighterPen }
    val delete by vector { MiuixIcons.Symbol.Delete }
    val refresh by vector { MiuixIcons.Symbol.Refresh }
    val reset by vector { MiuixIcons.Symbol.Reset }
    val more by vector { MiuixIcons.Symbol.More }
    val info by vector { MiuixIcons.Symbol.Info }
    val sort1 by vector { MiuixIcons.Symbol.Sort1 }
    val topSplitScreen1 by vector { MiuixIcons.Symbol.TopSplitScreen1 }
    val bottomSplitScreen1 by vector { MiuixIcons.Symbol.BottomSplitScreen1 }
    val layers by vector { MiuixIcons.Symbol.Layers }
    val eyeProtection by vector { MiuixIcons.Symbol.EyeProtection }
    val copy by vector { MiuixIcons.Symbol.Copy }
    val ok by vector { MiuixIcons.Symbol.Ok }
    val soundVibration by vector { MiuixIcons.Symbol.SoundVibration }
    val tune by vector { MiuixIcons.Symbol.Tune }
    val hapticIntensity by vector { MiuixIcons.Symbol.HapticIntensity }
    val rotateLeft by vector { MiuixIcons.Symbol.RotateLeft }
    val rename by vector { MiuixIcons.Symbol.Rename }
    val screenSize by vector { MiuixIcons.Symbol.ScreenSize }
    val collapseList by vector { MiuixIcons.Symbol.CollapseList }
    val document by vector { MiuixIcons.Symbol.Document }
    val notes by vector { MiuixIcons.Symbol.Notes }
    val privacySecurity by vector { MiuixIcons.Symbol.PrivacySecurity }
    val appData by vector { MiuixIcons.Symbol.AppData }
    val myDevice by vector { MiuixIcons.Symbol.MyDevice }
    val contactsCircle by vector { MiuixIcons.Symbol.ContactsCircle }
    val link by vector { MiuixIcons.Symbol.Link }
    val htmlViewer by vector { MiuixIcons.Symbol.HtmlViewer }
    val edit by vector { MiuixIcons.Symbol.Edit }
    val create by vector { MiuixIcons.Symbol.Create }
    val filter by vector { MiuixIcons.Symbol.Filter }
    val schedule by vector { MiuixIcons.Symbol.Schedule }
    val update by vector { MiuixIcons.Symbol.Update }
    val openWithOtherApp by vector { MiuixIcons.Symbol.OpenWithOtherApp }
    val folder by vector { MiuixIcons.Symbol.Folder }
    val play by vector { MiuixIcons.Symbol.Play }
    val paste by vector { MiuixIcons.Symbol.Paste }
    val download by vector { MiuixIcons.Symbol.Download }
    val image by vector { MiuixIcons.Symbol.Image }
    val share by vector { MiuixIcons.Symbol.Share }
}
