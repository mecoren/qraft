# 20 · desktop-nsh 第 67 轮：nsh nightly（b57d470）+ 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-25）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含测试期 nightly），以冻结的
> `apps/desktop-tauri` 为功能唯一基准完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；每个独立
> 大步骤提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `b838c1b4`（`origin/main` 同步 0/0，工作区干净；远端仅 `origin/main`，无其它分支待合并）。
>
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：`nightly` 通道 `b57d470`（2026-12-23T22:55Z 发布，
>    较上轮 `a6ab419` 领先 80 提交；`nsh 0.11.0 (b57d470 nightly 2026-12-23)`）；生成 Rust workspace
>    的 `nsh-core` / `nsh-base` 等解析到 `git rev=b57d470`；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity` 全通过；
> 4) 三阶段缺口逐项落地并有 Rust 单测或 TSX 断言证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与性能/长会话/视觉/a11y 门禁通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | `git fetch --all --prune && git pull --ff-only origin main` → `b838c1b4` | `git status -sb` clean |
| 其它分支合并 | 远端仅 `origin/main`（无其它分支待合并） | `git branch -r` |
| 最新 nsh | GitHub Release `nightly`：`nsh nightly 2026-12-23 (b57d470)`（2026-12-23T22:55Z 发布，`b57d470b9f8f3b9928378a0e1bf00dbec2f1b466`），较上轮 `a6ab419` 领先 80 提交；最新稳定仍为 `v0.11.0`（`02c8f4f`）；crates.io 最新 `0.11.0` | GitHub API / `nsh --version` = `nsh 0.11.0 (b57d470 nightly 2026-12-23)` |
| nsh Kit | 随 nsh 分发的 `nsh/base` 组件层；`.nsh/rust/Cargo.toml` `[patch.crates-io]` 把 `nsh-base` / `nsh-core` / `nsh-testing` / `nsh-updater` 等全部指向 `git rev=b57d470` | `.nsh/rust/Cargo.lock` `source = "git+...rev=b57d470..."` |
| CLI 安装 | `nightly` Windows zip（143,252,173 B，sha256 `cabe8074041f970205883d0a5d192851915ea2fd34c6eab184e28db4574f161e`）经 `gh-proxy.com` 下载校验后解压覆盖 `%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe` | `nsh --version`；sha256sum 一致 |

## 1. nightly b57d470 相对 a6ab419 的可用增量与迁移点（80 提交）

| 变更 | 本项目影响 | 行动 |
| --- | --- | --- |
| `windows: Expose inline text links as UIA hyperlink elements` / `windows: Leave the IME window to the system for onTextInput views` | UIA 树与 IME 输入路径改进 | Phase 2 复跑 `nsh-a11y.ps1` |
| `rich_editor: Make images blocks with an inline option` / `rich_editor: Shrink images to fit the box their classes give it` | WYSIWYG 图片块与缩放改进 | Phase 1/2 核对 Markdown 图片渲染 |
| `editor: Keep the text between two comments when toggling a block comment` | 编辑器块注释切换修复 | 核对现有编辑器命令 |
| `testing: Commit IME composition on first headless submit` | 无头测试 IME 提交语义 | 可补 IME 组合/提交回归 |
| `listbox: Sync highlighted value when item list update keeps the same index` | 列表高亮同步 | Phase 2 核对下拉/列表 |
| `core: Keep the state of components JS moves to another component` | 跨组件移动状态保持 | 核对 popout/条件渲染 |
| `package: Keep positions in a packaged app's JS errors` | 生产包 JS 错误栈保真 | Phase 3 打包复验 |
| `core: Size an aspectRatio box by the size it is flexed to` / `core: Scroll to the end of the content inside the trailing border` | 布局计算修复 | Phase 2 截图核对 |

## 2. 差距审计（Tauri 冻结参考壳 vs NSH，2026-12-25）

（待三份只读审计结果合入后补齐：壳层/页面、46 工具、4 工作区。）

## 3. 原子节点与验收

### Phase 0 · 工具链升级与基线

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N0.1 | 安装 nsh nightly `b57d470`（CLI + runtime，sha256 校验）；`nsh check` 0 类型错误；`.nsh/rust` 生成 workspace 对齐 git rev `b57d470`；README/parity 口径更新 | `nsh --version` = nightly b57d470；`nsh check` 0 错；生成 workspace `Cargo.toml`/`Cargo.lock` rev 数 30/30 为 b57d470 | 通过 |
| N0.2 | 隔离 `nsh test` 基线；static 门禁 theme/ledger/parity | `nsh test` **353 passed / 0 failed**（Rust 292 + TSX 61）；parity **16/16** + theme + ledger 通过 | 通过 |
| N0.3 | 计划文档落盘；提交 `chore(nsh): 升级 nsh nightly 至 b57d470 并同步工具链口径` → merge main → push | `main == origin/main` | 进行中 |

### Phase 1 · 功能对齐

（待审计结果补齐节点 N1.x。）

### Phase 2 · UI 优化

（待 Phase 1 完成后补齐节点 N2.x。）

### Phase 3 · 性能优化与生产交付

（待 Phase 2 完成后补齐节点 N3.x。）

## 4. 执行与提交纪律

- 每个大步骤一个原子提交，Conventional Commits + 中文描述；提交后 `git merge --no-ff` 回 main 并 `git push origin main`。
- 每步提交前跑定向验证（`nsh check` + 定向 `nsh test --filter` + ext fmt/clippy/test），阶段收口跑全量门禁。
- 不碰 Tauri 冻结参考壳；只读对照。
- 测试数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 独立 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE`；清理只删明确测试目录。
- 过程记录写入 `.goal-loop-ledger.md`（第 67 轮表）。
