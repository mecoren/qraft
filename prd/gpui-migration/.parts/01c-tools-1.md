# 01c · 工具逐行台账 · 第 1 组（16 个工具）

> 覆盖 16 个 toolId：json_formatter、json_minifier（复用 TextProcessor.tsx）、base64_codec、regex_tester、hash_calculator、timestamp_converter、color_converter、certificate_decoder、public_key_decoder、gzip_codec、jwt_parser、uuid_generator、html_codec、sql_formatter、xml_formatter、xml_xsd_tester。
> 证据为仓库当前代码真实行号（`grep -n` 核对）；里程碑按规模档：>600 行落 M5（json_formatter / json_minifier / base64_codec / regex_tester），250–600 行落 M4，<250 行落 M3。
> 跨工具前提（后续条目不再重复）：① Monaco `src/components/ui/code-editor.tsx` 在 GPUI 无等价物，统一由自研 `components/code_editor.rs` 承接（M6 交付：Rope、tree-sitter 高亮、行号、查找、只读/可编辑、`actions` 槽、`statusBarRight`、`searchAnchor`、`onMount` 等价句柄）；② `ConfigSection/ConfigRow`→`components/config_card.rs`，`CopyAction`→`components/copy_action.rs`，`SendToMenu`→`components/send_to_menu.rs`，`ResizablePanelGroup`→`component::resizable`；③ `useTool`/`useToolShortcutActions`/`useToolHandoff`→`lib/ipc.rs` 任务句柄与 `lib/shortcuts.rs`/`lib/handoff.rs`；④ 自研文件均位于 `src-tauri/qraft-gpui/src/`，表中省略该前缀。

### json_formatter · JSON 格式化器 · src/tools/JsonFormatter.tsx（2323 行；formatter；backendId 有：json_formatter；popoutSize 无）

工具职责与主路径：JSON 格式化/压缩/键排序/实体类转换/JSONPath-JMESPath 查询，多 Tab 文档工作区；配置只有「缩进」（全局 config 默认 + 文档级覆盖），主区=左输入 Monaco + 右输出（text/tree/jsonpath 三视图）。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-json_formatter-001 | 外壳与多文档工作区 | src/tools/JsonFormatter.tsx:1406-1412 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，`data-testid="json-formatter"`（1407）；卡内先文档 Tab 条（`doc-tabs` 1412）再双栏 | 自研 `views/tools/json_formatter.rs` 根 `v_flex().size_full().overflow_hidden().rounded_lg().border_1()` + `component::tab` 承担文档条 | M5 | 已实现 |
| TOOL-json_formatter-002 | 缩进来源（非 ConfigRow） | src/tools/JsonFormatter.tsx:526-544 | `useConfigStore(s=>s.config?.tool_prefs?.['json_formatter']?.values?.indent)` 取全局默认（526-529），`normalizeJsonIndentStyle` 归一；`resolved = activeDoc?.indentOverride ?? globalIndent`（530），`editorIndent` 投影给编辑器（538-544） | 自研 `store/config.rs`（全局 `tool_prefs`）+ `store/json_formatter.rs` 的 doc 级 override；CodeEditor `indent` 属性 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-003 | 文档 Tab 条 | src/tools/JsonFormatter.tsx:1412-1509 | `doc-tab` 1449、`doc-tab-pin` 1475、`doc-tab-close` 1501；`doc-add` 1589 新建；标题 `autoTitle` 随内容与 pin 状态变化 | `component::tab::Tab`（可关闭/pin 标记）+ 自研 doc store；pin 用 `gpui::IconName` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-004 | Tab 右键菜单 | src/tools/JsonFormatter.tsx:1553-1580 | `doc-tab-context-menu` 1553：`ctx-doc-rename` 1556 / `ctx-doc-toggle-pin` 1562（含 check 1568）/ `ctx-doc-close` 1576；重命名走 `RenameDialog`（2318） | `component::menu::ContextMenu`（右键命中）+ `component::dialog` 承载重命名 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-005 | 关闭文档确认 | src/tools/JsonFormatter.tsx:1519-1545 | 仅内容非空文档关闭时弹 `doc-close-dialog`（cancel 1536 / confirm 1545），文案区分 snapshot 与空文档 | `component::dialog::Dialog` + destructive 确认按钮 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-006 | 剪贴板填充条 | src/tools/JsonFormatter.tsx:1605-1622 | 检测到剪贴板 JSON 时显示 `clipboard-fill-bar`：`clipboard-fill-ok` 1614 整段填入、`clipboard-fill-dismiss` 1622 关闭 | 自研 `views/clipboard_detect_bar.rs` 的工具内变体；读剪贴板走 `component::clipboard` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-007 | 输入编辑器 | src/tools/JsonFormatter.tsx:1632-1660 | CodeEditor：`language=inputLanguage`（自动识别 JSON/XML/YAML/TOML/JSON5/Properties/URL 参数）、`indent/onIndentChange/hasOverride`、`onMount` 注入 Monaco、`h-full rounded-none border-0 border-r`、testid `input`、`searchAnchor="json_formatter:input"`、`contextMenuSections=jsonMenuSections`、`disableJsonValidate`、`showOpenFile` | 自研 `components/code_editor.rs` 可编辑实例 + `components/editor_context_menu.rs`（1310-1360：`ctx-format-json`/`ctx-minify-json`/`ctx-escape`/`ctx-unescape`/`ctx-sort-az`/`ctx-sort-za`/`ctx-to-typescript`） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-008 | 输入动作与错误定位 | src/tools/JsonFormatter.tsx:1666-1726 | `btn-format` 1666（Wand2，loading 时切 formatting 文案）、`btn-repair` 1680（显式修复）、`btn-minify` 1717；`jsonError` 时插入 `error-location` chip（1689）显示 `L{line}:C{col}`+诊断类型，点击跳转并画波浪线；`executeDisabled` 空输入禁用 | `component::button` + `component::spinner`；自研 `components/diagnostics.rs`（行列→偏移+范围高亮，M6 依赖） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-009 | 转义/展开与排序菜单 | src/tools/JsonFormatter.tsx:1722-1799 | `btn-escape` 1722 / `btn-unescape` 1726；`escaped-hint` 1732 自动识别「已转义 JSON」；`btn-expand-nested` 1749；`btn-sort` 1759 下拉：alpha/natural/hex/length/reverse/random × asc/desc，菜单项 `sort-{mode}-{asc\|desc}`（1781） | 自研 `lib/json_transforms.rs`（escape/unescape/expand/sort）+ `component::popover`+`menu` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-010 | 转换菜单与时间戳快捷 | src/tools/JsonFormatter.tsx:1800-1875 | `btn-convert` 1800 两组菜单：实体类 `convert-{id}` 1811、数据格式 `convert-{id}` 1825；`btn-timestamp` 1844 → `ts-to-date` 1857 / `ts-to-timestamp` 1864 | `component::popover` + `menu` 二级分组；转换逻辑自研 `lib/json_convert.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-011 | 历史 popover | src/tools/JsonFormatter.tsx:1878-2107 | `btn-history` 1878 开 `history-popover` 1893；清空二次确认 1939-1984；空态 `history-empty` 2001；列表 `history-list` 2006 / `history-item` 2011、pin 2035、remove 2069+确认 2080；历史项存完整文档快照 | `component::history`（gpui-component 自带历史组件）+ `component::searchable_list`（过滤）；数据落 `history.jsonl` 需沿用已发布结构 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-012 | 修复报告与精度警示 | src/tools/JsonFormatter.tsx:2130-2156 | `repair-report` 2130 展示修复/转义/时间戳结果条；`precision-warning` 2156 大整数精度丢失提示（可关闭） | `component::alert`（info/warning）+ 自研 `lib/json_precision.rs`（保留 int64/大数原文，禁 double 降级） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-013 | 视图切换与查询引擎 | src/tools/JsonFormatter.tsx:288-390、2260-2271 | `OutputViewToggle` 288-345（`view-text` 312 / `view-tree` 323 / `view-jsonpath` 334）；`QueryEngineToggle` 347-390（`engine-jsonpath` 372 / `engine-jmespath` 382）；表达式 `jsonpath-expr` 2260、结果编辑器 `jsonpath-result` 2271 | `component::tab`（三视图）+ `component::select`（引擎）；查询自研 `lib/jsonpath.rs` / `lib/jmespath.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-014 | 树视图与输出编辑器 | src/tools/JsonFormatter.tsx:2213-2279 | 树视图 `output-tree` 2213（`JsonTreeView`，空态与构建中占位）；text 视图 CodeEditor 2279 readOnly，actions=统计徽标（`stats-badge` 432：对象/数组/键/深度 + `bytes_meta` N B · Xms + 顶层键 tooltip）+ OutputViewToggle + `CopyAction(output-copy)` + `SendToMenu(output-send)`（按钮组加 `ml-2`） | `component::tree`（虚拟树，大文档按需展开）+ `components/stats_badge.rs` + `component::tooltip`；CodeEditor readOnly | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_formatter-015 | 前后端分流 | src/tools/JsonFormatter.tsx:753-762、949-963、1056、1134 | 输入 ≤ `FRONTEND_FORMAT_LIMIT` 前端 `parseSmart`+`JSON.stringify`（949-958）；超限 `tool_execute`（params `{indent, use_tabs}`，960-963）；minify 超限走后端（1056）；sort 仅 `alpha` 模式超限走后端 `sort_keys`（1134）；超 `JSON_BACKEND_MAX_INPUT_BYTES` 输出提示（753-762） | 自研 `lib/json_engine.rs`（serde_json + 容错解析 + 大数保留）统一接管，取消前后端双路；大输入切后台任务 | M5 | 砍掉(DIFF-ARCH-05) |
| TOOL-json_formatter-016 | 快捷键与持久化 | src/tools/JsonFormatter.tsx:1005-1017、664-677 | 快捷键：Ctrl+Enter execute（输入非空才注册）、Ctrl+L clearInput、Ctrl+Shift+C copyOutput（1005-1015）；`useToolHandoff` 注入文档（1017）；文档/历史经 `src/tools/jsonFormatterStore.ts` 防抖落盘（keys `tool_prefs.json_formatter_docs_v1`、`tool_prefs.json_formatter_history_v1`，走 `config_get`/`config_set` IPC，非 zustand persist） | 自研 `lib/shortcuts.rs` + `store/json_formatter.rs`（写 `config.json` 沿用已发布 key 与 TTL 语义） | M5 | 砍掉(DIFF-BEH-01) |

GPUI 复刻要点：最难点是多 Tab 文档工作区（活动态/固定/关闭确认/重命名/历史快照）与 Monaco 上下文菜单、错误波浪线；JSON 引擎可整体搬 serde_json（须保留大整数精度与注释/JSON5 容错解析），树视图用 `component::tree`、历史用 `component::history`、文档条用 `component::tab`，自研仅限 code_editor/diagnostics/json_engine。

### json_minifier · 文本处理工具 · src/tools/TextProcessor.tsx（1364 行；text；backendId 无；popoutSize 无）

