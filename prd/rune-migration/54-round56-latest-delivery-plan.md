# Rune 第 56 轮：最新 rune 技术栈端到端三阶段交付计划

> 2026-12-21 · 基线 `main @ 2289e33`（`main == origin/main`；`feat/mobile-cmp-v1.7`、`feat/rune-round52-parity-exceed` 均已合入）
> 分支：`feat/rune-round56-delivery`；范围：`apps/desktop-rune` 与对应文档/账本。
> 每个原子节点独立提交，`--no-ff` 合并 `main` 后推送，保持主分支始终可运行。

## 0. 目标与完成条件

1. **最新技术栈**：rune / rune-kit 固定到 GitHub `anomalyco/rune` `dev @ 7035a6d1d5`
   （2026-12-22 01:42 +1100；相对 `c5cfdca44` +584 提交），参考 `refproj/rune`、darkline、
   CodeNomad、opencode 的 rune 用法；`fetch-rune-snapshot.sh --check` commit 与 lock sha 一致。
2. **以 Tauri 为唯一功能基准**：逐工具/逐页面核对 `apps/desktop-tauri`（冻结参考壳）的功能模块与
   业务能力，补齐可落地缺口，不遗漏现有功能点；保留 Rune 现有 Linear 设计语言。
3. **三阶段推进**：功能对齐 → UI 优化 → 性能优化；每阶段完成并验证后才进入下一阶段。
4. **生产交付**：`bash scripts/check.sh` 连续两次全绿；`check-rune-parity --release --write` 23/23；
   无头截图矩阵（全场景 ×1200×800 + 窄宽）非空；release 构建 `--locked --no-default-features`、
   打包便携 zip、`verify-portable --require-clean` 通过；真窗性能 3 轮满足预算
   （firstFrame ≤ 550ms / RSS ≤ 100MB / idle CPU ≤ 1%）。

## 阶段零 · 基线（N0）

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| N0 | 10min | 拉取核对主分支与远程分支合并状态；切换 rune 快照到上游最新 `7035a6d1d5`；同步 `Cargo.toml` 注释、`fetch-rune-snapshot.sh`、README 指纹；落盘本计划与账本 | 快照 `fetch --check` 一致；`cargo check --all-targets` 通过；`check.sh` 全绿 589 passed；N0 提交合并推送 |

## 阶段一 · 功能对齐（功能第一）

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| F1 | 45min | Tauri 功能基准逐项审计（46 工具 + 壳层/页面/设置/快捷键/持久化）：对照 `apps/desktop-tauri/src/tools/*.tsx` 与 Rune 实现，列出可落地缺口；补齐第一批（高优先级、可本地验证） | 审计结论落盘验收记录；缺口补齐含回归测试；`check.sh` 全绿；F1 提交合并推送 |
| F2 | 45min | 工具长尾对齐第二批：JSON/文本处理/正则/哈希/编码/图片/QR/文件夹分析等工具中 Tauri 有而 Rune 缺失的选项、校验或输出形态 | 新增纯函数单测 + UI 行为断言；`check.sh` 全绿；F2 提交合并推送 |
| F3 | 45min | 文档与编辑器工作流对齐：基于最新 rune/rune-kit 能力补 PDF/Office/Markdown/文本编辑器与 Tauri 基准的剩余可落地差距（不含已登记上游边界） | 文档工具回归通过；`check.sh` 全绿；F3 提交合并推送 |

边界：不改冻结的 Tauri 参考壳；不越界改 GPUI / NSH / mobile-cmp；不修改上游 rune 快照源码；
LSP、完整 Office 版式还原、完整 WYSIWYG、上游未提供的 CodeEditor 绘制钩子、NVDA/IME 真机等既有边界保持如实登记。

## 阶段二 · UI 优化

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| U1 | 35min | 视觉样式打磨：基于 1200×800 / 800×600 截图逐屏核对欢迎页/侧栏/标题栏/工具面板/设置/关于/浮层，修正间距、对齐、层次、空态与截断问题；保持现有 Linear 设计语言与 token | 截图前后对照核对；视觉回归/布局单测通过；`check.sh` 全绿；U1 提交合并推送 |
| U2 | 35min | 动效与交互细节：页面/浮层转场、列表 hover/press、Toast、滚动边缘、键盘焦点与快捷键反馈；复用最新 rune 动效能力，尊重 reduced-motion | 交互回归断言通过；`check.sh` 全绿；U2 提交合并推送 |

## 阶段三 · 性能优化

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| P1 | 35min | 运行时性能：按 rune 性能约定审计 `view`/`poll` 热路径（每帧 I/O、分配、重复计算）、缓存上界、虚拟列表与局部更新；落地上游 584 提交带来的性能收益并做本壳针对性优化 | 无头性能/节点指标前后对比；`check.sh` 全绿；P1 提交合并推送 |
| P2 | 25min | 启动/响应与界面流畅度：首帧路径（字体/主题/大文件延迟索引/启动场景）、输入响应与窗口缩放；确认无帧循环文件 I/O | 首帧/启动阶段指标记录；`check.sh` 全绿；P2 提交合并推送 |

## 阶段四 · 生产交付（D1）

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| D1 | 90min | 全量门禁 ×2、parity `--release --write`、installer / release `--check`、全场景 + 窄宽截图、`cargo build --release --locked --no-default-features`、`package.mjs`、`verify-portable --require-clean`、真窗性能 3 轮；回填验收记录/README/账本、刷新对比报告口径；工作区干净、`main == origin/main` | 全部门禁退出 0；验收记录落盘；最终提交合并推送完成 |

## 验证方式说明

- 每个节点：`cd apps/desktop-rune && bash scripts/check.sh`（fmt --check + clippy -D warnings + cargo test 全量）。
- 静态对齐：`node scripts/check-rune-parity.mjs --release`。
- 无头截图：`qraft-rune --snap <png> --scene <name> --size 1200x800 --settle`，数据目录设
  `QRAFT_RUNE_DATA_DIR` 到 `%TEMP%` 隔离目录。
- 发版/包体：仅有代码改动全部完成后执行一次 release 构建（fat LTO 约 20–50 分钟）。
