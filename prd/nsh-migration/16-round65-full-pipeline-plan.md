# 16 · desktop-nsh 第 65 轮：最新 nsh 0.11 + 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-23）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含测试期版本），以冻结的
> `apps/desktop-tauri` 为功能唯一基准完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；每完成
> 一个独立大步骤即提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `ac57d422`（`origin/main` 同步，0/0，工作区干净；远端 `feat/mobile-cmp-v1.7`、
> `feat/rune-round52-parity-exceed`、`feat/rune-round59-fullscore` 均已合入 main，0 ahead）。
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：`nsh 0.11.0 (02c8f4f)` CLI + `nsh-core 0.11.0` + nsh Kit
>    (`nsh-base` / `nsh-testing` / `nsh-updater` 0.11.0)；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity`（升至 0.11）全通过；
> 4) 三阶段缺口清单逐项落地并有自动化断言或 Rust 单测证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与性能门禁
>    (`nsh-perf.ps1 -Rounds 3 -Enforce`、`nsh-long-session.ps1 -Enforce`) 通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | `git fetch --all --prune && git pull --ff-only origin main` → `ac57d422`（Already up to date） | `git status` clean |
| 其它分支合并 | `feat/mobile-cmp-v1.7` 0 ahead / 180 behind；`feat/rune-round52-parity-exceed` 0 ahead / 160 behind；`feat/rune-round59-fullscore` 0 ahead / 9 behind → 均已合入，无需合并 | `git log main..origin/<branch>` 为空 |
| 最新 nsh | GitHub Release `v0.11.0`（2026-12-23T11:51Z，tag `02c8f4fba`）> nightly（2026-12-23T02:23Z，`58f2f64`）；crates.io `nsh-cli`/`nsh-core`/`nsh-base`/`nsh-testing`/`nsh-updater` newest=`0.11.0` | GitHub API / crates.io API |
| nsh Kit | `nsh-kit` 无独立 npm/crates 包；即随 nsh 分发的 UI Kit 组件层（`nsh/base` = `nsh-base` 0.11.0，配合 `nsh-core`/`nsh-testing`/`nsh-updater` 0.11.0） | 仓库 About 组件表 `nsh/base (nsh Kit)`；nsh 0.11.0 已安装并生成 0.11 类型 |
| CLI 安装 | `cargo install nsh-cli --version 0.11.0 --locked --force` → `nsh 0.11.0 (02c8f4f)`；同时 `%LOCALAPPDATA%\nsh\bin\nsh.exe` 已更新为 0.11.0 | `nsh --version` |

## 1. 0.11 迁移清单（Phase 0）

| 破坏性变更 | 本项目影响 | 迁移 |
| --- | --- | --- |
| Rust 文件对话框 `pick_paths` / `pick_save_path` / `OpenDialog`/`SaveDialog` → `file_dialog()` | `ext/qraft-native/src/files.rs` 三处 | 改用 `file_dialog().title(...).filter(FileFilter::new(...)).open_file()/open_files()/open_folder()/save_file()` |
| `nsh.json` 最低版本 | `nsh.json` `nsh >=0.10.1` | 升 `>=0.11.0` |
| ext `nsh-core` 版本 | `Cargo.toml` 0.10.1 + lock | `nsh-core = "0.11.0"` + `cargo update -p nsh-core --precise 0.11.0`（连带 `nsh-macros 0.11.0` / `taffy 0.17.0`） |
| Windows Input 默认 `autoCorrect=true` | 全部工具/设置输入框会被拼写纠正 | `Field` 包装与全部直接 `<Input` 统一 `autoCorrect={false}`（14 文件） |
| Select/Combobox 弹层按最宽项变宽 | 现有 `popupClass` 均带 `min-w`/`max-h`/`w-[...]`，局部验证 | UI 阶段浏览器/真窗核对 |
| DataTable / NavStack / shared / font_feature_settings / coords_at_pos | 未使用 | 不涉及 |
| TypeScript 7 编译器缓存 | 首次 `nsh check` 下载 9.3MB 到 `%LOCALAPPDATA%\nsh\typescript-7.0.2-win32-x64` | 已下载并由 `nsh check` 验证 0 类型错误 |

CI/门禁同步：`.github/workflows/ci-nsh.yml`、`release-nsh.yml`、`visual-regression.yml` 安装/校验
`0.11.0`；`scripts/check-nsh-parity.mjs` 期望 `>=0.11.0` / `nsh-core 0.11.0` / CLI `0.11.0`；
`package-windows.mjs` / `nsh-sbom.mjs` / `README.md` 版本口径更新。

## 2. 差距审计结论（Tauri 冻结参考壳 vs NSH 当前实现）

只读审计（壳层 / 46 工具 / 4 工作区三路）确认的**真实功能缺口与行为缺陷**：

### 2.1 壳层（P1）

- `sidebar.tsx` 折叠 rail 分类图标只调 `expandCategory`，不展开侧栏 → 无可见效果；Tauri 同时 `toggleSidebar()`。
- `search.ts` 全局搜索只索引 14 个扁平设置项 + 4 页面 + 工具，缺工具内分区 / 设置字段索引与 `data-search-anchor` 跳转高亮；设置跳转不切到 Tools 分区。
- `fontWeight` 设置只持久化不生效（`theme.ts`/`state.ts` 未应用）；Tauri 写入根字重并继承。
- `routing.ts` `shortcutEscape` 在无浮层时清空当前工具输入（破坏性、与 Tauri 不同），且不退出 `history`/`extensions` 视图。

### 2.2 壳层（P2）

- 工具快捷键 `execute/clear/copy` 对保留本地状态视图（json-formatter / text-compare / regex-lab / text-processor）静默无效，无「不支持」回声。
- 设置/关于弹层不可拖动/缩放、遮罩点击不关闭。
- 剪贴板检测 `dismissed` 在剪贴板未变时永不再提示；Base64 启发式与 Tauri 不同。
- 收藏未过滤默认 `text_editor`；popout 未拒绝 special 条目。
- 文件拖放忽略落点位置/当前工具优先级。
- 全局搜索文本命中只跳行列不做匹配高亮/选中；默认模式 `feature` 与 Tauri `text` 不同、重开不重置选项。
- 更新弹窗安装中仍可关闭/取消；缺安装模式标签与手动下载提示。
- 旧数据迁移缺失（`Shift+Alt+C` 快捷键、`markdown_preview` toolId、旧收藏）。
- popout 关闭不触发主窗工具状态回灌。
- 标题栏 File/View 菜单无禁用态与快捷键提示。
- 命令面板动作执行后不关闭浮层；只匹配当前语言标签。
- 启动落地页 NSH 为欢迎页、Tauri 为 `text_editor`（保留 NSH 欢迎页作为有意差异，测试与产品体验依赖；在报告登记）。

### 2.3 工作区（P1 + 行为缺陷）

- **Office xlsx 安全与能力**：UI 硬编码 200 行 × 26 列（后端解析 2000×100 / Tauri 同 2000×100）；
  保存直接覆写原文件为仅 inlineStr 的最小 OOXML（丢合并/列宽/样式/公式/超限行），Tauri 只做另存导出。
- **编辑器恢复**：持久化 `draft` 截断 200k 字符且不存 mtime；恢复后 `mtimeMs=0` → 假脏、截断保存、跳过外部修改校验。
  超大 path-backed tab 应重读磁盘或同时剥离 draft/savedContent。
- **Close All 脏标签**只确认并关闭第一个标签。
- **外部修改条 Dismiss** 每 4s 轮询立即重现（未记录已忽略基线）。
- **保存并关闭** 先关闭再更新元数据，`recentlyClosed` 留旧内容/假脏。
- **Markdown 切换/关闭标签** 未清理 `renameId`/`conflict` 条。
- **Hydrate** 丢 `languageAuto`/`tab.wordWrap`。
- **Markdown 粘贴/拖放图片资源管线**缺失（Tauri：`md_save_image_asset` + `mdasset:` 引用 + 渲染解析）。
- Markdown：激活时外部修改提示、打印、HTML 导出保真（主题/KaTeX/Mermaid）、大纲高亮/折叠、WYSIWYG 主题。
- 编辑器 P2：Save All 跳过未命名、标签右键菜单不全、标签对比只读、缺「以编码重新打开」、只读阈值 2MB vs Tauri 20MB、
  语言表 22 vs 42 + 内容嗅探、每标签 wordWrap、冲突缺「与磁盘对比」、固定标签关闭确认。
- PDF P2：页图导出仅当前页/当前缩放（Tauri 范围 + 1x/2x/3x）、合并不能含未保存标签、叠加标注不可选/编辑/配色。
- Office P2：Word 版式子集（编号类型/超链接/分页/页眉页脚）。

### 2.4 46 工具

**P1（能力缺失 / 行为缺陷）**

- `otp_generator`：TOTP 展示码不会在 30s 周期滚动时自动刷新（倒计时在更新，`runTool` 未触发），显示旧码。
- `certificate_decoder`：缺 X.509 扩展清单（critical + 摘要）与 ASN.1 详情；仅 12 个基础字段。
- `public_key_decoder`：RSA/EC/Ed25519 参数段（key size/exponent/modulus/curve/point/raw bytes/fingerprint）缺失。
- `base64_codec`：预览只认 `data:image/`；缺音频/视频/PDF 卡片、`[offset=N]` 错误定位与输入→输出字节统计。
- `json_formatter`：查询仅手写 keys/index/wildcard/descend，缺 JMESPath 引擎切换、过滤器/函数与错误展示。
- `markdown_editor`：缺打印 / 导出 PDF 入口（平台边界需登记）。

**P2**

- `json_formatter`：缺诊断与修复报告/自动快照历史/固定/删除持久化/剪贴板提示。
- `regex_tester`：缺速查参考面板与可编辑测试用例（描述/期望匹配/清空）。
- `text_compare`：缺行内模式/同步滚动/隐藏未变更控件。
- `text_editor`：标签右键菜单不全、标签对比缺补丁导出、Markdown 视图模式切换不全（另见 2.3）。
- `pdf_editor`：页图导出仅当前页/当前缩放；叠加标注不能编辑文本/换色（另见 2.3）。
- `hash_calculator`：文件哈希缺流式进度/取消/字节统计。
- `json_minifier`（文本处理）：`sentences`/`paragraphs` 统计硬编码为 0。
- `cron_parser`：`count` 参数未渲染、预设 6 条（Tauri 8 条）。
- `jwt_parser`：缺 `iat`/`exp` 可读时间行。
- 媒体对比面板：色盲模拟缺原图+3 缺陷对比与逐图下载；PNG 压缩缺原图/结果并排与节省百分比。
- 下载命名/格式：JSON↔CSV 默认名/过滤器、JSON 表格 CSV/TSV 双下载与渲染上限提示。

## 3. 原子节点与验收

### Phase 0 · 工具链升级（预计 40–60 分钟）

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N0.1 | nsh 0.11.0 CLI/`nsh-core 0.11.0`/`nsh.json`/CI/parity/打包脚本版本同步 + `files.rs` `file_dialog()` 迁移 + Input `autoCorrect={false}` | `nsh check` 0 错误；ext fmt/clippy/test 全绿；parity 16/16 | 30 min |
| N0.2 | 隔离 `nsh test` 全绿 ×2；提交 `chore(nsh): 升级 nsh 0.11.0 工具链并迁移文件对话框与输入纠错` → merge main → push | `nsh test` 全绿；`main == origin/main` | 20 min |

### Phase 1 · 功能对齐（预计 3–4 小时，按独立大步骤提交推送）

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N1.1 壳层 P1 | 折叠侧栏分类展开、字重落地、Esc 语义、全局搜索工具分区/设置字段索引 + 锚点跳转高亮 + 设置 Tools 分区 + 默认/重置语义 | `App.test.tsx` 新增断言全绿；`nsh check` 0 | 40 min |
| N1.2 工作区 P1 与缺陷 | Office xlsx 网格上限/另存保护/截断提示；编辑器恢复 mtime/超长草稿；Close All、外部修改 Dismiss、保存并关闭、Markdown 标签状态、hydrate 修复 | ext Rust 单测 + TSX 回归通过 | 45 min |
| N1.3 工具对齐 | OTP 周期自动刷新；证书扩展/ASN.1、公钥参数段；Base64 MIME 卡片/错误定位/字节统计；文本处理统计、Cron count/预设、JWT 时间行、下载命名/表格双下载、正则速查与用例编辑、媒体对比面板、哈希进度等 P2 | 定向 `nsh test` 用例通过；ext tests 绿 | 75 min |
| N1.4 工作区 P2 | Markdown 图片资源管线（Rust 路由 + 粘贴/拖放 + 预览解析）、Markdown 外部修改提示/打印导出/HTML 保真/大纲/WYSIWYG 主题；编辑器 Save All/标签菜单/对比/编码重开/阈值/语言与嗅探/每标签换行/冲突对比/固定关闭确认；PDF 范围倍率导出/未保存合并/标注编辑；Word 编号/链接等 | 定向 `nsh test` 用例通过；ext tests 绿 | 90 min |
| N1.5 壳层 P2 | 工具动作注册与回声、弹层拖动/缩放/遮罩、剪贴板检测修复、收藏/popout 守卫、拖放落点路由、搜索高亮、更新弹窗守卫、旧数据迁移、popout 回写、菜单禁用态/快捷键、命令面板关闭与双语匹配 | 新增断言全绿；文档登记 | 60 min |
| N1.6 阶段收口 | 对齐报告/README/账本更新；全量门禁；提交合并推送 | parity 16/16；`main == origin/main` | 20 min |

### Phase 2 · UI 优化（预计 2 小时）

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N2.1 壳层视觉与布局 | 参考 Tauri 布局 + 同领域精品（Linear/Raycast 式密度与层级），优化侧栏/标题栏/欢迎页/浮层间距、截断、空态、焦点环、窄窗换行；保持 Linear 设计语言与 token | `nsh check` 0；视觉矩阵 8×2 场景非空；截图本地复核 | 50 min |
| N2.2 工具与工作区细节 | 统一 26px 面板标题栏/底状态栏、ConfigRow 紧凑度、工具栏换行、长文本省略、滚动链、空态双向居中；改进 Markdown/Editor/PDF/Office 工具条与状态呈现 | 回归用例绿；视觉复核 | 40 min |
| N2.3 可访问性与主题 | 角色/标签/焦点环/键盘路径补齐；高对比/减少动效联动；主题预设切换一致性 | 现有 a11y/theme 断言 + 新断言通过 | 30 min |

### Phase 3 · 性能优化（预计 2 小时含 release 构建）

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N3.1 动效与交互 | 统一 `motionMs` 过渡、hover/press 反馈、适度使用 0.11 特性（gradient text / clipPath polygon / variable fonts），避免过度动画 | 断言与视觉复核 | 30 min |
| N3.2 运行时性能 | 信号粒度/派生缓存/虚拟化/懒加载/防抖；启动路径延迟非关键工作；编辑器/历史/搜索重渲染优化 | `nsh test` 全绿；代码审阅证据 | 40 min |
| N3.3 包体与 release | `nsh package --target windows` 重建 + 便携打包 + SBOM/更新清单 + 资产校验；`nsh-perf.ps1 -Rounds 3 -Enforce` + `nsh-long-session.ps1 -Enforce` | 启动 ≤550ms / RSS ≤100MB / CPU ≤1% `BUDGET_OK`；资产校验 PASS | 60 min（含 LTO） |
| N3.4 交付收口 | 全量门禁两遍；README/对齐报告/验证记录/评分卡；最终提交合并推送 | `main == origin/main`；所有 Oracle 项有实际输出证据 | 30 min |

## 4. 执行与提交纪律

- 每个独立大步骤（N0、N1.1–N1.6、N2.1–N2.3、N3.1–N3.4）完成后：跑对应门禁 → 提交 → `git merge --no-ff`（或快进）到 `main` → `git push origin main`。
- 若在非 main 分支开发，合入前确保 `main` 可运行；提交信息遵循 Conventional Commits（中文描述）。
- 测试/性能数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE` 文件；
  清理仅允许删明确的 `cn.wait.qraft.test` 目录（带路径断言）。
