# Rune 第 46 轮 UI/布局细节优化与四壳门禁补齐（2026-12-19）

## 目标

按四壳对比计划表推进本地可落地项，重点对 `apps/desktop-rune` 做大量界面布局与样式细节优化；每个大步骤独立提交、合并 `main` 并推送，保持主分支可运行。

## 改动批次

| 批次 | 内容 |
| --- | --- |
| 1 | 窄高窗口工具配置栏：配置区上限 + 内部滚动 + 会话内折叠、折叠后主区扩容、配置说明截断提示、路径截断提示、配置栏折叠文案、布局单元测试 |
| 2 | 壳层导航：欢迎页按动画中的实际侧栏宽度计算列数（防折叠期间列数突跳）、侧栏搜索空态图标与提示、折叠轨头部对齐、历史清空二段确认（与设置页同口径）、长文本截断提示、侧栏/历史 hover 动效统一 |
| 3 | 文档工作区：Office 工具条窄宽换行、PDF/Office/Markdown 全部面板滚动条统一主题样式、提示条换行、标题截断提示、工具栏按钮按压/悬浮动效一致性 |
| 4 | 工具页与搜索：配置标签截断提示、JSON 多文档标签横向滚动、标签/批量队列/修复报告/文件路径截断提示、关闭按钮按压态、搜索结果与分页控件反馈统一 |
| 5 | 编辑器可访问性：编辑器标签/路径提示、外部修改横幅与查找替换按钮的键盘可达性、Find 选项语义按钮化、更新弹窗动作动效 |
| 6 | 对标报告：`scripts/three-shell-parity-report.mjs` 增加 NSH 工具列与四壳口径 |
| 7 | 评分自动化：新增 `scripts/four-shell-scorecard.mjs`（19 项权重/原始分/折算/维度/总分，内置 100 分制校验） |

## 验证

- Rune `bash scripts/check.sh`：fmt/clippy 通过，`523 passed / 0 failed / 2 ignored`（复跑两遍）。
- 无头截图：33 张（1200×800 22 场景、900×640 8 场景、720×480 4 场景）全部非空，抽查 Base64 / Office / Markdown / Editor / 历史 / 搜索 / 命令面板布局。
- 静态门禁：`check-gpui-parity` 18/18；`check-rune-parity --release` 23/23；`check-nsh-parity` 10/11（仅本机 nsh CLI 0.10.0 环境项）；`check-three-shell-external` PASS 0 / BLOCKED 13 与声明一致。
- `three-shell-parity-report.mjs` 临时输出通过：四壳 46/46（Tauri/GPUI/Rune/NSH）。
- `four-shell-scorecard.mjs` 输出与评分基线一致：Tauri 88.55 / GPUI 82.20 / Rune 83.35 / NSH 71.20。

## 本轮边界（未实施项）

以下依赖外部环境或大版本演进，未在本轮伪装完成：

- NSH 发行闭环（安装器产物冒烟、SBOM、更新下载/验签/安装）；
- 本机 nsh CLI 固定 0.10.1（当前全局为 0.10.0 nightly，CI 已固定）；
- GPUI 冷启动优化与空载四壳同协议性能复测；
- Rune 上游 `CodeEditor` 绘制钩子（Minimap/吸顶/参考线/补全）与 LSP；
- NSH 大文件流式、长尾编辑器能力；
- NVDA / IME 真机、macOS / Linux 真机、Windows 代码签名与 macOS 公证。
