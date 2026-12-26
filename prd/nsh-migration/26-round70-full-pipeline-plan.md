# 26 · desktop-nsh 第 70 轮：nsh nightly（64ccb79 / 0.11.1）+ 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-27）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含 nightly），以冻结的
> `apps/desktop-tauri` 为功能唯一基准，完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；
> 每个独立大步骤提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `71c2bac2`（`main == origin/main`；第 69 轮全部提交/验收文档/账本已合入并推送；
> 本地 `nsh-round69-*` 分支均已合并，无待合并分支；工作区干净）。
>
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：复核 GitHub Release `nightly` 最新为 `64ccb79`
>    （2026-12-26T12:22:32Z，`nsh 0.11.1 (64ccb79 nightly 2026-12-26)`）；上游 `main` 领先的 82 个
>    提交尚未发布为 nightly 包，不构成可下载版本；crates.io `nsh-core` / `nsh-base` 最新 `0.11.1`
>    与 ext 一致；`.nsh/rust` 30 处全部 `git rev=64ccb79`；若工作期间出现更新 nightly 则升级并全量重验；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
>    根 workspace `fmt/clippy/test` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity` 全通过；
> 4) 三阶段缺口逐项落地并有 Rust 单测或 TSX 断言证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与 perf/长会话/视觉/UIA 门禁通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`、工作区干净。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | `main` @ `71c2bac2`，`git fetch --all --prune` 后与 `origin/main` 0/0 | `git status -sb` |
| 其它分支合并 | 本地 `nsh-round69-*` 12 个分支均 `--merged main`；远端仅 `refs/heads/main` | `git branch --merged main` / `git ls-remote --heads origin` |
| 最新 nsh | GitHub Release `nightly`：`nsh nightly 2026-12-26 (64ccb79)`（2026-12-26T12:22:32Z，`nsh-release.json` version `0.11.1`，commit `64ccb79c3b10ca01f56dbddbcb5104a351e8c800`）；上游 `main` 领先 82 提交但未发布 nightly 包 | `nsh --version` = `nsh 0.11.1 (64ccb79 nightly 2026-12-26)` |
| nsh Kit | ext `nsh-core` / `nsh-macros` = `0.11.1`（crates.io 最新 `0.11.1`）；`.nsh/rust` `[patch.crates-io]` / `Cargo.lock` 30 处全部指向 `git rev=64ccb79` | ext `Cargo.lock`；`.nsh/rust` rev 30/30 |
| 基线 | `nsh check` 0；隔离 `nsh test` **424 passed / 0 failed**（2m10s）；ext 344；根 workspace 709 / 2 ignored；parity 16/16 + theme + ledger | 本轮 Phase 0 实测 |

## 1. 差距审计（Tauri 冻结参考壳 vs NSH，2026-12-27）

第 69 轮验收 §4 登记「本轮未纳入」的工具级差距，本轮作为 Phase 1 主线闭合：

- **二维码生成**：Tauri 预览标题栏可分别导出 PNG / SVG（`qr-export-png` / `qr-export-svg`，任意输入下都可用）；
  NSH 目前只能在生成前用格式分段选择单一格式再「保存结果」，缺同时导出另一种格式的入口。
- **证书解析**：Tauri 解析结果按「基本信息 / 有效期 / 签名与公钥 / 指纹 / 扩展」分节，扩展列表带 `critical`
  红色标记；NSH 扩展只作为扁平的 `Extension: …` 文本行混在 rows 里，没有结构化扩展列表与 critical 徽标。
- **文件拖放区**：Tauri 哈希 / GZip / Base64 文件模式 / 视频转 GIF 都有拖放区与点击选择；NSH 只有路径输入框 +
  选择按钮，且 `files.rs` 的 `tool_accepts_file` 未接受 hash / gzip / base64，窗口拖放会落到默认路由。
- **Base64 媒体预览**（已登记边界）：NSH 已有图片内嵌预览与音视频/PDF 二进制卡片（保存另存）；内嵌媒体播放
  受 NSH 无媒体播放/iframe 能力约束，保持登记边界，不冒称完成。

## 2. 原子节点与验收

### Phase 0 · 工具链与基线（预估 0.3h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N0.1 | 复核互联网最新 nightly `64ccb79` / crates.io `0.11.1` 与 `.nsh/rust` 30/30；确认无待合并分支；基线 `nsh check` / 隔离 `nsh test` / ext / 根 workspace / static 门禁 | 版本输出、424 passed、parity 16/16 + theme + ledger | 通过 |
| N0.2 | 计划文档落盘 + 账本第 70 轮开篇；提交合并推送 | `main == origin/main` | 待办 |

