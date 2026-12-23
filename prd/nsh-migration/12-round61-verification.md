# NSH 第 61 轮：三核心维度冲满分验收记录（2026-12-23）

> 范围：`apps/desktop-nsh`（TSX + ext `qraft-native`）、静态/视觉/性能门禁、CI/Release workflow、四壳评分卡。
> 基线：第 60 轮快照 Tauri 89.00 / GPUI 90.80 / Rune 93.50 / **NSH 78.60**。
> 外部 gate（NVDA/IME 真机、Windows Authenticode、真实 GitHub Release 下载→验签→安装、多平台发布资产）按 BLOCKED 如实登记，未写成已通过。

## 1. 交付内容（N1–N10）

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 主题 | 7 套预设（obsidian/deep-sea/twilight/emerald-night/nord/sepia/daylight）+ System 自动档（亮 Daylight / 暗 Obsidian）+ 自定义 accent 实时取色 + 5 档字号/字重；`accessibleForeground` / `accessibleFocusRing` 按 WCAG 对比度自适应；`scripts/check-nsh-theme.mjs` 校验 35 项语义 token 与全部阈值 | `apps/desktop-nsh/src/palettes.ts`、`src/theme.ts`、`src/settings-sections.tsx`、`scripts/check-nsh-theme.mjs`；`theme palettes cover seven presets and meet wcag contrast thresholds` 通过 |
| N2 壳层 | `Storage` 跨窗广播 popout 状态回写（收藏/最近/主题/语言/字体/快捷键）；标题栏 File/View 菜单 `Alt+F`/`Alt+V` 键盘打开 + `role=menubar`/`expanded`；侧栏/标签/弹窗 ARIA 与焦点环 | `src/state.ts` (`applySyncedPrefs`/`setupCrossWindowSync`)、`src/shell.tsx`、`src/sidebar.tsx`、`src/workspace-chrome.tsx`、`App.test.tsx` sync/menu 回归 |
| N3 编辑器 | 复用 `lang_service` + `Qraft.langService` 同步接口：符号索引 / F12·Mod-click 定义 / hover / 语义补全合并词级候选 / JSON·括号·Markdown 诊断 + 状态栏徽标（内容缓存，超 1M 字符降级）；粘性作用域条、Minimap、括号配对四色着色、`editor-goto-definition` | `src/workspaces/editor-language.ts`、`src/workspaces/editor.tsx`、`ext/qraft-native/src/bridge.rs` (`lang_service` / `analyze`)；`editor language service ...`、`editor workspace wires diagnostics badge, sticky scope and minimap` 通过 |
| N4 Office 版式 | 复用 `office_layout`；`office.open/save` 返回版式 DTO：Word 标题/对齐/缩进/段间距/粗斜下划线删除线/字号颜色高亮/表格跨列底纹/嵌入图片（data URI）；工作表列宽 + 跨列·跨行合并绝对网格；版式/段落双视图 | `ext/qraft-native/src/workspaces.rs` (`office_layout_json` / `office_layout_for`)、`src/workspaces/office.tsx`；`office_layout_exposes_word_styles_tables_images_and_sheet_merges` 与 Office UI 回归通过 |
| N5 可访问性 | 侧栏 `role=navigation`、行 `role=button` + `selected/expanded`、标签 `role=tablist/tab`、弹层 `role=dialog` + 名称、菜单 `role=menubar`、Word 标题 `role=header`、诊断/hover `role=status`；焦点环对比度 ≥3:1；NVDA/IME 清单 | `prd/nsh-migration/11-a11y-checklist.md`、`App.test.tsx` 主题 WCAG 断言、`scripts/check-nsh-theme.mjs` |
| N6 视觉证据 | `run-visual-matrix.ps1 -Shell nsh`：8 场景 × 2 宽度（1200×800 / 960×640，`QRAFT_NSH_WINDOW_SIZE`）+ PrintWindow 捕获 + 隔离视觉数据目录 + 无 BOM/未来 `updatedAt` 固定 prefs；PromoteBaseline 后复跑 RMSE 门禁；`visual-regression.yml` 构建 NSH release + 缓存 v2 | 16/16 截图非空（89,920–230,944 B，2120×1410 / 1700×1130 @ 166% 缩放），RMSE 全部 0% ≤2.5%；`dist/visual/current/rmse.json` |
| N7 能力台账 | `prd/nsh-migration/10-capability-ledger.md` + `scripts/check-nsh-ledger.mjs`：46/46 工具、100 行、已实现 92 / 降级 8 / 砍掉 0 = 8.0% ≤30%；接入 parity/CI/Release | `node scripts/check-nsh-ledger.mjs` 通过；`check-nsh-parity` 16/16 |
| N8 发版闭环 | `nsh.json` 配置 `updater.publicKey`；打包脚本强制 `NSH_UPDATER_SECRET_KEY` 签名并校验 `latest.json.sig`；资产校验强制签名清单；新增 `nsh-hosted-compile.yml` Windows/Ubuntu/macOS 编译诊断矩阵；Release workflow 缺密钥 fail-fast；发版/rc/回滚文档更新 | 本地签名打包通过，`check-nsh-release-assets --dir dist/nsh` PASS（含 `latest.json.sig`）；真实 Release 端到端仍外部 BLOCKED |
| N9 性能/包体 | 重建 release（`nsh package` 16m19s），Qraft.exe 81,799,680 B / bundle 678.9 KB js + 765.5 KB bytecode / 便携 zip 32,993,594 B / 更新归档 44,208,237 B / SBOM 465；qraft-core 直连基准 36.8μs；2 轮 ×46 工具长会话采样；`nsh-perf` 3 轮静默复测 | 见下节性能表；`dist/nsh-long-session-2026-12-23.json`、`dist/qraft-core-bench-round61.log`、`dist/perf-2026-12-23-nsh.json` |
| N10 文档 | README、round61 plan/verification、a11y 清单、能力台账、performance-baseline、scorecard 与对比报告、`.goal-loop-ledger.md` | 见仓库文档 |

