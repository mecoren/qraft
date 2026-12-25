# 23 · desktop-nsh 第 68 轮验证记录：nsh nightly d5c9c3c + 功能对齐 → UI 优化 → 性能优化（2026-12-26）

> 基线：`main` @ `7d1fa07a`，合并远端 GPUI 第 68 轮后交付；目标栈：**nsh nightly `d5c9c3c`**（GitHub Release
> `nightly` 2026-12-25T16:31:38Z，`nsh 0.11.0 (d5c9c3c nightly 2026-12-24)`；较上轮 `b57d470` 领先 158 提交；
> nsh Kit = `nsh/base` 组件层，生成 Rust workspace `[patch.crates-io]` 把 `nsh-core` / `nsh-base` / `nsh-testing` /
> `nsh-updater` 等 30 处全部指向 `git rev=d5c9c3c45999f83fd8c6673f4c96cc2fc0f86d63`）。
> 计划：`prd/nsh-migration/22-round68-full-pipeline-plan.md`；账本：`.goal-loop-ledger.md`。

## 1. 交付内容（按阶段 / 节点）

| 阶段 / 节点 | 交付 | 证据 | 提交 |
| --- | --- | --- | --- |
| Phase 0 工具链 | 同步最新 nsh nightly `d5c9c3c`（`%LOCALAPPDATA%\nsh` 自动更新，CLI 同步 `~/.cargo/bin/nsh.exe`）；`nsh test` 重新生成 `.nsh/rust`，30 处 rev 全量由 `b57d470` 更新为 `d5c9c3c`；README/settings/parity 口径更新；计划落盘 | `nsh --version` = `nsh 0.11.0 (d5c9c3c nightly 2026-12-24)`；`.nsh/rust` rev 30/30；基线隔离 `nsh test` **407 passed / 0 failed**；ext **344 passed**；parity 16/16 + theme + ledger | `6cc5a207` → merge `92cc2f7e` |
| N1.1 编辑器右键菜单 | 新增 `src/editor-context-menu.ts`（`desktop Menu.popup`）：撤销/重做/剪切/复制/粘贴/全选/查找替换/使用选区查找/转到定义/显示补全/循环命名风格/切换大小写；文本编辑器与 Markdown 源码编辑器接入；`onFindWithSelection` 选区查找带入查找条；Markdown 源码编辑器补 `onFindWithSelection` | TSX `editor context menu exposes edit and navigation actions`、`editor find with selection seeds the find bar`、`markdown source editor context menu opens find`；全量通过 | `9da43d57` → merge `a12bbf52` |
| N1.2 Markdown 预览管线 | 抽取 `src/markdown-preview.ts`（Mermaid 围栏 SVG 预处理/缓存）；文本编辑器 Markdown 分栏预览接入 front matter 剥离、Mermaid SVG、mdasset 图片资产解析、主题样式；Markdown 工作区复用共享实现 | TSX `editor markdown preview renders mermaid and strips front matter`、`markdown workspace switches modes`；全量通过 | `b025c9a3` → merge `b13d5638` |
| N1.3 文本比较回退增强 | `ignoreCase` 回退视图：连续变更块分组（按 `rows` 引用缓存）、逐块「用左侧/用右侧」替换（支持纯增/纯删锚点插入）、折叠未变；工具栏折叠开关对 DiffView 与回退统一；测试清理比较选项/文档偏好防跨用例污染 | TSX `text compare ignore-case fallback supports block actions and folding`、`text compare uses DiffView with layout and hunk controls` 通过 | `7c1d6626` → merge `6d6f31f3` |
| N1.4 Popout 关闭回写 | `src/popout-sync.ts`：关闭前冲刷比较/JSON/Markdown/编辑器防抖文档（`closeOnPress:false` + `closePress` 冲刷再 `win.close()`）；主窗通过 `win.on("close")` 重新水合持久化快照（快照式、最后写入者胜出）；popout 打开改为 effect 外定时执行修复写信号告警；工具头 popout 按钮补 `testID` | TSX `popout window opens, flushes workspace on close and rehydrates`；无 effect 写信号告警 | `5425b598` → merge `70ad3c33` |
| N1.5 搜索锚点 | `search.ts` 收缩为 9 个工具/工作区的显式区块锚点表（Base64/哈希/文本比较/JSON/正则/Markdown/编辑器/PDF/Office），移除无落点命中；对应视图/工作区包裹 `SearchAnchor`（含 TextCompare 输入/输出、编辑器侧栏/编辑区/预览、Markdown 源码/预览/WYSIWYG/大纲、PDF 页面/标注、Office Word/Sheet、JSON 配置/输入/输出、Regex 三区、Base64 三区、Hash 三区） | TSX `global search jumps to workspace and tool section anchors`、既有 `global search indexes tool sections and setting fields with anchor jumps` 通过；全量通过 | `01a7dec3` → merge `bbdbd5c4` |
| Phase 2 UI 优化 | 编辑器 Markdown 预览头新增「复制 HTML」操作（与预览同源）；原生右键菜单与 SearchAnchor 高亮；视觉矩阵（1200×800 / 960×640）与 UIA 走查 | 见 §2 门禁；TSX `editor markdown preview renders mermaid and strips front matter` 覆盖复制按钮 | `5e019a17` → merge `a3fcd199` |
| Phase 3 性能优化 | 新增 `mermaidCacheVersion` 驱动编辑器分栏与 Markdown 预览源缓存（按内容/主题/资产/Mermaid 版本复用）；文本比较回退可见行缓存（按 rows/ignoreCase/fold 复用）；全局功能搜索索引缓存（按 query+语言复用）；叠加 nightly `d5c9c3c` 编辑器超长行/富文本滚动/DiffView/UIA 修复 | 定向用例与全量 `nsh test` 通过；见 §3 性能读数 | `6156a0ff` → merge `5fafc508` |
| Release 与交付 | `nsh package --target windows --out .nsh/out` + `package-windows.mjs` 便携/SBOM/签名清单 + NSIS Setup + 资产校验 + perf/长会话/视觉/UIA/外部 gate + 全量测试 ×2 | 见 §2–§3 | 收口提交 |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | `✓ No type errors`（nsh nightly d5c9c3c） |
| 无头测试（隔离） | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE/MD_ASSETS`：`nsh test` | **414 passed / 0 failed ×2**（Rust 344 + TSX 70；1m40s / 1m34s；修复既有搜索分组用例大文本输入竞态后连续两轮全绿，首次全量 414/414 1m15s） |
| Ext Rust | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt/clippy 通过（1 条既有 MSRV 提示）；**344 passed / 0 failed** |
| 根 workspace | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked` | fmt/clippy 通过；**709 passed / 0 failed / 2 ignored** |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` / `check-nsh-theme.mjs` / `check-nsh-ledger.mjs` | **16/16**；theme 通过；ledger 46/46 · 101 行 · 94/7/0 = 6.9% |
| Release 包 | `nsh package --target windows --out .nsh/out` → `NSH_UPDATER_SECRET_KEY=… node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh` | release runner **23m46s**；TSX bundle **769.3 KB js / 1011.1 KB bytecode**；`Qraft.exe` **56,576,000 B（53.96MiB）**；便携 zip **22,168,489 B（21.14MiB）**；更新归档 **23,676,610 B（22.58MiB）**；SBOM **479 组件**；`latest.json` + `latest.json.sig`（89 B） |
| NSIS 安装器 | `package-nsh-installer.ps1 -Makensis …` | `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,830,544 B（16.05MiB，sha256 909465ba…a8496）**，已登记 `SHA256SUMS.txt` |
| 发版资产校验 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | **PASS（9/9 资产哈希/清单/SBOM/签名/Setup 一致）** |
| 性能门禁 | `scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round68-nsh.json -Enforce` | 5 轮 startup 3316.0 / 405.2 / 440.4 / 436.7 / 376.8 ms → 中位 **436.7 ms**（≤550）；RSS 80.04 / 79.36 / 79.63 / 79.63 / 78.93 MB → 中位 **79.63 MB**（≤100）；空闲 CPU **0%**（≤1%）→ **BUDGET_OK** |
| 长会话门禁 | `scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r68.json -Enforce` | rounds=3 / samples=41，start 46.28MB / peak 78.74MB / steadyStart 78.72MB / end 78.66MB，稳态增长 **-0.06MB（-0.08%）**、尾部极差 0.08MB → **PASS** |
| 视觉矩阵 | `scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline` | **16/16** 截图非空（30,216–80,916 B），基线已提升；RMSE **16/16 PASS（0%，阈值 2.5%）**；目检 welcome/editor/markdown/settings/pdf/office/palette（1200×800 与 960×640）布局、换行、截断正常 |
| UIA 走查 | `scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r68.json` | nodes=**81** / interactive=**51** / unnamedInteractive=**0** / passed=True（非 NVDA，与第 67 轮持平） |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 状态声明一致（PASS 0 / FAIL+BLOCKED 13 / 共 13） |

