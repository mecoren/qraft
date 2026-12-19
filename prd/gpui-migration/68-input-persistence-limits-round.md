# GPUI 输入交互 / 偏好持久化 / 文件上限对齐轮（2026-12-17 第三轮）

> 基线：`main` @ `70bc3b8`（第一、二轮改动仍在工作区，本轮在其上继续收口，未提交交由用户确认）
> 依赖版本：`gpui-kit = =1.0.0` / 官方 `gpui 0.3.0`（crates.io 2026-12-17 查询均为最新发布版）
> 外部边界：代码签名/公证、NVDA/IME 真机、macOS/Linux 实机与 Office 版式/Markdown WYSIWYG 等维持
> `docs/three-shell-external-validation.md` 与 `04-capability-decision-table.md` 既有登记。

## 1. 本轮交付

### 1.1 文本编辑器左栏拖拽排序 + 固定区约束（对齐 Tauri `reorderTabs`）

- **左栏行接入拖放**：`ui/tools/text_editor/render.rs` 的「打开的编辑器」行与 Tab 栏共用
  `TabDrag`/`TabDragGhost` 的 `on_drag`/`on_drop`（原生拖影替代 Tauri 的 Pointer Events 自实现）。
- **固定区约束**：`ui/tools/text_editor/mod.rs::move_tab` 改为按显示顺序（固定 Tab 恒在最前）重排：
  固定 Tab 只能在固定区内移动，非固定 Tab 不能插入固定区；激活项按 Tab id 跟随；
  排序结果写回物理顺序（与 Tauri `useEditorWorkspaceStore.reorderTabs` 同语义）。
- **测试**：新增 `editor_move_tab_respects_pinned_group`（非固定拖到固定前被钳制、固定间互换、激活项跟随）；
  台账 `TOOL-text_editor-007` 转为「已实现」。

### 1.2 Markdown 大纲栏宽度与显隐持久化

- **状态与槽位**：新增 `PersistedUi`（camelCase：`outlineWidth`/`outlineOpen`/`outlineListOpen`），
  持久化到 `tool_prefs.markdown_editor_ui_v1`（GPUI 自有槽位；Tauri 侧存 localStorage
  `qraft_markdown_preview_v1`）；默认宽度 208px，夹取范围 160–420px。
- **恢复**：`spawn_hydrate` 同时读取文档工作区与界面偏好；`apply_ui_prefs` 夹取宽度、恢复显隐，
  分栏已布局时通过 `ResizableState::resize_panel(0, …)` 应用；首次渲染以 `.size(px(outline_width))` 起步。
- **写回**：`h_resizable(...).on_resize(...)` 在拖拽结束读取 `sizes()[0]` 并 400ms 防抖写盘；
  折叠大纲/大纲列表切换同样触发防抖持久化（测试环境由 `markdown_docs_enabled()` 隔离，不读写真实配置）。
- **测试**：新增 `ui_prefs_match_tauri_camel_case_and_clamp`（camelCase 契约/夹取/缺省值）与
  `markdown_outline_prefs_restore_and_clamp`（无头恢复偏好并夹取到上界）；
  台账 `TOOL-markdown_editor-003` 保持「降级(DIFF-UI-06)」，差异收窄为「无隐藏态滞回拖拽」。

### 1.3 文件大小上限与超限提示对齐 Tauri 常量

- **Markdown**：`MAX_BYTES` 8MB → 20MB（与 Tauri `EDITOR_FILE_MAX_BYTES` 一致）；
  修复超限错误把字节数传给 `{{name}}` 的偏差，改为传文件名（与 Tauri
  `tools.markdown_editor.err_file_too_large` 同语义）。
- **PDF**：`MAX_PDF_BYTES` 20MB → 100MB（`PDF_FILE_MAX_BYTES`）；`load_path` 读前 `metadata` 校验，
  超限与解析器拒收统一映射 `PdfLoadError::TooLarge`，显示本地化 `err_file_too_large(size,max)`。
- **Office**：`MAX_OFFICE_BYTES` 20MB → 100MB（`OFFICE_FILE_MAX_BYTES`）；`load_path` 读前
  `metadata` 校验，超限走既有本地化 `err_file_too_large(size,max)`。
- **测试**：新增 `load_error_text_localizes_too_large_and_encrypted`、
  `pdf_size_limit_matches_tauri_contract`；
  台账 `TOOL-pdf_editor-006` 转为「已实现」，`TOOL-office_editor-003`/`TOOL-markdown_editor-014`
  保持降级并更新收窄后的差异说明。

### 1.4 台账分册与组装脚本同步（修复潜在回退）

- 发现 `.parts/01a–01e` 与组装稿 `01-ui-parity-inventory.md` 自第三十三轮起漂移：约 65 行状态、
  封面追踪说明、附录路径与封面覆盖表仅在组装稿中更新；重跑 `assemble-01.mjs` 会把已实现状态回退。
