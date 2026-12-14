# Rune 第三十六轮验收：JSON 修复入口与 Argus 交互收口

> 2026-12-15 · `desktop-rune` 0.3.8 · 基线 `main` @ `9c076e6`
> 计划：`27-round36-plan.md` · 快照 commit `82bf8554…` / lock `68077cb1…`

## 1. 结论

| 项                         | 结果                                                                 |
| -------------------------- | -------------------------------------------------------------------- |
| JSON 修复入口              | 通过：显式「修复」+ 报告条，算法复用 GPUI `json_repair`（同一实现）  |
| 目录外死分支               | 通过：`json_repair` 分发臂与旧函数删除，parity 告警归零              |
| 悬浮提示                   | 通过：主题化 + 420px 外框换行 + 焦点即显示；无头宽度断言通过          |
| 欢迎页 hover 局部重建      | 测量后不采纳（见 §4）：release 收益 −17%～−20%，且需改元素 key       |
| 测试                       | `check.sh` ×2：**447 passed / 0 failed / 2 ignored**                 |
| 对齐度                     | `check-rune-parity --release` ×2：**23/23 通过**（无 warn）           |
| GPUI 共享层                | `cargo clippy -D warnings` 与 `cargo test` 全绿（新增 `is_json_like`）|

## 2. JSON 修复入口（对齐 Tauri / GPUI）

修复算法不复制：`apps/desktop-gpui/src/ui/tools/json_repair.rs`（1107 行，
逐轮修复代码围栏/注释/单引号/裸键/常量/尾逗号/缺逗号/缺冒号/未闭合与不平衡
括号/NDJSON/裸标量）经 `#[path]` 编入 rune，与 GPUI 共用；共享模块的 14 个
单测随 rune 测试二进制一起运行。

| 行为             | Tauri `handleRepair`                        | Rune（本轮）                                             |
| ---------------- | ------------------------------------------- | -------------------------------------------------------- |
| 非 JSON 输入     | `repair_not_json`，不修                     | 同：`is_json_like`（XML / URL / Properties / TOML 为否） |
| 合法 JSON        | 无报告（`repairJson` 原样返回）             | 同：不写回、不报告、不追加历史                           |
| 可修复           | 写回输入 + 报告「已修复 N 处并写回输入」    | 同：写回后走既有 `execute_current` 重新格式化            |
| 修不动           | 报告「未能修复…」                           | 同：输入不变，不重新执行                                 |
| 报告条           | 输入面板底部，muted 底 + 扳手 + 可关闭      | 同（`json-repair-report` / `json-repair-close`）          |
| 输入变化         | 清空上一次报告                              | 同：`on_edit` 清 `repair_report`（程序性写回不清）        |

入口：JSON 格式化器工具条「修复」（Wrench 图标，`lucide` 由
`gen-icons.mjs` 重新生成）；中英文案与 Tauri locale 同义。

测试（`cargo test`，447 passed）：

- `json_repair_action_writes_back_and_reports`：`{"a":1,}` → 合法 JSON +
  「已修复 1 处并写回输入」；合法 JSON → 无写回/无报告；XML → 非 JSON 报告；
  未闭合字符串 → 修不动报告；英文报告与 Tauri 文案同义。
- `json_repair_report_bar_renders_and_closes`：无头渲染报告条，点关闭后消失。
- 共享模块 14 个诊断/修复单测（随 `#[path]` 引入）。

## 3. 悬浮提示（对齐 Tauri `TooltipContent` / GPUI `tooltip()`）

`ui::help_look(&Theme)` 接入 `view()` 的 `cx.help_look`：

| 项       | 取值                                       | 来源                                  |
| -------- | ------------------------------------------ | ------------------------------------- |
| 背景     | `theme.popover`（实心，Mica 上可读）        | Tauri `bg-popover`                    |
| 文字     | `theme.foreground`，12px / 16px            | Tauri `text-xs`                       |
| 描边     | 1px `theme.border`，6px 圆角                | Tauri `border` / `rounded-md`         |
| 内边距   | 12 × 6                                     | Tauri `px-3 py-1.5`                   |
| 换行宽度 | 外框 420px（文本内容 396 + 左右 12 内边距） | GPUI `tooltip().max_w(420)`           |
| 间距     | 6px                                        | Tauri `sideOffset=6` / GPUI 同档      |
| 阴影     | 无                                          | Argus / `HelpLook::system` 默认       |
| 焦点     | 键盘聚焦即显示                              | Tauri Radix Tooltip 焦点行为          |

无头断言（`tooltip_wraps_at_420`）：Obsidian 主题 + 长文案（12 次重复）
悬停后 `help_tooltip()` 返回的外框宽 **≤421px 且 >300px**（证明 420 生效、
不再是 rune 默认 300），高度 >22（确实折行）。首测读数 444px（420 文本 +
24 内边距）暴露了「max_w 约束内容宽」的口径差异，据此把内容宽改为 396。

## 4. 欢迎页 hover 重建：测量后不采纳

方法：`Runtime` 无头渲染欢迎页，先跑 130 帧到完全静止，再量
「20 帧静止 / 指针进入卡片 / 指针切到另一卡片」耗时（同一进程内计时，
release 与 debug 各一组；release 用 `cargo test --release`）。

