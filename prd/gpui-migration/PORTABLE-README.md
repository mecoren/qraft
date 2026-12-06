# Qraft GPUI 便携版（Windows）

本目录是 Qraft 的原生 GPUI 壳（`qraft-gpui.exe`），与 Tauri 壳并行、数据互通，可随时回退。

## 运行要求

- Windows 10 / 11 x64（GPUI/DirectComposition）。
- 无需 WebView2；不联网（更新检查除外）。
- 与 Tauri 版共用 `%APPDATA%\cn.wait.qraft` 下的 `config.json`、`history.jsonl`、`file-history/`。

## 使用

1. 双击 `qraft-gpui.exe`。
2. 命令行/文件关联：`qraft-gpui.exe <文件路径>` 打开文本编辑器并载入该文件。
3. GPUI 专属状态在 `%APPDATA%\cn.wait.qraft`：
   - `prefs.json`：调色板、字体、收藏、最近使用、侧栏状态。
   - `editor-workspace.json`：编辑器 Tab/文件夹/未保存草稿（单 Tab 最多 20 万字符）。
   - `.window-state.json`：窗口位置与尺寸（与 Tauri 共用读写格式）。

## 回退

- 删除 `qraft-gpui.exe` 即回到 Tauri 版；`config.json` / `history.jsonl` 不会被改写为不兼容格式。
- 如 GPUI 偏好异常，可删除 `prefs.json` 与 `editor-workspace.json` 后重启（不会影响 Tauri 数据）。

## 本版已实现

43 个工具、标题栏/侧栏/欢迎页/扩展页/历史页、设置 5 分区、关于 4 分区、命令面板、全局搜索、剪贴板智能检测、popout 窗口、文本编辑器（左右卡片/多标签/固定/重开/多根文件树新建重命名删除/语法高亮/编码与 EOL/缩进/逐 Tab 换行/语言选择器/查找替换/位置历史/>20MB 大文件只读视图/本地历史与磁盘快照对比/文件对比/工作区恢复）、JSON 工作区、正则替换、视频转 GIF 解码、图片粘贴、YAML 注释保留、XSD 子集。

## 已知限制（与 Tauri 版差异）

- PDF / Office / Markdown 三个工具按既定范围未纳入 GPUI 壳，Tauri 壳继续提供。
- 代码编辑器未实现 Monaco 的多光标、代码折叠、Minimap、LSP 补全（既定降级）。
- Tab 栏 / 文件列表拖拽排序未实现；文件对比为只读 diff（编辑请切回各自 Tab）。
- 「检查更新」当前打开 GitHub Releases 页面，不自动下载安装。
- 便携版不写注册表，文件关联需由安装版或手动设置提供。

## 验证

```bash
cd src-tauri
cargo test -p qraft-gpui -p qraft-runtime -p qraft-core
cargo clippy -p qraft-gpui --all-targets -- -D warnings
node scripts/check-gpui-tools.mjs
node scripts/check-gpui-ledger.mjs --strict
```
