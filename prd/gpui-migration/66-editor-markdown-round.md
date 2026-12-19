# GPUI 编辑器显示项与 Markdown 工作区补齐（2026-12-17）

> 基线：`main` @ `70bc3b8`（工作区改动未提交，交用户确认）
> 依赖版本：`gpui-kit = =1.0.0` / 官方 `gpui 0.3.0`（crates.io 2026-12-16 查询确认均为最新发布版，无需升级）
> 浏览器可达性、代码签名/公证、NVDA/IME 与 macOS/Linux 真机仍属外部验证边界，见
> `docs/three-shell-external-validation.md`。

## 1. 本轮交付

### 1.1 文本编辑器显示能力

- **括号配对着色**：`ui/tools/text_editor/model.rs` 新增全文括号配对扫描（跳过字符串/注释，深度着色，40,000 区间上限、1MB 扫描上限）；`mod.rs` 通过 `TextDecorationCollection` 给成对括号着色 6 色，编辑/重载/重开时自动重算。
- **吸顶滚动**：一次扫描生成作用域块（花括号与 Python/冒号缩进两类），渲染时按当前滚动顶部行固定最近 3 层开启行；作用域块缓存避免每次滚动重解析。
- **Minimap**：右侧 64px 画布（`gpui::canvas`）按行绘制缩略条，叠加当前视口框；支持点击与左键拖动滚动；内容超过 200,000 字符自动关闭（与 Tauri `MINIMAP_DISABLE_CONTENT_CHARS` 一致）。新增 `EditorSub` 观察者只在活动 Tab 滚动/状态变化时通知外层重绘，避免后台 Tab 触发整页重绘。
- **设置热更新**：设置页五个 `editor.display` 开关全部启用；`QraftShell::set_editor_display` 立即应用到文本编辑器并持久化。`EditorDisplayConfig` 默认值对齐 Tauri（全开）。
- 相关差异行 `TOOL-text_editor-019` 由降级转为已实现。

### 1.2 Markdown 工作区

- **大纲**：左侧可折叠大纲卡（标题级别缩进、计数徽标、空态提示、点击高亮），解析标题块并映射到源码行号与预览块下标；点击大纲同时滚动预览块、移动源码光标并聚焦编辑器；大纲栏通过 `h_resizable` 支持拖拽宽度。
- **多文档标签**：支持新建、切换、固定排序（固定优先）、脏点、中键及 × 关闭、脏关闭保护（提示先保存不静默丢弃）；每个 Tab 保持路径/基线/mtime/脏标状态。
- **持久化**：与 Tauri 共用 `config.json` 槽位 `tool_prefs.markdown_preview_docs_v1`（camelCase 字段对齐 `docs/activeDocId/autoTitle/pinned/content/path/encoding/mtimeMs/savedContent`），启动异步还原、修改 400ms 防抖落盘；单测默认禁用持久化避免污染真实用户配置，可通过 `QRAFT_GPUI_MARKDOWN_CONFIG` 指向隔离文件。
- **排版主题**：Qraft / GitHub / Newsprint / Pixyll / Night 五套预览配色，工具栏 `Select` 实时切换；公式、Mermaid、代码块、表格、引用块均使用预览主题色。
- **视图与导出**：分屏 / 仅源码 / 仅预览三态切换；复制富文本（`arboard::set_html` HTML + 纯文本回退）、复制 HTML 源码、导出独立 HTML 与 Markdown 文件；标题栏文件菜单接入 `另存为 Markdown` 与 `复制 HTML 源码`。
- 台账 `TOOL-markdown_editor-002/008` 转已实现，`003/004/007/009/013/015` 按实际能力更新为降级并收窄差异。

### 1.3 文案与口径

- 同步 About 能力边界与 Markdown 底部提示（中英），重新生成 GPUI i18n 静态表（2342 keys，zh/en 0 缺失）。
- 更新 `04-capability-decision-table.md`、`01-ui-parity-inventory.md`（含 `.parts` 分片）、`PORTABLE-README.md`、`docs/three-shell-comparison.md`、`docs/three-shell-delivery-status.md`。
- 台账状态：已实现 703 / 降级 407 / 砍掉 157（原 700 / 405 / 162；新增待实现为 0）。

