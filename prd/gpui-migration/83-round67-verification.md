# GPUI 第 67 轮验收记录：编辑器组件落地与三阶段交付（2026-12-25）

> 计划：`prd/gpui-migration/82-round67-plan.md`
>
> 目标：在 `apps/desktop-gpui` 以 Tauri 参考壳为功能基准，完成可复用编辑器组件
> （`crates/qraft-editor` + `apps/desktop-gpui/crates/qraft-editor-gpui`）与多工具标签/查找替换
> 能力的功能对齐、UI 收口与性能优化，逐阶段合并推送 `origin/main`。

## 0. 基线与版本栈

| 项 | 结果 |
| --- | --- |
| 分支同步 | 初始 `main == origin/main == b838c1b`，远端仅 `origin/main` 无其他待合并分支；工作期间远端新增 NSH 第 67 轮工具链提交 `9535e08`，已合并同步（`8e8f023`） |
| 最新版本核对 | crates.io 最新：`gpui-kit 1.1.0`、`gpui-fast 0.1.24`、`gpui 0.3.0`；`apps/desktop-gpui/Cargo.toml` 以 `default-features = false` + `features = ["gpui-fast", ...]` 实际启用 GPUI Fast 后端；`Cargo.lock` 锁定 `gpui-kit 1.1.0` / `gpui-fast 0.1.24` / `gpui 0.3.0` 且无 `gpui-pre`；上游 GitHub HEAD 仅含未发布提交，不改变已发布版本锁定 |
| Tauri 基准 | 功能/布局对齐以 `apps/desktop-tauri` 为只读参考；未改动 Tauri 壳 |
| 基线状态 | 工作区原有未提交编辑器重构（24 修改 + 3 新增）全部审阅、补全并纳入阶段一；未丢弃任何已有改动 |

## 1. 阶段一 · 功能对齐（提交 `eddd620`，合并 `15603c1`）

### 交付

- **编辑器核心（`crates/qraft-editor`）**：替换串解析 `ReplacePattern`（`$1`/`${name}`/`$&`/`$$`/`\n`/`\t` 与 `\u`/`\U`/`\l`/`\L`）、大小写保留替换、正则捕获组替换、`find_matches_limited` 限流查找、选区内替换文本、非常规行终止符（U+2028/U+2029）检测/删除/撤销、纯文本语言不提供注释/括号规则、全角字符显示列宽与 Tab 展开对齐。
- **编辑器组件（`qraft-editor-gpui`）**：内置可编辑查找/替换浮层（查询/替换输入编辑、历史、IME、大小写/全词/正则/保留大小写/选区内开关、上一个/下一个、单个/全部替换、宽度拖拽与双击重置）；选区同词高亮缓存；自动闭合、选区包围、成对删除、括号间回车缩进；预编译语法作用域分类；范围装饰/匹配高亮预分桶；`FindLabels` 渲染期覆盖。
- **统一标签组件（`EditorTab`）**：文本编辑器、Markdown、JSON 格式化、Office、PDF 的文档标签统一为同一组件，保留各工具既有 `data-testid`、固定/脏点/关闭/中键关闭/右键菜单/拖拽、关闭确认与活动标签自动滚入；文本编辑器对比标签同步接入。
- **文案本地化**：`config::editor_find_labels(lang)` / `current_editor_find_labels()` 复用既有中英键（查找/替换/无匹配与计数模板），通过 `CodeEditor::find_labels` 在渲染期向所有工具编辑器注入，语言切换即时生效。
- **契约与文档**：`check-gpui-parity.mjs` 锁版契约更新为 GPUI Fast（校验 `gpui-fast` feature、`gpui-fast 0.1.24`、`ratex-gpui` 改接 `gpui-fast`、无 `gpui-pre`/官方平台补丁）；PDF/Office 中键关闭校验改为共享 `EditorTab` + 调用方 `.on_middle_click(`；同步 `42-parity-report.md`、`04-capability-decision-table.md`、`docs/three-shell-comparison.md`、`PORTABLE-README.md`、`four-shell-scorecard.mjs`；能力台账补充 2 行（108 行）。

