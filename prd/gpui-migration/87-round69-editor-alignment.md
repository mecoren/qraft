# 第 69 轮：rscode 编辑器剩余差距对齐与性能基线（2026-12-26）

> 参考项目：`D:/DevTools/project/refproj/rscode`（RSCode，VS Code 1.151.0 的 Rust/GPUI 移植）
> 本项目：`crates/qraft-editor`（纯模型）+ `apps/desktop-gpui/crates/qraft-editor-gpui`（GPUI 组件）+ `apps/desktop-gpui/src/ui/tools/text_editor`（文本编辑器工作区）
> 基线：`main` @ `8d2e454f`（已包含第 68 轮 `84`/`85` 的全部对齐与补强）
> 范围：仅编辑器；不扩展到壳层 UI、46 个工具或其他壳

## 0. 结论：仍不完全一样

第 68 轮把 qraft 编辑器模型从 16,248 行补到 22,263 行（rscode 编辑器模型 31,886 行的 69.8%），组件 13,968 行，命令 113 个；但对照当前 `main` 源码，仍存在下列真实差距，不能判定「完全一样」：

| 能力 | 当前 qraft | rscode | 状态 |
| --- | --- | --- | --- |
| 只读编辑器 | `CodeEditor::readonly(true)` 在 `render.rs:164` 被丢弃 | 只读阻断编辑/输入/IME/粘贴 | 本轮补齐 |
| 字素 / emoji | 输入/渲染按 char 列切分，未接入 `graphemes` 模型 | `graphemes.rs` + segmenter，光标/删除/渲染按字素 | 本轮补齐 |
| 富装饰 | 支持背景与 `after`；缺 `before` 内联内容、`hidden_text`、完整级联 | `decoration_types.rs` 全量 | 本轮补齐核心子集 |
| marker 装饰 | `markers` / `marker_decorations` 模型已存在，视图未接线 | 行背景、字形槽、overview、minimap、行号槽 | 本轮补齐 |
| 查找选区内范围 | 固定行列快照，编辑后可能失效；替换使用旧匹配 | 编辑跟踪，替换按当前文档重算 | 本轮修复 |
| 注入文本行语法 | `tokenize_display_line` 从空 `ParseState` 重新开始，丢多行上下文 | 注入文本进入既有 tokenize 管线 | 本轮修复 |
| 命令可达性 | 113 个变体，部分无键位/菜单入口 | 命令、键位、菜单统一分发 | 本轮补齐已达变体入口 |
| 吸顶标题 | 工作区自建按模型行计算，纯文本、最多 3 行 | 视图行映射、section headers、语法着色、可交互 | 本轮统一 |
| minimap | 工作区/组件两套路径，启发式条形，采样模型行 | `MinimapLayout` + `MinimapImage`/`CharRenderer` 字形渲染、token 色、装饰填充、滑块 | 本轮对齐 |
| 光标滑动 | 只有闪烁/相位/外观动画 | 80ms 光标位置插值 | 本轮补齐 |
| 视图状态 | 工作区 `WorkspaceViewState` 自管，fold 已兼容；未接 `ViewStates` LRU | `ViewStates` memento + LRU | 本轮迁移 |
| 跨标签撤销 | 每个编辑器模型各自撤销 | `EditStack` 窗口级统一撤销 | 本轮补齐文本撤销（文件操作不做） |
| 扩展宿主 / 完整 LSP / workbench / diff·merge 编辑器族 | 无，宿主注入简化 LSP 能力 | exthost + Bun VS Code 扩展 + 完整 controller | 架构边界，不纳入 |
| 语法引擎 | Syntect + 宿主 semantic tokens | TextMate + tree-sitter(Wasm) + semantic tokens | 架构边界，本轮只修注入行上下文 |
| 完整 BiDi | 无 | 同：RTL 仍按逻辑列，未支持 BiDi 排版 | 与 rscode 同边界 |

## 1. 本轮验收口径

- **功能覆盖**：以上「本轮补齐/修复」项全部接入公开 API 或 GPUI 视图，并有模型/组件/工作区测试；扩展宿主、完整 LSP、diff/merge 编辑器族写入边界，不伪造覆盖。
- **UI 表现力**：字形 minimap、语法着色吸顶标题、富装饰 `before`/隐藏文本、光标滑动；遵守 `reduce_motion`、高对比主题与现有主题 token。
- **性能**：按基准驱动真实倍率验收，不承诺所有指标 1000×。目标是消除编辑/滚动路径上的每帧 O(文档总行数) 工作，并给同机、同构建、预热后的 p50/p95 前后对比；1000× 只可能出现在算法复杂度确实从 O(N) 降到 O(1) 的热路径，且以实测数据为准。
- **数据契约**：`editor-workspace.json` 旧文件必须可恢复；新增字段 `serde(default)`；不改 `config.json` / `history.jsonl` / toolId。
- **合并策略**：每个阶段独立分支实现、本地门禁通过后单行中文 Conventional Commit，`--no-ff` 合并回 `main`；不推送远端。