工具职责与主路径：32 个常用文本转换（转义/URL 编解码/Unicode↔中文/全角→半角/命名风格/行操作）合并成的纯前端工具，复用历史 toolId `json_minifier`；配置区两排常驻按钮 + 可折叠进阶区 + 查找替换 + 提取，主区左输入右输出双 Monaco。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-json_minifier-001 | 外壳与配置区容器 | src/tools/TextProcessor.tsx:1044-1055 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`（1044）；`ConfigSection` 1047：`headerHint=section_hint`、`headerTestId="textproc-config-header"`、`headerAction` 为 `textproc-more-toggle`（1055，ChevronsDown/Up，`aria-pressed={moreOpen}`） | 自研 `views/tools/text_processor.rs` + `components/config_card.rs`（`header_action` 槽 + h-7 紧凑标题行） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-002 | 转换行（两排常驻） | src/tools/TextProcessor.tsx:1073-1112、822-845 | ConfigRow `transform` 1073（caption `row_transform`、captionHint、testId `textproc-row-transform`）+ ButtonGroup `textproc-button-group-row1` 1085：`FIRST_ROW_GROUPS` 822 四组（escape/unescape/stripWhitespace；urlEncode/urlEncodeUri/urlDecode；unicodeToChinese/chineseToUnicode；chineseSymbolToEnglish/fullWidthToAscii）；ConfigRow `adjust` 1096 + `SECOND_ROW_GROUPS` 833 三组 | 自研 `components/button_group.rs`（`flex_wrap`，组间 `gap_x_3().gap_y_2_5()`）；按钮 testid `textproc-btn-{id}` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-003 | 进阶区折叠 | src/tools/TextProcessor.tsx:1118-1137、846-863 | `moreOpen=false` 默认折叠；展开容器 `textproc-more-config` `max-h-[min(320px,50vh)] divide-y overflow-y-auto`；ConfigRow `advanced` 1121 + `THIRD_ROW_GROUPS` 846（camel/pascal/snake/kebab/constant；trim/removeEmpty/removeLineBreaks/toCrlf/toLf；sortLinesDesc/naturalSort/reverseLines/shuffleLines/swapCase） | `component::collapsible` + `component::scroll`（`max_h(320.into())` 防撑高） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-004 | 查找替换行 | src/tools/TextProcessor.tsx:1139-1196 | Input `textproc-find-input`（`h-7 w-44`）+「→」+ Input `textproc-replace-input` + Button `textproc-btn-find-replace`；Switch `textproc-regex-toggle`（regexMode 默认 true）+ Switch `textproc-case-toggle`（caseSensitive 默认 false），两开关均有可读 label | `component::input::Input`×2 + `component::switch`×2；查找替换自研 `lib/text_find.rs`（正则/字面量两路） | M5 | 已实现 |
| TOOL-json_minifier-005 | 提取与批量行 | src/tools/TextProcessor.tsx:1197-1250、src/lib/text-ops.ts:49-72 | Select `textproc-extract-select`（`h-7 w-32`，`EXTRACT_PRESETS`，默认 `'url'`）+ `btn-extract` + `btn-wordfreq` + Input `textproc-keyword-input` + `btn-removeLinesContaining` + Input `textproc-prefix-input`（`h-7 w-24`）+ `btn-addPrefixSuffix` + `btn-numberLines` | `component::select` + `input`；预设常量搬 `lib/text_extract.rs`（URL/邮箱/IP/日期/引号内容正则集） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-006 | 输入编辑器 | src/tools/TextProcessor.tsx:1306-1327 | CodeEditor 可编辑 plaintext：`showPaste/showOpenFile/showClear`、`showCharCount={false}`、`statusBarRight=<EditorStats/>`、testid `input`、`searchAnchor="json_minifier:input"` | 自研 `components/code_editor.rs`（可编辑）+ `components/editor_stats.rs` | M5 | 已实现 |
| TOOL-json_minifier-007 | 输出编辑器与动作 | src/tools/TextProcessor.tsx:1328-1360 | CodeEditor readOnly `border-l`，actions：`textproc-btn-useOutputAsInput`（CornerDownLeft，输出回填为输入）+ `CopyAction(output-copy)` + `SendToMenu(output-send-to)` | `components/copy_action.rs` + `components/send_to_menu.rs` + `component::button` | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-008 | 统计条 | src/tools/TextProcessor.tsx:490-545 | `EditorStats` 七项：chars / chars-no-spaces / words / lines / bytes / sentences / paragraphs（`textproc-editor-stats` + 各项 testid），点击复制统计（`textproc-stats-copy`） | 自研 `components/editor_stats.rs`；注意 JS UTF-16 `length` 与 Rust `chars()/len_utf8()` 语义差异，需按前端口径逐项对齐 | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-009 | 状态与默认值 | src/tools/TextProcessor.tsx:892-911 | state：input/output 空、moreOpen false、findText/replaceText 空、regexMode true、caseSensitive false、extractId `'url'`、keyword/prefix 空；组件签名 `TextProcessor({ toolId })` | 自研 `views/tools/text_processor.rs` 的 `ToolState` 默认值一一对应 | M5 | 已实现 |
| TOOL-json_minifier-010 | 转换执行模型 | src/tools/TextProcessor.tsx:605-793、1012-1040 | 32 个纯函数转换器注册在 `TRANSFORMS`（id→fn，605-793），按组渲染 `textproc-group-{ids}`（1012）、`textproc-btn-{id}`（1029，Button variant outline/size sm、图标 `size-3.5`）；点击同步写输出、输入不动 | 自研 `lib/text_transforms.rs`：`Vec<(id, fn(&str)->String)>` 同 id 注册表，保证 toolId 持久化/收藏引用不变 | M5 | 已实现 |
| TOOL-json_minifier-011 | 查找替换与提取实现 | src/lib/text-ops.ts:18-72、82-115 | `applyFindReplace`（18，正则/转义/大小写开关）、`extractPattern`（82，预设正则）、`wordFrequency`（115，词频排序）等均为前端纯函数 | 自研 `lib/text_ops.rs`（同签名迁移，正则引擎用 `regex` crate，注意与 JS 正则语义差异） | M5 | 降级(DIFF-BEH-01) |
| TOOL-json_minifier-012 | handoff 接收 | src/tools/TextProcessor.tsx:901 | `useToolHandoff(toolId, incoming => setInput(incoming))`，其它工具「发送到文本处理」直接预填输入 | 自研 `lib/handoff.rs` 注册表按 toolId 分发 | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-json_minifier-013 | 无后端与无持久化 | src/tools/TextProcessor.tsx:892-1364（全文件） | `invokeCommand` 0 次、`useTool` 0 次、localStorage 0 次；全部同步内存计算 | 同构：纯 Rust 内存计算，无 IPC、无后台任务 | M5 | 已实现 |
| TOOL-json_minifier-014 | 空态与回填语义 | src/tools/TextProcessor.tsx:1012-1040、1306-1360 | 空输入时输出编辑器保留空态；`useOutputAsInput` 一键反向；转换按钮对空输入不执行 | CodeEditor 空态 placeholder + 自研按钮 enabled 状态 | M5 | 已实现 |

GPUI 复刻要点：最难点是 32 个转换函数逐字节语义对齐（UTF-16 码元 vs Rust char、全角/半角映射表、URL 编码保留字符集）+ 折叠进阶区的 max-h 约束；无后端、无持久化，主体是纯函数搬迁与 ButtonGroup 布局，不需 IPC 与任务调度。

### base64_codec · Base64 转换器 · src/tools/Base64Codec.tsx（931 行；encoder；backendId 有：base64_codec；popoutSize 无）

工具职责与主路径：统一 Base64 转换器——编码 10 模式（text/url/css/html/hex + file/image/audio/video/pdf）、解码 9 模式（text/ascii/hex/basic_auth + 文件类）；文本类经 Rust `base64_codec`，文件类前端 FileReader/Blob，配置区=方向分段 + 模式下拉 + 按模式动态开关。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-base64_codec-001 | 外壳卡片 | src/tools/Base64Codec.tsx:695-696 | `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `base64-codec`；ConfigSection 698 与双栏均收进同一卡片 | 自研 `views/tools/base64_codec.rs` + `components/config_card.rs` | M5 | 已实现 |
| TOOL-base64_codec-002 | 方向分段控件 | src/tools/Base64Codec.tsx:702-729 | ConfigRow `direction`：Tabs 707 → `TabsList h-7 w-fit`；`dir-encode` 711（ArrowUpFromLine）/`dir-decode` 719（ArrowDownToLine），`TabsTrigger gap-1 px-2 py-0.5 text-xs` | `component::tab`（`TabBar` 分段，`h_7()` 显式覆盖） | M5 | 已实现 |
| TOOL-base64_codec-003 | 模式行与动态开关 | src/tools/base64-utils.ts:234-248 | ConfigRow `mode`（captionHint=`mode.hintKey`）：`supportsUrlSafe` → url_safe 开关（默认 false）；`supportsHexCase` → hex_case 开关（默认 lower）；`supportsDataUrl` → Data URL 开关（默认 true）；decode+text → strict 开关（默认 false）；每组 Label+Switch+h-4 w-px 分隔；末尾 Select `b64-mode`（`h-7 w-36`） | `component::switch` + `component::separator` + `component::select`；条件渲染用 GPUI `when`/`visible` | M5 | 已实现 |
| TOOL-base64_codec-004 | 状态与竞态 | src/tools/Base64Codec.tsx:372-391 | direction 默认 `'decode'`、modeId `'text'`；text/output/meta/loading/binary/binaryError/decodeError/warnings；`requestSeqRef` 丢弃过期响应（方向/模式切换立即使旧请求失效） | 自研 `views/tools/base64_codec.rs::ToolState` + `TaskHandle` 取消/版本号 | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-005 | 文本类执行 | src/tools/Base64Codec.tsx:438-470 | `params {action: direction, mode: mode.rustMode, url_safe, strict}`，decode+hex 附加 `hex_case`；`invokeCommand('tool_execute')` 454；`result.text`→输出、`meta`→统计、`alerts`→warnings | 自研 `lib/ipc.rs::execute`；参数结构原样传给 `qraft-core` 的 `base64_codec` | M5 | 已实现 |
| TOOL-base64_codec-006 | 二进制解码执行 | src/tools/Base64Codec.tsx:540-580 | `params {action:'decode', mode:'binary', url_safe, strict}`，期望 `extra {base64, mime, bytes}`；缺失 `base64/mime` 时置 `binary_invalid_response` | 同上；MIME 嗅探在 Rust 侧，前端只做 Blob 预览 | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-007 | 自动执行与防抖 | src/tools/Base64Codec.tsx:604-640 | 文本类输入/开关变化 400ms 防抖自动执行；空输入清空输出/错误/warnings（定时器内 setState 避免级联渲染） | 自研 `lib/debounce.rs`（`cx.spawn` + `Timer`，400ms 同值） | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-008 | 文件编码拖放区 | src/tools/Base64Codec.tsx:170-260 | `FileDropzone`：`b64-open` 195 选文件、隐藏 `b64-file` 209、`b64-dropzone` 220（dragOver 高亮 + 双向居中空态）、`b64-file-info` 233（名称/大小）、`readFileAsDataUrl`/`stripDataUrlPrefix`；accept 按模式（image/audio/video/pdf） | 自研 `components/file_dropzone.rs`（`on_drop`/`on_drag_over` 命中区）+ `lib/file_intake.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-009 | 二进制预览 | src/tools/Base64Codec.tsx:320-360 | `BinaryPreview`：objectUrl 创建/回收（321-333）；`b64-preview` 音频如 `audio controls` 265 / 图片 272 / 视频 282 / PDF iframe 290；`b64-save` 345 保存、`b64-error` 356 错误 | 自研 `components/binary_preview.rs`（图片走 `gpui::img`，音频/视频/PDF 降级为「保存到磁盘并用系统程序打开」） | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-base64_codec-010 | 另存为 | src/tools/Base64Codec.tsx:669-684 | `invokeCommand('fs_save_bytes', {…})` 弹保存对话框，成功 toast `saved_to_path`，失败 `save_failed` | `component::native_menu`? 否——走自研 `lib/file_save.rs::save_bytes`（调用系统对话框） | M5 | 已实现 |
| TOOL-base64_codec-011 | 输入面板 | src/tools/Base64Codec.tsx:815-876 | 文本类或文件解码→CodeEditor（title `input_title`/`input_title_base64`，`border-0 border-r`，testid `input`，`onMount` 存 Monaco 供 setModelMarkers）；actions：`btn-execute` 839（Play，loading 切 executing）+ `error-location` 853（L/C chip）；文件编码→`FileDropzone` | 自研 `components/code_editor.rs` + `components/diagnostics.rs`（错误定位） | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-012 | 输出面板 | src/tools/Base64Codec.tsx:881-927 | 文本类或文件编码→CodeEditor readOnly（`border-l`，testid `output`），actions：warnings（`output-warning` 901，⚠+amber，`max-w-40 truncate`）+ `meta` `bytes_unit`（input/output/ms）+ `CopyAction(output-copy)` + `SendToMenu(output-send)`；文件解码→BinaryPreview | `components/copy_action.rs`/`send_to_menu.rs` + `component::tag`（warning）+ CodeEditor | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-013 | 错误定位链路 | src/tools/Base64Codec.tsx:72-78、494-540 | `extractErrorOffset` 从错误串取 `[offset=N]`；`offsetToLineColumn` 换算 L/C；`setModelMarkers` 画波浪线并跳转；错误同时写入输出框 | 自研 `lib/base64_diagnostics.rs`（Rust 侧直接返回 offset，前端无需正则解析）+ `components/diagnostics.rs` | M5 | 降级(DIFF-BEH-01) |
| TOOL-base64_codec-014 | 快捷键与 handoff | src/tools/Base64Codec.tsx:585-599 | `useToolShortcutActions`：文本类 execute / 文件解码 execute / 文件编码不注册（需文件选择交互）；clearInput 复位、copyOutput；`useToolHandoff` 预填输入 | `lib/shortcuts.rs` + `lib/handoff.rs` | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-base64_codec-015 | 模式目录 | src/tools/base64-utils.ts:53-175、224-250 | `ENCODE_MODES` 53（10 个，含 accept 与 icon）、`DECODE_MODES` 144（9 个）、`getModes` 224、`getMode` 229、`supportsUrlSafe/HexCase/DataUrl` 234-250；`rustMode` ∈ text/hex/ascii/basic_auth/binary | 自研 `lib/base64_modes.rs` 常量表（id/labelKey/kind/rustMode/accept），开关可见性规则同函数式判断 | M5 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是文件类模式的浏览器能力替代——`FileReader`/`Blob`/objectURL 预览在 GPUI 需改为读文件字节 + 保存到磁盘（音频/视频/PDF 无内嵌预览等价物，只能降级为外部程序打开，需在 STYLE/迁移说明标注）；文本类可直接复用 Rust 引擎；错误定位要把后端 `[offset=N]` 正则解析改为结构化 offset 直传。

### regex_tester · 正则表达式测试工具 · src/tools/RegexTester.tsx（1290 行；tester；backendId 有：regex_tester；popoutSize 无）

工具职责与主路径：regex101 风格实时正则工作区——顶条 `/pattern/flags` 编译、四模式页签（Match/Substitution/Unit Tests/Tools）、右侧解释树与快速参考；Rust 引擎一次 `regex_live` 回传匹配/解释/替换全量数据；工作区经 localStorage 记忆。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-regex_tester-001 | 外壳与三栏骨架 | src/tools/RegexTester.tsx:262-263、383 | 根卡片 `flex h-full min-h-0 flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `regex-tester`（263）；`ResizablePanelGroup` 383：输入 40% / 模式工作区 36% / 右侧解释 24%（minSize 16） | 自研 `views/tools/regex_tester.rs` + `component::resizable` 三栏 | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-002 | 正则输入条与 flags | src/tools/RegexTester.tsx:270-320、121 | `/pattern/flags` 形态：pattern input `data-testid="pattern"` 278（spellCheck=false、placeholder）；`flags-bar` 284 去重展示；flags 快捷键组 `flags-group` 309，`FLAG_CHARS = ['g','i','m','s','x','U','u','y','R']`（121），按钮 `flag-{f}` 317（`data-active`、active=bg-primary/15） | `component::input::Input`（等宽）+ 自研 `components/flag_bar.rs`（9 个 toggle chip，语义同 `component::switch` 但多选） | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-003 | 状态徽章与截断 | src/tools/RegexTester.tsx:336-356 | `status-badge` 336：computing / `N matches · Xms`，空结果留白；`truncated-badge` 347（`matchesTruncated\|\|truncatedText`，warning 底色，title 提示） | `component::tag` + `component::tooltip`；数字用等宽 | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-004 | 编译错误内联条 | src/tools/RegexTester.tsx:357-380 | `compile-error` 360（role=alert，AlertTriangle+title+message+`@column`），点击 focus pattern 并 `setSelectionRange(column, column+1)` 选中出错字符 | 自研 `components/compile_error_bar.rs`：点击把光标移到 offset 并选中 1 字符（CodeEditor 光标 API） | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-005 | 实时计算调度 | src/tools/RegexTester.tsx:140-190、161 | 输入防抖 200ms + `useDeferredValue`；`invokeCommand('regex_live')` 161 一次取全量（匹配/解释/替换/分组），无多次 IPC | 自研 `lib/ipc.rs` + `lib/debounce.rs`（200ms）；`cx.spawn` 低优先级任务 + 版本号丢过期结果 | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-006 | 左栏测试文本与高亮 | src/tools/RegexTester.tsx:655-710 | `TestTextEditor`：CodeEditor `data-testid="input"`、plaintext、`showStatusBar={false}`、`statusBarRight=text-stats` 669（匹配数或「编译错误」）、`border-r`；Monaco decorations 605-640（整匹高亮 + `hoverRange` 叠加、`charRangeToMonaco` 714）；截断提示 `text-truncated-notice` 682 | 自研 `components/code_editor.rs` + `components/decorations.rs`（后台区间→range 集合渲染）；hover 高亮需 GPUI `on_hover` 事件 | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-007 | 空态引导 | src/tools/RegexTester.tsx:698-710 | 输入为空时底部提示 `empty_state` + 可点击「Unit Tests」切页签（regex101 同款引导） | 自研 `components/empty_hint.rs` + `component::link`（可点击切页签） | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-008 | 模式页签条 | src/tools/RegexTester.tsx:405-424、253-258 | 中栏标题栏 `h-[26px]`（与左右编辑器对齐）；`MODE_TABS` 253：match(Regex)/substitution(Replace)/tests(FlaskConical)/tools(Code2)，testid `mode-{id}`、`data-active`、`border-b-2` 活动条 | `component::tab::Tab`（26px 自定义高度）；图标 `size-3.5` | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-009 | 匹配页 | src/tools/RegexTester.tsx:436-491、447 | `pane-match` 436：`MatchInfoPanel` 列表（命中区间/捕获组/索引），hover 行回传 `hoverRange` 叠加高亮；`match-list-truncated` 447 截断提示 | `component::list`/`searchable_list` + hover 联动；数据来自 `regex_live` | M5 | 降级(DIFF-BEH-01) |
| TOOL-regex_tester-010 | 替换页 | src/tools/RegexTester.tsx:751-800 | `pane-substitution` 751：替换模板 Input `substitution-input`（h-7 text-xs）+ 结果 `pre.substitution-output`（`whitespace-pre-wrap`）+ `copy-substitution` 771 | `component::input::Input` + `component::code_editor` readOnly 结果（或 `text` 组件多行） | M5 | 已实现 |
| TOOL-regex_tester-011 | 单元测试页 | src/tools/RegexTester.tsx:847-1060、831 | `pane-tests` 847：`add-test-case` 857、`run-tests` 867（`invokeCommand('regex_tests')` 831）、`tests-summary` 879、`clear-tests` 887+确认（901/916/929）、用例行 `test-case-{i}`/`test-result-{i}`/`case-text-{i}`/`case-expect-{i}`/`remove-case-{i}`+确认 | `component::list`（虚拟化）+ `component::dialog`（清空/删除确认）+ 自研用例模型（cases 持久化到 localStorage） | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-regex_tester-012 | 工具页：调试器 | src/tools/RegexTester.tsx:1140-1235、1112 | `pane-tools` 1140 子页签 `subtool-debugger` 1145 / `subtool-codegen` 1160；`run-debugger` 1183 → `invokeCommand('regex_debug')` 1112；步骤列表 `debug-steps` 1196（ol）、空态 `debug-empty` 1226（无步骤/不可用提示） | `component::list` + `component::button`；步骤回放可做逐条时间轴（自研 `lib/regex_debug.rs`） | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-regex_tester-013 | 工具页：代码生成 | src/tools/RegexTester.tsx:1080-1090、1241-1285、1127 | `CODEGEN_LANGS` 1080：rust/javascript/python/java/csharp/go；`codegen-lang-{id}` 1241 选择、`generate-code` 1259 → `invokeCommand('regex_codegen')` 1127、`codegen-output` 1267、`copy-codegen` 1277 | `component::select` 或 `component::tab`（6 语言）+ CodeEditor readOnly；生成在 Rust 侧 | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-regex_tester-014 | 右侧解释树与参考/模板 | src/tools/RegexTester.tsx:496-558、220、206 | 右栏 `explain-panel` 501：ExplainPanel（ScrollArea `flex-[1.2]`，`onHoverSpan` 联动高亮）+ 底部双页签 `right-tab-reference` 523 / `right-tab-templates` 539 → `QuickReferencePanel onInsert=insertToPattern`（220）/ `TemplatesPanel onApply=applyTemplate`（206） | `component::tree`（解释树）+ `component::tab`（双页签）+ `component::searchable_list`（快速参考可搜索，点击插入光标处） | M5 | 砍掉(DIFF-BEH-01) |
| TOOL-regex_tester-015 | 会话持久化 | src/tools/RegexTester.tsx:73-115 | `STORAGE_KEY='qraft.regex_lab.session.v1'` 73；`loadSession` 95 / 保存 111（防抖写 localStorage）；内容 pattern/flags/testText/substitution/cases | 自研 `store/regex_lab.rs`（写 `config.json` 或独立 session 键，沿用已发布 key 避免用户数据丢失） | M5 | 砍掉(DIFF-BEH-01) |

