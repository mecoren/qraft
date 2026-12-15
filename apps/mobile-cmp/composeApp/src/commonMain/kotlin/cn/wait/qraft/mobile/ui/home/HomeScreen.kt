package cn.wait.qraft.mobile.ui.home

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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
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
import cn.wait.qraft.mobile.core.label
import cn.wait.qraft.mobile.core.description
import cn.wait.qraft.mobile.core.name
import cn.wait.qraft.mobile.core.searchTools
import cn.wait.qraft.mobile.core.toolById
import cn.wait.qraft.mobile.ui.components.IconAction
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.SectionHeader
import cn.wait.qraft.mobile.ui.components.ToolGlyph
import cn.wait.qraft.mobile.ui.settings.SettingsContent
import cn.wait.qraft.mobile.ui.theme.categoryAccent
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.theme.MiuixTheme

@Composable
fun HomeScreen(
    state: QraftState,
    strings: Strings,
    onOpenTool: (String) -> Unit,
) {
    val colors = MiuixTheme.colorScheme
    Box(Modifier.fillMaxSize().background(colors.background)) {
        when (state.activeTab) {
            HomeTab.Home -> BrowseTab(state, strings, onOpenTool)
            HomeTab.Favorites -> FavoritesTab(state, strings, onOpenTool)
            HomeTab.Recent -> RecentTab(state, strings, onOpenTool)
            HomeTab.Settings -> SettingsContent(state = state, strings = strings, embedded = true)
        }
        if (state.query.isBlank()) {
            BottomBar(
                selected = state.activeTab,
                strings = strings,
                onSelect = { state.activeTab = it },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
    }
}

@Composable
private fun BrowseTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    val showFavorites = state.favorites.isNotEmpty() && state.query.isBlank()
    val filtered = searchTools(state.query, state.settings.language)
        .filter { !it.isSpecial }
        .filter { state.selectedCategory == null || it.category == state.selectedCategory }
        .filter { !showFavorites || it.id !in state.favorites }

    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        modifier = Modifier.fillMaxSize().imePadding(),
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 8.dp, bottom = 108.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            HomeHeader(strings, onSettings = { state.activeTab = HomeTab.Settings })
        }
        item(span = { GridItemSpan(maxLineSpan) }) {
            SearchField(state)
        }
        if (state.query.isBlank()) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                QuickPicks(state, strings, onOpenTool)
            }
        }

        val favorites = state.favorites.mapNotNull(::toolById).filter { !it.isSpecial }
        if (showFavorites) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                SectionHeader(
                    title = strings.t("收藏", "Favorites"),
                    subtitle = strings.t("常用工具置顶", "Your pinned tools"),
                )
            }
            items(favorites, key = { "fav-${it.id}" }) { tool ->
                ToolCard(tool, state.settings.language, isFavorite = true, onClick = { onOpenTool(tool.id) })
            }
        }

        item(span = { GridItemSpan(maxLineSpan) }) {
            Column {
                SectionHeader(
                    title = if (state.query.isBlank()) {
                        strings.t("全部工具", "All tools")
                    } else {
                        strings.t("搜索结果 · ${filtered.size}", "Results · ${filtered.size}")
                    },
                    subtitle = strings.t(
                        "本地优先，数据不出设备",
                        "Local-first, data never leaves your device",
                    ),
                )
                CategoryChips(state, strings)
            }
        }

        if (filtered.isEmpty()) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                EmptyState(
                    icon = QIconKind.Search,
                    title = strings.t("没有找到工具", "No tools found"),
                    hint = strings.t("试试其它关键词", "Try a different keyword"),
                )
            }
        } else {
            items(filtered, key = { it.id }) { tool ->
                ToolCard(
                    tool = tool,
                    language = state.settings.language,
                    isFavorite = tool.id in state.favorites,
                    onClick = { onOpenTool(tool.id) },
                )
            }
        }
    }
}