## 2. 真实性能基线（阶段 1）

旧 `perf_probe.rs` 把「缓存读取」和「全量扫描」混比，且读取分支被优化器消去，0.18ns 不能代表端到端收益。现已重写为只调用真实公开 API、对输出 `black_box`、预热 2 轮、采样多轮 p50/p95 的探针：

```text
cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture
```

环境：Windows x64，AMD Ryzen 5 3600 6-Core，31.9 GB RAM，`--release`，基线 `main` @ `8d2e454f`。

| 场景（完整调用） | 1 万行 | 10 万行 | 100 万行 |
| --- | ---: | ---: | ---: |
| `indent_guides` 全量扫描 p50 / p95 | 117.3 / 118.2 µs | 11.28 / 11.37 ms | 157.3 / 157.3 ms |
| `sticky_scope_headers` p50 / p95 | 4.70 / 4.70 µs | 4.20 / 4.40 µs | 4.40 / 4.40 µs |
| `find_section_headers(region)` p50 / p95 | 98.3 / 104.3 µs | 4.55 / 6.28 ms | 52.64 / 52.64 ms |
| `wrap_line`（≤10 万行）p50 / p95 | 59.15 / 60.25 ms | 447.7 / 448.3 ms | 217.9 / 217.9 ms |
| `find_matches_limited`（`"needle"`，上限 19999）p50 / p95 | 6.73 / 8.21 ms | 20.35 / 44.67 ms | 31.14 / 31.14 ms |
| `matching_bracket`（2000 行块）p50 / p95 | — | 358.1 / 450.3 µs | — |

> 注：`wrap_line` 实测按 10 万行封顶，因此 100 万行档与 10 万行档同规模，数值差异来自测量波动；`sticky_scope_headers` 为从末行向上找到最近外层即停，故与文档规模无关。

基线说明：

1. `indent_guides` 随行数线性增长（10 万行 11ms、100 万行 157ms），任何每次编辑/每帧重算都会突破 16ms 输入预算。
2. `wrap_line` 单行成本远高于预期，10 万行全量 wrap 需约 448ms，是 `wrap_rows` 全量重建的核心热点。
3. `find_section_headers` 每次调用重新编译 region 正则并全量扫描，10 万行约 4.5–6.3ms。
4. 上述只是模型层基线；GPUI 视图层的 `EditorModel` 缓存、overlay 准备、minimap 绘制与工作区 `AnalysisCache` 在阶段 4 接入同一口径的探针。

## 3. 分阶段执行

| 阶段 | 内容 | 验收 |
| --- | --- | --- |
| P1 基线与探针 | 本文件 + 真实 `perf_probe.rs` + 基线数据 | 探针 release 可复现；`cargo test -p qraft-editor` 通过 |
| P2 正确性/模型 | 只读修复、grapheme、富装饰 `before`/隐藏文本、marker 视图、注入行语法、查找选区锚定、命令入口 | 新增模型/组件测试全绿 |
| P3 表现力/交互 | sticky/minimap 统一到视图行、字形 minimap、着色 sticky、80ms 光标插值、`ViewStates` 迁移、`EditStack` 跨标签撤销 | 组件/工作区测试 + 真实进程冒烟 |
| P4 性能 | 增量派生缓存、wrap 行高索引、token 快照共享/增量、overlay 分桶、工作区分析移出渲染线程、前后基准 | 无每帧/每击键 O(N) 路径；p50/p95 对比数据 |
| P5 收口 | 全量门禁、真实进程与性能脚本、`88-round69-verification.md` | 全绿并合并 main |

## 4. 关键复用与约束

- 复用模型：`graphemes.rs`（字素边界）、`decoration_types.rs`（装饰级联与内容盒布局）、`markers.rs` / `marker_decorations.rs`、`minimap.rs`（布局/采样）、`section_headers.rs`、`sticky_scroll.rs`、`view_state.rs`（memento）、`search.rs` / `replace.rs`、`folding.rs`。
- 复用组件：`EditorModel::line_shared` / `line_tokens_shared`、`find.rs` / `find_view.rs`、`overlays.rs`、`syntax.rs` 的 64 行检查点缓存。
- 不引入新工具 id、不改已发布配置/历史；`WorkspaceViewState` 迁移保留旧格式读取测试。
- 富装饰内联内容与 minimap 字形会影响列宽、命中测试与选区映射，必须同时补几何测试与性能对比。
- 后台 tokenize/分析任务必须按文档版本丢弃过期结果，并在切 Tab、关 Tab、隐藏工具时取消。

> 执行结果、真实性能对比与未完成边界见 `88-round69-verification.md`。
