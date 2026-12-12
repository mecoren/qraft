# Qraft GPUI 便携版

本目录是 Qraft 的原生 GPUI 壳（`qraft-gpui` / `qraft-gpui.exe`），与 Tauri 壳并行、数据互通，可随时回退。

## 运行要求

- Windows 10 / 11 x64 / arm64（GPUI/DirectComposition）。
- Linux x64 / arm64（X11 或 Wayland，需 fontconfig）；macOS 12+（Apple Silicon / Intel）。
- 无需 WebView2；不联网（更新检查除外）。
- 与 Tauri 版共用同一数据目录下的 `config.json`、`history.jsonl`、`file-history/`：
  - Windows：`%APPDATA%\cn.wait.qraft`
  - macOS：`~/Library/Application Support/cn.wait.qraft`
  - Linux：`$XDG_CONFIG_HOME/cn.wait.qraft`（缺省 `~/.config/cn.wait.qraft`）与 `$XDG_DATA_HOME/cn.wait.qraft`

## 使用

1. 运行 `qraft-gpui.exe`（Windows）或 `qraft-gpui`（Linux/macOS）。
2. 命令行/文件关联：`qraft-gpui <文件路径>` 打开文本编辑器并载入该文件。
3. GPUI 专属状态在数据目录：
   - `prefs.json`：调色板、字体、收藏、最近使用、侧栏状态。
   - `editor-workspace.json`：编辑器 Tab/文件夹/未保存草稿（单 Tab 最多 20 万字符）。
   - `.window-state.json`：窗口位置与尺寸（与 Tauri 共用读写格式）。

## 发布资产（GitHub Releases）

每个 tag 除 Tauri 安装包外，还附带 GPUI 原生壳归档（文件平铺，解压即用）：

| 平台 | 资产名 |
| ---- | ------ |
| Windows x64 / arm64 | `Qraft-GPUI-<ver>-Windows-Amd64.zip` / `Qraft-GPUI-<ver>-Windows-Arm64.zip` |
| Linux x64 / arm64 | `Qraft-GPUI-<ver>-Linux-x86_64.tar.gz` / `Qraft-GPUI-<ver>-Linux-aarch64.tar.gz` |
| macOS arm64 / x64 | `Qraft-GPUI-<ver>-macOS-arm64.zip` / `Qraft-GPUI-<ver>-macOS-x64.zip` |
| 校验和 | `Qraft-GPUI-<ver>-SHA256SUMS.txt` |

- GPUI 归档由 `release.yml` 的 `gpui` job 构建，`publish-extras` 追加到同一 Release；不进入 `latest.json` 自动更新清单。
- Linux / macOS 归档由 CI 真编与 `cargo test`，本机仅验证 Windows；非 Windows 运行问题请附系统信息反馈。
- 校验：`sha256sum -c Qraft-GPUI-<ver>-SHA256SUMS.txt`（Windows 可用 `Get-FileHash -Algorithm SHA256` 对照）。

## 回退

- 删除 GPUI 可执行文件即回到 Tauri 版；`config.json` / `history.jsonl` 不会被改写为不兼容格式。
- 如 GPUI 偏好异常，可删除 `prefs.json` 与 `editor-workspace.json` 后重启（不会影响 Tauri 数据）。
- 发布回滚沿用 `prd/14-build-and-distribution.md`：用上一版本 `latest.json` 覆盖并撤回新版本 Release；GPUI 归档随 Release 一起回退。

## 本版已实现

46 个工具；标题栏（含文件/视图菜单快捷键提示、Markdown 文件菜单与 HTML 导出）/侧栏/欢迎页/扩展页/历史页；设置 5 分区（主题含 Custom 实时取色器、字体、通用、工具设置含字号/缩进参考线/命名风格启用与排序、快捷键）；关于 4 分区与更新说明卡片；命令面板（工具图标、动作过滤）；全局搜索（功能 + 文本双模式：默认文本、按文件分组、逐文件替换、加载更多、大小写/整词/正则/替换）；功能索引覆盖工具区块/设置字段/页面（设置字段命中滚动并短暂高亮）；剪贴板智能检测；popout 窗口；文本编辑器（左右卡片/多标签/固定/重开/多根文件树新建重命名删除/语法高亮/编码与 EOL/缩进/逐 Tab 换行/语言选择器/查找替换/历史快照（清空二次确认）/位置历史/>20MB 大文件只读视图/文件对比/F7 差异导航/多光标（Ctrl+D、Ctrl+Shift+L、Alt+点击、Ctrl+Alt+↑↓、行命令）/Tab 拖拽排序/工作区恢复）；命名风格循环与大小写快捷键；JSON 工作区（智能解析 XML/YAML/TOML/JSON5/Properties/URL）；正则工作区（快速参考 85 条 + 模板 24 条）；视频转 GIF 解码（Windows Media Foundation）；图片工具 Ctrl+V 粘贴；WebP 有损质量参数；YAML 注释保留；XSD 校验；GZip 文件通道；工具级快捷键（Ctrl+Enter / Ctrl+L / Ctrl+Shift+C）；Windows 自动更新（下载 + minisign 验签 + 仅 NSIS 静默安装）与 HKCU 用户级文件关联。

## 已知限制（与 Tauri 版差异）

- PDF 为只读文本阅读器：仅元数据、逐页文本、翻页与导出全文；不渲染页面位图、不支持表单/批注/合并拆分/页面编辑，单文档。
- Office 为只读数据视图：xlsx 表格、docx 段落/表格文本、pptx 文本大纲；不还原版式、不写回原文件，单文档。
- Markdown 为源码 + 受限预览：支持 GFM 表格、任务列表、行间公式、Mermaid、导出独立 HTML；不支持 WYSIWYG、行内公式、内联 HTML、图片渲染/粘贴、脚注、PDF 导出、多文档。
- 代码编辑器未实现代码折叠、Minimap、括号配对着色、吸顶滚动与 Monaco 内置补全/hover；设置页对应开关已禁用并标注「暂未生效」。
- 文件对比为只读 diff（编辑请切回各自 Tab）。
- 设置字段搜索命中会滚动并短暂高亮；工具内区块锚点仍只打开对应工具，不滚动到具体位置。
- 「检查更新」在 Windows 安装版走静默安装；非 Windows 仅提示前往 Releases 手动下载；便携版文件关联需在关于页手动注册/撤销。
- 工具卡 hover 有 2px 上浮与阴影，但无 CSS radial 光晕与图标缩放（GPUI 无对应原语）；Tooltip 与菜单互斥受组件库限制。
- 收藏/最近使用/调色板/字体存 `prefs.json`；Tauri 启动时会把当前值写入 `config.json` 的 `tool_prefs.shell_ui`，GPUI 首次启动自动导入；GPUI 侧修改暂不回写 Tauri。`config.json`、`history.jsonl`、`.window-state.json` 共享。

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
```
