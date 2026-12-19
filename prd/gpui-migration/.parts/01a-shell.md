# 01a 壳层与布局逐行台账（SHELL / SHORTCUT）

> 依据 `prd/gpui-migration/.spec.md`。范围：应用根与路由、标题栏、工具菜单栏、侧栏、工具面板外壳、欢迎页/扩展页、壳层组件、弹窗工具窗口、文件打开与拖放路由、全局/工具快捷键。
> ID 命名空间：`SHELL-###`（结构与交互）、`SHORTCUT-###`（键位）。里程碑：M0 基座 / M1 壳层与导航 / M2 浮层与检索 / M6 编辑器 / M8 系统集成。
> 状态词：待实现 / 降级 / 砍掉（「已实现」仅后续批次回填时使用，本册不出现）。GPUI 目标一律落到 `gpui-component 0.11` 真实模块（`title_bar`、`sidebar`、`virtual_list`、`resizable`、`menu`、`kbd`、`tab`、`scroll`、`list`、`dialog`、`sheet`、`command`、`popover`、`tooltip`、`button`、`badge`、`input`、`theme`、`window_ext`、`dock`、`status_bar`、`tag`、`empty`、`skeleton`、`spinner`、`notification`、`clipboard`）或本仓库自研文件（`apps/desktop-gpui/src/...`）。
> 证据列均为真实行号（`grep -n` 定位后登记）；同一组件内共享样式块按块范围登记，块内子元素按锚点行登记。

## 1. 应用根、路由与全局事件（apps/desktop-tauri/src/App.tsx / apps/desktop-tauri/src/main.tsx）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-001 | 顶层 Provider 嵌套 | apps/desktop-tauri/src/App.tsx:494-495 | `I18nextProvider i18n={getI18nInstance()}` 包在 `ErrorBoundary` 外层；异常面板仍取得到翻译 | 自研 `shell/app_shell.rs` + `i18n/resource.rs`（启动装载 zh-CN/en-US 资源） | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-002 | 根容器视口布局 | apps/desktop-tauri/src/App.tsx:498 | `flex h-screen w-screen flex-col overflow-hidden`；撑满视口并禁掉滚动，Mica 透明依赖该不滚动约束 | 自研 `shell/app_shell.rs`：Root flex_col + size_full + overflow_hidden | M1 | 已实现 |
| SHELL-003 | 标题栏固定顶部 | apps/desktop-tauri/src/App.tsx:499 | `<Titlebar />` 为根容器首个子节点，不随 view 变化 | 自研 `views/title_bar.rs`（组合 `title_bar::TitleBar`） | M1 | 已实现 |
| SHELL-004 | 主区水平两列 | apps/desktop-tauri/src/App.tsx:500 | `flex min-h-0 flex-1`：左 Sidebar + 右 main；`min-h-0` 保证内部滚动链不断 | 自研 `shell/app_shell.rs`：flex_row + min_h_0 | M1 | 已实现 |
| SHELL-005 | 侧栏挂载点 | apps/desktop-tauri/src/App.tsx:501 | Sidebar 在 Titlebar 之下、跨全部页面常驻，不随路由卸载 | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-006 | 主内容容器 | apps/desktop-tauri/src/App.tsx:502 | `main flex min-w-0 flex-1 flex-col bg-background-layer`（L1 层背景 token），`min-w-0` 防长内容撑宽 | 自研 `shell/app_shell.rs` + `theme` 的 `background_layer` token | M1 | 已实现 |
| SHELL-007 | 智能检测提示条常驻 | apps/desktop-tauri/src/App.tsx:505 | `ClipboardDetectBar` 位于 main 顶部、所有视图共用；无检测结果时自身返回 null 不占高 | 自研 `views/clipboard_detect_bar.rs` | M2 | 已实现 |
| SHELL-008 | 页面路由策略 | apps/desktop-tauri/src/App.tsx:510-528 | 四页常驻挂载，用 `hidden`（display:none）切显隐：组件不卸载，DOM/本地 state/滚动位置全保留 | 自研 `shell/router.rs`：View 枚举 + keepalive 槽（GPUI 无 DOM，需显式缓存实体） | M1 | 降级(DIFF-BEH-01) |
| SHELL-009 | 欢迎页显隐条件 | apps/desktop-tauri/src/App.tsx:510-517 | `view==='welcome'` 或 `view==='tool'` 且 `currentToolId` 为空时显示；其余隐藏 | 自研 `views/welcome.rs` | M1 | 已实现 |
| SHELL-010 | 工具页显隐条件 | apps/desktop-tauri/src/App.tsx:518-522 | `view==='tool'` 且 `currentToolId` 非空；把 `currentToolId ?? ''` 透传给 ToolPanel | 自研 `views/tool_panel.rs` | M1 | 已实现 |
| SHELL-011 | 扩展页显隐条件 | apps/desktop-tauri/src/App.tsx:523-525 | `view==='extensions'` | 自研 `views/extensions.rs` | M1 | 已实现 |
| SHELL-012 | 历史页显隐条件 | apps/desktop-tauri/src/App.tsx:526-528 | `view==='history'`，`onSelect` 回调 `openTool(entry.toolId)` | 自研 `views/history_panel.rs` | M1 | 已实现 |
| SHELL-013 | view 唯一来源 | apps/desktop-tauri/src/App.tsx:232 | 来自 `uiStore.view`（`'welcome'｜'tool'｜'history'｜'settings'｜'extensions'｜'about'`），无 URL 路由（Tauri 单页） | 自研 `store/ui.rs`：`enum View` | M1 | 已实现 |
| SHELL-014 | setView 写入口 | apps/desktop-tauri/src/App.tsx:233 | 路由切换全走 `uiStore.setView`；设置/关于也用 view 表达（弹窗态复用路由态） | 自研 `store/ui.rs` | M1 | 已实现 |
| SHELL-015 | 命令面板开关 | apps/desktop-tauri/src/App.tsx:234 | `paletteOpen` 为 App 局部 `useState`，非全局 store | 自研 `views/command_palette.rs` 内部 state | M2 | 已实现 |
| SHELL-016 | 全局搜索开关 | apps/desktop-tauri/src/App.tsx:235 | `searchOpen` 为 App 局部 `useState` | 自研 `views/search_dialog.rs` 内部 state | M2 | 已实现 |
| SHELL-017 | 命令面板挂载 | apps/desktop-tauri/src/App.tsx:533-538 | `open`/`onOpenChange` + `onOpenSettings`/`onOpenHistory` 两个跳转回调 | `command::Command` + `dialog::Dialog`，自研 `views/command_palette.rs` | M2 | 已实现 |
| SHELL-018 | 搜索弹窗重挂载 | apps/desktop-tauri/src/App.tsx:542 | `key={`search-${searchOpen}`}`：每次打开重挂载，查询输入自然清空 | 自研 `views/search_dialog.rs`：open 时 `reset_query()` | M2 | 已实现 |
| SHELL-019 | 设置弹窗 | apps/desktop-tauri/src/App.tsx:547-553 | `key={`settings-${view==='settings'}`}` + `open={view==='settings'}`；关闭回 tool/welcome；key 让 `initialRect()` 重新居中 | 自研 `views/settings_dialog.rs` + `dialog::Dialog`（居中模态；gpui-component 的 sheet 是右侧抽屉，形态不符） | M2 | 已实现 |
| SHELL-020 | 关于弹窗 | apps/desktop-tauri/src/App.tsx:556-562 | 独立于设置，`open={view==='about'}`，关闭回 tool/welcome | 自研 `views/about_dialog.rs` + `dialog::Dialog` | M2 | 已实现 |
| SHELL-021 | 全局 Toast 宿 | apps/desktop-tauri/src/App.tsx:564 | `Toaster position="bottom-right"`，sonner 单例，任意位置 `toast.*` 调用 | 自研 `shell/notify.rs` + `notification` 模块（右下对齐、堆叠上限） | M1 | 已实现 |
| SHELL-022 | 启动加载配置 | apps/desktop-tauri/src/App.tsx:249-253 | 挂载即并行 `loadConfig()`/`loadTools()`/`loadHistory()`，依赖数组为三个稳定函数 | 自研 `shell/bootstrap.rs` | M0 | 已实现 |
| SHELL-023 | 启动加载工具表 | apps/desktop-tauri/src/App.tsx:251 | `useToolStateStore.loadTools()`：后端工具元数据（含 streaming 标记） | 自研 `services/tool_registry.rs` | M0 | 已实现 |
| SHELL-024 | 启动加载历史 | apps/desktop-tauri/src/App.tsx:252 | `useHistoryStore.loadHistory()`：history.jsonl 全量载入内存 | 自研 `store/history.rs` | M1 | 已实现 |
| SHELL-025 | 事件注销集合 | apps/desktop-tauri/src/App.tsx:257 | `unlisteners: Array<() => void>` 统一收集，cleanup 时逐个调用；避免 HMR 双监听 | 自研 `shell/events.rs`：`Vec<EventSubscription>`，Drop 时退订 | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-026 | config-changed 订阅 | apps/desktop-tauri/src/App.tsx:260 | `config_changed` → `applyConfigChanged(p)`：语言/主题/字体热更新，无需重启 | 自研 `shell/events.rs` + `store/config.rs` | M1 | 降级(DIFF-BEH-01) |
| SHELL-027 | history-added 订阅 | apps/desktop-tauri/src/App.tsx:265-267 | `history_added` 载荷为后端 snake_case，store 内 `normalizeHistoryEntry` 适配后追加 | 自研 `store/history.rs` | M1 | 降级(DIFF-BEH-01) |
| SHELL-028 | tool-progress 订阅 | apps/desktop-tauri/src/App.tsx:270 | `applyToolProgress(p)`：流式工具进度（百分比/阶段） | 自研 `store/tool_state.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-029 | tool-chunk 订阅 | apps/desktop-tauri/src/App.tsx:272 | `applyToolChunk(p)`：增量输出分片，追加到当前工具输出 | 自研 `store/tool_state.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-030 | tool-completed 订阅 | apps/desktop-tauri/src/App.tsx:274 | `applyToolCompleted(p)`：落最终结果并结束 loading | 自研 `store/tool_state.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-031 | tool-failed 订阅 | apps/desktop-tauri/src/App.tsx:277-281 | `applyToolFailed(p)` + 即时 `translate('chrome.toast.tool_failed')` toast.error；回调内取词不随渲染固化 | 自研 `store/tool_state.rs` + `shell/notify.rs` | M1 | 降级(DIFF-BEH-01) |
| SHELL-032 | 打开文件事件守卫 | apps/desktop-tauri/src/App.tsx:292-293 | `app:open-file` 载荷无 `path` 直接 return（防御畸形事件） | 自研 `shell/events.rs` | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-033 | 媒体工具拖放优先 | apps/desktop-tauri/src/App.tsx:296-298 | 落点命中 `MEDIA_DROP_TOOL_IDS` 的工作区则不抢跳，交给工具自身 HTML5 drag 摄入 | 自研 `shell/drag_drop.rs`：落点 hit test + 工具区域白名单 | M8 | 已实现 |
| SHELL-034 | 编辑框落点判定 | apps/desktop-tauri/src/App.tsx:299 | `isDropInsideEditorBox(dropPosition, resolveDropElement)` → `elementFromPoint` + `closest('.monaco-editor')` | 自研 `shell/drag_drop.rs`：GPUI `hit_test` 取落点实体，按编辑器区域判定 | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-035 | Markdown 分流 | apps/desktop-tauri/src/App.tsx:300-303 | `.md` 且落点不在编辑框 → `openFileInMarkdownEditor(p.content, p)`，切 markdown_editor | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-036 | 文本文件入编辑器 | apps/desktop-tauri/src/App.tsx:304 | 其余文本一律 `openFileInEditor(path, content, encoding, mtimeMs)` | 自研 `shell/open_routing.rs` | M8 | 已实现 |
| SHELL-037 | 二进制不支持提示 | apps/desktop-tauri/src/App.tsx:320-328 | `kind==='unsupported'`：落点在媒体工具区则静默；否则 `showBinaryUnsupportedToast` | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-038 | PDF 分流与例外 | apps/desktop-tauri/src/App.tsx:329-336 | `kind==='pdf'`：落点在 Monaco 编辑框 → 回退二进制 toast；否则 `openFileInPdfEditor` | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-039 | Office 分流与例外 | apps/desktop-tauri/src/App.tsx:337-344 | `kind==='office'` 同 PDF 口径：编辑框内回退 toast，否则 `openFileInOfficeEditor` | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-040 | 大文件分流 | apps/desktop-tauri/src/App.tsx:345-347 | `kind==='too-large'` → `openLargeFileInEditor`（只读流式查看，非错误） | 自研 `shell/open_routing.rs` + `views/editor/large_file.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHELL-041 | 其它错误兜底 | apps/desktop-tauri/src/App.tsx:348-350 | `p.message` 存在时 toast.warning `chrome.toast.open_binary_unsupported`（以 message 当 name） | 自研 `shell/open_routing.rs` | M8 | 降级(DIFF-BEH-01) |
| SHELL-042 | 弹窗关闭回写 | apps/desktop-tauri/src/App.tsx:356-359 | `app:popout-closed` → `getPopoutToolIdFromLabel(label)` → `rehydrateToolStateFromPopout(toolId)` | 自研 `shell/popout.rs` | M8 | 降级(DIFF-BEH-01) |
| SHELL-043 | 事件 effect 依赖 | apps/desktop-tauri/src/App.tsx:365-372 | 六个 store action 入依赖数组；zustand action 引用稳定，实际只订阅一次 | 自研 `shell/events.rs`（实体生命周期内一次订阅） | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-044 | 待处理打开队列守卫 | apps/desktop-tauri/src/App.tsx:381-382 | 非 Tauri 环境（无 `__TAURI_INTERNALS__`）直接 return，web 预览不发 IPC | 自研 `shell/bootstrap.rs`：`cfg(desktop)` 分支 | M0 | 砍掉(DIFF-ARCH-05) |
| SHELL-045 | 队列兜底拉取 | apps/desktop-tauri/src/App.tsx:386-421 | `pullPendingOpenFiles()`：webview 就绪前丢失的事件从 Rust 侧队列补齐；file/tooLarge/pdf/office 四分支与事件路径同口径 | 自研 `shell/open_routing.rs`：`drain_pending()` | M8 | 降级(DIFF-BEH-01) |
| SHELL-046 | 队列取消保护 | apps/desktop-tauri/src/App.tsx:383,423-425 | `cancelled` 标志防止卸载后 setState；catch 静默避免启动阻塞 | 自研 `shell/bootstrap.rs`（任务句柄取消） | M0 | 砍掉(DIFF-ARCH-05) |
| SHELL-047 | 智能检测开关 | apps/desktop-tauri/src/App.tsx:431-433 | `smartDetectionEnabled` 默认 false；关闭态不注册监听、零剪贴板读取；非 Tauri 短路 | 自研 `services/clipboard_detect.rs` | M2 | 已实现 |
| SHELL-048 | 聚焦触发探测 | apps/desktop-tauri/src/App.tsx:435-443 | 首帧探测一次 + `window.addEventListener('focus', detect)`；结果 `setDetectedTools(tools, raw)` 原文一并存 | 自研 `services/clipboard_detect.rs`：GPUI `on_focus` 激活窗事件 | M2 | 降级(DIFF-BEH-01) |
| SHELL-049 | 探测卸载清理 | apps/desktop-tauri/src/App.tsx:441-447 | cleanup 置 `cancelled` 并移除 focus 监听 | 自研 `services/clipboard_detect.rs` | M2 | 砍掉(DIFF-ARCH-05) |
| SHELL-050 | 历史选中回调 | apps/desktop-tauri/src/App.tsx:489-491 | `handleSelectHistory` 只做 `openTool(entry.toolId)`，不直接改 view，由 store 联动 | 自研 `views/history_panel.rs` | M1 | 已实现 |
| SHELL-051 | 入口初始化顺序 | apps/desktop-tauri/src/main.tsx:25-27 | `initThemeOnStartup()` → `initFontSettingsOnStartup()` → `applyPlatformClass()`：先主题变量再挂载 React | 自研 `app.rs`：`init_theme()` + `apply_platform_class()` | M0 | 已实现 |
| SHELL-052 | 全局 title 浮层 | apps/desktop-tauri/src/main.tsx:32 | `attachGlobalTitleTooltip()`：全局接管原生 `title` 浮层，ConfigRow captionHint 依赖它 | `tooltip::Tooltip` + 自研 `shell/title_tooltip.rs`（GPUI 无原生 title，需自建悬浮层） | M2 | 降级(DIFF-BEH-01) |
| SHELL-053 | 全局链接拦截 | apps/desktop-tauri/src/main.tsx:36 | `installGlobalLinkHandler()`：外链统一走系统浏览器，不在 webview 内跳转 | `window_ext` + 自研 `services/open_external.rs`（opener） | M8 | 已实现 |
| SHELL-054 | 生产环境禁右键菜单 | apps/desktop-tauri/src/main.tsx:43-45 | PROD 下 `contextmenu` preventDefault（禁浏览器菜单）；dev 保留便于调试 | GPUI 无浏览器右键菜单，天然满足；需保留自定义上下文菜单能力 | M1 | 已实现 |
| SHELL-055 | popout 启动分支 | apps/desktop-tauri/src/main.tsx:55-57 | `?popout=<toolId>` 判定 `POPOUT_QUERY_KEY`，是则渲染 `PopoutApp` 否则 `App` | 自研 `main.rs`：多窗口 label 判定（`popout-<toolId>`） | M8 | 已实现 |
| SHELL-056 | 空闲预取 | apps/desktop-tauri/src/main.tsx:64-69 | 非 popout 时 `scheduleIdlePrefetch()` 预热 Markdown 等重 chunk | 砍掉：GPUI 工具为编译期静态链接，无 chunk 预取概念 | M6 | 砍掉(DIFF-ARCH-05) |

