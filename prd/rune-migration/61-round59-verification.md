# Rune 第 59 轮冲满分验收记录（2026-12-22）

> 依据计划：`prd/rune-migration/59-round59-fullscore-plan.md`。本轮以「UI 表现力 / 功能覆盖 / 运行时性能」三核心维度为目标，按 N0–N6 节点落地；所有「已实现 / 降级 / 外部 BLOCKED」均以本机实际执行证据或明确外部 gate 为准，不伪造通过。

## 1. 节点交付摘要

| 节点 | 结果 | 主要产物 |
| --- | --- | --- |
| N0 | 通过 | hover 符号卡片 + 粘性作用域（`tools/editor.rs`、`ui/tool_panel.rs`）；GPUI 只读导入 Rune 偏好（`state/prefs.rs`、`ui/settings.rs`、`ui/shell.rs`）+ 测试隔离；`scripts/check-rune-i18n.mjs`；提交 `3862869` / `119ff34` |
| N1 | 通过 | `cargo bench -p qraft-core --bench tool_execute -- --quick` 独立基准回填 `docs/performance-baseline.md`：small 25.2μs、1MB 38.5ms、10MB 387.3ms（见 §4） |
| N2 | 通过 | `logic/lang_service.rs`（文档符号 / `F12` 转到定义 / 符号→关键字→内建语义补全 / JSON+括号+围栏诊断）+ 状态栏诊断徽标 + `editor-language` 场景（`app.rs`、`ui/tool_panel.rs`、`tools/editor.rs`、`app_tests.rs`） |
| N3 | 通过 | `logic/markdown_rich.rs`：任务（可切换）/图片 pill/行内与行间公式 pill/GFM 表格 `▦/▥` 行编码，仅 HTML 块回退；预览查找高亮（当前命中区分、`Ctrl+F` 保留预览）；`logic/office_layout.rs` Word 版式与 xlsx 列宽/合并单元格；`ui/documents.rs` 版式渲染 + `office-word` 场景 |
| N4 | 通过（自动断言） | 焦点环 90% 主题色 + 低对比自定义色自动混亮；主按钮前景按对比度选择；`all_palettes_meet_wcag_contrast_and_focus_ring_thresholds`；Word 版式 `role=document`、标题 `role=heading` UIA 断言；NVDA/IME 真机清单见 §5（外部 BLOCKED） |
| N5 | 通过（外部 gate 如实登记） | `prd/rune-migration/60-rune-capability-ledger.md` + `scripts/check-rune-ledger.mjs`（46/46 工具、101 行、降级 9=8.9% ≤30%）；`ci.yml`/`release.yml`/`release.mjs --check` 接入 i18n+台账；`rune-hosted-compile.yml` 三平台含 release 编译；`scripts/check-rune-release-assets.mjs` |
| N6 | 通过 | `[profile.release] opt-level = "s"` + fat LTO 重建 release（33m40s）：exe 64,216,576 B（61.24MiB）、便携 zip 25,732,248 B（24.54MiB）、Setup 19,496,863 B（18.59MiB）；`verify-portable` 5/5、`check-rune-release-assets` 通过；`export_json_roundtrips_gpui_rune_backup_schema`；四壳评分脚本/报告刷新至 Rune 93.50 |

## 2. 功能与 UI 细节

### 2.1 Markdown 富文本与预览查找

- 富文本（`rune-edit`）新增可无损往返的表示：
  - 任务列表：列表项首部 `☑`/`☐` 字形，工具栏「任务清单」（`md-rich-task`）一键切换；
  - 图片：`from_html_with` 导入为 `Mark::Pill("img:<src>")`，序列化还原 `![alt](src)`；
  - 行内 / 行间公式：`math:<latex>` / `dmath:<latex>` pill，序列化还原 `$…$` / `$$\n…\n$$`；
  - GFM 表格：表头 `▦ ` + 数据行 `▥ `，单元格以 ` │ ` 分隔，序列化还原 GFM 表格（表头分隔行自动生成）；
  - HTML 块仍返回 `RichUnsupported::Html` 并切回分屏 + 提示，不做有损转换。
- 预览查找：`markdown_preview_find_highlights` 按预览源码计算命中（普通/大小写走 `rune-kit` 渲染文本查找，整词/正则走源码正则 + `Markdown::highlights` SpanMap），普通命中与当前命中分别着色；`open_markdown_find` 仅在富文本模式切分屏，预览模式保留预览并直接高亮；替换全部仍走源码记录撤销。
- 回归：`rich_supports_tasks_images_math_and_tables`、`rich_rejects_html_blocks_only`、`markdown_preview_find_highlights_render_matches_and_current`、`markdown_open_find_keeps_preview_and_switches_rich_to_split`、`markdown_rich_mode_supports_tables_and_falls_back_on_html`（均由 `cargo test` 全量覆盖）。

### 2.2 Office Word 版式与工作表版式