## 2. 验证记录

| 检查 | 命令 | 结果 |
| ---- | ---- | ---- |
| 依赖最新版 | crates.io API 查询 `gpui-kit` / `gpui` | `gpui-kit 1.0.0`（2026-12-14 发布）与 `gpui 0.3.0` 为最新，当前 manifest/lock 一致 |
| GPUI 格式 | `cargo fmt -- --check`（apps/desktop-gpui） | 通过 |
| GPUI clippy | `cargo clippy --locked --all-targets -- -D warnings` | 通过（0 warning/error） |
| GPUI 测试 | `cargo test --locked` ×2 | 642 passed / 0 failed / 0 ignored（两次一致） |
| GPUI 构建 | `cargo build --locked` | 通过（debug） |
| 根 workspace | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` | 通过；单测 261 + 83 + 85，集成测试合计 29 passed（1 ignored） |
| Tauri 薄壳 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo check --locked`（apps/desktop-tauri/src-tauri） | 通过 |
| 前端格式 | `prettier --check "src/**/*.{ts,tsx,css}"` | 通过 |
| 前端 lint/typecheck | `pnpm lint` / `pnpm typecheck` | 通过（eslint 0 errors，159 条既有 warnings） |
| 前端全量测试 | `pnpm test` | 191 files / 2222 tests passed |
| 平价与生成物 | `check-gpui-parity`（18/18）、`check-gpui-ledger --strict`、`check-gpui-tools`（46/46）、`gen-gpui-i18n/about --check`、`three-shell-parity-report --check` | 全部通过 |
| 真实窗口 | debug exe + `QRAFT_GPUI_TOOL=markdown_editor`、`QRAFT_GPUI_MARKDOWN_SAMPLE`，隔离 identifier 与 prefs | 启动成功；截图确认标签栏/大纲/分屏/主题下拉/富文本复制/排版正常（截图仅存本地 `target/`，不入库） |

新增/覆盖的无头用例：

- `ui::shell::tests::editor_display_toggles_render_minimap_sticky_and_bracket_colors`（Minimap 显隐、吸顶条、括号着色及三个设置项热关闭）
- `ui::shell::tests::editor_minimap_click_scrolls_active_editor`（模拟真实点击 Minimap 下部触发滚动）
- `ui::shell::tests::markdown_tabs_outline_and_theme_controls`（大纲/点击跳转/新建标签/固定排序/脏关闭保护/关闭切换/大纲显隐/主题与富文本按钮存在）
- `ui::tools::text_editor::model::tests::*`（分析、minimap 采样阈值、作用域吸顶、括号扫描）
- `ui::tools::markdown_editor::tests::*`（大纲映射、标题派生、`PersistedDocs` camelCase 契约）

## 3. 本轮未关闭的边界（如实登记）

- **Markdown WYSIWYG**：仍为源码 + 受限预览（CAP-04）；本轮补齐了大纲、多文档、主题、视图切换与富文本复制，但未重建 ProseMirror/TipTap 编辑器；行内 HTML 仍按白名单/源码处理。
- **PDF 连续多页虚拟化**：当前仍为单页位图预览 + 页列表（CAP-02）；多文档标签、表单、标注、提取/合并、导出与缩放已具备。
- **Office 版式渲染**：仍为数据视图（CAP-03）；xlsx 单元格编辑/导出、docx 段落文本编辑另存、多文档标签已具备，不还原版式。
- **编辑器 LSP 语义补全**：仅文档词级 completion/hover；Monaco 语言 worker/LSP 语义能力保持降级（CAP-01g）。
- **外部验证项**：Authenticode/公证、NVDA/IME 真机、macOS/Linux 实机与上游 `CAP-UPSTREAM-01` 私有补丁缺口维持既有外部登记，不在本轮可闭环范围。
- Markdown Tab 右键重命名与关闭三选弹层、首次使用示例文档未接（当前脏关闭为提示保护，不静默丢失）。
