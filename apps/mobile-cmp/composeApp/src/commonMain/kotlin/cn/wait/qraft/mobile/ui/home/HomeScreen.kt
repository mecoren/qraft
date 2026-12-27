package cn.wait.qraft.mobile.ui.home

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.input.ImeAction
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
import cn.wait.qraft.mobile.ui.components.LocalBarBackdrop
import cn.wait.qraft.mobile.ui.components.LocalBarColor
import cn.wait.qraft.mobile.ui.components.QIcon
import cn.wait.qraft.mobile.ui.components.QIconKind
import cn.wait.qraft.mobile.ui.components.QraftBottomBar
import cn.wait.qraft.mobile.ui.components.QraftCard
import cn.wait.qraft.mobile.ui.components.QraftIcons
import cn.wait.qraft.mobile.ui.components.QraftScaffold
import cn.wait.qraft.mobile.ui.components.QraftToolbarIconButton
import cn.wait.qraft.mobile.ui.components.QraftTopBar
import cn.wait.qraft.mobile.ui.components.ToolGlyph
import cn.wait.qraft.mobile.ui.components.qraftClickable
import cn.wait.qraft.mobile.ui.components.qraftPressScale
import cn.wait.qraft.mobile.ui.components.qraftSelectable
import cn.wait.qraft.mobile.ui.components.rememberQraftBarBackdrop
import cn.wait.qraft.mobile.ui.settings.SettingsContent
import cn.wait.qraft.mobile.ui.theme.CategoryAccent
import cn.wait.qraft.mobile.ui.theme.Linear
import cn.wait.qraft.mobile.ui.theme.LocalAppSettings
import cn.wait.qraft.mobile.ui.theme.categoryAccent
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.basic.TextFieldDefaults
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.utils.springAnimateToPage

/**
 * 根页面：四个主页签置于可左右滑动的分页容器中，每页自带 OS4 顶栏，
 * 底部为 OS4 玻璃导航栏。
 */
