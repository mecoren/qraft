# Qraft · desktop-nsh

Qraft 的第四原生桌面壳：基于 **Native Shell (nsh) nightly `64ccb79`**（`nsh 0.11.1 (64ccb79 nightly 2026-12-26)`）
与 **nsh Kit**（TSX 界面 + `nsh/base` 组件层，`nsh-core` / `nsh-base` / `nsh-testing` / `nsh-updater` 同源 git rev）
的 Windows 桌面实现，无 WebView；界面与交互全部写在 TSX（`App.tsx` + `src/`），工具引擎、文件、
文档工作区与平台能力收在应用自带的 Rust nshm `ext/qraft-native`（`nsh-core 0.11.1` + `qraft-core` +
`qraft-runtime`）。布局对齐 Qraft Tauri / GPUI，组件工艺以现有 Linear 设计语言为准。

## 第 70 轮（nsh nightly 64ccb79 / 0.11.1 · 功能对齐 → UI 优化 → 性能优化）

- **工具链**：复核互联网最新 `nightly` 频道 `64ccb79`（2026-12-26T12:22:32Z 发布，`nsh 0.11.1 (64ccb79
  nightly 2026-12-26)`；上游 `main` 领先的 82 个提交尚未发布 nightly 包）；crates.io `nsh-core` / `nsh-base`
  最新 `0.11.1`，ext 与 `.nsh/rust` 30 处 git rev 一致；隔离 `nsh test` 全量 **425 passed / 0 failed ×2**
  （Rust 344 + TSX 81），ext `cargo test --locked` **345 passed**，根 workspace **719 passed / 0 failed /
  2 ignored**，`nsh check` 0 类型错误，static parity/theme/ledger 通过。计划与验收见
  `prd/nsh-migration/26-round70-full-pipeline-plan.md`、`prd/nsh-migration/27-round70-verification.md`。
- **功能对齐**：二维码生成预览标题栏新增 PNG / SVG 双导出（不改当前预览格式），修复粘贴/拖放图片自动切到
  读取模式（含当前工具窗口拖放路由）；证书解析新增结构化扩展区与 `critical` 徽标、状态条补自签名标记；
  哈希 / GZip / Base64 / 视频转 GIF 新增拖放区（空态居中、悬停高亮、点击选择），窗口拖放路由纳入这些工具
  （GZip 按 `.gz` 自动推断解压、Base64 按扩展名切 image/audio/video/pdf/binary 并编码、哈希切文件模式流式
  计算、二维码图片拖放切读取）。
- **UI 优化**：新增导出按钮提示气泡与 `shrink-0`；DropZone 与证书扩展区延续 Linear 令牌/双语 `pick`；全部
  纵向 `Scroll` 统一 nightly `wheelMomentum`（14 个工具/设置视图 + 侧栏/欢迎/弹层由 `smoothWheel` 迁移）；
  release 重建后视觉矩阵与 UIA 走查见验收记录。
- **性能**：`utf8Bytes` / `charCount` 从单槽缓存改为 8 槽有界 Map（Base64/文本处理同帧读输入与输出不再
  互相驱逐）；复核既有 `wordTableGrid` / JSON 转义 / 文本输出统计缓存未回归；release 重建与 perf/长会话
  读数见验收记录与 `docs/performance-baseline.md`。

## 第 69 轮（nsh nightly 64ccb79 / 0.11.1 · 功能对齐 → UI 优化 → 性能优化）

- **工具链**：升级到互联网最新 `nightly` 通道 `64ccb79`（2026-12-26T12:22:32Z 发布，`nsh 0.11.1 (64ccb79
  nightly 2026-12-26)`，晚于同日 `v0.11.1` release 与上轮 `d5c9c3c`）；ext `nsh-core` / `nsh-macros` 升至
  `0.11.1`；生成 Rust workspace 的 `nsh-core` / `nsh-base` / `nsh-testing` / `nsh-updater` 全部解析到 git rev
  `64ccb79`；隔离 `nsh test` 全量 **424 passed / 0 failed ×2**（Rust 344 + TSX 80），ext `cargo test --locked`
  **344 passed**，`nsh check` 0 类型错误，static parity/theme/ledger 通过。计划、审计与验收见
  `prd/nsh-migration/24-round69-full-pipeline-plan.md`、`prd/nsh-migration/25-round69-verification.md`。
