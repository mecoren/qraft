# Rune 第四十四轮实施计划：最新 dev 快照、Tauri 能力差距与响应式体验收口

> 2026-12-19 · 基线 `main` @ `df29684`（已包含移动端最新合并）
> 目标：以互联网最新 rune / rune-kit `dev` 快照（会话开始 `3132d20`，上游最新 `5b19093e`）继续升级
> `apps/desktop-rune`，以 Tauri 实现为功能/布局基准补齐剩余可落地差距，修复窄窗口布局瑕疵与交互/可访问性细节，
> 最终完成全量验证与生产级 release 交付。
> 完成条件（Oracle）：
> 1. `fetch-rune-snapshot --check` 与快照 commit 一致（收尾前复核上游最新 dev，若前进则续升）。
> 2. `apps/desktop-rune/scripts/check.sh`（fmt / clippy / test）连续两次退出码 0。
> 3. 46 工具 headless 冒烟 ×2、全部无头场景（1200×800 与 900×640/800×600 关键页）退出码 0 且 PNG 非空。
> 4. `check-rune-parity --release` 23/23、`check-gpui-parity` 18/18、三壳报告/外部声明门禁通过。
> 5. release 构建 + 便携 zip + NSIS 安装器 + `verify-portable` + 安装器契约 + 静默安装/启动/卸载 + 真窗/单实例通过；
>    性能门禁（首帧 ≤550ms、RSS ≤100MB、idle CPU ≤1%）满足。
> 6. 每个大步骤独立提交并合并进 `main`，主分支始终可运行；文档/验收/台账同步。
>
> 注：并行会话在共享仓库主工作区切换了分支（`feat/mobile-cmp-v1.1`），本轮在独立 worktree
> `D:\DevTools\project\qraft-rune`（分支 `feat/rune-round44`，基于 `main`）执行，只提交本任务文件，
> 不触碰其它壳/移动端改动；每一步通过 fast-forward 合并进 `main`。

## 0. 基线勘察结论

| 项 | 结论 |
| --- | --- |
| 主分支 | 会话开始 `main` 无其它可合并分支；并行会话随后把移动端合并推进到 `df29684`，本 worktree 已基于最新 `main` |
| rune 快照 | 当前 `.refs/rune` @ `3132d20`；上游 `dev` 最新 `5b19093e`（+23 提交：markdown 5 项修复、kit 控件特性门控、ColorSpan 快速路径、ink cache 共享、tracked read frame 池化、UIA/NVDA 浏览模式修复、表列缩放键盘支持等） |
| 参考项目 | CodeNomad（`rune` + `rune-kit`，`rune::is_headless()`、`CpuFirst`、按需特性裁剪、样式边界策略）、Darkline（`rune` + `rune-kit`，动效/减少动效/可访问性规则、`layer-effects`/`a11y-tree` 等特性组合）、opencode（同生态 rune 主题/组件来源） |
| 已发现差距 | ① 新快照把 `Menu` / `SplitPane` / `ShortcutRecorder` 等迁入新特性（`menu`、`shell-layout`、`extra-widgets`），升级需同步特性；② Markdown 工具栏在 900/800 宽换行成 3–4 行，把固定视口高度算错导致源码编辑器溢出 19px；③ 应用级文件拖入没有整窗可视反馈；④ 若干按钮 helper 未显式 `.press_on_return()` / 焦点可达性需补齐；⑤ 待审计的 Tauri 工具配置项差异 |

## 1. 分阶段原子节点

时间为相对工时估算，以验证命令退出码/截图/tree 几何为准，不以“代码写完”为准。

### P0 基线与计划（0.25h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P0-1 | `git fetch`/`pull --ff-only` 检查主分支与分支可合并项；建独立 worktree | `git worktree list` 含 `qraft-rune`；基于最新 `main`；`git status` 干净 | 5 min |
| P0-2 | 本计划文档 + `.goal-loop-ledger.md` 追加本轮目标行 | 文档入库提交；账本有目标/Oracle/轮次表 | 10 min |

### P1 最新 rune/rune-kit 快照升级（1h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P1-1 | `.refs/rune` 切到上游 `dev` 最新（当前 `5b19093e`），复核 `Cargo.lock` 指纹 | `git -C .refs/rune rev-parse HEAD` 与 `fetch-rune-snapshot.sh --check` 输出一致；脚本 `RUNE_SNAPSHOT_COMMIT` 更新 | 15 min |
| P1-2 | `Cargo.toml` 适配新特性门控（`menu`/`shell-layout`/`extra-widgets` 等），按需更新注释与 `Cargo.lock` | `cargo check --locked`、`cargo test --locked` 编译通过 | 25 min |
| P1-3 | 质量门禁与无头回归：fmt/clippy/test；46 工具冒烟；关键场景截图；parity | `bash scripts/check.sh` 退出 0；无头场景 PNG 非空；`check-rune-parity --release` 通过 | 20 min |