- `logic/office_layout.rs`（纯逻辑，不依赖 Rune UI）：
  - Word：解析 `word/styles.xml`（`docDefaults`、段落样式继承链、`Heading1/Title` 标题级别、粗/斜/下划线/删除线/字号/颜色/对齐/缩进/段前段后）、`word/document.xml`（`pPr`、`rPr`、`w:br`/`w:tab`、`a:blip` 与 VML `v:imagedata` 图片 + `docPr` alt + `wp:extent` 尺寸、表格 `w:tr/w:tc/gridSpan/shd`、`numPr` 列表）；上限 5000 块 / 64 图 / 单图 16MB，超限标记 `truncated`。
  - 工作表：解析 workbook→rels→worksheet XML 的 `cols` 列宽（1–80 字符）与 `mergeCells`（≤2000）。
- UI：`word_layout_body` 按页面卡片渲染标题/对齐/缩进/段间距/字符样式（`Span` weight/italic/size/color/bg/underline + `strikes`）、表格（`grow(span)` 跨列 + 底纹）与嵌入图片（`image_cache.load` + `pixels_fit`）；大纲点击滚动到 `office-word-block-{n}`；无版式数据或解析失败回退原只读文本视图。工作表使用真实列宽（否则内容估算），同行跨列合并按跨列宽渲染并跳过覆盖格，行跨合并以同宽占位保持列对齐，数字单元格右对齐，首行加粗底纹。保存 DOCX/XLSX 后重新解析版式，清空/切换标签同步 `ToolState.office_layout` / `OfficeTab.layout`。
- 回归：`office_layout.rs` 3 条单测（docx 样式/对齐/表格/图片；xlsx 列宽/合并；非法输入回退）+ `office_word_layout_and_sheet_merge_render`（含 UIA `role=document/heading` 断言）。

### 2.3 可访问性与高对比

- 焦点环：`cx.focus_ring(2.0, 3.0, ring.alpha(0.9))`；`accessible_focus_ring` 对自定义强调色逐级混入亮色，保证 90% 叠加后相对底色对比 ≥3:1。
- 高对比：`primary_foreground` 在深/浅墨色中按对比度自动选择（如 `#10b981` 选深色 `#0E0E10`），Obsidian 主按钮前景改为 `#FAFAFB`。
- 自动断言（`theme.rs`）：正文/背景 ≥7:1、次文本 ≥4.5:1、主按钮文字 ≥4.5:1、状态色（destructive/success/warning）≥3:1、焦点环叠加 ≥3:1，覆盖 7 档主题 + 4 组自定义强调色。
- UIA/键盘：Word 文档页 `role=document` + 标题 `role=heading`（`accessibility_json` 断言）；既有模态焦点陷阱、Enter/Space/Esc 激活、标签切换、焦点归还等回归继续通过。

## 3. 质量门禁证据

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| Rune fmt | `cargo fmt --check`（`apps/desktop-rune`） | 通过 |
| Rune clippy | `cargo clippy --all-targets -- -D warnings` | 通过（0 错误） |
| Rune 测试 | `cargo test` | **632 passed / 0 failed / 2 ignored ×2**（13.57s / 14.78s；ignored 为联网更新检查） |
| 静态对齐 | `node scripts/check-rune-parity.mjs --release` | tools 46/46 · versions 0.3.8 · shortcuts 46/46 · todo 0 · release 24/24 — 通过 |
| 双语扫描 | `node scripts/check-rune-i18n.mjs` | bi 1278 对 + 动态转发 21 处 · shortcuts 27 · regex 25 · templates 2 · generated 2342 键 — 通过 |
| 能力台账 | `node scripts/check-rune-ledger.mjs` | tools 46/46 · rows 101（已实现 92 / 降级 9 / 砍掉 0）· 降级+砍掉 8.9% ≤30% — 通过 |
| 发版资产 | `node scripts/check-rune-release-assets.mjs` | 便携 zip 30.28MiB ≤31MiB、Setup 22.62MiB ≤24MB、SHA-256 一致、SBOM 526 组件 — 通过 |
| 发布静态接线 | `node apps/desktop-rune/scripts/release.mjs --check` | parity + i18n + 台账通过 |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 声明一致（PASS 0 / BLOCKED 13，见 §5） |
| 场景矩阵 | 71 场景 × 1200×800 + 71 × 800×600（隔离 `QRAFT_RUNE_DATA_DIR`） | **142/142 非空**（61,578–593,776 B）；`office-word`/`office-sheet`/`markdown-rich`/`markdown-find`/`editor-language` 截图目检通过 |

## 4. 性能与包体