- **功能对齐**：编辑器与共享 `TabStrip`——标签条横向滚动、激活标签自动滚入、尾部「新建」固定、边缘渐隐；
  标签右键批量关闭（关闭其他/右侧/已保存/全部）、保存、历史版本、在资源管理器中显示、复制路径（无路径禁用）；
  编辑器右键补折叠/展开/全部折叠/全部展开/自动换行复选；保存冲突条新增「对比」面板（磁盘版本 ↔ 当前编辑，
  可直接覆盖保存或重新载入）；每标签缩进「跟随设置」；Markdown 全宽预览（隐藏源码区）；文件夹分组可折叠；
  未命名文档语言自动检测入口。文本比较——每侧记录文件路径与扩展名推断语言并按语言高亮、头部显示文件名、
  逐侧拖放文件与粘贴按钮。JSON 格式化器——打开/拖入本地文件并更新标题；关闭非空标签前记录独立历史快照
  （不被同会话自动记录覆盖）；错误位置可点击跳转（`InputRef.setSelection`）；历史清空/删除二次确认条；
  统计补 leaves/depth/字节数与顶层键 tooltip；剪贴板 JSON 提示条（受智能检测开关）；转义 JSON 一键提示；
  输入右键菜单（格式化/压缩/转义/去转义/排序 A→Z/Z→A/转 TypeScript）；手动转义/去转义暂停自动格式化消除
  竞态；历史加载与新增合并。工具级——时间戳 Now 条补毫秒显示/复制/填入；Cron 预设中英描述标签与表达式
  tooltip；图片元数据压缩文本 `(zlib)` 标记；图片转换/压缩单图清空、背景预设色、工作台拖放图片；文本处理
  输出侧统计与复制、空输入禁用按钮与「内容没有变化」提示。Office——Word 表格 `vMerge` 纵向合并展开为
  `rowSpan`（续接格隐藏）与 `tblGrid` 列宽权重；xlsx 按单元格样式显示数字/百分比/日期（自定义 `numFmts` +
  内建格式映射，不改变编辑/保存原值）；共享 `office_layout.rs` 同步 GPUI 消费者。
- **UI 优化**：接入 nightly `wheelMomentum` 滚动动量（PDF / Office / Markdown / 编辑器/大文件 / 比较回退 /
  JSON 树）；标签条 `fadingEdgeLength` 边缘渐隐；新按钮/提示条/确认条延续现有 Linear 令牌、焦点环与
  双语 `pick` 文案；`nsh-a11y.ps1` 与视觉矩阵走查见验收记录。
- **性能**：`wordTableGrid` 按 rows/colWidths 引用缓存、JSON 转义判定按输入文本缓存、文本处理输出统计按
  输出文本缓存；叠加 nightly `64ccb79` 的选区自动滚动、单行输入滚轮透传、memo 计算修正与富文本/SVG/Diff
  修复。release 重建与 perf/长会话/视觉/UIA 读数见 `prd/nsh-migration/25-round69-verification.md` 与
  `docs/performance-baseline.md`。

## 第 68 轮（nsh nightly d5c9c3c · 功能对齐 → UI 优化 → 性能优化）

- **工具链**：升级到互联网最新 `nightly` 通道 `d5c9c3c`（2026-12-25T16:31:38Z 发布，较上轮 `b57d470` 领先 158 提交；
  `nsh 0.11.0 (d5c9c3c nightly 2026-12-24)`）；生成 Rust workspace 的 `nsh-core` / `nsh-base` / `nsh-testing` /
  `nsh-updater` 全部解析到 git rev `d5c9c3c`；隔离 `nsh test` 全量 **414 passed / 0 failed**（Rust 344 + TSX 70），
  ext `cargo test --locked` **344 passed**，`nsh check` 0 类型错误，static parity/theme/ledger 通过。
- **功能对齐**：文本编辑器与 Markdown 源码编辑器接入 `Editor.onContextMenu` + `desktop Menu.popup` 原生右键菜单
  （撤销/重做/剪切/复制/粘贴/全选/查找替换/使用选区查找/转到定义/显示补全/循环命名风格/切换大小写）与
  `onFindWithSelection` 选区查找；抽取共享 `markdown-preview.ts`（Mermaid 缓存 + 版本号），文本编辑器 Markdown
  分栏预览补齐 front matter 剥离、Mermaid SVG、mdasset 图片资产解析与主题样式；文本比较忽略大小写回退视图升级为
  连续变更块分组、逐块「用左侧/用右侧」替换与「折叠未变」，工具栏折叠开关对两种模式统一；popout 窗口关闭前冲刷
  比较/JSON/Markdown/编辑器防抖文档（`closeOnPress:false` + `closePress` 冲刷），主窗监听窗口关闭后重新水合持久化
  快照；全局搜索收敛为 9 个工具/工作区的真实区块锚点（Base64/哈希/文本比较/JSON/正则/Markdown/编辑器/PDF/Office），
  移除无落点命中（字段级设置锚点保持）。
- **UI 优化**：编辑器 Markdown 预览头新增「复制 HTML」操作（与预览同源：去 front matter + Mermaid/资产解析）；
  原生右键菜单、搜索锚点高亮与面板 `SearchAnchor` 包裹经 1200×800 / 960×640 视觉矩阵与 UIA 走查。
