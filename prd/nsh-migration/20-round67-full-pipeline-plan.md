# 20 · desktop-nsh 第 67 轮：nsh nightly（b57d470）+ 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-25）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含测试期 nightly），以冻结的
> `apps/desktop-tauri` 为功能唯一基准完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；每个独立
> 大步骤提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `b838c1b4`（`origin/main` 同步 0/0，工作区干净；远端仅 `origin/main`，无其它分支待合并）。
>
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：`nightly` 通道 `b57d470`（2026-12-23T22:55Z 发布，
>    较上轮 `a6ab419` 领先 80 提交；`nsh 0.11.0 (b57d470 nightly 2026-12-23)`）；生成 Rust workspace
>    的 `nsh-core` / `nsh-base` 等解析到 `git rev=b57d470`；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity` 全通过；
> 4) 三阶段缺口逐项落地并有 Rust 单测或 TSX 断言证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与性能/长会话/视觉/a11y 门禁通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | `git fetch --all --prune && git pull --ff-only origin main` → `b838c1b4` | `git status -sb` clean |
| 其它分支合并 | 远端仅 `origin/main`（无其它分支待合并） | `git branch -r` |
| 最新 nsh | GitHub Release `nightly`：`nsh nightly 2026-12-23 (b57d470)`（2026-12-23T22:55Z 发布，`b57d470b9f8f3b9928378a0e1bf00dbec2f1b466`），较上轮 `a6ab419` 领先 80 提交；最新稳定仍为 `v0.11.0`（`02c8f4f`）；crates.io 最新 `0.11.0` | GitHub API / `nsh --version` = `nsh 0.11.0 (b57d470 nightly 2026-12-23)` |
| nsh Kit | 随 nsh 分发的 `nsh/base` 组件层；`.nsh/rust/Cargo.toml` `[patch.crates-io]` 把 `nsh-base` / `nsh-core` / `nsh-testing` / `nsh-updater` 等全部指向 `git rev=b57d470` | `.nsh/rust/Cargo.lock` `source = "git+...rev=b57d470..."` |
| CLI 安装 | `nightly` Windows zip（143,252,173 B，sha256 `cabe8074041f970205883d0a5d192851915ea2fd34c6eab184e28db4574f161e`）经 `gh-proxy.com` 下载校验后解压覆盖 `%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe` | `nsh --version`；sha256sum 一致 |

## 1. nightly b57d470 相对 a6ab419 的可用增量与迁移点（80 提交）

| 变更 | 本项目影响 | 行动 |
| --- | --- | --- |
| `windows: Expose inline text links as UIA hyperlink elements` / `windows: Leave the IME window to the system for onTextInput views` | UIA 树与 IME 输入路径改进 | Phase 2 复跑 `nsh-a11y.ps1` |
| `rich_editor: Make images blocks with an inline option` / `rich_editor: Shrink images to fit the box their classes give it` | WYSIWYG 图片块与缩放改进 | Phase 1/2 核对 Markdown 图片渲染 |
| `editor: Keep the text between two comments when toggling a block comment` | 编辑器块注释切换修复 | 核对现有编辑器命令 |
| `testing: Commit IME composition on first headless submit` | 无头测试 IME 提交语义 | 可补 IME 组合/提交回归 |
| `listbox: Sync highlighted value when item list update keeps the same index` | 列表高亮同步 | Phase 2 核对下拉/列表 |
| `core: Keep the state of components JS moves to another component` | 跨组件移动状态保持 | 核对 popout/条件渲染 |
| `package: Keep positions in a packaged app's JS errors` | 生产包 JS 错误栈保真 | Phase 3 打包复验 |
| `core: Size an aspectRatio box by the size it is flexed to` / `core: Scroll to the end of the content inside the trailing border` | 布局计算修复 | Phase 2 截图核对 |

## 2. 差距审计（Tauri 冻结参考壳 vs NSH，2026-12-25，三份只读审计）

审计覆盖壳层/页面（20 项）、46 工具（20 项）、4 工作区（21 项），确认本轮高价值缺口并全部落地：

