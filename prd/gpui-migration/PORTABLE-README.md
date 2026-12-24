# Qraft GPUI 便携版 / Windows 安装版

本目录是 Qraft 的原生 GPUI 壳（`qraft-gpui` / `qraft-gpui.exe`），与 Tauri 壳并行、数据互通，可随时回退。
Windows 同时提供便携 zip 与未签名 NSIS 安装器；Linux / macOS 使用便携归档。

## 运行要求

- Windows 10 / 11 x64 / arm64（GPUI/DirectComposition）。
- Linux x64 / arm64（X11 或 Wayland，需 fontconfig）；macOS 12+（Apple Silicon / Intel）。
- 无需 WebView2；不联网（更新检查除外）。
- 与 Tauri 版共用同一数据目录下的 `config.json`、`history.jsonl`、`file-history/`：
  - Windows：`%APPDATA%\cn.wait.qraft`
  - macOS：`~/Library/Application Support/cn.wait.qraft`
  - Linux：`$XDG_CONFIG_HOME/cn.wait.qraft`（缺省 `~/.config/cn.wait.qraft`）与 `$XDG_DATA_HOME/cn.wait.qraft`

## 使用

1. 运行 `qraft-gpui.exe`（Windows）或 `qraft-gpui`（Linux/macOS）；Windows 安装版从开始菜单启动。
2. 命令行/文件关联：`qraft-gpui <文件路径>` 按扩展名路由——`.md` 进 Markdown 编辑器，`.pdf` 进 PDF 阅读器，docx/xlsx/pptx 进 Office 阅读器，其余进文本编辑器（>20MB 为只读大文件视图）。
3. GPUI 专属状态在数据目录：
   - `prefs.json`：调色板、字体、收藏、最近使用、侧栏状态。
   - `editor-workspace.json`：编辑器 Tab/文件夹/未保存草稿（单 Tab 最多 20 万字符）。
   - `.window-state.json`：窗口位置与尺寸（与 Tauri 共用读写格式）。

## Windows 安装

1. 运行 `Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe`（未签名，SmartScreen 可选择「更多信息 → 仍要运行」）。
2. 默认安装到 `%LOCALAPPDATA%\Qraft GPUI`，创建开始菜单快捷方式与卸载项；文件关联只登记「打开方式」，不抢占系统默认程序。
3. 升级：直接运行新版本 Setup.exe 覆盖安装；`config.json`、`history.jsonl` 与 GPUI 偏好保留。
4. 卸载：设置 → 应用 → Qraft GPUI，或开始菜单卸载快捷方式；只删除程序与本次写入的注册表值，不删除用户数据。

## 发布资产（GitHub Releases）

每个 tag 除 Tauri 安装包外，还附带 GPUI 原生壳归档（文件平铺，解压即用）与 Windows 安装器：

| 平台 | 资产名 |
| ---- | ------ |
| Windows x64 / arm64 | `Qraft-GPUI-<ver>-Windows-Amd64.zip` / `Qraft-GPUI-<ver>-Windows-Arm64.zip` |
| Windows 安装器 | `Qraft-GPUI-<ver>-Windows-Amd64-Setup.exe` / `Qraft-GPUI-<ver>-Windows-Arm64-Setup.exe`（未签名） |
| Linux x64 / arm64 | `Qraft-GPUI-<ver>-Linux-x86_64.tar.gz` / `Qraft-GPUI-<ver>-Linux-aarch64.tar.gz` |
| macOS arm64 / x64 | `Qraft-GPUI-<ver>-macOS-arm64.zip` / `Qraft-GPUI-<ver>-macOS-x64.zip` |
| 校验和 | `Qraft-GPUI-<ver>-SHA256SUMS.txt`（覆盖归档与安装器） |