GPUI 复刻要点：最难点是 Monaco decorations/字符偏移换算（UTF-16 索引 vs Rust 字节偏移）与右栏解释树 hover 联动高亮；四页签 + 两个子页签的状态机、调试步骤回放建议用 `component::tab`+`list` 组合；Rust 正则引擎已在 `regex_lab/`，可直接复用，只需把「一次 regex_live 全量返回」的契约保住以避免逐键 IPC。

### hash_calculator · 哈希 / 校验和生成器 · src/tools/HashCalculator.tsx（566 行；generator；backendId 有：hash_calculator；popoutSize 无）

工具职责与主路径：MD5/SHA-1/SHA-256/SHA-512/BLAKE3 五算法 × 文本/文件两模式；文件哈希走流式任务（64KB 块），进度经 `tool_progress` 事件、取消经 `tool_cancel`；配置区=算法下拉 + 文本/文件分段。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-hash_calculator-001 | 外壳卡片 | src/tools/HashCalculator.tsx:309-310 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `hash-calculator`；ConfigSection+双栏同卡 | 自研 `views/tools/hash_calculator.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-hash_calculator-002 | 算法行 | src/tools/HashCalculator.tsx:316-336、43-81 | ConfigRow `algorithm`：Select `h-7 w-24`（选项 MD5/SHA-1/SHA-256/SHA-512/BLAKE3，`ALGORITHM_OPTIONS` 75-81），默认 `sha256`（86）；无 captionHint 选项说明 | `component::select::Select`；枚举落 `qraft-core` 共享常量 | M4 | 已实现 |
| TOOL-hash_calculator-003 | 模式分段 | src/tools/HashCalculator.tsx:337-366 | ConfigRow `label_mode`：Tabs `hash-mode-tabs` 345 → `hash-mode-text` 352 / `hash-mode-file` 359，切换即清空输出与文件态（`clearFileState` 100） | `component::tab` 分段（`h-7 w-fit`） | M4 | 降级(DIFF-BEH-01) |
| TOOL-hash_calculator-004 | 状态与默认值 | src/tools/HashCalculator.tsx:83-95 | state：text/algorithm(`sha256`)/mode(`text`)/output/error/loading/filePath/fileSize/fileState(`FILE_INITIAL`)/dragOver | 自研 `views/tools/hash_calculator.rs::ToolState` | M4 | 降级(DIFF-BEH-01) |
| TOOL-hash_calculator-005 | 文本执行 | src/tools/HashCalculator.tsx:111-129 | `invokeCommand('tool_execute')` params `{algorithm}`，input `{text, params}`；成功 `setOutput(result)`、失败 `setError(formatError)`；无自动执行，按「计算」显式触发 | `lib/ipc.rs::execute`；按钮显式触发（无防抖） | M4 | 已实现 |
| TOOL-hash_calculator-006 | 文件流式启动 | src/tools/HashCalculator.tsx:134-165、222-236 | `safeInvoke('tool_execute_stream', {toolId, filePath, text:undefined, params:{algorithm}})` 返回 taskId；`fs_pick_file_path` 222 选文件（只返回 path/size，不读内容）；换算法时文件已加载则自动重算（228-236） | 自研 `lib/task.rs::execute_stream` + `lib/file_intake.rs`；授权走 `fs_authorize_dropped_paths` 契约 | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-hash_calculator-007 | 进度/完成/失败事件 | src/tools/HashCalculator.tsx:166-220 | `listen('tool_progress')` 收 `{taskId,percent,processed,total}` 按 taskId 过滤；`tool_completed` 收 `{taskId,output}`；`tool_failed` 收 `{taskId,error{message,code}}`；卸载时 unlisten + `safeInvoke('tool_cancel')`（103-110） | 自研 `lib/task.rs` 的事件订阅（GPUI 用 `cx.subscribe`/通道），任务句柄 Drop 即取消 | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-hash_calculator-008 | 取消 | src/tools/HashCalculator.tsx:212-219 | `cancelFileHash` → `invokeCommand('tool_cancel',{taskId})`，已完成任务的取消报错静默吞掉 | 自研 `lib/task.rs::cancel`；已完成句柄调用为 no-op | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-hash_calculator-009 | 文件拖放区 | src/tools/HashCalculator.tsx:395-480、255 | `hash-file-panel` 395：26px 工具栏 + `hash-open` 405（FileDown，选择文件）+ `hash-dropzone` 417；已选文件显示 `hash-file-info` 436（path+`formatBytes`）、进度 `hash-progress` 454 + `Progress h-1.5` + `hash-cancel` 460（Square）；窗口级 drop 读取授权路径（255） | 自研 `components/file_dropzone.rs` + `component::progress` + `component::button` | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-hash_calculator-010 | 输出区与内联错误 | src/tools/HashCalculator.tsx:485-562 | 文本错误→自绘标题栏+`role=alert` 面板；文件失败→`hash-file-error` 511；否则 CodeEditor `output` 517 readOnly `border-l` + `searchAnchor`，actions：文本 `bytes_unit`+`CopyAction(copy-hash)`+`SendToMenu(output-send)`，文件完成 `bytes_unit`+`copy-hash` | `components/copy_action.rs`/`send_to_menu.rs` + CodeEditor；错误面板复用 `components/pane_error.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-hash_calculator-011 | 快捷键与 handoff | src/tools/HashCalculator.tsx:281-305 | `useToolShortcutActions`：execute 计算、clearInput 清空；`useToolHandoff` 301 接收文本（并切回 text 模式） | `lib/shortcuts.rs` + `lib/handoff.rs` | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-hash_calculator-012 | 错误处理约定 | src/tools/HashCalculator.tsx:83-100、111-129 | 执行失败信息写结果区（不弹 toast）；文件任务失败写 `fileState.error` 并展示 `hash-file-error`；换模式/换算法清理旧态 | 自研 `lib/task.rs` 错误枚举 → 面板错误态；与 Rust `ToolError` 映射 | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：难点是流式任务的三事件（progress/completed/failed）契约与取消语义——GPUI 侧要用任务句柄 + 事件通道替代 `listen`，并保证卸载即取消；大文件哈希在 Rust 侧已实现（64KB 分块），迁移时把命令薄层换成直接调 `qraft-core`；`Progress` 与拖放区即插即用。