- 每轮验证写入仓库根 `.goal-loop-ledger.md`。


## 5. 执行结果（2026-12-24）

- **Phase 0**（`75b26c1c` → merge `a91bf2c5`）：nsh 0.11.0 工具链、`file_dialog()`、`autoCorrect`、CI/parity 同步；`nsh check` 0、ext 278、`nsh test` 326 ×2、parity 16/16。
- **Phase 1 功能对齐**（N1.1 `0aef97d5` / N1.2 `9f9392c3` / N1.3 `1c13b92e` / N1.4 `c1449247` / N1.5 `90b31655`，各自 merge 推送）：壳层 P1/P2、工作区 P1/P2 与行为缺陷、工具 P1/P2（OTP 自动刷新、证书扩展/ASN.1、公钥参数、Base64 定位/字节/卡片、统计/下载等）；测试从 326 增至 341；ext 从 278 增至 283。
- **Phase 2 UI 优化**（`4ea7244b` → merge `d6ef70c0`）：Tooltip 气泡、侧栏/欢迎页/工具头/状态栏/Toast/标题栏与配置列 96px 对齐；341 tests 全绿 + 0 tooltip 告警。
- **Phase 3 性能优化**（`4beb9543` → merge `1c5cb8d9`）：Markdown 大纲/统计缓存、欢迎页行宽 computed + smoothWheel、Office 网格窗口化；release 重建、签名清单、性能/长会话/视觉门禁与最终全量回归见 `17-round65-verification.md`。
- **偏差与边界**：本地缺失上轮 updater 私钥 → 使用新 `nsh keygen` 密钥对轮换 `updater.publicKey`（新私钥仓库外保存，CI Secret 待同步）；工具/工作区剩余未对齐项已在 `17-round65-verification.md` §4 与 README 如实登记。工具审计的 JSON JMESPath/媒体对比网格/正则速查/哈希流式进度等未在本轮全部落地，作为后续轮次 backlog。
