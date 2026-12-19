# GPUI Markdown 工作区与 PDF 连续多页对齐轮（2026-12-17 第二轮）

> 基线：`main` @ `70bc3b8`（第一轮编辑器/Markdown 改动仍在工作区，本轮在其上继续收口，未提交交由用户确认）
> 依赖版本：`gpui-kit = =1.0.0` / 官方 `gpui 0.3.0`（crates.io 已确认均为最新发布版）
> 外部边界：代码签名/公证、NVDA/IME 真机、macOS/Linux 实机与 Office 版式/Markdown WYSIWYG 等维持
> `docs/three-shell-external-validation.md` 与 `04-capability-decision-table.md` 既有登记。

## 1. 本轮交付

### 1.1 Markdown 工作区闭环（对齐 Tauri `MarkdownEditor.tsx`）

- **标签右键菜单**：`ui/tools/markdown_editor.rs` 标签接入 `ContextMenu`（`gated_context_menu`），菜单项「激活 / 固定·取消固定（带勾选）/ 重命名 / 关闭」，支持无头测试按 `md-tab-menu-*` 定位点击。
- **重命名输入条**：菜单触发后显示 `md-doc-rename-dialog`（标题 + 单行 `TextareaState` + 确定/取消，Enter 确认），重命名后清除 `auto_title`，后续内容变化不再覆盖手工标题。
- **关闭确认**：`request_close_tab_id` 与 Tauri `requestCloseDoc` 同语义——固定标签弹二选「取消 / 关闭」，未保存非固定标签弹三选「取消 / 不保存 / 保存」；「保存并关闭」在异步写盘成功后按 Tab id 收起，写盘失败/另存取消保持打开；脏关闭不再只给提示条。
- **首次示例文档**：无持久化草稿且未注入文件时注入与 Tauri `getSampleMarkdown()` 同文的中/英示例（`# Qraft Markdown 预览` / `# Qraft Markdown Preview`），按 Tauri 语义作为未保存草稿并防抖落盘。
- **路径栏**：Tab 栏下方新增 26px `md-path-bar`，有路径按 ` › ` 拼接分段，纯草稿显示文档标题，替代原输入面板头部的重复文件名。
- **状态栏**：替换原底部能力提示条为 Tauri `MdStatusBar` 同款——左源码光标行列 / 预览当前章节；右选区字数、字数汇总（词·字符·行）+ 阅读时间、编码、大小；能力提示收进 `md-capability-hint` 信息图标 tooltip；计算口径移植 Tauri `computeStats`（CJK 逐字 + 拉丁按词、250 词/分钟）。
- **去重与降噪**：源码窗改用 `config::editor`（不挂 `CodeEditor` 自带状态栏，消除双状态栏）；工具栏移除与标题栏「文件」菜单重复的打开/保存/另存为按钮和尾部重复文件名，避免窄宽截断。
- **测试**：新增 `compute_stats`/示例文档单测；新增 `markdown_tab_context_menu_rename_and_statusbar`、`markdown_dirty_close_confirm_save_and_discard`（含真实写盘后收起）、`markdown_first_use_injects_sample_document` 无头交互用例。

### 1.2 PDF 连续多页虚拟化与 Tauri 布局对齐（对齐 `PdfEditor.tsx`）

- **68/32 工作区布局**：`ui/tools/pdf_editor.rs::render` 改为 `config::split_ratio("pdf-split", 68.0)`：左侧为「工具条 + 连续多页查看器」，右侧为整栏滚动侧栏，按 Tauri 顺序展示「表单字段 / 标注对象 / 页面操作」三分区；空态补齐 48px 图标 + 标题 + 描述 + 「打开」按钮（`pdf-open-first`）。
- **连续多页虚拟化**：
  - `page_layout` 由 `PdfDoc::page_sizes`（lopdf 页尺寸索引）计算每页占位高度与顶偏移前缀和，缺省回退 A4 比例；`visible_page_range` 以视口高度与滚动偏移定位可见窗口（±1 屏预载）；
  - 仅对窗口内页建立绘制节点（`pdf-page-slot-{n}`，激活页保留 `pdf-preview` 锚点）与后台 hayro 栅格化任务，滚出窗口的位图由 `evict_offscreen_pages` 释放；缩放/切文档/切标签推进 `render_seq` 并丢弃过期任务结果；
  - 真实滚轮经 `handle_viewer_scroll` 更新当前页（视口中线命中页）、页文本实体与位图窗口；Ctrl/Cmd + 滚轮沿用 50%–300% / 25% 步进缩放；标注点击按所在页 slot 的 canvas bounds 换算归一化坐标。
