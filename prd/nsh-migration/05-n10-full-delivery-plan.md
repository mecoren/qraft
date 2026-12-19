# 05 · desktop-nsh N10 计划：Tauri 功能零缺位与生产级交付

> 2026-12-19 · 基线 `main` @ `d6d57a9`（N9 收口之后）
> 技术栈：**nsh 0.10.1** + **nsh Kit（nsh-base 0.10.1）**（crates.io / GitHub 最新 release；`nsh/updater`、`RichEditor`、`DiffView`、`DataTable` 等 0.10.1 原语全部纳入）
> 基准对象：`apps/desktop-tauri`（Tauri，冻结只读）为功能/业务能力唯一基准；视觉保持现有 Linear 设计语言与组件工艺；
> 零 WebView、零第三方 UI 框架（仅 `nsh`、`nsh/*`、`qraft-native` 与相对模块）。
> 账本：仓库根 `.goal-loop-ledger.md`「desktop-nsh N10」小节。

## 0. 版本判定（N10.0）

| 项 | 结论 | 依据 |
| --- | --- | --- |
| nsh CLI | `0.10.1`（b799cb0，2026-12-18）为最新版本化 release | crates.io `nsh-cli` newest=0.10.1；GitHub Releases `v0.10.1`（latest）；本机 PATH 首位 `AppData/Local/nsh/bin/nsh.exe` 为旧 nightly 0.10.0，**统一改用 `~/.cargo/bin/nsh.exe`（0.10.1）** |
| nsh Kit | `nsh-base` / `nsh-core` / `nsh-testing` / `nsh-updater` 等全套 0.10.1 | crates.io 各 crate newest=0.10.1；`.nsh/types` 已包含 `RichEditor` / `DiffView` / `DataTable` / `nsh/updater` |
| nightly 预发布 | 不使用（技术不可行，非版本偏好）：`nightly`（2026-12-19 f82061a）来自 main，`Cargo.toml` 版本仍为 `0.10.0`；官方安装文档明确带 Rust nshm 的应用按「CLI 的版本」生成 runner 依赖，与 ext 的 `nsh-core 0.10.1` 冲突（N9.1 已记录同一结论） | crates.io 0.10.1 是当前可用的互联网最新版本化发布 |
| 0.10.1 采用清单 | Markdown WYSIWYG 用 `RichEditor`（`format: "markdown"` + `markdown()` 插件）；差异视图用 `DiffView`；自动更新用 `nsh/updater`（`checkForUpdate`/`downloadUpdate`/`installAndRestart`/`installOnQuit`）；表格用 `DataTable`；虚拟列表用 `List`；表单原语用 `Checkbox`/`Tabs`/`Tooltip`/`Progress`/`ColorPicker`/`OtpInput` 等 | `.nsh/types/nsh/*.d.ts`、nsh.dev 文档（app-updates / rich-editor / nsh-base） |

## 1. 基线核查（N10.0）

- `git fetch origin --prune`：远端仅 `origin/main`，本地 15 个分支全部已合并进 `main`（无待合并提交）；`main == origin/main`，工作区干净。
- 基线门禁：ext `cargo test --locked` 260 passed；`nsh check` 0；`nsh test` 283 passed（Rust 260 + TSX 23）；parity 11/11。
- 版本单一来源 7 处一致（`0.3.8`）。

## 2. 差距盘点（Tauri 基准 → N10 待办）

