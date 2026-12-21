# Rune 第 57 轮：最新 rune 技术栈端到端三阶段交付计划

> 2026-12-22 · 基线 `main @ 4acd1f9`（`main == origin/main`；本地/远端分支均已合入）
> 分支：`feat/rune-round56-delivery`；范围：`apps/desktop-rune` 及对应文档/账本。
> 每个原子节点独立提交，`--no-ff` 合并 `main` 后推送，保持主分支始终可运行。

## 0. 目标与完成条件

1. **最新技术栈**：rune / rune-kit 固定到 GitHub `anomalyco/rune` `dev @ eae114dd072972eb044874d724580e3cdffb0250`
   （2026-12-22 05:04 +1100；当前上游 `dev` 最新；相对上一轮 `7035a6d1d5` 包含 SVG 渐变 LUT 缓存、
   扫描线仿射步进优化、键盘/可访问性与动效修复）；参考 `refproj/rune`、darkline、CodeNomad、
   opencode 的 rune 用法；`fetch-rune-snapshot.sh --check` commit 与 lock sha 一致。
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
| N0 | 10min | 拉取核对主分支与远程分支合并状态；升级 rune 快照到上游最新 `eae114dd07`；同步 `Cargo.toml` 注释、`fetch-rune-snapshot.sh`、README 指纹（lock sha `b60b184d…`）、`Cargo.lock`；落盘本计划与账本 | 快照 `fetch --check` 一致；`cargo check --all-targets` 通过；N0 提交合并推送 |

## 阶段一 · 功能对齐（功能第一）

> 已完成基线：`3254ba0`（搜索正则捕获组替换、时间戳自动识别、图片元数据预览、历史设置）与
> `64d8dca`（Markdown 图片灯箱/窄栏、图片缩放、标签关闭右侧/已保存）。

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| F1 | 45min | 文本编辑器工作流对齐：`Alt+1..9` 直达第 N 个标签（超出夹到末尾、无标签忽略、不抢 Ctrl+Alt 组合）；位置历史 `Alt+←/→` 跳过已关闭标签（`NavHistory` 丢弃失效条目）；新增纯函数/UI 回归 | 新增回归通过；`check.sh` 全绿；F1 提交合并推送 |
| F2 | 45min | 工具长尾第二批：JSON 树叶子值识别（URL / 十六进制颜色色块 / ISO 8601 日期 chip，URL 点击外开、颜色悬停说明、日期标签）；文本比较新增并排/行内布局切换（统一行格式 `旧行号 新行号 +/-`，隐藏未变更在行内同口径生效）；新增纯函数/UI 回归 | 新增回归通过；`check.sh` 全绿；F2 提交合并推送 |
| F3 | 30min | 文档/编辑器工作流复核：对照 Tauri 基准复核 PDF/Office/Markdown/文本编辑器剩余可落地差距，补齐可本地验证项；既有非目标（完整 Office 版式、完整 WYSIWYG、LSP/CodeEditor 绘制钩子）继续如实登记 | 审计结论落盘验收记录；`check.sh` 全绿；F3 提交合并推送 |

边界：不改冻结的 Tauri 参考壳；不越界改 GPUI / NSH / mobile-cmp；不修改上游 rune 快照源码。

## 阶段二 · UI 优化

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| U1 | 35min | 视觉样式打磨：1200×800 / 800×600 截图逐屏核对欢迎页/侧栏/标题栏/工具面板/设置/关于/浮层，重点复核新增 JSON 叶子 chip、比较行内模式与历史设置行；收紧文本比较头部操作按钮（补丁/复制/隐藏/行内图标化、差异位置紧凑计数、状态移入底栏）确保窄窗 800×600 不裁切；保持现有 Linear token | 截图前后对照核对；视觉/布局单测通过；`check.sh` 全绿；U1 提交合并推送 |
| U2 | 35min | 动效与交互细节：补齐新增控件 hover/press/选中态；核对浮层/页面转场、Toast、滚动边缘渐隐、键盘焦点与快捷键反馈，尊重 reduced-motion；补交互回归断言 | 交互回归通过；`check.sh` 全绿；U2 提交合并推送 |

## 阶段三 · 性能优化

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| P1 | 35min | 运行时热路径：文本比较自动持久化轮询改为先判定 800ms 节流窗口再写回/指纹（避免每帧克隆大文本与哈希全文档，干净态推进节拍）；Markdown 自动保存干净态推进节拍；JSON 树「展开全部」改为点击时解析并收集路径（避免每帧遍历整棵树）；大文件虚拟列表显式行高测量（`virtual_row_heights` 避免逐行测量） | 纯函数/行为回归通过；无头节点/耗时指标记录；`check.sh` 全绿；P1 提交合并推送 |
| P2 | 25min | 启动/响应与界面流畅度：首帧路径（字体/主题/窗口状态）、工具切换与窗口缩放；采集 debug 无头性能/节点指标与真窗后续 D1 性能基线 | 指标落盘验收记录；`check.sh` 全绿；P2 提交合并推送 |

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
