# Qraft GPUI 迁移 · UI 逐行平价台账

> 状态：`04-capability-decision-table.md` 已于 2026-12-04 经用户确认（CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 暂缓）；GPUI 本版范围 43 个工具，Tauri 基线 46 个。
> 编写日期：2026-12-03 · 基线 commit：`8395859`（branch `main`）
> 依据：`prd/gpui-migration/.spec.md`（列定义、ID 命名空间、里程碑、状态词、证据规则）。

## 这份台账是什么

把 Qraft 现有 Tauri v2 + React 壳层与 46 个工具（GPUI 本版范围 43）的**每一个可见子项**（视图、组件、对话框、菜单项、快捷键、状态位、持久化字段、i18n 片段）展开成一行，标注 `file:line` 证据、GPUI 目标模块/组件、里程碑与状态。M0–M9 每一批开工前从本台账取行，收工后回填状态；「已实现」必须同时有代码路径与无头测试/截图证据。

不允许「看起来像但点不动」：每行最终只能是 `已实现`（有证据）、`降级`（能力降级决策表已批准）、`砍掉`（同一决策表已批准）三者之一；`待实现` 只能存在于未开工批次。

## 怎么用

1. 开工批次：`rg '^\| (SHELL|DIA|TOOL-<toolId>)' 01-ui-parity-inventory.md` 取该批全部行。
2. 每行读证据列指向的源码（`sed -n '<line>p'`），按 GPUI 目标列落代码。
3. 收工：状态列改为 `已实现 / 降级 / 砍掉`，在差异登记表（`00-master-plan.md` §9）登记任何偏离，并跑：
   - `node scripts/check-gpui-ledger.mjs`（行数、ID、7 列、证据 file:line 存在性、46 工具覆盖（含砍掉行））
   - `node scripts/check-gpui-ledger.mjs --strict`（警告也当失败，CI 用）

## 覆盖度自检

| 分册 | 主题 | 台账行数 | 占比 | 状态分布 |
| --- | --- | --- | --- | --- |
| 01a-shell.md | 壳层与布局（SHELL / SHORTCUT） | 296 | 23.4% | 已实现 142 / 降级 73 / 砍掉 81 |
| 01b-shell.md | 壳层：对话框 / 状态 / 主题 / i18n / UI 原语（DIA / STATE / UI / THEME / I18N / SYS） | 352 | 27.8% | 已实现 211 / 降级 73 / 砍掉 68 |
| 01c-tools-1.md | 工具台账第 1 组（16 个工具） | 175 | 13.8% | 已实现 92 / 降级 80 / 砍掉 3 |
| 01d-tools-2.md | 工具台账第 2 组（16 个工具） | 211 | 16.7% | 已实现 133 / 降级 77 / 砍掉 1 |
| 01e-tools-3.md | 工具台账第 3 组（复杂 / 重资产工具，14 个） | 233 | 18.4% | 已实现 135 / 降级 96 / 砍掉 2 |
| **合计** |  | **1267** | 100% | 已实现 713 / 降级 399 / 砍掉 155 |

状态含义：`降级` = GPUI 侧以更弱但可用的形态交付（登记 DIFF 编号）；`砍掉` = GPUI 侧不交付（登记 CAP/DIFF 编号）；`已实现` = 已有代码路径。2026-12-05 收口轮已按 GPUI 实际代码逐行回填，零 `待实现`；2026-12-09 第十一轮 P2 清零后按 `check-gpui-ledger --strict` 重新校对本表。

> **2026-12-15 行级收口**：PDF 组本轮补齐表单填写、叠加标注与页面转图片，13 行由「砍掉(CAP-02)」改为「已实现（单文档）」、1 行改为降级；PDF 仅剩多文档/Tab 与可见页虚拟化按 CAP 保留。状态分布：已实现 660 / 降级 404 / 砍掉 203（第三十轮复核 14 行）。
>
> **2026-12-15 第三十一轮复核**：PDF 缩放交互（`TOOL-pdf_editor-025`）与保存/页码/缩放区（`-012`）转为已实现；Office xlsx 单元格编辑与规模限制（`TOOL-office_editor-014`）由「砍掉(CAP-03)」转为已实现，表格渲染行（`-013`）改记内联编辑，导出（`-015`）转为已实现。状态分布：已实现 664 / 降级 402 / 砍掉 201。
>
> **2026-12-15 第三十二轮复核**：PDF 标签栏/合并与打开按钮/多文档会话（`TOOL-pdf_editor-002/003/005`）与 Office 标签项/多文档会话（`TOOL-office_editor-002/005`）复核——多文档会话与可交互标签栏落地；PDF 多文档由 2 行转已实现、标签栏保留 DIFF；Office 2 行转已实现；所有「已实现（单文档）」改为「已实现」（每标签编辑态由快照保持）。第二轮补记：PDF/Office 标签补齐 Enter/Space 键盘切换、焦点环与关闭按钮键盘激活，PDF 额外支持中键关闭与脏关闭确认，Office 标签带「标题 · 大小」tooltip；同时修复 PDF 预览 canvas 缺 `top_0/left_0` 导致页面位图加载后标注坐标区域错位的问题（无头断言锁定 canvas ↔ 预览元素 bounds 一致）。第三轮补记：标签栏补齐 `TabList`/`Tab`/`aria-selected` 语义与激活标签自动滚入视野（`track_scroll` + `scroll_to_item`，PDF/Office 各 1 个 12 标签无头用例）；PDF/Office 标签项（`-002`）保留 DIFF：GPUI 全局滚动条常显（Tauri Tab 栏为 hover 细滚动条）且滚入为即时而非 8px 平滑动画。可见页虚拟化继续按 `CAP-02` 砍掉。状态分布不变：已实现 667 / 降级 403 / 砍掉 197。
>
> **2026-12-16 第三十三轮台账复核**：按当前 GPUI 源码逐项复核 35 条旧「砍掉」记录，33 条实际已实现（hash_calculator 文件流式/进度/取消/拖放/快捷键 handoff；gzip_codec 文件通道/拖放/处理/下载；regex_tester 单元测试/调试器/代码生成；xml_formatter 缩进/属性换行/快捷键；json_formatter 快捷键与持久化；json_minifier 与 timestamp_converter handoff；base64 快捷键与 handoff；uuid/html 快捷键；certificate ASN.1 折叠；folder_analyzer 单文件解析面板；color_converter 明暗梯度；text_editor 对比差异分组与 5 项大文件只读视图能力；office_editor 另存入口与会话内存语义），2 条降级（base64 二进制预览保留图片预览 + 下载卡，音频/视频/PDF 不可内嵌播放；office_editor 搜索锚点已进索引但点击仅打开工具不滚动定位）。剩余「砍掉」集中于 CAP-04 Markdown WYSIWYG/多文档、CAP-02 PDF 可见页虚拟化、CAP-03 Office 版式依赖形态、DIFF-ARCH-05 前后端分流/后端契约等。状态分布更新为：已实现 700 / 降级 405 / 砍掉 162。
>
> **2026-12-17 编辑器补齐复核**：文本编辑器 `TOOL-text_editor-019` 转为已实现（括号配对着色 / 吸顶滚动 / Minimap 及设置热更新）；Markdown `002/008` 转已实现（大纲、主题选择），`003/004/007/009/013/015` 按当前能力更新为降级并收窄差异。状态分布：已实现 703 / 降级 407 / 砍掉 157。
>
> **2026-12-17 第二轮（Markdown 工作区 + PDF 连续多页）**：Markdown `004/005/012/013`（标签右键菜单/重命名/关闭三选、路径栏、Tauri 同款状态栏、首次示例文档与光标选区缓存）与 PDF `013/023/024`（连续页 slot、页尺寸索引布局、可见页虚拟化与滚出释放）转已实现。状态分布：已实现 710 / 降级 401 / 砍掉 156（合计 1267；零待实现）。
>
> **2026-12-17 第三轮（输入交互 + 持久化 + 大小上限对齐）**：`TOOL-text_editor-007` 转为已实现（左栏「打开的编辑器」行接入原生拖放，`move_tab` 按显示序执行固定区约束，与 Tauri `reorderTabs` 一致）；`TOOL-pdf_editor-006` 转为已实现（读前 `metadata` 校验 100MB 上限 + 本地化 `err_file_too_large`）；Markdown 大纲宽度/显隐持久化到 `tool_prefs.markdown_editor_ui_v1`；Markdown 20MB / Office 100MB 上限对齐 Tauri；`.parts` 分册与组装脚本重新同步（此前 33 轮状态/封面仅在组装稿）。状态分布：已实现 712 / 降级 399 / 砍掉 156。
>
> **2026-12-29 第七十七轮复核**：文本编辑器 `TOOL-text_editor-020`（Markdown 三视图）由「砍掉(CAP-04)」转为已实现（第 76 轮落地）；新增 F2 重命名符号与参数提示能力行（见 `71-capability-ledger.md`）。状态分布：已实现 713 / 降级 399 / 砍掉 155。

### 里程碑分布

| 里程碑 | 台账行数 | 说明 |
| --- | --- | --- |
| M0 | 38 | 工程基座：crate、主题/i18n codegen、最小窗口、无头测试与截图工具链 |
| M1 | 264 | 壳层与导航：标题栏、菜单栏、侧栏、路由、欢迎/扩展页、面板外壳 |
| M2 | 232 | 浮层与检索：命令面板、搜索、历史、设置、关于、重命名、模态栈 |
| M3 | 214 | 简单工具（<250 行） |
| M4 | 116 | 中等工具（250–600 行） |
| M5 | 124 | 复杂工具（>600 行） |
| M6 | 84 | 编辑器与代码工作区（含 text_editor / diff / 查找替换） |
| M7 | 123 | 重资产与降级工具（PDF / Office / Markdown / 图像 / 视频） |
| M8 | 72 | 系统集成与发布 |
| M9 | 0 | 验收：全量对照、性能、回退演练 |

## 目录

- 1. 应用根、路由与全局事件（apps/desktop-tauri/src/App.tsx / apps/desktop-tauri/src/main.tsx）
- 2. 标题栏（Titlebar.tsx / window-controls.tsx / Logo.tsx / theme-mode-toggle.tsx）
- 3. 工具菜单栏（ToolMenuBar.tsx / toolMenubarStore.ts）
- 4. 侧栏（Sidebar.tsx）
- 5. 工具面板外壳（ToolPanel.tsx 及工具壳契约）
- 6. 欢迎页与扩展页（WelcomePage.tsx / ExtensionsPage.tsx）
- 7. 壳层组件（ClipboardDetectBar / tool-card / config-card / copy-action / send-to-menu）
- 8. 弹窗工具窗口（popout-window.ts / useDialogWindow.tsx / tool-catalog.popoutSize）
- 9. 文件打开与拖放路由
- 10. 全局与工具快捷键
- 11. 自检、覆盖清单与事实偏差
- 1. 命令面板（CommandPalette + QuickPick 壳 + fuzzy 匹配）
- 2. 搜索（SearchDialog + searchStore + search-index）
- 3. 历史（HistoryPanel + historyStore + ipc + Rust）
- 4. 设置（SettingsDialog + SettingsPanel + UpdateSection）
- 5. 关于（AboutDialog + changelog）
- 6. 重命名 / 错误边界 / Toast
- 7. 状态与持久化（7 个 store + hooks + keepalive）
- 8. UI 原语（apps/desktop-tauri/src/components/ui/，35 个 .tsx 组件 + 2 个 DOM 层 helper）
- 9. 主题与设计令牌（globals.css + color-theme + design-tokens + theme + fonts）
- 10. i18n（apps/desktop-tauri/src/i18n/ + 90 个工具片段 + en-locale-sweep）
- 11. 壳层系统集成可见行为（更新/剪贴板/外链/文件对话框/窗口/单实例）

## 阅读顺序与分册边界

- **01a 壳层与布局**：应用根/路由、标题栏、工具菜单栏、侧栏、工具面板外壳、欢迎页/扩展页、壳层组件、popout 窗口、文件打开与拖放、全局/工具快捷键。GPUI 侧对应 M1 与 M8。
- **01b 壳层浮层与基础设施**：命令面板、搜索、历史、设置、关于、重命名/错误边界/Toast、7 个 store 与持久化、35 个 UI 原语、主题 token 与 7 套 palette、i18n、系统集成可见行为。
- **01c/01d/01e 工具台账**：46 个工具按三组分工，逐工具记录配置区、主区分栏/编辑器、动作、状态提示、IPC 调用与独有交互；`text_editor` 为深挖行；`pdf_editor / office_editor / markdown_editor` 保留台账行但状态=砍掉(CAP-02/03/04)，本版不实现。
- 跨分册共享的 CodeEditor / ConfigSection / CopyAction / SendToMenu 契约在 01c 开头「跨工具前提」统一声明，其余分册引用不重复。


## 壳层与布局（SHELL / SHORTCUT）


> 依据 `prd/gpui-migration/.spec.md`。范围：应用根与路由、标题栏、工具菜单栏、侧栏、工具面板外壳、欢迎页/扩展页、壳层组件、弹窗工具窗口、文件打开与拖放路由、全局/工具快捷键。
> ID 命名空间：`SHELL-###`（结构与交互）、`SHORTCUT-###`（键位）。里程碑：M0 基座 / M1 壳层与导航 / M2 浮层与检索 / M6 编辑器 / M8 系统集成。
> 状态词：待实现 / 降级 / 砍掉（「已实现」仅后续批次回填时使用，本册不出现）。GPUI 目标一律落到 `gpui-component 0.11` 真实模块（`title_bar`、`sidebar`、`virtual_list`、`resizable`、`menu`、`kbd`、`tab`、`scroll`、`list`、`dialog`、`sheet`、`command`、`popover`、`tooltip`、`button`、`badge`、`input`、`theme`、`window_ext`、`dock`、`status_bar`、`tag`、`empty`、`skeleton`、`spinner`、`notification`、`clipboard`）或本仓库自研文件（`apps/desktop-gpui/src/...`）。
> 证据列均为真实行号（`grep -n` 定位后登记）；同一组件内共享样式块按块范围登记，块内子元素按锚点行登记。

### 1. 应用根、路由与全局事件（apps/desktop-tauri/src/App.tsx / apps/desktop-tauri/src/main.tsx）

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

### 2. 标题栏（Titlebar.tsx / window-controls.tsx / Logo.tsx / theme-mode-toggle.tsx）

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

### 3. 工具菜单栏（ToolMenuBar.tsx / toolMenubarStore.ts）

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

### 4. 侧栏（Sidebar.tsx）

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

### 5. 工具面板外壳（ToolPanel.tsx 及工具壳契约）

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

### 6. 欢迎页与扩展页（WelcomePage.tsx / ExtensionsPage.tsx）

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

### 7. 壳层组件（ClipboardDetectBar / tool-card / config-card / copy-action / send-to-menu）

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

### 8. 弹窗工具窗口（popout-window.ts / useDialogWindow.tsx / tool-catalog.popoutSize）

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

### 9. 文件打开与拖放路由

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

### 10. 全局与工具快捷键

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

### 11. 自检、覆盖清单与事实偏差

本节不登记迁移项（避免自检记录混入 SHELL ID 命名空间），只记录写完后按 spec 要求做的核对结果。

#### 11.1 数据规模与抽查

本分册共 296 条数据行：SHELL-001…SHELL-270（270 行）、SHORTCUT-001…SHORTCUT-037（37 行），ID 无重复（写完后 `awk -F'|' '{print $2}' | sort | uniq -d` 为空）。随机 5 条证据已用 `sed -n` 复核命中：

- `apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:45` —— `<div data-testid="clipboard-detect-bar" ...>`（对应 SHELL-176）。
- `apps/desktop-tauri/src/pages/WelcomePage.tsx:249` —— `data-testid={`section-cat-${cat.id}`}`（对应 SHELL-154）。
- `apps/desktop-tauri/src/components/config-card.tsx:158` —— 行根 `flex items-center gap-x-4 gap-y-2 px-4 py-2.5`（对应 SHELL-137/138）。
- `apps/desktop-tauri/src/lib/open-file-routing.ts:70` —— `export const MEDIA_DROP_TOOL_IDS: readonly string[] = [`（对应 SHELL-229）。
- `apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:443` —— `useToolShortcut(toolId, 'close_all_editors', () => requestCloseAll('tabs'), [requestCloseAll])`（对应 SHORTCUT-023）。

#### 11.2 覆盖的源文件

前端：`apps/desktop-tauri/src/App.tsx`、`apps/desktop-tauri/src/main.tsx`、`apps/desktop-tauri/src/PopoutApp.tsx`、`apps/desktop-tauri/src/components/layout/Titlebar.tsx`、`apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx`、`apps/desktop-tauri/src/components/layout/Sidebar.tsx`、`apps/desktop-tauri/src/components/ToolPanel.tsx`、`apps/desktop-tauri/src/components/ClipboardDetectBar.tsx`、`apps/desktop-tauri/src/components/tool-card.tsx`、`apps/desktop-tauri/src/components/config-card.tsx`、`apps/desktop-tauri/src/components/copy-action.tsx`、`apps/desktop-tauri/src/components/send-to-menu.tsx`、`apps/desktop-tauri/src/components/ui/window-controls.tsx`、`apps/desktop-tauri/src/components/Logo.tsx`、`apps/desktop-tauri/src/components/ui/theme-mode-toggle.tsx`、`apps/desktop-tauri/src/pages/WelcomePage.tsx`、`apps/desktop-tauri/src/pages/ExtensionsPage.tsx`；状态与库：`apps/desktop-tauri/src/store/toolMenubarStore.ts`、`apps/desktop-tauri/src/lib/popout-window.ts`、`apps/desktop-tauri/src/lib/popout-sync.ts`、`apps/desktop-tauri/src/lib/tool-catalog.ts`、`apps/desktop-tauri/src/lib/open-file-routing.ts`、`apps/desktop-tauri/src/lib/tool-actions.ts`、`apps/desktop-tauri/src/types/config.ts`；hooks：`apps/desktop-tauri/src/hooks/useShortcut.ts`、`apps/desktop-tauri/src/hooks/useSearchJump.ts`、`apps/desktop-tauri/src/hooks/useDialogWindow.tsx`、`apps/desktop-tauri/src/hooks/useToolShortcutActions.ts`；样式：`apps/desktop-tauri/src/styles/globals.css`（`.titlebar` 32px、`.window-control` 46×32 等）；测试：`apps/desktop-tauri/src/components/tool-popout-entries.test.tsx`；Rust 与配置：`crates/qraft-tauri/src/shell/file_open.rs`、`apps/desktop-tauri/src-tauri/src/main.rs`（拖放接收 326-355、`app:popout-closed` 356-361）、`crates/qraft-tauri/src/commands/fs.rs:998-1025`、`apps/desktop-tauri/src-tauri/tauri.conf.json:46-102`（fileAssociations）。

#### 11.3 与任务描述不一致的事实

1. **popoutSize 只有 5 个工具**（`apps/desktop-tauri/src/lib/tool-catalog.ts:496,516,566,589,615`），不是任务说的 6 个；同时 `isPopoutSupported` 对任意非 special 工具开放，spec M2 的「6 个 popout 窗口」应理解为需单独登记尺寸的窗口，M2 落地按「通用弹窗 + 5 个尺寸覆盖」登记（SHELL-200…SHELL-215）。
2. `apps/desktop-tauri/src/hooks/useToolShortcut.ts` 与 `apps/desktop-tauri/src/lib/shortcuts*` **不存在**：工具快捷键 hook 在 `apps/desktop-tauri/src/hooks/useShortcut.ts:133-140`，默认键表在 `apps/desktop-tauri/src/types/config.ts:149-183`；本册按此登记。
3. `apps/desktop-tauri/src/components/ToolPanel.tsx` **没有**工具自身标题栏：工具名/描述/popout 在 `Titlebar.tsx:73-99`，收藏在侧栏右键菜单，历史是独立 view，发送菜单在工具编辑器的 `actions` 槽；已按实际结构登记（SHELL-135…SHELL-145）。
4. `App.tsx` **无 updater 事件订阅**：更新检查 UI 在 `apps/desktop-tauri/src/components/UpdateSection.tsx` 自管，标题栏/壳层不感知更新状态。
5. `search`（Ctrl+F）快捷键仍处于未注册状态（`apps/desktop-tauri/src/App.tsx:452` 注释标注 pending），本册按「已定义、未接线」登记（SHORTCUT-017）。

#### 11.4 尚未覆盖（属后续分册）

- 命令面板 `CommandPalette` 内部项渲染与键盘巡航；`SearchDialog` 内部结果分组与高亮；`SettingsDialog`、`AboutDialog`、`HistoryPanel` 内部结构（本册只登记挂载点与开关语义）。
- Monaco / 代码编辑器主体、Markdown 编辑器、PDF/Office 查看器、文本对比视图内部（属编辑器分册；本册只登记 `CodeEditor` 插槽契约与快捷键接线）。
- `useToolHandoff` 的 prefill 消费链路（本册只在 `ClipboardDetectBar` 与 `SendToMenu` 记「请求交接」，未展开其消费端实现）。
- GPUI 侧尚未产出任何代码；本册所有「GPUI 目标」均为模块落点，里程碑按 spec 的 M0–M9 定义分配。


## 壳层：对话框 / 状态 / 主题 / i18n / UI 原语（DIA / STATE / UI / THEME / I18N / SYS）


> 来源：`.spec.md`（列定义、ID 命名空间、M0–M9）。证据行号以当前 `C:\Develop\project\00_AI\qraft` 工作区为准。
> GPUI 目标列：`component::x` = gpui-component 0.11 已核实模块；`apps/desktop-gpui/src/...` = 自研文件。
> 状态取值：待实现 / 降级 / 砍掉 / 已实现（GPUI 侧，当前全部为待实现或降级）。

### 1. 命令面板（CommandPalette + QuickPick 壳 + fuzzy 匹配）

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

### 2. 搜索（SearchDialog + searchStore + search-index）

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

### 3. 历史（HistoryPanel + historyStore + ipc + Rust）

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

### 4. 设置（SettingsDialog + SettingsPanel + UpdateSection）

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

### 5. 关于（AboutDialog + changelog）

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

### 6. 重命名 / 错误边界 / Toast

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

### 7. 状态与持久化（7 个 store + hooks + keepalive）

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

### 8. UI 原语（apps/desktop-tauri/src/components/ui/，35 个 .tsx 组件 + 2 个 DOM 层 helper）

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

### 9. 主题与设计令牌（globals.css + color-theme + design-tokens + theme + fonts）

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

### 10. i18n（apps/desktop-tauri/src/i18n/ + 90 个工具片段 + en-locale-sweep）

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

### 11. 壳层系统集成可见行为（更新/剪贴板/外链/文件对话框/窗口/单实例）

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


## 工具台账第 1 组（16 个工具）


> 覆盖 16 个 toolId：json_formatter、json_minifier（复用 TextProcessor.tsx）、base64_codec、regex_tester、hash_calculator、timestamp_converter、color_converter、certificate_decoder、public_key_decoder、gzip_codec、jwt_parser、uuid_generator、html_codec、sql_formatter、xml_formatter、xml_xsd_tester。
> 证据为仓库当前代码真实行号（`grep -n` 核对）；里程碑按规模档：>600 行落 M5（json_formatter / json_minifier / base64_codec / regex_tester），250–600 行落 M4，<250 行落 M3。
> 跨工具前提（后续条目不再重复）：① Monaco `apps/desktop-tauri/src/components/ui/code-editor.tsx` 在 GPUI 无等价物，统一由自研 `components/code_editor.rs` 承接（M6 交付：Rope、tree-sitter 高亮、行号、查找、只读/可编辑、`actions` 槽、`statusBarRight`、`searchAnchor`、`onMount` 等价句柄）；② `ConfigSection/ConfigRow`→`components/config_card.rs`，`CopyAction`→`components/copy_action.rs`，`SendToMenu`→`components/send_to_menu.rs`，`ResizablePanelGroup`→`component::resizable`；③ `useTool`/`useToolShortcutActions`/`useToolHandoff`→`lib/ipc.rs` 任务句柄与 `lib/shortcuts.rs`/`lib/handoff.rs`；④ 自研文件均位于 `apps/desktop-gpui/src/`，表中省略该前缀。

#### json_formatter · JSON 格式化器 · apps/desktop-tauri/src/tools/JsonFormatter.tsx（2323 行；formatter；backendId 有：json_formatter；popoutSize 无）

工具职责与主路径：JSON 格式化/压缩/键排序/实体类转换/JSONPath-JMESPath 查询，多 Tab 文档工作区；配置只有「缩进」（全局 config 默认 + 文档级覆盖），主区=左输入 Monaco + 右输出（text/tree/jsonpath 三视图）。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-json_formatter-001 | 外壳与多文档工作区 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1406-1412 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，`data-testid="json-formatter"`（1407）；卡内先文档 Tab 条（`doc-tabs` 1412）再双栏 | 自研 `views/tools/json_formatter.rs` 根 `v_flex().size_full().overflow_hidden().rounded_lg().border_1()` + `component::tab` 承担文档条 | M5 | 已实现 |
| TOOL-json_formatter-002 | 缩进来源（非 ConfigRow） | apps/desktop-tauri/src/tools/JsonFormatter.tsx:526-544 | `useConfigStore(s=>s.config?.tool_prefs?.['json_formatter']?.values?.indent)` 取全局默认（526-529），`normalizeJsonIndentStyle` 归一；`resolved = activeDoc?.indentOverride ?? globalIndent`（530），`editorIndent` 投影给编辑器（538-544） | 自研 `store/config.rs`（全局 `tool_prefs`）+ `store/json_formatter.rs` 的 doc 级 override；CodeEditor `indent` 属性 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-003 | 文档 Tab 条 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1412-1509 | `doc-tab` 1449、`doc-tab-pin` 1475、`doc-tab-close` 1501；`doc-add` 1589 新建；标题 `autoTitle` 随内容与 pin 状态变化 | `component::tab::Tab`（可关闭/pin 标记）+ 自研 doc store；pin 用 `gpui::IconName` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-004 | Tab 右键菜单 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1553-1580 | `doc-tab-context-menu` 1553：`ctx-doc-rename` 1556 / `ctx-doc-toggle-pin` 1562（含 check 1568）/ `ctx-doc-close` 1576；重命名走 `RenameDialog`（2318） | `component::menu::ContextMenu`（右键命中）+ `component::dialog` 承载重命名 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-005 | 关闭文档确认 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1519-1545 | 仅内容非空文档关闭时弹 `doc-close-dialog`（cancel 1536 / confirm 1545），文案区分 snapshot 与空文档 | `component::dialog::Dialog` + destructive 确认按钮 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-006 | 剪贴板填充条 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1605-1622 | 检测到剪贴板 JSON 时显示 `clipboard-fill-bar`：`clipboard-fill-ok` 1614 整段填入、`clipboard-fill-dismiss` 1622 关闭 | 自研 `views/clipboard_detect_bar.rs` 的工具内变体；读剪贴板走 `component::clipboard` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-007 | 输入编辑器 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1632-1660 | CodeEditor：`language=inputLanguage`（自动识别 JSON/XML/YAML/TOML/JSON5/Properties/URL 参数）、`indent/onIndentChange/hasOverride`、`onMount` 注入 Monaco、`h-full rounded-none border-0 border-r`、testid `input`、`searchAnchor="json_formatter:input"`、`contextMenuSections=jsonMenuSections`、`disableJsonValidate`、`showOpenFile` | 自研 `components/code_editor.rs` 可编辑实例 + `components/editor_context_menu.rs`（1310-1360：`ctx-format-json`/`ctx-minify-json`/`ctx-escape`/`ctx-unescape`/`ctx-sort-az`/`ctx-sort-za`/`ctx-to-typescript`） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-008 | 输入动作与错误定位 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1666-1726 | `btn-format` 1666（Wand2，loading 时切 formatting 文案）、`btn-repair` 1680（显式修复）、`btn-minify` 1717；`jsonError` 时插入 `error-location` chip（1689）显示 `L{line}:C{col}`+诊断类型，点击跳转并画波浪线；`executeDisabled` 空输入禁用 | `component::button` + `component::spinner`；自研 `components/diagnostics.rs`（行列→偏移+范围高亮，M6 依赖） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-009 | 转义/展开与排序菜单 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1722-1799 | `btn-escape` 1722 / `btn-unescape` 1726；`escaped-hint` 1732 自动识别「已转义 JSON」；`btn-expand-nested` 1749；`btn-sort` 1759 下拉：alpha/natural/hex/length/reverse/random × asc/desc，菜单项 `sort-{mode}-{asc\|desc}`（1781） | 自研 `lib/json_transforms.rs`（escape/unescape/expand/sort）+ `component::popover`+`menu` | M5 | 已实现 |
| TOOL-json_formatter-010 | 转换菜单与时间戳快捷 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1800-1875 | `btn-convert` 1800 两组菜单：实体类 `convert-{id}` 1811、数据格式 `convert-{id}` 1825；`btn-timestamp` 1844 → `ts-to-date` 1857 / `ts-to-timestamp` 1864 | 已实现：`ui/tools/json_formatter.rs` `convert_menu` 用 `dropdown_menu` 分组（实体类 6 语言 + 数据格式 7 项 + 时间戳 2 项）；生成逻辑 `logic/json_entity.rs`、格式转换 `logic/json_formats.rs` | M5 | 已实现 |
| TOOL-json_formatter-011 | 历史 popover | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1878-2107 | `btn-history` 1878 开 `history-popover` 1893；清空二次确认 1939-1984；空态 `history-empty` 2001；列表 `history-list` 2006 / `history-item` 2011、pin 2035、remove 2069+确认 2080；历史项存完整文档快照 | `component::history`（gpui-component 自带历史组件）+ `component::searchable_list`（过滤）；数据落 `history.jsonl` 需沿用已发布结构 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-012 | 修复报告与精度警示 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:2130-2156 | `repair-report` 2130 展示修复/转义/时间戳结果条；`precision-warning` 2156 大整数精度丢失提示（可关闭） | `component::alert`（info/warning）+ 自研 `lib/json_precision.rs`（保留 int64/大数原文，禁 double 降级） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-013 | 视图切换与查询引擎 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:288-390、2260-2271 | `OutputViewToggle` 288-345（`view-text` 312 / `view-tree` 323 / `view-jsonpath` 334）；`QueryEngineToggle` 347-390（`engine-jsonpath` 372 / `engine-jmespath` 382）；表达式 `jsonpath-expr` 2260、结果编辑器 `jsonpath-result` 2271 | `component::tab`（三视图）+ `component::select`（引擎）；查询自研 `lib/jsonpath.rs` / `lib/jmespath.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-014 | 树视图与输出编辑器 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:2213-2279 | 树视图 `output-tree` 2213（`JsonTreeView`，空态与构建中占位）；text 视图 CodeEditor 2279 readOnly，actions=统计徽标（`stats-badge` 432：对象/数组/键/深度 + `bytes_meta` N B · Xms + 顶层键 tooltip）+ OutputViewToggle + `CopyAction(output-copy)` + `SendToMenu(output-send)`（按钮组加 `ml-2`） | `component::tree`（虚拟树，大文档按需展开）+ `components/stats_badge.rs` + `component::tooltip`；CodeEditor readOnly | M5 | 已实现 |
| TOOL-json_formatter-015 | 前后端分流 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:753-762、949-963、1056、1134 | 输入 ≤ `FRONTEND_FORMAT_LIMIT` 前端 `parseSmart`+`JSON.stringify`（949-958）；超限 `tool_execute`（params `{indent, use_tabs}`，960-963）；minify 超限走后端（1056）；sort 仅 `alpha` 模式超限走后端 `sort_keys`（1134）；超 `JSON_BACKEND_MAX_INPUT_BYTES` 输出提示（753-762） | 自研 `lib/json_engine.rs`（serde_json + 容错解析 + 大数保留）统一接管，取消前后端双路；大输入切后台任务 | M5 | 砍掉(DIFF-ARCH-05) |
| TOOL-json_formatter-016 | 快捷键与持久化 | apps/desktop-tauri/src/tools/JsonFormatter.tsx:1005-1017、664-677 | 快捷键：Ctrl+Enter execute（输入非空才注册）、Ctrl+L clearInput、Ctrl+Shift+C copyOutput（1005-1015）；`useToolHandoff` 注入文档（1017）；文档/历史经 `apps/desktop-tauri/src/tools/jsonFormatterStore.ts` 防抖落盘（keys `tool_prefs.json_formatter_docs_v1`、`tool_prefs.json_formatter_history_v1`，走 `config_get`/`config_set` IPC，非 zustand persist） | 自研 `lib/shortcuts.rs` + `store/json_formatter.rs`（写 `config.json` 沿用已发布 key 与 TTL 语义） | M5 | 已实现 |

GPUI 复刻要点：最难点是多 Tab 文档工作区（活动态/固定/关闭确认/重命名/历史快照）与 Monaco 上下文菜单、错误波浪线；JSON 引擎可整体搬 serde_json（须保留大整数精度与注释/JSON5 容错解析），树视图用 `component::tree`、历史用 `component::history`、文档条用 `component::tab`，自研仅限 code_editor/diagnostics/json_engine。

#### json_minifier · 文本处理工具 · apps/desktop-tauri/src/tools/TextProcessor.tsx（1364 行；text；backendId 无；popoutSize 无）

工具职责与主路径：32 个常用文本转换（转义/URL 编解码/Unicode↔中文/全角→半角/命名风格/行操作）合并成的纯前端工具，复用历史 toolId `json_minifier`；配置区两排常驻按钮 + 可折叠进阶区 + 查找替换 + 提取，主区左输入右输出双 Monaco。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-json_minifier-001 | 外壳与配置区容器 | apps/desktop-tauri/src/tools/TextProcessor.tsx:1044-1055 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`（1044）；`ConfigSection` 1047：`headerHint=section_hint`、`headerTestId="textproc-config-header"`、`headerAction` 为 `textproc-more-toggle`（1055，ChevronsDown/Up，`aria-pressed={moreOpen}`） | 自研 `views/tools/text_processor.rs` + `components/config_card.rs`（`header_action` 槽 + h-7 紧凑标题行） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-002 | 转换行（两排常驻） | apps/desktop-tauri/src/tools/TextProcessor.tsx:1073-1112、822-845 | ConfigRow `transform` 1073（caption `row_transform`、captionHint、testId `textproc-row-transform`）+ ButtonGroup `textproc-button-group-row1` 1085：`FIRST_ROW_GROUPS` 822 四组（escape/unescape/stripWhitespace；urlEncode/urlEncodeUri/urlDecode；unicodeToChinese/chineseToUnicode；chineseSymbolToEnglish/fullWidthToAscii）；ConfigRow `adjust` 1096 + `SECOND_ROW_GROUPS` 833 三组 | 自研 `components/button_group.rs`（`flex_wrap`，组间 `gap_x_3().gap_y_2_5()`）；按钮 testid `textproc-btn-{id}` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-003 | 进阶区折叠 | apps/desktop-tauri/src/tools/TextProcessor.tsx:1118-1137、846-863 | `moreOpen=false` 默认折叠；展开容器 `textproc-more-config` `max-h-[min(320px,50vh)] divide-y overflow-y-auto`；ConfigRow `advanced` 1121 + `THIRD_ROW_GROUPS` 846（camel/pascal/snake/kebab/constant；trim/removeEmpty/removeLineBreaks/toCrlf/toLf；sortLinesDesc/naturalSort/reverseLines/shuffleLines/swapCase） | `component::collapsible` + `component::scroll`（`max_h(320.into())` 防撑高） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-004 | 查找替换行 | apps/desktop-tauri/src/tools/TextProcessor.tsx:1139-1196 | Input `textproc-find-input`（`h-7 w-44`）+「→」+ Input `textproc-replace-input` + Button `textproc-btn-find-replace`；Switch `textproc-regex-toggle`（regexMode 默认 true）+ Switch `textproc-case-toggle`（caseSensitive 默认 false），两开关均有可读 label | `component::input::Input`×2 + `component::switch`×2；查找替换自研 `lib/text_find.rs`（正则/字面量两路） | M5 | 已实现 |
| TOOL-json_minifier-005 | 提取与批量行 | apps/desktop-tauri/src/tools/TextProcessor.tsx:1197-1250、apps/desktop-tauri/src/lib/text-ops.ts:49-72 | Select `textproc-extract-select`（`h-7 w-32`，`EXTRACT_PRESETS`，默认 `'url'`）+ `btn-extract` + `btn-wordfreq` + Input `textproc-keyword-input` + `btn-removeLinesContaining` + Input `textproc-prefix-input`（`h-7 w-24`）+ `btn-addPrefixSuffix` + `btn-numberLines` | `component::select` + `input`；预设常量搬 `lib/text_extract.rs`（URL/邮箱/IP/日期/引号内容正则集） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-006 | 输入编辑器 | apps/desktop-tauri/src/tools/TextProcessor.tsx:906-1327 | CodeEditor 可编辑 plaintext：`showPaste/showOpenFile/showClear`、`showCharCount={false}`、`statusBarRight=<EditorStats/>`、testid `input`、`searchAnchor="json_minifier:input"` | 自研 `components/code_editor.rs`（可编辑）+ `components/editor_stats.rs` | M5 | 已实现 |
| TOOL-json_minifier-007 | 输出编辑器与动作 | apps/desktop-tauri/src/tools/TextProcessor.tsx:1328-1360 | CodeEditor readOnly `border-l`，actions：`textproc-btn-useOutputAsInput`（CornerDownLeft，输出回填为输入）+ `CopyAction(output-copy)` + `SendToMenu(output-send-to)` | `components/copy_action.rs` + `components/send_to_menu.rs` + `component::button` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-008 | 统计条 | apps/desktop-tauri/src/tools/TextProcessor.tsx:490-545 | `EditorStats` 七项：chars / chars-no-spaces / words / lines / bytes / sentences / paragraphs（`textproc-editor-stats` + 各项 testid），点击复制统计（`textproc-stats-copy`） | 自研 `components/editor_stats.rs`；注意 JS UTF-16 `length` 与 Rust `chars()/len_utf8()` 语义差异，需按前端口径逐项对齐 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-009 | 状态与默认值 | apps/desktop-tauri/src/tools/TextProcessor.tsx:892-911 | state：input/output 空、moreOpen false、findText/replaceText 空、regexMode true、caseSensitive false、extractId `'url'`、keyword/prefix 空；组件签名 `TextProcessor({ toolId })` | 自研 `views/tools/text_processor.rs` 的 `ToolState` 默认值一一对应 | M5 | 已实现 |
| TOOL-json_minifier-010 | 转换执行模型 | apps/desktop-tauri/src/tools/TextProcessor.tsx:605-793、1012-1040 | 32 个纯函数转换器注册在 `TRANSFORMS`（id→fn，605-793），按组渲染 `textproc-group-{ids}`（1012）、`textproc-btn-{id}`（1029，Button variant outline/size sm、图标 `size-3.5`）；点击同步写输出、输入不动 | 自研 `lib/text_transforms.rs`：`Vec<(id, fn(&str)->String)>` 同 id 注册表，保证 toolId 持久化/收藏引用不变 | M5 | 已实现 |
| TOOL-json_minifier-011 | 查找替换与提取实现 | apps/desktop-tauri/src/lib/text-ops.ts:18-72、82-115 | `applyFindReplace`（18，正则/转义/大小写开关）、`extractPattern`（82，预设正则）、`wordFrequency`（115，词频排序）等均为前端纯函数 | 自研 `lib/text_ops.rs`（同签名迁移，正则引擎用 `regex` crate，注意与 JS 正则语义差异） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-012 | handoff 接收 | apps/desktop-tauri/src/tools/TextProcessor.tsx:901 | `useToolHandoff(toolId, incoming => setInput(incoming))`，其它工具「发送到文本处理」直接预填输入 | 自研 `lib/handoff.rs` 注册表按 toolId 分发 | M5 | 已实现 |
| TOOL-json_minifier-013 | 无后端与无持久化 | apps/desktop-tauri/src/tools/TextProcessor.tsx:892-1364（全文件） | `invokeCommand` 0 次、`useTool` 0 次、localStorage 0 次；全部同步内存计算 | 同构：纯 Rust 内存计算，无 IPC、无后台任务 | M5 | 已实现 |
| TOOL-json_minifier-014 | 空态与回填语义 | apps/desktop-tauri/src/tools/TextProcessor.tsx:1012-1040、1306-1360 | 空输入时输出编辑器保留空态；`useOutputAsInput` 一键反向；转换按钮对空输入不执行 | CodeEditor 空态 placeholder + 自研按钮 enabled 状态 | M5 | 已实现 |

GPUI 复刻要点：最难点是 32 个转换函数逐字节语义对齐（UTF-16 码元 vs Rust char、全角/半角映射表、URL 编码保留字符集）+ 折叠进阶区的 max-h 约束；无后端、无持久化，主体是纯函数搬迁与 ButtonGroup 布局，不需 IPC 与任务调度。

#### base64_codec · Base64 转换器 · apps/desktop-tauri/src/tools/Base64Codec.tsx（931 行；encoder；backendId 有：base64_codec；popoutSize 无）

工具职责与主路径：统一 Base64 转换器——编码 10 模式（text/url/css/html/hex + file/image/audio/video/pdf）、解码 9 模式（text/ascii/hex/basic_auth + 文件类）；文本类经 Rust `base64_codec`，文件类前端 FileReader/Blob，配置区=方向分段 + 模式下拉 + 按模式动态开关。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-base64_codec-001 | 外壳卡片 | apps/desktop-tauri/src/tools/Base64Codec.tsx:695-696 | `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `base64-codec`；ConfigSection 698 与双栏均收进同一卡片 | 自研 `views/tools/base64_codec.rs` + `components/config_card.rs` | M5 | 已实现 |
| TOOL-base64_codec-002 | 方向分段控件 | apps/desktop-tauri/src/tools/Base64Codec.tsx:702-729 | ConfigRow `direction`：Tabs 707 → `TabsList h-7 w-fit`；`dir-encode` 711（ArrowUpFromLine）/`dir-decode` 719（ArrowDownToLine），`TabsTrigger gap-1 px-2 py-0.5 text-xs` | `component::tab`（`TabBar` 分段，`h_7()` 显式覆盖） | M5 | 已实现 |
| TOOL-base64_codec-003 | 模式行与动态开关 | apps/desktop-tauri/src/tools/base64-utils.ts:234-248 | ConfigRow `mode`（captionHint=`mode.hintKey`）：`supportsUrlSafe` → url_safe 开关（默认 false）；`supportsHexCase` → hex_case 开关（默认 lower）；`supportsDataUrl` → Data URL 开关（默认 true）；decode+text → strict 开关（默认 false）；每组 Label+Switch+h-4 w-px 分隔；末尾 Select `b64-mode`（`h-7 w-36`） | `component::switch` + `component::separator` + `component::select`；条件渲染用 GPUI `when`/`visible` | M5 | 已实现 |
| TOOL-base64_codec-004 | 状态与竞态 | apps/desktop-tauri/src/tools/Base64Codec.tsx:372-391 | direction 默认 `'decode'`、modeId `'text'`；text/output/meta/loading/binary/binaryError/decodeError/warnings；`requestSeqRef` 丢弃过期响应（方向/模式切换立即使旧请求失效） | 自研 `views/tools/base64_codec.rs::ToolState` + `TaskHandle` 取消/版本号 | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-005 | 文本类执行 | apps/desktop-tauri/src/tools/Base64Codec.tsx:438-470 | `params {action: direction, mode: mode.rustMode, url_safe, strict}`，decode+hex 附加 `hex_case`；`invokeCommand('tool_execute')` 454；`result.text`→输出、`meta`→统计、`alerts`→warnings | 自研 `lib/ipc.rs::execute`；参数结构原样传给 `qraft-core` 的 `base64_codec` | M5 | 已实现 |
| TOOL-base64_codec-006 | 二进制解码执行 | apps/desktop-tauri/src/tools/Base64Codec.tsx:540-580 | `params {action:'decode', mode:'binary', url_safe, strict}`，期望 `extra {base64, mime, bytes}`；缺失 `base64/mime` 时置 `binary_invalid_response` | 同上；MIME 嗅探在 Rust 侧，前端只做 Blob 预览 | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-007 | 自动执行与防抖 | apps/desktop-tauri/src/tools/Base64Codec.tsx:604-640 | 文本类输入/开关变化 400ms 防抖自动执行；空输入清空输出/错误/warnings（定时器内 setState 避免级联渲染） | 自研 `lib/debounce.rs`（`cx.spawn` + `Timer`，400ms 同值） | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-008 | 文件编码拖放区 | apps/desktop-tauri/src/tools/Base64Codec.tsx:170-260 | `FileDropzone`：`b64-open` 195 选文件、隐藏 `b64-file` 209、`b64-dropzone` 220（dragOver 高亮 + 双向居中空态）、`b64-file-info` 233（名称/大小）、`readFileAsDataUrl`/`stripDataUrlPrefix`；accept 按模式（image/audio/video/pdf） | 自研 `components/file_dropzone.rs`（`on_drop`/`on_drag_over` 命中区）+ `lib/file_intake.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-009 | 二进制预览 | apps/desktop-tauri/src/tools/Base64Codec.tsx:320-360 | `BinaryPreview`：objectUrl 创建/回收（321-333）；`b64-preview` 音频如 `audio controls` 265 / 图片 272 / 视频 282 / PDF iframe 290；`b64-save` 345 保存、`b64-error` 356 错误 | 自研 `components/binary_preview.rs`（图片走 `gpui::img`，音频/视频/PDF 降级为「保存到磁盘并用系统程序打开」） | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-010 | 另存为 | apps/desktop-tauri/src/tools/Base64Codec.tsx:669-684 | `invokeCommand('fs_save_bytes', {…})` 弹保存对话框，成功 toast `saved_to_path`，失败 `save_failed` | `component::native_menu`? 否——走自研 `lib/file_save.rs::save_bytes`（调用系统对话框） | M5 | 已实现 |
| TOOL-base64_codec-011 | 输入面板 | apps/desktop-tauri/src/tools/Base64Codec.tsx:815-876 | 文本类或文件解码→CodeEditor（title `input_title`/`input_title_base64`，`border-0 border-r`，testid `input`，`onMount` 存 Monaco 供 setModelMarkers）；actions：`btn-execute` 839（Play，loading 切 executing）+ `error-location` 853（L/C chip）；文件编码→`FileDropzone` | 自研 `components/code_editor.rs` + `components/diagnostics.rs`（错误定位） | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-012 | 输出面板 | apps/desktop-tauri/src/tools/Base64Codec.tsx:881-927 | 文本类或文件编码→CodeEditor readOnly（`border-l`，testid `output`），actions：warnings（`output-warning` 901，⚠+amber，`max-w-40 truncate`）+ `meta` `bytes_unit`（input/output/ms）+ `CopyAction(output-copy)` + `SendToMenu(output-send)`；文件解码→BinaryPreview | `components/copy_action.rs`/`send_to_menu.rs` + `component::tag`（warning）+ CodeEditor | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-013 | 错误定位链路 | apps/desktop-tauri/src/tools/Base64Codec.tsx:72-78、494-540 | `extractErrorOffset` 从错误串取 `[offset=N]`；`offsetToLineColumn` 换算 L/C；`setModelMarkers` 画波浪线并跳转；错误同时写入输出框 | 自研 `lib/base64_diagnostics.rs`（Rust 侧直接返回 offset，前端无需正则解析）+ `components/diagnostics.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-014 | 快捷键与 handoff | apps/desktop-tauri/src/tools/Base64Codec.tsx:585-599 | `useToolShortcutActions`：文本类 execute / 文件解码 execute / 文件编码不注册（需文件选择交互）；clearInput 复位、copyOutput；`useToolHandoff` 预填输入 | `lib/shortcuts.rs` + `lib/handoff.rs` | M5 | 已实现 |
| TOOL-base64_codec-015 | 模式目录 | apps/desktop-tauri/src/tools/base64-utils.ts:53-175、224-250 | `ENCODE_MODES` 53（10 个，含 accept 与 icon）、`DECODE_MODES` 144（9 个）、`getModes` 224、`getMode` 229、`supportsUrlSafe/HexCase/DataUrl` 234-250；`rustMode` ∈ text/hex/ascii/basic_auth/binary | 自研 `lib/base64_modes.rs` 常量表（id/labelKey/kind/rustMode/accept），开关可见性规则同函数式判断 | M5 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是文件类模式的浏览器能力替代——`FileReader`/`Blob`/objectURL 预览在 GPUI 需改为读文件字节 + 保存到磁盘（音频/视频/PDF 无内嵌预览等价物，只能降级为外部程序打开，需在 STYLE/迁移说明标注）；文本类可直接复用 Rust 引擎；错误定位要把后端 `[offset=N]` 正则解析改为结构化 offset 直传。

#### regex_tester · 正则表达式测试工具 · apps/desktop-tauri/src/tools/RegexTester.tsx（1290 行；tester；backendId 有：regex_tester；popoutSize 无）

工具职责与主路径：regex101 风格实时正则工作区——顶条 `/pattern/flags` 编译、四模式页签（Match/Substitution/Unit Tests/Tools）、右侧解释树与快速参考；Rust 引擎一次 `regex_live` 回传匹配/解释/替换全量数据；工作区经 localStorage 记忆。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-regex_tester-001 | 外壳与三栏骨架 | apps/desktop-tauri/src/tools/RegexTester.tsx:262-263、383 | 根卡片 `flex h-full min-h-0 flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `regex-tester`（263）；`ResizablePanelGroup` 383：输入 40% / 模式工作区 36% / 右侧解释 24%（minSize 16） | 自研 `views/tools/regex_tester.rs` + `component::resizable` 三栏 | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-002 | 正则输入条与 flags | apps/desktop-tauri/src/tools/RegexTester.tsx:270-320、121 | `/pattern/flags` 形态：pattern input `data-testid="pattern"` 278（spellCheck=false、placeholder）；`flags-bar` 284 去重展示；flags 快捷键组 `flags-group` 309，`FLAG_CHARS = ['g','i','m','s','x','U','u','y','R']`（121），按钮 `flag-{f}` 317（`data-active`、active=bg-primary/15） | `component::input::Input`（等宽）+ 自研 `components/flag_bar.rs`（9 个 toggle chip，语义同 `component::switch` 但多选） | M5 | 已实现（顶部输入条 `/pattern/` + i/m/s/x 字符按钮 + 内联编译错误条，无截断徽标） |
| TOOL-regex_tester-003 | 状态徽章与截断 | apps/desktop-tauri/src/tools/RegexTester.tsx:336-356 | `status-badge` 336：computing / `N matches · Xms`，空结果留白；`truncated-badge` 347（`matchesTruncated\|\|truncatedText`，warning 底色，title 提示） | `component::tag` + `component::tooltip`；数字用等宽 | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-004 | 编译错误内联条 | apps/desktop-tauri/src/tools/RegexTester.tsx:357-380 | `compile-error` 360（role=alert，AlertTriangle+title+message+`@column`），点击 focus pattern 并 `setSelectionRange(column, column+1)` 选中出错字符 | 自研 `components/compile_error_bar.rs`：点击把光标移到 offset 并选中 1 字符（CodeEditor 光标 API） | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-005 | 实时计算调度 | apps/desktop-tauri/src/tools/RegexTester.tsx:140-190、161 | 输入防抖 200ms + `useDeferredValue`；`invokeCommand('regex_live')` 161 一次取全量（匹配/解释/替换/分组），无多次 IPC | 自研 `lib/ipc.rs` + `lib/debounce.rs`（200ms）；`cx.spawn` 低优先级任务 + 版本号丢过期结果 | M5 | 已实现（200ms 防抖实时执行，输入/flag 变更立即重算） |
| TOOL-regex_tester-006 | 左栏测试文本与高亮 | apps/desktop-tauri/src/tools/RegexTester.tsx:655-710 | `TestTextEditor`：CodeEditor `data-testid="input"`、plaintext、`showStatusBar={false}`、`statusBarRight=text-stats` 669（匹配数或「编译错误」）、`border-r`；Monaco decorations 605-640（整匹高亮 + `hoverRange` 叠加、`charRangeToMonaco` 714）；截断提示 `text-truncated-notice` 682 | 自研 `components/code_editor.rs` + `components/decorations.rs`（后台区间→range 集合渲染）；hover 高亮需 GPUI `on_hover` 事件 | M5 | 已实现（自定义 MatchHighlighter 叠加匹配背景，悬停行联动加深；无右栏 text-stats） |
| TOOL-regex_tester-007 | 空态引导 | apps/desktop-tauri/src/tools/RegexTester.tsx:698-710 | 输入为空时底部提示 `empty_state` + 可点击「Unit Tests」切页签（regex101 同款引导） | 自研 `components/empty_hint.rs` + `component::link`（可点击切页签） | M5 | 已实现（空态引导文案；Unit Tests 入口随测试页砍掉） |
| TOOL-regex_tester-008 | 模式页签条 | apps/desktop-tauri/src/tools/RegexTester.tsx:405-424、253-258 | 中栏标题栏 `h-[26px]`（与左右编辑器对齐）；`MODE_TABS` 253：match(Regex)/substitution(Replace)/tests(FlaskConical)/tools(Code2)，testid `mode-{id}`、`data-active`、`border-b-2` 活动条 | `component::tab::Tab`（26px 自定义高度）；图标 `size-3.5` | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-009 | 匹配页 | apps/desktop-tauri/src/tools/RegexTester.tsx:436-491、447 | `pane-match` 436：`MatchInfoPanel` 列表（命中区间/捕获组/索引），hover 行回传 `hoverRange` 叠加高亮；`match-list-truncated` 447 截断提示 | `component::list`/`searchable_list` + hover 联动；数据来自 `regex_live` | M5 | 已实现（匹配行含区间/捕获组，悬停联动编辑器高亮） |
| TOOL-regex_tester-010 | 替换页 | apps/desktop-tauri/src/tools/RegexTester.tsx:751-800 | `pane-substitution` 751：替换模板 Input `substitution-input`（h-7 text-xs）+ 结果 `pre.substitution-output`（`whitespace-pre-wrap`）+ `copy-substitution` 771 | `component::input::Input` + `component::code_editor` readOnly 结果（或 `text` 组件多行） | M5 | 已实现 |
| TOOL-regex_tester-011 | 单元测试页 | apps/desktop-tauri/src/tools/RegexTester.tsx:847-1060、831 | `pane-tests` 847：`add-test-case` 857、`run-tests` 867（`invokeCommand('regex_tests')` 831）、`tests-summary` 879、`clear-tests` 887+确认（901/916/929）、用例行 `test-case-{i}`/`test-result-{i}`/`case-text-{i}`/`case-expect-{i}`/`remove-case-{i}`+确认 | `component::list`（虚拟化）+ `component::dialog`（清空/删除确认）+ 自研用例模型（cases 持久化到 localStorage） | M5 | 已实现 |
| TOOL-regex_tester-012 | 工具页：调试器 | apps/desktop-tauri/src/tools/RegexTester.tsx:1140-1235、1112 | `pane-tools` 1140 子页签 `subtool-debugger` 1145 / `subtool-codegen` 1160；`run-debugger` 1183 → `invokeCommand('regex_debug')` 1112；步骤列表 `debug-steps` 1196（ol）、空态 `debug-empty` 1226（无步骤/不可用提示） | `component::list` + `component::button`；步骤回放可做逐条时间轴（自研 `lib/regex_debug.rs`） | M5 | 已实现 |
| TOOL-regex_tester-013 | 工具页：代码生成 | apps/desktop-tauri/src/tools/RegexTester.tsx:1080-1090、1241-1285、1127 | `CODEGEN_LANGS` 1080：rust/javascript/python/java/csharp/go；`codegen-lang-{id}` 1241 选择、`generate-code` 1259 → `invokeCommand('regex_codegen')` 1127、`codegen-output` 1267、`copy-codegen` 1277 | `component::select` 或 `component::tab`（6 语言）+ CodeEditor readOnly；生成在 Rust 侧 | M5 | 已实现 |
| TOOL-regex_tester-014 | 右侧解释树与参考/模板 | apps/desktop-tauri/src/tools/RegexTester.tsx:496-558、220、206 | 右栏 `explain-panel` 501：ExplainPanel（ScrollArea `flex-[1.2]`，`onHoverSpan` 联动高亮）+ 底部双页签 `right-tab-reference` 523 / `right-tab-templates` 539 → `QuickReferencePanel onInsert=insertToPattern`（220）/ `TemplatesPanel onApply=applyTemplate`（206） | `component::tree`（解释树）+ `component::tab`（双页签）+ `component::searchable_list`（快速参考可搜索，点击插入光标处） | M5 | 已实现 |
| TOOL-regex_tester-015 | 会话持久化 | apps/desktop-tauri/src/tools/RegexTester.tsx:73-115 | `STORAGE_KEY='qraft.regex_lab.session.v1'` 73；`loadSession` 95 / 保存 111（防抖写 localStorage）；内容 pattern/flags/testText/substitution/cases | 自研 `store/regex_lab.rs`（写 `config.json` 或独立 session 键，沿用已发布 key 避免用户数据丢失） | M5 | 已实现 |

GPUI 复刻要点：最难点是 Monaco decorations/字符偏移换算（UTF-16 索引 vs Rust 字节偏移）与右栏解释树 hover 联动高亮；四页签 + 两个子页签的状态机、调试步骤回放建议用 `component::tab`+`list` 组合；Rust 正则引擎已在 `regex_lab/`，可直接复用，只需把「一次 regex_live 全量返回」的契约保住以避免逐键 IPC。

#### hash_calculator · 哈希 / 校验和生成器 · apps/desktop-tauri/src/tools/HashCalculator.tsx（566 行；generator；backendId 有：hash_calculator；popoutSize 无）

工具职责与主路径：MD5/SHA-1/SHA-256/SHA-512/BLAKE3 五算法 × 文本/文件两模式；文件哈希走流式任务（64KB 块），进度经 `tool_progress` 事件、取消经 `tool_cancel`；配置区=算法下拉 + 文本/文件分段。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-hash_calculator-001 | 外壳卡片 | apps/desktop-tauri/src/tools/HashCalculator.tsx:309-310 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `hash-calculator`；ConfigSection+双栏同卡 | 自研 `views/tools/hash_calculator.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-hash_calculator-002 | 算法行 | apps/desktop-tauri/src/tools/HashCalculator.tsx:316-336、43-81 | ConfigRow `algorithm`：Select `h-7 w-24`（选项 MD5/SHA-1/SHA-256/SHA-512/BLAKE3，`ALGORITHM_OPTIONS` 75-81），默认 `sha256`（86）；无 captionHint 选项说明 | `component::select::Select`；枚举落 `qraft-core` 共享常量 | M4 | 已实现 |
| TOOL-hash_calculator-003 | 模式分段 | apps/desktop-tauri/src/tools/HashCalculator.tsx:337-366 | ConfigRow `label_mode`：Tabs `hash-mode-tabs` 345 → `hash-mode-text` 352 / `hash-mode-file` 359，切换即清空输出与文件态（`clearFileState` 100） | `component::tab` 分段（`h-7 w-fit`） | M4 | 降级(DIFF-BEH-01) |
| TOOL-hash_calculator-004 | 状态与默认值 | apps/desktop-tauri/src/tools/HashCalculator.tsx:83-95 | state：text/algorithm(`sha256`)/mode(`text`)/output/error/loading/filePath/fileSize/fileState(`FILE_INITIAL`)/dragOver | 自研 `views/tools/hash_calculator.rs::ToolState` | M4 | 降级(DIFF-BEH-01) |
| TOOL-hash_calculator-005 | 文本执行 | apps/desktop-tauri/src/tools/HashCalculator.tsx:111-129 | `invokeCommand('tool_execute')` params `{algorithm}`，input `{text, params}`；成功 `setOutput(result)`、失败 `setError(formatError)`；无自动执行，按「计算」显式触发 | `lib/ipc.rs::execute`；按钮显式触发（无防抖） | M4 | 已实现 |
| TOOL-hash_calculator-006 | 文件流式启动 | apps/desktop-tauri/src/tools/HashCalculator.tsx:134-165、222-236 | `safeInvoke('tool_execute_stream', {toolId, filePath, text:undefined, params:{algorithm}})` 返回 taskId；`fs_pick_file_path` 222 选文件（只返回 path/size，不读内容）；换算法时文件已加载则自动重算（228-236） | 自研 `lib/task.rs::execute_stream` + `lib/file_intake.rs`；授权走 `fs_authorize_dropped_paths` 契约 | M4 | 已实现 |
| TOOL-hash_calculator-007 | 进度/完成/失败事件 | apps/desktop-tauri/src/tools/HashCalculator.tsx:166-220 | `listen('tool_progress')` 收 `{taskId,percent,processed,total}` 按 taskId 过滤；`tool_completed` 收 `{taskId,output}`；`tool_failed` 收 `{taskId,error{message,code}}`；卸载时 unlisten + `safeInvoke('tool_cancel')`（103-110） | 自研 `lib/task.rs` 的事件订阅（GPUI 用 `cx.subscribe`/通道），任务句柄 Drop 即取消 | M4 | 已实现 |
| TOOL-hash_calculator-008 | 取消 | apps/desktop-tauri/src/tools/HashCalculator.tsx:212-219 | `cancelFileHash` → `invokeCommand('tool_cancel',{taskId})`，已完成任务的取消报错静默吞掉 | 自研 `lib/task.rs::cancel`；已完成句柄调用为 no-op | M4 | 已实现 |
| TOOL-hash_calculator-009 | 文件拖放区 | apps/desktop-tauri/src/tools/HashCalculator.tsx:395-480、255 | `hash-file-panel` 395：26px 工具栏 + `hash-open` 405（FileDown，选择文件）+ `hash-dropzone` 417；已选文件显示 `hash-file-info` 436（path+`formatBytes`）、进度 `hash-progress` 454 + `Progress h-1.5` + `hash-cancel` 460（Square）；窗口级 drop 读取授权路径（255） | 自研 `components/file_dropzone.rs` + `component::progress` + `component::button` | M4 | 已实现 |
| TOOL-hash_calculator-010 | 输出区与内联错误 | apps/desktop-tauri/src/tools/HashCalculator.tsx:485-562 | 文本错误→自绘标题栏+`role=alert` 面板；文件失败→`hash-file-error` 511；否则 CodeEditor `output` 517 readOnly `border-l` + `searchAnchor`，actions：文本 `bytes_unit`+`CopyAction(copy-hash)`+`SendToMenu(output-send)`，文件完成 `bytes_unit`+`copy-hash` | `components/copy_action.rs`/`send_to_menu.rs` + CodeEditor；错误面板复用 `components/pane_error.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-hash_calculator-011 | 快捷键与 handoff | apps/desktop-tauri/src/tools/HashCalculator.tsx:281-305 | `useToolShortcutActions`：execute 计算、clearInput 清空；`useToolHandoff` 301 接收文本（并切回 text 模式） | `lib/shortcuts.rs` + `lib/handoff.rs` | M4 | 已实现 |
| TOOL-hash_calculator-012 | 错误处理约定 | apps/desktop-tauri/src/tools/HashCalculator.tsx:83-100、111-129 | 执行失败信息写结果区（不弹 toast）；文件任务失败写 `fileState.error` 并展示 `hash-file-error`；换模式/换算法清理旧态 | 自研 `lib/task.rs` 错误枚举 → 面板错误态；与 Rust `ToolError` 映射 | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：难点是流式任务的三事件（progress/completed/failed）契约与取消语义——GPUI 侧要用任务句柄 + 事件通道替代 `listen`，并保证卸载即取消；大文件哈希在 Rust 侧已实现（64KB 分块），迁移时把命令薄层换成直接调 `qraft-core`；`Progress` 与拖放区即插即用。

#### timestamp_converter · 日期转换器 · apps/desktop-tauri/src/tools/TimestampConverter.tsx（408 行；converter；backendId 有：timestamp_converter；popoutSize 无）

工具职责与主路径：Unix 秒/毫秒/微秒/纳秒、浮点、负数、"now"、ISO 8601 与常见日期串自动识别 → 九项格式结果（逐项复制）；输入/时区变化 300ms 防抖自动转换；配置区=当前时间横幅 + 输入 + 时区。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-timestamp_converter-001 | 外壳卡片 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:265-266 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `timestamp-converter`；ConfigSection 268 + 结果区同卡 | 自研 `views/tools/timestamp_converter.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-timestamp_converter-002 | 当前时间横幅 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:147-192 | `NowBanner`：`setInterval` 每秒刷新（149-153），右对齐显示 unix 秒 + 毫秒（等宽、单位列 `w-5` 固定宽度防数字顶歪）+ 本地化日期串（`Intl.DateTimeFormat` medium/medium）+ `ts-now-copy` 187 复制毫秒；作为 ConfigRow `caption_now`（161）呈现 | `component::label` + 自研 `lib/clock.rs`（`cx.spawn` 1s 定时器）；`component::clipboard` 复制 | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-003 | 输入行 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:273-295 | ConfigRow `input`：Input `data-testid="input"`（h-7）+ Button `ts-now-btn` 291「现在」一键填入当前毫秒 | `component::input::Input` + `component::button`；按钮写入 `${now_ms}` | M4 | 已实现 |
| TOOL-timestamp_converter-004 | 时区行 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:296-321、60-97 | ConfigRow `timezone`：Select（h-7）`COMMON_TIMEZONES` 60-82（首项 `local` 运行时解析 IANA 名并显示 `本地 (Asia/Shanghai)` 形式），默认 `'local'`（199）；`ts-converting` 317 转换中提示；`resolveTimezone` 89 把 local 换成真实 IANA | `component::select` + 自研 `lib/timezone.rs`（`chrono-tz` 时区名表） | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-005 | 自动转换与竞态 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:208-245 | `useEffect` 输入/时区变化 300ms 防抖，空输入不发请求；`requestSeq` 仅采纳最后一次响应；`handleConvert` params `{timezone}` 经 `tool_execute` | `lib/debounce.rs`（300ms）+ `lib/ipc.rs` 版本号；参数结构不变 | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-006 | 结果区外壳 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:325-345 | 错误 `role=alert` 面板（`visibleError` 仅输入非空时显示）；结果面板 `data-testid="output"` + `data-search-anchor="timestamp_converter:result"`，自绘 26px 标题栏（标题 `min-w-0 flex-1 truncate` + `bytes_unit` meta） | 自研 `components/result_panel.rs`（与 CodeEditor 同构的三层结构） | M4 | 已实现 |
| TOOL-timestamp_converter-007 | 九项结果行 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:345-395、103-145 | `dl.grid grid-cols-[180px_1fr_auto]` 九行：unix_seconds / unix_millis / ISO 8601 / local（带时区）/ UTC 偏移 / 星期 / 一年中第几天 / ISO 周 / 相对时间；`ResultRow` 值 + 独立复制按钮（`mono` 默认 true，星期/相对时间 false） | 自研 `components/result_rows.rs` + `component::description_list` 可选；`component::clipboard` | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-008 | 本地化派生 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:98-128、247-260 | 相对时间 `Intl.RelativeTimeFormat` 选最大单位（年/月/周/日/时/分/秒，98-116）；星期按所选时区 `Intl.DateTimeFormat`（247-255）；缺失字段（旧后端）显示 '-' 不崩溃 | 自研 `lib/time_format.rs`（`chrono` + 自研相对时间单位选择）；本地化走 `lib/i18n.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-009 | 空态 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:395-399 | 无结果时 `h-24` 容器居中显示 `empty_state`（固定高度，不撑满） | 自研 `components/empty_panel.rs`（h-24 居中） | M4 | 已实现 |
| TOOL-timestamp_converter-010 | handoff | apps/desktop-tauri/src/tools/TimestampConverter.tsx:209 | `useToolHandoff(toolId, setText)`：其它工具发送时间戳/日期文本时预填并自动转换 | `lib/handoff.rs` | M4 | 已实现 |
| TOOL-timestamp_converter-011 | 后端契约 | apps/desktop-tauri/src/tools/TimestampConverter.tsx:35-56、217-226 | 参数仅 `{timezone}`；返回 `extra` 字段 unix_seconds/unix_millis/iso8601/local/relative/relative_seconds?/weekday_index?/day_of_year?/iso_week?/utc_offset?（带 `?` 为兼容旧后端，前端按缺省渲染） | `qraft-core` 同结构序列化；GPUI 侧直接读结构体，无需兼容分支 | M4 | 砍掉(DIFF-ARCH-05) |

GPUI 复刻要点：难点是时间解析的多单位嗅探（秒/毫秒/微秒/纳秒、浮点、负数、"now"、ISO/日期串）与本地化（`Intl.RelativeTimeFormat`/`DateTimeFormat` 无直接等价物，需 `chrono`+自研单位选择+i18n 文案）；相对时间/星期的 `?` 兼容字段在 Rust 端可收敛为强类型。

#### color_converter · 颜色转换器 · apps/desktop-tauri/src/tools/ColorConverter.tsx（343 行；converter；backendId 有：color_converter；popoutSize 无）

工具职责与主路径：颜色值六格式互转（HEX/RGB(A)/HSL(A)/HSV/CMYK/CSS 名，默认「自动」嗅探），268 个 CSS 命名色与最近色名由 Rust 侧完成；输入变化 300ms 防抖自动转换；结果区=左色样/明暗梯度/六行取值 + 右完整输出编辑器。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-color_converter-001 | 外壳卡片 | apps/desktop-tauri/src/tools/ColorConverter.tsx:168-169 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `color-converter`；ConfigSection 171 + 结果区同卡 | 自研 `views/tools/color_converter.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-color_converter-002 | 颜色值行 | apps/desktop-tauri/src/tools/ColorConverter.tsx:175-203 | ConfigRow `color_value`（captionHint）：Input `data-testid="input"`（`h-7 w-72`）+ 原生取色器 `<input type="color" data-testid="color-picker">`（`sr-only`，Pipette 图标 label 包裹，选中写 HEX 回输入） | `component::color_picker`（gpui-component 自带取色器，比原生 input 更贴合）+ `component::input` | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-003 | 输入格式行 | apps/desktop-tauri/src/tools/ColorConverter.tsx:204-229、51-59 | ConfigRow `caption_format`：Select（`h-7 w-40`）`FORMAT_OPTIONS` 51-59：auto/hex/rgb/hsl/hsv/cmyk/name（name 项文案走 i18n），默认 `'auto'`（101）；`color-converting` 225 转换中提示 | `component::select`；枚举搬 `lib/color_format.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-004 | 自动转换与竞态 | apps/desktop-tauri/src/tools/ColorConverter.tsx:104-140 | 输入/格式变化 300ms 防抖（135）；`requestSeq` 丢弃过期响应；`handleConvert` params `{from_format}` 经 `tool_execute`（114） | `lib/debounce.rs` + `lib/ipc.rs`；参数结构不变 | M4 | 已实现 |
| TOOL-color_converter-005 | 结果区双栏 | apps/desktop-tauri/src/tools/ColorConverter.tsx:245-307 | `ResizablePanelGroup` + 两栏各 `defaultSize="50" minSize="25"`；左栏 `border-r border-border pr-3`，右栏 CodeEditor `border-0`（无左/右边框，因 group 自身带背景）；`data-testid="output"` 挂在 group | `component::resizable` + 自研 `components/code_editor.rs` | M4 | 已实现 |
| TOOL-color_converter-006 | 色样与棋盘格 | apps/desktop-tauri/src/tools/ColorConverter.tsx:251-270、90-94 | 左栏第一块：标题 `preview`；色样 `h-16 rounded-md border`，背景 `CHECKERBOARD`（`repeating-conic-gradient` 16px）+ `backgroundColor=extra.hex`，aria-label 有/无色值两态 | 自研 `components/color_swatch.rs`：alpha 棋盘格需自绘（`paint` 画 2×2 方块），`aria` 换 `cx` 描述 | M4 | 降级(DIFF-UI-06) |
| TOOL-color_converter-007 | 明暗梯度 | apps/desktop-tauri/src/tools/ColorConverter.tsx:271-282、74-85 | `color-shades`：5 阶变暗 + 原色 + 5 阶变亮（`shadeScale`，按 1/6 比例与黑/白混合），`h-6 flex overflow-hidden rounded-md`，每格 `flex-1` | 自研 `lib/color.rs::shade_scale`（同算法）+ `h_flex` 子节点背景色 | M4 | 已实现 |
| TOOL-color_converter-008 | 六行取值与逐项复制 | apps/desktop-tauri/src/tools/ColorConverter.tsx:243-289、311-343 | `grid grid-cols-[60px_1fr_auto]`：HEX/RGB/HSL/HSV/CMYK/最近色名（`color-hex`…`color-name`，值 `<code class="break-all font-mono">`，空值显示 '—' 并保持网格对齐）；每行「复制」文字按钮 | 自研 `components/value_grid.rs` + `component::clipboard`；等宽字体走 `theme` mono | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-009 | 输出编辑器 | apps/desktop-tauri/src/tools/ColorConverter.tsx:290-306 | CodeEditor readOnly plaintext，title `result_title`、placeholder、`h-full rounded-none border-0`、`searchAnchor="color_converter:output"`，actions=`CopyAction(output-copy)` | 自研 `components/code_editor.rs` readOnly + `components/copy_action.rs` | M4 | 降级(DIFF-UI-06) |
| TOOL-color_converter-010 | 错误与占位 | apps/desktop-tauri/src/tools/ColorConverter.tsx:234-240、143-151 | 错误 `role=alert` 卡片（仅输入非空显示）；`alphaNote` 把 alpha<1 追加为 `(NN%)`；`nearest_name` 缺失（旧后端）显示 '-' | 自研错误面板；Rust 端直接返回 `alpha`/命名色结构体 | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-011 | 后端契约 | apps/desktop-tauri/src/tools/ColorConverter.tsx:33-49 | `extra` 字段：hex/rgb/hsl/hsv?/cmyk?/alpha?/nearest_name?/exact_name?；解析与 148 色命名匹配在 Rust（文件头 14-16 行注明） | `qraft-core` 同结构；`?` 字段在 Rust 端收敛为 `Option` 并在 GPUI 侧同规则占位 | M4 | 砍掉(DIFF-ARCH-05) |

GPUI 复刻要点：难点是透明棋盘格与明暗梯度的手绘（CSS 渐变/混合无等价物，需 `paint` 自绘方块与色条）；取色器可换用 `component::color_picker`（比原生 `<input type="color">` 更完整）；转换引擎已在 Rust，直接复用。

#### certificate_decoder · 证书解码 · apps/desktop-tauri/src/tools/CertificateDecoder.tsx（359 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：PEM / Base64 DER / HEX 三种输入的 X.509 证书解析（纯前端 `@peculiar/x509`），右侧结构化卡片（基本/有效期/签名/指纹/扩展）+ 折叠 ASN.1 全量文本；配置区无，左输入右结果。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-certificate_decoder-001 | 外壳卡片 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:190-191 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `certificate-decoder`；无 ConfigSection，直接双栏 | 自研 `views/tools/certificate_decoder.rs` + `component::resizable` | M4 | 已实现 |
| TOOL-certificate_decoder-002 | 左栏输入编辑器 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:195-205 | CodeEditor plaintext，title `title_input`，placeholder 为 PEM 三行示例，testid `cert-input`，`border-0 border-r`，`searchAnchor="certificate_decoder:input"` | 自研 `components/code_editor.rs` + `lib/pem.rs` 示例文案 | M4 | 已实现 |
| TOOL-certificate_decoder-003 | 解析调度 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:84-130、96-128 | 停止输入 300ms 后 `normalizeCertInput` → `describeCertificate`（`certificate-utils.ts:128`，`@peculiar/x509`）→ 同时算 `selfSigned` 与 `daysLeft`（解析时快照 `Date.now` 避免 render 期取值） | 自研 `lib/x509.rs`（Rust `x509-parser` crate）+ `lib/debounce.rs`（300ms） | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-004 | 右栏标题栏与复制 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:209-217 | 自绘 26px 标题栏（标题 `min-w-0 flex-1 truncate` + `CopyAction(cert-copy)`），内容区 `min-h-0 flex-1 overflow-auto`，`data-testid="cert-output"`，`data-search-anchor` | 自研 `components/result_panel.rs` + `components/copy_action.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-005 | 状态徽章行 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:41-55、230-247 | `cert-status`：`StatusBadge`（valid/not_yet_valid/expired，ShieldCheck/ShieldX，valid 用 `text-diff-add-fg`）+ 自签名 yes/no + `daysLeft` 剩余天数（Clock 图标） | 自研 `components/status_badge.rs`（三态色）+ `component::label` | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-006 | 基本信息节 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:253-275 | `cert-section-basic`：subject / issuer / serialNumber（长值 `break-all` 折行）/ version；`Field` 组件 label `w-40` 定宽 + 值 `min-w-0 flex-1` | 自研 `components/field_rows.rs` 或 `component::description_list` | M4 | 已实现 |
| TOOL-certificate_decoder-007 | 有效期/签名/指纹节 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:276-308 | `cert-section-validity`（notBefore/notAfter，`toLocaleString` 24h）；`cert-section-signature`（签名算法/公钥算法）；`cert-section-fingerprints`（SHA-1/SHA-256，`break-all`） | 同上；日期格式化走 `lib/i18n.rs`（跟随界面语言） | M4 | 已实现 |
| TOOL-certificate_decoder-008 | 扩展节 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:309-333 | 仅 `extensions.length>0` 渲染 `cert-section-extensions`；每项 `cert-extension`：类型 + `critical`（destructive 文案）+ `— summary`，`break-all` | 自研 `lib/x509.rs` 扩展结构；`component::list` | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-009 | ASN.1 折叠区 | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:335-349 | `<details data-testid="cert-asn1">` 默认折叠，summary=asn1_details 文案，`pre.max-h-80 overflow-auto whitespace-pre-wrap` 展示 openssl 风格全量文本 | `component::collapsible` + 等宽 `text`（`max_h(320.into())`） | M4 | 已实现 |
| TOOL-certificate_decoder-010 | 错误/空态/handoff | apps/desktop-tauri/src/tools/CertificateDecoder.tsx:225-229、350-355、101 | 错误 `cert-error`（role=alert，pre-wrap 保留解析器多行报错）；空态居中（AlertCircle+empty_hint）；`useToolHandoff` 101 预填 PEM | 自研 `components/empty_panel.rs` + 错误面板 + `lib/handoff.rs` | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是 `@peculiar/x509` 的 JS 库替换——Rust 侧需 `x509-parser`/`rustls` 解析 DER 并自行拼 ASN.1 文本与 SHA-1/SHA-256 指纹；其次是 `reflect-metadata` 装饰器时序问题在 Rust 侧自然消失（该坑原本是生产构建代码分割导致）；右侧字段卡片需保持 label 定宽 + 值折行不撑破。

#### public_key_decoder · 公钥解析器 · apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx（253 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：PEM 公钥/私钥（RSA/EC/Ed25519）ASN.1 直解，纯前端零 IPC；左输入右结构化结果（种类/算法/位数/OID/RSA 指数模数/EC 曲线点/Ed25519 raw/SHA-256 指纹）。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-public_key_decoder-001 | 外壳卡片 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:71-72 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `public-key-decoder`；无 ConfigSection，直接双栏 50/50 | 自研 `views/tools/public_key_decoder.rs` | M4 | 已实现 |
| TOOL-public_key_decoder-002 | 左栏输入编辑器 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:76-86 | CodeEditor plaintext，title `title_input`，placeholder 为 PUBLIC KEY 三行示例，testid `pk-input`，`border-0 border-r`，`searchAnchor="public_key_decoder:input"` | 自研 `components/code_editor.rs` | M4 | 已实现 |
| TOOL-public_key_decoder-003 | 解析调度与防抖 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:22、35-60 | `PARSE_DEBOUNCE_MS=300`；输入停止 300ms 后 `describeKey(text)`（`public-key-utils.ts:351`）；失败把 `error_parse_failed` + 原始 message 两行拼接 | 自研 `lib/asn1.rs`/`lib/keys.rs`（RSA/EC/Ed25519 结构解析）+ `lib/debounce.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-public_key_decoder-004 | 结果标题栏与复制 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:91-98 | 自绘 26px 标题栏（标题 flex-1 truncate + `CopyAction(pk-copy)`，复制 `reportToText` 的 `k: v` 文本）；内容区 `data-testid="pk-output"` | `components/result_panel.rs` + `components/copy_action.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-public_key_decoder-005 | 种类徽章行 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:115-127 | `pk-kind`：公钥/私钥徽章（KeyRound 图标）+ 「算法 · N bits」灰徽章 | `component::tag`/`badge` + `component::label` | M4 | 已实现 |
| TOOL-public_key_decoder-006 | 基本信息节 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:128-160 | `pk-section-basic`：algorithmName / keySize `${bits} bits` / algorithmOid（mono）/ spkiBytes `${n} bytes`；私钥额外 `hasPublicKeyMaterial` yes/no | 自研 `components/field_rows.rs`；OID 用等宽 | M4 | 已实现 |
| TOOL-public_key_decoder-007 | 算法专属节 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:162-211 | `pk-section-rsa`（exponent + modulusHex mono）、`pk-section-ec`（curveName + pointHex mono，字段可缺省不渲染）、`pk-section-ed25519`（rawHex mono） | 自研 `lib/asn1.rs` 输出枚举；条件渲染 `when_some` | M4 | 降级(DIFF-BEH-01) |
| TOOL-public_key_decoder-008 | 指纹节 | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:212-222 | `pk-section-fingerprint`：SHA-256 指纹（mono） | 自研 `lib/keys.rs::fingerprint_sha256` | M4 | 已实现 |
| TOOL-public_key_decoder-009 | 错误/空态/handoff | apps/desktop-tauri/src/tools/PublicKeyDecoder.tsx:104-113、214-224、64 | 错误 `pk-error`（`pre.whitespace-pre-wrap break-all font-mono`）；空态 `KeyRound size-8 opacity-50` + `empty_hint` 居中；`useToolHandoff` 64 预填 PEM | `components/empty_panel.rs` + 错误面板 + `lib/handoff.rs` | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：难点是 ASN.1 全类型直解（RSA 公/私钥、EC 命名曲线点、Ed25519 raw）与「私钥永不出本机」语义——Rust 侧可用 `rsa`/`p256`/`ed25519-dalek` 或自研 DER 遍历；无 IPC、无网络，是整个迁移中最容易等价复刻的工具之一。

#### gzip_codec · GZip压缩/解压缩 · apps/desktop-tauri/src/tools/GzipCodec.tsx（291 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：纯前端 `CompressionStream`/`DecompressionStream` 双通道——文本模式 文本↔base64(gzip)，文件模式 拖入文件→下载 `.gz`、拖入 `.gz`→下载解压结果；配置区=压缩/解压分段 + 压缩比行（条件出现）+ 文件选择/下载。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-gzip_codec-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/GzipCodec.tsx:174-181 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `gzip-codec`；ConfigSection 177 `headerHint=section_hint`、`searchAnchor="gzip_codec:config"` | 自研 `views/tools/gzip_codec.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-gzip_codec-002 | 方向分段 | apps/desktop-tauri/src/tools/GzipCodec.tsx:181-210 | ConfigRow `caption_convert`（captionHint `hint_mode`）：Tabs 187 `value={compressMode?'compress':'decompress'}`，`TabsList h-7 w-fit` 191；`dir-compress` 192（Package）/`dir-decompress` 200（PackageOpen）；默认 `compressMode=true`（36） | `component::tab` 分段（`h-7 w-fit`），二选一语义禁止用 Switch | M4 | 已实现 |
| TOOL-gzip_codec-003 | 压缩比行（条件） | apps/desktop-tauri/src/tools/GzipCodec.tsx:211-217、118-131 | 仅 `ratioText` 非空（压缩成功且有输入）时渲染 ConfigRow `caption_ratio`：`gzip-ratio` 文案 = `formatBytes(before) → formatBytes(after) (pct%)`，`pct=(1-after/before)*100` 保留 1 位；解压模式隐藏 | `component::label` 条件 `when_some`；`lib/gzip.rs` 返回 before/after 字节数 | M4 | 已实现 |
| TOOL-gzip_codec-004 | 文件通道行 | apps/desktop-tauri/src/tools/GzipCodec.tsx:219-249 | ConfigRow `label_file_mode`（captionHint `hint_file_mode`）：隐藏 `<input type="file" data-testid="gzip-file">` 228（onChange 取文件后重置 `value=''`）、Button `gzip-pick` 238 选文件、`fileResult` 非空时 Button `gzip-download` 244（文案带文件名） | `component::button` + 自研 `components/file_picker.rs`（系统对话框）；下载走 `lib/file_save.rs` | M4 | 已实现 |
| TOOL-gzip_codec-005 | 文件拖放区 | apps/desktop-tauri/src/tools/GzipCodec.tsx:251-255 | 包裹双栏的 `div data-testid="gzip-file-drop"`，`onDragOver preventDefault` + `onDrop=onDrop`（取 `dataTransfer.files[0]` 后 `processFile`） | 自研 `components/file_dropzone.rs` 包住 resizable 区（命中区覆盖整个编辑器区域） | M4 | 已实现 |
| TOOL-gzip_codec-006 | 文本转换执行 | apps/desktop-tauri/src/tools/GzipCodec.tsx:47-116 | `useEffect` 依赖 `[input, compressMode]` **无防抖**：压缩 `gzipText(input)` → `bytesToBase64` + ratio；解压先剥 data URL 前缀（`isGzipBase64` 判断、`base64ToBytesLoose` 兜底）→ `gunzipToText`；失败按模式给 `error_compress{message}` / `error_decompress_invalid` | 自研 `lib/gzip.rs`（flate2 `GzEncoder`/`GzDecoder`）；输入即算，无防抖（数据量小） | M4 | 降级(DIFF-BEH-01) |
| TOOL-gzip_codec-007 | 文件处理 | apps/desktop-tauri/src/tools/GzipCodec.tsx:134-165 | 压缩：`readFileAsText` → gzip → 产物名 `${file.name}.gz`；解压：`arrayBuffer` → 空文件报 `error_empty_file` → `gunzipToText` → 名去 `.gz` 否则 `${name}.out`；成功/失败均 toast（`file_done{name,before,after}` / `error_file_process{message}`） | 自研 `lib/gzip.rs` + `component::notification`（Toast）；文件名/大小同规则 | M4 | 已实现 |
| TOOL-gzip_codec-008 | 下载产物 | apps/desktop-tauri/src/tools/GzipCodec.tsx:167-173 | `downloadBlob(fileResult.name, new Blob([bytes], {type: compressMode?'application/gzip':'application/octet-stream'}))` | 自研 `lib/file_save.rs::save_bytes`（保存对话框 + 建议文件名） | M4 | 已实现 |
| TOOL-gzip_codec-009 | 左输入编辑器 | apps/desktop-tauri/src/tools/GzipCodec.tsx:258-273 | CodeEditor 可编辑 plaintext，title `title_input`，placeholder 随模式切换（`placeholder_compress_input`/`placeholder_decompress_input`），testid `gzip-input`，`border-0 border-r`，`searchAnchor="gzip_codec:input"` | 自研 `components/code_editor.rs` 可编辑 | M4 | 已实现 |
| TOOL-gzip_codec-010 | 右输出编辑器 | apps/desktop-tauri/src/tools/GzipCodec.tsx:276-286 | CodeEditor `value={error ?? output}` readOnly，title `title_output`，testid `gzip-output`，`border-0 border-l`，actions=`CopyAction(gzip-copy)`；错误直接写入输出框（不弹 alert） | 自研 CodeEditor readOnly + `components/copy_action.rs`；错误态走同一文本区 | M4 | 降级(DIFF-BEH-01) |
| TOOL-gzip_codec-011 | 快捷键与实现库 | apps/desktop-tauri/src/tools/GzipCodec.tsx:44-51、apps/desktop-tauri/src/tools/gzip-utils.ts:10-68 | `useToolShortcutActions`：clearInput 同时清 `fileResult`、copyOutput；实现全在 `gzip-utils.ts`：`isGzipBytes` 10 / `isGzipBase64` 15 / `base64ToBytesLoose` 24（宽松 base64，含 URL-safe 与空白）/ `bytesToBase64` 33 / `gzipBytes` 53 / `gunzipBytes` 58 / `gzipText` 63 / `gunzipToText` 68 | 自研 `lib/gzip.rs` 同签名；宽松 base64 容错规则需逐条对齐（否则旧输入解压失败） | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：难点是浏览器 `CompressionStream` 的替换（Rust `flate2` 即可，但须保持 gzip 头/mtime 与输出字节稳定以通过比对）以及「拖放到整个双栏区域」的命中区语义；文件通道需要系统保存对话框，文件模式结果不写编辑器只给下载按钮，这一点要与 UI 契约一致。

#### jwt_parser · JWT编码器/解码器 · apps/desktop-tauri/src/tools/JwtParser.tsx（220 行；encoder；backendId 有：jwt_parser；popoutSize 无）

工具职责与主路径：输入即解析（防抖 200ms）——本地 base64url 解 header/payload/signature，标准 claims（iat/nbf/exp）可读化并给出有效/过期/未生效徽章；无配置区，左 token 右结果。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-jwt_parser-001 | 外壳卡片 | apps/desktop-tauri/src/tools/JwtParser.tsx:98-99 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `jwt-parser`；无 ConfigSection，直接双栏 | 自研 `views/tools/jwt_parser.rs` + `component::resizable` | M3 | 已实现 |
| TOOL-jwt_parser-002 | 左栏 token 编辑器 | apps/desktop-tauri/src/tools/JwtParser.tsx:103-113 | CodeEditor plaintext，title `token_label`，placeholder `token_placeholder`，testid `jwt-input`，`border-0 border-r`，`searchAnchor="jwt_parser:input"` | 自研 `components/code_editor.rs`（单行 token 也走多行编辑器，便于长 token 折行） | M3 | 已实现 |
| TOOL-jwt_parser-003 | 解析调度 | apps/desktop-tauri/src/tools/JwtParser.tsx:23、37-70 | `PARSE_DEBOUNCE_MS=200`；输入停止 200ms 后 `parseJwt`（`jwt-utils.ts:58`）本地解码三段；异常转 `{parsed:null,error}`；`cancelled` 防卸载后 setState | 自研 `lib/jwt.rs`（base64url 解码 + serde_json 两段解析）+ `lib/debounce.rs`（200ms） | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-004 | 错误面板 | apps/desktop-tauri/src/tools/JwtParser.tsx:118-126 | `state.error` 时 `jwt-error`：`role=alert`、`m-3 rounded-md border-destructive bg-destructive/10 p-3 text-sm whitespace-pre-wrap` | 自研 `components/pane_error.rs`（descriptive 多行错误） | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-005 | 状态徽章行 | apps/desktop-tauri/src/tools/JwtParser.tsx:129-152、apps/desktop-tauri/src/tools/jwt-utils.ts:17 | `jwt-status`：valid（ShieldCheck，`text-diff-add-fg`）/ expired / not_yet_valid（ShieldX，destructive）；`issued_at`/`expires_at` 用 Clock 图标 + `toLocaleString(locale,{hour12:false})`；status `unknown`（三 claim 全缺）时不渲染 | 自研 `components/status_badge.rs`（四态）+ `lib/i18n.rs` 日期格式 | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-006 | Header 区 | apps/desktop-tauri/src/tools/JwtParser.tsx:158-172 | 标题 `header` + CodeEditor readOnly `language="json"` `h-32 rounded-md`，testid `jwt-header`，`searchAnchor="jwt_parser:header"`，actions=`CopyAction(copy-header)` | `components/code_editor.rs`（JSON 高亮）+ `components/copy_action.rs`；固定 `h_32` | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-007 | Payload 区 | apps/desktop-tauri/src/tools/JwtParser.tsx:173-186 | 标题 `payload` + CodeEditor readOnly json `h-40`，testid `jwt-payload`，actions=`CopyAction(copy-payload)` | 同上（`h_40`），与 header 等宽对齐 | M3 | 已实现 |
| TOOL-jwt_parser-008 | Signature 区 | apps/desktop-tauri/src/tools/JwtParser.tsx:187-203 | 标题 `signature` + `signature_hint`（「仅展示，不验签」语义）+ CodeEditor readOnly plaintext `flex-1`，testid `jwt-signature`，actions=`CopyAction(copy-signature)` | 同上；签名块撑满剩余高度（`flex_1`） | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-009 | 空态/快捷键/handoff | apps/desktop-tauri/src/tools/JwtParser.tsx:205-212、76-83 | 未解析时 `flex h-full items-center justify-center` 居中显示 AlertCircle+`empty_state`；快捷键 clearInput、copyOutput（复制 payload）；`useToolHandoff` 预填 token | 自研 `components/empty_panel.rs` + `lib/shortcuts.rs` + `lib/handoff.rs` | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：本工具已是纯前端（`parseJwt` 本地解析，0 次 IPC），但 catalog 登记了 `backendId: 'jwt_parser'`——迁移时应二选一：要么删掉该 backendId（避免 Rust 端空转），要么把解析改由 Rust 做；验证状态徽章依赖 `exp/iat/nbf` 与本地时钟，GPUI 侧时区/`toLocaleString` 需走 i18n 日期格式。

#### uuid_generator · UUID生成器 · apps/desktop-tauri/src/tools/UuidGenerator.tsx（170 行；generator；backendId 有：uuid_generator；popoutSize 无）

工具职责与主路径：调用 Rust `uuid_generator` 批量生成 v4/v7 UUID，配置三行（版本/数量/格式），生成动作在输出编辑器工具栏，结果只读 + 全部复制。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-uuid_generator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:81-84 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `uuid-generator`；ConfigSection 84 `headerHint=section_hint`、`searchAnchor="uuid_generator:config"` | 自研 `views/tools/uuid_generator.rs` + `components/config_card.rs` | M3 | 已实现 |
| TOOL-uuid_generator-002 | 版本行 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:88-105 | ConfigRow icon=Fingerprint caption=`version` + captionHint `version_hint`；Select（Trigger `h-7 w-24 text-xs`）选项 `v4`/`v7`，默认 `'v4'`（42） | `component::select::Select`；枚举 `UuidVersion` | M3 | 已实现 |
| TOOL-uuid_generator-003 | 数量行 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:106-117 | ConfigRow icon=Hash caption=`count` captionHint `1 ~ 1000`；Input `type="number" min=1 max=1000` `h-7 w-24`，默认 1（43）；非法/越界按 1 兜底（`Math.floor(count) \|\| 1`，56-58） | `component::input::NumberInput`（step 按钮可关）；clamp 同规则 | M3 | 已实现 |
| TOOL-uuid_generator-004 | 格式行 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:118-146 | ConfigRow icon=Type caption=`format` + captionHint `format_hint`：Switch `uppercase`（默认 false，44）+ Label、`h-4 w-px` 分隔、Switch `hyphens`（默认 true，45）+ Label | `component::switch` + `component::separator` + `form` 行 | M3 | 已实现 |
| TOOL-uuid_generator-005 | 生成执行 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:51-68 | `invokeCommand('tool_execute')` params `{version, count, uppercase, hyphens}`，input `{text: undefined, params}`；成功 `setOutput(result.text)`；失败 `formatError` 直接写输出 | `lib/ipc.rs::execute`（`qraft-core` 的 `uuid_generator`，v4/v7 由 `uuid` crate 生成） | M3 | 已实现 |
| TOOL-uuid_generator-006 | 输出编辑器与动作 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:149-166 | CodeEditor readOnly，title `output_title`，plaintext，placeholder `output_placeholder`，`className="min-h-0 flex-1 rounded-none border-0"`，testid `output`，`searchAnchor="uuid_generator:output"`；actions=`HeaderAction`（Play，loading 切 `generating`）+ output 非空时 `CopyAction(copy-all)` | 自研 CodeEditor readOnly + `components/copy_action.rs`；生成按钮在 CodeEditor actions 槽（非配置区） | M3 | 已实现 |
| TOOL-uuid_generator-007 | 禁用态 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:160-162 | `disabled={loading}` 期间禁止重复生成，loading 时文案切 `generating` | `component::button` 的 `disabled` + Spinner | M3 | 已实现 |
| TOOL-uuid_generator-008 | 快捷键 | apps/desktop-tauri/src/tools/UuidGenerator.tsx:71-75 | `useToolShortcutActions`：execute（loading 时 undefined）、clearInput 清输出、copyOutput | `lib/shortcuts.rs`；无 handoff、无持久化 | M3 | 已实现 |

GPUI 复刻要点：最简工具之一——Rust 端已实现，GPUI 只需 Select/NumberInput/两个 Switch/一个按钮布局；注意生成是显式点击（无自动执行），且错误写进输出编辑器而非 toast。

#### html_codec · HTML文本编码器/解码器 · apps/desktop-tauri/src/tools/HtmlCodec.tsx（134 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：HTML 实体编码/解码，编码三档（minimal 防注入最小集 / nonAscii 纯 ASCII / all 全命名实体），解码支持命名实体与十/十六进制数字实体；纯前端同步，双 Monaco。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-html_codec-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/HtmlCodec.tsx:49-56 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `html-codec`；ConfigSection 52 `headerHint=section_hint`、`searchAnchor="html_codec:config"` | 自研 `views/tools/html_codec.rs` + `components/config_card.rs` | M3 | 已实现 |
| TOOL-html_codec-002 | 方向分段 | apps/desktop-tauri/src/tools/HtmlCodec.tsx:56-85 | ConfigRow `label_convert`（captionHint `hint_mode`）：Tabs 62 `value={encodeMode?'encode':'decode'}`，`TabsList h-7 w-fit` 66；`dir-encode` 67（ArrowUpFromLine）/`dir-decode` 75（ArrowDownToLine）；默认 encodeMode true（31） | `component::tab` 分段；二选一方向禁止 Switch | M3 | 已实现 |
| TOOL-html_codec-003 | 转义级别行（条件） | apps/desktop-tauri/src/tools/HtmlCodec.tsx:87-102 | 仅 `encodeMode` 渲染：ConfigRow `caption_escape_level`（captionHint `hint_escape_level`）+ Select `html-escape-level`（`h-7 w-44`）三项 minimal/nonAscii/all，默认 `'minimal'`（32）；解码时不渲染该行 | `component::select` + 条件 `when`；解码时行位置不塌陷需保留间距 | M3 | 已实现 |
| TOOL-html_codec-004 | 输入编辑器 | apps/desktop-tauri/src/tools/HtmlCodec.tsx:106-117 | CodeEditor `language="html"` 可编辑，title `title_input`，testid `html-input`，`border-0 border-r`，`searchAnchor="html_codec:input"` | 自研 `components/code_editor.rs`（HTML 高亮走 tree-sitter-html，M6；M3 可先纯文本） | M3 | 已实现 |
| TOOL-html_codec-005 | 输出编辑器 | apps/desktop-tauri/src/tools/HtmlCodec.tsx:119-130 | CodeEditor `language="html"` readOnly，title `title_output`，testid `html-output`，`border-0 border-l`，actions=`CopyAction(html-copy)` | 同上 readOnly + `components/copy_action.rs` | M3 | 已实现 |
| TOOL-html_codec-006 | 转换调度 | apps/desktop-tauri/src/tools/HtmlCodec.tsx:34-39 | `useDeferredValue(input)` + `useMemo`：`encodeHtml(deferredInput, escapeLevel)` / `decodeHtml(deferredInput)`（`html-codec-utils.ts:143`/`164`）；空输入返回空串 | 自研 `lib/html_codec.rs`（`html-escape` crate 或自研实体表）；GPUI 无 deferred：输入事件触发低优先级任务 + 版本号 | M3 | 降级(DIFF-BEH-01) |
| TOOL-html_codec-007 | 可逆性判定 | apps/desktop-tauri/src/tools/html-codec-utils.ts:186 | `isReversible(input, mode)`：判断编码结果能否无损反解（minimal 档可能不可逆），供测试/边界使用 | 自研 `lib/html_codec.rs` 同步保留该判定（迁移验收用例依赖） | M3 | 降级(DIFF-BEH-01) |
| TOOL-html_codec-008 | 快捷键 | apps/desktop-tauri/src/tools/HtmlCodec.tsx:41-45 | `useToolShortcutActions`：clearInput、copyOutput（output 非空才注册）；无 handoff、无持久化、无后端 | `lib/shortcuts.rs` | M3 | 已实现 |

GPUI 复刻要点：难点是编码三档的字符集语义（minimal 只转 `& < > " '`、nonAscii 只转非 ASCII、all 全命名实体）与解码时未知实体的保留策略——直接搬 Rust crate 时须逐档比对本仓库 `html-codec-utils.ts:143-186` 的期望输出，否则旧用例会红。

#### sql_formatter · SQL格式化器 · apps/desktop-tauri/src/tools/SqlFormatter.tsx（190 行；formatter；backendId 无；popoutSize 无）

工具职责与主路径：`sql-formatter` 前端库格式化 12 种方言，配置三行（方言/缩进/关键字大小写）+ 压缩开关，主区双 Monaco；缩进行在压缩模式隐藏。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-sql_formatter-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:89-92 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `sql-formatter`；ConfigSection 92 `headerHint=section_hint`、`searchAnchor="sql_formatter:config"` | 自研 `views/tools/sql_formatter.rs` + `components/config_card.rs` | M3 | 已实现 |
| TOOL-sql_formatter-002 | 方言行 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:97-117、31-43 | ConfigRow icon=Database caption=`language` captionHint `language_hint`；Select `sql-dialect`（`h-7 w-44`）12 项：sql/mysql/postgresql/sqlite/mariadb/transactsql/plsql/bigquery/db2/hive/singlestoredb/trino；默认 `'sql'`（49） | `component::select`；枚举落 `lib/sql_dialect.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-003 | 缩进行（条件） | apps/desktop-tauri/src/tools/SqlFormatter.tsx:118-133 | 仅 `!minify` 渲染：ConfigRow icon=IndentIncrease caption=`indent`；Select `sql-indent`（`h-7 w-32`）2/4/tab，默认 `'2'`（50） | `component::select`；压缩时隐藏该行（与 html 的 escape 行同模式） | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-004 | 关键字大小写行 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:134-152 | ConfigRow icon=CaseUpper caption=`caption_keyword_case`；Select `sql-case`（`h-7 w-32`）upper/lower/preserve，默认 `'upper'`（51） | `component::select` | M3 | 已实现 |
| TOOL-sql_formatter-005 | 压缩开关行 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:153-166 | ConfigRow icon=Braces caption=`caption_minify` captionHint `hint_minify`；Switch `sql-minify` 默认 false（52），开启即隐藏缩进行 | `component::switch`（`aria-label`）+ 联动隐藏 | M3 | 已实现 |
| TOOL-sql_formatter-006 | 格式化算法 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:54-77 | `useDeferredValue` + `useMemo`：普通档 `format(input,{language,tabWidth:indent==='tab'?1:Number(indent),useTabs,keywordCase})`；压缩档先按 `tabWidth:2` 格式化再把所有空白折叠成单空格并 trim；异常返回 `format_failed{message}` 纯文本 | 自研 `lib/sql_format.rs`（移植 sql-formatter 或引入 Rust crate）；压缩档「先格式化再折叠空白」的语义需保留 | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-007 | 输入/输出编辑器 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:152-183 | 左 CodeEditor `language="sql"` 可编辑（testid `sql-input`、`border-r`）；右 readOnly（testid `sql-output`、`border-l`），actions=output 非空时 `CopyAction(sql-copy)` + `SendToMenu(sql-send)` | 自研 CodeEditor + `copy_action.rs`/`send_to_menu.rs`；SQL 高亮 M6 | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-008 | 分隔与快捷键 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:184-189、79-84 | `ResizableHandle withHandle`；快捷键 clearInput、copyOutput；无 handoff、无后端、无持久化（纯前端） | `component::resizable` + `lib/shortcuts.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-009 | 结果错误展示 | apps/desktop-tauri/src/tools/SqlFormatter.tsx:71-76 | 解析失败把 `format_failed` 文案作为输出文本（不弹 alert），用户可在输出框看到原始库报错 | 自研错误文案映射 `lib/sql_format.rs`；错误态走同一输出编辑器 | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是 `sql-formatter` 的方言/关键字大小写/压缩折叠语义在 Rust 侧等价实现（无成熟等价 crate，需移植或自研词法）；其余是 Select×3 + Switch 的标准配置栏，无 IPC。

#### xml_formatter · XML格式化器 · apps/desktop-tauri/src/tools/XmlFormatter.tsx（125 行；formatter；backendId 无；popoutSize 无）

工具职责与主路径：`DOMParser` 解析 + 递归序列化，支持 2/4 空格/Tab/压缩四档缩进与「属性换行」开关，保留 XML 声明/DOCTYPE/处理指令/注释/CDATA；纯前端同步，双 Monaco。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-xml_formatter-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:58-61 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `xml-formatter`；ConfigSection 61 `headerHint=section_hint`、`searchAnchor="xml_formatter:config"` | 自研 `views/tools/xml_formatter.rs` + `components/config_card.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_formatter-002 | 缩进行 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:65-77 | ConfigRow icon=IndentIncrease caption=`indent`；Select `xml-indent`（`h-7 w-32`）四项 `2`/`4`/`tab`/`minify`，默认 `'2'`（32） | `component::select`；`minify` 作为取值档（非方向）用 Select 而非分段，符合 AGENTS 边界 | M3 | 已实现 |
| TOOL-xml_formatter-003 | 属性换行行 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:78-89 | ConfigRow icon=WrapText caption=`caption_attr_newline` captionHint `attr_newline_hint`；Switch `xml-attr-newline` 默认 false（33） | `component::switch` + label 可读文字 | M3 | 已实现 |
| TOOL-xml_formatter-004 | 格式化实现 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:34-53、apps/desktop-tauri/src/tools/xml-format-utils.ts:12-114 | `useDeferredValue` + `useMemo` 调 `formatXml(input, mode, attrsOnNewLine)`（`xml-format-utils.ts:114`）；`indentUnit(mode)` 12 提供缩进串；异常经 `format_failed{message}` 呈现，`message` 若为 `tools.*` 片段键先本地化 | 自研 `lib/xml_format.rs`（自研事件式序列化保注释/CDATA/DOCTYPE；`quick-xml` 会丢部分节点，需评估）；错误键映射同规则 | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_formatter-005 | 输入编辑器 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:92-103 | CodeEditor `language="xml"` 可编辑，title `input_title`，testid `xmlfmt-input`，`border-0 border-r`，`searchAnchor="xml_formatter:input"` | 自研 CodeEditor（XML 高亮 M6） | M3 | 已实现 |
| TOOL-xml_formatter-006 | 输出编辑器与动作 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:105-121 | CodeEditor `language="xml"` readOnly，title `output_title`，testid `xmlfmt-output`，`border-0 border-l`，actions=output 非空时 `CopyAction(xmlfmt-copy)` + `SendToMenu(xmlfmt-send)` | CodeEditor readOnly + `copy_action.rs`/`send_to_menu.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_formatter-007 | 快捷键 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:50-54 | `useToolShortcutActions`：clearInput、copyOutput；无 handoff、无后端、无持久化 | `lib/shortcuts.rs` | M3 | 已实现 |
| TOOL-xml_formatter-008 | 失败态呈现 | apps/desktop-tauri/src/tools/XmlFormatter.tsx:42-52 | 解析失败把错误文案写入输出框（不弹窗）；错误对象 message 原样透传（浏览器 DOMParser 的文本） | 自研 `lib/xml_format.rs` 返回 `XmlFormatError{line?,column?,message}`，GPUI 侧同格式渲染 | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是「保留声明/DOCTYPE/处理指令/注释/CDATA」的序列化——`quick-xml` 的 Writer 需手工遍历，不能直接用 `Document` 往返；属性换行与缩进四档是纯算法；无 IPC，风险集中在 XML 保真。

#### xml_xsd_tester · XML / XSD 测试器 · apps/desktop-tauri/src/tools/XmlXsdTester.tsx（168 行；tester；backendId 无；popoutSize 无）

工具职责与主路径：用 `xmllint-wasm`（libxml2）做真实 XSD 校验——单侧输入只做良构性检查，双侧齐备才跑校验；结论条常驻顶部（idle/running/语法错/通过/校验失败逐条行号），下方 XSD 与 XML 双编辑器。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-xml_xsd_tester-001 | 外壳卡片 | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:85-86 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `xml-xsd-tester`；无 ConfigSection，结论条 + 双栏同卡 | 自研 `views/tools/xml_xsd_tester.rs` + `component::resizable` | M3 | 已实现 |
| TOOL-xml_xsd_tester-002 | 校验结论条（idle/running） | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:86-137 | `xsd-verdict`（`data-search-anchor="xml_xsd_tester:verdict"`，`border-b px-4 py-3`）：idle 显示 `idle_hint`；running 显示 Loader2 旋转 + `validating` | 自研 `components/verdict_bar.rs` + `component::spinner` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-003 | 结论条（语法错/通过） | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:96-120 | 语法错：XCircle（destructive）+ `xml_invalid`/`xsd_invalid`（按 `file` 区分）+ message（`break-all`）；通过：CheckCircle2（`text-diff-add-fg`）+ `structure_ok` | 自研 verdict_bar 四态色 + 图标；`component::label` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-004 | 结论条（校验失败逐条） | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:120-136 | 失败时 `ul data-testid="xsd-issues"` 每项：有行号则 `xsd-issue-line` 徽标（`L{n}`，`bg-destructive/15 font-mono`）+ message；`space-y-0.5` | `component::list`（无行号则纯文本）；行号徽标 `component::tag` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-005 | 校验调度与防抖 | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:20、34-75 | `VALIDATE_DEBOUNCE_MS=400`：单侧为空只 `getXmlParseError`（`xml-xsd-utils.ts:30`）做良构性检查；双侧齐备 `setVerdict({kind:'running'})` 后 `validateXmlAgainstXsd(xml,xsd)`（`xml-xsd-utils.ts:57`，wasm Worker） | 自研 `lib/xsd.rs`（libxml2 绑定或 `xsd` 校验 crate）+ `lib/debounce.rs`（400ms）；Worker→后台任务 | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-006 | 结果归类规则 | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:60-72 | `ok`→通过；`wellFormedError` 含 `input.xml` 判为 XML 侧语法错，否则 XSD 侧错误；其余为 `failed` 并展示 issues（含 lineNumber/message） | 自研 `lib/xsd.rs` 返回结构化 `Verdict`（同五态），不再靠字符串包含判断 | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-007 | 左栏 XSD 编辑器 | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:141-152 | CodeEditor title **字面量** `"XSD"`（不走 i18n），`language="xml"`，placeholder `<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">…`，testid `xsd-input`，`border-r` | 自研 CodeEditor；标题按原文案硬编码（保真） | M3 | 已实现 |
| TOOL-xml_xsd_tester-008 | 右栏 XML 编辑器 | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:154-164 | CodeEditor title 字面量 `"XML"`，`language="xml"`，testid `xml-input`，`border-l`，无 placeholder | 同上 | M3 | 已实现 |
| TOOL-xml_xsd_tester-009 | 缺失能力 | apps/desktop-tauri/src/tools/XmlXsdTester.tsx:1-168（全文件） | 0 个按钮（全自动）、0 ConfigSection、0 快捷键、0 handoff、0 持久化；`_props` 表明未用 toolId | 同构：纯自动校验；toolId 仅用于外壳/搜索锚点 | M3 | 已实现 |

GPUI 复刻要点：最大风险是 `xmllint-wasm` 的替换——需引入可用的 libxml2 绑定（或 `xsd`/`xmlschema` 类 crate），且错误消息格式（`L{n}` 行号提取、`input.xml` 区分 XML/XSD 侧）要按本组件五态重新做结构化映射，不能沿用字符串匹配；无交互控件，UI 复刻成本最低。

### 统计

- 16 个工具，175 行台账数据；每工具 8–16 行。
- 分类与里程碑：M5 四个（json_formatter 16 / json_minifier 14 / base64_codec 15 / regex_tester 15）；M4 五个（hash_calculator 12 / timestamp_converter 11 / color_converter 11 / certificate_decoder 10 / public_key_decoder 9 / gzip_codec 11）；M3 七个（jwt_parser 9 / uuid_generator 8 / html_codec 8 / sql_formatter 9 / xml_formatter 8 / xml_xsd_tester 9）。
- 发现的不符事实：① `jwt_parser` 在 `apps/desktop-tauri/src/lib/tool-catalog.ts:220` 登记了 `backendId: 'jwt_parser'`，但组件 `apps/desktop-tauri/src/tools/JwtParser.tsx` 为纯前端 `parseJwt`，0 次 IPC；② `json_minifier` 的组件文件是 `apps/desktop-tauri/src/tools/TextProcessor.tsx`（registry.ts:55 注释说明复用历史 toolId），catalog 分类为 `text` 而非 `formatter`；③ `timestamp_converter` 的 `extra` 中 `relative_seconds/weekday_index/day_of_year/iso_week/utc_offset` 为可选字段（兼容旧后端），前端有占位回退逻辑。


## 工具台账第 2 组（16 个工具）


> 覆盖 `apps/desktop-tauri/src/tools/` 下第 2 组 16 个工具：配置区逐行、主区分栏/编辑器、动作按钮、状态提示、后端调用与独有交互。
> 证据为仓库当前代码真实行号（`cat -n` / `grep -n` 核对）；GPUI 目标列落到 gpui-component 0.11 模块或 `apps/desktop-gpui` 自研文件。
> 通用前提：所有工具都经 `ToolPanel` 注入 `ToolProps { toolId, metadata }`，壳层与 i18n 由 M1/I18N 批次覆盖，本文件只记工具内部差异。

#### yaml_formatter · YAML 格式化器 · apps/desktop-tauri/src/tools/YamlFormatter.tsx（170 行；formatter；backendId 无；popoutSize 无）

工具职责与主路径：纯前端 `yaml` 包 Document 级往返，左栏 Monaco（yaml）输入 → 右栏只读格式化结果；配置区控缩进与键排序；错误行列与统计显示在输出标题栏。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-yaml_formatter-001 | 外壳卡片 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:75-78 | `div.flex.h-full.flex-col.overflow-hidden.rounded-lg.border.border-border.bg-background.shadow-sm`，`data-testid="yaml-formatter"` | 自研 `views/tools/yaml_formatter.rs` 根 `v_flex().size_full().overflow_hidden().rounded_lg().border_1()` | M3 | 降级(DIFF-UI-06) |
| TOOL-yaml_formatter-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:79-82 | `headerHint=t('tools.yaml_formatter.section_hint')`（h-7 紧凑标题行），`searchAnchor="yaml_formatter:config"` | 自研 `components/config_section.rs`（caption 微标签 + header_hint），搜索锚点写 `searchAnchor` 元数据 | M3 | 已实现 |
| TOOL-yaml_formatter-003 | 缩进行 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:83-94 | ConfigRow icon=IndentIncrease caption=`...indent`；`Select` 默认 `'2'`，选项 `2`/`4`/`minify`，Trigger `h-7 w-32 text-xs`，`data-testid="yaml-indent"` | `component::select::Select` + `component::form` 行；`h_7().w_32()` | M3 | 降级(DIFF-BEH-01) |
| TOOL-yaml_formatter-004 | 键排序行 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:95-106 | ConfigRow icon=ArrowDownAZ caption=`...sort_keys` + captionHint=`...sort_keys_hint`；`Switch` 默认 false，`data-testid="yaml-sort-keys"` | `component::switch::Switch`；captionHint 走全局 title tooltip | M3 | 已实现 |
| TOOL-yaml_formatter-005 | 输入编辑器 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:110-120 | `ResizablePanel defaultSize="50" minSize="20"`；`CodeEditor title=input_title language="yaml" value/onChange`，`h-full rounded-none border-0 border-r`，testid `yamlfmt-input` | `component::resizable` + 自研 `components/code_editor.rs`（YAML 高亮经 tree-sitter-yaml，M6 提供等价物；M3 可先纯文本 + 行号） | M3 | 已实现 |
| TOOL-yaml_formatter-006 | 分隔缝 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:121 | `ResizableHandle withHandle`（可见拖拽把手） | `component::resizable::ResizableHandle` 带 handle 样式 | M3 | 已实现 |
| TOOL-yaml_formatter-007 | 输出编辑器 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:122-134 | `CodeEditor readOnly language="yaml"`，`border-l`；有 error 时 `value` 替换为 `t('...format_failed',{message})` 纯文本 | 同一 CodeEditor 组件 readOnly 分支；错误态切 plaintext 高亮 | M3 | 已实现 |
| TOOL-yaml_formatter-008 | 错误定位徽标 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:137-146 | error.line 非空时 `span.shrink-0.text-xs.text-destructive` 显示 `L{line}:C{column}`，testid `yamlfmt-error-loc` | 自研 `components/pane_actions.rs` 中 `Label` 小字号 destructive 色 | M3 | 降级(DIFF-BEH-01) |
| TOOL-yaml_formatter-009 | 统计徽标 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:147-158 | 解析成功显示 `t('...stats',{docs,keys,depth})`，`tabular-nums text-muted-foreground`，testid `yamlfmt-stats` | 同上，`Label` + `font_family(mono)` 数字等宽 | M3 | 降级(DIFF-BEH-01) |
| TOOL-yaml_formatter-010 | 复制 / 发送 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:159-162 | `CopyAction testId="yamlfmt-copy"`、`SendToMenu testId="yamlfmt-send"`（output 非空才出现） | 自研 `components/copy_action.rs`；`SendToMenu` = `component::popover` + `menu` 工具列表 | M3 | 降级(DIFF-BEH-01) |
| TOOL-yaml_formatter-011 | 工具快捷键 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:68-71 | `useToolShortcutActions(toolId,{clearInput:setInput(''), copyOutput:output?copyTextWithFeedback})` | 自研 `lib/shortcuts.rs` 按 toolId 注册清空/复制动作（SHORTCUT 批次提供注册表） | M3 | 降级(DIFF-BEH-01) |
| TOOL-yaml_formatter-012 | 计算调度 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:39-59 | `useDeferredValue(input)` 后 `useMemo` 调 `formatYaml(deferredInput,mode,sortKeys)`；`inspectYaml` 统计 docs/keys/depth | GPUI 无 deferred 概念：输入事件里启动低优先级 `cx.spawn` 任务 + 版本号丢弃过期结果 | M3 | 降级(DIFF-BEH-01) |
| TOOL-yaml_formatter-013 | 错误行列来源 | apps/desktop-tauri/src/tools/YamlFormatter.tsx:61-66 | `YamlFormatError{line,column,message}` → `L{line}:C{column} {message}`；行列为 null 时只显示 message | 自研 `lib/yaml.rs`：`yaml-rust2`/`serde_yaml` Document 往返 + 错误 span→行列映射 | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是「保注释/锚点/块标量/多文档」的 YAML Document 级往返（GPUI 侧需 `yaml-rust2` 或自研 CST，`serde_yaml` 会丢注释，不可用）；其次是 `yaml` 包错误行列精确映射到编辑器行，需自研 `lib/yaml.rs` + CodeEditor 行列 API。

#### toml_formatter · TOML 格式化器 · apps/desktop-tauri/src/tools/TomlFormatter.tsx（320 行；formatter；backendId 有：toml_formatter；popoutSize 无）

工具职责与主路径：Rust 侧 Taplo 引擎 Document 级格式化，输入防抖 400ms 调 `tool_execute`（eat 超时/取消/panic 隔离）→ 只读输出；错误 `[offset=N]` 换算行列后点 chip 在输入编辑器画波浪线跳转。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-toml_formatter-001 | 外壳卡片 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:205-208 | 同 YAML 外壳类串，`data-testid="toml-formatter"` | 自研 `views/tools/toml_formatter.rs` 根容器 | M3 | 降级(DIFF-UI-06) |
| TOOL-toml_formatter-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:209-212 | `headerHint=t('tools.toml_formatter.section_hint')`，`searchAnchor="toml_formatter:config"` | 自研 `components/config_section.rs` | M3 | 已实现 |
| TOOL-toml_formatter-003 | 缩进行 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:213-223 | Select 默认 `'2'`，选项 `2`/`4`（Taplo 无 tab 选项，indentString 传空格串），Trigger `h-7 w-32 text-xs`，testid `toml-indent` | `component::select::Select` | M3 | 已实现 |
| TOOL-toml_formatter-004 | 对齐行 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:224-238 | ConfigRow icon=AlignHorizontalDistributeCenter caption=`caption_align_entries` + hint；Switch 默认 false，变更时 `resetOutput()`，testid `toml-align-entries` | `component::switch::Switch`；reset 逻辑在 view 事件里清空 output/error | M3 | 已实现 |
| TOOL-toml_formatter-005 | 键排序行 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:239-253 | Switch 默认 false，变更 `resetOutput()`，testid `toml-reorder-keys` | 同上 | M3 | 已实现 |
| TOOL-toml_formatter-006 | 输入编辑器 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:256-271 | `CodeEditor language="toml"` + `onMount(ed,monaco)` 存 `inputEditorRef`/`monacoRef`；testid `tomlfmt-input` | 自研 `components/code_editor.rs` 暴露 `set_markers/scroll_to` 供错误定位；tree-sitter-toml 高亮 | M3 | 已实现 |
| TOOL-toml_formatter-007 | 输出编辑器 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:273-281 | `CodeEditor readOnly`，`language={error?'plaintext':'toml'}`，testid `tomlfmt-output` | CodeEditor readOnly + 动态高亮语言 | M3 | 已实现 |
| TOOL-toml_formatter-008 | 错误偏移 chip | apps/desktop-tauri/src/tools/TomlFormatter.tsx:284-296 | `button` testid `tomlfmt-error-loc`，文案 `L{line}:C{column}`，`text-destructive hover:bg-destructive/10`，点击 `gotoErrorLocation(offset)` | 自研 `components/pane_actions.rs`：可点击 `Label` → 编辑器画 marker | M3 | 降级(DIFF-BEH-01) |
| TOOL-toml_formatter-009 | 统计徽标 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:297-308 | 成功且 meta 存在时显示 `{ms,input_bytes,output_bytes}`，testid `tomlfmt-stats` | 自研 `components/pane_actions.rs` 统计 Label | M3 | 已实现 |
| TOOL-toml_formatter-010 | 复制 / 发送 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:309-312 | `output && !error` 才显示 CopyAction(`tomlfmt-copy`) 与 SendToMenu(`tomlfmt-send`) | 自研 `components/copy_action.rs` + popover 发送菜单 | M3 | 降级(DIFF-BEH-01) |
| TOOL-toml_formatter-011 | 后端调用 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:94-124 | `invokeCommand<ToolOutput>('tool_execute',{toolId,input:{text,params:{indent:Number(mode),align_entries,reorder_keys}}})`；`requestSeqRef` 递增序号丢弃旧响应防竞态 | 自研 `lib/ipc.rs` 等价（GPUI 直接调 `qraft-core` 的 Tool trait，不经 IPC）；`tool_executor` 三重隔离沿用 | M4 | 已实现 |
| TOOL-toml_formatter-012 | 防抖 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:127-145 | 输入/缩进/对齐/排序变化后 400ms 防抖自动格式化；空输入延时 0 清空 output/meta/error | `cx.spawn` + `Timer::after(Duration::from_millis(400))`，保存任务句柄取消旧任务 | M4 | 降级(DIFF-BEH-01) |
| TOOL-toml_formatter-013 | 错误偏移解析 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:46-66 | `extractErrorOffset` 正则 `/\[offset=(\d+)\]/`；`offsetToLineColumn` 按 UTF-8 字节偏移→1-based 行列 | 自研 `lib/toml_error.rs`：Rust 侧直接返回 `(offset,line,col)` 结构化字段，前端不再正则解析 | M4 | 降级(DIFF-BEH-01) |
| TOOL-toml_formatter-014 | 波浪线跳转 | apps/desktop-tauri/src/tools/TomlFormatter.tsx:152-176 | `monaco.editor.setModelMarkers(model,'toml-formatter',[{severity:Error,...}])` + `setPosition/revealLineInCenter/focus`；输入变更时清旧 marker(:179-193) | 自研 `components/code_editor.rs` 的 `set_diagnostics`/`scroll_to_line`；GPUI 无 Monaco，需自绘 squiggle 或 gutter 标记 | M6 | 降级(DIFF-BEH-01) |
| TOOL-toml_formatter-015 | 快捷键 / handoff | apps/desktop-tauri/src/tools/TomlFormatter.tsx:195-201 | `useToolShortcutActions`（clearInput/copyOutput）；`useToolHandoff(toolId,incoming=>setInput(incoming))` 接收「发送到…」 | 自研 `lib/shortcuts.rs` + `lib/handoff.rs` | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：Rust 引擎可直接搬（Taplo crate 在 `qraft-core`），难点在编辑器侧——错误 offset 到波形线/跳转需自研 CodeEditor 的 diagnostics 渲染（Monaco 能力无等价物）；400ms 防抖 + seq 竞态需换成 GPUI 任务句柄取消。

#### password_generator · 密码生成器 · apps/desktop-tauri/src/tools/PasswordGenerator.tsx（263 行；generator；backendId 无；popoutSize 无）

工具职责与主路径：纯前端 `crypto.getRandomValues` 生成 N 条密码（每组字符集至少一位 + Fisher-Yates 打乱），配置区长度/字符集/数量，顶部强度条按信息熵分档，输出只读编辑器。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-password_generator-001 | 外壳卡片 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:140-143 | 同基准外壳，`data-testid="password-generator"` | 自研 `views/tools/password_generator.rs` | M3 | 降级(DIFF-UI-06) |
| TOOL-password_generator-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:144-147 | `headerHint=t('tools.password_generator.section_hint')` | 自研 `components/config_section.rs` | M3 | 已实现 |
| TOOL-password_generator-003 | 长度行 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:148-159 | ConfigRow icon=KeyRound caption=`length`；`Input type=number min=4 max=256` 默认 16，`h-7 w-20 text-right text-xs`，testid `pw-length` | `component::input::Input`（number），`h_7().w_20()`，右对齐 | M3 | 已实现 |
| TOOL-password_generator-004 | 字符集行 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:160-213 | 一行 5 个 `label.flex.items-center.gap-1.5.text-xs` 包 Switch：lower/upper/digits 默认 true，symbols/excludeAmbiguous 默认 false；testid `pw-lower/pw-upper/pw-digits/pw-symbols/pw-ambiguous` | `component::switch::Switch` + `component::label`，`flex_wrap()` | M3 | 已实现 |
| TOOL-password_generator-005 | 数量行 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:214-225 | `Input type=number min=1 max=1000` 默认 5，testid `pw-count` | `component::input::Input`（number） | M3 | 降级(DIFF-BEH-01) |
| TOOL-password_generator-006 | 强度条 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:229-249 | 扁平条 `flex items-center gap-3 border-b px-4 py-2.5`；`Progress value={noType?0:strength.percent} className="h-1.5 w-40"` | `component::progress::Progress`（`h(6px).w(160px)`） | M3 | 降级(DIFF-BEH-01) |
| TOOL-password_generator-007 | 强度文案 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:237-244 | `noType` 时 `no_type_selected`；否则 `strength_with_entropy{label,entropy}`，testid `pw-strength` | `component::label::Label`，i18n 参数插值走自研 `lib/i18n.rs` | M3 | 已实现 |
| TOOL-password_generator-008 | 生成按钮 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:246-248 | `Button size="sm"` testid `pw-generate`，`disabled={noType}`，`RefreshCw size-3.5` | `component::button::Button`（sm + 图标） | M3 | 已实现 |
| TOOL-password_generator-009 | 输出编辑器 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:251-260 | CodeEditor `language="plaintext" readOnly`，`min-h-0 flex-1`，actions=`CopyAction testId="pw-copy"` | 自研 `components/code_editor.rs` readOnly + `components/copy_action.rs` | M3 | 已实现 |
| TOOL-password_generator-010 | 生成算法 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:54-87 | 每字符集先取 1 位保证覆盖，其余从合并池 `r % pool.length` 取；`Uint32Array` + `crypto.getRandomValues`，再做 Fisher-Yates（第二组随机数） | 自研 `lib/password.rs`：`rand::rngs::OsRng` + 同一「先覆盖每组再洗牌」算法，避免取模偏差用 `Uniform` 分布 | M3 | 已实现 |
| TOOL-password_generator-011 | 熵与分档 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:94-109 | `entropy = round(length * log2(poolSize))`（池为过滤易混淆后的实际池）；≥128 极强/100%，≥80 强/80%，≥60 中/60%，≥40 偏弱/40%，否则弱/20% | 自研 `lib/password.rs::entropy_bits`；分档阈值常量同值 | M3 | 已实现 |
| TOOL-password_generator-012 | 空字符集错误 | apps/desktop-tauri/src/tools/PasswordGenerator.tsx:56 | 池为空 `throw new Error(t('tools.password_generator.error_no_char_type'))`；UI 侧 `noType` 时禁用生成按钮 | 自研错误枚举 `PasswordError::NoCharType` → i18n key | M3 | 已实现 |

GPUI 复刻要点：无浏览器 `crypto`，需 `getrandom`/`OsRng` 提供 CSPRNG 并保持「每组至少一位 + 洗牌」语义；强度条是 `Progress` 即插即用，无难点。

#### lorem_ipsum · 乱数假文生成器 · apps/desktop-tauri/src/tools/LoremIpsum.tsx（186 行；generator；backendId 无；popoutSize 无）

工具职责与主路径：词/句/段三种粒度本地生成（固定 69 词表），配置区粒度/数量/是否以 Lorem 开头，输出只读编辑器 + 标题栏「重新生成」。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-lorem_ipsum-001 | 外壳卡片 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:97-100 | 同基准外壳，`data-testid="lorem-ipsum"` | 自研 `views/tools/lorem_ipsum.rs` | M3 | 降级(DIFF-UI-06) |
| TOOL-lorem_ipsum-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:101-104 | `headerHint=t('tools.lorem_ipsum.section_hint')` | 自研 `components/config_section.rs` | M3 | 已实现 |
| TOOL-lorem_ipsum-003 | 粒度行 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:105-124 | Select 默认 `paragraphs`，选项 words/sentences/paragraphs，Trigger `h-7 w-28 text-xs`，testid `lorem-type` | `component::select::Select` | M3 | 已实现 |
| TOOL-lorem_ipsum-004 | 数量行 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:125-145 | `Input type=number min=1 max=999` 默认 3，onChange 立即钳到 1..999（与生成口径一致），captionHint 直接写 "1 ~ 999"，testid `lorem-count` | `component::input::Input`（number）；钳制在 change 事件 | M3 | 已实现 |
| TOOL-lorem_ipsum-005 | 开头行 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:146-157 | Switch 默认 true，captionHint=`start_with_lorem_aria`，testid `lorem-start` | `component::switch::Switch` | M3 | 已实现 |
| TOOL-lorem_ipsum-006 | 输出编辑器 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:160-167 | CodeEditor `language="plaintext" readOnly`，`min-h-0 flex-1`，testid `lorem-output` | 自研 `components/code_editor.rs` readOnly | M3 | 已实现 |
| TOOL-lorem_ipsum-007 | 重新生成按钮 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:170-179 | 标题栏 actions 内原生 `button.h-[26px]` + `RefreshCw size-3.5`，testid `lorem-regenerate`，onClick 只 `setSeed(s+1)` 打破 useMemo | 自研 `components/pane_actions.rs` 纯图标+文字按钮（26px 高） | M3 | 已实现 |
| TOOL-lorem_ipsum-008 | 复制 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:180 | `CopyAction text={output} testId="lorem-copy"` | 自研 `components/copy_action.rs` | M3 | 已实现 |
| TOOL-lorem_ipsum-009 | 生成算法 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:32-77 | 句长 6–15 词、段 3–6 句、段间 `\n\n`；`startWithLorem` 且结果不以 lorem ipsum 开头时补 `Lorem ipsum dolor sit amet` 前缀（词粒度直接空格拼接，其余加逗号并小写首字母） | 自研 `lib/lorem.rs`，词表常量复制（69 词）；同 seed 语义用状态版本号 | M3 | 已实现 |
| TOOL-lorem_ipsum-010 | 随机重生成 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:86-93 | `seed` 状态仅用于依赖数组（`void seed`），使同配置下点击也能得到新文本 | view 里 `generation: u64` 计数器 + 重新生成时递增 | M3 | 已实现 |
| TOOL-lorem_ipsum-011 | 数量钳制 | apps/desktop-tauri/src/tools/LoremIpsum.tsx:54 | `generateLorem` 内 `Math.min(Math.max(count,1),999)`（与输入框钳制双保险） | 自研 `lib/lorem.rs` 同钳制 | M3 | 已实现 |

GPUI 复刻要点：纯字符串生成，无难点；注意 useMemo+seed 的「同配置重生成」语义要显式状态驱动，不能靠 memo 缓存。

#### qrcode_tool · 二维码编解码工具 · apps/desktop-tauri/src/tools/QrcodeTool.tsx（414 行；generator；backendId 无；popoutSize 无）

工具职责与主路径：配置区分段控件切「生成 / 读取」两模式；生成页左文本 Monaco + 右二维码预览（PNG/SVG 导出）；读取页左图片预览/拖放区 + 右识别结果；根容器统一拦截拖放与粘贴图片。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-qrcode_tool-001 | 外壳 + 拖放/粘贴根容器 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:191-204 | 基准外壳类 + `onDragOver`（Files 才 preventDefault/dropEffect=copy/高亮）/`onDragLeave`/`onDrop`/`onPaste`，testid `qrcode-tool` 在 Tabs 上 | 自研 `views/tools/qrcode_tool.rs` + `lib/drag_drop.rs`（GPUI `on_drop` 需按 `ExternalPaths`/文件类型过滤） | M4 | 已实现 |
| TOOL-qrcode_tool-002 | 模式 Tabs 容器 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:205-210 | `Tabs value={mode} onValueChange={setMode}`，默认 `'scan'`（截图/拖入直接落读取页），`flex h-full min-h-0 flex-col` | `component::tab::TabBar`/`Tab`（受控），默认 scan | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-003 | 模式行分段控件 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:212-239 | ConfigRow icon=ArrowLeftRight caption=`label_mode`+hint；`TabsList className="h-7 w-fit"`，两个 `TabsTrigger gap-1 px-2 py-0.5 text-xs`（QrIcon/ScanLine size-3.5），testid `qr-tab-generate/qr-tab-scan` | `component::tab::TabBar` 压到 28px 高 + 图标；二选一语义必须分段控件（AGENTS.md 红线） | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-004 | 生成页左栏 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:243-256 | `TabsContent` 内 `ResizablePanelGroup horizontal`；左 `defaultSize="50" minSize="25"`，CodeEditor plaintext + placeholder，testid `qr-text` | `component::resizable` + 自研 CodeEditor | M4 | 已实现 |
| TOOL-qrcode_tool-005 | 生成页预览面板 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:262-295 | 自研编辑框：`border-l`，标题栏 `h-[26px]` + 标题 `min-w-0 flex-1 truncate`，动作区两个 26px 按钮 PNG/SVG（`Download size-3.5`，`disabled={!qrDataUrl}`），testid `qr-export-png/qr-export-svg` | 自研 `components/editor_pane.rs` 三层结构（标题栏/内容/动作）；`component::button` 图标按钮 | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-006 | 预览内容与空态 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:296-317 | 内容区 `flex min-h-0 flex-1 items-center justify-center overflow-auto p-4`；三态：错误 `div[role=alert]` 边框 destructive / `img.max-h-full.max-w-full.rounded.bg-white.p-1` / 空态文案 `preview_empty` | 自研 `components/empty_state.rs` 居中；图片用 `gpui::img()` 渲染到可用空间 | M4 | 已实现 |
| TOOL-qrcode_tool-007 | 读取页左栏 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:325-350 | 自研编辑框 `border-r`；标题栏 `h-[26px]` + 「选择图片」26px 按钮（FolderOpen）testid `qr-open`；`input[type=file][accept=image/*].hidden` testid `qr-file`，选完重置 `value=''` | 自研 `lib/file_dialog.rs`（rfd/GPUI 原生对话框）；GPUI 无隐藏 input | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-008 | 图片拖放区 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:365-384 | `min-h-0 flex-1 overflow-auto`（禁用 Radix ScrollArea 保高度链）+ 内层 `flex h-full min-h-full items-center justify-center`；`dragOver` 时 `bg-primary/5`；testid `qr-dropzone` | 自研 `components/drop_zone.rs`（双向居中空态，AGENTS.md 回归断言同款） | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-009 | 识别结果编辑器 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:390-407 | CodeEditor readOnly plaintext，`border-l`，actions=CopyAction(`qr-copy`)+SendToMenu(`qr-send`)，testid `qr-decoded` | 自研 CodeEditor + copy/send | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-010 | QR 生成 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:72-109 | 400ms 防抖；空文本回到未输入空态；`QRCode.toDataURL(text,{width:280,margin:2})`；`seqRef` 丢弃过期结果；reject（容量 >~2953 字节）转 `generate_failed: message` 占位 | 自研 `lib/qr.rs` 用 `qrcode` crate（`EcLevel::M`、quiet zone 2、模块 280px）；错误枚举 `QrError::TooLong` | M4 | 已实现 |
| TOOL-qrcode_tool-011 | 导出 PNG / SVG | apps/desktop-tauri/src/tools/QrcodeTool.tsx:111-124 | PNG：`toDataURL(width:1024)` → base64→Uint8Array→`downloadBlob('qrcode.png')`；SVG：`QRCode.toString({type:'svg',margin:2})` → `downloadText('qrcode.svg','image/svg+xml')` | 自研 `lib/file_save.rs`（保存对话框 + 写文件）；SVG 由 `qrcode` crate 的 `to_svg` 产出 | M4 | 降级(DIFF-BEH-01) |
| TOOL-qrcode_tool-012 | 图片解码 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:33-50 | `Image` → `canvas.drawImage` → `getImageData` → `jsQR(data,width,height)`；失败三类文案 `error_image_load/error_canvas/error_not_found`；`scanFile`(:126-144) 校验 MIME、失败 toast | 自研 `lib/qr.rs`：`image` crate 解码 → `rqrr`/`quircs` 解码；错误枚举同三类 | M4 | 已实现 |
| TOOL-qrcode_tool-013 | 拖放/粘贴分流 | apps/desktop-tauri/src/tools/QrcodeTool.tsx:146-186 | 仅 Files 拖放拦截；混合多文件取第一张图片；生成页拖入图片自动切 scan；粘贴取 `clipboardMediaFiles(...)[0]`，纯文本放行不 preventDefault | 自研 `lib/drag_drop.rs` + `lib/clipboard.rs`（GPUI 剪贴板取图片格式） | M4 | 已实现 |

GPUI 复刻要点：二维码生成/识别需换成 Rust crate（`qrcode` + `rqrr`），`image` crate 取代 canvas；最难点是预览 `<img>` 的自适应尺寸、缩放以及「根容器统一拦截拖放/粘贴」的事件冒泡语义在 GPUI 要按焦点/命中区域重写。

#### number_base_converter · 进制转换器 · apps/desktop-tauri/src/tools/NumberBaseConverter.tsx（291 行；converter；backendId 无；popoutSize 无）

工具职责与主路径：BigInt 解析任意 2–36 进制输入 → 固定输出十六/十/八/二进制四行，配置区控分组格式、输入进制（2–36）、位宽（0/8/16/32/64，二补码/零填充）。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-number_base_converter-001 | 外壳卡片 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:169-172 | 基准外壳，`data-testid="number-base-converter"` | 自研 `views/tools/number_base_converter.rs` | M3 | 降级(DIFF-UI-06) |
| TOOL-number_base_converter-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:173-176 | `headerHint=t('...section_hint')`，`searchAnchor="number_base_converter:config"` | 自研 `components/config_section.rs` | M3 | 已实现 |
| TOOL-number_base_converter-003 | 分组行 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:177-188 | Switch 默认 true，captionHint=`group_formatted_hint`，testid `nb-grouped` | `component::switch::Switch` | M3 | 降级(DIFF-BEH-01) |
| TOOL-number_base_converter-004 | 输入进制行 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:189-202 | Select 默认 10，选项 `INPUT_BASES` = 2..36 全量（:117），Trigger `h-7 w-32 text-xs`，testid `nb-input-base` | `component::select::Select`（35 项，需 `searchable` 或滚动） | M3 | 已实现 |
| TOOL-number_base_converter-005 | 位宽行 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:203-220 | Select 默认 0，选项 0/8/16/32/64（`WIDTH_OPTIONS` :119），0 显示 `bit_width_none`，其余 `${w} bit`，testid `nb-width` | `component::select::Select` | M3 | 已实现 |
| TOOL-number_base_converter-006 | 输入区 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:224-249 | 滚动 wrapper `flex min-h-0 flex-1 flex-col gap-3 overflow-auto p-3`；`h2.mb-1.5.text-body-sm.font-semibold`；`Input h-9 text-body-sm`，placeholder 按 16 进制切 `placeholder_hex`/`placeholder_default`；错误 `p.mt-1.text-xs.text-destructive` testid `nb-error` | `component::input::Input`（`h(36px)`）+ `Label` 标题；错误行 `Label` destructive | M3 | 已实现 |
| TOOL-number_base_converter-007 | 结果四行 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:251-286 | `RESULT_BASES=[16,10,8,2]`（:107）；每行 `div.flex.items-start.gap-3.rounded-md.border.bg-card.px-4.py-2.5`，标签 `w-16 shrink-0 text-xs`，`code.min-w-0.flex-1.break-all.font-mono.text-body-sm`（空显示 `-`），行尾 CopyAction，testid `nb-result-{base}`/`nb-copy-{base}` | 自研 `views/tools/number_base_converter.rs` 四行卡片；`font_family(mono)` + `break_all()` | M3 | 降级(DIFF-BEH-01) |
| TOOL-number_base_converter-008 | 全部复制 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:256-261 | 结果标题右侧 `CopyAction testId="nb-copy-all"`，文本为四行 `\n` 拼接（:165） | 自研 `components/copy_action.rs` | M3 | 已实现 |
| TOOL-number_base_converter-009 | 溢出提示 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:282-286 | `width>0` 且值 ≥ 2^width 时 `p.text-amber-600.dark:text-amber-400` + `overflow_note{width}`，testid `nb-overflow` | `component::alert` 或 `Label` amber；主题色走 THEME token | M3 | 已实现 |
| TOOL-number_base_converter-010 | 解析规则 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:41-70 | 先 `trim` 并删 `[\s_,]`；可选 `+/-`；仅当进制匹配时剥离 `0b/0o/0x`；`[0-9a-z]` 校验；逐位 BigInt 累积；`digit>=base` 抛 `ERROR_INVALID_DIGIT\|base` | 自研 `lib/num_base.rs`（`num-bigint::BigInt`），错误枚举携带 base 参数 | M3 | 已实现 |
| TOOL-number_base_converter-011 | 格式化规则 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:72-105 | 分组：10 进制 3 位逗号，其余 4 位空格；位宽>0 且非 10 进制时负数取 `BigInt.asUintN(width,value)` 二补码、正数按 `ceil(width/log2(base))` 位零填充；16 进制大写；十进制保持负号 | 自研 `lib/num_base.rs::format_in_base(value,base,grouped,width)` 同规则；`asUintN` 用 BigInt 掩码实现 | M3 | 已实现 |
| TOOL-number_base_converter-012 | 错误翻译 | apps/desktop-tauri/src/tools/NumberBaseConverter.tsx:146-157 | `parseInBase` 抛「键名\|参数」字符串，组件层按 `\|` 拆分后 `t(key,{base})`；非 `tools.` 前缀原样透传 | 自研错误枚举 + `lib/i18n.rs` 参数插值，不解析字符串 | M3 | 已实现 |

GPUI 复刻要点：BigInt 语义用 `num-bigint`；二补码/零填充/分组格式需 1:1 移植；无难点，主要工作量在四行结果卡片与 35 项 Select 的可用性。

#### cron_parser · Cron 表达式解析器 · apps/desktop-tauri/src/tools/CronParser.tsx（336 行；converter；backendId 无；popoutSize 无）

工具职责与主路径：纯前端 `cronstrue` 出中文描述 + `cron-parser` 迭代下/上 N 次执行时间；5 段/6 段（含秒）可切、21 个时区可选、8 个常用预设；表达式输入 + 字段徽标 + 结果列表。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-cron_parser-001 | 外壳卡片 | apps/desktop-tauri/src/tools/CronParser.tsx:179-182 | 基准外壳，`data-testid="cron-parser"` | 自研 `views/tools/cron_parser.rs` | M3 | 降级(DIFF-UI-06) |
| TOOL-cron_parser-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/CronParser.tsx:183-186 | `headerHint=t('tools.cron_parser.section_hint')`，`searchAnchor="cron_parser:config"` | 自研 `components/config_section.rs` | M3 | 已实现 |
| TOOL-cron_parser-003 | 含秒行 | apps/desktop-tauri/src/tools/CronParser.tsx:187-198 | Switch 默认 false（切 5/6 段），captionHint=`include_seconds_hint`，testid `cron-seconds` | `component::switch::Switch` | M3 | 已实现 |
| TOOL-cron_parser-004 | 次数行 | apps/desktop-tauri/src/tools/CronParser.tsx:199-210 | `Input type=number min=1 max=100` 默认 5，`h-7 w-20 text-right text-body-sm`，testid `cron-count` | `component::input::Input`（number） | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-005 | 时区行 | apps/desktop-tauri/src/tools/CronParser.tsx:211-232 | Select 默认 `local`，21 项（`TIMEZONE_OPTIONS` :31-53：local/UTC/亚欧美澳共 21），`h-7 w-52 text-xs`，local 显示 `timezone_local`，testid `cron-timezone` | `component::select::Select`（可选 `searchable_list` 变体）；时区数据用 `chrono-tz` | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-006 | 表达式输入 | apps/desktop-tauri/src/tools/CronParser.tsx:236-250 | 滚动内容区首段；`Input h-9 text-body-sm`，placeholder 按含秒模式切 `0 0 0 * * *`/`0 0 * * *`，testid `cron-expr` | `component::input::Input` | M3 | 已实现 |
| TOOL-cron_parser-007 | 字段徽标 | apps/desktop-tauri/src/tools/CronParser.tsx:252-264 | parts.length≥5 时渲染 chips：`code.font-mono.text-xs` 段值 + `span.text-xs.text-muted-foreground` 字段名（分钟/时/日/月/周，含秒时首列秒），testid `cron-field-labels` | 自研 `components/tag_chips.rs`（`component::tag` 可复用） | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-008 | 预设按钮 | apps/desktop-tauri/src/tools/CronParser.tsx:266-277 | 8 个圆角 chip（`rounded-full border bg-card px-2.5 py-0.5 text-xs`），点击 `applyPreset`，含秒模式自动补 `0 ` 前缀（:161-163），testid `cron-presets` | `component::button`（ghost/圆角）+ `flex_wrap` | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-009 | 描述卡 | apps/desktop-tauri/src/tools/CronParser.tsx:281-294 | `div.flex.items-start.gap-2.rounded-md.border.bg-card.px-4.py-3` + CalendarClock 图标；三态：空态 `empty_hint` / 错误 `cron-error` destructive / 描述 `cron-description` | 自研 `components/info_card.rs`；`component::label` 文本 | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-010 | 下次执行列表 | apps/desktop-tauri/src/tools/CronParser.tsx:296-313 | 标题 + `CopyAction testId="cron-copy"`；`ScrollArea.rounded-md.border.bg-card` + `ul.divide-y`，每项 `px-4 py-2 font-mono text-body-sm` testid `cron-next-item`；无结果显示 `-`（:309-311） | `component::scroll::Scrollable` + `component::list`；行 `font_family(mono)` | M3 | 已实现 |
| TOOL-cron_parser-011 | 上次执行列表 | apps/desktop-tauri/src/tools/CronParser.tsx:315-332 | 与下次列表同构，独立迭代器避免共用游标（:315 注释），CopyAction testId `cron-copy-prev`，testid `cron-prev-item` | 同上 | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-012 | 解析逻辑 | apps/desktop-tauri/src/tools/CronParser.tsx:110-154 | 段数校验（含秒必须 6 段、否则 5 段）；`cronstrue.toString(text,{locale:'zh_CN',use24HourTimeFormat:true})`；`CronExpressionParser.parse(text,{currentDate:new Date(),tz})`，next/prev 各取 `clamp(count,1,100)` 次 | 自研 `lib/cron.rs`：`cron`/`croner` crate 做描述与时区迭代（中文本地化需自研描述表，`cronstrue` 无 Rust 等价） | M3 | 降级(DIFF-BEH-01) |
| TOOL-cron_parser-013 | 时间格式化 | apps/desktop-tauri/src/tools/CronParser.tsx:87-98 | `Intl.DateTimeFormat('en-CA',{...,hourCycle:'h23'})` + `formatToParts` 拼 `YYYY-MM-DD HH:mm:ss`；`hour==='24'` 归一为 `00`；tz 为 null 跟随系统 | 自研 `lib/time_fmt.rs`：`chrono` + `chrono-tz` 按 tz 格式化，固定格式串 `%Y-%m-%d %H:%M:%S` | M3 | 已实现 |
| TOOL-cron_parser-014 | 错误文案 | apps/desktop-tauri/src/tools/CronParser.tsx:114-152 | 三类错误：`error_seconds_required` / `error_five_parts_required` / `error_invalid_expression{message}` / `error_compute_failed{message}` | 自研 `CronError` 枚举 → `lib/i18n.rs` key | M3 | 已实现 |

GPUI 复刻要点：最难点是中文 cron 描述（cronstrue 的 zh_CN 词表需自研，`cron` crate 只有英文）+ 时区语义（`local` 解析为 IANA 名，`chrono-tz` 需处理 DST）；两个独立迭代器（next/prev 不共用游标）必须显式建模。

#### ip_parser · IP 地址解析器 · apps/desktop-tauri/src/tools/IpParser.tsx（423 行；converter；backendId 无；popoutSize 无）

工具职责与主路径：本地 `analyzeIp` 实时算 IPv4/IPv6 子网信息（掩码/通配符/CIDR/网络/广播/主机范围/归属类型等），信息卡网格展示；归属地/ISP/ASN 需手动点「查询归属地」走 Rust `ip_lookup`（域名白名单），留空输入查本机公网 IP。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-ip_parser-001 | 外壳卡片 | apps/desktop-tauri/src/tools/IpParser.tsx:246-249 | 基准外壳，`data-testid="ip-parser"` | 自研 `views/tools/ip_parser.rs` | M4 | 降级(DIFF-UI-06) |
| TOOL-ip_parser-002 | 输入配置区 | apps/desktop-tauri/src/tools/IpParser.tsx:250-267 | `ConfigSection title=""`（隐藏可见标题）+ ConfigRow 用**旧式** `label`/`hint`（非 caption 微标签）；`Input w-72 text-sm`（未压 h-7）、spellCheck=false、placeholder，testid `ip-input`；行内 CopyAction `ip-copy-input` | 自研 `components/config_section.rs`（caption 模式）+ `component::input`；旧式 label/hint 行需在 M4 统一收口 | M4 | 降级(DIFF-BEH-01) |
| TOOL-ip_parser-003 | 摘要头 | apps/desktop-tauri/src/tools/IpParser.tsx:271-302 | `rounded-md.border.bg-card.px-4.py-3`；小标题 `text-xs.uppercase.text-primary`；`h2 font-mono text-2xl font-bold break-all`（testid `ip-summary-address`）+ `IPv{n}` 胶囊 + scope 胶囊（公网 emerald，私网 amber，testid `ip-summary-type`） | 自研 `components/info_card.rs`；`Label` + `font_family(mono)` + `text_2xl()`；`component::badge` | M4 | 已实现 |
| TOOL-ip_parser-004 | 解析错误 | apps/desktop-tauri/src/tools/IpParser.tsx:304-312 | `p[role=alert]` 边框 destructive/40 + `bg-destructive/10` + `text-body-sm`，testid `ip-error` | 自研 `components/alert_banner.rs`（`component::alert`） | M4 | 已实现 |
| TOOL-ip_parser-005 | 空态 | apps/desktop-tauri/src/tools/IpParser.tsx:314-318 | `div.flex.h-28.shrink-0.items-center.justify-center.text-sm.text-muted-foreground`，文案 `empty_state` | 自研 `components/empty_state.rs`（固定 112px 高居中） | M4 | 已实现 |
| TOOL-ip_parser-006 | 归属地查询区 | apps/desktop-tauri/src/tools/IpParser.tsx:321-351 | 标题 `geo_heading` + 副说明 `geo_hint`；右侧 `Button variant=outline size=sm`（Loader2 spin / Globe2 图标，loading 文案 `geo_querying`，disabled），testid `ip-geo-query` | `component::button::Button`（outline）+ `component::spinner` | M4 | 降级(DIFF-BEH-01) |
| TOOL-ip_parser-007 | 归属地错误 | apps/desktop-tauri/src/tools/IpParser.tsx:353-361 | 同解析错误样式，testid `ip-geo-error` | 同上 `components/alert_banner.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-ip_parser-008 | 归属地卡片网格 | apps/desktop-tauri/src/tools/IpParser.tsx:363-383 | `grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-2`；每卡 `rounded-md.border.bg-card.px-4.py-3`，label 大写 primary + hover 显隐 CopyAction，值 `break-all text-body-sm font-bold`；8 项：Country（国旗 `img.h-3.5` 或国家码徽章）/Region/City/Org&ISP/Network Type/ASN/Time Zone/Postal Code（`toGeoItems` :132-200），testid `ip-geo-card-*` | 自研 `components/card_grid.rs`（auto-fill 220px）；`component::img` 渲染 flag data-uri；hover 显隐用 `on_hover` | M4 | 降级(DIFF-BEH-01) |
| TOOL-ip_parser-009 | 信息卡网格 | apps/desktop-tauri/src/tools/IpParser.tsx:387-419 | `grid minmax(240px,1fr)`；IPv4 15 项（地址/掩码/通配符/CIDR/前缀/网络/广播/主机范围/可用主机/总地址/类型/类别/整数/十六进制/二进制/PTR，`toInfoItems` :30-82）；IPv6 9 项（含完整形式/末地址/映射 IPv4，:84-119）；卡片同构，值 `font-mono font-semibold`，testid `ip-item-*` | 同上 `components/card_grid.rs`；字段清单直接映射 `IpAnalysis` 结构体 | M4 | 降级(DIFF-UI-06) |
| TOOL-ip_parser-010 | 离线说明 | apps/desktop-tauri/src/tools/IpParser.tsx:414-417 | 网格下方 `flex items-center gap-1.5 text-xs` + Network 图标 + `offline_note` | `Label` + 图标行 | M4 | 已实现 |
| TOOL-ip_parser-011 | 本地解析 | apps/desktop-tauri/src/tools/IpParser.tsx:213-223 | `useDeferredValue(input)` 后 `analyzeIp(text)`；`IpParseError` message 直接展示；错误/结果/空态三态 | 自研 `lib/ip.rs`：`ipnet`/`std::net::IpAddr` 计算掩码、网络/广播、主机数、scope 分类、PTR 生成；defer 换低优先级任务 | M4 | 已实现 |
| TOOL-ip_parser-012 | 联网查询 | apps/desktop-tauri/src/tools/IpParser.tsx:228-239 | `lookupIpGeo(extractLookupIp(input))` 手动触发，返回 `IpGeoInfo`；`GeoState` 四态 idle/loading/done/error（:202-206）；空输入查本机公网 IP | 自研 `lib/ip_geo.rs` 调 `qraft-core` 的 `net/ip_lookup.rs`（白名单 ip-api.com/flagcdn.com 原样保留）；异步状态机 | M8 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：IPv6 完整形式/映射地址/PTR 等字段生成需与 JS 版逐字段对齐（`ipnet` 不直接给 PTR/scope 分类，需自研）；归属地卡片的国旗是 data-uri 图片，需 `gpui::img` 解析；联网查询必须保留 Rust 侧域名白名单（SYS 批次）。

#### json_array_table · JSON 数组到表格 · apps/desktop-tauri/src/tools/JsonArrayTable.tsx（292 行；converter；backendId 无；popoutSize 无）

工具职责与主路径：左 Monaco（json）输入 → 右同构「表格编辑框」把对象数组/二维数组渲染为表格；列头点击三态排序、深展平、首行作表头；导出 CSV/TSV、复制 TSV/Markdown；大表只渲染前 2000 行。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-json_array_table-001 | 外壳卡片 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:100-103 | `flex h-full min-h-0 flex-col` 外壳，`data-testid="json-array-table"` | 自研 `views/tools/json_array_table.rs` | M4 | 降级(DIFF-UI-06) |
| TOOL-json_array_table-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:104-107 | `headerHint=t('...section_hint')`，`searchAnchor="json_array_table:config"` | 自研 `components/config_section.rs` | M4 | 已实现 |
| TOOL-json_array_table-003 | 深展平行 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:108-119 | Switch 默认 false，captionHint=`deep_flatten_hint`，testid `jat-deep-flatten` | `component::switch::Switch` | M4 | 已实现 |
| TOOL-json_array_table-004 | 首行表头行 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:120-133 | 仅 `result.isMatrix`（所有元素都是数组）时出现；Switch 默认 false，testid `jat-first-row-header` | `component::switch::Switch`（条件渲染） | M4 | 已实现 |
| TOOL-json_array_table-005 | 输入编辑器 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:136-149 | `defaultSize="50" minSize="20"`，CodeEditor `language="json"`，placeholder 为示例数组，`border-r`，testid `jat-input` | `component::resizable` + 自研 CodeEditor（JSON 高亮） | M4 | 已实现 |
| TOOL-json_array_table-006 | 表格编辑框结构 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:153-158 | 右栏 `div.flex.h-full.min-h-0.flex-col.overflow-hidden.rounded-none.border-0.border-l`，`data-search-anchor="json_array_table:table"` | 自研 `components/editor_pane.rs` | M4 | 已实现 |
| TOOL-json_array_table-007 | 标题栏动作 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:160-202 | 26px 标题栏（`min-w-0 flex-1 truncate`）；4 个 `HeaderAction`：复制 TSV(`jat-copy-tsv`)、Markdown(`jat-copy-md`)、下载 CSV(`jat-csv`)、下载 TSV(`jat-tsv`)，`disabled={!canExport}`（列数>0） | 自研 `components/pane_actions.rs` + `lib/file_save.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-json_array_table-008 | 表格渲染 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:204-271 | `ScrollArea` 内 `table.w-full.border-collapse.text-body-sm`（testid `jat-table`）；`thead.sticky.top-0.bg-secondary`，列头按钮 testid `jat-sort-{i}`，`aria-sort` 三态 + ArrowUp/ArrowDown/ArrowUpDown size-3；`tbody tr.odd:bg-transparent.even:bg-muted/40`；横向 `ScrollBar` | `component::table::Table`（sticky header + 斑马纹）；`component::scroll` 双向滚动 | M4 | 已实现 |
| TOOL-json_array_table-009 | 状态栏 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:273-286 | `border-t.px-2.py-0.5.text-xs.tabular-nums`；左侧截断提示 `render_limit{limit:2000}`（:279-282），右侧 `table_summary{rows,cols}`，testid `jat-status` | 自研 `components/status_bar.rs`（26px 高、tabular-nums） | M4 | 已实现 |
| TOOL-json_array_table-010 | 排序交互 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:79-89 | 点列头：新列→asc；同列 asc→desc；再点→取消（`sortCol=null`） | view 状态机 `SortState{col,dir}` 枚举，事件内三态轮转 | M4 | 降级(DIFF-BEH-01) |
| TOOL-json_array_table-011 | 大表截断 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:29 | `RENDER_LIMIT=2000`；`renderedRows=rows.slice(0,RENDER_LIMIT)`，`truncated` 驱动状态栏提示（:66-67） | 自研 view 渲染上限常量；虚拟滚动可作 M4 可选（`component::virtual_list` 不适用于表格列对齐，仍按 2000 行截断） | M4 | 已实现 |
| TOOL-json_array_table-012 | 快捷键 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:91-96 | `useToolShortcutActions`：clearInput 清输入；copyOutput 复制 TSV（仅 `canExport`） | 自研 `lib/shortcuts.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-json_array_table-013 | 解析与建表 | apps/desktop-tauri/src/tools/JsonArrayTable.tsx:41-64 | `useDeferredValue` 后 `JSON.parse`；`isMatrix` = 非空且全为数组；`jsonArrayToTable(text,{deepFlatten,firstRowHeader})`，`sortTable` 单独 memo；解析异常 message 直接展示（:205-208） | 自研 `lib/json_table.rs`：`serde_json` 解析 + 列并集/展平/排序；`TableData{columns,rows}` | M4 | 已实现 |

GPUI 复刻要点：无编辑器依赖的难点在表格：GPUI 原生 `Table`（gpui-component `table` 模块）列宽/横向滚动/粘性表头需实测是否满足「任意列数 + 横向滚动 + 斑马纹」，不满足则自研 `components/data_table.rs`；`serde_json` 展平规则需与 `json-array-table-utils` 逐条对齐（列并集顺序、缺键代空串）。

#### list_comparer · 列表比对器 · apps/desktop-tauri/src/tools/ListComparer.tsx（228 行；text；backendId 无；popoutSize 无）

工具职责与主路径：三栏布局 A/B 输入 + 结果输出；按行做交集/并集/仅 A/仅 B，可选大小写敏感、去空白、附带出现次数；结果标题栏带当前模式名，可复制。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-list_comparer-001 | 外壳卡片 | apps/desktop-tauri/src/tools/ListComparer.tsx:132-135 | 基准外壳，`data-testid="list-comparer"` | 自研 `views/tools/list_comparer.rs` | M3 | 降级(DIFF-UI-06) |
| TOOL-list_comparer-002 | 配置区（旧式标题） | apps/desktop-tauri/src/tools/ListComparer.tsx:136-183 | `ConfigSection title=""` + ConfigRow 用 `label`/`hint`（首两行无 hint）；`searchAnchor="list_comparer:config"` | 自研 `components/config_section.rs`；M3 内按现行为复刻，M4 统一 caption 化 | M3 | 降级(DIFF-UI-06) |
| TOOL-list_comparer-003 | 大小写行 | apps/desktop-tauri/src/tools/ListComparer.tsx:137-144 | Switch 默认 false，testid `lc-case` | `component::switch::Switch` | M3 | 已实现 |
| TOOL-list_comparer-004 | 模式行 | apps/desktop-tauri/src/tools/ListComparer.tsx:145-158 | Select 默认 `intersection`，4 项（intersection/union/onlyA/onlyB，`MODE_LABEL_KEY` :25-30），`SelectTrigger className="w-44"`（未压 h-7，默认 h-10），testid `lc-mode` | `component::select::Select`；此处为「取值档位」语义用下拉（符合 AGENTS.md 边界） | M3 | 已实现 |
| TOOL-list_comparer-005 | 去空白行 | apps/desktop-tauri/src/tools/ListComparer.tsx:159-170 | Switch 默认 true，hint=`trim_whitespace_hint`，testid `lc-trim` | `component::switch::Switch` | M3 | 已实现 |
| TOOL-list_comparer-006 | 计数行 | apps/desktop-tauri/src/tools/ListComparer.tsx:171-182 | Switch 默认 false（结果每行追加 `\tcount`），hint=`with_counts_hint`，testid `lc-count` | `component::switch::Switch` | M3 | 已实现 |
| TOOL-list_comparer-007 | A 编辑器 | apps/desktop-tauri/src/tools/ListComparer.tsx:186-197 | `defaultSize="34" minSize="15"`，CodeEditor plaintext，`border-r`，testid `lc-a` | `component::resizable` + 自研 CodeEditor | M3 | 已实现 |
| TOOL-list_comparer-008 | B 编辑器 | apps/desktop-tauri/src/tools/ListComparer.tsx:199-210 | `defaultSize="33"`，`border-r border-l`（居中固定），testid `lc-b` | 同上 | M3 | 已实现 |
| TOOL-list_comparer-009 | 结果编辑器 | apps/desktop-tauri/src/tools/ListComparer.tsx:212-224 | `defaultSize="33"`，标题 `t('...result_title',{mode: t(MODE_LABEL_KEY[mode])})`，readOnly `border-l`，actions=CopyAction `lc-copy`，testid `lc-result` | 自研 CodeEditor readOnly + copy | M3 | 已实现 |
| TOOL-list_comparer-010 | 比对算法 | apps/desktop-tauri/src/tools/ListComparer.tsx:52-104 | 按 `\n` 拆行、空行跳过；`normalize`=trim（可选）+小写（非敏感）；Set 保首次出现顺序，Map 记原文与次数；交集/并集（A 优先）/onlyA/onlyB 四分支 | 自研 `lib/list_compare.rs`：`IndexMap`/`BTreeMap` 保序 + 计数；去重键与展示值分离 | M3 | 已实现 |
| TOOL-list_comparer-011 | 计数拼接 | apps/desktop-tauri/src/tools/ListComparer.tsx:122-128 | `withCounts` 时每行 `${value}\t${count}`；双侧皆空返回空串 | 自研同函数，`\t` 分隔 | M3 | 已实现 |
| TOOL-list_comparer-012 | handoff 接收 | apps/desktop-tauri/src/tools/ListComparer.tsx:117 | `useToolHandoff(toolId,setListA)`：其他工具「发送到」的文本进 A 栏 | 自研 `lib/handoff.rs`（STATE 批次提供 handoff store 等价物） | M3 | 降级(DIFF-BEH-01) |
| TOOL-list_comparer-013 | 大列表性能 | apps/desktop-tauri/src/tools/ListComparer.tsx:118-120 | 双侧 `useDeferredValue`，万级行规范化+集合运算低优先级追赶 | 低优先级任务 + 版本号丢弃过期结果（同 YAML） | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：算法纯字符串，无难点；三栏 `ResizablePanelGroup` 的 34/33/33 初始比例与 minSize=15 需在 `component::resizable` 里显式设；结果标题动态插入模式名要保留（i18n 插值）。

#### color_blindness_simulator · 色盲模拟器 · apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx（271 行；graphic；backendId 无；popoutSize 无）

工具职责与主路径：选图/拖放/粘贴后 canvas 逐像素做 Viénot 颜色矩阵变换，左上原图 + 三个色觉缺陷（红/绿/蓝）结果四宫格，结果可下载 PNG；大图先缩到 1200px 再处理。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-color_blindness_simulator-001 | 外壳 + 拖放/粘贴 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:162-175 | 基准外壳 + 根容器 `onDragOver/onDragLeave/onDrop/onPaste`，`data-testid="color-blindness-simulator"` | 自研 `views/tools/color_blindness_simulator.rs` + `lib/drag_drop.rs` | M7 | 降级(DIFF-BEH-01) |
| TOOL-color_blindness_simulator-002 | 源图工具栏 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:176-192 | `flex items-center justify-between border-b px-4 py-3`；标题 `source_title` + `Button variant=ghost size=sm`（FolderOpen）testid `cb-open` | 自研 `components/tool_bar.rs` + `component::button` | M7 | 已实现 |
| TOOL-color_blindness_simulator-003 | 文件选择 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:193-204 | `input[type=file][accept=image/*].hidden` testid `cb-file`，change 后重置 value | 自研 `lib/file_dialog.rs` | M7 | 已实现 |
| TOOL-color_blindness_simulator-004 | 四宫格布局 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:206-208 | `grid min-h-0 flex-1 grid-cols-2 grid-rows-2 gap-3 p-3` | 自研 `components/quad_grid.rs`（2×2 等分，内含图片自适应） | M7 | 降级(DIFF-BEH-01) |
| TOOL-color_blindness_simulator-005 | 原图格 / 拖放区 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:211-234 | `rounded-md.border`，dragOver 时 `border-primary bg-primary/5`；标题 `original`；图 `max-h-full max-w-full object-contain`；空态 EyeOff size-8 + `dropzone_hint`，testid `cb-dropzone` | 自研 `lib/drag_drop.rs` 命中高亮 + `gpui::img().object_fit(Contain)` | M7 | 降级(DIFF-BEH-01) |
| TOOL-color_blindness_simulator-006 | 三种模拟格 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:236-267 | 每格标题 `t(LABELS[kind])` + 结果存在时 `<a download="{kind}.png">`（Download size-3 + `save`）hover 样式；图 testid `cb-{kind}`；无结果显示 `-` | `component::button`（ghost 链接式）+ `lib/file_save.rs` | M7 | 降级(DIFF-BEH-01) |
| TOOL-color_blindness_simulator-007 | 像素算法 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:51-63 | sRGB→线性（:41-44）→ Viénot 1999 3×3 矩阵（:35-39，protan/deutan/tritan 三组）→ 线性→sRGB（:46-49）；原地改 RGBA 前三维 | 自研 `lib/color_vision.rs`：`image` crate 逐像素（`RgbaImage`），查表优化 sRGB 线性化；矩阵常量照抄 | M7 | 已实现 |
| TOOL-color_blindness_simulator-008 | 处理限制 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:99-131 | `MAX=1200`，`scale=min(1,MAX/max(w,h))`；canvas 重采样 → `getImageData` → 三种结果 `toDataURL('image/png')`；`cancelled` 防卸载后写状态 | 自研 `lib/image_resample.rs`（`image::imageops::resize`，Lanczos3）；异步 `cx.spawn` + 取消 | M7 | 已实现 |
| TOOL-color_blindness_simulator-009 | 加载错误 | apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:72-89 | 非图片 toast `only_image_files`；读取失败 toast `read_failed{message}`；图片解码失败 toast `error_image_load`（:126） | 自研 `components/toast.rs`（`component::notification`）+ 错误枚举 | M7 | 已实现 |

GPUI 复刻要点：canvas 像素级处理整段换成 `image` crate（读取/缩放/编码 PNG），矩阵算法可直接移植；四宫格每格内的「图片等比 contain + 不撑破」需自研布局（GPUI `img` 尺寸约束），下载改为保存对话框写文件。

#### image_converter · 图片格式转换器 · apps/desktop-tauri/src/tools/ImageConverter.tsx（701 行；graphic；backendId 无；popoutSize 无）

工具职责与主路径：纯前端 canvas 重编码：目标格式（PNG/JPEG/WebP）+ 质量 + 缩放（百分比或精确宽，锁纵横比）+ 背景合成；单文件实时预览，多文件进批量队列串行转换；根容器统一拦截拖放/粘贴图片。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-image_converter-001 | 外壳 + 拖放/粘贴根容器 | apps/desktop-tauri/src/tools/ImageConverter.tsx:361-374 | 基准外壳 + 根 `onDragOver/onDragLeave/onDrop/onPaste`，`data-testid="image-converter"` | 自研 `views/tools/image_converter.rs` + `lib/drag_drop.rs` | M7 | 已实现 |
| TOOL-image_converter-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/ImageConverter.tsx:375-378 | `headerHint=t('...section_hint')`，`searchAnchor="image_converter:config"` | 自研 `components/config_section.rs` | M7 | 已实现 |
| TOOL-image_converter-003 | 目标格式行 | apps/desktop-tauri/src/tools/ImageConverter.tsx:379-392 | Select 默认 `image/png`，选项 PNG/JPEG/WebP（`FORMAT_LABEL` :42-46），`h-7 w-28 text-xs`，testid `ic-format` | `component::select::Select` | M7 | 已实现 |
| TOOL-image_converter-004 | 质量行（仅 JPEG/WebP） | apps/desktop-tauri/src/tools/ImageConverter.tsx:393-416 | 行内**原生** `input[type=range] min=10 max=100 step=1`（`h-1.5 w-32 accent-primary`）+ 数值 `span.w-8.text-right.text-xs`，默认 92，testid `ic-quality`/`ic-quality-value` | `component::slider::Slider`（0.11 无 range 原生控件等价，需自研滑杆或 slider）；数值 Label | M7 | 已实现（Slider 组件 + 数值标签，JPEG/WebP 显示） |
| TOOL-image_converter-005 | 缩放行 | apps/desktop-tauri/src/tools/ImageConverter.tsx:417-441 | 原生 range `min=10 max=200 step=5` + `w-10` 百分比文案；变更同时 `setExactWidth('')` 清精确宽，testid `ic-scale`/`ic-scale-value` | `component::slider::Slider`；联动清空在事件里 | M7 | 已实现（Slider 组件 + 百分比标签，联动清空精确宽度） |
| TOOL-image_converter-006 | 精确宽行 | apps/desktop-tauri/src/tools/ImageConverter.tsx:442-462 | `Input type=number min=1` `h-7 w-28`，placeholder=当前宽或 `auto`；右侧显示 `targetSize.w×h`（testid `ic-out-size`） | `component::input::Input`（number）+ Label | M7 | 已实现 |
| TOOL-image_converter-007 | 背景合成行（仅 JPEG/WebP） | apps/desktop-tauri/src/tools/ImageConverter.tsx:463-499 | Switch `useBg` 默认 true；**原生** `input[type=color] size-6`（jpeg 或 !useBg 时 disabled）；预设 Select `ffffff/000000/0f172a`（`BG_PRESETS` :71）`h-7 w-24`；testids `ic-bg-switch`/`ic-bg-color`/`ic-bg-preset` | `component::switch` + `component::color_picker`（取色器）+ `component::select` | M7 | 已实现（Switch + 色块 + hex Input + 预设 Select） |
| TOOL-image_converter-008 | 图片工具栏动作 | apps/desktop-tauri/src/tools/ImageConverter.tsx:505-578 | 标题 `section_image`；按钮组：选择图片(ghost, `ic-open`)；批量模式→运行(`ic-batch-run`，loading 文案 `batch_running`)/全部下载(`ic-batch-download-all`)/清空(`ic-batch-clear`)；单文件→清空(`ic-clear`，disabled=!image)/转换导出(`ic-download`，disabled=!preview) | 自研 `components/tool_bar.rs` + `component::button`（ghost/primary） | M7 | 已实现（工具内工具栏：选择图片/清除/转换并导出；批量：运行/全部下载/清除） |
| TOOL-image_converter-009 | 文件选择 | apps/desktop-tauri/src/tools/ImageConverter.tsx:579-591 | `input[type=file][accept=image/*][multiple].hidden`，testid `ic-file`；选完重置 value | 自研 `lib/file_dialog.rs`（多选） | M7 | 已实现（pick_files 多选 + 扩展名过滤） |
| TOOL-image_converter-010 | 拖放区三态 | apps/desktop-tauri/src/tools/ImageConverter.tsx:594-697 | `min-h-0 flex-1 overflow-auto`（普通 div，禁 Radix ScrollArea）+ 内层 `flex h-full min-h-full flex-col items-center justify-center gap-2 p-4`；batchMode→批量列表 / image→原图 `max-h-[55%]` + 转换预览 `max-h-40` + 信息 / 空态 FileImage size-8；testid `ic-dropzone` | 自研 `components/drop_zone.rs`；批量列表用 `component::list` | M7 | 已实现（空态/单图预览+转换预览/批量列表三态，居中空态） |
| TOOL-image_converter-011 | 批量列表项 | apps/desktop-tauri/src/tools/ImageConverter.tsx:616-658 | `ul.space-y-1.overflow-auto` max-w-2xl；每项文件名 truncate(title)、输入字节、输出字节（primary）、错误（destructive，testid `ic-batch-item-error`）、单项下载；testid `ic-batch-list`/`ic-batch-item` | 自研 `components/batch_list.rs` | M7 | 已实现（批量列表：文件名、输入/输出字节、错误、单项下载） |
| TOOL-image_converter-012 | 转换管线 | apps/desktop-tauri/src/tools/ImageConverter.tsx:173-201 | canvas 设 `targetSize`，`imageSmoothingQuality='high'`；JPEG 或（WebP 且 useBg）先 `fillStyle=#bgColor`（非法 hex 回退 `ffffff`）再 `drawImage`；`toDataURL(format, quality/100)`；无 ctx 时 toast `error_canvas` | 自研 `lib/image_codec.rs`：`image` crate 解码 + `image::imageops::resize`（Lanczos3）+ `DynamicImage` 编码 JPEG/WebP，质量参数 1-100 | M7 | 已实现 |
| TOOL-image_converter-013 | 实时重转与防抖 | apps/desktop-tauri/src/tools/ImageConverter.tsx:205-239 | 参数变更 250ms 防抖重转；`converting` 状态；字节数按 `base64.length*3/4` 近似；`cancelled` 防卸载写状态 | `cx.spawn` + `Timer::after(250ms)` + 取消；字节数直接取编码后 len | M7 | 已实现（250ms 防抖重转） |
| TOOL-image_converter-014 | 批量执行 | apps/desktop-tauri/src/tools/ImageConverter.tsx:305-323 | `runBatch(batch,{run,onUpdate,shouldStop:()=>false})` 串行；结束 toast：有错 `batch_partial{done,error}`（warning）否则 `batch_done{count}` | 自研 `lib/batch.rs`（串行队列 + 状态枚举 pending/done/error）；`component::notification` | M7 | 已实现（串行批量 + 完成/部分失败状态行） |
| TOOL-image_converter-015 | 入口分流 | apps/desktop-tauri/src/tools/ImageConverter.tsx:113-157 | 过滤 `image/*`；0 张 toast `only_image_files`；1 张实时预览（重置精确宽/缩放/批量）；≥2 张 `makeBatchItems` 进批量并清空单图 | 自研 `lib/image_intake.rs` 同分流 | M7 | 已实现（0 张提示 / 1 张预览 / ≥2 张批量） |
| TOOL-image_converter-016 | 下载命名 | apps/desktop-tauri/src/tools/ImageConverter.tsx:241-257 | 文件名 `{base}{-WxH}.{png\|jpg\|webp}`（尺寸变化才带后缀），`downloadBlob`；toast `exported_with_size{format,size}` | 自研 `lib/file_save.rs`（保存对话框 + 默认文件名） | M7 | 已实现（{base}{-WxH}.{ext} 命名 + 导出状态行） |

GPUI 复刻要点：浏览器 canvas 的重采样/编码整段自研（`image` crate 的 resize 与 JPEG/WebP 编码器，质量参数语义要对齐 92/100）；`<input type=range>` 与 `<input type=color>` 无原生等价，需 `component::slider` 与 `component::color_picker`（0.11 已核实存在）；难点在「原图 + 转换后预览 + 批量列表」三态共存时的滚动与等比 contain。

#### png_compressor · PNG 压缩器 · apps/desktop-tauri/src/tools/PngCompressor.tsx（594 行；graphic；backendId 无（走独立 `png_compress` 命令）；popoutSize 无）

工具职责与主路径：读 PNG → base64 传 Rust `png_compress`（无损 OxiPNG preset 1/2/4/6；有损调色板量化 64/128/192/255 + Floyd-Steinberg 抖动）→ 左右并排原图/压缩图、体积与节省比例；多文件批量串行。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-png_compressor-001 | 外壳 + 拖放/粘贴 | apps/desktop-tauri/src/tools/PngCompressor.tsx:251-264 | 基准外壳 + 根 `onDragOver/onDragLeave/onDrop/onPaste`，`data-testid="png-compressor"` | 自研 `views/tools/png_compressor.rs` + `lib/drag_drop.rs` | M7 | 已实现 |
| TOOL-png_compressor-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/PngCompressor.tsx:265-268 | `headerHint=t('...section_hint')`，`searchAnchor="png_compressor:config"` | 自研 `components/config_section.rs` | M7 | 已实现 |
| TOOL-png_compressor-003 | 模式分段控件 | apps/desktop-tauri/src/tools/PngCompressor.tsx:269-296 | `Tabs value={lossless?'lossless':'lossy'}`，`TabsList h-7 w-fit`，两个 `TabsTrigger px-2 py-0.5 text-xs`，testid `pc-mode-lossless`/`pc-mode-lossy`（二选一语义，符合 AGENTS.md 红线） | `component::tab::TabBar`（28px 高） | M7 | 已实现 |
| TOOL-png_compressor-004 | 无损等级行 | apps/desktop-tauri/src/tools/PngCompressor.tsx:297-315 | Select 默认 `'2'`，选项 1/2/4/6（`LOSSLESS_LEVELS` :53-58，OxiPNG preset），`h-7 w-40 text-xs`，testid `pc-level` | `component::select::Select` | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-005 | 有损颜色数行 | apps/desktop-tauri/src/tools/PngCompressor.tsx:318-335 | Select 默认 `'192'`，选项 64/128/192/255（`COLOR_OPTIONS` :61），255 显示 `colors_max`，testid `pc-colors` | `component::select::Select` | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-006 | 抖动行 | apps/desktop-tauri/src/tools/PngCompressor.tsx:336-347 | Switch 默认 false（Floyd-Steinberg），testid `pc-dither` | `component::switch::Switch` | M7 | 已实现 |
| TOOL-png_compressor-007 | 图片工具栏动作 | apps/desktop-tauri/src/tools/PngCompressor.tsx:355-429 | 选择 PNG(ghost, `pc-open`)；批量→运行(`pc-batch-run`)/全部下载(`pc-batch-download-all`)/清空(`pc-batch-clear`)；单文件→清空(`pc-clear`)/压缩(`pc-compress`，busy 时 `compressing` 文案且 disabled) | 自研 `components/tool_bar.rs` + `component::button` | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-008 | 文件选择 | apps/desktop-tauri/src/tools/PngCompressor.tsx:430-442 | `input[type=file][accept="image/png,.png"][multiple].hidden`，testid `pc-file` | 自研 `lib/file_dialog.rs`（PNG 过滤、多选） | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-009 | 拖放区三态 | apps/desktop-tauri/src/tools/PngCompressor.tsx:445-510 | 普通 overflow-auto + 内层 `flex h-full min-h-full flex-col items-center justify-center gap-2 p-4`；批量列表/单图对比/空态 FileImage size-8，testid `pc-dropzone` | 自研 `components/drop_zone.rs` | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-010 | 原图/压缩并排 | apps/desktop-tauri/src/tools/PngCompressor.tsx:514-581 | `grid grid-cols-2 gap-3 max-w-2xl`；左原图 `max-h-56` + `pane_original{size}`；右：结果图 `data:image/png;base64,` `max-h-56`、输出字节（节省时 primary 加粗）、`saving_percent`/`increase_percent`、`duration_ms`、`colorsUsed color_unit`、`Button variant=outline` 保存（`pc-download`）；无结果 `pane_pending` | 自研 `views/tools/png_compressor.rs` 双栏对比；`component::button` | M7 | 已实现 |
| TOOL-png_compressor-011 | 批量列表 | apps/desktop-tauri/src/tools/PngCompressor.tsx:467-509 | 文件/输入字节/输出字节/错误/单项下载；顶部 `batch_summary{count,done}` + `batch_saved{size}`；testid `pc-batch-list`/`pc-batch-item` | 自研 `components/batch_list.rs` | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-012 | 后端调用 | apps/desktop-tauri/src/tools/PngCompressor.tsx:121-153 | `invokeCommand<PngCompressResult>('png_compress',{base64,params:{lossless,level: lossless?Number(level):undefined,colors:...,dither:...}})`；结果 `{base64,inputBytes,outputBytes,colorsUsed,durationMs}`；成功/失败 toast | 自研 `views/tools/png_compressor.rs` 直接调 `qraft-core` 的 png 压缩模块（`media/png_compress`），返回结构体同字段 | M7 | 已实现 |
| TOOL-png_compressor-013 | 批量单项 | apps/desktop-tauri/src/tools/PngCompressor.tsx:164-188 | 读文件→base64→同一 `png_compress` 参数→产物下载闭包；`runBatch` 串行 + 结束 toast `batch_partial`/`batch_done`（:190-208） | 自研 `lib/batch.rs` + 直接调用 | M7 | 降级(DIFF-BEH-01) |
| TOOL-png_compressor-014 | 下载命名 | apps/desktop-tauri/src/tools/PngCompressor.tsx:155-161 | 输出名 `{base}.min.png`（无损）/`{base}.q.png`（有损）；`base64ToBytes` → Blob → `downloadBlob` | 自研 `lib/file_save.rs` | M7 | 已实现 |
| TOOL-png_compressor-015 | PNG 校验 | apps/desktop-tauri/src/tools/PngCompressor.tsx:81-83 | `isPng`：`!file.type` 或 `image/png` 或文件名 `.png` 结尾任一即接受（单/批量共用） | 自研 `lib/image_intake.rs` 同规则 | M7 | 已实现 |
| TOOL-png_compressor-016 | 节省比例 | apps/desktop-tauri/src/tools/PngCompressor.tsx:243-247 | `round((1 - output/input)*100)`，负数表示变大（走 `increase_percent`） | 自研 view 内计算，`Label` + tabular-nums | M7 | 已实现 |

GPUI 复刻要点：压缩引擎已在 Rust（`png_compress` 命令），迁移时把命令薄层改为直接调 `qraft-core`，参数（OxiPNG preset / 调色板颜色数 / 抖动）原样保留；难点是无损/有损表单随模式整组切换、以及「压缩前/后双栏等比预览」在同高卡片里不互相撑高。

#### markdown_editor · Markdown 编辑器 · apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx（1770 行；text；backendId 无；popoutSize 有（1000×720））

工具职责与主路径：多文档 Markdown 编辑器（独立窗口，1000×720）。左大纲卡 + 右主卡（多文档 Tab → 路径栏 → 格式工具条 → TipTap 所见编辑器或 Monaco 源码 → 状态栏）；文件打开/保存/另存为/冲突三选、导出 HTML/MD/打印、复制富文本，依赖 `markdown-render`（marked + KaTeX + Mermaid + DOMPurify）、`markdownEditorDocsStore`（localStorage 持久化）。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-markdown_editor-001 | 外壳 + 左右两卡 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1222-1301 | 根 `flex h-full min-h-0 flex-col bg-background-layer`（testid `markdown-editor`，**不是** `h-full flex-col overflow-hidden rounded-lg border` 外壳）；内层 `flex h-full min-h-0 w-full min-w-0 flex-1 gap-0.5 overflow-hidden`；左卡 `rounded-lg border bg-sidebar shadow-sm` 宽 = `outlineOpen ? outlineWidth : 0`，右卡 `rounded-lg border bg-background shadow-sm` | `apps/desktop-gpui/src/ui/tools/markdown_editor.rs`（源码 + 预览） | M6 | 降级(DIFF-BEH-01) |
| TOOL-markdown_editor-002 | 左大纲卡（标题/折叠/计数/列表/空态） | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1226-1298 | 标题按钮 h-7 显 ChevronDown + `outline_title` + 计数 badge（primary/15）；列表项 `outline-item` 按 level 缩进（`paddingLeft: 0.5 + (level-1)*0.625rem`）、`data-active` 高亮、点击 `handleOutlineJump`；无标题显 `outline_empty`；testid `outline-panel`/`md-outline-collapse`/`outline-empty`/`outline-item` | `ui/tools/markdown_editor.rs` 左侧大纲卡（`md-outline-panel`）：折叠/计数/级别缩进/空态/点击联动预览与源码 | M6 | 已实现 |
| TOOL-markdown_editor-003 | 大纲拖拽分隔条 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:483-583 | `OutlineResizeHandle`：2px 透明点击区，hover/拖拽亮主色线；拖拽夹取 `SIDEBAR_MIN/MAX_WIDTH`、隐藏滞回、隐藏态右拖恢复；写 store `outlineWidth`（testid `md-outline-resize`） | `ui/tools/markdown_editor.rs` 用 `h_resizable` 实现大纲栏拖拽（160–420px 夹取）；宽度与 `outlineOpen`/`outlineListOpen` 经 `tool_prefs.markdown_editor_ui_v1` 防抖持久化并在启动时还原；无隐藏态滞回拖拽 | M6 | 降级(DIFF-UI-06) |
| TOOL-markdown_editor-004 | 多文档 Tab 栏 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:900-1445 | h-7 `ScrollArea`（horizontal, type=hover）内 `role=tablist`；Tab `min-w-[120px] max-w-52`、active 3px 底边 primary；pin 图标 `md-doc-tab-pin`、dirty 圆点 `md-doc-tab-dirty` 与 × `md-doc-tab-close` 共用槽位（group-hover 互换）；中键关、Enter/Space 切；右键菜单「激活/固定/重命名/关闭」；固定或未保存走 `UnsavedPopover`（`md-doc-close-dialog`）；右侧 `md-doc-new` 40px 新建按钮 | `ui/tools/markdown_editor.rs` 多文档 Tab 栏（新建/切换/固定排序/脏点/中键与 × 关闭、右键菜单激活/固定/重命名/关闭、固定与未保存关闭确认条） | M6 | 已实现 |
| TOOL-markdown_editor-005 | 路径栏 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1447-1460 | h-[26px] 标题栏：有 path 用 `PathBreadcrumb`（`md-path-breadcrumb`），纯草稿显示 `md-path-title` | `ui/tools/markdown_editor.rs` 路径栏（`md-path-bar` h26：有路径按 ` › ` 拼接分段，无路径显示文档标题） | M6 | 已实现 |
| TOOL-markdown_editor-006 | 格式工具条（所见态） | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1462-1563 | h-9 横滚工具条；`tb()` 生成 icon/文字按钮（h-6，active 用 `bg-accent`），`aria-pressed`、`onClick` 先 `chain().focus()`；按钮：粗体/斜体/删除线/行内代码 / H1/H2/引用/无序/有序/任务列表/插入 3×3 表格，testid `fmt-*` | `ui/tools/markdown_editor.rs` 的标记插入工具条 | M6 | 已实现 |
| TOOL-markdown_editor-007 | 视图模式切换 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1564-1590 | 两个图标按钮 `md-mode-wysiwyg`（PenLine）/`md-mode-source`（FileCode），active `bg-accent`；切换前 `flushEditor()` 落盘、清 `mdSelection`、重置光标 | GPUI 提供分屏/源码/预览三态切换（`md-view-{split,source,preview}`）；无 ProseMirror WYSIWYG | M6 | 降级(CAP-04) |
| TOOL-markdown_editor-008 | 大纲开关 + 主题选择 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1591-1620 | `md-outline-toggle`（List 图标 aria-pressed）；主题 `Select` `h-6 w-28 text-xs`，5 项 typora/github/newsprint/pixyll/night（typora 显 `theme_qraft`） | 大纲开关（`md-outline-toggle`）+ 5 套排版主题 `Select`（Qraft/GitHub/Newsprint/Pixyll/Night），预览配色/代码块随主题切换 | M6 | 已实现 |
| TOOL-markdown_editor-009 | 复制富文本 / 导出菜单 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1621-1665 | `btn-copy-rich` 纯文字按钮 → `writeClipboardRichText`；`btn-export` DropdownMenu 四项：导出 HTML（`export-html-file`）、导出 MD（`export-md-file`）、打印（`export-print` → `window.print()`）、复制 HTML 源码（`copy-html-source`） | 复制富文本（`arboard::set_html`）+ 文件菜单导出 HTML/Markdown、复制 HTML 源码；缺打印 | M6 | 降级(DIFF-BEH-01) |
| TOOL-markdown_editor-010 | 所见编辑区（TipTap） | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1706-1727 | 容器 `relative min-h-0 flex-1 overflow-y-auto bg-card`（`md-editor-scroll`），内层 `px-6 py-5`；`WysiwygDoc key={doc.id}` 直装正文；扩展：StarterKit(codeBlock:false)+CodeBlockLowlight+TaskList+TaskItem+Table/Row/Header/Cell+MdImage+Placeholder+AlertBlock+MathInline+MathBlock+MermaidBlock+Markdown(transformPastedText) | **降级**：GPUI 无 ProseMirror/TipTap，不自研富文本内核；改为「源码编辑 + 只读预览分栏」或自研 block 级编辑器（占用 M6 主要工作量）；须在 00 差异表登记「去掉所见即所得」 | M6 | 砍掉(CAP-04) |
| TOOL-markdown_editor-011 | 源码编辑区（Monaco） | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1668-1705 | `CodeEditor` `language="markdown"`、`value=activeDoc.content`、`embedded`、`showStatusBar/showPaste/showOpenFile/showClear=false`、`onMount` 注册 `sourceRef`（setPosition/revealLineInCenter/focus）与光标/选区回调；testid `md-source` | `ui/tools/markdown_editor.rs` 的 `EditorState` 源码编辑器 | M6 | 已实现 |
| TOOL-markdown_editor-012 | 状态栏 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:229-308、1731-1740 | `MdStatusBar`：左源码光标行列 `status_cursor` / 所见当前章节 `status_section`；右选区字数 `status_selection` + 汇总 `status_summary{words,chars,lines}` + 阅读时间 + 编码 `md-status-encoding` + 大小 `md-status-size`；`border-t border-input px-2 py-0.5 text-xs tabular-nums` | `ui/tools/markdown_editor.rs::status_bar`（左源码光标行列 / 预览当前章节；右选区字数、字数汇总+阅读时间、编码、大小与能力提示） | M6 | 已实现 |
| TOOL-markdown_editor-013 | 文档状态与持久化 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:596-617、734-756 | `useMdEditorDocsStore`：docs/activeDocId/pinned/dirty(`content !== savedContent`)/encoding；hydrate 启动还原、无文档时新建示例 `getSampleMarkdown()`、变更按 `persistDelayFor(total)` 防抖 `persistDocs()`；`mdLiveStore` 存光标/选区（局部订阅避免整页重渲染） | `ui/tools/markdown_editor.rs`：与 Tauri 共槽 `tool_prefs.markdown_preview_docs_v1` 还原/防抖持久化 docs+activeDocId+pin/dirty/mtime/savedContent；首次无草稿注入本地化示例文档；源码光标/选区缓存供状态栏刷新 | M6 | 已实现 |
| TOOL-markdown_editor-014 | 文件打开/保存/冲突 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:809-962 | 打开 `openTextFileDialog`，二进制 `err_file_binary` 带「仍要打开」action→`forceOpenFile`，超大 `err_file_too_large`；保存 `saveToPathEncoded(path, content, encoding, expectMtime)`，`ERR_FILE_MODIFIED` → `FileModifiedDialog`（覆盖/对比/重载/取消）；另存为 `saveWithDialogEncoded`；无 path 时用标题生成 `{title}.md` | `ui/tools/markdown_editor.rs` 的打开/保存/另存为 + mtime 冲突；上限 20MB 与 Tauri `EDITOR_FILE_MAX_BYTES` 一致，超限文案带文件名；无二进制「仍要打开」强制入口、冲突弹窗为一键覆盖 | M6 | 降级(DIFF-BEH-01) |
| TOOL-markdown_editor-015 | 导出与剪贴板 | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1014-1081 | `currentHtml()`：源码模式走 `renderMarkdown().html`，所见模式 `sanitizeMarkdownHtml(ed.getHTML())` + `assignHeadingIds` 注入 slug；导出 HTML 用 `buildStandaloneHtml`+`saveStandaloneHtml`，导出 MD 用 `saveTextFile`；复制失败 `showAlert(destructive)` | 导出独立 HTML/Markdown、复制富文本与 HTML 片段；源码+受限预览无 TipTap HTML 输出 | M6 | 降级(DIFF-BEH-01) |
| TOOL-markdown_editor-016 | 菜单/快捷键/外部修改/handoff | apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1084-1166、760-805 | `useToolMenus` 文件菜单（新建/打开/保存/另存为/关闭，带快捷键标签与 testid `md-toolbar-*`）；`useToolShortcut` 绑 save_file/open_file/save_all/new_file/close_editor；切 Tab 比对 `fileMtimeMs` 弹 `external_modified_hint`；`useToolHandoff` 接收注入文档 | `apps/desktop-gpui/src/ui/tools/markdown_editor.rs`（源码 + 预览） | M6 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：全仓库最难的一件——TipTap/ProseMirror 所见编辑器与 Monaco 源码窗在 GPUI 均无等价物，必须自研编辑内核（或按 00 差异表降级为「源码 + 预览」）；渲染管线依赖 marked + highlight.js + KaTeX + Mermaid + DOMPurify 五个 JS 库，迁到 Rust 需 `pulldown-cmark` + `syntect`（等价 highlight.js），KaTeX/Mermaid 无 Rust 移植，只能内嵌 JS 运行时、改为图片或降级为源码块（三案都须登记差异表）；多文档 Tab + 大纲 + 状态栏的联动收益高、可先落。

#### image_metadata · 图片元数据查看器 · apps/desktop-tauri/src/tools/ImageMetadata.tsx（387 行；graphic；backendId 无；popoutSize 无）

工具职责与主路径：纯前端字节直读（零 IPC/零网络）——PNG chunk 表、JPEG EXIF 相机字段、WebP/GIF/BMP 容器头全部由 `image-metadata-utils` 解析；布局照 CertificateDecoder 左右分栏：左预览框 + 右结构化结果（文件/结构/EXIF/文本/chunk 分节），支持拖放与 Ctrl+V 粘贴。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-image_metadata-001 | 外壳 + 拖放/粘贴根容器 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:135-149 | 基准外壳 + 根 `onDragOver`（仅 `types.includes('Files')` 才 preventDefault 并置 dragOver）、`onDragLeave`、`onDrop`、`onPaste`；testid `image-metadata` | 自研 `views/tools/image_metadata.rs` + `lib/drag_drop.rs` | M7 | 已实现 |
| TOOL-image_metadata-002 | 左右分栏与空态骨架 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:150-152、220-223 | `ResizablePanelGroup orientation="horizontal"`；左 `defaultSize="45" minSize="20"`（border-r），右 `defaultSize="55" minSize="20"`（border-l）；`ResizableHandle withHandle` | `component::resizable::Resizable` | M7 | 已实现 |
| TOOL-image_metadata-003 | 预览标题栏动作 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:157-182 | 26px 标题栏：`title_preview` + 纯文字按钮「打开文件」`im-open`（FolderOpen size-3.5）/「清除」`im-clear`（X，有文件才显示） | 自研 `components/panel_header.rs` + `component::button`（ghost/text 变体） | M7 | 降级(DIFF-UI-06) |
| TOOL-image_metadata-004 | 文件选择 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:184-195 | `input[type=file][accept="image/*,.png,.jpg,.jpeg,.webp,.gif,.bmp"]` hidden，testid `im-file`，选完重置 value | 自研 `lib/file_dialog.rs`（扩展名过滤，单文件） | M7 | 已实现 |
| TOOL-image_metadata-005 | 预览 / 拖放态 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:196-217 | `min-h-0 flex-1 overflow-auto`（普通 div，dragOver 时 `bg-primary/5`）；有图：`flex h-full min-h-full items-center justify-center p-4` + `img max-h-full max-w-full object-contain`（`im-preview`）；无图：FileImage size-8 + `dropzone_hint` 垂直居中 | 自研 `components/drop_zone.rs` + `lib/image_decode.rs`（GPUI `img` 等比 contain） | M7 | 已实现 |
| TOOL-image_metadata-006 | 结果标题栏 + 复制 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:224-229、107-133 | 26px 标题栏 `title_output`；右侧 `CopyAction text={copyText}`（`im-copy`），`copyText` 由 `reportToText` 生成、标签全部经 i18n（文件/EXIF/文本/chunk 分节） | 自研 `components/copy_action.rs`；纯文本拼接在 Rust 内完成 | M7 | 降级(DIFF-BEH-01) |
| TOOL-image_metadata-007 | 解析错误态 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:235-242 | `role="alert"` `border-destructive bg-destructive/10 text-destructive whitespace-pre-wrap`（`im-error`）；解析抛错时仍保留文件名/大小 | `component::alert::Alert`（destructive） | M7 | 已实现 |
| TOOL-image_metadata-008 | 文件分节 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:245-259 | `section_file`：文件名 / `formatBytes(size)` / `formatLabel`；字段行 `FieldValue` 左 40 宽标签 + 右 `break-words` 值（`im-field-*`） | 自研 `components/field_row.rs`（`component::description_list` 可承载） | M7 | 已实现 |
| TOOL-image_metadata-009 | 结构分节 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:261-323 | `section_structure`：尺寸 `W × H`、位深、色彩（colorInfo）、DPI、交错（是/否）、透明（是/否）、帧数（动画时附 `value_animated`）、背景色；各字段 null 时不渲染 | 自研 view 内条件行渲染（同 FieldValue） | M7 | 降级(DIFF-BEH-01) |
| TOOL-image_metadata-010 | EXIF 分节 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:325-332 | `exif.length > 0` 才显示；逐项 `FieldValue label={e.name} value={e.value}`（tag 作 key） | 自研 view；`table`（`component::table`）可选 | M7 | 降级(DIFF-BEH-01) |
| TOOL-image_metadata-011 | 文本分节 + PNG chunk 表 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:334-371 | `section_text`：keyword + 文本（compressed 时后缀 `(zlib)`）；`section_chunks`：`table` 两列（chunk_type/chunk_size），type 用 `font-mono text-xs`、size `formatBytes` + tabular-nums | `component::table::Table`；等宽文本用 `component::text` 或自研 mono 字体 | M7 | 降级(DIFF-BEH-01) |
| TOOL-image_metadata-012 | 解析与加载链路 | apps/desktop-tauri/src/tools/ImageMetadata.tsx:58-103、373-380 | `loadFile`：`readFileAsDataUrl`→`base64ToBytes`→`parseImageMetadata(bytes)`；异常时塞 `error` 到 report；拖放只取第一个文件、粘贴用 `clipboardMediaFiles(isImageFile)`；空态 AlertCircle size-4 + `empty_hint` 水平垂直居中 | 自研 `lib/image_metadata/`（PNG chunk 扫描 / EXIF TIFF 解析 / 容器头探测，纯 Rust 无 crate 依赖风险）；空态 `component::empty::Empty` | M7 | 已实现 |

GPUI 复刻要点：解析全在纯函数里，可 1:1 移植成 Rust `image` 生态（PNG chunk 与 EXIF 需手写 TIFF 解析或引入自研 `lib/image_metadata`，避免新增重依赖）；真正的适配点是「拖放/粘贴统一入口」与左预览 `img` 的等比 contain；另注意 `parseImageMetadata` 对空字节也要返回可渲染结构（错误态复用同一 report）。

#### video_to_gif · 视频转 GIF · apps/desktop-tauri/src/tools/VideoToGif.tsx（417 行；converter；backendId 无（走独立 `gif_encode` 命令）；popoutSize 无）

工具职责与主路径：前端 `<video>` 按时间轴 seek 抽帧（canvas 取 RGBA）+ Rust `gif_encode` 编码（GIF89a 全局调色板中位切分 ≤256 色、LZW 压缩、NETSCAPE2.0 无限循环）；参数为片段起止、帧率 5/10/15/24、输出宽度 320/480/640/854。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-video_to_gif-001 | 外壳 + 拖放/粘贴根容器 | apps/desktop-tauri/src/tools/VideoToGif.tsx:219-233 | 基准外壳 + 根 `onDragOver`（Files 才拦截）/`onDragLeave`/`onDrop`/`onPaste`；testid `video-to-gif` | 自研 `views/tools/video_to_gif.rs` + `lib/drag_drop.rs` | M7 | 降级(DIFF-BEH-01) |
| TOOL-video_to_gif-002 | ConfigSection 头 | apps/desktop-tauri/src/tools/VideoToGif.tsx:234-237 | `headerHint=section_hint`，`searchAnchor="video_to_gif:config"` | 自研 `components/config_section.rs` | M7 | 已实现 |
| TOOL-video_to_gif-003 | 片段起止行 | apps/desktop-tauri/src/tools/VideoToGif.tsx:238-267 | 两个 `Input type=number min=0 step=0.1` `h-7 w-20 text-xs`（`vtg-start`/`vtg-end`），中间 `→`；右侧 `/Ns` 显示总时长；未载入时 disabled | `component::input::Input`（number） | M7 | 已实现 |
| TOOL-video_to_gif-004 | 帧率行 | apps/desktop-tauri/src/tools/VideoToGif.tsx:268-281 | Select 默认 10，选项 `FPS_OPTIONS=[5,10,15,24]`，`h-7 w-28 text-xs`，testid `vtg-fps` | `component::select::Select` | M7 | 已实现 |
| TOOL-video_to_gif-005 | 输出宽度行 | apps/desktop-tauri/src/tools/VideoToGif.tsx:282-295 | Select 默认 480，选项 `WIDTH_OPTIONS=[320,480,640,854]`，`h-7 w-28`，testid `vtg-width`；`WIDTH_MAX=1920` 硬上限（Rust MAX_DIM 更保守） | `component::select::Select` | M7 | 已实现 |
| TOOL-video_to_gif-006 | 工作台标题与动作 | apps/desktop-tauri/src/tools/VideoToGif.tsx:298-343 | 标题 `section_video`；按钮组：选择视频（ghost `vtg-open`）/清空（`vtg-clear`，disabled=!videoMeta）/转换（primary `vtg-convert`，running 时文案 `running` 且 disabled）/下载（outline `vtg-download`，仅 result 有） | 自研 `components/tool_bar.rs` + `component::button` | M7 | 已实现 |
| TOOL-video_to_gif-007 | 文件选择 | apps/desktop-tauri/src/tools/VideoToGif.tsx:344-355 | `input[type=file][accept="video/*"]` hidden，testid `vtg-file`，选完重置 value | 自研 `lib/file_dialog.rs`（视频过滤） | M7 | 已实现 |
| TOOL-video_to_gif-008 | 拖放区三态 | apps/desktop-tauri/src/tools/VideoToGif.tsx:356-364 | 普通 `min-h-0 flex-1 overflow-auto rounded-md border`（dragOver 变 primary 边/底色）；内层 `flex h-full min-h-full flex-col items-center justify-center gap-2 p-4`；testid `vtg-dropzone`（禁 Radix ScrollArea，否则空态无法垂直居中） | 自研 `components/drop_zone.rs`（三态容器） | M7 | 已实现 |
| TOOL-video_to_gif-009 | 结果预览与信息 | apps/desktop-tauri/src/tools/VideoToGif.tsx:365-381 | `img src="data:image/gif;base64,{result.base64}"` `max-h-[70%] max-w-full object-contain`（`vtg-result`）；`vtg-result-info` 显示帧数/色数/体积/耗时 | 自研 view；GIF 首帧预览需 `image` crate 解码（或直接显示抽帧首帧代替） | M7 | 已实现 |
| TOOL-video_to_gif-010 | 视频信息与进度 | apps/desktop-tauri/src/tools/VideoToGif.tsx:382-405 | 载入态显示 `name · Ns · size`（`vtg-info`）；seek 阶段 `progress_frames{done,total}`（`vtg-progress`）；encode 阶段 `progress_encode`；busy 无 phase 时 `running` | `component::progress::Progress` + 自研事件通道（抽帧进度回传） | M7 | 降级(DIFF-BEH-01) |
| TOOL-video_to_gif-011 | 载入视频 | apps/desktop-tauri/src/tools/VideoToGif.tsx:90-113 | 校验 `file.type.startsWith('video/')` 否则 `only_video_files`；`readFileAsDataUrl`→隐藏 `<video preload=metadata>` 读 duration（onerror `error_decode`）；默认片段 `0 ~ min(3, floor(duration))` | **降级/自研**：GPUI 不内置视频解码，需 `lib/media_probe.rs`（ffprobe 或 mp4 容器解析读 duration）；须在 00 差异表登记外部 ffmpeg 依赖 | M7 | 已实现 |
| TOOL-video_to_gif-012 | 抽帧管线 | apps/desktop-tauri/src/tools/VideoToGif.tsx:116-155 | 起止夹取 + `end<=start` → `invalid_range`；`outW=min(width,1920)`、等比 `outH`；canvas `willReadFrequently`、`imageSmoothingQuality='high'`；逐帧 `seekVideo`（等 `seeked` 事件）→ `drawImage` → `getImageData` 取 RGBA 数组；每帧 `setProgress` | **降级/自研**：抽帧改用 ffmpeg `-ss/-vf scale` 管道导出 RGBA 帧（`lib/media_extract.rs`），或 `ffmpeg-next`；canvas 缩放语义（smoothing high）改 ffmpeg `scale` 默认滤镜 | M7 | 已实现 |
| TOOL-video_to_gif-013 | 后端 GIF 编码 | apps/desktop-tauri/src/tools/VideoToGif.tsx:156-171 | `invokeCommand('gif_encode', {input:{width,height,frames,params:{frameDelayMs: round(1000/fps)}}})`；返回 `{base64,outputBytes,frames,colorsUsed,durationMs}`；成功 toast `done{frames,size}`，失败 `failed{message}` | 编码引擎已在 Rust（`qraft-core` 的 gif 编码：中位切分调色板 + LZW）；迁到 GPUI 直接函数调用，帧数据走 `&[u8]` 而非 JSON 序列化 | M7 | 已实现 |
| TOOL-video_to_gif-014 | 下载与命名 | apps/desktop-tauri/src/tools/VideoToGif.tsx:182-188 | 文件名 `{base}.gif`（去扩展名，空则 `video`）；`base64ToBytes` → `Blob image/gif` → `downloadBlob` | 自研 `lib/file_save.rs`（保存对话框 + 默认名） | M7 | 已实现 |

GPUI 复刻要点：唯一的硬边界是视频解码——GPUI 无 WebView `<video>`，抽帧必须落到 ffmpeg 外部进程（或 `ffmpeg-next` 链接），这意味着要引入运行时依赖并把「seek 精度 + 等比缩放」语义对齐 canvas；编码端已在 Rust 可直接复用，是本案最轻的部分；若暂不引入 ffmpeg，本工具应在 00 差异表登记为「延后/降级」。


## 工具台账第 3 组（复杂 / 重资产工具，14 个）


> 覆盖 14 个 toolId：text_compare、duplicate_detector、ulid_generator、nanoid_generator、hmac_generator、otp_generator、aes_crypto、basic_auth_generator、ipv4_subnet_calculator、json_csv_converter、text_editor、pdf_editor、office_editor、folder_analyzer。
> 里程碑按 spec §1 的规模档执行：8 个轻量工具落在 **M3/M4**（虽由本组分配），text_compare/duplicate_detector/folder_analyzer 落 **M5**，text_editor 落 **M6**，pdf_editor/office_editor 落 **M7**；GPUI 目标统一落到 gpui-component 0.11 的真实模块或自研 `apps/desktop-gpui/` 文件。
> 证据均为仓库当前代码的真实行号；配置区一律指 `ConfigSection/ConfigRow`（`apps/desktop-tauri/src/components/config-card`），壳层布局与 CodeEditor 槽位契约见 01a/01b 组。

#### ulid_generator · ULID 生成器 · apps/desktop-tauri/src/tools/UlidGenerator.tsx（80 行；单文件；generator；backendId 无）

工具职责与主路径：纯前端 `crypto.getRandomValues` 生成按毫秒时间戳有序的 26 位 Crockford Base32 ULID，数量可配置，结果进只读 CodeEditor。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-ulid_generator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/UlidGenerator.tsx:36-43 | `flex h-full flex-col overflow-hidden rounded-lg border bg-background shadow-sm` 卡片；ConfigSection `headerHint=tools.ulid_generator.section_hint`、`searchAnchor=ulid_generator:config` | 自研 `views/tool_panel.rs` 的 `ToolCard`+`ConfigSection`；`component::v_flex` | M3 | 已实现 |
| TOOL-ulid_generator-002 | 数量行 | apps/desktop-tauri/src/tools/UlidGenerator.tsx:44-58 | caption `tools.ulid_generator.count`、captionHint `count_hint`；Input `type=number min=1 max=100` 默认 `count=5`，`h-7 w-24 text-xs`，aria-label `count_aria` | `views/tool_panel.rs::ConfigRow` + `component::input::NumberInput`（stepper 关闭） | M3 | 已实现 |
| TOOL-ulid_generator-003 | 生成动作与夹取 | apps/desktop-tauri/src/tools/UlidGenerator.tsx:22-26,68-73 | `Math.min(100, Math.max(1, Math.floor(count) \|\| 1))` 兜底，`Array.from({length:n})` 逐行 join `\n`；HeaderAction 图标 Play + `tools.ulid_generator.generate` | `component::button::Button`（ghost size sm）挂 `widgets/code_editor.rs` 标题栏 actions 槽 | M3 | 已实现 |
| TOOL-ulid_generator-004 | 输出编辑器 | apps/desktop-tauri/src/tools/UlidGenerator.tsx:60-67 | CodeEditor `title="ULID"`、`language=plaintext`、`readOnly`、`value=output`、`className=min-h-0 flex-1 rounded-none border-0`、testid `output`、searchAnchor `ulid_generator:output` | 自研 `widgets/code_editor.rs`（只读态、行号、等宽字体、搜索锚点） | M3 | 降级(DIFF-UI-06) |
| TOOL-ulid_generator-005 | 复制结果 | apps/desktop-tauri/src/tools/UlidGenerator.tsx:74 | 有输出才渲染 `CopyAction text=output testId=copy-ulid`，走统一 toast 反馈 | `component::clipboard` + `views/tool_panel.rs::CopyAction` | M3 | 已实现 |
| TOOL-ulid_generator-006 | 快捷键动作 | apps/desktop-tauri/src/tools/UlidGenerator.tsx:28-32 | `useToolShortcutActions(toolId,{execute,clearInput,copyOutput})`：execute 生成、clearInput 清空、copyOutput 复制 | 自研 `shortcuts/registry.rs` 工具内动作绑定 + `views/tool_panel.rs` 注入 | M3 | 降级(DIFF-BEH-01) |
| TOOL-ulid_generator-007 | ULID 算法 | apps/desktop-tauri/src/tools/ulid-utils.ts:6,9,14-31 | Crockford 字母表 `0123456789ABCDEFGHJKMNPQRSTVWXYZ`；前 10 字符 48bit 毫秒、后 16 字符 80bit 随机；`isValidUlid` 正则 `/^[0-9A-HJKMNP-TV-Z]{26}$/` | `apps/desktop-gpui/src/tools/ulid.rs`（rand + SystemTime，纯函数单测） | M3 | 已实现 |

GPUI 复刻要点：最简单，无后端、无异步；唯一注意 CodeEditor 只读态与标题栏 actions 槽的自研契约，以及 `useToolShortcutActions` 在 GPUI 侧需要一套「工具内动作注册表」等价物。

#### nanoid_generator · NanoID 生成器 · apps/desktop-tauri/src/tools/NanoidGenerator.tsx（172 行；单文件；generator；backendId 无）

工具职责与主路径：纯前端生成 URL 安全 NanoID，可配数量/长度/字母表；左侧参数摘要「编辑框」、右侧只读输出，顶部配置区承载三项输入并校验字母表。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-nanoid_generator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:42-51 | 同款圆角卡片；ConfigSection `headerHint=tools.nanoid_generator.section_hint`、`searchAnchor=nanoid_generator:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M3 | 已实现 |
| TOOL-nanoid_generator-002 | 数量行 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:52-66 | caption `count`，Input `type=number min=1 max=500` 默认 5，`h-7 w-24`；生成时再夹 1..500 | ConfigRow + `component::input::NumberInput` | M3 | 已实现 |
| TOOL-nanoid_generator-003 | 长度行 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:67-81 | caption `size`，Input `min=1 max=256`，默认 `NANO_DEFAULT_SIZE=21`（nanoid 官方默认） | ConfigRow + `component::input::NumberInput` | M3 | 已实现 |
| TOOL-nanoid_generator-004 | 字母表行与校验 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:82-99,27-28 | caption 随合法态切 `alphabet_hint`/`alphabet_invalid`；Input `w-72` 关拼写检查；合法条件 `length 2..255 且无重复字符` | ConfigRow + `component::input::TextInput`；校验态用 `component::label` 染 error 色 | M3 | 已实现 |
| TOOL-nanoid_generator-005 | 左侧参数面板 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:102-154 | ResizablePanel 50/25，26px 标题栏 `params_title` + HeaderAction 生成（`disabled=!alphabetValid`）；内容 `dl` 显示长度/字母表/数量，`font-mono text-sm` | `component::resizable` + 自研 `widgets/panel_frame.rs`（26px 标题栏 + 内容区） | M3 | 降级(DIFF-UI-06) |
| TOOL-nanoid_generator-006 | 字母表错误提示 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:143-151 | 左栏内 `role=alert` 红框 `border-destructive bg-destructive/10`，testid `nanoid-alphabet-error` | `component::alert`（error 变体） | M3 | 已实现 |
| TOOL-nanoid_generator-007 | 右栏输出编辑器 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:156-168 | CodeEditor `title="NanoID"`、readOnly、`border-l` 贴缝、actions 仅有输出时 `<CopyAction testId=copy-nanoid>` | `widgets/code_editor.rs` + `component::clipboard` | M3 | 已实现 |
| TOOL-nanoid_generator-008 | 快捷键动作 | apps/desktop-tauri/src/tools/NanoidGenerator.tsx:36-40 | execute=generate、clearInput 清空输出、copyOutput 条件复制 | `shortcuts/registry.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-nanoid_generator-009 | 生成算法 | apps/desktop-tauri/src/tools/nanoid-utils.ts:9-13,20-41 | 默认字母表 64 字符 `A-Za-z0-9_-`；拒绝采样 `mask=(2<<floor(log2(K-1)))-1` 消除模偏差，`crypto.getRandomValues` 循环取值 | `apps/desktop-gpui/src/tools/nanoid.rs`（rand 0.8 + 同一拒绝采样） | M3 | 已实现 |

GPUI 复刻要点：拒绝采样算法必须逐位复刻（不能用取模），否则分布有偏；字母表校验与生成按钮 disabled 联动要落到 GPUI 的 `enabled` 绑定；其余是标准配置区 + 分栏面板。

#### hmac_generator · HMAC 生成器 · apps/desktop-tauri/src/tools/HmacGenerator.tsx（182 行；单文件；generator；backendId 无）

工具职责与主路径：消息 + 密钥经 WebCrypto `subtle.sign('HMAC')` 计算摘要，算法 SHA-1/224/256/384/512、输出 hex/base64/base64url；左消息编辑器、右只读摘要，输入任一变化即异步重算。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-hmac_generator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:85-94 | 圆角卡片；ConfigSection `headerHint=tools.hmac_generator.section_hint`、`searchAnchor=hmac_generator:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M3 | 已实现 |
| TOOL-hmac_generator-002 | 密钥行 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:95-109 | caption `secret`、captionHint `privacy_hint`；Input `type=password`、`autoComplete=off`、`spellCheck=false`、`h-7 w-72` | ConfigRow + `component::input::TextInput`（masked=true） | M3 | 降级(DIFF-UI-06) |
| TOOL-hmac_generator-003 | 算法行 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:110-126 | Select `h-7 w-32`；选项 `HMAC_ALGORITHMS = SHA-1/SHA-224/SHA-256/SHA-384/SHA-512`，默认 `SHA-256` | ConfigRow + `component::select::Select`（5 项） | M3 | 已实现 |
| TOOL-hmac_generator-004 | 输出编码行 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:127-143 | caption `caption_encoding`；Select 选项 `hex/base64/base64url`，默认 `hex` | ConfigRow + `component::select::Select`（3 项） | M3 | 已实现 |
| TOOL-hmac_generator-005 | 就绪门与重算 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:43-67 | `ready = message!=='' && secret!==''`；effect 内 `computeHmac` promise，`cancelled` 标记丢弃过期结果；错误落 `error` 态 | 自研 `tools/hmac.rs` 纯函数 + `gpui::Task` 取消句柄；或 `cx.spawn` | M3 | 降级(DIFF-BEH-01) |
| TOOL-hmac_generator-006 | 左消息编辑器 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:146-158 | CodeEditor title `message`、可编辑、placeholder `message_placeholder`、testid `hmac-message`、`border-r` | `widgets/code_editor.rs`（可编辑态 + placeholder） | M3 | 已实现 |
| TOOL-hmac_generator-007 | 右摘要输出 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:160-178 | CodeEditor title `output_title`、readOnly、testid `hmac-output`、`border-l`；错误时 value 为 `error_compute` 本地化文案 | `widgets/code_editor.rs` | M3 | 已实现 |
| TOOL-hmac_generator-008 | 复制/发送到其他工具 | apps/desktop-tauri/src/tools/HmacGenerator.tsx:169-176 | 有结果才渲染 CopyAction `copy-hmac` 与 `SendToMenu text currentToolId testId=hmac-send` | `component::clipboard` + 自研 `views/send_to_menu.rs`（工具间 handoff） | M3 | 降级(DIFF-BEH-01) |
| TOOL-hmac_generator-009 | HMAC 计算 | apps/desktop-tauri/src/tools/hmac-utils.ts:6,9,37-61 | `crypto.subtle.importKey('raw', utf8(secret), {name:'HMAC',hash:alg})` → `sign` → 三编码；hex 小写、base64url 去 `=` | `apps/desktop-gpui/src/tools/hmac.rs`（RustCrypto hmac/sha2，hex/base64 crate） | M3 | 已实现 |

GPUI 复刻要点：WebCrypto 的异步取消语义在 GPUI 用 `Task` 句柄替代；SendToMenu 依赖自研跨工具 handoff 总线（对应 `store/handoffStore`），需要与 01b 组对齐；HMAC 必须用 Rust 常量时间实现，不能在前端 JS 等价物里凑。

#### otp_generator · OTP 动态口令工具 · apps/desktop-tauri/src/tools/OtpGenerator.tsx（321 行；单文件；generator；backendId 无）

工具职责与主路径：Base32 密钥 → TOTP（30s 窗口、每秒倒计时）或 HOTP（计数器）口令，支持 6–8 位与常量时间校验；左参数摘要、右大字号口令面板。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-otp_generator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:103-112 | 圆角卡片；ConfigSection `headerHint=tools.otp_generator.section_hint`、`searchAnchor=otp_generator:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M4 | 已实现 |
| TOOL-otp_generator-002 | 密钥行与 Base32 解码错误 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:113-126,38-52 | caption `caption_secret`、captionHint `secret_hint`；Input `w-72`；解码失败给 `error_secret` 错误对象 | ConfigRow + `component::input::TextInput`；错误暂存自研 `OtpState` | M4 | 已实现 |
| TOOL-otp_generator-003 | TOTP/HOTP 模式分段 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:127-153 | Tabs `h-7 w-fit`，TabsTrigger `dir-totp`（Timer 图标）/`dir-hotp`（Hash）；默认 totp | ConfigRow + `component::tab::TabBar`（两项，h-7 紧凑） | M4 | 已实现 |
| TOOL-otp_generator-004 | 计数器行（HOTP 专属） | apps/desktop-tauri/src/tools/OtpGenerator.tsx:154-165 | 仅 hotp 渲染；Input `type=number min=0` 默认 0，`w-32` | ConfigRow + `component::input::NumberInput`（条件行） | M4 | 已实现 |
| TOOL-otp_generator-005 | 位数行 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:166-176 | Input `min=6 max=8` 默认 6，onChange 夹 6..8，`w-20` | ConfigRow + NumberInput（clamp 6..8） | M4 | 已实现 |
| TOOL-otp_generator-006 | 校验开关 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:177-187 | ConfigRow 内 Switch `verify`，captionHint `verify_hint`，默认 false | ConfigRow + `component::switch::Switch` | M4 | 已实现 |
| TOOL-otp_generator-007 | 口令计算与秒级刷新 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:54-82 | totp 时 `setInterval(...,1000)` 更新 now；generation effect 依 secret/mode/counter/digits/now；`secondsRemainingInWindow(now)` | 自研 `tools/otp.rs` + `cx.spawn` 每秒 timer（离屏暂停）；TOTP 窗口 30s | M4 | 已实现 |
| TOOL-otp_generator-008 | 左参数摘要面板 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:190-246 | 50/25 分栏，26px 标题栏 `params_title`；`dl` 列模式/计数器/位数/`30s · Ns`；错误红框 `otp-secret-error` | `component::resizable` + 自研 `widgets/panel_frame.rs` + `component::description_list` | M4 | 已实现 |
| TOOL-otp_generator-009 | 右口令显示面板 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:248-278 | 26px 标题栏 `output_title` + CopyAction `copy-otp`；口令 `text-5xl font-semibold tracking-[0.3em] tabular-nums`，空态 `------`；TOTP 显示 `remaining` 秒 | 自研 `widgets/panel_frame.rs` + `component::text`（大字号等宽）+ `component::clipboard` | M4 | 已实现 |
| TOOL-otp_generator-010 | 校验输入与结果 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:279-314,88-93 | `verifyMode` 时 Input `inputMode=numeric autoComplete=one-time-code` 居中 tracking-widest；`constantTimeEqual` 比对；通过绿框 CheckCircle2、失败红框 XCircle | `component::input::TextInput`（numeric）+ `component::alert`（success/error 两态） | M4 | 已实现 |
| TOOL-otp_generator-011 | 快捷键动作 | apps/desktop-tauri/src/tools/OtpGenerator.tsx:95-101 | clearInput 清密钥与校验输入；copyOutput 复制当前口令 | `shortcuts/registry.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-otp_generator-012 | OTP 算法 | apps/desktop-tauri/src/tools/otp-utils.ts:14,39,72-90 | `base32Decode`；`generateHotp` HMAC-OTF；`generateTotp(bytes,now,30,digits)`；`secondsRemainingInWindow`；`constantTimeEqual` | `apps/desktop-gpui/src/tools/otp.rs`（hmac/sha1 + base32 + 常量时间比较） | M4 | 已实现 |

GPUI 复刻要点：TOTP 每秒倒计时是唯一持续定时器，GPUI 用 `cx.spawn` + `Timer` 并在窗口隐藏时暂停；口令大字号用等宽字体 token，不能靠 letter-spacing hack 复刻；校验必须常量时间比较。

#### aes_crypto · AES 加解密 · apps/desktop-tauri/src/tools/AesCrypto.tsx（225 行；单文件；encoder；backendId 无）

工具职责与主路径：AES-256-GCM 文本双向加解密，密钥来源二选一（口令 PBKDF2-SHA256 100k 派生 / 64 hex 或 44 base64 原始密钥），输出自包含信封 base64(iv12+[salt16]+ciphertext+tag16)；左输入右输出。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-aes_crypto-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/AesCrypto.tsx:82-91 | 圆角卡片；ConfigSection `headerHint=tools.aes_crypto.section_hint`、`searchAnchor=aes_crypto:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M3 | 已实现 |
| TOOL-aes_crypto-002 | 加密/解密方向分段 | apps/desktop-tauri/src/tools/AesCrypto.tsx:92-121 | Tabs `h-7 w-fit`，`dir-encrypt`（Lock）/`dir-decrypt`（Unlock），默认 encrypt；caption `label_direction` | ConfigRow + `component::tab::TabBar`（含图标） | M3 | 已实现 |
| TOOL-aes_crypto-003 | 密钥来源分段 | apps/desktop-tauri/src/tools/AesCrypto.tsx:122-145 | Tabs 两项 `key-source-passphrase`/`key-source-raw`，默认口令；caption `label_key_source` | ConfigRow + `component::tab::TabBar` | M3 | 已实现 |
| TOOL-aes_crypto-004 | 密钥/口令行 | apps/desktop-tauri/src/tools/AesCrypto.tsx:146-166 | caption 随来源切换 `passphrase`/`raw_key`；Input `type=password w-72`；captionHint 随来源切换 | ConfigRow + `component::input::TextInput`（masked） | M3 | 降级(DIFF-UI-06) |
| TOOL-aes_crypto-005 | 就绪门与错误映射 | apps/desktop-tauri/src/tools/AesCrypto.tsx:34-68 | `ready = text.trim()!=='' && keyInput!==''`；`OperationError/malformed` → `error_key_mismatch`，其余 `error_generic`；cancelled 丢弃过期结果 | 自研 `tools/aes.rs` 返回 `Result`，映射错误枚举到 i18n 文案 | M3 | 降级(DIFF-BEH-01) |
| TOOL-aes_crypto-006 | 左输入编辑器 | apps/desktop-tauri/src/tools/AesCrypto.tsx:169-187 | 标题随方向 `plaintext`/`ciphertext_input`；placeholder 随方向切换；testid `aes-input`、`border-r` | `widgets/code_editor.rs` | M3 | 已实现 |
| TOOL-aes_crypto-007 | 错误结果区 | apps/desktop-tauri/src/tools/AesCrypto.tsx:190-197 | 右栏整体替换为居中 `text-destructive` `role=alert`，testid `aes-error` | 自研 `views/tool_panel.rs::ErrorPane`（居中 + error 色） | M3 | 降级(DIFF-UI-06) |
| TOOL-aes_crypto-008 | 右输出编辑器 | apps/desktop-tauri/src/tools/AesCrypto.tsx:198-220 | 标题随方向 `ciphertext_output`/`plaintext_output`；readOnly；actions 复制 `copy-aes` + SendToMenu `aes-send` | `widgets/code_editor.rs` + `component::clipboard` + `views/send_to_menu.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-aes_crypto-009 | 快捷键动作 | apps/desktop-tauri/src/tools/AesCrypto.tsx:70-78 | clearInput 清文本/密钥/结果/错误；copyOutput 复制结果 | `shortcuts/registry.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-aes_crypto-010 | AES-GCM 信封 | apps/desktop-tauri/src/tools/aes-utils.ts:12,49-65,82-116,118+ | `PBKDF2_ITERATIONS=100_000`；口令派生 256-bit；`iv(12)+salt(16)+cipher+tag(16)` base64 信封；同口令/密钥解回 | `apps/desktop-gpui/src/tools/aes.rs`（aes-gcm + pbkdf2 + base64，serde 无） | M3 | 已实现 |

GPUI 复刻要点：信封字节布局必须逐字节兼容（iv12/salt16/tag16），否则旧密文无法解回；PBKDF2 100k 迭代在 Rust 侧同步计算会卡 UI，需放 `background_executor`；错误分支只有两种文案，别扩大。

#### basic_auth_generator · Basic Auth 生成器 · apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx（197 行；单文件；encoder；backendId 无）

工具职责与主路径：`user:password` ↔ `Authorization: Basic ...` 双向转换，UTF-8 安全（TextEncoder 后 btoa）；编码模式输出请求头，解码模式回显用户名/密码。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-basic_auth_generator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:59-68 | 圆角卡片；ConfigSection `headerHint=tools.basic_auth_generator.section_hint`、`searchAnchor=basic_auth_generator:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M3 | 已实现 |
| TOOL-basic_auth_generator-002 | 编码/解码方向 | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:69-99 | Tabs `h-7 w-fit`，`dir-encode`/`dir-decode`，图标 ArrowUpFromLine/ArrowDownToLine，默认 encode | ConfigRow + `component::tab::TabBar` | M3 | 已实现 |
| TOOL-basic_auth_generator-003 | 用户名行（编码） | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:104-114 | 第二段 ConfigSection `title=""`、searchAnchor `basic_auth_generator:fields`；caption `username`，Input `w-72` | ConfigRow + `component::input::TextInput` | M3 | 已实现 |
| TOOL-basic_auth_generator-004 | 密码行（编码） | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:115-129 | Input `type=password w-72`，captionHint `privacy_hint` | ConfigRow + masked TextInput | M3 | 降级(DIFF-UI-06) |
| TOOL-basic_auth_generator-005 | 请求头生成与空凭据 | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:27-31 | `useMemo`：user 或 password 为空 → `''`，否则 `encodeBasicAuth` | 自研 `tools/basic_auth.rs`；空态不产出 | M3 | 已实现 |
| TOOL-basic_auth_generator-006 | 输出编辑器与复制/发送 | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:131-145 | CodeEditor `output_title`、readOnly、`min-h-0 flex-1`；有值才 CopyAction `copy-auth` + SendToMenu `output-send` | `widgets/code_editor.rs` + `component::clipboard` + `views/send_to_menu.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-basic_auth_generator-007 | 解码输入行 | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:149-164 | 第二段 ConfigSection；caption `caption_encoded_input`，Input `w-72` | ConfigRow + TextInput | M3 | 已实现 |
| TOOL-basic_auth_generator-008 | 解码错误/结果 | apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:33-48,165-192 | 解析失败红框 `auth-decode-error`；成功两行只读 `font-mono text-body-sm truncate max-w-72`，testid `auth-decoded-user/password` | `component::alert` + `component::description_list`（只读值等宽） | M3 | 已实现 |
| TOOL-basic_auth_generator-009 | UTF-8 编解码与快捷键 | apps/desktop-tauri/src/tools/basic-auth-utils.ts:3,7-11,26-54；apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:50-57 | `TextEncoder().encode(user:pass)` → 二进制串 → `Basic ${btoa()}`；解码先剥 `Basic ` 再 `atob` + `TextDecoder`；快捷键清空/复制 | `apps/desktop-gpui/src/tools/basic_auth.rs`（base64 crate + UTF-8 字节拼接）+ `shortcuts/registry.rs` | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：必须按字节拼接再 base64（不能先 base64 字符串），否则非 ASCII 凭据出错；解码结果只读两行，无需编辑器。

#### ipv4_subnet_calculator · IPv4 子网计算器 · apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx（247 行；单文件；converter；backendId 无）

工具职责与主路径：CIDR/掩码输入 → 网络地址/掩码/反掩码/广播/首末主机/地址数/可用主机/前缀/主机位/IP 分类与作用域/二进制，另附子网划分预览（按新前缀列前 N 个子网）；纯函数 `parseCidr/splitSubnet`。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-ipv4_subnet_calculator-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:113-122 | 圆角卡片；ConfigSection `headerHint=tools.ipv4_subnet_calculator.section_hint`、`searchAnchor=ipv4_subnet_calculator:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M3 | 已实现 |
| TOOL-ipv4_subnet_calculator-002 | CIDR 输入行 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:123-136 | caption 字面量 `CIDR`，captionHint `cidr_hint`；Input `h-7 w-40`、placeholder `192.168.1.10/24`、关拼写检查 | ConfigRow + `component::input::TextInput` | M3 | 已实现 |
| TOOL-ipv4_subnet_calculator-003 | 子网划分前缀行 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:137-170,90-104 | Select `h-7 w-32`，选项 `prefix+1..32`；默认第一个可用；`/32` 时 captionHint 显示 `split_unavailable` 且不渲染 Select | ConfigRow + `component::select::Select`（动态选项 + disabled） | M3 | 降级(DIFF-BEH-01) |
| TOOL-ipv4_subnet_calculator-004 | 14 项结果列表 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:39-88,184-199 | `dl` 每行 `flex justify-between rounded border px-3 py-1.5`；键 14 项（network/netmask/wildcard/broadcast/first/last/total/usable/prefix/host bits/class/scope/binary ip/binary mask）；数字 `Intl.NumberFormat('en-US')` | 自研 `views/tool_panel.rs::ResultTable`（两列行 + 等宽值） | M3 | 降级(DIFF-UI-06) |
| TOOL-ipv4_subnet_calculator-005 | 解析错误提示 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:179-183 | 非空且解析失败时 `role=alert` 红字 `parse_error` | `component::alert`（error） | M3 | 已实现 |
| TOOL-ipv4_subnet_calculator-006 | 逐项复制 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:186-198 | 每个结果值右侧 `CopyAction text={r.v}`（无 testid） | `component::clipboard` + 行内 ghost icon 按钮 | M3 | 降级(DIFF-BEH-01) |
| TOOL-ipv4_subnet_calculator-007 | 子网划分预览 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:200-240 | 标题 `split_title`；汇总行显示子网数与每子网可用主机数，超出展示上限时 `split_limit_note`；`ul` 每项 `network/prefix` + `firstHost - lastHost` | `component::list` 或自研 `views/tool_panel.rs::ResultTable`；上限提示用 `component::label` | M3 | 降级(DIFF-BEH-01) |
| TOOL-ipv4_subnet_calculator-008 | 快捷键动作 | apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:106-111 | clearInput 清 CIDR；copyOutput 把 14 行按 `key: value` join `\n` 复制 | `shortcuts/registry.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-ipv4_subnet_calculator-009 | 计算纯函数 | apps/desktop-tauri/src/tools/ipv4-subnet-utils.ts:62,128-149 | `parseCidr` 返回 `SubnetInfo`（含 binaryIp/binaryMask）；`splitSubnet` 返回 `newPrefix/subnetCount/usablePerSubnet/subnets`，子网列表有上限 | `apps/desktop-gpui/src/tools/ipv4_subnet.rs`（u32 位运算 + 单测覆盖 /0 /32 /31） | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：结果区是「非编辑器结果面板」，按 AGENTS.md 的 26px 标题栏三件套复刻，不要塞进 CodeEditor；`/31`、`/32` 的可用主机数边界与 ip-parser 的分类/作用域文案必须复用同一实现。

#### json_csv_converter · JSON ↔ CSV 转换器 · apps/desktop-tauri/src/tools/JsonCsvConverter.tsx（240 行；单文件；converter；backendId 无）

工具职责与主路径：JSON 数组 ↔ CSV 双向转换（RFC 4180，引号转义），可配分隔符（, ; Tab |）、首行表头、类型推断、深展平；左输入右输出，输出可下载/复制/发送。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-json_csv_converter-001 | 外壳与配置区 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:101-110 | 圆角卡片；ConfigSection `headerHint=tools.json_csv_converter.section_hint`、`searchAnchor=json_csv_converter:config` | `views/tool_panel.rs::ToolCard`+`ConfigSection` | M3 | 已实现 |
| TOOL-json_csv_converter-002 | 方向分段 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:111-128 | Tabs `h-7 w-fit`，两项 `json_to_csv`/`csv_to_json`，默认 json_to_csv；caption `direction` | ConfigRow + `component::tab::TabBar` | M3 | 已实现 |
| TOOL-json_csv_converter-003 | 分隔符行 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:129-150,33-38 | Select `h-7 w-40`，4 项 `,`/`;`/Tab/`\|`（i18n key `delimiter_*`），默认逗号 | ConfigRow + `component::select::Select`（自定义 label） | M3 | 已实现 |
| TOOL-json_csv_converter-004 | 表头开关（CSV→JSON） | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:151-164 | 仅 csv_to_json 渲染 Switch `csv-header`，默认 true，captionHint `first_row_header_hint` | ConfigRow + `component::switch::Switch`（条件行） | M3 | 已实现 |
| TOOL-json_csv_converter-005 | 类型推断开关（CSV→JSON） | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:165-177 | 仅 csv_to_json 渲染 Switch `csv-infer`，默认 false | ConfigRow + Switch | M3 | 已实现 |
| TOOL-json_csv_converter-006 | 深展平开关（JSON→CSV） | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:179-192 | 仅 json_to_csv 渲染 Switch `csv-deep-flatten`，默认 false | ConfigRow + Switch | M3 | 已实现 |
| TOOL-json_csv_converter-007 | 转换与错误文案 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:40-69 | `text.trim()` 空→`''`；JSON.parse 失败或 CSV 解析异常 → `convert_failed` 文案直接作为输出 | 自研 `tools/json_csv.rs` 返回 `Result<String>`，错误映射 i18n | M3 | 已实现 |
| TOOL-json_csv_converter-008 | 大输入延迟渲染 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:79-84 | `useDeferredValue(text)` + `useMemo` 转换，输入跟手、结果低优先级 | GPUI 无需等价：转换在 `background_executor` + 版本号丢弃过期结果 | M3 | 砍掉(DIFF-ARCH-05) |
| TOOL-json_csv_converter-009 | 双栏输入/输出编辑器 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:194-237 | 50/20 分栏；输入 CodeEditor title 随方向 `json_input`/`csv_input`、`showClear`；输出 title 固定、`language` 为 JSON（csv→json）或 plaintext、readOnly | `component::resizable` + `widgets/code_editor.rs`（JSON 高亮） | M3 | 已实现 |
| TOOL-json_csv_converter-010 | 下载/复制/发送 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:92-99,223-234 | 有输出才显示 HeaderAction 下载（`download-output`，CSV 走 `downloadCsv('converted.csv')`、JSON 走 `downloadText('converted.json','application/json')`）+ CopyAction `copy-output` + SendToMenu `output-send` | 自研 `platform/file_dialog.rs`（rfd 保存）+ `component::clipboard` + `views/send_to_menu.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-json_csv_converter-011 | 快捷键与纯函数 | apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:86-89；apps/desktop-tauri/src/tools/json-csv-utils.ts:21,111,135 | clearInput 清输入、copyOutput 复制输出；`jsonToCsv` RFC 4180、`csvToJson` 状态机、`flattenEntry(deep)` | `apps/desktop-gpui/src/tools/json_csv.rs`（csv crate 自定义 QuoteStyle + serde_json） | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：RFC 4180 引号/换行/转义必须用成熟 csv crate 并显式配置（默认 csv crate 与 JS 实现细节有差异），否则往返不一致；下载路径需接 GPUI 的文件保存对话框（rfd）。

#### text_compare · 文本比较工具 · apps/desktop-tauri/src/tools/TextCompare.tsx（616 行；主区复用 apps/desktop-tauri/src/components/text-diff/，TextDiffView 1059 行 + diff-service 156 行 + worker 38 行 + diff-utils 921 行；text；backendId 无）

工具职责与主路径：多 Tab 对比工作区（hydrate/防抖持久化/关闭确认/固定/重命名），主区为共享 `TextDiffView`：并排双 CodeEditor + 差异装饰 + 统计/导航/行内模式/滚动同步，差异计算优先 Monaco 原生、回退 jsdiff 同步/Worker。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-text_compare-001 | 外壳与多文档 Tab 栏 | apps/desktop-tauri/src/tools/TextCompare.tsx:292-319 | 圆角卡片 `overflow-hidden`；Tab 栏 `h-7`、`border-b bg-background-layer`、`role=tablist`；外框对齐 JsonFormatter | 自研 `views/tools/text_compare.rs` + `component::tab::TabBar`（h-7 紧凑） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-002 | Tab 横向滚动与自动滚入 | apps/desktop-tauri/src/tools/TextCompare.tsx:85-113,307-313 | ScrollArea 横向 `type=hover` 细滑块 h-1.5；激活 Tab 超出视口时 `scrollTo` 左/右对齐（含 8px 余量） | `component::scroll`（横向）+ self `scroll_into_view` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-003 | Tab 单元样式与固定态 | apps/desktop-tauri/src/tools/TextCompare.tsx:320-380 | 全高 28px、`min-w-[120px] max-w-52`、右分隔线；激活 `border-b-[3px] border-b-primary bg-card`；固定 Tab 用 Pin 替代 FileDiff；标题 truncate+title | 自研 `widgets/tab_item.rs`（顶部主色条、pin 图标、省略号） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-004 | 关闭确认 Popover | apps/desktop-tauri/src/tools/TextCompare.tsx:324-331,405-441,272-282 | 锚定 Tab 下方 `w-56 p-3` 小框；标题 `close_confirm_title`，描述按是否空白切 `close_confirm_desc`/`close_confirm_empty_desc`；取消/关闭两按钮 h-7 | `component::popover::Popover` + `component::button`（不居中的轻量确认） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-005 | Tab 右键菜单与键盘 | apps/desktop-tauri/src/tools/TextCompare.tsx:344-350,442-470,285-290 | 中键 preventDefault 后关；Enter/Space 切 Tab；右键菜单重命名/固定（勾选 Check）/关闭，宽 48 | `component::menu::PopupMenu` + `component::kbd`（Enter/Space） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-006 | 三个 ignore 开关 | apps/desktop-tauri/src/tools/TextCompare.tsx:479-526,131-134 | Tab 栏右端 3 个 28px 图标按钮：`␣≠` ignoreWhitespace（默认 true）、`Aa` ignoreCase（false）、`⇥≠` ignoreEol（false）；`aria-pressed` + title | 自研 `widgets/toggle_icon.rs`（aria→GPUI accessibility）+ `component::tooltip` | M5 | 已实现 |
| TOOL-text_compare-007 | 交换两侧/导出补丁/新建 | apps/desktop-tauri/src/tools/TextCompare.tsx:527-558,191-218 | 交换 `swap_sides`；导出 `.patch`（快照新鲜走显示块，过期回退 jsdiff；空则 toast）；`+` 新建文档 | `component::button`（icon）+ `platform/file_dialog.rs` 保存 patch | M5 | 降级(DIFF-BEH-01，交换/导出已进顶部工具栏，剩余「新建文档」需多文档管理) |
| TOOL-text_compare-008 | 重命名对话框 | apps/desktop-tauri/src/tools/TextCompare.tsx:600-613 | 条件渲染 `RenameDialog`（open/initialValue/onConfirm/onCancel），testid `doc-rename-dialog` | `component::dialog::Dialog` + `component::input::TextInput` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-009 | handoff 接收 | apps/desktop-tauri/src/tools/TextCompare.tsx:220-230 | `currentToolId===toolId` 时 `consumeHandoffPayload`，按 `payload.side ?? 'modified'` 写入；`setDocContent` 置 userTouched 防 hydrate 覆盖 | 自研 `state/handoff.rs`（跨工具投递队列，一次性消费） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-010 | 文档/选项持久化 | apps/desktop-tauri/src/tools/TextCompare.tsx:232-266；apps/desktop-tauri/src/tools/textCompareStore.ts:51,68,231-239,278-291,407-428 | 启动 `hydrate()` 读 `config_get` 两 key；文档防抖 `persistDelayFor(总字符)` 写 `tool_prefs.text_compare_docs_v1`；选项即时写 `..._options_v1`；单侧 >512KB 截断防 config.json 膨胀 | 自研 `state/tool_prefs.rs`（config.json 兼容）+ `tool_prefs` 两键；GPUI 侧同样 512KB 上限 | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-011 | 差异视图接入与两侧 chrome | apps/desktop-tauri/src/tools/TextCompare.tsx:562-598；apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:90-100 | 传 original/modified/onChange/标题/按文件名推断语言/ignore 三开关/onCopyBlock/onDiffSnapshot；两侧 `showPaste/showOpenFile/showClear` + placeholder + `acceptFileDrop` | 自研 `views/tools/text_compare.rs` 组装 `widgets/diff_view.rs`；文件打开/拖入走 `platform/file_dialog.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-012 | 并排双编辑器分栏 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:963-1055 | ResizablePanelGroup 50/20；左 CodeEditor `border-r`、右 `border-l`；右编辑器 `header` 插槽承载统计/导航/开关 | `component::resizable` + `widgets/code_editor.rs`（自定义 header 槽） | M5 | 降级(DIFF-UI-06) |
| TOOL-text_compare-013 | 差异计算路由 | apps/desktop-tauri/src/components/text-diff/diff-service.ts:18,30-38,52-156；apps/desktop-tauri/src/components/text-diff/diff.worker.ts:1-38；apps/desktop-tauri/src/components/text-diff/monaco-diff-service.ts:52,134,161,191 | 优先 Monaco 隐藏 DiffEditor（advanced 算法）串行；不可用回退 jsdiff：双侧 ≤ `DIFF_SYNC_MAX_CHARS=30_000` 同步，否则 module Worker（懒创建、单例、按 id 路由、失败永久降级） | 自研 `diff/engine.rs`（similar crate 或 imara-diff）+ `gpui::Task` 后台线程；无 Worker 概念，用 `background_executor` | M5 | 已实现 |
| TOOL-text_compare-014 | 差异装饰/标尺/统计 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:367-427,775-808；apps/desktop-tauri/src/components/text-diff/diff-utils.ts:115,121 | 行级红绿底、词级高亮（`WORD_DIFF_MAX_CHARS=100_000` 才做）、gutter 色条、右缘 overview ruler（3 lanes）；统计 `+added −removed ~modified` 与相似度、`degraded` 徽标 | 自研 `widgets/code_editor.rs` 的 decorations API + `component::badge`/`component::label` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-015 | 只看差异 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:483-523 | `setHiddenAreas` 隐藏等价行游程（上下文保留），差异行永不隐藏；行内模式不渲染此开关 | 自研编辑器 fold/hidden-regions API（对应 `component::input::editor` 的 fold 能力） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-016 | 行对齐 view zone | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:78,525-567 | 短侧按行数差垫 view zone（斜线占位），`ALIGN_ZONES_MAX=1000` 防抖；只看差异时不做 | 自研编辑器 view-zone/block-spacer API | M5 | 已实现 |
| TOOL-text_compare-017 | 差异导航与快捷键 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:569-634,810-841 | 上一处/下一处按块跳转 + `n/total` 计数；F7/Shift+F7 经 `useShortcut` 窗口捕获；tooltip 显示用户配置组合 | `shortcuts/registry.rs`（diff_prev/next_change 全局键）+ `component::kbd` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-018 | 复制差异块 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:158-244,636-653；apps/desktop-tauri/src/tools/TextCompare.tsx:144-156 | 悬停差异行在 gutter 中点显示 `→/←` 浮层按钮，经 `applyDiffBlockCopy` 写入对侧配对区间（WinMerge 式），写回受控 onChange | 自研 `widgets/diff_view.rs` 的 gutter overlay + `diff/patch.rs::apply_block_copy` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-019 | 行内模式与折叠 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:429-445,751-773,860-876,927-962 | 切换为单体 DiffEditor（`renderSideBySide:false`，修改侧可编辑，原始只读）；`hideUnchangedRegions{Enabled,minimum3,context3}`；大小写忽略用 original 小写预处理 | 自研 `widgets/code_editor.rs` 行内 diff 模式（或降级） | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-020 | 滚动同步 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:447-481 | 按差异块映射首个可见行到对侧同义行再补行内偏移（非镜像 scrollTop）；`syncingRef` 防回环；可开关 | 自研编辑器 scroll 事件 + `diff/block_mapper.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-021 | 主题/字号/编辑器选项 | apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:691-749；apps/desktop-tauri/src/tools/TextCompare.tsx:172-183 | 主题切换重定义 Monaco 主题；字号随设置档位；`useShadowDOM:false`、wordWrap on、minimap off、tabSize 2、overviewRulerLanes 3、平滑滚动 | `component::theme` + 自研 `widgets/code_editor.rs` 的 Theme 绑定 | M5 | 降级(DIFF-BEH-01) |
| TOOL-text_compare-022 | 空态与语言推断 | apps/desktop-tauri/src/tools/TextCompare.tsx:172-183,578-596 | 无文件名回退 `plaintext`；两侧 placeholder/打开/拖放；`inferLanguageFromPath` 决定高亮语言 | `tools/code_editor/language_map.rs`（扩展名→语言）+ `widgets/code_editor.rs` | M5 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是差异渲染层（装饰、行对齐 view zone、gutter 浮层、overview ruler、滚动映射）与行内 diff 模式——gpui-component 0.11 的 `editor` 无等价 DiffEditor，必须自研 `widgets/diff_view.rs` 或整块降级；多 Tab 状态机与 512KB 持久化上限要原样保留；Monaco advanced 算法需换 Rust diff crate，词级精度按 `WORD_DIFF_MAX_CHARS` 阈值降级。

#### duplicate_detector · 重复行检测器 · apps/desktop-tauri/src/tools/DuplicateDetector.tsx（624 行；单文件；text；backendId 无）

工具职责与主路径：整行/子串（偏移+长度）匹配，保留首/末/全部移除三种去重策略；右侧虚拟滚动「值/数量」表 + 总计/不重复/重复汇总，可复制表格或导出 TSV，「去重」写回输入。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-duplicate_detector-001 | 外壳与扁平配置区 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:326-338 | 圆角卡片；配置不是 ConfigSection 而是 `section border-b` 内 `flex flex-wrap gap-x-4 gap-y-2 px-3 py-2`；searchAnchor `duplicate_detector:config` | 自研 `views/tool_panel.rs::FlatConfigBar`（本组唯一扁平例外，可保留） | M5 | 降级(DIFF-UI-06) |
| TOOL-duplicate_detector-002 | 匹配模式行 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:339-357 | label+图标 ListChecks；Select `h-8 w-36`；选项 `mode_line`/`mode_substring`，默认 line | 自研 `views/tool_panel.rs` 行 + `component::select::Select` | M5 | 已实现 |
| TOOL-duplicate_detector-003 | 偏移/长度行 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:359-387,221-244 | Input `type=number min=0 step=1` 默认 offset `'0'`、length `'1'`；`h-8 w-20 text-right tabular-nums`；line 模式 disabled；非法时 `aria-invalid` | `component::input::NumberInput`（负值校验）+ `component::label` | M5 | 已实现 |
| TOOL-duplicate_detector-004 | 去重策略行 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:389-406 | Select `h-8 w-32`；`uniq_keep_first`/`uniq_keep_last`/`uniq_remove_all`，默认 keepFirst | `component::select::Select` | M5 | 已实现 |
| TOOL-duplicate_detector-005 | 是否统计不重复开关 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:408-420 | label title `stat_unique_title`，Switch 默认 true；关闭后汇总隐藏「不重复」且表格只含 count≥2 | `component::switch::Switch` + caption hint 悬浮 | M5 | 已实现 |
| TOOL-duplicate_detector-006 | 去重/复制/导出按钮 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:422-459 | 右对齐三按钮：去重 `dd-undup`（disabled=空输入或配置非法）、复制 `dd-copy`、导出 `dd-export`（后两者 disabled=无行）；size sm | `component::button`（secondary/outline 两档） | M5 | 降级(DIFF-BEH-01) |
| TOOL-duplicate_detector-007 | 去重动作与提示 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:271-292 | 按最新 input 即时计算（不走 deferred）；空输入 toast info、非法 toast error、无变化 toast info；成功后写回 + toast success | 自研 `tools/duplicate_detector.rs::unduplicate` + `component::notification` toast | M5 | 已实现 |
| TOOL-duplicate_detector-008 | 复制表格 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:294-308 | 表格序列化 `值\t数量` 每行；空则 toast info；`copyTextWithFeedback` 统一反馈 | `component::clipboard` | M5 | 已实现 |
| TOOL-duplicate_detector-009 | 导出 TSV | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:310-324 | 表头两列本地化文案 + `\t`；`downloadTsv('duplicates.tsv')`（UTF-8 BOM） | `platform/file_dialog.rs` + 自研 `tools/duplicate_detector.rs::to_tsv`（BOM） | M5 | 降级(DIFF-BEH-01) |
| TOOL-duplicate_detector-010 | 输入编辑器 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:463-474 | ResizablePanel 50/20；CodeEditor title `input_title`、可编辑、plaintext、`border-r` | `component::resizable` + `widgets/code_editor.rs` | M5 | 已实现 |
| TOOL-duplicate_detector-011 | 结果面板标题与汇总 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:529-558 | 26px 标题栏 `result_title` + 右侧汇总 `summary_total`、`summary_unique`（statUnique 时）、`summary_duplicates`，竖线分隔；`border-l` 贴缝 | 自研 `widgets/panel_frame.rs`（26px 标题）+ `component::label` | M5 | 已实现 |
| TOOL-duplicate_detector-012 | 表头两列 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:560-569 | `gridTemplateColumns: 1fr 72px`，`bg-muted/40 text-xs`，右列右对齐 tabular-nums | 自研 `views/tool_panel.rs::ResultTable` 表头 | M5 | 已实现 |
| TOOL-duplicate_detector-013 | 虚拟滚动表体 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:518-527,583-619 | `useVirtualizer` count=rows.length、`estimateSize=30`、`overscan=12`、`initialRect{400,300}`；行绝对定位 translateY，hover 高亮 | `component::virtual_list::VirtualList`（变高行不需要） | M5 | 已实现 |
| TOOL-duplicate_detector-014 | 空态 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:573-581 | 无行时居中 `text-xs`，文案按 statUnique 切 `empty_all`/`empty_duplicates` | `component::empty::Empty`（或居中 label） | M5 | 已实现 |
| TOOL-duplicate_detector-015 | 空行值占位 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:601-608 | 行值为空串时显示 `empty_line_value` 的弱化文本 | `component::label`（muted 色） | M5 | 已实现 |
| TOOL-duplicate_detector-016 | 行拆分 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:55-58 | `text.split(/\r?\n/)`，空输入空数组，保留末尾空串以便行数正确 | 自研 `tools/duplicate_detector.rs::split_lines`（`str::lines` 语义差异需手写兼容） | M5 | 已实现 |
| TOOL-duplicate_detector-017 | 子串键与 orphan | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:60-96 | `Array.from(line)` 处理代理对；offset/length 夹取；子串空键行进 `orphan`（不参与重复/去重） | 自研 `tools/duplicate_detector.rs::group`（按 chars 而非 bytes） | M5 | 已实现 |
| TOOL-duplicate_detector-018 | 表格构建与三段统计 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:98-171 | Map 插入顺序=首次出现顺序；`unique=count1 组数`、`duplicates=≥2 组内全部成员`；`unique+duplicates+orphan=total` | 自研 `tools/duplicate_detector.rs::build_table/summarize` + 单测 | M5 | 已实现 |
| TOOL-duplicate_detector-019 | 去重策略实现 | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:174-204 | keepFirst 保留首个索引、keepLast 保留末个、removeAll 整组丢弃；orphan 始终保留；输出按原始顺序 filter | 自研 `tools/duplicate_detector.rs::unduplicate` | M5 | 已实现 |
| TOOL-duplicate_detector-020 | 输入防抖与 handoff | apps/desktop-tauri/src/tools/DuplicateDetector.tsx:237-259 | `useDeferredValue(input)` 低优先级重算；`useToolHandoff(toolId, setInput)` 接收跨工具文本 | 自研 `state/handoff.rs` + `background_executor` 计算 | M5 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：核心是虚拟列表（上万行）+ 子串模式的字符级索引（必须按 chars 不能按 bytes）；配置区是扁平例外（不是 ConfigSection），若要统一可登记差异；去重后的输入写回必须保持编辑器 undo 语义（GPUI 自研编辑器需支持一次事务写回）。

#### folder_analyzer · 文件夹分析器 · apps/desktop-tauri/src/tools/FolderAnalyzer.tsx（303 行；子目录 folder-analyzer/ 6 个源文件 708 行；text；backendId folder_analyzer）

工具职责与主路径：只读分析目录；scan 统计类型分布/文本行数字数/最大文件，search 内容搜索（正则/大小写/隐藏文件），file 单文件解析（类型、大小、编码、行数词数、SHA-256、预览）；经 `tool_execute_stream` 流式进度 + 取消。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-folder_analyzer-001 | 外壳与顶部扁平配置 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:147-172 | 圆角卡片；顶部 `divide-y`：模式 Tabs / 参数行 `flex flex-wrap items-end gap-4 px-4 py-3` / 只读说明；searchAnchor `folder_analyzer:config` | 自研 `views/tools/folder_analyzer.rs` + `views/tool_panel.rs::FlatConfigBar` | M5 | 降级(DIFF-UI-06) |
| TOOL-folder_analyzer-002 | 模式 Tabs | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:155-167 | Tabs 三项 `scan/search/file`，testid `analyzer-mode-*`；无 h-7 紧凑覆盖（默认尺寸） | `component::tab::TabBar`（三项） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-003 | 选择目录/文件 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:173-188,88-142 | scan/search 显示「选择文件夹」按钮、file 显示「选择文件」；选中目录即按当前模式分析，选中文件立即 file 解析；取消选择不动作 | `platform/file_dialog.rs`（rfd 目录/文件选择）+ `component::button` | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-004 | 搜索模式行 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:189-203 | search 模式才渲染 Label `label_pattern` + Input `w-64` placeholder `placeholder_pattern`，必须非空才能运行 | `component::form` + `component::input::TextInput`（条件行） | M5 | 已实现 |
| TOOL-folder_analyzer-005 | 包含隐藏文件开关 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:204-209 | Switch `hidden-switch` + Label `label_hidden`，传给 scan/search 的 `options.include_hidden` | `component::switch::Switch`（带可读 label） | M5 | 已实现 |
| TOOL-folder_analyzer-006 | 正则/大小写开关 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:210-229 | search 模式另两个 Switch：`regex-switch`（is_regex）、`case-switch`（case_insensitive），均默认 false | `component::switch::Switch` ×2 | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-007 | 运行按钮与可运行条件 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:230-236,144-145 | `canRun = target && status!=='running' && (mode!=='search' \|\| pattern.trim())`；运行中文案切 `run_running`/`run_start`；file 模式无运行按钮 | `component::button`（loading 态）+ 状态派生 | M5 | 已实现 |
| TOOL-folder_analyzer-008 | 目标路径与只读说明 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:237-249 | 目标 `max-w-[40ch] truncate` + title 全文，未选时 `target_none`、已选 `target_set{path}`；底部 `readonly_notice` | `component::label`（truncate + tooltip）+ `component::text` | M5 | 已实现 |
| TOOL-folder_analyzer-009 | 拖放订阅与授权 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:49-86；apps/desktop-tauri/src/tools/folder-analyzer/analyzerApi.ts:28-40 | Tauri 拦截 HTML5 drop，用 `getCurrentWebview().onDragDropEvent`；drop 后 `fs_authorize_dropped_paths` 授权，取首条；dir→scan 立即跑、file→file 解析；非 Tauri 运行时跳过订阅防 ErrorBoundary | 自研 `platform/drop.rs`（GPUI 原生 drop 事件）+ 路径授权等价物 | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-010 | 进度与取消 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:253-272 | running 时 `Progress value={undefined}` 不确定态 + `state.message` + destructive 取消按钮 `analyzer-cancel` | `component::progress::Progress`（indeterminate）+ `component::button`（danger） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-011 | 错误提示 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:274-281 | `state.error` 时 `role=alert` 红框卡片 | `component::alert`（error） | M5 | 已实现 |
| TOOL-folder_analyzer-012 | 结果面板按模式切换 | apps/desktop-tauri/src/tools/FolderAnalyzer.tsx:243-299,30-47 | 仅在 `status=done && resultMode===mode` 渲染对应面板；切换 Tab 旧结果不渲染（三种报告结构互不兼容） | 自研 `views/tools/folder_analyzer.rs::ResultSlot`（枚举 Report） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-013 | 流式任务启动 | apps/desktop-tauri/src/tools/folder-analyzer/analyzerApi.ts:49-56 | `tool_execute_stream` 传 `toolId=folder_analyzer`、`filePath`、`text=searchText`、`params{mode,...options}`；返回 taskId | `tools/engine` 流式任务 API（Rust 侧已有 StreamingTool）+ `state/tasks.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-014 | 单文件同步解析 | apps/desktop-tauri/src/tools/folder-analyzer/analyzerApi.ts:58-70；apps/desktop-tauri/src/tools/folder-analyzer/useAnalyzerTask.ts:45-53 | file 模式走 `tool_execute`（流式端点会以 InvalidInput 拒绝），取 `value.extra`；一次往返完成 | `tools/engine::execute` 同步调用 + `background_executor` | M5 | 已实现 |
| TOOL-folder_analyzer-015 | 任务事件订阅 | apps/desktop-tauri/src/tools/folder-analyzer/analyzerApi.ts:90-121 | listen `tool_progress`/`tool_completed`/`tool_failed`，按 `payload.taskId` 过滤；progress 只取 processed/total/message；done 取 `output.extra` | 自研 `state/task_events.rs`（GPUI 事件总线，替代 Tauri event） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-016 | 本地任务状态机 | apps/desktop-tauri/src/tools/folder-analyzer/useAnalyzerTask.ts:15-92 | 状态 `idle/running/done/failed` + processed/message/result/error；run 先 dispose 旧订阅再置 running；cancel 按 taskId `tool_cancel`；卸载清理订阅 | 自研 `state/task_state.rs`（枚举 + 订阅句柄 RAII） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-017 | 扫描概览卡片 | apps/desktop-tauri/src/tools/folder-analyzer/ScanResultsPanel.tsx:37-69 | 4 列 stat 卡：total_files/total_dirs/humanBytes(total_bytes)/elapsed_ms；`truncated`/`cancelled` 时 Alert 说明部分结果 | `component::grid_layout` + 自研 `widgets/stat_card.rs`；`component::alert`（warning） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-018 | 扫描四类明细表 | apps/desktop-tauri/src/tools/folder-analyzer/ScanResultsPanel.tsx:71-203 | 二级 Tabs：按扩展名/按分类/文本度量/最大文件；表格列分别 ext/count/size、category/count/size、ext/files/lines/words、path/size；文本度量底部汇总 analyzed/lines/words/chars 与跳过大文件/二进制计数 | `component::tab::TabBar` + `component::table::Table`（四套列定义） | M5 | 已实现 |
| TOOL-folder_analyzer-019 | 搜索结果面板 | apps/desktop-tauri/src/tools/folder-analyzer/SearchResultsPanel.tsx:20-70 | 摘要 `search_summary{pattern,matches,files}` + truncated/cancelled 提示；命中合成单个只读编辑器文本：每文件一段 `match_group_header`，行 `L{line}:C{col}  {preview}`，编辑器关行号 | `component::label` + `widgets/code_editor.rs`（只读、lineNumbers=false） | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-020 | 单文件解析面板 | apps/desktop-tauri/src/tools/folder-analyzer/FileInspectPanel.tsx:18-95 | 键值行：path、类型（category+magic）、大小（human+bytes）、文本时 encoding 与 `lines/words/chars`、SHA-256（带复制按钮 + toast）；预览 CodeEditor 按扩展名高亮、无状态栏/粘贴/打开/清除、embedded | `component::description_list` + `component::clipboard` + `widgets/code_editor.rs`（embedded） | M5 | 已实现 |
| TOOL-folder_analyzer-021 | 结果类型与格式化 | apps/desktop-tauri/src/tools/folder-analyzer/types.ts:9-11,47-100,107-124 | 8 类 FileCategory `code/document/image/video/audio/archive/binary/other`；ScanReport/SearchReport/FileInspectReport 键为 snake_case 镜像 Rust serde；`humanBytes`、`categoryLabel` | 自研 `tools/folder_analyzer/types.rs`（serde 同构）+ 格式化函数 | M5 | 降级(DIFF-BEH-01) |
| TOOL-folder_analyzer-022 | 后端流式能力约束 | apps/desktop-tauri/src/lib/tool-catalog.ts:538-544；apps/desktop-tauri/src/tools/folder-analyzer/analyzerApi.ts:16-26 | Catalog 唯一带 `backendId:'folder_analyzer'` 的重工具；IPC 命令：`fs_open_folder_dialog`、`fs_open_dialog`、`fs_authorize_dropped_paths`、`tool_execute_stream`、`tool_execute`、`tool_cancel`；事件三件套 | 复用 `qraft-core` 的 `folder_analyzer` 工具 + `StreamingTool`；GPUI 经 `tools/engine` 调用，不新写分析算法 | M5 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：这是本组唯一后端流式工具，难点在「Tauri event → GPUI 事件总线」的等价物、拖放授权（`fs_authorize_dropped_paths`）、以及 file 模式与 stream 端点的能力差异；三张结果面板是大表格 + 二级 Tabs，用 `component::table`/`component::virtual_list` 复刻；树/图表在现状代码中并不存在（ScanResultsPanel 只有表格），不要凭空新增。

#### text_editor · 代码编辑器工作区（CodeEditor 工具） · apps/desktop-tauri/src/tools/CodeEditor.tsx（8 行壳 → re-export）+ apps/desktop-tauri/src/tools/code-editor-workspace/（38 文件，约 1.4 万行；分类 editor；backendId 无） · M6

> **2026-12-06 编辑器重写（`07-editor-parity-plan.md` E1–E6）**：本组行中标注「降级/砍掉」的多数能力已落地——左右卡片 + 可拖拽左栏、Tab 右键/固定/重开/批量关闭、对比差异分组与只读 diff、多根懒加载文件树 + 新建/重命名/删除、编码/EOL/缩进/换行/语言选择器、跨标签查找替换、Alt+←/→ 位置历史、>20MB 大文件只读窗口（虚拟滚动/搜索/跳转/复制）、历史与磁盘快照对比、全局搜索覆盖全部打开标签。仍保留的降级：折叠/Minimap/LSP（CAP-01g）、Tab 与文件行拖拽排序、Markdown 预览（CAP-04）、对比视图只读（不内嵌可编辑 diff）。
>
> **2026-12-12 多光标收口（`38-round21-completion-plan.md`）**：编辑器命令层对齐 Zed——Alt+点击、Ctrl+Alt+↑/↓（macOS Cmd+Alt）多光标，`Ctrl/Cmd+D` 选中下一次出现、`Ctrl/Cmd+Shift+L` 选中全部出现，`Ctrl/Cmd+Shift+K` 删除行、`Ctrl/Cmd+Shift+D` 复制行、`Alt+↑/↓`（macOS Ctrl+Cmd+↑/↓）移动行、`Ctrl/Cmd+/` 切换行注释；输入/删除/剪贴板/撤销按多选区执行由 gpui-base 提供。仍保留：折叠/Minimap/LSP（CAP-01g）。

工具职责与主路径：一个多标签代码编辑器工作区（VSCode 简化版）——文件/文件夹打开 → Tab 池化编辑（Monaco）→ 保存/编码/EOL/缩进 → 左右并排 Diff、本地历史版本、大文件（>20MB）流式只读查看与全文搜索；无配置栏，全部命令在 Titlebar 菜单栏 + Tab 栏 + 左栏 + 状态栏。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-text_editor-001 | 工具壳与懒加载入口 | apps/desktop-tauri/src/tools/CodeEditor.tsx:1-8 | 8 行壳，仅 re-export 工作区根组件；registry 懒加载、ToolPanel 注入 `ToolProps`，每工具独立 chunk | `views/tool_panel.rs` 注入 `ToolId` → `views/tools/code_editor.rs` | M6 | 已实现 |
| TOOL-text_editor-002 | 整体布局（无配置栏） | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:660-674,748 | `flex h-full flex-col bg-background-layer`；左栏卡片 `width: leftSidebarVisible ? sidebarWidth px : 0`、`@container/sidebar`、`rounded-lg border bg-sidebar`；右栏卡片含 Tab 栏+内容；无 ConfigSection/ConfigRow（编辑器工具唯一无配置栏的复杂工具） | `component::resizable::h_resizable`（左栏可折叠/钉住宽度）+ 自研 `views/tools/code_editor.rs` 两卡片布局；无 form 模块 | M6 | 降级(DIFF-UI-06) |
| TOOL-text_editor-003 | Titlebar File/View 菜单栏 | apps/desktop-tauri/src/tools/code-editor-workspace/useEditorWorkbenchMenus.ts:35-181 | File 组：新建(Ctrl+N)/打开…(Ctrl+O)/打开文件夹…/保存(Ctrl+S，大文件禁用)/全部保存(Ctrl+Shift+S)/关闭/全部关闭；View：切换左栏(Ctrl+B)；快捷键标签动态读 `config.shortcuts` 与 `DEFAULT_SHORTCUTS`，空串不显示；testId toolbar-new/open/open-folder/save/save-all/close-all/toggle-sidebar；原顶部工具栏已整体迁入 Titlebar 菜单栏 | `component::title_bar::TitleBar` + `component::menu::MenuBar`（自研 `widgets/tool_menubar.rs` 复用现有 tool_menubar 逻辑，菜单项 = 命令 + 可用性 + 键位） | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-004 | 工作区空态 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:835-872 | `min-h-[280px]` 垂直+水平居中；FilePlus2 图标、`no_open_editors` 文案；三按钮 打开文件(empty-open)/打开文件夹(empty-open-folder)/新建(empty-new) | `component::empty::Empty` + `component::button::Button` | M6 | 降级(DIFF-UI-06) |
| TOOL-text_editor-005 | 左栏标题区 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorLeftSidebar.tsx:373-461 | `h-7`；ChevronDown 折叠（openEditorsCollapsed）、标题 `open_editors`（10px 大写 tracking-wider）、dirty 徽章 `dirty_badge({num})`；悬停右侧三动作 新建/全部保存/全部关闭（FilePlus2/Save/X），空列表恒显；窄栏经 `@container/sidebar` 压缩 | `component::accordion::Accordion`（折叠）+ `component::badge::Badge` + 自研 `views/tools/editor_sidebar.rs` | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-006 | 左栏打开文件行 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorLeftSidebar.tsx:534-659 | 行 `flex items-center gap-2 rounded px-2 py-1 text-xs`；激活 `bg-sidebar-primary/15`；Ctrl/Cmd 多选 `bg-sidebar-primary/10`；dirty 圆点固定槽 `w-3.5`、FileIcon、标题 truncate、描述列 `dirNameFromPath(path)` 或 `untitled_auto_title`、pin 图标 ml-auto、悬停 X（data-sidebar-close）；中键关闭 | `component::list::List`（自绘行）+ `component::badge::Badge`；多选/中键为自研交互 | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-007 | 左栏拖拽排序 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorLeftSidebar.tsx:214-358 | Pointer Events 自实现（HTML5 DnD 在 Tauri v2/WebView2 不可用）：5px 阈值、纵向插入点、固定区约束、window pointerup/pointercancel 兜底、拖后抑制 click、拖动行 opacity-40 + 2px 竖线指示 | `ui/tools/text_editor/render.rs` 左栏行与 Tab 栏共用 `on_drag`/`on_drop` 原生拖放（拖影）；`move_tab` 按显示顺序（固定 Tab 在前）重排并执行固定区约束（与 Tauri `reorderTabs` 一致），`editor_move_tab_respects_pinned_group` 覆盖 pinned 边界与激活项跟随 | M6 | 已实现 |
| TOOL-text_editor-008 | 对比差异分组 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorLeftSidebar.tsx:694-854 | compares>0 时显示独立分组（compareCollapsed，`max-h-40`）；数量徽章、悬停全部关闭；每项 `a ⟷ b` 标签 + 悬停 X，中键关闭、右键菜单（关闭/全部关闭），testid compare-section/compare-close-all | `component::collapsible::Collapsible` + `component::list::List` | M6 | 已实现 |
| TOOL-text_editor-009 | 文件夹树（懒加载） | apps/desktop-tauri/src/tools/code-editor-workspace/FolderTreeSection.tsx:2-25,130-175 | 每个根文件夹一棵树；展开某目录才经 `fs_read_dir` 读子项并缓存会话内存；`expandedDirs` 持久化；refreshKey 递增清缓存并按 expandedDirs 自动补齐；多根按顺序展示，根头可关闭文件夹 | `component::tree::Tree`（懒加载由 view 侧按展开事件触发 `fs_read_dir` 等价命令）；展开态来自 workspace | M6 | 已实现 |
| TOOL-text_editor-010 | 树行与右键菜单 | apps/desktop-tauri/src/tools/code-editor-workspace/FolderTreeSection.tsx:263-351 | 目录行：chevron（展开 rotate-0/收起 -rotate-90）+ 图标 + 名称，`padding-left: 4 + depth*DEPTH_STEP_PX`，aria-expanded；文件行占位槽对齐；右键菜单：目录→新建文件/新建文件夹，通用→重命名(ctx-tree-rename)/删除(ctx-tree-delete)/资源管理器(ctx-tree-reveal)/复制路径(ctx-tree-copy-path) | `component::tree::Tree` 行渲染 + `component::menu::ContextMenu`（自研 `widgets/context_menu.rs`） | M6 | 已实现 |
| TOOL-text_editor-011 | 树操作对话框 | apps/desktop-tauri/src/tools/code-editor-workspace/TreeOperationDialogs.tsx:1-112；apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:893-902 | treeOp 状态驱动：新建文件/文件夹（输入名）、重命名（输入名）、删除（确认，危险色）；成功后 treeRefreshKey 递增、toast；删除走 `fs_delete_entry` | `component::dialog::Dialog` + `component::input::TextInput` + `component::button::Button`（danger） | M6 | 已实现 |
| TOOL-text_editor-012 | Tab 栏容器 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorTabsBar.tsx:310-344 | `flex h-7 shrink-0 items-stretch overflow-hidden rounded-t-lg border-b bg-background-layer`，role=tablist；外层横向 `ScrollArea`（type=hover，scrollbarClassName h-1.5）；内层 `flex h-full min-w-max items-stretch`；空态 `h-7 px-3 text-xs` 居中 `no_open_editors` | `component::tab::TabBar`（横向滚动内置）+ 自研拖拽/溢出 | M6 | 已实现 |
| TOOL-text_editor-013 | Tab 项 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorTabsBar.tsx:422-509 | `group relative flex h-7 shrink-0 min-w-[120px] max-w-52 items-center gap-1.5 border-r px-3 text-xs`；激活 `border-b-[3px] border-b-primary bg-card`；pinned→Pin 图标，否则 FileIcon；标题 truncate+title；largeFile→「大」徽章 `bg-accent text-[10px]`（testid editor-tabs-large-*）；dirty 圆点/关闭 X 共用槽位悬停淡入；中键关闭；激活 Tab 自动滚入视野（左右各留 8px smooth） | `component::tab::Tab` 定制渲染（badge/icon/close slot）+ `component::button::Button` ghost | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-014 | Tab 拖拽排序 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorTabsBar.tsx:154-307 | Pointer Events 自实现：5px 阈值、按水平位置左/右半算插入点、固定 Tab 只能固定区移动、拖到边缘自动横滚 12px、window pointerup/pointercancel 兜底；固定 Tab 稳定排序到最前 :148-152 | GPUI 原生 `on_drag` + 自研插入点算法 | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-015 | Tab 右键菜单 | apps/desktop-tauri/src/tools/code-editor-workspace/TabContextMenu.tsx:81-147 | 两项共享（顶栏 Tab 与左栏行）：重命名/比较所选内容(左栏多选≥2，带数量)/关闭/关闭其他/关闭右侧/关闭已保存/全部关闭/固定(✓)/资源管理器显示(无 path 禁用)/复制路径(禁用)/复制相对路径(恒禁用)/保存(显示真实 Ctrl+S)/历史版本(无 path 禁用)；未实现能力直接不显示 | `component::menu::ContextMenu`（自研 `widgets/context_menu.rs`）+ `component::kbd::Kbd` 显示快捷键 | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-016 | Tab 溢出下拉 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorTabsBar.tsx:580-640 | 溢出「⋯」按钮 → DropdownMenu 右对齐 `max-h-72 w-56`，列全部 Tab（Pin/FileIcon/标题/dirty 圆点）与对比项，分隔线；点击激活 | `component::popover::Popover` + `component::list::List` | M6 | 降级(DIFF-UI-06) |
| TOOL-text_editor-017 | 未保存确认状态机 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:273-345,512-557 | `unsaved {mode: close-tab/close-pinned/close-all/close-batch, tabId?, batchAction?, source: tabs/sidebar}`；pinned→close-pinned；dirty→close-tab；干净直接关；批量 close-others/close-right 走 close-batch；UnsavedPopover 锚定 Tab/行下方，三选 保存/不保存/取消 | `component::popover::Popover` + `component::dialog::Dialog`（三选按钮）；状态机照搬 | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-018 | 主编辑器单实例复用 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:575-657 | 单个 Monaco 实例 + `modelKey=tabId` 模型池：切 Tab 只 setModel，undo/viewState 存活；`data-testid=editor`、searchAnchor、header=PathBreadcrumb 或标题、language、onChange 写 store、sizeBytes 字节统计（deferred） | 自研 `widgets/code_editor.rs`（GPUI 无 Monaco 等价；`component::input::editor::Editor` 只有基础文本，无模型池/大文件/多语言 LSP，需自研多 buffer 缓存） | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-019 | 编辑器行为集（Tab 级） | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:600-651 | wordWrap 每 Tab 独立默认 true；indentOverride 覆盖全局或跟随；encoding（默认 utf-8，重开/另存编码）；EOL 切换 CRLF↔LF 后标记未保存；minimap 全局开关且内容 >200_000 字符强制关闭（MINIMAP_DISABLE_CONTENT_CHARS）；contextMenuSections 命名风格(Ctrl+Shift+U)/大小写(Ctrl+Shift+L) | `text_editor`：wordWrap/indent/encoding/EOL 每 Tab 独立；括号配对着色（按嵌套深度 6 色）、吸顶作用域条、Minimap（画布绘制 + 点击/拖动滚动，>200k 字符自动关闭）与命名/大小写命令已接入（`ui/tools/text_editor/{mod,render,model}.rs`） | M6 | 已实现 |
| TOOL-text_editor-020 | Markdown 三视图 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:196-267,780-830 | `isMarkdownDocument` 时三按钮 编辑/分屏/预览（PenLine/Columns2/Eye，testid editor-md-{edit,split,preview}，aria-pressed）；偏好存 markdownEditorStore；预览模式卸载编辑器、保留浮层按钮；分屏用 MarkdownEditorPane + 共享 TextDiffView | GPUI 第 76 轮落地：`ui/tools/text_editor/{mod,render,markdown_preview}.rs` 三态控件 `editor-md-mode-{edit,split,preview}`、按 Tab 记忆 `MarkdownViewMode`、复用 `logic::markdown::parse_markdown` 与 `config::split_ratio("editor-md-split")` | M6 | 已实现 |
| TOOL-text_editor-021 | 保存与冲突处理 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:904-915 | useFileSaveActions：saveTabById/handleSave/handleSaveAll/reopenWithEncoding/saveWithEncoding；`fs_write_file_encoded` 带 expectedMtime 乐观锁；冲突弹 FileModifiedDialog 三选 覆盖/对比/重新加载 | `component::dialog::Dialog` + `component::notification::Notification`；IPC 桥 `tools/editor/files.rs` | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-022 | 打开链路与系统打开 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:125-163；apps/desktop-tauri/src/tools/code-editor-workspace/fileOps.ts:131-137,443-444 | useFileOpenActions：handleOpen（fs_open_dialog）/handleOpenFolder（fs_open_folder_dialog）/handleOpenTreeFile（失败分流）；系统文件关联 `app_pull_open_files` 拉取后在 handleOpen 打开；成功后 clearActiveCompare | `views/tools/code_editor.rs` 命令层 + `tools/fs/open.rs`（沿用现有 fs_authorize/单实例路由） | M6 | 已实现 |
| TOOL-text_editor-023 | 文件对比视图 | apps/desktop-tauri/src/tools/code-editor-workspace/FileCompareView.tsx:1-159 | 内嵌主区：复用共享 `TextDiffView`（行级红绿 + 词级高亮 + gutter 色条 + 右缘标尺 + 统计/行内切换/滚动同步）；工具栏三个 ignore 开关（空白 ␣≠ / 大小写 Aa / 换行 ⇥≠）读写 textCompareStore 共享偏好；两侧可直接编辑回写 Tab；语言按扩展名分别推断（旧实现写死 plaintext 已修）；swap/导出补丁 | `component::diff::DiffView`（本组最强对应：gpui-component 自带 diff 模块）+ 自研 `views/tools/file_compare.rs` 工具栏；ignore 开关复用 text_compare 的 options store | M6 | 已实现 |
| TOOL-text_editor-024 | 本地历史版本对话框 | apps/desktop-tauri/src/tools/code-editor-workspace/FileHistoryDialog.tsx:1-117 | 每次覆盖保存前 Rust 把旧内容快照到 file-history/；对话框列快照（新→旧，时间/大小），默认选最新；动作 对比当前（当前 vs 历史进内建 ComparePair）/恢复内容（读进新 Tab，不动原文件）/清空历史（两段确认，3s 超时复原）；列表键盘 ↑↓ 循环、Home/End、Enter 对比，role=listbox + aria-activedescendant；数据由宿主加载（纯展示） | `component::dialog::Dialog` + `component::list::List` + `component::kbd::Kbd`；IPC fs_file_history_list/get/clear 走 `tools/editor/history.rs` | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-025 | 大文件只读模式入口 | apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:1-20,444-463 | 超过编辑器整读上限（20MB）走 largeFile Tab：不持有 content/savedContent（内容不进内存与持久化）；打开即 `fs_large_file_info` 建行校准点，进度事件 `app:large-file-progress`；扫描中居中进度条（h-1.5 w-64 + 百分比 tabular-nums），失败显示 `large_scan_failed{reason}` | 自研 `views/tools/large_file_viewer.rs` + `component::progress::Progress` + `component::empty::Empty`（错误态） | M6 | 已实现 |
| TOOL-text_editor-026 | 大文件全文流式搜索 | apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:335-420,490-600 | 26px 标题栏内嵌搜索框（h-[22px] w-40，Search 图标）+ 大小写 Aa 开关（切换即重跑）；搜索走 `fs_large_file_search`（scanId 代次防竞态、先取消上一趟、ERR_CANCELLED 丢弃）；进度徽章 `{pct}%`，完成徽章 `large_search_hits{count}`；命中列表 `max-h-48`，每行行号 + preview，点击虚拟定位跳转；truncated/empty 提示；卸载取消扫描 | `component::input::SearchInput`（input 模块 search）+ `component::list::List` + 自研 `tools/editor/large_file.rs` 代次协议 | M6 | 已实现 |
| TOOL-text_editor-027 | 大文件虚拟滚动与行分组 | apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:44-74,159-205,603-648 | LINES_PER_WINDOW=800、OVERSCAN_LINES=40、GUTTER_WIDTH=92、CACHE_WINDOWS=6、CACHE_FILES=4；scrollTop rAF 合帧；总高 >MAX_SCROLL_PX(16MB) 启用行分组 rowsPerUnit（上限 32，unit 行号 `line+rows`）；行绝对定位 + 等宽字体；超长行 4MB 截断标记 `large_truncated` | `component::virtual_list::VirtualList`（固定行高、可视区±缓冲）+ 自研行分组换算；gutter 自绘 | M6 | 已实现 |
| TOOL-text_editor-028 | 行窗口锚点缓存 | apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:64-135,225-255 | 窗口缓存池：按 `path:lineCount` 分片、片内起始行 LRU、片间 LRU；in-flight Promise 也入缓存去重；读取锚点优先复用分片内 ≤目标行 的最大 next 锚点（滚动接续零数行），否则取最近校准点；`fs_read_file_lines(path,encoding,offset,line,startLine,count)` 返回 nextOffset/nextLine；失败不缓存并 toast | 自研 `tools/editor/large_file_cache.rs`（LRU 双维度）+ `fs_read_file_lines` 等价命令；逻辑与 UI 解耦 | M6 | 已实现 |
| TOOL-text_editor-029 | 大文件状态栏与跳转 | apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:650-703 | 24px 状态栏：转到行按钮（GotoLineQuickPick）、EOL（CRLF/LF）、编码 label、总行数（toLocaleString）、文件大小；复制选中行（window.getSelection，空则 `large_copy_empty`）；标题栏「复制选中」按钮 + 规模徽章 | `component::status_bar::StatusBar` + `component::kbd::Kbd` 键位；复制走 `component::clipboard` | M6 | 已实现 |
| TOOL-text_editor-030 | 工作区持久化 | apps/desktop-tauri/src/tools/code-editor-workspace/useWorkspacePersistence.ts:28-90；apps/desktop-tauri/src/tools/code-editor-workspace/useEditorWorkspaceStore.ts:6 | 整份 workspace 防抖写入 Rust config `tool_prefs.editor_workspace_v1`；防抖窗口按 Tab 内容总长度自适应（`persistDelayFor`）；窗口关闭不弹确认（sticky 已落盘）；largeFile Tab 只持久化身份与路径（schema.ts:250-262） | `tools/editor/workspace_store.rs`（serde 同构）+ 自研防抖；config 落盘沿用 `config.json` | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-031 | 工作区 schema 与默认值 | apps/desktop-tauri/src/tools/code-editor-workspace/schema.ts:138-169,250-298 | `Workspace { tabs, activeTabId, leftSidebarVisible, sidebarWidth, folders, expandedDirs }`；默认 sidebarWidth=288、visible=true；EditorTab 字段 id/title/autoTitle/path/language/content/savedContent/pinned/wordWrap/indentOverride/encoding/largeFile(+Info/Progress/Error)；旧持久化数据缺省兼容（pinned=false、wordWrap=true、encoding=utf-8） | 自研 `tools/editor/schema.rs`（含旧版本字段缺省迁移，对齐「已发布数据契约」） | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-032 | 侧栏拖拽收起/恢复语义 | apps/desktop-tauri/src/tools/code-editor-workspace/schema.ts:171-219；apps/desktop-tauri/src/tools/code-editor-workspace/SidebarResizeHandle.tsx:69-146 | resolveSidebarResize：隐藏态右移→show（最小宽起步并钉住）；pinned 左移越过 -SIDEBAR_HIDE_DELTA(48) → hide；非 pinned 左移至 MIN-HIDE_DELTA → hide 且不覆盖已存宽度；宽度 clamp 180~1200；分隔条 role=separator + aria-valuenow/min/max；隐藏期间左移 idle | 自研 `widgets/sidebar_resize.rs`（GPUI 无自动隐藏侧栏，需自研拖拽把手）；`component::resizable` 只提供固定分隔 | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-033 | 快捷键与直达键 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:271,439-464 | useToolShortcut 注册 save_file/new_file/open_file/save_all/close_editor/close_all_editors/toggle_editor_sidebar/next_tab/previous_tab/reopen_closed_tab/navigate_edit_back/navigate_edit_forward（用户可自定义，键位来自 config.shortcuts）；Alt+1..9 直达第 N Tab（固定映射不进 ShortcutBinding） | 自研 `shortcuts/registry.rs`（从 config.shortcuts 读绑定）+ GPUI `KeyBinding`；Alt+N 走 key context | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-034 | IPC 命令清单 | apps/desktop-tauri/src/tools/code-editor-workspace/fileOps.ts:126-511 | 20+ 命令：fs_open_dialog/fs_open_folder_dialog/fs_read_dir/fs_create_entry/fs_rename_entry/fs_delete_entry/fs_file_mtime/fs_watch_open_files/fs_read_text_file_encoded/fs_write_file(_encoded)/fs_save_bytes/fs_save_text_file_encoded/fs_reveal_in_explorer/app_pull_open_files/fs_large_file_info/fs_read_file_lines/fs_large_file_search/fs_cancel_large_file_scan/fs_file_history_list/get/clear；统一 invokeCommand envelope + safeInvoke | 全部下沉为 `tools/editor/files.rs` / `tools/editor/history.rs` 的域命令（不经 Tauri command 层）；GPUI 直接调用 Rust 函数 | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-035 | 外部变更监测 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:222；apps/desktop-tauri/src/tools/code-editor-workspace/fileOps.ts:174-184 | useExternalChangeHint：`fs_watch_open_files` 注册已打开文件 + `fs_file_mtime` 比对；磁盘被外部修改时提示重新加载/对比，不静默覆盖 | 自研 `notify` 文件监听（Rust 侧已有依赖）+ `component::notification::Notification` | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-036 | 语言推断与语言选择 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:638-651,938-953；apps/desktop-tauri/src/tools/code-editor-workspace/languageMap.ts:1-352 | 状态栏右侧语言徽章（LanguageIcon + 语言名）点开 EditorLanguagePicker；languageAuto 时按扩展名 `inferLanguageFromPath`，未识别回退 plaintext；手动选择后置 languageAuto=false | 自研 `tools/editor/language_map.rs`（从现有 languageMap 生成表）+ `component::popover::Popover` + `component::searchable_list::SearchableList`（语言可搜） | M6 | 降级(DIFF-BEH-01) |
| TOOL-text_editor-037 | 编辑历史位置导航 | apps/desktop-tauri/src/tools/code-editor-workspace/EditorWorkbench.tsx:84-97,419-430 | editLocationHistory goBack/goForward（Alt+←/→）；跳转后位置恢复带 120ms×20 重试（Monaco 布局未就绪）；cycleActiveTab 支持 next/previous Tab | `widgets/code_editor.rs` 自维护 (tabId, offset) 栈；GPUI 无 Monaco 布局延迟，重试逻辑可退化 | M6 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是 Monaco 依赖（模型池/viewState/语法高亮/minimap/列选择）——GPUI 无等价控件，必须自研 `widgets/code_editor.rs`（建议 `component::highlighter` 做 tree-sitter 高亮 + 自研多 buffer/undo 栈），语言服务与 minimap 可直接降级；`component::diff` 可承接左右并排 Diff，但 TextDiffView 的折叠/对齐区/标尺装饰在 GPUI 里需自绘（复用 text_compare 的 GPUI 渲染器）；大文件虚拟滚动 + 行分组 + 锚点协议是纯 Rust 逻辑，可 1:1 迁移（`component::virtual_list` 只负责渲染）；标题栏菜单/标签拖拽/侧栏自动隐藏/未保存三选这些 DOM 特化交互要按 GPUI 原生拖放与 `component::popover` 重写；跨平台文件监听、编码（windows-1252/utf-16）与 enough 冲突乐观锁继续留在 Rust 侧。

#### pdf_editor · PDF 编辑器 · apps/desktop-tauri/src/tools/pdf/（7 文件 2539 行 + 共置测试；分类 editor；backendId 无） · M7

工具职责与主路径：多 Tab PDF 工作区——打开（对话框/系统关联/拖放）/ 2MB 分块读入 → pdfjs 画布渲染（可见页虚拟化）→ 表单填写 + 文本/便签/高亮/删除线叠加 → pdf-lib 合并写回保存；另有页提取/合并/转图片；全部编辑驻留内存（不持久化），dirty 标记提示。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-pdf_editor-001 | 工具壳与多 Tab 卡片 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:1108-1116 | 外层 `flex h-full flex-col overflow-hidden rounded-lg border bg-background shadow-sm`（data-testid=pdf-editor-root；对齐 JsonFormatter/MarkdownPreview 卡片）；无 ConfigSection，所有配置在主区工具条/侧栏面板 | `apps/desktop-gpui/src/ui/tools/pdf_editor.rs`（工具条 + 页面列表/文本分栏） | M7 | 降级(DIFF-BEH-01) |
| TOOL-pdf_editor-002 | 文档 Tab 栏 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:1117-1207 | 28px 高 VSCode 风 Tab：横向 `ScrollArea`（type=hover，细滚动条 h-1.5）、`role=tablist`；Tab `min-w-[120px] max-w-52`，激活底 3px primary + bg-card；FileText 图标 + 标题 truncate + dirty 圆点/关闭 X 共用槽位（悬停交叉淡入）；中键关闭（onMouseDown button===1）；Enter/Space 键盘切换；激活 Tab 自动滚入视野（左/右 8px，smooth）；关闭前 dirty 弹 Popover 三选（保存并关闭/不保存/取消，保存失败保持打开，savingOnClose 防重入） | `component::tab::TabBar`（横向滚动、middle-click、激活滚入）+ `component::popover::Popover` 三选；自研 `widgets/tab_close_confirm.rs` | M7 | 降级(DIFF-BEH-01) |
| TOOL-pdf_editor-003 | 合并与打开按钮 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:1278-1301 | 固定滚动区外右端两枚 28px 图标按钮：合并（Combine，需 ≥2 文档，禁用态）/ 打开（FolderOpen，opening 禁用）；合并按 Tab 顺序 `mergePdfs` → 新 Tab（无路径，保存走另存为），提示 merge_need_two/merge_done/merge_failed | `apps/desktop-gpui/src/ui/tools/pdf_editor.rs`（工具条 + 页面列表/文本分栏） | M7 | 已实现 |
| TOOL-pdf_editor-004 | 空态 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:951-967,1304-1308 | 无文档时整页空态：FileText 48px 图标 + 标题/描述 + 「打开」按钮（testid pdf-open-first），flex 垂直水平居中 | `ui/tools/pdf_editor.rs::render` 空态 | M7 | 已实现 |
| TOOL-pdf_editor-005 | 多文档会话 store | apps/desktop-tauri/src/tools/pdf/pdfDocsStore.ts:1-12,112-231 | Zustand 内存 store（不持久化，关闭应用即丢）：`PdfDoc{id,title,path,base64,size,dirty,rev}`；`openPdfFromSystem/User`（同路径复用并刷新字节、rev+1）、`openPdfBytes`（提取/合并产物，无路径）、`closeDoc`（激活跳相邻）、`switchDoc`、`markDirty`（已 dirty 也 rev+1）、`commitSaved`（rev 不一致=过期快照，只采纳 path 不清 dirty） | 自研 `tools/pdf/docs_store.rs`（会话内 Rust 状态，不落盘）；rev 乐观锁语义照搬 | M7 | 已实现 |
| TOOL-pdf_editor-006 | 打开与大小上限 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:1071-1106；apps/desktop-tauri/src/tools/pdf/pdfOps.ts:48-94 | `fs_open_pdf_dialog` 只取元信息 → ≤2MB 整读 `fs_read_pdf`、更大按 `fs_read_pdf_chunk` 2MB 循环拼装（块级 base64，峰值=块大小×4/3）；Rust 强制 100MB 上限，ERR_FILE_TOO_LARGE details{size,max} 映射本地化提示 err_file_too_large | `ui/tools/pdf_editor.rs::load_path` 读前 `metadata` 校验 `MAX_PDF_BYTES`=100MB（与 Tauri `PDF_FILE_MAX_BYTES` 一致）；超限映射本地化 `err_file_too_large(size,max)`；进程内直读无需分块 base64 | M7 | 已实现 |
| TOOL-pdf_editor-007 | 保存链路 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:325-383 | 表单值优先写回 AcroForm（`applyFormValues`，部分失败 toast partial_form_save）→ 叠加绘制（`applyOverlays`，partial_overlay_save）→ 有路径 `fs_save_bytes_to_path` 覆盖、无路径 `fs_save_bytes` 另存为（取消返回 saved:false 保持打开）；保存成功 `commitSaved(..., savedRev)` 并 toast saved；挂载时向根组件注册 performSave 供「保存并关闭」复用 | 自研 `tools/pdf/save.rs` + `component::dialog::Dialog`（另存为走 fs 对话框）；rev 快照协议同 store | M7 | 已实现 |
| TOOL-pdf_editor-008 | dirty 判定 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:145-146；apps/desktop-tauri/src/tools/pdf/pdfDocsStore.ts:205-211 | `doc.dirty ｜｜ 表单值有变 ｜｜ overlays.length>0`；表单值/叠加编辑即 markDirty（rev 递增）；关闭 Tab 时 dirty → 三选确认 | 自研 `tools/pdf/dirty.rs`；确认框复用 `component::popover::Popover` | M7 | 已实现 |
| TOOL-pdf_editor-009 | 工作区左右分栏 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:469-477,627-785 | `ResizablePanelGroup orientation="horizontal"`：渲染视图 68%（min 40）/ 侧栏 32%（min 20）；ResizableHandle withHandle；侧栏整栏 `ScrollArea` + `space-y-4 p-3` | `apps/desktop-gpui/src/ui/tools/pdf_editor.rs`（工具条 + 页面列表/文本分栏） | M7 | 已实现 |
| TOOL-pdf_editor-010 | 工具条模式分段控件 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:483-511 | `pdf-toolbar` 横排 wrap：5 段互斥模式（select/text/note/highlight/strike，FileText/Type/StickyNote/Highlighter/Minus 图标 + 文案，`aria-pressed`、data-testid=pdf-mode-*，激活 bg-accent）；`role=group` + aria-label | `component::tab::TabBar`（紧凑分段，h-7 text-xs）或 `component::button::Button` 组；图标 `gpui_component::Icon` | M7 | 已实现 |
| TOOL-pdf_editor-011 | 叠加文本输入 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:513-521 | 仅 text/note 模式显示 `Input`（h-6 w-56 text-xs，placeholder text_placeholder，testid pdf-pending-text）；输入内容供点击页面放置 | `component::input::TextInput`（h-6 紧凑）+ 条件渲染 | M7 | 已实现 |
| TOOL-pdf_editor-012 | 保存/页码/缩放区 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:523-569 | 右侧：保存按钮（ghost sm h-6，Save 图标，无 path 文案切 save_as，dirty/saving 禁用，title）；页码指示 `{size} · {currentPage}/{pageCount}`（pdf-page-indicator，tabler 数字）；缩放 −/百分比/+（size-6 图标按钮，aria-label，25% 步进，范围 50%~300%） | `apps/desktop-gpui/src/ui/tools/pdf_editor.rs`（工具条页码 + 26px 缩放图标按钮；保存按钮在标注工具条，dirty 禁用） | M7 | 已实现 |
| TOOL-pdf_editor-013 | 页面滚动区与页 slot | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:572-623 | `relative min-h-0 flex-1 overflow-auto bg-neutral-100 dark:bg-neutral-900`（testid pdf-viewer）；页容器 `flex flex-col items-center gap-4 p-4`；每页一个 slot（`container-type: inline-size`、白底 shadow-md、宽 `calc((100% - 4rem) * zoom)`、maxWidth 100%、minHeight 100）；页尺寸采集中覆盖遮罩（role=status，testid pdf-collecting，backdrop-blur）；槽内绝对定位渲染叠加 chip | `ui/tools/pdf_editor.rs::viewer`（连续多页滚动视口 + 每页 slot 白底/边框/画布 bounds 捕获 + 槽内绝对定位叠加 chip；页尺寸推导占位高度） | M7 | 已实现 |
| TOOL-pdf_editor-014 | 叠加对象点击放置 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:263-303 | 工具模式非 select 时点击页 slot：坐标归一化为页内比例（x/width、y/height），text/note 需先有文本（空则 warning text_prompt），highlight/strike 固定 120/20 比例宽高，text 字号 14/rect.width；放置后选中并 markDirty | 自研 `widgets/pdf_overlay_place.rs`（GPUI 点击坐标 → 归一化，无需 DOM rect，直接由 slot bounds 计算） | M7 | 已实现 |
| TOOL-pdf_editor-015 | 叠加标记渲染 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:865-949 | `OverlayChip`：absolute 百分比定位（left/top = x/y×100%）；box 类宽高按 slot 百分比；文本字号用 `calc(fontSize×100cqw)` 随容器宽等比；颜色按类型默认（text #1f2937/note #f59e0b/highlight #fde047/strike #ef4444）；选中 border-ring z-20；悬停右上角 X 删除；strike 文本 line-through | 自研 `widgets/pdf_overlay_chip.rs`（GPUI 绝对布局 + 百分比尺寸；`cqw` 换算为容器宽比例）；删除按钮 `component::button` | M7 | 已实现 |
| TOOL-pdf_editor-016 | 页面操作面板（提取/转图） | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:711-781 | 侧栏第三节 pages_section（FileOutput 图标 + `({pageCount}P)`）：页范围 Input（h-7 text-xs，placeholder 支持 "1-3,5,8-"）；提取按钮（outline sm w-full，pagesBusy 禁用）；转图片分组：格式 Select（PNG/JPEG，h-7 w-20）+ 倍率 Select（1×/2×/3×）+ 导出按钮（Download） | `component::input::TextInput` + `component::select::Select`（h-7）+ `component::button::Button`；页操作 Rust 侧 `pdf-lib` 等价（lopdf/pdf-lib-rs） | M7 | 已实现 |
| TOOL-pdf_editor-017 | 表单面板 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:633-654,791-863 | 侧栏第一节 form_section（Sigma 图标 + 字段数）：无表单显示 no_form；字段按类型渲染——checkbox→`Switch`+Label、radio/dropdown/optionlist→`Select`（h-7，placeholder field_empty，testid pdf-field-{type}）、text→`Input`（h-7），readOnly/button 禁用 | `component::form::Form` + `component::switch::Switch` + `component::select::Select` + `component::input::TextInput`；字段枚举在 Rust（pdf-lib 等价） | M7 | 已实现 |
| TOOL-pdf_editor-018 | 叠加对象面板 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:656-709 | 侧栏第二节 overlay_section（MessageSquare 图标 + 数量）：列表项 `#页 模式 文本` + 删除 Trash2（hover destructive，testid pdf-overlay-remove-*）；选中项 bg-accent；选中 text/note 时下方 Textarea（min-h-16）实时改文本并 markDirty | `component::list::List` + `component::input::TextArea`（input 模块）+ `component::button` icon | M7 | 已实现 |
| TOOL-pdf_editor-019 | 页码表达式解析 | apps/desktop-tauri/src/tools/pdf/pdfPages.ts:40-64 | "1-3,5,8-" 逗号分段：`N`/`N-M`/`N-`/`-M`；越界截断到 [1,pageCount]；非法段/倒序段令整体非法返回 null；输出去重升序；空表达式由 UI 视为全选 | Rust `tools/pdf/range.rs` 纯函数（1:1 移植，含单测） | M7 | 已实现 |
| TOOL-pdf_editor-020 | 页提取/合并 | apps/desktop-tauri/src/tools/pdf/pdfPages.ts:66-101 | `splitPages`：pdf-lib load(ignoreEncryption) → copyPages → 新文档 save→base64；`mergePdfs` 按数组顺序逐份 copyPages 合并；空数组抛错 | Rust 侧用 lopdf/pdf-lib-rs 等价实现（copyPages 保真复制页对象与资源）；`tools/pdf/pages.rs` | M7 | 已实现 |
| TOOL-pdf_editor-021 | 页转图片 | apps/desktop-tauri/src/tools/pdf/pdfPages.ts:122-168 | 逐页 pdfjs getPage → viewport(scale) → canvas → toBlob(PNG/JPEG，JPEG 先铺白底防透明变黑) → bytes；返回 pageNumber/format/width/height；越界页跳过；blob 逐张 `downloadBlob` 文件名 `-p{页号}.{png,jpg}` | `apps/desktop-gpui/src/logic/pdf_render.rs` + `ui/tools/pdf_editor.rs`（hayro 页面位图） | M7 | 降级(DIFF-BEH-01) |
| TOOL-pdf_editor-022 | pdfjs 渲染器加载 | apps/desktop-tauri/src/tools/pdf/pdfRender.ts:24-53 | 惰性 `import('pdfjs-dist')` 拆 chunk；worker 经 Vite `?url`（pdf.worker.min.mjs）；`standardFontDataUrl` + `cMapUrl`（CJK）指向随包静态资产；`isEvalSupported:false`；加载失败（密码/畸形）→ load_failed 面板展示原始错误 | `apps/desktop-gpui/src/logic/pdf_render.rs` + `ui/tools/pdf_editor.rs`（hayro 页面位图） | M7 | 降级(DIFF-BEH-01) |
| TOOL-pdf_editor-023 | 页尺寸索引 | apps/desktop-tauri/src/tools/pdf/pdfRender.ts:76-93,139-161 | 渲染前逐页 getPage 取 viewport 宽高（pdfjs LRU，成本远低于渲染）→ 计算各页占位高并立即写入 slot（首渲染前滚动条准确）；预计算失败回退 A4 比例 1:1.414 | `logic::pdf::PdfDoc::page_sizes` + `ui/tools/pdf_editor.rs::page_layout`（首渲染前按页尺寸索引计算占位高与顶偏移前缀和，缺省回退 A4 比例 1.414） | M7 | 已实现 |
| TOOL-pdf_editor-024 | 可见页虚拟化渲染器 | apps/desktop-tauri/src/tools/pdf/pdfRender.ts:95-274 | `PdfPageRenderer`：页顶偏移前缀和 + 二分定位可见窗口（±1 屏预载），只渲染窗口内页、滚出即释放 canvas（cells 归零）；单帧并发上限 4，超出排队续灌；滚动 rAF 合并；ResizeObserver → 150ms 防抖全量重渲；单页失败 console.warn 留白页；destroy 清理全部 canvas/定时器 | `ui/tools/pdf_editor.rs::ensure_pages_rendered` / `visible_page_range`（可见窗口 ±1 屏定位，仅建立窗口内页 slot 与后台栅格化，滚出即释放位图缓存，代次丢弃过期结果） | M7 | 已实现 |
| TOOL-pdf_editor-025 | 缩放交互 | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:87-102,314-321,594-607 | ZOOM_MIN 0.5 / MAX 3 / STEP 0.25；Ctrl/Cmd+滚轮缩放（普通滚轮不拦截，保留纵向滚动；preventDefault 抑制 WebView 页面缩放）；slot 宽 `calc((100%-4rem)*zoom)`，渲染器按新 slot 宽重算 dpr | `ui/tools/pdf_editor.rs::zoom_by_step` / `adjust_zoom`（同一 50–300% / 25% 契约，`on_scroll` 判修饰键；按 zoom 提高栅格化倍率并用序号丢弃旧任务；放大后预览可滚动） | M7 | 已实现 |
| TOOL-pdf_editor-026 | AcroForm 枚举与写回 | apps/desktop-tauri/src/tools/pdf/pdfForm.ts:29-47,129-159,172-224 | `extractFormFields`：text/checkbox/radio/dropdown/optionlist/button 六类，取 fully qualified name、readOnly、当前值、选项；label 取层级末段、同名冲突回退全名；`applyFormValues` 逐域 try/catch 收集 errors；值含 >U+00FF 字符时置 NeedAppearances 并关闭外观重建（`save({updateFieldAppearances:false})`），交阅读器排版 | Rust 侧 pdf-lib 等价（PDForm API 需自研 AcroForm 读写：`tools/pdf/acro_form.rs`）；errors 逐域上报 | M7 | 已实现 |
| TOOL-pdf_editor-027 | 叠加写回 pdf-lib | apps/desktop-tauri/src/tools/pdf/pdfOverlay.ts:21-53,70-145 | 归一化坐标 × 各页 pt 尺寸（y 翻转 pdfY=pageH−y·pageH−h）；text/note 用内置 Helvetica，`font.encodeText` 探测；不可编码（中文）条目跳过计入 errors；highlight 0.35 透明度矩形、strike 窄条 0.85；`save({updateFieldAppearances:false})`；DEFAULT_OVERLAY_COLORS 四色 | Rust 侧自绘内容流（lopdf 追加 content stream + Helvetica 标准字体）；CJK 文本叠加在 v1 明确降级（与现状同边界，UI 报错可见） | M7 | 已实现 |
| TOOL-pdf_editor-028 | 状态提示与 i18n | apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx:338-340,416-419,439,449,1004,1016-1019 | toast 体系：partial_form_save{errors}/partial_overlay_save{errors}/pages_extract_done{pages}/pages_export_done{count}/pages_export_none/pages_op_failed{message}/saved/merge_*；错误面板 load_failed + 原始 message（max-w-lg break-all） | `apps/desktop-gpui/src/ui/tools/pdf_editor.rs`（工具条 + 页面列表/文本分栏） | M7 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：M7 重资产的核心不是 UI 而是 **PDF 双库能力搬迁**——pdfjs（渲染/表单枚举/CMap 字体）与 pdf-lib（页树/表单写回/叠加绘制）在 Rust 侧都要重新选型：渲染建议 pdfium-render（页尺寸 + 光栅化到 BGRA，再进 GPUI 图像管线），页树操作可用 lopdf，AcroForm 读写与增量叠加绘制的 API 需自研（本组工作量最大、风险最高的两块）；`PdfPageRenderer` 的可见页虚拟化/并发上限/rAF 合帧在 GPUI 里改为 `on_next_frame` + 自研窗口管理（逻辑可 1:1 移植）；表单面板（Switch/Select/Input）与叠加 chip 的绝对定位用 `component::form` + 自绘即可；缩放错位（归一化比例坐标）必须保留，否则写回坐标会随窗口尺寸漂移；CJK 表单外观（NeedAppearances）与 CJK 叠加文本的降级边界需在计划中写明。

#### office_editor · Office 编辑器（docx/xlsx/pptx 简易查看与编辑） · apps/desktop-tauri/src/tools/office/（7 源文件 1322 行，另 3 个共置测试 288 行；分类 editor；backendId 无） · M7

工具职责与主路径：多 Tab Office 工作区——文件关联/拖放/对话框打开 → 按扩展名派生渲染类别 → Word（docx-preview 分页渲染 + contenteditable 改段落 + 重写 document.xml 导出）/ Excel（SheetJS 解析文本矩阵 + 单元格编辑 + 导出新 xlsx）/ PowerPoint（jszip 自研解析文本段落 + 图片，只读翻页）/ 旧二进制格式（doc/xls/ppt）显示转换指引；全部解析库懒加载，字节走 `fs_read_office` base64 通道。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-office_editor-001 | 工具壳与多 Tab 容器 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:614-625 | 根 `flex h-full min-h-0 flex-col overflow-hidden rounded-lg border bg-background shadow-sm`（testid office-editor-root，`data-tool=metadata.id`）；Tab 栏 `h-7` + 横向 ScrollArea（hover 细滚动条）+ 右端固定打开按钮；无 ConfigSection，能力全部在文档视图内 | `apps/desktop-gpui/src/ui/tools/office_editor.rs` + `logic/office.rs`（只读数据视图） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-002 | 文档 Tab 项 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:641-689 | `role=tab` + aria-selected，`min-w-[120px] max-w-52`、`h-7`、border-r；激活 `border-b-[3px] border-b-primary bg-card`；KIND_ICONS 按类别（FileText/FileSpreadsheet/Presentation）；标题 truncate，title 显示 `标题 · 大小`；悬停/聚焦右上 X 关闭（stopPropagation）；Enter/Space 键盘切换 :607-612 | `component::tab::TabBar` + `component::tab::Tab`（icon/标题/close slot）；键盘激活内置 | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-003 | 打开与错误分流 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:572-604,691-701；apps/desktop-tauri/src/tools/office/officeOps.ts:38-51 | `fs_open_office_dialog` 只取元信息 → `fs_read_office` 读字节；ERR_FILE_TOO_LARGE 读 details{size,max} 本地化提示（formatBytes），其余错误 toast open_failed；opening 防重入并禁用按钮 | `ui/tools/office_editor.rs::load_path` 读前 `metadata` 校验 `MAX_OFFICE_BYTES`=100MB，超限走本地化 `err_file_too_large(size,max)`；格式/解析错误走错误面板（toast 降级为错误条） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-004 | 空态 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:542-559,704-708 | 无文档时垂直水平居中：FileText 48px + empty_title/empty_desc + 「打开」按钮（testid office-open-first） | `ui/tools/office_editor.rs::render` 空态 | M7 | 已实现 |
| TOOL-office_editor-005 | 多文档会话 store | apps/desktop-tauri/src/tools/office/officeDocsStore.ts:18-31,62-83,85-130 | Zustand 纯内存（不持久化，视 130 行整份）；`OfficeDoc{id,title,path,base64,size,kind}`；同路径复用并刷新字节（分隔符/大小写不敏感 :69-77）；`closeDoc` 激活跳相邻；`switchDoc` 只校验存在；标题文件名超 40 字符截断；**无 dirty/rev 字段**（与 pdfDocsStore 不一致，关闭 Tab 无确认，导出为另存不覆盖） | 自研 `tools/office/docs_store.rs`（会话内存 + 同路径复用；建议补 dirty/rev） | M7 | 已实现 |
| TOOL-office_editor-006 | 类别派生与视图分发 | apps/desktop-tauri/src/tools/office/officeDocsStore.ts:33-40；apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:713-725 | docx/docm→word（doc→legacy）、xlsx/xlsm→excel（xls→legacy）、pptx/pptm→powerpoint（ppt→legacy）、其他→legacy；OfficeWorkspace 按 kind switch 分发四视图，`key={activeDoc.id}` 强制重挂载 | `ui/tools/office_editor.rs` 按 `OfficeFormat` 分发 | M7 | 已实现 |
| TOOL-office_editor-007 | Word 渲染（docx-preview） | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:67-97；apps/desktop-tauri/src/tools/office/docxRender.ts:14-34 | 惰性 `import('docx-preview')` → `renderAsync(Blob, container, undefined, DOCX_OPTIONS)`；options：className office-docx、inWrapper、breakPages、useBase64URL、ignoreWidth/Height/Fonts=false、experimental=false；返回清理函数清空容器；失败展示 load_failed（原始 message） | `apps/desktop-gpui/src/ui/tools/office_editor.rs` + `logic/office.rs`（只读数据视图） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-008 | Word 页面直接编辑 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:79-88 | 渲染完成后取 `container section` 置 `contentEditable=true`、spellcheck=false；同时记录原始段落文本数组（用于导出对比）；实现上是「保留 docx-preview 注入排版，直接在分页纸上改字」 | 自研 `widgets/docx_page_editor.rs`：GPUI 无 contenteditable，需自建可编辑文本元素 + 段落命中；结构建议保留（渲染层与编辑层分离） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-009 | Word 导出链路 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:100-124,522-535 | 工具栏导出按钮（h-7，rendered/exporting 禁用，testid office-docx-export）→ 逐段对比 DOM 文本与原始文本，仅变更段落传文本、未变传 null → `applyEditedTexts` 重打包 → `fs_save_bytes` 另存为 `${原文件名}.docx`，成功 toast export_saved、失败 toast 原始 message | `ui/tools/office_editor.rs::export_text`（CSV/纯文本） | M7 | 已实现 |
| TOOL-office_editor-010 | docx 段落重写规则 | apps/desktop-tauri/src/tools/office/docxEdit.ts:28-45,55-84,88-107 | jszip 读 `word/document.xml`；正则枚举 `<w:p …>`（排除自闭合 `<w:p/>`，否则段落错位）→ 每段 `<w:r>` 序列收敛为单 run，保留 `<w:pPr>` 与首个 `<w:rPr>` 样式；文本按 OOXML 转义写入 `<w:t xml:space="preserve">`；无可对位段落时原样返回字节；`replaced` 计数供调用方决定提示 | `apps/desktop-gpui/src/logic/office_edit.rs`（段落 pPr/rPr 保留 + 单 run） | M7 | 已实现 |
| TOOL-office_editor-011 | Excel 解析（SheetJS） | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:173-192；apps/desktop-tauri/src/tools/office/xlsxModel.ts:42-70 | `@e965/xlsx` 社区分支（core 491KB min，懒加载）；read 后按 `!ref` 行列遍历，单元格取 `w` 格式化文本、缺失回退 `v`，空白为 ''；`!merges` 转 A1 范围字符串；日期/百分比按单元格格式转文本 | `ui/tools/office_editor.rs::sheet_body`（表格 + 工作表标签；calamine 解析） | M7 | 已实现 |
| TOOL-office_editor-012 | Excel 工作表切换 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:259-283 | 工具栏 `h-10`：横向 ScrollArea 内工作表按钮（`aria-pressed`、激活 bg-accent、hover bg-accent/60）；切换即丢弃当前表编辑态（`setEditRows(null)` :194-198）；右侧导出按钮 | `ui/tools/office_editor.rs::sheet_body`（表格 + 工作表标签；编辑按表保存，切换不丢，属改进） | M7 | 已实现 |
| TOOL-office_editor-013 | Excel 表格渲染 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:302-357 | `overflow-auto` 内 `table` w-max：左上角 10px 行号列 + 列标（columnLabel 0→A/25→Z/26→AA :370-378）全 sticky（z-20/z-10、bg-background-layer）；单元格 input 透明底、`minWidth=calc(min(max(len+2,4),24)ch + 1rem)` 内容自适应、max-w-64 截断；只读态 td max-w-64 truncate | `ui/tools/office_editor.rs::sheet_table`（110px 列宽 + 行号/列标；点击单元格切换为同格单 Input，非编辑态 truncate；截断表只读） | M7 | 已实现 |
| TOOL-office_editor-014 | Excel 单元格编辑与规模限制 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:47-49,192,200-214 | 编辑上限 XLSX_EDIT_MAX_ROWS=2000 / XLSX_EDIT_MAX_COLS=100，超出整表只读（readonly_large 提示）；首格落格才把只读矩阵深克隆为可编辑态；`key=行-列` 坐标身份；列遍历用全表最大列数（防表头短于数据行截列） | `ui/tools/office_editor.rs`（`edit_sheets` 按表惰性克隆 + `begin_cell_edit` 复用单 Input；`sheet.truncated` 整表只读；短行按需补列） | M7 | 已实现 |
| TOOL-office_editor-015 | Excel 导出 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:216-233；apps/desktop-tauri/src/tools/office/xlsxModel.ts:80-86 | 编辑矩阵 `aoa_to_sheet` → 单表 book → `write(xlsx, array)`；`fs_save_bytes` 另存 `${原文件名}.xlsx`（不覆盖原文件）；成功 toast export_saved；工具栏按钮 exporting/tooLarge 禁用（testid office-xlsx-export） | `ui/tools/office_editor.rs::export_xlsx`（`merge_edits` 覆盖编辑矩阵后导出全部工作表，calamine 可回读；CSV 导出同样采用编辑值） | M7 | 已实现 |
| TOOL-office_editor-016 | Excel 底部状态栏 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:359-364 | `h-7 border-t` 文本：`sheet_stats{rows,cols}`；只读大表显示 readonly_large；可编辑显示 edited_hint | `ui/tools/office_editor.rs::sheet_body`（只读表格 + 工作表标签） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-017 | PowerPoint 解析（自研 jszip） | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:387-405；apps/desktop-tauri/src/tools/office/pptxModel.ts:114-184 | 不引 pptx-preview（避免 echarts/lodash 数 MB）；jszip 打开：`ppt/presentation.xml` 取 sldSz（EMU/9525→px，默认 960×540）；`ppt/_rels/presentation.xml.rels` 映射 sldId→slide 顺序，缺失回退 slideN 数字序；每页提取 `<a:p>`→`<a:t>` 段落（空段落保留空行）、按 `<a:blip r:embed>` 顺序取 `ppt/media/*` 转 data URL；缺 presentation/rels/无页均抛错 | `ui/tools/office_editor.rs::slides_body`（文本大纲 + 翻页） | M7 | 已实现 |
| TOOL-office_editor-018 | PowerPoint 视图 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:421-455 | 画布 `max-w-4xl`、`aspectRatio=width/height`、border+card 底；段落居中 text-xs；仅展示本页第一张图片（max-h-60 object-contain）；空页显示 slide_empty；容器 `min-h-0 flex-1` 内可滚 | `ui/tools/office_editor.rs::slides_body`（文本大纲 + 翻页） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-019 | PowerPoint 翻页器 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:457-488 | 底部 上一页/下一页 outline sm h-7 按钮（首/末禁用）+ `slide_indicator{current,total}` + 底部 `pptx_simple_hint` 说明「简易视图」 | `ui/tools/office_editor.rs::slides_body`（文本大纲 + 翻页） | M7 | 已实现 |
| TOOL-office_editor-020 | 旧格式转换指引 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:498-520 | doc/xls/ppt（97-2003 二进制）不解析：类别图标 48px + legacy_title/legacy_desc + 三步有序列表（legacy_step1-3：在 WPS/Office 另存为新格式后再打开） | `ui/tools/office_editor.rs::legacy_body` | M7 | 已实现 |
| TOOL-office_editor-021 | 另存字节公共入口 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:522-535 | 动态 import `@/lib/ipc`，`invokeCommand('fs_save_bytes', {fileName, base64, mime})`，返回 path 非 null 视为成功（取消=null）；Word/Excel 两处导出共用；mime 决定保存对话框过滤器 | 自研 `tools/office/save.rs`（共享 fs_save_bytes 域命令）+ fs 对话框 mime 过滤 | M7 | 已实现 |
| TOOL-office_editor-022 | 加载/失败态 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:126-135,158-160,235-247,407-419 | 三视图统一：加载中 `<p p-6 text-xs>loading`；失败 `load_failed{message}` + 类别图标 48px 居中；Excel 解析失败用固定 `invalid xlsx` 文案；PPT 用 Presentation 图标 | `ui/tools/office_editor.rs::load_path`（大小/格式/解析错误） | M7 | 已实现 |
| TOOL-office_editor-023 | 全局搜索锚点 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:140,253,426,624 | 各视图挂 `data-search-anchor="office_editor:word\|excel\|powerpoint\| 砍掉(CAP-03) | `component::command::Command` 搜索索引 + 自研 `search/anchors.rs`（锚点名与视图绑定） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-024 | 路径工具与标题派生 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:27-28；apps/desktop-tauri/src/tools/office/officeDocsStore.ts:79-83 | `fileNameFromPath`（复用 code-editor-workspace/languageMap）用于导出名；`officeTitleFromPath` 仅取文件名并 40 字符截断；`formatBytes` 显示大小 | `apps/desktop-gpui/src/ui/tools/office_editor.rs` + `logic/office.rs`（只读数据视图） | M7 | 降级(DIFF-BEH-01) |
| TOOL-office_editor-025 | 依赖懒加载策略 | apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:16-18；apps/desktop-tauri/src/tools/office/docxRender.ts:30；apps/desktop-tauri/src/tools/office/xlsxModel.ts:11；apps/desktop-tauri/src/tools/office/pptxModel.ts:14 | 三个重依赖（docx-preview / @e965/xlsx / jszip）全部经动态 import 进 Office 工具独立 chunk，启动零开销；SheetJS core 491KB min 明示为体积取舍 | GPUI 无 JS chunk 概念；对应能力进 Rust 独立 crate feature（`office` feature），按需编译/加载 | M7 | 砍掉(CAP-03) |
| TOOL-office_editor-026 | 系统入口与拖放路由 | apps/desktop-tauri/src/tools/office/officeDocsStore.ts:5-9；apps/desktop-tauri/src/tools/office/OfficeEditor.tsx:561-570 | 「文件关联/命令行/拖放」由 App.tsx 路由层注入 `openOfficeFromSystem({path,base64,size})`；拖入文本编辑器编辑框例外走编辑路径；store 不感知来源 | `ui/tools/office_editor.rs` 的 `on_drop` + `open_document_path` | M7 | 已实现 |
| TOOL-office_editor-027 | 会话内存与未保存语义 | apps/desktop-tauri/src/tools/office/officeDocsStore.ts:1-11,114-125 | 文档字节与编辑态只驻内存（不落 localStorage/配置）；关闭 Tab 直接丢弃无确认；Excel/Word 编辑只能「导出另存」，不写回原文件 | 自研 `tools/office/docs_store.rs`；建议补 dirty 标记与关闭确认（对齐 PdfEditor 三选） | M7 | 已实现 |
| TOOL-office_editor-028 | 共置测试覆盖 | apps/desktop-tauri/src/tools/office/docxEdit.test.ts:1-99；apps/desktop-tauri/src/tools/office/officeDocsStore.test.ts:1-136；apps/desktop-tauri/src/tools/office/xlsxModel.test.ts:1-53 | 纯逻辑模块单测：段落重写（对位/转义/自闭合）、store 同路径复用与关闭跳转、xlsx 解析导出矩阵 | `apps/desktop-gpui/src/logic/office.rs` 测试模块 | M7 | 已实现 |

GPUI 复刻要点：Office 是 M7 里**依赖替换面最大**的工具——docx-preview、SheetJS、jszip 三个前端库全部没有 GPUI/Rust 直系等价：Word 需自研 OOXML 解析 + 分页排版 + 段落编辑（docx-preview 的排版保真度基本不可复刻，建议 v1 降级为「段落文本编辑 + 简化分页」并在计划中明示）；Excel 可用 calamine + `component::table`（sticky 行列头、单元格内联编辑需自研或扩展 table）；PPT 的自研解析（zip + XML + 图片内联）可 1:1 移植到 Rust，视图本身简单（`gpui::img` + 宽高比布局）；导出链路（zip 重打包 / rust_xlsxwriter）是纯 Rust，风险低；真正要评估的是「Office 文件关联/拖放路由」与「100MB 字节 base64 过 IPC」在 GPUI 下应改成 Rust 内存直读，避免 base64 双倍拷贝。


## 附录 A 分册自检与事实偏差汇总

本附录记录计划阶段勘察中发现的「任务描述/旧评估文档」与仓库现状不一致之处。这些偏差不改变迁移目标，但会改变工作量与验收口径；已同步登记到 `00-master-plan.md` §3 基线与差异登记表。

| 编号 | 偏差 | 证据 | 影响 |
| --- | --- | --- | --- |
| BASE-01 | UI 工具为 46 个（不是 47） | `apps/desktop-tauri/src/tools/registry.ts` 46 个 `registerTool`；`apps/desktop-tauri/src/lib/tool-catalog.ts` 48 条目 = 46 工具 + extensions + settings | 里程碑按 46 个工具排批次（GPUI 本版 43） |
| BASE-02 | `<CodeEditor` 引用 63 处 / 69 文件（旧评估 56/34） | `rg -c '<CodeEditor'` 汇总 | M6 编辑器替换面比旧评估大 |
| BASE-03 | popout 实际 5 个自定义尺寸，且对全部非 special 工具开放 | `apps/desktop-tauri/src/lib/popout-window.ts:52`、`apps/desktop-tauri/src/lib/tool-catalog.ts:496/516/566/589/615` | M2/M8 按「任意工具可 popout」实现 |
| BASE-04 | 不存在 `apps/desktop-tauri/src/hooks/useToolShortcut.ts`、`apps/desktop-tauri/src/lib/shortcuts*` | hook 在 `apps/desktop-tauri/src/hooks/useShortcut.ts:133-140`；默认键表在 `apps/desktop-tauri/src/types/config.ts:149-183` | 快捷键台账以实际文件为准 |
| BASE-05 | ToolPanel 无工具自身标题栏；工具名与 popout 按钮在标题栏 | `apps/desktop-tauri/src/components/layout/Titlebar.tsx:73-99` | M1 布局按标题栏承载工具名实现 |
| BASE-06 | App.tsx 无更新器事件订阅；Ctrl+F 搜索已定义未接线 | `apps/desktop-tauri/src/App.tsx:452`；更新检查在 `UpdateSection` 自管 | M2 搜索与 M8 更新器按实际行为实现或登记差异 |
| BASE-07 | `jwt_parser` 目录登记 backendId 但零 IPC（纯前端解析） | `apps/desktop-tauri/src/lib/tool-catalog.ts:220`、`apps/desktop-tauri/src/tools/JwtParser.tsx` | 原样对齐：GPUI 侧也走纯前端等价实现，不新增 IPC |
| BASE-08 | 历史清空无确认（设置项 `confirm_on_clear` 有读无调用）、命令面板清史无确认 | `apps/desktop-tauri/src/components/HistoryPanel.tsx:39` | 原样对齐（不擅自加确认），差异登记 DIFF-SHELL-xx |
| BASE-09 | SettingsPanel 使用原生 `input type=checkbox`；`install_mode_label` 中文硬编码 | `apps/desktop-tauri/src/components/SettingsPanel.tsx` | GPUI 用原生开关是对的；文案在 GPUI 侧走 i18n，登记 DIFF-I18N-01 |
| BASE-10 | `DARK_PALETTES` 在 sonner 与 code-editor 重复定义 | `apps/desktop-tauri/src/components/ui/sonner.tsx`、`apps/desktop-tauri/src/components/ui/code-editor.tsx` | GPUI theme 模块单一来源，登记 DIFF-THEME-01 |
| BASE-11 | 工具英文片段比中文多 5 个键 | `apps/desktop-tauri/src/i18n/locales/tools/*.en.json` 对 zh 的键差 | i18n codegen 以 zh 为准，缺键走 zh 回退（已登记 I18N-014 待 M3 校正） |
| BASE-12 | `IpParser`、`ListComparer` 仍是旧式 `ConfigSection title` + label/hint；ListComparer `SelectTrigger` 缺 `h-7`；ImageConverter 用原生 range/color | `apps/desktop-tauri/src/tools/IpParser.tsx:250`、`apps/desktop-tauri/src/tools/ListComparer.tsx:136`、`apps/desktop-tauri/src/tools/ImageConverter.tsx:404/424` | GPUI 按仓库统一标准（caption 微标签 + h-7）实现，登记 DIFF-UI-01..03 |
| BASE-13 | `gpui` 真实 crate 是 `gpui-pre 0.3.14`（经 gpui-kit 0.11.0 传递） | `gpui-kit-0.11.0/Cargo.toml:275-277` | API 订正均以 gpui-pre 0.3.14 源码为准 |
| BASE-14 | `gpui-component` 已带 `theme::color::oklch()`（OKLab→sRGB） | `gpui-component-0.11.0/src/theme/color.rs:149` | 主题 codegen 生成 `oklch(L,C,H)` 常量，M0 抽样逐像素核对后再定是否自研换算 |
