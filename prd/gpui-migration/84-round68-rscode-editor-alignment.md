# 第 68 轮：rscode 编辑器全面对比与对齐计划（2026-12-25）

> 参考项目：`D:/DevTools/project/refproj/rscode`（RSCode，VS Code 1.151.0 的 Rust/GPUI 1:1 移植）
> 本项目编辑器：`crates/qraft-editor`（纯模型）+ `apps/desktop-gpui/crates/qraft-editor-gpui`（GPUI 组件）+ `apps/desktop-gpui/src/ui/tools/text_editor`（文本编辑器工作区）
> 基线：`main` @ `4eb6c62e`（第 67 轮编辑器模型与 GPUI 交互补齐）

## 0. 结论：是否完全一样

**不完全一样。** 第 67 轮已把 rscode 编辑器模型的主要算法模块移植进 `qraft-editor`，模块命名与公开 API 大体同源，但覆盖面约为 rscode 编辑器的**一半**：

| 维度 | rscode | qraft | 覆盖率 |
| --- | --- | --- | --- |
| 编辑器模型 LOC（含测试） | 31,886（`editor.rs` 2,602 + `editor/` 29,284） | 16,248 | 51.0% |
| 编辑器视图/工作区 LOC | 30,633（`workbench/editor*.rs` + `editor_view/`） | 11,930（GPUI 组件）+ 12,435（文本编辑器工作区） | 79.7% |
| 关联模块 LOC | 3,525（`syntax`/`decorations`/`link_computer`/`semantic_tokens`/`undo_redo`） | 计入上述 | — |
| 合计 LOC | 66,044 | 40,613 | 61.5% |
| 模型测试函数 | 741 | 176 | 23.8% |
| 视图测试函数 | 50（不含 diff/merge 独立测试） | 23 | 46.0% |
| 编辑器命令 | 122 个上游 id 引用（`editor.*`/`workbench.*`） | 94 个 `EditorCommand` 变体 | ~77% |
| 富装饰 / marker / minimap / section headers / utf16 / view_state / snippet_session / edit_stack / folding_controller / save_participants / model_service | 均有独立模块 | 缺失或仅简化实现 | 见 §2 |

qraft 的定位是「可复用编辑器组件 + 工具工作区」，不包含 rscode 的扩展宿主（exthost）、VS Code 设置系统、多窗口 workbench 与 diff/merge 编辑器族；这些属于架构边界差异，不在本轮逐行复刻范围。其余模型与视图能力按本文件 §4 分阶段对齐。

## 1. 量化基线

### 1.1 规模与测试

| 项 | 数值 |
| --- | --- |
| `qraft-editor` 测试（`cargo test -p qraft-editor`） | 176 passed / 0 failed（2.65s） |
| `qraft-editor-gpui` 测试函数数 | 23（含 command/lib/render/model/syntax/zoom/smooth_scroll/middle_scroll） |
| 文本编辑器工作区测试 | 含在 `apps/desktop-gpui` 全量 713 passed 中 |
| rscode 编辑器模型测试函数 | 741 |
| rscode 视图测试函数 | 50（另有 diff/merge/multi-diff 测试文件 2,885 行） |

### 1.2 模型模块对照（`crates/qraft-editor/src` vs `native/crates/app/src/editor`）