### timestamp_converter · 日期转换器 · src/tools/TimestampConverter.tsx（408 行；converter；backendId 有：timestamp_converter；popoutSize 无）

工具职责与主路径：Unix 秒/毫秒/微秒/纳秒、浮点、负数、"now"、ISO 8601 与常见日期串自动识别 → 九项格式结果（逐项复制）；输入/时区变化 300ms 防抖自动转换；配置区=当前时间横幅 + 输入 + 时区。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-timestamp_converter-001 | 外壳卡片 | src/tools/TimestampConverter.tsx:265-266 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `timestamp-converter`；ConfigSection 268 + 结果区同卡 | 自研 `views/tools/timestamp_converter.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-timestamp_converter-002 | 当前时间横幅 | src/tools/TimestampConverter.tsx:147-192 | `NowBanner`：`setInterval` 每秒刷新（149-153），右对齐显示 unix 秒 + 毫秒（等宽、单位列 `w-5` 固定宽度防数字顶歪）+ 本地化日期串（`Intl.DateTimeFormat` medium/medium）+ `ts-now-copy` 187 复制毫秒；作为 ConfigRow `caption_now`（161）呈现 | `component::label` + 自研 `lib/clock.rs`（`cx.spawn` 1s 定时器）；`component::clipboard` 复制 | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-003 | 输入行 | src/tools/TimestampConverter.tsx:273-295 | ConfigRow `input`：Input `data-testid="input"`（h-7）+ Button `ts-now-btn` 291「现在」一键填入当前毫秒 | `component::input::Input` + `component::button`；按钮写入 `${now_ms}` | M4 | 已实现 |
| TOOL-timestamp_converter-004 | 时区行 | src/tools/TimestampConverter.tsx:296-321、60-97 | ConfigRow `timezone`：Select（h-7）`COMMON_TIMEZONES` 60-82（首项 `local` 运行时解析 IANA 名并显示 `本地 (Asia/Shanghai)` 形式），默认 `'local'`（199）；`ts-converting` 317 转换中提示；`resolveTimezone` 89 把 local 换成真实 IANA | `component::select` + 自研 `lib/timezone.rs`（`chrono-tz` 时区名表） | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-005 | 自动转换与竞态 | src/tools/TimestampConverter.tsx:208-245 | `useEffect` 输入/时区变化 300ms 防抖，空输入不发请求；`requestSeq` 仅采纳最后一次响应；`handleConvert` params `{timezone}` 经 `tool_execute` | `lib/debounce.rs`（300ms）+ `lib/ipc.rs` 版本号；参数结构不变 | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-006 | 结果区外壳 | src/tools/TimestampConverter.tsx:325-345 | 错误 `role=alert` 面板（`visibleError` 仅输入非空时显示）；结果面板 `data-testid="output"` + `data-search-anchor="timestamp_converter:result"`，自绘 26px 标题栏（标题 `min-w-0 flex-1 truncate` + `bytes_unit` meta） | 自研 `components/result_panel.rs`（与 CodeEditor 同构的三层结构） | M4 | 已实现 |
| TOOL-timestamp_converter-007 | 九项结果行 | src/tools/TimestampConverter.tsx:345-395、103-145 | `dl.grid grid-cols-[180px_1fr_auto]` 九行：unix_seconds / unix_millis / ISO 8601 / local（带时区）/ UTC 偏移 / 星期 / 一年中第几天 / ISO 周 / 相对时间；`ResultRow` 值 + 独立复制按钮（`mono` 默认 true，星期/相对时间 false） | 自研 `components/result_rows.rs` + `component::description_list` 可选；`component::clipboard` | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-008 | 本地化派生 | src/tools/TimestampConverter.tsx:98-128、247-260 | 相对时间 `Intl.RelativeTimeFormat` 选最大单位（年/月/周/日/时/分/秒，98-116）；星期按所选时区 `Intl.DateTimeFormat`（247-255）；缺失字段（旧后端）显示 '-' 不崩溃 | 自研 `lib/time_format.rs`（`chrono` + 自研相对时间单位选择）；本地化走 `lib/i18n.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-timestamp_converter-009 | 空态 | src/tools/TimestampConverter.tsx:395-399 | 无结果时 `h-24` 容器居中显示 `empty_state`（固定高度，不撑满） | 自研 `components/empty_panel.rs`（h-24 居中） | M4 | 已实现 |
| TOOL-timestamp_converter-010 | handoff | src/tools/TimestampConverter.tsx:209 | `useToolHandoff(toolId, setText)`：其它工具发送时间戳/日期文本时预填并自动转换 | `lib/handoff.rs` | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-timestamp_converter-011 | 后端契约 | src/tools/TimestampConverter.tsx:35-56、217-226 | 参数仅 `{timezone}`；返回 `extra` 字段 unix_seconds/unix_millis/iso8601/local/relative/relative_seconds?/weekday_index?/day_of_year?/iso_week?/utc_offset?（带 `?` 为兼容旧后端，前端按缺省渲染） | `qraft-core` 同结构序列化；GPUI 侧直接读结构体，无需兼容分支 | M4 | 砍掉(DIFF-ARCH-05) |

GPUI 复刻要点：难点是时间解析的多单位嗅探（秒/毫秒/微秒/纳秒、浮点、负数、"now"、ISO/日期串）与本地化（`Intl.RelativeTimeFormat`/`DateTimeFormat` 无直接等价物，需 `chrono`+自研单位选择+i18n 文案）；相对时间/星期的 `?` 兼容字段在 Rust 端可收敛为强类型。

### color_converter · 颜色转换器 · src/tools/ColorConverter.tsx（343 行；converter；backendId 有：color_converter；popoutSize 无）

