# Rune 第三十六轮计划：JSON 修复入口与 Argus 交互收口

> 2026-12-15 · 基线 `main` @ `9c076e6`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局与工具目录以 Qraft Tauri 为真相源；
> 组件工艺、交互细节与运行时性能以 Argus 为质量基准。

## 0. 差距判定

第三十五轮关闭了大文件只读视图、更新链与 Argus 交互可达性。本轮处理三类
剩余差距：Tauri JSON 格式化器已有的**修复入口**、悬浮提示的**外观口径**、
欢迎页 hover 的**局部重建**，以及 parity 的目录外死分支告警。

| 能力           | Tauri / GPUI                                                          | Rune（本轮前）                                                     |
| -------------- | --------------------------------------------------------------------- | ------------------------------------------------------------------ |
| JSON 修复      | Tauri `json-repair.ts` / GPUI `json_repair.rs`：显式「修复」按钮，逐轮修复代码围栏、注释、单引号、裸键、常量、尾逗号、缺逗号/冒号、括号、NDJSON，报告修复处数；修不动如实报告 | 无按钮；`run.rs` 里只有一个未接线的 `json_repair` 分发臂（保守去注释/尾逗号），目录外 id，parity 告警 |
| 修复失败反馈   | 报告条：已修复 N 处 / 未能修复 / 非 JSON 输入                          | 无                                                                 |
| 悬浮提示宽度   | Tauri `text-xs`（12px）、GPUI `max_w(420)`                             | rune 默认 `HelpLook::system`：12px、**max 300px**                   |
| 悬浮提示配色   | Tauri `bg-popover` + `border`；GPUI 跟随组件主题                       | rune 中性灰，不随调色板（obsidian 等）变化                          |
| 悬浮提示可达性 | Tauri Radix 焦点即显示                                                 | rune 仅鼠标悬停（`on_focus=false`）                                 |
| 欢迎页 hover   | GPUI / Argus：仅被悬停卡片重建（200ms 过渡，Content 按需刷新）          | 任一卡片 hover 触发整页 46 张卡片全部重建                           |

## 1. 阶段拆解与验收

| 阶段 | 交付物                                                                                                       | 验收条件                                                                                                       | 预估 |
| ---- | ------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------- | ---- |
| S0   | 本计划 + 基线读数 + 快照指纹                                                                                 | `fetch-rune-snapshot.sh --check` 0；`cargo test` 431 passed；计划提交                                          | 15m  |
| S1   | JSON 修复入口：`#[path]` 复用 GPUI `json_repair`；`is_json_like` 共享判定；`tools::json_repair_current`；工具条「修复」按钮；报告条（已修复 N 处 / 未能修复 / 非 JSON）；写回输入并重新格式化 | 无头用例：`{"a":1,}` 修复后输入为合法 JSON 且报告「已修复 1 处」；合法 JSON 不产生报告；XML 输入报告「非 JSON」；修不动时报告失败且输入不变 | 90m  |
| S2   | 死分支清理：删除 `run.rs` 的 `json_repair` 分发臂与旧函数，parity 目录外告警归零                       | `check-rune-parity` 无 `warn:`；分发 46 目录内无多余 id                                                        | 15m  |
| S3   | 悬浮提示：`ui::help_look(theme)`（popover 实色 / 前景色 / border 描边 / 6px 圆角 / 12px 字号 / 420px 换行 / 6px 间距 / 焦点显示）接入 `view()` 的 `cx.help_look` | 无头用例：长文案 tooltip 宽度 >300 且 ≤420（证明 420 生效）；焦点进入带 help 的控件时显示提示                  | 45m  |
| S4   | 欢迎页 hover 局部重建：先按 `tool_card` memo 化实测，再按数据决定采纳与否（见 §5 执行调整） | release A/B：hover 切换 2.58→2.15ms（−17%）、进入 3.17→2.54ms（−20%），低于 30% 阈值且需改元素 key → 不采纳，记录读数 | 60m  |
| S5   | 文档与验收：README 能力边界、parity 报告刷新、`28-round36-verification.md`、账本、阶段提交                   | `check.sh` ×2、`check-rune-parity --release` ×2、release 构建凭据                                              | 45m  |