@Composable
private fun HomeHeader(strings: Strings, onSettings: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                text = "Qraft",
                fontSize = 30.sp,
                fontWeight = FontWeight.Bold,
                color = MiuixTheme.colorScheme.onBackground,
            )
            Text(
                text = strings.t("开发者工具箱", "Developer toolbox"),
                fontSize = 12.sp,
                color = MiuixTheme.colorScheme.onBackgroundVariant,
            )
        }
        IconAction(QIconKind.Settings, onSettings, strings.t("设置", "Settings"))
    }
}

@Composable
private fun SearchField(state: QraftState) {
    TextField(
        value = state.query,
        onValueChange = { state.query = it },
        modifier = Modifier.fillMaxWidth(),
        label = state.t2("搜索 46 个工具、功能或关键词", "Search 46 tools and keywords"),
        useLabelAsPlaceholder = true,
        singleLine = true,
        leadingIcon = {
            QIcon(QIconKind.Search, MiuixTheme.colorScheme.onBackgroundVariant, size = 18.dp)
        },
        trailingIcon = {
            if (state.query.isNotEmpty()) {
                IconAction(QIconKind.Close, { state.query = "" }, "清除")
            }
        },
        insideMargin = DpSize(14.dp, 12.dp),
        cornerRadius = 16.dp,
    )
}

private fun QraftState.t2(zh: String, en: String): String =
    if (settings.language == AppLanguage.En) en else zh

@Composable
private fun QuickPicks(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    val quick = listOf("base64_codec", "json_formatter", "hash_calculator", "qrcode_tool")
        .mapNotNull(::toolById)
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        quick.forEach { tool ->
            val accent = categoryAccent(tool.category.key)
            Column(
                modifier = Modifier
                    .width(132.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(Brush.linearGradient(listOf(accent, accent.copy(alpha = 0.72f))))
                    .clickable { onOpenTool(tool.id) }
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = tool.name(state.settings.language),
                    color = Color.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = strings.label(tool.category),
                    color = Color.White.copy(alpha = 0.82f),
                    fontSize = 10.sp,
                )
            }
        }
    }
}

@Composable
private fun CategoryChips(state: QraftState, strings: Strings) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        CategoryChip(
            text = strings.t("全部", "All"),
            selected = state.selectedCategory == null,
            accent = MiuixTheme.colorScheme.primary,
        ) { state.selectedCategory = null }
        CATEGORIES.forEach { category ->
            CategoryChip(
                text = strings.label(category),
                selected = state.selectedCategory == category,
                accent = categoryAccent(category.key),
            ) { state.selectedCategory = category }
        }
    }
}

@Composable
private fun CategoryChip(
    text: String,
    selected: Boolean,
    accent: Color,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(if (selected) accent else MiuixTheme.colorScheme.surface)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 7.dp),
    ) {
        Text(
            text = text,
            fontSize = 12.sp,
            color = if (selected) Color.White else MiuixTheme.colorScheme.onSurface,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}

@Composable
fun ToolCard(
    tool: ToolSpec,
    language: AppLanguage,
    isFavorite: Boolean,
    onClick: () -> Unit,
) {
    QraftCard(
        modifier = Modifier.height(122.dp),
        onClick = onClick,
        contentPadding = PaddingValues(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            ToolGlyph(tool, size = 36.dp)
            Spacer(Modifier.weight(1f))
            if (isFavorite) {
                QIcon(QIconKind.Star, categoryAccent(tool.category.key), size = 15.dp, filled = true)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = tool.name(language),
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            color = MiuixTheme.colorScheme.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = tool.description(language),
            fontSize = 11.sp,
            lineHeight = 15.sp,
            color = MiuixTheme.colorScheme.onBackgroundVariant,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun FavoritesTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    val favorites = state.favorites.mapNotNull(::toolById).filter { !it.isSpecial }
    if (favorites.isEmpty()) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            EmptyState(
                icon = QIconKind.Star,
                title = strings.t("还没有收藏", "No favorites yet"),
                hint = strings.t("在工具页点星标即可收藏", "Tap the star on a tool page to pin it"),
            )
        }
        return
    }
    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 108.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            SectionHeader(
                title = strings.t("收藏", "Favorites"),
                subtitle = strings.t("${favorites.size} 个工具", "${favorites.size} tools"),
            )
        }
        items(favorites, key = { it.id }) { tool ->
            ToolCard(tool, state.settings.language, true) { onOpenTool(tool.id) }
        }
    }
}

