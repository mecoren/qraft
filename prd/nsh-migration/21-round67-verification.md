# 21 · desktop-nsh 第 67 轮验证记录：nsh nightly b57d470 + 功能对齐 → UI 优化 → 性能优化（2026-12-25）

> 基线：`main` @ `b838c1b4`（`origin/main` 同步 0/0）；目标栈：**nsh nightly `b57d470`**（GitHub Release
> `nightly` 2026-12-23T22:55Z，`nsh 0.11.0 (b57d470 nightly 2026-12-23)`；较上轮 `a6ab419` 领先 80 提交；
> nsh Kit = `nsh/base` 组件层，生成 Rust workspace `[patch.crates-io]` 把 `nsh-core` / `nsh-base` / `nsh-testing` /
> `nsh-updater` 等全部指向 `git rev=b57d470b9f8f3b9928378a0e1bf00dbec2f1b466`）。
> 计划：`prd/nsh-migration/20-round67-full-pipeline-plan.md`；账本：`.goal-loop-ledger.md`。

## 1. 交付内容（按阶段 / 节点）

| 阶段 / 节点 | 交付 | 证据 | 提交 |
| --- | --- | --- | --- |
| Phase 0 工具链 | 安装互联网最新 nsh nightly `b57d470`（`nsh-windows-x86_64.zip` 143,252,173 B，sha256 `cabe8074041f970205883d0a5d192851915ea2fd34c6eab184e28db4574f161e`；覆盖 `%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe`）；生成 workspace `Cargo.toml`/`Cargo.lock` 30 处 rev 全量更新为 `b57d470`；README/parity 口径同步 | `nsh --version` = `nsh 0.11.0 (b57d470 nightly 2026-12-23)`；`nsh check` 0 类型错误；隔离 `nsh test` 基线 **353 passed / 0 failed**；ext **292 passed**；parity 16/16 + theme + ledger | `c999fe6e` → merge `9535e08a` |
| N1.1 Markdown 图片资产 | ext `markdown.save_image` / `markdown.read_image`（`app_data_dir/markdown_assets`、白名单 png/jpg/jpeg/webp、16MB、防穿越，单测）；`src/markdown-assets.ts`（会话缓存 120、去重加载、同步/异步解析、data URL 还原）；源码 `onPaste`、WYSIWYG `onPasteFiles`、预览/复制/导出解析 | Rust `markdown_assets_roundtrip_and_reject_traversal`；TSX `markdown pastes image files into local mdasset assets` | `0c08f3a6` → merge `e8397ecc` |
| N1.2 保存竞态与草稿持久化 | 四工作区保存前快照，只有内容未再变更才清脏；编辑器工作区 >200k 字符整份剥离 draft/savedContent（不再截断持久化）；PDF/Office 同路径重开按新会话替换旧标签并保留视图偏好 | 全量测试通过；原竞态/截断路径代码审阅 | 同上 |
| N1.3 JSON 格式化器全量对齐 | ext 复用共享 `json_ops`（多格式智能解析 XML/YAML/TOML/JSON5/Properties/URL、序列化与 stats、detectedFormat）与 `json_repair`（修复管线/错误定位）；`json.repair` / `json.diagnose` 路由；`json_formatter` 全量走 NSH `json_process`（尊重 `sort_keys`、indent 归一）；TSX 修复报告、`Lx:Cy` 诊断、自动历史（30s 会话合并/完全相同提升/固定保护清空）、树视图 JSONPath 复制 + URL/颜色/日期推断 chip + 1000 子节点上限、JSON/TextProcessor 输出「发送到」 | Rust `json_process_smart_parses_multi_format_and_respects_sort_flag`、`json_repair_and_diagnose_follow_shared_pipeline`；TSX `json formatter parses non-json formats, repairs with report and enriches tree` | 同上 |
| N1.4 工具小缺口批 | 公钥全量 RSA Modulus/EC 点/原始密钥（去 `truncated_hex`）；IP 解析 IPv4 CIDR 用网络地址、IPv6 裸地址补 CIDR/前缀/网络/末地址；Cron 周/工作日/月/年与 6 段秒描述 + 预设自动补 `0`；正则命名分组渲染、解释树递归子节点、会话持久化（`regex_tester_session_v1`）；证书 `asn1` 折叠区/复制；图片元数据文件名/交错/动画/背景色；Base64View 告警条；时间戳相对时间本地化（zh/en + 秒级刷新）；JWT 空白/padding/标准 base64 宽容（`qraft-core`）；JSON 表格虚拟化渲染 2000 行 | Rust 新增 3 项（IP/Cron/JWT）；`cargo test --locked` **344 passed**；全量 `nsh test` **407 passed / 0 failed**（Rust 344 + TSX 63） | `5f9632ed` → merge `acde2b1c` |
| N1.5 壳层/窗口对齐 | 多文件拖放逐项路由且 `.md` 强制归 Markdown；`secondInstance`/`reopen` show+focus 主窗；窗口态恢复保留负坐标/大尺寸并恢复全屏；窄窗（720–759px）侧栏可展开；特殊项收藏与右键菜单禁用；`closeOnPress:false` 下关窗/退出冲刷编辑器与 Markdown 草稿后再 `win.close()`；根与 popout `ErrorBoundary` 兜底；About 英文类别/技术栈/色板名本地化；更新弹窗安装模式/进度条/忙碌守卫；标题栏 File/View 菜单禁用态 + 快捷键提示；全局搜索跳转选中命中；全局替换按行 + 正则反向引用 + 跳过大文件只读标签 | `nsh check` 0；全量测试通过；`global search supports feature and text modes` 更新为断言 `Ln 1.9 · 5 已选` | 同上 |
| N1.6 编辑器/Markdown 对齐 | 编辑器查找条大小写/全词/正则开关并传入 Editor `search`；`checkExternalChange` 覆盖全部标签（单次 `files.stat_many`）；未命名标签按内容嗅探语言/标题（JSON `name/title/id`、首行、Markdown 去 front matter）；编码弹层「按所选编码重新载入（放弃修改）」；标签对比忽略空白/统一视图/折叠未变更；Markdown `read_text_encoded`/按编码写回 + 二进制护栏、视图模式/主题持久化、源码查找条（Ctrl+F）；编辑器侧栏全部保存/关闭按钮 | 全量测试通过；`nsh check` 0 | `c88b56c1` → merge `082b4b57` |
| N1.7 PDF 页内标注交互 | 页内标注可点击选中（选中环 + 侧栏联动编辑 + 页内删除按钮），落点模式与选择互斥；PDF/Office 同路径重开刷新 | 全量测试通过；PDF 用例新增 `pdf-overlay-remove-1-0` 断言 | 同上 |
| Phase 2 UI 优化 | `OverlayLayer` 迁移 `nsh/base` 原生 `Dialog`（焦点陷阱/自动聚焦/关闭归还焦点、点背景关闭、Esc、fade；更新安装中锁定并保留 `overlay-scrim` 锚点）；命令面板/搜索条目 `role=option` + `selected` + 列表 `role=listbox`；通用工具运行条 / 工作区工具栏 / Markdown 格式栏窄窗换行；编辑器侧栏按钮移入标题行；更新进度条；PDF 标注选中环 | `nsh check` 0；定向 `settings switches language…` / `extensions and about pages open`；全量 **407 passed / 0 failed** | `fec691fd` → merge `599335ae` |
| Phase 3 性能优化 | JSON 数组表格改 `nsh/base` `List` 虚拟化（`estimatedItemSize=30`，保留 2000 行渲染上限）；外部修改检测合并为单次 `files.stat_many`（原每标签一次 `files.stat`）；新资源解析会话缓存（120 条）；保留上一轮编辑器搜索/统计/JSON 解析精度缓存；窗口态恢复 NaN 防护、色板标签随语言切换 | `nsh check` 0；全量 **407 passed / 0 failed** | `6c161d6f` → merge `1c5414a1` |
| Release 与生产交付 | `nsh package --target windows --out .nsh/out` 重建（首建 runner 15m22s；最终 TSX 重打包 runner 缓存 9.5s）→ `package-windows.mjs` 便携/SBOM/签名清单 → NSIS Setup → 资产校验 9/9 → perf/长会话/视觉/UIA/外部 gate/根 workspace 门禁 → 最终隔离 `nsh test` ×2 | 见 §2–§3 | 收口提交 |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | `✓ No type errors`（nsh nightly b57d470） |
| 无头测试（隔离） | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE/MD_ASSETS`：`nsh test` | **407 passed / 0 failed ×2**（Rust 344 + TSX 63；2m06s / 1m20s；每轮前重置隔离目录） |
| Ext Rust | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt/clippy 通过；**344 passed / 0 failed**（新增：Markdown 资产、JSON 智能解析、JSON 修复诊断、IP、Cron、JWT；共享 `json_ops`/`json_repair` 模块测试随 `#[path]` 纳入） |
| 根 workspace | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked` | fmt/clippy 通过；**542 passed / 1 ignored / 0 failed**（qraft-core JWT 宽容解码新增用例） |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` / `check-nsh-theme.mjs` / `check-nsh-ledger.mjs` | **16/16**；7 套预设 × 35 token WCAG 通过；台账 46/46 · 101 行 · 94/7/0 = 6.9% |
| Release 包 | `nsh package --target windows --out .nsh/out` → `NSH_UPDATER_SECRET_KEY=… node apps/desktop-nsh/scripts/package-windows.mjs --skip-build` | 首建 runner **15m22s**（b57d470 release 全量 LTO），最终 TSX 重打包 **9.5s**；TSX bundle **754.0 KB js / 992.9 KB bytecode**；`Qraft.exe` **56,219,136 B（53.61MiB）**；便携 zip **22,013,768 B（20.99MiB，sha256 3ac8b9af…d07a）**；更新归档 **23,516,081 B（22.43MiB，sha256 29561d7d…97a4）**；SBOM **479 组件**；`latest.json` + `latest.json.sig`（89 B）签名成功 |
| NSIS 安装器 | `package-nsh-installer.ps1 -Makensis …` | `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,713,855 B（15.94MiB，sha256 0e973bc5…fdb08）**；已登记 `SHA256SUMS.txt` |
| 发版资产校验 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | **PASS（9 资产哈希/清单/SBOM/签名清单/Setup 一致）** |
| 性能门禁 | `scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round67-nsh.json -Enforce` | 5 轮 startup 635.5 / 472.1 / 469.6 / 502.6 / 546.6 ms → 中位 **502.6 ms**（≤550；测量时外部负载 ~66–68%，首建后空载首跑中位 375.9ms）；RSS 80.65 / 80.54 / 81.07 / 80.63 / 80.29 → 中位 **80.63 MB**（≤100）；空闲 CPU **0%**（≤1%）→ **BUDGET_OK** |
| 长会话门禁 | `scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r67.json -Enforce` | rounds=3 / samples=41，start 48.1MB / peak 81.16MB / steadyStart 81.13MB / end 81.07MB，稳态增长 **-0.06MB（-0.07%）**、尾部极差 0.09MB → **PASS** |
| 视觉矩阵 | `scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline` | **16/16** 截图非空（30,216–80,932 B），基线已提升；RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**；目检 settings/palette/about 原生 Dialog 居中与尺寸（598/618/518px 高、中心 399.5 vs 窗心 403.5）、markdown 主题按钮整组不拆行、布局/层级/截断正常 |
| UIA 走查 | `scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r67.json` | nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA） |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 状态声明一致（PASS 0 / FAIL+BLOCKED 13 / 共 13） |

## 3. 发行包构建与性能读数

- **Release 构建**（`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`，2026-12-25，nsh nightly `b57d470`）：
  release runner 首建 **15m22s**（b57d470 crates 全量 + fat LTO）；TSX-only 重打包 runner 缓存 **9.5s**；最终 bundle
  **754.0 KB js / 992.9 KB bytecode**（425ms）。`Qraft/Qraft.exe` **56,219,136 B（53.61 MiB）**
  （sha256 `3726008b…72da5`）；更新归档 `Qraft-0.3.8-windows-x86_64.zip` **23,516,081 B（22.43 MiB）**；
  便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **22,013,768 B（20.99 MiB）**（sha256 `3ac8b9af…d07a`）。
- **打包与签名**（`NSH_UPDATER_SECRET_KEY=C:/Users/wait/.config/qraft/qraft-updater.secret node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`）：
  `latest.json` + **`latest.json.sig`**（89 B）+ `latest-nsh.json` + CycloneDX 1.5 SBOM（**479 组件**，164,743 B）+ `SHA256SUMS.txt`（9 资产）。
- **NSIS 安装器**（`package-nsh-installer.ps1 -Makensis C:/Users/wait/AppData/Local/tauri/NSIS/makensis.exe`，40 扩展名 OpenWith 关联，未签名）：
  `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,713,855 B（15.94 MiB）**（sha256 `0e973bc5…fdb08`），已登记 `SHA256SUMS.txt`。
