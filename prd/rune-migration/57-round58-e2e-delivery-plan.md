# Rune 第 58 轮：最新 rune 技术栈端到端三阶段交付计划

> 2026-12-22 · 基线 `main @ 96a9090`（`main == origin/main`；本地/远端分支均已合入）
> 分支：`feat/rune-round58-delivery`；范围：`apps/desktop-rune`、对应文档/账本。
> 每个原子节点独立提交，`--ff-only` 校验后合并 `main` 并推送，保持主分支始终可运行。

## 0. 目标与完成条件

1. **最新技术栈**：rune / rune-kit 固定到 GitHub `anomalyco/rune` `dev @ 9c801146bf1fea6c7742718566d84a1931efaecf`
   （2026-12-22 09:01 +1100；上游 `dev` 最新；相对上一轮 `eae114dd07` 包含 GPU PSO 缓存零拷贝、
   DXBC 静态 shader 借用、表格/文本塑形、键盘/焦点/可访问性与平台修复）；参考
   `refproj/rune`、`darkline`、`CodeNomad`、`opencode` 的 rune 用法；
   `fetch-rune-snapshot.sh --check` commit 与 lock sha 一致。
2. **以 Tauri 为唯一功能基准**：逐工具/逐页面核对 `apps/desktop-tauri`（冻结参考壳），
   补齐可落地缺口，不遗漏现有功能点；保留 Rune 现有 Linear 设计语言。
3. **三阶段推进**：功能对齐 → UI 优化 → 性能优化；每阶段验证通过后才进入下一阶段。
4. **生产交付**：`bash scripts/check.sh` 连续两次全绿；`check-rune-parity --release --write` 23/23；
   无头截图矩阵（全场景 ×1200×800 + 窄宽）非空；release 构建
   `--locked --no-default-features`、打包便携 zip、`verify-portable --require-clean` 通过；
   真窗性能 3 轮满足预算（firstFrame ≤ 550ms / RSS ≤ 100MB / idle CPU ≤ 1%）。

## 阶段零 · 基线（N0）

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| N0 | 10min | 拉取核对主分支与远程分支合并状态；升级 rune 快照到上游最新 `9c801146bf`；同步 `Cargo.toml` 注释、`fetch-rune-snapshot.sh`、README 指纹（lock sha `b60b184d…`）；落盘本计划与账本 | 快照 `fetch --check` 一致；`cargo check --all-targets` 通过；N0 提交合并推送 |

## 阶段一 · 功能对齐（功能第一）

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| F1 | 45min | Markdown 源码查找/替换（补齐文档边界）：查找条（查询/替换输入、Aa / 整词 / 正则 / 替换开关、匹配计数与当前序号、上一个/下一个、全部替换、关闭）；源码匹配全文底色高亮与当前匹配强调；`Ctrl+F` 打开（预览/富文本切到分屏保证源码可见）、`Enter`/`Shift+Enter` 步进、`Esc` 关闭；源码快捷键不被查找输入抢占；新增纯函数/UI 回归 | 新增回归通过；`check.sh` 全绿；F1 提交合并推送 |
| F2 | 45min | Markdown 外部修改与保存冲突（对齐 Tauri `FileModifiedDialog` 语义）：2s 节流轮询有路径标签的磁盘 mtime/内容，发现外部改写显示提示条（重新载入 / 保留本地）；保存冲突不再只报错，弹冲突条（覆盖保存 / 重新载入 / 取消），覆盖后继续保存并关闭流程；切换/关闭标签清理冲突态；新增回归 | 新增回归通过；`check.sh` 全绿；F2 提交合并推送 |
| F3 | 35min | 文本编辑器词级补全（对齐 Tauri Monaco 基础建议与 GPUI/NSH 词级补全）：纯函数 `word_completions`（前缀 ≥2、文档标识符、去重、按长度/字典序、上限 50、大文件 ±10 万字符窗口）；`Ctrl+Space` 或工具栏「补全」触发，上/下选择、Enter/Tab 接受、Esc 关闭、输入后刷新；大文件只读视图禁用；新增纯函数/UI 回归；Tauri 基准复核结论落盘 | 新增回归通过；`check.sh` 全绿；F3 提交合并推送 |

边界：不改冻结的 Tauri 参考壳；不越界改 GPUI / NSH / mobile-cmp；不修改上游 rune 快照源码。
不可在本地闭环的结构差距（完整 Office 版式、完整 TipTap 级 WYSIWYG、LSP/语言服务/hover/吸顶、
PDF CMap·CJK 与签名/公证/NVDA/IME 真机）继续如实登记，不冒充完成。

## 阶段二 · UI 优化

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| U1 | 35min | 新控件视觉打磨：Markdown 查找/替换条、外部修改/保存冲突提示条、编辑器补全条的 Linear token、紧凑高度、hover/press/focus 态与 800×600 窄窗不裁切；新增 `markdown-find`、`markdown-external`、`editor-completion` 场景并采集宽/窄截图逐屏核对 | 截图非空且人工核对无溢出/遮挡；布局/交互单测通过；`check.sh` 全绿；U1 提交合并推送 |
| U2 | 35min | 动效与交互细节：新控件 hover_motion、press 反馈、键盘焦点归还、查找条 Esc 分层（先关查找再关浮层）、补全条键盘循环与滚动可见；补齐可访问性 `role`/`label`/`checked` 语义；核对 Toast、页面转场与 reduced-motion | 交互回归通过；`check.sh` 全绿；U2 提交合并推送 |

## 阶段三 · 性能优化

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| P1 | 35min | Markdown 派生指标缓存：以 `(标签 id, 文本 revision)` 为键缓存大纲与字数统计，避免大纲栏/状态栏每帧全量解析大文档；统一用 `TextEdit` 记录的编辑入口并在恢复/富文本同步/场景重置处显式失效；新增缓存命中/失效回归 | 回归通过；无头 `--settle` 节点/耗时指标记录；`check.sh` 全绿；P1 提交合并推送 |
| P2 | 25min | 响应与流畅度复核：外部修改/自动保存轮询节流（2s/800ms）与查找仅在开启时计算；采集 debug 无头指标与工具切换/窗口缩放检查，确认首帧路径无新增开销；真窗性能纳入 D1 | 指标落盘验收记录；`check.sh` 全绿；P2 提交合并推送 |

## 阶段四 · 生产交付（D1）

| 节点 | 预估 | 内容 | 交付物 / 验收 |
| --- | --- | --- | --- |
| D1 | 90min | 全量门禁 ×2、parity `--release --write`、`release.mjs --check` / `check-rune-installer.mjs`、全场景 + 窄宽截图、`cargo build --release --locked --no-default-features`、`package.mjs`、`verify-portable --require-clean`、真窗性能 3 轮；回填验收记录/README/账本、刷新对比报告口径；工作区干净、`main == origin/main` | 全部门禁退出 0；验收记录落盘；最终提交合并推送完成 |

## 验证方式说明

- 每个节点：`cd apps/desktop-rune && bash scripts/check.sh`（fmt --check + clippy -D warnings + cargo test 全量）。
- 静态对齐：`node scripts/check-rune-parity.mjs --release`。
- 无头截图：`qraft-rune --snap <png> --scene <name> --size 1200x800 --settle`，数据目录设
  `QRAFT_RUNE_DATA_DIR` 到 `%TEMP%` 隔离目录。
- 发版/包体：仅有代码改动全部完成后执行一次 release 构建（fat LTO 约 20–50 分钟）。
