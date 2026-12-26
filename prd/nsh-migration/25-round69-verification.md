# 25 · desktop-nsh 第 69 轮验证记录：nsh nightly 64ccb79（0.11.1）+ 功能对齐 → UI 优化 → 性能优化（2026-12-26/27）

> 基线：`main` @ `8d2e454f`（本轮起点）；目标栈：**nsh nightly `64ccb79`**（GitHub Release `nightly`
> 2026-12-26T12:22:32Z，`nsh-release.json` version `0.11.1`，`nsh 0.11.1 (64ccb79 nightly 2026-12-26)`，晚于同日
> `v0.11.1` release 与上轮 `d5c9c3c`）；nsh Kit = `nsh/base` 组件层，ext `nsh-core` / `nsh-macros` 升至 `0.11.1`，
> 生成 Rust workspace `[patch.crates-io]` 把 `nsh-core` / `nsh-base` / `nsh-testing` / `nsh-updater` 等 30 处全部
> 指向 `git rev=64ccb79c3b10ca01f56dbddbcb5104a351e8c800`。
> 计划：`prd/nsh-migration/24-round69-full-pipeline-plan.md`；账本：`.goal-loop-ledger.md`。

## 1. 交付内容（按阶段 / 节点）

| 阶段 / 节点 | 交付 | 证据 | 提交 |
| --- | --- | --- | --- |
| Phase 0 工具链 | 下载校验并安装最新 nightly `64ccb79`（官方 sha256 `0126070b…abd30`；`%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe` 一致）；ext `nsh-core` / `nsh-macros` 升至 0.11.1；`nsh test` 重新生成 `.nsh/rust` 30 处 rev=64ccb79；settings-data / parity 口径同步；计划落盘 | `nsh --version` = `nsh 0.11.1 (64ccb79 nightly 2026-12-26)`；`.nsh/rust` 30/30；基线隔离 `nsh test` 414 passed；ext 344 passed；parity 16/16 + theme + ledger | `a2d30a34` → merge `501e941d` |
| N1.1 编辑器标签与上下文对齐 | TabStrip 扩展批量关闭（其他/右侧/已保存/全部）/保存/历史/资源管理器/复制路径（无路径禁用）；编辑器接入真实动作；编辑器右键补折叠/展开/全部折叠/全部展开/自动换行复选；保存冲突条「对比」→ 磁盘版本 ↔ 当前编辑 DiffView（覆盖/重载）；每标签缩进「跟随设置」；Markdown 全宽预览；文件夹树分组折叠；未命名文档语言自动检测入口 | 定向 TSX：`editor tab context menu supports bulk close, save, history and path actions`、`editor tab menu, indent follow, folding, full preview and folder collapse work`、`editor save conflict supports disk compare panel` + 既有 editor/markdown 回归 7 例通过；`nsh check` 0 | `8e55627f` → merge `9dc8c66f` |
| N1.2 共享标签条滚动 | TabStrip 横向 `Scroll`（`scrollbar={false}` + `fadingEdgeLength={12}`）+ 尾部新建按钮固定；激活标签变更自动 `scrollTo` 入可视区；编辑器/文本比较/JSON/Markdown/PDF/Office 全部复用 | 同上提交；`tab-strip-scroll` 断言通过 | 同上 `9dc8c66f` |
| N1.3 文本比较文件与拖放 | `CompareDoc` 记文件路径/语言（按扩展名推断并在 DiffView 高亮）、头部显示文件名；逐侧拖放文件与粘贴按钮；清空解除文件身份；持久化兼容（缺省字段回退） | TSX `text compare tracks per-side files, drop, paste and language` 与既有 4 个文本比较用例通过 | `daec200f` → merge `e3f21fce` |
| N1.4 JSON 格式化器对齐 | 打开/拖入本地文件并更新标题；关闭非空标签前记录独立历史快照（fresh 条目不被会话合并覆盖）；错误位置点击跳转（`InputRef.setSelection`）；历史清空/删除二次确认条；统计补 leaves/depth/字节数/顶层键 tooltip（ext `json_stats` 扩展）；剪贴板 JSON 提示条（受智能检测开关）；转义 JSON 一键提示；输入右键菜单（格式化/压缩/转义/去转义/排序 A→Z/Z→A/转 TypeScript）；手动转义/去转义暂停自动格式化；历史加载与新增合并 | TSX `json input context menu opens`、`json formatter file load, history confirm, error jump, stats and menu work`、`json formatter offers clipboard fill prompt when smart detection is enabled` + 既有 JSON 3 例通过；ext `json_process_smart_parses_multi_format_and_respects_sort_flag` 通过 | `bdc2fb3b` → merge `ec19e63a`；clippy 修正 `84b6b206` |
| N1.5 工具级快捷补齐 | 时间戳 Now 条秒+毫秒显示/复制毫秒/填入毫秒；Cron 预设本地化标签+表达式 tooltip；图片元数据压缩文本 `(zlib)` 标记；图片转换/压缩单图清空、背景预设色、工作台拖放；文本处理输出侧统计与复制、空输入禁用按钮、无变化提示 | TSX `tool quick actions cover ms timestamp, cron labels, text stats and image drop` + 既有 converter/media/codec 用例通过 | `f867e479` → merge `08786823` |
| N1.6 Office 版式补齐 | 共享 `office_layout.rs`：Word `vMerge`（restart/continue）解析与 `tblGrid` 列宽；xlsx `numFmts` + `cellXfs` + 内建数字/日期格式解析（百分比/千分位/小数/日期/科学计数）输出 `formatted_cells`；NSH JSON 暴露 `colWidths` / `vMerge` / `formatted`；TSX `wordTableGrid` 展开 rowSpan、隐藏续接格、列宽权重、网格显示格式化值（编辑/保存仍用原值）；GPUI `office_editor` 模式匹配适配 | office_layout 4 单测（含 vMerge/colWidths/`25.60%`/`2024-01-01`/`12,345.60`）+ ext `office_layout_exposes_word_styles_tables_images_and_sheet_merges`；TSX `office word table grid resolves vertical merges and column weights`、`office layout renders vMerge tables and xlsx number formats` + 既有 Office 3 例通过 | `8cab5845` → merge `47b9538c`；GPUI 最小适配 `b3ec697f` |
| Phase 2 UI 优化 | `wheelMomentum` 滚动动量接入 PDF / Office（Word 版式/编辑/幻灯片/网格）/ Markdown（大纲/预览）/ 编辑器 Markdown 分栏 / 大文件 / 比较回退 / JSON 树；标签条边缘渐隐；拖放/清空/确认条/菜单项延续 Linear 令牌与双语 `pick` 文案 | `nsh check` 0；视觉矩阵与 UIA 走查见 §2–§3 | `950649db` → merge `e938e6b8` |
| Phase 3 性能优化 | `wordTableGrid` 按 rows/colWidths 引用缓存（测试断言同引用复用）；JSON 转义提示按输入文本缓存；文本处理输出统计按输出文本缓存；叠加 nightly 64ccb79 修复 | 定向 3 例通过；全量隔离 `nsh test` 424 passed ×2 | `89f7e9b4` → merge `2121188c` |
| 根 workspace 门禁修正 | `qraft-editor` `ifs_as_logical_ops`、`fs_mtime_guard` `or_fun_call` 两处既有 clippy 告警最小修正（使根 workspace `-D warnings` 可过） | 根 `cargo clippy --workspace --all-targets -- -D warnings` 0；`cargo test --workspace --locked` 709 passed / 0 failed / 2 ignored | `23fb6cf7`、`1cd07387` |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | `✓ No type errors`（nsh nightly 64ccb79 / 0.11.1） |
| 无头测试（隔离） | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE`：`nsh test` | **424 passed / 0 failed ×2**（Rust 344 + TSX 80；1m15s / 2m23s） |
| Ext Rust | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt/clippy 通过；**344 passed / 0 failed** |
| 根 workspace | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked` | fmt/clippy 通过；**709 passed / 0 failed / 2 ignored**（fs_mtime_guard 并行跑偶发文件占用，单线程 7/7 通过；重跑全量通过） |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` / `check-nsh-theme.mjs` / `check-nsh-ledger.mjs` | **16/16**；theme 通过；ledger 101 行 · 94/7/0 = 6.9% 通过 |
| Release 包 | `nsh package --target windows --out .nsh/out` → `NSH_UPDATER_SECRET_KEY=… node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh` | release runner **21m38s**；bundle **791.3 KB js / 1.0 MB bytecode**（628ms）；`Qraft.exe` **56,760,832 B（54.13MiB）**；便携 zip **22,319,323 B（21.29MiB，sha256 8189502e…72031）**；更新归档 **23,833,601 B（22.73MiB）**；SBOM **477 组件**（164,065 B）；`latest.json` + `latest.json.sig`（89 B） |
| NSIS 安装器 | `package-nsh-installer.ps1 -Makensis … -PackageDir apps/desktop-nsh/.nsh/out/Qraft -OutDir dist/nsh` | `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,985,880 B（16.20MiB，sha256 2a75309a…d040）**，已登记 `SHA256SUMS.txt` |
| 发版资产校验 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | **PASS（9/9 资产哈希/清单/SBOM/签名/Setup 一致）** |
| 性能门禁 | `scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round69-nsh.json -Enforce` | 5 轮 startup 740.3 / 494.4 / 468.4 / 486.8 / 500.2 ms → 中位 **494.4 ms**（≤550）；RSS 80.44 / 80.40 / 79.98 / 80.27 / 80.54 MB → 中位 **80.40 MB**（≤100）；空闲 CPU **0%**（≤1%）→ **BUDGET_OK**（测量时同机 CPU 负载 94%） |
| 长会话门禁 | `scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r69.json -Enforce` | rounds=3 / samples=41，start 48.68MB / peak 80.47MB / steadyStart 80.19MB / end 80.39MB，稳态增长 **0.20MB（0.25%）**、尾部极差 0.08MB → **PASS** |
| 视觉矩阵 | `scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline` | **16/16** 截图非空（30,216–80,916 B），基线已提升；RMSE **16/16 PASS（0%，阈值 2.5%）** |
| UIA 走查 | `scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r69.json` | nodes=**81** / interactive=**51** / unnamedInteractive=**0** / passed=True（非 NVDA，与第 68 轮持平） |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 状态与声明一致（PASS 0 / FAIL+BLOCKED 13 / 共 13） |