| rscode 模块 | rscode LOC | qraft 对应 | qraft LOC | 状态 |
| --- | ---: | --- | ---: | --- |
| `editor.rs`（TextDocument/TextModel/OpenEditor） | 2,602 | `document.rs` + `edit.rs` + `selection.rs` + `config.rs` | 2,349 | 部分（无 OpenEditor/多视图状态聚合） |
| `anchor_select.rs` | 70 | `anchor_select.rs` | 122 | 已对齐 |
| `auto_closing.rs` | 487 | `auto_closing.rs` | 654 | 已对齐 |
| `auto_indent.rs` | 1,046 | `auto_indent.rs` | 468 | 部分（缺少部分语言的缩进规则/on-paste 组合） |
| `bracket_matching.rs` + `brackets/` | 109+ | `brackets.rs` | 425 | 部分（匹配已有，无括号对引导/着色模型） |
| `caret_operations.rs` | 121 | `caret_ops.rs` | 172 | 已对齐 |
| `clipboard.rs` | 279 | `clipboard.rs` | 555 | 已对齐（含富文本复制） |
| `commands.rs` | 147 | `qraft-editor-gpui::command` | — | 部分（见 §3） |
| `comment.rs` | 621 | `comment_ops.rs` + `comments.rs` | 674 | 已对齐 |
| `cursor.rs` | 540 | `cursor.rs` + `cursor_ops.rs` + `selection.rs` | 1,524 | 已对齐（拆分实现） |
| `cursor_undo.rs` | 130 | `cursor_undo.rs` | 114 | 已对齐 |
| `decoration_types.rs` | 1,261 | 仅 GPUI 简化 `RangeDecoration`/`TextDecoration` | ~150 | **缺失**（富装饰模型） |
| `drag_and_drop.rs` | 123 | `drag_drop.rs` | 207 | 已对齐 |
| `edit.rs` | 1,952 | `edit.rs` | 1,472 | 部分（无跨模型/文件统一 undo 栈） |
| `edit_stack.rs` | 206 | 无 | 0 | **缺失** |
| `find/`（controller/model/multicursor/replace_pattern/search/state） | 7,916（含测试） | `search.rs` + `replace.rs` + GPUI `find.rs`/`find_view.rs` | ~2,300 | 部分（无分块模型/多光标查找/替换预览） |
| `folding.rs` | 1,012 | `folding.rs` | 1,190 | 已对齐（含折叠区间跟踪） |
| `folding_controller.rs` | 251 | 无（命令散落 GPUI） | 0 | **缺失** |
| `graphemes.rs` | 698 | `graphemes.rs` | 714 | 已对齐 |
| `indentation.rs` | 222 | `indentation.rs` | 362 | 已对齐 |
| `injected_text.rs` | 712 | `injected.rs` | 366 | 部分（无 shaped line cache / 换行注入布局） |
| `in_place_replace.rs` | 155 | `in_place_replace.rs` | 308 | 已对齐 |
| `lines_operations.rs` | 773 | `line_ops.rs` | 564 | 部分（少量操作缺测试/边界） |
| `marker_decorations.rs` | 137 | 无 | 0 | **缺失** |
| `minimap.rs` | 968 | `minimap.rs` | 100 | **严重简化**（仅采样/视口框，无布局/字形/装饰填充） |
| `model_service.rs` | 165 | 无（工作区自行管理） | 0 | **缺失**（集成层） |
| `mouse_selection.rs` | 178 | GPUI `input.rs` 内联 | — | 部分 |
| `multicursor.rs` | 413 | `cursor_ops.rs` + `column.rs` | 791+106 | 部分（缺若干上游命令） |
| `save_participants.rs` | 181 | 无 | 0 | **缺失**（集成层） |
| `section_headers.rs` | 445 | 无 | 0 | **缺失**（`#region`/`MARK:` 标题） |
| `smart_select.rs` | 373 | `smart_select.rs` | 444 | 已对齐 |
| `smooth_scroll.rs` | 66 | GPUI `smooth_scroll.rs` | 145 | 已对齐 |
| `snippet.rs` | 446 | `snippet.rs` + `snippet_transform.rs` | 769 | 已对齐（含 transform） |
| `snippet_session.rs` | 207 | `snippet.rs` 简化 `SnippetSession` | ~70 | **部分**（无嵌套合并/变换回写/tab stop 跟踪） |
| `sticky_scroll.rs` | 368 | `sticky_scroll.rs` | 108 | **部分**（仅缩进作用域） |
| `unicode_highlighter.rs` | 222 | `unicode_highlighter.rs` | 449 | 已对齐 |
| `unusual_line_terminators.rs` | 46 | `sanitize.rs` | 108 | 已对齐 |
| `utf16_offsets.rs` | 176 | 无（GPUI `input.rs` 局部换算） | 0 | **缺失** |
| `view.rs` | 554 | `view.rs` | 188 | **部分**（无 reveal 类型/滚动宽度/每行宽度记录） |
| `view_state.rs` | 172 | 工作区 `WorkspaceViewState` | — | 部分（无折叠 memento/LRU 上限） |
| `view_zones.rs` | 221 | `view_zones.rs` | 270 | 已对齐 |
| `whitespace.rs` | 70 | GPUI `render.rs` 内联 | — | 部分（boundary 语义不同） |
| `word_operations.rs` | 680 | `word_operations.rs` | 969 | 已对齐 |
| `word_wrap.rs` | 984 | `word_wrap.rs` + GPUI `wrap_line` | 284 | **部分**（无 shaped 宽度/注入文本/预ferred break） |
| `zoom.rs` | 133 | GPUI `zoom.rs` | 146 | 已对齐 |