## 2. 验证结果

### 2.1 静态与测试门禁

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` | **16/16 PASS**（含主题 WCAG、能力台账 46/46、视觉矩阵/签名发版门禁） |
| 主题生成物 | `node scripts/check-nsh-theme.mjs` | 7 套预设 / 35 token WCAG 全部通过 |
| 能力台账 | `node scripts/check-nsh-ledger.mjs` | tools 46/46 · rows 100 · 已实现 92 · 降级 8 · 砍掉 0 · 8.0%（≤30%）通过 |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | 通过（0 类型错误） |
| 无头测试（隔离） | `nsh test`（`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + prefs/config/workspace 隔离） | **319 passed / 0 failed ×2**（最终复跑 49.9s / 44.7s；Rust 276 + TSX 43） |
| Rust 格式/静态检查/单测 | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt 通过（0 差异）；clippy 通过（仅 MSRV 配置提示警告，无 lint 错误）；**276 passed / 0 failed**（6.10s） |
| 外部验证门禁 | `node scripts/check-three-shell-external.mjs` | 状态与声明一致；`nvda-nsh` / `ime-nsh` / `nsh-release-closure` 保持 BLOCKED |

### 2.2 视觉矩阵（N6）

- 命令：`powershell -File scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` → `-Shell nsh -Baseline dist/visual/baseline`。
- 场景（8）× 宽度（2）：welcome / editor / markdown / pdf / office / settings / palette / about × 1200×800（2120×1410 px）/ 960×640（1700×1130 px）。
- 结果：**16/16 非空**（89,920–230,944 B）；RMSE **0% ≤2.5%**（全部 PASS；`-IgnoreRect 0,0,2000,120` 做顶部文本密度掩码）；基线截图不入库（`dist/visual/baseline`）。
- 诊断修复：初版因 PowerShell 5.1 读取 `WriteAllText(..., UTF8)` 写入 BOM 与 `updatedAt:0` 被共享快照覆盖导致 welcome/settings 漂移（RMSE 13–19%）；改为无 BOM + 未来 `updatedAt` + 显式视觉隔离目录后基线/复跑稳定 0%。

