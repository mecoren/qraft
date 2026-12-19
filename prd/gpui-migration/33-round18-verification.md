# 第十八轮验收（M9 收口：恢复 PDF / Office / Markdown 三个目录入口）

> 输入：`32-round18-completion-plan.md`；2026-12-11 目录/依赖/渲染能力审计。
> 口径：布局与目录结构以 Qraft Tauri+React 为基准；组件工艺与运行时性能以 Argus 为基准。
> 边界：GPUI 无 JS/WebView 运行时，三个工具按 CAP-02/03/04 的 CAP-B 档交付；工具内可见能力说明，不静默假装完整。
> 证据：截图只在桌面解锁后本地留存（`evidence/r18-*.png`，gitignore）；本文只记录文字结论与命令结果。

## 1. 本轮交付

### 1.1 目录与侧栏

| 项 | 交付 |
| -- | ---- |
| 三个入口恢复 | `CUT_TOOL_IDS` 清空；`catalog::tools()` 与 `visible_tools()` 均为 46 项；侧栏出现「编辑器」分类 |
| 欢迎页 | 工具总数显示 46；最近/收藏/分类统计随目录派生 |
| 搜索/命令面板 | 三个工具可被侧栏搜索、全局搜索与命令面板命中并打开 |
| 工具注册 | `tool_views!` 注册 `MarkdownEditorView` / `PdfEditorView` / `OfficeEditorView`；`QRAFT_GPUI_TOOL` 可直接启动 |
| 文件路由 | 启动参数 / 第二实例转发 / 整窗拖放按扩展名路由：`.pdf` → PDF，docx/xls/xlsx/ppt/pptx 等 → Office，`.md/.markdown` → Markdown，其余 → 文本编辑器 |
| 门禁脚本 | `check-gpui-tools` 46/46；`gpui-smoke.ps1` 不再排除三个工具（46 项冒烟） |

### 1.2 Markdown 编辑器（CAP-04 CAP-B）

| 项 | 交付 |
| -- | ---- |
| 源码编辑 | `EditorState`（Markdown 高亮、行号、状态栏）；打开/拖放 `.md`，保存/另存为，mtime 冲突二次确认 |
| 受限预览 | `logic/markdown` 事件流 → 标题/段落/强调/删除线/行内代码/链接/代码块/引用/嵌套列表/任务列表/GFM 表格/分隔线/HTML 源码块；150ms 防抖 |
| 工具栏 | 加粗/斜体/删除线/行内代码/H1/H2/引用/无序/有序/任务/表格/链接；插入或包裹选区，占位文本全选 |
| 能力边界 | 底部常驻提示：GPUI 版源码 + 受限预览；Mermaid/KaTeX/内联 HTML 按源码显示 |

### 1.3 PDF 阅读器（CAP-02 CAP-B）

| 项 | 交付 |
| -- | ---- |
| 解析 | `lopdf`：页数、Info 元数据（标题/作者/主题/创建者/生成者/日期）、逐页文本；加密/损坏/超限结构化错误 |
| 交互 | 打开/拖放、页面列表（`uniform_list`）、上一页/下一页、复制本页文本、导出全文 `.txt` |
| 空态/错误 | 空态双向居中；加载失败错误条；底部常驻「只读、不渲染页面、不支持表单/标注」说明 |
| 安全 | 20MB 上限；后台线程解析；`catch_unwind` 隔离解析 panic |

### 1.4 Office 阅读器（CAP-03 CAP-B）

| 项 | 交付 |
| -- | ---- |
| xlsx/xlsm/xlsb/ods | `calamine` 只读工作表；工作表页签、行号/列字母、虚拟行表、行/列截断提示、复制/导出 CSV |
| docx/docm | OOXML 段落样式 → 标题/正文/列表/表格文本；`w:br`/`w:tab` 保留；块数截断提示 |
| pptx/pptm | 按 `slideN.xml` 数字序提取文本大纲；左侧页列表 + 右侧标题/要点；上一页/下一页 |
| 旧格式 | doc/xls/ppt 显示转换指引（Microsoft Office/WPS 另存为新格式） |
| 安全 | 20MB 上限；后台线程；`catch_unwind` 隔离解析 panic；只读、不写回原文件 |

## 2. 门禁结果