### 验证

- `cargo fmt --all -- --check`（根 / desktop-gpui）：通过。
- `apps/desktop-gpui` `cargo clippy --all-targets --locked -- -D warnings`：通过。
- `cargo test -p qraft-editor --locked`：**83 passed / 0 failed**。
- `apps/desktop-gpui` `cargo test --locked`：**712 passed / 0 failed**（阶段一提交时；含新增标签/查找/配置文案测试）。
- 根 `cargo test --workspace --locked`：全绿（`qraft-core` 261 / `qraft-editor` 83 / `qraft-runtime` 83 / `qraft-tauri` 85 + 集成测试 29 = **541 passed / 1 ignored**，ignored 为需桌面环境的 smoke 手动用例）。
- `node scripts/check-gpui-parity.mjs`：**20/20 通过**（GPUI Kit 1.1 / GPUI Fast 锁版契约、PDF / Office 多文档契约恢复通过）。
- `node scripts/check-gpui-i18n.mjs`：zh 2354 键 / en 2354 键一致、静态引用全部命中、硬编码 0 违规。
- `node scripts/check-gpui-capability-ledger.mjs`：tools 46/46 · rows 108 · 已实现 104 · 降级 4 · 砍掉 0 · 降级+砍掉 3.7%（≤30%）。
- `node scripts/check-gpui-tools.mjs`：46 registered / 46 expected（0 cut）。

## 2. 阶段二 · UI 优化（提交 `e004173`，合并 `49fbfa7`）

### 交付

- **查找浮层布局**：字号统一改为 `rems`（随 5 档字号缩放）；最小宽度提升到 312px，修复原 260px 下操作按钮溢出与 `field_width` 少扣 2px 间距；拖拽夹取同步使用 312px 下限。
- **标签栏可访问性回归**：`EditorTab::close_focus` 恢复关闭按钮键盘焦点（Tab/Shift+Tab 导航、Enter/Space 关闭、焦点描边），接入 PDF/Office 既有关闭焦点句柄；`EditorTab::pin_label` 本地化固定按钮 aria；PDF/Office 标签栏 32px 注释同步。
- **真实窗口走查**：debug 二进制通过隔离环境（`QRAFT_APP_IDENTIFIER=cn.wait.qraft.visual`、隔离 prefs/工作区）采集视觉矩阵与文本编辑器查找浮层截图：1200×800 / 960×640 的 welcome/editor/pdf 6 张 + 文本编辑器多标签/查找浮层 1 张（本地 `dist/visual/round67-current/`，按隐私规范不入库）；确认激活标签连接编辑区、脏点/固定/关闭状态、查找浮层按钮不越界、中文文案正确。

### 验证

- `apps/desktop-gpui` `cargo clippy --all-targets --locked -- -D warnings`：通过。
- `cargo test --locked`：**713 passed / 0 failed**（新增 `pdf_close_button_keyboard_activation`）。
- 定向：`pdf_close_button_keyboard_activation`、`editor_find_labels_follow_language` 通过。
- 截图矩阵 6/6 非空；文本编辑器/ PDF 实图目检通过。

## 3. 阶段三 · 性能优化与生产验证（提交待补）

### 交付

- **覆盖层预计算**：`render_editor` 每帧一次预计算并按可视模型行分桶范围装饰、工具注入高亮、选区同词高亮、内置查找命中、文本装饰；消除 `render_row` 内重复 `model.borrow()`、字节↔位置换算与逐行全量扫描（文本装饰改为预分桶后行内只做折行段裁剪）。
- **行几何分配收口**：无 Tab 行 `RowGeometry` 直接复用 `SharedString`（不再 `expand_tabs` 复制整行 + 二次子串分配）；按 `byte_of_char` 计算段字节偏移；gutter 非折叠行不再每帧构造 `format!` ElementId。
- **回归测试**：新增 `row_geometry_without_tabs_reuses_raw_line`、`row_geometry_with_fullwidth_and_wrapped_segment`、`row_geometry_with_tabs_expands_for_layout`，`qraft-editor-gpui` 17 passed。

