# Rune 第 49 轮：最新 dev 快照升级与端到端生产交付计划

> 2026-12-20 · 基线 `main @ 8999db7` · 范围为 `apps/desktop-rune` 与 rune 快照依赖；
> 逐节点提交、`--no-ff` 合并 `main` 并推送远程，保持主分支始终可运行。

## 目标

1. 按「使用互联网最新版本 rune / rune-kit」要求，把本地快照从上游 `dev` `30689d802e`
   升级到 GitHub `anomalyco/rune` `refs/heads/dev` 当前最新 `d58f7ea87`
   （2026-12-20 06:33 +1100，相对上轮 `30689d802e` 累计 +30 提交：
   初次升级 `a2c59a478a` +20，收尾检查发现上游再前进 +10 后续升）。
2. 按「以 Tauri 实现为唯一功能基准」要求复核 Rune 与 Tauri 的功能/文档一致性，修复过时登记，
   确认 46 工具与壳层能力无遗漏。
3. 参考 darkline / CodeNomad / opencode / refproj/rune 的 rune 用法，做性能、功能与 UI 审计，
   落地本轮可验证的界面与交互细节优化。
4. 完成生产级验证：全量门禁 ×2、静态对齐、无头截图矩阵、release 构建与便携包复验、真窗性能采样，
   同步 README / 验收记录 / 账本。

## Oracle

1. 快照 HEAD = `d58f7ea879c0fd0757fbf0556172a854e539e528`，`fetch-rune-snapshot.sh --check`
   commit 与 lock sha 一致；`cargo check --all-targets` 退出 0。
2. `bash scripts/check.sh` 连续两次全绿，测试数不低于 529 passed / 2 ignored。
3. `node ../../scripts/check-rune-parity.mjs --release` 23/23 通过；`--write` 刷新报告。
4. 52 场景 × 1200×800 与 24 张窄宽（900×640 / 800×600）无头截图全部非空。
5. `cargo build --release --locked --no-default-features` 退出 0；`package.mjs` 产出便携 zip、
   SBOM 与 `.sha256`；`verify-portable.mjs --require-clean` 通过；真窗性能在预算内。
6. 每个节点独立提交并合并 `main` 后推送；文档/账本回填；工作区干净，`main == origin/main`。

## 节点

| 节点 | 范围 | 主要改动 | 验收 |
| --- | --- | --- | --- |
| N0 | 基线与计划 | 拉取主分支并核对全部本地分支已合入；落盘本计划与账本；建分支 `feat/rune-round49-delivery` | `origin/main == main`；无未合并本地分支 |
| N1 | 最新 dev 快照升级 | `.refs/rune` 切到 `d58f7ea8`（含收尾续升）；`Cargo.toml` 快照注释、`scripts/fetch-rune-snapshot.sh`、`Cargo.lock`、README 指纹与实测指标同步 | `cargo check --all-targets` 通过；`fetch-rune-snapshot.sh --check` 一致；`check.sh` 全绿 |
| N2 | 参考审计与功能/文档对齐 | 审计 darkline / CodeNomad / opencode / refproj/rune 最新用法；核对 README「已知边界」与源码实现，修复过时的「尚未实现」登记；复核 Tauri 46 工具核心选项覆盖 | 审计结论入验收记录；README 与源码一致；`check-rune-parity --release` 通过 |
| N3 | UI / 交互 / 性能细节 | 无头截图巡检定位具体瑕疵并修复；新增回归测试；采集新快照性能读数（headless debug） | `check.sh` 全绿且用例数增加；涉及场景截图逐张核对 |
| N4 | 生产交付验证与收尾 | `check.sh` ×2、parity `--release --write`、52 + 24 截图矩阵、release 构建、便携包与复验、真窗性能 3 轮；回填验收记录 / README / 账本；合并推送 | 全部门禁退出 0；`main == origin/main`；工作区干净 |

## 边界（不做）

- 不改 Tauri 参考壳（冻结）、不越界改 GPUI / NSH / mobile-cmp。
- 不关闭上游默认文本质量换取体积；不启用未使用的媒体 / PDF 预览 / 拼写 / web-browser / studio 控件。
- 不实现上游 `CodeEditor` 未提供的绘制钩子、LSP、WYSIWYG；外部阻断项（签名/公证、NVDA/IME 真机、
  跨平台实机、NSH 发行闭环）只如实登记，不伪装完成。