## 3. 发行包构建与性能读数

- **Release 构建**（`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`，2026-12-27，nsh nightly `64ccb79` /
  0.11.1）：release runner 首建 **21m38s**（64ccb79 全量 + fat LTO）；TSX bundle **791.3 KB js / 1.0 MB bytecode**（628ms）；
  `Qraft/Qraft.exe` **56,760,832 B（54.13 MiB）**；更新归档 `Qraft-0.3.8-windows-x86_64.zip` **23,833,601 B（22.73 MiB）**；
  便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **22,319,323 B（21.29 MiB，sha256 8189502e…72031）**。
- **打包与签名**（`NSH_UPDATER_SECRET_KEY=C:/Users/wait/.config/qraft/qraft-updater.secret node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`）：
  `latest.json` + **`latest.json.sig`**（89 B）+ `latest-nsh.json` + CycloneDX 1.5 SBOM（**477 组件**，164,065 B）+ `SHA256SUMS.txt`（9 资产含 Setup）。
- **NSIS 安装器**（`package-nsh-installer.ps1 -Makensis C:/Users/wait/AppData/Local/tauri/NSIS/makensis.exe`，40 扩展名 OpenWith 关联，未签名）：
  `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,985,880 B（16.20 MiB，sha256 2a75309a…d040）**，已登记 `SHA256SUMS.txt`。
- **资产校验**：`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` → **PASS（9/9）**。
- **性能**（`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round69-nsh.json -Enforce`，测量时同机外部
  CPU 负载 94%）：startup 740.3 / 494.4 / 468.4 / 486.8 / 500.2 ms → 中位 **494.4 ms**（门槛 550；首轮冷启动离群）；
  RSS 80.44 / 80.40 / 79.98 / 80.27 / 80.54 MB → 中位 **80.40 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）→ **BUDGET_OK**
  （对比第 68 轮 436.7ms / 79.63MB / 0%；本轮外部负载明显更高，仅趋势参考）。
- **长会话**（`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r69.json -Enforce`）：
  rounds=3 / samples=41，start 48.68MB / peak 80.47MB / steadyStart 80.19MB / end 80.39MB，稳态增长 **0.20MB（0.25%）**、尾部极差 0.08MB → PASS。
- **视觉矩阵**（`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 与 `-Shell nsh -Baseline dist/visual/baseline`）：
  8 场景 × 2 宽度 = **16/16 截图非空**（30,216–80,916 B），基线提升后 RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**。