### 1.3 GPUI 视图/工作区功能对照（`editor_view/` + `workbench/editor*` vs `qraft-editor-gpui` + `text_editor`）

| 能力 | rscode | qraft 现状 | 状态 |
| --- | --- | --- | --- |
| 文本/选区/光标/行号槽/折叠槽/缩进参考线/活动缩进/括号匹配 | 有 | 有 | 对齐 |
| 语法高亮 | TextMate + treesitter + semantic tokens | Syntect 延迟缓存 + semantic tokens 注入 | 对齐（引擎不同） |
| 查找替换浮层（选项/计数/大小写/全词/正则/保留大小写/选区内） | 完整 | 有 | 对齐 |
| 悬停 / 补全 / 幽灵文本 / 诊断下划线 | 完整 controller + widget | 简化弹层 + 宿主注入 | 部分 |
| 空白可视化（none/boundary/selection/trailing/all） | 独立 `whitespace.rs` | 内联实现，boundary 语义不同 | 部分 |
| 控制字符可视化（renderControlCharacter） | 有 | 无 | **缺失** |
| 软换行（wrappingIndent 4 档/全角/注入文本） | 完整 | 部分（全角宽度计算不完整） | 部分 |
| 多光标 / 列选择 / 拖放选字 / 双击三击选词选行 | 完整 | 有（部分命令缺） | 部分 |
| 富装饰（前后内容/inline/whole-line/stickiness/主题覆盖） | `decoration_types.rs` 1,261 行 | 仅简单范围/文本装饰 | **缺失** |
| 行级 marker 装饰（整行背景/字形槽/概览标尺/minimap/行号） | `marker_decorations.rs` | 无 | **缺失** |
| Minimap（布局/字形/语法颜色/装饰填充/滑块拖动） | 968 行 + `minimap_view.rs` | 88 行简化条形 + 视口框 + 点击跳转 | **严重简化** |
| Sticky scroll（缩进 + section headers + 多行头部） | 368 + 538 行视图 | 缩进作用域，最多 3 行 | 部分 |
| Section headers（`#region` / `MARK:`，minimap 标签） | `section_headers.rs` 445 行 | 无 | **缺失** |
| 光标闪烁 / 平滑光标滑动动画 | `cursor_blink.rs` + `cursor_glide.rs` | 无 | **缺失** |
| 链接（Ctrl+Click）/ 跳转定义 / 颜色装饰器 / CodeLens / peek / selection toolbar | 有 | 无 | **缺失** |
| 只读 diff 对比视图 | diff/merge/multi-diff 编辑器族 ~7,000 行 | 工作区只读 diff（文本比较） | 部分（架构边界） |
| Tab 栏（固定/脏点/关闭/溢出/滚动/换行/标签图标） | 完整 | 统一 `EditorTab`，溢出/固定/脏点/关闭/键盘可达 | 部分（无 tab wrap/scroll） |
| 面包屑 | 有 | 工作区路径面包屑 | 对齐 |
| 视图状态持久化 | `view_state.rs` LRU memento | 工作区选区/滚动持久化 | 部分（无折叠/资源级 LRU） |
| 缩放 / 平滑滚动 / 中键滚动 / 拖放 | 有 | 有 | 对齐 |
| IME / 剪贴板 / 富文本复制 | 有 | 有 | 对齐 |
| 自动闭合 / 自动缩进 / 片段 | 完整 | 有（snippet session 简化） | 部分 |
| 撤销/重做（跨文件统一栈） | `edit_stack.rs` + `undo_redo.rs` | 模型内撤销栈 | 部分（架构边界） |
| 扩展宿主 / LSP 完整 controller | 有 | 无扩展宿主，宿主注入 API | 架构边界 |

