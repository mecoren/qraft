# 01b 壳层：对话框 / 状态 / 主题 / i18n / UI 原语 逐行台账

> 来源：`.spec.md`（列定义、ID 命名空间、M0–M9）。证据行号以当前 `C:\Develop\project\00_AI\qraft` 工作区为准。
> GPUI 目标列：`component::x` = gpui-component 0.11 已核实模块；`apps/desktop-gpui/src/...` = 自研文件。
> 状态取值：待实现 / 降级 / 砍掉 / 已实现（GPUI 侧，当前全部为待实现或降级）。

## 1. 命令面板（CommandPalette + QuickPick 壳 + fuzzy 匹配）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| DIA-001 | 面板入口与 Props | apps/desktop-tauri/src/components/CommandPalette.tsx:12-25 | `CommandPalette` 受控：open / onOpenChange / onOpenSettings? / onOpenHistory?；由 App 壳挂载 | component::command::Command 外层 + `apps/desktop-gpui/src/shell/palette.rs` | M2 | 已实现 |
| DIA-002 | 打开/关闭通道 | apps/desktop-tauri/src/components/CommandPalette.tsx:19-25 | 仅受控 open；关闭统一走 onOpenChange(false)（Esc/选中/操作后 closeAfter） | `apps/desktop-gpui/src/shell/palette.rs` 状态机（Open/Closed） | M2 | 已实现 |
| DIA-003 | 关闭态查询清空 | apps/desktop-tauri/src/components/CommandPalette.tsx:33-34 | `queryRaw` + 派生 `query = open ? queryRaw : ''`，关闭即回全量，避免 effect setState | `apps/desktop-gpui/src/shell/palette.rs` 派生查询 | M2 | 已实现 |
| DIA-004 | Esc 关闭 | apps/desktop-tauri/src/components/CommandPalette.tsx:36-43 | window keydown 监听 Escape → onOpenChange(false)（React 层自管，非 Radix 默认） | component::command 键盘处理 + `apps/desktop-gpui/src/shell/keys.rs` | M2 | 已实现 |
| DIA-005 | 工具总量 | apps/desktop-tauri/src/components/CommandPalette.tsx:45 | `totalCount = TOOL_CATALOG.length`，用于页脚计数 | `apps/desktop-gpui/src/shell/palette.rs` + catalog 注册表 | M2 | 降级(DIFF-BEH-01) |
| DIA-006 | 分类标签映射 | apps/desktop-tauri/src/components/CommandPalette.tsx:46-49 | 由 CATALOG_CATEGORIES + pickText 构建 category→标签，供 trailing 徽标 | `apps/desktop-gpui/src/shell/palette.rs`（catalog LocalizedText） | M2 | 已实现 |
| DIA-007 | 工具项搜索串 | apps/desktop-tauri/src/components/CommandPalette.tsx:52-58 | value = 中文名+英文名+keywords+extraKeywords，fuzzy 匹配此串 | `apps/desktop-gpui/src/shell/palette.rs` item value 生成 | M2 | 已实现 |
| DIA-008 | 工具项图标 | apps/desktop-tauri/src/components/CommandPalette.tsx:59 | leading = entry.icon `size-4 shrink-0 opacity-70`（lucide React 组件） | gpui svg().path() 图标 + `apps/desktop-gpui/src/ui/icon.rs` | M2 | 已实现 |
| DIA-009 | 工具项标题/描述 | apps/desktop-tauri/src/components/CommandPalette.tsx:60-63 | label `font-medium` pickText(name)；description 覆盖优先（工具自带描述） | component::command 行渲染约定 + 自研行结构 | M2 | 已实现 |
| DIA-010 | 分类徽标 | apps/desktop-tauri/src/components/CommandPalette.tsx:64-67 | trailing = 分类名，trailingStyle='badge'（右侧灰底小徽标） | component::tag 或 component::badge 嵌入行尾 | M2 | 降级(DIFF-UI-06) |
| DIA-011 | 执行后关闭 | apps/desktop-tauri/src/components/CommandPalette.tsx:69-73 | closeAfter(fn)：fn() 后 onOpenChange(false)，所有选中项共用 | `apps/desktop-gpui/src/shell/palette.rs` 选中动作包装 | M2 | 已实现 |
| DIA-012 | 模糊排序 | apps/desktop-tauri/src/components/CommandPalette.tsx:75-79 | `rankItems` 用 fuzzyRank(items, query, item.value ?? item.key) | `apps/desktop-gpui/src/shell/fuzzy.rs`（移植 fuzzy-match 算法） | M2 | 降级(DIFF-BEH-01) |
| DIA-013 | 剪贴板检测组 | apps/desktop-tauri/src/components/CommandPalette.tsx:81-98 | detected → TOOL_CATALOG.find，命中项不走模糊过滤；heading=`chrome.palette.detect_clipboard`，key='detect' | `apps/desktop-gpui/src/shell/clipboard_bar.rs` + component::message | M2 | 降级(DIFF-BEH-01) |
| DIA-014 | 工具组 | apps/desktop-tauri/src/components/CommandPalette.tsx:101-117 | key='tools'，heading=`chrome.palette.group_tools`；按 fuzzy 排序后展平 | component::command::CommandGroup | M2 | 降级(DIFF-UI-06) |
| DIA-015 | 特殊项路由 | apps/desktop-tauri/src/components/CommandPalette.tsx:104-112 | entry.special==='settings' → onOpenSettings()；'extensions' → uiStore.setView('extensions')；否则 openTool(id) | `apps/desktop-gpui/src/shell/router.rs`（AppView 路由） | M2 | 降级(DIFF-BEH-01) |
| DIA-016 | 操作项「在新窗口打开」 | apps/desktop-tauri/src/components/CommandPalette.tsx:119-128 | 仅 isPopoutSupported(currentToolId) 时出现；`void openToolInNewWindow(currentToolId)`；value 含中英关键词 | `apps/desktop-gpui/src/shell/popout.rs` + open_window | M2 | 已实现 |
| DIA-017 | 操作项「返回欢迎页」 | apps/desktop-tauri/src/components/CommandPalette.tsx:129-133 | goWelcome()；value 含 back-home 关键词 | `apps/desktop-gpui/src/shell/router.rs` | M2 | 已实现 |
| DIA-018 | 操作项「打开设置」 | apps/desktop-tauri/src/components/CommandPalette.tsx:134-138 | onOpenSettings?.()；value 含 open-settings 关键词 | component::setting 外层 + `apps/desktop-gpui/src/shell/palette.rs` | M2 | 已实现 |
| DIA-019 | 操作项「打开历史」 | apps/desktop-tauri/src/components/CommandPalette.tsx:139-143 | onOpenHistory?.()；value 含 open-history 关键词 | `apps/desktop-gpui/src/shell/history_panel.rs` | M2 | 已实现 |
| DIA-020 | 操作项「清空历史」 | apps/desktop-tauri/src/components/CommandPalette.tsx:144-153 | `void clearHistory()` 直接执行，**无二次确认**（与 AGENTS 的清理确认口径不一致，登记为事实） | `apps/desktop-gpui/src/shell/history_panel.rs` 清空动作 | M2 | 降级(DIFF-BEH-01) |
| DIA-021 | 面板装配 | apps/desktop-tauri/src/components/CommandPalette.tsx:170-186 | QuickPickDialog：title=`chrome.app.name`、description、placeholder、hideCloseButton、shouldFilter=false、受控 value/onValueChange | component::command::Command + `apps/desktop-gpui/src/ui/quick_pick.rs` | M2 | 降级(DIFF-UI-06) |
| DIA-022 | 空态 | apps/desktop-tauri/src/components/CommandPalette.tsx:181-182 | empty=`chrome.palette.no_match`（另有仅操作组时不应空，由 hasItems 保证） | component::empty 或 command 空态插槽 | M2 | 已实现 |
| DIA-023 | 页脚计数 | apps/desktop-tauri/src/components/CommandPalette.tsx:183-186 | footerTestId='palette-footer'；count=`chrome.command_footer.count`；footerCountTestId | `apps/desktop-gpui/src/ui/quick_pick.rs` footer 计数 | M2 | 已实现 |
| DIA-024 | 面板尺寸 | apps/desktop-tauri/src/components/ui/command.tsx:284-294 | DialogContent `h-[min(60vh,560px)]`、`w-[48rem] max-w-[calc(100vw-2rem)]`、`flex flex-col gap-0 p-0 shadow-lg` | component::dialog::Dialog 自定义 size + `apps/desktop-gpui/src/ui/modal.rs` | M2 | 已实现 |
| DIA-025 | 搜索框区 | apps/desktop-tauri/src/components/ui/command.tsx:316-343 | 顶部固定区：CommandInput（h-11）+ hint；列表 `min-h-0 flex-1 overflow-y-auto`；空态 `px-6 py-12 text-center text-sm` | component::input::SearchInput + component::list | M2 | 已实现 |
| DIA-026 | 行渲染 | apps/desktop-tauri/src/components/ui/command.tsx:123-162 | CommandItem `rounded-none px-3 py-1.5`；selected `bg-accent font-medium`；checkColumn 勾；label truncate + description `text-xs`；trailing badge/hint | `apps/desktop-gpui/src/ui/quick_pick.rs` 行组件 | M2 | 降级(DIFF-UI-06) |
| DIA-027 | 无选中哨兵 | apps/desktop-tauri/src/components/ui/command.tsx:229-254 | cmdk 无「无选中」态：首次 ↑/↓ preventDefault 后哨兵值强制选中首/末项；hasNavigatedRef | `apps/desktop-gpui/src/ui/quick_pick.rs` 键盘选择状态机 | M2 | 已实现 |
| DIA-028 | 选中复位 | apps/desktop-tauri/src/components/ui/command.tsx:255-270 | query/groupsKey 变化清空 selectedValue（文本模式用 preserveSelectionOnChange 保留） | `apps/desktop-gpui/src/ui/quick_pick.rs` | M2 | 已实现 |
| DIA-029 | 键盘提示页脚 | apps/desktop-tauri/src/components/ui/command.tsx:165-200 | ↑↓ navigate / Enter confirm / Esc close 三组 kbd（`font-mono text-[10px]`）+ 右侧 count | component::kbd + `apps/desktop-gpui/src/ui/quick_pick.rs` | M2 | 降级(DIFF-UI-06) |
| DIA-030 | 输入框容器 | apps/desktop-tauri/src/components/ui/command.tsx:351-374 | `flex items-center border-b px-3` + Search 图标 + input `h-11 w-full text-sm` | component::input::SearchInput 组合自研 wrapper | M2 | 降级(DIFF-UI-06) |
| DIA-031 | 行组样式 | apps/desktop-tauri/src/components/ui/command.tsx:400-440 | CommandGroup `overflow-hidden p-1`，heading `px-2 py-1.5 text-xs font-medium`；Item 通用 `rounded-sm px-2 py-1.5 text-sm` | component::command 组/项默认样式 | M2 | 降级(DIFF-UI-06) |
| DIA-032 | fuzzy 常量 | apps/desktop-tauri/src/lib/fuzzy-match.ts:18 | `NO_MATCH = -1`；调用方以 -1 判定不命中 | `apps/desktop-gpui/src/shell/fuzzy.rs` | M2 | 砍掉(DIFF-ARCH-05) |
| DIA-033 | 子串命中打分 | apps/desktop-tauri/src/lib/fuzzy-match.ts:37-51 | 子串命中 `100 + max(0,40-idx*4) + max(0,20-floor(tLen/5))`，越靠前/目标越短分越高 | `apps/desktop-gpui/src/shell/fuzzy.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-034 | 子序列兜底 | apps/desktop-tauri/src/lib/fuzzy-match.ts:53-80 | 贪心子序列 + 连续奖励 4*run + 词首 +6 + 起始 +4，保证缩写可搜 | `apps/desktop-gpui/src/shell/fuzzy.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-035 | 边界判定 | apps/desktop-tauri/src/lib/fuzzy-match.ts:25-28 | isBoundary：非字母数字（空格/-/_/./:）视为词首，中文无小写转换 | `apps/desktop-gpui/src/shell/fuzzy.rs` | M2 | 砍掉(DIFF-ARCH-05) |
| DIA-036 | 自实现动机 | apps/desktop-tauri/src/lib/fuzzy-match.ts:1-15 | 约 60 行自研替代 fuse.js，避免引入索引库；GPUI 侧同样不引第三方 | `apps/desktop-gpui/src/shell/fuzzy.rs` 纯 Rust 移植 | M2 | 砍掉(DIFF-ARCH-05) |

