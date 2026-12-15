# 第三十二轮实施计划（GPUI Kit 1.0 收口、PDF / Office 多文档标签）

> 基线：`main` @ `b4ca00d`（GPUI 623 tests / 46 工具 / parity 16/16 / 台账 664·402·201）· 日期：2026-12-15
> 口径（沿用 `00-master-plan.md`）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus 为唯一基准。
> - **框架版本**：上一提交已将 `gpui-kit` 升级到 `=1.0.0`（官方 `gpui 0.3.0`），本轮不
>   回退 0.12.0，改为把这笔升级收口：补文档/About/parity 契约、修复字号档位失效，
>   并逐项登记上游 1.0 未提供的 Argus 私有补丁（`CAP-UPSTREAM-01`）。
> - 不引入 JS/WebView、PDFium 原生库或新 UI 框架；版本号保持 0.3.8。

## 0. 本轮真实差距

| # | 差距 | Tauri / Argus 基准 | GPUI 现状 |
| - | ---- | ------------------ | --------- |
| G1 | 升级收口 | Argus 的 `hover_fills_in_place`、绘制期 transform、content zoom 使侧栏可原地换底色、页面/浮层可按终态布局做缩放位移、字号档位缩放整窗 | `gpui-kit 1.0` 换官方 gpui 0.3 后这些补丁未带过来：hover 会通知当前 region；浮层仅淡入淡出、页面/卡片用相对定位偏移；`set_rem_size` 被根插件每帧重置为 16，字号档位实际失效；About 仍写「gpui-kit 0.12」，文档与 parity 未更新 |
| G2 | PDF 多文档 | `PdfEditor.tsx` + `pdfDocsStore.ts`：Tab 栏（28px、文件图标、dirty 圆点/关闭、中键关闭）、同路径复用并刷新、关闭激活相邻、关闭前保存/不保存/取消确认、合并全部 Tab 为新文档、提取页为新 Tab | 单文档：`load_path` 直接覆盖当前文档；提取/合并只走「另存为」；无 Tab 栏、无未保存确认、无每文档编辑态 |
| G3 | Office 多文档 | `OfficeEditor.tsx` + `officeDocsStore.ts`：Tab 栏（按 kind 图标、同路径分隔符/大小写不敏感复用并刷新、关闭激活相邻）、每文档独立解析与编辑 | 单文档：`load_path` 直接覆盖；无 Tab 栏、无每文档编辑态 |

## 1. 范围决策

- **P1 升级收口先行**：修复字号档位（根插件 rem 基准随 `font_scale_factor` 变化，不再
  硬编码 16）；About 版本改 `GPUI (gpui-kit 1.0)`；`42-parity-report`、`00`、`04`、
  `PORTABLE-README`、三壳对比刷新口径；parity 新增第 17 项「GPUI Kit 1.0 锁版契约」。
  上游缺失的 Argus 私有补丁不做整包 vendoring，明确登记 `CAP-UPSTREAM-01` 并用性能读数
  验证空闲 CPU / RSS / 首帧不退化。