- 从当前组装稿反向重建 5 个分册（恢复标题层级与行原文），把封面/附录模板同步进
  `assemble-01.mjs`，并把覆盖表状态顺序固定为「已实现 / 降级 / 砍掉 / 待实现」。
- 现在 `node prd/gpui-migration/.parts/assemble-01.mjs` 可确定性复现组装稿；覆盖表按当前行重新计算为
  **已实现 712 / 降级 399 / 砍掉 156**（工具行 619：359/253/7）；同步更新 `docs/three-shell-comparison.md`、
  `docs/three-shell-external-validation.md`、`prd/gpui-migration/PORTABLE-README.md`。

## 2. 验证记录

| 检查 | 命令 | 结果 |
| ---- | ---- | ---- |
| 依赖最新版 | crates.io API 查询 `gpui-kit` / `gpui` | `gpui-kit 1.0.0`（2026-12-14）与 `gpui 0.3.0`（2026-12-09）为最新，manifest/lock 一致 |
| GPUI 格式 | `cargo fmt -- --check`（apps/desktop-gpui） | 通过 |
| GPUI clippy | `cargo clippy --locked --all-targets -- -D warnings` | 通过（0 warning/error） |
| GPUI 测试 | `cargo test --locked` ×2 | 653 passed / 0 failed / 0 ignored（两次一致） |
| 根 workspace | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` | 通过 |
| Tauri 薄壳 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo check --locked`（apps/desktop-tauri/src-tauri） | 通过 |
| 前端格式/lint/类型 | `prettier --check "src/**/*.{ts,tsx,css}"`、`pnpm lint`、`pnpm typecheck` | 通过（eslint 0 errors，159 既有 warnings） |
| 前端全量测试 | `pnpm test` ×2 | 191 files / 2222 tests passed（两次一致） |
| 平价与生成物 | `check-gpui-parity`（18/18）、`check-gpui-ledger --strict`、`check-gpui-tools`（46/46）、`check-gpui-budgets`、`check-visual-rmse.ps1 -SelfTest`、`gen-gpui-{theme,i18n,catalog,about,search}.mjs --check`、`three-shell-parity-report --check`、`check-three-shell-external` | 全部通过（外部验证 0 PASS / 10 BLOCKED 结构通过） |
| 台账组装幂等 | `node prd/gpui-migration/.parts/assemble-01.mjs` 复跑 | 组装稿与分册一致、校验通过 |
| Release 构建 | `cargo build --release --locked`（apps/desktop-gpui，incremental） | 通过；exe 70,402,560 B（16m53s） |
| 46 工具冒烟 | `scripts/gpui-smoke.ps1 -Exe apps/desktop-gpui/target/release/qraft-gpui.exe` ×2 | `TOTAL 46 FAIL 0` ×2 |
| 真实窗口 | release exe + `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` / `QRAFT_GPUI_PREFS` / `QRAFT_GPUI_TOOL=markdown_editor`，`scripts/gpui-capture.ps1` | 启动成功并截图确认 Markdown 大纲/源码/预览/状态栏布局正常（截图仅存本地，不入库） |
| 性能复测 | `scripts/gpui-perf.ps1 -Rounds 3 -IdleSeconds 10`（同机另有外部 cargo/rustc 编译，Load 3–58%） | external 551–685ms、firstFrame 566–600ms（windowOpen 423–457ms）、RSS 76.6MB、idle CPU 0.78–1.72%；低于前轮受同机负载影响，登记边界 |

## 3. 本轮未关闭边界（如实登记）

- **Markdown**：WYSIWYG（CAP-04）与打印维持非目标/边界；大纲拖动隐藏滞回仍未实现（宽度与显隐持久化已具备）。
- **PDF**：签名域只读、不重建批注外观流、无 pdf.js 级 CMap/CJK 字体资产；打开上限已与 Tauri 对齐 100MB。
- **Office**：版式渲染（CAP-03）维持非目标；数据视图与编辑/另存能力保持。
- **编辑器**：LSP 语义补全（CAP-01g）维持降级；对比视图只读；侧栏拖拽自动隐藏滞回未接。
- **外部验证项**：Authenticode/公证、NVDA/IME 真机、macOS/Linux 实机与 `CAP-UPSTREAM-01` 维持既有外部阻塞登记。
- **性能**：本轮性能复测受同机其它项目 cargo/rustc 编译占用影响（Load 3–58%），firstFrame 中位 583ms 略高于 ≤550ms 目标、idle CPU 0.78–1.72% 高于前轮空载读数；待空载窗口复跑 `scripts/gpui-perf.ps1 -Rounds 3 -Enforce` 定稿。
- 工作区改动未提交，交由用户确认后按项目提交规范提交。