| 维度 | Tauri 基准能力 | N9 后 NSH 现状 | N10 目标 | 节点 |
| --- | --- | --- | --- | --- |
| 17 个工具 | 全部 46 工具有专用界面与完整参数/结果/文件通道 | 25 专用视图，17 个仍走通用面板（参数齐但缺少专用布局/辅助能力） | 17 个全部改专用视图并补齐 Tauri 行为 | N10.1–10.3 |
| Markdown | WYSIWYG（TipTap/ProseMirror）+ 源码/分屏/预览 + 工具栏/大纲/导出/富文本复制 | 受限预览 + 源码/分屏；**非 WYSIWYG** | 用 0.10.1 `RichEditor` + `format:"markdown"` 落地 WYSIWYG，保留源码/分屏/预览与全部既有能力 | N10.4 |
| 文本比较 / 文件比较 | 差异视图（内联/折叠/跳变/统计/补丁导出） | 文本比较自绘；编辑器无文件对比 | 统一采用 `DiffView`（并排/统一、忽略空白、hunk 导航、统计、补丁导出）；编辑器多选两 Tab 对比 | N10.4 |
| 编辑器 · 大文件 | >20MB 流式 `LargeFileViewer`（行锚点窗口/搜索/跳转/取消） | >2MB 整读后只读，无行窗口/搜索/跳转 | 流式大文件只读查看器（Rust 行锚点 + 行窗口 + 流式搜索 + 进度/取消 + 虚拟列表） | N10.5 |
| 编辑器 · 本地历史 | 覆盖保存前快照；列表/对比当前/恢复为新 Tab/清空（二段确认） | 无 | 复用 `qraft_runtime::store::file_history`，TSX 对话框 + `DiffView` 对比 + 恢复/清空 | N10.5 |
| 编辑器 · 目录树 | 左栏文件夹树（懒加载、展开持久化、新建/重命名/删除/定位/复制路径） | 仅「打开的编辑器」列表 | 文件树分组 + 树操作（Rust 路由复用 runtime 规则） | N10.6 |
| 编辑器 · 导航/快捷键 | Alt+←/→ 位置历史、重开标签、命名风格切换、全部保存/关闭 | 快捷键表已列 27 项，多项未接线 | 位置历史栈 + naming case + 全部 27 项快捷键接线 + 标题栏 File/View 菜单 | N10.6 |
| 标签栏 | 拖拽排序 | 右键左右移 | 指针拖拽排序（编辑器/Markdown/PDF/Office 统一） | N10.6 |
| 自动更新 | `app_check_update` / 进度 / 安装（in-place / NSIS）/ 手动分流 Releases | 仅检查 `latest-nsh.json` 并打开 Releases 页 | 接入 `nsh/updater`：检查/下载进度/安装并重启/退出时安装/打开 Releases；发布流水线产出 nsh manifest 与签名 | N10.7 |
| 历史页 | 虚拟列表、相对时间、点击重开工具 | 相对时间/清空确认，同步 200 条 | `List` 虚拟化 + `maxHistory` 全量 + 点击工具并回填 | N10.7 |
| 文件夹分析 | 流式扫描 + 进度 + 取消 | 阻塞执行无取消 | Rust 后台任务 + 进度轮询 + 取消令牌 | N10.7 |
| 图片批量 | 批量另存目录 | 逐张保存 | 批量另存到目录（文件夹对话框 + 原子写入 + 失败汇总） | N10.7 |
| 主题 | 5 套色板 + 自定义强调色 + system/light/dark | Linear 亮/暗 + 自定义 accent；旧色板 ID 仅兼容映射 | 对齐 Tauri 5 套色板 ID（obsidian/deep-sea/twilight/emerald-night/daylight/custom/system）并保留旧 ID 迁移 | N10.7 |
| 设置编辑器展示项 | 8 项（含 minimap/sticky/bracketPair 等 Monaco 项） | 4 项有效 + 3 项仅存偏好 | Editor 已有能力项全部接线；Monaco 专有项（minimap/sticky/bracketPair）在设置中明确标注为上游边界 | N10.8 |
| 文档工作区 | PDF 表单/叠加/导出；Office docx/xlsx/pptx | 已对齐并有更多（连续懒渲染/合并已开标签等） | 保持，回归验证 | N10.8/10.9 |
| 发版 | NSIS/便携/校验和/SBOM/更新清单 | 有打包/安装器脚本/校验和；**无 SBOM、无 nsh updater manifest** | 新增 NSH SBOM（CycloneDX 1.5）、`latest.json` 更新清单、资产校验与 release workflow 接线 | N10.9 |
| 性能 | 启动/RSS/CPU 预算、虚拟滚动、后台任务 | 中位 453.8ms / 84.05MB / 0% | 虚拟化历史/大文件、后台扫描、减少重渲染；复测 3 轮 BUDGET_OK | N10.8/10.9 |

