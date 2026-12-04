#!/usr/bin/env node
// 把 2026-12-04 用户能力决策写入 00/04 计划文档（一次性脚本，保留以便追溯）。
import fs from 'node:fs';

const root = new URL('../../..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const p00 = `${root}/prd/gpui-migration/00-master-plan.md`;
const p04 = `${root}/prd/gpui-migration/04-capability-decision-table.md`;

function patch(file, pairs) {
  let text = fs.readFileSync(file, 'utf8');
  for (const [from, to] of pairs) {
    if (!text.includes(from)) throw new Error(`${file}: 未找到片段 → ${from.slice(0, 60)}`);
    text = text.replace(from, to);
  }
  fs.writeFileSync(file, text, 'utf8');
  console.log(`patched ${file} (${pairs.length} replacements)`);
}

patch(p00, [
  ['优先把「47 个工具主路径', '优先把「46 个工具主路径'],
  [
    '把重资产渲染（PDF/Office/Markdown WYSIWYG/Mermaid/KaTeX/HTML 预览）作为**显式决策项**交给用户，不静默砍。',
    '重资产渲染（PDF/Office/Markdown WYSIWYG/Mermaid/KaTeX/HTML 预览）已作为显式决策项交用户确认（见 `04` §9），不静默砍。',
  ],
  [
    '3. **两个必须先定的事**：`04-capability-decision-table.md` 的能力取舍（PDF/Office/Markdown/Mermaid/KaTeX/HTML 预览，共 6 项 + 编辑器子能力）；`qraft-runtime` 下沉范围（见 §4.4）。其余能力均可重建。',
    '3. **已定的事**：`04` 能力取舍已确认（CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 随之暂缓）；`qraft-runtime` 下沉范围见 §4.4。其余能力均可重建。',
  ],
  [
    '| G2 | 功能对齐 | 46 个已注册工具的主路径、壳层五页（Welcome/Extensions/HistoryPanel/CommandPalette/SearchDialog 所属浮层）+ Settings/About/ClipboardDetectBar/ToolPanel + popout 窗口（46 工具均可弹出；5 个有自定义尺寸）全部可用 |',
    '| G2 | 功能对齐 | 43 个纳入范围工具的主路径（Tauri 46 个中 pdf/office/markdown 三个入口按用户决策不实现）、壳层五页（Welcome/Extensions/HistoryPanel/CommandPalette/SearchDialog 所属浮层）+ Settings/About/ClipboardDetectBar/ToolPanel + popout 窗口（范围内工具均可弹出；text_compare/text_editor 1100×720，其余 900×640）全部可用 |',
  ],
  ['| G7 | 可日常使用 | release 二进制完成 46 工具主路径；', '| G7 | 可日常使用 | release 二进制完成 43 个纳入范围工具的主路径；'],
  ['| A4 | 可直接用 | release 二进制完成 46 个工具主路径（每工具至少 1 条主路径 + 1 条错误路径）；', '| A4 | 可直接用 | release 二进制完成 43 个纳入范围工具的主路径（每工具至少 1 条主路径 + 1 条错误路径）；'],
  [
    '| popout 窗口 | 46 工具均可弹出（`isPopoutSupported` = 目录条目非 special，`src/lib/popout-window.ts:52`）；5 个声明 `popoutSize`：text_compare 1100×720（tool-catalog.ts:496）、markdown_editor 1000×720（:516）、pdf_editor 1100×760（:589）、office_editor 1100×720（:615）、text_editor 1100×720（:566）；其余缺省 900×640 |',
    '| popout 窗口 | 范围内 43 工具均可弹出（`isPopoutSupported` = 目录条目非 special，`src/lib/popout-window.ts:52`）；Tauri 基线 5 个声明 `popoutSize`，仍在范围的是 text_compare 1100×720（tool-catalog.ts:496）、text_editor 1100×720（:566），其余 900×640（markdown/pdf/office 的尺寸随工具砍掉） |',
  ],
  ['    tools/                 # 46 个工具视图（按域分子目录，与 src/tools 结构对应）', '    tools/                 # 43 个工具视图（仅纳入范围者；按域分子目录，与 src/tools 结构对应）'],
  [
    '| 多窗口 / popout | WebviewWindow（`isPopoutSupported` 对 46 个工具全开：`src/lib/popout-window.ts:52`）',
    '| 多窗口 / popout | WebviewWindow（`isPopoutSupported` 对范围内 43 个工具全开：`src/lib/popout-window.ts:52`）',
  ],
  [
    '| **M6** | 编辑器与代码工作区（2 工具） | `code-editor-workspace` 多标签、跨文件查找替换、diff 视图、打开/保存/另存、编码切换、文件监视、大文件窗口化；Markdown 编辑器按 CAP-04 降级形态（源码 + 受限预览）；text_compare/duplicate_detector 的 diff 渲染 |',
    '| **M6** | 编辑器与代码工作区（1 工具） | `code-editor-workspace` 多标签、跨文件查找替换、diff 视图、打开/保存/另存、编码切换、文件监视、大文件窗口化；text_compare/duplicate_detector 的 diff 渲染（Markdown 编辑器按用户决策暂缓，不在本版） |',
  ],
  [
    '| **M7** | 重资产与降级落地（7 工具） | PDF/Office/图像/视频类工具与 Mermaid/KaTeX/HTML 预览按 `04` 决策实现「重建/降级/砍掉」（Markdown 的 CAP-04 降级在 M6）；差异表逐项闭环；受影响工具显式 UI 提示 |',
    '| **M7** | 重资产落地（5 工具） | color_blindness/image_converter/png/image_metadata/video_to_gif 全量重建；pdf/office/markdown 入口按 `04` 决策砍掉/暂缓（不实现视图，仅登记差异）；差异表逐项闭环 |',
  ],
  [
    '> **工具级里程碑口径**：以 `01-ui-parity-inventory.md` 每工具台账行的多数里程碑为准，合计 46 = M3 20 + M4 10 + M5 7 + M6 2（text_editor、markdown_editor）+ M7 7。',
    '> **工具级里程碑口径**：以 `01-ui-parity-inventory.md` 每工具台账行的多数里程碑为准。Tauri 基线 46 = M3 20 + M4 10 + M5 7 + M6 2（text_editor、markdown_editor）+ M7 7；**GPUI 范围 43 = M3 20 + M4 10 + M5 7 + M6 1（text_editor）+ M7 5（color_blindness/image_converter/png/image_metadata/video_to_gif）**，pdf/office/markdown 三工具台账行状态改为砍掉(CAP-02/03/04)。',
  ],
  ['| B10 | M7 | 降级项与差异闭环 |', '| B10 | M7 | 图像/视频 5 工具与差异闭环 |'],
  [
    '| CAP-01..06 | 能力降级决策（编辑器子矩阵 / PDF / Office / Markdown / Mermaid·KaTeX / HTML 预览） | `04-capability-decision-table.md` | 待用户确认；实现后在工具 UI 可见限制提示 |',
    '| CAP-01..06 | 能力降级决策（编辑器子矩阵 / PDF / Office / Markdown / Mermaid·KaTeX / HTML 预览） | `04-capability-decision-table.md` §9 | **2026-12-04 用户确认**：CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 暂缓 |',
  ],
  ['    smoke.md                # 46 工具主路径勾选', '    smoke.md                # 43 工具主路径勾选'],
]);

patch(p04, [
  [
    '| CAP-01 | 代码编辑器（Monaco 全家桶） | `src/components/ui/code-editor.tsx`(1266 行)、`src/tools/code-editor-workspace/`(15,045 行生产码)、`src/components/text-diff/` | **重建核心 + 降级高级特性**（见 §1 子矩阵） | 大（M4+M6，约 6–8 批） | ☐ 同意 ☐ 改为更激进降级 ☐ 其他 |',
    '| CAP-01 | 代码编辑器（Monaco 全家桶） | `src/components/ui/code-editor.tsx`(1266 行)、`src/tools/code-editor-workspace/`(15,045 行生产码)、`src/components/text-diff/` | **重建核心 + 降级高级特性**（见 §1 子矩阵） | 大（M4+M6，约 6–8 批） | ☑ 同意（2026-12-04） |',
  ],
  [
    '| CAP-02 | PDF 编辑器 | `src/tools/pdf/`(3,154 行) + `pdfjs-dist`/`pdf-lib`（`package.json:102-103`） | **降级**：首版只读信息/文本/页面导航；渲染与编辑进 M7 决策 | 中（降级 ~1 批；完整重建 +2–3 批 + pdfium 二进制） | ☐ 同意降级 ☐ 要求完整重建 ☐ 砍掉 |',
    '| CAP-02 | PDF 编辑器 | `src/tools/pdf/`(3,154 行) + `pdfjs-dist`/`pdf-lib`（`package.json:102-103`） | **降级**：首版只读信息/文本/页面导航；渲染与编辑进 M7 决策 | 中（降级 ~1 批；完整重建 +2–3 批 + pdfium 二进制） | ☑ 砍掉工具入口（2026-12-04） |',
  ],
  [
    '| CAP-03 | Office 编辑器（docx/xlsx/pptx） | `src/tools/office/`(1,610 行) + `docx-preview`/`@e965/xlsx`（`package.json:87,36`） | **降级为只读数据视图**：xlsx/csv→虚拟表格、docx→段落文本、pptx→大纲文本；不渲染版式 | 中（~1–2 批） | ☐ 同意降级 ☐ 砍掉 ☐ 其他 |',
    '| CAP-03 | Office 编辑器（docx/xlsx/pptx） | `src/tools/office/`(1,610 行) + `docx-preview`/`@e965/xlsx`（`package.json:87,36`） | **降级为只读数据视图**：xlsx/csv→虚拟表格、docx→段落文本、pptx→大纲文本；不渲染版式 | 中（~1–2 批） | ☑ 砍掉工具入口（2026-12-04） |',
  ],
  [
    '| CAP-04 | Markdown WYSIWYG | `src/tools/markdown-editor/MarkdownEditor.tsx`(1770 行, TipTap/ProseMirror 14 个扩展) + `markdown-editor-pane.tsx`(465 行) | **降级**：源码编辑 + 受限预览（自研 Markdown 子集）；工具栏改为插入标记 | 中（~2 批） | ☐ 同意降级 ☐ 砍掉 WYSIWYG 纯源码 ☐ 其他 |',
    '| CAP-04 | Markdown WYSIWYG | `src/tools/markdown-editor/MarkdownEditor.tsx`(1770 行, TipTap/ProseMirror 14 个扩展) + `markdown-editor-pane.tsx`(465 行) | **降级**：源码编辑 + 受限预览（自研 Markdown 子集）；工具栏改为插入标记 | 中（~2 批） | ☑ 暂缓（先不做，2026-12-04） |',
  ],
  [
    '| CAP-05 | Mermaid / KaTeX 渲染 | `markdown-editor-pane.tsx:32` `renderMermaidIn`、`MarkdownEditor.tsx:55` katex.css | **砍掉渲染**（显示源码 + 提示），不内嵌 WebView | 小（仅提示与高亮） | ☐ 同意 ☐ 要求内嵌 WebView 方案（另立项） |',
    '| CAP-05 | Mermaid / KaTeX 渲染 | `markdown-editor-pane.tsx:32` `renderMermaidIn`、`MarkdownEditor.tsx:55` katex.css | **砍掉渲染**（显示源码 + 提示），不内嵌 WebView | 小（仅提示与高亮） | ☑ 随 CAP-04 暂缓（2026-12-04） |',
  ],
  [
    '| CAP-06 | HTML 预览 | 现状无独立 HTML 渲染工具；`HtmlCodec` 仅编解码；Markdown 预览内联 HTML 由 TipTap 处理 | **砍掉渲染**：Markdown 预览中内联 HTML 按纯文本显示 | 小 | ☐ 同意 ☐ 其他 |',
    '| CAP-06 | HTML 预览 | 现状无独立 HTML 渲染工具；`HtmlCodec` 仅编解码；Markdown 预览内联 HTML 由 TipTap 处理 | **砍掉渲染**：Markdown 预览中内联 HTML 按纯文本显示 | 小 | ☑ 随 CAP-04 暂缓（2026-12-04） |',
  ],
  [
    '回复后立即进入 `00-master-plan.md` 的 M0，按 §6 每批协议执行。',
    '回复后立即进入 `00-master-plan.md` 的 M0，按 §6 每批协议执行。\n\n---\n\n## 9. 用户确认记录（2026-12-04）\n\n用户答复：\n\n| 项 | 决定 | 对范围的影响 |\n| -- | ---- | ------------ |\n| CAP-01 代码编辑器 | 同意「重建核心 + 降级多光标/折叠/Minimap/补全」 | 按 §1 子矩阵执行 |\n| CAP-02 PDF | **砍掉工具入口** | GPUI 壳不实现 pdf_editor；代码保留在 Tauri 壳；台账 28 行状态=砍掉(CAP-02) |\n| CAP-03 Office | **砍掉工具入口** | GPUI 壳不实现 office_editor；台账 22 行状态=砍掉(CAP-03) |\n| CAP-04 Markdown | **暂缓（先不做）** | GPUI 壳本版不实现 markdown_editor；台账对应行状态=砍掉(CAP-04)，后续可恢复 |\n| CAP-05/06 | 随 CAP-04 暂缓 | 无 Markdown 编辑器则 Mermaid/KaTeX/HTML 渲染问题不存在；不再单列实现 |\n\n结论：GPUI 交付范围 = 43 个工具（46 − pdf/office/markdown）。`00-master-plan.md` 已同步：G2/G7/A4、§3 popout、§4.2/§4.7、M6/M7、§5 口径、§5.1、§9.1、§10。本表其余「建议」内容（如 CAP-01 子矩阵细节、CAP-02/03 的完整重建选项）保留作为将来恢复时的参考。',
  ],
]);

console.log('done');