- GPUI 归档由 `release.yml` 的 `gpui` job 构建，`publish-extras` 追加到同一 Release；不进入 `latest.json` 自动更新清单。
- Linux / macOS 归档由 CI 真编与 `cargo test`，本机仅验证 Windows；非 Windows 运行问题请附系统信息反馈。
- 校验：`sha256sum -c Qraft-GPUI-<ver>-SHA256SUMS.txt`（Windows 可用 `Get-FileHash -Algorithm SHA256` 对照）。

## 回退

- 删除 GPUI 可执行文件即回到 Tauri 版；`config.json` / `history.jsonl` 不会被改写为不兼容格式。
- 如 GPUI 偏好异常，可删除 `prefs.json` 与 `editor-workspace.json` 后重启（不会影响 Tauri 数据）。
- 发布回滚沿用 `prd/14-build-and-distribution.md`：用上一版本 `latest.json` 覆盖并撤回新版本 Release；GPUI 归档随 Release 一起回退。

## 发布形态

GPUI 壳的默认发布形态是**便携归档**（zip / tar.gz，解压即用）；Windows 追加**未签名 NSIS 安装器**：

- 安装器由 `release.yml` 的 Windows `gpui` job 在 release 构建后用 `scripts/package-gpui-installer.ps1` 生成，只写 `HKCU`：开始菜单快捷方式、卸载项、`Qraft.Toolbox` ProgID 与 40 个扩展名的 `OpenWithProgids`；不写 `HKLM`，不抢系统默认打开方式。
- 便携版文件关联仍需在「关于 → 信息」手动注册/撤销；安装版由安装器自动登记，卸载时只删除本应用写入的值。
- 安装器与 GPUI 归档都不进入 `latest.json` 自动更新清单；Windows 自动更新继续复用 Tauri 的 `latest.json` + NSIS 验签链路。
- 代码签名与公证仍未进入：安装器与归档均为未签名产物，首次运行可能触发 SmartScreen。若产品要求签名/公证，需单独立项（证书、公证环境、安装/升级/回滚矩阵）。
- `scripts/package-gpui-installer.ps1` 也可本地手动构建（`-Makensis <path>` 可复用 Tauri 自带的 NSIS）。

## 本版已实现

46 个工具；标题栏（含文件/视图菜单快捷键提示、Markdown 文件菜单与 HTML 导出）/侧栏/欢迎页/扩展页/历史页；设置 5 分区（外观：System / 亮色 / 暗色 / 自定义 accent + 5 个预设主题 Deep Sea / Twilight / Emerald Night / Obsidian / Daylight；字体族 + 5 档字号/字重；通用；工具设置含编辑器字号 / 缩进参考线 / 命名风格启用与排序；快捷键）；关于 5 分区（含能力边界）与更新说明卡片；命令面板（工具图标、动作过滤）；全局搜索（功能 + 文本双模式：默认文本、按文件分组、逐文件替换、加载更多、大小写/整词/正则/替换）；功能索引覆盖工具区块/设置字段/页面（设置字段命中滚动并短暂高亮）；剪贴板智能检测；popout 窗口；滚动条常显与侧栏/工具栏按压态（Argus 工艺）；文本编辑器（左右卡片/多标签/固定/重开/多根文件树新建重命名删除/语法高亮/编码与 EOL/缩进/逐 Tab 换行/语言选择器/查找替换/历史快照（清空二次确认）/位置历史/>20MB 大文件只读视图/文件对比/F7 差异导航/多光标（Ctrl+D、Ctrl+Shift+L、Alt+点击、Ctrl+Alt+↑↓、行命令）/Tab 与左栏行拖拽排序（固定 Tab 约束）/工作区恢复/缩进折叠（Ctrl+Shift+[ / Ctrl+Shift+] / Ctrl+Alt+[ / Ctrl+Alt+]）/内建语言服务（文档符号索引、F12 转到定义、语义+词级补全、hover 符号信息、JSON/括号/Markdown 诊断状态栏徽标；Ctrl+Space 或输入标识符自动触发））；命名风格循环与大小写快捷键；JSON 工作区（智能解析 XML/YAML/TOML/JSON5/Properties/URL）；正则工作区（快速参考 85 条 + 模板 24 条）；视频转 GIF 解码（Windows Media Foundation）；图片工具 Ctrl+V 粘贴；WebP 有损质量参数；YAML 注释保留；XSD 校验；GZip 文件通道；工具级快捷键（Ctrl+Enter / Ctrl+L / Ctrl+Shift+C）；Windows 自动更新（下载 + minisign 验签 + 仅 NSIS 静默安装）与 HKCU 用户级文件关联；PDF 阅读器（68/32 分栏、多文档标签、元数据、逐页文本、连续多页虚拟化页面位图预览、50%–300% 缩放（工具条 / Ctrl / Cmd+滚轮）、翻页与导出全文、按范围提取页、合并多文件、AcroForm 表单填写、文本/便签/高亮/删除线标注、页面导出 PNG/JPEG）；Office 阅读器（多文档标签、Word 版式还原：标题/对齐/缩进/段间距/粗斜下划线删除线/字号颜色高亮/表格跨列底纹/嵌入图片 + docx 段落编辑另存；xlsx 列宽/跨列合并 + 单元格编辑导出；pptx 文本大纲）；Markdown 多文档标签/大纲（拖拽宽度与显隐持久化）/排版主题/强文本复制、front matter 属性卡片、白名单内联 HTML（b/i/s/code/a/br）；GitHub alerts、预览任务框点击回写源码。

