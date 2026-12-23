# 18 · desktop-nsh 第 66 轮：nsh nightly（a6ab419）+ 功能对齐 → UI 优化 → 性能优化 全流程计划（2026-12-24）

> 用户目标：在 `apps/desktop-nsh` 使用互联网最新 `nsh` / nsh Kit（含测试期 nightly），以冻结的
> `apps/desktop-tauri` 为功能唯一基准完成「功能对齐 → UI 优化 → 性能优化」三阶段交付；每个独立
> 大步骤提交、合并进 `main` 并推送，保持主分支始终可运行。
> 基线：`main` @ `d2e2b796`（`origin/main` 同步 0/0，工作区干净；远端 `feat/mobile-cmp-v1.7`、
> `feat/rune-round52-parity-exceed`、`feat/rune-round59-fullscore` 均已合入 main，0 ahead；
> 本地 `nsh/r65-*` 分支均已合入，0 ahead）。
>
> Oracle（完成条件）：
> 1) 依赖锁定互联网最新 nsh / nsh-kit：`nightly` 通道 `a6ab419a`（2026-12-23T17:20Z 发布，较
>    `v0.11.0` tag `02c8f4f` 领先 122 提交；`nsh 0.11.0 (a6ab419 nightly 2026-12-23)`）；ext/生成
>    Rust workspace 的 `nsh-core` / `nsh-base` 等解析到 `git rev=a6ab419`（nsh Kit = `nsh/base` 组件层）；
> 2) `nsh check` 0 类型错误；隔离 `nsh test` 全绿 ×2；ext `cargo fmt/clippy/test --locked` 全绿；
> 3) static 门禁 `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity` 全通过；
> 4) 三阶段缺口逐项落地并有 Rust 单测或 TSX 断言证据；
> 5) release 包重建（`nsh package` + `package-windows.mjs` + 资产校验）与性能/长会话/视觉/a11y 门禁通过；
> 6) 每阶段原子提交合并 main 并推送，最终 `main == origin/main`。

## 0. 版本选择与分支同步

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 主分支同步 | `git fetch --all --prune && git pull --ff-only origin main` → `d2e2b796` | `git status -sb` clean |
| 其它分支合并 | `feat/mobile-cmp-v1.7` 0 ahead / 214 behind；`feat/rune-round52-parity-exceed` 0 ahead / 194 behind；`feat/rune-round59-fullscore` 0 ahead / 43 behind → 均已合入，无需合并 | `git rev-list --count origin/main..origin/<branch>` 为 0 |
| 最新 nsh | GitHub Release `nightly`（2026-12-23T17:20Z，`a6ab419a1ab930732eb35a4751ffbaf6cbba8228`）晚于最新稳定 `v0.11.0`（2026-12-23T11:51Z，`02c8f4f`）122 提交；crates.io 最新为 `0.11.0`（nightly 未发版）；GitHub 直连下载超时，经 `gh-proxy.com` 校验 sha256 安装 | GitHub API / `nsh --version` = `nsh 0.11.0 (a6ab419 nightly 2026-12-23)` |
| nsh Kit | 随 nsh 分发的 `nsh/base` 组件层；`.nsh/rust/Cargo.toml` `[patch.crates-io]` 把 `nsh-base`/`nsh-core`/`nsh-testing`/`nsh-updater` 等全部指向 `git rev=a6ab419` | `.nsh/rust/Cargo.lock` `source = "git+...rev=a6ab419"` |
| CLI 安装 | `nightly` Windows zip（142,832,650 B，sha256 `7df3f8c0…d001`）解压覆盖 `%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe`；本机 GitHub HTTPS 不通，已配置 `git config --global url."ssh://git@ssh.github.com:443/".insteadOf "https://github.com/"` 供 cargo 拉取 nsh git 依赖 | `nsh --version`；`git ls-remote https://github.com/longbridge/nsh HEAD` 经 SSH 成功 |

## 1. nightly 相对 0.11.0 的可用增量与迁移点