### 2.1 17 个工具专用视图清单

- 格式化/校验：`xml_formatter`、`yaml_formatter`、`toml_formatter`、`sql_formatter`、`xml_xsd_tester`
- 生成器：`uuid_generator`、`ulid_generator`、`nanoid_generator`、`password_generator`、`lorem_ipsum`、`hmac_generator`
- 编解码/转换/媒体：`aes_crypto`、`basic_auth_generator`、`gzip_codec`、`html_codec`、`ipv4_subnet_calculator`、`video_to_gif`

## 3. 原子节点与验收条件

| 阶段 | 节点 | 交付内容 | 验收条件（Oracle） | 预估 |
| --- | --- | --- | --- | --- |
| N10 基座 | N10.0 | 拉取/核对 main 与分支、最新 nsh 0.10.1 版本判定、本计划、账本记账、分支 `nsh/n10-full-delivery` | 计划/账本入库；分支自 `main` 切出；基线门禁读数记录 | 0.5 h |
| N10 工具 | N10.1 | 格式化/校验 5 工具专用视图（配置栏 caption + 双编辑器分栏 + 统计 + 错误行定位/跳转 + XSD 双输入判定与问题行） | 5 个视图接入 `tool-view.tsx`；每条至少 1 条 TSX 用例；`nsh check` 0；`nsh test` 绿；`cargo test` 绿 | 4 h |
| N10 工具 | N10.2 | 生成器 6 工具专用视图（密码强度/熵/批量、UUID/ULID/NanoID 参数与字母表校验、Lorem 重新生成、HMAC 掩码/必填/算法） | 6 个视图 + 用例；`nsh check`/`nsh test` 绿 | 3 h |
| N10 工具 | N10.3 | 编解码/转换/媒体 6 工具专用视图（AES 错误面板、Basic Auth 双字段/解码结果、GZip 文件通道/压缩比/下载、HTML 三模式、IPv4 全字段/子网划分、视频转 GIF 进度/预览/下载） | 6 个视图 + 用例；后端路由补齐；`nsh test`/`cargo test` 绿 | 5 h |
| N10 文档 | N10.4 | Markdown WYSIWYG（RichEditor `format:"markdown"` + 工具栏/大纲/front matter/三种模式/导出/富文本）+ 文本比较与编辑器文件对比统一 `DiffView` | WYSIWYG 编辑/保存/复制/大纲用例；DiffView 并排/统一/忽略空白/hunk 导航/补丁导出用例；`nsh check`/`nsh test` 绿 | 5 h |
| N10 编辑器 | N10.5 | 大文件流式只读查看器（行锚点/行窗口/搜索/跳转/进度/取消/虚拟行）+ 本地文件历史（快照/列表/对比/恢复/清空） | Rust 单测 + TSX 用例；>2MB 文件可浏览/搜索/跳转；保存前快照可对比/恢复/清空；`nsh test`/`cargo test` 绿 | 4 h |
| N10 编辑器 | N10.6 | 编辑器目录树（懒加载/展开持久化/新建/重命名/删除/定位/复制路径）+ 编辑位置历史（Alt+←/→）+ 命名风格命令 + 27 项快捷键接线 + 标题栏 File/View 与 Markdown File 菜单 + 标签拖拽排序 | TSX 用例覆盖目录树操作/位置历史/命名风格/拖拽/菜单；`nsh check`/`nsh test` 绿 | 4 h |
| N10 壳层 | N10.7 | `nsh/updater` 更新链路、历史页 `List` 虚拟化+点击回填、文件夹分析后台进度/取消、图片批量另存目录、5 套色板对齐 | 更新弹窗状态机/历史虚拟化/扫描取消/批量另存/色板切换用例；发布脚本产出 nsh 更新清单；`nsh test` 绿 | 5 h |
| N10 工艺 | N10.8 | 0.10.1 原语采纳（Tooltip/Tabs/Checkbox/Progress 等）、布局瑕疵修复、动效与减少动效、性能优化（虚拟滚动/缓存/防抖） | `nsh check`/`nsh test` 绿；主路径截图走查无布局破损；性能读数不回退 | 4 h |
| N10 交付 | N10.9 | SBOM（CycloneDX 1.5）/发布清单/资产校验/CI 接线、parity 门禁扩展、README/02/03/00/01/账本回填、全量门禁、release 打包与性能 3 轮、真机走查 | 见 §4 全部退出 0；`nsh package` + 便携包 + 资产校验 PASS；`nsh-perf.ps1 -Rounds 3` BUDGET_OK；每批次提交合并 `main` 并推送 | 4 h |

