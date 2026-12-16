# Qraft · desktop-nsh

Qraft 的第四原生桌面壳：基于 **Native Shell (nsh) 0.9.0** 与 **nsh Kit**
（`nsh-core 0.9.0` + `nsh-base 0.9.0`）的 Windows 桌面实现，无 WebView、无 JS
运行时、单进程；布局对齐 Qraft Tauri / GPUI，组件工艺、动效与运行时质量以本机
Argus 为基准。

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

截图 / 性能脚本可用环境变量直达路由：

```powershell
$env:QRAFT_NSH_ROUTE = "settings"      # 或 toolId / about / palette / search / history / extensions
$env:QRAFT_NSH_SAMPLE = "1"            # 当前工具填入样例并执行一次
$env:QRAFT_NSH_PREFS = "D:\tmp\prefs.json"   # 隔离偏好文件
./target/debug/qraft-nsh.exe
```

## 功能

- **壳层**：32 px 自绘标题栏 + 原生窗控；224/56 px 侧栏（所有工具 / 文本编辑器 /
  收藏 / 8 分类 / 搜索 / 管理扩展 / 设置 / 关于）；欢迎页 Hero + 4 KPI + 最近 /
  收藏 / 分类工具卡网格；命令面板（Ctrl+K / Ctrl+P）、全局搜索（Ctrl+Shift+F）、
  设置（880×600，4 分节）、关于、扩展页、历史页、Toast。
- **46 工具**：与 Tauri/GPUI 同一 `toolId` 目录，统一配置栏 + 左右分栏输入/输出；
  后端 10 工具直连 `qraft-core` 执行器，其余与 GPUI/Rune 共享纯逻辑单一源。
- **主题**：7 套 Qraft 调色板（跟随系统 / 曜石黑 / 深海蓝 / 暮光紫 / 翡翠夜 /
  日间 / 自定义）+ 自定义强调色；中英双语（2342 键 + nsh 补充文案）。
- **数据**：复用 `%APPDATA%\cn.wait.qraft` 下 `config.json` / `history.jsonl` /
  `.window-state.json`；偏好复用 GPUI `prefs.json`（与 `config.json.tool_prefs.shell_ui`
  双向同步）；nsh 专属偏好落在 `config.json.tool_prefs.nsh_ui`。
- **平台**：单实例、窗口尺寸/最大化记忆（共享格式）、`--fps` / `NSH_FPS` 帧统计、
  更新检查（仅 GitHub Releases `latest.json` 白名单）、本地优先无遥测。

## 验证与发版

- 静态/对齐门禁：`node scripts/check-nsh-parity.mjs`
- 本地打包：`node apps/desktop-nsh/scripts/package-windows.mjs --skip-build`
- CI：`.github/workflows/ci-nsh.yml`；发布：`.github/workflows/release-nsh.yml`
- 发布流程：`prd/nsh-migration/01-release-process.md`
- 对齐与边界：`prd/nsh-migration/02-alignment-report.md`

## 已登记边界

- 仅 Windows（`nsh-platform-windows` 0.9.0）；Linux/macOS 后端需对应平台 runner 验收。
- 安装器未签名；不注册文件关联（nsh 壳尚未消费文件打开参数）。
- 编辑器为统一输入面板，不含 Tauri 的 Monaco LSP/Minimap；Markdown 输出完整
  HTML 导出而非 WYSIWYG；PDF/Office 支持读取与 PDF 页提取/合并，Office 不还原版式。
- 视频转 GIF 在 Windows 上通过系统 Media Foundation 解码 + 内置 GIF 编码器；同时
  支持 GIF 输入重编码。