- **性能**：新增 Mermaid 缓存版本号驱动编辑器分栏与 Markdown 预览源缓存（按内容/主题/资产/图表版本复用）、
  文本比较回退可见行缓存（按 rows/忽略大小写/折叠复用）、全局功能搜索索引缓存（按查询 + 语言复用）；叠加 nightly
  `d5c9c3c` 的编辑器超长行、富文本滚动、`DiffView` 忽略空白补丁块与 UIA 聚焦修复。release 重建、perf、长会话、
  视觉与 UIA 读数见 `prd/nsh-migration/23-round68-verification.md` 与 `docs/performance-baseline.md`。

## 第 67 轮（nsh nightly b57d470 · 功能对齐 → UI 优化 → 性能优化）

- **工具链**：升级到互联网最新 `nightly` 通道 `b57d470`（2026-12-23T22:55Z 发布，较上轮 `a6ab419` 领先 80 提交；
  `nsh 0.11.0 (b57d470 nightly 2026-12-23)`）；生成 Rust workspace 的 `nsh-core` / `nsh-base` / `nsh-testing` /
  `nsh-updater` 全部解析到 git rev `b57d470`；隔离 `nsh test` 全量 **407 passed / 0 failed**（Rust 344 + TSX 63），
  ext `cargo test --locked` **344 passed**，`nsh check` 0 类型错误，static parity/theme/ledger 通过。
- **功能对齐**：Markdown 粘贴图片本地资产（`markdown.save_image` / `read_image`、`mdasset:` 解析与预览/导出/富文本还原，
  对齐 Tauri 目录与 16MB/白名单护栏）；JSON 格式化器接入共享 `json_ops`/`json_repair`（XML/YAML/TOML/JSON5/Properties/
  URL 参数智能输入、修复管线与报告、`Lx:Cy` 语法诊断、自动历史合并/固定、JSONPath 复制、URL/颜色/日期推断 chip、
  子节点上限、发送到菜单）；四工作区保存竞态按快照清脏、>200k 草稿整份剥离、PDF/Office 同路径重开刷新会话；
  公钥全量密钥材料、IP 解析网络 CIDR 与 IPv6 完整字段、Cron 周/月/年/任务日与 6 段秒描述及预设适配、正则命名分组/
  嵌套解释/会话持久化、证书 ASN.1 折叠区、图片元数据文件名/交错/动画/背景色、Base64 宽松解码告警条、时间戳相对
  时间本地化、JWT 空白/padding 宽容（`qraft-core`）、JSON 数组表格 2000 行；壳层多文件拖放与 `.md` 路由、第二实例
  置前、窗口态负坐标/全屏恢复、窄窗侧栏可展开、特殊项收藏守卫、关闭/退出冲刷防抖草稿（`closeOnPress:false`）、
  根/popout ErrorBoundary、About 英文泄漏修正、更新弹窗模式/进度条/忙碌守卫、标题栏菜单快捷键提示与禁用态、
  全局搜索命中选中、全局替换按行/反向引用/大文件只读跳过；编辑器/ Markdown 查找选项与源码查找、外部修改全标签
  批量检测（`files.stat_many`）、未命名自动标题/语言嗅探、编码重新载入、标签对比忽略空白/统一视图/折叠、Markdown
  编码检测读写与二进制护栏/视图模式主题持久化、PDF 页内标注选中与删除。
- **UI 优化**：浮层迁移 `nsh/base` 原生 `Dialog`（焦点陷阱/自动聚焦/关闭归还焦点、点背景关闭、Esc、fade 动画，
  更新安装中锁定）；命令面板/搜索条目 `role=option` + `selected`；通用工具条/工作区工具栏/Markdown 格式栏窄窗
  自动换行；编辑器侧栏全部保存/关闭移入标题行；标题栏菜单禁用态与快捷键提示；更新进度条；PDF 标注选中环与页内删除。
- **性能**：JSON 数组表格改用 `nsh/base` `List` 虚拟化渲染 2000 行；外部修改检测从每标签一次 IPC 合并为单次
  `files.stat_many`；新资源解析会话缓存（120 条）；保留上一轮编辑器搜索/统计/JSON 解析精度缓存。
  release 重建与 perf / 长会话 / 视觉 / UIA 读数见 `prd/nsh-migration/21-round67-verification.md` 与
  `docs/performance-baseline.md`。

## 第 66 轮（nsh nightly a6ab419 · 功能对齐 → UI 优化 → 性能优化）

- **工具链**：从 `v0.11.0`（`02c8f4f`）升级到互联网最新 `nightly` 通道 `a6ab419`（领先 122 提交）；
  生成 Rust workspace 的 `nsh-core` / `nsh-base` / `nsh-testing` / `nsh-updater` 全部解析到 git rev；
  CI / Release / 视觉矩阵 workflow 改为下载校验 nightly zip 并写入 `GITHUB_PATH`；parity 门禁强制 CLI 为 nightly。
