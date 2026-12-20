package cn.wait.qraft.mobile.ui.home

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.CATEGORIES
import cn.wait.qraft.mobile.core.HomeTab
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.TOOL_ONLY_CATALOG
import cn.wait.qraft.mobile.core.ToolCategory
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.core.description
import cn.wait.qraft.mobile.core.label
import cn.wait.qraft.mobile.core.name
import cn.wait.qraft.mobile.core.searchTools
import cn.wait.qraft.mobile.core.toolById
import cn.wait.qraft.mobile.ui.components.ConfirmDialog
import cn.wait.qraft.mobile.ui.components.EmptyState
import cn.wait.qraft.mobile.ui.components.IconAction
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.ToolGlyph
import cn.wait.qraft.mobile.ui.settings.SettingsContent
import cn.wait.qraft.mobile.ui.theme.Linear
import top.yukonga.miuix.kmp.basic.Text

@Composable
fun HomeScreen(
    state: QraftState,
    strings: Strings,
    onOpenTool: (String) -> Unit,
) {
    Box(Modifier.fillMaxSize().background(Linear.Canvas)) {
        when (state.activeTab) {
            HomeTab.Home -> BrowseTab(state, strings, onOpenTool)
            HomeTab.Favorites -> FavoritesTab(state, strings, onOpenTool)
            HomeTab.Recent -> RecentTab(state, strings, onOpenTool)
            HomeTab.Settings -> SettingsContent(state = state, strings = strings, embedded = true)
        }
        BottomBar(
            selected = state.activeTab,
            strings = strings,
            onSelect = { tab ->
                if (tab != HomeTab.Home) state.query = ""
                state.activeTab = tab
            },
            modifier = Modifier.align(Alignment.BottomCenter),
        )
    }
}

@Composable
private fun BrowseTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    LaunchedEffect(state.query) {
        if (state.query.isNotBlank()) state.selectedCategory = null
    }
    val language = state.settings.language
    val query = state.query
    val category = state.selectedCategory
    val favorites = remember(query, category, state.favorites, language) {
        state.favorites.mapNotNull(::toolById)
            .filter { !it.isSpecial && (category == null || it.category == category) }
    }
    val showFavorites = favorites.isNotEmpty() && query.isBlank()
    val filtered = remember(query, category, state.favorites, language, showFavorites) {
        searchTools(query, language)
            .filter { !it.isSpecial }
            .filter { category == null || it.category == category }
            .filter { !showFavorites || it.id !in state.favorites }
    }
    val grouped = remember(query, filtered) {
        if (query.isBlank()) {
            CATEGORIES.mapNotNull { cat ->
                val tools = filtered.filter { it.category == cat }
                tools.takeIf { it.isNotEmpty() }?.let { cat to it }
            }
        } else {
            emptyList()
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize().imePadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 112.dp),
    ) {
        item {
            CompactTopBar(
                strings = strings,
                onSettings = {
                    state.query = ""
                    state.activeTab = HomeTab.Settings
                },
            )
        }
        item {
            PageHeading(
                title = strings.t("工具箱", "Toolbox"),
                meta = strings.t(
                    "${TOOL_ONLY_CATALOG.size} 工具 · ${CATEGORIES.size} 分类",
                    "${TOOL_ONLY_CATALOG.size} tools · ${CATEGORIES.size} categories",
                ),
            )
        }
        item {
            SearchField(state)
        }
        if (state.query.isBlank()) {
            item {
                CategoryFilter(state, strings)
            }
        }
        if (showFavorites) {
            item {
                Spacer(Modifier.height(Linear.GroupGap))
                GroupHeading(
                    title = strings.t("收藏", "Favorites"),
                    count = favorites.size.toString(),
                )
            }
            items(favorites, key = { "fav-${it.id}" }) { tool ->
                ToolRow(
                    tool = tool,
                    language = language,
                    favorite = true,
                    meta = null,
                    onClick = { onOpenTool(tool.id) },
                )
            }
        }
        if (grouped.isEmpty() && state.query.isBlank()) {
            item {
                Spacer(Modifier.height(Linear.GroupGap))
                EmptyState(
                    icon = QIconKind.Search,
                    title = strings.t("没有找到工具", "No tools found"),
                    hint = strings.t("试试其它关键词", "Try a different keyword"),
                )
            }
        } else if (state.query.isNotBlank()) {
            item {
                Spacer(Modifier.height(Linear.GroupGap))
                GroupHeading(
                    title = strings.t("搜索结果", "Results"),
                    count = filtered.size.toString(),
                )
            }
            if (filtered.isEmpty()) {
                item {
                    EmptyState(
                        icon = QIconKind.Search,
                        title = strings.t("没有找到工具", "No tools found"),
                        hint = strings.t("试试其它关键词", "Try a different keyword"),
                    )
                }
            } else {
                items(filtered, key = { it.id }) { tool ->
                    ToolRow(
                        tool = tool,
                        language = language,
                        favorite = tool.id in state.favorites,
                        meta = strings.label(tool.category),
                        onClick = { onOpenTool(tool.id) },
                    )
                }
            }
        } else {
            grouped.forEach { (category, tools) ->
                item(key = "group-${category.key}") {
                    Spacer(Modifier.height(Linear.GroupGap))
                    GroupHeading(
                        title = strings.label(category),
                        count = tools.size.toString(),
                    )
                }
                items(tools, key = { it.id }) { tool ->
                    ToolRow(
                        tool = tool,
                        language = language,
                        favorite = tool.id in state.favorites,
                        meta = null,
                        onClick = { onOpenTool(tool.id) },
                    )
                }
            }
        }
    }
}

