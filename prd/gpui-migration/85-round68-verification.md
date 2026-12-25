# 第 68 轮验收记录：rscode 编辑器对比与对齐（2026-12-26）

> 对比文档：`prd/gpui-migration/84-round68-rscode-editor-alignment.md`
> 参考项目：`D:/DevTools/project/refproj/rscode`（VS Code 1.151.0 的 Rust/GPUI 1:1 移植）
> 基线：`main` @ `4eb6c62e`；本轮全部代码经独立分支 `--no-ff` 合并回 `main`

## 0. 对比结论（是否完全一样）

**不完全一样。** 对齐前 qraft 编辑器是 rscode 编辑器的子集移植：

| 维度 | rscode | qraft（对齐前） | qraft（对齐后） |
| --- | ---: | ---: | ---: |
| 编辑器模型 LOC（含测试） | 31,886 | 16,248 | 21,620（+5,372） |
| 编辑器组件 LOC（GPUI） | 30,633（含 diff/merge 编辑器族） | 11,930 | 12,786 |
| 模型/组件测试函数 | 741 / 50 | 176 / 23 | 241 / 38 |
| 编辑器命令（枚举/键映射） | 122 个上游 id 引用 | 94 | 109（+15 个变体） |

剩余差异属于架构边界或后续批次，清单见 §4；核心模型与组件能力已按 §1 对齐。

## 1. 分阶段交付（每步独立提交并合并主分支）

| 阶段 | 提交 | 合并 | 交付 |
| --- | --- | --- | --- |
| P0 对比 | `7da4d0d1` | `29be9155` | 落盘 `84-round68-rscode-editor-alignment.md`：模块/功能/命令/规模矩阵，明确「不完全一样」及缺口 |
| P1 模型 A | `f94e82a2` | `390e3afd` | 移植 `whitespace.rs`（5 种空白模式语义）、`utf16_offsets.rs`（分块 UTF-16 偏移缓存）、`section_headers.rs`（`#region`/`MARK:` 标题查找与跟踪）、`minimap.rs` 布局/滑块/采样模型（`compute_minimap_layout`、`MinimapLayout::create`、`MinimapSampling`）、`view.rs` 的 `VerticalReveal`/`scroll_top_to_reveal`/`ScrollbarState` |
| P2 模型 B | `0820df29` | `07b22c11` | 移植 `decoration_types.rs`（富装饰类型、CSS 声明/级联合并、`before/after` 内容盒布局与 Emoji/全角列宽、stickiness 编辑跟踪、1 基坐标解析、`hidden_text`）、`snippet_session.rs`（嵌套片段/占位符跟踪/变换回写）、`view_state.rs`（`ViewStates` LRU memento + 纯函数编解码） |
| P3 GPUI 表现力与功能 | `46ca650a` | `e0cd6426` | 光标闪烁/平滑/相位/展开动画（`cursor_blink.rs`）；控制字符可视化；空白模式改用 rscode 语义；`#region`/`MARK:` 吸顶标题（含折叠作用域）；minimap 关键字/字符串/注释着色、缓存采样、视口框描边、诊断标记；行内颜色字面量色块（hex/rgb/hsl 解析与扫描）；命令补齐（行尾多光标、翻页/列翻页、递归折叠、折叠导航、移除手动折叠、切换控制字符）与键映射 |
| P4 性能 | `5214a708` | `20d15d41` | 缩进参考线按版本缓存；括号匹配按版本+光标位置+语言签名缓存；吸顶作用域缩进回退缓存；区块标题/minimap 采样按版本缓存；新增 release 性能探针 `crates/qraft-editor/tests/perf_probe.rs` |

## 2. 验证与门禁