- **功能对齐**：JSON 查询补齐双引擎（Rust `jsonpath-rust` + `jmespath`，`json.query` 路由，查询视图引擎切换 /
  过滤与函数 / 错误回显）；正则移植 9 类 69 token 快速参考（搜索/折叠/点击追加）并把用例改成可编辑
  （描述 / 文本 / 期望切换 / 清空确认，修复既有 `regex.tests` camelCase 字段错配致用例运行始终失败）；
  媒体对比（色盲 2×2 原图 + 3 缺陷逐图保存；PNG 原图/结果并排 + 节省 % + 批量节省）；哈希文件流式
  进度/取消（`hash.start/poll/cancel` + 进度条/取消）；修复 Base64 binary 解码图片预览与字节统计；
  PDF 页内标注按归一化坐标渲染（类型配色）；Markdown 大纲列表折叠接线。
- **UI 优化**：主滚动区统一 `smoothWheel`（侧栏 / PDF 查看器 / Office / Markdown 预览与大纲 / 大文件 / 命令面板 /
  全局搜索 / 更新说明）；命令面板与搜索条目、标题栏菜单与菜单项、设置下拉触发器接入 `motionMs` 过渡（跟随减少动效）；
  侧栏工具与标签右键菜单接入 nightly `ContextMenu` `header` 槽（工具名 / 标签名），设置字体下拉接入 `Select`
  `header` 槽；工具头标题截断；哈希工具条窄窗 `flex-wrap` + 状态文本省略；色盲对比空态双向居中；PDF 标注
  按类型配色（高亮 / 删除线 / 文本 / 便签对比度自适应）；32px 状态栏数字对齐保持。
- **性能**：编辑器大文件索引与可见窗口拉取延迟到 effect 外执行（全量测试 `warn a signal was written in an effect`
  清零）；`charCount` 缓存替换 9 处渲染期 `Array.from(text).length`；`utf8Bytes` / Markdown·Editor `byteLength`
  按输入缓存；JSON 输出解析与精度扫描按输入缓存；编辑器搜索按（查询 / 选项 / 文档引用）缓存 + 逐文档行拆分
  WeakMap + 正则 matcher 缓存；哈希取消显式复位会话运行态并清理任务表；release 重建读数见
  `prd/nsh-migration/19-round66-verification.md` 与 `docs/performance-baseline.md`。
- 三阶段交付细节与验证读数见本节随阶段更新的记录与 `prd/nsh-migration/19-round66-verification.md`。

## 构建与运行

```bash
cd apps/desktop-nsh
nsh check                                     # 类型检查（含 ext crate cargo check）
nsh run                                       # 开发运行（热更新）
nsh build --release                           # 打包 bundle 字节码
nsh package --target windows --out .nsh/out   # Windows 发布包（Qraft/Qraft.exe + nsh/）
```

开发 / 测试数据隔离（不碰安装版与真实数据目录）：

```powershell
$env:QRAFT_APP_IDENTIFIER = "cn.wait.qraft.dev"   # 共享 config.json / history.jsonl / .window-state.json
$env:QRAFT_NSH_PREFS = "D:\tmp\prefs.json"        # 隔离 prefs.json
$env:QRAFT_NSH_CONFIG = "D:\tmp\config.json"      # 隔离 config.json
$env:QRAFT_NSH_WORKSPACE = "D:\tmp\workspace.json" # 隔离 editor-workspace.json
nsh run
```

视觉 / 自动化钩子：`QRAFT_NSH_ROUTE`（`welcome` / `settings` / `about` / `palette` / `search` /
`history` / `extensions` / `update` / 任意 toolId）、`QRAFT_NSH_SAMPLE=1`（当前工具填样例并执行）、
`QRAFT_NSH_POPOUT=<toolId>`。启动参数 `[file]` 或 `--open <file>` 按扩展名路由到默认工具；第二实例
经 nsh 单实例通道把参数交给运行中的窗口。

Rust nshm 自检：

```bash
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked          # 344 项：纯逻辑 / 共享 lang_service·office_layout / 46 工具样例冒烟 / PDF·Office·Markdown / 偏好契约
```

TSX 无头测试：

```bash
cd apps/desktop-nsh
nsh test                     # 424 项（Rust 344 + TSX 80）：页面 / 工具 / 工作区 / 语言服务 / 版式 / 主题 / 原生桥接
```

## 功能

