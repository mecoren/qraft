# 27 · desktop-nsh 第 70 轮验证记录：nsh nightly 64ccb79（0.11.1）+ 功能对齐 → UI 优化 → 性能优化（2026-12-27）

> 基线：`main` @ `71c2bac2`（第 69 轮验收收口；本轮期间合入远端 GPUI/mobile 更新 `3c489aed`，`f83d8492` 合并）；
> 目标栈：**nsh nightly `64ccb79`**（GitHub Release `nightly` 2026-12-26T12:22:32Z，`nsh-release.json` version
> `0.11.1`，`nsh 0.11.1 (64ccb79 nightly 2026-12-26)`；上游 `main` 领先 82 提交但尚未发布 nightly 包；
> crates.io `nsh-core` / `nsh-base` 最新 `0.11.1`）；ext `nsh-core` / `nsh-macros` = `0.11.1`，`.nsh/rust` 30 处
> `[patch.crates-io]` / `Cargo.lock` 全部指向 `git rev=64ccb79`。
> 计划：`prd/nsh-migration/26-round70-full-pipeline-plan.md`；账本：`.goal-loop-ledger.md`。

## 1. 交付内容（按阶段 / 节点）

| 阶段 / 节点 | 交付 | 证据 | 提交 |
| --- | --- | --- | --- |
| Phase 0 工具链与基线 | 同步 `main`、确认 `nsh-round69-*` 分支全部已合并；复核互联网最新 nightly `64ccb79` / 0.11.1（与 `.nsh/rust` 30/30 一致）；基线 `nsh check` 0、隔离 `nsh test` 424 passed 沿用、static parity 16/16 + theme + ledger；计划与账本落盘 | `nsh --version` = `nsh 0.11.1 (64ccb79 nightly 2026-12-26)`；`nsh check` 0；隔离 `nsh test` **424 passed / 0 failed**（基线 2m10s）；parity 16/16 | `a8bc2933` → merge `7c4d3930` |
| N1.1 二维码双格式导出 | 预览标题栏新增 PNG / SVG 导出按钮（`qr-export-png` / `qr-export-svg`，提示气泡 + 禁用态），`exportQrCode` 复用 `tools.run` 覆盖 `format` 分别生成并存 PNG 原始字节 / SVG 文本，不改变当前预览态；顺带修复粘贴/拖放图片自动切读取（含 `openIntoCurrentTool` 路由） | TSX `media views qrcode...` 断言两按钮、拖放切换读取；`nsh check` 0；实拍 QR 工具截图确认标题栏不溢出 | `9377e42c` → merge `d9f1e482` |
| N1.2 证书扩展结构化与 critical | ext `certificate_extra` 解析 `Extension:` 行为 `extensions: [{name, oid, critical, summary}]`；TSX 解析结果新增「扩展」区（名称/OID/critical 徽标/summary/复制）并在状态条补自签名标记 | Rust `certificate_extra_exposes_structured_extensions`（critical + summary 字段）；TSX `cert-extensions` / `cert-ext-critical` / `(关键)` / `自签名` 断言通过；实拍证书工具截图 | 同上 `9377e42c` |
| N1.3 工具文件拖放区与拖放接收 | `files.rs` `tool_accepts_file` 纳入 hash / gzip / base64（拒绝目录）；`DropZone` 共享组件（空态居中/拖放高亮/点击选择）；Hash / GZip / Base64 / VideoToGif 根 `onFileDrop`；hash 切 `source=file` 流式哈希；gzip 按 `.gz` 推断方向；base64 按扩展名切 image/audio/video/pdf/binary 并仅编码态走路径输入；routing `openIntoCurrentTool` 覆盖 hash/gzip/base64/qrcode | Rust `tool_accepts_file_matches_input_kind` 新断言；TSX 定向 3 用例：Base64 拖放→`data:image/gif`、Hash 拖放→md5 变化、GZip 拖放→压缩输出、Video 拖放→预览、QR 拖放→读取模式 | 同上 `9377e42c`；远端合并 `f83d8492` |
| Phase 2 UI 优化 | QR 导出按钮补 `Tip` 提示气泡与 `shrink-0`；DropZone 与证书扩展区延续 Linear 令牌/双语 `pick`；全部纵向 `Scroll` 统一 nightly `wheelMomentum`（14 个工具/设置视图新增 + 侧栏/欢迎/弹层由 `smoothWheel` 迁移） | `nsh check` 0；既有 3 个 TSX 定向用例通过；视觉矩阵 16/16 + UIA 见 §2 | `6d4c4a17` → merge `a1bbd2c5` |
| Phase 3 性能优化 | `utf8Bytes` / `charCount` 从单槽缓存改 8 槽有界 Map（Base64/文本处理同帧读输入与输出不再互相驱逐）；复核 round69 的 `wordTableGrid` / JSON 转义 / 文本统计缓存仍在；叠加 nightly 64ccb79 滚动/输入修复 | `nsh check` 0；全量隔离 `nsh test` 425 passed ×2（见 §2） | `92402445` → merge `61c3fb62` |
| 交付收口 | README 第 70 轮段落、本验收记录、账本第 70 轮表、`docs/performance-baseline.md` 第 70 轮节；提交合并推送 `main` | `main == origin/main`；工作区干净 | 收口提交 |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | `✓ No type errors`（nsh nightly 64ccb79 / 0.11.1） |
| 无头测试（隔离） | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE/MD_ASSETS`：`nsh test` | **425 passed / 0 failed ×2**（Rust 344 + TSX 81；6m37s / 4m5s） |
| Ext Rust | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt/clippy 通过（仅既有 manifest warning）；**345 passed / 0 failed** |
| 根 workspace | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked` | fmt/clippy 通过；**719 passed / 0 failed / 2 ignored** |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` / `check-nsh-theme.mjs` / `check-nsh-ledger.mjs` | **16/16 passed** + theme + ledger（46/46 · 101 行 · 94/7/0 = 6.9%） |
| Release 包 | `cd apps/desktop-nsh && nsh package --target windows --out .nsh/out` → `NSH_UPDATER_SECRET_KEY=… node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh` | 见 §3（runner 14m31s，bundle 800.3KB js / 1.0MB bytecode） |
| NSIS 安装器 | `package-nsh-installer.ps1 -Makensis C:/Users/wait/AppData/Local/tauri/NSIS/makensis.exe` | `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` 16,993,599 B，已登记 `SHA256SUMS.txt` |
| 发版资产校验 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | **PASS（9/9）** |
| 性能门禁 | `scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round70-nsh.json -Enforce` | 中位 startup **497.7ms**（≤550）/ RSS **80.55MB**（≤100）/ 空闲 CPU **0%**（≤1%）→ **BUDGET_OK** |
| 长会话门禁 | `scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r70.json -Enforce` | rounds=3 / samples=41，稳态增长 **1.35MB（1.7%）**、尾部极差 0MB → **PASS** |
| 视觉矩阵 | `scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline` | **16/16** 截图非空，RMSE **16/16 PASS（0%，阈值 2.5%）**，基线已提升；QR/证书实拍目检无裁切溢出 |
| UIA 走查 | `scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r70.json` | nodes=**81** / interactive=**51** / unnamedInteractive=**0** / passed=True（非 NVDA，与第 68/69 轮持平） |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 状态与声明一致（PASS 0 / FAIL+BLOCKED 13 / 共 13） |

## 3. 发行包构建与性能读数

- **Release 构建**（`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`，nsh nightly `64ccb79` / 0.11.1）：
  10 个 Rust 文件增量编译 32.0s；TSX bundle **800.3 KB js / 1.0 MB bytecode**（658ms）；release runner 重建
  **14m31s**；`Qraft/Qraft.exe` **56,764,416 B（54.13 MiB）**；更新归档 `Qraft-0.3.8-windows-x86_64.zip`
  **23,840,970 B（22.74 MiB，sha256 c707bbb7…2ba34）**；便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip`
  **22,324,409 B（21.29 MiB，sha256 ac0756d6…8b24b）**。