@Composable
private fun CompactTopBar(strings: Strings, onSettings: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().height(44.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier
                .size(28.dp)
                .clip(Linear.RowIconShape)
                .background(Linear.Surface2)
                .border(1.dp, Linear.Hairline, Linear.RowIconShape),
            contentAlignment = Alignment.Center,
        ) {
            Text("Q", style = Linear.Meta, color = Linear.Ink)
        }
        Text("Qraft", style = Linear.Title, color = Linear.Ink)
        QIcon(QIconKind.ChevronRight, Linear.Ink3, size = 14.dp)
        Spacer(Modifier.weight(1f))
        IconAction(QIconKind.Settings, onSettings, strings.t("设置", "Settings"))
    }
}

@Composable
private fun PageHeading(title: String, meta: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 12.dp),
        verticalAlignment = Alignment.Bottom,
    ) {
        Text(
            text = title,
            style = Linear.PageTitle,
            color = Linear.Ink,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = meta,
            style = Linear.Meta,
            color = Linear.Ink3,
            modifier = Modifier.padding(bottom = 5.dp),
        )
    }
}

@Composable
private fun SearchField(state: QraftState) {
    val language = state.settings.language
    val focusManager = LocalFocusManager.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(40.dp)
            .clip(Linear.ChipShape)
            .background(Linear.Surface1)
            .border(1.dp, Linear.Hairline, Linear.ChipShape)
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        QIcon(QIconKind.Search, Linear.Ink3, size = 16.dp)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (state.query.isEmpty()) {
                Text(
                    text = if (language == AppLanguage.En) {
                        "Search tools, features or keywords"
                    } else {
                        "搜索工具、功能或关键词"
                    },
                    style = Linear.Body,
                    color = Linear.Ink3,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = state.query,
                onValueChange = { state.query = it },
                singleLine = true,
                textStyle = Linear.Body.copy(color = Linear.Ink),
                cursorBrush = SolidColor(Linear.AccentInk),
                keyboardOptions = KeyboardOptions(
                    autoCorrectEnabled = false,
                    imeAction = ImeAction.Search,
                ),
                keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
                modifier = Modifier
                    .fillMaxWidth()
                    .semantics {
                        contentDescription = if (language == AppLanguage.En) "Search tools" else "搜索工具"
                    },
            )
        }
        if (state.query.isNotEmpty()) {
            val clearDescription = if (language == AppLanguage.En) "Clear search" else "清空搜索"
            QIcon(
                kind = QIconKind.Close,
                tint = Linear.Ink2,
                size = 16.dp,
                modifier = Modifier
                    .clip(Linear.ChipShape)
                    .clickable(role = Role.Button) { state.query = "" }
                    .semantics { contentDescription = clearDescription }
                    .padding(7.dp),
            )
        }
    }
}

