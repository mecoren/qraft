# Rune 第 54 轮：N5/N6 收口、界面细节与 GPUI 关键对齐计划

> 2026-12-21 · 基线 `main @ 87256ae`（四壳评分重评合并后）
> 分支：`feat/rune-round53-n5-ui`
> 原则：每个大步骤完成后立即提交、`--no-ff` 合并 `main` 并推送；主分支始终保持可运行。

## 目标

1. 收口 Rune 第 53 轮 N5/N6：可访问性与输入语义、偏好导出 JSON、更新模态防误关、
   全局快捷键连发过滤；全量门禁、parity、截图矩阵、release/性能验证与评分刷新。
2. 主做 Rune 界面布局与样式细节优化，覆盖欢迎页、侧栏、设置、工具面板、文档工作区与浮层；
   功能继续向 Tauri 最完善口径靠拢。
3. 主做 GPUI 关键对齐：主题/个性化入口、可访问性语义与界面细节，跑通 GPUI 门禁与 parity。

## 节点

| 节点 | 范围 | 验收 |
| --- | --- | --- |
| S0 | 四壳 19 项评分重评落盘并合并 | 已通过：`87256ae`，脚本复算通过 |
| S1 | Rune N5：快捷键连发过滤、a11y role/label/current/expanded/selected/alert、偏好导出 JSON、更新下载/安装期间防误关 | `bash scripts/check.sh` 全绿（≥587 passed / 2 ignored）；parity 23/23；新增 UI/回归断言通过 |
| S2 | Rune 界面布局/样式细节：欢迎页/侧栏/设置/工具面板/文档工作区/浮层间距、对齐、窄宽、hover/selected/focus 细节 | 新增细节回归；截图场景非空并核对；`check.sh` 全绿 |
| S3 | Rune 功能完善：补齐剩余可落地的高价值交互与边界提示 | 单测/UI 断言通过；README 边界同步；不伪造未实现能力 |
| S4 | Rune N6：`check.sh` ×2、parity `--release --write`、截图矩阵、release 构建/便携校验或等价读数、3 轮性能；刷新评分报告/性能基线/验收记录 | 门禁全绿；`main == origin/main`；工作树干净 |
| S5 | GPUI：主题个性化入口、a11y 语义/键盘与界面细节优化；跑 fmt/clippy/test 与 parity | GPUI 门禁通过，parity 18/18 不回归 |
| S6 | 收尾：回填账本/文档，合并推送，验证主分支可运行 | `git status` 干净；`main == origin/main` |

## 边界

- 不改冻结的 Tauri 参考壳；不越界改 NSH / mobile-cmp / 上游 `.refs/rune`。
- 不伪造未闭环能力：Office 版式还原、完整 TipTap 生态、编辑器 LSP、签名/公证、NVDA/IME 真机仍按真实边界登记。