- **壳层（TSX）**：32 px 自绘标题栏 + 原生窗控 + File / View 菜单（与 Tauri 标题栏菜单语义对齐）；
  224/56 px 侧栏（所有工具 / 文本编辑器 / 收藏 / 8 分类 / 搜索 / 管理扩展 / 设置 / 关于）；欢迎页
  Hero + 4 KPI + 最近 / 收藏 / 分类工具行网格；命令面板（Ctrl+K / Ctrl+P，检测 / 动作 / 工具分组）、
  全局搜索（Ctrl+Shift+F，功能索引 + 已开标签文本搜索/全部替换 + 点击命中跳到行列）、设置（880×600，
  主题色板预设 + 自定义 accent / 系统字体枚举与字号字重 / 通用 / 工具设置 / 快捷键捕获重绑）、关于
  （信息 / 更新日志 / 许可 / 组件）、扩展页、虚拟化历史页（`nsh/base` List）、更新弹窗（`nsh/updater`
  检查 / 下载 / 安装 / 退出安装 + GitHub Releases `latest.json` 回退）、Toast；剪贴板智能检测条、输出区
  Send-to（文本比较区分原始 A / 修改 B 两侧）、侧栏右键（popout/收藏排序）与标签右键（固定/重命名/移动/
  关闭）、标签拖拽排序（`PanResponder`）、popout 独立窗口（`Window.open`，偏好经 `Storage` 跨窗广播回写）；
  标题栏 File / View 菜单支持 `Alt+F` / `Alt+V` 打开与方向键选择；覆盖文件 / 编辑器 / 命名风格 /
  位置历史 / diff 跳转的全量快捷键 + 焦点环与角色/标签接线（见 `prd/nsh-migration/11-a11y-checklist.md`）。
- **原生文件交互**：系统打开 / 保存 / 文件夹对话框（`ext/qraft-native` 路由）、窗口文件拖放
  （`onFileDrop` + `file:` URI 解码）、按扩展名路由到默认工具（40 扩展名文件关联，HKCU 可撤销 +
  NSIS 安装器注册）。
- **46 工具**：与 Tauri / GPUI 同一 `toolId` 目录，全部有专用 TSX 视图或文档工作区（42 个专用视图 +
  4 个文档工作区），统一 `ResizablePanelGroup` 左右分栏、`ConfigRow` 配置区、结构化 extra 行/表渲染、
  自动运行、文件通道与二进制保存；N10 新增格式化/校验 5 工具（XML / YAML / TOML / SQL / XSD）、
  生成器 6 工具（UUID / ULID / NanoID / Password / Lorem / HMAC）、编解码/转换/媒体 6 工具
  （AES / Basic Auth / GZip / HTML / IPv4 子网 / Video→GIF）、文本比较改 `DiffView`；N11 补齐文件夹分析
  结构化面板（概览卡 + 扩展名/分类/文本指标/最大文件 + 搜索分组 + 单文件详情 + 文本切换 + 模式感知选择器）、
  文本比较左右打开文件/导出补丁/折叠未变、JSON 转义/去转义/展开嵌套/时间戳互转/粘贴/树展开折叠、正则
  模板库 24 条 + 搜索面板、重复行 TSV 导出（UTF-8 BOM）、颜色取色器（`nsh/base` ColorPicker + 预设色块）；
  `qraft-native` 直连 `qraft-core` 执行器，纯逻辑与 GPUI / Rune 共享单一源。
