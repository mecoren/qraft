# 第 73 轮验收记录：rscode 编辑器对齐、UI 表现力与帧预算优化（2026-12-27）

> 计划与基线：`92-round73-rscode-editor-parity-audit.md`
> 参考：`rscode` @ `c1f17b1d733`；起点 `main` @ `c8f7a693`
> 交付方式：每阶段独立分支提交后 `--no-ff` 合并回 `main`，未推送远端

## 1. 结论

**仍不是与 rscode「完全一样」**：扩展宿主、完整 LSP、diff/merge 编辑器族、终端与 TextMate/tree-sitter 引擎替换仍是架构边界。本轮在范围内关闭了内联富装饰布局、链接交互、minimap 字形、补全/悬停浮层、IME 会话撤销等真实差距，并用帧探针驱动消除了多条数量级热点。

**性能结果诚实结论：** 1000× 只在真实达到的路径上成立（富装饰滚动 p95 约 375×）；键入、minimap 重建达到 14–28× 并进入预算附近；查找与部分滚动仍超预算，未宣称达标。

## 2. 分阶段提交

| 阶段 | 提交 | 合并 | 交付 |
| --- | --- | --- | --- |
| S0 审计 | `a97e8f9a` | `13a645ee` | 差异矩阵、范围与帧预算定义 |
| S1 帧探针 | `59d8dc73` | `63ff197f` | `frame_probe.rs`（滚动/非 ASCII/富装饰/键入/查找/minimap 重建）、`probe` profile、基线 |
| S2 功能对齐 | `9065b814` | `623f2315` | 非整行 `before` 共享 inline geometry（文本分段、选区/光标/命中/IME 统一偏移）；链接状态机 + 修饰键下划线 + Ctrl/Cmd 单击宿主打开；`Fold` / `Unfold` 命令与 `Ctrl+Shift+[` / `]` |
| S3 UI 表现力 | `a9d8b0fc` | `b0585b61` | 移植 rscode 预烘焙 `CharRenderer` 字形表（scale 1/2、normal/light、block）；minimap 改为缓存 RGBA 纹理单次 `paint_image`；补全浮层类型标签/多行文档/边界夹取；悬停浮层边界夹取；minimap 行高改为 2px 字高语义 |
| S4 交互正确性 | `36f0b189` | `6f6d41db` | IME 组合会话 id 贯通编辑器与 `SharedEditStack`，同一会话多字符/CJK/emoji 合并一步撤销、换行/非 IME 断开；新增 IME 会话 undo 测试 |
| S5 性能 | `f9034354` | `b73561f0` | 行级别缓存（诊断/marker + 诊断按行分桶）；minimap 概览聚合为桶而非每诊断 quad；overview ruler 同步聚合；`max_line_columns` 单步增量；section header 仅对默认 region 模式预筛；语法缓存解析状态收敛后复用旧后缀 Rc；查找重复查询复用、字面量前缀延伸局部过滤；编辑去抖期延后 minimap 重建并跳过陈旧标题扫描；minimap 纹理化 |

## 3. 性能实测（同机 `probe` profile，opt-level=2 / 无 LTO，比正式 release 保守）

命令：

```text
cd apps/desktop-gpui
cargo test --profile probe -p qraft-editor-gpui --test frame_probe --offline -- --ignored --nocapture --test-threads=1
```

| 场景（100k 行，除注明） | 基线 p50 / p95 / p99（ms） | 最终 p50 / p95 / p99（ms） | p95 倍率 | 预算/结论 |
| --- | --- | --- | ---: | --- |
| 普通滚动 10k 行 | 3.083 / 4.891 / 8.459 | 3.155 / 4.312 / 4.967 | 1.1× | 8 ms 预算内（p99 由 8.46 降到 4.97） |
| 普通滚动 100k 行 | 2.975 / 4.907 / 6.723 | 2.840 / 4.849 / 7.558 | 1.0× | 通过 8 ms |
| CJK 长行滚动 | 5.965 / 20.143 / 37.357 | 3.093 / 9.321 / 13.678 | 2.2× | 未过 8 ms（p95 9.3） |
| 富装饰 + minimap + 吸顶滚动 | 2490.087 / 3154.347 / 3154.347 | 7.496 / 8.399 / 8.399 | **≈375×** | p95 8.40 略超 8 ms（n=8，噪声内） |
| 键入 100 次（含 minimap/吸顶） | 159.685 / 207.419 / 284.357 | 12.894 / 14.224 / 16.803 | **≈14.6×** | p95 通过 ≤16 ms |
| 查找栏 96 次输入 | 124.186 / 164.841 / 208.740 | 34.104 / 41.706 / 46.182 | ≈4.0× | 未过 16 ms；`set_find_query` 更新已降至 2–3 ms，剩余为查找打开时的绘制 |
| minimap 缓存重建 60 次编辑 | 188.303 / 270.940 / 381.255 | 8.889 / 9.740 / 14.794 | **≈27.8×** | 通过 16 ms |

