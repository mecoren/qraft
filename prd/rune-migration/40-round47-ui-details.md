# Rune 第 47 轮：界面布局与样式细节优化计划

> 2026-12-19 · 基线 `main @ eebf9c1` · 范围为 `apps/desktop-rune` 本地可落地的界面布局/样式/交互细节；
> 外部依赖与上游能力缺口只登记、不伪装完成。每个批次独立提交，合并 `main` 后推送远程。

## 目标

按四壳对比计划表继续推进 Rune 的界面布局与样式细节，重点收口第 46 轮后剩余的浮层交互、设置页信息架构、
独立页面框架与编辑器大文件视图的视觉/可用性缺口，保持主分支始终可运行。

## Oracle

1. 五个批次全部落地，每批独立提交并 `--no-ff` 合并 `main` 后推送 `origin/main`。
2. `bash scripts/check.sh` ×2 全绿（fmt/clippy/test），最终测试数不低于第 46 轮的 524 passed / 2 ignored。
3. `node ../../scripts/check-rune-parity.mjs --release` 23/23 通过。
4. 无头截图覆盖既有 52 场景 × 1200×800 与关键窄宽尺寸，全部非空；本轮改动涉及场景（updated 浮层、设置工具区、扩展页、历史页、大文件只读、Toast）逐张核对。
5. 文档/账本/验收记录同步，工作区干净，`main` 与 `origin/main` 同步。

## 批次与验收

| 批次 | 范围 | 主要改动 | 验收 |
| --- | --- | --- | --- |
| 1 | 浮层与对话框交互统一 | `update_modal.rs` 更新说明滚动条/ Releases 动作反馈；`tree_dialog.rs` 主/次按钮 hover/press/motion 与关闭按钮按压；`editor_history.rs` 列表内边距、空态图标、按钮反馈与关闭按钮按压；`editor_close.rs` 动作/关闭按钮反馈；`toast.rs` 语义 role/label 与换行保护 | `check.sh` 通过；无头截图 `update`/`toast`/编辑器历史/树对话框用例渲染通过 |
| 2 | 设置页工具区信息架构 | `settings.rs` 工具设置重排为「收藏 → 最近使用 → 跨壳导入 → 文本编辑器 → 所有工具」；所有工具改两列网格并移除嵌套滚动；收藏/最近空态、计数胶囊、星标/导入/重置按钮反馈统一 | `check.sh` 通过；`settings-tools` 截图核对单滚动与两列网格；新增无头渲染断言 |
| 3 | 扩展页与独立页框架 | `extensions.rs` 固定 68px 页头 + 底部边框；内容区居中 max_w 768；内置扩展卡片头图标/计数、分类行计数胶囊；第三方卡片卡面/规划中徽标/图标盒 | `check.sh` 通过；`extensions` 截图核对宽/窄尺寸；新增无头渲染断言 |
| 4 | 大文件只读视图与编辑器细节 | `editor_large.rs` 动作按钮 hover/press/motion/禁用态、搜索区分大小写按钮反馈、命中列表滚动条与行反馈、底部跳转控件对齐、大文件行 hover 主题化 | `check.sh` 通过；`editor-large`/`large` 截图核对；新增/更新渲染断言 |
| 5 | 收尾验证与文档 | 全量 `check.sh` ×2、parity、无头 52 场景×1200×800 + 关键窄宽截图非空；回填验收记录/账本/README 口径（如涉及） | 全部门禁退出 0；截图非空；工作区干净；main 与远端同步 |

## 边界（不做）

- 不恢复 7 套主题/自定义强调色/UI 字号缩放（Linear 三态为当前产品决策；仅优化现有主题下细节）。
- 不改 Tauri 参考壳、不改 GPUI/NSH。
- 不实现 Rune 上游 `CodeEditor` 绘制钩子（Minimap/吸顶/参考线/补全）、LSP、Office 版式、Markdown WYSIWYG。
- 不处理 NVDA/IME 真机、签名/公证、跨平台实机、NSH 发行闭环等领域外阻断项。
