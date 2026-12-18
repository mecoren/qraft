package cn.wait.qraft.mobile.ui.home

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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.qraft.mobile.core.AppLanguage
import cn.wait.qraft.mobile.core.CATEGORIES
import cn.wait.qraft.mobile.core.HomeTab
import cn.wait.qraft.mobile.core.QraftState
import cn.wait.qraft.mobile.core.Strings
import cn.wait.qraft.mobile.core.ToolCategory
import cn.wait.qraft.mobile.core.ToolSpec
import cn.wait.qraft.mobile.core.description
import cn.wait.qraft.mobile.core.label
import cn.wait.qraft.mobile.core.name
import cn.wait.qraft.mobile.core.searchTools
import cn.wait.qraft.mobile.core.toolById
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
    val language = state.settings.language
    val favorites = state.favorites.mapNotNull(::toolById)
        .filter { !it.isSpecial && (state.selectedCategory == null || it.category == state.selectedCategory) }
    val showFavorites = favorites.isNotEmpty() && state.query.isBlank()
    val filtered = searchTools(state.query, language)
        .filter { !it.isSpecial }
        .filter { state.selectedCategory == null || it.category == state.selectedCategory }
        .filter { !showFavorites || it.id !in state.favorites }
    val grouped = if (state.query.isBlank()) {
        CATEGORIES.mapNotNull { category ->
            val tools = filtered.filter { it.category == category }
            tools.takeIf { it.isNotEmpty() }?.let { category to it }
        }
    } else {
        emptyList()
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize().imePadding(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 112.dp),
    ) {
        item {
            CompactTopBar(
                strings = strings,
                onSettings = { state.activeTab = HomeTab.Settings },
            )
        }
        item {
            PageHeading(
                title = strings.t("工具箱", "Toolbox"),
                meta = strings.t(
                    "46 工具 · 8 分类",
                    "46 tools · 8 categories",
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
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(38.dp)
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
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (state.query.isNotEmpty()) {
            QIcon(
                kind = QIconKind.Close,
                tint = Linear.Ink2,
                size = 16.dp,
                modifier = Modifier.clickable { state.query = "" }.padding(2.dp),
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
    Box(
        modifier = Modifier
            .height(28.dp)
            .clip(Linear.ChipShape)
            .background(if (selected) Linear.Surface2 else Color.Transparent)
            .border(1.dp, if (selected) Linear.HairlineStrong else Linear.Hairline, Linear.ChipShape)
            .clickable(role = Role.RadioButton, onClick = onClick)
            .semantics { this.selected = selected }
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
        if (meta != null) {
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
                )
            }
        }
    }
}

@Composable
private fun RecentTab(state: QraftState, strings: Strings, onOpenTool: (String) -> Unit) {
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
                            .clickable { state.clearRecents() }
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }
            }
        }
    }
}

/** 悬浮玻璃 Tab Bar：居中胶囊，宽约 248–260、高 54；选中项白 8% 小胶囊 + ink，其余 ink-3。 */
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
                .height(54.dp)
                .shadow(14.dp, RoundedCornerShape(27.dp), clip = false)
                .clip(RoundedCornerShape(27.dp))
                .background(Linear.Surface1.copy(alpha = 0.70f))
                .border(1.dp, Linear.Hairline, RoundedCornerShape(27.dp))
                .padding(horizontal = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            tabs.forEach { (tab, icon, label) ->
                val active = selected == tab
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .height(42.dp)
                        .clip(Linear.CapsuleShape)
                        .background(if (active) Linear.Selected else Color.Transparent)
                        .clickable(role = Role.Tab) { onSelect(tab) }
                        .semantics { this.selected = active },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    QIcon(
                        kind = icon,
                        tint = if (active) Linear.Ink else Linear.Ink3,
                        size = 18.dp,
                        filled = active && tab == HomeTab.Favorites,
                    )
                    Text(
                        text = label,
                        style = Linear.Caption,
                        fontSize = 12.sp,
                        color = if (active) Linear.Ink else Linear.Ink3,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}
