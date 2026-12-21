# 第 56 轮 · desktop-nsh / desktop-gpui 端到端交付计划（2026-12-22）

> 目标：把 desktop-nsh / desktop-gpui 升级到互联网最新技术栈（含预发布），以冻结的
> `apps/desktop-tauri` 为功能 / 业务能力唯一基准、现有 Linear UI 为视觉基准，按
> 「阶段一 功能对齐 → 阶段二 UI 优化 → 阶段三 性能优化」推进，逐原子节点提交、合并 `main`
> 并推送，最终完成全量门禁与生产级交付。
> 账本：仓库根 `.goal-loop-ledger.md`「第 56 轮 · NSH/GPUI 三阶段交付」。

## 0. 技术栈核验（2026-12-22）

| 依赖 | 互联网最新版本（核验来源） | 项目锁定 | 结论 |
| --- | --- | --- | --- |
| gpui-kit | **1.1.0**（crates.io 2026-12-21T03:08Z；GitHub release `v1.1.0`） | `=1.1.0`（本轮由 `1.0.0` 升级） | 升级；gpui-base / gpui-component / gpui-kit-assets 同步 1.1.0；无 1.0 破坏性变更 |
| gpui | **0.3.0**（crates.io 2026-12-09） | 由 gpui-kit `gpui-pre` 特性钉 `=0.3.0` | 已是官方最新 gpui crate |
| gpui-fast（可选后端） | **0.1.24**（crates.io 2026-12-21） | 未启用 | 可选替代后端；本轮保留官方 gpui 0.3.0 + `vendor/gpui_platform_windows` 按需帧补丁（避免空闲 CPU 回归），记录为后续性能评估项 |
| nsh CLI | **0.10.1**（crates.io 2026-12-18；GitHub tag `v0.10.1` = `b799cb0`） | 0.10.1（`~/.cargo/bin/nsh.exe` = `nsh 0.10.1 (b799cb0)`） | 已是互联网最新版本 |
| nsh-core / nsh-base / nsh-updater | **0.10.1**（crates.io 2026-12-18） | 0.10.1（ext `qraft-native`） | 同步最新；`nsh.json` `nsh >=0.10.1` |
| nsh nightly（预发布） | 2026-12-21 `31e5a00`（GitHub `nightly`） | 不采用 | main 快照仍为 `0.10.0` 版本、与 `nsh-core 0.10.1` 不兼容；不是更新版本（上一轮已实测） |

核验命令：`curl https://crates.io/api/v1/crates/{gpui-kit,gpui,gpui-fast,nsh-cli,nsh-core,nsh-base,nsh-updater}`、
`git ls-remote --tags https://github.com/longbridge/nsh` / `gpui-kit`、`~/.cargo/bin/nsh.exe --version`。
说明：PATH 首位 `%LOCALAPPDATA%\nsh\bin\nsh.exe` 为旧 nightly `0.10.0 (f82061a)`，本机所有 nsh 命令使用
`%USERPROFILE%\.cargo\bin\nsh.exe`（0.10.1）。

## 1. 阶段与原子节点

> 每个节点完成即：验证 → 提交（Conventional Commits 中文单行）→ `git merge --no-ff` 到 `main` →
> 推送 `origin/main`，保持主分支始终可运行。

### 阶段 0 · 基线（S0，预计 30 分钟）

| 节点 | 交付内容 | 验收条件（Oracle） | 预估 |
| --- | --- | --- | --- |
| S0.1 | `git fetch` 同步 `origin/main`（`2289e33f` 含 Rune 快照升级）；核验全部本地/远端分支已合入 `main` | `git branch -a --no-merged main` 为空；`main == origin/main` | 5 min |
| S0.2 | 版本核验（见 §0）与本计划落盘 | 文档含 crates.io / GitHub 证据与 nsh nightly 不采用理由 | 10 min |
| S0.3 | GPUI 升级 gpui-kit `1.0.0 → 1.1.0`（dependencies + dev-dependencies + `Cargo.lock`） | `cargo check --locked --all-targets` 通过；`cargo test --locked` **652 passed**；`cargo fmt --check` 通过 | 15 min |

### 阶段 1 · 功能对齐（Tauri 唯一基准，预计 5–6 小时）