工具职责与主路径：颜色值六格式互转（HEX/RGB(A)/HSL(A)/HSV/CMYK/CSS 名，默认「自动」嗅探），268 个 CSS 命名色与最近色名由 Rust 侧完成；输入变化 300ms 防抖自动转换；结果区=左色样/明暗梯度/六行取值 + 右完整输出编辑器。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-color_converter-001 | 外壳卡片 | src/tools/ColorConverter.tsx:168-169 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `color-converter`；ConfigSection 171 + 结果区同卡 | 自研 `views/tools/color_converter.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-color_converter-002 | 颜色值行 | src/tools/ColorConverter.tsx:175-203 | ConfigRow `color_value`（captionHint）：Input `data-testid="input"`（`h-7 w-72`）+ 原生取色器 `<input type="color" data-testid="color-picker">`（`sr-only`，Pipette 图标 label 包裹，选中写 HEX 回输入） | `component::color_picker`（gpui-component 自带取色器，比原生 input 更贴合）+ `component::input` | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-003 | 输入格式行 | src/tools/ColorConverter.tsx:204-229、51-59 | ConfigRow `caption_format`：Select（`h-7 w-40`）`FORMAT_OPTIONS` 51-59：auto/hex/rgb/hsl/hsv/cmyk/name（name 项文案走 i18n），默认 `'auto'`（101）；`color-converting` 225 转换中提示 | `component::select`；枚举搬 `lib/color_format.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-004 | 自动转换与竞态 | src/tools/ColorConverter.tsx:104-140 | 输入/格式变化 300ms 防抖（135）；`requestSeq` 丢弃过期响应；`handleConvert` params `{from_format}` 经 `tool_execute`（114） | `lib/debounce.rs` + `lib/ipc.rs`；参数结构不变 | M4 | 已实现 |
| TOOL-color_converter-005 | 结果区双栏 | src/tools/ColorConverter.tsx:245-307 | `ResizablePanelGroup` + 两栏各 `defaultSize="50" minSize="25"`；左栏 `border-r border-border pr-3`，右栏 CodeEditor `border-0`（无左/右边框，因 group 自身带背景）；`data-testid="output"` 挂在 group | `component::resizable` + 自研 `components/code_editor.rs` | M4 | 已实现 |
| TOOL-color_converter-006 | 色样与棋盘格 | src/tools/ColorConverter.tsx:251-270、90-94 | 左栏第一块：标题 `preview`；色样 `h-16 rounded-md border`，背景 `CHECKERBOARD`（`repeating-conic-gradient` 16px）+ `backgroundColor=extra.hex`，aria-label 有/无色值两态 | 自研 `components/color_swatch.rs`：alpha 棋盘格需自绘（`paint` 画 2×2 方块），`aria` 换 `cx` 描述 | M4 | 降级(DIFF-UI-06) |
| TOOL-color_converter-007 | 明暗梯度 | src/tools/ColorConverter.tsx:271-282、74-85 | `color-shades`：5 阶变暗 + 原色 + 5 阶变亮（`shadeScale`，按 1/6 比例与黑/白混合），`h-6 flex overflow-hidden rounded-md`，每格 `flex-1` | 自研 `lib/color.rs::shade_scale`（同算法）+ `h_flex` 子节点背景色 | M4 | 砍掉(DIFF-UI-06) |
| TOOL-color_converter-008 | 六行取值与逐项复制 | src/tools/ColorConverter.tsx:283-289、311-343 | `grid grid-cols-[60px_1fr_auto]`：HEX/RGB/HSL/HSV/CMYK/最近色名（`color-hex`…`color-name`，值 `<code class="break-all font-mono">`，空值显示 '—' 并保持网格对齐）；每行「复制」文字按钮 | 自研 `components/value_grid.rs` + `component::clipboard`；等宽字体走 `theme` mono | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-009 | 输出编辑器 | src/tools/ColorConverter.tsx:290-306 | CodeEditor readOnly plaintext，title `result_title`、placeholder、`h-full rounded-none border-0`、`searchAnchor="color_converter:output"`，actions=`CopyAction(output-copy)` | 自研 `components/code_editor.rs` readOnly + `components/copy_action.rs` | M4 | 降级(DIFF-UI-06) |
| TOOL-color_converter-010 | 错误与占位 | src/tools/ColorConverter.tsx:234-240、143-151 | 错误 `role=alert` 卡片（仅输入非空显示）；`alphaNote` 把 alpha<1 追加为 `(NN%)`；`nearest_name` 缺失（旧后端）显示 '-' | 自研错误面板；Rust 端直接返回 `alpha`/命名色结构体 | M4 | 降级(DIFF-BEH-01) |
| TOOL-color_converter-011 | 后端契约 | src/tools/ColorConverter.tsx:33-49 | `extra` 字段：hex/rgb/hsl/hsv?/cmyk?/alpha?/nearest_name?/exact_name?；解析与 148 色命名匹配在 Rust（文件头 14-16 行注明） | `qraft-core` 同结构；`?` 字段在 Rust 端收敛为 `Option` 并在 GPUI 侧同规则占位 | M4 | 砍掉(DIFF-ARCH-05) |

GPUI 复刻要点：难点是透明棋盘格与明暗梯度的手绘（CSS 渐变/混合无等价物，需 `paint` 自绘方块与色条）；取色器可换用 `component::color_picker`（比原生 `<input type="color">` 更完整）；转换引擎已在 Rust，直接复用。

### certificate_decoder · 证书解码 · src/tools/CertificateDecoder.tsx（359 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：PEM / Base64 DER / HEX 三种输入的 X.509 证书解析（纯前端 `@peculiar/x509`），右侧结构化卡片（基本/有效期/签名/指纹/扩展）+ 折叠 ASN.1 全量文本；配置区无，左输入右结果。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-certificate_decoder-001 | 外壳卡片 | src/tools/CertificateDecoder.tsx:190-191 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `certificate-decoder`；无 ConfigSection，直接双栏 | 自研 `views/tools/certificate_decoder.rs` + `component::resizable` | M4 | 已实现 |
| TOOL-certificate_decoder-002 | 左栏输入编辑器 | src/tools/CertificateDecoder.tsx:195-205 | CodeEditor plaintext，title `title_input`，placeholder 为 PEM 三行示例，testid `cert-input`，`border-0 border-r`，`searchAnchor="certificate_decoder:input"` | 自研 `components/code_editor.rs` + `lib/pem.rs` 示例文案 | M4 | 已实现 |
| TOOL-certificate_decoder-003 | 解析调度 | src/tools/CertificateDecoder.tsx:84-130、96-128 | 停止输入 300ms 后 `normalizeCertInput` → `describeCertificate`（`certificate-utils.ts:128`，`@peculiar/x509`）→ 同时算 `selfSigned` 与 `daysLeft`（解析时快照 `Date.now` 避免 render 期取值） | 自研 `lib/x509.rs`（Rust `x509-parser` crate）+ `lib/debounce.rs`（300ms） | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-004 | 右栏标题栏与复制 | src/tools/CertificateDecoder.tsx:209-217 | 自绘 26px 标题栏（标题 `min-w-0 flex-1 truncate` + `CopyAction(cert-copy)`），内容区 `min-h-0 flex-1 overflow-auto`，`data-testid="cert-output"`，`data-search-anchor` | 自研 `components/result_panel.rs` + `components/copy_action.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-005 | 状态徽章行 | src/tools/CertificateDecoder.tsx:41-55、230-247 | `cert-status`：`StatusBadge`（valid/not_yet_valid/expired，ShieldCheck/ShieldX，valid 用 `text-diff-add-fg`）+ 自签名 yes/no + `daysLeft` 剩余天数（Clock 图标） | 自研 `components/status_badge.rs`（三态色）+ `component::label` | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-006 | 基本信息节 | src/tools/CertificateDecoder.tsx:253-275 | `cert-section-basic`：subject / issuer / serialNumber（长值 `break-all` 折行）/ version；`Field` 组件 label `w-40` 定宽 + 值 `min-w-0 flex-1` | 自研 `components/field_rows.rs` 或 `component::description_list` | M4 | 已实现 |
| TOOL-certificate_decoder-007 | 有效期/签名/指纹节 | src/tools/CertificateDecoder.tsx:276-308 | `cert-section-validity`（notBefore/notAfter，`toLocaleString` 24h）；`cert-section-signature`（签名算法/公钥算法）；`cert-section-fingerprints`（SHA-1/SHA-256，`break-all`） | 同上；日期格式化走 `lib/i18n.rs`（跟随界面语言） | M4 | 已实现 |
| TOOL-certificate_decoder-008 | 扩展节 | src/tools/CertificateDecoder.tsx:309-333 | 仅 `extensions.length>0` 渲染 `cert-section-extensions`；每项 `cert-extension`：类型 + `critical`（destructive 文案）+ `— summary`，`break-all` | 自研 `lib/x509.rs` 扩展结构；`component::list` | M4 | 降级(DIFF-BEH-01) |
| TOOL-certificate_decoder-009 | ASN.1 折叠区 | src/tools/CertificateDecoder.tsx:335-349 | `<details data-testid="cert-asn1">` 默认折叠，summary=asn1_details 文案，`pre.max-h-80 overflow-auto whitespace-pre-wrap` 展示 openssl 风格全量文本 | `component::collapsible` + 等宽 `text`（`max_h(320.into())`） | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-certificate_decoder-010 | 错误/空态/handoff | src/tools/CertificateDecoder.tsx:225-229、350-355、101 | 错误 `cert-error`（role=alert，pre-wrap 保留解析器多行报错）；空态居中（AlertCircle+empty_hint）；`useToolHandoff` 101 预填 PEM | 自研 `components/empty_panel.rs` + 错误面板 + `lib/handoff.rs` | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是 `@peculiar/x509` 的 JS 库替换——Rust 侧需 `x509-parser`/`rustls` 解析 DER 并自行拼 ASN.1 文本与 SHA-1/SHA-256 指纹；其次是 `reflect-metadata` 装饰器时序问题在 Rust 侧自然消失（该坑原本是生产构建代码分割导致）；右侧字段卡片需保持 label 定宽 + 值折行不撑破。

### public_key_decoder · 公钥解析器 · src/tools/PublicKeyDecoder.tsx（253 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：PEM 公钥/私钥（RSA/EC/Ed25519）ASN.1 直解，纯前端零 IPC；左输入右结构化结果（种类/算法/位数/OID/RSA 指数模数/EC 曲线点/Ed25519 raw/SHA-256 指纹）。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-public_key_decoder-001 | 外壳卡片 | src/tools/PublicKeyDecoder.tsx:71-72 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `public-key-decoder`；无 ConfigSection，直接双栏 50/50 | 自研 `views/tools/public_key_decoder.rs` | M4 | 已实现 |
| TOOL-public_key_decoder-002 | 左栏输入编辑器 | src/tools/PublicKeyDecoder.tsx:76-86 | CodeEditor plaintext，title `title_input`，placeholder 为 PUBLIC KEY 三行示例，testid `pk-input`，`border-0 border-r`，`searchAnchor="public_key_decoder:input"` | 自研 `components/code_editor.rs` | M4 | 已实现 |
| TOOL-public_key_decoder-003 | 解析调度与防抖 | src/tools/PublicKeyDecoder.tsx:22、35-60 | `PARSE_DEBOUNCE_MS=300`；输入停止 300ms 后 `describeKey(text)`（`public-key-utils.ts:351`）；失败把 `error_parse_failed` + 原始 message 两行拼接 | 自研 `lib/asn1.rs`/`lib/keys.rs`（RSA/EC/Ed25519 结构解析）+ `lib/debounce.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-public_key_decoder-004 | 结果标题栏与复制 | src/tools/PublicKeyDecoder.tsx:91-98 | 自绘 26px 标题栏（标题 flex-1 truncate + `CopyAction(pk-copy)`，复制 `reportToText` 的 `k: v` 文本）；内容区 `data-testid="pk-output"` | `components/result_panel.rs` + `components/copy_action.rs` | M4 | 降级(DIFF-BEH-01) |
| TOOL-public_key_decoder-005 | 种类徽章行 | src/tools/PublicKeyDecoder.tsx:115-127 | `pk-kind`：公钥/私钥徽章（KeyRound 图标）+ 「算法 · N bits」灰徽章 | `component::tag`/`badge` + `component::label` | M4 | 已实现 |
| TOOL-public_key_decoder-006 | 基本信息节 | src/tools/PublicKeyDecoder.tsx:128-160 | `pk-section-basic`：algorithmName / keySize `${bits} bits` / algorithmOid（mono）/ spkiBytes `${n} bytes`；私钥额外 `hasPublicKeyMaterial` yes/no | 自研 `components/field_rows.rs`；OID 用等宽 | M4 | 已实现 |
| TOOL-public_key_decoder-007 | 算法专属节 | src/tools/PublicKeyDecoder.tsx:162-211 | `pk-section-rsa`（exponent + modulusHex mono）、`pk-section-ec`（curveName + pointHex mono，字段可缺省不渲染）、`pk-section-ed25519`（rawHex mono） | 自研 `lib/asn1.rs` 输出枚举；条件渲染 `when_some` | M4 | 降级(DIFF-BEH-01) |
| TOOL-public_key_decoder-008 | 指纹节 | src/tools/PublicKeyDecoder.tsx:212-222 | `pk-section-fingerprint`：SHA-256 指纹（mono） | 自研 `lib/keys.rs::fingerprint_sha256` | M4 | 已实现 |
| TOOL-public_key_decoder-009 | 错误/空态/handoff | src/tools/PublicKeyDecoder.tsx:104-113、214-224、64 | 错误 `pk-error`（`pre.whitespace-pre-wrap break-all font-mono`）；空态 `KeyRound size-8 opacity-50` + `empty_hint` 居中；`useToolHandoff` 64 预填 PEM | `components/empty_panel.rs` + 错误面板 + `lib/handoff.rs` | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：难点是 ASN.1 全类型直解（RSA 公/私钥、EC 命名曲线点、Ed25519 raw）与「私钥永不出本机」语义——Rust 侧可用 `rsa`/`p256`/`ed25519-dalek` 或自研 DER 遍历；无 IPC、无网络，是整个迁移中最容易等价复刻的工具之一。