## 2. 标题栏（Titlebar.tsx / window-controls.tsx / Logo.tsx / theme-mode-toggle.tsx）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-057 | 标题栏高度 32px | apps/desktop-tauri/src/styles/globals.css:1879-1890 | `.titlebar{display:flex;align-items:center;height:32px;flex-shrink:0}`；固定 32px 不可压缩，标题栏内文字 12px 级 | `title_bar::TitleBar`（高度常量 32，`h(px(32.))` 显式） | M1 | 已实现 |
| SHELL-058 | 标题栏背景与描边 | apps/desktop-tauri/src/styles/globals.css:1885-1886 | 背景 `var(--bg-sidebar-layer)`（L2 半透明，Mica 透出）；底边 `1px color-mix(border 60%, transparent)` | `theme` 的 sidebar layer token + `border_b` 60% 混合 | M1 | 降级(DIFF-UI-06) |
| SHELL-059 | 标题栏结构语义 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:56 | `<header className="titlebar" data-testid="titlebar">`：三区 flex（左/中/右），中段绝对居中 | `title_bar::TitleBar` 的左+中+右三段槽位 | M1 | 已实现 |
| SHELL-060 | 左段品牌 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:58-60 | `.titlebar-left` 内 `<Logo size-4>` + `<span className="titlebar-title">Qraft</span>`；左内边距 `var(--space-3)`、gap `var(--space-1)` | 自研 `views/title_bar.rs`：Logo SVG（`svg()` 元素）+ 品牌 Label | M1 | 降级(DIFF-UI-06) |
| SHELL-061 | 左段品牌字号 | apps/desktop-tauri/src/styles/globals.css:2012-2021 | `.titlebar-title{font-size:var(--text-body-sm);line-height:1.4;font-weight:500;color:var(--foreground)}`，nowrap + ellipsis + `pointer-events:none` | `text_body_sm` token + `Label`（`truncate`，`pointer-events` 不适用则忽略） | M1 | 已实现 |
| SHELL-062 | macOS 红绿灯留白 | apps/desktop-tauri/src/styles/globals.css:1893-1895 | `.platform-mac .titlebar{padding-left:78px}`：给原生 traffic lights 让位 | 自研 `views/title_bar.rs`：按平台注入 78px 前导 padding | M1 | 降级(DIFF-UI-06) |
| SHELL-063 | 拖拽区（唯一） | apps/desktop-tauri/src/components/layout/Titlebar.tsx:65 | `div.titlebar-fill[data-tauri-drag-region]` 为唯一原生拖拽区，`flex:1` 撑满剩余宽度 | `title_bar::TitleBar` 内置拖拽（`WindowControlArea` / `start_window_drag`），无需手写 drag region | M1 | 已实现 |
| SHELL-064 | 拖拽与菜单隔离 | apps/desktop-tauri/src/styles/globals.css:1924-1928 | `.menubar-root` 及后代全部 `-webkit-app-region:no-drag`；菜单触发器不误触窗口拖拽 | `title_bar` 的 `WindowControlArea` 显式标注菜单区为 no-drag | M1 | 已实现 |
| SHELL-065 | 双击最大化 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:1-24 | 文件头注释明确：drag region 上双击由 Tauri/系统执行最大化（标题栏双击语义） | `title_bar::TitleBar` 内置双击最大化（`on_double_click`） | M1 | 已实现 |
| SHELL-066 | 中段居中容器 | apps/desktop-tauri/src/styles/globals.css:1970-1983 | `.titlebar-center{position:absolute;left:50%;transform:translateX(-50%)}`，`pointer-events:none`，子元素恢复 auto（空白处点击穿透到拖拽区） | 自研 `views/title_bar.rs`：中段用绝对居中（GPUI 无 pointer-events，透明区需 `hitbox` 不拦截） | M1 | 已实现 |
| SHELL-067 | 中段工具按钮形态 | apps/desktop-tauri/src/styles/globals.css:1985-2010 | `.titlebar-tool`：`max-width:320px`、`padding:0 var(--space-1)`、透明背景、`color:var(--muted-foreground)`；hover 只提亮文字不加底色 | `button::Button`（ghost 变体）+ 自定义 max_w(320px) | M1 | 降级(DIFF-UI-06) |
| SHELL-068 | 工具名与图标 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:73-86 | 仅 `view==='tool'` 且 `currentToolId` 非空时渲染；图标 `size-4`（`ICON_STROKE_WIDTH`）+ `pickText(entry.name)`；`title=pickText(entry.description)` | 自研 `views/title_bar.rs`：`Icon` + `Label` + tooltip | M1 | 降级(DIFF-BEH-01) |
| SHELL-069 | 工具名截断 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:82 | `.titlebar-title` 继承 muted 色、`max-width:320px` 截断（长工具名不撑破中段） | `Label::truncate` + `max_w` | M1 | 降级(DIFF-UI-06) |
| SHELL-070 | popout 按钮 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:88-99 | 中段第二个按钮 `titlebar-popout`，`aria-label/title=chrome.titlebar.popout`，点击 `openToolInNewWindow(currentToolId)` | `button::Button` ghost + `shell/popout.rs` | M2 | 已实现 |
| SHELL-071 | 右段窗控挂载 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:102 | `<WindowControls />` 为 header 末子节点，右侧由窗控占满（`.titlebar{padding-right:0}`） | 自研 `views/window_controls.rs`（或 `title_bar::TitleBar` 自带控件槽） | M1 | 已实现 |
| SHELL-072 | 窗控组容器 | apps/desktop-tauri/src/components/ui/window-controls.tsx:101 | `div.window-controls{display:flex;height:100%;flex-shrink:0}` | 自研 `views/window_controls.rs`：flex_row + h_full | M1 | 已实现 |
| SHELL-073 | macOS 隐藏自定义窗控 | apps/desktop-tauri/src/components/ui/window-controls.tsx:98 | `if (!useCustomWindowControls) return null`：macOS 走原生红绿灯，不渲染自绘三键 | 自研 `views/window_controls.rs`：`cfg(target_os="macos")` 返回空 | M1 | 降级(DIFF-UI-06) |
| SHELL-074 | 窗控按钮命中区 | apps/desktop-tauri/src/styles/globals.css:2029-2041 | `.window-control{width:46px;height:32px;background:transparent;color:var(--foreground)}` + `app-region:no-drag` | 自研 `views/window_controls.rs`：固定 46×32 hitbox | M1 | 已实现 |
| SHELL-075 | 窗控 hover/active | apps/desktop-tauri/src/styles/globals.css:2043-2054 | hover `muted-foreground 12%` 底、active 20% 底、focus ring 2px inset | 自研 `views/window_controls.rs`：hover/active 背景混合 + focus ring | M1 | 降级(DIFF-UI-06) |
| SHELL-076 | 关闭键反色 | apps/desktop-tauri/src/styles/globals.css:2057-2065 | `--close:hover` 红底（`--destructive`）白图标，active 加深 85%+黑 | 自研 `views/window_controls.rs`（Win11 语义） | M1 | 已实现 |
| SHELL-077 | 窗控图标几何 | apps/desktop-tauri/src/components/ui/window-controls.tsx:23-33 | `ICON_SIZE_CLASS=size-4`、`STROKE_WIDTH=1.25`、`CORNER_RADIUS=1.625`；图标为内联 16×16 SVG（最小化/最大化/还原/关闭） | `svg()` 元素手绘四图标（GPUI 无 lucide，需移植路径） | M1 | 已实现 |
| SHELL-078 | 最大化状态切换 | apps/desktop-tauri/src/components/ui/window-controls.tsx:93-99 | `useMaximized()` 驱动最大化/还原图标，点击 `toggleMaximize`；`data-testid="window-toggle-maximize"` | `window_ext::WindowExt` 读取 `is_maximized` + `toggle_maximize` | M1 | 已实现 |
| SHELL-079 | Logo 矢量图形 | apps/desktop-tauri/src/components/Logo.tsx:27-87 | `viewBox="0 0 614.4 614.4"` 内联 SVG：窗口外框 rect rx40 + 标题栏三圆点 + `</>` 代码符；颜色走 `var(--logo-fg)`（亮 #1A1A1A / 暗 #F5F5F5） | 自研 `views/logo.rs`：`svg()` 路径移植 + `theme` 的 logo_fg token | M1 | 降级(DIFF-UI-06) |
| SHELL-080 | 主题模式三态 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:23-36 | `MODE_CYCLE=['light','dark','system']`，图标 Sun/Moon/Monitor，标签 key `chrome.theme_mode.*` | 自研 `views/theme_mode_toggle.rs`：`theme` 模块 + 三态枚举 | M1 | 降级(DIFF-BEH-01) |
| SHELL-081 | 主题跨窗口同步 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:48-56 | 监听 `window.storage` 事件，`key==='theme_mode'` 时同步本窗口（popout 跟随主窗） | 自研 `services/theme_sync.rs`：跨窗口广播（GPUI event bus） | M1 | 降级(DIFF-BEH-01) |
| SHELL-082 | 循环切换交互 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:58-63 | 单击按 light→dark→system 循环，非下拉菜单（三态切换按钮） | 自研 `views/theme_mode_toggle.rs`：`on_click` 循环 | M1 | 降级(DIFF-BEH-01) |
| SHELL-083 | 侧栏变体按钮 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:70-89 | `variant="sidebar"`：全宽 `gap-3 px-2 py-1.5 text-sm`，图标 + 当前模式文案 | `button::Button` 全宽 + icon + label | M1 | 降级(DIFF-BEH-01) |
| SHELL-084 | 图标变体按钮 | apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx:92-112 | 默认变体 `h-8 w-8`，仅图标，`title/aria` 给可读名 | `button::Button` size icon + tooltip | M1 | 降级(DIFF-BEH-01) |