### P2 Tauri 基准能力差距补齐（1.5h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P2-1 | 审计清单落地（工具配置项/模式/选项与壳层能力差异，按证据逐项修补） | 审计列出的可落地差距均有代码/测试/文档证据；不落地项写明理由 | 60 min |
| P2-2 | 新增行为回归测试 | 新增用例在 `cargo test` 通过，覆盖每个修复点 | 20 min |
| P2-3 | 文档同步（README / 能力边界） | 与新行为一致；无占位词 | 10 min |

### P3 布局、拖放与可访问性/动效打磨（1.5h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3-1 | Markdown 工作区响应式布局：工具栏固定 2 行且 900/800 不孤行；窄宽文件动作紧凑化；大纲/分栏最小宽度与源码视口高度计算对齐 | 900×640、800×600 `--tree` 中 `markdown-toolbar` 高度恒为 2 行、`markdown-source-editor` 不超出 `markdown-source-pane`；截图核对 | 35 min |
| P3-2 | 整窗文件拖放反馈：`on_drop_hover_within` 高亮 + 目标工具/打开提示（不阻止子区域 drop） | 状态测试 + headless 渲染断言；拖入/离开/释放后状态清理 | 25 min |
| P3-3 | 可访问性/动效收口：按钮 `.press_on_return()` / `.label()` / `.help()` 缺口补齐；减少动效行为与 Toast/浮层退场周期验证 | 审计脚本/测试通过；`cargo test` 新增断言通过 | 30 min |

### P4 全量验证（1h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P4-1 | `check.sh` ×2、46 工具冒烟 ×2 | 两次退出码 0、pass 数一致 | 25 min |
| P4-2 | 全场景无头矩阵（1200×800 + 900×640/800×600 关键页，含 PDF/Office 样例） | 全部场景退出 0、PNG 非空且非全透明 | 20 min |
| P4-3 | 静态门禁（parity / 三壳 / i18n / 生成物）与 `git diff --check` | 全部退出 0 | 15 min |

### P5 生产交付（1.5h + 构建等待）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P5-1 | `cargo build --release --locked --no-default-features`（fat LTO，后台跑） | release exe 生成；版本信息正确 | 35 min |
| P5-2 | 便携 zip + SHA256 + SBOM + `verify-portable`；NSIS 安装器 + `check-rune-installer` | 体积预算内（zip ≤28MiB、Setup ≤24MB）；校验 5/5；安装器契约 OK | 15 min |
| P5-3 | 静默安装→启动标题→卸载全清；单实例；真实窗口截图/功能走查 | 安装目录/注册表清理；窗口标题 `Qraft`；单实例第二进程快速退出 | 10 min |
| P5-4 | 性能采样 `three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10` | 中位 firstFrame ≤550ms、RSS ≤100MB、idle CPU ≤1% | 5 min |

### P6 文档、验收与交付（0.75h）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P6-1 | `prd/rune-migration/37-round44-verification.md` 验收记录 + 快照 commit/lock 指纹 + 性能/包体读数 | 内容与实际命令输出一致 | 20 min |
| P6-2 | README（快照 commit/lock）、parity-report、三壳对比/交付/执行状态、`.goal-loop-ledger.md` 同步 | `check-rune-parity --release` / `three-shell-parity-report --check` 通过；无过期 commit/读数 | 15 min |
| P6-3 | 每阶段提交并入 `main`；最终状态检查 | `git status` 仅剩既有并行改动（不属于本任务）；`main` 含本轮全部提交且可构建 | 10 min |

## 2. 风险与边界

- 另一并行会话正在主工作区工作；本轮只提交 `apps/desktop-rune`、`scripts`、`prd`、`docs`、`.goal-loop-ledger.md` 中本任务相关文件，
  不 `git add -A`，不回滚/不覆盖其它改动。
- 快照升级若引入编译/行为变化，以 `check.sh` 与无头场景为准逐项修复；不使用稳定旧版替代。
- 既有书面边界（Office 版式还原、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap、PDF CMap/CJK、仅 Windows x64、
  签名/公证/NVDA/IME 真机外部阻塞）不在本轮伪造，继续如实登记。
- 性能采样受同机并行负载影响时如实记录负载与读数，不伪造空载定稿。
