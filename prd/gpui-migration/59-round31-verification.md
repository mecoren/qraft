# 第三十一轮验收记录（PDF 缩放、Office xlsx 单元格编辑）

> 2026-12-15 · 基线 `main` @ `42a6074` · 计划：`58-round31-completion-plan.md`
> 口径沿用 `00-master-plan.md`：布局/信息架构以 Tauri 为基准，组件工艺、交互细节、动效与运行时性能以 Argus（GPUI Kit 0.12.0）为基准。
> 环境：Windows 11 x64 · Rust stable（2024 edition）· GPUI 壳独立 workspace。

## 1. 本轮交付

### 1.1 PDF 缩放

- `pdf_editor.rs` 新增与 Tauri 完全一致的比例契约：`ZOOM_MIN = 0.5`、`ZOOM_MAX = 3.0`、`ZOOM_STEP = 0.25`；
  `zoom_by_step` 夹紧后两位小数取整，`scroll_zoom_direction` 统一滚轮方向。
- 工具条在页码右侧提供 26px 图标按钮「− / 百分比 / +」（`pdf-zoom-out` / `pdf-zoom-value` / `pdf-zoom-in`），
  到达上下界或无文档时禁用；Ctrl（macOS 为 Cmd）+ 滚轮经 `on_scroll` 走同一 `adjust_zoom`。
- 预览按 `zoom` 缩放显示，放大后容器可滚动、页面左上对齐；位图按 `1.5 × zoom`（夹 0.75–3.0）重新栅格化，
  `render_seq` 序号丢弃过期任务，旧图保留到新图就绪；翻页/打开文档重置为 100%。
- 标注坐标继续使用页内归一化比例，缩放不影响保存位置；文本/便签字号按预览宽等比（Tauri `cqw` 口径），
  高亮/删除线尺寸随页宽高缩放。
- 测试：2 个逻辑用例（步进/上下界/两位小数、三种 `ScrollDelta` 方向）+ 1 个无头用例
  `pdf_zoom_buttons_step_and_scale_preview`（按钮点击、普通滚轮不动、Ctrl+滚轮放大、上下界、预览宽度增长）。

### 1.2 Office xlsx 单元格编辑

- `office_editor.rs` 新增 `edit_sheets: HashMap<usize, Vec<Vec<String>>>`：首次落格才克隆工作表，短行按需补空列；
  `editing_cell` 记录当前格，`cell_input` 为单个复用 `Input`，点击单元格原位渲染并 `select_all` 聚焦。
- 输入实时写入编辑矩阵；回车结束编辑。切换工作表保留各表编辑（Tauri 会重置，属其缺陷，不复刻）；
  切换文档/重新加载时清空。
- `sheet.truncated`（超过 2000 行 / 100 列）保持整表只读，不提供 Input，避免导出丢行；状态条显示只读原因。
- 表格信息行在存在编辑时显示 `edited_hint`（「编辑后经导出为 xlsx 另存新文件」）。
- 导出：`merge_edits` 把编辑矩阵覆盖进工作簿副本，`workbook_to_xlsx` 仍导出全部工作表；原文件字节不变；
  CSV 文本导出同样采用编辑后的值。成功路径沿用既有另存为对话框。
- 测试：2 个逻辑用例（只覆盖被编辑表、保留其它表、calamine 回读、短行补列）+ 2 个无头用例
  `office_xlsx_cell_edit_and_export`（点击出现内联输入、输入框高度不撑破 24px 行、Ctrl+A 输入 9、回车结束、
  导出回读、原文件不变）与 `office_xlsx_truncated_sheet_stays_readonly`（2100 行真实大表不进入编辑）。

### 1.3 对齐校验与口径

- `check-gpui-parity.mjs` 新增第 16 项「PDF 缩放与 xlsx 编辑契约」：固定缩放常量/步进/滚轮/字号等比、
  xlsx 编辑矩阵/内联输入/合并导出与三组用例的源码标记；parity 升为 **16/16**。
- 台账复核 5 行：`TOOL-pdf_editor-012`（保存/页码/缩放区）与 `-025`（缩放交互）转为已实现，
  `TOOL-office_editor-013` 改记内联编辑，`-014`（单元格编辑与规模限制）由砍掉转为已实现，`-015`（导出）转为已实现；
  状态分布 **664 已实现 / 402 降级 / 201 砍掉**。
- `42-parity-report.md`、`00-master-plan.md`、`04-capability-decision-table.md`、`PORTABLE-README.md`、
  About 能力边界与 `office_editor.readonly_title` 文案同步；生成物 `gen-gpui-i18n --check` 一致。

