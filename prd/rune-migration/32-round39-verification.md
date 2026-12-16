# Rune 第三十九轮验收：PDF 多文档标签

> 2026-12-16 · `desktop-rune` 0.3.8 · 基线 `main` @ `397656a`
> 范围：三壳评估计划 P1-1（Rune PDF 多文档标签补齐，对齐 GPUI 第 32 轮）。

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 多文档标签 | 通过：标签栏（标题/脏点/关闭）、同路径复用刷新、每标签页/缩放/范围/表单/标注快照 |
| 脏关闭确认 | 通过：取消 / 不保存 / 保存并关闭（有路径写回，无路径另存为） |
| 提取/合并新标签 | 通过：按范围提取、合并全部标签均生成无路径内存标签 |
| 内存字节数据流 | 通过：渲染/表单保存/标注写入/提取/合并均读活动 `pdf_bytes`，支持无路径标签 |
| 测试 | `cargo test` **475 passed / 0 failed / 2 ignored**（+4 PDF 标签用例）；46 工具 headless 冒烟通过 |
| 门禁 | `cargo fmt --check` 0；`cargo clippy --all-targets -- -D warnings` 0 |
| release 包体 | 2026-12-16 pinned 快照 `82bf8554` / `--locked` / `--no-default-features` 重建：exe 73,852,928 B（70.43 MiB）、便携 zip 28,364,587 B（27.05 MiB ≤28）、Setup 20,967,449 B（19.996 MiB ≤20）；`verify-portable` 4/4、installer 契约 OK |
| 性能 | 空载复测受同机后台负载影响未定稿，读数见 `docs/performance-baseline.md`「三壳同协议 2026-12-16 复测」节 |

## 2. 实现

- `ToolState` 新增 `pdf_bytes`、`pdf_tabs: Vec<PdfTab>`、`active_pdf_tab`、`pdf_close_confirm`；
  `PdfTab` 保存标题/路径/原始字节/解析文档/页码/缩放/连续模式/表单域与值/标注/页码范围/脏标记。
- `tools/documents.rs`：
  - `open_pdf_bytes` 打开内存标签；同路径（分隔符/大小写等价）复用并刷新；`switch_pdf_tab` 先写回当前快照再恢复目标标签；
  - `request_close_pdf_tab` 脏标签进入确认态，`cancel_pdf_close` / `discard_pdf_close` / `save_and_close_pdf_tab`；
  - `merge_pdf_tabs` 合并全部标签字节为无路径 `merged.pdf`；`extract_pdf_pages_to_tab` 提取范围到 `<stem>-pages.pdf`；
  - 渲染改为按 `pdf_bytes` 栅格化（`render_pdf_page_bytes`），保存表单/标注、拆分/提取、保存均不再依赖磁盘路径；
  - `load_document` 加载 PDF 时先保留当前工作区，成功后在 `install_pdf_tab` 内快照并激活新标签。
- `ui/documents.rs`：PDF 工具条新增「合并标签」；工具条下新增标签条与脏关闭确认条
  （`pdf-close-cancel` / `pdf-close-discard` / `pdf-close-save`）。

## 3. 测试与复现

```bash
cd apps/desktop-rune
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --bin qraft-rune every_tool_opens_and_renders
```

新增用例：

- `pdf_tabs_switch_preserves_state_and_reuses_same_path`
- `pdf_dirty_close_requires_confirmation_and_cancel_keeps_tab`
- `pdf_extract_and_merge_open_memory_tabs`
- `pdf_tabs_strip_renders_in_headless_view`（断言标签条、合并标签按钮、关闭确认条与保存按钮）

## 4. 边界

- 未实现标签键盘切换/中键关闭/ARIA 自动滚入（GPUI 第 32 轮已有）；本轮仅对齐多文档核心工作流。
- Office 多文档标签、Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap 仍保持既有边界。
