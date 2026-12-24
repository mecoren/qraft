# 能力降级决策表（需用户确认）

> 文档：`prd/gpui-migration/04-capability-decision-table.md`
> 版本：v1（2026-12-03）
> 用途：这是本次迁移**唯一需要用户拍板**的文档。确认后按 `00-master-plan.md` 直接编码，中途不再逐步请示；未确认项一律按本表「建议」执行并保留差异登记。
> 原则：**不静默砍功能、不做假实现**。缺失能力必须在工具 UI 可见、在 `01-ui-parity-inventory.md` 标 `降级(CAP-xx)` 或 `砍掉(CAP-xx)`。

---

## 0. 决策总览（请逐项选择 A/B/C）

| ID | 能力 | Tauri 现状（证据） | 建议决策 | 替代工作量 | 用户选择 |
| -- | ---- | ------------------ | -------- | ---------- | -------- |
| CAP-01 | 代码编辑器（Monaco 全家桶） | `apps/desktop-tauri/src/components/ui/code-editor.tsx`(1266 行)、`apps/desktop-tauri/src/tools/code-editor-workspace/`(15,045 行生产码)、`apps/desktop-tauri/src/components/text-diff/` | **重建核心 + 降级高级特性**（见 §1 子矩阵） | 大（M4+M6，约 6–8 批） | ☑ 同意（2026-12-04） |
| CAP-02 | PDF 编辑器 | `apps/desktop-tauri/src/tools/pdf/`(3,154 行) + `pdfjs-dist`/`pdf-lib`（`package.json:102-103`） | **降级**：只读元数据/逐页文本/当前页位图；按范围提取页、合并多文件、AcroForm 表单填写、叠加标注、页面转图片、50%–300% 缩放与多文档标签（同路径复用、关闭确认、合并全部、提取/合并新标签、每文档编辑态）已恢复；连续多页虚拟化于 2026-12-17 第二轮补齐；签名域编辑/外观流重建未做 | 中（降级 ~1 批；完整重建 +2–3 批 + pdfium 二进制） | ☑ 恢复只读 + 提取/合并（第 28 轮）+ 表单/标注/页转图片（第 30 轮）+ 缩放（第 31 轮）+ 多文档（第 32 轮） |
| CAP-03 | Office 编辑器（docx/xlsx/pptx） | `apps/desktop-tauri/src/tools/office/`(1,610 行) + `docx-preview`/`@e965/xlsx`（`package.json:87,36`） | **降级为数据视图**：多文档标签（同路径复用刷新、每文档编辑态）、xlsx 虚拟表格（可编辑单元格）、docx 段落文本、pptx 大纲文本；Word 段落写回 + xlsx 导出/单元格编辑已恢复，不渲染版式 | 中（~1–2 批） | ☑ 恢复只读 + Word 写回 / xlsx 导出（第 28 轮）+ 单元格编辑（第 31 轮）+ 多文档（第 32 轮） |
| CAP-04 | Markdown WYSIWYG | `apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx`(1770 行, TipTap/ProseMirror 14 个扩展) + `markdown-editor-pane.tsx`(465 行) | **降级**：源码编辑 + 受限预览（自研 Markdown 子集）；工具栏改为插入标记 | 中（~2 批） | ☑ 暂缓（先不做，2026-12-04） |
| CAP-05 | Mermaid / KaTeX 渲染 | `markdown-editor-pane.tsx:32` `renderMermaidIn`、`MarkdownEditor.tsx:55` katex.css | **砍掉渲染**（显示源码 + 提示），不内嵌 WebView | 小（仅提示与高亮） | ☑ 随 CAP-04 暂缓（2026-12-04） |
| CAP-06 | HTML 预览 | 现状无独立 HTML 渲染工具；`HtmlCodec` 仅编解码；Markdown 预览内联 HTML 由 TipTap 处理 | **砍掉渲染**：Markdown 预览中内联 HTML 按纯文本显示 | 小 | ☑ 随 CAP-04 暂缓（2026-12-04） |

