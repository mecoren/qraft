# 02b · 数据展示与编辑器（API 事实 + 迁移判定）

> 本文件是 02 号迁移计划的分册，覆盖「表格 / 列表 / 树 / 编辑器 / diff / 富文本 / 图像 / PDF / Office / 拖拽 / 测试」十类数据展示与编辑能力。
> **证据基准**（2026-12-03 实读）：
> - GPUI 0.11 三包：`gpui-base-0.11.0`（基础类型/ARIA/文本引擎/输入态/plot/resizable/dock）、`gpui-pre-0.3.14`（渲染引擎：div/img/list/uniform_list/窗口/交互/文本系统/测试）、`gpui-component-0.11.0`（可用组件：table/input/text/tree/sidebar/diff/chart/highlighter）。
>   路径前缀 `~/.cargo/registry/src/index.crates.io-*/`，下文简写为 `base:` / `pre:` / `comp:`。
> - Argus 源：`C:\Develop\project\00_AI\Argus\src-gpui\src\frontend\`（下文简写 `argus:`）+ `Argus\src-gpui\AGENTS.md` + `Argus\docs\architecture\frontend.md`。
> - Qraft 源：`C:\Develop\project\00_AI\qraft\src\`（下文路径均相对仓库根）。
> **判定口径**：`重建` = 有能力但需自研模块；`直接替代` = 现成 API 语义对齐；`降级` = 功能缩水可接受；`砍掉` = 建议取舍。凡源码未逐行核对的 API 一律标注「待验证」并给验证命令。

---

## 1. 一页结论

### 1.1 能力判定总览

| 域 | 结论 | 一句话依据 |
| --- | --- | --- |
| 表格（只读/虚拟/排序/选择/列宽） | **直接替代（80%）+ 重建（20%）** | `comp:table::{TableState,TableDelegate,DataTable}` 已提供列定义、行虚拟化、排序、行列/单元格选择、列宽调整与 fit；缺「粘性表头 + 单元格文本截断 + 内容测宽」的成品实现 |
| 虚拟列表（万级） | **直接替代** | `pre:elements/uniform_list.rs:22` 固定行高 + `base:virtual_list.rs:174` 变高测高，两档都齐 |
| 树 / 侧栏 | **重建（轻量）** | `base:tree.rs` 提供 `TreeItem/TreeEntry/TreeEvent` 扁平化模型，渲染组件在 `comp:tree.rs`；Qraft 的「懒加载目录树 + expandedDirs 持久化」不在 API 覆盖面内 |
| 代码编辑器 | **重建（最大缺口）** | GPUI 有完整 `EditorState`+`Editor`（行号/gutter/高亮/搜索/补全弹层），但 Monaco 的 LSP/多光标/折叠/minimap/命令面板需要逐项自研，见 §5 差距矩阵 |
| diff | **重建** | `comp:diff` 只读展示可用；Qraft 的「两侧可编辑 + 块级复制 + 可折叠 + 导出补丁」超出其能力 |
| Markdown 只读渲染 | **直接替代** | `base:text` 自带 markdown（crate `markdown 1.0.0`）解析 + `comp:text::TextView`（`compat.rs:40`），支持 `MarkdownExtensions` 扩展块 |
| Markdown 所见即所得编辑 | **降级** | 编辑接缝 `EditorSink` 是 `pub(crate)`（`base:text/editor_seam.rs:17`），外部无法接入编辑态 |
| Mermaid / KaTeX / HTML iframe | **砍掉 / 降级** | 无 JS 引擎、无 DOM、无内嵌 webview；只能预渲染 SVG/PNG 贴图 |
| 图片编解码 / 二维码 | **重建（Rust 侧）** | `img` 元素 + `RenderImage::new`（`pre:assets.rs:59`）；注册表已有 `image 0.25`、`qrcode 0.14.1`、`rqrr 0.7.1`、`resvg 0.45/0.46` |
| PDF | **重建（重）** | GPUI 无 PDF 能力；需 `pdfium-render` 或 mupdf 绑定，渲染/文本层/搜索/缩略图可做，标注编辑降级 |
| Office | **重建（只读）/ 砍掉（编辑）** | 注册表有 `calamine 0.26.1`（xlsx 只读）；docx 只读需自研或 docx-rs（版本待验证） |
| 拖放 | **直接替代 + 重建** | 内部拖拽 `on_drag`/`drop_listeners` 齐；OS 文件拖入由 `FileDropEvent`→内部 drag 自动翻译（`pre:window.rs:6175`） |
| 分栏 / Resizable | **直接替代** | `base:resizable/` + `comp:resizable`（具体 API 待验证，见 §11） |
| 无头测试 | **可用但需自建断言层** | `TestAppContext::build_with_text_system`（`test_context.rs:161`）可做真实文本几何断言；无可跨平台 GUI 视觉测试 |

### 1.2 必须自研的模块（按工作量降序）

1. **代码编辑器壳层**：命令面板、多光标、折叠状态机、查找替换 UI、LSP 客户端、缩略图、编码/EOL/缩进切换、右键菜单分区（Qraft `CodeEditor` 40 个 props，见 §5.3）。
2. **PDF 渲染管线**：页面栅格化 → `RenderImage`、文本层命中测试、搜索、缩略图、表单。
3. **Office 渲染管线**：xlsx（calamine → 网格）、docx（zip+XML → 富文本流）、pptx（降级/砍）。
4. **diff 交互层**：两侧可编辑 + 块级复制/接受/导出补丁。
5. **Markdown 编辑态**：源码模式编辑器 + 预览分栏（WYSIWYG 降级）。
6. **图像/视频管线**：抽帧（需 ffmpeg sidecar）、GIF 编码、像素矩阵、EXIF。

### 1.3 注定降级（需在迁移计划里显式接受）

| 项 | 降级后形态 |
| --- | --- |
| Monaco 语法高亮保真度 | syntect（`comp:highlighter/syntect_backend.rs`）或 tree-sitter 着色；与 TextMate 语义着色有差距 |
| Monaco diff 大文件性能 | 自研 `similar` 行对齐，10 万行需分块/异步 |
| PDF 标注编辑 | 只读渲染 + 文本选择，标注降级或砍 |
| Office 编辑 | 只读预览 |
| Mermaid/KaTeX | 构建期预渲染图（或直接砍） |
| 跨平台 GUI 自动化测试 | 无（只有 headless 断言），视觉回归靠截帧基线 |

---

## 2. 表格

### 2.1 结论

GPUI 0.11 的表格是**「委托驱动 + 行虚拟化」**模型，语义与 Qraft 现在的「DOM `<table>` + 前端切片」不同，但覆盖面足以替代 `json_array_table` / `folder_analyzer` 的结果表。缺口集中在**单元格文本截断与测量缓存**、**粘性表头行为**、**按内容测宽**三点，Argus 的实现正好是这三点的一手参考（可直接抄范式，不能直接抄代码——它依赖 Argus 的主题与 locale）。

### 2.2 `table::Table` / `DataTable` / `TableDelegate` API

| API | 源码位置 | 语义 |
| --- | --- | --- |
| `pub trait TableDelegate: Sized + 'static` | `comp:table/delegate.rs:16` | 行/列/表头/单元格渲染与行为的唯一扩展点 |
| `columns_count(&self, cx: &App) -> usize` | `comp:table/delegate.rs:18` | 列数 |
| `rows_count(&self, cx: &App) -> usize` | `comp:table/delegate.rs:21` | 总行数（虚拟化据此计算滚动高度） |
| `column(col_ix, cx) -> Column` | `comp:table/delegate.rs:26` | 列定义（见 `column.rs`） |
| `perform_sort(...)` | `comp:table/delegate.rs:29` | 点击表头排序回调（委托实现就地重排后 `refresh`） |
| `fit_column(...)` | `comp:table/delegate.rs:54` | 「按内容适配列宽」钩子 |
| `render_header` / `render_th` / `render_group_th` | `comp:table/delegate.rs:64 / 102 / 81` | 表头整体 / 单列 / 分组表头 |
| `render_tr` / `render_td` | `comp:table/delegate.rs:114 / 135` | 行外壳 / 单元格 |
| `group_headers() -> Option<Vec<Vec<ColumnGroup>>>` | `comp:table/delegate.rs:75` | 多级表头 |
| `cell_label` / `row_label -> Option<SharedString>` | `comp:table/delegate.rs:149 / 159` | **无障碍文本上报**（屏幕阅读器读单元格） |
| `cell_text(row, col) -> String` | `comp:table/delegate.rs:284` | 纯文本导出/复制（适合 Ctrl+C 复制表格） |
| `move_column(...)` | `comp:table/delegate.rs:176` | 列拖拽换位 |
| `render_empty` / `loading` / `render_loading` | `comp:table/delegate.rs:186 / 200 / 207` | 空态 / 加载态 |
| `has_more` / `load_more_threshold` / `load_more` | `comp:table/delegate.rs:219 / 228 / 238` | 无限滚动加载更多 |
| `render_last_empty_col` | `comp:table/delegate.rs:241` | 末列补齐（表格铺满宽度） |
| `visible_rows_changed(rows: &Range<usize>)` / `visible_columns_changed` | `comp:table/delegate.rs:258 / 272` | **可见范围变化回调**（按需加载/按需计算，万级数据的关键钩子） |
| `context_menu(...)` | `comp:table/delegate.rs:124` | 右键菜单（列头/单元格） |
| `pub struct TableState<D: TableDelegate>` | `comp:table/state.rs:215` | 状态容器（Entity） |
| `TableState::new(delegate, window, cx)` | `comp:table/state.rs:313` | 构造 |
| `delegate()` / `delegate_mut()` | `comp:table/state.rs:355 / 360` | 访问委托 |
| `loop_selection` / `sortable` / `col_resizable` / `col_movable` | `comp:table/state.rs:365 / 383 / 377 / 371` | 行为开关 |
| `row_selectable` / `col_selectable` / `cell_selectable` / `select_on_modifier_click` / `row_header` | `comp:table/state.rs:389 / 402 / 424 / 396 / 439` | 选择模式开关 |
| `selection() -> TableSelection` | `comp:table/state.rs:523` | 选择态（`TableSelection::{None,Row,Column,Cell}` 见 `state.rs:64-75`） |
| `selected_row` / `set_selected_row` / `selected_col` / `selected_cell` / `set_selection` / `clear_selection` | `comp:table/state.rs:539 / 547 / 598 / 632 / 675 / 685` | 选择读写 |
| `scroll_to_row` / `scroll_to_col` | `comp:table/state.rs:450 / 457` | 定位滚动 |
| `visible_range() -> &TableVisibleRange`（`.rows()`/`.cols()`） | `comp:table/state.rs:697`；`state.rs:138 / 143` | **当前可见行列范围**（虚拟化的可观测面，测试也用这个） |
| `headers(cx) -> Vec<String>` / `dump` / `dump_range` | `comp:table/state.rs:705 / 722 / 733` | 表头与整表导出（测试 golden 的天然入口） |
| `vertical_scroll_handle: UniformListScrollHandle` | `comp:table/state.rs:275` | 竖向滚动句柄（与 uniform_list 同型） |
| `col_width(col_ix) -> Option<Pixels>` / `fit_col(...)` | `comp:table/state.rs:1332 / 1344` | 列宽读取 / 自适应 |
| `impl Focusable for TableState<D>` / `EventEmitter<TableEvent>` | `comp:table/state.rs:2795 / 2803` | 键盘导航与事件 |
| `pub struct DataTable<D>` | `comp:table/data_table.rs:101` | 渲染元素（`RenderOnce`） |
| `DataTable::new(&Entity<TableState<D>>)` | `comp:table/data_table.rs:113` | 绑定状态 |
| `stripe` / `bordered` / `header_row_height` / `fixed_cols_border` | `comp:table/data_table.rs:129 / 143 / 154 / 165` | 外观（`header_row_height` 即粘性表头高度控制点） |
| `scrollbar_visible(vertical, horizontal)` / `scrollbar_mode` | `comp:table/data_table.rs:171 / 185` | 滚动条策略 |
| `pub struct Column` | `comp:table/column.rs:10` | 列定义 |
| `Column::width / resizable / movable / sortable / sort` | `comp:table/column.rs:159 / 185 / 191 / 110 / 102` | 列宽与排序绑定 |
| `enum ColumnSort` | `comp:table/column.rs:287` | 升/降序标记 |
| `ColumnGroup` | `comp:table/column.rs:56` | 多级表头分组 |
| ARIA 元素树（`Table` / `TableRow` / `TableCaption`；表头与单元格由宏 `table_part!`(:14) / `table_cell!`(:220) 生成） | `base:table.rs:69 / 162 / 285`；计数 `row_count:94` / `column_count:101` | 无障碍语义（`comp:table/table.rs:5-12` 直接包它） |
| 样式化轻表 `Table`/`TableHeader`/`TableBody` | `comp:table/table.rs:42 / 161 / 233` | 小数据量、无虚拟化时的组合式表格 |