| 项 | 结果 |
| ---- | ---- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| `cargo test -p qraft-gpui` | **526 passed / 0 failed**（新增 29：Markdown 解析 11 + 编辑器 5 + PDF 4 + Office 6 + 目录恢复可见性 1 + 三工具无头渲染 1 + 扩展名路由 1） |
| workspace `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | 通过 |
| `pnpm test` | 190 文件 / **2217 用例** 通过 |
| `pnpm typecheck` / `pnpm lint` | 通过；lint 0 error / 159 既有 warning |
| CI prettier `pnpm exec prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过 |
| 生成物 `--check`（theme/i18n/catalog/about/search/regex） | 全部一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 46/46；台账通过 |
| release 46 工具冒烟 | `TOTAL 46 FAIL 0` ×2（含 `pdf_editor` / `office_editor` / `markdown_editor`） |
| 性能（release，系统空闲，稳定三轮） | first-frame 406 / 422 / 311 ms；external 541 / 407 / 358 ms；RSS 81.4 / 69.3 / 69.4 MB；空闲 CPU 0.31 / 0 / 0.16% |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` **21.1 MB**（新增解析器约 +1.3 MB） |

## 3. 仍存边界（书面登记）

| 项 | 说明 | 原因 |
| -- | ---- | ---- |
| PDF 页面渲染 | 不渲染页面位图；只提供元数据/逐页文本/导出 | GPUI 无 pdfium/Chromium；完整渲染需随包分发 pdfium DLL，属范围扩张 |
| PDF 表单/标注/页面操作 | 不填写 AcroForm、不添加标注、不合并/拆分/旋转 | CAP-02 首版只读档；需 pdfium/pdf-lib 等价能力 |
| Office 版式与写回 | docx 不还原版式，xlsx/docx 不写回，pptx 不还原版式/动画 | CAP-03 首版只读档；版式还原约等于写简化 Word/PPT 渲染器 |
| Markdown WYSIWYG | 源码 + 受限预览；无 TipTap 所见即所得 | CAP-04 首版；ProseMirror 级富文本编辑器成本 >2 人月 |
| Mermaid/KaTeX/HTML 预览 | 按源码文本显示 | 无 JS 运行时；内嵌 WebView 违反本地优先/体积约束 |
| 多文档 Tab | 三个工具为单文档；PDF/Office 不提供 Tauri 的多 Tab 会话 | 首版只读阅读器；多文档需会话 store 与关闭确认，未纳入本轮 |
| 截图证据 | 本机桌面锁屏期间无法抓取真实窗口；PrintWindow 拿到锁屏合成结果 | 解锁后补 `r18-*` 并排截图；本轮门禁以无头渲染与冒烟为准 |

## 4. 提交

- `93186cb` docs(gpui): 第十八轮实施计划
- `3fcc544` feat(gpui): Markdown 编辑器（源码 + 受限预览 + 工具栏）
- `e564745` feat(gpui): PDF 阅读器（元数据/逐页文本/导出）
- `4ff1d38` feat(gpui): Office 阅读器（xlsx 表格/docx 文本/pptx 大纲）
- `03a79a4` feat(gpui): 恢复三个目录入口与编辑器分类
- `4cb4cb3` fix(gpui): 文档解析 panic 隔离与 zip 特性收敛
- `c776e4c` docs(gpui): 第十八轮验收记录（46 工具/525 测试/46 冒烟）
- `92ccddb` feat(gpui): 文件关联与拖放按扩展名路由到文档工具
- `97097d5` docs(gpui): 第十八轮验收补充（526 测试/文件路由/最终性能）

## 5. 验收结论

第十八轮把 Tauri 目录中最后三个可见入口恢复为 GPUI 可用工具：Markdown 交付源码 + 受限预览，PDF 交付元数据/逐页文本/导出，Office 交付 xlsx 表格/docx 文本/pptx 大纲；目录从 43 项回到 46 项，侧栏「编辑器」分类恢复。三个工具均在工具内常驻能力说明，页面渲染/Office 版式/Markdown WYSIWYG 等无 JS 运行时无法复刻的能力按 CAP-B 明确登记。

门禁全绿：526 个 GPUI 测试、2217 个前端测试、46/46 工具 release 冒烟 ×2、性能稳定三轮 311–422 ms / 69–81 MB / ≤0.31% 空闲 CPU；便携包 21.1 MB。新二进制首次运行曾出现 1.0–1.5 s / 8–11% 的 Defender 扫描读数，冷却三轮后回到上述稳定值。

**保留边界**：PDF 页面渲染与表单/标注、Office 版式还原与写回、Markdown WYSIWYG/Mermaid/KaTeX/内联 HTML 渲染仍不在 GPUI 能力范围内；如后续必须完整对齐，需要引入 pdfium、OOXML 版式引擎或 ProseMirror 级富文本编辑器，属于独立立项。