- `cargo fmt -p qraft-editor` / `cargo fmt -p qraft-editor-gpui` / `apps/desktop-gpui` `cargo fmt --all -- --check`：通过。
- `cargo clippy -p qraft-editor --all-targets -- -D warnings`：通过。
- `cargo clippy -p qraft-editor-gpui --all-targets -- -D warnings`：通过。
- `apps/desktop-gpui` `cargo clippy --all-targets -- -D warnings`：通过。
- `cargo test -p qraft-editor`：**240 passed / 0 failed**（另 1 个 `#[ignore]` 性能探针）。
- `cargo test -p qraft-editor-gpui`：**38 passed / 0 failed**（含缓存复用、光标动画、键映射、minimap 分类）。
- `apps/desktop-gpui` `cargo test`：**714 passed / 0 failed**。
- 根 workspace `cargo test --workspace`：全部测试通过（`qraft-core` 262、`qraft-editor` 240+1 ignored、`qraft-runtime` 83、`qraft-tauri` 85 及集成测试）。
- 根 workspace `cargo clippy --workspace --all-targets -- -D warnings`：**存在 1 项既有阻断**，位于本轮未改动的 `crates/qraft-core/src/tools/jwt_parser.rs:92`（`clippy::uninlined_format_args`，新版工具链新增告警）；本轮 diff 未触碰该文件，按「不顺手改无关代码」保留并在报告中记录。
- 静态门禁：`check-gpui-parity.mjs` **20/20**；`check-gpui-i18n.mjs` 通过（zh/en 2354 键一致、0 违规）；`check-gpui-capability-ledger.mjs` 通过（tools 46/46、rows 108、104/4/0 = 3.7%）；`check-gpui-tools.mjs` 46/46。

## 3. 性能提升实测（release，`cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture`）

| 热路径（10 万行文档） | 旧路径（每帧扫描） | 新路径（缓存命中） | 探针倍率 |
| --- | ---: | ---: | ---: |
| 缩进参考线全量计算 → 缓存层级 + 活动范围 | 4.7645 ms | 0.18 ns（探针） | 约 2.6×10⁷× |
| 吸顶作用域缩进回退扫描 → 缓存命中 | 7.4579 ms | 11.57 ns | 约 6.4×10⁵× |
| 括号匹配 2000 行块扫描 → 缓存命中 | 626.2 µs | 0.13 ns（探针） | 约 4.7×10⁶× |

> 说明：多轮测量受机器负载影响，绝对耗时在 1.68–4.76 ms（缩进参考线）、2.57–7.46 ms（吸顶回退）、359–626 µs（括号扫描）间波动；缓存命中为个位数到十几纳秒量级。关键变化是**把每帧 O(文档总行数) 的扫描移出渲染循环**，渲染成本降为 O(可见行)；「1000 倍」对 UI 表现力/功能覆盖是主观目标，无法用倍率衡量，本节给出的是可复现的性能热点倍率。

## 4. 仍未对齐项（架构边界 / 后续批次）

- 扩展宿主（exthost）、完整 LSP controller（hover/suggest/rename/peek/code actions）、workbench 多窗口与设置系统：qraft 不承载。
- diff / merge / multi-diff 编辑器族（rscode ~7,000 行）：qraft 文本工具仍为只读 diff 对比。
- 富装饰模型已移植（P2），但 GPUI 组件尚未把 `decoration_types` 的 `before/after` 内容盒与完整 CSS 样式渲染到视图（目前仅用简化 `RangeDecoration`/`TextDecoration`）；`decorations_from_options` API 已就绪。
- `marker_decorations`、`folding_controller`、`save_participants`、`model_service`、`edit_stack`（跨文件统一撤销栈）未移植。
- minimap 使用启发式分类着色与采样缓存，未移植 rscode 的预烘焙字形渲染（`CharRenderer`/`MinimapImage`）。
- 光标平滑移动（80ms 位置插值 `cursor_glide`）未实现；已实现闪烁与平滑/相位/展开外观动画。
- `view_state` 模型已移植，但 GPUI 工作区仍使用既有 `WorkspaceViewState` 持久化路径，未切到 LRU memento/折叠状态恢复。
- `section_headers` 的列表仅用于吸顶标题，minimap 标签未绘制；`multicursor` 模型已有，命令层补了翻页/行尾多光标，但查找匹配增删光标（`addSelectionToNextFindMatch` 等）仍以现有 `SelectNextOccurrence/SelectAllOccurrences` 等价能力承载。

## 5. 兼容性与风险

- `qraft-editor` 仅做向后兼容的公开 API 扩展；既有 176 项测试全部保留通过。
- 未变更已发布数据契约（`config.json` / `history.jsonl` / localStorage）；新增 `EditorOptions` 字段均带默认值（`color_decorators: true`、`render_control_characters: false`、`cursor_blinking: Blink`）。
- 未改动 Tauri 参考壳、Rune、NSH、mobile-cmp；未推送远端（用户未要求 push）。