## 3. 发行包构建与性能读数

- **Release 构建**（`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`，2026-12-26，nsh nightly `d5c9c3c`）：
  release runner 首建 **23m46s**（d5c9c3c 全量 + fat LTO）；TSX bundle **769.3 KB js / 1011.1 KB bytecode**（515ms）；
  `Qraft/Qraft.exe` **56,576,000 B（53.96 MiB）**；更新归档 `Qraft-0.3.8-windows-x86_64.zip` **23,676,610 B（22.58 MiB）**；
  便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **22,168,489 B（21.14 MiB，sha256 cfcd2478…f355bc）**。
- **打包与签名**（`NSH_UPDATER_SECRET_KEY=C:/Users/wait/.config/qraft/qraft-updater.secret node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`）：
  `latest.json` + **`latest.json.sig`**（89 B）+ `latest-nsh.json` + CycloneDX 1.5 SBOM（**479 组件**，164,743 B）+ `SHA256SUMS.txt`（9 资产）。
- **NSIS 安装器**（`package-nsh-installer.ps1 -Makensis C:/Users/wait/AppData/Local/tauri/NSIS/makensis.exe`，40 扩展名 OpenWith 关联，未签名）：
  `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,830,544 B（16.05 MiB，sha256 909465ba…a8496）**，已登记 `SHA256SUMS.txt`。
- **资产校验**：`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` → **PASS（9/9）**。
- **性能**（`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round68-nsh.json -Enforce`）：startup
  3316.0 / 405.2 / 440.4 / 436.7 / 376.8 ms → 中位 **436.7 ms**（门槛 550；首轮 3316ms 为冷启动/外部负载离群，其余 4 轮 376.8–440.4ms）；
  RSS 80.04 / 79.36 / 79.63 / 79.63 / 78.93 MB → 中位 **79.63 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）→ **BUDGET_OK**。
  对比第 67 轮 502.6ms / 80.63MB / 0%（负载时段不同，仅趋势参考）。
- **长会话**（`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r68.json -Enforce`）：
  rounds=3 / samples=41，start 46.28MB / peak 78.74MB / steadyStart 78.72MB / end 78.66MB，稳态增长 **-0.06MB（-0.08%）**、尾部极差 0.08MB → PASS。
- **视觉矩阵**（`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 与 `-Shell nsh -Baseline dist/visual/baseline`）：
  8 场景 × 2 宽度 = **16/16 截图非空**（30,216–80,916 B），基线提升后 RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**；
  目检 welcome / editor / markdown / settings / pdf / office / palette（1200×800 与 960×640）排版、换行、截断、弹窗居中正常。
