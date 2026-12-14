# 第三十轮实施计划（PDF 编辑闭环：叠加标注、表单填写、页面转图片）

> 基线：`main` @ `e5fb172`（GPUI 596 tests / 46 工具 / parity 14/14 / 台账 647·403·217）· 日期：2026-12-15
> 口径（沿用 `00-master-plan.md`）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus（GPUI Kit 0.12.0）为唯一基准。
> - 不升级 `gpui-kit` 0.12.0；不引入 JS/WebView、PDFium 原生库或新 UI 框架。
> - 数据契约不变；版本号保持 0.3.8。

## 0. 本轮真实差距

| # | 差距 | Tauri 基准 | GPUI 现状 |
| - | ---- | ---------- | --------- |
| G1 | PDF 叠加标注 | `pdfOverlay.ts`：文本/便签/高亮/删除线按归一化坐标写入页内容流，逐项错误不阻断保存，Helvetica 不可编码值跳过并报错 | 无标注模型、无写入路径、无模式与列表 UI；`readonly_title` 明示「不支持表单与标注编辑」 |
| G2 | PDF 表单填写 | `pdfForm.ts`：枚举 AcroForm 文本/复选/单选/下拉/选项列表，读写值；不可编码值置 `NeedAppearances` | 无表单域解析、无面板 |
| G3 | PDF 页面转图片 | `pdfPages.ts::extractPagesAsImages`：按范围逐页渲染 PNG/JPEG，倍率可选 | 仅当前页 320px 预览；无导出 |
| G4 | 能力口径 | 工具说明含表单/标注/图片导出 | About/README/`readonly_title` 仍写「只读，不支持表单与标注」 |

## 1. 范围决策

- **P1/P2 标注先行**：纯 Rust `lopdf` 追加页内容流，保留原内容流（增量语义）；坐标沿用 Tauri 的页内归一化比例（x/width/字号相对页宽，y/height 相对页高）；高亮/删除线用 ExtGState 透明度；文本用 Helvetica + WinAnsi，不可编码字符（>U+00FF）逐项跳过并计入 errors，与 Tauri 一致。
- **P3/P4 表单随后**：`lopdf` 递归遍历 AcroForm 域（含 Kids 与继承 /FT、/T），支持 text/checkbox/radio/dropdown/optionlist；写回 /V 并置 `NeedAppearances`（不自建外观流，交由阅读器排版；与 Tauri 的不可编码分支同口径）。只读域禁用输入。
- **P5 页面转图片**：复用 `hayro` 栅格化；支持 PNG/JPEG 与 1×/2× 倍率，范围解析复用 `pdf_edit::parse_page_range`，逐页写 `<stem>-pN.<ext>`。
- **保存模型**：标注与表单按 Tauri `performSave` 顺序（表单 → 标注）叠加到磁盘最新字节，写回原路径；另存为写新路径。保存成功后清空标注、重新读取表单初始值，避免重复叠加。
- **不新增依赖**：`lopdf` / `hayro` / `image` 均已在依赖中。
- **不做**：PDF 版式渲染器、签名域、批注外观流重建、多文档标签页（沿用 CAP-02 边界）。

## 2. 阶段与节点

### P0 基线（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | GPUI fmt / clippy / test 基线 | 596 passed，退出码 0 | 命令输出 |
| P0-2 | 本计划落盘 + 账本登记 | 计划可复核 | `git status` |
| P0-3 | 提交 | `docs(gpui): 第三十轮 PDF 编辑闭环计划` | `git log -1` |

### P1 标注写入逻辑（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `logic/pdf_overlay.rs`：`OverlayKind` / `OverlayItem` / 默认色 / hex 解析 / 归一化钳制 | 纯函数；非法值回退黑/默认尺寸 | 单测 |
| P1-2 | `apply_overlays(bytes, items)`：追加内容流、字体/ExtGState 资源、文本转义、逐项错误 | 原文可再解析、页数不变、可提取新增文本 | 单测：四类标注 + CJK 跳过 + 越界页 + 颜色 |
| P1-3 | 提交 | `feat(gpui): PDF 叠加标注写路径` | `git log -1` |