| 变更（a6ab419 区间） | 本项目影响 | 行动 |
| --- | --- | --- |
| `windows: Register local font files directly without copying into memory` | 字体内存占用下降（RSS 直接受益） | Phase 3 实测 |
| `windows: Implement UIA Grid and Table patterns` / `Expose accessibilityActiveDescendant in UIA` | UIA 树更完整，a11y 走查收益 | Phase 2 复跑 `nsh-a11y.ps1` |
| `text: Show the full text of truncated text on hover` | 截断文本自动悬浮全文 | Phase 2 核对 |
| `view: Replace the selection menu with contextMenu` | 自定义右键菜单 API 变化；现有 `ContextMenu` 用法 `nsh check` 通过 | 保持现用写法 |
| `select/Menu: header slot`；`rich_editor: table controls height`；`editor: zero-length find`；`windows: IME composition maxLength`；`testing: last dialog on top` | 引擎侧修复/新能力 | UI 阶段按需采用（如模板/菜单 header） |
| `cli: Copy symlinked asset files when packaging Windows`；`package: WebKitGTK only when needed` | 打包行为修正 | Phase 3 打包复验 |
| CI 安装方式 | 稳定版 `cargo install nsh-cli --version 0.11.0` 不再满足「最新」 | 三处 workflow 改为下载校验 nightly zip 并写入 `GITHUB_PATH` |

## 2. 差距审计（Tauri 冻结参考壳 vs NSH，2026-12-24）

### 2.1 Phase 1 可落地能力缺口（按优先级）

| 缺口 | Tauri 基准 | NSH 现状 | 本轮动作 |
| --- | --- | --- | --- |
| JSON 查询双引擎 | `tools/json-query.ts`：`jsonpath-plus` + `jmespath`，查询视图带引擎切换、过滤/函数 | `json-formatter.tsx` `evaluatePath` 仅手写 key/index/wildcard/descend，无过滤/切片/函数/引擎切换 | N1.1 后端 `json.query`（`jsonpath-rust` + `jmespath` crate）+ 引擎分段切换 + 错误展示 |
| 正则快速参考 + 用例编辑 | `regex-lab/quick-reference`（9 类、可搜索、点击插入）+ 可编辑用例（描述/文本/期望/清空确认） | 有模板库/用例运行，但无用速查；用例行只读（仅增删） | N1.2 移植 `quick-reference.ts` + 搜索面板 + 点击追加；用例可编辑/清空确认 |
| 媒体对比 | 色盲模拟原图 + 3 缺陷 2×2 网格 + 逐图下载；PNG 压缩原图/结果并排 + 节省 % | 单张结果预览 + 字节统计；无对比网格/节省 % | N1.3 extra 返回 `original`/`variants`/`originalDataUri`；2×2 网格 + 逐图保存；PNG 并排 + 节省 % + 批量节省 |
| 哈希文件流式进度/取消 | `tool_execute_stream` 64KB 增量 + `tool_progress` + 取消 | `run_backend` 一次性 `execute`；无进度/取消 | N1.4 `hash.start/poll/cancel`（复用 folder worker 模式）+ 进度条/取消按钮 |
| Base64 二进制预览 | 按 MIME 渲染 image/audio/video/PDF；binary 解码给 `extra.base64+mime` | `dataUri()` 未从 `extra.base64` 组装，图片预览失效；字节统计按空 output 计 0 | N1.5 由 `extra.base64+mime` 组装 data URI；字节统计取 `extra.bytes` |
| PDF 标注渲染 | 页内渲染标注 chip（可选/编辑） | `pdf.tsx` 页循环只画 `Image`，标注不可见 | N1.5 页面容器 `relative` + 按归一化坐标绝对定位标注（按类型配色） |
| Markdown 大纲列表折叠 | `outlineListOpen` 列表折叠切换（Tauri/GPUI 持久化） | 字段已持久化但 UI 未接线 | N1.5 大纲头折叠按钮 + 折叠态提示 |
| 工作区/壳层其余缺口 | 见 §2.2 | 见 §2.2 | N1.5–N1.6 |

### 2.2 其余已登记边界（Phase 1 按可行性择优 / 记录边界）