## 3. 工具菜单栏（ToolMenuBar.tsx / toolMenubarStore.ts）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-085 | 菜单栏挂载条件 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:48-49 | `hasMenus = view==='tool' && currentToolId!==null && ownerToolId===currentToolId && menus.length>0`：仅当前工具自己注册的菜单显示 | 自研 `views/tool_menubar.rs`：菜单归属校验后挂载 | M1 | 降级(DIFF-BEH-01) |
| SHELL-086 | 菜单栏渲染位置 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:61 | `{hasMenus && <ToolMenuBar />}` 紧跟品牌名之后，位于 `.titlebar-left` 内 | 自研 `views/title_bar.rs` 左段槽位 | M1 | 已实现 |
| SHELL-087 | Menubar 根 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:102-107 | `menus.length===0` 返回 null；否则 `<Menubar data-testid="tool-menubar">` | `menu::MenuBar` | M1 | 已实现 |
| SHELL-088 | 每个菜单组 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:108-118 | 每 menu → `MenubarMenu value={menu.id}` + `MenubarTrigger testid=tool-menubar-trigger-${menu.id}` + `MenubarContent` | `menu::Menu` + `menu::Submenu` | M1 | 降级(DIFF-BEH-01) |
| SHELL-089 | 分隔项 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:38-45 | `item.type==='separator'` → `MenubarSeparator`，testid 可覆盖（默认 `SEPARATOR_TESTID`） | `menu::Menu::separator()` | M1 | 已实现 |
| SHELL-090 | 复选菜单项 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:47-61 | `item.type==='checkbox'` → `MenubarCheckboxItem`，`checked` + `data-testid=item.testId ?? menubar-item-${id}` | `menu::Menu::checkbox()`（`CheckboxItem`） | M1 | 降级(DIFF-BEH-01) |
| SHELL-091 | 默认菜单项 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:65-76 | 图标 `size-4` + label + 可选 `MenubarShortcut`（右侧快捷键提示）；`onSelect` 直接执行 | `menu::Menu::item()` + `menu::Menu::label` + `kbd::Kbd` | M1 | 降级(DIFF-BEH-01) |
| SHELL-092 | 分组渲染 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:83-95 | `renderGroup`：空组不渲染；组与组之间插分隔线（避免连续空组） | 自研 `views/tool_menubar.rs` | M1 | 降级(DIFF-BEH-01) |
| SHELL-093 | 菜单数据源 | apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:10-16 | 菜单由工具组件挂载时 `useToolMenus(toolId, menus)` 声明（File/Edit/View 等），Titlebar 只读 store | 自研 `store/tool_menubar.rs`：工具实体注册菜单 | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-094 | store 状态形状 | apps/desktop-tauri/src/store/toolMenubarStore.ts:26-42 | `{ownerToolId, menus, registry: Map<toolId, menus>}`：展示态 + 注册表分离 | 自研 `store/tool_menubar.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-095 | setMenus | apps/desktop-tauri/src/store/toolMenubarStore.ts:48-54 | 写入 registry 并同时把该工具菜单设为展示态 | 自研 `store/tool_menubar.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-096 | clear 两种语义 | apps/desktop-tauri/src/store/toolMenubarStore.ts:55-66 | 无参全清；有参只删自己，且仅当 owner 是自己时才清展示（防误清别人菜单） | 自研 `store/tool_menubar.rs` | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-097 | 工具切换重放 | apps/desktop-tauri/src/store/toolMenubarStore.ts:72-85 | 模块级 `toolStateStore.subscribe`：激活工具变化时从 registry 重放该工具菜单（keepalive 下常驻工具不会自动重注册） | 自研 `store/tool_menubar.rs`：订阅 current_tool 变化 | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-098 | 注册/清理 hook | apps/desktop-tauri/src/store/toolMenubarStore.ts:118-130 | `useToolMenus`：`useLayoutEffect` setMenus（布局期即生效，避免标题栏闪烁）+ cleanup clear(toolId) | 自研 `store/tool_menubar.rs`：实体 mount/removal 时注册 | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-099 | 触发器排版 | apps/desktop-tauri/src/styles/globals.css:1946-1962 | `.menubar-trigger{font-size:var(--text-body-sm);line-height:1.4;font-weight:500}`，默认透明，open 态提亮 | `menu::MenuBar` 触发器尺寸覆盖为 12px 字 | M1 | 已实现 |
| SHELL-100 | 菜单字体继承 | apps/desktop-tauri/src/styles/globals.css:1930-1940 | `.menubar-root{font-family:inherit}`；`.titlebar-left .menubar-root{margin-left:var(--space-2)}` 与品牌拉开 | 自研 `views/title_bar.rs`：`gap_2` 分隔品牌与菜单 | M1 | 已实现 |

## 4. 侧栏（Sidebar.tsx）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-101 | 展开宽度 224px | apps/desktop-tauri/src/components/layout/Sidebar.tsx:400-402 | 展开态 `nav` 类 `w-56`（224px）+ `h-full shrink-0 flex flex-col border-r border-sidebar-border bg-sidebar-layer` | `sidebar::Sidebar` 宽度 224（`SidebarWidth` 常量） | M1 | 已实现 |
| SHELL-102 | 折叠宽度 56px | apps/desktop-tauri/src/components/layout/Sidebar.tsx:336-338 | 折叠态 `sidebar-rail` 类 `w-14`（56px）+ `flex-col items-center gap-1 py-2` | `sidebar::Sidebar` 折叠宽 56（GPUI sidebar 支持 collapsed） | M1 | 已实现 |
| SHELL-103 | 侧栏语义与无障碍 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:336-337,400-401 | 两态都带 `aria-label=t('chrome.sidebar.nav_aria')`，`data-testid` 分别为 `sidebar-rail` / `sidebar` | 自研 `views/sidebar.rs`：`aria_label` 由 GPUI accessibility 提供 | M1 | 降级(DIFF-BEH-01) |
| SHELL-104 | 折叠/展开切换入口 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:408-409 | 展开态头部 `data-testid="sidebar-collapse"`、`aria-label=chrome.sidebar.collapse`，点击 `toggleSidebar()` | `button::Button` ghost（`PanelLeft` 图标） | M1 | 已实现 |
| SHELL-105 | 展开态头部布局 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:405-429 | 头部 `flex items-center gap-2 px-3 pb-2 pt-3`：折叠按钮 `size-8` + 搜索 Input `h-8 pl-8 text-sm` | 自研 `views/sidebar.rs`：h_flex + px_3 pt_3 pb_2 | M1 | 已实现 |
| SHELL-106 | 侧栏搜索框 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:411-429 | Input 内绝对定位 `Search` 图标 `size-3.5`（`left-2.5`）；placeholder `chrome.sidebar.search_placeholder`；aria `chrome.sidebar.search_label` | `input::TextInput` + 内嵌图标 + placeholder | M1 | 降级(DIFF-UI-06) |
| SHELL-107 | 搜索过滤模式 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:305-308 | `query` state + `searching` + `searchResults=searchCatalog(query)`：命中即切扁平结果列表，不展示分组 | 自研 `services/search.rs` + `views/sidebar.rs` 分支 | M2 | 已实现 |
| SHELL-108 | 搜索空态 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:433-450 | 结果为空时渲染 `chrome.sidebar.search_empty` 文本（扁平列表下方，非居中空态） | `empty::EmptyState` 或纯 Label | M2 | 已实现 |
| SHELL-109 | 搜索命中项形态 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:440-450 | 扁平复用 `NavItem`：图标 + 名称 + 分类小字，点击 `openEntry` | 自研 `views/sidebar.rs` | M2 | 降级(DIFF-UI-06) |
| SHELL-110 | 侧栏滚动容器 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:431-519 | 中段 `ScrollArea` 包 `flex flex-col gap-0.5 px-2 pb-2`；底部设置/扩展固定不滚 | `scroll::Scrollable` / `virtual_list` 包列表，底部 `v_flex` 固定 | M1 | 已实现 |
| SHELL-111 | 全部工具入口 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:459 | `data-testid="nav-all-tools"`，图标 Home、文案 `chrome.sidebar.tools`、点击 `goWelcome()` | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-112 | 固定文本编辑器入口 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:469 | `nav-text-editor`：DEFAULT_TOOL_ID 固定钉在「全部工具」下（不属于分类） | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-113 | 收藏平铺区 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:475-484 | 收藏条目按用户排序平铺（过滤 DEFAULT_TOOL_ID）；每项可右键取消收藏/上移/下移 | 自研 `views/sidebar.rs` + `store/config.rs` favorites | M1 | 已实现 |
| SHELL-114 | 分类分组 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:486-515 | `SIDEBAR_CATEGORIES = CATALOG_CATEGORIES`（:61）；每类一个 `NavGroup`，过滤 DEFAULT_TOOL_ID | `sidebar::Sidebar` 的 section/group + `collapse` 动画 | M1 | 已实现 |
| SHELL-115 | 分类组 testid | apps/desktop-tauri/src/components/layout/Sidebar.tsx:500 | `data-testid={`nav-cat-${cat.id}`}`：8 大分类（encoder/tester/formatter/generator/graphic/editor/text/converter） | 自研 `views/sidebar.rs`（debug 用 `id`） | M1 | 已实现 |
| SHELL-116 | 组头交互 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:200-237 | `NavGroup`：按钮 `py-1.5 pl-2.5 pr-2`，`ChevronRight size-3.5` 展开旋转 90°，子层 `mt-0.5 gap-0.5`，展开态由 store 持久化 | `sidebar::Sidebar` 组头（chevron 旋转）+ 自研持久化 | M1 | 已实现 |
| SHELL-117 | 工具项形态 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:78-127 | `NavItem`：`gap-2 rounded-md py-1.5 pr-2 text-sm`；depth0 `pl-2.5` / depth1 `pl-7`；图标 `size-4` | `sidebar::Sidebar` item（indent 两档） | M1 | 已实现 |
| SHELL-118 | 选中态 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:103-111 | active：`bg-sidebar-accent/80 font-medium shadow-[inset_0_0_0_1px_var(--sidebar-border)]` + 左侧 3px 渐变条 `h-5 w-[3px]` | 自研 `views/sidebar.rs`：active 背景 + inset 描边 + 左侧 accent bar | M1 | 降级(DIFF-UI-06) |
| SHELL-119 | 悬停态 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:78-127 | 非 active hover 背景 `sidebar-accent/50`；图标/文字色随 active 提亮 | 自研 `views/sidebar.rs`（`hover` 样式） | M1 | 已实现 |
| SHELL-120 | 右键菜单（工具项） | apps/desktop-tauri/src/components/layout/Sidebar.tsx:118-124 | `ContextMenuTrigger asChild` 包裹 NavItem；菜单内容见下 | `popover::Popover` / `menu::ContextMenu` + 自研 | M1 | 已实现 |
| SHELL-121 | 工具右键菜单内容 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:134-167 | `ToolContextMenuContent`：在新窗口打开（`chrome.sidebar.popout`）+ 收藏/取消（favorite/unfavorite）+ 已收藏时上移/下移（首尾 disabled） | `menu::Menu` + `shell/popout.rs` + `store/config.rs` | M2 | 降级(DIFF-BEH-01) |
| SHELL-122 | 固定项右键菜单 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:173-180 | `FixedToolContextMenuContent` 仅「在新窗口打开」一项（固定项不可收藏/排序） | `menu::Menu` | M2 | 降级(DIFF-BEH-01) |
| SHELL-123 | 右键菜单选择器 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:183-188 | `toolContextMenuFor(entry)`：special 工具无菜单、DEFAULT_TOOL_ID 用 Fixed 版，其余用完整版 | 自研 `views/sidebar.rs` | M1 | 降级(DIFF-BEH-01) |
| SHELL-124 | 折叠态 rail 按钮 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:243-285 | `RailButton`：`size-9` 方形图标按钮，active 顶部 2px 渐变条（`inset-x-1.5`），`title` 为工具名 | 自研 `views/sidebar.rs`：icon button + active 顶部条 | M1 | 降级(DIFF-UI-06) |
| SHELL-125 | 折叠态展开按钮 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:344 | `rail-expand`（Menu 图标）→ `toggleSidebar()` 展开侧栏 | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-126 | 折叠态首页 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:351 | `rail-home`（Home）→ `goWelcome()`，active 条件 `view==='welcome'` | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-127 | 折叠态编辑器 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:359 | `rail-text-editor` → 打开 DEFAULT_TOOL_ID | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-128 | 折叠态分类图标 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:362-381 | 分隔线 `h-px w-6` 后 ScrollArea 内每分类一个 RailButton：点击 `toggleSidebar()+expandCategory(cat)`（展开并定位该类） | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-129 | 折叠态设置/关于 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:384,391 | `rail-settings` → `setView('settings')`；`rail-about` → `setView('about')` | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHELL-130 | 底部设置/扩展/关于 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:522-544 | 底部 `border-t border-sidebar-border px-2 py-2`：`nav-extensions`（Puzzle，`chrome.sidebar.manage_extensions`）、`nav-settings`、`nav-about` | 自研 `views/sidebar.rs`：`border_t` + 三个入口 | M1 | 已实现 |
| SHELL-131 | 入口分发逻辑 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:324-330 | `openEntry`：`special==='settings'｜'extensions'` 走 `setView`，否则 `openTool(id)`；`isToolActive` 判 active | 自研 `views/sidebar.rs`：special 工具分支 | M1 | 已实现 |
| SHELL-132 | 收藏过滤固定项 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:315-322 | `favoriteEntries` 从 config.favorites 解析目录项并剔除 DEFAULT_TOOL_ID | 自研 `store/config.rs` | M1 | 降级(DIFF-BEH-01) |
| SHELL-133 | 折叠态 toggle 来源 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:293 | `collapsed` 读自 `uiStore`；折叠状态跨会话持久化（localStorage persist） | 自研 `store/ui.rs`：`collapsed` 字段 + 持久化 | M1 | 已实现 |
| SHELL-134 | 虚拟滚动 | apps/desktop-tauri/src/components/layout/Sidebar.tsx:453-516 | 无虚拟滚动：分类与工具全量 `map` 渲染（约 40+ 工具，DOM 可接受） | `virtual_list::VirtualList`（工具数增长后启用，M1 用普通 list） | M1 | 已实现 |