### gzip_codec · GZip压缩/解压缩 · src/tools/GzipCodec.tsx（291 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：纯前端 `CompressionStream`/`DecompressionStream` 双通道——文本模式 文本↔base64(gzip)，文件模式 拖入文件→下载 `.gz`、拖入 `.gz`→下载解压结果；配置区=压缩/解压分段 + 压缩比行（条件出现）+ 文件选择/下载。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-gzip_codec-001 | 外壳与配置区 | src/tools/GzipCodec.tsx:174-181 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `gzip-codec`；ConfigSection 177 `headerHint=section_hint`、`searchAnchor="gzip_codec:config"` | 自研 `views/tools/gzip_codec.rs` + `components/config_card.rs` | M4 | 已实现 |
| TOOL-gzip_codec-002 | 方向分段 | src/tools/GzipCodec.tsx:181-210 | ConfigRow `caption_convert`（captionHint `hint_mode`）：Tabs 187 `value={compressMode?'compress':'decompress'}`，`TabsList h-7 w-fit` 191；`dir-compress` 192（Package）/`dir-decompress` 200（PackageOpen）；默认 `compressMode=true`（36） | `component::tab` 分段（`h-7 w-fit`），二选一语义禁止用 Switch | M4 | 已实现 |
| TOOL-gzip_codec-003 | 压缩比行（条件） | src/tools/GzipCodec.tsx:211-217、118-131 | 仅 `ratioText` 非空（压缩成功且有输入）时渲染 ConfigRow `caption_ratio`：`gzip-ratio` 文案 = `formatBytes(before) → formatBytes(after) (pct%)`，`pct=(1-after/before)*100` 保留 1 位；解压模式隐藏 | `component::label` 条件 `when_some`；`lib/gzip.rs` 返回 before/after 字节数 | M4 | 已实现 |
| TOOL-gzip_codec-004 | 文件通道行 | src/tools/GzipCodec.tsx:219-249 | ConfigRow `label_file_mode`（captionHint `hint_file_mode`）：隐藏 `<input type="file" data-testid="gzip-file">` 228（onChange 取文件后重置 `value=''`）、Button `gzip-pick` 238 选文件、`fileResult` 非空时 Button `gzip-download` 244（文案带文件名） | `component::button` + 自研 `components/file_picker.rs`（系统对话框）；下载走 `lib/file_save.rs` | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-gzip_codec-005 | 文件拖放区 | src/tools/GzipCodec.tsx:251-255 | 包裹双栏的 `div data-testid="gzip-file-drop"`，`onDragOver preventDefault` + `onDrop=onDrop`（取 `dataTransfer.files[0]` 后 `processFile`） | 自研 `components/file_dropzone.rs` 包住 resizable 区（命中区覆盖整个编辑器区域） | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-gzip_codec-006 | 文本转换执行 | src/tools/GzipCodec.tsx:47-116 | `useEffect` 依赖 `[input, compressMode]` **无防抖**：压缩 `gzipText(input)` → `bytesToBase64` + ratio；解压先剥 data URL 前缀（`isGzipBase64` 判断、`base64ToBytesLoose` 兜底）→ `gunzipToText`；失败按模式给 `error_compress{message}` / `error_decompress_invalid` | 自研 `lib/gzip.rs`（flate2 `GzEncoder`/`GzDecoder`）；输入即算，无防抖（数据量小） | M4 | 降级(DIFF-BEH-01) |
| TOOL-gzip_codec-007 | 文件处理 | src/tools/GzipCodec.tsx:134-165 | 压缩：`readFileAsText` → gzip → 产物名 `${file.name}.gz`；解压：`arrayBuffer` → 空文件报 `error_empty_file` → `gunzipToText` → 名去 `.gz` 否则 `${name}.out`；成功/失败均 toast（`file_done{name,before,after}` / `error_file_process{message}`） | 自研 `lib/gzip.rs` + `component::notification`（Toast）；文件名/大小同规则 | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-gzip_codec-008 | 下载产物 | src/tools/GzipCodec.tsx:167-173 | `downloadBlob(fileResult.name, new Blob([bytes], {type: compressMode?'application/gzip':'application/octet-stream'}))` | 自研 `lib/file_save.rs::save_bytes`（保存对话框 + 建议文件名） | M4 | 砍掉(DIFF-BEH-01) |
| TOOL-gzip_codec-009 | 左输入编辑器 | src/tools/GzipCodec.tsx:258-273 | CodeEditor 可编辑 plaintext，title `title_input`，placeholder 随模式切换（`placeholder_compress_input`/`placeholder_decompress_input`），testid `gzip-input`，`border-0 border-r`，`searchAnchor="gzip_codec:input"` | 自研 `components/code_editor.rs` 可编辑 | M4 | 已实现 |
| TOOL-gzip_codec-010 | 右输出编辑器 | src/tools/GzipCodec.tsx:276-286 | CodeEditor `value={error ?? output}` readOnly，title `title_output`，testid `gzip-output`，`border-0 border-l`，actions=`CopyAction(gzip-copy)`；错误直接写入输出框（不弹 alert） | 自研 CodeEditor readOnly + `components/copy_action.rs`；错误态走同一文本区 | M4 | 降级(DIFF-BEH-01) |
| TOOL-gzip_codec-011 | 快捷键与实现库 | src/tools/GzipCodec.tsx:44-51、src/tools/gzip-utils.ts:10-68 | `useToolShortcutActions`：clearInput 同时清 `fileResult`、copyOutput；实现全在 `gzip-utils.ts`：`isGzipBytes` 10 / `isGzipBase64` 15 / `base64ToBytesLoose` 24（宽松 base64，含 URL-safe 与空白）/ `bytesToBase64` 33 / `gzipBytes` 53 / `gunzipBytes` 58 / `gzipText` 63 / `gunzipToText` 68 | 自研 `lib/gzip.rs` 同签名；宽松 base64 容错规则需逐条对齐（否则旧输入解压失败） | M4 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：难点是浏览器 `CompressionStream` 的替换（Rust `flate2` 即可，但须保持 gzip 头/mtime 与输出字节稳定以通过比对）以及「拖放到整个双栏区域」的命中区语义；文件通道需要系统保存对话框，文件模式结果不写编辑器只给下载按钮，这一点要与 UI 契约一致。

### jwt_parser · JWT编码器/解码器 · src/tools/JwtParser.tsx（220 行；encoder；backendId 有：jwt_parser；popoutSize 无）

工具职责与主路径：输入即解析（防抖 200ms）——本地 base64url 解 header/payload/signature，标准 claims（iat/nbf/exp）可读化并给出有效/过期/未生效徽章；无配置区，左 token 右结果。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-jwt_parser-001 | 外壳卡片 | src/tools/JwtParser.tsx:98-99 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `jwt-parser`；无 ConfigSection，直接双栏 | 自研 `views/tools/jwt_parser.rs` + `component::resizable` | M3 | 已实现 |
| TOOL-jwt_parser-002 | 左栏 token 编辑器 | src/tools/JwtParser.tsx:103-113 | CodeEditor plaintext，title `token_label`，placeholder `token_placeholder`，testid `jwt-input`，`border-0 border-r`，`searchAnchor="jwt_parser:input"` | 自研 `components/code_editor.rs`（单行 token 也走多行编辑器，便于长 token 折行） | M3 | 已实现 |
| TOOL-jwt_parser-003 | 解析调度 | src/tools/JwtParser.tsx:23、37-70 | `PARSE_DEBOUNCE_MS=200`；输入停止 200ms 后 `parseJwt`（`jwt-utils.ts:58`）本地解码三段；异常转 `{parsed:null,error}`；`cancelled` 防卸载后 setState | 自研 `lib/jwt.rs`（base64url 解码 + serde_json 两段解析）+ `lib/debounce.rs`（200ms） | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-004 | 错误面板 | src/tools/JwtParser.tsx:118-126 | `state.error` 时 `jwt-error`：`role=alert`、`m-3 rounded-md border-destructive bg-destructive/10 p-3 text-sm whitespace-pre-wrap` | 自研 `components/pane_error.rs`（descriptive 多行错误） | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-005 | 状态徽章行 | src/tools/JwtParser.tsx:129-152、src/tools/jwt-utils.ts:17 | `jwt-status`：valid（ShieldCheck，`text-diff-add-fg`）/ expired / not_yet_valid（ShieldX，destructive）；`issued_at`/`expires_at` 用 Clock 图标 + `toLocaleString(locale,{hour12:false})`；status `unknown`（三 claim 全缺）时不渲染 | 自研 `components/status_badge.rs`（四态）+ `lib/i18n.rs` 日期格式 | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-006 | Header 区 | src/tools/JwtParser.tsx:158-172 | 标题 `header` + CodeEditor readOnly `language="json"` `h-32 rounded-md`，testid `jwt-header`，`searchAnchor="jwt_parser:header"`，actions=`CopyAction(copy-header)` | `components/code_editor.rs`（JSON 高亮）+ `components/copy_action.rs`；固定 `h_32` | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-007 | Payload 区 | src/tools/JwtParser.tsx:173-186 | 标题 `payload` + CodeEditor readOnly json `h-40`，testid `jwt-payload`，actions=`CopyAction(copy-payload)` | 同上（`h_40`），与 header 等宽对齐 | M3 | 已实现 |
| TOOL-jwt_parser-008 | Signature 区 | src/tools/JwtParser.tsx:187-203 | 标题 `signature` + `signature_hint`（「仅展示，不验签」语义）+ CodeEditor readOnly plaintext `flex-1`，testid `jwt-signature`，actions=`CopyAction(copy-signature)` | 同上；签名块撑满剩余高度（`flex_1`） | M3 | 降级(DIFF-BEH-01) |
| TOOL-jwt_parser-009 | 空态/快捷键/handoff | src/tools/JwtParser.tsx:205-212、76-83 | 未解析时 `flex h-full items-center justify-center` 居中显示 AlertCircle+`empty_state`；快捷键 clearInput、copyOutput（复制 payload）；`useToolHandoff` 预填 token | 自研 `components/empty_panel.rs` + `lib/shortcuts.rs` + `lib/handoff.rs` | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：本工具已是纯前端（`parseJwt` 本地解析，0 次 IPC），但 catalog 登记了 `backendId: 'jwt_parser'`——迁移时应二选一：要么删掉该 backendId（避免 Rust 端空转），要么把解析改由 Rust 做；验证状态徽章依赖 `exp/iat/nbf` 与本地时钟，GPUI 侧时区/`toLocaleString` 需走 i18n 日期格式。

