# GPUI 第二十六轮验收记录：Markdown 内联 HTML 白名单 + PDF 页面位图

> 2026-12-14 · 基线 `main` @ `136355f`（`qraft-gpui` 0.3.8）
> 口径沿用 `00-master-plan.md`：Tauri 版为功能真相源；GPUI 不做 DOM/JS 渲染。

## 1. 本轮交付

### 1.1 Markdown 内联 HTML 白名单预览

- `logic/markdown.rs` 新增行内 HTML 标签处理：
  - 白名单样式标签：`b/strong`、`i/em`、`s/del/strike`、`code`、`a[href]`、`br`；
  - `script` / `style` 整段丢弃，不执行、不显示内部文本；
  - `span/p/div/u/mark/sup/sub/...` 透明容器只丢标签；
  - 其余未知标签按源码文本保留，不执行也不吞内容；
  - `href` 只放行 `http(s)`、`mailto:` 与 `#` 锚点，`javascript:` 等一律丢弃。
- 行内 HTML 不再按原始标签文本显示，也不再需要 DOM/DOMPurify；HTML 块仍按源码
  文本显示（不执行）。
- 关于页能力文案同步：`cap_markdown_body` 改为「白名单内联 HTML」。

### 1.2 PDF 页面位图

- 新增 `logic/pdf_render.rs`：用纯 Rust `hayro 0.10` 把指定页栅格化为 PNG；
  不引入 PDFium/Chromium。
- `ui/tools/pdf_editor.rs`：当前页在后台线程渲染为 `RenderImage`，显示在逐页文本上方
  （320px 预览区，`ObjectFit::Contain`）；页号切换后旧任务结果按页号丢弃。
- 页面位图失败只影响预览，`logic::pdf` 的元数据/逐页文本仍可用；状态栏显示错误。
- 关于页能力文案同步：`cap_pdf_body` 改为「只读阅读器 + 页面位图」，仍明确
  不支持表单/批注/合并拆分。

### 1.3 Office Word 段落写回

- 新增共享 `logic/office_edit.rs`：扫描 `word/document.xml` 的 `<w:p>`，
  导出每段文本；写回时保留 `<w:pPr>` 与首个 `<w:rPr>`，其余 run 收敛为单 run。
- `ui/tools/office_editor.rs`：Word 文档工具栏新增「编辑文本 / 保存 DOCX」；
  编辑区每行一个段落，保存时另存 `<原文件名>-edited.docx`。
- 只改段落文本，不重建版式；表格单元格内的段落也按文档顺序处理。
- 关于页 Office 能力文案同步：xlsx 表格、docx 段落文本（可编辑另存）、pptx 大纲。

## 2. 质量门禁

```text
cargo test（qraft-gpui）                 586 passed / 0 failed
cargo clippy --all-targets -- -D warnings  exit 0
node scripts/check-gpui-parity.mjs        11/11
node scripts/gen-gpui-i18n.mjs --check    2338 keys，生成物一致
```

新增用例：

- `logic::markdown::tests::renders_whitelisted_inline_html_and_drops_scripts`
- `logic::markdown::tests::rejects_javascript_and_unknown_tags`
- `logic::markdown::tests::script_block_stays_inert_source_text`
- `logic::pdf_render::tests::renders_page_to_png`
- `logic::office_edit::tests::extracts_and_rewrites_paragraph_text`
- 既有 `exports_html_document_with_escaped_text` 保持通过（未知标签按源码文本保留）。

## 3. 仍保留的边界

- Markdown 仍非 WYSIWYG；不支持远程图片、图片粘贴；HTML 块仍按源码文本显示。
- PDF 仍不支持表单、批注、合并/拆分；页面位图为固定 320px 预览区、1.5× 栅格化。
- Office 仍不还原版式；xlsx 只读（无单元格编辑），Word 仅段落文本写回，
  未变更段落也会被收敛为单 run。
- `hayro` 版本与 desktop-rune 对齐（0.10），后续升级需两壳一起验证。