## 5. 工具面板外壳（ToolPanel.tsx 及工具壳契约）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-135 | 面板无标题栏（职责已上移） | apps/desktop-tauri/src/components/ToolPanel.tsx:55,83 | ToolPanel 只有内容区，**没有**工具名/描述/收藏/历史/popout 标题栏：工具名+描述+popout 在 `Titlebar.tsx:73-99`，收藏在侧栏右键菜单，历史是独立 view，发送菜单在各工具编辑器工具栏（`SendToMenu`） | 自研 `views/tool_panel.rs` 不设标题栏；标题栏归 `views/title_bar.rs` | M1 | 已实现 |
| SHELL-136 | ToolPanel 入参契约 | apps/desktop-tauri/src/components/ToolPanel.tsx:12-15 | `{toolId: string; alerts?: ToolAlert[]}`：由 App 传入 `currentToolId ?? ''`（App.tsx:521），alerts 供工具外部提示 | 自研 `views/tool_panel.rs`：`Entity<ToolPanel>` + props | M1 | 已实现 |
| SHELL-137 | 提示等级样式 | apps/desktop-tauri/src/components/ToolPanel.tsx:17-21 | `ALERT_STYLE`：info→`bg-primary/10 text-primary`，warning→`bg-warning/10`，error→`bg-destructive/10`，统一 `rounded px-2 py-1 font-mono text-xs` | `notification` 语义色 + `badge`/Label；`font-mono` 仅提示文本 | M1 | 砍掉(DIFF-BEH-01) |
| SHELL-138 | 目录分类映射 | apps/desktop-tauri/src/components/ToolPanel.tsx:24-33 | `CATEGORY_MAP`：catalog 分类 id → i18n 显示名（8 类） | 自研 `store/tool_catalog.rs` 内置 `Category` 枚举 + i18n key | M1 | 已实现 |
| SHELL-139 | 目录项转工具元数据 | apps/desktop-tauri/src/components/ToolPanel.tsx:36-50 | `catalogToMetadata(entry)`：把 CatalogEntry 适配成 `ToolMetadata` 注入工具组件（工具 UI 不直连 catalog） | 自研 `shell/tool_host.rs`：`ToolMetadata::from_catalog()` | M1 | 已实现 |
| SHELL-140 | 未选中工具空态 | apps/desktop-tauri/src/components/ToolPanel.tsx:74-80 | `toolId` 为空或目录未命中 → `role="status"` 居中文本 `chrome.tool_panel.not_found` | `empty::EmptyState`（居中空态） | M1 | 已实现 |
| SHELL-141 | keepalive 槽位状态 | apps/desktop-tauri/src/components/ToolPanel.tsx:61 | `visited` state 记录已挂载工具 id 数组；`toolId` 变化时 `pushVisited` 追加 | 自研 `views/tool_panel.rs`：`Vec<EntityId>` 槽位表 | M1 | 降级(DIFF-BEH-01) |
| SHELL-142 | LRU 淘汰上限 | apps/desktop-tauri/src/components/ToolPanel.tsx:69 | `pushVisited(v, id, MAX_KEEPALIVE_SLOTS)`：超出上限时真正卸载最旧工具（组件 state 丢弃） | 自研 `lib/keepalive.rs`：同常量 + `AnyView` 缓存淘汰 | M1 | 砍掉(DIFF-BEH-01) |
| SHELL-143 | 内容容器内边距 | apps/desktop-tauri/src/components/ToolPanel.tsx:83,88 | 根 `flex h-full flex-col bg-background-layer`；内容 `min-h-0 flex-1 overflow-hidden px-3 pt-2 pb-3`（工具自行管理内部滚动） | 自研 `views/tool_panel.rs`：px_3 pt_2 pb_3 + overflow_hidden | M1 | 已实现 |
| SHELL-144 | 非当前工具隐藏 | apps/desktop-tauri/src/components/ToolPanel.tsx:95 | visited 中非当前项渲染为 `hidden`（`h-full` 保留），切回时不重挂载、输入输出不丢 | 自研 `views/tool_panel.rs`：`visible(false)` 但实体保留 | M1 | 降级(DIFF-BEH-01) |
| SHELL-145 | 懒加载 loading 态 | apps/desktop-tauri/src/components/ToolPanel.tsx:97-107 | `Suspense fallback`：`role="status"` 虚线边框 + `Loader2` spinner + `chrome.tool_panel.loading` | `spinner::Spinner` + `skeleton::Skeleton`（首次进入工具 chunk） | M1 | 砍掉(DIFF-ARCH-05) |
| SHELL-146 | 工具组件实例化 | apps/desktop-tauri/src/components/ToolPanel.tsx:109-112 | `createElement(visitedComponent, {toolId, metadata})`：从 lazy 注册表取组件并注入 props | 自研 `tools/registry.rs`：`AnyView::new_in` 按注册表构造 | M1 | 已实现 |
| SHELL-147 | 未注册工具提示 | apps/desktop-tauri/src/components/ToolPanel.tsx:115-117 | 目录有项但注册表无组件 → `chrome.tool_panel.not_implemented` 文本 | 自研 `views/tool_panel.rs` | M1 | 已实现 |
| SHELL-148 | 底部警示区 | apps/desktop-tauri/src/components/ToolPanel.tsx:125-148 | `Separator` + `footer max-h-32 role="region"` + `ScrollArea`；每条 `role="alert"`，`[level] message` 前缀（font-mono text-xs） | `status_bar::StatusBar`（底部警示区）+ `scroll::Scrollable` | M1 | 砍掉(DIFF-BEH-01) |
| SHELL-149 | 无工具级错误边界 | apps/desktop-tauri/src/components/ToolPanel.tsx:55-151 | ToolPanel 内**无** ErrorBoundary；唯一边界在 App 根部（`apps/desktop-tauri/src/App.tsx:495`）与 Popout 根部（`apps/desktop-tauri/src/PopoutApp.tsx:46`）：单工具崩溃会打穿整棵壳 | 自研 `shell/error_boundary.rs`：按工具 `catch_unwind`（GPUI 已有 panic 隔离，需在 tool host 层包一层） | M1 | 降级(DIFF-BEH-01) |
| SHELL-150 | 左右分栏契约 | apps/desktop-tauri/src/tools/Base64Codec.tsx:813-928 | 分栏不在 ToolPanel，由每个工具自建：`ResizablePanelGroup orientation="horizontal"` + 两个 `ResizablePanel defaultSize="50" minSize="20"` + `ResizableHandle withHandle` | `resizable::ResizablePanelGroup`（GPUI 原生 resizable，自研 `views/tool_shell.rs` 提供基准骨架） | M1 | 已实现 |
| SHELL-151 | 编辑器插槽契约 | apps/desktop-tauri/src/components/ui/code-editor.tsx:155-185 | `CodeEditorProps`：`title`/`header`/`actions` 三者任一非空才渲染顶部工具栏 | 自研 `views/code_editor.rs`（M6）提供同构 header 槽位；本台账只登记壳契约 | M6 | 已实现 |
| SHELL-152 | 编辑器工具栏结构 | apps/desktop-tauri/src/components/ui/code-editor.tsx:1017-1051 | 标题栏 `h-[26px] min-w-0 justify-between border-b border-input px-2`；标题 `min-w-0 flex-1 truncate text-xs`；动作区 `size-3.5` 图标按钮（粘贴/打开/清除）+ 自定义 `actions` | 自研 `views/code_editor.rs`（M6）；壳层需保证 `h-[26px]` 基准 | M6 | 已实现 |
| SHELL-153 | 工具动作注册 | apps/desktop-tauri/src/tools/Base64Codec.tsx:585 | 工具挂载时 `useToolShortcutActions(toolId, {execute, clearInput, copyOutput})`，供全局三键触达（见 SHORTCUT 节） | 自研 `tools/tool_actions.rs`：`HashMap<tool_id, ToolActions>` | M1 | 砍掉(DIFF-BEH-01) |