### 1.4 命令覆盖差异（rscode 上游 id vs qraft `EditorCommand`）

rscode `editor/commands.rs` + `workbench/editor_commands.rs` 引用 122 个 `editor.*`/`workbench.*` id（含设置项与 workbench 命令）；qraft `EditorCommand` 有 94 个变体。缺失的编辑器命令主要有：

- 多光标：`insertCursorAtEndOfEachLineSelected`、`addCursorsToBottom`、`addCursorsToTop`、`cursorPageUp/Down`（含 Select）、`cursorColumnSelectPageUp/Down`、查找匹配增删光标（`addSelectionToNextFindMatch` 等）。
- 折叠族：`editor.fold` / `editor.unfold` / `*Recursively` / `gotoParentFold` / `gotoPreviousFold` / `gotoNextFold` / `foldLevel1..7` / `foldAllBlockComments` / `foldAllMarkerRegions` / `unfoldAllMarkerRegions` / `foldAllExcept` / `unfoldAllExcept` / `createFoldingRangeFromSelection` / `removeManualFoldingRanges` / `toggleImportFold`（当前仅 `FoldAll`/`UnfoldAll`/`ToggleFold`）。
- 其他：`editor.action.toggleRenderControlCharacter`、`editor.action.selectHighlights`、`editor.action.changeAll`、`editor.action.toggleTabFocusMode`、`editor.action.showContextMenu` 等。

## 2. 本轮对齐范围与边界

**纳入本轮（逐阶段交付）：**

1. 模型对齐：补齐缺失/简化的纯模型模块（`utf16_offsets`、`whitespace`、`section_headers`、`minimap` 布局模型、`multicursor` 缺失命令、`snippet_session`、`view` 增强、`decoration_types` 核心子集、`marker_decorations` 核心子集）。
2. GPUI 组件对齐：光标闪烁/平滑移动、控制字符、boundary 空白语义、section-header sticky scroll、minimap 语法色与装饰填充/滑块、颜色装饰器、链接检测、marker 装饰渲染、括号对引导。
3. 功能覆盖：补齐 §1.4 命令；视图状态持久化折叠与 LRU；查找匹配多光标。
4. 运行时性能：消除每帧 O(文档总行数) 扫描（缩进参考线、sticky 作用域、minimap 采样等），优化行渲染分配与 token 缓存；以基准数据验证热点路径数量级提升。

**不纳入（架构边界或超大工程）：**

- 扩展宿主（exthost）与完整 LSP/rename/peek/diff/merge 编辑器族；这些是 rscode 作为完整 IDE 的组成部分，qraft 作为工具箱组件不承载。
- VS Code 设置系统与 workbench 多窗口布局。

## 3. 执行阶段