- Markdown 粘贴图片落盘/打印/HTML 导出保真（Tauri `md_assets` 纯 Tauri 命令；NSH 无系统打印通道）。
- PDF 加密读取、页级缩略图；Base64 音视频/PDF 内嵌播放（NSH 以 MIME 卡片 + 另存）。
- Office Word 编号类型/超链接/分页/页眉页脚；旧二进制格式版式还原。
- 编辑器标签对比双向编辑/与磁盘对比/批量关闭；正则速查外的 LSP 外部进程。
- 媒体原图下载细节、颜色取色器、全局搜索专用视图区块锚点（审计确认 Tauri 147 锚点 / NSH 0 专用视图锚点；机械量大，留作后续轮次）。
- 外部 gate（NVDA/真机 IME、Authenticode、真实 Release 端到端、非 Windows 资产）维持 BLOCKED。

## 3. 原子节点与验收

### Phase 0 · 工具链升级与基线（已完成）

| 节点 | 交付 | 验收 | 状态 |
| --- | --- | --- | --- |
| N0.1 | 安装 nsh nightly `a6ab419`（CLI + runtime）并验证 `nsh check`；ext/生成 workspace 对齐 git rev；`files.rs`/`ContextMenu` 等 0.11 API 无需再迁移 | `nsh --version` = nightly；`nsh check` 0 类型错误；ext fmt/clippy/test **283**；parity **16/16**；theme/ledger 通过 | 通过 |
| N0.2 | CI/Release/视觉矩阵 workflow 改为安装 nightly（下载 + sha256 校验 + `GITHUB_PATH`）；README/脚本版本口径更新；落盘本轮计划 | `check-nsh-parity` 通过；计划文档落盘 | 进行中 |
| N0.3 | 隔离 `nsh test` 基线（340/341，唯一失败用例隔离复跑通过，登记为全量负载时序窗口）；提交 `chore(nsh): 升级 nsh nightly 工具链并同步 CI` → merge main → push | `main == origin/main` | 进行中 |

### Phase 1 · 功能对齐

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N1.1 JSON 查询双引擎 | ext 新增 `logic/json_query.rs` + `json.query` 路由（JSONPath/JMESPath 引擎）+ Rust 单测；`json-formatter.tsx` 引擎分段控件、错误文案、结果/复制；i18n 复用生成表 | ext tests 全绿（新增 ≥4 用例）；`nsh check` 0；TSX 断言 `json-engine-*`、过滤/函数查询结果 | 45 min |
| N1.2 正则速查与可编辑用例 | `regex-quick-ref.ts` 数据 + 搜索面板（分类折叠/点击追加/空态）+ 用例编辑（描述/文本/期望 flag/删除/清空确认） | TSX 断言速查搜索/插入、用例编辑后运行通过/失败结果 | 50 min |
| N1.3 媒体对比 | `logic::extra` 返回值扩展（色盲 original+3 变体；PNG 原始 data URI）；UI 2×2 网格 + 逐图保存 + PNG 并排/节省 % | ext tests 全绿（新增图片 extra 断言）；TSX 断言网格 4 格/保存按钮/节省文案 | 45 min |
| N1.4 哈希流式进度/取消 | ext `hash.start/poll/cancel`（复用 folder task worker + `execute_stream`）；`HashView` 进度条/百分比/取消按钮 | Rust 单测（分块进度/取消）；TSX 断言进度/取消流程；`nsh check` 0 | 45 min |
| N1.5 修复类/工作区小缺口 | Base64 二进制预览修复（extra.base64+mime / extra.bytes）；PDF 页内标注按归一化坐标渲染；Markdown 大纲列表折叠接线 | 定向 TSX/Rust 断言 + `nsh check` 0 | 30 min |
| N1.6 阶段收口 | 更新能力台账/README/对齐报告；全量门禁；提交 `feat(nsh): …` → merge main → push | `nsh test` 全绿；parity/theme/ledger 通过；`main == origin/main` | 20 min |

**Phase 1 验收（2026-12-24）**：N1.1–N1.5 全部落地。`nsh check` 0 类型错误；ext `cargo fmt -- --check` / `clippy --all-targets -- -D warnings` / `cargo test --locked` **291 passed**（+8）；隔离 `nsh test` 全量 **352 passed / 0 failed**（Rust 291 + TSX 61）；static 门禁 parity **16/16** + theme + ledger 通过。

