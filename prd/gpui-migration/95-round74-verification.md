# 第 74 轮验收记录：desktop-gpui 三阶段功能/UI/性能交付（2026-12-27）

> 计划：`94-round74-full-pipeline-plan.md`
> 基线：`main` @ `c51c0dc2`（同步 `origin/main` 后）；最终 `main` @ `2c92dab7`
> 技术栈：`gpui-kit 1.1.0`（crates.io 最新，2026-12-21）/ `gpui 0.3.0`（最新，2026-12-09）/ `gpui-fast 0.1.24` 锁版未变
> 参考：功能与 46 工具基准 `apps/desktop-tauri`（冻结）；编辑器工艺 `rscode`；视觉令牌、动效与性能纪律 `Arke` / `Argus`

## 1. 结论

三阶段全部完成并逐阶段合并推送 `main`：

- 阶段一关闭第 73 轮遗留的功能项：邮箱/`mailto:` 链接、补全加载/空/过期态、后台分析 120ms 去抖定时器级测试；并修复两个真实缺陷——后台分词回写重入崩溃、渲染期同步诊断绕过异步分析阻塞大文档。
- 阶段二统一补全/悬停浮层视觉（8px 圆角、6px 模糊投影、选中指示条、视口夹取），minimap 从启发式单色升级为逐语法 token 主题配色；明暗主题实机截图走查通过。
- 阶段三用帧探针驱动消除热路径：overview/minimap 查找标记桶缓存、`view_row_of` 二分、吸顶标题延迟扫描、按需缩进参考线、语法前缀保留与后缀复用、minimap 标记桶按桶数分桶缓存。全部 6 项帧探针预算通过（含此前未过的查找 42ms、富装饰 8.4ms）。

## 2. 分阶段提交

| 阶段 | 提交 | 合并 | 交付 |
| --- | --- | --- | --- |
| 计划 | `d241afbd` | `3c489aed` | 第 74 轮三阶段计划落盘 |
| 阶段一 功能对齐 | `3dac7cb2` | `36aea887` | 分词回写重入修复、邮箱/`mailto:` 链接、补全加载/空/过期态、大文档后台分析定时器测试、门禁 lint 修复 |
| 阶段二 UI 优化 | `d1d449f2` | `cb2911ea` | 补全/悬停浮层打磨、minimap 逐 token 主题配色、明暗主题实走查 |
| 阶段三 性能优化 | `ca08513b` | `d1469cba` | 查找/标记桶缓存、二分视图行定位、延迟吸顶扫描、按需缩进、语法前缀保留与后缀复用 |
| 收口 | 见 `main` | `2c92dab7`（含远端并发提交合并） | 验收文档、性能基线与账本 |

## 3. 阶段一交付与验证

| 节点 | 交付 | 验证 |
| --- | --- | --- |
| F1.1 分词回写重入 | `maybe_schedule_tokenize` 回写跳过自身视图，仅通知其它共享视图 | 新增回归 `background_tokenize_completion_does_not_reenter_current_view`；修复前 `frame_probe` 滚动用例在 `entity_map.rs` 重入 panic，修复后通过 |
| F1.2 邮箱链接 | `qraft_editor::links` 识别裸邮箱与 `mailto:`（剥离尾标点/括号、URL 内 `@` 不误报、重叠跳过），`Link::open_target()` 输出 `mailto:`；`boot::link` 白名单仅额外放行合法 `mailto:` | `qraft-editor` 链接单测 7 passed；组件链接交互测试（URL 与邮箱）；`boot::link` 白名单单测（非法 scheme/含控制字符拒绝） |
| F1.3 补全状态 | `CompletionPopup.loading`、请求代次丢弃过期响应；`CompletionLabels` 宿主 zh/en 本地化（`completion_loading` / `completion_empty`）；加载/空态可稳定查询 | 新增异步 provider 测试：加载态→候选→空态→关闭后过期响应丢弃；i18n 门禁 2356 键一致 |
| F1.4 后台分析去抖 | 大文档渲染期 `cached_diagnostics` 不再同步扫描，保持旧缓存等待后台回写；大文档刷新统一转入 `schedule_analysis` | 新增 2 条 `advance_clock` 定时器测试：100ms 不回写 / 130ms 回写诊断；替换旧任务仅回写最新合法文档；关闭 Tab 丢弃结果；不依赖真实 sleep |
| 门禁修复 | `office_layout` clippy（const fn / `map_or_else` / 字符数组）、`office_editor` `map_or`、`settings.rs` 既有 rustfmt 差异 | GPUI `clippy --all-targets -D warnings` 通过 |