- **壳层/窗口**：多文件拖放仅取首个且 `.md` 路由错误；第二实例/再次打开不置前主窗；窗口态恢复裁剪负坐标/大尺寸/丢失全屏；窄窗（720–759px）强制轨栏不可展开；侧栏特殊项可被收藏；关闭/退出不冲刷编辑器/Markdown 防抖草稿；无错误边界；英文界面 About 变更类别/技术栈/色板名泄漏中文；更新弹窗缺安装模式/进度条/重复点击守卫；标题栏 File 菜单缺禁用态与快捷键提示；全局搜索命中只跳行不选中；全局替换未按行/未保留正则反向引用/未跳过大文件只读标签。
- **工具**：JSON 格式化器缺多格式智能输入（XML/YAML/TOML/JSON5/Properties/URL）、修复管线与错误定位、自动历史/固定、树复制路径/值推断/子节点上限、发送到菜单；公钥解析截断密钥材料；IP 解析 IPv4 CIDR 误用主机地址、IPv6 裸地址缺网络/末地址字段；Cron 描述覆盖窄、预设不随 6 段模式适配；正则缺命名分组/嵌套解释/会话持久化；证书 ASN.1 转储不可见；图片元数据缺文件名/交错/动画/背景色；Base64 专用视图不展示宽松解码告警；时间戳相对时间硬编码英文；JWT 不忍空白与 padding；JSON 数组表格仅渲染 200 行；工具条发送到缺失。
- **工作区**：四工作区保存竞态（保存期间编辑被标为已保存）；编辑器工作区 >200k 草稿被截断持久化；同路径重开 PDF/Office 复用旧字节；编辑器查找缺大小写/全词/正则选项；外部修改检测仅活跃标签；未命名标签不按内容推导标题/语言；编码切换在脏文档下不能重新解码载入；Markdown 打开不做编码检测/二进制护栏、保存固定 UTF-8、视图模式与主题不持久化、源码模式无查找；PDF 标注不可在页内选中/删除；编辑器标签对比缺忽略空白/统一视图/折叠；文本编辑器侧栏缺全部保存/关闭入口。
- **本轮保留边界（登记，不冒称完成）**：编辑器每标签撤销栈常驻（M）、内建语言服务深度（L，原外部 LSP 边界）、编辑器右键菜单（M）、文本编辑器 Markdown 完整预览管线/Markdown WYSIWYG 公式与 Mermaid（M–L）、忽略大小写时文本比较保持 DiffView（M）、文本比较 inline/同步滚动/复制块（M）、PDF 分块异步打开（M）、Office Word 表格列宽/纵向合并与日期/数字格式显示（M）、popout 关闭回写主窗（L）、浮层逐字段锚点与工具专用搜索锚点（L）；外部 gate（NVDA/真机 IME、Authenticode、真实 Release 端到端、非 Windows 资产）维持 BLOCKED。

## 3. 原子节点与验收

### Phase 0 · 工具链升级与基线

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N0.1 | 安装 nsh nightly `b57d470`（CLI + runtime，sha256 校验）；`nsh check` 0 类型错误；`.nsh/rust` 生成 workspace 对齐 git rev `b57d470`；README/parity 口径更新 | `nsh --version` = nightly b57d470；`nsh check` 0 错；生成 workspace `Cargo.toml`/`Cargo.lock` rev 数 30/30 为 b57d470 | 通过 |
| N0.2 | 隔离 `nsh test` 基线；static 门禁 theme/ledger/parity | `nsh test` **353 passed / 0 failed**（Rust 292 + TSX 61）；parity **16/16** + theme + ledger 通过 | 通过 |
| N0.3 | 计划文档落盘；提交 `chore(nsh): 升级 nsh nightly 至 b57d470 并同步工具链口径` → merge main → push | `main == origin/main` | 通过（`c999fe6e` → merge `9535e08a`） |

### Phase 1 · 功能对齐（已收口）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N1.1 Markdown 图片资产 | ext `markdown.save_image` / `markdown.read_image`（`app_data_dir/markdown_assets`，白名单/16MB/防穿越，单测）+ `src/markdown-assets.ts`（会话缓存/异步解析/还原）+ 源码 `onPaste`、WYSIWYG `onPasteFiles`、预览/导出解析、`App.test.tsx` 粘贴落盘断言 | ext `markdown_assets_roundtrip_and_reject_traversal`；TSX `markdown pastes image files into local mdasset assets` | 通过（`0c08f3a6`） |
| N1.2 保存竞态与草稿持久化 | 编辑器/Markdown/Office/PDF 保存前快照并按快照清脏；编辑器工作区 >200k 整份剥离（对齐 Tauri，不再截断）；PDF/Office 同路径重开按新会话替换旧标签 | 定向与全量测试通过（`nsh test` **407/407**） | 通过（同上） |
| N1.3 JSON 格式化器全量对齐 | ext 复用共享 `json_ops`/`json_repair`（`toml` 依赖入 lock）：多格式智能解析、修复管线与报告、语法诊断（Lx:Cy + 类别）、`json.repair`/`json.diagnose` 路由；TSX 修复报告/错误定位/自动历史合并与固定保护/树复制 JSONPath + URL/颜色/日期推断 + 1000 子节点上限 + 发送到 | Rust `json_process_smart_parses_multi_format_and_respects_sort_flag`、`json_repair_and_diagnose_follow_shared_pipeline`；TSX `json formatter parses non-json formats, repairs with report and enriches tree` | 通过 |
| N1.4 工具小缺口批 | 公钥全量密钥材料；IP 解析 IPv4 网络 CIDR 与 IPv6 完整字段；Cron 周/月/年/工作日与 6 段秒描述 + 预设适配；正则命名分组/嵌套解释/会话持久化；证书 ASN.1 折叠区；图片元数据文件名/交错/动画/背景色；Base64 告警条；时间戳相对时间本地化；JWT 空白/padding 宽容（qraft-core + 单测）；JSON 表格虚拟化渲染 2000 行 | ext 新增 `ip_parser_uses_network_cidr_and_full_ipv6_fields`、`cron_describe_covers_weekly_monthly_yearly_and_seconds_mode`、JWT 新测试；全量通过 | 通过 |
| N1.5 壳层/窗口对齐 | 多文件拖放逐项路由且 `.md` 归 Markdown；第二实例/reopen 主窗 show+focus；窗口态恢复保留负坐标并恢复全屏；窄窗侧栏可展开；特殊项收藏/右键菜单禁用；关闭/退出冲刷编辑器与 Markdown 草稿（`closeOnPress:false` + `win.close()`）；根与 popout ErrorBoundary；英文 About 类别/技术栈/色板名修正；更新弹窗安装模式/进度条/忙碌守卫；标题栏菜单禁用态与快捷键提示；全局搜索跳转选中命中；全局替换按行/正则反向引用/跳过大文件 | `nsh check` 0；全量 TSX/Rust 测试通过 | 通过 |
| N1.6 编辑器与 Markdown 对齐 | 查找条大小写/全词/正则；外部修改检测覆盖全部标签（单次 `files.stat_many`）；未命名标签按内容推导标题/语言；编码弹出层「按所选编码重新载入（放弃修改）」；标签对比忽略空白/统一视图/折叠；Markdown 编码检测读写与二进制护栏、视图模式/主题持久化、源码查找条（Ctrl+F）；侧栏全部保存/关闭按钮 | 全量测试通过；`editor-encoding-reload` / `md-find-bar` 等新控件接线 | 通过 |
| N1.7 PDF 页内标注交互 | 标注可点击选中（选中环 + 侧栏编辑联动 + 页内删除按钮），落点模式与选择互斥；PDF/Office 重开刷新 | 全量测试通过 | 通过 |