- **工具条对齐**：左侧自定义紧凑分段模式组（选择/浏览、文本、便签、高亮、删除线，`role=group` + aria-label + `pdf-mode-*`，Tauri 同款 `px-2 py-0.5 text-xs` 密度）、文本/便签模式显示待放置输入；右侧成组「保存（无路径切另存为，dirty/saving 禁用）/ 页码指示（大小 · 当前/总页数，tooltip 含元数据）/ 缩放 − % +`，窄宽时整组换行而非拆散。
- **侧栏面板**：表单字段（无表单空态 / 文本/复选/单选/下拉/只读展示）、标注对象（选中/编辑/删除 + 文本便签编辑框）、页面操作（页码范围、提取为新 PDF、保留 GPUI 已有的合并多文件另存 / 复制本页文本 / 导出全文，PNG/JPEG + 1×/2×/3× 导出图片）；移除旧「页面列表 + 单页 320px 预览 + 页面文本双栏 + 元数据条」结构。
- **测试**：新增 `pdf_multi_page_bytes` 夹具与 `pdf_continuous_viewer_virtualizes_pages_and_tracks_current_page`（首屏仅渲染首页附近、滚到末页后窗口切换且首屏槽位卸载、页文本跟随、位图缓存不超可见窗口、真实滚轮事件推进当前页/窗口）；原 35 项 PDF 相关测试全部通过。

### 1.3 文案、台账与文档口径

- About 能力边界（zh/en）同步 PDF 68/32 + 连续多页虚拟化、Markdown 标签/关闭确认/示例/状态栏说明，并重新生成 GPUI i18n（2342 keys，zh/en 0 缺失）。
- 台账 `01-ui-parity-inventory.md` 与 `.parts` 更新 7 行（Markdown `004/005/012/013`、PDF `013/023/024`）为已实现；状态分布 **已实现 710 / 降级 401 / 砍掉 156**（工具行 619：350/256/13），零待实现。
- `04-capability-decision-table.md` 增补 §13；`PORTABLE-README.md`、`docs/three-shell-comparison.md`、`docs/three-shell-external-validation.md` 校正事实与计数。

## 2. 验证记录

| 检查 | 命令 | 结果 |
| ---- | ---- | ---- |
| 依赖最新版 | crates.io API 查询 `gpui-kit` / `gpui` | `gpui-kit 1.0.0`（2026-12-14）与 `gpui 0.3.0`（2026-12-09）为最新，当前 manifest/lock 一致 |
| GPUI 格式 | `cargo fmt -- --check`（apps/desktop-gpui） | 通过 |
| GPUI clippy | `cargo clippy --locked --all-targets -- -D warnings` | 通过（0 warning/error） |
| GPUI 测试 | `cargo test --locked` ×2 | 648 passed / 0 failed / 0 ignored（两次一致） |
| 根 workspace | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` | 通过 |
| Tauri 薄壳 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo check --locked`（apps/desktop-tauri/src-tauri） | 通过 |
| 前端格式 | `prettier --check "src/**/*.{ts,tsx,css}"` | 通过 |
| 前端 lint/typecheck | `pnpm lint` / `pnpm typecheck` | 通过（eslint 0 errors，159 条既有 warnings） |
| 前端全量测试 | `pnpm test` ×2（含文案更新后复跑）+ `vitest run src/en-locale-sweep.test.tsx` | 191 files / 2222 tests passed；en sweep 8 passed |
| 平价与生成物 | `check-gpui-parity`（18/18）、`check-gpui-ledger --strict`、`check-gpui-tools`（46/46）、`gen-gpui-{theme,i18n,catalog,about,search}.mjs --check`、`three-shell-parity-report --check`、`check-three-shell-external` | 全部通过（外部 0 PASS / 10 BLOCKED 结构通过） |
| 真实窗口截图 | release/debug exe + 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` / `QRAFT_GPUI_PREFS` / `QRAFT_GPUI_MARKDOWN_CONFIG`，`QRAFT_GPUI_TOOL=markdown_editor` 与 `pdf_editor`（`QRAFT_GPUI_MARKDOWN_SAMPLE` / `QRAFT_GPUI_PDF_SAMPLE`，1216×800） | 截图确认 Markdown 路径栏/工具栏（无重复按钮）/大纲/分屏/单状态栏，PDF 68/32 布局/紧凑模式分段（工具条单行）/侧栏三分区/连续页查看器；截图仅存本地不入库 |
| Release 构建 | `cargo build --release --locked`（apps/desktop-gpui） | 通过；exe 70,363,136 B（增量 12m58s） |
| 46 工具冒烟 | `scripts/gpui-smoke.ps1 -Exe apps/desktop-gpui/target/release/qraft-gpui.exe` ×2（`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`） | `TOTAL 46 FAIL 0` ×2 |
| 性能复测 | `scripts/gpui-perf.ps1 -Rounds 3 -IdleSeconds 10`（release，系统 Load 6–22%） | external 629/519/537ms、firstFrame 567/561/553ms（windowOpen 408/416/415ms）、RSS 75.8/75.6/75.6MB、idle CPU 0.47/0.16/0.62%；trace 显示 `app-init` 413ms 为框架初始化、shell 0→首帧 1ms；首帧中位 561ms 略高于 ≤550ms 目标，登记边界 |

## 3. 本轮未关闭边界（如实登记）

- **Markdown WYSIWYG / 完整 HTML**（CAP-04）：维持源码 + 受限预览书面非目标；行内 HTML 按白名单，未重建 ProseMirror/TipTap。
- **Office 版式渲染**（CAP-03）：维持数据视图（xlsx 单元格编辑导出 / docx 段落写回 / pptx 文本大纲），不还原版式。
- **编辑器 LSP 语义补全**（CAP-01g）：仅词级 completion/hover；Minimap、吸顶、括号配对着色已具备。
- **PDF**：签名域仅只读识别，不重建批注外观流；打开上限 20MB（Tauri 100MB）；无 pdf.js 级 CMap/CJK 字体资产；无连续页占位「分析中」遮罩（lopdf 同步提供页尺寸，不需要异步采集）。单页栅格化失败写入状态条，不留白页占位。
- **外部验证**：Authenticode/公证、NVDA/IME 真机、macOS/Linux 实机与 `CAP-UPSTREAM-01` 私有补丁维持外部阻塞登记。
- 工作区改动未提交，交由用户确认后按项目提交规范提交。