- **UIA 走查**（`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r69.json`）：nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA）。
- **性能优化落地**：`wordTableGrid` 按 rows/colWidths 引用缓存（同引用直接返回，TSX 断言通过）；JSON 转义判定按输入文本缓存；
  文本处理输出统计按输出文本缓存；文档滚动接入 `wheelMomentum`。

## 4. 关键说明与边界

- **工具链**：`nightly` `64ccb79` 为互联网最新（2026-12-26T12:22:32Z，`nsh-release.json` version `0.11.1`）；ext `nsh-core` /
  `nsh-macros`（crates.io 0.11.1）与 `.nsh/rust` git rev 30/30 一致；`nsh --version` 与 `~/.cargo/bin/nsh.exe` 一致。
- **本轮保留边界（登记，不冒称完成）**：编辑器每标签撤销栈常驻（单 `<Editor>` 实例）、内建语言服务深度（原外部 LSP
  边界）、Markdown WYSIWYG 公式/Mermaid 源码内渲染、忽略大小写时文本比较回退行视图（已支持逐块替换/折叠）、
  JSON 输出区保持只读纯文本（未换语法高亮编辑器）、PDF 分块异步打开、Office 完整 OOXML 版式/公式重建与旧二进制
  格式版式、popout 打开期间实时双向同步（维持关闭回写快照语义）、Base64 音视频/PDF 内嵌播放（NSH 无内嵌媒体
  播放/iframe 能力）、工具级快捷补齐中本轮未纳入项（二维码 PNG/SVG 同时导出、证书扩展结构化与 critical 标记、
  哈希/GZip/视频/Base64 文件拖放区、Base64 媒体预览）、外部 gate（NVDA/真机 IME、Authenticode、真实 Release
  端到端、非 Windows 资产）维持 BLOCKED。
- 本次未改 Tauri 冻结参考壳；GPUI 仅同步共享 `office_layout.rs` 结构变更与一处模式匹配适配。