### Phase 2 · UI 优化（已收口）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N2.1 浮层模态化 | `OverlayLayer` 迁移 `nsh/base` 原生 `Dialog`：焦点陷阱/自动聚焦/关闭归还焦点、点背景关闭、Esc 原生关闭、fade 动画；安装更新中锁定关闭；保留 `overlay-scrim` 背景测试锚点 | `settings switches language…`、`extensions and about pages open` 定向通过；全量 **407/407** | 通过（`fec691fd`） |
| N2.2 列表可访问性 | 命令面板/全局搜索条目 `role=option` + `selected` 态；面板 `role=listbox` | 全量测试通过 | 通过 |
| N2.3 窄窗与信息密度 | 通用工具运行条 / 工作区工具栏 / Markdown 格式栏可换行；编辑器侧栏全部保存/关闭移入标题行避免 224px 溢出；标题栏菜单快捷键提示与禁用态；更新弹窗进度条；PDF 标注选中环 | `nsh check` 0；全量测试通过 | 通过 |

### Phase 3 · 性能优化与生产交付（已收口）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N3.1 运行时性能 | JSON 数组表格 2000 行改 `nsh/base` `List` 虚拟化（estimatedItemSize 30）；外部修改检测由每标签一次 `files.stat` 合并为单次 `files.stat_many` | `nsh check` 0；全量 **407/407** | 通过（`6c161d6f`） |
| N3.2 渲染缓存 | 既有编辑器搜索/统计/JSON 解析精度缓存保持；新增资源解析会话缓存（120 条）与 Markdown 图片资产缓存 | 代码审阅 + 全量测试 | 通过 |
| N3.3 Release 与门禁 | `nsh package --target windows` 重建（首建 runner 15m22s；最终 TSX 重打包 9.5s）+ `package-windows.mjs` 便携/更新归档/SBOM/签名清单 + NSIS Setup；`check-nsh-release-assets`；`nsh-perf.ps1 -Enforce`、`nsh-long-session.ps1 -Enforce`、视觉矩阵（重建基线 + 目检 + 原生 Dialog 居中修复复测）、`nsh-a11y.ps1` | exe **56,219,136 B** / 便携 zip **22,013,768 B** / 更新归档 **23,516,081 B** / Setup **16,713,855 B** / SBOM 479；资产 9/9 PASS；perf 中位 **502.6ms**（外部负载 66-68%；空载 375.9ms）/ RSS **80.63MB** / CPU 0% `BUDGET_OK`；长会话稳态 **-0.07%**；视觉 16/16 + RMSE 0%；UIA 81/51/0 | 通过 |
| N3.4 交付收口 | README/verification/ledger/performance-baseline 同步；全量门禁复跑（隔离 `nsh test` **407/407 ×2**、ext 344、根 workspace 542）、静态门禁 16/16；提交合并推送 | `main == origin/main`；工作区干净 | 通过 |

## 4. 执行与提交纪律

- 每个大步骤一个原子提交，Conventional Commits + 中文描述；提交后 `git merge --no-ff` 回 main 并 `git push origin main`。
- 每步提交前跑定向验证（`nsh check` + 定向 `nsh test --filter` + ext fmt/clippy/test），阶段收口跑全量门禁。
- 不碰 Tauri 冻结参考壳；只读对照。
- 测试数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 独立 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE/MD_ASSETS`；清理只删明确测试目录。
- 过程记录写入 `.goal-loop-ledger.md`（第 67 轮表）。
