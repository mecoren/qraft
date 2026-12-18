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
cargo test --locked          # 260 项：纯逻辑 / 46 工具样例冒烟 / PDF·Office·Markdown / 偏好契约
```

TSX 无头测试：

```bash
cd apps/desktop-nsh
nsh test                     # 283 项（Rust 260 + TSX 23）：页面 / 工具 / 工作区 / 原生桥接
```

## 功能

- **壳层（TSX）**：32 px 自绘标题栏 + 原生窗控；224/56 px 侧栏（所有工具 / 文本编辑器 / 收藏 /
  8 分类 / 搜索 / 管理扩展 / 设置 / 关于）；欢迎页 Hero + 4 KPI + 最近 / 收藏 / 分类工具行网格；
  命令面板（Ctrl+K / Ctrl+P，检测 / 动作 / 工具分组）、全局搜索（Ctrl+Shift+F，功能索引 + 已开标签
  文本搜索/替换）、设置（880×600，主题自定义 accent / 系统字体枚举与字号字重 / 通用 / 工具设置 /
  快捷键捕获重绑）、关于（信息 / 更新日志 / 许可 / 组件）、扩展页、历史页、更新弹窗（GitHub Releases
  `latest.json` 白名单）、Toast；剪贴板智能检测条、输出区 Send-to、侧栏右键（popout/收藏排序）与标签
  右键（固定/重命名/移动/关闭）、popout 独立窗口（`Window.open`）。
- **原生文件交互**：系统打开 / 保存 / 文件夹对话框（`ext/qraft-native` 路由）、窗口文件拖放
  （`onFileDrop` + `file:` URI 解码）、按扩展名路由到默认工具（40 扩展名文件关联，HKCU 可撤销 +
  NSIS 安装器注册）。
- **46 工具**：与 Tauri / GPUI 同一 `toolId` 目录；25 个重点工具使用专用 TSX 视图（Base64 / 哈希 /
  证书 / 公钥 / JSON 格式化 / 正则实验室 / 文本处理 / 文本比较 / 时间戳 / 颜色 / Cron / OTP / JWT /
  IP / JSON↔CSV / JSON 表格 / 进制 / 重复行 / 列表比对 / 文件夹分析 / 二维码 / 图片转换 / PNG 压缩 /
  色盲模拟 / 图片元数据），其余 17 个共享通用面板（`ResizablePanelGroup` 分栏、Select/密码/条件配置、
  自动运行、结构化 extra 行/表渲染、图片预览、文件通道、二进制保存）；`qraft-native` 直连 `qraft-core`
  执行器，纯逻辑与 GPUI / Rune 共享单一源。
- **专用文档工作区（TSX）**：
  - **文本编辑器**：多标签固定/右键（固定/重命名/左右移/关闭）/中键关闭/重开、打开编辑器侧栏（可拖拽
    宽度、`editor-workspace.json` 与 GPUI 同格式合并写回）、编码探测与切换（UTF-8 BOM/GB18030/Big5/
    Shift-JIS/EUC-KR/Windows-1252/UTF-16 LE·BE）、EOL（LF/CRLF）、缩进（2/4/Tab）、语言选择、大文件
    只读模式（>2 MB）、外部修改检测与保存冲突三选、查找替换、软换行与字号持久化、行/列/选区状态栏、
    脏关闭三选、Ctrl+S/Ctrl+O/Ctrl+Tab/Alt+1..9。
  - **Markdown**：多标签固定/右键/重命名/移动、完整格式工具栏（标题/粗斜删/代码/代码块/引用/列表/
    任务/表格/链接/分隔线）、front matter 解析与新文档标签条、源码/分屏/预览、大纲联动、5 套排版主题、
    `nsh/base` TextView 原生 Markdown / GFM 表格 / KaTeX、Mermaid 围栏 → 原生 SVG（Rust `mermaid-svg`）、
    复制富文本（`Clipboard.write`）/HTML 源码、导出 HTML/Markdown、`markdown_preview_docs_v1` /
    `markdown_editor_ui_v1` 与 GPUI 同 key 持久化。
  - **PDF**：多标签、hayro 纯 Rust 页面栅格化（后台任务 + 按页懒渲染位图缓存）、连续滚动 + 滚轮缩放 +
    50–300% 缩放/适合宽度/翻页、文本视图、AcroForm 表单读写、文本/便签/高亮/删除线叠加标注与点击落点、
    页码范围提取、多文件合并/合并已开标签、当前页 PNG/JPEG（含缩放）导出、全文复制/导出、脏关闭确认。
  - **Office**：多标签与类型图标、详情条、docx/docm 段落编辑与写回、xlsx/xlsm/xlsb/ods 工作表网格与
    单元格编辑、xlsx 导出、当前表 CSV、pptx 大纲、文本复制/导出、旧格式提示、脏关闭确认。
- **主题 / 动效**：Linear 亮 / 暗两套设计令牌（暖黑 / 纸白画布、7% 发丝线、indigo `#5E6AD2`）；
  跟随系统 / 亮色 / 暗色；字体族（UI/Mono）与字号缩放落到根令牌；7 套旧色板 ID 持久化兼容；减少动效
  开关联动过渡时长；中英双语（2342 键 + nsh 补充文案）。
- **数据**：复用 `%APPDATA%\cn.wait.qraft` 下 `config.json` / `history.jsonl` / `.window-state.json`；
  偏好复用 GPUI `prefs.json`（与 `config.json.tool_prefs.shell_ui` 双向同步）；nsh 专属偏好落在
  `config.json.tool_prefs.nsh_ui`；编辑器工作区与 GPUI 共用 `data_dir/editor-workspace.json`
  （只合并更新本壳字段，保留其它字段）。
- **平台**：单实例、窗口尺寸/位置/最大化记忆（共享 `.window-state.json` 格式）、无遥测、本地优先。

## 验证与发版

- 静态/对齐门禁：`node scripts/check-nsh-parity.mjs`
- 本地打包：`node apps/desktop-nsh/scripts/package-windows.mjs`（内部调用 `nsh package --target windows`）
  → `dist/nsh/Qraft-NSH-<ver>-Windows-x64.zip` + `latest-nsh.json` + `SHA256SUMS.txt`
- 安装器：`apps/desktop-nsh/scripts/package-nsh-installer.ps1 -PackageDir apps/desktop-nsh/.nsh/out/Qraft`
- CI：`.github/workflows/ci-nsh.yml`；发布：`.github/workflows/release-nsh.yml`
- 发布流程：`prd/nsh-migration/01-release-process.md`
- 对齐与边界：`prd/nsh-migration/02-alignment-report.md`

## 已登记边界

- 仅 Windows x64（`nsh 0.10.1` 桌面后端）。Linux / macOS 后端需对应平台 runner 验收。
- 安装器未签名；不消费系统默认打开方式（仅 OpenWith 注册，可撤销）。
- 编辑器不含 LSP 语义补全 / Monaco / Minimap；大文件（>2 MB）整文件载入后以只读视图呈现，未做流式
  行窗口查看。Markdown 预览为受限 Markdown（非 WYSIWYG 富文本编辑）。PDF 连续页按可见范围懒渲染、
  上限 100 MB，表单写回不重建外观流、批注为增量内容流；Office 不还原版式（docx 段落写回、xlsx 单元格
  编辑导出、pptx 大纲）；视频转 GIF 依赖 Windows Media Foundation。文件夹分析为阻塞执行（无中途取消
  进度条）；图片工具批量模式逐张执行、逐张保存，未提供批量另存到目录。
- 更新仅检查提示并打开 Releases 页，不自动下载 / 验签 / 安装。
