# Rune 第 47 轮收尾与第 48 轮最新 dev 快照升级计划

> 2026-12-20 · 基线 `main @ a0e3f58` · 范围为 `apps/desktop-rune` 与 rune 快照依赖；
> 逐批次提交、`--no-ff` 合并 `main` 并推送远程，保持主分支始终可运行。

## 目标

1. 完成第 47 轮批次 4（大文件只读视图与编辑器细节）与批次 5（全量验证、文档/账本回填）。
2. 按「必须使用最新 rune / rune-kit」要求，把本地快照从上游 `dev` `e3e36f92` 升级到
   `refproj/rune` 最新 `30689d802e`（2026-12-20 01:43 +1100，相对上轮 +297 提交）。
3. 对齐参考项目（CodeNomad / darkline / opencode / refproj/rune）的 rune 用法做一次性能、
   功能与 UI 审计，记录可落地结论。

## Oracle

1. 第 47 轮五个批次全部落地，批次 4/5 独立提交并合并 `main` 后推送。
2. 快照升级后 `bash scripts/check.sh` 连续两次全绿，测试数不低于 527 passed / 2 ignored。
3. `node scripts/check-rune-parity.mjs --release` 全项通过；`fetch-rune-snapshot.sh --check` 通过。
4. 52 个无头场景 `1200×800` 截图全部非空；本轮涉及场景（`editor-large` / `welcome` / `settings-tools` /
   `extensions` / `toast` / `update`）逐张核对。
5. 文档（README / 本计划 / 验收记录 / 账本）同步；工作区干净，`main == origin/main`。

## 批次

| 批次 | 范围 | 主要改动 | 验收 | 状态 |
| --- | --- | --- | --- | --- |
| 1 | 第 47 轮批次 4 | `editor_large.rs` 动作按钮 hover/press/motion/禁用态与稳定 key；搜索区分大小写反馈；搜索提交空查询/运行中禁用；命中列表统一滚动条、行 hover/press 与截断提示；底部跳转输入/按钮同中心线；大文件行 hover/press 主题化；`app_tests` 新增交互/布局断言 | `check.sh` 527 passed；`editor-large` 1200×800 与 900×640 截图非空核对 | 完成 |
| 2 | 第 48 轮快照升级 | 快照切到 `30689d802e`；`aat` / `autohint` / `tt-hinting` 保持上游默认文本渲染；同步 `Cargo.lock`、`fetch-rune-snapshot.sh` 与 README 指纹 | `cargo check --all-targets` 通过；`fetch-rune-snapshot.sh --check` commit/lock sha 一致；`check.sh` 527 passed | 完成 |
| 3 | 参考项目审计与低风险优化 | 审计 CodeNomad / darkline / opencode 的 rune 特性裁剪、动效/减少动效、虚拟化、焦点与键盘规则；落地并行测试目录隔离（`thread_local!`）与 900×640 编辑器卡片横向溢出修复 | 审计结论写入验收记录；`check.sh` ×2 529 passed；`editor-large` 900×640 截图核对 | 完成 |
| 4 | 第 47 轮批次 5 / 收尾验证 | 全量 `check.sh` ×2、parity `--release`、52 场景 + 24 窄宽截图；回填 README / 验收文档 / 账本；合并推送 | 全部门禁退出 0；工作区干净；`main == origin/main`；验收记录见 `42-round47-48-verification.md` | 完成 |

## 边界（不做）

- 不改 Tauri 参考壳、不越界改 GPUI / NSH / mobile-cmp。
- 不关闭上游默认文本质量换取体积；不启用未使用的媒体 / PDF 预览 / 拼写 / web-browser / studio 控件。
- 不实现上游 `CodeEditor` 未提供的绘制钩子、LSP、WYSIWYG；不把仍被外部阻断的能力伪装完成。
