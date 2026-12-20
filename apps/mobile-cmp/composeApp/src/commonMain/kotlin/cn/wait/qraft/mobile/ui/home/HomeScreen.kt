package cn.wait.qraft.mobile.ui.home

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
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
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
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
import cn.wait.qraft.mobile.ui.components.DividerLine
import cn.wait.qraft.mobile.ui.components.EmptyState
import cn.wait.qraft.mobile.ui.components.IconAction
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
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
        contentPadding = PaddingValues(start = Linear.Gutter, end = Linear.Gutter, top = 0.dp, bottom = 124.dp),
    ) {
        item {
            HomeTopBar(
                title = strings.t("工具箱", "Toolbox"),
                meta = strings.t(
                    "${TOOL_ONLY_CATALOG.size} 工具 · ${CATEGORIES.size} 分类",
                    "${TOOL_ONLY_CATALOG.size} tools · ${CATEGORIES.size} categories",
                ),
                onSettings = {
                    state.query = ""
                    state.activeTab = HomeTab.Settings
                },
                settingsDescription = strings.t("设置", "Settings"),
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
                SectionHeading(
                    title = strings.t("收藏", "Favorites"),
                    count = favorites.size.toString(),
                    modifier = Modifier.padding(top = 18.dp),
                )
            }
            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth(),
                    contentPadding = PaddingValues(vertical = 4.dp),
                ) {
                    favorites.forEachIndexed { index, tool ->
                        if (index > 0) DividerLine(startIndent = 66.dp)
                        ToolRow(
                            tool = tool,
                            language = language,
                            favorite = true,
                            meta = null,
                            onClick = { onOpenTool(tool.id) },
                            onToggleFavorite = { state.toggleFavorite(tool.id) },
                        )
                    }
                }
            }
        }
        if (grouped.isEmpty() && state.query.isBlank() && !showFavorites) {
            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(top = 18.dp),
                ) {
                    EmptyState(
                        icon = QIconKind.Search,
                        title = strings.t("没有找到工具", "No tools found"),
                        hint = strings.t("试试其它关键词", "Try a different keyword"),
                    )
                }
            }
        } else if (state.query.isNotBlank()) {
            item {
                SectionHeading(
                    title = strings.t("搜索结果", "Results"),
                    count = filtered.size.toString(),
                    modifier = Modifier.padding(top = 18.dp),
                )
            }
            item {
                if (filtered.isEmpty()) {
                    QraftCard(Modifier.fillMaxWidth()) {
                        EmptyState(
                            icon = QIconKind.Search,
                            title = strings.t("没有找到工具", "No tools found"),
                            hint = strings.t("试试其它关键词", "Try a different keyword"),
                        )
                    }
                } else {
                    QraftCard(
                        modifier = Modifier.fillMaxWidth(),
                        contentPadding = PaddingValues(vertical = 4.dp),
                    ) {
                        filtered.forEachIndexed { index, tool ->
                            if (index > 0) DividerLine(startIndent = 66.dp)
                            ToolRow(
                                tool = tool,
                                language = language,
                                favorite = tool.id in state.favorites,
                                meta = strings.label(tool.category),
                                onClick = { onOpenTool(tool.id) },
                            )
                        }
                    }
                }
            }
        } else {
            grouped.forEach { (category, tools) ->
                item(key = "group-${category.key}") {
                    SectionHeading(
                        title = strings.label(category),
                        count = tools.size.toString(),
                        modifier = Modifier.padding(top = 18.dp),
                    )
                }
                item(key = "card-${category.key}") {
                    QraftCard(
                        modifier = Modifier.fillMaxWidth(),
                        contentPadding = PaddingValues(vertical = 4.dp),
                    ) {
                        tools.forEachIndexed { index, tool ->
                            if (index > 0) DividerLine(startIndent = 66.dp)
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
    }
}

/** c001apk 风格居中标题栏 + 右侧设置按钮，标题下方保留工具/分类统计。 */
@Composable
private fun HomeTopBar(
    title: String,
    meta: String,
    onSettings: () -> Unit,
    settingsDescription: String,
) {
    Box(modifier = Modifier.fillMaxWidth().height(56.dp)) {
        Column(
            modifier = Modifier.align(Alignment.Center),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                text = title,
                style = Linear.Title.copy(fontSize = 18.sp, fontWeight = FontWeight.Bold),
                color = Linear.Ink,
                maxLines = 1,
            )
            Text(
                text = meta,
                style = Linear.Caption,
                color = Linear.Ink3,
                maxLines = 1,
            )
        }
        IconAction(
            icon = QIconKind.Settings,
            onClick = onSettings,
            contentDescription = settingsDescription,
            tint = Linear.Ink,
            modifier = Modifier.align(Alignment.CenterEnd),
        )
    }
}

/** c001apk 46dp 搜索胶囊：surfaceContainerHigh 底、无描边、20dp 搜索图标。 */
@Composable
private fun SearchField(state: QraftState) {
    val language = state.settings.language
    val focusManager = LocalFocusManager.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(46.dp)
            .clip(Linear.CapsuleShape)
            .background(Linear.Surface2)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        QIcon(QIconKind.Search, Linear.Ink3, size = 20.dp)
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
                cursorBrush = SolidColor(Linear.Accent),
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
                size = 18.dp,
                modifier = Modifier
                    .size(34.dp)
                    .clip(Linear.CapsuleShape)
                    .clickable(role = Role.Button) { state.query = "" }
                    .semantics { contentDescription = clearDescription }
                    .padding(8.dp),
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
        horizontalArrangement = Arrangement.spacedBy(8.dp),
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
        targetValue = if (selected) Linear.AccentSoft else Linear.Surface2.copy(alpha = 0.72f),
        label = "filter-bg",
    )
    val textColor by animateColorAsState(
        targetValue = if (selected) Linear.AccentInk else Linear.Ink2,
        label = "filter-text",
    )
    Box(
        modifier = Modifier
            .height(36.dp)
            .clip(Linear.CapsuleShape)
            .background(background)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            style = if (selected) Linear.Meta else Linear.MetaRegular,
            color = textColor,
            maxLines = 1,
        )
    }
}

