# 第二十二轮实施计划：编辑器工作区 1:1 与 Argus 档收口

> 2026-12-12 · 基线 `main` @ `21c97b1`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局 / 信息架构以 Qraft GPUI/Tauri 版为准，
> 工艺 / 动效 / 性能以 `C:\Develop\project\00_AI\Argus` 为质量基准。
> 技术栈：rune + rune-kit（本地快照 `C:\Develop\project\00_AI\rune-dev`），不引入其它 UI 框架。

## 0. 开工审计（T+0 实测）

| 项 | 结论 |
| --- | --- |
| rune-dev 快照 | 原 `Cargo.toml` 指向的目录缺失；从 Cargo 缓存恢复 `3510090`（2026-12-10，晚于仓库锁文件） |
| Rust 工具链 | `rust-toolchain.toml` 固定 1.99.1；本机该工具链缺 `rust-std`/`clippy`，本轮用已装好的 1.100 跑门禁，并若网络允许补齐 1.99.1 |
| Cargo.lock | 依赖新快照后重新解析（新增 rune-headless/justify/paint/preview/transfer、symphonia 等），需随本轮提交 |
| 编辑器能力 | 已有：多标签、打开的编辑器列表、行号槽、当前行高亮、语法高亮、查找替换、Ctrl+Alt+↑/↓、Ctrl+D |
| 编辑器缺口 | 无文件夹树 / 打开文件夹 / 树内新建重命名删除；无 Alt+点击加光标；无选全部出现、删行、复制行、上下移行、行注释；关闭脏标签不确认；无外部修改探测 |
| 壳层 | 第二十/二十一轮已按 GPUI 对齐；本轮以 headless 全场景截图复核，只修可见偏差 |
| 边界 | PDF 表单/标注、Office 版式写回、Markdown 内联 HTML 与 GPUI 同口径保留，不重复计数 |

## 1. 完成条件（Oracle，全部可客观检查）

1. `cd apps/desktop-rune && bash scripts/check.sh` 退出码 0（fmt / clippy `-D warnings` / test）。
2. `cargo test every_tool_opens_and_renders` 连续两遍通过（46/46，FAIL 0）。
3. 新增测试覆盖：文件夹树模型（展开 / 刷新 / 可见行 / 新建重命名删除）、编辑器命令（加光标 / 全选出现 / 行操作 / 注释）、脏标签关闭确认、外部修改提示。
4. headless 截图 `editor-tree` / `editor-commands` / `editor-dirty` / `editor-external` 与既有壳层场景全部产出且非空；本地人工比对无布局偏差。
5. release 构建通过；同机 `scripts/gpui-argus-perf.ps1` 三轮：外部可见中位数 ≤ 300 ms（Defender 首扫除外）、RSS ≤ 140 MB、空闲 CPU ≤ 1%。
6. `grep -rn "TODO\|FIXME\|placeholder" apps/desktop-rune/src` 无未登记占位。
7. 每个阶段一笔 Conventional Commit（中文），合并进 `main`，工作区干净。

## 2. 阶段与节点

时间为相对工时段（T+0 起），每节点以验证命令退出码 / 测试断言为准，不以“代码写完”为准。

### P0 基线与依赖（T+0 – T+0.5h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P0-1 | 恢复 rune-dev 快照；`Cargo.lock` 随新快照更新 | `cargo check --all-targets` 退出码 0 |
| P0-2 | 基线门禁三件套 | `fmt --check` / `clippy -D warnings` / `test` 全绿 |
| P0-3 | 本计划落盘；基线差距清单（§0） | 文档提交 |

### P1 编辑器命令层（T+0.5 – T+2h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1-1 | Alt+点击加光标（`on_input_press` + `glyph_offset`） | headless 指针脚本：Alt 点击后 `carets().len() == 2` |
| P1-2 | `Ctrl+Shift+L` 全选出现（上限 10_000）、`Ctrl+Shift+K` 删行、`Ctrl+Shift+D` 复制行 | 纯函数单测 + `TextEdit` 断言 |
| P1-3 | `Alt+↑/↓` 上下移行、`Ctrl+/` 切换行注释（按语言 token） | 纯函数单测（含末行无换行 / 空行 / 缩进保留） |
| P1-4 | 命令键位不吞正常输入；与已有快捷键/录制冲突规避 | 回归：全量 test 绿；`Ctrl+D` 原行为不变 |