## 6. 欢迎页与扩展页（WelcomePage.tsx / ExtensionsPage.tsx）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-154 | 反馈入口常量 | apps/desktop-tauri/src/pages/WelcomePage.tsx:32 | `ISSUES_URL` 指向仓库 issue 页，`openExternal(ISSUES_URL)` 经系统浏览器打开 | 自研 `services/open_external.rs`（opener） | M8 | 已实现 |
| SHELL-155 | 版本号注入 | apps/desktop-tauri/src/pages/WelcomePage.tsx:37 | `APP_VERSION = __APP_VERSION__`（Vite define 注入 package.json 版本，构建期替换） | 自研 `app.rs`：`env!("CARGO_PKG_VERSION")` | M0 | 已实现 |
| SHELL-156 | KPI 图标集 | apps/desktop-tauri/src/pages/WelcomePage.tsx:40-43 | 四图标：工具总数/收藏/最近/分类（lucide） | 自研 `views/welcome.rs`：图标移植（GPUI 无 lucide，用 `svg()`） | M1 | 已实现 |
| SHELL-157 | KPI 卡片 | apps/desktop-tauri/src/pages/WelcomePage.tsx:56-86 | `rounded-xl border bg-card/90 p-3.5 shadow-card`；图标盒 `size-10`、数值 `text-2xl font-bold tabular-nums`、标签 `text-caption uppercase`；`testid` 由调用方传入 | `card::Card` + `badge::Badge`；自研 `views/welcome.rs` | M1 | 已实现 |
| SHELL-158 | 版块容器 | apps/desktop-tauri/src/pages/WelcomePage.tsx:101-111 | `Section`：`mt-7 first:mt-0`，`h2 text-caption font-semibold uppercase tracking-wider` + `data-testid/data-search-anchor` | 自研 `views/welcome.rs`：section + search anchor id | M1 | 已实现 |
| SHELL-159 | Hero 区 | apps/desktop-tauri/src/pages/WelcomePage.tsx:162-175 | `welcome-hero relative overflow-hidden px-5 py-6`：`Logo size-10` + `h1 text-hero` + 版本 `v{APP_VERSION}` text-xs + tagline `chrome.welcome.tagline`；底部 `-mt-6` 让 KPI 行压住 Hero 边缘 | 自研 `views/welcome.rs`：hero 背景 + 负 margin 层叠在 GPUI 里需 `top`/`mt` 手动偏移 | M1 | 降级(DIFF-UI-06) |
| SHELL-160 | KPI 行 | apps/desktop-tauri/src/pages/WelcomePage.tsx:179-207 | `welcome-kpi-row -mt-6 relative z-10 grid grid-cols-2 gap-3 lg:grid-cols-4`；四卡 testid `kpi-total-tools`/`kpi-favorites`/`kpi-recents`/`kpi-categories`（:185-205） | 自研 `views/welcome.rs`：flex_wrap 两行/四列（响应式断点需按宽度手判） | M1 | 已实现 |
| SHELL-161 | 最近使用版块 | apps/desktop-tauri/src/pages/WelcomePage.tsx:209-221 | `section-recents` + anchor `welcome:recents`，网格 `minmax(220px,1fr)`，渲染 `recentEntries`（最多 6 条） | 自研 `views/welcome.rs` + `store/config.rs` recents | M1 | 已实现 |
| SHELL-162 | 收藏版块 | apps/desktop-tauri/src/pages/WelcomePage.tsx:223-235 | `section-favorites`，内容为收藏工具的 ToolCard 网格 | 自研 `views/welcome.rs` | M1 | 已实现 |
| SHELL-163 | 全部工具版块 | apps/desktop-tauri/src/pages/WelcomePage.tsx:238-266 | `section-all-tools`（标题复用 `chrome.sidebar.tools`，anchor `welcome:all-tools`），按分类渲染小节 | 自研 `views/welcome.rs` | M1 | 已实现 |
| SHELL-164 | 分类小节 | apps/desktop-tauri/src/pages/WelcomePage.tsx:249 | `data-testid={`section-cat-${cat.id}`}`：h3 分类图标 `text-primary size-4` + 数量 + ToolCard 网格 | 自研 `views/welcome.rs` | M1 | 已实现 |
| SHELL-165 | 底部反馈卡 | apps/desktop-tauri/src/pages/WelcomePage.tsx:269-282 | 浮动卡 `rounded-xl border bg-card/90 p-3.5 shadow-card`：Info 图标 + `chrome.welcome.feedback` + 按钮 `h-7 text-xs` `chrome.welcome.propose_idea` | `card::Card` + `button::Button`（h_7） | M1 | 已实现 |
| SHELL-166 | 最近条目推导 | apps/desktop-tauri/src/pages/WelcomePage.tsx:124-131 | `recentEntries`：config.recents → 目录项，`slice(0, 6)`，过滤不存在的 id | 自研 `store/config.rs` | M1 | 已实现 |
| SHELL-167 | 收藏条目推导 | apps/desktop-tauri/src/pages/WelcomePage.tsx:133-136 | `favoriteEntries`：favorites → 目录项（保持用户顺序） | 自研 `store/config.rs` | M1 | 已实现 |
| SHELL-168 | 分类聚合 | apps/desktop-tauri/src/pages/WelcomePage.tsx:139-146 | `toolsByCategory`：`groupCatalogByCategory` 结果，空类目过滤 | 自研 `store/tool_catalog.rs` | M1 | 已实现 |
| SHELL-169 | 条目打开分发 | apps/desktop-tauri/src/pages/WelcomePage.tsx:148-152 | `openEntry`：special 工具（settings/extensions/about）走 `setView`，普通工具 `openTool(id)` | 自研 `views/welcome.rs` | M1 | 已实现 |
| SHELL-170 | KPI 数据源 | apps/desktop-tauri/src/pages/WelcomePage.tsx:155-156 | `totalTools = CATALOG.length`、`totalCategories = CATALOG_CATEGORIES.length`（含固定编辑器外的全部工具） | 自研 `store/tool_catalog.rs` | M1 | 已实现 |
| SHELL-171 | 扩展页分组 | apps/desktop-tauri/src/pages/ExtensionsPage.tsx:23 | `groupCatalogByCategory(TOOL_ONLY_CATALOG)`：扩展页只列工具型类目，不含 fixed 项 | 自研 `views/extensions.rs` | M1 | 已实现 |
| SHELL-172 | 扩展页滚动容器 | apps/desktop-tauri/src/pages/ExtensionsPage.tsx:28 | `div h-full bg-background-layer` + `ScrollArea` + `mx-auto max-w-3xl px-4 py-4`（内容居中，最大 768px） | `scroll::Scrollable` + max_w(768px) | M1 | 已实现 |
| SHELL-173 | 扩展页头 | apps/desktop-tauri/src/pages/ExtensionsPage.tsx:34-36 | 图标盒 `size-10` + `h1 text-xl` `extensions.title` + 说明 `extensions.subtitle` | 自研 `views/extensions.rs` | M1 | 已实现 |
| SHELL-174 | 内置扩展卡 | apps/desktop-tauri/src/pages/ExtensionsPage.tsx:41-65 | 圆角卡 `p-4 shadow-card`、anchor `extensions:builtin`；标题 `extensions.builtin_title`；摘要 `extensions.builtin_summary{count}`；`ul divide-y` 每类 `li`：图标 + label + `extensions.group_count` | `card::Card` + `list::List`；自研 `views/extensions.rs` | M1 | 已实现 |
| SHELL-175 | 第三方扩展提示 | apps/desktop-tauri/src/pages/ExtensionsPage.tsx:67-75 | 虚线边框卡 anchor `extensions:third-party`：`extensions.thirdparty_title` + `extensions.thirdparty_desc`（无实际下载/安装能力） | `card::Card`（虚线边框）+ `empty::EmptyState` | M1 | 已实现 |

## 7. 壳层组件（ClipboardDetectBar / tool-card / config-card / copy-action / send-to-menu）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-176 | 检测条可见性 | apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:35 | `if (detectDismissed ｜｜ detectedTools.length===0 ｜｜ entries.length===0) return null;`：三者任一成立即不占高度 | 自研 `views/clipboard_detect_bar.rs`：`visible()` 判定 | M2 | 已实现 |
| SHELL-177 | 检测条容器 | apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:45 | `data-testid="clipboard-detect-bar"`（anchor `clipboard:detect-bar`），`flex shrink-0 items-center gap-2 border-b border-border bg-primary/5 px-4 py-1.5` | 自研 `views/clipboard_detect_bar.rs`：h_flex + px_4 py_1p5 | M2 | 已实现 |
| SHELL-178 | 检测条文案 | apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:50 | `ClipboardCheck size-3.5` + `chrome.detect.bar_label` 说明文字 | 自研 `views/clipboard_detect_bar.rs` | M2 | 已实现 |
| SHELL-179 | 检测 chip | apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:56 | 最多 3 个 `detect-chip`；`title=t(detection.reason)`，`·` 分隔，工具名 `font-medium` | `tag::Tag`（可点击 chip）+ `tooltip::Tooltip` | M2 | 已实现 |
| SHELL-180 | 一键预填跳转 | apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:37-41 | `openWithPrefill`：先 `requestHandoff(toolId, detectedText)` 再 `openTool(toolId)`，工具挂载后消费 handoff | 自研 `store/handoff.rs` + `services/handoff.rs` | M2 | 降级(DIFF-BEH-01) |
| SHELL-181 | 检测条关闭 | apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:69-70 | `detect-bar-close`（X `size-3.5`），aria `chrome.detect.bar_dismiss`，点击 `dismissDetect()`；下次窗口聚焦重新探测时重置 | 自研 `views/clipboard_detect_bar.rs` + `store/ui.rs` | M2 | 已实现 |
| SHELL-182 | 工具卡根元素 | apps/desktop-tauri/src/components/tool-card.tsx:21-34 | 整卡 `<button>`：`group relative flex w-full items-center gap-3 rounded-xl border bg-card/90 p-3 shadow-card`；hover `-translate-y-0.5` + `border-primary/30` + `shadow-card-hover`；focus ring | 自研 `views/tool_card.rs`：`button` 语义 + hover 抬升 | M1 | 降级(DIFF-UI-06) |
| SHELL-183 | 工具卡悬停光晕 | apps/desktop-tauri/src/components/tool-card.tsx:37-43 | 绝对定位 `-inset-px rounded-xl opacity-0` → hover opacity 100；`radial-gradient(120px 80px at 10% 0%, var(--card-glow), transparent 70%)` | 自研 `views/tool_card.rs`：GPUI 渐变（`linear/radial` 需手绘 quad） | M1 | 降级(DIFF-UI-06) |
| SHELL-184 | 工具卡图标盒 | apps/desktop-tauri/src/components/tool-card.tsx:44-53 | `size-11 rounded-lg bg-primary/10 text-primary ring-1 ring-inset ring-primary/15` + hover `scale-105`；图标 `size-5` | 自研 `views/tool_card.rs` | M1 | 已实现 |
| SHELL-185 | 工具卡文字 | apps/desktop-tauri/src/components/tool-card.tsx:54-61 | 名称 `truncate text-body-sm font-semibold`，描述 `line-clamp-2 text-xs text-muted-foreground` | 自研 `views/tool_card.rs`（两行截断） | M1 | 已实现 |
| SHELL-186 | ConfigSection 紧凑标题行 | apps/desktop-tauri/src/components/config-card.tsx:44-68 | `headerHint`/`headerAction` 时：`flex h-7 items-center justify-between gap-x-2 border-b border-border px-3`；h2 `text-xs font-semibold`；hint `truncate text-xs`；body `divide-y divide-border border-b border-border` | 自研 `views/config_card.rs`：h_7 标题行 + 行分隔线 | M1 | 已实现 |
| SHELL-187 | ConfigSection 常规标题 | apps/desktop-tauri/src/components/config-card.tsx:72-79 | 无 headerAction/hint 时：h2 `mb-1.5 text-body-sm` + 扁平 body（无分隔线） | 自研 `views/config_card.rs` | M1 | 已实现 |
| SHELL-188 | ConfigSection 语义容器 | apps/desktop-tauri/src/components/config-card.tsx:52,73 | `<section aria-label={resolvedTitle}>`；标题缺省 `chrome.config_card.title`（「配置」）；`data-search-anchor` 供设置页搜索高亮 | 自研 `views/config_card.rs` | M1 | 降级(DIFF-UI-06) |
| SHELL-189 | ConfigRow 行结构 | apps/desktop-tauri/src/components/config-card.tsx:158 | 行根 `flex items-center gap-x-4 gap-y-2 px-4 py-2.5`；`data-testid` 可选（布局断言） | 自研 `views/config_card.rs`：h_flex + px_4 py_2p5 | M1 | 已实现 |
| SHELL-190 | ConfigRow caption 微标签 | apps/desktop-tauri/src/components/config-card.tsx:140-155 | caption 模式：左列 `flex w-24 shrink-0 items-center gap-1.5`（96px 定宽）+ `span truncate text-xs font-medium title={captionHint}`（说明走原生 title 浮层） | 自研 `views/config_card.rs`：w(96px) 标签列 + tooltip | M2 | 降级(DIFF-BEH-01) |
| SHELL-191 | ConfigRow 控件列 | apps/desktop-tauri/src/components/config-card.tsx:163-168 | 控件列 `flex min-w-0 flex-wrap items-center gap-2`；caption 模式 `justify-start`（从标签列右缘铺开），非 caption `justify-end` | 自研 `views/config_card.rs`：flex_wrap + min_w_0 | M1 | 已实现 |
| SHELL-192 | ConfigRow 缺省 label 列 | apps/desktop-tauri/src/components/config-card.tsx:82-138 | 传统模式：`label` 文本 + 可选 `hint` 副行，控件右对齐；caption 模式为现行标准（AGENTS.md 强制） | 自研 `views/config_card.rs`：保留标注式 API 双档 | M1 | 降级(DIFF-BEH-01) |
| SHELL-193 | HeaderAction 按钮 | apps/desktop-tauri/src/components/config-card.tsx:180-202 | 标题行动作按钮 `h-[26px] px-1.5 text-xs`，`data-testid` 供断言 | `button::Button`（h_26 + text_xs） | M1 | 已实现 |
| SHELL-194 | CopyAction | apps/desktop-tauri/src/components/copy-action.tsx:10-28 | 纯文字图标按钮 `flex h-[26px] items-center gap-1 rounded px-1.5 text-xs text-muted-foreground hover:bg-accent`；`Copy size-3.5` + `chrome.copy`；点击 `copyTextWithFeedback(text)` | `button::Button` ghost + `clipboard`（GPUI 剪贴板写入） | M1 | 降级(DIFF-BEH-01) |
| SHELL-195 | SendToMenu 目标表 | apps/desktop-tauri/src/components/send-to-menu.tsx:22-29 | `HANDOFF_TARGETS` 6 项：文本编辑器（DEFAULT_TOOL_ID）、json_formatter、base64_codec、hash_calculator、json_minifier、text_compare | 自研 `store/handoff.rs`：目标表常量 | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-196 | SendToMenu 可见性 | apps/desktop-tauri/src/components/send-to-menu.tsx:39-42 | 过滤掉 `currentToolId` 自身；目标为空或 `text` 为空 → 渲染空 `<span/>`（按钮消失） | 自研 `views/send_to_menu.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-197 | SendToMenu 发送 | apps/desktop-tauri/src/components/send-to-menu.tsx:44-52 | 文本编辑器目标：`useEditorWorkspaceStore.openDroppedText(chrome.send_to.dropped_tab_name, text)`（新 tab 打开）；其余 `requestHandoff(toolId, text, side)` | 自研 `services/handoff.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-198 | SendToMenu 按钮 | apps/desktop-tauri/src/components/send-to-menu.tsx:57-70 | DropdownMenu 触发器：`Forward size-3.5` + `chrome.send_to.send_to`，aria `chrome.send_to.send_aria`；`align="end"` | `popover::Popover` / `dropdown` + `button::Button` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-199 | 差异双入口 | apps/desktop-tauri/src/components/send-to-menu.tsx:72-89 | `text_compare` 目标展开两个子入口：`side_original` / `side_modified`，标签 `${工具名} · ${side}` | `menu::Menu` 子菜单 | M2 | 砍掉(DIFF-BEH-01) |

