# 第二十二轮实施计划（双壳数据互通与细节收口）

> 基线：`main` @ `21c97b1`（第二十一轮 + rune 收尾）· 日期：2026-12-12
> 口径：布局与目录以 Qraft Tauri 为基准，组件工艺与运行时性能以 Argus 为基准；
> Windows 本机是唯一可运行验证环境，macOS/Linux 以 CI 真编为验收。
> 前提：工作区已存在一批未提交的收口改动（跨壳偏好、Markdown 文件菜单、
> 设置锚点/校验、更新包类型、编辑器字号与缩进参考线）；本轮先把它编译、
> 测试并补齐遗漏，再走完整门禁与交付文档。

## 0. 本轮范围

| 轨道 | 内容 | 完成判据 |
| ---- | ---- | -------- |
| A. 跨壳偏好 | Tauri 把 localStorage 偏好导出到共享 `config.json` 的 `tool_prefs.shell_ui`；GPUI 首次启动无 `prefs.json` 时导入 | 两侧解析/回退单测；GPUI 不改写 Tauri 已发布数据 |
| B. 编辑器 | 工具内编辑器字号跟随设置页；缩进参考线开关真正生效；关闭窗口前冲刷工作区 | 全工具统一 `config::editor`；`cargo test` 覆盖 |
| C. Markdown | 标题栏「文件」菜单（新建/打开/保存/另存为/导出 HTML/关闭）、未保存关闭提示、原生 HTML 导出 | 菜单动作可触发；导出转义单测 |
| D. 搜索与设置 | 全局搜索命中设置字段后滚动到锚点并高亮；数值校验内联错误；命令面板特殊页不再误建工具 | 无头测试断言锚点偏移与路由 |
| E. 更新器 | 按安装包后缀识别 NSIS/MSI/dmg/deb/AppImage，仅 Windows + NSIS 自动安装 | 纯逻辑单测 |
| F. 对齐与发版 | 对齐度校验脚本（工具/生成物/版本/CI/台账）、计划与验收文档、46 工具冒烟与性能 | 脚本退出码 0；报告入库 |

## 1. 阶段与节点

### P1 收口在途改动（先绿再扩）

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P1-1 | 工具编辑器统一走 `config::editor`（字号 + 只读），补齐 PDF 阅读器遗漏 | `rg "Editor::new" src/ui/tools` 仅剩共享实现 |
| P1-2 | 清理无用 `Editor` 导入，检查新增代码行长与格式 | 直接 `rustfmt --check` 目标文件无新增违规 |
| P1-3 | `cargo check --locked` 通过 | 退出码 0 |

### P2 测试与质量门禁

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P2-1 | `cargo test --locked` 全量 | 0 failed |
| P2-2 | `cargo clippy --all-targets -- -D warnings` | 退出码 0 |
| P2-3 | `cargo fmt --check`；注意 `tool_views!` 宏内的工具文件不被 cargo fmt 遍历，逐文件用 rustfmt 复核新增段 | 退出码 0 |
| P2-4 | 前端：`pnpm prettier --check`、`lint`、`typecheck`、`test`（全量） | 全绿 |

### P3 双壳一致性校验机制

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P3-1 | 新增 `scripts/check-gpui-parity.mjs`：聚合工具注册表、生成物、版本单一来源、CI 三平台 job、台账覆盖 | 退出码 0，输出各分项 |
| P3-2 | 接入 CI `gpui-windows` 的生成物步骤与本地门禁命令 | workflow 语法正确 |
| P3-3 | 输出对齐报告 `prd/gpui-migration/42-parity-report.md`（本轮快照） | 报告与本轮实测一致 |

### P4 运行验收

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P4-1 | `cargo build --release` | 退出码 0 |
| P4-2 | 46 工具真实进程冒烟 ×2 | `TOTAL 46 FAIL 0` |
| P4-3 | 首帧/ RSS / 空闲 CPU 三轮（`scripts/gpui-perf.ps1`） | 首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% |

### P5 文档与提交

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P5-1 | 回填 `40-round22-completion-plan.md` / `41-round22-verification.md` / 台账 | 文档内容与实测一致 |
| P5-2 | 更新 `PORTABLE-README.md` 已知限制（跨壳偏好、Markdown 导出、更新包类型） | 与代码一致 |
| P5-3 | 按阶段提交（Conventional Commits + 中文描述），保持工作区可交付 | `git status` 仅剩预期文件 |

## 2. 明确边界（沿用已确认决策）

| 项 | 状态 |
| -- | ---- |
| PDF 页面渲染 / 表单 / 标注 | 不做（CAP-02 用户确认） |
| Office 版式还原 / 写回 | 不做（CAP-03 用户确认） |
| Markdown WYSIWYG / 行内公式 / 内联 HTML | 不做（CAP-04/05 决策）；行间 KaTeX 与 Mermaid 已实现 |
| 编辑器折叠 / Minimap / LSP | 不做（CAP-01g）；设置项禁用并标注「暂未生效」 |
| 非 Windows 自动安装 / 文件关联 | 随安装器批次；当前明确返回不支持 |
| macOS/Linux 真机运行 | 本机无法验证，以 CI 三个 job 为准 |

## 3. 风险

- 依赖缓存锁：本机多个 cargo 进程共享 `CARGO_HOME`，冷编译可能长时间等待包缓存锁；
  本轮统一用 `--offline` 与独立 target，避免网络与锁竞争扩大。
- 工具文件不在 `cargo fmt` 遍历范围（`tool_views!` 宏声明模块），CI 的 fmt 门禁
  覆盖不到这些文件；本轮只对改动段做直接 rustfmt 复核，不做全库重排。
- 跨壳偏好为单向导出（Tauri → GPUI），GPUI 侧修改暂不回写；文档如实登记。