**行虚拟化实现证据**：`comp:table/state.rs:19-20` 引入 `uniform_list` + `UniformListScrollHandle`；`:321` 初始化句柄；`:2215` 注释「Leaf row: apply the spacer virtualization pattern」；`:2112` 注释「Header leaf-column virtualization」→ **行与列均做虚拟化**，粘性表头由 state 内单独绘制头部实现（`header_row_height` 为其高度入口）。

**文本测量 / 截断**：GPUI 无链式 `truncate()`（grep `gpui-pre` 的 `Styled` 无此方法；`base:plot/label.rs:83` 有 `truncate_text_to_width` 可参考算法）。表格单元格文本需自研：`measure` + 省略号（Argus 的 `cell_text.rs:417 truncate()` 即此做法的成熟实现）。

### 2.3 Argus 表格范式（可复用做法，不可直接搬代码）

| 范式 | Argus 位置 | 复用要点 |
| --- | --- | --- |
| 委托实现 | `argus:tables/delegate.rs:140`（`impl TableDelegate for NativeTable`） | 与 GPUI 原生 trait 同构，迁移时几乎 1:1 改写委托 |
| 行数虚拟化 | `argus:tables/delegate.rs:215 rows_count`；`AGENTS.md:18`（`uniform_list` 虚拟化 + 独立缓存区域 `RegionKind::HistoryTable`） | 只报总行数，渲染按 `visible_rows_changed` 拉取 |
| 排序 | `argus:tables/delegate.rs:221 perform_sort` | 排序在委托内做（含分组/固定行重排），不变更数据源顺序 |
| 表头 | `argus:tables/delegate.rs:419 render_th`；`argus:tables/header.rs:6 HeaderPayload / :15 HeaderDrag` | 表头自绘 + 拖拽换列；右端留 `HEADER_INSET` 对齐单元格（列宽错位的经典坑） |
| 单元格 | `argus:tables/delegate.rs:648 render_td`（右键记录 `context_column`）、`:663 render_tr`（选择/分组标题/固定行/双击折叠） | 右键命中列、行级状态机都在委托内闭包完成；`ClickEvent::click_count` 处理双击（含 3/4 次点击的折叠补偿） |
| 列语义 | `argus:tables/schema.rs:6 CellKind`、`:41 Track{Fixed,Flex,Fit,Fill}`、`:55 Field{key,label,kind,track,end}` | 列 = 语义种类 + 宽度轨道，天然支持「数字右对齐、末列填充」 |
| **按内容测宽** | `argus:tables/widths.rs:51 Natural / :70 AutoWidths / :81 Contents / :382 Share`（1158 行） | 万级表格的列宽自适应要缓存每列内容宽度分布，不能每帧测量 |
| **单元格文本缓存** | `argus:tables/cell_text.rs:210 CachedInlineText`、`:218 cached_inline_text`、`:383 cell_text`、`:417 truncate`；形状缓存 `:66 get` / `:94 insert` / `:112 clear` / `:123 release` | `TextLayout`/`shape` 缓存键 = 文本 + 字号 + 颜色 + 字体（`hsla_bits:18`、`length_sig:22`）；缩放后 `sync_metrics:56` 整体失效 |
| 缓存代际 | `AGENTS.md:10`（`cells::CellValues` 的 `StyleKey` + `value_gen`/`name_gen`/`style_epoch` 代际戳；离开表格页 `release_detached` 回收） | 主题/字号/语言/单位变化时用代际戳一次性失效，避免逐条比对 |
| 表格本体 | `argus:tables/body.rs:129 TableBody`（随父视图渲染、不自存状态，`AGENTS.md:19` 的 `ViewElement::following`） | 表格视图轻量化，状态放 `TableState`/上层 |
| 分组/悬浮 | `argus:tables/groups.rs:27 Tone / :60 Group / :261 Overlay / :280 GroupView` | 分组标题与吸顶覆盖层需独立绘制层（`AGENTS.md:65`：从框架顶部排版 `FromFrameTop`） |
| 悬停提示 | `AGENTS.md:17`（指针停 250ms 后通知表格重绘；`tips`） | 提示是「主动请求重绘」而非 hover 样式，避免每帧判定 |
| 滚动期绘制 | `AGENTS.md:13`（`ScrollHandle::gliding()` 期间自行请求隔离帧；`scrollbar::Scrollbar`） | 悬浮表头/定位行在平滑滚动时需逐帧对齐，且与测试 `scrollTrace` 一致 |

### 2.4 Qraft 表格使用点映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| JSON 数组表格（排序 + 2000 行截断） | `apps/desktop-tauri/src/tools/JsonArrayTable.tsx:29`（`RENDER_LIMIT = 2000`）、`:36-37`（sortCol/sortDir）、`:61-66`（`sortTable` + `slice(0, RENDER_LIMIT)` 后直接渲染 DOM table） | `TableState`+`TableDelegate`（`comp:table/state.rs:215`、`delegate.rs:16`）；行虚拟化 `state.rs:2215` | **重建** | 删掉 2000 行截断，改为 `rows_count` 全量 + 虚拟化；排序走 `perform_sort`（`delegate.rs:29`）；列按 JSON key 动态生成 `Column`；超宽单元格按 `dense` 模式截断 + tooltip | M2 |
| 文件夹分析结果表 | `apps/desktop-tauri/src/tools/folder-analyzer/ScanResultsPanel.tsx:15`（shadcn `@/components/ui/table`）、`:81`（`scan-table-wrap` 滚动容器） | 同上；列宽 `column.rs:159`、`fit_col`（`state.rs:1344`） | **重建** | 结果行数可达十万级 → 必须虚拟化 + `visible_rows_changed`（`delegate.rs:258`）增量格式化文件大小 | M2 |
| Excel/CSV 数据网格 | `apps/desktop-tauri/src/tools/office/xlsxModel.ts`（工作表模型，经 `OfficeEditor.tsx` 渲染） | `TableState` 列/行选择（`state.rs:402/424`）、`ColumnSort`（`column.rs:287`） | **降级** | 只读网格（不做编辑/公式），列头 + 虚拟化；单元格宽高固定、文本截断 | M3 |
| 文本对比行表 | `apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:102` | 见 §6（专用 diff 组件） | 重建 | 不用通用表格，两栏同步滚动列表 | M3 |
| 历史 / 最近列表 | `apps/desktop-tauri/src/components/HistoryPanel.tsx:3`、`:23`（`useVirtualizer`）、`:26`（行高 56）、`:27`（`overscan: 8`） | `uniform_list`（`pre:elements/uniform_list.rs:22`） | 重建（见 §3） | 固定行高直接 uniform_list | M1 |
| IP 解析结果表 | —（Qraft 现状为多行文本/键值面板，非表格；若后续要表格化） | 同上 | 待定 | 不阻塞迁移 | M4 |
| 表格无障碍 | 无（DOM 天然可读） | `cell_label`/`row_label`（`delegate.rs:149/159`）+ `base:table.rs:69` ARIA | **重建** | 每个委托实现必须补 label，否则屏幕阅读器只读数字 | M2 |

---

## 3. 虚拟列表

### 3.1 结论

万级数据有两条正路，二选一即可，无需自研：

- **固定行高 → `uniform_list`**（性能最好，滚动偏移可精确计算）；
- **变高行 → `base:virtual_list`**（带测高缓存，代价是滚动条位置会随测量漂移）。

`ScrollHandle` 是两者共用的「外部控制/观测」句柄。Qraft 现在用 `@tanstack/react-virtual`（3 处）都能一一对号。

### 3.2 API 对照