- **资产校验**：`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` → **PASS（9/9）**。
- **性能**（`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round67-nsh.json -Enforce`）：startup
  635.5 / 472.1 / 469.6 / 502.6 / 546.6 ms → 中位 **502.6 ms**（门槛 550）；RSS 80.65 / 80.54 / 81.07 / 80.63 / 80.29 MB
  → 中位 **80.63 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）→ **BUDGET_OK**。测量时同机外部负载约 66–68%
  （空载首跑 5 轮读数 3000.3/341.5/375.9/393.2/375.7 → 中位 375.9ms，RSS 80.79MB，0%）；对比第 66 轮 408.2ms / 80.22MB / 0%，
  RSS 基本持平、空载启动更优。
- **长会话**（`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r67.json -Enforce`）：
  rounds=3 / samples=41，start 48.10MB / peak 81.16MB / steadyStart 81.13MB / end 81.07MB，稳态增长
  **-0.06MB（-0.07%）**、尾部极差 0.09MB → PASS。
- **视觉矩阵**（`run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 与 `-Shell nsh -Baseline dist/visual/baseline`）：
  8 场景 × 2 宽度 = **16/16 截图非空**（30,216–80,932 B），基线提升后 RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**；
  发现并修复原生 `Dialog` 列表项左上排布问题（满窗高度居中容器 + `pointer-events: box-none`），复测
  settings 598px / about 618px / palette 518px 垂直中心 399.5 对齐窗心；本地目检 settings/palette/markdown 布局、层级、截断正常。
- **UIA 走查**（`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r67.json`）：nodes=81 / interactive=51 /
  unnamedInteractive=0 / passed=True（非 NVDA）；外部 NVDA/真机 IME 维持 BLOCKED。
- **性能优化落地**：JSON 数组表格 `List` 虚拟化（estimatedItemSize 30，保留 2000 行渲染上限）；外部修改检测批量
  `files.stat_many`（单 IPC 替代每标签一次）；资源解析会话缓存 120 条；窗口态 NaN 防护；色板标签随语言切换。

## 4. 关键说明与边界

- **工具链**：`nightly` `b57d470` 经 `gh-proxy.com` 下载并核对官方 sha256；旧 `nsh.exe` 被其它会话进程占用时先 `mv` 为 `.old` 再复制新二进制（运行中进程保留旧映像）；`.nsh/rust` 生成 workspace 由 `nsh test`/`nsh package` 重写并全量解析 `b57d470`。
- **测试隔离**：测试前重置临时 `prefs/config/workspace` 与 `%APPDATA%\cn.wait.qraft.test`；新增持久化类用例（Markdown 图片资产 / JSON 自动历史）在同一进程测试后主动还原 `markdown_preview_docs_v1` / `json_formatter_docs_v1` / `json_formatter_history_v1`，避免污染后续用例。
- **仍登记边界（未冒称完成）**：编辑器每标签撤销栈常驻（单 `<Editor>` 实例）、内建语言服务深度（原外部 LSP 边界）、编辑器右键菜单、文本编辑器 Markdown 完整预览管线 / Markdown WYSIWYG 公式与 Mermaid、忽略大小写时文本比较保持 DiffView、文本比较 inline/同步滚动/复制块、PDF 分块异步打开、Office Word 表格列宽/纵向合并与日期/数字格式显示、popout 关闭回写主窗、逐字段/工具专用搜索锚点；外部 gate（NVDA/真机 IME、Authenticode、真实 Release 端到端、非 Windows 资产）维持 BLOCKED。
- 本次未改 Tauri 冻结参考壳；三份只读审计仅用于差距对照，全部实现落在 `apps/desktop-nsh`（TSX + `ext/qraft-native`）与 `crates/qraft-core/src/tools/jwt_parser.rs`（JWT 宽容解码）。