### P2 编辑器文件夹工作区（T+2 – T+4.5h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P2-1 | `FolderTree` 模型：多根、展开集合、可见行、刷新 / 剪枝（移植 GPUI `tree.rs` 语义，保留出处注释） | 模型单测 ≥6 条 |
| P2-2 | 打开的编辑器侧栏加入「文件夹」分区：打开文件夹、根关闭、目录展开、文件点击开标签、活动文件高亮 | headless `editor-tree` 截图；树行点击断言 |
| P2-3 | 树内新建文件/文件夹、重命名、删除（右键菜单，错误本地化；删除非空目录拒绝） | 纯逻辑单测 + 菜单渲染断言 |
| P2-4 | 根路径 / 展开集合 / 侧栏宽度持久化到 `prefs.json`；启动恢复 | 重启读回单测 |
| P2-5 | 大目录保护：可见行上限 + 目录懒加载，不阻塞 UI | 1000 项目录 headless 渲染 <100ms |

### P3 编辑器安全与交互收口（T+4.5 – T+6h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P3-1 | 关闭脏标签确认（保存 / 不保存 / 取消） | 状态机单测 + headless 截图 `editor-dirty` |
| P3-2 | 外部修改探测：编辑器激活时轮询活动文件 mtime，变更显示提示条（重新加载 / 忽略） | 单测 + headless `editor-external` |
| P3-3 | 标签溢出：横向滚动 + 溢出下拉（最近使用优先） | headless 渲染断言 |
| P3-4 | 全场景 headless 截图审计（welcome/base64/settings/about/search/palette/editor/markdown/pdf/office），只修用户可见偏差 | 截图清单 + 修复项登记 |

### P4 冒烟、性能与门禁（T+6 – T+7.5h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P4-1 | 46 工具 headless 冒烟 ×2 | FAIL 0 ×2 |
| P4-2 | release 构建 + 同机性能三轮 | Oracle 5 达标 |
| P4-3 | 全量门禁 + `git status` 干净 | Oracle 1/6 达标 |

### P5 验收与提交（T+7.5 – T+8h）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P5-1 | `01-acceptance.md` 增补第二十二轮记录（关闭项 / 保留边界 / 读数） | 文档与代码一致 |
| P5-2 | 分阶段提交合并 `main` | Oracle 7 |

## 3. 风险与对策

| 风险 | 对策 |
| --- | --- |
| rune 快照与仓库锁文件不一致导致 API 漂移 | 先 `cargo check` 全量确认；只修编译错误，不主动改 rune-dev |
| 1.99.1 组件下载慢 / 网络重置 | 门禁用已装 1.100；1.99.1 组件后台补齐后再复跑一次记录 |
| 文件夹树破坏现有侧栏布局 | 树分区放在 180px 侧栏内部、独立滚动区；主卡片布局不变 |
| 键位与 rune 内建编辑冲突 | 只在 `text_input.on_key` 内消费组合键；纯移动/输入键返回 false 放行 |
| 脏标签确认阻断无头测试 | 状态机与视图分离，headless 直接驱动状态；UI 仅渲染按钮 |
| 性能回归（树/轮询） | 树懒加载 + 可见行上限；mtime 轮询仅在编辑器激活且窗口聚焦时 |

## 4. 执行结果（2026-12-12）

| 节点 | 状态 | 证据 |
| --- | --- | --- |
| P0 基线与依赖 | 完成 | rune 快照 `3510090` 恢复；1.99.1 `rust-std`/`clippy`/`rustfmt` 修复；`cargo check --all-targets` |
| P1 编辑器命令层 | 完成 | `editor.rs` 纯函数 + `TextEdit` 单测；Alt+点击经 `on_input_press` |
| P2 文件夹工作区 | 完成 | `editor_tree.rs` 模型与文件操作；`editor-tree3.png`；根/展开持久化 |
| P3-1 脏关闭确认 | 完成 | 标签与窗口两个入口；`editor-dirty.png` |
| P3-2 外部修改探测 | 完成 | 2s 节流；`editor-external.png` |
| P3-3 标签溢出下拉 | 未做（保留横向滚动） | 登记为书面边界；见 `01-acceptance.md` §10 |
| P3-4 场景截图审计 | 完成（关键场景） | `welcome` / `base64` / `settings` / 编辑器四场景 |
| P4 冒烟与性能 | 完成 | 46 工具 ×2；release 读数见 `01-acceptance.md` §10 |
| P5 文档与提交 | 完成 | 本文件、验收记录、README、账本 |