## 2. 设计约束

- JSON 修复逻辑只此一份：`apps/desktop-gpui/src/ui/tools/json_repair.rs` 经
  `#[path]` 编入 rune（与 `json_ops` / `json_formats` 同法），不复制算法。
- 修复判定与 Tauri `isJsonLike` 同口径：XML / URL 参数 / Properties / TOML
  视为非 JSON；含 `{}` 的文本（含待修复的 JSON5 形态）一律按 JSON 处理。
  判定函数放共享 `json_ops::is_json_like`，两个壳都可复用。
- 修复按钮只在 `json_formatter` 工具条出现；显式触发，绝不自动修复。
  修复成功后写回输入并复用既有 `execute_current` 流程（400ms 防抖格式化接管）。
- 报告条沿用 GPUI `repair_report_bar` 的形态：muted 底、11px、扳手图标、
  可关闭；文案与 Tauri 的 `repair_applied` / `repair_failed` / `repair_not_json`
  一致（中文 `已修复 N 处并写回输入`）。
- 悬浮提示外观取 Tauri `TooltipContent` 与 GPUI `tooltip()` 的交集：
  `bg-popover` / `text-popover-foreground` / `border` / `rounded-md`(6px) /
  `px-3 py-1.5`(12×6) / 12px 字号 / 420px 换行 / 6px 间距；阴影与动画保持
  Argus 的「hover 面无阴影、无动画」口径（`HelpLook::system` 默认）。
- 欢迎页 memo 的 version 必须覆盖卡片读取的全部输入：hovered、语言、
  调色板 / 亮暗 / 透明（主题缓存重建条件）与自定义强调色；memo id 带分区
  前缀（`recent-` / `favorite-` / `all-`），同一工具可在多个分区出现。
- 性能证据在 debug 与 release 两个 profile 各记一次；release 用
  `cargo test --release` 的同机读数，不把 debug 数值当交付指标。

## 3. 非目标

- JSON 错误定位 chip（行/列 + 波浪线）：rune 的编辑器无绘制钩子，沿用
  错误文本，独立立项。
- 修复动作明细列表（Tauri 的 `repair_<kind>` 分组）：报告条只显示处数，
  与 GPUI 一致。
- Office 版式还原、编辑器 LSP、Minimap / 吸顶 / 缩进参考线、
  macOS/Linux 发布、Authenticode 签名、NVDA 真机验收：维持既有决策。

## 4. 验证命令

```bash
bash apps/desktop-rune/scripts/check.sh                    # fmt + clippy + test（写两遍）
node scripts/check-rune-parity.mjs --release --write       # 23 项发版接线 + 报告
cd apps/desktop-rune && cargo test --release --bin qraft-rune -- --nocapture  # 性能读数
node scripts/release.mjs --check                           # 发布脚本自检
```

## 5. 执行调整（测量驱动）

S4（欢迎页 hover 局部重建）先实现后测量，再决定采纳：

- 无头运行时按固定节奏渲染欢迎页，量「静止帧 / 进入卡片 / 切换卡片」三档耗时。
- 基线（release）：静止 0.074ms/帧；hover 进入 3.17ms；切换 2.58ms。
- `tool_card` 全部 memo 化后（release）：静止 0.132ms/帧；进入 2.54ms；切换 2.15ms。
  收益 −17%～−20%，低于计划的 30% 阈值；且 `memo` 会用 id 替换子树的根 key
  （`tool-card-x` → `all-tool-card-x`），为 <0.5ms 的收益改动元素标识不划算。
- 结论：**不采纳 memo**，欢迎页保持直接构建；读数记入
  `28-round36-verification.md`，供后续工具数量显著增长后复测。

