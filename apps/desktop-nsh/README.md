# Qraft · desktop-nsh

Qraft 的第四原生桌面壳：基于 **Native Shell (nsh) 0.10.0** 与 **nsh Kit**
（`nsh-core 0.10.0` + `nsh-base 0.10.0`，启用 `editor` / `highlight` / `math`）
的 Windows 桌面实现，无 WebView、无 JS 运行时、单进程；布局对齐 Qraft Tauri /
GPUI，组件工艺、动效与运行时质量以本机 Argus 为基准。

## 构建与运行

```bash
cd apps/desktop-nsh
cargo build --release --locked
./target/release/qraft-nsh.exe
```

开发构建与自检：

```bash
cd apps/desktop-nsh
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
./target/debug/qraft-nsh.exe --smoke           # 目录 / 后端摘要
./target/debug/qraft-nsh.exe --smoke-tools     # 46 工具样例执行，FAIL 0
./target/debug/qraft-nsh.exe --list-tools      # 46 个 toolId
./target/debug/qraft-nsh.exe --version
```

开发 / 验证钩子：

```powershell
$env:QRAFT_NSH_ROUTE = "settings"   # settings / about / palette / search / history / extensions / update / toolId
$env:QRAFT_NSH_SAMPLE = "1"         # 当前工具填入样例并执行一次
$env:QRAFT_NSH_POPOUT = "base64_codec"  # 以独立窗口打开工具（popout）
$env:QRAFT_NSH_PREFS = "D:\tmp\prefs.json"       # 隔离偏好文件
$env:QRAFT_NSH_CONFIG = "D:\tmp\config.json"     # 隔离 config.json
$env:QRAFT_NSH_WORKSPACE = "D:\tmp\workspace.json" # 隔离编辑器工作区
$env:QRAFT_APP_IDENTIFIER = "cn.wait.qraft.dev"    # 隔离数据目录（与安装版隔离）
./target/debug/qraft-nsh.exe [file]  # 文件关联 / --open <path>
```

## 功能

- **壳层**：32 px 自绘标题栏 + 原生窗控；224/56 px 侧栏（所有工具 / 文本编辑器 /
  收藏 / 8 分类 / 搜索 / 管理扩展 / 设置 / 关于）；欢迎页 Hero + 4 KPI + 最近 /
  收藏 / 分类工具卡网格；命令面板（Ctrl+K / Ctrl+P）、全局搜索（Ctrl+Shift+F）、
  设置（880×600，4 分节，界面缩放档位、文件关联注册/撤销）、关于、扩展页、历史页、
  更新弹窗（GitHub Releases `latest.json` 白名单）、Toast；工具页支持独立窗口
  popout（nsh 0.10 `open_window`）。
- **原生文件交互**（nsh 0.10）：系统打开 / 保存 / 文件夹对话框（`pick_paths` /
  `pick_save_path`）、窗口拖放（`on_file_drop` + `file:` URI 解码）、按扩展名路由到
  默认工具（与 GPUI 40 扩展名文件关联一致，HKCU 可撤销 + NSIS 安装器注册）。
- **46 工具**：与 Tauri/GPUI 同一 `toolId` 目录，统一配置栏 + 左右分栏输入/输出；
  后端 10 工具直连 `qraft-core` 执行器，其余与 GPUI/Rune 共享纯逻辑单一源；
  通用面板支持「样例」「选择文件 / 文件夹」「保存结果」与图片预览（图像转换 / PNG
  压缩 / 色盲模拟）。
- **专用文档工作区**：
  - **文本编辑器**：多标签、打开编辑器侧栏（可拖拽宽度、跨重启持久化到
    `editor-workspace.json`，与 GPUI 同格式）、nsh-base 语法高亮 Editor、查找替换、
    软换行、字号档位、行/列/选区状态栏、脏关闭三选、Ctrl+S / Ctrl+O。
  - **Markdown**：多标签、源码 / 分屏 / 预览、大纲联动、5 套排版主题、nsh-base
    TextView 原生 Markdown / GFM 表格 / KaTeX 公式（`math`）、Mermaid 围栏 → 原生
    SVG、复制/导出 HTML、导出 Markdown、`tool_prefs.markdown_preview_docs_v1` /
    `markdown_editor_ui_v1` 与 GPUI 同 key 持久化。
  - **PDF**：多标签、hayro 纯 Rust 页面栅格化（后台 Tokio 任务 + 位图缓存）、
    50–300% 缩放 / 适合宽度 / 翻页、文本视图、AcroForm 表单读写、文本/便签/高亮/
    删除线叠加标注、页码范围提取、多文件合并、当前页 PNG 导出、全文复制/导出。
  - **Office**：多标签、docx/docm 段落编辑与写回、xlsx/xlsm/xlsb/ods 工作表网格
    与单元格编辑、xlsx 导出、当前表 CSV、pptx 大纲、文本复制/导出、旧格式提示。
- **主题 / 动效**：7 套 Qraft 调色板 + 自定义强调色 + 明暗/系统；减少动效开关
  联动系统 `reduce_motion()` 与全部过渡时长；7 套色板 + 中英双语（2342 键 + 431
  条 nsh 补充文案）。
- **数据**：复用 `%APPDATA%\cn.wait.qraft` 下 `config.json` / `history.jsonl` /
  `.window-state.json`；偏好复用 GPUI `prefs.json`（与
  `config.json.tool_prefs.shell_ui` 双向同步）；nsh 专属偏好落在
  `config.json.tool_prefs.nsh_ui`；编辑器工作区与 GPUI 共用
  `data_dir/editor-workspace.json`（只合并更新本壳字段，保留其它字段）。
- **平台**：单实例、窗口尺寸/位置/最大化记忆（共享格式）、`--fps` / `NSH_FPS`
  帧统计、界面缩放（`set_font_scale`）、本地优先无遥测。

## 验证与发版

- 静态/对齐门禁：`node scripts/check-nsh-parity.mjs`（10 项）
- 本地打包：`node apps/desktop-nsh/scripts/package-windows.mjs --skip-build`
- CI：`.github/workflows/ci-nsh.yml`；发布：`.github/workflows/release-nsh.yml`
- 发布流程：`prd/nsh-migration/01-release-process.md`
- 对齐与边界：`prd/nsh-migration/02-alignment-report.md`

## 已登记边界

- 仅 Windows（`nsh-platform-windows 0.10.0`）；Linux/macOS 后端需对应平台 runner 验收。
- 安装器未签名；不消费系统默认打开方式（仅 OpenWith 注册，可撤销）。
- 编辑器不含 LSP 语义补全 / Monaco / Minimap；Markdown 预览为受限 Markdown
  （非 WYSIWYG 富文本编辑）；PDF 为单页翻转查看（未做连续页虚拟化），表单写回不重建
  外观流，批注为增量内容流；Office 不还原版式（docx 段落写回、xlsx 单元格编辑导出、
  pptx 大纲）；视频转 GIF 依赖 Windows Media Foundation。
