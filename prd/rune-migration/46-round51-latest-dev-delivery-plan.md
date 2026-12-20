# Rune 第 51 轮：最新 dev 快照升级与端到端生产交付计划

> 2026-12-20 · 基线 `main @ ce6a30d3`（`main == origin/main`，本地无未合并分支，工作区干净）
> 范围：`apps/desktop-rune`、rune 快照依赖与对应文档；逐节点提交、`--no-ff` 合并 `main` 并推送，
> 保持主分支始终可运行。

## 目标

1. **技术栈最新版本**：把本地 rune / rune-kit 快照升级到 GitHub `anomalyco/rune`
   `refs/heads/dev` 当前最新 `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`
   （2026-12-20 14:42 +1100；相对第 50 轮记录的 `2d290c88` 再前进 23 提交，工作区实际快照
   原落在旧提交 `e3e36f92e`，一并升至最新）。
2. **以 Tauri 为唯一功能基准**：逐工具对照 `apps/desktop-tauri`（冻结参考壳）的页面布局与
   功能模块，复核 46 工具与壳层能力无遗漏，补齐可落地的差距。
3. **参考项目审计**：依据 `refproj/opencode`、`refproj/opencode-rune`、`refproj/rune`、
   `refproj/CodeNomad`、`refproj/darkline` 的最新 rune 用法，对性能、功能与 UI/布局做审计，
   落地可验证的修复与优化，严格保持现有 Linear 设计语言。
4. **生产级交付**：全量门禁 ×2、静态对齐、52 场景 + 24 窄宽无头截图矩阵、release 构建与
   便携包复验、真窗性能 3 轮采样，同步 README / 验收记录 / 账本。

## Oracle

1. 快照 HEAD = `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`，`fetch-rune-snapshot.sh --check`
   commit 与 lock sha 一致；`cargo check --locked --all-targets` 退出 0。
2. `bash scripts/check.sh` 连续两次全绿，测试数不低于 533 passed / 2 ignored。
3. `node ../../scripts/check-rune-parity.mjs --release` 23/23 通过，`--write` 刷新报告；
   `node scripts/check-rune-installer.mjs` 与 `node scripts/release.mjs --check` 通过。
4. 52 场景 × 1200×800 与 24 张窄宽（900×640 / 800×600）无头截图全部非空；改动涉及场景逐张核对。
5. `cargo build --release --locked --no-default-features` 退出 0；`package.mjs` 产出便携 zip、
   SHA256 与 SBOM；`verify-portable.mjs --require-clean` 通过；真窗性能 3 轮满足预算
   （firstFrame ≤ 550ms / RSS ≤ 100MB / idle CPU ≤ 1%）。
6. 每个节点独立提交并合并 `main` 后推送；文档 / 账本回填；工作区干净，`main == origin/main`。

## 节点（含交付物、验收与预估时间）

| 节点 | 预估 | 范围与改动 | 交付物 / 验收 |
| --- | --- | --- | --- |
| N0 | 10min | 拉取核对 `main == origin/main`；确认全部本地分支已合入；建分支 `feat/rune-round51-delivery`；落盘本计划与账本 | 无未合并本地分支；计划 / 账本落盘；N0 提交合并推送 |
| N1 | 30min | 快照升级 `→ c5cfdca44d`：`.refs/rune` 切到上游最新；同步 `Cargo.toml` 注释、`scripts/fetch-rune-snapshot.sh`、README 快照指纹与提交跨度；核对上游 `Cargo.toml` / `Cargo.lock`（仅 `rune-kit` 新增测试声明，lock 指纹不变） | `fetch-rune-snapshot.sh --check` commit + lock sha 一致；`cargo check --locked --all-targets` 通过；`check.sh` 全绿；N1 提交合并推送 |
| N2 | 60min | 参考项目审计（opencode / opencode-rune / rune / CodeNomad / darkline）与 Tauri 基准逐工具 / 页面布局核对；定位功能缺口与布局 / 视觉 / 交互瑕疵并修复，补回归测试 | 审计结论入验收记录；README 与源码一致；`check-rune-parity --release` 通过；`check.sh` 全绿且修复有回归覆盖；N2 提交合并推送 |
| N3 | 45min | 交互 / 性能细节：基于 rune 新快照能力（paint/layout/text/render 优化、motion 修复）与参考项目做法，优化动效、虚拟列表、焦点/滚动与窄宽边界；采集 debug 无头性能与节点指标 | 定向回归通过；指标读数记录；N3 提交合并推送 |
| N4 | 150min | 生产交付验证：`check.sh` ×2、parity `--release --write`、installer / release `--check`、52 + 24 截图矩阵、`cargo build --release --locked --no-default-features`、`package.mjs`、`verify-portable --require-clean`、真窗性能 3 轮；回填 `47-round51-verification.md`、README / parity / 账本；最终核对并推送 | 全部门禁退出 0；验收记录落盘；`main == origin/main`；工作区干净 |

## 边界（不做）

- 不改 Tauri 参考壳（冻结）、不越界改 GPUI / NSH / mobile-cmp。
- 不关闭上游默认文本质量换取体积；不启用未使用的媒体 / PDF 预览 / 拼写 / web-browser / studio 控件。
- 不实现上游 `CodeEditor` 未提供的绘制钩子、LSP、WYSIWYG；外部阻断项（签名 / 公证、NVDA/IME 真机、
  跨平台实机）只如实登记，不伪装完成。
