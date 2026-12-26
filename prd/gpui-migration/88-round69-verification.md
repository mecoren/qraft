# 第 69 轮验收记录：rscode 编辑器剩余对齐与性能优化（2026-12-26）

> 计划与基线：`87-round69-editor-alignment.md`
> 基线：`main` @ `8d2e454f`；全部代码改动经独立分支 `--no-ff` 合并回 `main`，未推送远端

## 0. 结论：比第 68 轮更接近，但仍不是「完全一样」

本轮补齐了只读、字素命中、富装饰 `before`/隐藏文本、marker 视图接线、查找选区锚定、注入行语法上下文、命令入口、工作区 minimap/吸顶标题统一、光标平滑插值等缺口，并做了折行/缩进核心热路径优化。以下仍明确未完成，不能宣称与 rscode 完全一致：

- **未移植预烘焙字形 minimap**（rscode `CharRenderer` / `MinimapImage`）：当前 minimap 已统一到编辑器组件、按视图行采样，并绘制语法启发式色条、诊断/选区/查找标记与区块刻线。
- **未迁移 `ViewStates` LRU memento**：工作区仍使用兼容旧格式的 `WorkspaceViewState`（已含折叠往返）；rscode 的 `edit_stack` 跨标签统一撤销未移植。
- **富装饰为渲染子集**：`before` 内容盒按起始列叠加绘制但不推动后续文本布局（未改列宽/命中映射）；`hidden_text` 只覆盖单行或整行范围，跨行隐藏未做；markers 只接入行弱背景与行号槽严重级别圆点，未接入 overview/minimap 专属标记。
- 扩展宿主、完整 LSP/rename/peek、diff/merge 编辑器族、TextMate/tree-sitter 引擎替换仍属架构边界。
- 新命令入口只补了 `Shift+Alt+I`（每行尾加光标）与 `Alt+F3`（选中高亮）；其余仍由宿主 API 调用。

## 1. 分阶段交付（每步独立提交并合并主分支）

| 阶段 | 提交 | 合并 | 交付 |
| --- | --- | --- | --- |
| P1 基线与探针 | `1839e5e4` | `6261ba57` | 落盘 `87` 差距矩阵；重写 `perf_probe.rs` 为真实 API + `black_box` + 预热 + p50/p95 探针，记录基线 |
| P2 正确性与渲染缺口 | `17eb5d8d` | `89913e9a` | 修复 `CodeEditor::readonly(true)` 失效；鼠标命中/可见列改用 grapheme 模型；富装饰 `before`/`hidden_text`/级联渲染；markers 模型接线、行弱背景、行号槽圆点与编辑跟踪；带注入文本行沿用模型行语法上下文；查找选区内范围改为字节锚定随编辑跟踪、替换按最新文档重算；补 `Shift+Alt+I`/`Alt+F3` 映射与测试 |
| P3 表现力与视图行对齐 | `c9069d7b` | `c8fc9dfe` | 工作区删除自建 sticky/minimap，统一使用编辑器组件；minimap 按折叠/软换行后的视图行采样、缓存键含视图行数与折叠签名、补诊断/选区/查找标记与区块刻线；吸顶标题改为语法着色、可点击跳转；新增 80ms 光标平滑插值（`reduce_motion` 时关闭、跨行/文档变更落位） |
| P4 热路径优化 | `ac2663c0` | `e20229a2` | `wrap_line` 常见可打印 ASCII 短行零分配快路径；`indent_guides` 改字节扫描；折行行缓存共享 `Rc` 段范围；单行编辑只增量更新该模型行的视图行；工作区诊断缓存不再触发完整 `analyze`（minimap/blocks），括号着色只扫描括号；诊断/语义/Unicode 注入保留 |

## 2. 性能实测（release，本机同环境）

```text
cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture
```

环境：Windows x64，AMD Ryzen 5 3600 6-Core，31.9 GB RAM。基线 `8d2e454f` → 最终 `e20229a2`。多轮测量受机器负载影响，下表取 p50（并给同轮 p95 参考）：