> 若某项选「要求完整重建/内嵌 WebView」，属于范围扩张，会改写 `00-master-plan.md` 的 M7 工期与风险登记（R1/R11），需在确认时明确。

---

## 1. CAP-01 代码编辑器（子能力矩阵）

Tauri 现状：Monaco Editor（`apps/desktop-tauri/src/components/ui/code-editor.tsx` 1266 行封装；`apps/desktop-tauri/src/lib/monaco-loader-config.ts` 加载器；`apps/desktop-tauri/src/lib/editor-text-search.ts` 查找替换；`apps/desktop-tauri/src/components/text-diff/` diff 视图 + worker；`code-editor-workspace` 多标签工作区 15,045 行生产码 + 测试）。GPUI 无 JS 引擎，Monaco 不可用。

| 子项 | Tauri 实现 / 证据 | 决策 | GPUI 方案 | 理由 / 影响 |
| ---- | ----------------- | ---- | --------- | ----------- |
| CAP-01a 语法高亮 | Monaco 内置语言 + 自定义主题 | **重建**（首版 15 种语言） | gpui-component `highlighter`（syntect 后端 / 可选 tree-sitter feature）+ 语言注册表 | 工具编辑 JSON/YAML/TOML/XML/SQL/Markdown/HTML/JS/TS/Rust/CSS 等；高亮是编辑体验核心，不能砍 |
| CAP-01b 查找/替换（单文件） | `editor-text-search.ts`、Monaco find widget | **重建** | 自研查找栏（匹配计数、下一个/上一个、大小写/正则、替换/全部替换）+ 高亮区间 | M4 必须完成；无头测试断言匹配数 |
| CAP-01c 多标签 / 跨文件查找替换 | `code-editor-workspace`（标签、树、历史、面包屑、保存） | **重建**（M6，工作量最大） | 自研 workspace 视图 + 跨文件扫描（复用 `qraft-runtime` 行窗口/搜索） | 15,045 行生产码里大部分是这块；按 M6 分批，先多标签/打开/保存，后跨文件替换/diff |
| CAP-01d 多光标 | Monaco 原生 | **已实现（2026-12-12 第 21 轮，覆盖原「降级」决定）** | gpui-base 提供多选区内核 + 自研 Zed 命令层：Alt+点击 / Ctrl+Alt+↑↓ / 选中下次出现 / 选中全部出现 / 行命令；输入、删除、剪贴板、撤销按多选区执行 | 原「成本高、使用频率低」的评估被 gpui-base 0.12 内置多选区推翻；LSP 仍归 CAP-01g |
| CAP-01e 大文件（10 万行） | Monaco + `fs_large_file` 行窗口读取 | **重建** | 编辑器内部行索引（`Vec<&str>`/rope）+ 只绘制可见行；大文件走只读窗口（复用 Rust 行扫描） | 验收 A7 要求 10 万行输入；M4 先 1 万行，M6 达标 |
| CAP-01f 语言检测 | Monaco 按扩展名 + 内容启发 | **重建（简化）** | 扩展名映射表（复用 `code-editor-workspace/languageMap.ts` 思路）+ 简单内容探测（`{`/`[`/`<?xml` 等） | 首版不追求 Monaco 全语言表 |
| CAP-01g 代码折叠 / Minimap / 补全 / 悬浮提示 | Monaco 原生 | **核心已补齐；LSP 语义补全保留降级** | 折叠、括号配对着色、吸顶滚动、Minimap（画布绘制 + 点击/拖动滚动 + >200k 自动关闭）、词级 completion/hover 均已接入；LSP 语义补全仍登记 `DIFF-CAP-01g` | 2026-12-17 更新：除 Monaco 级语义语言服务外，编辑器导航类能力已全部落地 |
| CAP-01h 右键菜单 | Monaco context menu | **重建** | 自绘右键菜单（剪切/复制/粘贴/全选/跳转行/格式化/编码） | 依赖菜单基建（M2） |
| CAP-01i 编码检测/切换 | `apps/desktop-tauri/src/lib/text-encodings.ts` + Rust `text_encoding` | **重建** | 复用 `qraft-runtime::media::text_encoding`；状态栏选择器 | 已有 Tauri-free 逻辑，成本低 |
| CAP-01j diff 视图 | `apps/desktop-tauri/src/components/text-diff/`（worker 计算） | **重建** | 行级 diff（`similar` crate）+ 双栏/内联着色；worker 改后台 executor | M6；text_compare/duplicate_detector 共用 |
| CAP-01k 文件监视/外部变更提示 | `notify` + `useExternalChangeHint` | **重建** | `notify`（已为依赖）+ 事件转发 | M6 |
| CAP-01l 格式化/命名风格命令 | `namingCaseCommand.ts` 等 | **重建** | 纯函数移植（先写测试） | 属纯逻辑，M4 可完成 |