## 已知限制（与 Tauri 版差异）

- PDF 为阅读器 + 轻编辑：68/32 可拖拽分栏（左侧查看器 + 右侧表单/标注/页面操作三区）、连续多页虚拟化阅读（只渲染可见页 ±1 屏并释放滚出页位图）、多文档标签（同路径复用刷新、关闭前保存/不保存/取消确认、合并全部标签、提取页/合并产物进入无路径新标签、每标签保留页码/缩放/标注/表单编辑态；关闭激活相邻标签）、50%–300% 缩放（工具条 / Ctrl / Cmd+滚轮）、导出全文与复制本页文本，支持按范围提取页、合并多文件另存、填写 AcroForm 表单、添加文本/便签/高亮/删除线标注，以及按范围把页面导出为 PNG/JPEG；单文件上限 100MB（与 Tauri `PDF_FILE_MAX_BYTES` 一致，读前校验并本地化超限提示）；不重排版式、签名域仅只读识别、不重建批注外观流。
- Office 为数据视图：多文档标签（同路径复用刷新、关闭激活相邻、每标签保留工作表/幻灯片索引与 xlsx 单元格编辑 / Word 编辑文本）；xlsx 表格可点击单元格编辑并导出为 xlsx 新文件（超过 2000 行 / 100 列的大表保持只读）；docx 按 `office_layout` 还原 Word 版式并支持段落/表格文本编辑另存为 `<原文件名>-edited.docx`（未修改段落保留原 run 格式）、xlsx 支持列宽/跨列与跨行合并整块绘制；pptx 为文本与嵌入图片；单文件上限 100MB（与 Tauri `OFFICE_FILE_MAX_BYTES` 一致）。
- Markdown 为源码 + 富预览（非 TipTap 所见即所得）：支持多文档标签（新建/切换/固定排序/中键与 × 关闭、右键菜单激活/固定/重命名/关闭、未保存三选与固定标签二选关闭确认、保存并关闭）、首次无草稿注入中英示例文档、路径面包屑栏、Tauri 同款状态栏（源码行列/预览章节、选区字数、字数汇总+阅读时间、真实编码、大小）、大纲导航、5 套排版主题、分屏/源码/预览切换、复制富文本与 HTML 源码、导出 Markdown/HTML、GFM 表格与单元格内联编辑、HTML 块内联编辑、任务列表、行内/行间公式（`$…$` / `$$…$$`）、Mermaid、本地图片与 `mdasset:` 图片粘贴/拖入（共享资产目录）、白名单内联 HTML（`b/strong/i/em/s/del/code/a[href]/br`）、GBK/UTF-16 等编码保真读写、外部修改冲突三选（覆盖/重载/磁盘快照）、文件与格式快捷键（`Ctrl+S/O/N/Shift+S/W`、`Ctrl+B/I/E`、`Ctrl+Alt+1/2`）；单文件上限 20MB（与 Tauri `EDITOR_FILE_MAX_BYTES` 一致）；不支持 WYSIWYG 富文本编辑、完整 HTML 块渲染、远程图片、脚注、打印与 PDF 导出。
- 代码编辑器已支持缩进折叠、括号配对高亮、括号配对着色、吸顶滚动、Minimap（画布绘制 + 点击/拖动滚动，>200k 字符自动关闭）与当前文档词级补全/hover（Ctrl+Space 或输入标识符自动触发）；内建语言服务已覆盖符号/定义/语义补全/诊断（不启动外部 LSP 进程）。
- 文件对比为只读 diff（编辑请切回各自 Tab）。
- 设置字段搜索命中会滚动并短暂高亮；工具内区块锚点仍只打开对应工具，不滚动到具体位置。
- 「检查更新」在 Windows 安装版走静默安装；非 Windows 仅提示前往 Releases 手动下载；安装版文件关联由 NSIS 自动登记，便携版需在关于页手动注册/撤销。
- 工具卡 hover 已实现 2px 上浮、阴影、左上光晕与图标 1.05 缩放；光晕用大模糊阴影近似 CSS `radial-gradient`。`backdrop-filter` 类背景模糊仍未实现（Windows 由 Mica 承担）。
- 框架锁版 `gpui-kit 1.1.0`（crates.io 最新版本），第 67 轮启用 GPUI Fast 后端（`gpui-fast 0.1.24`，`Cargo.lock` 同时锁定官方 `gpui 0.3.0`、无 `gpui-pre`）：`ratex-gpui` 使用本地补丁改接 `gpui-fast`；原官方 gpui 的 `gpui_platform_windows` 按需帧补丁已不在依赖图；Argus 的其余私有 GPUI 补丁（hover 原地填充、绘制期 `LiveTransform`、content zoom）未迁移，按 `CAP-UPSTREAM-01` 以缓存 region 重绘、淡入淡出/相对偏移替代；7 套预设主题与 5 档字号/字重可用。
- Tooltip 与菜单的互斥仍受 gpui-kit 组件库限制；本次未 fork 上游，避免维护整份 5MB 源码。
- 收藏/最近使用/调色板/字体存 `prefs.json`，并与 `config.json` 的 `tool_prefs.shell_ui` 带时间戳双向同步（最后写入者胜出）；`config.json`、`history.jsonl`、`.window-state.json` 共享。

## 验证

```bash
cd apps/desktop-gpui
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked

cd ../..
node scripts/check-gpui-tools.mjs
node scripts/check-gpui-ledger.mjs
node scripts/check-gpui-parity.mjs
node scripts/check-gpui-installer.mjs
node scripts/check-gpui-budgets.mjs --exe apps/desktop-gpui/target/release/qraft-gpui.exe
# Windows 安装器（本地先用 package-gpui-installer.ps1 -Makensis <path> 生成）：
# node scripts/check-gpui-budgets.mjs --exe ... --installer dist/Qraft-GPUI-<ver>-Windows-Amd64-Setup.exe

# Linux：xvfb-run -a bash scripts/gpui-smoke.sh apps/desktop-gpui/target/debug/qraft-gpui 3
# macOS：bash scripts/gpui-smoke.sh apps/desktop-gpui/target/debug/qraft-gpui 3
```