## 2. 搜索（SearchDialog + searchStore + search-index）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| DIA-037 | 跳转目标 store | apps/desktop-tauri/src/store/searchStore.ts:12-26 | `target: SearchTarget \| null` + requestJump / consume；消费方为 useSearchJump 与 SettingsDialog；无 persist | `apps/desktop-gpui/src/state/search.rs`（GPUI App 全局 Entity） | M2 | 已实现 |
| DIA-038 | 条目种类 | apps/desktop-tauri/src/lib/search-index.ts:29-38 | 5 种 kind：tool / tool-section / setting / setting-field / page；数组顺序即分组顺序 | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-039 | 跳转目标结构 | apps/desktop-tauri/src/lib/search-index.ts:41-56 | SearchTarget：view、toolId?、anchor?、settingsMenu?、tabId?、textQuery?、textSearchOptions? | `apps/desktop-gpui/src/state/search.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-040 | 条目结构 | apps/desktop-tauri/src/lib/search-index.ts:59-70 | SearchEntry：id/kind/title/description/keywords/group/target/matchText? | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 已实现 |
| DIA-041 | 索引构建时机 | apps/desktop-tauri/src/lib/search-index.ts:72-78 | 模块加载即 buildAllEntries()；语言切换后 rebuildSearchIndex() 重建 | `apps/desktop-gpui/src/shell/search_index.rs`（i18n 变更事件重建） | M2 | 已实现 |
| DIA-042 | 工具条目 | apps/desktop-tauri/src/lib/search-index.ts:80-98 | id=`tool:${id}`；matchText=中英名/描述/keywords；group=分类标签 | `apps/desktop-gpui/src/shell/search_index.rs` + catalog | M2 | 已实现 |
| DIA-043 | 工具区块条目 | apps/desktop-tauri/src/lib/search-index.ts:116 | id=`${toolId}:${anchor.key}`，kind=tool-section，跳转 tool + anchor | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-044 | 设置分区条目 | apps/desktop-tauri/src/lib/search-index.ts:139-143 | id=`setting:${menuId}`，group=`chrome.search.group_settings`，target.settingsMenu | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 已实现 |
| DIA-045 | 设置字段条目 | apps/desktop-tauri/src/lib/search-index.ts:156-160 | id=`setting-field:${menuId}:${key}`，anchor=`settings:${menuId}:${key}` | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-046 | 页面条目 | apps/desktop-tauri/src/lib/search-index.ts:176-180 | id=`page:${view}`，group=`chrome.search.group_pages`，跳转 AppView | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 已实现 |
| DIA-047 | 打分与过滤 | apps/desktop-tauri/src/lib/search-index.ts:196-206 | matchText（toLowerCase）优先，无 matchText 用 title 兜底 | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-048 | 分组结果 | apps/desktop-tauri/src/lib/search-index.ts:213-237 | 空查询按 kind 返回全量（目录序）；非空按分数降序稳定排序，无命中不建组 | component::searchable_list 分组投射 + 自研打分 | M2 | 已实现 |
| DIA-049 | 全量读取 | apps/desktop-tauri/src/lib/search-index.ts:240-242 | getAllSearchEntries() 供其他入口复用 | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 砍掉(DIFF-ARCH-05) |
| DIA-050 | 对话框双模式 | apps/desktop-tauri/src/components/SearchDialog.tsx:67-73 | SearchMode='feature' \| 'text'；MODES 两组（feature=Search 图标、text=Files 图标） | `apps/desktop-gpui/src/shell/search_dialog.rs` + component::tab | M2 | 已实现 |
| DIA-051 | 正则/大小写/整词开关 | apps/desktop-tauri/src/components/SearchDialog.tsx:76-80 | MATCH_TOGGLES：caseSensitive / wholeWord / regex，三枚 toggle button | `apps/desktop-gpui/src/shell/search_dialog.rs`（自绘 segmented toggle） | M2 | 降级(DIFF-BEH-01) |
| DIA-052 | 命中高亮 | apps/desktop-tauri/src/components/SearchDialog.tsx:87-118 | HighlightLine：compileMatcher 命中段包 `<mark class="search-text-match-inline">`；`font-mono text-xs` | `apps/desktop-gpui/src/shell/text_highlight.rs`（Runs 分段 + 背景色） | M2 | 降级(DIFF-UI-06) |
| DIA-053 | 条目图标 | apps/desktop-tauri/src/components/SearchDialog.tsx:121-163 | 按 kind 映射 lucide 图标（tool 用目录图标；tool-section=FileText；setting=Settings；setting-field=Keyboard；page=Home/History/Puzzle/Info/Settings） | `apps/desktop-gpui/src/ui/icon.rs` 映射表 | M2 | 已实现 |
| DIA-054 | 默认文本模式 | apps/desktop-tauri/src/components/SearchDialog.tsx:168 | 默认 mode='text'（Ctrl+Shift+F 全局搜索），feature 模式对应 Ctrl+F 搜索 | `apps/desktop-gpui/src/shell/search_dialog.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-055 | 输入防抖 | apps/desktop-tauri/src/components/SearchDialog.tsx:184-190 | 80ms 防抖写入 debounced，并重置 loadedMatchCount=MATCH_BATCH_SIZE | `apps/desktop-gpui/src/shell/search_dialog.rs`（gpui timer） | M2 | 砍掉(DIFF-ARCH-05) |
| DIA-056 | 文本搜索分页 | apps/desktop-tauri/src/components/SearchDialog.tsx:194-211 | grouped=searchIndex(debounced)；tabGroups=searchTabsText(tabs, …, loadedMatchCount, matchOptions)；total/loadedCount 双统计 | `apps/desktop-gpui/src/shell/search_index.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-057 | 模式切换重置 | apps/desktop-tauri/src/components/SearchDialog.tsx:214-222 | switchMode 清空 query/debounced/loadedMatchCount/matchOptions/replaceOpen/replacement | `apps/desktop-gpui/src/shell/search_dialog.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-058 | 功能条目跳转 | apps/desktop-tauri/src/components/SearchDialog.tsx:224-227 | handleSelect → requestJump(entry.target) + onOpenChange(false) | `apps/desktop-gpui/src/state/search.rs` | M2 | 已实现 |
| DIA-059 | 文本命中跳转 | apps/desktop-tauri/src/components/SearchDialog.tsx:230-242 | handleTextSelect → requestJump({view:'tool', toolId:'text_editor', tabId, textQuery, textSearchOptions}) | `apps/desktop-gpui/src/shell/editor_workspace.rs` | M2 | 降级(DIFF-BEH-01) |
| DIA-060 | 单文件替换 | apps/desktop-tauri/src/components/SearchDialog.tsx:248-257 | applyReplaceToTab：跳过 largeFile；replaceInContent；store.setTabContent（标 dirty，不写盘） | `apps/desktop-gpui/src/shell/editor_workspace.rs` | M2 | 已实现 |
| DIA-061 | 替换全部/落盘 | apps/desktop-tauri/src/components/SearchDialog.tsx:260-289 | handleReplaceFile/handleReplaceAll → toast success/info；handleLoadMore 累计 MATCH_BATCH_SIZE | component::notification + 自研 edit 命令 | M2 | 降级(DIFF-BEH-01) |
| DIA-062 | 对话框装配 | apps/desktop-tauri/src/components/SearchDialog.tsx:383-539 | QuickPickDialog：leading 模式切换、inputTrailing 替换+三匹配钮、preserveSelectionOnChange=(mode==='text')、hint 替换栏、listFooter 加载更多、count 文案 | `apps/desktop-gpui/src/shell/search_dialog.rs` 自研 composite | M2 | 降级(DIFF-UI-06) |

## 3. 历史（HistoryPanel + historyStore + ipc + Rust）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| DIA-063 | 面板入口 | apps/desktop-tauri/src/components/HistoryPanel.tsx:11-15 | Props{onSelect(entry)}，App 挂载为独立视图（AppView='history'） | `apps/desktop-gpui/src/shell/history_panel.rs` | M2 | 已实现 |
| DIA-064 | 列表项结构 | apps/desktop-tauri/src/components/HistoryPanel.tsx:56-81 | 每行按钮 `w-full text-left px-4 py-2 hover:bg-accent`：第一行 toolId + 相对时间，第二行 inputSummary.textPreview `font-mono truncate` | component::list + `apps/desktop-gpui/src/shell/history_panel.rs` | M2 | 已实现 |
| DIA-065 | 时间分组 | apps/desktop-tauri/src/components/HistoryPanel.tsx:52-85 | **无时间分组**（仅逐条显示 formatDistanceToNow 相对时间），与任务假设不符 | component::history 的 list（不启用内建分组） | M2 | 已实现 |
| DIA-066 | 虚拟滚动 | apps/desktop-tauri/src/components/HistoryPanel.tsx:19-29 | `useVirtualizer` count、estimateSize 56、overscan 8、initialRect 800×600（jsdom 需要） | component::virtual_list 或 `component::list` 内建虚拟化 | M2 | 已实现 |
| DIA-067 | 滚动容器 | apps/desktop-tauri/src/components/HistoryPanel.tsx:52-55 | ScrollArea viewportRef=parentRef `min-h-0 flex-1`（虚拟列表依赖其 viewport） | component::scroll + `apps/desktop-gpui/src/ui/scroll_host.rs` | M2 | 已实现 |
| DIA-068 | 清空按钮 | apps/desktop-tauri/src/components/HistoryPanel.tsx:33-45 | header：h2 `text-sm font-semibold flex-1` + ghost sm 按钮 Trash2 + `chrome.history.clear`，disabled 条目为空 | component::button + `apps/desktop-gpui/src/shell/history_panel.rs` | M2 | 已实现 |
| DIA-069 | 清空确认 | apps/desktop-tauri/src/components/HistoryPanel.tsx:36-40 | **直接 `void clearHistory()`，无确认弹窗/无 config.general.confirm_on_clear 读取**（设置项存在但未被使用，登记为不符事实） | `apps/desktop-gpui/src/ui/confirm_dialog.rs`（M2 需补） | M2 | 已实现 |
| DIA-070 | 空态 | apps/desktop-tauri/src/components/HistoryPanel.tsx:47-50 | `flex-1 flex items-center justify-center text-sm text-muted-foreground`，文案 `chrome.history.empty` | component::empty | M2 | 已实现 |
| DIA-071 | 行点击回填 | apps/desktop-tauri/src/components/HistoryPanel.tsx:15-18 | onSelect(entry) 交由 App 处理（填 input_summary 到工具输入） | `apps/desktop-gpui/src/shell/router.rs` 回填命令 | M2 | 降级(DIFF-BEH-01) |
| DIA-072 | 内存上限 | apps/desktop-tauri/src/store/historyStore.ts:6 | MAX_IN_MEMORY=200，新条目置顶后 slice(0,200) | `apps/desktop-gpui/src/state/history.rs` | M2 | 已实现 |
| DIA-073 | 后端条目归一化 | apps/desktop-tauri/src/store/historyStore.ts:13-48 | BackendHistoryEntry（snake_case：tool_id/input_summary/output_summary/timestamp/duration_ms）；normalize：id=`${timestamp}-${tool_id}`、timestamp ISO、success 恒 true | `apps/desktop-gpui/src/state/history.rs`（serde 结构 + 归一） | M2 | 已实现 |
| DIA-074 | 加载动作 | apps/desktop-tauri/src/store/historyStore.ts:65-73 | loadHistory(limit=100) → safeInvoke('history_list',{limit}) | `apps/desktop-gpui/src/ipc/history.rs` | M2 | 已实现 |
| DIA-075 | 清空动作 | apps/desktop-tauri/src/store/historyStore.ts:75-82 | clearHistory → safeInvoke('history_clear',{})，成功后 entries=[] | `apps/desktop-gpui/src/ipc/history.rs` | M2 | 已实现 |
| DIA-076 | 实时追加 | apps/desktop-tauri/src/store/historyStore.ts:84-90 | applyHistoryAdded 归一后置顶；由 App 监听 `history_added` 事件驱动 | `apps/desktop-gpui/src/state/history.rs`（channel 订阅） | M2 | 降级(DIFF-BEH-01) |
| DIA-077 | IPC 错误归一 | apps/desktop-tauri/src/lib/ipc.ts:101-152 | normalizeIpcError / unwrapResponse：success&&data!==undefined 才 ok，统一 AppError→CommandError | `apps/desktop-gpui/src/ipc/mod.rs`（Rust 侧 Result+envelope） | M1 | 已实现 |
| DIA-078 | IPC 安全包装 | apps/desktop-tauri/src/lib/ipc.ts:164-174 | safeInvoke try/catch 归一化，不抛错，返回 {ok,value}/{ok:false,error} | `apps/desktop-gpui/src/ipc/mod.rs` | M1 | 已实现 |
| DIA-079 | 结构化错误文案 | apps/desktop-tauri/src/lib/ipc.ts:68-86 | formatStructuredDetail：size/max→文件过大、out_of_memory、input_too_large；secs→timeout after Ns | `apps/desktop-gpui/src/ipc/error.rs` | M1 | 降级(DIFF-BEH-01) |
| DIA-080 | 后端列表命令 | crates/qraft-tauri/src/commands/history.rs:27-38 | history_list_inner(limit None→100)，读 jsonl 返回数组 | `apps/desktop-gpui/src/ipc/history.rs` 复刻 Rust command 薄层 | M2 | 已实现 |
| DIA-081 | 后端清空命令 | crates/qraft-tauri/src/commands/history.rs:45-59 | history_clear_inner 清空后 emit `history_cleared`（payload {tool_id}，camelCase） | `apps/desktop-gpui/src/ipc/history.rs` | M2 | 已实现 |
| DIA-082 | jsonl 存储与裁剪 | crates/qraft-runtime/src/store/history.rs:11-12,27-37,51-91 | TRIM_FACTOR=2；每行一条 JSON 追加；`general.max_history`(0=不限) 超 max*2 行时重写保留最近 max 条（write_bytes_atomic） | `apps/desktop-gpui/src/state/history_store.rs`（复用 qraft-core 无 Tauri 逻辑） | M2 | 已实现 |
| DIA-083 | 容量上限语义 | crates/qraft-runtime/src/store/history.rs:101-119 | add 持 write_lock 追加，行数估算 estimate_line_count；容量由配置 max_history 控制（默认见 config） | `apps/desktop-gpui/src/state/history_store.rs` | M2 | 已实现 |