### Phase 2 · UI 优化

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N2.1 壳层/页面 | 参考 Tauri 布局与同领域精品密度：侧栏/标题栏/欢迎/设置/关于/历史/扩展页间距、截断、空态、焦点环、窄窗换行；保持 Linear 设计语言与 token | `nsh check` 0；视觉矩阵非空；截图本地复核 | 45 min |
| N2.2 工具/工作区细节 | 统一 26px 面板头/底状态栏、ConfigRow 紧凑度、工具栏 wrap、长文省略、滚动链、空态双向居中；新增正则/媒体/哈希面板样式对齐 | 回归用例绿；截图复核 | 45 min |
| N2.3 a11y/主题/动效 | 角色/标签/焦点环/键盘路径；`motionMs`、减少动效联动；UIA 走查；主题对比度门禁 | `nsh-a11y.ps1` 0 未命名；`check-nsh-theme` 通过；新断言通过 | 30 min |
| N2.4 收口提交 | 视觉矩阵 + 全量门禁；提交 `style(nsh): …` → merge main → push | `main == origin/main` | 20 min |

**Phase 2 验收（2026-12-24）**：主滚动区 `smoothWheel`、`motionMs` 过渡、nightly `header` 槽（侧栏/标签右键菜单 + 设置字体下拉）、工具头截断、哈希窄窗换行、色盲空态居中、PDF 标注类型配色全部落地；`nsh check` 0 类型错误；隔离 `nsh test` 全量 **352 passed / 0 failed**（1m03s）。

### Phase 3 · 性能优化与生产交付

| 节点 | 交付 | 验收 | 预计 |
| --- | --- | --- | --- |
| N3.1 运行时性能 | 消除 `editor-large.tsx` effect 内写 signal 警告（14 处）；重派生状态改 `computed`/缓存（JSON 树/搜索/Base64 预览/正则过滤等）；大列表/大文本避免重复克隆 | 警告数 0；`nsh test` 全绿；代码审阅证据 | 45 min |
| N3.2 交互/动效 | 统一 `motionMs` 过渡、hover/press 反馈、`smoothWheel`、懒渲染 PDF 页/图片解码，避免过度动画 | 断言与视觉复核 | 30 min |
| N3.3 Release 与门禁 | `nsh package --target windows` 重建 + `package-windows.mjs` 签名/SBOM + `check-nsh-release-assets`；`nsh-perf.ps1 -Rounds 3 -Enforce`、`nsh-long-session.ps1 -Enforce`、视觉矩阵、UIA 走查 | 启动 ≤550ms / RSS ≤100MB / CPU ≤1% `BUDGET_OK`；资产校验 PASS；长会话 PASS；UIA 0 未命名 | 60 min（含 LTO） |
| N3.4 交付收口 | README/verification 记录/四壳 scorecard 同步；全量门禁复跑；提交 `perf(nsh): …` → merge main → push | `main == origin/main`；Oracle 各项有实际输出证据 | 30 min |

**Phase 3 验收（2026-12-24）**：性能缓存与告警清零落地；release 重建（runner 16m39s）与打包/签名/资产校验 9/9 PASS；
`nsh-perf` 5 轮启动中位 **408.2ms** / RSS **80.22MB** / 空闲 CPU **0%** `BUDGET_OK`；长会话 3 轮稳态 **-0.02%**；
视觉矩阵 16/16 非空 + RMSE 0%；UIA 81 节点/51 交互/0 未命名；`nsh check` 0；隔离 `nsh test` **352 passed / 0 failed**；
`check-three-shell-external` 状态一致（13 BLOCKED）。

## 4. 执行与提交纪律

- 每个大步骤一个原子提交，Conventional Commits + 中文描述；提交后 `git merge --no-ff` 回 main 并 `git push origin main`。
- 每步提交前跑定向验证（`nsh check` + 定向 `nsh test --filter` + ext fmt/clippy/test），阶段收口跑全量门禁。
- 不碰 Tauri 冻结参考壳；只读对照。
- 测试数据隔离：`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 独立 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE`；清理只删明确测试目录。
- 过程记录写入 `.goal-loop-ledger.md`（第 66 轮表）。