### uuid_generator · UUID生成器 · src/tools/UuidGenerator.tsx（170 行；generator；backendId 有：uuid_generator；popoutSize 无）

工具职责与主路径：调用 Rust `uuid_generator` 批量生成 v4/v7 UUID，配置三行（版本/数量/格式），生成动作在输出编辑器工具栏，结果只读 + 全部复制。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-uuid_generator-001 | 外壳与配置区 | src/tools/UuidGenerator.tsx:81-84 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `uuid-generator`；ConfigSection 84 `headerHint=section_hint`、`searchAnchor="uuid_generator:config"` | 自研 `views/tools/uuid_generator.rs` + `components/config_card.rs` | M3 | 已实现 |
| TOOL-uuid_generator-002 | 版本行 | src/tools/UuidGenerator.tsx:88-105 | ConfigRow icon=Fingerprint caption=`version` + captionHint `version_hint`；Select（Trigger `h-7 w-24 text-xs`）选项 `v4`/`v7`，默认 `'v4'`（42） | `component::select::Select`；枚举 `UuidVersion` | M3 | 已实现 |
| TOOL-uuid_generator-003 | 数量行 | src/tools/UuidGenerator.tsx:106-117 | ConfigRow icon=Hash caption=`count` captionHint `1 ~ 1000`；Input `type="number" min=1 max=1000` `h-7 w-24`，默认 1（43）；非法/越界按 1 兜底（`Math.floor(count) \|\| 1`，56-58） | `component::input::NumberInput`（step 按钮可关）；clamp 同规则 | M3 | 已实现 |
| TOOL-uuid_generator-004 | 格式行 | src/tools/UuidGenerator.tsx:118-146 | ConfigRow icon=Type caption=`format` + captionHint `format_hint`：Switch `uppercase`（默认 false，44）+ Label、`h-4 w-px` 分隔、Switch `hyphens`（默认 true，45）+ Label | `component::switch` + `component::separator` + `form` 行 | M3 | 已实现 |
| TOOL-uuid_generator-005 | 生成执行 | src/tools/UuidGenerator.tsx:51-68 | `invokeCommand('tool_execute')` params `{version, count, uppercase, hyphens}`，input `{text: undefined, params}`；成功 `setOutput(result.text)`；失败 `formatError` 直接写输出 | `lib/ipc.rs::execute`（`qraft-core` 的 `uuid_generator`，v4/v7 由 `uuid` crate 生成） | M3 | 已实现 |
| TOOL-uuid_generator-006 | 输出编辑器与动作 | src/tools/UuidGenerator.tsx:149-166 | CodeEditor readOnly，title `output_title`，plaintext，placeholder `output_placeholder`，`className="min-h-0 flex-1 rounded-none border-0"`，testid `output`，`searchAnchor="uuid_generator:output"`；actions=`HeaderAction`（Play，loading 切 `generating`）+ output 非空时 `CopyAction(copy-all)` | 自研 CodeEditor readOnly + `components/copy_action.rs`；生成按钮在 CodeEditor actions 槽（非配置区） | M3 | 已实现 |
| TOOL-uuid_generator-007 | 禁用态 | src/tools/UuidGenerator.tsx:160-162 | `disabled={loading}` 期间禁止重复生成，loading 时文案切 `generating` | `component::button` 的 `disabled` + Spinner | M3 | 已实现 |
| TOOL-uuid_generator-008 | 快捷键 | src/tools/UuidGenerator.tsx:71-75 | `useToolShortcutActions`：execute（loading 时 undefined）、clearInput 清输出、copyOutput | `lib/shortcuts.rs`；无 handoff、无持久化 | M3 | 砍掉(DIFF-BEH-01) |

GPUI 复刻要点：最简工具之一——Rust 端已实现，GPUI 只需 Select/NumberInput/两个 Switch/一个按钮布局；注意生成是显式点击（无自动执行），且错误写进输出编辑器而非 toast。

### html_codec · HTML文本编码器/解码器 · src/tools/HtmlCodec.tsx（134 行；encoder；backendId 无；popoutSize 无）

工具职责与主路径：HTML 实体编码/解码，编码三档（minimal 防注入最小集 / nonAscii 纯 ASCII / all 全命名实体），解码支持命名实体与十/十六进制数字实体；纯前端同步，双 Monaco。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-html_codec-001 | 外壳与配置区 | src/tools/HtmlCodec.tsx:49-56 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `html-codec`；ConfigSection 52 `headerHint=section_hint`、`searchAnchor="html_codec:config"` | 自研 `views/tools/html_codec.rs` + `components/config_card.rs` | M3 | 已实现 |
| TOOL-html_codec-002 | 方向分段 | src/tools/HtmlCodec.tsx:56-85 | ConfigRow `label_convert`（captionHint `hint_mode`）：Tabs 62 `value={encodeMode?'encode':'decode'}`，`TabsList h-7 w-fit` 66；`dir-encode` 67（ArrowUpFromLine）/`dir-decode` 75（ArrowDownToLine）；默认 encodeMode true（31） | `component::tab` 分段；二选一方向禁止 Switch | M3 | 已实现 |
| TOOL-html_codec-003 | 转义级别行（条件） | src/tools/HtmlCodec.tsx:87-102 | 仅 `encodeMode` 渲染：ConfigRow `caption_escape_level`（captionHint `hint_escape_level`）+ Select `html-escape-level`（`h-7 w-44`）三项 minimal/nonAscii/all，默认 `'minimal'`（32）；解码时不渲染该行 | `component::select` + 条件 `when`；解码时行位置不塌陷需保留间距 | M3 | 已实现 |
| TOOL-html_codec-004 | 输入编辑器 | src/tools/HtmlCodec.tsx:106-117 | CodeEditor `language="html"` 可编辑，title `title_input`，testid `html-input`，`border-0 border-r`，`searchAnchor="html_codec:input"` | 自研 `components/code_editor.rs`（HTML 高亮走 tree-sitter-html，M6；M3 可先纯文本） | M3 | 已实现 |
| TOOL-html_codec-005 | 输出编辑器 | src/tools/HtmlCodec.tsx:119-130 | CodeEditor `language="html"` readOnly，title `title_output`，testid `html-output`，`border-0 border-l`，actions=`CopyAction(html-copy)` | 同上 readOnly + `components/copy_action.rs` | M3 | 已实现 |
| TOOL-html_codec-006 | 转换调度 | src/tools/HtmlCodec.tsx:34-39 | `useDeferredValue(input)` + `useMemo`：`encodeHtml(deferredInput, escapeLevel)` / `decodeHtml(deferredInput)`（`html-codec-utils.ts:143`/`164`）；空输入返回空串 | 自研 `lib/html_codec.rs`（`html-escape` crate 或自研实体表）；GPUI 无 deferred：输入事件触发低优先级任务 + 版本号 | M3 | 降级(DIFF-BEH-01) |
| TOOL-html_codec-007 | 可逆性判定 | src/tools/html-codec-utils.ts:186 | `isReversible(input, mode)`：判断编码结果能否无损反解（minimal 档可能不可逆），供测试/边界使用 | 自研 `lib/html_codec.rs` 同步保留该判定（迁移验收用例依赖） | M3 | 降级(DIFF-BEH-01) |
| TOOL-html_codec-008 | 快捷键 | src/tools/HtmlCodec.tsx:41-45 | `useToolShortcutActions`：clearInput、copyOutput（output 非空才注册）；无 handoff、无持久化、无后端 | `lib/shortcuts.rs` | M3 | 砍掉(DIFF-BEH-01) |

GPUI 复刻要点：难点是编码三档的字符集语义（minimal 只转 `& < > " '`、nonAscii 只转非 ASCII、all 全命名实体）与解码时未知实体的保留策略——直接搬 Rust crate 时须逐档比对本仓库 `html-codec-utils.ts:143-186` 的期望输出，否则旧用例会红。

### sql_formatter · SQL格式化器 · src/tools/SqlFormatter.tsx（190 行；formatter；backendId 无；popoutSize 无）

工具职责与主路径：`sql-formatter` 前端库格式化 12 种方言，配置三行（方言/缩进/关键字大小写）+ 压缩开关，主区双 Monaco；缩进行在压缩模式隐藏。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-sql_formatter-001 | 外壳与配置区 | src/tools/SqlFormatter.tsx:89-92 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `sql-formatter`；ConfigSection 92 `headerHint=section_hint`、`searchAnchor="sql_formatter:config"` | 自研 `views/tools/sql_formatter.rs` + `components/config_card.rs` | M3 | 已实现 |
| TOOL-sql_formatter-002 | 方言行 | src/tools/SqlFormatter.tsx:97-117、31-43 | ConfigRow icon=Database caption=`language` captionHint `language_hint`；Select `sql-dialect`（`h-7 w-44`）12 项：sql/mysql/postgresql/sqlite/mariadb/transactsql/plsql/bigquery/db2/hive/singlestoredb/trino；默认 `'sql'`（49） | `component::select`；枚举落 `lib/sql_dialect.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-003 | 缩进行（条件） | src/tools/SqlFormatter.tsx:118-133 | 仅 `!minify` 渲染：ConfigRow icon=IndentIncrease caption=`indent`；Select `sql-indent`（`h-7 w-32`）2/4/tab，默认 `'2'`（50） | `component::select`；压缩时隐藏该行（与 html 的 escape 行同模式） | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-004 | 关键字大小写行 | src/tools/SqlFormatter.tsx:134-152 | ConfigRow icon=CaseUpper caption=`caption_keyword_case`；Select `sql-case`（`h-7 w-32`）upper/lower/preserve，默认 `'upper'`（51） | `component::select` | M3 | 已实现 |
| TOOL-sql_formatter-005 | 压缩开关行 | src/tools/SqlFormatter.tsx:153-166 | ConfigRow icon=Braces caption=`caption_minify` captionHint `hint_minify`；Switch `sql-minify` 默认 false（52），开启即隐藏缩进行 | `component::switch`（`aria-label`）+ 联动隐藏 | M3 | 已实现 |
| TOOL-sql_formatter-006 | 格式化算法 | src/tools/SqlFormatter.tsx:54-77 | `useDeferredValue` + `useMemo`：普通档 `format(input,{language,tabWidth:indent==='tab'?1:Number(indent),useTabs,keywordCase})`；压缩档先按 `tabWidth:2` 格式化再把所有空白折叠成单空格并 trim；异常返回 `format_failed{message}` 纯文本 | 自研 `lib/sql_format.rs`（移植 sql-formatter 或引入 Rust crate）；压缩档「先格式化再折叠空白」的语义需保留 | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-007 | 输入/输出编辑器 | src/tools/SqlFormatter.tsx:152-183 | 左 CodeEditor `language="sql"` 可编辑（testid `sql-input`、`border-r`）；右 readOnly（testid `sql-output`、`border-l`），actions=output 非空时 `CopyAction(sql-copy)` + `SendToMenu(sql-send)` | 自研 CodeEditor + `copy_action.rs`/`send_to_menu.rs`；SQL 高亮 M6 | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-008 | 分隔与快捷键 | src/tools/SqlFormatter.tsx:184-189、79-84 | `ResizableHandle withHandle`；快捷键 clearInput、copyOutput；无 handoff、无后端、无持久化（纯前端） | `component::resizable` + `lib/shortcuts.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-sql_formatter-009 | 结果错误展示 | src/tools/SqlFormatter.tsx:71-76 | 解析失败把 `format_failed` 文案作为输出文本（不弹 alert），用户可在输出框看到原始库报错 | 自研错误文案映射 `lib/sql_format.rs`；错误态走同一输出编辑器 | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是 `sql-formatter` 的方言/关键字大小写/压缩折叠语义在 Rust 侧等价实现（无成熟等价 crate，需移植或自研词法）；其余是 Select×3 + Switch 的标准配置栏，无 IPC。