说明：

- 富装饰基线 2.5 s/帧的根因是 minimap / overview ruler 每帧为 10 万诊断与 marker 各画一个 quad；现聚合为桶 + 缓存行级别映射，并移除了每帧全量 `marker_decorations`/诊断扫描。
- 键入从 207 ms 降到 14 ms 的关键是：`max_line_columns` 不再每次击键扫描 10 万行；语法缓存解析状态收敛后复用旧后缀 `Rc`；编辑后 120 ms 内延后 minimap 纹理重建与标题扫描。
- 查找更新路径已快（2–3 ms），剩余耗时在查找打开时的绘制阶段，尚未完成后台分块扫描与绘制侧优化；CJK 滚动 p95、富装饰 p95 仍略高于 8 ms。这些项如实登记为未达标，继续优化需单列下一轮。

## 4. 验证与门禁

- 根 workspace：`cargo fmt --all -- --check` 通过；`cargo test --workspace --locked` 通过；`qraft-editor` **257 passed**。
- GPUI workspace：`qraft-editor-gpui` **62 passed + 2 ignored**；`qraft-gpui` 全量 **716 passed**；`cargo build --bin qraft-gpui` 成功。
- Clippy：`qraft-editor`、`qraft-editor-gpui` `--all-targets -- -D warnings` 通过。根 workspace clippy 在当前 rustc 1.101 下被既有 `qraft-tauri` 测试 `fs_mtime_guard.rs` 的 `or_fun_call` 阻断（非本轮文件，未改动）。
- 格式：GPUI workspace `cargo fmt --all -- --check` 仅剩既有 `src/ui/settings.rs` 的 rustfmt 1.101 差异（非本轮文件，未提交）。
- 静态门禁：`check-gpui-parity.mjs` 20/20；`check-gpui-tools.mjs` 46/46；`check-gpui-capability-ledger.mjs` 通过（108 行 104/4/0 = 3.7%）；i18n 门禁无新增违规（仅既有 about/overlays 检测提示）。
- 真实进程冒烟：debug 构建在 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`、隔离 `QRAFT_GPUI_PREFS`、`QRAFT_GPUI_TOOL=text_editor` 下启动并保持存活 10 s 后正常终止。
- 未做：真实截图矩阵复拍（时间不足，仅保留组件几何/交互测试与进程冒烟）；后台分析 120 ms 去抖的 `advance_clock` 定时器级测试（原计划 S4，未落地）；补全加载/空态 UI。

## 5. 范围内仍存在的差距

| 项 | 状态 |
| --- | --- |
| 查找打开时绘制 p95 ≈ 42 ms | 更新与匹配复用已优化，绘制/高亮尚未后台化，未达 16 ms |
| CJK 滚动 p95 ≈ 9.3 ms、富装饰滚动 p95 ≈ 8.4 ms | 接近 8 ms 预算，未完全达标 |
| 后台分析 120 ms 去抖定时器级测试 | 未补；现有版本校验逻辑保留 |
| 补全加载态 / 空态 | 未补；已有类型标签、文档面板、边界夹取 |
| minimap 逐 token 颜色 | 仍按行类型调色板（comment/string/keyword/normal），未做逐 token RGB |
| 链接范围 | 仅 http/https，邮箱不在本轮 |
| exthost / 完整 LSP / diff·merge / 终端 / tree-sitter / BiDi | 架构边界，非目标 |

## 6. 边界与约束

未改 `toolId`、`config.json`、`history.jsonl` 契约；未触碰 Tauri / Rune / NSH / mobile-cmp；未新增网络访问或遥测；新增 `image` 依赖仅用于 minimap 纹理构造（已更新 `apps/desktop-gpui/Cargo.lock`）。