**影响**：`<CodeEditor` 63 处使用点全部改用 GPUI `widgets/code_editor.rs`；`code-editor-workspace` 19.8k 行（含测试）需按 M6 重写；不接受 Monaco 通过 WebView 托管（目标禁止 `gpui-webview` 捷径）。

---

## 2. CAP-02 PDF

**Tauri 现状**：`apps/desktop-tauri/src/tools/pdf/` 3,154 行；渲染用 `pdfjs-dist`（`package.json:103`，canvas 渲染 + 文本层 + 表单覆盖层），编辑用 `pdf-lib`（`:102`，合并/拆分/旋转/加密？），表单 `pdfForm.ts`、页面 `pdfOps.ts`、覆盖层 `pdfOverlay.ts`。后端只读字节（`fs_read_pdf` 返回 base64，`commands/fs.rs:1239`）。

**GPUI 选项**：

| 选项 | 内容 | 成本/风险 |
| ---- | ---- | --------- |
| A 完整重建 | `pdfium-render` + 随包分发 `pdfium.dll`（约 10–15MB），渲染/文本层/缩略图；编辑用 `lopdf` 自研（合并/拆分/旋转/删除页） | 二进制+许可+FFI 稳定性；+2–3 批；pdfium 是 Chromium 组件（BSD 许可，可分发） |
| B 降级（建议） | 只读：文档信息 + 文本提取（`lopdf`/`pdfium` 二选一，若只用文本可用纯 Rust `lopdf`）+ 页数/尺寸；**不做**页面渲染、表单填写、页面编辑；UI 显示「GPUI 版暂不支持 PDF 预览」 | 约 1 批；工具仍可读文件与元信息 |
| C 砍掉 | 隐藏工具入口 | 不推荐（PDF 是常用工具） |

**建议**：B 首版锁定；A 作为 M7 选项，届时按用户是否愿意承担 pdfium 分发改判。

---

## 3. CAP-03 Office

**Tauri 现状**：`apps/desktop-tauri/src/tools/office/` 1,610 行；`docx-preview` 渲染 docx（`package.json:87`），`@e965/xlsx` 解析 xlsx（`:36`），`pptxModel.ts` 处理 pptx，`docxEdit.ts` 支持文本编辑后回写；后端只读字节（`fs_read_office`，`commands/fs.rs:1459`）。

**GPUI 选项**：

| 选项 | 内容 | 成本/风险 |
| ---- | ---- | --------- |
| A 重建渲染 | 自研 docx 版式（段落/表格/图片）+ xlsx 网格 + pptx 幻灯片预览 | 版式还原不可行（约等于写简化 Word 渲染器），不推荐 |
| B 降级（建议） | 只读数据视图：xlsx/csv → 虚拟表格（`calamine`）；docx → 段落/标题/表格文本（`docx-rs` 或自研 OOXML 解析）；pptx → 幻灯片文本大纲；**不做**版式渲染与回写编辑；提供「导出为 CSV/纯文本」 | 约 1–2 批；读取能力对开发者实用 |
| C 砍掉 | 隐藏工具 | 不推荐 |

