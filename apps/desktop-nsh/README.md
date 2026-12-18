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
cargo test --locked          # 219 项：纯逻辑 / 46 工具样例冒烟 / PDF·Office·Markdown / 偏好契约
```

TSX 无头测试：

```bash
cd apps/desktop-nsh
nsh test                     # nsh/test：TSX 页面 / 工具体验 / 工作区 / 原生桥接
```

## 功能

- **壳层（TSX）**：32 px 自绘标题栏 + 原生窗控；224/56 px 侧栏（所有工具 / 文本编辑器 / 收藏 /
  8 分类 / 搜索 / 管理扩展 / 设置 / 关于）；欢迎页 Hero + 统计 + 最近 / 收藏 / 分类工具行网格；
  命令面板（Ctrl+K / Ctrl+P）、全局搜索（Ctrl+Shift+F）、设置（880×600，主题 / 字体 / 通用 / 关于）、
  关于、扩展页、历史页、更新弹窗（GitHub Releases `latest.json` 白名单）、Toast；工具页支持独立窗口
  popout（`Window.open`）。
- **原生文件交互**：系统打开 / 保存 / 文件夹对话框（`ext/qraft-native` 路由）、窗口文件拖放
  （`onFileDrop` + `file:` URI 解码）、按扩展名路由到默认工具（40 扩展名文件关联，HKCU 可撤销 +
  NSIS 安装器注册）。
- **46 工具**：与 Tauri / GPUI 同一 `toolId` 目录；TSX 统一配置栏 + `ResizablePanelGroup` 左右分栏
  输入 / 输出；`qraft-native` 直连 `qraft-core` 执行器，纯逻辑与 GPUI / Rune 共享单一源；通用面板
  支持「样例」「选择文件 / 文件夹」「保存结果」与图片预览（图像转换 / PNG 压缩 / 色盲模拟）。
- **专用文档工作区（TSX）**：
  - **文本编辑器**：多标签、打开编辑器侧栏（可拖拽宽度、`editor-workspace.json` 与 GPUI 同格式
    合并写回）、`nsh/base` Editor 语法高亮、查找替换、软换行、字号档位、行/列/选区状态栏、脏关闭
    三选、Ctrl+S / Ctrl+O。
  - **Markdown**：多标签、源码 / 分屏 / 预览、大纲联动、5 套排版主题、`nsh/base` TextView 原生
    Markdown / GFM 表格 / KaTeX 公式、Mermaid 围栏 → 原生 SVG 图片（Rust `mermaid-svg`）、复制 /
    导出 HTML、导出 Markdown、`markdown_preview_docs_v1` / `markdown_editor_ui_v1` 与 GPUI 同 key
    持久化。
  - **PDF**：多标签、hayro 纯 Rust 页面栅格化（后台任务 + 位图缓存）、50–300% 缩放 / 适合宽度 /
    翻页、文本视图、AcroForm 表单读写、文本/便签/高亮/删除线叠加标注、页码范围提取、多文件合并、
    当前页 PNG 导出、全文复制/导出。
  - **Office**：多标签、docx/docm 段落编辑与写回、xlsx/xlsm/xlsb/ods 工作表网格与单元格编辑、
    xlsx 导出、当前表 CSV、pptx 大纲、文本复制/导出、旧格式提示。
- **主题 / 动效**：Linear 亮 / 暗两套设计令牌（暖黑 / 纸白画布、7% 发丝线、indigo `#5E6AD2`）；
  跟随系统 / 亮色 / 暗色；7 套旧色板 ID 持久化兼容；减少动效开关联动过渡时长；中英双语（2342 键
  + nsh 补充文案）。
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
- 编辑器不含 LSP 语义补全 / Monaco / Minimap；Markdown 预览为受限 Markdown（非 WYSIWYG 富文本
  编辑）；PDF 为单页翻转查看（未做连续页虚拟化），表单写回不重建外观流，批注为增量内容流；
  Office 不还原版式（docx 段落写回、xlsx 单元格编辑导出、pptx 大纲）；视频转 GIF 依赖 Windows
  Media Foundation。
- 更新仅检查提示并打开 Releases 页，不自动下载 / 验签 / 安装。