| 阶段 | 内容 | 验收 | 提交 |
| --- | --- | --- | --- |
| P0 对比 | 本文件（模块/功能/命令/规模矩阵与结论） | 文档评审、`git status` 干净 | `docs(editor): 落盘 rscode 编辑器全面对比与对齐计划` |
| P1 模型对齐 A | `utf16_offsets`、`whitespace`、`view` 增强、`section_headers` 纯算法、`minimap` 布局/采样/装饰填充、`snippet_session` 补齐 | `cargo test -p qraft-editor` 新增用例全绿；fmt/clippy | `feat(editor): 对齐 rscode 编辑器模型缺失模块` |
| P2 模型对齐 B | `decoration_types` 核心（样式解析/合并/stickiness/内容布局）、`marker_decorations`、`multicursor` 缺失命令、`view_state` 模型 | 同上 | `feat(editor): 补齐富装饰与多光标模型` |
| P3 GPUI 表现力/功能对齐 | 光标闪烁与平滑移动、控制字符、whitespace boundary、section-header sticky、minimap 增强、颜色装饰器、链接、括号引导、命令补齐 | `qraft-editor-gpui` 与 `desktop-gpui` 测试；GPUI 截图/冒烟 | `feat(gpui): 对齐 rscode 编辑器表现力与命令` |
| P4 运行时性能 | 缓存缩进参考线/sticky/section headers/括号匹配；token 行缓存零拷贝；minimap 缓存；基准前后数据（热点路径目标 ≥1000×，其余可测量提升） | 基准脚本/测试输出前后对比；全量测试与门禁 | `perf(gpui): 消除编辑器每帧全量扫描并缓存热路径` |
| P5 收口 | 文档/账本/能力表更新、全量门禁验证 | `cargo fmt/clippy/test`、`check-gpui-*` 门禁全绿 | `docs(gpui): 第 68 轮编辑器对齐验收` |

> 每个阶段独立提交，并以 `--no-ff` 合并回 `main`（用户要求每个大步骤完成后立即提交并合并主分支）。

## 4. 性能基准口径

- 模型层：`cargo test -p qraft-editor --release` 中新增基准型用例输出耗时；对比优化前后同机数据。
- GPUI 层：提供可重复执行的单元性能探针（不计入门禁时间断言，仅输出数据），覆盖 10 万行文档下：
  - 每帧缩进参考线/活动缩进计算；
  - 每帧 sticky 作用域计算；
  - 每帧括号匹配（大嵌套块内光标）；
  - 每帧 minimap 采样与行文本拷贝；
  - 10 万行编辑后的 token 失效与重建。
- 目标：把每帧 O(N) 路径降至 O(可见行) 或 O(1) 缓存命中，热点路径相对旧实现达到 ≥1000×；其他路径给出实测倍率，未达数量级的明确记录实际值。

## 5. 风险与约束

- 不改变已发布数据契约；`qraft-editor` 公开 API 仅做向后兼容扩展。
- 新增移植模块保留 rscode/VS Code 版权头注释，遵守仓库既有 Apache-2.0/MIT 归属约定。
- 每阶段提交前跑对应 crate 的 fmt/clippy/test 与根 workspace 门禁；GPUI 改动附真实测试。


## 6. 执行状态（2026-12-26）

| 阶段 | 状态 | 提交 / 合并 | 说明 |
| --- | --- | --- | --- |
| P0 对比 | 完成 | `7da4d0d1` / `29be9155` | 本文件 |
| P1 模型 A | 完成 | `f94e82a2` / `390e3afd` | `whitespace`、`utf16_offsets`、`section_headers`、`minimap` 布局模型、`view` reveal/滚动条 |
| P2 模型 B | 完成 | `0820df29` / `07b22c11` | `decoration_types`、`snippet_session`、`view_state` |
| P3 GPUI 表现力/功能 | 完成 | `46ca650a` / `e0cd6426` | 光标动画、控制字符、空白语义、吸顶区块标题、minimap 着色/缓存/诊断、颜色字面量色块、15 个新命令 |
| P4 性能 | 完成 | `5214a708` / `20d15d41` | 渲染热路径缓存 + release 探针 |
| P5 收口 | 完成 | 见 `85-round68-verification.md` | 门禁、验收与遗留清单 |

模型覆盖从 16,248 行增至 21,620 行（rscode 模型 31,886 行的 67.8%），测试函数 176 → 241；组件 11,930 → 12,786 行，测试 23 → 38。性能探针实测热点路径（10 万行文档）缩进参考线 4.76ms → 0.18ns、吸顶回退 7.46ms → 11.57ns、括号匹配 626µs → 0.13ns（详见验收文档 §3）。仍未对齐项与边界见验收文档 §4。