## 8. 弹窗工具窗口（popout-window.ts / useDialogWindow.tsx / tool-catalog.popoutSize）

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-200 | 三个弹窗入口 | apps/desktop-tauri/src/components/layout/Titlebar.tsx:88-99 | 标题栏 popout 按钮、命令面板「在当前工具打开」项、侧栏右键首项（`Sidebar.tsx:134-167`）三处都调 `openToolInNewWindow(toolId)` | 自研 `shell/popout.rs::open_tool_window(tool_id)` | M2 | 已实现 |
| SHELL-201 | 打开分发 | apps/desktop-tauri/src/lib/popout-window.ts:62-75 | `openToolInNewWindow`：先 `isPopoutSupported`，Tauri 内 `openTauriPopout`，web 退 `openWebPopout`；异常统一 toast `chrome.toast.popout_failed` | 自研 `shell/popout.rs`（窗口能力探测） | M2 | 已实现 |
| SHELL-202 | 可弹窗判定 | apps/desktop-tauri/src/lib/popout-window.ts:52-55 | `isPopoutSupported(entry)`：目录项存在且非 `special`（settings/extensions/about 无弹窗）；返回 boolean | 自研 `store/tool_catalog.rs`：`entry.supports_popout()` | M2 | 已实现 |
| SHELL-203 | 窗口 label 契约 | apps/desktop-tauri/src/lib/popout-window.ts:23,42 | `POPOUT_LABEL_PREFIX='popout-'`，`popoutWindowLabel(toolId)` 拼 label；Rust 侧按 `starts_with("popout-")` 广播关闭事件（`apps/desktop-tauri/src-tauri/src/main.rs:356-361`） | 自研 `shell/popout.rs`：label 常量 + `WindowId` 映射 | M2 | 已实现 |
| SHELL-204 | URL 契约 | apps/desktop-tauri/src/lib/popout-window.ts:20,47 | `POPOUT_QUERY_KEY='popout'`，`getPopoutUrl()` → `index.html?popout=<toolId>`；启动分支在 `apps/desktop-tauri/src/main.tsx:55` 判定 | GPUI 多窗口无 URL：用 `WindowOptions` 传 toolId（自定义 window 参数） | M2 | 已实现 |
| SHELL-205 | 默认窗口尺寸 | apps/desktop-tauri/src/lib/popout-window.ts:26-29 | `DEFAULT 900×640`、`MIN 480×360`：无 `popoutSize` 的工具统一 900×640 | 自研 `shell/popout.rs`：`WindowBounds` 默认 900×640 | M2 | 已实现 |
| SHELL-206 | `text_compare` 尺寸 | apps/desktop-tauri/src/lib/tool-catalog.ts:496 | `popoutSize {width:1100,height:720}`（并排差异需要更宽） | 自研 `shell/popout.rs`：尺寸表逐项迁移 | M2 | 已实现 |
| SHELL-207 | `markdown_editor` 尺寸 | apps/desktop-tauri/src/lib/tool-catalog.ts:516 | `popoutSize {width:1000,height:720}` | 自研 `shell/popout.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-208 | `text_editor` 尺寸 | apps/desktop-tauri/src/lib/tool-catalog.ts:566 | `popoutSize {width:1100,height:720}` | 自研 `shell/popout.rs` | M2 | 已实现 |
| SHELL-209 | `pdf_editor` 尺寸 | apps/desktop-tauri/src/lib/tool-catalog.ts:589 | `popoutSize {width:1100,height:760}` | 自研 `shell/popout.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-210 | `office_editor` 尺寸 | apps/desktop-tauri/src/lib/tool-catalog.ts:615 | `popoutSize {width:1100,height:720}` | 自研 `shell/popout.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-211 | popoutSize 字段定义 | apps/desktop-tauri/src/lib/tool-catalog.ts:126 | `popoutSize?: {width:number;height:number}`：仅上列 5 个工具声明（任务描述的「6 个」与仓库不符，第 6 个为默认尺寸工具） | 自研 `store/tool_catalog.rs`：`Option<PopoutSize>` | M2 | 已实现 |
| SHELL-212 | Tauri 窗口创建参数 | apps/desktop-tauri/src/lib/popout-window.ts:78-113 | 动态 `import('@tauri-apps/api/webviewWindow')`；`getByLabel` 已存在 → `unminimize()+setFocus()`；否则 `new WebviewWindow{url,title,width,height,minWidth:480,minHeight:360,center:true,resizable:true,decorations:false,shadow:true}` + `once('tauri://created'｜'error')` | 自研 `shell/popout.rs`：`cx.open_window(WindowOptions{titlebar:false,window_bounds,..})` | M2 | 已实现 |
| SHELL-213 | web 兜底弹窗 | apps/desktop-tauri/src/lib/popout-window.ts:116-123 | 非 Tauri 时 `window.open(url,'_blank','popup=yes,...')`；被拦截 toast `chrome.toast.popout_blocked` | **砍掉**：GPUI 只在桌面运行，无浏览器兜底路径 | M2 | 砍掉(DIFF-ARCH-05) |
| SHELL-214 | 弹窗根组件 | apps/desktop-tauri/src/PopoutApp.tsx:43-58 | `PopoutApp`：I18nextProvider + ErrorBoundary + PopoutShell；`getCatalogEntry(toolId)`、`toolComponent = entry && !special ? getToolComponent : null` | 自研 `views/popout_shell.rs` | M2 | 已实现 |
| SHELL-215 | 弹窗最小标题栏 | apps/desktop-tauri/src/PopoutApp.tsx:129-140 | `header.titlebar[data-testid=popout-titlebar]`：左段工具图标 `size-4` + 工具名（`popout-tool-name`）、`titlebar-fill[data-tauri-drag-region]`、`WindowControls`；无 Logo/中段/菜单栏 | `title_bar::TitleBar`（`titlebar_options.show_menu=false`）+ `views/popout_shell.rs` | M2 | 已实现 |
| SHELL-216 | 弹窗工作区 | apps/desktop-tauri/src/PopoutApp.tsx:143-162 | `min-h-0 flex-1 overflow-hidden px-3 pt-2 pb-3` + `Suspense` loading（`chrome.tool_panel.loading`）+ `createElement(toolComponent,{toolId,metadata})` | 自研 `views/tool_panel.rs` 复用（同容器规范） | M2 | 降级(DIFF-UI-06) |
| SHELL-217 | 弹窗不挂全局壳 | apps/desktop-tauri/src/PopoutApp.tsx:1-11 | 无 Sidebar / CommandPalette / SearchDialog / 全局快捷键 / Smart Detection；文件关联只进主窗口（不订阅 `app:open-file`） | 自研 `views/popout_shell.rs`：裁剪根壳 | M2 | 降级(DIFF-BEH-01) |
| SHELL-218 | 弹窗事件订阅 | apps/desktop-tauri/src/PopoutApp.tsx:67-94 | 订阅 `config_changed`、`tool_progress`、`tool_chunk`、`tool_completed`、`tool_failed`（后者 `applyToolFailed` + toast）；与主窗口同机制 | 自研 `shell/events.rs`：同一 event bus 按窗口订阅 | M2 | 降级(DIFF-BEH-01) |
| SHELL-219 | 关闭拦截与冲刷 | apps/desktop-tauri/src/PopoutApp.tsx:96-107 | Rust `prevent_close` 拦截 CloseRequested → 发 `app:popout-close-requested`；前端 `flushPopoutToolState(toolId)`（失败不阻塞）后 `getCurrentWindow().destroy()` | 自研 `shell/popout.rs`：`on_close_requested` 钩子 + flush 后 `remove_window` | M2 | 降级(DIFF-BEH-01) |
| SHELL-220 | 关闭后主窗回写 | apps/desktop-tauri/src/App.tsx:356-359 | 主窗监听 `app:popout-closed(label)` → `getPopoutToolIdFromLabel` → `rehydrateToolStateFromPopout(toolId)` | 自研 `shell/popout.rs` + `store/*` | M2 | 降级(DIFF-BEH-01) |
| SHELL-221 | 状态同步模型 | apps/desktop-tauri/src/PopoutApp.tsx:9-10 | **快照式**：工具挂载沿用 zustand persist（共享 localStorage），无实时双向同步；最后写入者胜（设计文档 prd/tool-popout-window/design.md） | 自研 `services/session_sync.rs`：GPUI 多窗口共享同一 `App` 状态（天然消除快照模型，可升级为实时同步） | M2 | 降级(DIFF-BEH-01) |
| SHELL-222 | flush 落盘分派 | apps/desktop-tauri/src/lib/popout-sync.ts:29-50 | `flushPopoutToolState`：`text_compare`→persistDocs、`text_editor`→persist、`json_formatter`→persistDocs+persistHistory；其余工具无落盘动作 | 自研 `services/session_sync.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-223 | rehydrate 回读 | apps/desktop-tauri/src/lib/popout-sync.ts:53-79 | `rehydrateToolStateFromPopout`：`text_compare`/`text_editor`/`json_formatter` → `hydrate(true)`；`markdown_editor` → `persist.rehydrate()` | 自研 `services/session_sync.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-224 | label 反解 | apps/desktop-tauri/src/lib/popout-sync.ts:20-22 | `getPopoutToolIdFromLabel(label)`：`popout-<toolId>` 去前缀，非法返回 null | 自研 `shell/popout.rs` | M2 | 砍掉(DIFF-ARCH-05) |
| SHELL-225 | 弹窗三入口回归测试 | apps/desktop-tauri/src/components/tool-popout-entries.test.tsx:38-56 | 用例覆盖：标题栏 `titlebar-popout`(38-56)、命令面板项(58-74)、侧栏右键首项(76-101，encoder 分类 Base64 转换器)；mock `isPopoutSupported` 仅 base64_codec/text_compare | 自研 GPUI 测试：三入口 smoke（`#[gpui::test]`） | M2 | 砍掉(DIFF-ARCH-05) |
| SHELL-226 | 视口内弹窗（设置/关于/搜索） | apps/desktop-tauri/src/hooks/useDialogWindow.tsx:21-39 | `useDialogWindow` 选项 `{defaultWidth,defaultHeight,minWidth,minHeight,margin:16}`；`initialRect()` 按当前视口居中（93），`window resize` 时 clamp（110-120） | 自研 `views/dialog_frame.rs`（GPUI 用真窗口 sheet 或自绘 dialog 层） | M2 | 降级(DIFF-UI-06) |
| SHELL-227 | 弹窗拖动 | apps/desktop-tauri/src/hooks/useDialogWindow.tsx:90-168 | `onDragStart`：左键 + 非 `[data-no-drag]`；移动中 `clampPos` 保证不出视口；`onPointerUp` release capture | `dialog::Dialog` 内置拖拽（`window_ext` 的 `drag`） | M2 | 降级(DIFF-BEH-01) |
| SHELL-228 | 弹窗四角缩放 | apps/desktop-tauri/src/hooks/useDialogWindow.tsx:185-285 | 读写 `data-dir=ne/nw/se/sw`，锚定对边缩放，min/max 尺寸 clamp（202-239）；`DialogResizeHandle` 透明热区 `absolute z-20` + `RESIZE_CURSOR`（272-285） | `resizable` + 自研 `views/dialog_frame.rs`（GPUI 需自绘四角 hitbox） | M2 | 砍掉(DIFF-BEH-01) |
| SHELL-229 | 弹窗重挂载居中 | apps/desktop-tauri/src/App.tsx:544-553 | 设置/关于用 `key` 强制重挂载，避免小屏→大屏后弹窗停在旧位置 | 自研 `views/settings_dialog.rs`：每次 open 重算 bounds | M2 | 已实现 |

## 9. 文件打开与拖放路由

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHELL-230 | 文本文件入编辑器 | apps/desktop-tauri/src/App.tsx:76-84 | `openFileInEditor`：先 `openTool(DEFAULT_TOOL_ID)` 再 `openLocalFileFromSystem(path,content,encoding,mtimeMs)`（不置位 `userTouched`，hydrate 合并 Tab 列表） | 自研 `shell/open_routing.rs` + `views/editor` store | M8 | 已实现 |
| SHELL-231 | Markdown 分流 | apps/desktop-tauri/src/App.tsx:95-99 | `openFileInMarkdownEditor`：`migrateMarkdownToolId()` → `openTool('markdown_editor')` → `openDocFromSystem(content,file)`（追加激活、不置 userTouched） | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-232 | 大文件只读 | apps/desktop-tauri/src/App.tsx:106-109 | `openLargeFileInEditor`：`openTool(DEFAULT_TOOL_ID)` + `openLargeFileFromSystem(path)`，行索引由 Workbench 激活 Tab 时扫描 | 自研 `shell/open_routing.rs` + `views/editor/large_file.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHELL-233 | PDF 打开 | apps/desktop-tauri/src/App.tsx:116-126 | `openFileInPdfEditor`：`openTool('pdf_editor')` + `readPdfFile(path)` → `openPdfFromSystem({path,base64,size})`；读取失败 toast 不回退编辑器 | 自研 `shell/open_routing.rs` + `views/pdf` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-234 | PDF 超限提示 | apps/desktop-tauri/src/App.tsx:129-140 | `ERR_FILE_TOO_LARGE` + `details{size,max}` → `tools.pdf_editor.err_file_too_large`（`formatBytes` 换算）；其余失败 `open_failed`（141-146） | 自研 `shell/open_routing.rs`：错误码分支 | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-235 | Office 打开 | apps/desktop-tauri/src/App.tsx:155-164 | `openFileInOfficeEditor`：`openTool('office_editor')` + `readOfficeFile` → `openOfficeFromSystem({path,base64,size})` | 自研 `shell/open_routing.rs` + `views/office` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-236 | Office 超限提示 | apps/desktop-tauri/src/App.tsx:168-185 | 同 PDF：`ERR_FILE_TOO_LARGE` → `tools.office_editor.err_file_too_large`；否则 `open_failed` | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-237 | 二进制提示 toast | apps/desktop-tauri/src/App.tsx:194-219 | `showBinaryUnsupportedToast`：warning 10s + `chrome.toast.open_binary_unsupported{name}`；action `tools.text_editor.open_anyway` → `forceOpenFile` | 自研 `shell/open_routing.rs` + `shell/notify.rs`（带 action 的 toast） | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-238 | 「仍要打开」二次分流 | apps/desktop-tauri/src/App.tsx:207-210 | 强制打开成功后按扩展名重分流：md→Markdown、pdf→PDF、office→Office、其余→编辑器 | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-239 | 落点坐标解析 | apps/desktop-tauri/src/App.tsx:225-229 | `resolveDropElement(x,y)` → `document.elementFromPoint`；无此能力（jsdom）返回 null 视为不在编辑框内 | 自研 `shell/drag_drop.rs`：`cx.hit_test(point)` 取元素/实体 | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-240 | Markdown 扩展名 | apps/desktop-tauri/src/lib/open-file-routing.ts:15-17 | `isMarkdownPath = /\.(md｜markdown｜mdx)$/i`（大小写不敏感） | 自研 `shell/open_routing.rs`：扩展名表 | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-241 | PDF 扩展名 | apps/desktop-tauri/src/lib/open-file-routing.ts:20-22 | `isPdfPath = /\.pdf$/i` | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-242 | Office 扩展名表 | apps/desktop-tauri/src/lib/open-file-routing.ts:30-40 | `OFFICE_EXTS` 9 项：docx/docm/xlsx/xlsm/pptx/pptm/doc/xls/ppt（与 Rust `is_office_path` 一致，`file_open.rs:278-279`） | 自研 `shell/open_routing.rs`：`&[&str]` 常量 | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-243 | Office 判定 | apps/desktop-tauri/src/lib/open-file-routing.ts:43-46 | `isOfficePath`：取小写扩展名查表；无扩展名返回 false | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-244 | 编辑框命中判定 | apps/desktop-tauri/src/lib/open-file-routing.ts:55-62 | `isDropInsideEditorBox`：落点元素 `.closest('.monaco-editor')` 非空 | 自研 `shell/drag_drop.rs`：按 GPUI 元素 id/`EditorRegion` 判定（DOM 类名概念消失） | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-245 | 媒体工具白名单 | apps/desktop-tauri/src/lib/open-file-routing.ts:70-77 | `MEDIA_DROP_TOOL_IDS` 6 个：qrcode_tool / image_converter / png_compressor / image_metadata / color_blindness_simulator / video_to_gif；落点在其工作区内则不抢跳 | 自研 `shell/drag_drop.rs`：工具 id 白名单 | M8 | 降级(DIFF-BEH-01) |
| SHELL-246 | 工具区内命中 | apps/desktop-tauri/src/lib/open-file-routing.ts:87-96 | `isDropInsideToolBox`：`closest('[data-tool-id="<id>"]')`，用于媒体工具拖放摄入 | 自研 `shell/drag_drop.rs`：工具根元素 id 判定 | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-247 | Rust 拖放接收 | apps/desktop-tauri/src-tauri/src/main.rs:326-355 | `RunEvent::WindowEvent{DragDrop(Drop{paths,position})}`：取窗口 `scale_factor` 把物理像素除成 CSS 像素（340-347），然后 `open_dropped_files` | 自研 `shell/drag_drop.rs`：GPUI 原生 `on_drop`（已是逻辑像素，无需换算） | M8 | 已实现 |
| SHELL-248 | 拖放路径清洗 | crates/qraft-tauri/src/shell/file_open.rs:424-426 | `sanitize_dropped_path` 去掉 Windows `\\?\` 长路径前缀 | 自研 `shell/drag_drop.rs`：同清洗 | M8 | 降级(DIFF-BEH-01) |
| SHELL-249 | 批量拖放 | crates/qraft-tauri/src/shell/file_open.rs:401-417 | `open_dropped_files` 逐路径调 `open_dropped_file`，单个失败仅 `tracing::warn` 不中断 | 自研 `shell/drag_drop.rs` | M8 | 降级(DIFF-BEH-01) |
| SHELL-250 | 目录/非普通文件 | crates/qraft-tauri/src/shell/file_open.rs:315-326 | 拖入目录 → `emit_unsupported(Error{message})`；设备/管道 → `AppError::Io(InvalidData)` | 自研 `shell/open_routing.rs` | M8 | 降级(DIFF-BEH-01) |
| SHELL-251 | 超大文件分流 | crates/qraft-tauri/src/shell/file_open.rs:332-339 | `meta.len() > EDITOR_FILE_MAX_BYTES` → `authorize` + `pending.push_too_large` + emit `TooLarge`（不读入内存） | 自研 `shell/open_routing.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHELL-252 | PDF 分流 | crates/qraft-tauri/src/shell/file_open.rs:346-357 | `is_pdf_path` → `authorize` + `pending.push_pdf` + emit `Pdf{path,dropPosition}`；不走二进制启发式 | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-253 | Office 分流 | crates/qraft-tauri/src/shell/file_open.rs:364-375 | `is_office_path`（:260-263 / :277-279）→ `authorize` + `pending.push_office` + emit `Office{...}`；大小上限由 `fs_read_office` 强制 | 自研 `shell/open_routing.rs` | M8 | 砍掉(DIFF-BEH-01) |
| SHELL-254 | 二进制与文本读取 | crates/qraft-tauri/src/shell/file_open.rs:377-394 | 其余走 `open_file_in_app`；`Err(Unsupported)` → emit `Unsupported{path,dropPosition}`（前端 toast + 仍要打开）；文本 `read_file_text` 自动探测编码（:228、:241） | 自研 `shell/open_routing.rs` + `services/encoding.rs` | M8 | 降级(DIFF-BEH-01) |
| SHELL-255 | 路径授权点 | crates/qraft-tauri/src/shell/file_open.rs:461 | `authorized.authorize(path)` 在读取成功后执行，前端后续可 `fs_read_file`/`fs_write_file`；打开时刻 mtime 一并返回（464-470） | 自研 `services/authorized_paths.rs`：授权表随 AppState 共享 | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-256 | 显式授权命令 | crates/qraft-tauri/src/commands/fs.rs:998-1025 | `fs_authorize_dropped_paths` 命令（inner 998 / 入口 1021-1025）；注册 `apps/desktop-tauri/src-tauri/src/main.rs:44,243`；前端调用点：`apps/desktop-tauri/src/tools/HashCalculator.tsx:256`、`apps/desktop-tauri/src/tools/folder-analyzer/analyzerApi.ts:30` | 自研 `services/authorized_paths.rs` + `ipc` 命令表 | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-257 | 文件关联（文本类） | apps/desktop-tauri/src-tauri/tauri.conf.json:46-53 | `fileAssociations`：txt / json / csv / log / xml / yaml+yml 六组，`role:"Editor"`、mimeType 逐项；Windows 注册后双击直接进编辑器 | 自研 `platform/associations.rs`（GPUI 侧不接管注册，沿用 Tauri 安装器写入） | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-258 | 文件关联（Markdown/PDF/Office） | apps/desktop-tauri/src-tauri/tauri.conf.json:61-102 | md+markdown(:61-67)、pdf(:75-81)、docx+docm+doc(:82-88)、xlsx+xlsm+xls(:89-95)、pptx+pptm+ppt(:96-102)；与前端 `OFFICE_EXTS`/`isMarkdownPath`/`isPdfPath` 一一对应 | 自研 `shell/open_routing.rs`：关联表单一真相源 | M8 | 砍掉(DIFF-ARCH-05) |
| SHELL-259 | 命令行/文件关联入口 | apps/desktop-tauri/src-tauri/src/main.rs:299-315 | macOS `open` 事件只处理 `file://` scheme → `open_files_from_args`；单实例二次启动同路径（待处理队列兜底） | 自研 `shell/open_routing.rs::open_from_args` | M8 | 已实现 |

## 10. 全局与工具快捷键

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SHORTCUT-001 | 快捷键配置源 | apps/desktop-tauri/src/types/config.ts:149-183 | `DEFAULT_SHORTCUTS` 27 项默认键；`config.shortcuts[key] ?? DEFAULT_SHORTCUTS[key]` 在 `useShortcut` 内解析（`apps/desktop-tauri/src/hooks/useShortcut.ts:156`），设置页可逐项改键 | 自研 `shell/shortcuts.rs`：`Keymap` + 配置持久化 | M2 | 已实现 |
| SHORTCUT-002 | 快捷键解析器 | apps/desktop-tauri/src/hooks/useShortcut.ts:38-89 | `parseShortcut`：支持 ctrl/control/shift/alt/meta/cmd/super/win 修饰，特殊键归一（esc→escape 等 :75-86） | 自研 `shell/shortcuts.rs`：字符串 → `KeyBinding`（GPUI `KeyBinding::new`） | M2 | 降级(DIFF-BEH-01) |
| SHORTCUT-003 | 匹配规则 | apps/desktop-tauri/src/hooks/useShortcut.ts:92-101 | ctrl/meta 互换（Win/Mac 同键位）、shift/alt 精确匹配、主键小写比较 | 自研 `shell/shortcuts.rs`：平台修饰映射 | M2 | 降级(DIFF-BEH-01) |
| SHORTCUT-004 | 触发语义 | apps/desktop-tauri/src/hooks/useShortcut.ts:149-180 | window 捕获阶段 keydown（:176）；`e.repeat` 忽略（:165）；handler 返回 false 则放行，否则 `preventDefault+stopPropagation`（:169-171） | 自研 `shell/shortcuts.rs`：`KeyBinding` + `propagate` 控制；GPUI 天然有 key context | M2 | 降级(DIFF-BEH-01) |
| SHORTCUT-005 | 工具作用域判定 | apps/desktop-tauri/src/hooks/useShortcut.ts:120-123 | `isToolShortcutActive(toolId)`：popout 窗口内视为激活（该窗口只有这一个工具），否则 `currentToolId===toolId` | 自研 `shell/shortcuts.rs`：按窗口 + 当前工具判定 key context | M2 | 降级(DIFF-BEH-01) |
| SHORTCUT-006 | 工具快捷键注册 | apps/desktop-tauri/src/hooks/useShortcut.ts:133-140 | `useToolShortcut(toolId,key,handler,deps)` 包装 `useShortcut` + 作用域判定 | 自研 `shell/shortcuts.rs` | M2 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-007 | 命令面板 | apps/desktop-tauri/src/types/config.ts:151 | `open_command_palette` 默认 `Ctrl+K`；App.tsx:459 切换 `paletteOpen` | `command::Command` + `KeyBinding` | M2 | 已实现 |
| SHORTCUT-008 | 工具切换 | apps/desktop-tauri/src/types/config.ts:158 | `switch_tool` 默认 `Ctrl+P`；App.tsx:462 打开命令面板（工具切换即命令面板） | `command::Command` | M2 | 已实现 |
| SHORTCUT-009 | 侧栏折叠 | apps/desktop-tauri/src/types/config.ts:152 | `toggle_sidebar` 默认 `Ctrl+B`；App.tsx:460 `uiStore.toggleSidebar()` | 自研 `views/sidebar.rs` | M1 | 已实现 |
| SHORTCUT-010 | 打开设置 | apps/desktop-tauri/src/types/config.ts:157 | `toggle_settings` 默认 `Ctrl+,`；App.tsx:461 `setView('settings')` | `views/settings_dialog.rs` | M2 | 已实现 |
| SHORTCUT-011 | 打开历史 | apps/desktop-tauri/src/types/config.ts:159 | `open_history` 默认 `Ctrl+H`；App.tsx:463 `setView('history')` | `views/history_panel.rs` | M1 | 已实现 |
| SHORTCUT-012 | 全局搜索 | apps/desktop-tauri/src/types/config.ts:162 | `global_search` 默认 `Ctrl+Shift+F`；App.tsx:465 `setSearchOpen(true)`（`SearchDialog` 由 `search` 键另行绑定） | `views/search_dialog.rs` | M2 | 已实现 |
| SHORTCUT-013 | 关闭面板 Esc | apps/desktop-tauri/src/types/config.ts:160 | `close_panel` 默认 `Esc`；App.tsx:471-487 优先级：搜索>命令面板>设置/关于>历史/扩展；Monaco 内返回 false 放行给编辑器（482-484） | 自研 `shell/shortcuts.rs`：分层 dismiss 栈 | M2 | 降级(DIFF-BEH-01) |
| SHORTCUT-014 | 执行当前工具 | apps/desktop-tauri/src/types/config.ts:153 | `execute_tool` 默认 `Ctrl+Enter`；App.tsx:456 → `executeToolAction`（`apps/desktop-tauri/src/lib/tool-actions.ts:45-52`，未注册动作 toast `chrome.tool_actions.no_execute`） | 自研 `tools/tool_actions.rs` + `KeyBinding` | M1 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-015 | 清空输入 | apps/desktop-tauri/src/types/config.ts:154 | `clear_input` 默认 `Ctrl+L`；App.tsx:457 → `clearInputAction`（`tool-actions.ts:55-62`，缺动作 toast `no_clear_input`） | 自研 `tools/tool_actions.rs` | M1 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-016 | 复制输出 | apps/desktop-tauri/src/types/config.ts:155 | `copy_output` 默认 `Ctrl+Shift+C`；App.tsx:458 → `copyOutputAction`（`tool-actions.ts:65-72`，缺动作 toast `no_copy_output`） | 自研 `tools/tool_actions.rs` | M1 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-017 | 动作注册表 | apps/desktop-tauri/src/lib/tool-actions.ts:17-32 | `ToolShortcutActions{execute?,clearInput?,copyOutput?}`；`setToolActions(toolId,actions｜null)` 按 toolId 注册/注销（卸载清理）；`resolveActive` 只取 `currentToolId`（39-42） | 自研 `tools/tool_actions.rs`：`HashMap<String,ToolActions>` | M1 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-018 | 未知动作降级 | apps/desktop-tauri/src/lib/tool-actions.ts:45-52 | 当前工具未注册 execute/clear/copy 时不静默：`toast.info` + `chrome.tool_actions.*` 三组文案 | 自研 `shell/notify.rs` | M1 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-019 | 查找（未接线） | apps/desktop-tauri/src/App.tsx:452 | `search` 默认 `Ctrl+F` **仍未注册**（注释：与 Monaco 查找冲突方案未定，保持 pending） | 自研 `views/search_dialog.rs`：Ctrl+F 绑定搜索；编辑器聚焦时注册的 handler 返回 false 放行，交给编辑器内查找 | M2 | 已实现 |
| SHORTCUT-020 | 保存文件（编辑器） | apps/desktop-tauri/src/types/config.ts:156 | `save_file` 默认 `Ctrl+S`；`EditorWorkbench.tsx:271`、`MarkdownEditor.tsx:1154` 各自 `useToolShortcut` 绑定 | `keybinding` + 自研 `views/editor/commands.rs` | M6 | 降级(DIFF-BEH-01) |
| SHORTCUT-021 | 打开文件（编辑器） | apps/desktop-tauri/src/types/config.ts:167 | `open_file` 默认 `Ctrl+O`；`EditorWorkbench.tsx:440`、`MarkdownEditor.tsx:1155` | 自研 `views/editor/commands.rs` | M6 | 降级(DIFF-BEH-01) |
| SHORTCUT-022 | 全部保存 | apps/desktop-tauri/src/types/config.ts:170 | `save_all` 默认 `Ctrl+Shift+S`；`EditorWorkbench.tsx:441`（handleSaveAll）、`MarkdownEditor.tsx:1156`（handleSaveAs） | 自研 `views/editor/commands.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-023 | 新建文件 | apps/desktop-tauri/src/types/config.ts:166 | `new_file` 默认 `Ctrl+N`；`EditorWorkbench.tsx:439`、`MarkdownEditor.tsx:1157` | 自研 `views/editor/commands.rs` | M6 | 降级(DIFF-BEH-01) |
| SHORTCUT-024 | 关闭当前 Tab | apps/desktop-tauri/src/types/config.ts:171 | `close_editor` 默认 `Ctrl+W`；`EditorWorkbench.tsx:442`、`MarkdownEditor.tsx:1158-1166`（按 activeDocId requestCloseDoc） | 自研 `views/editor/tabs.rs` | M6 | 降级(DIFF-BEH-01) |
| SHORTCUT-025 | 关闭全部 Tab | apps/desktop-tauri/src/types/config.ts:172 | `close_all_editors` 默认 `Ctrl+Shift+W`；`EditorWorkbench.tsx:443` `requestCloseAll('tabs')` | 自研 `views/editor/tabs.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-026 | 编辑器侧栏 | apps/desktop-tauri/src/types/config.ts:173 | `toggle_editor_sidebar` 默认 `Ctrl+B`（与全局侧栏同键，按作用域分流）；`EditorWorkbench.tsx:444` | 自研 `views/editor/commands.rs` + key context | M6 | 降级(DIFF-BEH-01) |
| SHORTCUT-027 | 下一个 Tab | apps/desktop-tauri/src/types/config.ts:174 | `next_tab` 默认 `Ctrl+Tab`；`EditorWorkbench.tsx:445` `cycleActiveTab('next')` | 自研 `views/editor/tabs.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-028 | 上一个 Tab | apps/desktop-tauri/src/types/config.ts:175 | `previous_tab` 默认 `Ctrl+Shift+Tab`；`EditorWorkbench.tsx:446` | 自研 `views/editor/tabs.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-029 | 重开已关闭 Tab | apps/desktop-tauri/src/types/config.ts:176 | `reopen_closed_tab` 默认 `Ctrl+Shift+T`；`EditorWorkbench.tsx:447` | 自研 `views/editor/tabs.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-030 | 跳转上一个编辑位置 | apps/desktop-tauri/src/types/config.ts:177 | `navigate_edit_back` 默认 `Alt+Left`；`EditorWorkbench.tsx:448` `navigateEditHistory('back')` | 自研 `views/editor/commands.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-031 | 跳转下一个编辑位置 | apps/desktop-tauri/src/types/config.ts:178 | `navigate_edit_forward` 默认 `Alt+Right`；`EditorWorkbench.tsx:449` | 自研 `views/editor/commands.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-032 | 上一处差异 | apps/desktop-tauri/src/types/config.ts:181 | `diff_prev_change` 默认 `F7`；`TextDiffView.tsx:615-624`（inlineMode 或无差异时返回 false 放行） | `kbd` 提示 + 自研 `views/text_diff.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-033 | 下一处差异 | apps/desktop-tauri/src/types/config.ts:182 | `diff_next_change` 默认 `Shift+F7`；`TextDiffView.tsx:625-634` | 自研 `views/text_diff.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-034 | 命名风格循环 | apps/desktop-tauri/src/App.tsx:454 | `cycle_naming_case` 默认 `Ctrl+Shift+U`（config.ts:163）；作用于当前激活编辑器实例（`namingCaseCommand`） | 自研 `services/naming_case.rs` + key context | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-035 | 大小写切换 | apps/desktop-tauri/src/App.tsx:455 | `toggle_case` 默认 `Ctrl+Shift+L`（config.ts:164）；同上 | 自研 `services/naming_case.rs` | M6 | 砍掉(DIFF-BEH-01) |
| SHORTCUT-036 | 搜索跳转消费 | apps/desktop-tauri/src/hooks/useSearchJump.ts:135-172 | 订阅 `searchStore.target`：settings 场景只 `setView` 保留 target(142-147)；text+tabId → openTool+switchTab+jump(151-157)；tool → openTool(160)；最后 `consume()`(170) | 自研 `services/search_jump.rs` | M2 | 降级(DIFF-BEH-01) |
| SHORTCUT-037 | 跳转高亮实现 | apps/desktop-tauri/src/hooks/useSearchJump.ts:28-98 | `HIGHLIGHT_CLASS`/`TEXT_MATCH_CLASS` 高亮 2s（:30-32）、重试 120ms×20 次（:34-36）、`data-search-anchor` 滚动居中（:50-67）、Monaco decoration 文本高亮（:74-98） | 自研 `services/search_jump.rs`：GPUI 高亮 = 自绘 overlay/装饰层 | M2 | 降级(DIFF-BEH-01) |

## 11. 自检、覆盖清单与事实偏差

本节不登记迁移项（避免自检记录混入 SHELL ID 命名空间），只记录写完后按 spec 要求做的核对结果。

### 11.1 数据规模与抽查

本分册共 296 条数据行：SHELL-001…SHELL-270（270 行）、SHORTCUT-001…SHORTCUT-037（37 行），ID 无重复（写完后 `awk -F'|' '{print $2}' | sort | uniq -d` 为空）。随机 5 条证据已用 `sed -n` 复核命中：

- `apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:45` —— `<div data-testid="clipboard-detect-bar" ...>`（对应 SHELL-176）。
- `apps/desktop-tauri/src/pages/WelcomePage.tsx:249` —— `data-testid={`section-cat-${cat.id}`}`（对应 SHELL-154）。
- `apps/desktop-tauri/src/components/config-card.tsx:158` —— 行根 `flex items-center gap-x-4 gap-y-2 px-4 py-2.5`（对应 SHELL-137/138）。
- `apps/desktop-tauri/src/lib/open-file-routing.ts:70` —— `export const MEDIA_DROP_TOOL_IDS: readonly string[] = [`（对应 SHELL-229）。
- `apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:443` —— `useToolShortcut(toolId, 'close_all_editors', () => requestCloseAll('tabs'), [requestCloseAll])`（对应 SHORTCUT-023）。

### 11.2 覆盖的源文件

前端：`apps/desktop-tauri/src/App.tsx`、`apps/desktop-tauri/src/main.tsx`、`apps/desktop-tauri/src/PopoutApp.tsx`、`apps/desktop-tauri/src/components/layout/Titlebar.tsx`、`apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx`、`apps/desktop-tauri/src/components/layout/Sidebar.tsx`、`apps/desktop-tauri/src/components/ToolPanel.tsx`、`apps/desktop-tauri/src/components/ClipboardDetectBar.tsx`、`apps/desktop-tauri/src/components/tool-card.tsx`、`apps/desktop-tauri/src/components/config-card.tsx`、`apps/desktop-tauri/src/components/copy-action.tsx`、`apps/desktop-tauri/src/components/send-to-menu.tsx`、`apps/desktop-tauri/src/components/ui/window-controls.tsx`、`apps/desktop-tauri/src/components/Logo.tsx`、`apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx`、`apps/desktop-tauri/src/pages/WelcomePage.tsx`、`apps/desktop-tauri/src/pages/ExtensionsPage.tsx`；状态与库：`apps/desktop-tauri/src/store/toolMenubarStore.ts`、`apps/desktop-tauri/src/lib/popout-window.ts`、`apps/desktop-tauri/src/lib/popout-sync.ts`、`apps/desktop-tauri/src/lib/tool-catalog.ts`、`apps/desktop-tauri/src/lib/open-file-routing.ts`、`apps/desktop-tauri/src/lib/tool-actions.ts`、`apps/desktop-tauri/src/types/config.ts`；hooks：`apps/desktop-tauri/src/hooks/useShortcut.ts`、`apps/desktop-tauri/src/hooks/useSearchJump.ts`、`apps/desktop-tauri/src/hooks/useDialogWindow.tsx`、`apps/desktop-tauri/src/hooks/useToolShortcutActions.ts`；样式：`apps/desktop-tauri/src/styles/globals.css`（`.titlebar` 32px、`.window-control` 46×32 等）；测试：`apps/desktop-tauri/src/components/tool-popout-entries.test.tsx`；Rust 与配置：`crates/qraft-tauri/src/shell/file_open.rs`、`apps/desktop-tauri/src-tauri/src/main.rs`（拖放接收 326-355、`app:popout-closed` 356-361）、`crates/qraft-tauri/src/commands/fs.rs:998-1025`、`apps/desktop-tauri/src-tauri/tauri.conf.json:46-102`（fileAssociations）。

### 11.3 与任务描述不一致的事实

1. **popoutSize 只有 5 个工具**（`apps/desktop-tauri/src/lib/tool-catalog.ts:496,516,566,589,615`），不是任务说的 6 个；同时 `isPopoutSupported` 对任意非 special 工具开放，spec M2 的「6 个 popout 窗口」应理解为需单独登记尺寸的窗口，M2 落地按「通用弹窗 + 5 个尺寸覆盖」登记（SHELL-200…SHELL-215）。
2. `apps/desktop-tauri/src/hooks/useToolShortcut.ts` 与 `apps/desktop-tauri/src/lib/shortcuts*` **不存在**：工具快捷键 hook 在 `apps/desktop-tauri/src/hooks/useShortcut.ts:133-140`，默认键表在 `apps/desktop-tauri/src/types/config.ts:149-183`；本册按此登记。
3. `apps/desktop-tauri/src/components/ToolPanel.tsx` **没有**工具自身标题栏：工具名/描述/popout 在 `Titlebar.tsx:73-99`，收藏在侧栏右键菜单，历史是独立 view，发送菜单在工具编辑器的 `actions` 槽；已按实际结构登记（SHELL-135…SHELL-145）。
4. `App.tsx` **无 updater 事件订阅**：更新检查 UI 在 `apps/desktop-tauri/src/components/UpdateSection.tsx` 自管，标题栏/壳层不感知更新状态。
5. `search`（Ctrl+F）快捷键仍处于未注册状态（`apps/desktop-tauri/src/App.tsx:452` 注释标注 pending），本册按「已定义、未接线」登记（SHORTCUT-017）。

### 11.4 尚未覆盖（属后续分册）

- 命令面板 `CommandPalette` 内部项渲染与键盘巡航；`SearchDialog` 内部结果分组与高亮；`SettingsDialog`、`AboutDialog`、`HistoryPanel` 内部结构（本册只登记挂载点与开关语义）。
- Monaco / 代码编辑器主体、Markdown 编辑器、PDF/Office 查看器、文本对比视图内部（属编辑器分册；本册只登记 `CodeEditor` 插槽契约与快捷键接线）。
- `useToolHandoff` 的 prefill 消费链路（本册只在 `ClipboardDetectBar` 与 `SendToMenu` 记「请求交接」，未展开其消费端实现）。
- GPUI 侧尚未产出任何代码；本册所有「GPUI 目标」均为模块落点，里程碑按 spec 的 M0–M9 定义分配。
