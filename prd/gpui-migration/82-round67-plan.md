# GPUI 第 67 轮：编辑器组件落地与端到端三阶段交付计划（2026-12-25）

> 目标：在 `apps/desktop-gpui` 完成可复用编辑器组件（`qraft-editor` / `qraft-editor-gpui`）与
> 多工具标签/查找替换能力的功能对齐、UI 收口与性能优化，逐阶段提交、合并 `main` 并推送
> `origin/main`，保持主分支始终可编译、可测试、可运行。
>
> Oracle：crates.io 最新 `gpui-kit = 1.1.0` / `gpui-fast = 0.1.24` / `gpui = 0.3.0` 锁定且实际启用
> `gpui-fast` 后端；`cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、
> `cargo test --locked`（GPUI ×2、根 workspace）全绿；`check-gpui-parity.mjs` 20/20、i18n 0 违规、
> capability ledger 通过；每阶段原子提交合并 `main` 并推送；最终 debug/release 可编译运行。

## 0. 基线核对

| 项 | 结果 |
| --- | --- |
| 分支同步 | `git fetch origin --prune`：本地 `main` 与 `origin/main` 均为 `b838c1b`（0 ahead / 0 behind），远端仅 `origin/main`，无其他可合并分支 |
| 版本栈 | crates.io 最新：`gpui-kit 1.1.0`、`gpui-fast 0.1.24`、`gpui 0.3.0`；`gpui-kit` 通过 `default-features = false` + `features = ["gpui-fast", ...]` 启用 GPUI Fast 后端，`Cargo.lock` 无 `gpui-pre`；上游 GitHub HEAD 较 tag 有未发布提交（不改变已发布版本锁定） |
| 在制改动 | 工作区已有未提交的编辑器组件重构（24 修改 + 3 新增：`tabs.rs` / `replace.rs` / `sanitize.rs`），`cargo check --locked` 通过；纳入本轮阶段一完成与验收 |
| 基线测试 | `cargo test -p qraft-editor --locked` 83 passed；`apps/desktop-gpui` `cargo test --locked` 711 passed；根 workspace fmt/clippy 通过 |
| 基线门禁 | `check-gpui-tools` 46/46、i18n zh/en 2354 键一致、capability ledger 102/4/0=3.8%；`check-gpui-parity` 18/20，两项失败为后端切换/共享标签后的过期契约（见 F1.2） |
| 已知缺陷 | ① parity 仍要求旧 `gpui_platform_windows` 补丁与 `ratex` 官方 gpui 锁版；② parity 要求 `pdf_editor.rs` 内联 `MouseButton::Middle`，中键关闭已下沉 `EditorTab`；③ 非文本编辑器内置查找标签硬编码英文；④ 共享 `EditorTab` 未保留旧关闭按钮键盘焦点/提示；⑤ 选区同词高亮逐行换算位置 |

## 1. 阶段一 · 功能对齐（功能第一）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| F1.1 编辑器核心与组件能力收口 | 完成 `qraft-editor`（替换模式/大小写保留/正则捕获替换/限流查找/非常规行终止符/纯文本规则/全角列宽）与 `qraft-editor-gpui`（内置查找替换浮层：历史/IME/选区范围/单个与全部替换、选区同词高亮、自动闭合/包围/成对删除、括号间回车缩进、预编译语法分类、装饰预分桶）并通过现有单测 | `cargo test -p qraft-editor --locked` 83 passed；`apps/desktop-gpui` 全量测试 ≥711 passed；fmt/clippy 无告警 | 20 min |
| F1.2 统一标签组件接入全工具 | 文本编辑器、Markdown、JSON 格式化、Office、PDF 的文档 Tab 统一使用 `qraft_editor_gpui::EditorTab`（固定/脏点/关闭/中键关闭/右键菜单/拖拽），保留各工具既有 testid、关闭确认与自动滚动 | 既有 PDF/Office/Markdown/JSON/TextEditor 标签测试全部通过；5 个工具源码均引用共享组件 | 15 min |
| F1.3 GPUI Fast 契约与文档口径同步 | 更新 `scripts/check-gpui-parity.mjs` 锁版契约：校验 `gpui-fast` feature、`gpui-fast 0.1.24` / `gpui 0.3.0` / `gpui-kit 1.1.0`、`vendor/ratex-gpui` 改接 `gpui-fast`、无 `gpui-pre`；中键关闭改为校验共享组件 `tabs.rs` + 调用方 `.on_middle_click(`；同步 `42-parity-report.md`、`04-capability-decision-table.md`、`docs/three-shell-comparison.md`、`PORTABLE-README.md` 与 `four-shell-scorecard.mjs` 当前口径 | `node scripts/check-gpui-parity.mjs` 20/20；`check-gpui-i18n.mjs` / `check-gpui-capability-ledger.mjs` 通过 | 20 min |
| F1.4 内置查找文案本地化 | 抽取应用侧 `find_labels(lang)` helper（复用既有 `tools.text_editor.find_title` / `.replace` / `.large_search_empty` 与计数模板），文本编辑器、Markdown、JSON 格式化、Office 等主编辑器创建状态时注入中英文标签；新增 helper 单测 | 新增单测验证 zh/en 文案与模板；全量测试通过；i18n 扫描 0 违规 | 20 min |
| F1.5 能力台账登记 | 在 `71-capability-ledger.md` 增补编辑器查找替换与统一标签能力行（证据指向真实行号），保持 46/46 工具覆盖与降级比例达标 | `node scripts/check-gpui-capability-ledger.mjs` 通过 | 10 min |

阶段一门禁：fmt / clippy / GPUI `cargo test --locked` / 根 workspace `cargo test --workspace --locked` / parity 20/20 / i18n / capability ledger；提交并合并 `main` 后推送。

## 2. 阶段二 · UI 优化（保持 Linear 设计语言）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| U2.1 标签栏视觉一致性 | 核对 5 个工具标签栏：32px 高度、`secondary` 条带、激活标签连接编辑区背景与顶部圆角描边、脏点/关闭按钮悬停互换、固定/大文件徽标、对比标签同款样式；修复发现的错位/裁切/背景色不一致 | 定向无头测试通过；截图/几何断言验证（≥1200×800 与 960×640）；无视觉回归 | 25 min |
| U2.2 查找浮层字号缩放与细节 | `find_view.rs` 文案字号统一为 `rems`（随 5 档字号缩放），保持字段/按钮像素尺寸；检查窄窗宽度 clamp、替换行折叠、计数与错误配色、聚焦态；修复发现瑕疵 | 单测/无头渲染通过；960×640 下浮层不溢出 | 20 min |
| U2.3 关闭按钮可达性回归修复 | 为 `EditorTab` 恢复关闭按钮键盘可达性（焦点句柄 + Enter/Space 触发关闭 + 焦点环）与本地化 aria/提示，接入 PDF/Office/Markdown/JSON/TextEditor 既有焦点管理；无头回归覆盖键盘关闭 | 新增/既有标签键盘测试通过；fmt/clippy/全量测试通过 | 25 min |

阶段二门禁：同阶段一 + 可执行 UI/几何验证；提交并合并 `main` 后推送。

## 3. 阶段三 · 性能优化（动效/视觉/交互/运行时）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3.1 编辑器覆盖层预计算 | `render_editor` 每帧一次性预计算选区同词高亮与查找命中到可视行分桶（`PreparedRange`），消除逐行借用模型与字节↔位置重复换算；行内绘制只读预计算数据 | 新增/既有编辑器测试通过；热点路径无每行 `model.borrow()` 换算；代码评审确认 | 25 min |
| P3.2 标签与浮层渲染分配收口 | 检查 `EditorTab` / 查找浮层渲染热路径（避免重复 `format!` 分配稳定 id、减少逐帧字符串拼接），在保持行为不变前提下优化 | 全量测试通过；代码评审确认无行为变化 | 20 min |
| P3.3 运行时与构建验证 | debug/release 构建可运行；若环境允许执行冒烟/性能/长会话脚本并记录真实读数；至少完成全量测试 ×2、clippy、fmt、版本/资产预算相关静态门禁 | `cargo build --locked`（及 release）成功；测试 ×2 全绿；性能/冒烟证据或明确记录环境阻塞 | 40 min |
| P3.4 文档与账本收口 | `prd/gpui-migration/83-round67-verification.md`、`.goal-loop-ledger.md` 追加第 67 轮记录；确认 `main == origin/main` | 全部门禁通过；提交并推送 `origin/main` | 15 min |

阶段三门禁：fmt / clippy / 全量测试 ×2 / parity / i18n / ledger / 构建；提交并合并 `main` 后推送。

## 4. 边界声明

- 本轮不改动 Tauri 参考壳（冻结）与移动端/Rune/NSH 壳。
- 外部 gate 仍按既有记录 BLOCKED（NVDA 真机、Microsoft 拼音真机、Authenticode、macOS 公证、非 Windows 真机发布资产）。
- 既有已登记降级项（外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF）保持既有口径，不在本轮扩张。