- N1 P5 基准（`docs/performance-baseline.md`）：`gpui_execute_small` **25.2μs**（25.142–25.604μs，≤0.2ms 且无 IPC）；`gpui_execute_1mb` 38.5ms；`gpui_execute_10mb` 387.3ms（预算 500ms 内）。
- N6 包体（`opt-level = "s"` + fat LTO，release 构建 33m40s）：
  - exe **64,216,576 B（61.24MiB）**（第 58 轮 78,819,840 B，−14,603,264 B）；
  - 便携 zip **25,732,248 B（24.54MiB）**，sha256 `695c959afde56cdfa3a7e198b20533814856cb23ebc796fd246cd622138413cd`（第 58 轮 31,754,380 B / 30.28MiB，−5.74MiB）；`verify-portable` 5/5（条目 4/4 无目录壳、SBOM 526 组件）；
  - Setup **19,496,863 B（18.59MiB）**，sha256 `eb6596e93380dd46b2255942c9844c4d802e4ce540253a616cb463c9778af00e`（第 58 轮 23,718,428 B，−4.03MiB，≤24MB 预算）；`check-rune-installer.mjs` OK（40 扩展名，ProgID Qraft.Rune）。
- N6 真窗性能（`three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`，隔离数据目录）：
  - `dist/rune-r59/rune-perf-r59.json`（负载 25%→74%）：external 3051/149/192ms（中位 192ms），firstFrame 114.2/103.8/113.5ms（中位 **113.5ms**），RSS 中位 **69.54MB**，idle CPU 0%；
  - `dist/rune-r59/rune-perf-r59-retry.json`（负载 31%→13%）：external 499/147/272ms（中位 272ms，首轮冷扫），firstFrame 110.3/104.3/125.2ms（中位 **110.3ms**），RSS 中位 **68.42MB**，idle CPU 0%；
  - 预算 ≤550ms / ≤100MB / ≤1% 全过；如实登记：`opt-level = "s"` 使 firstFrame 由第 58 轮 30.6ms 升至约 110ms（仍 ≤180ms），external 受系统负载/冷扫高于 180ms，scorecard P1 9.5、P4 4.5→7.0。

## 5. NVDA / IME 真机清单（外部依赖，当前 BLOCKED）

| 检查项 | 操作步骤 | 预期 | 当前状态 |
| --- | --- | --- | --- |
| NVDA 导航（Rune） | 启动 NVDA（2025.x）→ 启动 `qraft-rune`（隔离数据目录）→ NVDA+Space 进入焦点模式 → 用 Tab/方向键遍历侧栏、工具条、配置区、输出区、浮层 | 读出 navigation/tab/tablist/button/alert/heading/document 角色与名称；焦点环清晰可见 | BLOCKED（本机无 NVDA 运行环境，`check-three-shell-external.mjs` 登记 `nvda-rune`） |
| 中文 IME（Rune） | 切换微软拼音/搜狗输入法 → 在文本编辑器 / Markdown / 查找框 / 设置搜索框输入并候选选择 → 含组合取消与长句 | 组合文本正确上屏、不丢字/不重复、光标与撤销正常 | BLOCKED（本机无外部验证通道，登记 `ime-rune`） |
| 高对比与焦点环 | 切换 7 档主题与自定义强调色 → 键盘 Tab 遍历 | 正文/次文本/主按钮/状态色/焦点环达 §2.3 阈值（已由单测自动断言） | 自动断言通过；真机视觉走查待人工确认 |

## 6. 评分与外部 gate

- 计划目标 19 项全 10 需同时满足外部 gate（Windows Authenticode、macOS 公证、≥5 平台发布资产、NVDA/IME 真机）；这些不属于本机可完成范围，按 `check-three-shell-external.mjs` 如实登记为 BLOCKED，不写成已交付。
- 评分脚本 `scripts/four-shell-scorecard.mjs` 与 `docs/four-shell-comparison-2026-12-22.md` 已按 N1–N6 证据刷新：**Rune 93.50**（UI 28.05 / 功能 37.30 / 性能 28.15；Tauri 89.00 / GPUI 83.40 / NSH 78.60），`validate()` 通过；分项提升 U3 8→9、U4 7.5→9.5、U5 4.5→7、F2 8.5→9.5、F3 8.5→9.5、F5 8.5→9、F6 8.5→9.5、F7 8.5→9、P4 4.5→7、P5 9→10；P1 10→9.5（opt-level="s" 首帧回退与负载 external 留余量）。

## 7. 已知边界（本轮登记）

- 富文本：HTML 块回退分屏；表格为行编码结构化编辑而非网格渲染；公式/图片为原子 pill（不可在 pill 内逐字编辑）。
- 编辑器：内建语言服务（符号/补全/F12/诊断）不等于完整 LSP 协议（无外部语言服务器/跨文件索引）。
- Office：幻灯片仍为标题/文本画布（不解析图片与动画）；Word 版式不解析主题色表/页眉页脚/文本框；工作表行跨合并以占位保持对齐而非整块绘制；XLSB/ODS 不解析版式。
- 发行：仅 Windows x64 打包；托管三平台编译矩阵为诊断（continue-on-error），未在本轮外部 runner 实跑；Authenticode/公证/多平台发布资产仍为外部 gate。
- 数据迁移：Tauri 参考壳冻结不新增 Rune 导入；跨壳闭环为 Rune↔GPUI 双向测试 + Tauri/GPUI→Rune 导入。