### P2 标注交互（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | 工具栏模式分段（选择/文本/便签/高亮/删除线）+ 文本输入 | 模式与 Tauri 同序；文本为空时点击提示 | 无头测试 |
| P2-2 | 预览区点击放置：归一化坐标、PreviewBounds 捕获、越界钳制；chip 覆盖层与列表（选中/编辑/删除） | 点击处生成标注；切页保留页号；删除同步 | 无头测试 + 坐标纯函数单测 |
| P2-3 | 保存：表单 → 标注叠加，写回原路径/另存为；部分失败状态条 | 保存后重载、标注清空；失败项计数可见 | 无头测试 + 逻辑往返 |
| P2-4 | 提交 | `feat(gpui): PDF 标注放置与保存交互` | `git log -1` |

### P3 表单域读写逻辑（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | `logic/pdf_form.rs`：递归枚举域（fully-qualified name、继承 /FT /Ff /V /Opt、radio Kids 导出值、只读位） | 六类字段描述稳定；label 去前缀并消歧 | 单测 |
| P3-2 | `apply_form_values(bytes, values)`：写 /V（UTF-16BE 文本）、复选 on/off、单选/下拉选项校验、NeedAppearances | 回读值一致；未知域忽略；逐域错误 | 单测 |
| P3-3 | 提交 | `feat(gpui): PDF 表单域读写路径` | `git log -1` |

### P4 表单交互（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | 表单面板：文本 Input、复选 Checkbox、单选/下拉/选项列表 Select；只读禁用；dirty 判定 | 字段顺序与文档一致；操作即时反映 | 无头测试 |
| P4-2 | 合并保存：表单 + 标注；保存后重载并重置初始值 | 单次保存不重复叠加 | 无头测试 |
| P4-3 | 提交 | `feat(gpui): PDF 表单面板与合并保存` | `git log -1` |

### P5 页面转图片（T+1.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P5-1 | 逻辑：范围 → 逐页渲染 PNG/JPEG、倍率与文件名 | 页数/尺寸/格式正确；越界跳过 | 单测（1× PNG、1× JPEG、范围） |
| P5-2 | UI：格式/倍率 Select、选择目录、导出进度与完成/错误状态 | 目录内文件数与命名正确 | 无头测试 + 手工脚本 |
| P5-3 | 提交 | `feat(gpui): PDF 页面转图片导出` | `git log -1` |

### P6 对齐校验与口径（T+1.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P6-1 | `check-gpui-parity.mjs` 第 15 项「PDF 编辑契约」：标注/表单/图片导出的源码与测试标记 | parity 15/15 | `--release` |
| P6-2 | 台账 TOOL-PDF 行按实际能力改「已实现」；About 能力边界、README、PORTABLE-README、`readonly_title` 同步 | 无「不支持表单与标注」残留 | grep + 生成物 check |
| P6-3 | 提交 | `docs(gpui): PDF 编辑能力口径与 parity 扩项` | `git log -1` |

### P7 门禁与验收（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P7-1 | GPUI fmt/clippy/test；根 fmt/clippy/test；src-tauri fmt/clippy/check | 全部退出码 0，测试数 ≥600 | 命令输出 |
| P7-2 | 前端 prettier/lint/typecheck/test 全量 | 全部退出码 0 | 命令输出 |
| P7-3 | parity / 46 工具 / 台账 strict / 生成物 check / 发布资产与标签 | 全部通过 | 脚本输出 |
| P7-4 | release 构建、46 工具冒烟 ×2、性能三轮、预算门禁 | exe/zip/installer 预算内；FAIL 0 ×2；首帧 ≤550ms、RSS ≤100MB、空闲 ≤1% | 脚本输出 |
| P7-5 | `57-round30-verification.md` + 账本回填 + 提交 | 文档与实测一致，工作树干净 | `git status` |

## 3. 验收（Oracle）

1. `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --locked`（`apps/desktop-gpui`）全绿，测试数 ≥600。
2. 标注写入有可复现单测：四类标注、CJK 跳过、越界页、保存后文本/内容流可回读。
3. 表单读写有可复现单测：文本/复选/单选/下拉枚举与回读一致。
4. 页面转图片单测覆盖 PNG/JPEG、范围与文件名；UI 有无头断言。
5. `check-gpui-parity.mjs --release` **15/15**；46/46、台账 strict、生成物 check 全部通过。
6. release 预算、46 工具冒烟 ×2、性能读数回填第三十轮验收文档。
7. 工作树干净，全部改动按阶段提交进 `main`。