- **专用文档工作区（TSX）**：
  - **文本编辑器**：多标签固定/右键（固定/重命名/左右移/关闭）/中键关闭/重开/拖拽排序、打开编辑器
    侧栏（可拖拽宽度、`editor-workspace.json` 与 GPUI 同格式合并写回、目录树懒加载 + 新建/重命名/
    删除/定位）、编码探测与切换（UTF-8 BOM/GB18030/Big5/Shift-JIS/EUC-KR/Windows-1252/UTF-16 LE·BE）、
    EOL（LF/CRLF）、缩进（2/4/Tab）、语言选择、内建语言服务（符号索引 / F12 转到定义 / hover 卡片 /
    符号→关键字→内建语义补全合并词级候选 / JSON·括号·Markdown 诊断 + 状态栏诊断徽标，超 1M 字符降级跳过）、
    粘性作用域条、Minimap 文档缩略图、括号配对四色着色、>2 MB 大文件流式行窗口只读查看（后台扫描进度/取消、
    虚拟行、跳转、全文搜索、复制行）、二进制文件检测与确认条（仍然打开 / 取消）、Markdown 文档分栏预览
    （`TextView`）、本地文件历史快照与 DiffView 对比/恢复、Tab 对比、外部修改检测与保存冲突三选、查找
    替换、命名风格循环/切换、编辑位置前进后退、软换行与字号持久化、行/列/选区状态栏、脏关闭三选、
    Ctrl+S/Ctrl+O/Ctrl+Tab/Alt+1..9。
  - **Markdown**：多标签固定/右键/重命名/移动/拖拽排序、完整格式工具栏（标题/粗斜删/代码/代码块/引用/
    列表/任务/表格/链接/分隔线）、front matter 解析与新文档标签条、源码 / 分屏 / 预览 / **所见即所得**
    （`nsh/base` RichEditor + StarterKit/TableKit + markdown/search 插件，失焦防抖回写 Markdown）、
    大纲联动、5 套排版主题、`nsh/base` TextView 原生 Markdown / GFM 表格 / KaTeX、Mermaid 围栏 → 原生
    SVG（Rust `mermaid-svg`）、复制富文本（`Clipboard.write`）/HTML 源码、导出 HTML/Markdown、
    保存前 mtime 校验与外部修改冲突条（覆盖保存 / 重新载入 / 取消）、`markdown_preview_docs_v1` /
    `markdown_editor_ui_v1` 与 GPUI 同 key 持久化。
  - **PDF**：多标签与拖拽排序、hayro 纯 Rust 页面栅格化（后台任务 + 按页懒渲染位图缓存）、连续滚动 +
    滚轮缩放 + 50–300% 缩放/适合宽度/翻页、文本视图、AcroForm 表单读写、文本/便签/高亮/删除线叠加标注
    与点击落点、页码范围提取、多文件合并/合并已开标签、当前页 PNG/JPEG（含缩放）导出、全文复制/导出、
    脏关闭确认。
  - **Office**：多标签/拖拽排序与类型图标、详情条；**版式还原**（`office_layout` 共享单源：Word 标题级别 /
    对齐 / 缩进 / 段间距 / 粗斜下划线删除线 / 字号颜色高亮 / 表格跨列底纹 / 嵌入图片；工作表列宽与跨列·跨行
    合并单元格绝对网格）；版式 / 段落双视图切换与 docx/docm 段落编辑写回、xlsx/xlsm/xlsb/ods 工作
    表网格与单元格编辑、xlsx 导出、当前表 CSV、pptx 大纲、文本复制/导出、旧格式提示、脏关闭确认。
- **主题 / 动效**：Linear 亮 / 暗两套设计令牌（暖黑 / 纸白画布、7% 发丝线、indigo `#5E6AD2`）；
  **7 套主题色板预设**（obsidian / deep-sea / twilight / emerald-night / nord / sepia / daylight）+
  **跟随系统自动档**（亮 Daylight / 暗 Obsidian）+ 自定义 accent 实时取色；跟随系统 / 亮色 / 暗色；
  字体族（UI/Mono）与字号缩放落到根令牌；主按钮前景与焦点环按 WCAG 对比度自适应；7 套旧色板
  ID 持久化兼容；减少动效开关联动过渡时长；中英双语（2342 键 + nsh 补充文案）；`check-nsh-theme.mjs`
  校验 35 项语义 token 与全部对比度阈值（正文 ≥7 / 次文本 ≥4.5 / 主按钮 ≥4.5 / 状态色 ≥3 / 焦点环 ≥3）。
- **数据**：复用 `%APPDATA%\cn.wait.qraft` 下 `config.json` / `history.jsonl` / `.window-state.json`；
  偏好复用 GPUI `prefs.json`（与 `config.json.tool_prefs.shell_ui` 双向同步）；nsh 专属偏好落在
  `config.json.tool_prefs.nsh_ui`；编辑器工作区与 GPUI 共用 `data_dir/editor-workspace.json`
  （只合并更新本壳字段，保留其它字段）；本地文件历史复用 `file-history/`。
- **平台**：单实例、窗口尺寸/位置/最大化记忆（共享 `.window-state.json` 格式）、无遥测、本地优先。

## 第 65 轮（nsh 0.11.0 · 功能对齐 → UI 优化 → 性能优化）

- **工具链**：升级互联网最新 `nsh 0.11.0`（CLI `02c8f4f` + `nsh-core`/`nsh-base`/`nsh-updater` 0.11.0）；
  `nsh.json >=0.11.0`、CI/Release/视觉矩阵 workflow 与 parity 门禁同步；`files.rs` 迁移 `file_dialog()`；
  全部输入框统一 `autoCorrect={false}`（防 Windows 拼写纠正）。
- **功能对齐**：壳层折叠 rail 分类展开 + 侧栏保留输入 Esc 语义 + 字重档位落地（根类继承）+
  全局搜索 27 个设置字段与 46 工具×3 区块索引 + 锚点滚动高亮/工具设置子页签；Office 2000×100 窗口化网格
  与工作簿另存保护；编辑器 mtime/`languageAuto` 持久化与超长草稿按磁盘重读、Close All 整批关闭、
  外部修改 Dismiss 去抖、保存并关闭重入干净态、逐标签换行、42 语言表、编码重读、对比导出补丁、
  固定标签关闭确认、Save All 含未命名标签；Markdown 外部修改轮询/大纲当前标题高亮/标签条清理；
  PDF 页码范围 + 1×/2×/3× 图片导出、未保存标签合并、标注内联编辑与类型配色；工具 OTP 跨周期自动刷新、
  证书 X.509 扩展 + ASN.1 dump、公钥 RSA/EC/Ed25519 参数段、Base64 错误行列定位/字节统计/二进制 MIME 卡片、
  文本处理真实句段统计、Cron count/8 预设、JWT 时间条、JSON↔CSV 与 JSON 表格导出命名/双格式/渲染上限；
  壳层剪贴板关闭态重置、旧 toolId/快捷键迁移、收藏与 popout 守卫、工具快捷键动作注册（JSON/比较/正则/文本处理）、
  命令面板双语匹配与动作关闭浮层、更新弹窗安装守卫。