### 2.3 性能与基准（N9）

| 指标 | 读数 | 证据 |
| --- | --- | --- |
| qraft-core 直连基准 | 小输入 **36.8μs**（36.385–38.260μs）≤0.2ms；1MB 39.8ms；10MB 415.6ms（≤500ms） | `dist/qraft-core-bench-round61.log`；进程内 nshm，无跨进程 IPC |
| 长会话（2 轮 ×46 工具 = 92 次打开） | RSS 45.75 → 峰值 78.83MB；预热后稳态 78.79→78.77MB（−0.03%）；尾部极差 0MB；`-Enforce` 通过 | `dist/nsh-long-session-2026-12-23.json` |
| release 启动 / RSS / 空闲 CPU 3 轮 | 3 轮启动 422.5 / 406 / 374.5ms，中位 **406ms**；RSS 85.07 / 84.67 / 84.79MB，中位 **84.79MB**；空闲 CPU 0.043 / 0.087 / 0%，中位 0.043%（≤0.2%）；采样负载 17%→31%，预算 ≤550ms / ≤100MB / ≤1% 通过 | `dist/perf-2026-12-23-nsh.json` |
| 包体 | Qraft.exe **81,799,680 B（78.01MiB，sha256 a3b37c88…116d）** / 便携 zip **32,993,594 B（31.47MiB，sha256 b3ee843a…4126）** / 更新归档 44,208,237 B / SBOM 465 组件 | `dist/nsh/` |
| 签名更新清单 | `latest.json.sig` 89 B（sha256 d916b79f…3f14），SHA256SUMS 已登记；`check-nsh-release-assets` PASS | `dist/nsh/SHA256SUMS.txt` |

- 说明：复测前等待同机其它壳并发 cargo 构建结束（等待条件：rustc/cargo 为 0 且 CPU ≤25%）；实测采样负载 17%→31%，3 轮启动 374.5–422.5ms 落入 300–600ms 档，按 P1 6 分如实登记，不伪造倍率。

### 2.4 四壳评分复算

- `node scripts/four-shell-scorecard.mjs --json`：Tauri 89.00 / GPUI 90.80 / Rune 93.50 / **NSH 90.00**（上一轮 NSH 78.60）
- NSH 三维度：UI **28.40/30**（+5.40）/ 功能 **37.85/40**（+4.40）/ 性能 **23.75/30**（+1.60）
- 对比上一轮 78.60：NSH 78.60 → 90.00（**+11.40**）；UI 23.00→28.40、F 33.45→37.85、P 22.15→23.75；剩余失分主要在 P1 启动 406ms（−2.80 折）、P4 单平台 zip 31.47MiB（−3.00 折）、U5 外部 NVDA/IME gate（−0.90 折）与签名/真实 Release/多平台外部 gate。

## 3. 已知边界与未闭环项

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode 签名、真实 GitHub Release 下载→验签→安装→重启、Linux/macOS/ARM64 发布资产（仅有 hosted compile 诊断矩阵）、安装器未签名。
- 包体：nsh 预构建 Windows runtime 约 78MiB，便携 zip 31.47MiB 仍处 25–40MB 单平台档（P4 4.0）。
- 启动：nsh runtime 建窗开销为主，P1 档位按实测如实评分。
- 能力边界：Markdown HTML 块富编辑/图片落盘打印、外部 LSP、PPT 图片动画、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、旧 Office 二进制版式（见能力台账 8 行 8.0%）。
- 工作区跨窗草稿：偏好通过 `Storage` 实时同步，工具文档内存态 last-write-wins 持久化，不合并未保存草稿。
