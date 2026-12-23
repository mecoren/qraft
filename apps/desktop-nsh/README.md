# Qraft · desktop-nsh

Qraft 的第四原生桌面壳：基于 **Native Shell (nsh) 0.10.1** 与 **nsh Kit**（TSX 界面 + `nsh/base` 组件层）
的 Windows 桌面实现，无 WebView；界面与交互全部写在 TSX（`App.tsx` + `src/`），工具引擎、文件、
文档工作区与平台能力收在应用自带的 Rust nshm `ext/qraft-native`（`nsh-core 0.10.1` + `qraft-core` +
`qraft-runtime`）。布局对齐 Qraft Tauri / GPUI，组件工艺以现有 Linear 设计语言为准。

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
cargo test --locked          # 276 项：纯逻辑 / 共享 lang_service·office_layout / 46 工具样例冒烟 / PDF·Office·Markdown / 偏好契约
```

TSX 无头测试：

```bash
cd apps/desktop-nsh
nsh test                     # 320 项（Rust 277 + TSX 43）：页面 / 工具 / 工作区 / 语言服务 / 版式 / 主题 / 原生桥接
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

## 验证与发版

- 静态/对齐门禁：`node scripts/check-nsh-theme.mjs` + `node scripts/check-nsh-ledger.mjs` + `node scripts/check-nsh-parity.mjs`（第 62 轮 16/16）
- 能力台账：`prd/nsh-migration/10-capability-ledger.md`（46/46 工具、101 行、已实现 94 / 降级 7 / 砍掉 0 = 6.9% ≤30%）
- 无头测试（第 62 轮隔离复跑）：`nsh test` **320 passed / 0 failed ×2**（Rust 277 + TSX 43；修复 `store::init_store` 走 `QRAFT_NSH_CONFIG` 隔离）
- 可访问性 UIA 走查：`powershell -File scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r62.json`（82 节点 / 52 交互 / 0 未命名；非 NVDA）
- 视觉矩阵：`powershell -File scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` / `-Shell nsh -Baseline dist/visual/baseline`
  （8 场景 × 2 宽度 = 16 张非空截图 + RMSE 门禁，CI 见 `.github/workflows/visual-regression.yml`）
- 长会话：`powershell -File scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 40 -Enforce`（`QRAFT_NSH_SMOKE_CYCLE` 3 轮 ×46 工具 = 138 次打开，稳态 +0.15% / 尾部极差 0.01MB）
- 包体优化：`apps/desktop-nsh/.cargo/config.toml` 将 `nsh package` 的 `profile.runner`（继承 release）覆盖为 `opt-level = "z"`
  （含 nsh 默认 `s` 的 46 个 UI/字体/图片依赖），第 62 轮重建（26m46s）后 Qraft.exe **58,064,384 B（55.37MiB）**、
  便携 zip **22,606,757 B（21.56MiB）**、更新归档 **34,212,695 B**；`package-windows.mjs` 优先 7-Zip Deflate -mx=9 压缩。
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
  `prd/nsh-migration/11-a11y-checklist.md`、`prd/nsh-migration/12-round61-verification.md`

## 已登记边界

- 仅 Windows x64 发布资产（`nsh 0.10.1` 桌面后端）；`nsh-hosted-compile.yml` 在 Ubuntu / macOS 做
  `cargo check` 诊断（continue-on-error），Linux / macOS 真正运行与发布需对应 nsh 后端 runner 验收。
- 安装器未签名；不消费系统默认打开方式（仅 OpenWith 注册，可撤销）；更新清单已配置 `updater.publicKey`
  并由本地签名链路生成 `latest.json.sig`（真实 GitHub Release 下载→验签→安装仍需发布端到端执行，外部 gate）。
- 编辑器内建语言服务覆盖 Rust/JS/TS/Python/Go/Java/C/JSON/Markdown，不启动外部 LSP 进程；大文件（>2 MB）
  为只读行窗口流式视图，不含编辑写回。Markdown 所见即所得基于 `nsh/base` RichEditor 而非 TipTap 全扩展集，
  复杂 Markdown（脚注、自定义容器、Mermaid 源码内编辑）走源码/分屏模式。PDF 连续页按可见范围懒渲染、
  上限 100 MB，表单写回不重建外观流、批注为增量内容流；Office 版式还原覆盖 OOXML docx/xlsx（旧格式
  doc/xls/ppt 仅提示与文本；pptx 解析并渲染嵌入图片，不解析动画/绝对定位）；视频转 GIF 依赖 Windows Media
  Foundation。目录树交互未进无头测试，留给真机冒烟验收（底层 `files.*` 路由已由 Rust 测试覆盖）。
- 在线更新（`nsh/updater` 检查 / 下载 / 安装 / 退出安装）已接入 GitHub Releases 白名单，开发环境按
  nsh 语义返回无更新；真实 Release 下载安装与验签端到端链路未在本机实测，界面保留 Releases 页回退。
- 剩余边界：Markdown 粘贴图片落盘/打印、PDF 加密读取、Base64 音视频/PDF 内嵌预览、
  非 Windows 视频转 GIF、旧 Office 二进制格式版式还原见 `prd/nsh-migration/10-capability-ledger.md`；
  图片工具以「粘贴图片」按钮读取剪贴板图片（未注册全局 Ctrl+V 捕获）；颜色取色器使用 `nsh/base`
  ColorPicker + 预设色块替代原生 `<input type="color">`。
- 可访问性：WCAG/焦点环/角色标签自动断言 + `scripts/nsh-a11y.ps1` 真实 UIA 树走查（82 节点 / 52 交互 / 0 未命名）通过；NVDA 屏幕阅读器与中文 IME 真机走查依赖外部运行环境，
  按 BLOCKED 登记于 `prd/nsh-migration/11-a11y-checklist.md` 与 `docs/three-shell-external-validation.md`。