@Composable
private fun RecentTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
    val recent = state.recents.mapNotNull(::toolById).filter { !it.isSpecial }
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item {
            SectionHeader(
                title = strings.t("最近使用", "Recently used"),
                subtitle = strings.t("${recent.size} 个工具", "${recent.size} tools"),
            )
        }
        if (recent.isEmpty()) {
            item {
                EmptyState(
                    icon = QIconKind.Clock,
                    title = strings.t("还没有使用记录", "Nothing here yet"),
                    hint = strings.t("打开任意工具后会出现在这里", "Tools you open will show up here"),
                )
            }
        } else {
            items(recent.size, key = { recent[it].id }) { index ->
                val tool = recent[index]
                QraftCard(
                    modifier = Modifier.fillMaxWidth(),
                    onClick = { onOpenTool(tool.id) },
                    contentPadding = PaddingValues(12.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        ToolGlyph(tool, 38.dp)
                        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                            Text(
                                tool.name(state.settings.language),
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                strings.label(tool.category),
                                fontSize = 11.sp,
                                color = MiuixTheme.colorScheme.onBackgroundVariant,
                            )
                        }
                        QIcon(QIconKind.ChevronRight, MiuixTheme.colorScheme.onBackgroundVariant, size = 16.dp)
                    }
                }
            }
            item {
                Box(
                    Modifier.fillMaxWidth().padding(top = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = strings.t("清空最近使用", "Clear recent history"),
                        fontSize = 12.sp,
                        color = MiuixTheme.colorScheme.error,
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable { state.clearRecents() }
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun EmptyState(icon: QIconKind, title: String, hint: String) {
    Column(
        modifier = Modifier.fillMaxWidth().padding(vertical = 64.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier
                .size(56.dp)
                .clip(CircleShape)
                .background(MiuixTheme.colorScheme.surface),
            contentAlignment = Alignment.Center,
        ) {
            QIcon(icon, MiuixTheme.colorScheme.onBackgroundVariant, size = 24.dp)
        }
        Text(title, fontSize = 15.sp, fontWeight = FontWeight.Medium)
        Text(hint, fontSize = 12.sp, color = MiuixTheme.colorScheme.onBackgroundVariant)
    }
}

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
    Box(modifier = modifier.padding(horizontal = 28.dp, vertical = 12.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .shadow(14.dp, RoundedCornerShape(26.dp))
                .clip(RoundedCornerShape(26.dp))
                .background(MiuixTheme.colorScheme.surface)
                .padding(horizontal = 8.dp, vertical = 7.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            tabs.forEach { (tab, icon, label) ->
                val active = selected == tab
                Column(
                    modifier = Modifier
                        .clip(RoundedCornerShape(18.dp))
                        .clickable { onSelect(tab) }
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(3.dp),
                ) {
                    QIcon(
                        kind = icon,
                        tint = if (active) MiuixTheme.colorScheme.primary else MiuixTheme.colorScheme.onBackgroundVariant,
                        size = 19.dp,
                        filled = active && tab == HomeTab.Favorites,
                    )
                    Text(
                        text = label,
                        fontSize = 10.sp,
                        color = if (active) MiuixTheme.colorScheme.primary else MiuixTheme.colorScheme.onBackgroundVariant,
                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                    )
                }
            }
        }
    }
}