- **打包与签名**（`NSH_UPDATER_SECRET_KEY=C:/Users/wait/.config/qraft/qraft-updater.secret node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`）：
  `latest.json` + **`latest.json.sig`**（89 B）+ `latest-nsh.json` + CycloneDX 1.5 SBOM（**477 组件**，164,065 B）+
  `SHA256SUMS.txt`（9 资产含 Setup）。
- **NSIS 安装器**（`package-nsh-installer.ps1 -Makensis C:/Users/wait/AppData/Local/tauri/NSIS/makensis.exe`，40 扩展名 OpenWith 关联，未签名）：
  `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,993,599 B（16.21 MiB，sha256 667db1b4…536ee）**，已登记 `SHA256SUMS.txt`。
- **资产校验**：`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` → **PASS（9/9）**。
- **性能**（`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round70-nsh.json -Enforce`，测量时同机存在
  其它会话构建负载）：startup 6261.7（首轮冷启动/外部负载离群）/ 486.1 / 497.7 / 472.8 / 505.1 ms → 中位
  **497.7 ms**（门槛 550）；RSS 80.64 / 80.55 / 80.49 / 80.27 / 80.66 MB → 中位 **80.55 MB**（门槛 100）；
  空闲 CPU **0%**（门槛 1%）→ **BUDGET_OK**（对比第 69 轮 494.4ms / 80.40MB / 0%）。
- **长会话**（`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r70.json -Enforce`）：
  rounds=3 / samples=41，start 48.59MB / peak 80.55MB / steadyStart 79.20MB / end 80.55MB，稳态增长
  **1.35MB（1.7%）**、尾部极差 0MB → PASS。
- **视觉矩阵**（`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 与 `-Shell nsh -Baseline dist/visual/baseline`）：
  8 场景 × 2 宽度 = **16/16 截图非空**（30–81KB 量级），基线提升后 RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**。
  另以 `QRAFT_NSH_ROUTE=qrcode_tool` / `certificate_decoder` + `QRAFT_NSH_SAMPLE=1` 实拍复检：二维码预览标题栏
  PNG/SVG 双导出按钮布局正常不溢出；证书状态条显示「有效 · 自签名 · 5 天」、解析结果含扩展行。