| API | 源码位置 | 差异/用途 |
| --- | --- | --- |
| `pub fn uniform_list<R>(...)` | `pre:elements/uniform_list.rs:22` | 固定行高列表构造器；只渲染可见区间 |
| `pub struct UniformListScrollHandle(...)` | `pre:elements/uniform_list.rs:80` | uniform_list 专用滚动句柄（可 `scroll_to_item`） |
| `pub enum ScrollStrategy` | `pre:elements/uniform_list.rs:84` | 滚动定位策略（顶/中/底/最近边） |
| `pub struct ListState(...)` | `pre:elements/list.rs:54` | 高自由度列表状态（对齐方式、overlay） |
| `pub enum ListAlignment { Top, Bottom }` | `pre:elements/list.rs:149` | 聊天/日志类「贴底」与常规「贴顶」 |
| `pub enum ListSizingBehavior` | `pre:elements/list.rs:173` | 尺寸行为（`Size`/`Definite`，影响父容器测量） |
| `pub struct VirtualListScrollHandle` | `base:virtual_list.rs:42` | 变高列表句柄 |
| `VirtualListScrollHandle::new / base_handle / scroll_to_item(ix, strategy) / scroll_to_bottom` | `base:virtual_list.rs:89 / 102 / 107 / 123` | 与 `ScrollHandle` 互操作（`base_handle`） |
| `pub fn v_virtual_list / h_virtual_list / virtual_list` | `base:virtual_list.rs:139 / 160 / 174` | 逐项测量（带高度缓存），单项或自定义元素 |
| `pub struct VirtualList`；`track_scroll`；`with_sizing_behavior`；`with_item_to_measure_index` | `base:virtual_list.rs:216 / 240 / 247 / 253` | 元素式构造；可指定「测量锚点项」修正滚动条 |
| `ListSettings` 主题化配置 | `base:list_settings.rs`（文件存在，字段待验证） | 列表行距/密度的全局设置（是否含 overscan 待验证） |
| `pub struct ScrollHandle(Rc<RefCell<ScrollHandleState>>)` | `pre:elements/div.rs:4347` | 任意滚动容器的偏移读写/观测；`offset()`/`set_offset()` 等具体方法待验证（见 §附） |
| 滚动条绘制 `scrollbar::Scrollbar` / `ScrollBounce` | `base:scrollbar.rs` / `base:scroll_bounce.rs` | 滚动条与回弹（Argus `AGENTS.md:13` 用其 `gliding()`） |

**`uniform_list` vs `component::virtual_list` 一句话**：前者在渲染引擎层（`pre:`），零主题依赖、固定行高、最快；后者在基础组件层（`base:`/`comp:`），变高、可主题化、支持测量锚点。`comp:list` 是组合视觉 API（List/ListItem），**不是**虚拟化容器（是否内部复用 virtual_list 待验证）；要万级滚动一律用 `virtual_list`/`uniform_list`。

### 3.3 滚动性能要点

1. 列表容器只 `overflow_y_scroll` + `track_scroll(&handle)`，不要在外层再包一层 `overflow`（双重滚动会让命中测试与 `ScrollHandle::offset` 不一致）。
2. 行内元素 `id` 必须稳定（列表重建时若 id 变化会丢滚动锚点），Argus 用 `div().id(("native-row", index))` 形式（`argus:tables/delegate.rs:750`）。
3. 变高列表（diff 行、markdown 段落）优先 `virtual_list` 而不是 `ListState`——后者的 overlay 语义更复杂。
4. 平滑滚动/悬浮吸顶场景：照 Argus `AGENTS.md:13`，在 `gliding()` 期间主动请求隔离帧，避免「滚动中悬浮层漂移一个设备像素」。

### 3.4 Qraft 列表映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 历史面板（固定 56px 行） | `apps/desktop-tauri/src/components/HistoryPanel.tsx:3`（`@tanstack/react-virtual`）、`:26`（`estimateSize: () => 56`）、`:27`（`overscan: 8`） | `uniform_list`（`pre:elements/uniform_list.rs:22`）+ `UniformListScrollHandle` | **直接替代** | 56px → `row_height`；overscan 用默认；分组标题用「非等高 hack → 改 `virtual_list`」 | M1 |
| 重复检测结果（固定 30px 行，万级） | `apps/desktop-tauri/src/tools/DuplicateDetector.tsx:20`、`:508`（注释：上万行仍流畅）、`:521`（`useVirtualizer`）、`:524`（`estimateSize: () => 30`） | `uniform_list` + 尺寸缓存（`cell_text` 范式） | **直接替代** | 30px 固定行 → uniform_list；行内高亮片段用 `Rope`/`SharedString` 预切片，禁止每帧重新 split | M2 |
| 文本对比结果列表 | `apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx`（Monaco diff 内部虚拟滚动） | `virtual_list`（`base:virtual_list.rs:174`） | **重建** | 见 §6：行高随换行变化 → 变高列表 + 行测量缓存 | M3 |
| 搜索/全局搜索列表 | `apps/desktop-tauri/src/lib/search-index.ts` 消费方（结果面板，待定位具体组件） | `uniform_list` / `virtual_list` | 直接替代 | 结果带高亮区间时按 `RangeHighlight` 复用文本布局（`base:text/range_highlight.rs`） | M2 |
| 文件树/侧栏列表 | `apps/desktop-tauri/src/tools/code-editor-workspace/FolderTreeSection.tsx:233`（递归 `renderChildren`） | 扁平化 + `uniform_list`（见 §4） | 重建 | 目录项固定行高，天然适合 uniform_list | M2 |

---

## 4. 树 / 侧栏 / 列表选择

### 4.1 结论

GPUI 的树提供的是**「扁平化条目 + 深度」数据模型**（`TreeItem`/`TreeEntry`），不是 React 那种可组合的递归树；Qraft 的目录树是「懒加载 + 展开集合持久化」，两者需要一层 `flatten(visible_items)` 适配器。侧栏（`comp:sidebar`）是视觉壳，不负责持久化。

### 4.2 API

| API | 源码位置 | 语义 |
| --- | --- | --- |
| `base::tree::init(cx)` | `base:tree.rs:21` | 注册主题/行为 |
| `pub struct TreeItem`；构造入口 | `base:tree.rs:42`；`:100` 处有一个 `new(id, label)`（归属类型待验证） | 节点（id + 标签，可带图标/禁用态，字段待验证） |
| `pub struct TreeEntry`；`TreeEntry::new(item, depth)` | `base:tree.rs:51`；`:57` | **扁平化后的可见行**（深度用于缩进） |
| `TreeEntry::item / depth / is_root / is_folder / is_expanded / is_disabled` | `base:tree.rs:62 / 67 / 72 / 77 / 82 / 87` | 渲染与交互判断 |
| `pub enum TreeEvent` | `base:tree.rs:94` | 展开/折叠/选中事件 |
| 树组件（渲染层） | `comp:tree.rs`（单文件，API 待验证） | 实际绘制与键盘导航 |
| 侧栏组件 | `comp:sidebar/`（目录，API 待验证） | 侧栏壳（标题/折叠/宽度） |
| 键盘焦点 | `impl Focusable for TableState<D>`（`comp:table/state.rs:2795`）为范式；`focus_handle` 系列在 `pre:interactive.rs` | 树/列表的方向键导航需自带 `FocusHandle` 与 `KeyBinding` |
| 点击计数 | `ClickEvent::click_count`（Argus 用法见 `argus:tables/delegate.rs:724-740`） | 双击折叠/展开分组（GPUI 不区分「双击」事件，靠计数） |

### 4.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 文件树（懒加载 + 展开集合持久化） | `apps/desktop-tauri/src/tools/code-editor-workspace/FolderTreeSection.tsx:49`（`expandedDirs`）、`:61`（`refreshKey` 清缓存）、`:167-175`（effect 按 expandedDirs 预取）、`:233-234`（`renderChildren(dirPath, depth)` 递归） | `TreeEntry` 扁平模型（`base:tree.rs:51-87`）+ `uniform_list` | **重建** | 自研 `flatten_tree(roots, expanded) -> Vec<TreeEntry>`；展开集合仍存 workspace store；预取由 `visible_rows_changed` 驱动（`comp:table/delegate.rs:258` 同款思路） | M2 |
| 编辑器左侧栏（工具/文件列表） | `apps/desktop-tauri/src/tools/code-editor-workspace/EditorLeftSidebar.tsx` | `comp:sidebar`（待验证）+ `uniform_list` | 重建（轻） | 侧栏只做布局壳，列表用列表组件 | M2 |
| 侧栏宽度拖拽 | `apps/desktop-tauri/src/tools/code-editor-workspace/SidebarResizeHandle.tsx` | `resizable`（§11） | 直接替代 | 见 §11 | M2 |
| 列表选择（多选/范围选） | Qraft 各列表内自管 `selectedId`/`Set` | `TableState::set_selection`（`state.rs:675`）+ `select_on_modifier_click`（`:396`）；列表层需自研 | 重建 | 选择态放上层 `Entity`，列表只读；Shift/Ctrl 语义在 `on_mouse_down` 里判 modifier | M2 |
| 目录拖拽移动 | `apps/desktop-tauri/src/tools/code-editor-workspace/fileOps.ts` / `TreeOperationDialogs.tsx` | `on_drag`（§12） | 重建 | 拖拽源 `on_drag` + 目标 `drop_listeners`，落点在行中缝/行内区分上下移 | M3 |

---

## 5. 代码编辑器（最大缺口）

### 5.1 结论

GPUI 0.11 **有**一个可用的代码编辑器内核：`input::EditorState`（文本/选择/撤销/搜索/补全状态）+ `editor::Editor`（绘制元素，含行号 gutter、只读、上下文菜单、粘贴回调）+ `highlighter`（syntect 与 tree-sitter 两种后端）。它**没有**的是：Monaco 级的 LSP、多光标、折叠、minimap、命令面板、diff-editor 联动。

**判定**：Qraft 的 `CodeEditor` 组件契约可覆盖约 **70%**（只读查看 + 基础编辑 + 行号 + 搜索）；剩余 30% 必须自研，其中「多光标 / 折叠 / 查找替换 UI / LSP」是硬缺口。

