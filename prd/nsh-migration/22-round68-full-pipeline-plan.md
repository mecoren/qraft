# 22 · desktop-nsh 第 68 轮：nsh nightly（d5c9c3c）+ 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-26）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含 nightly），以冻结的
> `apps/desktop-tauri` 为功能唯一基准，完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；
> 每个独立大步骤提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `7d1fa07a`（本地领先 `origin/main` 6 笔 mobile-cmp 提交，其它分支均已合入；
> 工作区仅既有 `apps/mobile-cmp/.../MarkdownEngine.kt` 未提交改动，本轮不触碰、不纳入提交）。
>
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：`nightly` 通道 `d5c9c3c`（2026-12-25T16:31:38Z 发布，
>    较上轮 `b57d470` 领先 158 提交；`nsh 0.11.0 (d5c9c3c nightly 2026-12-24)`）；生成 Rust workspace
>    的 `nsh-core` / `nsh-base` 等 30 处全部解析到 `git rev=d5c9c3c`；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity` 全通过；
> 4) 三阶段缺口逐项落地并有 Rust 单测或 TSX 断言证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与性能/长会话/视觉/a11y 门禁通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | 切到 `main` @ `7d1fa07a`，`git merge --ff-only origin/main` 已是最新；本地领先远端 6 笔 mobile-cmp 提交 | `git status -sb` |
| 其它分支合并 | `feat/mobile-cmp-v1.10-{files,perf,ui,async}` 均已含于 `main`（`main...branch` = n/0），无待合并提交 | `git rev-list --left-right --count` |
| 最新 nsh | GitHub Release `nightly`：`nsh nightly 2026-12-25 (d5c9c3c)`（2026-12-25T16:31:38Z，`d5c9c3c45999f83fd8c6673f4c96cc2fc0f86d63`），较上轮 `b57d470` 领先 158 提交；本地自动更新已写入 `%LOCALAPPDATA%\nsh\{bin,runtime}`，已同步 `~/.cargo/bin/nsh.exe` | `nsh --version` = `nsh 0.11.0 (d5c9c3c nightly 2026-12-24)` |
| nsh Kit | `.nsh/rust/Cargo.toml` `[patch.crates-io]` / `Cargo.lock` 30 处全部指向 `git rev=d5c9c3c`（`nsh test` 重新生成） | `.nsh/rust` rev 计数 30/30 |

## 1. nightly d5c9c3c 相对 b57d470 的可用增量与迁移点（158 提交）

| 变更 | 本项目影响 | 行动 |
| --- | --- | --- |
| `editor: Let a function give the text of the line numbers` / `editor: Apply search match limit within the selection scope` | Gutter 行号文本可定制、选区限定查找 | 核对编辑器接入，必要时用于 Markdown/对比行号 |
| `editor: Keep a very long line from freezing the window` | 超长单行不再冻结窗口 | Phase 3 性能验证（大文件/JSON 压缩行） |
| `editor: End a composition where it was typed when pressing elsewhere` / `windows: Open the IME's candidates where an editor's caret moved to` | 编辑器 IME 候选跟随光标 | 复跑 IME/无头回归 |
| `diff_view: Keep separated patch blocks when ignoring whitespace` | 忽略空白时补丁块不粘连 | 文本比较回归验证 |
| `rich_editor` 多项（装饰样式、长文档滚动收敛、表格合并粘贴、保持外部文档、滚动到未布局文本） | Markdown 所见即所得稳定性 | 回归 WYSIWYG 用例 |
| `markdown: Read a list after an item that leaves a block open` | Markdown 列表解析修复 | 预览/导出回归 |
| `data_table: Fit sparse columns...` / `Batch reads when copying whole rows and columns` / `Show the right cells when only columns change` | 表格稀疏列/复制性能/列更新 | Phase 3 评估 JSON 表格/Office 网格 |
| `windows: Report the element a UI Automation client focused last` / `Implement ScrollIntoView for UIA text ranges` | UIA 焦点与文本范围滚动 | Phase 2/3 复跑 `nsh-a11y.ps1` |
| `core: Restyle part classes when window size crosses a breakpoint` / `Markdown`/`core` 布局修复 | 响应式部分类/布局计算 | Phase 2 窄窗走查 |
| `js: Keep an interrupt out of error boundaries` / `storage: Settle changes once they are on disk` | 错误边界与存储落盘语义 | 回归 ErrorBoundary/持久化用例 |
| `list`/`toast`/`popup`/`menu`/`tabs`/`toolbar`/`input` 修复 | 列表、Toast、Popup、菜单、输入细节 | Phase 2 视觉/交互复检 |

## 2. 差距审计（Tauri 冻结参考壳 vs NSH，2026-12-26）

沿用第 67 轮三份只读审计的已登记边界，并结合本轮新 nightly 能力重新筛选可在本轮闭合项：

- **编辑器**：右键菜单缺失（新 nightly 已提供 `Editor.onContextMenu` + `desktop Menu.popup`）；查找条未接
  `onFindWithSelection`（有选区查找）；每标签撤销栈常驻、语言服务深度、Minimap 维持上游/设计边界。
- **Markdown / 编辑器预览**：文本编辑器 Markdown 分栏预览只直出 TextView，未复用 Markdown 工作区的
  Mermaid 预处理、图片资产解析与主题配色；Markdown WYSIWYG 公式/Mermaid 仍走源码/分屏/预览（边界）。
- **文本比较**：忽略空白/大小写/换行、交换、拆分/统一、折叠、hunk 动作、补丁复制/导出均已具备；
  `ignoreCase` 回退行视图缺「用左/右侧替换」「折叠未变」「逐块操作」对等能力与回归断言；DiffView 的
  inline 高亮/同步滚动为原生内置，补用例固化。
- **弹窗**：popout 已有偏好经 `Storage` 跨窗广播，但关闭时未冲刷待落盘文档、主窗未在关闭后重新水合
  工作区状态（对应 Tauri `flushPopoutToolState` / `rehydrateToolStateFromPopout`）。
- **全局搜索**：已有工具三段（config/input/output）与设置/页面索引，但通用工具配置项（字段级）不可搜，
  特化视图/工作区缺工具专用区块锚点；部分工具命中后无对应锚点可跳。
- **Office**：Word 版式已有标题/对齐/缩进/间距/表格 `gridSpan`/底纹/图片、xlsx 列宽与合并；缺 Word
  表格列宽与纵向合并（`vMerge`）显示、xlsx 日期/数字格式按单元格格式展示；Office 仅版式展示边界保持。
- **本轮保留边界（登记，不冒称完成）**：编辑器每标签撤销栈常驻（单 `<Editor>` 实例）、内建语言服务深度
  （原外部 LSP 边界）、Markdown WYSIWYG 公式/Mermaid 源码内渲染、忽略大小写时文本比较不切 DiffView
  （回退行视图增强）、PDF 分块异步打开、Office 不做完整 OOXML 版式/公式重建、popout 打开期间实时双向同步
  （维持关闭回写快照语义）；外部 gate（NVDA/真机 IME、Authenticode、真实 Release 端到端、非 Windows 资产）
  维持 BLOCKED。

## 3. 原子节点与验收

### Phase 0 · 工具链升级与基线（预估 0.5h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N0.1 | 同步最新 nsh nightly `d5c9c3c` CLI + runtime（`%LOCALAPPDATA%\nsh` 与 `~/.cargo/bin/nsh.exe` 一致）；重新生成 `.nsh/rust` workspace 30 处 rev | `nsh --version` = nightly d5c9c3c；`.nsh/rust` rev 30/30 | 通过 |
| N0.2 | 隔离基线 `nsh test`；ext fmt/clippy/test；static 门禁 | `nsh check` 0；`nsh test` 基线 **407 passed / 0 failed**；ext 344 passed；parity 16/16 + theme + ledger 通过 | 通过 |
| N0.3 | 计划文档落盘；README/parity 口径更新；提交 `chore(nsh): 升级 nsh nightly 至 d5c9c3c 并落盘第 68 轮计划` → merge main → push | `main == origin/main`（含本地既有 mobile-cmp 提交） | 通过（`6cc5a207` → merge `92cc2f7e`） |

### Phase 1 · 功能对齐（预估 4–6h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N1.1 编辑器右键菜单与选区查找 | 文本编辑器/Markdown 源码编辑器的编辑器容器接入原生 `Menu.popup`：撤销/重做/剪切/复制/粘贴/全选/查找替换/使用选区查找/转到定义/显示补全/循环命名风格/切换大小写；`onFindWithSelection` 将选区词带入查找条并打开 | TSX `editor context menu exposes edit and navigation actions`、`editor find with selection seeds the find bar`、`markdown source editor context menu opens find`；`nsh check` 0 | 通过（`9da43d57` → merge `a12bbf52`） |
| N1.2 Markdown 预览完整管线 | 抽出共享 `markdown-preview.ts`（Mermaid 预处理/缓存）；文本编辑器 Markdown 分栏预览接入 front matter 剥离、Mermaid SVG、mdasset 图片资产解析与主题样式；Markdown 工作区复用同一实现无回归 | TSX `editor markdown preview renders mermaid and strips front matter`；`markdown workspace switches modes` 通过；全量 `nsh test` 414 passed | 通过（`b025c9a3` → merge `b13d5638`） |
| N1.3 文本比较回退增强 | `ignoreCase` 回退视图补连续变更块分组、逐块「用左侧/用右侧」替换、折叠未变（工具栏折叠开关对 DiffView/回退统一）；DiffView 既有布局/折叠/hunk 动作回归保持 | TSX `text compare ignore-case fallback supports block actions and folding`、`text compare uses DiffView with layout and hunk controls` 通过 | 通过（`7c1d6626` → merge `6d6f31f3`） |
| N1.4 Popout 关闭回写 | popout `closeOnPress:false` 关闭前冲刷待落盘工作区（比较/JSON/Markdown/编辑器）；主窗通过 `win.on("close")` 在弹窗关闭后重新水合对应工作区（快照式、最后写入者胜出；NSH 多窗共享 JS 运行时，无需额外 Storage 广播）；弹窗打开移出 effect 写信号告警 | TSX `popout window opens, flushes workspace on close and rehydrates`；全量 414 passed | 通过（`5425b598` → merge `70ad3c33`） |
| N1.5 搜索锚点补齐 | 收缩 `search.ts` 为 9 个工具/工作区的显式区块锚点表（Base64/哈希/文本比较/JSON/正则/Markdown/编辑器/PDF/Office），移除无落点命中；各视图/工作区包裹 `SearchAnchor` 实际落点（设置字段级锚点保持既有） | TSX `global search jumps to workspace and tool section anchors`、既有 `global search indexes tool sections and setting fields with anchor jumps` 通过；全量 414 passed | 通过（`01a7dec3` → merge `bbdbd5c4`） |

### Phase 2 · UI 优化（预估 2–3h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N2.1 新 nightly 视觉/交互接入 | 原生右键菜单与 SearchAnchor 高亮；编辑器 Markdown 预览头新增「复制 HTML」操作（与预览同源）；`popout` 按钮补 testID；复检工具栏/预览标题栏/DiffView 操作密度 | `nsh check` 0；TSX `editor markdown preview` 覆盖复制按钮；截图目检 | 通过（`5e019a17` → merge `a3fcd199`） |
| N2.2 可访问性走查 | 键盘可达性/焦点环/角色标签/菜单语义；运行 `scripts/nsh-a11y.ps1` 记录 nodes/interactive/unnamed | UIA `unnamedInteractive=0` 且节点数不降 | 通过（nodes=81 / interactive=51 / unnamed=0 / passed=True，与第 67 轮持平） |
| N2.3 视觉矩阵 | `run-visual-matrix.ps1 -Shell nsh` 重建基线并目检，修复裁切/溢出/对齐瑕疵 | 16/16 非空（30,216–80,916 B）+ RMSE 16/16 PASS（0%）；目检 welcome/editor/markdown/settings/pdf/office/palette 正常 | 通过（`dist/visual/current`，基线已提升） |

### Phase 3 · 性能优化与生产交付（预估 3–5h）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N3.1 渲染/计算缓存 | Mermaid 缓存版本号驱动编辑器分栏与 Markdown 预览源缓存；文本比较回退可见行按 rows/ignoreCase/fold 缓存；全局功能搜索按 query+语言缓存 | 定向用例与全量 `nsh test` 414 passed；代码审阅 | 通过（`6156a0ff` → merge `5fafc508`） |
| N3.2 大数据/超长行回归 | 验证新 nightly Editor 超长行优化、DiffView 忽略空白补丁块、RichEditor 长文档滚动；既有大文件/编辑器/富文本/差异用例覆盖 | 全量 `nsh test` 414 passed（含大文件流式、编辑器历史对比、Markdown WYSIWYG） | 通过 |
| N3.3 Release 与门禁 | `nsh package --target windows` 重建 + `package-windows.mjs` 便携/SBOM/签名清单 + NSIS Setup；`check-nsh-release-assets`；`nsh-perf.ps1 -Enforce`、`nsh-long-session.ps1 -Enforce`、视觉矩阵、`nsh-a11y.ps1`、`check-three-shell-external.mjs`；根 workspace/ ext 全量门禁 | 见验收记录 `23-round68-verification.md`：exe 56,576,000 B / zip 22,168,489 B / 更新归档 23,676,610 B / Setup 16,830,544 B / SBOM 479 / 资产 9/9 PASS；perf 中位 436.7ms / 79.63MB / 0% BUDGET_OK；长会话 -0.08%；视觉 16/16；UIA 81/51/0 | 通过 |
| N3.4 交付收口 | README/verification/ledger/performance-baseline 同步；隔离 `nsh test` ×2；提交合并推送 | `main == origin/main`；工作区除既有 mobile-cmp 文件外干净 | 待办 |

## 4. 执行与提交纪律

- 每个大步骤一个原子提交，Conventional Commits + 中文描述；提交后 `git merge --no-ff` 回 main 并 `git push origin main`。
- 每步提交前跑定向验证（`nsh check` + 定向 `nsh test --filter` + ext fmt/clippy/test），阶段收口跑全量门禁。
- 不碰 Tauri 冻结参考壳；只读对照。不触碰既有 `apps/mobile-cmp/composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/engines/MarkdownEngine.kt` 未提交改动（提交一律显式路径，不用 `git add -A`）。
- 测试数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 独立 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE/MD_ASSETS`；清理只删明确测试目录并断言前缀。
- 过程记录写入 `.goal-loop-ledger.md`（第 68 轮表）。
