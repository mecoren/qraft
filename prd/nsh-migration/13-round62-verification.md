# NSH 第 62 轮：包体下探 + Office 幻灯片图片 + 可访问性/隔离修复验收（2026-12-23）

> 基线：第 61 轮 NSH **90.00**（Tauri 89.00 / GPUI 94.55 / Rune 93.50）。
> 范围：`apps/desktop-nsh`（TSX + ext `qraft-native` + `.cargo/config.toml` + `package-windows.mjs`）、
> `scripts/nsh-a11y.ps1`、能力台账与评分/文档。外部 gate（NVDA/IME、Authenticode、真实 Release 端到端、多平台发布资产）仍按 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 包体下探 | 新增 `apps/desktop-nsh/.cargo/config.toml`：将 `nsh package` 使用的 `profile.runner`（继承 release）覆盖为 `opt-level = "z"`，并覆盖 nsh 默认 `s` 的 46 个 UI/字体/图片依赖；`package-windows.mjs` 改优先 7-Zip Deflate `-mx=9` 压缩（保留 PowerShell 回退）。重建 26m46s：`Qraft.exe` **58,064,384 B（55.37MiB）**（原 81,799,680 B / 78.01MiB）、便携 zip **22,606,757 B（21.56MiB）**（原 32,993,594 B / 31.47MiB）、更新归档 **34,212,695 B**（原 44,208,237 B）、bundle 679.3 KB js / 766.2 KB bytecode；`latest.json.sig` + SHA256SUMS 重签通过 | `apps/desktop-nsh/.cargo/config.toml`、`scripts/package-windows.mjs`、`dist/nsh/SHA256SUMS.txt`、`dist/nsh-package-round62.log` |
| N2 Office 能力 | 复用共享 `office` 解析 PPT slide rels + `ppt/media`：`SlideDto` 新增 `images[{dataUri,alt}]`（`office_image_data_uri` 与 Word 版式同口径，base64 编码；`#[serde(default)]` 兼容旧 DTO），`OfficeSlidesView` 按页渲染 240×135 contain 图片；新增 Rust 回归 `office_open_slides_expose_embedded_images` | `ext/qraft-native/src/workspaces.rs`、`src/api.ts`、`src/workspaces/office.tsx`；能力台账 CAP-03 转已实现、CAP-09 登记动画降级；101 行 = 已实现 93 / 降级 8 / 砍掉 0 = 7.9% |
| N3 可访问性 | 新增 `scripts/nsh-a11y.ps1`：UIAutomationClient 读取 NSH Windows runtime 真实 UIA 树（非 NVDA），隔离 `QRAFT_NSH_*` 环境，断言菜单栏/侧栏主导航/工具行/设置关于/0 未命名交互 | `dist/nsh-a11y-r62.json`：**nodes=82 / interactive=52 / unnamedInteractive=0 / passed=True** |
| N4 隔离修复 | `store::init_store` 改用 `PrefsStore::load_with_config(prefs_path(), Some(shared_config_path()))`，使 `QRAFT_NSH_CONFIG` 真正隔离共享 config，避免测试/多档案串读生产 `config.json` 的 palette/themeMode（此前导致 `nsh test` 中 settings 语言/主题测试超时并级联 17 例）；默认路径不变，release 行为一致 | `ext/qraft-native/src/store.rs`；`nsh test` **320 passed / 0 failed ×2** |
| N5 性能/长会话/视觉 | `nsh-perf.ps1` 3 轮（负载 26%→11% 安静窗口 r62b）：startup 626.4/410.3/344.5ms 中位 **410.3ms**、RSS 85.62/84.71/83.84MB 中位 **84.71MB**、空闲 CPU 0/0/0%；`nsh-long-session.ps1 -Rounds 3 -SampleSeconds 40 -Enforce`：3 轮×46 工具 138 次打开 RSS 47.11→峰值 78.38MB、稳态 78.26→78.38MB（+0.15%）、尾部极差 0.01MB；视觉矩阵对基线 16/16 通过（RMSE 0%–0.86% ≤2.5%） | `dist/perf-2026-12-23-nsh-r62b.json`、`dist/nsh-long-session-2026-12-23-r62.json`、`dist/nsh-visual-r62.log`、`dist/visual/current/rmse.json` |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型/静态检查 | `cd apps/desktop-nsh && nsh check` | 通过（0 类型错误） |
| 无头测试（隔离 ×2） | 隔离 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE` + `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`，全新 `{}` 文件 | **320 passed / 0 failed ×2**（52.7s / 45.7s；Rust 277 + TSX 43） |
| Rust 格式/clippy/单测 | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt 通过；clippy 通过（仅既有 MSRV 警告）；**277 passed / 0 failed** |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` | **16/16**（含主题、能力台账 101 行 7.9%、视觉矩阵与签名门禁） |
| 能力台账 | `node scripts/check-nsh-ledger.mjs` | tools 46/46 · rows 101 · 已实现 93 / 降级 8 / 砍掉 0 · **7.9%** ≤30% — 通过 |
| 主题 WCAG | `node scripts/check-nsh-theme.mjs` | 7 套预设 / 35 项 token 全部通过 |
| 发版资产 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（exe 58,064,384 B / zip 22,606,757 B / archive 34,212,695 B / SBOM 465 / `latest.json.sig`） |
| UIA 走查 | `powershell -File scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r62.json` | **82 节点 / 52 交互 / 0 未命名 / passed=True**（非 NVDA） |
| 视觉矩阵 | `run-visual-matrix.ps1 -Shell nsh -Baseline dist/visual/baseline` | 16/16 通过（RMSE 0%–0.86%） |
| 长会话 | `nsh-long-session.ps1 -Rounds 3 -SampleSeconds 40 -Enforce` | 138 次打开，稳态 +0.15% / 尾部 0.01MB — BUDGET_OK |
| 外部验证 | `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

说明：`store.rs` 的 config 隔离修复在 release 重建之后合入；默认路径下 `shared_config_path()` 与 `qraft_runtime::paths::config_path()` 相同，生产行为不变，仅在 `QRAFT_NSH_CONFIG` 覆盖时生效（已由隔离 `nsh test` 验证）。

## 3. 性能与评分

- `nsh-perf.ps1 -Rounds 3 -IdleSeconds 3`（`dist/perf-2026-12-23-nsh-r62b.json`，负载 26%→11%）：startup 626.4 / 410.3 / 344.5ms（中位 **410.3ms**，300–600ms 档，预算 ≤550ms 通过）；RSS **84.71MB** ≤100MB；空闲 CPU **0%** ≤0.2%。高并发构建窗口 `nsh-r62.json` 另记 532.9ms / 84.02MB。
- `nsh-long-session.ps1 -Rounds 3`（`dist/nsh-long-session-2026-12-23-r62.json`）：start 47.11MB → peak 78.38MB；steady 78.26→78.38MB（**+0.15%**）；tailRange 0.01MB。
- 评分复算（`node scripts/four-shell-scorecard.mjs --json`）：NSH **90.00 → 94.05**：
  - U4 9.5→10.0（内建语言服务 + Minimap/吸顶/折叠/多光标/大文件满足 rubric 顶档「LSP/语言服务」口径）；
  - U5 7.0→8.0（真实 UIA 树 82 节点/52 交互/0 未命名；NVDA/IME 外部 BLOCKED）；
  - F2 9.5→10.0（台账 101 行 = 93 / 8 / 0 = 7.9% ≤30%，核心工作流完整）；
  - F3 9.5→10.0（Office 幻灯片图片解析/渲染补齐，Word/xlsx/pptx 版式 + PDF 全工作流 + 大文件 + 40 关联；旧格式与动画边界与参考壳一致）；
  - P2 9.5→10.0（RSS 84.71MB ≤100MB）；P4 4.0→8.0（zip 21.56MiB 落入 20–25MiB 单平台档，与 GPUI 同档）；P6 9.5→10.0（3 轮×46 工具 138 次打开稳态 +0.15%）；P1 维持 6.0（410.3ms，300–600ms 档）。

## 4. 遗留边界

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode、真实 GitHub Release 下载→验签→安装→重启、Linux/macOS/ARM64 发布资产（仅 hosted compile 诊断矩阵）、安装器未签名。
- 能力边界：Markdown HTML 块富编辑/图片落盘打印、外部 LSP、幻灯片动画、加密 PDF、Base64 音视频播放、非 Windows 视频转 GIF、旧 Office 二进制版式（8 行降级 7.9%）。
- 启动：nsh runtime 建窗下中位 410.3ms（负载 26%→11%，旧包 406ms 为相近档）；包体下探以 `opt-level = "z"` 换取 21.56MiB 便携 zip，后续可在精度档位与启动耗时之间继续 A/B。