@Composable
fun HomeScreen(
    state: QraftState,
    strings: Strings,
    onOpenTool: (String) -> Unit,
) {
    val tabs = HomeTab.entries
    val pagerState = rememberPagerState(
        initialPage = tabs.indexOf(state.activeTab).coerceAtLeast(0),
        pageCount = { tabs.size },
    )
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val settings = LocalAppSettings.current
    val outerBackdrop = rememberQraftBarBackdrop(enabled = settings.blurBars)

    val selectTab: (HomeTab) -> Unit = { tab ->
        if (tab != state.activeTab) {
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
        if (tab != HomeTab.Home) state.query = ""
        state.activeTab = tab
        scope.launch { pagerState.springAnimateToPage(tabs.indexOf(tab)) }
    }

    LaunchedEffect(state.activeTab) {
        val target = tabs.indexOf(state.activeTab).coerceAtLeast(0)
        if (pagerState.settledPage != target && !pagerState.isScrollInProgress) {
            pagerState.springAnimateToPage(target)
        }
    }
    LaunchedEffect(pagerState) {
        snapshotFlow { pagerState.settledPage }.collect { page ->
            val tab = tabs.getOrElse(page) { HomeTab.Home }
            if (state.activeTab != tab) state.activeTab = tab
        }
    }

    Box(Modifier.fillMaxSize().background(MiuixTheme.colorScheme.surface)) {
        Box(Modifier.fillMaxSize().then(outerBackdrop?.recordModifier() ?: Modifier)) {
            HorizontalPager(
                state = pagerState,
                modifier = Modifier.fillMaxSize(),
                userScrollEnabled = true,
                beyondViewportPageCount = 0,
                overscrollEffect = null,
                key = { tabs[it].name },
            ) { page ->
                CompositionLocalProvider(LocalBarBackdrop provides outerBackdrop) {
                    when (tabs[page]) {
                        HomeTab.Home -> BrowseTab(state, strings, onOpenTool, selectTab)
                        HomeTab.Favorites -> FavoritesTab(state, strings, onOpenTool, selectTab)
                        HomeTab.Recent -> RecentTab(state, strings, onOpenTool, selectTab)
                        HomeTab.Settings -> SettingsTab(state, strings)
                    }
                }
            }
        }
        CompositionLocalProvider(
            LocalBarBackdrop provides outerBackdrop,
            LocalBarColor provides Color.Transparent,
        ) {
            QraftBottomBar(
                selected = state.activeTab,
                strings = strings,
                onSelect = selectTab,
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
    }
}

@Composable
private fun BrowseTab(
    state: QraftState,
    strings: Strings,
    onOpenTool: (String) -> Unit,
    selectTab: (HomeTab) -> Unit,
) {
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

    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = strings.t("工具箱", "Toolbox"),
                subtitle = strings.t(
                    "${TOOL_ONLY_CATALOG.size} 工具 · ${CATEGORIES.size} 分类",
                    "${TOOL_ONLY_CATALOG.size} tools · ${CATEGORIES.size} categories",
                ),
                actions = {
                    QraftToolbarIconButton(onClick = { selectTab(HomeTab.Settings) }) {
                        Icon(
                            imageVector = QraftIcons.settings,
                            contentDescription = strings.t("设置", "Settings"),
                            modifier = Modifier.size(24.dp),
                        )
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize().imePadding(),
            contentPadding = PaddingValues(
                start = Linear.Gutter,
                end = Linear.Gutter,
                top = padding.calculateTopPadding() + 4.dp,
                bottom = padding.calculateBottomPadding() + 112.dp,
            ),
        ) {
            item {
                SearchField(state, strings)
            }
            if (state.query.isBlank()) {
                item {
                    CategoryFilter(state, strings)
                }
            }
            if (showFavorites) {
                item(key = "favorites-heading") {
                    SectionHeading(
                        title = strings.t("收藏", "Favorites"),
                        count = favorites.size.toString(),
                        modifier = Modifier.padding(top = 18.dp).animateItem(),
                    )
                }
                item(key = "favorites-card") {
                    QraftCard(
                        modifier = Modifier.fillMaxWidth().animateItem(),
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
                item(key = "search-heading") {
                    SectionHeading(
                        title = strings.t("搜索结果", "Results"),
                        count = filtered.size.toString(),
                        modifier = Modifier.padding(top = 18.dp).animateItem(),
                    )
                }
                item(key = "search-results") {
                    if (filtered.isEmpty()) {
                        QraftCard(Modifier.fillMaxWidth().animateItem()) {
                            EmptyState(
                                icon = QIconKind.Search,
                                title = strings.t("没有找到工具", "No tools found"),
                                hint = strings.t("试试其它关键词", "Try a different keyword"),
                            )
                        }
                    } else {
                        QraftCard(
                            modifier = Modifier.fillMaxWidth().animateItem(),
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
                                    query = query,
                                )
                            }
                        }
                    }
                }
            } else {
                grouped.forEach { (categoryItem, tools) ->
                    item(key = "group-${categoryItem.key}") {
                        SectionHeading(
                            title = strings.label(categoryItem),
                            count = tools.size.toString(),
                            accent = categoryAccent(categoryItem),
                            modifier = Modifier.padding(top = 18.dp).animateItem(),
                        )
                    }
                    item(key = "card-${categoryItem.key}") {
                        QraftCard(
                            modifier = Modifier.fillMaxWidth().animateItem(),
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
}

/** 46dp 搜索胶囊：surfaceContainerHigh 底、无描边，聚焦时淡主色底 + 主色描边反馈；输入控件使用 Miuix 原生 TextField。 */
@Composable
private fun SearchField(state: QraftState, strings: Strings) {
    val language = state.settings.language
    val focusManager = LocalFocusManager.current
    val searchDescription = strings.t("搜索工具", "Search tools")
    var focused by remember { mutableStateOf(false) }
    val capsuleColor by animateColorAsState(
        targetValue = if (focused) Linear.AccentSoft else Linear.Surface2,
        label = "search-bg",
    )
    val borderColor by animateColorAsState(
        targetValue = if (focused) Linear.Accent.copy(alpha = 0.45f) else Color.Transparent,
        label = "search-border",
    )
    val borderWidth by animateDpAsState(
        targetValue = if (focused) 1.5.dp else 1.dp,
        label = "search-border-width",
    )

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(46.dp)
            .clip(Linear.CapsuleShape)
            .background(capsuleColor)
            .border(borderWidth, borderColor, Linear.CapsuleShape)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        QIcon(QIconKind.Search, if (focused) Linear.AccentInk else Linear.Ink3, size = 20.dp)
        TextField(
            value = state.query,
            onValueChange = { state.query = it },
            modifier = Modifier
                .weight(1f)
                .onFocusChanged { focused = it.isFocused }
                .semantics { contentDescription = searchDescription },
            insideMargin = DpSize(0.dp, 0.dp),
            colors = TextFieldDefaults.textFieldColors(
                backgroundColor = Color.Transparent,
                labelColor = Linear.Ink3,
                borderColor = Color.Transparent,
            ),
            cornerRadius = 0.dp,
            label = if (language == AppLanguage.En) {
                "Search tools, features or keywords"
            } else {
                "搜索工具、功能或关键词"
            },
            useLabelAsPlaceholder = true,
            textStyle = Linear.Body.copy(color = Linear.Ink),
            keyboardOptions = KeyboardOptions(
                autoCorrectEnabled = false,
                imeAction = ImeAction.Search,
            ),
            keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
            singleLine = true,
            cursorBrush = SolidColor(Linear.Accent),
        )
        if (state.query.isNotEmpty()) {
            val clearDescription = strings.t("清空搜索", "Clear search")
            QIcon(
                kind = QIconKind.Close,
                tint = Linear.Ink2,
                size = 18.dp,
                modifier = Modifier
                    .size(34.dp)
                    .clip(Linear.CapsuleShape)
                    .qraftClickable(role = Role.Button) { state.query = "" }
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
                accent = categoryAccent(category),
                onClick = { state.selectedCategory = category },
            )
        }
    }
}

@Composable
private fun FilterChip(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    accent: CategoryAccent? = null,
) {
    val background by animateColorAsState(
        targetValue = if (selected) accent?.soft ?: Linear.AccentSoft else Linear.Surface2.copy(alpha = 0.72f),
        label = "filter-bg",
    )
    val textColor by animateColorAsState(
        targetValue = if (selected) accent?.ink ?: Linear.AccentInk else Linear.Ink2,
        label = "filter-text",
    )
    val interactionSource = remember { MutableInteractionSource() }
    val selectedScale by animateFloatAsState(
        targetValue = if (selected) 1.04f else 1f,
        animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMediumLow),
        label = "filter-scale",
    )
    Box(
        modifier = Modifier
            .height(36.dp)
            .graphicsLayer {
                scaleX = selectedScale
                scaleY = selectedScale
            }
            .qraftPressScale(interactionSource, pressedScale = 0.95f)
            .clip(Linear.CapsuleShape)
            .background(background)
            .qraftSelectable(
                selected = selected,
                role = Role.RadioButton,
                interactionSource = interactionSource,
                onClick = onClick,
            )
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

/** 分组标题：18sp 粗体 + 可选分类识别色条 + 右侧计数，留白分隔而非色带。 */
@Composable
private fun SectionHeading(
    title: String,
    count: String?,
    modifier: Modifier = Modifier,
    accent: CategoryAccent? = null,
) {
    val barColor by animateColorAsState(
        targetValue = accent?.ink ?: Linear.AccentInk,
        label = "section-accent-bar",
    )
    Row(
        modifier = modifier.fillMaxWidth().padding(bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (accent != null) {
            Box(
                modifier = Modifier
                    .size(width = 4.dp, height = 16.dp)
                    .clip(Linear.CapsuleShape)
                    .background(barColor),
            )
        }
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
    query: String = "",
) {
    val palette = Linear.scheme
    val title = remember(tool, language, query, palette) {
        highlightQuery(tool.name(language), query, Linear.Accent)
    }
    val subtitle = remember(tool, language, query, palette) {
        highlightQuery(tool.description(language), query, Linear.AccentInk)
    }
    val interactionSource = remember { MutableInteractionSource() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .qraftPressScale(interactionSource, pressedScale = 0.985f)
            .qraftClickable(role = Role.Button, interactionSource = interactionSource, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        ToolGlyph(tool)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = title,
                style = Linear.Title,
                color = Linear.Ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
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
private fun FavoritesTab(
    state: QraftState,
    strings: Strings,
    onOpenTool: (String) -> Unit,
    selectTab: (HomeTab) -> Unit,
) {
    val favorites = state.favorites.mapNotNull(::toolById).filter { !it.isSpecial }
    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = strings.t("收藏", "Favorites"),
                subtitle = strings.t("${favorites.size} 个工具", "${favorites.size} tools"),
                actions = {
                    QraftToolbarIconButton(onClick = { selectTab(HomeTab.Settings) }) {
                        Icon(
                            imageVector = QraftIcons.settings,
                            contentDescription = strings.t("设置", "Settings"),
                            modifier = Modifier.size(24.dp),
                        )
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = Linear.Gutter,
                end = Linear.Gutter,
                top = padding.calculateTopPadding() + 4.dp,
                bottom = padding.calculateBottomPadding() + 112.dp,
            ),
        ) {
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
}

@Composable
private fun RecentTab(
    state: QraftState,
    strings: Strings,
    onOpenTool: (String) -> Unit,
    selectTab: (HomeTab) -> Unit,
) {
    var confirmClear by remember { mutableStateOf(false) }
    val recent = state.recents.mapNotNull(::toolById).filter { !it.isSpecial }
    QraftScaffold(
        topBar = {
            QraftTopBar(
                title = strings.t("最近", "Recent"),
                subtitle = strings.t("${recent.size} 条记录", "${recent.size} entries"),
                actions = {
                    QraftToolbarIconButton(onClick = { selectTab(HomeTab.Settings) }) {
                        Icon(
                            imageVector = QraftIcons.settings,
                            contentDescription = strings.t("设置", "Settings"),
                            modifier = Modifier.size(24.dp),
                        )
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = Linear.Gutter,
                end = Linear.Gutter,
                top = padding.calculateTopPadding() + 4.dp,
                bottom = padding.calculateBottomPadding() + 112.dp,
            ),
        ) {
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
                                .qraftClickable(role = Role.Button) { confirmClear = true }
                                .padding(horizontal = 18.dp, vertical = 10.dp),
                        )
                    }
                }
            }
        }
    }
    if (confirmClear) {
        ConfirmDialog(
            title = strings.t("清空最近使用？", "Clear recent history?"),
            body = strings.t(
                "将移除最近使用记录，收藏与设置不受影响。",
                "Recent history will be cleared; favorites and settings are kept.",
            ),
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

@Composable
private fun SettingsTab(state: QraftState, strings: Strings) {
    QraftScaffold(
        topBar = { QraftTopBar(title = strings.t("设置", "Settings")) },
    ) { padding ->
        SettingsContent(
            state = state,
            strings = strings,
            embedded = true,
            contentPadding = PaddingValues(
                top = padding.calculateTopPadding() + 4.dp,
                bottom = padding.calculateBottomPadding() + 112.dp,
            ),
        )
    }
}

/** 搜索命中的片段用主色强调，未命中时直接返回原文本。 */
private fun highlightQuery(text: String, query: String, highlight: Color): AnnotatedString {
    val needle = query.trim()
    if (needle.isEmpty()) return AnnotatedString(text)
    var cursor = 0
    var index = text.indexOf(needle, cursor, ignoreCase = true)
    if (index < 0) return AnnotatedString(text)
    return buildAnnotatedString {
        while (index >= 0) {
            if (index > cursor) append(text.substring(cursor, index))
            withStyle(SpanStyle(color = highlight, fontWeight = FontWeight.SemiBold)) {
                append(text.substring(index, index + needle.length))
            }
            cursor = index + needle.length
            index = text.indexOf(needle, cursor, ignoreCase = true)
        }
        if (cursor < text.length) append(text.substring(cursor))
    }
}