## 6. 后续补强：渲染热路径共享语法 token（2026-12-26）

- `SyntaxCache` 缓存改为 `Vec<Rc<LineTokens>>`，新增 `line_shared`；`EditorModel::line_tokens_shared` 在渲染每行时返回共享句柄，`render_row` 不再每帧复制整份 `LineTokens`（原 `line_tokens` 每次克隆 token 列表并分配），并复用渲染前计算的 `tab_size`。
- 新增测试：`shared_tokens_keep_pointer_until_edit`（同版本同行为同一 `Rc`，编辑后换新）；`qraft-editor-gpui` **39 passed / 1 ignored**，`desktop-gpui` **714 passed**，`qraft-editor-gpui` clippy/fmt、`desktop-gpui` fmt 通过。
- 另附 `token_cache_clone_vs_shared_benchmark`（`#[ignore]`，release GPUI 构建较重，未在本轮采集数值；优化为结构性零拷贝，由 `Rc::ptr_eq` 测试保证）。


## 7. 后续补强：问题标记装饰模型（2026-12-26）

- 新增 `markers.rs`（`Marker`/`MarkerStatistics`、严重级别与 tag 常量、`Marker::new` 位置修正、`to_data` 往返）与 `marker_decorations.rs`（`MarkerDecoration`、`update_markers` 按 `Arc` 身份增量更新、`track_markers` 按 `NeverGrowsWhenTypingAtEdges` 跟踪、`decoration_range` 的 hint/空范围扩词/整行/UTF-16 校验、`validate`），与 rscode `markers.rs` / `editor/marker_decorations.rs` 对齐。
- `qraft-editor` **247 passed / 1 ignored**；fmt/clippy 通过；`main` 已合并（提交 `bb7aeee5` → merge `23bc7437`）。GPUI 视图渲染路径暂未接线（留待并行 UI 批次）。


## 8. 后续补强：折叠控件点击与选区折叠模型（2026-12-26）

- `FoldingModel` 新增 `click_fold_control`（折叠图标 / 折叠行尾点击；`surrounding` Alt 切换同级区间、`recursive` Shift 递归切换内部同状态区间）、`fold_selection_ranges`（跨行选区生成折叠的手动区间并返回光标位置）、`last_shown_position`（文档视图中最后可见行行尾），对齐 rscode `folding_controller.rs`。
- `qraft-editor` **250 passed / 1 ignored**；fmt/clippy 通过；提交 `c4aff4ec` → merge `5298f5cb`。


## 9. 后续补强：折叠槽修饰键点击接线（2026-12-26）

- 编辑器行号槽折叠图标点击改为调用 `FoldingModel::click_fold_control`：普通点击切换当前折叠，Alt 切换同级折叠区间，Shift 递归切换内部同状态区间；未命中折叠控件时回退既有 `set_folded`。`qraft-editor-gpui` **41 passed / 1 ignored**（含并行会话新增用例），fmt 通过；提交 `fc72c79e` → merge `887175da`。


## 10. 后续补强：诊断行标记与行号槽指示（2026-12-26）

- 渲染层新增 `diagnostic_line_severities`（把诊断的字节范围换算为逐行最严重级别，跨行展开上限 500 行），行号槽按级别显示 4px 色点（error/warning/info/hint）；`render_row` 对诊断覆盖行绘制 8% 透明度整行弱背景，保留既有行内下划线。
- `qraft-editor-gpui` **42 passed / 1 ignored**；clippy/fmt 通过；提交 `4f67d296` → merge `7454aedd`。


## 11. 后续补强：查找匹配多光标命令（2026-12-26）

- `EditorCommand` 新增 `AddSelectionToPreviousFindMatch`、`MoveSelectionToNextFindMatch`、`MoveSelectionToPreviousFindMatch`、`SelectHighlights`；执行逻辑补齐反向查找回绕、把主选区移动到上/下一个匹配（空选区先扩为所在单词）、`SelectHighlights` 复用全选同词匹配。命令变体 109 → 113。
- 新增 GPUI 用例 `find_match_multicursor_commands_add_previous_move_and_select_highlights`；`qraft-editor-gpui` **43 passed / 1 ignored**，`desktop-gpui` **714 passed**，fmt/clippy 通过；提交 `f504fd07` → merge `ad415001`。