### xml_formatter · XML格式化器 · src/tools/XmlFormatter.tsx（125 行；formatter；backendId 无；popoutSize 无）

工具职责与主路径：`DOMParser` 解析 + 递归序列化，支持 2/4 空格/Tab/压缩四档缩进与「属性换行」开关，保留 XML 声明/DOCTYPE/处理指令/注释/CDATA；纯前端同步，双 Monaco。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-xml_formatter-001 | 外壳与配置区 | src/tools/XmlFormatter.tsx:58-61 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `xml-formatter`；ConfigSection 61 `headerHint=section_hint`、`searchAnchor="xml_formatter:config"` | 自研 `views/tools/xml_formatter.rs` + `components/config_card.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_formatter-002 | 缩进行 | src/tools/XmlFormatter.tsx:65-77 | ConfigRow icon=IndentIncrease caption=`indent`；Select `xml-indent`（`h-7 w-32`）四项 `2`/`4`/`tab`/`minify`，默认 `'2'`（32） | `component::select`；`minify` 作为取值档（非方向）用 Select 而非分段，符合 AGENTS 边界 | M3 | 砍掉(DIFF-BEH-01) |
| TOOL-xml_formatter-003 | 属性换行行 | src/tools/XmlFormatter.tsx:78-89 | ConfigRow icon=WrapText caption=`caption_attr_newline` captionHint `attr_newline_hint`；Switch `xml-attr-newline` 默认 false（33） | `component::switch` + label 可读文字 | M3 | 砍掉(DIFF-BEH-01) |
| TOOL-xml_formatter-004 | 格式化实现 | src/tools/XmlFormatter.tsx:34-53、src/tools/xml-format-utils.ts:12-114 | `useDeferredValue` + `useMemo` 调 `formatXml(input, mode, attrsOnNewLine)`（`xml-format-utils.ts:114`）；`indentUnit(mode)` 12 提供缩进串；异常经 `format_failed{message}` 呈现，`message` 若为 `tools.*` 片段键先本地化 | 自研 `lib/xml_format.rs`（自研事件式序列化保注释/CDATA/DOCTYPE；`quick-xml` 会丢部分节点，需评估）；错误键映射同规则 | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_formatter-005 | 输入编辑器 | src/tools/XmlFormatter.tsx:92-103 | CodeEditor `language="xml"` 可编辑，title `input_title`，testid `xmlfmt-input`，`border-0 border-r`，`searchAnchor="xml_formatter:input"` | 自研 CodeEditor（XML 高亮 M6） | M3 | 已实现 |
| TOOL-xml_formatter-006 | 输出编辑器与动作 | src/tools/XmlFormatter.tsx:105-121 | CodeEditor `language="xml"` readOnly，title `output_title`，testid `xmlfmt-output`，`border-0 border-l`，actions=output 非空时 `CopyAction(xmlfmt-copy)` + `SendToMenu(xmlfmt-send)` | CodeEditor readOnly + `copy_action.rs`/`send_to_menu.rs` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_formatter-007 | 快捷键 | src/tools/XmlFormatter.tsx:50-54 | `useToolShortcutActions`：clearInput、copyOutput；无 handoff、无后端、无持久化 | `lib/shortcuts.rs` | M3 | 砍掉(DIFF-BEH-01) |
| TOOL-xml_formatter-008 | 失败态呈现 | src/tools/XmlFormatter.tsx:42-52 | 解析失败把错误文案写入输出框（不弹窗）；错误对象 message 原样透传（浏览器 DOMParser 的文本） | 自研 `lib/xml_format.rs` 返回 `XmlFormatError{line?,column?,message}`，GPUI 侧同格式渲染 | M3 | 降级(DIFF-BEH-01) |

GPUI 复刻要点：最难点是「保留声明/DOCTYPE/处理指令/注释/CDATA」的序列化——`quick-xml` 的 Writer 需手工遍历，不能直接用 `Document` 往返；属性换行与缩进四档是纯算法；无 IPC，风险集中在 XML 保真。

### xml_xsd_tester · XML / XSD 测试器 · src/tools/XmlXsdTester.tsx（168 行；tester；backendId 无；popoutSize 无）

工具职责与主路径：用 `xmllint-wasm`（libxml2）做真实 XSD 校验——单侧输入只做良构性检查，双侧齐备才跑校验；结论条常驻顶部（idle/running/语法错/通过/校验失败逐条行号），下方 XSD 与 XML 双编辑器。

| ID | 子项 | 证据（file:line） | 现状（React/Tauri 行为与规格） | GPUI 目标（组件/自研模块） | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| TOOL-xml_xsd_tester-001 | 外壳卡片 | src/tools/XmlXsdTester.tsx:85-86 | 根卡片 `flex h-full flex-col overflow-hidden rounded-lg border border-border bg-background shadow-sm`，testid `xml-xsd-tester`；无 ConfigSection，结论条 + 双栏同卡 | 自研 `views/tools/xml_xsd_tester.rs` + `component::resizable` | M3 | 已实现 |
| TOOL-xml_xsd_tester-002 | 校验结论条（idle/running） | src/tools/XmlXsdTester.tsx:86-137 | `xsd-verdict`（`data-search-anchor="xml_xsd_tester:verdict"`，`border-b px-4 py-3`）：idle 显示 `idle_hint`；running 显示 Loader2 旋转 + `validating` | 自研 `components/verdict_bar.rs` + `component::spinner` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-003 | 结论条（语法错/通过） | src/tools/XmlXsdTester.tsx:96-120 | 语法错：XCircle（destructive）+ `xml_invalid`/`xsd_invalid`（按 `file` 区分）+ message（`break-all`）；通过：CheckCircle2（`text-diff-add-fg`）+ `structure_ok` | 自研 verdict_bar 四态色 + 图标；`component::label` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-004 | 结论条（校验失败逐条） | src/tools/XmlXsdTester.tsx:120-136 | 失败时 `ul data-testid="xsd-issues"` 每项：有行号则 `xsd-issue-line` 徽标（`L{n}`，`bg-destructive/15 font-mono`）+ message；`space-y-0.5` | `component::list`（无行号则纯文本）；行号徽标 `component::tag` | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-005 | 校验调度与防抖 | src/tools/XmlXsdTester.tsx:20、34-75 | `VALIDATE_DEBOUNCE_MS=400`：单侧为空只 `getXmlParseError`（`xml-xsd-utils.ts:30`）做良构性检查；双侧齐备 `setVerdict({kind:'running'})` 后 `validateXmlAgainstXsd(xml,xsd)`（`xml-xsd-utils.ts:57`，wasm Worker） | 自研 `lib/xsd.rs`（libxml2 绑定或 `xsd` 校验 crate）+ `lib/debounce.rs`（400ms）；Worker→后台任务 | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-006 | 结果归类规则 | src/tools/XmlXsdTester.tsx:60-72 | `ok`→通过；`wellFormedError` 含 `input.xml` 判为 XML 侧语法错，否则 XSD 侧错误；其余为 `failed` 并展示 issues（含 lineNumber/message） | 自研 `lib/xsd.rs` 返回结构化 `Verdict`（同五态），不再靠字符串包含判断 | M3 | 降级(DIFF-BEH-01) |
| TOOL-xml_xsd_tester-007 | 左栏 XSD 编辑器 | src/tools/XmlXsdTester.tsx:141-152 | CodeEditor title **字面量** `"XSD"`（不走 i18n），`language="xml"`，placeholder `<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">…`，testid `xsd-input`，`border-r` | 自研 CodeEditor；标题按原文案硬编码（保真） | M3 | 已实现 |
| TOOL-xml_xsd_tester-008 | 右栏 XML 编辑器 | src/tools/XmlXsdTester.tsx:154-164 | CodeEditor title 字面量 `"XML"`，`language="xml"`，testid `xml-input`，`border-l`，无 placeholder | 同上 | M3 | 已实现 |
| TOOL-xml_xsd_tester-009 | 缺失能力 | src/tools/XmlXsdTester.tsx:1-168（全文件） | 0 个按钮（全自动）、0 ConfigSection、0 快捷键、0 handoff、0 持久化；`_props` 表明未用 toolId | 同构：纯自动校验；toolId 仅用于外壳/搜索锚点 | M3 | 已实现 |

GPUI 复刻要点：最大风险是 `xmllint-wasm` 的替换——需引入可用的 libxml2 绑定（或 `xsd`/`xmlschema` 类 crate），且错误消息格式（`L{n}` 行号提取、`input.xml` 区分 XML/XSD 侧）要按本组件五态重新做结构化映射，不能沿用字符串匹配；无交互控件，UI 复刻成本最低。

## 统计

- 16 个工具，175 行台账数据；每工具 8–16 行。
- 分类与里程碑：M5 四个（json_formatter 16 / json_minifier 14 / base64_codec 15 / regex_tester 15）；M4 五个（hash_calculator 12 / timestamp_converter 11 / color_converter 11 / certificate_decoder 10 / public_key_decoder 9 / gzip_codec 11）；M3 七个（jwt_parser 9 / uuid_generator 8 / html_codec 8 / sql_formatter 9 / xml_formatter 8 / xml_xsd_tester 9）。
- 发现的不符事实：① `jwt_parser` 在 `src/lib/tool-catalog.ts:220` 登记了 `backendId: 'jwt_parser'`，但组件 `src/tools/JwtParser.tsx` 为纯前端 `parseJwt`，0 次 IPC；② `json_minifier` 的组件文件是 `src/tools/TextProcessor.tsx`（registry.ts:55 注释说明复用历史 toolId），catalog 分类为 `text` 而非 `formatter`；③ `timestamp_converter` 的 `extra` 中 `relative_seconds/weekday_index/day_of_year/iso_week/utc_offset` 为可选字段（兼容旧后端），前端有占位回退逻辑。