- **UI 优化**：0.11 `Tooltip` 主题气泡（侧栏折叠/rail 分类/工具头）、侧栏行截断与 rail 选中态、欢迎页
  键盘焦点与 `TOOL_CARD_HOVER_MS` 悬停节拍、工具头默认编辑器收藏/特殊页 popout 守卫、状态栏防挤压、
  Toast live region、标题栏标题截断、工具配置 caption 列统一 96px。
- **性能**：Markdown 大纲/统计按源码缓存、欢迎页行宽 `computed` 缓存与 `smoothWheel` 滚轮、Office 网格
  按可视窗口生成单元格；叠加 nsh 0.11 引擎绘制/文本/列表优化；release 重建读数见
  `prd/nsh-migration/17-round65-verification.md`。

## 验证与发版

- 静态/对齐门禁：`node scripts/check-nsh-theme.mjs` + `node scripts/check-nsh-ledger.mjs` + `node scripts/check-nsh-parity.mjs`（第 67 轮 16/16，含 CLI nightly 断言）
- 能力台账：`prd/nsh-migration/10-capability-ledger.md`（46/46 工具、101 行、已实现 94 / 降级 7 / 砍掉 0 = 6.9% ≤30%）
- 无头测试（第 69 轮隔离复跑）：`nsh test` **424 passed / 0 failed ×2**（Rust 344 + TSX 80，1m15s / 2m23s）；ext `cargo test --locked` **344 passed**；根 workspace **709 passed / 2 ignored**
- 可访问性 UIA 走查：`powershell -File scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r67.json`（81 节点 / 51 交互 / 0 未命名；非 NVDA）
- 视觉矩阵：`powershell -File scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline`
  （8 场景 × 2 宽度 = 16 张非空截图 30–81KB + RMSE 16/16 PASS 0%，CI 见 `.github/workflows/visual-regression.yml`）
- 长会话：`powershell -File scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r67.json -Enforce`（`QRAFT_NSH_SMOKE_CYCLE` 3 轮 ×46 工具，RSS 稳态增长 -0.07% / 尾部极差 0.09MB）
- 性能（第 67 轮 release 重建，5 轮暖机后，外部负载 66–68%）：启动中位 **502.6ms**（≤550，五轮 635.5/472.1/469.6/502.6/546.6；空载首跑中位 375.9ms）/ RSS 中位 **80.63MB**（≤100）/ 空闲 CPU **0%**（≤1%），`BUDGET_OK`（`dist/perf-round67-nsh.json`）
- 包体优化：`apps/desktop-nsh/.cargo/config.toml` 将 `nsh package` 的 `profile.runner`（继承 release）覆盖为 `opt-level = "z"`
  （含 nsh 默认 `s` 的 46 个 UI/字体/图片依赖）；第 67 轮 nightly 重建首建 runner（15m22s，b57d470 全量 LTO；最终 TSX 重打包缓存 9.5s）后
  Qraft.exe **56,219,136 B（53.61MiB）**、便携 zip **22,013,768 B（20.99MiB）**、更新归档 **23,516,081 B（22.43MiB）**、
  NSIS Setup **16,713,855 B（15.94MiB）**、SBOM **479 组件**；`package-windows.mjs` 优先 7-Zip Deflate -mx=9 压缩。
- 本地打包：`NSH_UPDATER_SECRET_KEY=<secret 路径> node apps/desktop-nsh/scripts/package-windows.mjs`（内部调用
  `nsh package --target windows` 并生成 CycloneDX 1.5 SBOM、`nsh update-manifest --key` 签名更新清单）+
  `node scripts/check-nsh-release-assets.mjs --dir dist/nsh`
  → `dist/nsh/Qraft-NSH-<ver>-Windows-x64.zip` + `Qraft-<ver>-windows-x86_64.zip` + `latest.json` +
  `latest.json.sig` + `latest-nsh.json` + `qraft-nsh-sbom.cdx.json` + `SHA256SUMS.txt`