@Composable
private fun CategoryFilter(state: QraftState, strings: Strings) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .selectableGroup()
            .padding(top = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        FilterChip(
            text = strings.t("全部", "All"),
            selected = state.selectedCategory == null,
            onClick = { state.selectedCategory = null },
        )
        CATEGORIES.forEach { category ->
            FilterChip(
                text = strings.label(category),
                selected = state.selectedCategory == category,
                onClick = { state.selectedCategory = category },
            )
        }
    }
}

@Composable
private fun FilterChip(text: String, selected: Boolean, onClick: () -> Unit) {
    val background by animateColorAsState(
        targetValue = if (selected) Linear.Surface2 else Color.Transparent,
        label = "filter-bg",
    )
    val borderColor by animateColorAsState(
        targetValue = if (selected) Linear.HairlineStrong else Linear.Hairline,
        label = "filter-border",
    )
    val textColor by animateColorAsState(
        targetValue = if (selected) Linear.Ink else Linear.Ink2,
        label = "filter-text",
    )
    Box(
        modifier = Modifier
            .height(34.dp)
            .clip(Linear.ChipShape)
            .background(background)
            .border(1.dp, borderColor, Linear.ChipShape)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = Linear.Meta,
            color = textColor,
            maxLines = 1,
        )
    }
}

@Composable
private fun GroupHeading(title: String, count: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier
                .size(11.dp)
                .clip(Linear.RowIconShape)
                .background(Linear.Surface2)
                .border(1.dp, Linear.Hairline, Linear.RowIconShape),
        )
        Text(title, style = Linear.Meta, color = Linear.Ink2)
        Spacer(Modifier.weight(1f))
        Text(count, style = Linear.Meta, color = Linear.Ink3)
    }
}

/** 列表行：28pt 圆角图标 + 名称 15 semibold + 副标题 14 ink-2；无卡片、无分割线。 */
@Composable
private fun ToolRow(
    tool: ToolSpec,
    language: AppLanguage,
    favorite: Boolean,
    meta: String?,
    onClick: () -> Unit,
    onToggleFavorite: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(Linear.RowIconShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(vertical = Linear.RowV),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        ToolGlyph(tool)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = tool.name(language),
                style = Linear.Title,
                color = Linear.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = tool.description(language),
                style = Linear.Subtitle,
                color = Linear.Ink2,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (onToggleFavorite != null) {
            IconAction(
                icon = QIconKind.Star,
                onClick = onToggleFavorite,
                contentDescription = if (favorite) {
                    if (language == AppLanguage.En) "Remove favorite" else "取消收藏"
                } else {
                    if (language == AppLanguage.En) "Add favorite" else "收藏"
                },
                tint = if (favorite) Linear.AccentInk else Linear.Ink2,
                filled = favorite,
                selected = favorite,
            )
        } else if (meta != null) {
            Text(meta, style = Linear.MetaSmall, color = Linear.Ink3, maxLines = 1)
        } else if (favorite) {
            QIcon(QIconKind.Star, Linear.Ink2, size = 14.dp, filled = true)
        }
    }
}

@Composable
private fun FavoritesTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    val favorites = state.favorites.mapNotNull(::toolById).filter { !it.isSpecial }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 112.dp),
    ) {
        item {
            PageHeading(
                title = strings.t("收藏", "Favorites"),
                meta = "${favorites.size}",
            )
        }
        if (favorites.isEmpty()) {
            item {
                Spacer(Modifier.height(Linear.GroupGap))
                EmptyState(
                    icon = QIconKind.Star,
                    title = strings.t("还没有收藏", "No favorites yet"),
                    hint = strings.t("在工具页点星标即可收藏", "Tap the star on a tool page to pin it"),
                )
            }
        } else {
            items(favorites, key = { it.id }) { tool ->
                ToolRow(
                    tool = tool,
                    language = state.settings.language,
                    favorite = true,
                    meta = null,
                    onClick = { onOpenTool(tool.id) },
                    onToggleFavorite = { state.toggleFavorite(tool.id) },
                )
            }
        }
    }
}