| 完整路径 | 基线 10 万行 p50 | 最终 10 万行 p50 / p95 | 倍率 | 说明 |
| --- | ---: | ---: | ---: | --- |
| `wrap_line`（≤10 万行全部） | 447.7 ms | 9.286 ms / 9.358 ms | **≈48×** | ASCII 可打印且不超宽时零分配返回；10 万行仍非逐行帧路径 |
| `indent_guides` 全量扫描 | 11.28 ms | 0.601 ms / 0.994 ms | **≈18.8×** | 字节扫描 + 提前结束；100 万行 157.3 ms → 34.56 ms（≈4.6×） |
| `find_section_headers(region)` | 4.55 ms | 0.619 ms / 0.635 ms | **≈7.35×** | 100 万行 52.64 ms → 20.27 ms（≈2.6×） |
| `find_matches_limited` | 20.35 ms | 7.267 ms / 7.454 ms | 未优化路径 | 本轮未改动该算法，不宣称收益（差异来自测量波动） |
| `sticky_scope_headers` | 4.20 µs | 2.70 µs / 3.20 µs | 噪声范围 | 仅从末行向上找到最近外层即停 |
| `matching_bracket`（2000 行块） | 358.1 µs | 371.2 µs / 564.5 µs | 未优化 | 保留现有能力 |

补充说明：

- 「1000 倍」按用户确认的基准驱动口径验收，未按字面达成：本轮实测最高提升约 **48×**（折行全量路径），其余为 7–19× 或未改路径；所有倍率均来自同一探针、同一机器、release 构建、预热 + 多轮 p50/p95，不是把缓存标量读取与全量扫描混比。
- 工作区单行编辑不再全量重建视图行（`wrap_rows_incrementally_updates_single_line_edits` 覆盖软换行增加段数与换行回退全量重建）；该路径未单独采集 release 端到端帧耗时，需在真机性能脚本中继续观测。
- 工作区每帧在单行编辑后的诊断/括号着色仍同步执行（已去掉无用的 minimap/blocks 全量分析），尚未彻底改为后台去抖任务；这是后续性能批次的首要项。

## 3. 验证与门禁

- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 全部通过；`qraft-editor` 250 passed + 1 ignored（探针）。
- 桌面壳：`apps/desktop-gpui` `cargo fmt --all -- --check`、`cargo clippy -p qraft-gpui -p qraft-editor-gpui --all-targets -- -D warnings`、`cargo test -p qraft-editor-gpui`（54 passed + 1 ignored）、`cargo test -p qraft-gpui`（714 passed）全部通过。
- 静态门禁：`check-gpui-parity.mjs` 20/20；`check-gpui-i18n.mjs`（zh/en 2354 键一致）；`check-gpui-tools.mjs` 46/46；`check-gpui-capability-ledger.mjs`（108 行 104/4/0）；`check-gpui-budgets.mjs`；i18n/theme/catalog/search/about 生成物 `--check` 全部一致。
- 真实进程冒烟：debug 构建以 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`、隔离 `QRAFT_GPUI_PREFS`、`QRAFT_GPUI_TOOL=text_editor` 启动，成功创建主窗口后正常退出；未提交截图，未运行 release 安装包/外部 perf 脚本。

## 4. 兼容性与边界

- 未改 toolId、`config.json`、`history.jsonl` 契约；`WorkspaceViewState` 的旧格式读取测试仍通过。
- `CodeEditor::readonly(true)` 现真正阻断输入、IME、粘贴与编辑命令；只读工具仍可滚动/选择/复制。
- marker 装饰的位置使用简单标识符扩词实现，未替换词分类器；仅影响 hint/空范围扩词的极端边界。
- 工作区仍保留 `EditorAnalysis` 的离线分析模型与测试（`cfg(test)`），不再在每次编辑的渲染/诊断路径上运行完整 `analyze`。
- 未新增网络访问、遥测或扩展宿主；未触碰 Tauri/Rune/NSH/mobile-cmp。