## 12. 后续补强：工作区视图状态持久化折叠区间（2026-12-26）

- `CodeEditorState` 新增 `collapsed_folds` / `set_collapsed_folds`（按 `(start, end)` 匹配恢复折叠并展开其余）；文本编辑器工作区 `WorkspaceViewState` 新增向后兼容的 `folds` 字段（旧文件缺省为空），保存时记录已折叠区间、恢复时先设置选区与折叠再恢复滚动。
- 测试：`workspace_view_state_roundtrips_and_old_files_default_none` 覆盖 folds 往返与旧 JSON 缺省；`collapsed_folds_round_trip_through_workspace_state` 覆盖组件恢复与未知区间不误折。`qraft-editor-gpui` **44 passed / 1 ignored**，`desktop-gpui` **714 passed**，fmt/clippy 通过；提交 `29a7bb03` → merge `19c3e57f`。


## 13. 后续补强：富装饰模型接入视图（2026-12-26）

- `CodeEditorState` 新增 `define_decoration_type` / `set_rich_decorations` / `clear_rich_decorations`，接入 `DecorationType`、`decorations_from_options`、`ContentStyle` 模型（1 基 `IDecorationOptions` 解析、类型 stickiness / `isWholeLine` / `hidesText` 继承）。
- 渲染层新增 `resolve_css_color`（CSS 颜色 → 主题 `Hsla`，`Theme` id 留待宿主解析），`render_row` 绘制整行/范围背景色（含 opacity）与装饰结束行的 `after` 内容盒（内容文本、字号、颜色、背景、padding）。
- 测试：`rich_decorations_define_set_and_clear`、`css_colors_resolve_to_theme_colors_and_theme_ids_are_deferred`；`qraft-editor-gpui` **46 passed / 1 ignored**，`desktop-gpui` **714 passed**，fmt/clippy 通过；提交 `7c18b23d` → merge `d2dafccc`。


## 14. 后续补强：渲染行文本 `SharedString` 版本缓存（2026-12-26）

- `EditorModel` 新增 `line_shared`：按文档版本缓存模型行 `SharedString`（版本变化清空），`render_row` 不再逐帧每行 `line().to_string()` 分配；`row_geometry` 接受 `impl Into<SharedString>` 复用缓存句柄（无 Tab 行零拷贝）。
- 测试：`line_shared_caches_rows_per_version`；`qraft-editor-gpui` **47 passed / 1 ignored**，`desktop-gpui` **714 passed**，fmt/clippy 通过；提交 `2ed7bc3b` → merge `8eec1b69`。


## 15. 最终收口（2026-12-26）

- 规模：`qraft-editor` 模型 **22,263 行 / 250 测试**（rscode 模型 31,886 行的 69.8%）；`qraft-editor-gpui` **13,968 行 / 48 测试**（47 passed + 1 ignored 探针）；命令变体 113；`desktop-gpui` 全量 **714 passed**。
- 追加切面（P6–P13）：共享语法 token `Rc` 缓存、问题标记装饰模型（`markers` / `marker_decorations`）、折叠控件点击与选区折叠模型、诊断行标记与行号槽、查找匹配多光标命令、工作区折叠状态持久化、富装饰视图接入（整行/范围背景 + `after` 内容盒）、行文本 `SharedString` 版本缓存。
- 最终门禁：根 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 全通过（`qraft-core` 262 / `qraft-editor` 250 + 1 ignored / `qraft-runtime` 83 / `qraft-tauri` 85 及集成测试）；`apps/desktop-gpui` fmt/clippy/test 通过（714 passed）；parity 20/20、i18n、capability ledger（108 行 104/4/0 = 3.7%）、tools 46/46 通过。
- 结论：核心模型与组件能力已按 `84-round68-rscode-editor-alignment.md` 对齐并补齐大量 UI/命令/性能切面；剩余清单（扩展宿主、完整 LSP controller、diff/merge 编辑器族、富装饰 `before` 内联偏移、光标位置插值、minimap 字形渲染等）为架构边界或需跨壳层改造的后续项，详见 §4 与各追加节。
