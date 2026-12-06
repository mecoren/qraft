# 证据采集与对照方法（GPUI 迁移）

本目录截图全部由固定流程采集，便于与 `baseline/` 的 Tauri 参考并排核对。

## 参考基准（Tauri 版）

`baseline/` 由 Vite dev server（`pnpm dev`，127.0.0.1:14200）在 ZCode 内置浏览器中以
**1216×800** 视口截取；窗口 chrome（标题栏/窗控）不包含在内，仅用于页面内容对照。
工具页基准为真实 React 界面；设置/关于/搜索/命令面板为真实弹层。

## GPUI 证据

`evidence/p1-*.png`、`p2-*.png`、`p3-*.png`、`p4-*.png`：

```powershell
# 需要先构建：CARGO_TARGET_DIR=C:/qraft-target cargo build -p qraft-gpui
pwsh -File C:\Users\wait\AppData\Local\Temp\qraft-capture.ps1 `
  -Out prd/gpui-migration/evidence/<name>.png `
  -Tool <toolId> -Overlay settings|about|search|palette `
  -Menu theme|font|general|tools|shortcuts -Section changelog|licenses|components `
  -Wait 3
```

脚本行为：`QRAFT_GPUI_THEME=light` 固定亮色；`MoveWindow` 固定 1200×800；
`PrintWindow(PW_RENDERFULLCONTENT)` 抓取窗口客户区。

`QRAFT_GPUI_PREFS` 可指向隔离的 `prefs.json`，避免证据采集改写真实偏好。

`evidence/p5-*.png`、`p6-*.png` 对应第二轮收口：JSON 多标签/树/JSONPath、正则替换、
文本编辑器侧栏/文件树/关闭确认、XSD 子集校验、视频真实解码与 GIF 编码结果。

## 环境变量（开发/证据）

| 变量 | 作用 |
| ---- | ---- |
| `QRAFT_GPUI_THEME` | `light` / `dark` 覆盖主题 |
| `QRAFT_GPUI_PALETTE` | 覆盖调色板 id |
| `QRAFT_GPUI_TOOL` | 启动即打开指定工具 |
| `QRAFT_GPUI_OVERLAY` | 启动即打开 `settings` / `about` / `search` / `palette` |
| `QRAFT_GPUI_SETTINGS_MENU` | 设置页初始分区 |
| `QRAFT_GPUI_ABOUT_SECTION` | 关于页初始分区 |
| `QRAFT_GPUI_SEARCH_MODE` | 全局搜索初始模式 `text` |
| `QRAFT_GPUI_PREFS` | `prefs.json` 路径覆盖（隔离测试） |
| `QRAFT_GPUI_JSON_TREE` | JSON 格式化器启动即开树视图（证据） |
| `QRAFT_GPUI_JSON_PATH` | JSON 格式化器启动即开 JSONPath（证据） |
| `QRAFT_GPUI_REGEX_REPLACE` | 正则测试器启动即开替换模式（证据） |
| `QRAFT_GPUI_EDITOR_FOLDER` | 文本编辑器启动即打开文件夹树（证据） |
| `QRAFT_GPUI_VIDEO_SAMPLE` | 视频转 GIF 启动即载入样本视频（证据） |
| `QRAFT_GPUI_VIDEO_ENCODE` | 载入后自动编码 GIF（证据） |
| `QRAFT_GPUI_PASTE_IMAGE` | 启动即从剪贴板粘贴图片（证据） |
| `QRAFT_GPUI_CHECK_UPDATE` | 启动即发起更新检查（关于页显示检查中/失败态） |

## 第三轮证据（2026-12-06）

- `p0-{base64,json,textcompare}.png`：工具动作收敛到面板标题栏后的主路径。
- `p2-editor-open/external/restored.png`：编辑器打开文件、外部修改提示条、重启恢复工作区。
- `p4-about-update*.png`：关于页更新检查（检查中 → 不可达失败态）。
- `p4-large-100k*.png`：release 打开 10 万行 / 3.99MB 文本；`-reuse` 验证同路径只保留一个 Tab。
- `performance-gpui.md`：release 启动、RSS、空闲 CPU 与 10 万行文件实测。

## 第五轮证据（2026-12-07）

- `r5-text-compare.png`：文本比较多文档 Tab、F7 / 上一处下一处、只看差异开关、
  交换 + 导出 `.patch`、双输入与对齐结果状态栏。
- `r5-folder-analyzer.png`：scan/search/file 三段模式、文件夹选择、运行禁用态、
  隐藏文件 / 文本行数开关。
- `r5-json-formatter.png`：JSON 历史入口、缩进 Select、文本/树/JSONPath 视图与
  发送到/复制动作。
- `r5-settings-font.png`：设置浮层与字体页（字体列表首次打开设置页时才枚举）。

采集命令（release）：

```powershell
$env:QRAFT_APP_IDENTIFIER='cn.wait.qraft.r5.shots'
$env:QRAFT_GPUI_THEME='light'
$env:QRAFT_GPUI_PREFS='C:/qraft-capture/r5-shots-prefs.json'
$env:QRAFT_GPUI_TOOL='text_compare'   # 或 folder_analyzer / json_formatter
$env:QRAFT_GPUI_SETTINGS_MENU='font'  # 设置浮层时固定字体页
pwsh -File scripts/gpui-capture.ps1 -Out prd/gpui-migration/evidence/<name>.png
```