### 验证

- 源码/静态：根与 `desktop-gpui` `cargo fmt --all -- --check` 通过；`cargo clippy --all-targets --locked -- -D warnings`（`desktop-gpui`）与 `cargo clippy --workspace --all-targets --locked -- -D warnings`（根）通过。
- 全量测试：`apps/desktop-gpui` `cargo test --locked` **713 passed / 0 failed ×2**（44.66s / 37.13s）；`cargo test -p qraft-editor-gpui --locked` **17 passed**；根 `cargo test --workspace --locked` **541 passed / 1 ignored**（1 ignored 为需桌面环境的手动 smoke 用例）。
- 静态门禁：`check-gpui-parity.mjs` **20/20**；`check-gpui-i18n.mjs` zh/en 2354 键一致、0 违规；`check-gpui-capability-ledger.mjs` tools 46/46 · 108 行 · 104/4/0 = 3.7%；`check-gpui-tools.mjs` 46/46。
- Release 构建：`cargo build --release --locked --bin qraft-gpui` 成功（首次 GPUI Fast 后端 fat LTO）；`qraft-gpui.exe` **72,432,640 B**；便携包 `dist/gpui-portable-v0.3.8.zip` **25.90 MB**（24.7 MiB，sha256 `6692e5200a083c2ae1f3c55338b51e0a852b382da05a9cd5d54e40c0579b703b`）。
- 冒烟：`gpui-smoke.ps1`（隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`）**46/46 PASS，FAIL 0 ×2**。
- 性能：`gpui-perf.ps1 -Rounds 3 -IdleSeconds 5`（`dist/perf-round67-gpui.json`）external 465/392/408ms（中位 **408ms**）、firstFrame 217/232/244ms（中位 **232ms**）、RSS 69.1/69.4/69.4MB（中位 **69.4MB**）、idle CPU 0.62/0.31/0.62%（中位 **0.62%**）；`check-gpui-budgets.mjs --strict` 通过（exe 72.43≤90MB、zip 25.90≤32MB、startup 232≤550ms、RSS 69.4≤100MB、idleCPU 0.62≤1%）。非门禁目标中 exe ≤60MB 与 idleCPU ≤0.5% 未达目标（均仍在硬预算内；exe 超目标为既有 fat LTO/资源体积形态，空闲 CPU 为 GPUI Fast 后端实测值）。
- 长会话：`gpui-long-session.ps1` **steps 24/24**，baseline 69.81MB → steady 147.24MB → final 148.07MB（peak 160.52MB），coldGrowth 112.1%（首次载入工具缓存）、**steadyGrowth 0.6%**，`passed=True`（`dist/gpui-long-session-round67.json`）。
- UIA 走查：`gpui-a11y.ps1` nodes **69** / interactive **68** / unnamedInteractive **0**，`passed=True`（`dist/gpui-a11y-round67.json`）。
- 视觉矩阵：`run-visual-matrix.ps1 -Shell gpui` 6/6 非空（welcome/editor/pdf × 1200×800 / 960×640，本地 `dist/visual/round67-final/`）；release 文本编辑器多标签+查找浮层实图 `gpui-editor-find-100.png` 目检通过（激活标签连接、固定/脏点/关闭、中文字段、浮层不越界）。
- 阶段提交：阶段三代码提交 `b50cf5e`，合并 `a7ddfd6` 推送 `origin/main`；验收文档与账本随收口提交推送。
- 兼容性边界：本机 Windows 11 x64 实跑验证；Linux/macOS 交叉编译与真机运行沿用 CI 矩阵，本机无真机证据；外部 gate 见 §4。

## 4. 边界与外部阻塞

- 既有 4 项降级（外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF）保持既有口径；未新增功能缺口。
- 外部 gate 仍为 BLOCKED：NVDA 真机、Microsoft 拼音真机组合输入、Authenticode、macOS 公证、非 Windows 真机发布资产（`check-three-shell-external.mjs` 既有 13 项）。
- 本轮未修改 Tauri 参考壳、Rune、NSH、mobile-cmp。
