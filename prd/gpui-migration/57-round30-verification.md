# 第三十轮验收记录（PDF 编辑闭环：叠加标注、表单填写、页面转图片）

> 2026-12-15 · 基线 `main` @ `e5fb172` · 计划：`56-round30-completion-plan.md`
> 口径沿用 `00-master-plan.md`：布局/信息架构以 Tauri 为基准，组件工艺、交互细节、动效与运行时性能以 Argus（GPUI Kit 0.12.0）为基准。
> 环境：Windows 11 x64 · Rust stable（2024 edition）· GPUI 壳独立 workspace。

## 1. 本轮交付

### 1.1 PDF 叠加标注（文本 / 便签 / 高亮 / 删除线）

- `logic/pdf_overlay.rs`：按 Tauri `pdfOverlay.ts` 的增量语义实现——坐标用页内归一化比例（x/宽度/字号相对页宽，y/高度相对页高），写回时乘以 MediaBox 尺寸换算 pt；按页追加内容流，不重组页树、不改原内容流。
- 资源与透明度：Helvetica + `WinAnsiEncoding`，新增 `QraftHelv` 字体与 `QraftGS35`/`QraftGS85` ExtGState；高亮 0.35、删除线 0.85。继承的 `/Resources` 先克隆再展开，避免污染页树共享资源。
- 逐项错误：U+00FF 以上文本（中文等）跳过该条并计入 errors，其余标注照常写出；越界页/缺 MediaBox 同样只记错误，不阻断保存。
- 预览交互：`pdf_editor.rs` 新增模式分段（选择/文本/便签/高亮/删除线）、待放置文本输入、预览点击坐标归一化（canvas 捕获 bounds）、chip 覆盖层与标注列表（选中/编辑正文/删除）。
- 保存：表单 → 标注顺序叠加后写回原路径；部分失败按域/条计数提示；成功后重载文档并清空待写列表。
- 测试：`pdf_overlay` 8 个逻辑用例（四类标注、CJK 跳过、越界页、继承 MediaBox、颜色解析、转义、空列表）；无头用例 `pdf_annotation_click_places_chip_and_list_row`（点击放置 + chip/列表行）与 `pdf_annotation_save_writes_stream_and_resets`（保存后内容流可回读、列表清空）。

### 1.2 PDF 表单填写（AcroForm）

- `logic/pdf_form.rs`：递归遍历 `/AcroForm /Fields`，支持文本、复选、单选组、下拉、选项列表与按钮；fully-qualified 域名（父 `/T` 以 `.` 连接），继承 `/FT`、`/Ff`；`/Opt` 支持 `[export, display]`；单选选项取 widget `/AP /N` 键（排除 `Off`）。
- 写回：文本用 ASCII 字面量 / UTF-16BE + BOM；复选写 on-state（缺省 `Yes`）或 `Off`；单选/下拉校验选项存在；只设置 `/V` 并置 `NeedAppearances`，不生成外观流（与 Tauri 不可编码分支同口径）。逐域错误不阻断其余域。
- 面板：左栏「标注 | 表单」双页签；文本 Input、复选 Checkbox、单选/下拉/选项列表 Select，只读域仅展示值；保存只写回相对初始值变化的域，未触碰的下拉/单选不会被清空。
- 测试：`pdf_form` 5 个逻辑用例（六类字段枚举、UTF-16 中文回读、非法选项逐域报错、空值不重写、无表单）；无头用例 `pdf_form_panel_edits_and_saves`（面板渲染、文本改为 Bob、复选取消、保存后回读）。

### 1.3 PDF 页面转图片

- `pdf_render.rs` 新增 `render_pages`：单次解析批量栅格化，PNG 原样输出、JPEG 质量 90，支持 1×/2×/3×；`export_file_name` 固定 `<stem>-p<page>.<ext>`。
- 工具条：页码范围与提取共用；格式（PNG/JPEG）、倍率（1×/2×/3×）选择与「导出图片」按钮；目录由系统对话框选择，逐页写盘，完成后提示张数。
- 测试：3 个渲染用例（PNG/JPEG 头与尺寸、空范围、越界页、文件名）；无头断言 `pdf-export-images` 按钮存在。

### 1.4 对齐校验与口径