/** Salt Player 分组标题：18sp 粗体 + 右侧计数，留白分隔而非色带。 */
@Composable
private fun SectionHeading(
    title: String,
    count: String?,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.fillMaxWidth().padding(bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = title,
            style = Linear.Title.copy(fontSize = 18.sp, fontWeight = FontWeight.Bold),
            color = Linear.Ink,
            modifier = Modifier.weight(1f),
        )
        if (count != null) {
            Text(count, style = Linear.MetaSmall, color = Linear.Ink3)
        }
    }
}

/** 卡片内列表行：40dp 主色淡底图标 + 16sp 名称 + 13sp 副标题 + 右侧动作。 */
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
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 11.dp),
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
                tint = if (favorite) Linear.Accent else Linear.Ink3,
                filled = favorite,
                selected = favorite,
            )
        } else if (meta != null) {
            Text(meta, style = Linear.MetaSmall, color = Linear.Ink3, maxLines = 1)
        } else if (favorite) {
            QIcon(QIconKind.Star, Linear.Accent, size = 16.dp, filled = true)
        } else {
            QIcon(QIconKind.ChevronRight, Linear.Ink3, size = 16.dp)
        }
    }
}

@Composable
private fun FavoritesTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    val favorites = state.favorites.mapNotNull(::toolById).filter { !it.isSpecial }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = Linear.Gutter, end = Linear.Gutter, top = 0.dp, bottom = 124.dp),
    ) {
        item {
            HomeTopBar(
                title = strings.t("收藏", "Favorites"),
                meta = strings.t("${favorites.size} 个工具", "${favorites.size} tools"),
                onSettings = { state.activeTab = HomeTab.Settings },
                settingsDescription = strings.t("设置", "Settings"),
            )
        }
        if (favorites.isEmpty()) {
            item {
                QraftCard(Modifier.fillMaxWidth().padding(top = 12.dp)) {
                    EmptyState(
                        icon = QIconKind.Star,
                        title = strings.t("还没有收藏", "No favorites yet"),
                        hint = strings.t("在工具页点星标即可收藏", "Tap the star on a tool page to pin it"),
                    )
                }
            }
        } else {
            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                    contentPadding = PaddingValues(vertical = 4.dp),
                ) {
                    favorites.forEachIndexed { index, tool ->
                        if (index > 0) DividerLine(startIndent = 66.dp)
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
    }
}

@Composable
private fun RecentTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    var confirmClear by remember { mutableStateOf(false) }
    val recent = state.recents.mapNotNull(::toolById).filter { !it.isSpecial }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = Linear.Gutter, end = Linear.Gutter, top = 0.dp, bottom = 124.dp),
    ) {
        item {
            HomeTopBar(
                title = strings.t("最近使用", "Recently used"),
                meta = strings.t("${recent.size} 条记录", "${recent.size} entries"),
                onSettings = { state.activeTab = HomeTab.Settings },
                settingsDescription = strings.t("设置", "Settings"),
            )
        }
        if (recent.isEmpty()) {
            item {
                QraftCard(Modifier.fillMaxWidth().padding(top = 12.dp)) {
                    EmptyState(
                        icon = QIconKind.Clock,
                        title = strings.t("还没有使用记录", "Nothing here yet"),
                        hint = strings.t("打开任意工具后会出现在这里", "Tools you open will show up here"),
                    )
                }
            }
        } else {
            item {
                QraftCard(
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                    contentPadding = PaddingValues(vertical = 4.dp),
                ) {
                    recent.forEachIndexed { index, tool ->
                        if (index > 0) DividerLine(startIndent = 66.dp)
                        ToolRow(
                            tool = tool,
                            language = state.settings.language,
                            favorite = tool.id in state.favorites,
                            meta = strings.label(tool.category),
                            onClick = { onOpenTool(tool.id) },
                        )
                    }
                }
            }
            item {
                Box(
                    Modifier.fillMaxWidth().padding(top = 16.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = strings.t("清空最近使用", "Clear recent history"),
                        style = Linear.Meta,
                        color = Linear.Urgent,
                        modifier = Modifier
                            .clip(Linear.CapsuleShape)
                            .clickable(role = Role.Button) { confirmClear = true }
                            .padding(horizontal = 18.dp, vertical = 10.dp),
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

/** Miuix FloatingNavigationBar 规格：24dp 外边距、56dp 高、选中项 capsule + 18dp 图标 + 11sp 标签。 */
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
        modifier = modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            modifier = Modifier
                .widthIn(max = 320.dp)
                .fillMaxWidth()
                .height(58.dp)
                .shadow(
                    elevation = 12.dp,
                    shape = RoundedCornerShape(29.dp),
                    clip = false,
                    ambientColor = Color.Black.copy(alpha = 0.14f),
                    spotColor = Color.Black.copy(alpha = 0.20f),
                )
                .clip(RoundedCornerShape(29.dp))
                .background(Linear.Surface1)
                .padding(horizontal = 6.dp)
                .selectableGroup(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            tabs.forEach { (tab, icon, label) ->
                val active = selected == tab
                val itemBackground by animateColorAsState(
                    targetValue = if (active) Linear.Surface2 else Color.Transparent,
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
                        size = 19.dp,
                        filled = active && tab == HomeTab.Favorites,
                    )
                    Spacer(Modifier.height(1.dp))
                    Text(
                        text = label,
                        style = Linear.Caption.copy(fontSize = 11.sp, fontWeight = if (active) FontWeight.Medium else FontWeight.Normal),
                        color = labelColor,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}