### 5.2 内核 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `EditorState`（文本、选择、undo、搜索、completion 状态机） | `comp:input/state.rs`（文件存在，导出见 `comp:input/mod.rs`） | 所有编辑状态的中心；`Editor` 只是渲染器 |
| `pub fn Editor::new(state: &Entity<EditorState>)` | `comp:input/editor.rs:41` | 构造 |
| `Editor::gutter_style(GutterStyle)` | `comp:input/editor.rs:63` | 行号 gutter 样式 |
| `Editor::h(height)` / `appearance` / `bordered` / `disabled` / `tab_index` | `comp:input/editor.rs:68 / 73 / 78 / 83 / 98` | 布局与外观 |
| `Editor::readonly(bool)` | `comp:input/editor.rs:93` | 只读模式（查看器场景直接用） |
| `Editor::role(...)` / `aria_label(...)` | `comp:input/editor.rs:103 / 108` | 无障碍 |
| `Editor::context_menu(...)` | `comp:input/editor.rs:119` | 右键菜单（Qraft 的 `contextMenuSections` 需在此扩展） |
| `Editor::on_paste(...)` | `comp:input/editor.rs:133` | 粘贴拦截（编码/大文件保护） |
| `pub struct GutterStyle`；`impl EditorLineNumberRenderer for GutterStyle` | `comp:input/gutter_style.rs:14 / 22` | 行号渲染器接口（自研行号样式从这里接） |
| `GutterStyle::with_gap / with_line_number_color / with_active_line_number_color / with_line_number_font_family / with_line_number_font_size` | `comp:input/gutter_style.rs:117 / 129 / 141 / 153 / 165` | 行号样式项 |
| 搜索态 | `comp:input/search.rs`（文件存在） | 查找/替换的底层状态（**UI 需自研**） |
| 补全弹层 | `comp:input/popovers/completion_menu.rs` | 补全菜单组件（LSP 数据源需自研） |
| 诊断/hover 弹层 | `comp:input/popovers/{diagnostic_popover.rs,hover_popover.rs}` | 诊断展示 |
| 语法上下文/语言配置 | `comp:input/{syntax_context.rs,language_config.rs}` | 语言注入点（Qraft 的 40+ 语言映射） |
| 高亮：syntect 后端 | `comp:highlighter/syntect_backend.rs` | 主题色来自 syntect `.tmTheme` |
| 高亮：tree-sitter 语言 | `comp:highlighter/languages/` + `languages.rs` | 精确高亮，需为每种语言链 tree-sitter grammar |
| 高亮注册表 | `comp:highlighter/registry.rs` / `highlighter.rs` / `input_adapter.rs` | 语言→高亮器解析 |
| 文本缓冲 `Rope`/`RopeLines` | `ropey = 2.0.0-beta.1`（`base:Cargo.toml`，注册表已有） | 10 万行文本的标准结构 |
| 行号/折叠等视图状态 | `comp:input/{mod.rs,state.rs}`（折叠 API 待验证） | 见 §附 |
| 富文本/IM 输入 | `pre:` `EntityInputHandler`（`window.handle_input(InputEvent)`） | IME 组合输入的底层通道 |

### 5.3 Qraft `CodeEditor` props 契约逐项映射

> props 定义：`apps/desktop-tauri/src/components/ui/code-editor.tsx:155`（`CodeEditorProps`），下列行号为该文件内各字段所在行。

| props（行号） | 语义 | GPUI 对位 | 判定 |
| --- | --- | --- | --- |
| `value`(:157) / `onChange`(:159) | 受控文本 | `EditorState` + `Editor`；变更需事件回传 | 重建（薄壳） |
| `language`(:161) | 语言 id | `input::language_config` + `highlighter::registry` | 重建（映射表） |
| `readOnly`(:163) | 只读 | `Editor::readonly`（`editor.rs:93`） | 直接替代 |
| `folding`(:169) | 折叠 | 无成品折叠 API（待验证） | **自研** |
| `placeholder`(:171) | 占位文本 | `EditorState` 空态渲染 | 重建（轻） |
| `className`(:173) | 样式 | `Styled` | 直接替代 |
| `minimap`(:175) | 缩略图 | 无 | **自研**（或砍） |
| `title`(:177) / `header`(:183) / `actions`(:185) | 标题栏插槽 | 自研壳层组件 | 重建（轻） |
| `showStatusBar`(:193) / `statusBarRight`(:195) / `sizeBytes`(:201) / `showCharCount`(:203) | 状态栏 | 自研 | 重建（轻） |
| `showPaste`(:187) / `showOpenFile`(:189) / `showClear`(:191) | 工具栏按钮 | 自研 | 重建（轻） |
| `lineNumbers`(:208) | 行号开关 | `GutterStyle`（`gutter_style.rs:14`） | 直接替代 |
| `overviewRulerLanes`(:216) | 概览标尺 | 无 | 自研 / 砍 |
| `searchAnchor`(:218) | 搜索定位锚点 | 自研（App 级搜索索引） | 重建（轻） |
| `onMount`(:220) | 实例钩子 | 无对位（GPUI 用 `Entity` 引用替代） | 降级 |
| `fixedTheme`(:226) | 固定主题 | `highlighter` 主题 | 直接替代 |
| `wordWrap`(:231) / `onToggleWordWrap`(:236) | 折行 | `EditorState` 软换行（待验证） | 重建（轻） |
| `embedded`(:254) | 内嵌样式 | `Styled` | 直接替代 |
| `encoding`(:259) / `onEncodingChange`(:264) / `onEncodingReopen`(:269) / `onEncodingSave`(:274) / `encodingReopenAvailable`(:279) | 编码（GBK/UTF-8…） | Qraft 已有 Rust `text_encoding`；GPUI 侧只需 UI + 重载 | 重建（薄） |
| `onEolChange`(:285) | 换行符 | `EditorState`（EOL 待验证） | 重建（薄） |
| `contextMenuSections`(:290) | 右键菜单分区 | `Editor::context_menu`（`editor.rs:119`） | 重建（扩展菜单项） |
| `modelKey`(:298) | 多标签共享 model | 自研 `editorModelRegistry`（Qraft 已有同名 TS 模块） | 重建 |
| `indent`(:307) / `onIndentChange`(:312) / `hasOverride`(:317) | 缩进风格（2/4/Tab） | `input::language_config` + 自研缩进行为 | 重建 |
| `disableJsonValidate`(:327) | 关闭 JSON 校验 | 自研诊断（LSP/自研 validator） | 降级 |
| `onFileLoad`(:332) / `acceptFileDrop`(:338) | 拖放装入文件 | `ExternalPaths`（§12） | 重建（薄） |

### 5.4 Monaco 能力差距矩阵

| 能力 | Monaco（Qraft 现状） | GPUI 0.11 | 差距 | 处置 |
| --- | --- | --- | --- | --- |
| 语法高亮 | TextMate grammar + 语义着色，40+ 语言 | syntect/tree-sitter（`comp:highlighter/*`） | 语言覆盖面与语义着色弱 | **降级**，按常用语言优先接 tree-sitter |
| 查找替换 | 内置 `Ctrl+F`/`Ctrl+H`，正则/全词/区分大小写 | `input/search.rs` 有状态，无 UI | 缺 UI 与正则 | **重建**（M2，工作量小） |
| 多光标 | 内置（Alt+Click / Ctrl+D） | 无 | **硬缺口** | 自研（或砍 Ctrl+D） |
| 折叠 | 内置（语言感知） | 无成品 | **硬缺口** | 自研行范围折叠（M3） |
| minimap | 内置 | 无 | 缺 | 砍 / M4 自研 |
| 行号 | 内置 | `GutterStyle`（`gutter_style.rs:14`） | 无 | **直接替代** |
| 括号匹配 | 内置 | 无 | 缺 | 自研（简单配对，成本低） |
| 自动补全 | 内置 + LSP | `completion_menu.rs` 有 UI，无数据源 | 缺 provider | 重建（单词级补全 M2；LSP M4） |
| LSP | 内置客户端 | 无 | **硬缺口** | 自研（进程管理 + JSON-RPC + 诊断映射，M4/M5） |
| 大文件（10 万行） | 虚拟化 + 只读大文件模式 | `Rope` + 虚拟列表可承载；GPUI 无「大文件只读」成品 | 需自研分块加载 | 重建（复用 Qraft `LargeFileViewer` 策略，见 5.5） |
| IME 中文输入 | 成熟 | `EntityInputHandler` 通道存在，正确性待验证 | 风险点 | 待验证 + 专项测试 |
| 右键菜单 | 完整（含编辑器动作） | `Editor::context_menu`（`editor.rs:119`） | 需补菜单项 | 重建（薄） |
| 快捷键 | 完整 keybinding 体系 | GPUI `KeyBinding`/`key_dispatch` 完整 | 无 | 直接替代 |
| 主题 | 多套 Monaco 主题 | `highlighter` 主题 + 全局 theme | 无 | 直接替代 |

### 5.5 大文件（10 万行）策略

Qraft 已有成熟方案可直接平移语义：
- 现状：`apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:8`（注释：行内容按需 `fs_read_file_lines` 拉取行窗口）、`:75`（`createWindowCachePool(CACHE_WINDOWS, CACHE_FILES)`）、`:200-232`（按 `visibleUnits` 计算窗口并预取）；扫描侧 `useLargeFileScan.ts` + Rust `commands/fs_large_file.rs`（行索引 + 锚点窗口）。
- GPUI 侧：**保留「行索引 + 行窗口缓存池」**，渲染换 `virtual_list`（变高/固定行高皆可），滚动时对未命中窗口发异步请求；命中缓存直接出元素。只读模式下 `Editor::readonly`（`editor.rs:93`）足够；可编辑模式需 `Rope` 全量载入（10 万行内可接受，超过则拒绝编辑）。

### 5.6 自研模块拆分建议（`apps/desktop-tauri/src/editor/`）

| 文件 | 职责 | 依赖 |
| --- | --- | --- |
| `mod.rs` | 对外门面：`CodeEditor` 组件（对齐 Qraft 40 props 契约）、初始化与语言注册 | 下列全部 |
| `buffer.rs` | `Rope` 包装：行索引、增量编辑、编码/EOL 归一、保存脏标记 | `ropey` |
| `language.rs` | 扩展名/文件名 → 语言 id → 高亮器 + 缩进规则表（平移 Qraft `languageMap.ts`/`fileIcons.ts`） | `highlighter::registry` |
| `highlight.rs` | 高亮缓存（按可见行区间 + 代际戳失效，仿 Argus `cell_text` 缓存） | `highlighter` |
| `gutter.rs` | 行号、当前行、诊断标记、折叠三角 | `GutterStyle` |
| `fold.rs` | 折叠区间状态机 + 折叠后行映射 | 自研 |
| `search.rs` | 查找/替换（正则开关、全词、大小写）+ 匹配高亮 | `input/search` |
| `cursor.rs` | 多光标集合、选择、列编辑 | 自研 |
| `commands.rs` | keybinding 表：上下移动/缩进/注释/格式化/命令面板 | `pre:key_dispatch` |
| `context_menu.rs` | 右键菜单分区（平移 Qraft `MonacoMenuSection`） | `Editor::context_menu` |
| `encoding.rs` | 编码探测/转换 UI（复用 Rust `text_encoding`） | Qraft 后端 |
| `status_bar.rs` | 行列、字符数、字节数、语言、缩进、EOL | 自研 |
| `lsp.rs`（M4/M5） | LSP 客户端：进程、JSON-RPC、诊断/补全/跳转 | 自研 |

---

## 6. diff

### 6.1 结论

`comp:diff` 是**只读差异展示**组件（Unified/Split 两种布局），没有 Qraft 那套「worker 计算 + 可折叠 + 块级复制 + 导出补丁 + 两侧可编辑」的交互层。Qraft 的 `text_compare` 因此是**重建**，但可分层：底层 diff 算法用 `similar`（注册表已有 `similar-2.7.0`），中层用 `virtual_list`，上层自研块操作。