@Composable
private fun RecentTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    var confirmClear by remember { mutableStateOf(false) }
    val recent = state.recents.mapNotNull(::toolById).filter { !it.isSpecial }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 112.dp),
    ) {
        item {
            PageHeading(
                title = strings.t("最近使用", "Recently used"),
                meta = "${recent.size}",
            )
        }
        if (recent.isEmpty()) {
            item {
                Spacer(Modifier.height(Linear.GroupGap))
                EmptyState(
                    icon = QIconKind.Clock,
                    title = strings.t("还没有使用记录", "Nothing here yet"),
                    hint = strings.t("打开任意工具后会出现在这里", "Tools you open will show up here"),
                )
            }
        } else {
            items(recent, key = { it.id }) { tool ->
                ToolRow(
                    tool = tool,
                    language = state.settings.language,
                    favorite = tool.id in state.favorites,
                    meta = strings.label(tool.category),
                    onClick = { onOpenTool(tool.id) },
                )
            }
            item {
                Box(
                    Modifier.fillMaxWidth().padding(top = 18.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = strings.t("清空最近使用", "Clear recent history"),
                        style = Linear.Meta,
                        color = Linear.Urgent,
                        modifier = Modifier
                            .clip(Linear.ChipShape)
                            .clickable(role = Role.Button) { confirmClear = true }
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }
            }
        }
    }
    if (confirmClear) {
        ConfirmDialog(
            title = strings.t("清空最近使用？", "Clear recent history?"),
            body = strings.t("将移除最近使用记录，收藏与设置不受影响。", "Recent history will be cleared; favorites and settings are kept."),
            confirmText = strings.t("清空", "Clear"),
            dismissText = strings.t("取消", "Cancel"),
            onConfirm = {
                state.clearRecents()
                confirmClear = false
            },
            onDismiss = { confirmClear = false },
        )
    }
}

/** 悬浮胶囊 Tab Bar：居中胶囊、高 58；选中项白 8% 小胶囊 + ink，其余 ink-3。 */
@Composable
private fun BottomBar(
    selected: HomeTab,
    strings: Strings,
    onSelect: (HomeTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tabs = listOf(
        Triple(HomeTab.Home, QIconKind.Home, strings.t("首页", "Home")),
        Triple(HomeTab.Favorites, QIconKind.Star, strings.t("收藏", "Favorites")),
        Triple(HomeTab.Recent, QIconKind.Clock, strings.t("最近", "Recent")),
        Triple(HomeTab.Settings, QIconKind.Settings, strings.t("设置", "Settings")),
    )
    Box(
        modifier = modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            modifier = Modifier
                .widthIn(max = 248.dp)
                .fillMaxWidth()
                .height(58.dp)
                .shadow(
                    elevation = 10.dp,
                    shape = RoundedCornerShape(29.dp),
                    clip = false,
                    ambientColor = Color.Black.copy(alpha = 0.12f),
                    spotColor = Color.Black.copy(alpha = 0.18f),
                )
                .clip(RoundedCornerShape(29.dp))
                .background(Linear.Surface1.copy(alpha = 0.98f))
                .border(1.dp, Linear.Hairline, RoundedCornerShape(29.dp))
                .padding(horizontal = 5.dp)
                .selectableGroup(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            tabs.forEach { (tab, icon, label) ->
                val active = selected == tab
                val itemBackground by animateColorAsState(
                    targetValue = if (active) Linear.Selected else Color.Transparent,
                    label = "tab-bg",
                )
                val iconTint by animateColorAsState(
                    targetValue = if (active) Linear.Ink else Linear.Ink3,
                    label = "tab-icon",
                )
                val labelColor by animateColorAsState(
                    targetValue = if (active) Linear.Ink else Linear.Ink3,
                    label = "tab-label",
                )
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .height(46.dp)
                        .clip(Linear.CapsuleShape)
                        .background(itemBackground)
                        .selectable(selected = active, role = Role.Tab) { onSelect(tab) },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    QIcon(
                        kind = icon,
                        tint = iconTint,
                        size = 18.dp,
                        filled = active && tab == HomeTab.Favorites,
                    )
                    Text(
                        text = label,
                        style = Linear.Caption,
                        fontSize = 12.sp,
                        color = labelColor,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}