- **UIA 走查**（`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r70.json`）：nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- **性能优化落地**：`utf8Bytes` / `charCount` 改 8 槽有界 Map（同帧输入/输出交替读取不再互相驱逐）；`wheelMomentum`
  覆盖全部纵向 `Scroll`（14 个视图新增 + 侧栏/欢迎/弹层由 `smoothWheel` 迁移）；round69 的 `wordTableGrid` /
  JSON 转义 / 文本输出统计缓存复核仍在。

## 4. 关键说明与边界

- **工具链**：GitHub Release `nightly` 最新仍为 `64ccb79`（2026-12-26T12:22:32Z，0.11.1；`target_commitish=64ccb79…`）；
  上游 `main` 已领先 82 个提交但尚未发布 nightly 包，不构成可下载版本；crates.io `nsh-core` / `nsh-base` 最新
  `0.11.1` 与 ext 一致；`.nsh/rust` 30/30 rev=64ccb79；`nsh --version` 与 `~/.cargo/bin/nsh.exe` 一致。
- **本轮保留边界（登记，不冒称完成）**：编辑器每标签撤销栈常驻（单 `<Editor>` 实例）、内建语言服务深度（原外部 LSP
  边界）、Markdown WYSIWYG 公式/Mermaid 源码内渲染、忽略大小写时文本比较回退行视图（已支持逐块替换/折叠）、
  JSON 输出区保持只读纯文本（未换语法高亮编辑器）、PDF 分块异步打开、Office 完整 OOXML 版式/公式重建与旧二进制
  格式版式、popout 打开期间实时双向同步（维持关闭回写快照语义）、Base64 音视频/PDF 内嵌播放（NSH 无内嵌媒体
  播放/iframe 能力）、二维码读取模式源图预览、图片元数据源图预览、媒体工具 Ctrl+V 全局粘贴（按钮粘贴已支持）、
  外部 gate（NVDA/真机 IME、Authenticode、真实 Release 端到端、非 Windows 资产）维持 BLOCKED。
- 本次未改 Tauri 冻结参考壳；未触碰其它壳/移动端。
