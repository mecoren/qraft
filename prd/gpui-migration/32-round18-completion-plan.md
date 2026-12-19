# 第十八轮完成计划（M9 收口：恢复 PDF / Office / Markdown 三个目录入口）

> 基线：`main` @ `6c5df79`（GPUI 497 测试全绿、43/43 工具冒烟、台账严格通过）。
> 口径：**布局与目录结构以 Qraft Tauri+React 为基准；组件工艺与运行时性能以 Argus 为基准**。Argus 是任务管理器，不复刻其页面内容，只复刻其 GPUI 工程范式。
> 输入：2026-12-11 目录/依赖/渲染能力审计 + `31-round17-verification.md` 边界清单。
> 交付形态：`main` 分支可运行代码；每个大阶段一笔提交；最终门禁与 46 工具冒烟两轮。

## 0. 本轮目标与完成定义

**目标**：把 Tauri 目录里的 `pdf_editor`、`office_editor`、`markdown_editor` 三个入口在 GPUI 恢复为**可用工具**，消除「目录 43 项 / 缺编辑器分类」的可见差异；按 GPUI 无浏览器引擎的客观约束交付 CAP-B 能力档，并在工具内显式标注能力边界。

**完成定义（Oracle，缺一不可）**：

1. `CUT_TOOL_IDS` 为空；`catalog::tools()` 与 `catalog::visible_tools()` 均为 46 项；侧栏出现「编辑器」分类；欢迎页工具总数显示 46。
2. 三个工具均可从侧栏/欢迎页/命令面板打开，`QRAFT_GPUI_TOOL=<id>` 可启动对应视图；空态、打开文件、拖放、解析失败路径均可用。
3. Markdown：源码编辑 + 实时预览 + 工具栏标记插入 + 打开/保存/另存为；PDF：元数据、页数、逐页文本、页面导航、复制/导出文本；Office：xlsx 只读表格、docx 段落文本、pptx 幻灯片文本大纲、旧格式转换指引。
4. 每个工具至少 4 条解析/交互单测；三个工具视图在无头测试中可创建并渲染；46 工具 release 冒烟连续两轮 `TOTAL 46 FAIL 0`。
5. `cargo fmt --all -- --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、`cargo test -p qraft-gpui` 全绿（≥497 + 本轮新增）。
6. workspace `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` 全绿；`pnpm test` 全量、`pnpm typecheck`、`pnpm lint`、`pnpm exec prettier --check .` 全绿。
7. 生成物 `--check`（theme/i18n/catalog/about/search/regex）一致；`check-gpui-tools` 46/46；`check-gpui-ledger --strict` 通过。
8. `gpui-perf.ps1 -Rounds 3`（系统空闲）：first-frame ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
9. `33-round18-verification.md` 与 `.goal-loop-ledger.md` 记录证据；无 TODO、无占位文案、无「下一轮再做」的静默降级。

## 1. 本轮真实差距（审计定位）

| # | 差距 | 基准 | 现状（file:line） |
| - | ---- | ---- | ----------------- |
| D1 | 目录缺 3 个工具入口 | `apps/desktop-tauri/src/lib/tool-catalog.ts:499,570,592` 有 markdown/pdf/office 条目（category `text` / `editor`） | `apps/desktop-gpui/src/catalog/generated.rs:101` 把三者列入 `CUT_TOOL_IDS`；`catalog/mod.rs:35` 过滤后只剩 43 项 |
| D2 | 侧栏缺「编辑器」分类 | Tauri 侧栏 9 个分类含「编辑器」（pdf/office） | `ui/sidebar.rs:275` 按 `Category::ALL` 渲染，但 `visible_tools()` 无 `editor` 条目，分类为空被跳过 |
| D3 | 工具注册表无三个视图 | Tauri 三个页面可用 | `ui/tools/mod.rs:493` 的 `tool_views!` 无 markdown/pdf/office；`ToolView::Empty` 会显示占位 |
| D4 | 无 Markdown 预览解析 | Tauri TipTap 所见即所得 + Markdown 源码/预览切换 | GPUI 仅文本编辑器按 `markdown` 高亮，无预览渲染器、无 `pulldown-cmark` 依赖 |
| D5 | 无 PDF 解析 | Tauri pdfjs 渲染 + pdf-lib 页面操作 | GPUI 无 PDF 依赖；只能把 PDF 当二进制拒绝 |
| D6 | 无 Office 解析 | Tauri docx-preview / xlsx / pptx 模型 | GPUI 无 `calamine` / `zip`；docx/xlsx/pptx 均无法打开 |
| D7 | 文案只覆盖 Tauri 全功能形态 | 三个 locale 片段已有 194 个 key | 缺少本轮降级 UI 所需 key（只读、逐页文本、工作表、大纲、能力说明） |
| D8 | `check-gpui-tools` 与冒烟脚本按 43 项收口 | 46 项目录 | `scripts/check-gpui-tools.mjs` 读取 `CUT_TOOL_IDS`；`scripts/gpui-smoke.ps1` 显式排除三者 |

## 2. 能力边界（必须在工具内可见，不静默降级）

GPUI 无 JS/WebView 运行时，以下 Tauri 能力**本轮不重建**，按 CAP-02/03/04 的 CAP-B 档交付：

- **PDF**：不渲染页面位图、不编辑 AcroForm/标注、不合并/拆分/旋转/加密；交付元数据、逐页文本、导航、复制/导出文本。
- **Office**：不还原 docx 版式、不写回 docx/xlsx、不渲染 pptx 版式/动画；交付 xlsx 只读表格、docx 段落文本、pptx 文本大纲、旧格式转换指引。
- **Markdown**：不做 TipTap 所见即所得、Mermaid/KaTeX/内联 HTML 渲染、富文本复制与 HTML 导出；交付源码编辑 + 受限预览（标题/段落/强调/列表/任务列表/引用/代码块/表格/链接/分隔线）+ 标记插入工具栏。
- 三个工具的空态/加载态/错误态都要显示「GPUI 版能力范围」提示；不得让用户误以为功能完整。

## 3. 阶段拆解、交付标准与时间节点

> 时间节点是排期锚点（从开工计），不是承诺；门禁不过则顺延，不以“到点”为由降级。

### P0 计划与基线（T+0.5h）

- 本文件入库；记录 497 测试 / 43 冒烟 / 269ms 首帧基线；确认工作区干净。
- 交付：计划提交 `docs(gpui): 第十八轮实施计划`。

### P1 Markdown 编辑器（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | 新增 `pulldown-cmark` 依赖；`logic/markdown.rs`：事件流 → 块模型（标题/段落/列表/任务/引用/代码块/表格/分隔线），强调 run 区间 | 纯函数、无 GPUI 依赖；不 panic；GFM 表格/任务列表可用 | 表驱动单测 ≥10 例；中文/嵌套列表边界 |
| P1-2 | `ui/tools/markdown_editor.rs`：左源码 `Editor`（markdown 高亮） + 右预览；`pulldown-cmark` 块渲染为 GPUI 元素；空态双向居中 | 打开即用；输入 200ms 防抖重渲染；预览不阻塞帧 | 无头渲染断言块元素；真机输入 |
| P1-3 | 工具栏：加粗/斜体/删除线/行内代码/H1/H2/引用/无序/有序/任务/表格/链接；光标处插入或包裹选区 | 每个按钮有 tooltip 与 `role=Button`；插入后光标落在占位文本 | 纯函数单测（插入/包裹/多行选区） |
| P1-4 | 文件：打开 `.md`、保存、另存为、拖放、未保存脏标；`Ctrl+S`；错误（二进制/超限）走既有文案 | 读写用 `rfd` + 后台线程；保存后脏标清除；取消不动作 | 真机打开/保存/拖放；单测脏标状态机 |
| P1-5 | 预览能力边界：代码块内 Mermaid/KaTeX 源码原样显示并提示；内联 HTML 按文本显示 | 提示文案进 locale；不静默吞内容 | 单测事件分类；截图（解锁后） |

### P2 PDF 阅读器（T+7h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | 新增 `lopdf` 依赖；`logic/pdf.rs`：打开字节 → 页数、Info 元数据（标题/作者/创建者/日期）、逐页文本 | 加密/损坏文件返回结构化错误；文本抽取失败时保留空页文本并提示 | 单测：手写最小 PDF、加密标记、损坏字节 |
| P2-2 | `ui/tools/pdf_editor.rs`：空态（打开/拖放）、加载态、错误态；左侧页面列表 + 右侧逐页文本（只读编辑器） | 页列表可选、键盘上下切换；文本可复制；大文档只加载当前页文本 | 无头渲染；真机打开 100 页 PDF |
| P2-3 | 工具栏：打开、上一页/下一页、复制当前页文本、导出全文 `.txt`、页码指示 | 按钮禁用态正确；导出走保存对话框；失败 Toast | 单测状态机；真机导出 |
| P2-4 | 能力说明：不渲染页面/不支持表单与标注，空态与关于提示一致 | 文案进 locale；用户可见 | 截图核对 |

### P3 Office 阅读器（T+10h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | 新增 `calamine`、`zip` 依赖；`logic/office.rs`：按扩展名分派 xlsx/docx/pptx；旧格式 doc/xls/ppt 返回转换指引 | 解析失败返回结构化错误；20MB 上限；不 panic | 单测：动态生成三种最小文档 + 旧格式 |
| P3-2 | xlsx：工作表列表 + 只读虚拟表格（行号/列号/单元格），空单元格占位；超过 5000 行/100 列截断并提示 | 切换工作表保留滚动；复制单元格文本；`calamine` 支持 xls/ods 时同路径 | 单测解析；真机大表滚动 |
| P3-3 | docx：按段落样式（Heading 1–3/正文/列表）渲染文本块，表格按行文本展示；pptx：幻灯片大纲列表 + 上一页/下一页 | 标题层级字号/字重可见；空页提示 | 单测样式映射；无头渲染 |
| P3-4 | 工具栏：打开、格式徽标、工作表/幻灯片选择、复制全文、导出文本；能力说明（不还原版式、不写回） | 文案进 locale；导出走保存对话框 | 真机核对 |

### P4 目录/侧栏/门禁集成（T+12h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | `gen-gpui-catalog.mjs` 与 `catalog/generated.rs`：移除 `CUT_TOOL_IDS`（保留空常量以兼容脚本）；`catalog/mod.rs` 的 `visible_tools` 语义收口 | 目录 46 项；侧栏出现「编辑器」；欢迎页 46 | `check-gpui-tools` 46/46；无头断言分类 |
| P4-2 | `tool_views!` 注册三个视图；`ToolView::Empty` 不再覆盖三者；命令面板/全局搜索/侧栏搜索可达 | 三工具可从所有入口打开；popout 可用 | 无头测试三入口；真机 |
| P4-3 | locale：新增本轮降级 UI key（zh 源 + en 同步），跑 `gen-gpui-i18n.mjs`；更新三个工具的空态/错误文案 | `apps/desktop-tauri/src/en-locale-sweep.test.tsx` 通过；i18n 生成物 `--check` 一致 | `pnpm test`；生成物 check |
| P4-4 | `gpui-smoke.ps1` 去掉三个工具的排除；`check-gpui-tools.mjs` 期望 46；台账把三工具行从「砍掉」改为「降级(CAP-B)」并补 GPUI 证据 | 冒烟 46/46；台账严格通过 | 脚本输出 |

### P5 门禁与交付（T+15h）

- fmt / clippy / GPUI 全量 / workspace / pnpm 四项 / 生成物 / 台账 / 46 冒烟 ×2 / 性能三轮 / 便携包。
- `33-round18-verification.md` + ledger 收尾提交。

## 4. 边界与风险

- **依赖体积**：`lopdf`/`calamine`/`zip`/`pulldown-cmark` 均为纯 Rust、无系统库；只加在 `qraft-gpui` 的 Windows 目标依赖，不影响 Tauri 根包与非 Windows stub。
- **不可信文件**：PDF/Office 解析全部在后台线程，外层 `catch_unwind` + 错误返回；超限/损坏文件只显示错误，不崩溃。
- **渲染保真**：PDF 无页面位图、Office 无版式渲染、Markdown 无 WYSIWYG/Mermaid/KaTeX——这是 GPUI 无 JS 运行时的客观边界，按 CAP-B 登记，工具内可见，不静默假装。
- **启动/内存**：新依赖只在打开工具时使用；目录数据增量 <1KB；首帧与 RSS 门禁不变。
- **截图证据**：桌面解锁后补 `r18-*` 截图；锁屏期间只提交文字结论，不把锁屏画面入库。
- **用户数据**：新工具只读文件，不写回原文件；Markdown 保存沿用文本编辑器的 mtime 乐观锁口径。

## 5. 提交切分

1. `docs(gpui): 第十八轮实施计划`
2. `feat(gpui): Markdown 编辑器（源码 + 受限预览 + 工具栏）`
3. `feat(gpui): PDF 阅读器（元数据/逐页文本/导出）`
4. `feat(gpui): Office 阅读器（xlsx 表格/docx 文本/pptx 大纲）`
5. `feat(gpui): 恢复三个目录入口与编辑器分类`
6. `docs(gpui): 第十八轮验收记录（46 工具/测试/冒烟/性能）`
