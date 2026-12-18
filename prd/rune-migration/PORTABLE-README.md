# Qraft Rune 便携版（Windows x64）

本目录是 Qraft 的 Rune + rune-kit 原生壳（`qraft-rune.exe`）：原生绘制、无 WebView、无遥测、无账号。它与 Tauri / GPUI 壳并行，数据目录独立，可随时删除回退。Release 同时提供 `Qraft-<ver>-Windows-Amd64-Rune-Setup.exe`（NSIS currentUser，带开始菜单/卸载/文件关联）；本便携版无需安装，二者共用同一数据目录。

## 运行要求

- Windows 10 / 11 x64；使用不透明 CPU-first 绘制（`CpuFirst::Only`，不依赖 GPU/DirectX 驱动）。
- 无需 WebView2、无需安装；未签名二进制首次启动可能被 SmartScreen 拦一次。
- 出网仅限「关于 → 检查更新」访问 GitHub Releases；其余功能全离线。

## 使用

1. 双击 `qraft-rune.exe`。
2. 文件关联 / 命令行：`qraft-rune.exe <文件路径>` 按扩展名打开 PDF / Office / Markdown / 文本编辑器；也可把文件拖进窗口。
3. 「关于 → 信息」可注册/移除当前用户的文件关联（只写 HKCU `OpenWithProgids`，不抢占默认打开方式）。

## 数据目录

`%APPDATA%\cn.wait.qraft.rune\`（与 Tauri `cn.wait.qraft`、GPUI `cn.wait.qraft.gpui` 隔离）：

- `prefs.json`：主题/强调色、字族字重字号、语言、收藏与最近使用、侧栏、窗口位置尺寸、快捷键、编辑器选项、文件夹工作区根与展开状态、Markdown 多文档工作区（`markdownWorkspace`）。
- `history.jsonl`：与 Tauri 同构的历史行（工具、输入/输出摘要、时间戳、耗时）。
- `regex-session.json`：正则工作区会话（防抖写盘）。

环境变量：

- `QRAFT_RUNE_DATA_DIR=<dir>`：覆盖数据目录（测试/便携隔离）。
- `QRAFT_RUNE_TIMING=1`：记录启动阶段耗时（release 写 `%TEMP%\qraft-rune-start.log`）。

## 本版能力

- 46 个工具：编解码、正则/JSON/XML/SQL/YAML/TOML、哈希/HMAC/AES/OTP、二维码、证书/公钥、图片/PNG/元数据/色盲、视频转 GIF、文本比较、列表比较、重复检测、文件夹分析、Cron/IP/时间戳/进制/颜色、JSON↔CSV、JSON 数组表格等。
- 壳层：自绘标题栏（可 popout）、侧栏实时搜索/收藏/右键排序/折叠轨、欢迎页 KPI 与分类网格、历史页、扩展页、命令面板、全局搜索（功能 + 文本行内命中与替换）。
- 浮层：设置（主题/字体/通用/工具/快捷键录制）、关于（更新日志、许可、组件、手动更新与安装、文件关联）、Toast、剪贴板建议条。
- 文本编辑器：多标签、打开列表 + 文件夹树（新建/重命名/删除/持久化）、行号槽、当前行高亮、多光标、行操作与注释、查找替换、外部修改提示、脏关闭确认、标签跨启动恢复；状态栏可切换文件编码（UTF-8/BOM、GB18030、Big5、Shift-JIS、EUC-KR、Windows-1252、UTF-16 LE/BE）、LF/CRLF、缩进与语言模式，并支持按编码重新打开/保存；超过 20MB 的文件以只读大文件视图打开（后台行索引 + 行窗口 + 搜索/转到行/复制，不整读进内存）。
- 文档：Markdown 多文档工作区（标签新建/切换/固定/重命名/关闭确认、大纲导航、源码·分屏·预览、五套预览主题、复制源码·富文本·HTML 源码、状态栏与跨启动持久化）+ 预览（Mermaid/KaTeX）、PDF 页面位图/文本/表单/标注/多标签/导出、Office（docx/xlsx/pptx）只读网格/文本与导出。
- 7 套主题（跟随系统/黑曜石/深海/暮光/翡翠夜/日光/自定义强调色）与 zh-CN / en-US 双语。

## 已知边界

- PDF 可填写表单并写入文本/便签/高亮/删除线标注；保存后标注成为页面内容（不可再编辑），
  不新增或删除表单域，字段外观由阅读器按 `NeedAppearances` 重建。
- Office 查看与 docx/xlsx 内容导出保留标题/段落/列表/表格/单元格，不还原原版式与样式细节。
- Markdown 内联 HTML 按白名单转 Markdown（`script/style/iframe` 连内容丢弃，
  `javascript:` 等危险 URL 拒绝），不是完整浏览器渲染。
- popout 与主窗口同进程实时同步（400ms 节流，最后编辑胜出）；超过 1 MB 的文本仍走关闭时快照回写。
- 视频转 GIF 依赖 Windows Media Foundation；非 Windows 返回明确错误。
- 更新器下载并 minisign 验签官方安装包（不替换本便携目录里的 `qraft-rune.exe`）。
- 本包只发布 Windows x64；macOS / Linux 未做发布验证，不提供资产。
- 本轮为避免新版 rune DX12 合成路径触发 AMD 驱动后台线程空转，主窗口与 popout 采用不透明 CPU-first 绘制（`CpuFirst::Only`），Windows 11 Mica 透明材质暂不启用。

## 校验与回退

```bash
cd apps/desktop-rune
bash scripts/check.sh
node ../../scripts/check-rune-parity.mjs --release
```

- 完整性：同目录 `.sha256` 为 zip 的 SHA-256（`certutil -hashfile <zip> SHA256` 对照）。
- 回退：删除本目录即可；`%APPDATA%\cn.wait.qraft.rune\` 不影响 Tauri/GPUI 数据。若偏好异常，删除该目录下的 `prefs.json` 后重启。