- **P2 PDF 多文档**：会话内 `Vec<PdfTab>`，每个 Tab 保存 `LoadedPdf`（含原始字节
  `Arc<Vec<u8>>`、路径可空）与独立编辑快照（页码、缩放、标注、表单值、模式）。
  工具栏/标注/表单/预览仍操作当前激活工作区；切换时快照 ↔ 恢复。
  - Tab 栏 28px：`pdf-doc-tabs`、每 Tab `pdf-doc-tab`（`pdf-doc-tab-close`、`pdf-doc-tab-dirty`）、
    右端 `pdf-merge-all` 与 `pdf-open-more`。
  - 同路径（`/` 与 `\` 等价、大小写不敏感）复用并刷新字节；外部打开/拖放/对话框走同一入口。
  - 关闭：干净文档直接关闭；dirty 文档弹出确认条（取消 / 不保存关闭 / 保存并关闭），
    「保存并关闭」成功落盘后才关闭。
  - 合并全部 Tab：按 Tab 顺序合并为无路径新 Tab；提取选中页：生成无路径新 Tab（标题
    `<stem>-<页码>.pdf`）；无路径 Tab 保存时走另存为并回填路径。
  - 保存与表单/标注/页面操作全部读内存字节，不再重复读盘；写回原路径后刷新 Tab 字节与
    解析结果、清 dirty；原文件未改动前磁盘保持不变。
- **P3 Office 多文档**：会话内 `Vec<OfficeTab>`，每 Tab 保存路径/标题/扩展/字节长度、
  解析模型（`OfficeDoc`）与独立编辑快照（工作表索引、幻灯片索引、Word 编辑文本、
  `edit_sheets`、编辑状态）。同路径复用并刷新（重置该 Tab 编辑态）；关闭激活相邻；
  Tab 栏 28px 带 `office-doc-tabs` / `office-doc-tab` / `office-doc-tab-close` / `office-open-more`。
  对齐 Tauri：Office 关闭无 dirty 确认。
- **不做**：Tab 拖拽排序、中键关闭（GPUI 无中键点击事件，后续评估）、PDF 多页虚拟化、
  Office 版式渲染、xlsx 公式计算。
- **不新增依赖**：`lopdf` / `pdf_form` / `pdf_overlay` / `calamine` 均已在依赖中。

## 2. 阶段与节点

### P0 基线（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | GPUI fmt / clippy / test、parity 基线 | 623 passed，退出码 0；parity 16/16 | 命令输出 |
| P0-2 | 本计划落盘 + 账本登记 | 计划可复核 | `git status` |
| P0-3 | 提交 | `docs(gpui): 第三十二轮 GPUI Kit 1.0 收口与多文档计划` | `git log -1` |

### P1 升级收口（T+1.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | 根插件 rem 基准跟随字号档位；About 版本文案；注释清理 | `set_fonts` 后首帧不再被重置为 16；About 显示 gpui-kit 1.0 | 无头用例 + grep |
| P1-2 | `42` / `00` / `04` / `PORTABLE-README` / 三壳对比刷新 1.0 口径；登记 `CAP-UPSTREAM-01` | 不再把 1.0 写成 0.12 或声称私有补丁仍在 | grep + 文档复核 |
| P1-3 | parity 第 17 项「GPUI Kit 1.0 锁版契约」 | Cargo/lock/About/ratex 补丁/文档口径固定 | parity 17/17 |
| P1-4 | 提交 | `docs(gpui): 收口 GPUI Kit 1.0 口径与字号档位` | `git log -1` |

### P2 PDF 多文档（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | `PdfTab` 会话状态：原始字节、同路径复用、激活相邻、每 Tab 快照 | 切 Tab 保留页码/缩放/标注/表单值；同路径不新增 Tab | 逻辑/无头用例 |
| P2-2 | Tab 栏 UI：28px、图标、标题截断、dirty 点/关闭、合并全部、打开；空态 | 与 Tauri 同结构、同 testid、同禁用态 | 无头断言 + 截图 |
| P2-3 | 关闭确认条：取消 / 不保存关闭 / 保存并关闭；保存完成才关闭 | dirty 关闭出现确认；干净直接关；取消保留 Tab | 无头用例 |
| P2-4 | 写路径改内存字节：保存（路径写回/无路径另存为）、提取/合并生成新 Tab、渲染/图片导出读内存 | 合并/提取产物页数与内容正确；原文件不被覆盖 | 逻辑/无头用例 |
| P2-5 | 提交 | `feat(gpui): PDF 多文档标签与每文档编辑态` | `git log -1` |

### P3 Office 多文档（T+2.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | `OfficeTab` 会话状态：同路径复用刷新、激活相邻、每 Tab 编辑快照 | 切 Tab 保留 xlsx 单元格编辑 / Word 编辑文本 / sheet/slide 索引 | 无头用例 |
| P3-2 | Tab 栏 UI：kind 图标、标题截断、关闭、打开；空态 | 与 Tauri 同结构、同 testid | 无头断言 + 截图 |
| P3-3 | 提交 | `feat(gpui): Office 多文档标签与每文档编辑态` | `git log -1` |

### P4 对齐校验与口径（T+1h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | parity 第 18 项「PDF / Office 多文档契约」 | 源码/testid/用例标记固定 | parity 18/18 |
| P4-2 | 台账对应行复核（PDF-002/005/024、Office-002/005 等）；`42`/`00`/`04`/`PORTABLE-README` 同步 | 不再声称「单文档」；台账 strict | ledger strict；grep |
| P4-3 | 提交 | `docs(gpui): 第三十二轮能力口径与 parity 扩项` | `git log -1` |

### P5 全量门禁与发版复验（T+2.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P5-1 | GPUI fmt / clippy / test；根 workspace fmt / clippy / test；Tauri 薄壳 fmt / clippy / check | 全退出码 0 | 命令输出 |
| P5-2 | 前端 prettier / eslint / typecheck / vitest 全量 | 全绿 | 命令输出 |
| P5-3 | release 构建、预算、46 工具冒烟 ×2、性能三轮 | 预算内；`TOTAL 46 FAIL 0` ×2；首帧/RSS/CPU 满足 1.0 迁移后不超预算 | 脚本输出 |
| P5-4 | `61-round32-verification.md` + 账本回填 + 提交 | 文档与实测一致 | `git status` |

## 3. 后续路线（本轮不做，按轮次推进）

| 轮次 | 主题 | 关键缺口 |
| ---- | ---- | -------- |
| 33 | 编辑器 Minimap / 吸顶滚动 | 上游无滚动/绘制钩子，维持 CAP 登记 |
| 34 | Markdown WYSIWYG | CAP-04 用户暂缓项，需单独立项 |
| 35 | 上游补丁等价评估 | 若 Argus 升级 gpui-kit 或官方补齐 visual transform，再同步移除 CAP-UPSTREAM-01 |

## 4. 验收口径

- 升级收口：字号档位切换后窗口 rem 基准保持 `16 × scale`；About/文档/parity 不再残留过时
  版本口径；`CAP-UPSTREAM-01` 明确列出未迁移的 Argus 私有补丁；1.0 下性能仍在预算内。
- PDF：同时打开 ≥2 份文档；同路径重开不重复；Tab 切换保留每文档编辑；关闭脏 Tab 出现
  三按钮确认；保存并关闭成功后才移除；提取与合并产物进入新 Tab 且页内容正确；原文件
  字节不被覆盖性操作改动；缩放与标注在 Tab 切换后仍正确。
- Office：同时打开 ≥2 份不同格式文档；同路径重开不新增并刷新；Tab 切换保留每文档编辑
  （xlsx 单元格编辑、Word 编辑文本）；关闭激活相邻；导出仍不覆盖原文件。
- 质量：GPUI fmt/clippy 0、测试 ≥623 + 新增；根 workspace 458+；Tauri 薄壳三命令 0；
  前端 191 文件 2222+；parity 18/18；台账 strict；codegen `--check` 全一致。
- 发版：exe ≤90MB、便携 zip ≤32MB、安装器 ≤24MB；46 冒烟 FAIL 0 ×2；
  首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1%；校验和正向通过 + 负向退出 1。