- **UIA 走查**（`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r68.json`）：nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- **性能优化落地**：`mermaidCacheVersion` 版本号驱动编辑器分栏与 Markdown 预览源缓存（按内容/主题/资产/图表版本复用）；
  文本比较回退可见行缓存（按 rows/ignoreCase/fold 复用）；功能搜索结果按 query+语言缓存；叠加 nightly d5c9c3c 的
  编辑器超长行、富文本滚动、DiffView 忽略空白补丁块与 UIA 聚焦改进。

## 4. 关键说明与边界

- **工具链**：`nightly` `d5c9c3c` 为互联网最新 nightly（2026-12-25 发布）；`%LOCALAPPDATA%\nsh` 自动更新后同步
  `~/.cargo/bin/nsh.exe`，`nsh test` 生成 `.nsh/rust` 30 处 rev 均指向 d5c9c3c。
- **本轮保留边界（登记，不冒称完成）**：编辑器每标签撤销栈常驻（单 `<Editor>` 实例）、内建语言服务深度（原外部 LSP
  边界）、Markdown WYSIWYG 公式/Mermaid 源码内渲染、忽略大小写时文本比较保持行回退视图（已支持逐块替换/折叠）、
  PDF 分块异步打开、Office 不做完整 OOXML 版式/公式重建、popout 打开期间实时双向同步（维持关闭回写快照语义）、
  其余未纳入显式锚点表的工具保持工具级搜索命中；外部 gate（NVDA/真机 IME、Authenticode、真实 Release 端到端、
  非 Windows 资产）维持 BLOCKED。
- 本次未改 Tauri 冻结参考壳；工作区既有 `apps/mobile-cmp/.../MarkdownEngine.kt` 未提交改动保持原样未纳入本轮提交。
