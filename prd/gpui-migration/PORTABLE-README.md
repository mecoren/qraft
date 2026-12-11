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

43 个工具；标题栏（含文件/视图菜单快捷键提示）/侧栏/欢迎页/扩展页/历史页；设置 5 分区（主题含 Custom 实时取色器、字体、通用、工具设置含命名风格启用与排序、快捷键）；关于 4 分区与更新说明卡片；命令面板（工具图标、动作过滤）；全局搜索（功能 + 文本双模式：默认文本、按文件分组、逐文件替换、加载更多、大小写/整词/正则/替换）；功能索引覆盖工具区块/设置字段/页面；剪贴板智能检测；popout 窗口；文本编辑器（左右卡片/多标签/固定/重开/多根文件树新建重命名删除/语法高亮/编码与 EOL/缩进/逐 Tab 换行/语言选择器/查找替换/历史快照（清空二次确认）/位置历史/>20MB 大文件只读视图/文件对比/F7 差异导航/工作区恢复）；命名风格循环与大小写快捷键；JSON 工作区（智能解析 XML/YAML/TOML/JSON5/Properties/URL）；正则工作区（快速参考 85 条 + 模板 24 条）；视频转 GIF 解码；图片工具 Ctrl+V 粘贴；YAML 注释保留；XSD 子集；GZip 文件通道；工具级快捷键（Ctrl+Enter / Ctrl+L / Ctrl+Shift+C）。

## 已知限制（与 Tauri 版差异）

- PDF / Office / Markdown 三个工具按既定范围未纳入 GPUI 壳，Tauri 壳继续提供。
- 代码编辑器未实现 Monaco 的多光标、代码折叠、Minimap、LSP 补全（既定降级）。
- Tab 栏 / 文件列表拖拽排序未实现；文件对比为只读 diff（编辑请切回各自 Tab）。
- 工具/设置搜索命中后打开目标工具或设置分区，但不滚动高亮到具体锚点。
- 「检查更新」显示版本与更新说明，安装按钮走「前往 GitHub 下载整包」（GPUI 壳不做无签名自动安装）。
- 便携版不写注册表，文件关联需由安装版或手动设置提供。
- 工具卡 hover 有 2px 上浮与阴影，但无 CSS radial 光晕与图标缩放（GPUI 无对应原语）。
- WebP 质量不可调（`image` 0.12 仅无损 VP8L）；Tooltip 与菜单互斥受组件库限制。

## 验证

```bash
cd apps/desktop/src-tauri
cargo test -p qraft-gpui -p qraft-runtime -p qraft-core
cargo clippy -p qraft-gpui --all-targets -- -D warnings
node scripts/check-gpui-tools.mjs
node scripts/check-gpui-ledger.mjs --strict
```