### 6.2 能力对照

| 能力 | Qraft 现状（file:line） | GPUI 0.11 | 判定 |
| --- | --- | --- | --- |
| 行对齐算法 | `apps/desktop-tauri/src/components/text-diff/diff-service.ts:69`（`new Worker('./diff.worker.ts')`，jsdiff 跑在 worker）；`monaco-diff-service.ts`（Monaco diff 计算行区间映射） | 无内置 diff 算法；`similar` crate 可用（`similar-2.7.0` 在注册表） | **重建** |
| 并排渲染 | `apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:102`（`TextDiffViewProps`）+ `monaco-diff-service.ts:160`（`renderSideBySide: true`） | `comp:diff` 提供只读 Split/Unified | 重建（UI 自研，可借组件） |
| 内联（Inline）模式 | `TextDiffViewProps.defaultInline`（`TextDiffView.tsx:118`） | `comp:diff` 支持 Unified（待验证具体开关） | 重建 / 部分替代 |
| 折叠相同块 | 有（展开上下文） | 无 | **自研** |
| 块级复制到对侧 | `TextDiffViewProps.onCopyBlock`（`TextDiffView.tsx:90`） | 无 | **自研** |
| 差异快照/导出补丁 | `onDiffSnapshot`（`TextDiffView.tsx:136`）+ 调用方导出 | 无 | **自研** |
| 两侧可编辑 | 两侧都是可编辑 Monaco | `comp:diff` 只读 | **自研** |
| 统计（+x/-y）与导航 | 有 | 无 | 自研（薄） |
| 忽略空白/大小写/EOL | props（`ignoreWhitespace`/`ignoreCase`/`ignoreEol`） | 需在算法层支持 | 自研（`similar` 可后处理） |
| 虚拟滚动 | Monaco 内部 | `virtual_list`（`base:virtual_list.rs:174`） | 直接替代 |

### 6.3 `text_compare` 复刻方案

1. **算法层**：`similar`（Myers/Patience）在后台任务（GPUI `background_executor`）计算 `Vec<DiffBlock{old_range,new_range,kind}>`；超过阈值（如 2 万行）降级为「仅统计 + 分块 lazy 计算」。
2. **渲染层**：左右两栏各自 `virtual_list`，行高随换行变化；同步滚动由一个 `ScrollHandle`（`pre:elements/div.rs:4347`）驱动，另一侧 `set_offset` 跟随；折叠块用「摘要行」替代实际行，行映射表 ∝ 折叠状态。
3. **交互层**：块级复制（`onCopyBlock` 语义）在 gutter 中点绘制浮动按钮；导出补丁由快照（`onDiffSnapshot`）→ 统一 diff 文本。
4. **与编辑器关系**：`text_compare` 的「并排可编辑」= 两个 `editor::Editor` + 差异装饰层，Qraft 现有 `TextDiffView` 的双侧 chrome（`TextDiffSideChrome`，`TextDiffView.tsx:91`）全部保留为自研壳层。

---

## 7. Markdown / 富文本

### 7.1 结论

- **只读渲染：直接替代**。`base:text` 自带 markdown 解析（依赖 crate `markdown 1.0.0`，非 pulldown-cmark）与 HTML（`html5ever 0.27` + `markup5ever_rcdom`），`comp:text::TextView::markdown(id, text)`（`compat.rs:68`）/`html`（`:79`）。
- **所见即所得编辑：不可行**。编辑接缝 `pub(crate) trait EditorSink`（`base:text/editor_seam.rs:17`）在 crate 内，外部只能 `set_text`/`push_str`（`state.rs:352 / 391`），没有编辑态。
- **Mermaid / KaTeX / HTML iframe：砍掉或降级**。GPUI 无 JS 引擎、无 DOM、无内嵌 webview。

### 7.2 只读渲染 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `TextViewState::markdown(text, cx)` | `base:text/state.rs:192` | 解析 markdown 入状态 |
| `TextViewState::html(...)` | `base:text/state.rs:197` | 解析 HTML（已 sanitize 由调用方负责） |
| `TextViewState::set_text` / `push_str` | `base:text/state.rs:352 / 391` | 更新内容（流式输出可用 `push_str`） |
| `selectable` / `selection_format` / `scrollable` / `is_clamped` | `base:text/state.rs:298 / 310 / 326 / 342` | 只读交互开关 |
| `rendered_text` / `set_range_highlights` / `reveal_range` | `base:text/state.rs:674 / 722 / 758` | 搜索命中/定位 |
| `bounds` / `list_state` | `base:text/state.rs:880 / 885` | 布局观测（测试断言可用） |
| `pub struct TextView`；`TextView::new(&Entity<TextViewState>)` | `comp:text/compat.rs:40 / 58` | 渲染元素 |
| `TextView::markdown(id, text)` / `html(id, text)` | `comp:text/compat.rs:68 / 79` | 一步渲染 |
| `style / selectable / inline_code_style / list_style / blockquote_style / selection_format / scrollable / stream_fade / motion / max_lines / code_block_actions / table_actions / on_link_click` | `comp:text/compat.rs:102 / 107 / 114 / 121 / 127 / 132 / 137 / 147 / 153 / 158 / 163 / 172 / 181` | 样式与行为定制 |
| `MarkdownExtensions`（解析插件） | `base:text/markdown_ext.rs:249` | 见下表 |
| `MarkdownPlugin` trait / `MarkdownNode` / `MarkdownParseContext` | `base:text/markdown_ext.rs:48 / 111 / 81` | 自定义块节点 |
| `BlockNode::render_with_id` / `render` | `base:text/markdown_ext.rs:224 / 240` | 自定义块渲染 |

**`MarkdownExtensions` 能力**（这决定 Qraft 的 front matter / alert / 任务列表能否渲染）：

| 方法 | 位置 | 用途 |
| --- | --- | --- |
| `parser_revision` | `markdown_ext.rs:266` | 插件缓存失效 |
| `frontmatter` | `markdown_ext.rs:277` | YAML front matter（Qraft markdown 编辑器有此需求） |
| `mdx` | `markdown_ext.rs:287` | MDX 语法开关 |
| `raw_html(bool)` | `markdown_ext.rs:300` | 原始 HTML 透传开关（默认关闭更安全） |
| `block_parser<F>` | `markdown_ext.rs:307` | 注册自定义块解析器 |
| `block_renderer<F,E>(name, renderer)` | `markdown_ext.rs:319` | 注册自定义块渲染器 |
| `block_surface<F>(name, render)` | `markdown_ext.rs:369` | 块级自定义绘制面 |
| `plugin<P>` | `markdown_ext.rs:385` | 组合插件 |
| `RenderContext::with_code_block_highlighter / with_image_source / on_link_click / with_foreground_ranges / with_markdown_extensions` | `base:text/editor_host.rs:84 / 93 / 102 / 158 / 165` | 代码高亮、图片源、链接点击、搜索高亮、插件注入 |
| `MarkdownNode::{new, name, as_text, as_markdown, source_range, accessibility_name, accessibility_label}` | `markdown_ext.rs:120 / 137 / 142 / 147 / 152 / 157 / 161` | 自定义节点 API |

### 7.3 Qraft `markdown-editor` 迁移方案

现状：`apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:19-27`（tiptap：`@tiptap/react` + StarterKit + TaskList/TaskItem + Table 系列 + Placeholder）；`extensions.ts`；`markdown-doc.ts`；`tiptap-spike.test.ts` 覆盖往返；测试里 mock 了 `renderMermaidIn` 与 KaTeX 渲染（全前端、依赖 DOM）。

| 能力 | Qraft 现状 | GPUI 0.11 | 判定 | 方案 |
| --- | --- | --- | --- | --- |
| Markdown 源码编辑 | tiptap 所见即所得 | `editor::Editor`（`comp:input/editor.rs:41`） | 重建 | 编辑器 + 预览分栏（Typora 的「源码 ↔ 预览」二选一，不是 WYSIWYG） |
| 实时预览 | ProseMirror 渲染 | `TextView::markdown`（`compat.rs:68`） | 直接替代 | 分栏预览；滚动同步用行号映射 |
| Front matter | tiptap-markdown 会吃掉 front matter（代码注释已标注红线，`MarkdownEditor.tsx:12`） | `MarkdownExtensions::frontmatter`（`markdown_ext.rs:277`） | 直接替代 | 自定义 block 渲染为只读块 |
| 表格 | tiptap table 扩展 | `MarkdownExtensions::block_surface`（`markdown_ext.rs:369`）+ `TableData`（`base:text` 导出） | 重建 | 只读渲染走内置；编辑态用 §2 表格组件 |
| 任务列表 | TaskList 扩展 | `TaskToggleEvent`（`comp:text/mod.rs` 再导出） | 重建 | 自定义块 + 点击切勾 |
| Mermaid | 前端 `mermaid` 库（`../markdown-mermaid`） | 无 JS 引擎 | **砍掉 / 降级** | 构建期或外部 CLI 预渲染 SVG → 内嵌（`resvg` 可栅格化），或直接不渲染 |
| KaTeX 公式 | 前端 katex | 无 JS 引擎 | **砍掉 / 降级** | 公式预渲染为 SVG/PNG；纯文本降级兜底 |
| HTML 内嵌 | DOMPurify + `dangerouslySetInnerHTML` | `TextView::html`（`compat.rs:79`） | 降级 | 只读、无脚本、无 iframe；`raw_html(false)` 更安全 |
| 导出/往返 | `markdown-doc.ts` 序列化 | 无 | 重建 | 源码即真相（源码模式天然无损，反而解决 tiptap 吃格式问题） |

> **决策建议**：`markdown_editor` 从「所见即所得编辑器」降级为「源码编辑器 + 预览」。这条降级同时消除 tiptap 的格式丢失风险（`MarkdownEditor.tsx:12` 注释里的数据安全红线），是收益大于损失的一次降级。

---

## 8. 图片 / 图表 / 二维码

### 8.1 结论

图片显示、SVG 栅格化、二维码生成/识别、像素处理在 Rust 侧全部有 crate（注册表已存在）；GPUI 只负责「把 RGBA 显示出来」。**WebView 专属能力（canvas 重编码、`<video>` 抽帧、EXIF 解析、`ImageData` 矩阵）必须迁移到 Rust 或砍掉。**

### 8.2 API / crate