## 4. 阶段二交付与验证

- 补全浮层：`r=8`、边框、`4px/8px` 投影、`occlude()`、选中项主色指示条与低透明背景；加载/空态左侧状态条；按候选行数与文档段数估算高度并夹取视口；文档最多 6 行 / 120px，外层最大高度 360px，避免此前 8 行候选 + 文档被截断。
- 悬停浮层：同步 `r=8` / 边框 / 投影 / `occlude()`，按 10 行封顶（220px）估算高度并夹取，新增稳定 id `editor-hover-popup`。
- Minimap 逐 token 配色：采样行使用 `line_tokens_shared` 的 `TokenKind`，颜色复用 `token_highlight` 并合成到当前主题背景（明暗主题自动可读）；背景分词首次完成后通过 `tokens_ready_once` 触发一次升级缓存，普通编辑不反复冲掉 minimap 缓存，不破坏 120ms 编辑去抖。
- 组件测试：`completion_popup_shows_loading_items_and_empty_state`（含浮层边界断言）、`hover_popup_clamps_to_viewport_and_exposes_stable_id`、`minimap_token_runs_follow_syntax_boundaries`。
- 实机走查（隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`、临时 prefs、debug 构建）：明/暗主题打开含 Rust 语法/查找栏的文档窗口（1200×800），确认浮层投影/边框、查找栏无遮挡、minimap 多语法色可见；截图仅留本地 `dist/visual/round74/editor-tokens-{light,dark}.png`，不入库。

## 5. 阶段三性能实测（`probe` profile，1200×800，同机）

命令：

```text
cd apps/desktop-gpui
cargo test --profile probe -p qraft-editor-gpui --test frame_probe --offline -- --ignored --nocapture --test-threads=1
```

本轮基线（改动前，同机；滚动用例同时暴露后台分词回写重入 panic）：

| 场景 | 基线 median / p95（ms） | 最终 median / p95（ms） | 预算 | 结论 |
| --- | ---: | ---: | ---: | --- |
| 普通滚动 10k 行 | 2.692 / 3.591 | 2.367 / 3.199 | p95+p99 < 8 | 通过 |
| 普通滚动 100k 行 | 2.837 / 3.916 | 2.245 / 3.038 | p95+p99 < 8 | 通过 |
| CJK 长行滚动 100k 行 | 2.039 / 2.875（存在重入 panic 风险） | 1.791 / 2.344 | p95+p99 < 8 | 通过 |
| 富装饰 + minimap + 吸顶滚动 100k 行 | 9.826 / 12.745 | 3.592 / 4.354 | p95+p99 < 8 | 通过（p95 约 2.9×） |
| 键入 100 次（100k 行，minimap + 吸顶） | 13.835 / 15.006 | 6.943 / 7.942 | p95 < 16 | 通过（p95 约 1.9×） |
| 查找栏 96 次输入（100k 行） | 35.974 / 49.984 | 4.433 / 10.173 | p95 < 16 | 通过（p95 约 4.9×） |
| minimap 缓存重建 60 次编辑（100k 行） | 8.820 / 11.310 | 6.092 / 7.253 | p95 < 16 | 通过（p95 约 1.6×） |

根因与修复：

1. **查找绘制 42–50ms**：`render_overview_ruler` / `render_minimap` 在查找打开时每帧遍历 `take(2000)` 匹配，minimap 还对每条调用线性 `view_row_of`。改为 `FindState.revision` + 当前项 + 视图行数 + 折叠代次 + 折行宽度驱动的查找标记桶缓存（不同桶数各自缓存），并用二分 `view_row_index` 定位折行段。
2. **富装饰滚动 8–13ms**：`minimap_marks` 单槽缓存被 overview（约 800 行桶）与 minimap（约 266 行桶）每帧交替冲刷，反复遍历 10 万诊断 + 10 万 marker。改为按桶数分桶的 `HashMap` 缓存，同代次共享。
3. **键入 15ms**：`render_editor` 每次编辑同步重建 10 万行 `indent_guides`；改为 `active_indent_guide_for_lines` 按光标附近按需解析（与预计算表全量对照单测一致）。同时 `active_indent_guide` 去抖期沿用旧吸顶标题缓存，语法缓存失效保留编辑行前缀并在解析状态收敛后复用旧后缀（后台分词结果同时携带逐行解析状态供后缀复用）。
4. **minimap 重建回退 21ms**：后台分词完成时清空 minimap 缓存导致首次重建后缓存为空、去抖条件失效而逐帧重建。改用 `tokens_ready_once` 作为缓存键的一次性升级标志，普通编辑不重复清缓存。

未使用「缓存读取 vs 全量扫描」式虚高倍率；上表均为完整帧路径实测。

第二轮复跑（同一 `probe` 命令，6/6 通过，2026-12-27 07:16 左右）：普通滚动 10k median 2.076 / p95 2.807；100k median 1.849 / p95 2.694；CJK median 1.365 / p95 2.058；富装饰 median 3.919 / p95 4.379；键入 median 5.691 / p95 7.973；查找 median 2.922 / p95 8.313；minimap 重建 median 4.635 / p95 6.939（均为 ms）。两轮均无重入 panic，全部预算通过。

## 6. 全量门禁与生产交付

- 根 workspace：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过；`cargo test --workspace --locked` **720 passed / 0 failed / 2 ignored**（含新增 `qraft-editor` 懒缩进对照测试）。
- GPUI workspace：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过（测试内 `assert_is_empty` 告警已由 `7bea8d60` / merge `1d75cf02` 收口）；`cargo test --locked` **719 passed / 0 failed ×2**（32.75s / 31.32s）；`cargo test --workspace --locked` 额外验证成员包 `qraft-editor-gpui` **68 passed / 2 ignored**、`frame_probe` 1 passed / 6 ignored。
- 静态门禁：`check-gpui-parity` **20/20**；`check-gpui-tools` **46/46**；`check-gpui-i18n`（zh/en 2356 键、0 违规）；`check-gpui-capability-ledger`（46/46，108 行，104 实现/4 降级/0 砍掉，3.7%）；`check-gpui-ledger --strict` 通过；theme/i18n/catalog/about/search/regex 生成物 `--check` 全部一致。
- Release 构建：`cd apps/desktop-gpui && cargo build --release --locked --bin qraft-gpui` 成功，**27m16s**；产物 `target/release/qraft-gpui.exe` **76,106,240 B（76.11 MB）**，低于 90 MB 门禁预算（目标值 60 MB 未达，属非门禁目标）。
- 便携包：`node scripts/package-gpui-portable.mjs` 产出 `dist/gpui-portable-v0.3.8.zip` **28,277,072 B（28.28 MB）**，sha256 `1026cb5a952382ade68d0851c3b6cf86bef9c7d2dcaf8956a28980f94655f4aa`；低于 32 MB 门禁预算（目标值 26 MB 未达，属非门禁目标）。
- 冒烟：隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 prefs，`scripts/gpui-smoke.ps1 -Exe ... -TimeoutSeconds 12` → **TOTAL 46 FAIL 0**（46 个目录工具全部启动并创建主窗口）。
- Release 运行时测量（`scripts/gpui-perf.ps1 -Rounds 3 -IdleSeconds 3`）：external 503 / 345 / 350 ms，中位 **350 ms**；first-frame 202 / 222 / 224 ms，中位 **222 ms**；RSS 69.0 / 67.8 / 67.9 MB，中位 **67.9 MB**；空闲 CPU 0.52 / 0 / 0%，中位 **0%**。`check-gpui-budgets.mjs --exe ... --zip ... --metrics dist/gpui-perf-round74.json --strict` → exe 76.11/90、zip 28.28/32、startup 222/550、RSS 67.9/100、idleCpu 0/1 全过。
- 帧探针两轮：均为 **6 passed / 0 failed**（详见 §5 两轮数据）。

## 7. 边界与遗留

- Tauri 参考壳、Rune、NSH、mobile-cmp 功能代码未改动；仅共享 `apps/desktop-tauri/src/i18n/locales/tools/text_editor.{zh,en}.json` 源新增 2 个补全文案并重建 GPUI 生成表。
- `exthost` / 完整 LSP / diff·merge / Terminal / tree-sitter / BiDi 仍是架构边界；本轮不宣称覆盖。
- 本机为 Windows 11 x64；Linux/macOS 由 CI 三平台矩阵覆盖，本机无真机证据。
- `mailto:` 仅允许通过 `is_valid_mailto` 的裸邮箱目标，仍拒绝 `file:`、`javascript:`、带查询/控制字符等输入；不改 HTTP(S) 既有语义。
- exe/zip 满足门禁预算但未达到非门禁目标值（60 MB / 26 MB）；本轮未调整 release profile 与依赖集合。
- 未重建 NSIS 安装器（本轮仅验证 release exe、便携 zip、预算与冒烟；安装器契约由静态门禁与 CI 流水线覆盖）。
- 本地截图、探针日志、构建产物未入库（`dist/` 已忽略）。
