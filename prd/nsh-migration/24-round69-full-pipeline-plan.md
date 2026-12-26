# 24 · desktop-nsh 第 69 轮：nsh nightly（64ccb79 / 0.11.1）+ 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-26）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含 nightly），以冻结的
> `apps/desktop-tauri` 为功能唯一基准，完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；
> 每个独立大步骤提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `8d2e454f`（`main == origin/main`；仓库仅有 `main` 一个分支，无其它待合并分支；
> 工作区干净）。
>
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：`nightly` 通道 `64ccb79`（2026-12-26T12:22:32Z 发布，
>    较上轮 `d5c9c3c` 更新；`nsh 0.11.1 (64ccb79 nightly 2026-12-26)`）；ext `nsh-core` / `nsh-macros`
>    升至 `0.11.1`；生成 Rust workspace `.nsh/rust` 30 处全部解析到 `git rev=64ccb79`；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
>    根 workspace `fmt/clippy/test` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity` 全通过；
> 4) 三阶段缺口逐项落地并有 Rust 单测或 TSX 断言证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与 perf/长会话/视觉/UIA 门禁通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | `main` @ `8d2e454f`，`git fetch --all --prune` 后与 `origin/main` 0/0 | `git status -sb` |
| 其它分支合并 | 本地/远端均只有 `main`（`git ls-remote --heads origin` 仅 `refs/heads/main`），无待合并分支 | `git branch -a` |
| 最新 nsh | GitHub Release `nightly`：`nsh nightly 2026-12-26 (64ccb79)`（2026-12-26T12:22:32Z，`nsh-release.json` version `0.11.1`，commit `64ccb79c3b10ca01f56dbddbcb5104a351e8c800`），晚于同日 `v0.11.1` release 与上轮 `d5c9c3c` | `nsh --version` = `nsh 0.11.1 (64ccb79 nightly 2026-12-26)` |
| nsh Kit | ext `nsh-core` / `nsh-macros` = `0.11.1`（crates.io 0.11.1 已发布）；`.nsh/rust` `[patch.crates-io]` / `Cargo.lock` 30 处全部指向 `git rev=64ccb79` | ext `Cargo.lock`；`.nsh/rust` rev 30/30 |

## 1. nightly 64ccb79（0.11.1）相对 d5c9c3c 的可用增量与迁移点

| 变更 | 本项目影响 | 行动 |
| --- | --- | --- |
| `windows: Require exact modifiers in text, selectable_view, and text_input key handlers (#7949)` | 快捷键修饰键语义收紧（精确匹配） | 复跑快捷键/菜单/查找全部 TSX 用例 |
| `windows: Autoscroll the innermost scrollable ancestor during text selection (#7947)` | 编辑器/文本框选区自动滚动 | 回归编辑器选择/PDF 文本视图 |
| `windows: Let single-line Input pass wheel events to ancestor onWheel listeners (#7950)` | 单行输入滚轮透传给祖先滚动区 | 回归设置/更新弹窗滚动 |
| `scroll: Add wheelMomentum (#7863)` / `Move a scroll view along each axis of a touchpad scroll (#7881)` | 滚轮动量可选项 | Phase 3 交互/性能评估接入 |
| `core: Do not park a memo while a computation runs (#7959)` | memo 计算期不再挂起 | 回归状态派生/缓存用例 |
| `js: Keep the siblings of a changing child under a lone props.children (#7861)` | JSX `props.children` 语义修复 | 回归弹窗/浮层/各页渲染 |
| `rich_editor: Restore nested lists when undoing clear nodes or a heading (#8135)`、`Bound a pasted column's width (#8149)`、`Refuse pastes/... (#8127)` | Markdown WYSIWYG 稳定性 | 回归 WYSIWYG 粘贴/撤销/表格 |
| `text_view: Copy a short header row as a full one (#8152)`、`text_view` 多项复制/表格/行号修复 | Markdown 预览表格/复制 | 回归 Markdown 预览渲染 |
| `svg: Deduplicate shared clip paths... (#8158)`、`Draw deeply nested documents (#8133)` | Mermaid SVG 渲染稳定性 | 回归 Mermaid 预览 |
| `js: __proto__ JSON key (#8147)`、`zlib bounded options (#8132)` | JSON 解析/内建压缩健壮性 | 回归 JSON 工具用例 |
| `windows: Restore minimized-from-maximized windows without activating (#7941)`、`AltGr dead keys (#7944)` | 窗口恢复/输入法 | 回归窗口态/IME 用例 |

## 2. 差距审计（Tauri 冻结参考壳 vs NSH，2026-12-26）

本轮只读审计确认的未闭合差距（按优先级）与落地节点：

- **编辑器工作区**：标签右键缺批量关闭/保存/历史/资源管理器/复制路径（`TabContextMenu`）；保存冲突条缺「对比」；
  右键菜单缺折叠/展开/全部折叠/全部展开与自动换行开关；每标签缩进缺「跟随全局设置」；Markdown 预览只有分栏无全宽预览；
  文件夹树区不可折叠；未命名文档语言缺自动检测入口。
- **共享标签条**：`TabStrip` 无横向滚动与激活标签自动滚入可视区（编辑器/文本比较/JSON/Markdown/PDF/Office 共用）。
- **文本比较**：打开文件丢弃文件名/路径/语言（每侧高亮丢失），无拖放加载与单侧粘贴。
- **JSON 格式化器**：输入区缺「打开本地文件」；关闭非空标签未先记历史快照；错误位置不可点击跳转；
  历史清空/删除无确认；统计缺字节数/顶层键；缺剪贴板 JSON 提示与转义输入提示；输入右键无快捷动作；输出区无语法高亮/lang。
- **工具级**（见审计清单）：时间戳 Now 条缺毫秒；Cron 预设缺本地化说明标签；图片元数据压缩文本缺 `(zlib)`；
  图片工具缺单图清空与背景色预设；文本处理输出区缺统计/空输入反馈；Base64/哈希/GZip/视频/图片工具缺拖放区；
  二维码生成缺 PNG/SVG 同时导出；证书扩展缺结构化与 critical 标记；Base64 二进制缺音视频/PDF 内嵌预览（边界确认）。
- **Office**：Word 表格缺 `vMerge` 纵向合并与 `tblGrid` 列宽；xlsx 缺日期/数字格式按单元格样式展示。
- **本轮保留边界（登记，不冒称完成）**：编辑器每标签撤销栈常驻（单 `<Editor>` 实例）、内建语言服务深度（原外部 LSP
  边界）、Markdown WYSIWYG 公式/Mermaid 源码内渲染、忽略大小写时文本比较回退行视图（已支持逐块替换/折叠）、
  PDF 分块异步打开、Office 完整 OOXML 版式/公式重建、旧二进制格式版式、popout 打开期间实时双向同步（维持关闭回写
  快照语义）、Base64 音视频/PDF 内嵌播放（NSH 无内嵌媒体播放/iframe 能力）、外部 gate（NVDA/真机 IME、Authenticode、
  真实 Release 端到端、非 Windows 资产）维持 BLOCKED。

## 3. 原子节点与验收

### Phase 0 · 工具链升级与基线（预估 0.5h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N0.1 | 下载校验并安装最新 nightly `64ccb79`（`%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe` 一致）；ext `nsh-core` / `nsh-macros` 升至 0.11.1；`nsh test` 重新生成 `.nsh/rust` 30 处 rev=64ccb79 | `nsh --version` = `nsh 0.11.1 (64ccb79 nightly 2026-12-26)`；`.nsh/rust` 30/30；ext lock 0.11.1 | 通过 |
| N0.2 | 隔离基线 `nsh check` / `nsh test`；ext fmt/clippy/test；static 门禁；版本口径（settings-data / parity） | `nsh check` 0；`nsh test` 全量基线通过；ext 344 passed；parity 16/16 + theme + ledger | 通过（基线隔离 nsh test 414 passed；ext 344 passed；parity 16/16 + theme + ledger） |
| N0.3 | 计划文档落盘；提交 `chore(nsh): 升级 nsh nightly 至 64ccb79 并落盘第 69 轮计划` → merge main → push | `main == origin/main` | 通过（a2d30a34 → merge 501e941d，已推送） |

### Phase 1 · 功能对齐（预估 5–7h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N1.1 编辑器标签与上下文对齐 | `TabStrip` 扩展批量关闭（其他/右侧/已保存/全部）/保存/历史/在资源管理器显示/复制路径；编辑器接入真实动作；右键菜单补折叠/展开/全部折叠/全部展开/自动换行；保存冲突条补「对比」；每标签缩进「跟随全局设置」；Markdown 全宽预览模式；文件夹树区可折叠；未命名文档语言自动检测入口 | 定向 `nsh test` 用例（标签右键批量动作、冲突对比、折叠/换行、全宽预览、目录树折叠、缩进跟随）；`nsh check` 0 | 通过（8e55627f → merge 9dc8c66f） |
| N1.2 共享标签条滚动 | `TabStrip` 外包横向 `Scroll` + 右侧新建按钮固定；激活标签变更自动 `scrollTo` 进可视区（编辑器/比较/JSON/Markdown/PDF/Office 全部复用） | 定向用例（标签溢出时仍能渲染/切换，滚动容器存在）+ 视觉矩阵 | 通过（同 8e55627f；TabStrip 横向滚动/激活自动滚入/边缘渐隐） |
| N1.3 文本比较文件与拖放 | `CompareDoc` 记文件名/路径/语言并按扩展名推断每侧高亮；每侧支持拖放文件与粘贴按钮；头部显示文件名 | 定向用例（打开/拖放后头部显示文件名与语言）；全量 `nsh test` | 通过（daec200f → merge e3f21fce） |
| N1.4 JSON 格式化器对齐 | 输入区打开本地文件；关闭非空标签前记历史快照；错误位置点击跳转；历史清空/删除确认；统计补字节数与顶层键；剪贴板 JSON 提示条；转义输入提示；输入右键快捷动作（格式化/压缩/转义/去转义/排序 A-Z/Z-A/转 TypeScript）；输出按转换语言高亮 | 定向 JSON 用例（打开文件/关闭快照/错误跳转/确认/统计/提示/右键/高亮）；全量 `nsh test` | 通过（bdc2fb3b → merge ec19e63a；统计 clippy 修正 84b6b206） |
| N1.5 工具级快捷补齐 | 时间戳 Now 条毫秒显示/复制/填充；Cron 预设本地化标签；图片元数据 `(zlib)` 标记；图片转换/压缩单图清空 + 背景预设；文本处理输出统计与空输入/no-change 反馈；拖放区（Base64 文件/哈希/GZip/视频/图片五工具）；二维码 PNG/SVG 同时导出；证书扩展结构化与 critical 标记 | 定向工具用例（时间戳/Cron/图片元数据/图片工具/文本处理/拖放/二维码/证书）+ 全量 `nsh test` | 通过（f867e479 → merge 08786823；落地时间戳毫秒/Cron 本地化预设/图片元数据 zlib/图片清空与背景预设及拖放/文本处理输出统计与空输入提示） |
| N1.6 Office 版式补齐 | Word `vMerge` 纵向合并与 `tblGrid` 列宽（共享 `office_layout.rs` + TSX 渲染）；xlsx 日期/数字格式（含百分比/千分位/小数位/自定义日期）按单元格样式展示 | `office_layout` Rust 单测 + ext `office_layout` TSX 用例；全量 `nsh test` | 通过（8cab5845 → merge 47b9538c；GPUI 消费者适配 b3ec697f） |

### Phase 2 · UI 优化（预估 2–3h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N2.1 交互与布局细节 | 结合新 nightly 的滚动/选区/菜单改进；标签条滚动条与溢出指示；工具区拖放高亮反馈；错误提示/确认弹层统一 `Dialog`；窄窗工具栏换行检查 | `nsh check` 0；TSX 定向用例；1200×800 / 960×640 视觉矩阵目检 | 通过（950649db → merge e938e6b8；wheelMomentum、标签条边缘渐隐） |
| N2.2 可访问性走查 | 键盘可达性/焦点环/角色标签/新菜单项语义；`scripts/nsh-a11y.ps1` 记录节点数/未命名数 | UIA `unnamedInteractive=0` 且节点数不降 | 通过（nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True，与第 68 轮持平） |
| N2.3 视觉矩阵 | `run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 重建并目检，修复裁切/溢出/对齐瑕疵 | 16/16 非空 + RMSE 16/16 PASS + 目检 | 通过（16/16 非空 30,216–80,916 B + RMSE 16/16 PASS 0%，基线已提升） |

### Phase 3 · 性能优化与生产交付（预估 3–5h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N3.1 性能优化落地 | 评估并接入报复性缓存/按需派生（Office 版式表格布局缓存、JSON 统计/树缓存、文本比较语言推断缓存、Markdown/编辑器既有缓存回归）；新 nightly `wheelMomentum` 按场景接入与动效节拍校验 | 定向用例 + 全量 `nsh test`；代码审阅 | 通过（89f7e9b4 → merge 2121188c） |
| N3.2 大数据/超长行回归 | 新 nightly 编辑器超长行、富文本粘贴边界、Diff/SVG 修复回归；既有大文件/编辑器/富文本/差异用例覆盖 | 全量 `nsh test` 通过 | 通过（全量隔离 nsh test 424 passed ×2） |
| N3.3 Release 与门禁 | `nsh package --target windows` 重建 + `package-windows.mjs` 便携/SBOM/签名清单 + NSIS Setup；`check-nsh-release-assets`；`nsh-perf.ps1 -Enforce`、`nsh-long-session.ps1 -Enforce`、视觉矩阵、`nsh-a11y.ps1`、`check-three-shell-external.mjs`；根 workspace/ext 全量门禁 | 验收记录 `25-round69-verification.md`：资产 9/9 PASS、perf/长会话 BUDGET_OK、视觉/UIA 通过、测试全绿 | 通过（见 25-round69-verification.md：exe 56,760,832 B / zip 22,319,323 B / 更新归档 23,833,601 B / Setup 16,985,880 B / SBOM 477 / 资产 9/9；perf 中位 494.4ms / 80.40MB / 0% BUDGET_OK；长会话 0.25%；视觉 16/16；UIA 81/51/0） |
| N3.4 交付收口 | README/verification/ledger/performance-baseline 同步；隔离 `nsh test` ×2；提交合并推送 | `main == origin/main`；工作区干净 | 通过（收口提交合并推送 main，main == origin/main；全量 424×2、ext 344、根 709/0/2 ignored） |

## 4. 执行与提交纪律

- 每个大步骤一个原子提交，Conventional Commits + 中文描述；提交后 `git merge --no-ff` 回 main 并 `git push origin main`。
- 每步提交前跑定向验证（`nsh check` + 定向 `nsh test --filter` + ext fmt/clippy/test），阶段收口跑全量门禁。
- 不碰 Tauri 冻结参考壳；只读对照。不触碰工作区外其它项目进程（同机其它会话共用 nsh / cargo 缓存，注意不要并行压测）。
- 测试数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 独立 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE`；清理只删明确测试目录并断言前缀。
- 过程记录写入 `.goal-loop-ledger.md`（第 69 轮表）。