| 能力 | 源码位置 | 说明 |
| --- | --- | --- |
| `img(path_or_url)` / `img(Arc<RenderImage>)` | `pre:img.rs`（`elements/img.rs`） | 图片元素，支持从文件路径或内存图像 |
| `pub struct RenderImage`；`RenderImage::new(data: impl Into<SmallVec<[Frame; 1]>>)` | `pre:assets.rs:43 / 59-61` | 内存图像（RGBA `Frame`）→ 交给 `img()` 显示 |
| `RenderImageParams` | `pre:assets.rs:37` | 渲染参数（缩放/填充） |
| `RenderImage::into_bytes` | `pre:assets.rs:71` | 反向导出字节 |
| 图像解码 crate | `image 0.25.x`（`base:Cargo.toml` 可选依赖；注册表 `image-0.25.9/0.25.10`） | PNG/JPEG/WebP/GIF 解码编码 |
| SVG 栅格化 | `resvg-0.45.1 / 0.46.0`（注册表已有） | 二维码 SVG、Markdown 图、图标栅格化 |
| 二维码生成/识别 | `qrcode-0.14.1` / `rqrr-0.7.1`（注册表已有） | 全 Rust，无需 JS |
| 图表 | `base:plot/`（`plot/label.rs:83 truncate_text_to_width` 等）+ `comp:chart/` | 折线/柱状等图表绘制（API 待验证） |
| 像素处理 | 自定义 `Vec<u8>` RGBA 矩阵 + `image` crate | 缩放/滤镜/色盲模拟 |

### 8.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 图片格式转换（含缩放/背景合成） | `apps/desktop-tauri/src/tools/ImageConverter.tsx:2`（canvas 重编码）、`:172`（`canvas` 转换）、`:181-184`（`createElement('canvas')` + `getContext('2d')`） | `image 0.25` + `resvg` + `RenderImage::new`（`pre:assets.rs:59`） | **重建** | Rust 侧解码→缩放（`image::imageops`）→编码；预览用 `img(Arc<RenderImage>)`；GIF→WebP 同理 | M2 |
| 二维码生成 | `apps/desktop-tauri/src/tools/QrcodeTool.tsx:18`（`import QRCode from 'qrcode'`）、`:40-42`（canvas 读取图片尺寸做对比图） | `qrcode-0.14.1` 生成 + `resvg` 出 SVG/PNG + `img` 预览 | **重建** | 生成走 Rust（Rust 版已存在 `qrcode` crate，无 IPC 往返延迟问题）；预览直接 `img` | M2 |
| 二维码识别（截图解析） | 前端 `jsQR`（同类库） | `rqrr-0.7.1` | 重建 | Rust 解码，返回文本 + 定位框坐标供叠加绘制 | M2 |
| 色盲模拟（像素矩阵） | `apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:2`（canvas 像素级颜色矩阵）、`:109-115`（`getImageData(0,0,w,h)`） | 自研 RGBA 矩阵 + `RenderImage` | **重建** | Rust 逐像素矩阵后回传 RGBA，预览用 `img`；滑动对比用双图层 | M3 |
| PNG 压缩 | `apps/desktop-tauri/src/tools/PngCompressor.tsx:34`（`invokeCommand`）、`:128/:168`（`png_compress` 命令） | 已是 Rust（`apps/desktop-tauri/src-tauri` `media/png`），GPUI 侧直接调 crate | 直接替代 | 去掉 IPC 层，直接函数调用 + `background_executor` | M1 |
| 图片元数据（EXIF/尺寸/色彩） | 前端解析（`image_metadata` 工具） | Rust `image` + EXIF crate（版本待验证） | 降级 | 只读展示；不保证全 EXIF 标签 | M3 |
| 视频转 GIF | `apps/desktop-tauri/src/tools/VideoToGif.tsx:4-6`（前端 `<video>` 抽帧 + canvas `drawImage` 取 RGBA，Rust `gif_encode` 编码）、`:35-38`（`invokeCommand`） | 无 `<video>`；抽帧需外部 ffmpeg sidecar | **降级 / 砍** | 方案 A：内置 ffmpeg 二进制抽帧（体积 +40MB）；方案 B：仅支持已导出的帧序列；建议 M4 再评估 | M4 |
| 图表（folder_analyzer 占比图等） | ECharts/自绘 SVG（前端） | `comp:chart` / `base:plot`（待验证 API） | 重建 / 直接替代 | 简单柱状/环形自绘 div；复杂图表用 plot | M3 |
| 图标（SVG） | lucide-react | `svg()` 元素 + `resvg` | 直接替代 | 内联 SVG（Qraft 图标可转 `include_str!` 静态资源） | M1 |

---

## 9. PDF / Office

### 9.1 结论

GPUI 生态**没有** PDF/Office 渲染组件，两者都是「重建」。PDF 是重资产（渲染引擎），Office 只读可做、编辑建议砍。

### 9.2 PDF 方案对比

| 维度 | `pdfium-render`（PDFium 绑定） | `mupdf`（MuPDF 绑定） |
| --- | --- | --- |
| 渲染 | 需打包 `pdfium` 动态库（Win: `pdfium.dll`，~5MB/平台） | 需构建/打包 MuPDF（静态库，体积更大） |
| 文本层/选择 | 提供文本页提取与字符框，够做选择与搜索 | 同样提供，且结构化能力更强 |
| 标注 | PDFium 有表单/标注 API（受限） | MuPDF 标注 API 更完整 |
| 搜索 | 需自研（文本层 + 区间高亮） | 同 |
| 缩略图 | 低 DPI 渲染（快） | 同 |
| 性能 | 单页渲染毫秒级，适合滚动式按页虚拟化 | 相近，首次加载更重 |
| 打包/许可 | PDFium：BSD-3（可商用）；crate `pdfium-render` 需预置动态库 → 构建脚本复杂 | MuPDF：**AGPL/商业双许可**（AGPL 传染性强，Qraft 若闭源分发须买商业许可） |
| 版本 | 不在本机 registry（待验证：`cargo add pdfium-render --dry-run`） | 不在本机（待验证） |

**建议**：选 **pdfium-render**（许可无风险、体积可控）。若许可/体积不可接受，则 PDF 能力整体降级为「只抽文本/元数据」。

### 9.3 Office 方案

| 格式 | 方案 | 结论 |
| --- | --- | --- |
| `.xlsx` | `calamine 0.26.1`（注册表已有）只读取值 + 自研网格 | **重建（只读）** |
| `.docx` | zip + `quick-xml` 自研流式抽取（段落/表格/样式），或 `docx-rs`（crate 不在本机，版本待验证） | **重建（只读）** |
| `.pptx` | 建议**砍掉**（渲染成本远高于收益）；保留「导出为图片」降级 | 砍 |
| 预览保真 | 无法访问系统 Office/无 webview → 版式、字体、浮层必然有差异 | **降级已注定** |

### 9.4 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力 | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| PDF 阅读/编辑 | `apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx`、`pdfOps.ts`、`pdfOverlay.ts`、`pdfForm.ts`、`pdfDocsStore.ts`（pdf.js） | 无内置 | **重建** | pdfium 渲染到 `RenderImage`；页面虚拟化（同 §3 `virtual_list`）；文本层选择 + 搜索；表单/标注降级 | M3 |
| PDF 缩略图/目录 | 同上（pdf.js outline） | 无 | 重建 | 低 DPI 批量渲染 + 缓存池 | M3 |
| XLSX 只读 | `apps/desktop-tauri/src/tools/office/xlsxModel.ts` + `OfficeEditor.tsx` | `calamine` | 重建 | 表/行/列 → `TableState`（§2），公式只读值 | M3 |
| DOCX 只读 | `apps/desktop-tauri/src/tools/office/docxRender.ts`、`docxEdit.ts` | 无 | 重建/降级 | 段落 + 内联样式映射到 `TextView` 的富文本流；复杂版式降级 | M3 |
| PPTX | `apps/desktop-tauri/src/tools/office/pptxModel.ts` | 无 | **砍掉** | 只保留「导入为缩略图」的降级路径 | M5 |
| Office 编辑 | docx/xlsx 编辑 | 无 | **砍掉** | 只读预览 + 提示用户用外部应用 | M5 |

---

## 10. 文本测量 / 字体 / 截断

### 10.1 结论

文本度量能力完整（`TextSystem` + `TextLayout` 缓存），**字体注册是运行时 API**（可加载 mono 字体），**但没有现成的「省略号截断」链式 API**，需要自研一次（复用 `base:plot/label.rs:83` 的思路）。

### 10.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `TextSystem::add_fonts(&mut self, fonts: Vec<Cow<'static,[u8]>>)` | `pre:text_system.rs:301` | 运行时字体注册 |
| `TextSystem::get_font_for_id` / `resolve_font` | `pre:text_system.rs:335 / 351` | 字体解析 |
| `TextSystem::bounding_box(...)` | `pre:text_system.rs:379` | 文本测量（宽高） |
| `PlatformTextSystem::add_fonts(&self, ...)` | `pre:platform.rs:1632`（默认实现 `:1680`） | 平台级字体加载入口 |
| `Styled::text_size` / `font_family` / `font` / `line_height` / `text_color` | `pre:styled.rs:538 / 708 / 720 / 740 / 514` | 排版属性 |
| `truncate_text_to_width(...)`（参考实现） | `base:plot/label.rs:83` | 截断算法样板 |
| 富文本测量/布局缓存 | `base:text/state.rs`（`TextViewState` 内部布局）、`pre:text_system/line_layout.rs` | 段落布局结果可复用 |
| 无障碍文本上报 | `comp:table/delegate.rs:149 cell_label` / `:159 row_label`；`base:table.rs:69` ARIA；`base:a11y_disabled.rs` | 屏幕阅读器文本 |

### 10.3 Qraft 字体/字号设置映射

| 能力 | Qraft 现状 | GPUI 0.11 | 判定 | 要点 |
| --- | --- | --- | --- | --- |
| 全局 UI 字体族/字号 | `apps/desktop-tauri/src/store/config` + `globals.css` 字体 token（跟随设置） | `theme.font_family` + `Styled::font_family`（`styled.rs:708`） | 直接替代 | 启动时 `add_fonts` 注册打包字体 |
| 编辑器 mono 字体 | Monaco 配置 `fontFamily/fontSize` | `add_fonts`（`text_system.rs:301`）+ `font_family` + `text_size` + `line_height` | 直接替代 | 自研 `GutterStyle::with_line_number_font_family`（`gutter_style.rs:153`）对齐行号大小 |
| 等宽/比例混排（AGENTS.md 字体分工） | CSS `font-mono` 仅编辑器/技术只读 | 元素级 `font_family` | 直接替代 | 遵守现有分工：编辑/哈希/IP 用 mono，其余 UI 字体 |
| 行高/行距 | Monaco `lineHeight` | `line_height`（`styled.rs:740`） | 直接替代 | 行高变化需失效文本布局缓存（代际戳） |
| 截断 + 省略号 | CSS `truncate` | 无链式 API | **自研** | `measure → 二分截断 → 追加 "…"`；缓存键同 Argus `cell_text.rs:18/22` |