| 指标（release）        | 基线（直接构建） | `tool_card` memo 化 | 变化   |
| ---------------------- | ---------------- | ------------------- | ------ |
| 静止帧（20 帧合计）    | 1.49ms           | 2.63ms              | +0.06ms/帧 |
| hover 进入卡片         | 3.17ms           | 2.54ms              | −20%   |
| hover 切换卡片         | 2.58ms           | 2.15ms              | −17%   |
| 切换后 10 帧           | 3.30ms           | 3.59ms              | +0.03ms/帧 |

debug 同法（基线 → memo）：切换 38.8 → 27.4ms、进入 34.6 → 21.6ms，但同机
波动 7%～30%，不足以支撑结论。

判断：release 单帧收益 <0.5ms（已在 16.7ms 帧预算内），且 `rune::memo` 会用
memo id **替换子树根 key**（`tool-card-x` → `all-tool-card-x`），改动元素
标识换 <0.5ms 不划算，违背「简洁优先」。结论：欢迎页保持直接构建；若目录
工具数量显著增长（>100）再复测。测量用临时用例已删除，读数留档于此。

## 5. 死分支清理与共享层修正

- `run.rs`：删除 `"json_repair"` 分发臂与 59 行旧保守修复函数（目录外 id，
  无 UI 入口；原先 `check-rune-parity` 唯一告警）。
- `json_ops::is_json_like`（共享）：与 Tauri `sniffInputFormat` 同口径。
- GPUI `json_formatter::repair`：原先把「合法 JSON」报成
  `repair_not_json`（文案与语义相反），改为按输入格式判定，与 Tauri 一致。

## 6. 发版与回归

```
bash apps/desktop-rune/scripts/check.sh
  cargo fmt --check            ✓
  cargo clippy -D warnings     ✓
  cargo test                   447 passed / 0 failed / 2 ignored   （×2）

node scripts/check-rune-parity.mjs --release --write
  tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · release 23/23 ✓（×2，无 warn）

apps/desktop-gpui
  cargo fmt --check            ✓
  cargo clippy --all-targets -- -D warnings  ✓
  cargo test                   586 passed / 0 failed                 ✓

apps/desktop-rune && node scripts/release.mjs --check
  release --check: 静态接线通过（未编译）                             ✓
```

发布构建与打包（`cargo build --release --locked`、便携包、安装器、实机冒烟）
沿用第三十五轮产线，读数见 §7。

## 7. 交付读数与仍保留事项

交付读数（本轮构建，`2026-12-15`）：

| 项               | 读数                                                                   |
| ---------------- | ---------------------------------------------------------------------- |
| release exe      | 79,675,904 B（`target/release/qraft-rune.exe`，构建 15m38s）            |
| 便携包           | `Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` 30.2MB                   |
| 便携 SHA-256     | `8c23ef1dae5c8dbb414ba50168ced220088cb93e15e06d0a4aa2bf002d14a5bf`     |
| 安装器           | `Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe` 22.0MB（NSIS，未签名）       |
| 安装器 SHA-256   | `5AD8CA48D68884A7FB860283D26BA7909BD648FECF845679D74E86B7B9BDDBA6`     |
| SBOM             | `dist/qraft-rune-sbom.cdx.json`（734 个组件）                           |
| 安装冒烟         | 静默安装到 `%LOCALAPPDATA%\Qraft Rune`：exe + uninstall 就位，ProgID / `Applications\qraft-rune.exe` / 开始菜单 / 卸载项全部建立 |
| 安装后启动       | 安装目录 exe 渲染 welcome（608 布局节点 / 1125 字形），`app created 3.7ms` |
| 卸载冒烟         | `uninstall.exe /S` 退出 0；目录、`cn.wait.qraft.rune`、`Qraft.Rune`、`Applications\qraft-rune.exe`、卸载项、`Qraft Rune` 快捷方式文件夹全部清除；既有 Qraft（Tauri）`Qraft.lnk` 保留未被误删 |
| 无头场景读数     | `--scene json-repair`：`app created 1.7–3.5ms`，view 主题/标题栏/侧栏/页面 0.11–1.14ms；headless GPU 初始化 739ms（驱动冷启）→ 首帧 presented 834ms 冷 / 326ms 温。当前机器有并发构建负载，绝对首帧数值仅作趋势参考 |
| 空闲 CPU         | 窗口静止时不请求新帧（`animating frames 0`），与 Argus 一致              |

安装器冒烟注意：Git Bash 会把 `/S`、`/D=` 当路径转换，必须加
`MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'`；本次 `/D=` 仍被忽略，安装落在
默认 `%LOCALAPPDATA%\Qraft Rune`（与安装器设计一致），不影响冒烟结论。

仍保留：JSON 错误定位 chip / 波浪线、修复动作逐项明细、Office 版式还原、
编辑器 LSP、Minimap / 吸顶 / 缩进参考线（rune-kit 无绘制钩子）、
macOS/Linux 发布、Authenticode 签名、NVDA 真机验收、状态栏菜单 Enter 的
自动化断言（无头 Runtime 无按键注入入口）。