**建议**：B。另注：`docxEdit`/`xlsxModel` 的「编辑后保存」能力在 B 下不保留，登记 `DIFF-CAP-03`。
**2026-12-15 第 31 轮修订**：`xlsxModel` 的单元格编辑已恢复（编辑矩阵 + 导出 xlsx，截断大表只读），`DIFF-CAP-03` 范围缩小为「版式渲染与公式计算」；Word 段落写回见第 26 轮。

---

## 4. CAP-04 Markdown WYSIWYG

**Tauri 现状**：`apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx` 1770 行，TipTap/ProseMirror 14 个扩展（`StarterKit`、表格、任务列表、代码块 lowlight、图片、占位符等，`MarkdownEditor.tsx:19-55`）；预览 pane 465 行，含 mermaid 懒渲染（`markdown-editor-pane.tsx:32`）与 KaTeX（`MarkdownEditor.tsx:55`）。

**GPUI 选项**：

| 选项 | 内容 | 成本/风险 |
| ---- | ---- | --------- |
| A 重建 WYSIWYG | 自研富文本编辑器（块模型、输入规则、拖拽、撤销、粘贴 HTML/Markdown） | 相当于重写 ProseMirror，>2 人月，不建议 |
| B 降级（建议） | 双栏：左侧源码编辑（CodeEditor + Markdown 高亮），右侧受限预览（自研渲染子集：标题/粗斜体/列表/任务列表/引用/代码块/GFM 表格/链接/图片/分隔线/脚注不做）；工具栏命令（加粗/斜体/标题/列表）改为**插入/包裹 Markdown 标记**；Mermaid/KaTeX 显示源码 | 约 2 批；对「写 Markdown」仍可用，失去所见即所得 |
| C 砍掉 | 只保留通用 text_editor 打开 .md 源码 | 不推荐（Markdown 是常用工具） |

**建议**：B。验收口径：源码编辑 + 预览子集正确渲染；工具栏命令映射为标记插入；不支持的内联 HTML/Mermaid/KaTeX 以代码块/纯文本呈现且 UI 提示。

> **2026-12-12 第 21 轮更新**：B 档保留，但预览能力增强——行间公式 `$$…$$` 用 `ratex-gpui`（KaTeX 移植，MIT）栅格化；Mermaid 围栏用 `mermaid-svg`（MIT，23 类）渲染 SVG 后经 gpui `SvgRenderer` 栅格化。行内公式与内联 HTML 仍按源码；WYSIWYG 仍不重建。

---

## 5. CAP-05 Mermaid / KaTeX