## 2. 质量门禁

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（GPUI） | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings`（GPUI） | 退出码 0 |
| `cargo test --locked`（GPUI） | **622 passed / 0 failed** |
| 根 workspace `cargo fmt --all --check` / `cargo clippy --workspace` / `cargo test --workspace --locked` | 全部退出码 0；**458 passed / 1 ignored** |
| Tauri 薄壳 fmt / clippy / check | 全部退出码 0 |
| `node scripts/check-gpui-parity.mjs --release` | **16/16** |
| `check-gpui-tools.mjs` / `check-gpui-ledger.mjs --strict` | 46/46；台账 strict 通过（664/402/201） |
| `gen-gpui-{theme,i18n,catalog,about}.mjs --check` | 全部一致（7 palettes / 2342 keys / 48 entries / 20 versions） |
| 前端 prettier / eslint / typecheck | 样式全部符合 / 0 error（159 baseline warnings）/ 0 error |
| `pnpm test`（前端全量） | **191/191 文件、2222/2222 用例通过**（228.10s） |

## 3. 发版复验

### 3.1 Release 二进制与物料

| 项 | 实测 | 预算 |
| -- | ---- | ---- |
| release 构建 | **9m30s** | — |
| exe | **83.01MB**（83,010,048 B） | ≤90MB |
| 便携 zip | **29.21MB**（29,209,793 B） | ≤32MB |
| Windows 安装器 | **20.93MB**（20,930,347 B） | ≤24MB |
| 便携包内容 | exe + README + VERSION 三个文件平铺；zip 内 exe 与 release 二进制同为 SHA-256 `a4fdfd…` | exe + README + VERSION |
| 校验和 | 清单 2 项与实际产物一致；追加一个字节后 `check-gpui-release-assets` 退出 1 | 哈希重算 + 负向可复现 |
| 便携包 SHA-256 | `144ea9fecbf03e5f5b1d74042b8fcdeb4fbce518063989bf1bd4649c77fff037` | — |
| 安装器 SHA-256 | `11586e67ada11f09ed0f984c53e113bb051df706c1932185c4b2f6299f119609` | — |
| exe SHA-256 | `a4fdfd474bf217d7a0e4be95c00ceba2c21affa8395a08aa6672d2a147be9479` | — |

### 3.2 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

两轮均基于本轮最终 release 二进制（83,010,048 B），失败数 0。

### 3.3 性能（release，三轮，机器空载）

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 377ms | 230ms | 64.6MB | 0.16% |
| 2 | 278ms | 249ms | 64.4MB | 0% |
| 3 | 298ms | 264ms | 64.4MB | 0% |
| 中位 | **298ms** | **249ms** | **64.4MB** | **0%** |

六项预算门禁全部通过（exe / zip / installer / startup / rss / idleCpu）。外部可见与首帧较第三十轮
（281ms / 235ms）高约 6%，在 10% 回归阈值内；RSS 低 0.2MB，空闲 CPU 持平。

### 3.4 真实 GUI 交互复核

- xlsx：release 二进制加载两表工作簿，UIA 定位 `Alpha` 单元格并点击，输入 `42` 后单元格即时更新，
  信息行出现「编辑后经「导出为 xlsx」另存新文件,不覆盖原文件」；截图 `office-typed.png`（本机临时目录，未入库）。
- PDF：UIA 触发「放大」两次，工具条百分比变为 `150%`，页面位图同步放大且可滚动；
  截图 `pdf-zoom150.png`（本机临时目录，未入库）。

## 4. 未覆盖 / 已知边界

- PDF 仍为单文档：多 Tab 会话、可见页虚拟化连续渲染未做（台账 `TOOL-pdf_editor-002/005/024`）；
  签名域与批注外观流重建保持 CAP-02 边界。
- Office 仍不还原版式、不做公式计算与单元格样式；docx/xlsx/pptx 均为单文档。
- Markdown WYSIWYG、编辑器 Minimap/吸顶滚动/LSP 语义补全、安装器签名/公证、macOS/Linux 真机沿用既有 CAP/DIFF 登记。
- `gpui-kit` 保持 `=0.12.0` / `gpui-pre = 0.3.15`：Argus（1:1 工艺基准）钉住同一版本，单独升级会偏离基准，
  待 Argus 升级时同步。

## 5. 结论

1. **功能**：PDF 缩放与 Office xlsx 单元格编辑两条 Tauri 主路径补齐，缩放比例契约、截断只读与导出语义均有测试锁定。
2. **对齐**：parity 16/16；台账 5 行复核后 664/402/201，降级/砍掉均有登记。
3. **工艺**：缩放按钮沿用 26px 图标按钮 + hover/press 就地填色；xlsx 内联输入保持 24px 行高，
   能力文案与 Tauri 工具说明一致。
4. **发版**：release 83.01MB / 便携 zip 29.21MB / 安装器 20.93MB，六项预算全绿；46 工具冒烟两轮 FAIL 0；
   首帧中位 249ms、RSS 64.4MB、空闲 CPU 0%，较第三十轮在回归阈值内。