预估总工期约 **42 h**（自动化连续执行为主）。

## 4. 本地等价验证清单

```bash
# ext Rust nshm
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked

# TSX 应用（务必使用 0.10.1 CLI：~/.cargo/bin/nsh.exe）
cd apps/desktop-nsh
export PATH="/c/Users/wait/.cargo/bin:$PATH"   # Git Bash；PowerShell 等价于前置 %USERPROFILE%\.cargo\bin
QRAFT_NSH_PREFS=<tmp>/prefs.json QRAFT_NSH_CONFIG=<tmp>/config.json QRAFT_NSH_WORKSPACE=<tmp>/ws.json nsh test
nsh check
nsh build --release
nsh package --target windows --out .nsh/out

# 仓库根
node scripts/check-nsh-parity.mjs
node scripts/verify-release-tag.mjs v0.3.8 --skip-git
node scripts/check-gpui-parity.mjs
node scripts/check-rune-parity.mjs
node apps/desktop-nsh/scripts/package-windows.mjs --skip-build \
  --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh
node scripts/check-nsh-release-assets.mjs --dir dist/nsh
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3

# 既有三壳门禁（不回归）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cd apps/desktop-tauri && pnpm prettier --check "src/**/*.{ts,tsx,css}" && pnpm lint && pnpm typecheck && pnpm test
```

## 5. 能力边界登记规则

nsh 上游与 Tauri（Monaco/pdf.js/WebView2）结构差异导致无法等价的能力，必须登记在 `02-alignment-report.md`「已登记边界」并说明原因与替代路径，不得静默缺失或假 UI 冒充。N10 预计新增/保留的边界：
- 编辑器 Monaco 专有项：LSP 语义补全、Minimap、sticky scroll、bracket pair colorization（nsh Editor 提供高亮/折叠/多光标/查找替换/诊断/装饰，无 Monaco 专有绘制）；设置项显式标注。
- Markdown：RichEditor（ProseMirror 架构）落地 WYSIWYG 后，与 TipTap 细节差异（扩展生态）保持边界说明。
- PDF/Office：不重建外观流、不还原版式（既有边界）。
- 平台：仅 Windows x64；安装器未签名（本机无 makensis 时仅 DryRun 校验）；更新签名密钥由发布流水线配置（无密钥时按 nsh 的 GitHub 源校验口径说明）。

## 6. 提交与合并策略

- 每完成一个节点（或同一主题的原子批次）：跑对应门禁（ext fmt/clippy/test、`nsh check`、相关 `nsh test`、parity）→ 单行 Conventional Commits 中文提交（`feat(nsh): …` / `fix(nsh): …` / `test(nsh): …` / `docs(nsh): …`）→ `main` 上 `--no-ff` 合并 → `git push origin main`，保持 `main` 始终可运行。
- 每个独立批次使用独立分支（`nsh/n10-<topic>`），完成后合入 `main` 并删除/保留由惯例决定。
- 最终 N10.9 全量验证后回填文档与账本，工作区干净，`main == origin/main`。