- 安装器：`apps/desktop-nsh/scripts/package-nsh-installer.ps1 -PackageDir apps/desktop-nsh/.nsh/out/Qraft`
- CI：`.github/workflows/ci-nsh.yml`；发布：`.github/workflows/release-nsh.yml`；跨平台编译诊断：
  `.github/workflows/nsh-hosted-compile.yml`
- 发布流程：`prd/nsh-migration/01-release-process.md`
- 对齐与边界：`prd/nsh-migration/02-alignment-report.md`、`prd/nsh-migration/09-round61-fullscore-plan.md`、
  `prd/nsh-migration/11-a11y-checklist.md`、`prd/nsh-migration/12-round61-verification.md`、
  `prd/nsh-migration/18-round66-full-pipeline-plan.md`、`prd/nsh-migration/19-round66-verification.md`、
  `prd/nsh-migration/20-round67-full-pipeline-plan.md`、`prd/nsh-migration/21-round67-verification.md`、
  `prd/nsh-migration/22-round68-full-pipeline-plan.md`、`prd/nsh-migration/24-round69-full-pipeline-plan.md`、
  `prd/nsh-migration/25-round69-verification.md`

## 已登记边界

- 仅 Windows x64 发布资产（`nsh 0.11.1 nightly 64ccb79` 桌面后端）；`nsh-hosted-compile.yml` 在 Ubuntu / macOS 做
  `cargo check` 诊断（continue-on-error），Linux / macOS 真正运行与发布需对应 nsh 后端 runner 验收。
- 安装器未签名；不消费系统默认打开方式（仅 OpenWith 注册，可撤销）；更新清单已配置 `updater.publicKey`
  并由本地签名链路生成 `latest.json.sig`（真实 GitHub Release 下载→验签→安装仍需发布端到端执行，外部 gate）。
  第 65 轮因本机缺失上轮私钥轮换本地签名密钥（新 `updater.publicKey`），GitHub Secret `NSH_UPDATER_SECRET_KEY`
  需同步为同一私钥后方可签名发布（本地私钥保持在仓库外，未入库）。
- 编辑器内建语言服务覆盖 Rust/JS/TS/Python/Go/Java/C/JSON/Markdown，不启动外部 LSP 进程；大文件（>2 MB）
  为只读行窗口流式视图，不含编辑写回。Markdown 所见即所得基于 `nsh/base` RichEditor 而非 TipTap 全扩展集，
  复杂 Markdown（脚注、自定义容器、Mermaid 源码内编辑）走源码/分屏模式。PDF 连续页按可见范围懒渲染、
  上限 100 MB，表单写回不重建外观流、批注为增量内容流；Office 版式还原覆盖 OOXML docx/xlsx（旧格式
  doc/xls/ppt 仅提示与文本；pptx 解析并渲染嵌入图片，不解析动画/绝对定位）；视频转 GIF 依赖 Windows Media
  Foundation。目录树交互未进无头测试，留给真机冒烟验收（底层 `files.*` 路由已由 Rust 测试覆盖）。
- 在线更新（`nsh/updater` 检查 / 下载 / 安装 / 退出安装）已接入 GitHub Releases 白名单，开发环境按
  nsh 语义返回无更新；真实 Release 下载安装与验签端到端链路未在本机实测，界面保留 Releases 页回退。
- 剩余边界：Markdown 打印导出（NSH 无系统打印通道；粘贴图片本地资产/HTML 导出已实现）、PDF 加密读取与页级缩略图、
  Base64 音视频/PDF 内嵌播放（MIME 卡片 + 另存入口）、非 Windows 视频转 GIF、旧 Office 二进制格式版式还原与 Word
  编号类型/超链接/分页/页眉页脚、Office 完整 OOXML 版式/公式重建、编辑器每标签撤销栈常驻、标签对比忽略大小写、
  JSON 输出区保持只读纯文本（未换语法高亮编辑器）、文本比较 inline/同步滚动/复制块、PDF 分块异步打开、
  popout 打开期间实时双向同步（维持关闭回写快照语义）、正则外部 LSP 进程等见
  `prd/nsh-migration/10-capability-ledger.md` 与 `prd/nsh-migration/25-round69-verification.md`；
  图片工具以「粘贴图片」按钮读取剪贴板图片（未注册全局 Ctrl+V 捕获）；颜色取色器使用 `nsh/base`
  ColorPicker + 预设色块替代原生 `<input type="color">`。
- 可访问性：WCAG/焦点环/角色标签自动断言 + `scripts/nsh-a11y.ps1` 真实 UIA 树走查（81 节点 / 51 交互 / 0 未命名）通过；浮层使用 `nsh/base` 原生 `Dialog`（焦点陷阱/自动聚焦/关闭归还焦点/点背景关闭）；NVDA 屏幕阅读器与中文 IME 真机走查依赖外部运行环境，
  按 BLOCKED 登记于 `prd/nsh-migration/11-a11y-checklist.md` 与 `docs/three-shell-external-validation.md`。