- `check-gpui-parity.mjs` 新增第 15 项「PDF 编辑契约」：固定标注写入/放置、表单读写/面板、页面转图片的源码与测试标记；parity 升为 **15/15**。
- 台账 PDF 组 14 行复核：13 行由「砍掉(CAP-02)」改为「已实现（单文档）」、1 行调整为降级；状态分布 **660 已实现 / 404 降级 / 203 砍掉**（原 647/403/217）。
- `42-parity-report.md`、`00-master-plan.md`、`04-capability-decision-table.md`、`PORTABLE-README.md`、About 能力边界与 `readonly_title`/`editor_hint` 文案同步。

## 2. 质量门禁

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（GPUI） | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings`（GPUI） | 退出码 0 |
| `cargo test --locked`（GPUI） | **615 passed / 0 failed** |
| 根 workspace `cargo fmt --all --check` / `cargo clippy --workspace` / `cargo test --workspace --locked` | 全部退出码 0；**458 passed / 0 failed / 1 ignored** |
| Tauri 薄壳 fmt / clippy / check | 全部退出码 0 |
| `node scripts/check-gpui-parity.mjs --release` | **15/15** |
| `check-gpui-tools.mjs` / `check-gpui-ledger.mjs --strict` | 46/46；台账 strict 通过（660/404/203） |
| `gen-gpui-{theme,i18n,catalog,about}.mjs --check` | 全部一致（7 palettes / 2342 keys / 48 entries / 20 versions） |
| 前端 prettier / eslint / typecheck | 样式全部符合 / 0 error（159 baseline warnings）/ 0 error |
| `pnpm test`（前端全量） | **191/191 文件、2222/2222 用例通过**（159.64s） |

## 3. 发版复验

### 3.1 Release 二进制与物料

| 项 | 实测 | 预算 |
| -- | ---- | ---- |
| exe | **82.94MB**（82,935,808 B） | ≤90MB |
| 便携 zip | **29.19MB**（29,191,879 B） | ≤32MB |
| Windows 安装器 | **20.91MB**（20,913,842 B） | ≤24MB |
| 便携包内容 | exe + README + VERSION 三个文件平铺；zip 内 exe 与 release 二进制同 SHA-256 | exe + README + VERSION |
| 校验和 | 清单 2 项与实际产物一致；翻转 zip 字节后 `check-gpui-release-assets` 退出 1 | 哈希重算 + 负向可复现 |
| 便携包 SHA-256 | `64a6e01dec4f7ff5578055b64bdad8202fd020ec3fb4ed6ba371e31c60bb52c4` | — |
| 安装器 SHA-256 | `de947a5b891fba5d1b206950c4078fb21d439125c1ffde5a79610f2466ba0426` | — |
| 解压产物冒烟 | 解压 zip 后以 `QRAFT_GPUI_PDF_SAMPLE` 启动，PDF 编辑器加载示例文档、页面位图/文本/标注条/侧栏页签正常（本机截图 `evidence/r30-pdf-editor.png`，未入库） | 可启动 + 主路径可见 |

### 3.2 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

### 3.3 性能（release，三轮，机器空载）

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 326ms | 218ms | 64.6MB | 0% |
| 2 | 281ms | 244ms | 64.6MB | 0% |
| 3 | 251ms | 235ms | 64.3MB | 0% |
| 中位 | **281ms** | **235ms** | **64.6MB** | **0%** |

## 4. 未覆盖 / 已知边界

- PDF 仍为单文档：多 Tab 会话、可见页虚拟化渲染与缩放交互未做（台账 TOOL-pdf_editor-002/005/024/025）。
- 表单写回不重建外观流（`NeedAppearances` 交由阅读器排版），签名域不处理；叠加文本仅 WinAnsi 拉丁字符。
- Office 版式渲染与 xlsx 单元格编辑、Markdown WYSIWYG、安装器签名/公证、macOS/Linux 真机沿用既有边界。

## 5. 结论

1. **功能**：CAP-02 的编辑缺口补齐——标注、表单、页面转图片全部落地并有逻辑 + 无头测试。
2. **对齐**：parity 15/15；台账 13 行由砍掉转为已实现，1 行降级。
3. **工艺**：沿用 Argus/GPUI Kit 组件与既有工具布局契约（Config 区、左右分栏、空态、滚动条）。
4. **发版**：release 82.94MB / 便携 zip 29.19MB / 安装器 20.91MB，六项预算门禁全绿；46 工具冒烟两轮 FAIL 0；首帧中位 235ms、RSS 64.6MB、空闲 CPU 0%，不劣于第二十九轮（246ms / 64.5MB / 0.16%）。