| 节点 | 壳 | 交付内容（Tauri 基准） | 验收条件（Oracle） | 预估 |
| --- | --- | --- | --- | --- |
| N1 | NSH | **JSON 格式化器多文档工作区**（Tauri `JsonFormatter` / `jsonFormatterStore`）：复用 `TabStrip`，新建/切换/关闭/固定/重命名/移动/拖拽排序/中键关闭；每文档独立内容；`prefs.load_tool/save_tool` 持久化 `json_formatter_docs_v1`（800ms 防抖 + untouched 守卫）；历史记录沿用 | `nsh check` 0 错；隔离目录 `nsh test` 全绿（新增多文档断言）；`check-nsh-parity` 13/13 | 90 min |
| N2 | NSH | **文本比较多文档工作区 + 同步滚动核对**（Tauri `TextCompare` / `textCompareStore` / `TextDiffView`）：TabStrip 多文档（左/右内容、固定/重命名/关闭）、持久化 `text_compare_docs_v1`、选项持久化 `text_compare_options_v1`；核对/补齐 DiffView 分屏同步滚动与切换按钮 | `nsh test` 全绿（新增比较多文档/同步滚动断言）；parity 13/13 | 90 min |
| N3 | NSH | **全局搜索增强**（Tauri `SearchDialog`）：文本命中按文件分组、行内命中高亮、分页（每批 50 /「加载更多」）、分组计数 `已载入/总数`、逐文件替换 + 全部替换汇总 | `nsh test` 全绿（分组/高亮/分页/逐文件替换断言）；parity 13/13 | 60 min |
| N4 | NSH | **编辑器词级补全**（Tauri Monaco 补全 / GPUI `completion.rs` 词级补全）：`nsh/base Editor` `completion` + `onCompletionRequest` + `presentCompletions`，从当前缓冲提取词项、按前缀过滤、按词频排序 | `nsh test` 全绿（补全候选/接受断言）；ext `cargo clippy/test` 不受影响 | 60 min |
| G1 | GPUI | **字号 / 字重设置档位恢复**（Tauri 5 档字号 × 5 档字重）：`settings.rs` 字体页接入 5×5 选择器、`apply_typography` 恢复 rem 基准（`13.125–20.625px`）与字重（300–700）；默认 `standard` + `regular` 保持现有 Linear 15px/400 外观 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked` 全绿（含新增/更新断言） | 45 min |
| G2（stretch） | GPUI | 文本编辑器 Markdown 三视图（Tauri `EditorWorkbench` 编辑/分屏/预览）：如时间允许复用 `logic::markdown` + `markdown_editor` 预览渲染；否则按 CAP-04 维持书面非目标登记 | 若实现：`cargo test` 全绿 + 台账更新；若不做：文档明确登记 | 视余量 |

保持原有书面非目标（不因本轮改视觉）：GPUI Linear 单设计语言与 5 套 Tauri 预设色板不替换（用户要求
「以现有 UI 为准」）；CAP-03 Office 版式还原、CAP-04 Markdown WYSIWYG 富文本内核、LSP 语言服务仍为
明确非目标，台账/README 保持诚实登记。

### 阶段 2 · UI 优化（预计 1–1.5 小时）

| 节点 | 壳 | 交付内容 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| U1 | NSH | 新多文档视图与全局搜索的 Linear 视觉一致性：标签条/动作按钮/分组标题/空态/焦点环/hover 过渡；`TabStrip` 无障碍与 `motionMs` 动效常量统一；核对 Tauri 布局（分栏、26/28px 标题栏、两端对齐） | `nsh test` 全绿；无溢出/遮挡截图走查（`App.test.tsx` 断言或无头尺寸断言） | 45 min |
| U2 | GPUI | 采用 gpui-kit 1.1.0 可用能力，不破坏现有视觉：`accessibility_id` 补齐、设置页搜索清除按钮生效复核、Tab 拖拽/键盘语义走查、设置字体新行对齐现有行列规范 | `cargo test` 全绿；`check-gpui-parity --release` 18/18 | 45 min |

### 阶段 3 · 性能优化（预计 2–3 小时含构建）

| 节点 | 壳 | 交付内容 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| P1 | NSH | 性能探针 3 轮（`apps/desktop-nsh/scripts/nsh-perf.ps1 -Enforce`）；如首帧/RSS 异常则定位优化；`nsh package` + `package-windows.mjs` 重打包、`check-nsh-release-assets`、SBOM | `BUDGET_OK`（启动 ≤550ms / RSS ≤100MB / CPU ≤1%）；`check-nsh-release-assets --dir dist/nsh` PASS | 60–90 min |
| P2 | GPUI | release 重建（`cargo build --release --locked`）；`gpui-perf.ps1` 3 轮对比 1.1.0 升级前后；`check-gpui-budgets --strict`；预算内或如实登记；便携包更新 | `check-gpui-budgets --strict` 通过；性能读数落盘 `dist/` 并写入文档；启动 ≤550ms 或 A/B 证据登记 | 60–90 min |

### 交付（D1，预计 30 分钟）

| 节点 | 交付内容 | 验收条件 |
| --- | --- | --- |
| D1 | 全量门禁 ×2：NSH `nsh check` + 隔离 `nsh test` + `check-nsh-parity` + ext `fmt/clippy/test`；GPUI `fmt --check` + `clippy -D warnings` + `test --locked` + `check-gpui-parity --release` + `check-gpui-ledger --strict`；文档/账本/`four-shell-scorecard.mjs` 刷新；外部 gate 复核 | 全部退出码 0；`main == origin/main`；工作树仅剩允许的产物/账本状态；最终回复附验证输出证据 |

## 2. 风险与边界

- **GPUI/NSH 构建不可并行**：共享 `~/.cargo/targets/shared-deps` 会在并行时触发 `proc-macro2` 探针 `os error 5`；
  所有 cargo / nsh 构建串行执行。
- **本机 `CARGO_TARGET_DIR=C:\wt`**：本机 cargo 实际固定 `./target`；产物核对以 app 内 `target/` 时间戳为准。
- **release 构建耗时**：GPUI release ~40min、NSH `nsh package` ~35min，安排在阶段 3 顺序执行。
- **外部阻塞**：签名/公证、macOS/Linux 真机、NVDA/IME、NSH 生产 `updater.publicKey` 与真实 Release 端到端仍为
  BLOCKED（`node scripts/check-three-shell-external.mjs` 如实登记），不因本轮变更。
- **不破坏既有契约**：`prefs.json` / `editor-workspace.json` 沿用原字段；新增工具文档 prefs key 用新键，
  读取侧做字段缺省与类型守卫。

## 3. 执行结果（2026-12-22）

| 节点 | 结果 | 验证读数 |
| --- | --- | --- |
| S0 | 同步 `origin/main` + 分支核验；版本核验（gpui-kit 1.1.0 / gpui 0.3.0 / gpui-fast 0.1.24 可选；nsh 0.10.1，nightly 2026-12-21 仍 0.10.0 不兼容不采用）；GPUI 升 gpui-kit `=1.1.0` + lock；计划落盘 | `cargo check --all-targets` 通过（4m38s）；`cargo test --locked` **652 passed**；`git branch -a --no-merged main` 为空 |
| N1 | NSH JSON 格式化器多文档工作区（TabStrip 新建/切换/关闭确认/固定/重命名/移动/拖拽排序/中键关闭；`json_formatter_docs_v1` 持久化 + 首行派生标题） | `nsh check` 0 错误；`nsh test` **301 passed**；parity 13/13 |
| N2 | NSH 文本比较多文档工作区（左右内容独立、`text_compare_docs_v1` + `text_compare_options_v1` 持久化；DiffView 分屏行对齐单滚动天然同步滚动） | `nsh check` 0 错误；`nsh test` **302 passed**；parity 13/13 |
| N3 | NSH 全局搜索增强（按文件分组 + 行内命中高亮 + 每文件 50 条批次「加载更多」+ 逐文件替换 + 计数 `已载入/总数`） | `nsh check` 0 错误；`nsh test` **303 passed**；parity 13/13 |
| N4 | NSH 编辑器词级补全（文档标识符前缀 ≥2、最多 50 条、10 万字符扫描窗；`completion` + `onCompletionRequest` → `presentCompletions`；工具栏「补全」按钮） | `nsh check` 0 错误；`nsh test` **304 passed**（含纯函数候选排序断言）；parity 13/13 |
| G1 | GPUI 字号/字重设置恢复（5 档字号 × 5 档字重分段控件；`apply_typography` 恢复 rem 与字重；palette/外观切换重应用；默认 standard/regular 保持 15px/400 Linear 外观；About 更新 gpui-kit 1.1；parity 锁版契约 1.1.0） | `cargo fmt --check` / `clippy --all-targets -- -D warnings` 通过；`cargo test --locked` **652 passed**；parity **18/18**；ledger/tools 通过 |
| U1 | NSH 窄窗工具栏换行（文本比较工具栏、JSON 输出头部 `flex-wrap`）+ `TabStrip` tablist/tab/selected 可访问性；GPUI 采用 1.1.0 `accessibility_id`（字号/字重分段组与选项、字体族 Select） | NSH `nsh check` 0 错误 + `nsh test` **304 passed**；GPUI `fmt --check` / `clippy -D warnings` / `test --locked` **652 passed** |
| P1 | NSH release 重打包（`nsh package` 复用缓存 runner 3.7s + `package-windows.mjs --skip-build`）与资产校验；GPUI release 重建（19m01s）+ 便携包 + 预算门禁 + 性能采样 | NSH：TSX bundle 657.5 KB js / 740.3 KB bytecode；Qraft.exe 81,452,032 B；便携 zip 32,857,711 B；更新归档 34,007,302 B；`check-nsh-release-assets` PASS；`nsh-perf` **BUDGET_OK 346.7ms / 85.17MB / 0%**（安静窗口；首测负载 55% 作废）。GPUI：exe 70,628,352 B / zip 25,131,457 B；`check-gpui-budgets --strict` 通过；`gpui-perf` 中位 **528ms external / 466ms firstFrame（≤550ms 首次通过）/ 69.1MB / 0.31%**（负载 71%） |
| D1 | 全量门禁 ×2、文档与评分刷新、外部 gate 复核、最终合并推送（见账本） | 通过：NSH `nsh check` 0 错误、隔离 `nsh test` **304 passed ×2**、ext fmt/clippy/test（266 passed）、`check-nsh-parity` **13/13**；GPUI `cargo fmt --check`、`clippy --all-targets -- -D warnings`、`cargo test --locked` **652 passed ×2**、`check-gpui-parity --release` **18/18**、`check-gpui-ledger --strict` / `check-gpui-tools` 通过；`check-nsh-release-assets` PASS、`check-gpui-budgets --strict` 通过、`check-three-shell-external` PASS 0 / BLOCKED 13 状态一致、`four-shell-scorecard` 校验通过（Tauri 89.00 / GPUI 83.40 / Rune 86.70 / NSH 78.60） |