---

## 11. 滚动 / Resizable / 分栏

### 11.1 结论

滚动与分栏都有底层构件；Qraft 的 `ResizablePanelGroup`（AGENTS.md 规定全仓库统一左右分栏）可用 `resizable` 直接替代，语义差异主要在「百分比尺寸」与「像素尺寸」的表达。

### 11.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `pub struct ScrollHandle(...)` | `pre:elements/div.rs:4347` | 滚动容器句柄 |
| `overflow_y_scroll` / `overflow_x_scroll` / `scrollbar_width` 等 | `pre:elements/div.rs`（`Styled` 扩展，具体行号待验证） | 滚动容器样式 |
| `track_scroll(&ScrollHandle)` | `pre:elements/div.rs`（同上，待验证行号） | 绑定句柄 |
| `Scrollbar` / `ScrollbarMode` / `ScrollBounce` | `base:scrollbar.rs`、`base:scroll_bounce.rs` | 滚动条绘制与回弹 |
| resizable 面板 | `base:resizable/`（目录）、`comp:resizable/` | 可拖拽分栏（API 待验证：`ResizablePanel`/`ResizablePanelGroup` 拆分比例的类型） |
| dock（多面板停靠） | `base:dock/`、`comp:dock/` | 编辑器类布局（可替代 Qraft 的「侧栏 + 主区 + 底部面板」） |
| `list_settings`（列表行距/overscan 全局） | `base:list_settings.rs` | 与滚动性能相关 |

### 11.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力 | 结论 | 要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 左右分栏（工具主区统一契约） | `ResizablePanelGroup orientation="horizontal"`（AGENTS.md 规定；`react-resizable-panels`） | `resizable`（`base:resizable/`） | **直接替代** | Qraft 用字符串百分比（`defaultSize="50"`），GPUI 需换算为 flex 比例；`minSize` 对应最小像素 | M1 |
| 侧栏宽度拖拽 | `apps/desktop-tauri/src/tools/code-editor-workspace/SidebarResizeHandle.tsx` | resizable 单面板 | 直接替代 | 宽度持久化到 workspace store | M2 |
| 满高滚动区（结果面板） | AGENTS.md「outline」+ `min-h-0 flex-1 overflow-auto`（禁 Radix ScrollArea） | `overflow_y_scroll` + `ScrollHandle` | 直接替代 | 无 Radix 包裹问题，天然正确 | M1 |
| 空态双向居中 | AGENTS.md 空态规范（`items-center justify-center`） | `flex().items_center().justify_center()` | 直接替代 | 无 table 包裹塌缩问题 | M1 |
| 底部状态栏 | 各面板 `border-t px-2 py-0.5 text-xs` | `comp:status_bar`（存在，API 待验证）或自绘 | 直接替代 | | M2 |
| 多面板停靠（编辑器工作台） | `EditorWorkbench.tsx`（自研布局） | `dock`（可选） | 重建/可选 | 先自研固定布局，dock 作为后续增强 | M4 |

---

## 12. 拖拽

### 12.1 结论

GPUI 的拖拽是**「值 + 拖拽视图」**模型：`on_drag(value, constructor)` 产生拖拽，目标侧通过 `drop_listeners` 接收；**OS 文件拖入被自动翻译成内部 drag**（`pre:window.rs:6175`），因此「拖文件到工具」可以直接实现，不需要 Tauri 的 `fs_authorize_dropped_paths` 授权链——但需要重新定义安全边界。

### 12.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `on_drag<T, W>(value: T, constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W>)` | `pre:elements/div.rs:639`（注释 `:634`：imperative API，等价于 `StatefulInteractiveElement::on_drag`） | 拖起 |
| `external_drag_payload<T>` | `pre:elements/div.rs:665` | 拖出窗口时给平台的 payload |
| `on_drag_move` | `pre:elements/div.rs:691` | 拖拽移动回调 |
| `drop_listeners: Vec<(TypeId, DropListener)>` | `pre:elements/div.rs:2269`（注册 `:593`，派发 `:3007-3021`） | 放置目标 |
| `on_file_drop_exit` | `pre:elements/div.rs:338` | 文件拖入退出 |
| `pub struct ExternalPaths(pub SmallVec<[PathBuf; 2]>)` | `pre:interactive.rs:715` | OS 文件拖入的载荷 |
| `pub enum FileDropEvent { Entered{position,paths}, Pending{position}, Submit{position}, Exited, Ended }` | `pre:interactive.rs:758` | 原生文件拖放事件 |
| 平台事件转内部拖拽 | `pre:window.rs:6175-6200` | `Entered` → `AnyDrag`（value = `ExternalPaths`），`Submit` → MouseUp |

### 12.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力 | 结论 | 要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 拖文件到工具（图片/PDF/代码编辑器） | `acceptFileDrop` props（`code-editor.tsx:338`）；Tauri `fs_authorize_dropped_paths`（`apps/desktop-tauri/src-tauri/src/main.rs:243`） | `ExternalPaths`（`interactive.rs:715`）+ `FileDropEvent`（`:758`）+ `on_file_drop_exit`（`div.rs:338`） | **重建（薄）** | 收到 `ExternalPaths` 后直接读文件；权限模型改为「进程内读」→ 需保留路径校验（拒绝符号链接/超长路径） | M2 |
| 拖拽分栏 | 拖拽手柄（`react-resizable-panels` 内置） | `resizable`（§11） | 直接替代 | | M1 |
| 拖拽 tab 重排 | `EditorTabsBar.tsx` / `TabContextMenu.tsx` | `on_drag` + drop | 重建 | 拖拽值 = tab id；目标行中缝判定 | M3 |
| 拖拽目录移动 | `fileOps.ts` + `TreeOperationDialogs.tsx` | `on_drag` + drop | 重建 | 禁止拖入自身子树（需祖先判定） | M3 |
| 拖出到桌面 | Tauri 原生支持 | `external_drag_payload`（`div.rs:665`） | 降级/重建 | 平台支持度待验证 | M5 |
| 拖拽悬停高亮 | CSS `:hover`/`drag-over` | drop listener + 自管状态 | 重建（薄） | 高亮态放 Entity 状态 | M2 |

---

## 13. 性能范式

### 13.1 结论

GPUI 的渲染粒度是 **Entity → 元素树 diff**：状态变更后 `cx.notify()` 触发该 Entity 子树重绘，而不是 React 的整树 diff。因此性能工作集中在**三件事**：常量行高虚拟化、文本布局/形状缓存、按代际戳失效。

### 13.2 范式清单（Argus 验证过 + GPUI 原生）

| 范式 | 依据 | 做法 |
| --- | --- | --- |
| 行虚拟化 | `comp:table/state.rs:2215`（spacer 虚拟化）、`argus:AGENTS.md:18`（历史表 `uniform_list` 虚拟化并独立为缓存区域） | 只渲染可见行 + overscan；`rows_count` 报总量 |
| 列虚拟化 | `comp:table/state.rs:2112`（header leaf-column virtualization） | 宽表只渲染可见列 |
| 文本/形状缓存 | `argus:tables/cell_text.rs:210-417`（`CachedInlineText` + shape 池）、`AGENTS.md:10`（代际戳 `value_gen/name_gen/style_epoch`） | 缓存键 = 文本 + 字号 + 颜色 + 字体；主题/缩放变化整体失效 |
| 区域重绘 | `argus:AGENTS.md:18`（`RegionKind::HistoryTable`、`Desktop::notify_snapshot`） | 只通知内容变化的区域，不整窗刷新 |
| 视图轻量化 | `argus:AGENTS.md:19`（`ViewElement::following`：`TableBody` 随表格渲染、不自存状态） | 表格/列表本体无状态，状态在 `TableState` |
| 悬停不重绘 | `argus:AGENTS.md:17`（`hover_fills_in_place`：只改底色不重绘，需主动请求） | 悬停态避免触发布局 |
| 滚动期隔离帧 | `argus:AGENTS.md:13`（`ScrollHandle::gliding()` 期间自行请求隔离帧） | 平滑滚动时悬浮层与正文同帧 |
| 避免每帧布局 | `argus:AGENTS.md:23`（不在每帧复制快照/重建表格） | 数据快照按事件更新，渲染只读 |

### 13.3 基准建议（迁移验收指标）

| 场景 | 指标 | 方法 |
| --- | --- | --- |
| 万级列表（10k 行，固定行高） | 滚动 60fps 不掉帧；首帧 < 100ms | `uniform_list` + 帧计时（`Window::on_frame`） |
| 变高列表（diff 5000 行） | 滚动 60fps；测高缓存命中率 > 95% | `virtual_list` + 命中计数 |
| 表格（10k 行 × 12 列） | 滚动 60fps；`visible_rows_changed` 每次 ≤ 1 | `TableState` + 计数 |
| 编辑器（10 万行只读） | 打开 < 300ms；滚动 60fps；内存 < 300MB | 行窗口缓存池（§5.5） |
| 编辑器（1 万行可编辑） | 输入延迟 < 16ms | 高亮只重算可见行 |
| 文本测量 | 同文本同字号重复测量 < 1µs（缓存命中） | 缓存命中率断言 |

---

## 14. 无头测试

### 14.1 结论

GPUI 提供进程内无头测试（`TestAppContext` + `#[gpui::test]`），可断言几何、行数、滚动偏移、焦点；**无跨平台视觉回归**（`VisualTestContext` 仅 macOS，`HeadlessAppContext` 可截帧但无 GPU 一致性保证）。Qraft 现有 Vitest 断言以 DOM 语义为主（`data-testid`、文本内容），迁移后需改成「委托状态 + 可见范围」断言。

### 14.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `#[gpui::test]` | `gpui-pre-macros`（crate 存在） | 测试宏（初始化 App + 断言上下文） |
| `TestAppContext::build_with_text_system(dispatcher, fn_name, platform_text_system)` | `pre:app/test_context.rs:161` | **真实文本整形**（几何断言必需） |
| `add_window(build_window)` / `open_window` | `pre:app/test_context.rs:298 / 366` | 建窗并拿到 `WindowHandle<V>` |
| `disable_accessibility()` / `skip_drawing()` | `pre:app/test_context.rs:201 / 208` | 关无障碍/跳绘制（加速） |
| `pub struct VisualTestContext` | `pre:app/test_context.rs:882` | 视觉测试上下文（macOS） |
| `HeadlessAppContext`（`capture_screenshot`） | `pre:app/headless_app_context.rs` | 无 GPU 截帧 |
| 事件模拟 | `pre:app/test_context.rs`（`simulate_click`/`simulate_input`/`simulate_keystroke` 等，具体列表待验证） | 模拟鼠标/键盘/输入 |
| IME 提交 | `window.handle_input(InputEvent)`（`pre:window.rs`） | 组合输入测试通道（待验证） |