## 7. N10 执行结果（2026-12-20 回填）

| 节点 | 结果 | 验证读数 |
| --- | --- | --- |
| N10.0 | 基线核对、`nsh 0.10.1` 版本判定、计划与账本落盘；建 `nsh/n10-full-delivery` | 提交 `d7b10b9a` 合并入 `main`；基线 ext 260 / `nsh test` 283 / parity 11/11 |
| N10.1 | 格式化/校验 5 工具专用视图（XML/YAML/TOML/SQL/XSD：配置栏、双编辑器分栏、统计、错误行定位、XSD 问题行） | 提交 `dd762258` → merge `02f49ae6`；`nsh check` 0；`nsh test` 绿 |
| N10.2 | 生成器 6 工具专用视图（UUID/ULID/NanoID/Password 强度熵/Lorem/HMAC 掩码算法） | 提交 `aab7ebd0` → merge `e071d0a5`；`nsh check` 0；`nsh test` 绿 |
| N10.3 | 编解码/转换/媒体 6 工具专用视图（AES/Basic Auth/GZip/HTML/IPv4 子网/Video→GIF）；后端补 `video_preview_base64`、formatter extra、XSD extra | 提交 `06834e25` → merge `71598bb8`；ext 263 passed；`nsh test` 绿 |
| N10.4 | Markdown `RichEditor` WYSIWYG（StarterKit/TableKit/markdown/search，防抖回写、工具栏/大纲/front matter/导出）；文本比较与编辑器对比统一 `DiffView` | 提交 `da8345c9` → merge `71598bb8`；WYSIWYG 与 DiffView 用例通过 |
| N10.5 | 编辑器 >2MB 大文件流式行窗口只读查看（扫描进度/取消、虚拟行、跳转、搜索、复制行）+ 本地文件历史快照/对比/恢复/清空二段确认 | 提交 `731f2bc6` → merge `71598bb8`；Rust 大文件/历史单测 + TSX 用例通过 |
| N10.6 | 编辑器目录树（懒加载/展开持久化/新建/重命名/删除/定位/复制路径）、位置历史、命名风格、全量快捷键接线、标题栏 File/View 菜单、标签栏拖拽排序（`PanResponder`） | 提交 `74ac078b` → merge `e4d69fed`；`nsh check` 0；`nsh test` 绿 |
| N10.7–N10.8 | `nsh/updater` 更新链路、历史页 `List` 虚拟化、文件夹分析 Rust 后台流式进度/取消、图片批量另存目录、5 套色板对齐、0.10.1 原语采纳与布局/动效优化；Markdown 预览标题栏 `wrap` 修复裁切 | 提交 `2f10e190` → merge `00347185` → 同步远端 merge `129a8575`；`nsh test` **294 passed**（Rust 263 + TSX 31） |
| N10.9 | SBOM（CycloneDX 1.5，465 组件）/ `nsh update-manifest` `latest.json` / 资产校验扩展 / release workflow `RELEASE_BASE_URL` / parity 12/12 / 文档与账本回填 / 全量门禁 / release 打包与真窗冒烟 | 最终笔：TSX 605.1 KB + bytecode 677.7 KB（454 ms）增量打包；`Qraft.exe` 81,089,024 B（77.33 MiB）；便携 zip 32,712,270 B（31.20 MiB）SHA256 `586858d8…f6848`；更新归档 33,853,342 B；`latest.json` + `latest-nsh.json` + SBOM 生成、资产校验 PASS；`nsh-perf.ps1 -Rounds 3` 中位 **419.5 ms / 85.35 MB / 0%** `BUDGET_OK`；释放包 5 路由真窗截图核对；ext 263 / `nsh test` 294×2 / `nsh check` 0 / parity 12/12 / 根 workspace 与 Tauri 薄壳门禁全绿；Tauri 前端全量 2221/2222（已知 SearchDialog flaky，隔离 27/27） |