- Tauri：`markdown-editor-pane.tsx:32` 动态加载 mermaid 渲染；KaTeX 由 TipTap 扩展 + CSS 渲染。
- GPUI：无 JS 运行时，无法执行 mermaid/katex。
- **建议决策：砍掉渲染**。Markdown 预览把 ```mermaid / $…$ 按代码块/纯文本显示，并在设置「关于 GPUI 版」列出限制。内嵌 WebView 方案不采纳（目标禁止 `gpui-webview` 捷径，且引入 Chromium 运行时与体积）。
- **2026-12-12 第 21 轮修订**：原「砍掉渲染」被纯 Rust 渲染引擎推翻——行间 KaTeX 用 `ratex-gpui`，Mermaid 用 `mermaid-svg`（23 类）→ SVG → gpui `SvgRenderer`；均不引入 JS/WebView。仍不支持的：行内 `$…$`、Mermaid 解析失败时的降级（回退源码块）、内联 HTML。
- 影响：仅 Markdown 工具与文档预览；`DIFF-CAP-05` 范围缩小为「行内公式 / 内联 HTML」。

---

## 6. CAP-06 HTML 预览

- Tauri 现状：无独立 HTML 渲染工具（`HtmlCodec.tsx` 仅编解码）；HTML 渲染只发生在 Markdown 预览内（TipTap 处理内联 HTML）。
- **建议决策：砍掉渲染**。Markdown 预览中内联 HTML 按纯文本显示（不做 sanitize 后渲染，因为没有渲染引擎）；`HtmlCodec` 保持纯编解码（不受影响）。
- 影响：小；登记 `DIFF-CAP-06`。

---

## 7. 不在本表确认范围、按「重建」执行的能力

以下均为 GPUI 侧可完整重建、不涉及产品取舍（详见 `00-master-plan.md` §4.7 与 `03-backend-service-map.md`）：

- 主题（7 palette + 亮暗 + token）、字体与字体选择器、i18n（zh/en）、侧栏/标题栏/工具菜单栏/欢迎页/扩展页、命令面板/全局搜索/历史面板/设置/关于、模态栈与快捷键、剪贴板检测条、Toast/Tooltip/右键菜单。
- 46 个工具中除 CAP-02/03/04 涉及的 3 个重资产工具外，其余 43 个工具主路径：**全部重建**（含 10 个 Rust 后端工具、图片/二维码/视频转 GIF/表格/树/diff 等）。
- 系统集成：单实例、文件关联、拖放、窗口状态、系统对话框、Shell 打开、字体枚举、更新检查（自动安装见 `00` §4.7 首版降级说明）。
- 数据：`config.json`/`history.jsonl`/`.window-state.json` 共用，`prefs.json` 首次导入（只读解析 Tauri localStorage）。

> 唯一例外：更新器的「自动下载安装」首版降级为「检查更新 + 打开下载页」，待 M8 决定是否实现签名校验安装（不阻塞日常使用）。

---

## 8. 确认清单（用户回复）

请对以下 6 项给出选择（可直接回复「全部按建议」）：

1. **CAP-01 代码编辑器**：同意「重建核心 + 降级多光标/折叠/Minimap/补全」？（建议：同意）
2. **CAP-02 PDF**：同意「首版只读降级，渲染/编辑 M7 再定」？（建议：同意；若要完整重建请说明接受 pdfium 分发）
3. **CAP-03 Office**：同意「只读数据视图（表格/文本/大纲），不渲染版式、不回写」？（建议：同意）
4. **CAP-04 Markdown**：同意「源码 + 受限预览，失去 WYSIWYG」？（建议：同意）
5. **CAP-05 Mermaid/KaTeX**：同意「砍掉渲染，显示源码」？（建议：同意）
6. **CAP-06 HTML 预览**：同意「不提供 HTML 渲染」？（建议：同意）

回复后立即进入 `00-master-plan.md` 的 M0，按 §6 每批协议执行。

---

## 9. 用户确认记录（2026-12-04）

用户答复：

| 项 | 决定 | 对范围的影响 |
| -- | ---- | ------------ |
| CAP-01 代码编辑器 | 同意「重建核心 + 降级多光标/折叠/Minimap/补全」 | 按 §1 子矩阵执行 |
| CAP-02 PDF | **恢复只读入口 + 提取/合并 + 轻编辑** | 第 18 轮恢复 `pdf_editor`；第 28 轮补按范围提取页与合并多文件；第 30 轮补表单/标注/页转图片；第 31 轮补缩放；第 32 轮补多文档标签/关闭确认/合并全部/提取新标签；版式渲染、签名域编辑与外观流重建仍按 CAP-02 保留（连续多页虚拟化已于 2026-12-17 第二轮补齐） |
| CAP-03 Office | **恢复只读入口 + Word 写回 + xlsx 编辑/导出** | 第 18 轮恢复 `office_editor`；第 26 轮补 DOCX 段落写回；第 28 轮补 xlsx 导出；第 31 轮补单元格编辑；第 32 轮补多文档标签与每文档编辑态；版式渲染仍按 CAP-03 保留 |
| CAP-04 Markdown | **恢复源码 + 受限预览** | 第 18 轮恢复 `markdown_editor`；WYSIWYG 仍按 CAP-04 暂缓 |
| CAP-05/06 | 随 CAP-04 暂缓 | 无 Markdown 编辑器则 Mermaid/KaTeX/HTML 渲染问题不存在；不再单列实现 |

结论：GPUI 交付范围 = 43 个工具（46 − pdf/office/markdown）。`00-master-plan.md` 已同步：G2/G7/A4、§3 popout、§4.2/§4.7、M6/M7、§5 口径、§5.1、§9.1、§10。本表其余「建议」内容（如 CAP-01 子矩阵细节、CAP-02/03 的完整重建选项）保留作为将来恢复时的参考。

---

## 10. 实现期新增降级（2026-12-05，GPUI 原生壳）

以下两项在实现中无法在本会话内达成与 Tauri 版等价的完整能力，按「不静默砍、UI 可见、台账登记」原则记录：

| ID | 能力 | Tauri 现状 | GPUI 交付形态 | 影响 / 后续 |
| -- | ---- | ---------- | ------------- | ----------- |
| CAP-07 | 视频转 GIF 的解码侧 | 前端 `<video>` + canvas 逐帧抽取（WebView 原生解码 mp4/webm 等） | **已接入 Windows Media Foundation 真实解码**（MTA COM、RGB32→RGBA、按帧率抽帧）；GIF 编码管线（GIF89a + 中位切分 + LZW）保留；非 Windows 仍显示解码器提示 | 不影响 GIF 编码质量；非 Windows 平台可后续接 ffmpeg sidecar |
| CAP-09 | 图片/视频工具的 Ctrl+V 粘贴 | 截图后直接 Ctrl+V 或拖放 | 已接入 OS 文件拖放（`on_drop::<ExternalPaths>`）、文件选择与**剪贴板图片粘贴**（image_converter / png_compressor / qrcode_tool / image_metadata）；文本粘贴不拦截 | 主路径与 Tauri 一致；视频工具仍以文件输入为主 |
| CAP-08 | 文本编辑器工作区 | Monaco + 多光标/折叠/Minimap/LSP/语法高亮 + 跨文件查找替换 + 文件监视 + 编码切换 | 多标签、新建/打开/保存/另存、查找计数与全部替换、状态栏、5MB 字节上限、二进制/非 UTF-8 拒绝；**无语法高亮/多光标/折叠/跨文件替换** | 属 CAP-01 已批准降级的落地范围；纯文本编辑主路径可用 |

---

## 11. 2026-12-13 状态更新

| ID | 能力 | 当前状态 |
| -- | ---- | -------- |
| CAP-08 | 文本编辑器 | 已补齐语法高亮、多光标、缩进折叠（Ctrl+Shift+[ / ]、Ctrl+Alt+[ / ]）、括号配对高亮、词级补全/hover，以及 2026-12-17 新增的括号配对着色、吸顶滚动与 Minimap（点击/拖动滚动，>200k 自动关闭）；仍缺 Monaco 级 LSP 语义补全。 |
| CAP-12 | 编辑器词级补全/hover | 已在 `EditorState::lsp_mut()` 挂载 `WordCompletionProvider` / `WordHoverProvider`：当前文档词级补全（Ctrl+Space 或输入标识符自动触发）与标识符 hover；仍非 LSP 语义补全。 |
| CAP-13 | Markdown 行内公式/本地图片 | `pulldown-cmark` 已保留 `InlineMath` run，用 RaTeX 栅格化；本地相对路径/`file://` 图片经 GPUI 图片管线加载，远程 URL 不联网并显示占位符。 |
| CAP-10 | GPUI 发布形态 | **便携归档 + Windows 未签名 NSIS 安装器**；仍不提供代码签名与公证，二者不纳入双壳对齐目标。Windows 更新复用 Tauri `latest.json` + NSIS 验签链路；发布物料含 SBOM 与 SHA256SUMS。 |
| CAP-11 | 双壳偏好 | `prefs.json` 与 `config.json.tool_prefs.shell_ui` 带 `updatedAt` / `source` 双向同步，最后写入者胜出。 |
| CAP-UPSTREAM-01 | GPUI Kit 上游私有补丁缺口 | 第 67 轮将 `gpui-kit = =1.1.0` 切换到 GPUI Fast 后端（`gpui-fast 0.1.24`，`Cargo.lock` 同时锁定官方 `gpui 0.3.0`，无 `gpui-pre`）。Argus 在 `gpui-pre 0.3.15` 上的三项私有补丁没有对应实现：① `hover_fills_in_place`（hover 原地改 scene quad，不重绘视图）→ 改为缓存 region 内通知重绘，窗口其他区域仍重放；② `paint_transform` / `LiveTransformValue`（布局与命中区保持终态、仅绘制期位移/缩放/透明）→ 浮层改淡入淡出、页面切换与工具卡上浮改相对定位偏移，图标缩放改尺寸；③ `set_content_zoom`（整窗内容缩放）→ 字号档位改根插件 rem 基准 + theme.font_size。视觉终态/功能仍可用，但动效路径与缩放范围与 Argus 不等价；若 Argus 升级或官方补齐 API 再迁移。原 `vendor/gpui_platform_windows` 按需帧补丁只作用于官方 `gpui 0.3.0` Windows 后端，GPUI Fast 后端起用后不再进入依赖图；`vendor/ratex-gpui` 已改接 `gpui-fast =0.1.24`。 | 