### 14.3 测试骨架（可直接作为迁移验收模板）

```rust
use gpui::TestAppContext;
use gpui_base::TestPlatformTextSystem; // 具体类型名待验证：build_with_text_system 的第三个参数

#[gpui::test]
async fn table_rows_and_visible_range(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
    });

    let state = cx.update(|cx| {
        let delegate = JsonTableDelegate::new(sample_rows(10_000));
        cx.new(|cx| TableState::new(delegate, cx))
    });

    let handle = cx.add_window(|window, cx| DataTable::new(&state));
    handle.update(cx, |_, _, cx| {
        // 1) 行数（虚拟化的总量口径）
        assert_eq!(state.read(cx).delegate().rows_count(cx), 10_000);
        // 2) 虚拟化：可见行数远小于总量
        let visible = state.read(cx).visible_range().rows().clone();
        assert!(visible.len() < 64, "virtualized window too large: {visible:?}");
        // 3) 值/往返（dump 是稳定的 golden 入口）
        assert_eq!(state.read(cx).headers(cx)[0], "id");
        assert_eq!(state.read(cx).dump_range(0..2, cx).1[0][0], "row-0");
    });

    // 4) 排序：perform_sort 后顺序变化
    handle.update(cx, |_, window, cx| {
        state.update(cx, |state, cx| {
            state.delegate_mut().perform_sort(0, window, cx);
            assert_eq!(state.dump(cx).1[0][0], "row-0");
        });
    });

    // 5) 选择：键盘/点击后的选择态
    handle.update(cx, |_, _, cx| {
        state.update(cx, |state, cx| {
            state.set_selected_row(3, cx);
            assert_eq!(state.selection(), TableSelection::Row(3));
        });
    });
}

#[gpui::test]
async fn uniform_list_scroll_and_range(cx: &mut TestAppContext) {
    // 断言滚动偏移与渲染行区间：scroll_to_item 后 handle.offset() 变化
    // 具体断言依赖 UniformListScrollHandle 的读接口（待验证方法名）
}

#[gpui::test]
async fn editor_line_numbers_and_readonly_geometry(cx: &mut TestAppContext) {
    // 1) 只读 Editor 能被键盘输入影响？readonly 下不应变
    // 2) GutterStyle 行号宽度随行数变化（1 行 vs 10000 行）
    // 3) TextViewState::bounds 断言文本几何（真实文本系统下可精确断言）
}
```

**断言口径对照**（Qraft DOM 断言 → GPUI 断言）：

| Qraft 断言 | 迁移后断言 |
| --- | --- |
| `screen.getByTestId('x')` | Entity 上的 `id` / `ElementId`（需在实现里保留稳定 id） |
| `toHaveTextContent('rows: 10000')` | `delegate.rows_count(cx)` / `state.dump(cx)` |
| `fireEvent.scroll(...)` | `handle.scroll_to_item(ix, ScrollStrategy::Top)` + `offset()` |
| 焦点 `document.activeElement` | `focus_handle.is_focused(window)` |
| 轮询 `waitFor` | 无（GPUI 测试同步推进；`cx.run_until_parked()` 类 API 待验证） |
| Monaco textarea shim | `EditorState` 的文本读写（`state.text()`，具体方法待验证） |

---

## 15. 自研 / 降级清单

| # | 能力 | 判定 | 影响面 | 里程碑 |
| --- | --- | --- | --- | --- |
| 1 | 表格（委托 + 虚拟化 + 排序 + 选择 + 列宽） | **直接替代** | `JsonArrayTable`、`folder-analyzer/ScanResultsPanel`、`office/xlsxModel` | M2 |
| 2 | 单元格文本测量/截断/内容测宽 | **重建**（小） | 所有表格/列表 | M2 |
| 3 | 虚拟列表（万级） | **直接替代** | `HistoryPanel`、`DuplicateDetector`、搜索结果 | M1 |
| 4 | 树 + 懒加载 + 展开持久化 | **重建** | `FolderTreeSection`、`EditorLeftSidebar` | M2 |
| 5 | 代码编辑器壳（props 契约 40 项） | **重建** | `components/ui/code-editor.tsx` 全部消费方（约 20+ 工具） | M2 |
| 6 | 查找替换 UI | **重建** | 编辑器、diff | M2 |
| 7 | 多光标 / 折叠 / minimap | **重建 / 砍** | 编辑器高级用例 | M3–M4 |
| 8 | 自动补全 / LSP | **重建（重）** | 编辑器 | M4–M5 |
| 9 | 大文件只读查看（10 万行） | **重建（中）** | `LargeFileViewer.tsx` | M2 |
| 10 | diff（只读 + 块操作 + 可编辑并排） | **重建** | `text_compare`、`FileCompareView` | M3 |
| 11 | Markdown 只读渲染 | **直接替代** | 预览、文档面板 | M1 |
| 12 | Markdown 编辑（WYSIWYG） | **降级**（源码 + 预览） | `markdown-editor` | M3 |
| 13 | Mermaid / KaTeX | **砍掉 / 降级**（预渲染） | markdown 预览 | M4 |
| 14 | 图片编解码 / 转换 / 色盲矩阵 | **重建（中）** | `ImageConverter`、`ColorBlindnessSimulator` | M2–M3 |
| 15 | 二维码生成/识别 | **重建（小）** | `QrcodeTool` | M2 |
| 16 | 视频转 GIF | **降级 / 砍**（需 ffmpeg sidecar） | `VideoToGif` | M4 |
| 17 | PDF 渲染/搜索/缩略图 | **重建（重）** | `pdf/*` | M3 |
| 18 | PDF 标注/表单编辑 | **降级** | `pdfForm.ts`、`pdfOverlay.ts` | M4 |
| 19 | Office 只读（xlsx/docx） | **重建（中）** | `office/*` | M3 |
| 20 | Office 编辑 / pptx | **砍掉** | `office/*` | M5 |
| 21 | 拖放文件（OS → 工具） | **重建（薄）** | 全部 `acceptFileDrop` 消费方 | M2 |
| 22 | 分栏 / Resizable | **直接替代** | 全仓库工具主区 | M1 |
| 23 | 无头测试基座 | **直接替代 + 自建断言层** | 全仓库测试 | M1 |

### 里程碑建议

- **M1（基座）**：virtual_list/uniform_list、Resizable、TextView 只读、测试骨架、字体注册、theme 映射。
- **M2（表格 + 编辑器壳 + 列表）**：§2 表格委托、§3 列表、§4 树、§5.1 编辑器壳（只读+基础编辑）、截断/测量缓存、拖放。
- **M3（diff + 富文本 + 图像 + PDF/Office 只读）**：§6、§7、§8、§9（pdfium + calamine）。
- **M4（高级编辑）**：多光标、折叠、LSP、PDF 标注降级、ffmpeg。
- **M5（收尾）**：pptx 砍掉收尾、拖出窗口、dock 可选增强。

---

## 附：待验证清单（附验证命令）

| # | 待验证项 | 验证命令 / 方法 |
| --- | --- | --- |
| 1 | `comp:tree.rs` / `comp:sidebar/` 的实际构造函数与 API | `grep -n "pub fn \|pub struct" ~/.cargo/registry/src/*/gpui-component-0.11.0/src/tree.rs`；`ls .../src/sidebar/` |
| 2 | `resizable` 的 `ResizablePanelGroup` 对位 API | `grep -rn "pub struct\|pub fn " .../gpui-base-0.11.0/src/resizable/` |
| 3 | `component::list` 是否内部虚拟化 | 读 `.../gpui-component-0.11.0/src/list/`；或看 `virtual_list` 是否为唯一虚拟化入口 |
| 4 | `ScrollHandle` 的完整方法（offset/set_offset/viewport） | `grep -n "pub fn " .../gpui-pre-0.3.14/src/elements/div.rs | sed -n '/4347/,/4600/p'` |
| 5 | `TableState` 粘性表头实现与 `header_row_height` 行为 | 读 `comp:table/state.rs:2100-2230` |
| 6 | `EditorState` 的文本读写/软换行/EOL/折叠 API | `grep -n "pub fn " .../gpui-component-0.11.0/src/input/state.rs` |
| 7 | IME 组合输入的测试提交路径 | `grep -rn "handle_input\|EntityInputHandler" .../gpui-pre-0.3.14/src/app/test_context.rs` |
| 8 | `pdfium-render` / `mupdf` / `docx-rs` / EXIF crate 的版本与许可 | `cargo search pdfium-render`、`cargo add --dry-run`（需联网） |
| 9 | syntect vs tree-sitter 高亮质量与语言覆盖 | 用 Qraft 的 20 个代表语言做截图对比 |
| 10 | `TestAppContext` 事件模拟方法清单 | `grep -n "pub fn simulate" .../gpui-pre-0.3.14/src/app/test_context.rs` |
| 11 | `comp:diff` 的 Split/Unified 开关与是否支持行内高亮 | `grep -n "pub fn \|pub struct" .../gpui-component-0.11.0/src/diff/` |
| 12 | `plot`/`chart` 的公开 API | `grep -rn "pub fn \|pub struct" .../gpui-base-0.11.0/src/plot/ .../gpui-component-0.11.0/src/chart/` |
| 13 | 视频抽帧是否必须 ffmpeg（GPUI 无 video 解码） | 确认 `image`/`gif` crate 不提供容器解复用；评估 ffmpeg sidecar 体积 |
| 14 | `build_with_text_system` 的第三个参数真实类型 | 读 `pre:app/test_context.rs:150-175` |
| 15 | `TextSystem::add_fonts` / `PlatformTextSystem::add_fonts` 的完整签名与返回类型 | `grep -n "fn add_fonts" -A4 .../gpui-pre-0.3.14/src/text_system.rs .../gpui-pre-0.3.14/src/platform.rs` |
| 16 | `TreeItem` 的构造方法与字段（图标/禁用/自定义数据） | `sed -n '40,115p' .../gpui-base-0.11.0/src/tree.rs` |
| 17 | `EditorState` 是否支持软换行、EOL(LF/CRLF)、折叠区间 | `grep -n "soft_wrap\|line_wrap\|eol\|fold" .../gpui-component-0.11.0/src/input/*.rs` |