## 4. 设置（SettingsDialog + SettingsPanel + UpdateSection）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| DIA-084 | 设置窗尺寸 | apps/desktop-tauri/src/components/SettingsDialog.tsx:43-47 | 880×620，最小 520×400；useDialogWindow 管拖动/缩放 | component::dialog + `apps/desktop-gpui/src/ui/modal_host.rs` | M1 | 降级(DIFF-UI-06) |
| DIA-085 | 菜单结构 | apps/desktop-tauri/src/components/SettingsDialog.tsx:49,76-107 | MenuId='theme' \| 'font' \| 'general' \| 'tools' \| 'shortcuts'，五项带图标与 `settings.*_title` 文案 | component::sidebar + component::tab::Tab | M1 | 已实现 |
| DIA-086 | 默认分区 | apps/desktop-tauri/src/components/SettingsDialog.tsx:65-67 | active 默认 'theme'，toolsTab 默认 'editor' | `apps/desktop-gpui/src/shell/settings_dialog.rs` | M1 | 已实现 |
| DIA-087 | 搜索跳转消费 | apps/desktop-tauri/src/components/SettingsDialog.tsx:115-138 | open 时读 searchStore.target：setActive(settingsMenu)、解析 anchor `settings:tools:<tab>` 切标签、scheduleHighlight(anchor)、consume() | `apps/desktop-gpui/src/state/search.rs` + 自研 highlight | M2 | 降级(DIFF-BEH-01) |
| DIA-088 | 非模态弹窗 | apps/desktop-tauri/src/components/SettingsDialog.tsx:141-155 | Dialog modal={false}（避 RemoveScroll 导致 FontPicker 滚轮失效）+ 自绘遮罩点击关闭 | `apps/desktop-gpui/src/ui/modal_host.rs`（非 modal 浮层 + 点击外部关闭） | M1 | 已实现 |
| DIA-089 | 自定义定位外壳 | apps/desktop-tauri/src/components/SettingsDialog.tsx:159-170 | DialogPrimitive.Content：fixed + rect + transform none + `z-50 flex flex-col rounded-xl border bg-background shadow-2xl` | `apps/desktop-gpui/src/ui/modal_host.rs`（绝对定位 + 拖拽 rect） | M1 | 降级(DIFF-UI-06) |
| DIA-090 | 标题栏拖拽 | apps/desktop-tauri/src/components/SettingsDialog.tsx:172-191 | `h-12 cursor-grab … bg-muted/30` + GripHorizontal + DialogTitle + 关闭钮 `p-1.5` | `apps/desktop-gpui/src/ui/modal_host.rs`（mouse drag on titlebar） | M1 | 降级(DIFF-BEH-01) |
| DIA-091 | 左菜单渲染 | apps/desktop-tauri/src/components/SettingsDialog.tsx:194-228 | `w-52 border-r bg-muted/30 p-2`；active `bg-primary/10 text-primary`，尾部 Check；`data-search-anchor=settings:${id}` | component::sidebar::Sidebar | M1 | 已实现 |
| DIA-092 | 右内容滚动 | apps/desktop-tauri/src/components/SettingsDialog.tsx:225 | 右侧 `min-w-0 flex-1` ScrollArea + `p-6` | component::scroll | M1 | 已实现 |
| DIA-093 | 四角缩放手柄 | apps/desktop-tauri/src/components/SettingsDialog.tsx:231-234 | DialogResizeHandle se/sw/ne/nw `h-4 w-4`（2px 热区 + cursor） | `apps/desktop-gpui/src/ui/modal_host.rs`（resize handles） | M1 | 砍掉(DIFF-BEH-01) |
| DIA-094 | 外观·调色板卡片 | apps/desktop-tauri/src/components/SettingsPanel.tsx:202-301 | ThemeCard 网格 `grid grid-cols-2 gap-3 sm:grid-cols-3`；选中 `border-primary ring-2`；预览条 `h-12`；anchor settings:theme:presets | `apps/desktop-gpui/src/shell/settings/theme.rs` + component::grid_layout | M1 | 已实现 |
| DIA-095 | 外观·跟随系统 | apps/desktop-tauri/src/components/SettingsPanel.tsx:239-262 | 首卡「跟随系统」→ setPalette('system')；预览两色 oklch(0.16…)/oklch(0.99…) | `apps/desktop-gpui/src/shell/settings/theme.rs` | M1 | 已实现 |
| DIA-096 | 外观·自定义强调色 | apps/desktop-tauri/src/components/SettingsPanel.tsx:265-299 | `input type=color size-10` + Input `w-32`；parseHexColor 校验，非法不落库；setPalette('custom', hex)；anchor settings:theme:custom | component::color_picker + `apps/desktop-gpui/src/shell/settings/theme.rs` | M2 | 已实现 |
| DIA-097 | 字体·UI 字体 | apps/desktop-tauri/src/components/SettingsPanel.tsx:410-430 | FontPicker（系统字体懒加载 ensureFontsLoaded）+ applyFontFamily + localStorage `font_family`（null→removeItem） | component::combobox + `apps/desktop-gpui/src/ui/font_picker.rs` | M1 | 已实现 |
| DIA-098 | 字体·等宽字体 | apps/desktop-tauri/src/components/SettingsPanel.tsx:430-447 | 同 UI 字体，key `mono_font_family`，applyMonoFontFamily | component::combobox + `apps/desktop-gpui/src/ui/font_picker.rs` | M1 | 已实现 |
| DIA-099 | 字体·字号 | apps/desktop-tauri/src/components/SettingsPanel.tsx:448-468 | FONT_SIZE_LEVELS 5 档按钮组 → applyFontSizeLevel + localStorage `font_size_level` | `apps/desktop-gpui/src/shell/settings/font.rs` | M1 | 已实现 |
| DIA-100 | 字体·字重 | apps/desktop-tauri/src/components/SettingsPanel.tsx:470-500 | FONT_WEIGHT_LEVELS 5 档（300–700）→ applyFontWeightLevel + `font_weight_level` | `apps/desktop-gpui/src/shell/settings/font.rs` | M1 | 降级(DIFF-BEH-01) |
| DIA-101 | 字体预览 | apps/desktop-tauri/src/components/SettingsPanel.tsx:390-396 | 两块 `rounded-lg border bg-muted/30 p-4` 预览（UI 字体 3 行 / Mono 3 行），字号字重实时跟随 | `apps/desktop-gpui/src/shell/settings/font.rs` | M1 | 已实现 |
| DIA-102 | 通用·历史上限 | apps/desktop-tauri/src/components/SettingsPanel.tsx:579-592 | RHF+zod generalSchema(maxHistory 0–10000)；保存 `setConfig('general.max_history')` | `apps/desktop-gpui/src/shell/settings/general.rs` + component::form | M1 | 已实现 |
| DIA-103 | 通用·清理确认 | apps/desktop-tauri/src/components/SettingsPanel.tsx:593-598 | Switch/Switch 行 → setConfig('general.confirm_on_clear')（**原生 input type=checkbox**，违反 AGENTS 表单规范，登记） | component::switch（GPUI 侧统一） | M1 | 已实现 |
| DIA-104 | 通用·语言 | apps/desktop-tauri/src/components/SettingsPanel.tsx:599-624 | Select 受控 languageOverride + form.setValue + changeLocale(v) 即时预览；保存 `general.language` | component::select + `apps/desktop-gpui/src/i18n/mod.rs` | M1 | 已实现 |
| DIA-105 | 通用·智能检测开关 | apps/desktop-tauri/src/components/SettingsPanel.tsx:625-640 | Switch → uiStore.smartDetectionEnabled/toggleSmartDetection（只存 localStorage，不进 Rust config） | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| DIA-106 | 通用·保存/重置 | apps/desktop-tauri/src/components/SettingsPanel.tsx:555-575 | 保存时三次 setConfig + toast `settings.saved_toast`；重置按钮 form.reset | component::button + component::notification | M1 | 降级(DIFF-BEH-01) |
| DIA-107 | 快捷键·捕获输入 | apps/desktop-tauri/src/components/SettingsPanel.tsx:663-759 | ShortcutInput：capturing 态 window keydown capture 阶段 preventDefault/stopPropagation；修饰键不单独捕获；Esc 取消；Backspace/Delete 清空；外部 mousedown 取消 | `apps/desktop-gpui/src/shell/settings/shortcut_input.rs` 自研 | M2 | 降级(DIFF-BEH-01) |
| DIA-108 | 快捷键·持久化 | apps/desktop-tauri/src/components/SettingsPanel.tsx:765-911 | 27 项默认绑定；onSubmit 只写 dirty 字段 `setConfig('shortcuts.${k}')`；无改动 toast；恢复默认 resetConfig('shortcuts')；anchor settings:shortcuts:${key} | `apps/desktop-gpui/src/state/config.rs` | M2 | 已实现 |
| DIA-109 | 快捷键·pending 项 | apps/desktop-tauri/src/components/SettingsPanel.tsx:99-133 | search 快捷键标 pending（未接入），徽标 `bg-muted text-[10px]` | `apps/desktop-gpui/src/shell/settings/shortcut_input.rs` | M2 | 降级(DIFF-UI-06) |
| DIA-110 | 编辑器·显示开关 | apps/desktop-tauri/src/components/SettingsPanel.tsx:916-960 | 5 个 Switch（bracketPairColorization/stickyScroll/indentationGuides/wordWrap/minimap）→ setConfig(`editor.display.${key}`) | component::switch + `apps/desktop-gpui/src/shell/settings/editor.rs` | M2 | 已实现 |
| DIA-111 | 编辑器·字号 | apps/desktop-tauri/src/components/SettingsPanel.tsx:971-1000 | Select h-8 w-24 tabular-nums，EDITOR_FONT_SIZE_CHOICES 12–20 → setConfig('editor.fontSize') | component::select | M2 | 降级(DIFF-BEH-01) |
| DIA-112 | 编辑器·缩进 | apps/desktop-tauri/src/components/SettingsPanel.tsx:1000-1050 | tabSize Select 2/4/8；缩进字符 spaces/tabs 映射 insertSpaces；anchor settings:tools:editor | component::select | M2 | 已实现 |
| DIA-113 | 编辑器·命名风格 | apps/desktop-tauri/src/components/SettingsPanel.tsx:1050-1167 | Checkbox 勾选 NAMING_CONVENTIONS → setConfig('editor.namingConvention.enabled')；顺序列表上下移 → setConfig('editor.namingConvention.order') | component::checkbox + `apps/desktop-gpui/src/shell/settings/editor.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-114 | 工具设置·JSON 缩进 | apps/desktop-tauri/src/components/SettingsPanel.tsx:1175-1272 | 读 config.tool_prefs['json_formatter'].values.indent；保存整段 `setConfig('tool_prefs.json_formatter', …)`（注释：三段键首次保存 invalid path）；anchor settings:tools:json_formatter:indent | `apps/desktop-gpui/src/shell/settings/tools.rs` | M2 | 已实现 |
| DIA-115 | 工具设置·标签页 | apps/desktop-tauri/src/components/SettingsPanel.tsx:902-1337 | Tabs editor / json_formatter，TabsList `w-fit`，trigger `gap-1.5`，data-testid tool-tab-editor/tool-tab-json_formatter | component::tab | M2 | 已实现 |
| DIA-116 | 面板装配 | apps/desktop-tauri/src/components/SettingsPanel.tsx:1339-1368 | 整页装配（Section 标题 `text-lg font-semibold` + 各 Section 顺序 theme/font/general/tools/shortcuts） | `apps/desktop-gpui/src/shell/settings/mod.rs` | M1 | 已实现 |
| DIA-117 | 更新按钮 | apps/desktop-tauri/src/components/UpdateSection.tsx:24-37 | Button outline `h-6 rounded-full px-2 text-xs`；disabled=checking\|\|installing；文案 settings.checking/check_update | component::button + `apps/desktop-gpui/src/shell/update_dialog.rs` | M8 | 降级(DIFF-SYS-09) |
| DIA-118 | 更新弹窗 | apps/desktop-tauri/src/components/UpdateSection.tsx:48-110 | open=updateInfo.available；max-w-md；installing 时禁关闭/Esc/外部点击；标题 settings.new_version_found + 当前版本；install_mode_label | component::dialog + `apps/desktop-gpui/src/shell/update_dialog.rs` | M8 | 砍掉(DIFF-SYS-09) |
| DIA-119 | 更新日志滚动区 | apps/desktop-tauri/src/components/UpdateSection.tsx:70-90 | notes 走 ScrollArea `max-h-40 rounded-md border` + `<pre class="p-2 text-xs whitespace-pre-wrap">` | component::scroll + component::text | M8 | 砍掉(DIFF-SYS-09) |
| DIA-120 | 更新进度与动作 | apps/desktop-tauri/src/components/UpdateSection.tsx:92-110 | Progress（`progress!==null && !manualInstall`）；按钮 later / open_releases / install（manualInstall→go_download，installing→downloading） | component::progress + `apps/desktop-gpui/src/shell/update_dialog.rs` | M8 | 砍掉(DIFF-SYS-09) |

## 5. 关于（AboutDialog + changelog）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| DIA-121 | 关于窗尺寸 | apps/desktop-tauri/src/components/AboutDialog.tsx:59-63 | 920×640，最小 560×420；useDialogWindow | component::dialog + `apps/desktop-gpui/src/ui/modal_host.rs` | M2 | 已实现 |
| DIA-122 | 四个分区 | apps/desktop-tauri/src/components/AboutDialog.tsx:69-83 | AboutCategory='info' \| 'changelog' \| 'licenses' \| 'components'；图标 Info/History/BookOpen/Code | component::tab + `apps/desktop-gpui/src/shell/about_dialog.rs` | M2 | 已实现 |
| DIA-123 | 版本号来源 | apps/desktop-tauri/src/components/AboutDialog.tsx:90 | `APP_VERSION=__APP_VERSION__`（Vite 构建注入，唯一来源 package.json） | `qraft-gpui/build.rs` 注入 CARGO_PKG_VERSION | M0 | 已实现 |
| DIA-124 | 应用信息行 | apps/desktop-tauri/src/components/AboutDialog.tsx:93-99 | 5 行：名称/版本/技术栈/shadcn+Tailwind 4/更新源 GitHub Releases | component::description_list + `apps/desktop-gpui/src/shell/about_dialog.rs` | M2 | 已实现 |
| DIA-125 | 开源许可清单 | apps/desktop-tauri/src/components/AboutDialog.tsx:105-144 | 20 条 LICENSES（React/Tauri/Vite/Monaco/Lucide/Zustand/RHF/Zod/sonner/Rust/Tokio/Serde/Chrono/window-vibrancy 等，含 license + homepage 外链） | `apps/desktop-gpui/src/shell/about_dialog.rs` + component::link | M2 | 已实现 |
| DIA-126 | 组件清单数据 | apps/desktop-tauri/src/components/AboutDialog.tsx:150-719 | OpenSourceComponent{name,version,source:'frontend'\|'rust',description:LocalizedText,license,repository?,homepage?}；前端+rust 依赖硬化清单 | `apps/desktop-gpui/src/shell/about_dialog.rs`（编译期 include 清单） | M2 | 已实现 |
| DIA-127 | 变更类别徽标 | apps/desktop-tauri/src/components/AboutDialog.tsx:722-730 | CHANGE_CATEGORY_VARIANT：feature=default / fix=destructive / refactor=secondary / chore=outline | component::tag | M2 | 已实现 |
| DIA-128 | 关于·信息分区 | apps/desktop-tauri/src/components/AboutDialog.tsx:846-881 | Logo `size-20 rounded-2xl` + Qraft 标题 + Badge `v{APP_VERSION}` + UpdateCheckButton + 信息 Card | `apps/desktop-gpui/src/shell/about_dialog.rs` | M2 | 已实现 |
| DIA-129 | 关于·更新日志分区 | apps/desktop-tauri/src/components/AboutDialog.tsx:887-940 | Accordion type=single defaultValue=最新版本；trigger 版本号+date Badge+summary；content 每条 Badge(类别)+`cat_*` 文案+描述 | component::accordion + component::badge | M2 | 已实现 |
| DIA-130 | 关于·许可分区 | apps/desktop-tauri/src/components/AboutDialog.tsx:946-982 | Card 行：name + 外链 `target=_blank rel=noopener` + license Badge | component::link + component::tag | M2 | 已实现 |
| DIA-131 | 关于·组件分组 | apps/desktop-tauri/src/components/AboutDialog.tsx:988-1062 | Accordion 名称+描述+版本/许可 Badge；展开显示 repo/homepage/license 三个外链 | component::accordion + component::link | M2 | 降级(DIFF-UI-06) |
| DIA-132 | 关于·组件分区 | apps/desktop-tauri/src/components/AboutDialog.tsx:1064-1104 | Tabs frontend/rust `flex flex-col gap-4`；TabsList `w-fit`（注释：不加被 stretch 拉满）；desc 含 total 插值 | component::tab | M2 | 降级(DIFF-UI-06) |
| DIA-133 | 更新日志数据 | apps/desktop-tauri/src/lib/changelog.ts:35-57 | VersionInfo{version,date,summary:LocalizedText,changes:ChangeEntry[]}；ChangeCategory 4 类；CHANGELOG_VERSIONS 头部起最新版本 | `apps/desktop-gpui/src/shell/changelog_data.rs`（include_str 生成） | M2 | 已实现 |
| DIA-134 | 版本条目规模 | apps/desktop-tauri/src/lib/changelog.ts:57-1322 | 20 个版本（0.3.8 → 0.1.0），152 条变更明细，双语成对（zh/en） | `apps/desktop-gpui/src/shell/changelog_data.rs` | M2 | 已实现 |

## 6. 重命名 / 错误边界 / Toast

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| DIA-135 | 重命名对话框 | apps/desktop-tauri/src/components/RenameDialog.tsx:22-36 | Props{open,title,initialValue?,placeholder?,onConfirm(trimmed),onCancel,testid}；通用重命名（文件/标签/编辑器） | component::dialog + `apps/desktop-gpui/src/ui/rename_dialog.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-136 | 初始值/校验 | apps/desktop-tauri/src/components/RenameDialog.tsx:38-50 | useState(initialValue) + trimmed；条件渲染保证初始化器拿最新值；确认钮 disabled=!trimmed | `apps/desktop-gpui/src/ui/rename_dialog.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-137 | 输入交互 | apps/desktop-tauri/src/components/RenameDialog.tsx:67-81 | Input autoFocus + onFocus select()（全选）+ Enter 提交（Enter 仅 trimmed 时） | component::input::TextInput + 自研按键处理 | M2 | 砍掉(DIFF-BEH-01) |
| DIA-138 | 底部动作 | apps/desktop-tauri/src/components/RenameDialog.tsx:82-101 | 取消 outline sm（chrome.common.cancel）/ 确认 sm（chrome.common.confirm），三个 data-testid 派生 | component::button + `apps/desktop-gpui/src/ui/rename_dialog.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-139 | 错误边界捕获 | apps/desktop-tauri/src/components/ErrorBoundary.tsx:22-38 | 类组件 getDerivedStateFromError + componentDidCatch → showAlert destructive + console.error('[ErrorBoundary]', error, componentStack) | `apps/desktop-gpui/src/error_boundary.rs`（自研 panic hook + catch_unwind） | M2 | 砍掉(DIFF-BEH-01) |
| DIA-140 | 错误边界兜底 UI | apps/desktop-tauri/src/components/ErrorBoundary.tsx:56-77 | fallback 优先；否则 Alert destructive + AlertCircle + 标题/描述 + 重试/复制按钮 | component::alert + `apps/desktop-gpui/src/error_boundary.rs` | M2 | 砍掉(DIFF-BEH-01) |
| DIA-141 | 错误复制 | apps/desktop-tauri/src/components/ErrorBoundary.tsx:44-54 | 拼 name+message+stack → navigator.clipboard.writeText（**未走 Rust 剪贴板**，与 AGENTS 约定不符，登记） | component::clipboard（GPUI 无系统剪贴板需 Rust 侧） | M2 | 砍掉(DIFF-ARCH-05) |
| DIA-142 | 硬编码文案 | apps/desktop-tauri/src/components/ErrorBoundary.tsx:71-76 | 'Copy error' 为硬编码英文（未 i18n，en-sweep 不覆盖此路径）；重试/标题走 i18n | `apps/desktop-gpui/src/error_boundary.rs`（统一走 i18n 表，消除硬编码） | M2 | 砍掉(DIFF-ARCH-05) |
| DIA-143 | Toast 宿主 | apps/desktop-tauri/src/components/ui/sonner.tsx:38-84 | `<Toaster theme={sonner} className='toaster group' icons …>`，toastOptions.classNames 定制容器/标题/描述/按钮 | component::notification（NotificationList）+ `apps/desktop-gpui/src/toast.rs` | M2 | 降级(DIFF-UI-06) |
| DIA-144 | Toast 主题联动 | apps/desktop-tauri/src/components/ui/sonner.tsx:10-36 | DARK_PALETTES 集合 + MutationObserver 监听 `data-palette` 属性决定 sonner 明暗 | `apps/desktop-gpui/src/theme.rs`（ThemeMode 直接推导，无需 observer） | M2 | 已实现 |
| DIA-145 | Toast 类型色条 | apps/desktop-tauri/src/components/ui/sonner.tsx:17-36 | 按 data-type 左侧 4px 色条（success 绿/error 红/warning 琥珀/info 蓝）+ 图标着色 | component::notification 语义色 + 自研 left border | M2 | 降级(DIFF-UI-06) |
| DIA-146 | showAlert 分发 | apps/desktop-tauri/src/lib/toast-alert.ts:26-60 | showAlert variant→sonner success/error/info/warning；copyTextWithFeedback 写剪贴板后 toast（70–80 字符预览） | `apps/desktop-gpui/src/toast.rs` + `apps/desktop-gpui/src/clipboard.rs` | M2 | 降级(DIFF-BEH-01) |