### Phase 1 · 功能对齐（预估 2–3h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N1.1 二维码双格式导出 | `QrCodeView` 预览标题栏新增 PNG / SVG 导出按钮（`qr-export-png` / `qr-export-svg`），复用 `tools.run`（覆盖 `format`）分别生成并保存；不改变当前预览态 | TSX 用例断言两按钮可见且导出走对应格式；ext `qr_generate` / `qr_generate_png` 既有单测；`nsh check` 0 | 通过（`exportQrCode` 覆盖 format：PNG 写原始字节 / SVG 写文本；顺带修复粘贴/拖放图片自动切读取模式；定向 TSX 用例通过） |
| N1.2 证书扩展结构化与 critical 标记 | ext `certificate_extra` 将 `Extension:` 行解析为 `extensions: [{name, oid, critical, summary}]`；TSX 解析结果新增「扩展」区（类型 + critical 徽标 + summary），保留扁平 rows 与 ASN.1 | Rust 单测（critical / 非 critical / summary 字段）+ TSX 用例（扩展区、`cert-ext-critical`）；全量 `nsh test` | 通过（Rust `certificate_extra_exposes_structured_extensions` + TSX `cert-extensions`/`cert-ext-critical`/自签名状态条断言通过） |
| N1.3 工具文件拖放区与拖放接收 | `files.rs` `tool_accepts_file` 纳入 hash / gzip / base64；`HashView` / `GzipView` / `Base64View` / `VideoToGifView` 根视图 `onFileDrop` + 可见拖放区（拖放高亮 + 点击选择）；hash 切换 `source=file` 并流式哈希；gzip 切 `source=file` 并按 `.gz` 推断方向；base64 按扩展名切 `image/audio/video/pdf/binary` 并编码；video 填路径；QR 图片工具保持既有 | Rust `tool_accepts_file` 单测；TSX 用例（四工具 `dropFiles` 后状态/输出/字段断言）；全量 `nsh test` | 通过（`DropZone` 组件 + `runWithParams`/`base64ModeForPath`；`usesFilePathInput` 仅 base64 编码态走路径；routing `openIntoCurrentTool` 覆盖 hash/gzip/base64/qrcode；Rust 2 单测 + 定向 TSX 3 用例通过） |

### Phase 2 · UI 优化（预估 1–1.5h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N2.1 新界面与交互细节 | 拖放区空态居中、拖放悬停高亮（`onFileDragEnter` / `onFileDragLeave`）、焦点环与可访问标签；二维码导出按钮与证书扩展区延续 Linear 令牌/双语 `pick`；窄窗换行检查 | `nsh check` 0；TSX 定向用例；1200×800 / 960×640 视觉矩阵 | 通过（导出按钮加提示气泡与 `shrink-0`；DropZone 拖放高亮/居中；全部纵向 `Scroll` 统一 nightly `wheelMomentum`（14 个视图 + 侧栏/欢迎/弹层由 `smoothWheel` 迁移）；`nsh check` 0） |
| N2.2 可访问性与视觉走查 | 新扩展列表/拖放区/导出按钮语义；`nsh-a11y.ps1` 记录节点数/未命名数；`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 重建并目检 | UIA `unnamedInteractive=0` 且节点数不降；16/16 非空 + RMSE PASS + 目检 | 通过（UIA nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True；视觉矩阵 16/16 非空 + RMSE 16/16 PASS 0% + 基线提升；实拍复检 QR 双导出与证书扩展/自签名布局无裁切） |

### Phase 3 · 性能优化与生产交付（预估 3–4h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N3.1 性能优化落地 | 文本比较语言推断缓存（路径/扩展名 → 语言 Map 缓存，减少每帧重复推断）；证书扩展解析/二维码导出路径按需派生；复核既有 `wordTableGrid` / JSON 转义 / 文本处理统计缓存回归 | 定向用例 + 全量 `nsh test`；代码审阅 | 通过（`utf8Bytes` / `charCount` 由单槽改 8 槽有界 Map，Base64/文本处理同帧读输入与输出不再互相驱逐；语言推断仅在打开文件时调用无热路径，复核既有缓存回归仍在；`nsh check` 0） |
| N3.2 全量测试与静态门禁 | 隔离 `nsh test` ×2；ext fmt/clippy/test；根 workspace fmt/clippy/test；parity/theme/ledger | 全绿 | 通过（隔离 `nsh test` **425 passed / 0 failed ×2**（6m37s / 4m5s）；ext **345 passed** + fmt/clippy；根 **719 passed / 0 failed / 2 ignored** + fmt/clippy；parity 16/16 + theme + ledger） |
| N3.3 Release 与门禁 | `nsh package --target windows` 重建 + `package-windows.mjs` 便携/SBOM/签名清单 + NSIS Setup；`check-nsh-release-assets`；`nsh-perf.ps1 -Enforce`、`nsh-long-session.ps1 -Enforce`、视觉矩阵、`nsh-a11y.ps1`、`check-three-shell-external.mjs` | 验收记录 `27-round70-verification.md`：资产 9/9 PASS、perf/长会话 BUDGET_OK、视觉/UIA 通过、测试全绿 | 通过（runner 14m31s / bundle 800.3KB js + 1.0MB bytecode；exe 56,764,416B / zip 22,324,409B / archive 23,840,970B / Setup 16,993,599B / SBOM 477 / sig 89B；资产 9/9；perf 中位 497.7ms / 80.55MB / 0% BUDGET_OK；长会话 +1.35MB 1.7%；视觉 16/16 RMSE 0%；UIA 81/51/0；external PASS 0 / BLOCKED 13） |
| N3.4 交付收口 | README/verification/ledger/performance-baseline 同步；隔离 `nsh test` ×2；提交合并推送 | `main == origin/main`；工作区干净 | 通过（收口文档提交合并推送） |

## 3. 执行与提交纪律

- 每个大步骤一个原子提交，Conventional Commits + 中文描述；提交后 `git merge --no-ff` 回 main 并 `git push origin main`。
- 每步提交前跑定向验证（`nsh check` + 定向 `nsh test --filter` + ext fmt/clippy/test），阶段收口跑全量门禁。
- 不碰 Tauri 冻结参考壳；只读对照。不触碰工作区外其它项目进程（同机其它会话共用 nsh / cargo 缓存，注意不要并行压测）。
- 测试数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 独立 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE/MD_ASSETS`；清理只删明确测试目录并断言前缀。
- 过程记录写入 `.goal-loop-ledger.md`（第 70 轮表）。
