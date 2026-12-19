# 01d · 工具逐行台账 · 第 2 组（16 个工具）

> 覆盖 `apps/desktop-tauri/src/tools/` 下第 2 组 16 个工具：配置区逐行、主区分栏/编辑器、动作按钮、状态提示、后端调用与独有交互。
> 证据为仓库当前代码真实行号（`cat -n` / `grep -n` 核对）；GPUI 目标列落到 gpui-component 0.11 模块或 `apps/desktop-gpui` 自研文件。
> 通用前提：所有工具都经 `ToolPanel` 注入 `ToolProps { toolId, metadata }`，壳层与 i18n 由 M1/I18N 批次覆盖，本文件只记工具内部差异。

### yaml_formatter · YAML 格式化器 · apps/desktop-tauri/src/tools/YamlFormatter.tsx（170 行；formatter；backendId 无；popoutSize 无）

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

### toml_formatter · TOML 格式化器 · apps/desktop-tauri/src/tools/TomlFormatter.tsx（320 行；formatter；backendId 有：toml_formatter；popoutSize 无）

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

### password_generator · 密码生成器 · apps/desktop-tauri/src/tools/PasswordGenerator.tsx（263 行；generator；backendId 无；popoutSize 无）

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

### lorem_ipsum · 乱数假文生成器 · apps/desktop-tauri/src/tools/LoremIpsum.tsx（186 行；generator；backendId 无；popoutSize 无）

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

### qrcode_tool · 二维码编解码工具 · apps/desktop-tauri/src/tools/QrcodeTool.tsx（414 行；generator；backendId 无；popoutSize 无）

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

### number_base_converter · 进制转换器 · apps/desktop-tauri/src/tools/NumberBaseConverter.tsx（291 行；converter；backendId 无；popoutSize 无）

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

### cron_parser · Cron 表达式解析器 · apps/desktop-tauri/src/tools/CronParser.tsx（336 行；converter；backendId 无；popoutSize 无）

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

### ip_parser · IP 地址解析器 · apps/desktop-tauri/src/tools/IpParser.tsx（423 行；converter；backendId 无；popoutSize 无）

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

### json_array_table · JSON 数组到表格 · apps/desktop-tauri/src/tools/JsonArrayTable.tsx（292 行；converter；backendId 无；popoutSize 无）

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

### list_comparer · 列表比对器 · apps/desktop-tauri/src/tools/ListComparer.tsx（228 行；text；backendId 无；popoutSize 无）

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

### color_blindness_simulator · 色盲模拟器 · apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx（271 行；graphic；backendId 无；popoutSize 无）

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

### image_converter · 图片格式转换器 · apps/desktop-tauri/src/tools/ImageConverter.tsx（701 行；graphic；backendId 无；popoutSize 无）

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

### png_compressor · PNG 压缩器 · apps/desktop-tauri/src/tools/PngCompressor.tsx（594 行；graphic；backendId 无（走独立 `png_compress` 命令）；popoutSize 无）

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

### markdown_editor · Markdown 编辑器 · apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx（1770 行；text；backendId 无；popoutSize 有（1000×720））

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

### image_metadata · 图片元数据查看器 · apps/desktop-tauri/src/tools/ImageMetadata.tsx（387 行；graphic；backendId 无；popoutSize 无）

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

### video_to_gif · 视频转 GIF · apps/desktop-tauri/src/tools/VideoToGif.tsx（417 行；converter；backendId 无（走独立 `gif_encode` 命令）；popoutSize 无）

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