## 7. 状态与持久化（7 个 store + hooks + keepalive）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| STATE-001 | AppView 枚举 | apps/desktop-tauri/src/store/uiStore.ts:22 | `view: 'welcome' \| 'tool' \| 'settings' \| 'extensions' \| 'history' \| 'about'`，壳层路由唯一状态 | `apps/desktop-gpui/src/state/ui.rs`（AppView enum） | M1 | 已实现 |
| STATE-002 | 最近使用上限 | apps/desktop-tauri/src/store/uiStore.ts:25 | MAX_RECENTS=12，openTool 时去重置顶 slice(0,12) | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| STATE-003 | uiStore 字段 | apps/desktop-tauri/src/store/uiStore.ts:27-58 | view/sidebarCollapsed/favorites/recents/expandedCategories/smartDetectionEnabled/detectedTools/detectedText/detectDismissed | `apps/desktop-gpui/src/state/ui.rs`（单一 UiState Entity） | M1 | 已实现 |
| STATE-004 | uiStore persist | apps/desktop-tauri/src/store/uiStore.ts:136 | persist name `qraft_ui_v1`（v1 版本后缀，键名带版本以便升级弃旧） | `apps/desktop-gpui/src/state/persist.rs`（Rust 侧 JSON 落盘） | M1 | 已实现 |
| STATE-005 | 持久化字段裁剪 | apps/desktop-tauri/src/store/uiStore.ts:148-154 | partialize 仅 sidebarCollapsed/favorites/recents/expandedCategories/smartDetectionEnabled | `apps/desktop-gpui/src/state/persist.rs` serde 显式字段 | M1 | 已实现 |
| STATE-006 | 水合清洗 | apps/desktop-tauri/src/store/uiStore.ts:139-146 | merge 时过滤 DEFAULT_TOOL_ID 收藏（内置工具不可收藏） | `apps/desktop-gpui/src/state/persist.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-007 | setView | apps/desktop-tauri/src/store/uiStore.ts:60-78 | 视图切换动作，壳层唯一入口（不直接改 view） | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| STATE-008 | openTool | apps/desktop-tauri/src/store/uiStore.ts:75-85 | 打开工具唯一入口：`toolStateStore.selectTool(id)` + recents 更新 + view='tool' | `apps/desktop-gpui/src/state/ui.rs`（open_tool 方法） | M1 | 已实现 |
| STATE-009 | goWelcome | apps/desktop-tauri/src/store/uiStore.ts:60-78 | 回欢迎页（view='welcome'） | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| STATE-010 | 侧栏折叠 | apps/desktop-tauri/src/store/uiStore.ts:60-78 | toggleSidebar → sidebarCollapsed 布尔（224/56px 两态） | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| STATE-011 | 智能检测开关 | apps/desktop-tauri/src/store/uiStore.ts:60-78 | toggleSmartDetection（持久化在 uiStore，与 config 分离） | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| STATE-012 | 检测结果集 | apps/desktop-tauri/src/store/uiStore.ts:27-58 | setDetectedTools / dismissDetect / detectedText；命令面板与检测条共用 | `apps/desktop-gpui/src/shell/clipboard_bar.rs` | M2 | 已实现 |
| STATE-013 | 收藏/排序 | apps/desktop-tauri/src/store/uiStore.ts:60-78 | toggleFavorite / moveFavorite（数组顺序即侧栏顺序） | `apps/desktop-gpui/src/state/ui.rs` | M1 | 已实现 |
| STATE-014 | 分类展开 | apps/desktop-tauri/src/store/uiStore.ts:60-78 | toggleCategory / expandCategory（8 大分类折叠状态） | `apps/desktop-gpui/src/shell/sidebar.rs` | M1 | 已实现 |
| STATE-015 | 清空最近 | apps/desktop-tauri/src/store/uiStore.ts:60-78 | clearRecents（侧栏右键菜单动作） | `apps/desktop-gpui/src/state/ui.rs` | M2 | 砍掉(DIFF-BEH-01) |
| STATE-016 | config 归一化 | apps/desktop-tauri/src/store/configStore.ts:17-54 | normalizeConfig 深合并默认值 + 旧快捷键迁移（cycle_naming_case 'Shift+Alt+C'→默认） | `apps/desktop-gpui/src/state/config.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-017 | configStore 字段 | apps/desktop-tauri/src/store/configStore.ts:56-70 | config/loading/error + loadConfig/setConfig/resetConfig/applyConfigChanged（无 persist，落 Rust config.json） | `apps/desktop-gpui/src/state/config.rs` | M1 | 已实现 |
| STATE-018 | loadConfig | apps/desktop-tauri/src/store/configStore.ts:91-107 | safeInvoke('config_get_all')；成功后语言变更 changeLocale/applyMonacoNls/rebuildSearchIndex 三连 | `apps/desktop-gpui/src/state/config.rs` | M1 | 已实现 |
| STATE-019 | setConfig | apps/desktop-tauri/src/store/configStore.ts:109-137 | 乐观更新 setByPath 后 safeInvoke('config_set',{key,value})，失败时 loadConfig 回滚 | `apps/desktop-gpui/src/state/config.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-020 | resetConfig | apps/desktop-tauri/src/store/configStore.ts:139-146 | safeInvoke('config_reset',{key}) 后 loadConfig（恢复默认分区） | `apps/desktop-gpui/src/state/config.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-021 | 变更广播 | apps/desktop-tauri/src/store/configStore.ts:148-172 | applyConfigChanged：newValue null→loadConfig，否则 setByPath（后端/其他窗口变更同步） | `apps/desktop-gpui/src/state/config.rs`（channel 广播） | M1 | 降级(DIFF-BEH-01) |
| STATE-022 | 点分路径写值 | apps/desktop-tauri/src/store/configStore.ts:74-84 | setByPath 按 key 的 `.` 分段写嵌套对象 | `apps/desktop-gpui/src/state/config.rs` | M1 | 已实现 |
| STATE-023 | config 载体 | apps/desktop-tauri/src/store/configStore.ts:91-107 | 唯一真相源为 `app_config_dir/config.json`（Rust store），前端不落 localStorage | `apps/desktop-gpui/src/state/config_store.rs`（复用 qraft-core 无 Tauri 逻辑） | M1 | 已实现 |
| STATE-024 | toolState 字段 | apps/desktop-tauri/src/store/toolStateStore.ts:30-52 | availableTools/toolMetadataById(Map)/currentToolId('text_editor')/running/streamingTasks(Map) | `apps/desktop-gpui/src/state/tools.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-025 | 工具清单加载 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | loadTools → safeInvoke('tool_list')，metadata 建 Map 供 O(1) 查询 | `apps/desktop-gpui/src/state/tools.rs` | M1 | 已实现 |
| STATE-026 | 选择工具 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | selectTool(id) 设 currentToolId（由 uiStore.openTool 调用） | `apps/desktop-gpui/src/state/tools.rs` | M1 | 已实现 |
| STATE-027 | 执行工具 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | executeTool → 'tool_execute'，返回 CommandResponse envelope | `apps/desktop-gpui/src/state/tools.rs` | M3 | 已实现 |
| STATE-028 | 流式执行 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | executeStream → 'tool_execute_stream'，返回 taskId | `apps/desktop-gpui/src/state/tools.rs` | M3 | 砍掉(DIFF-BEH-01) |
| STATE-029 | 取消任务 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | cancelTask(taskId) → 'tool_cancel' | `apps/desktop-gpui/src/state/tools.rs` | M3 | 砍掉(DIFF-BEH-01) |
| STATE-030 | 进度/分片 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | applyToolProgress / applyToolChunk 累积 streamingTasks | `apps/desktop-gpui/src/state/tools.rs` | M3 | 砍掉(DIFF-BEH-01) |
| STATE-031 | 完成/失败清理 | apps/desktop-tauri/src/store/toolStateStore.ts:54-120 | applyToolCompleted/Failed/Cancelled 时清空 chunk 释放内存 | `apps/desktop-gpui/src/state/tools.rs` | M3 | 砍掉(DIFF-BEH-01) |
| STATE-032 | dispatch 交接 | apps/desktop-tauri/src/store/handoffStore.ts:11-25 | HandoffPayload{toolId,text,side:'original'\|'modified'}；pending 单槽 | `apps/desktop-gpui/src/state/handoff.rs` | M3 | 已实现 |
| STATE-033 | 交接动作 | apps/desktop-tauri/src/store/handoffStore.ts:32-55 | requestHandoff/peekHandoff/consumeHandoff/consumeHandoffPayload（模块级函数，非 hook） | `apps/desktop-gpui/src/state/handoff.rs` | M3 | 已实现 |
| STATE-034 | 工具菜单栏 store | apps/desktop-tauri/src/store/toolMenubarStore.ts:26-42 | ownerToolId + menus: ToolMenu[] + registry Map<toolId, ToolMenu[]> | `apps/desktop-gpui/src/state/menubar.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-035 | 菜单注册/清理 | apps/desktop-tauri/src/store/toolMenubarStore.ts:44-108 | setMenus 覆盖写 registry+menus；clear(toolId?) 仅清自己；模块级订阅 toolStateStore 在激活工具变化时重放菜单 | `apps/desktop-gpui/src/state/menubar.rs` | M1 | 降级(DIFF-BEH-01) |
| STATE-036 | useToolMenus | apps/desktop-tauri/src/store/toolMenubarStore.ts:110-131 | useLayoutEffect setMenus + useEffect cleanup clear（挂载即注册，卸载即清） | `apps/desktop-gpui/src/state/menubar.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| STATE-037 | keepalive 名额 | apps/desktop-tauri/src/lib/keepalive.ts:20 | MAX_KEEPALIVE_SLOTS=10（同时保活的工具数上限） | `apps/desktop-gpui/src/shell/keepalive.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| STATE-038 | 工具权重 | apps/desktop-tauri/src/lib/keepalive.ts:23-29 | catalog heavy 工具占 2 槽，其余 1 槽（重量级工具更快被淘汰） | `apps/desktop-gpui/src/shell/keepalive.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| STATE-039 | 总名额结算 | apps/desktop-tauri/src/lib/keepalive.ts:31-33 | totalSlots(visited) 累加各工具权重；未知 toolId 按 1 计 | `apps/desktop-gpui/src/shell/keepalive.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| STATE-040 | 访问队列 | apps/desktop-tauri/src/lib/keepalive.ts:35-48 | pushVisited：去重后 push，按名额从最旧淘汰（跳过当前工具，至少保留 1） | `apps/desktop-gpui/src/shell/keepalive.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| STATE-041 | 工具执行 hook | apps/desktop-tauri/src/hooks/useTool.ts:20-91 | metadata 从 toolMetadataById O(1)；本地 result/error/alerts；execute/executeStream 记 taskIdRef；reset | `apps/desktop-gpui/src/state/tools.rs`（工具视图 model） | M3 | 已实现 |
| STATE-042 | 卸载取消 | apps/desktop-tauri/src/hooks/useTool.ts:20-91 | unmount cleanup 若有 taskId 则 cancelTask，避免孤儿流 | `apps/desktop-gpui/src/state/tools.rs`（Drop 实现） | M3 | 砍掉(DIFF-BEH-01) |
| STATE-043 | 交接 hook | apps/desktop-tauri/src/hooks/useToolHandoff.ts:9-22 | latest-ref 保存 apply；currentToolId===toolId 时 consumeHandoff 并应用 | `apps/desktop-gpui/src/state/handoff.rs` | M3 | 已实现 |
| STATE-044 | 无持久化 store | apps/desktop-tauri/src/store/searchStore.ts:12-26 | searchStore / historyStore / toolStateStore / handoffStore / toolMenubarStore 均无 persist（会话内状态） | `apps/desktop-gpui/src/state/*.rs` | M1 | 已实现 |
| STATE-045 | 跨窗口同步模型 | apps/desktop-tauri/src/lib/popout-window.ts:10-12 | 「快照式独立窗口」：popout 挂载时从共享 localStorage 水合，不实时同步，最后写入者胜；Rust 侧窗口状态由插件持久化 | `apps/desktop-gpui/src/shell/popout.rs`（快照 + 落盘时序） | M2 | 已实现 |
| STATE-046 | 跨窗口存储事件 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:47-54 | storage 事件监听 `theme_mode` 同步其他窗口的主题切换（唯一跨窗实时同步点） | `apps/desktop-gpui/src/theme.rs`（broadcast channel） | M2 | 降级(DIFF-BEH-01) |

## 8. UI 原语（apps/desktop-tauri/src/components/ui/，35 个 .tsx 组件 + 2 个 DOM 层 helper）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| UI-001 | accordion | apps/desktop-tauri/src/components/ui/accordion.tsx:1-55 | Radix AccordionPrimitive 包装；导出 Accordion/AccordionItem/AccordionTrigger/AccordionContent（`:54`）；Trigger `flex flex-1 items-center justify-between gap-3 py-3 text-sm font-medium` + ChevronDown 旋转；使用 1 文件（AboutDialog） | component::accordion（Accordion/AccordionItem/AccordionTrigger/AccordionPanel） | M2 | 已实现 |
| UI-002 | alert | apps/desktop-tauri/src/components/ui/alert.tsx:5-54 | 自绘 + cva `alertVariants`：default/destructive/info/success/warning 五态（grid-cols-[auto_1fr]）；使用 2 文件（ErrorBoundary、工具） | component::alert（Info/Success/Warning/Error 四型） | M2 | 降级(DIFF-UI-06) |
| UI-003 | alert-dialog | apps/desktop-tauri/src/components/ui/alert-dialog.tsx:1-180 | Radix AlertDialog 全套 8 导出；**src 内 0 使用者**（历史清空未用它，见 DIA-069） | 无对应模块，砍掉；确认语义用 component::dialog + 自研 confirm | M2 | 砍掉(DIFF-ARCH-05) |
| UI-004 | badge | apps/desktop-tauri/src/components/ui/badge.tsx:10-17 | cva `badgeVariants`：default/secondary/destructive/outline；`rounded-full border px-2.5 py-0.5 text-xs font-semibold` | component::badge / component::tag | M2 | 已实现 |
| UI-005 | breadcrumb | apps/desktop-tauri/src/components/ui/breadcrumb.tsx:1-116 | 自绘 7 导出（Root/List/Item/Link/Page/Separator/Ellipsis）；使用 1 文件 | component::breadcrumb | M2 | 砍掉(DIFF-BEH-01) |
| UI-006 | button 基座 | apps/desktop-tauri/src/components/ui/button.tsx:7-33 | `buttonVariants` base：`inline-flex items-center justify-center gap-2 rounded-md text-sm font-medium ring-ring`，`[&_svg]:size-4`；导出 Button/buttonVariants | component::button（Button + ButtonVariants） | M1 | 已实现 |
| UI-007 | button 变体 | apps/desktop-tauri/src/components/ui/button.tsx:12-19 | default / destructive / outline / secondary / ghost / link 六种 | component::button::ButtonVariant | M1 | 已实现 |
| UI-008 | button 尺寸 | apps/desktop-tauri/src/components/ui/button.tsx:20-26 | default h-9 px-4；sm h-8 px-3 text-xs；lg h-10 px-8；icon h-9 w-9（工具条用 sm） | component::button::ButtonSize | M1 | 已实现 |
| UI-009 | button-group | apps/desktop-tauri/src/components/ui/button-group.tsx:28-53 | `flex w-fit items-stretch` + 子按钮圆角清除/首末补回/`-ml-px` 叠边；orientation horizontal/vertical | component::button（ButtonGroup） | M2 | 砍掉(DIFF-ARCH-05) |
| UI-010 | card | apps/desktop-tauri/src/components/ui/card.tsx:9-55 | `rounded-lg border bg-card-layer text-card-foreground`；6 导出（Header/Title/Description/Content/Footer） | component::group_box 或自研 `apps/desktop-gpui/src/ui/card.rs` | M2 | 已实现 |
| UI-011 | checkbox | apps/desktop-tauri/src/components/ui/checkbox.tsx:22-40 | **自研非 Radix**：input sr-only + 16px 方框，peer-checked 填主色 + Check strokeWidth 3 | component::checkbox（原生 Checkbox） | M2 | 已实现 |
| UI-012 | code-editor | apps/desktop-tauri/src/components/ui/code-editor.tsx:91-… | Monaco 封装（标题栏/动作插槽/主题联动 DARK_PALETTES）；使用 56 文件（全仓最多，另有 2 文件只引 quick-picks），复杂工具核心 | component::input::Editor + `apps/desktop-gpui/src/editor/monaco_bridge.rs` | M6 | 降级(DIFF-BEH-01) |
| UI-013 | code-editor-quick-picks | apps/desktop-tauri/src/components/ui/code-editor-quick-picks.tsx:47-651 | 编辑器内快速选择弹层（F1/Ctrl+P 类），1 文件使用 | `apps/desktop-gpui/src/editor/quick_picks.rs` | M6 | 砍掉(DIFF-BEH-01) |
| UI-014 | command | apps/desktop-tauri/src/components/ui/command.tsx:1-465 | cmdk Command + QuickPick 体系 13 导出；5 文件使用（命令面板/搜索/QuickPickDialog 家族） | component::command + `apps/desktop-gpui/src/ui/quick_pick.rs` | M2 | 已实现 |
| UI-015 | context-menu | apps/desktop-tauri/src/components/ui/context-menu.tsx:28-… | Radix ContextMenu 全套；Item `rounded-sm px-2 py-1.5 text-sm focus:bg-accent`；7 文件使用 | component::menu::PopupMenu + 自研 `apps/desktop-gpui/src/ui/context_menu.rs` | M2 | 已实现 |
| UI-016 | dialog | apps/desktop-tauri/src/components/ui/dialog.tsx:24-109 | Radix Dialog：Overlay `bg-black/80`、Content zoom/slide 动画、hideCloseButton、sr-only Close；8 文件使用 | component::dialog（Dialog/DialogHeader/DialogFooter） | M2 | 已实现 |
| UI-017 | dropdown-menu | apps/desktop-tauri/src/components/ui/dropdown-menu.tsx:1-185 | Radix DropdownMenu 全套；4 文件使用 | component::menu::DropdownMenu | M2 | 已实现 |
| UI-018 | font-picker | apps/desktop-tauri/src/components/ui/font-picker.tsx:36-102 | 自研搜索式字体下拉；INITIAL_VISIBLE_OPTIONS=50、LOAD_STEP=50 增量渲染；1 文件使用（设置页） | component::combobox + `apps/desktop-gpui/src/ui/font_picker.rs` | M2 | 已实现 |
| UI-019 | input | apps/desktop-tauri/src/components/ui/input.tsx:10-13 | `h-9 w-full rounded-md border border-foreground/15 bg-muted/40 px-3`；使用 28 文件 | component::input::TextInput（h-8 基准 + 自研尺寸覆盖） | M1 | 已实现 |
| UI-020 | label | apps/desktop-tauri/src/components/ui/label.tsx:1-19 | Radix LabelPrimitive + labelVariants；6 文件使用 | component::label::Label | M1 | 已实现 |
| UI-021 | line-editor | apps/desktop-tauri/src/components/ui/line-editor.tsx:20-62 | 自研行号编辑器（textarea + gutter）；**0 文件引用** | 无对应模块；降级为 `apps/desktop-gpui/src/editor/line_editor.rs`（待确认后砍） | M6 | 砍掉(DIFF-ARCH-05) |
| UI-022 | menubar | apps/desktop-tauri/src/components/ui/menubar.tsx:1-279 | Radix Menubar 全套（应用菜单栏）；1 文件使用 | component::menu::MenuBar 或 component::native_menu | M1 | 降级(DIFF-BEH-01) |
| UI-023 | monaco-context-menu | apps/desktop-tauri/src/components/ui/monaco-context-menu.tsx:90-194 | Monaco 右键菜单桥接（MENU_DEFS/FOLDING_MENU_DEFS）；4 文件使用 | `apps/desktop-gpui/src/editor/context_menu.rs`（GPUI 侧重挂） | M6 | 砍掉(DIFF-BEH-01) |
| UI-024 | popover | apps/desktop-tauri/src/components/ui/popover.tsx:20 | Radix Popover；Content `w-72 rounded-md border bg-popover-layer p-4 shadow-md`；6 文件使用 | component::popover | M2 | 砍掉(DIFF-ARCH-05) |
| UI-025 | progress | apps/desktop-tauri/src/components/ui/progress.tsx:12-16 | Radix Progress；`h-4 rounded-full bg-secondary` + Indicator `bg-primary`；4 文件使用 | component::progress | M2 | 砍掉(DIFF-BEH-01) |
| UI-026 | resizable | apps/desktop-tauri/src/components/ui/resizable.tsx:42-94 | react-resizable-panels v4；Group `gap-0.5`，Handle 2px 热区 + 4px 高亮线；46 文件使用（工具左右分栏契约） | component::resizable（h_resizable/v_resizable） | M3 | 已实现 |
| UI-027 | scroll-area | apps/desktop-tauri/src/components/ui/scroll-area.tsx:82-130 | Radix ScrollArea + viewportRef 透传；thumb 用 `--scrollbar-slider-*`；26 文件使用 | component::scroll + `apps/desktop-gpui/src/ui/scroll_host.rs` | M2 | 已实现 |
| UI-028 | select | apps/desktop-tauri/src/components/ui/select.tsx:22-71 | Radix Select；Trigger `h-9 border border-foreground/15 bg-muted/40`；popper Content `max-h-[--radix-select-content-available-height]`；29 文件使用 | component::select / component::combobox | M1 | 已实现 |
| UI-029 | separator | apps/desktop-tauri/src/components/ui/separator.tsx:14-17 | Radix Separator；`bg-border` 横 1px / 竖 1px；2 文件使用 | component::separator | M1 | 已实现 |
| UI-030 | sonner | apps/desktop-tauri/src/components/ui/sonner.tsx:10-84 | sonner Toaster 定制（主题联动/类型色条/图标）；宿主 main.tsx 挂载 | component::notification::NotificationList + `apps/desktop-gpui/src/toast.rs` | M2 | 降级(DIFF-UI-06) |
| UI-031 | switch | apps/desktop-tauri/src/components/ui/switch.tsx:12-20 | Radix Switch；`h-6 w-11 rounded-full`，checked bg-primary / unchecked bg-input，Thumb translate-x-5；21 文件使用 | component::switch | M1 | 已实现 |
| UI-032 | table | apps/desktop-tauri/src/components/ui/table.tsx:1-94 | 自绘语义 table（8 导出），row `hover:bg-muted/50 border-b`；1 文件使用 | component::table（GPUI 0.11 有 table） | M2 | 已实现 |
| UI-033 | tabs | apps/desktop-tauri/src/components/ui/tabs.tsx:17-47 | Radix Tabs；List `h-10 bg-muted p-1`，Trigger active `bg-background shadow-sm`，Content `mt-2`；14 文件使用 | component::tab（TabBar/Tab/TabPanel） | M1 | 已实现 |
| UI-034 | textarea | apps/desktop-tauri/src/components/ui/textarea.tsx:10 | `min-h-[80px] rounded-md border border-foreground/15 bg-muted/40`；1 文件使用 | component::input::TextArea | M2 | 已实现 |
| UI-035 | theme-mode-toggle | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:23-56 | 自绘三态切换（light→dark→system 循环）；variant sidebar/ghost/default；storage 事件跨窗同步 | `apps/desktop-gpui/src/shell/titlebar.rs` 内嵌 Toggle（自研） | M1 | 砍掉(DIFF-BEH-01) |
| UI-036 | tooltip | apps/desktop-tauri/src/components/ui/tooltip.tsx:26-30 | Radix Tooltip；Content `rounded-md border bg-popover px-3 py-1.5 text-xs` + 内联 `--shadow-card-hover`（Tailwind v4 shadow 透明坑）；2 文件使用 | component::tooltip | M2 | 已实现 |
| UI-037 | window-controls | apps/desktop-tauri/src/components/ui/window-controls.tsx:23-132 | 自绘 Win/Linux 三按钮（46×32 命中区，SVG 16×16 stroke 1.25，圆角 1.625）；macOS 返回 null；2 文件使用 | `component::title_bar::WindowControlArea` + `apps/desktop-gpui/src/shell/titlebar.rs` | M1 | 已实现 |
| UI-038 | global-title-tooltip | apps/desktop-tauri/src/components/ui/global-title-tooltip.ts:1-110 | document 捕获阶段接管原生 `[title]`：mouseover 摘 title 建浮层、mouseout 还原、MutationObserver 兜底，跳过 `.find-widget` | `apps/desktop-gpui/src/ui/title_tooltip.rs`（native title 替代，无 DOM） | M2 | 砍掉(DIFF-ARCH-05) |
| UI-039 | hint-tooltip-layer | apps/desktop-tauri/src/components/ui/hint-tooltip-layer.ts:11-104 | 统一浮层样式：`fixed rounded-md border bg-popover px-3 py-1.5 text-xs`，HINT_GAP=6、z-index 2147483000 | `apps/desktop-gpui/src/ui/tooltip_layer.rs`（GPUI 无 z-index，改用层栈） | M2 | 砍掉(DIFF-ARCH-05) |
| UI-040 | 圆角令牌映射 | apps/desktop-tauri/src/styles/globals.css:15 | `--radius: 0.5rem` 派生 rounded-sm/md/lg/xl；原语统一 rounded-md（工具条内 h-7 控件同） | component::theme::Theme.radius + `apps/desktop-gpui/src/theme.rs` | M0 | 已实现 |
| UI-041 | cva 变体体系 | apps/desktop-tauri/src/components/ui/button.tsx:7-33 | 全部变体走 class-variance-authority，`cn()` 合并；GPUI 侧改为 Rust enum + 样式常量 | `apps/desktop-gpui/src/ui/`（enum variant + StyleRefinement） | M1 | 砍掉(DIFF-ARCH-05) |
| UI-042 | Radix 包装清单 | apps/desktop-tauri/src/components/ui/accordion.tsx:9-54、apps/desktop-tauri/src/components/ui/button.tsx:7-33 | Radix 依赖：accordion/alert-dialog/context-menu/dialog/dropdown-menu/label/menubar/popover/progress/scroll-area/select/separator/switch/tabs/tooltip；自研：alert/badge/breadcrumb/button/card/checkbox/command/cmdk/font-picker/input/line-editor/sonner/table/textarea/window-controls | GPUI Kit 0.11 覆盖大部分；缺口（quick_pick/font_picker/line_editor/title_tooltip）自研补 | M2 | 砍掉(DIFF-ARCH-05) |
| UI-043 | 使用密度 | apps/desktop-tauri/src/components/ui/code-editor.tsx:472、apps/desktop-tauri/src/components/ui/resizable.tsx:30-57 | 高频：code-editor 56、resizable 46、button 31、select 29、input 28、scroll-area 26、switch 21、tabs 14；中频：dialog 8、context-menu 7、label/popover 6；低频：accordion/table/textarea/breadcrumb/checkbox/menubar/font-picker 各 1 | 移植排序按使用密度：button/input/select/switch/tabs/scroll 先于原语长尾 | M2 | 砍掉(DIFF-ARCH-05) |
| UI-044 | 零使用原语 | apps/desktop-tauri/src/components/ui/alert-dialog.tsx:1-180、apps/desktop-tauri/src/components/ui/line-editor.tsx:20-62 | alert-dialog 与 line-editor 在 src 内 0 引用（theme-mode-toggle/sonner 由壳层直挂，也不被业务引用） | 砍掉 alert-dialog；line-editor 待 M6 复核 | M2 | 砍掉(DIFF-ARCH-05) |
| UI-045 | 焦点环约定 | apps/desktop-tauri/src/components/ui/button.tsx:7-33 | `focus-visible:ring-1 ring-ring`（Input 为 ring-2）；所有可聚焦原语同源 | component::theme::Theme.ring + 自研 focus 样式 | M1 | 已实现 |
| UI-046 | 表单控件禁令 | AGENTS.md:162 | 下拉必须 Select、开关必须 Switch、禁止原生 select/checkbox；GPUI 侧同样以原语为准 | `apps/desktop-gpui/src/ui/form_controls.rs`（禁止裸输入控件） | M1 | 已实现 |
| UI-047 | 图标规范 | apps/desktop-tauri/src/components/ui/button.tsx:7-33 | lucide-react，原语内 `size-4`、按钮内 `[&_svg]:size-4`、工具条图标 size-3.5 | `apps/desktop-gpui/src/ui/icon.rs`（svg path 表 + size 常量） | M1 | 已实现 |
| UI-048 | 浮层层级 | apps/desktop-tauri/src/components/ui/dialog.tsx:24 | 所有 Dialog/Popover/Select/Tooltip 统一 `z-50`；GPUI 无 z-index，用绘制顺序/层栈 | `apps/desktop-gpui/src/ui/layers.rs`（LayerStack） | M2 | 已实现 |
| UI-049 | Select 尺寸基准 | apps/desktop-tauri/src/components/ui/select.tsx:22 | 默认 h-9；工具配置栏覆盖 `h-7 text-xs`（AGENTS 基准）；GPUI 需提供 size 参数 | component::select 尺寸参数 + `apps/desktop-gpui/src/ui/control_size.rs` | M1 | 已实现 |
| UI-050 | Tabs 分段基准 | apps/desktop-tauri/src/components/ui/tabs.tsx:17-32 | 方向/模式二选一用 TabsList `h-7 w-fit` + Trigger `px-2 text-xs`（AGENTS 基准） | component::tab 尺寸参数（h-7 覆盖） | M1 | 已实现 |
| UI-051 | 空态容器约束 | apps/desktop-tauri/src/tools/Base64Codec.tsx:217-229 | 空态必须双向居中且不得嵌 Radix ScrollArea（viewport table 包裹打断高度链）；GPUI 侧无此坑但需保留视觉契约 | `apps/desktop-gpui/src/ui/empty_state.rs`（flex 居中 helper） | M2 | 已实现 |
| UI-052 | scroll-area 变量 | apps/desktop-tauri/src/components/ui/scroll-area.tsx:90 | Thumb 用 `--scrollbar-slider-bg/-hover-bg`（globals.css 定义），随主题切换 | `apps/desktop-gpui/src/theme.rs` 滚动条样式 | M2 | 已实现 |
| UI-053 | JSX 返回类型约定 | apps/desktop-tauri/src/components/ui/checkbox.tsx:16、apps/desktop-tauri/src/components/ui/button-group.tsx:65 | 组件返回 `JSX.Element`；GPUI 侧为 `impl IntoElement` | `apps/desktop-gpui/src/ui/mod.rs`（统一导出） | M1 | 砍掉(DIFF-ARCH-05) |
| UI-054 | cn 合并 | apps/desktop-tauri/src/lib/utils.ts:8-10 | `cn()` = clsx + tailwind-merge；GPUI 侧改用 `StyleRefinement` 累加 | `apps/desktop-gpui/src/ui/style.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| UI-055 | 代码编辑器主题 | apps/desktop-tauri/src/components/ui/sonner.tsx:10、apps/desktop-tauri/src/components/ui/monaco-theme.ts:24、apps/desktop-tauri/src/components/ui/code-editor.tsx:46 | DARK_PALETTES 常量两处重复（sonner 与 code-editor），主题判定从 `<html data-palette>` 读 | `apps/desktop-gpui/src/theme.rs` 单点导出 `is_dark_palette()` | M1 | 已实现 |
| UI-056 | toast-alert 桥 | apps/desktop-tauri/src/lib/toast-alert.ts:26-60 | showAlert 是壳层与工具共用的提示入口（非原语但同层） | `apps/desktop-gpui/src/toast.rs` | M2 | 降级(DIFF-BEH-01) |

## 9. 主题与设计令牌（globals.css + color-theme + design-tokens + theme + fonts）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| THEME-001 | 默认根令牌集 | apps/desktop-tauri/src/styles/globals.css:7-100 | `:root` 为未挂 data-palette 时的亮色兜底；全部语义 token 以 OKLCH 字面量声明 | `apps/desktop-gpui/src/theme/tokens.rs`（构建期从 CSS 提取生成 Rust 常量） | M0 | 已实现 |
| THEME-002 | 调色板套数 | apps/desktop-tauri/src/styles/globals.css:105,174,242,310,378,449 | 6 个 `[data-palette=...]` 属性块 + `:root` 默认 = 7 套可见主题；custom 走 inline 变量覆写 | `apps/desktop-gpui/src/theme/palettes.rs`（6 个 Palette struct + 派生 custom） | M0 | 已实现 |
| THEME-003 | obsidian（黑曜石） | apps/desktop-tauri/src/styles/globals.css:105-169 | 深色：background oklch(0.16 0.01 264)、primary oklch(0.62 0.19 250)、border oklch(1 0 0/10%)、mica-tint 同底色 60%、layer-base 72%/content 95% | `apps/desktop-gpui/src/theme/palettes.rs::OBSIDIAN` | M1 | 已实现 |
| THEME-004 | deep-sea（深海） | apps/desktop-tauri/src/styles/globals.css:174-236 | 深蓝冷色系，与 obsidian 同 token 槽位 | `apps/desktop-gpui/src/theme/palettes.rs::DEEP_SEA` | M1 | 已实现 |
| THEME-005 | twilight（暮光） | apps/desktop-tauri/src/styles/globals.css:242-304 | 紫调深色系 | `apps/desktop-gpui/src/theme/palettes.rs::TWILIGHT` | M1 | 已实现 |
| THEME-006 | emerald-night（翡翠夜） | apps/desktop-tauri/src/styles/globals.css:310-372 | 绿调深色系 | `apps/desktop-gpui/src/theme/palettes.rs::EMERALD_NIGHT` | M1 | 已实现 |
| THEME-007 | daylight（日光） | apps/desktop-tauri/src/styles/globals.css:378-443 | 亮色主题（与 :root 近似但独立成块） | `apps/desktop-gpui/src/theme/palettes.rs::DAYLIGHT` | M1 | 已实现 |
| THEME-008 | custom（自定义） | apps/desktop-tauri/src/styles/globals.css:449-513 | 自定义强调色块；实际强调色由 color-theme.ts 以 inline 变量覆盖（8 个变量） | `apps/desktop-gpui/src/theme/palettes.rs` derive_custom | M2 | 已实现 |
| THEME-009 | 背景家族 | apps/desktop-tauri/src/styles/globals.css:22-27 | `--background/--foreground/--card/--card-foreground/--popover/--popover-foreground` | component::theme::Theme（background/card/popover 字段） | M0 | 已实现 |
| THEME-010 | 语义前景家族 | apps/desktop-tauri/src/styles/globals.css:28-37 | `--primary/--primary-foreground/--secondary/--secondary-foreground/--muted/--muted-foreground/--accent/--accent-foreground/--destructive/--destructive-foreground` | component::theme::Theme（primary/secondary/muted/accent/danger） | M0 | 已实现 |
| THEME-011 | 边框/输入/环 | apps/desktop-tauri/src/styles/globals.css:38-40 | `--border`、`--input`、`--ring`；input 与 border 在暗色主题下改为半透明白 | component::theme::Theme（border/input/ring） | M0 | 已实现 |
| THEME-012 | 图表色 | apps/desktop-tauri/src/styles/globals.css:41-45 | `--chart-1` 至 `--chart-5` 五色 | `apps/desktop-gpui/src/theme/tokens.rs`（chart[5]） | M0 | 已实现 |
| THEME-013 | 侧栏家族 | apps/desktop-tauri/src/styles/globals.css:46-53 | `--sidebar/-foreground/-primary/-primary-foreground/-accent/-accent-foreground/-border/-ring` 八项 | component::sidebar 主题色 + `apps/desktop-gpui/src/theme/tokens.rs` | M0 | 已实现 |
| THEME-014 | 品牌 hero | apps/desktop-tauri/src/styles/globals.css:55-58 | `--hero-from/--hero-via/--hero-to/--hero-foreground` 渐变（欢迎页用） | `apps/desktop-gpui/src/shell/welcome.rs` 渐变背景 | M1 | 降级(DIFF-UI-06) |
| THEME-015 | 状态色 | apps/desktop-tauri/src/styles/globals.css:19-21 | `--success oklch(0.5 0.12 155)`、`--warning oklch(0.55 0.14 75)`、`--info oklch(0.5 0.12 240)` | component::theme 语义色扩展 | M0 | 已实现 |
| THEME-016 | 阴影 | apps/desktop-tauri/src/styles/globals.css:60-61 | `--shadow-card`、`--shadow-card-hover` 两层 rgba 叠加 | `apps/desktop-gpui/src/theme/shadows.rs`（box_shadow） | M0 | 降级(DIFF-UI-06) |
| THEME-017 | Mica/层透明度 | apps/desktop-tauri/src/styles/globals.css:84-97 | `--mica-tint`、`--layer-base`(72–95%)、`--layer-content`；派生出 `--bg-sidebar-layer/--bg-background-layer/--bg-card-layer/--bg-popover-layer/--bg-titlebar` | `apps/desktop-gpui/src/theme/layers.rs`（窗口背景混合 + 层色） | M0 | 降级(DIFF-UI-06) |
| THEME-018 | diff 色 | apps/desktop-tauri/src/styles/globals.css:66-69 | `--diff-add-line/--diff-add-emph/--diff-remove-line/--diff-remove-emph` | `apps/desktop-gpui/src/editor/diff.rs` + component::diff | M6 | 已实现 |
| THEME-019 | 编辑器 gutter/Monaco | apps/desktop-tauri/src/styles/globals.css:71-78 | `--editor-gutter-fg/bg`、`--editor-selection-bg`、`--editor-inactive-selection-bg`、`--editor-line-highlight-bg`、`--editor-bracket-match-bg/-border` | `apps/desktop-gpui/src/editor/theme.rs`（Monaco shim 颜色表） | M6 | 降级(DIFF-UI-06) |
| THEME-020 | 滚动条变量 | apps/desktop-tauri/src/styles/globals.css:79-81 | `--scrollbar-slider-bg/-hover-bg/-active-bg` | `apps/desktop-gpui/src/theme/tokens.rs` + component::scroll | M0 | 已实现 |
| THEME-021 | 圆角令牌 | apps/desktop-tauri/src/styles/globals.css:15 | `--radius: 0.5rem`（rounded-sm/md/lg/xl 由它派生；原语统一 rounded-md） | component::theme::Theme.radius | M0 | 已实现 |
| THEME-022 | Tailwind 映射 | apps/desktop-tauri/src/styles/globals.css:535-632 | `@theme inline` 把 token 映射为 utility：color-* 约 40 项 + hero/diff/editor/layer 扩展（`:569-632`） | `apps/desktop-gpui/src/theme/tokens.rs`（同名常量，构建期生成） | M0 | 已实现 |
| THEME-023 | PaletteMode 与 31 字段 | apps/desktop-tauri/src/lib/design-tokens.ts:20-69 | ColorPalette 接口 31 字段（id/displayNameKey/displayName/mode/accent/background…sidebarRing），TS 端主题单一结构 | `apps/desktop-gpui/src/theme/palettes.rs`（Palette struct，字段一一对应） | M0 | 已实现 |
| THEME-024 | 预设清单 | apps/desktop-tauri/src/lib/design-tokens.ts:266-275 | PRESET_PALETTES 5 套 + DEFAULT_PALETTE_ID='daylight'（默认亮色） | `apps/desktop-gpui/src/theme/palettes.rs::DEFAULT` | M0 | 已实现 |
| THEME-025 | 自定义派生 | apps/desktop-tauri/src/lib/design-tokens.ts:340-378 | deriveCustomPalette(accent)：深色基底固定，primary/ring/sidebarPrimary=accent，accentBg `color-mix(...15%...)` | `apps/desktop-gpui/src/theme/palettes.rs::derive_custom` | M2 | 降级(DIFF-BEH-01) |
| THEME-026 | 对比度选前景 | apps/desktop-tauri/src/lib/design-tokens.ts:297-320 | 线性化 + 亮度阈值 0.961；对比度≥3 用白字否则黑字 | `apps/desktop-gpui/src/theme/contrast.rs`（相对亮度 → 前景色） | M0 | 降级(DIFF-BEH-01) |
| THEME-027 | 调色板解析 | apps/desktop-tauri/src/lib/design-tokens.ts:387-392 | getPaletteById(id, customAccent)：custom→派生；预设→匹配；否则 daylight | `apps/desktop-gpui/src/theme/resolve.rs` | M1 | 已实现 |
| THEME-028 | PaletteId 7 值 | apps/desktop-tauri/src/lib/color-theme.ts:23-24 | 'obsidian'\|'deep-sea'\|'twilight'\|'emerald-night'\|'daylight'\|'custom'\|'system' | `apps/desktop-gpui/src/theme/palettes.rs`（含 system） | M1 | 已实现 |
| THEME-029 | 主题存储键 | apps/desktop-tauri/src/lib/color-theme.ts:26-33 | `color_palette`、`custom_palette_accent`、`theme_mode` 三键（localStorage） | `apps/desktop-gpui/src/state/persist.rs`（Rust 侧持久化同键语义） | M1 | 已实现 |
| THEME-030 | 亮暗切换机制 | apps/desktop-tauri/src/lib/color-theme.ts:93-124 | applyPalette：`html[data-palette]` + `html.dark` 类双写；GPUI 无 CSS，需直接换 Theme 并重绘 | `apps/desktop-gpui/src/theme/apply.rs`（直接替换 gpui Theme） | M1 | 已实现 |
| THEME-031 | 自定义色注入 | apps/desktop-tauri/src/lib/color-theme.ts:93-124 | custom 模式写 8 个 inline 变量（primary/ring/sidebar-primary/sidebar-ring/accent/sidebar-accent/两前景），切回预设时 remove | `apps/desktop-gpui/src/theme/apply.rs`（派生 Palette 覆盖而非 inline） | M2 | 降级(DIFF-BEH-01) |
| THEME-032 | 系统跟随 | apps/desktop-tauri/src/lib/color-theme.ts:76-79,134-148 | matchMedia('(prefers-color-scheme: dark)') 决定 obsidian/daylight；system 模式注册 change 监听并返回清理函数 | component::theme::ThemeMode::System（gpui ThemeMode） | M1 | 已实现 |
| THEME-033 | 启动初始化 | apps/desktop-tauri/src/lib/color-theme.ts:134-148 | initColorThemeOnStartup：读 mode→映射 palette→apply；main.tsx 调用 | `apps/desktop-gpui/src/app.rs`（boot 时 apply） | M1 | 已实现 |
| THEME-034 | 设置入口 | apps/desktop-tauri/src/lib/color-theme.ts:158-174 | setPalette（写 localStorage + apply）、setThemeMode（写 theme_mode + 映射 palette） | `apps/desktop-gpui/src/shell/settings/theme.rs` | M1 | 已实现 |
| THEME-035 | 旧主题键迁移 | apps/desktop-tauri/src/lib/theme.ts:24-49 | 旧 `theme`(light/dark/system) 一次性迁移到 color_palette 后删除旧键，再 initColorThemeOnStartup | `apps/desktop-gpui/src/state/persist.rs`（首次数据导入，M1 任务） | M1 | 降级(DIFF-BEH-01) |
| THEME-036 | UI 字体族注入 | apps/desktop-tauri/src/lib/theme.ts:57-82 | `font_family` → `--app-font-family` + root.style.fontFamily（含 system-ui 回退链）；null 时 removeItem | `apps/desktop-gpui/src/theme/fonts.rs`（GPUI Global 字体族） | M1 | 已实现 |
| THEME-037 | 等宽字体注入 | apps/desktop-tauri/src/lib/theme.ts:86-106 | `mono_font_family` → `--app-mono-font-family`，DEFAULT_MONO_FONT_FAMILY 兜底（JetBrains Mono 起） | `apps/desktop-gpui/src/theme/fonts.rs` | M1 | 已实现 |
| THEME-038 | 字号档位 | apps/desktop-tauri/src/lib/theme.ts:118-150 | FONT_SIZE_LEVELS 5 档 scale 0.875/1/1.125/1.25/1.375；root.style.fontSize=16*scale；`qraft:font-size-changed` 事件广播 | `apps/desktop-gpui/src/theme/fonts.rs`（rem 语义改 px 常量 + 事件） | M1 | 已实现 |
| THEME-039 | 编辑器字号换算 | apps/desktop-tauri/src/lib/theme.ts:159-165 | getEditorFontSize 以 13px 为基准等比、行高 20/13 | `apps/desktop-gpui/src/editor/theme.rs` | M6 | 降级(DIFF-BEH-01) |
| THEME-040 | 字重档位 | apps/desktop-tauri/src/lib/theme.ts:170-193 | FONT_WEIGHT_LEVELS 300/400/500/600/700 → `--app-font-weight` + root.style.fontWeight | `apps/desktop-gpui/src/theme/fonts.rs` | M1 | 降级(DIFF-BEH-01) |
| THEME-041 | 字体存储键 | apps/desktop-tauri/src/lib/theme.ts:57,86,126,170 | `font_family`、`mono_font_family`、`font_size_level`、`font_weight_level` 四键 | `apps/desktop-gpui/src/state/persist.rs` | M1 | 已实现 |
| THEME-042 | 系统字体枚举 | apps/desktop-tauri/src/lib/fonts.ts:12-35 | FontInfo{family,displayName}；listSystemFonts 直接 `invoke('list_system_fonts')`（裸 invoke，非 ipc 封装） | `apps/desktop-gpui/src/ipc/fonts.rs` + M8 系统字体枚举 | M8 | 已实现 |
| THEME-043 | 字体常量与匹配 | apps/desktop-tauri/src/lib/fontFamilies.ts:18-51 | DEFAULT_UI_FONT_FAMILY/DEFAULT_MONO_FONT_FAMILY、MAX_FONT_FAMILY_LENGTH=512、MONO_FONT_PRIORITY_HINTS 18 关键字 | `apps/desktop-gpui/src/theme/font_families.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| THEME-044 | 字体清洗 | apps/desktop-tauri/src/lib/fontFamilies.ts:78 | sanitizeFontFamilyInput：折叠空白 + 截断，防注入非法 CSS | `apps/desktop-gpui/src/theme/font_families.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| THEME-045 | 主题模式切换器 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:23-56 | light→dark→system 循环；variant sidebar/ghost/default；storage 事件跨窗同步 | `apps/desktop-gpui/src/shell/titlebar.rs`（自绘三态切换） | M1 | 砍掉(DIFF-BEH-01) |
| THEME-046 | 深色判定 | apps/desktop-tauri/src/components/ui/sonner.tsx:10 | DARK_PALETTES 集合在 sonner 与 code-editor 各写一份（重复常量，登记为不符事实） | `apps/desktop-gpui/src/theme.rs` 单点 `is_dark_palette()` | M1 | 已实现 |

## 10. i18n（apps/desktop-tauri/src/i18n/ + 90 个工具片段 + en-locale-sweep）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| I18N-001 | 目录结构 | apps/desktop-tauri/src/i18n/index.ts:1-111 | index.ts（实例+初始化）+ locales/zh-CN.json、en-US.json + locales/tools/*.json（45 工具 × 2 语言 = 90 文件） | `apps/desktop-gpui/src/i18n/mod.rs`（JSON→Rust 常量表，M0 生成） | M0 | 已实现 |
| I18N-002 | 主 locale 静态导入 | apps/desktop-tauri/src/i18n/index.ts:12-13 | zh-CN / en-US 两个 JSON 静态 import（编译期打包） | `qraft-gpui/build.rs` + `include!` 生成 | M0 | 已实现 |
| I18N-003 | 工具片段聚合 | apps/desktop-tauri/src/i18n/index.ts:18-20 | `import.meta.glob('./locales/tools/*.json',{eager:true})` 构建期聚合（Vite 内置，无独立脚本） | `qraft-gpui/build.rs` 遍历目录生成 include | M0 | 已实现 |
| I18N-004 | 扁平键展开 | apps/desktop-tauri/src/i18n/index.ts:23-40 | expandFlatKeys：`"a.b.c"` → 嵌套对象（片段为扁平全前缀 key） | `apps/desktop-gpui/src/i18n/flatten.rs` | M0 | 已实现 |
| I18N-005 | 深合并 | apps/desktop-tauri/src/i18n/index.ts:43-57 | deepMerge 两语言资源（片段合并进主 locale 同命名空间） | `apps/desktop-gpui/src/i18n/merge.rs` | M0 | 已实现 |
| I18N-006 | 片段冲突规则 | apps/desktop-tauri/src/i18n/index.ts:60-68 | mergeToolFragments 按 .zh/.en 后缀分拣；模块加载即合并，键冲突以片段为准 | `apps/desktop-gpui/src/i18n/merge.rs` | M0 | 已实现 |
| I18N-007 | 初始化配置 | apps/desktop-tauri/src/i18n/index.ts:80-90 | init：lng/fallbackLng/defaultNS=translation/resources 两语言/interpolation.escapeValue=false | `apps/desktop-gpui/src/i18n/mod.rs`（Global 语言 + 表查找） | M0 | 已实现 |
| I18N-008 | 缺失键回退 | apps/desktop-tauri/src/i18n/index.ts:80-90 | parseMissingKeyHandler(key→key)：缺失时返回键名本身；en 缺失自动回退 zh-CN（fallbackLng） | `apps/desktop-gpui/src/i18n/lookup.rs`（返回 key 字面量） | M0 | 降级(DIFF-I18N-02) |
| I18N-009 | 非组件取词 | apps/desktop-tauri/src/i18n/index.ts:93-95 | 导出 `t()` 供非组件代码（store/lib）取词，避免 hook | `apps/desktop-gpui/src/i18n/mod.rs::t` | M0 | 已实现 |
| I18N-010 | 语言切换 | apps/desktop-tauri/src/i18n/index.ts:103-106 | changeLocale(locale)：只改实例语言，**不持久化**（持久化由 configStore 写 general.language） | `apps/desktop-gpui/src/state/config.rs` + `apps/desktop-gpui/src/i18n/mod.rs` | M1 | 已实现 |
| I18N-011 | 实例/当前语言 | apps/desktop-tauri/src/i18n/index.ts:98-111 | getLocale() / getI18nInstance() 两个只读出口 | `apps/desktop-gpui/src/i18n/mod.rs` | M0 | 已实现 |
| I18N-012 | 主 locale 规模 | apps/desktop-tauri/src/i18n/locales/zh-CN.json:2-483、apps/desktop-tauri/src/i18n/locales/en-US.json:2-483 | 各 438 个叶子 key，键集合对齐；顶层命名空间 chrome(266)/catalog(8)/settings(138)/extensions(7)/tools(19) | `apps/desktop-gpui/src/i18n/table.rs`（编译期常量表，键数一致） | M0 | 已实现 |
| I18N-013 | 工具片段规模 | apps/desktop-tauri/src/i18n/locales/tools/json_formatter.zh.json:1、apps/desktop-tauri/src/i18n/locales/tools/json_formatter.en.json:1 | 90 文件（45 工具 × zh/en）；zh 合计 1672 key、en 合计 1677 key | `apps/desktop-gpui/src/i18n/tools.rs`（按工具分模块生成） | M3 | 已实现 |
| I18N-014 | 片段键差 | apps/desktop-tauri/src/i18n/locales/tools/json_formatter.en.json:1、apps/desktop-tauri/src/i18n/locales/tools/json_formatter.zh.json:1 | en 片段比 zh 多 5 个 key（存在 en 有 zh 无的键）；zh 为源语言，需在 M3 校正 | `apps/desktop-gpui/src/i18n/tools.rs` + 生成期校验 | M3 | 已实现 |
| I18N-015 | key 命名规则 | apps/desktop-tauri/src/i18n/locales/zh-CN.json:2-6 | 主 locale 用点分命名空间（chrome./settings./catalog./extensions.）；工具片段为扁平全前缀 `tools.<tool_id>.*` | `apps/desktop-gpui/src/i18n/table.rs`（编译期 key 常量，禁运行时拼串） | M0 | 已实现 |
| I18N-016 | 英文缺失强制扫描 | apps/desktop-tauri/src/en-locale-sweep.test.tsx:60-71 | 切 en-US 后渲染各壳层组件，断言 body.innerText 无裸中文（`/[\u4e00-\u9fff]+/g`），仅允许 '简体中文' | `apps/desktop-gpui/src/i18n/tests.rs`（GPUI 无 DOM，改断言文案表 + 快照） | M1 | 砍掉(DIFF-ARCH-05) |
| I18N-017 | 扫描覆盖范围 | apps/desktop-tauri/src/en-locale-sweep.test.tsx:1-141 | 7 用例：外壳、设置全部分区、工具设置+JSON 页、关于、搜索、命令面板、代表工具（JsonFormatter/RegexTester） | `apps/desktop-gpui/src/i18n/tests.rs` 对应壳层视图 | M1 | 砍掉(DIFF-ARCH-05) |
| I18N-018 | 中文例外白名单 | apps/desktop-tauri/src/en-locale-sweep.test.tsx:60-65 | 唯一允许 '简体中文'（语言名不译），其余任何中文均判失败 | `apps/desktop-gpui/src/i18n/tests.rs`（白名单常量） | M1 | 砍掉(DIFF-ARCH-05) |
| I18N-019 | 使用面 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:135（103 文件 useTranslation） | 组件层 `useTranslation()`；工具层同样；非组件用 t() | `apps/desktop-gpui/src/i18n/mod.rs`（GPUI Global，无 hook 概念） | M1 | 已实现 |
| I18N-020 | 工具目录文案 | apps/desktop-tauri/src/lib/tool-catalog.ts:65-84、apps/desktop-tauri/src/lib/tool-catalog.ts:727 | 工具名/描述用 LocalizedText{zh,en} + EN_TOOLS 覆盖表，**不走 i18next** | `apps/desktop-gpui/src/shell/catalog.rs`（同样双字段结构） | M1 | 已实现 |
| I18N-021 | 语言持久化 | apps/desktop-tauri/src/store/configStore.ts:91-107 | 启动 loadConfig 后按 config.general.language 调 changeLocale + applyMonacoNls | `apps/desktop-gpui/src/app.rs` boot 顺序 | M1 | 已实现 |
| I18N-022 | Monaco NLS | apps/desktop-tauri/src/lib/monaco-nls.ts:17-22 | 编辑器内建文案随语言切换（独立于 i18next 资源） | `apps/desktop-gpui/src/editor/nls.rs`（Monaco shim 文案表） | M6 | 砍掉(DIFF-BEH-01) |
| I18N-023 | i18n 单测 | apps/desktop-tauri/src/i18n/index.test.ts:5-23 | 默认 zh-CN、缺失键返回键名、切换随动、插值、工具片段 glob 聚合 | `apps/desktop-gpui/src/i18n/tests.rs` | M0 | 已实现 |
| I18N-024 | 构建期合并（无脚本） | apps/desktop-tauri/src/i18n/index.ts:18-68 | 合并完全由 Vite glob + 运行时 deepMerge 完成，仓库无生成脚本；GPUI 侧需新增 build.rs 生成步骤 | `qraft-gpui/build.rs`（新增，M0 任务） | M0 | 已实现 |

## 11. 壳层系统集成可见行为（更新/剪贴板/外链/文件对话框/窗口/单实例）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-001 | 检查更新 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:73-95 | invoke('app_check_update')；失败 toast `settings.check_failed_toast`（normalizeIpcError 取真消息） | `apps/desktop-gpui/src/shell/updater.rs` + component::notification | M8 | 降级(DIFF-SYS-09) |
| SYS-002 | 更新响应结构 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:23-34 | available/version/currentVersion/notes/date/packageType(8 种)/installMode(5 种)/installModeLabel；Rust camelCase | `apps/desktop-gpui/src/shell/updater.rs`（serde 同结构） | M8 | 砍掉(DIFF-SYS-09) |
| SYS-003 | 安装方式分流 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:78-84 | manualInstall = installMode!=null && !='in-place' && !='windows-nsis'（MSI/dmg/deb 需手动整包） | `apps/desktop-gpui/src/shell/updater.rs` | M8 | 砍掉(DIFF-SYS-09) |
| SYS-004 | 下载进度事件 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:60-71 | 监听 `update-download-progress`(number) / `update-download-finished`(→100) | `apps/desktop-gpui/src/shell/updater.rs`（channel 事件） | M8 | 砍掉(DIFF-SYS-09) |
| SYS-005 | 安装执行 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:97-121 | invoke('app_install_update',{installMode})；安装后自动重启（代码不再执行） | `apps/desktop-gpui/src/shell/updater.rs` | M8 | 砍掉(DIFF-SYS-09) |
| SYS-006 | 手动安装兜底 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:109-118 | 错误消息含 'MANUAL_INSTALL_REQUIRED' → 跳转 Release 页，否则 toast `install_failed_toast` | `apps/desktop-gpui/src/shell/updater.rs` | M8 | 砍掉(DIFF-SYS-09) |
| SYS-007 | 打开 Release 页 | apps/desktop-tauri/src/hooks/useUpdateCheck.ts:123-125 | invoke('app_open_release_page')，后端固定 GitHub Releases URL | component::link（系统浏览器打开）+ `apps/desktop-gpui/src/shell/sys.rs` | M8 | 已实现 |
| SYS-008 | 包类型枚举 | crates/qraft-tauri/src/shell/updater.rs:18-35 | PackageType：Msi/Nsis/Portable/Dmg/AppArchive/AppImage/Deb/Archive（kebab-case 序列化） | `apps/desktop-gpui/src/shell/updater.rs`（同枚举） | M8 | 砍掉(DIFF-ARCH-05) |
| SYS-009 | 安装模式枚举 | crates/qraft-tauri/src/shell/updater.rs:43-54 | InstallMode：windows-msi/windows-nsis/in-place/macos-dmg/linux-deb | `apps/desktop-gpui/src/shell/updater.rs` | M8 | 砍掉(DIFF-ARCH-05) |
| SYS-010 | 包→安装模式映射 | crates/qraft-tauri/src/shell/updater.rs:76-118 | resolve_package_type / platform_default_package_type（mac→Dmg、linux→AppImage）/ resolve_install_mode | `apps/desktop-gpui/src/shell/updater.rs`（复用 qraft-core 无 Tauri 逻辑） | M8 | 砍掉(DIFF-ARCH-05) |
| SYS-011 | 安装方式文案 | crates/qraft-tauri/src/shell/updater.rs:120-135 | install_mode_label：'安装版(MSI)' 等中文硬编码（**未 i18n**，登记） | `apps/desktop-gpui/src/shell/updater.rs` 改为 i18n key | M8 | 砍掉(DIFF-BEH-01) |
| SYS-012 | 剪贴板读取 | apps/desktop-tauri/src/hooks/useClipboard.ts:18-21 | safeInvoke('clipboard_read_text')；失败返回空串（不抛） | `apps/desktop-gpui/src/shell/sys.rs`（GPUI 无剪贴板 API，需 Rust 侧） | M2 | 已实现 |
| SYS-013 | 剪贴板写入 | apps/desktop-tauri/src/hooks/useClipboard.ts:23-26 | safeInvoke('clipboard_write_text',{text})；失败返回 false | `apps/desktop-gpui/src/shell/sys.rs` | M2 | 已实现 |
| SYS-014 | 可读能力探测 | apps/desktop-tauri/src/hooks/useClipboard.ts:14-16 | canRead 恒 true（MVP 未探测）；Rust 报 ERR_CLIPBOARD_UNAVAILABLE 时才降级 | `apps/desktop-gpui/src/shell/sys.rs`（返回 Result 由 UI 降级） | M8 | 已实现 |
| SYS-015 | 智能检测启发式 | apps/desktop-tauri/src/lib/clipboard-detect.ts:14-61 | 纯函数零网络：JWT/Base64/URL-encoded/JSON/URL/时间戳/哈希等；上限 65536 字符、最多 3 条建议 | `apps/desktop-gpui/src/shell/clipboard_detect.rs`（纯 Rust 移植） | M2 | 已实现 |
| SYS-016 | 检测开关与结果 | apps/desktop-tauri/src/lib/clipboard-detect.ts:5-12 | DetectionResult{toolId,reason(i18n key)}；由 App 层在开关打开时调用 | `apps/desktop-gpui/src/shell/clipboard_bar.rs` | M2 | 已实现 |
| SYS-017 | 外部链接 | apps/desktop-tauri/src/lib/open-external.ts:8-33 | 仅 http/https；Tauri 环境 invokeCommand('app_open_external')，浏览器降级 window.open(noopener,noreferrer) | component::link::open_url 或自研 `apps/desktop-gpui/src/shell/sys.rs` | M8 | 已实现 |
| SYS-018 | 后端 scheme 校验 | crates/qraft-tauri/src/commands/app.rs:69-99 | validate_url_scheme 仅允许 http/https，非法返回 Forbidden；app_open_external_inner 二次校验 | `apps/desktop-gpui/src/shell/sys.rs`（复用 qraft-core 校验函数） | M8 | 已实现 |
| SYS-019 | 全局链接拦截 | apps/desktop-tauri/src/lib/global-link-handler.ts:10-43 | 捕获阶段：Ctrl/Cmd+左键、非 download、绝对 http(s) → preventDefault + openExternal；相对链接/页内锚点不接管 | `apps/desktop-gpui/src/ui/link_handler.rs`（GPUI 无 DOM，改在文本渲染层挂 handler） | M2 | 砍掉(DIFF-ARCH-05) |
| SYS-020 | 系统文件对话框 | apps/desktop-tauri/src-tauri/src/main.rs:248-250,261-266 | 命令：fs_open_dialog/fs_open_folder_dialog/fs_pick_file_path/fs_open_pdf_dialog/fs_open_office_dialog（tauri_plugin_dialog） | `apps/desktop-gpui/src/shell/file_dialog.rs`（rfd/原生对话框） | M8 | 降级(DIFF-BEH-01) |
| SYS-021 | 启动文件关联 | apps/desktop-tauri/src-tauri/src/main.rs:181-193 | 启动参数中的路径经 open_files_from_args 入 PendingOpenFiles 队列；前端 app_pull_open_files 补齐（webview 未就绪时 emit 丢失） | `apps/desktop-gpui/src/app.rs`（启动队列）+ `apps/desktop-gpui/src/shell/open_files.rs` | M8 | 已实现 |
| SYS-022 | macOS 文件打开事件 | apps/desktop-tauri/src-tauri/src/main.rs:299-315 | RunEvent::Opened 只处理 file:// scheme → 转路径并入队 | `apps/desktop-gpui/src/shell/open_files.rs`（GPUI 壳需自接 OS 事件） | M8 | 砍掉(DIFF-ARCH-03) |
| SYS-023 | 单实例 | apps/desktop-tauri/src-tauri/src/main.rs:90-104 | tauri_plugin_single_instance：第二实例把 args 交给首实例，unminimize+show+set_focus，再按 args 打开文件 | `apps/desktop-gpui/src/shell/single_instance.rs`（自研，GPUI 无此插件） | M8 | 已实现 |
| SYS-024 | 窗口状态记忆 | apps/desktop-tauri/src-tauri/src/main.rs:106-112 | tauri_plugin_window_state：visible:false 建窗，on_window_ready 恢复位置/大小/最大化并 show；须 Builder 阶段注册 | `apps/desktop-gpui/src/shell/window_state.rs`（自研持久化 rect + maximize） | M8 | 已实现 |
| SYS-025 | 窗口关闭拦截 | apps/desktop-tauri/src-tauri/src/main.rs:205-228 | 主窗 CloseRequested：webview_ready 且非确认流程 → prevent_close + emit app:close-requested，前端冲刷缓存后 app_quit | `apps/desktop-gpui/src/app.rs`（on_close_request 冲刷 + quit） | M8 | 降级(DIFF-BEH-01) |
| SYS-026 | popout 关闭流程 | apps/desktop-tauri/src-tauri/src/main.rs:207-212 | label 以 popout- 开头：prevent_close + emit_to 该窗 `app:popout-close-requested`，前端冲刷后自行 destroy（不触发主窗退出） | `apps/desktop-gpui/src/shell/popout.rs` | M2 | 降级(DIFF-BEH-01) |
| SYS-027 | 窗口控制 | apps/desktop-tauri/src/lib/window.ts:19-31 | getCurrentWindow().minimize/toggleMaximize/close（Tauri 内置 window API，无自研 IPC） | `apps/desktop-gpui/src/shell/titlebar.rs`（window.minimize/maximize/close） | M1 | 已实现 |
| SYS-028 | 最大化状态订阅 | apps/desktop-tauri/src/lib/window.ts:41-77 | onResized → isMaximized()，用于切换最大化/还原图标；非 Tauri 环境降级 false | `apps/desktop-gpui/src/shell/titlebar.rs`（observe window bounds） | M1 | 降级(DIFF-BEH-01) |
| SYS-029 | 平台差异 | apps/desktop-tauri/src/lib/platform.ts:13-44 | UA 判定 isMac/isWindows/isLinux；Windows/Linux 自绘窗控；Mica/vibrancy 仅 Win/mac；`<html class="platform-*">` | `apps/desktop-gpui/src/shell/platform.rs`（cfg!(target_os) 替代 UA） | M1 | 降级(DIFF-BEH-01) |
| SYS-030 | Mica/背景材质 | apps/desktop-tauri/src-tauri/src/main.rs:157-166 | Windows apply_mica、macOS apply_vibrancy(NSVisualEffectMaterial::Sidebar)；失败仅 warn | `apps/desktop-gpui/src/shell/window_ext.rs`（window_ext/window_border 模块 + 平台自研） | M8 | 已实现 |
| SYS-031 | 弹出窗创建 | apps/desktop-tauri/src/lib/popout-window.ts:20-80 | label=`popout-<toolId>` 单实例；900×640 最小 480×360；Tauri WebviewWindow 或 window.open 降级；失败 toast `chrome.toast.popout_failed` | `gpui::open_window` + `apps/desktop-gpui/src/shell/popout.rs` | M2 | 已实现 |
| SYS-032 | 系统字体枚举 | apps/desktop-tauri/src-tauri/src/main.rs:291 | list_system_fonts 命令（M8 系统能力，供设置页字体下拉） | `apps/desktop-gpui/src/shell/font_enum.rs`（font-kit 或平台 API） | M8 | 已实现 |
| SYS-033 | 应用退出 | apps/desktop-tauri/src-tauri/src/main.rs:285-286 | window_close_ready + app_quit 两命令配合关闭守卫；GPUI 侧改为 on_app_quit 事件 | `apps/desktop-gpui/src/app.rs` | M8 | 已实现 |
| SYS-034 | 拖放授权 | apps/desktop-tauri/src-tauri/src/main.rs:243,326-350 | 拖入路径先 fs_authorize_dropped_paths 再读取；Drop 事件带物理像素坐标 / scale → CSS 像素判断落点 | `apps/desktop-gpui/src/shell/drag_drop.rs`（GPUI 原生拖放 + 路径授权） | M8 | 降级(DIFF-BEH-01) |