## 12. 2026-12-17 状态更新（编辑器显示项与 Markdown 工作区）

| ID | 能力 | 当前状态 |
| ---- | ---- | -------- |
| CAP-01g | 编辑器导航与显示 | 括号配对着色（按嵌套深度 6 色）、吸顶作用域条、Minimap（画布缩略图 + 视口框 + 点击/拖动滚动）已实现并支持设置热更新；Minimap 对 >200,000 字符自动关闭，分析缓存上限 1,000,000 字节。LSP 语义补全仍保留为降级项。 |
| CAP-04 | Markdown 工作区 | 保留源码 + 受限预览（不重建 ProseMirror WYSIWYG），新增：可折叠可拖拽大纲与点击联动、多文档标签（新建/固定排序/中键与 × 关闭/脏关闭保护）、`tool_prefs.markdown_preview_docs_v1` 共享槽位还原与防抖持久化、5 套排版主题、分屏/源码/预览切换、复制富文本（HTML + 纯文本）、导出 Markdown/HTML 与复制 HTML 源码。 |

## 13. 2026-12-17 第二轮状态更新（Markdown 工作区与 PDF 连续多页）

| ID | 能力 | 当前状态 |
| ---- | ---- | -------- |
| CAP-02 | PDF 阅读/编辑 | 连续多页虚拟化已落地：68/32 可拖拽分栏（左查看器 + 右表单/标注/页面操作三区）、连续滚动 slot、仅渲染可见页 ±1 屏并释放滚出页位图、页尺寸推导占位高度、工具栏保存/页码/缩放与空态引导对齐 Tauri；仍保留签名域只读、无版式级渲染、打开上限 20MB（Tauri 100MB）与 pdf.js 高级字体/CJK 差异。 |
| CAP-04 | Markdown 工作区 | 保持源码 + 受限预览（不重建 ProseMirror WYSIWYG），补齐标签右键菜单（激活/固定/重命名/关闭）、重命名输入条、未保存三选与固定标签二选关闭确认、「保存并关闭」写盘后收起、首次无草稿注入中英示例文档、路径面包屑栏，以及 Tauri 同款状态栏（源码行列 / 预览章节、选区字数、字数汇总+阅读时间、编码、大小）；源码窗不再重复挂 CodeEditor 状态栏。 |
| CAP-01g | 编辑器导航与显示 | 维持 2026-12-17 第一轮状态（括号配对着色、吸顶滚动、Minimap、设置热更新）；LSP 语义补全仍登记为降级项。 |
