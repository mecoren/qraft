# 第 77 轮验收：desktop-rune 端到端全流程交付（2026-12-28）

> 计划：`prd/rune-migration/65-round77-full-pipeline-plan.md`
> 基线：`main` @ `5580152f`（已同步 `origin/main`，远端仅 `main`）
> 技术栈：Rune / Rune Kit 上游 `dev` 最新快照 `5cd6a1aea5cf4aabc5ffedd46853a6fdda01ea62`（2026-12-28 16:58 +1100，lock sha256 `7ddab8f4ca3232a1dd4707eed1a7f1c73346f1ef8309dd818d8c478801dca119`）
> 范围：仅 `apps/desktop-rune` 与 `prd/rune-migration` / 账本；不改 `toolId` / 已发布数据契约，不新增网络访问。

## 1. 提交与合并

| 阶段 | 提交 | 合并到 `main` | 验证 |
| --- | --- | --- | --- |
| Phase 0 基线 / 快照升级 / 计划 | `b0784f29 chore(rune): 升级 rune 快照至最新 dev 并落盘第77轮计划` | `c52f5f4e merge(rune): 合并第77轮快照升级与计划` | `cargo check --offline` 通过；`fetch-rune-snapshot.sh --check` 对应 commit/lock |
| Phase 1 功能对齐 | `6d610f4c feat(rune): 对齐 GPUI 功能模块与交互能力` | `f56555f7 merge(rune): 合并第77轮功能对齐` | `cargo fmt --check` / `clippy -D warnings` / `cargo test --locked` 649 passed；parity 24/24、i18n 1295 对、ledger 通过 |
| Phase 2 UI 优化 | `029f91a0 style(rune): 打磨搜索浮层、编辑器状态栏与预览控件表现力` | `e7b502b9 merge(rune): 合并第77轮UI优化` | 同上 649 passed |
| Phase 3 性能优化 | `a2dc5e9c perf(rune): 缓存编辑器派生计算并预计算粘性作用域` | `8eac6a8c merge(rune): 合并第77轮性能优化` | 651 passed / 0 failed / 4 ignored |
| 最终收口 | 本验收文档与账本 | 随后合并 `main` 并推送 | `check.sh` ×2 全绿；静态门禁全绿；debug 构建与无头冒烟通过 |

## 2. Phase 0：技术栈与基线

- 拉取 `main`（`git pull --ff-only` 已是最新），远端分支仅 `main`，无待合并分支。
- `.refs/rune` 从 `9c801146bf` 切换到上游 `dev` 最新 `5cd6a1aea5cf`；`apps/desktop-rune/Cargo.lock` 更新为 5237 行（快照 lock sha `7ddab8f4…`）；同步 `Cargo.toml` 注释、`scripts/fetch-rune-snapshot.sh` pin 与 README 构建说明。
- 该快照带来 Linux fontconfig 逐字符回退缓存、headless runtime 预算修复、macOS `work_interval`、rune-dbus 并发唤醒修复，以及新版 CodeEditor `GutterMarker` / `LineFill` / `field_menu` / `LineRoom` 等能力，Phase 1/3 直接复用。

## 3. Phase 1：功能对齐（以 GPUI 为功能基准）

| 节点 | 交付 | 验证 |
| --- | --- | --- |
| Office 版式数据 | 同步 GPUI `office_layout.rs`：Word `VMerge` / 表格 `col_widths`、工作表 `formatted_cells`（`numFmt` 数字/日期/百分比/千分位）、`MAX_SHEET_ROWS`；Rune 工作表无本地编辑时展示格式化值；Word 表格按列宽权重布局并隐藏 `vMerge=continue` 续接文本 | 新增 `office_layout` 单元测试（vMerge、列宽、数字/日期格式）；既有 Office 渲染用例全绿 |
| Markdown 编码保真 | `MarkdownTab` 记录 `encoding`，打开用 `detect_encoding` + `decode_text`（UTF-16 BOM 不误判二进制，非 UTF-16 含 NUL 拒绝），保存用 `encode_text` 按原编码写回；外部修改轮询/重新载入/冲突比较均按解码文本；状态栏显示真实编码；`prefs.json#markdownWorkspace` 兼容持久化 `encoding`（serde default） | 新测试 `markdown_preserves_legacy_encodings_and_handles_utf16_bom`（GB18030 读取→保存仍 GB18030、UTF-16LE、二进制拒绝） |
| Markdown 预览增强 | 复用共享 `logic::markdown::parse_markdown` 收集 `=WxH` 尺寸映射并在 rune-kit `image_frame` 应用（受 640×360 约束）；代码块 `code_frame` 增加语言行与复制按钮（`md-code-copy-{index}`）；`mailto:` 外链沿用 `tx.open_url` 白名单 | 新单测 `image_sizes_reads_typora_size_from_nested_blocks`；既有 Markdown 场景渲染通过 |
| Markdown 图片资产 | 剪贴板粘贴（CodeEditor `on_input_paste`）与拖入图片写入数据目录 `markdown-assets/` 并插入 `![image](mdasset:...)`；`markdown_image_path` 解析 `mdasset:` 且拒绝路径穿越/隐藏文件；拖入全部为图片时插入当前 Markdown 文档而非切换工具 | 新用例覆盖 `mdasset:` 合法/非法路径；拖入/粘贴路径均留在本地，不联网 |
| 文本编辑器 Markdown 视图 | `EditorTab.markdown_view`（`Edit`/`Split`/`Preview`）按标签记忆；`.md`/`.markdown`/`.mdx` 标签在面包屑行显示三态控件（`editor-md-mode-*`）；分屏使用 `SplitPane`（0.5 可拖拽），预览复用 rune-kit `Markdown` | 新测试 `text_editor_markdown_view_modes_switch_and_remember_per_tab`（三态切换、预览隐藏编辑器、双 Tab 互不串、切回编辑） |
| 编辑器诊断可视化 | 诊断快照投影为错误/警告行弱底色（`LineFill`）+ 行号槽 `GutterMarker`（Danger/Warning，含 label/help）；状态栏诊断徽标可聚焦/Enter 触发并跳转首条诊断行 | 新测试 `editor_diagnostics_badge_jumps_to_first_diagnostic_line`；`cargo clippy` 通过 |
| 编辑器右键与每标签换行 | CodeEditor `field_menu` 追加「切换字符命名风格 / 切换大小写」（对选区或光标词应用既有 `cycle_naming_case` / `toggle_case`）；标题栏「视图」菜单新增「自动换行」并按标签覆盖 `word_wrap: Option<bool>` | 新测试 `editor_word_wrap_toggle_is_per_tab`（覆盖/新建标签/切回）；`editor_link_detection_handles_urls_emails_and_plain_words` 覆盖 `link_at`；`Ctrl+点击` 打开 URL/mailto |
| Text compare 行内折叠 | `compare_inline_fold` 开关：长 Equal 段保留上下文 2 行 + 「⋯ N 行未变更」占位行（`compare-inline-fold`），切换视图重建 | 新测试 `fold_inline_rows_collapses_long_equal_runs_and_keeps_context`；既有 compare 测试全绿 |
| Shell 对齐 | `ToastKind::Warning` + `notify_warning`；搜索替换无匹配提示改用 Warning；搜索查询 trim（既有）与开关 `checked`/tooltip/非法正则危险描边 + 输入 `.invalid`；命令面板匹配高亮（`match_ranges`）与选中行左侧主色指示条 + 空态图标底；历史行 64px 展示输出摘要/耗时，右键菜单（复制输入/输出、打开工具），空态补命令面板动作；根上下文 `Ctrl+F` 打开全局搜索（编辑器/Markdown 保持查找）；`.mdx` 归入 Markdown 编辑器 | 新测试：`root_ctrl_f_opens_global_search_while_editor_keeps_find`、`history_page_shows_metadata_menu_and_empty_palette_action`、`palette_match_ranges_and_warning_toast`；`check-rune-parity` 快捷键 46/46 |
| Base64 PDF 预览 | `Preview::File` 名称为 `.pdf` 时执行 `render_pdf_preview`（hayro 首页 PNG）并缓存到 `ToolState.preview_pdf_png`；输出卡片显示预览（`base64-pdf-preview`）并可继续保存 PDF | 新测试 `base64_pdf_decode_exposes_preview`（真实 fixture PDF 解码预览非空、非法字节返回 None） |

## 4. Phase 2：UI 优化（沿用既有 Linear 设计语言）

- 搜索浮层开关：选中态主色填充 + 主色描边，非法正则 destructive 填充/描边/图标；搜索输入框 `.invalid(regex_invalid)` 提示。
- 编辑器 chrome：状态栏编码/EOL/缩进/语言徽标与诊断徽标补齐 `hover_motion` 动效与按压反馈；Markdown 三态控件紧凑分段样式；minimap 使用缓存桶渲染。
- Markdown 预览：代码块标题行 + pill 式复制按钮（悬停/按压/动效），图片尺寸受视图框约束。
- 历史页：64px 双行元数据、选中行动效、右键菜单与空态双动作；全部颜色走 `Theme` token，无新增硬编码色。

## 5. Phase 3：性能优化（实测）

### 5.1 实现

- 新增 `EditorDerivedCache`（`tools/editor.rs`），以 `tab_id + edit.content_revision() + text.len() + language + 首尾中段采样指纹` 失效，一次 `sync` 计算：
  - 语言快照（符号/诊断）、全文 `char_count`/`line_count`/`crlf`、行首字节索引 `line_starts`；
  - `fold_ranges`（保留既有行数/字节阈值）、96 桶 `minimap_buckets`；
  - 预计算行作用域表 `build_scope_table`（Rust/JS/CSS 花括号、Python 缩进、Markdown 标题，单趟建表；与旧 `enclosing_scope` 语义逐行等价）。
- 渲染期：
  - `editor_card` 只做 O(1)/O(log n) 缓存读取；诊断 `LineFill`/`GutterMarker` 通过 `line_starts` 直接定位，不再全文 `split_inclusive`；粘性条 `derived.sticky(top_line)` O(1)；`top_line` 无布局锚点时由 `line_starts` 二分。
  - 文本编辑器语法高亮改由 `CodeEditor` 内置 `.language_opt()` + `.syntax_theme()` 走 rune-kit 增量 `SyntaxSession` 缓存（65 快照自带，按 `content_revision` 复用已结算 spans），宿主仅传入查找高亮额外 spans。
  - 查找匹配每帧只计算一次并复用于查找条与高亮 spans；状态栏统计由缓存的行首索引 O(log n) 求行列。
  - 编辑器区域仍保留既有大文本降级策略（>20k 行隐藏行号/缩略图、>1.5MB 关闭高亮等）。

### 5.2 实测（`editor_derived_probe`，`cargo test --locked editor_derived_probe -- --ignored --nocapture`，test profile opt-level=2）

```text
editor_derived_probe: lines=60002 legacy=25.931ms/frame cached=0.124us/frame ratio=208899.1x sync=17.51ms scroll_sticky=0.030us/frame sink=6786315240
```

- 口径：60,002 行 Rust 文档（20,000 个函数）模拟每帧旧路径（`stats` + `language_snapshot` + `fold_ranges` + `minimap_buckets` + `sticky_scope`，`#[inline(never)]` + `black_box` 输入）vs 缓存路径（`editor_stats` + 缓存字段读取 + `sticky`）。
- 多轮读数区间：legacy **14.9–25.9 ms/帧** → cached **0.12–0.13 µs/帧**（仅宿主派生计算子路径，不含 rune 布局/绘制/CodeEditor 内部渲染）；作用域查询随滚动变化 top_line 仍为 **0.03 µs/帧**（旧实现每次滚动帧需重扫至 top_line）。
- 文本变化（含每次按键）仍同步重建派生缓存：60k 行一次 `sync` 约 **17.5–25 ms**（test profile，含语言快照/折叠/缩略图/作用域表）；本轮未做后台去抖与增量重建，如实登记为边界。
- 正确性：`derived_cache_tracks_edits_stats_and_language`（编辑后统计/行号更新）、`scope_table_matches_legacy_for_rust_python_and_markdown`（5 组 fixture 逐行与旧 `sticky_scope` 等价）。

## 6. 最终门禁（main 树）

- `cd apps/desktop-rune && bash scripts/check.sh` ×2：均退出 0；`cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --locked` 全部通过；**651 passed / 0 failed / 4 ignored**。
- `node scripts/check-rune-parity.mjs --release`：tools 46/46 · versions 0.3.8 · shortcuts 46/46 · todo 0 · release **24/24**。
- `node scripts/check-rune-i18n.mjs`：bi **1295 对** + 动态转发 22 处 · shortcuts 27 · regex 25 · templates 2 · generated 2362 键，通过。
- `node scripts/check-rune-ledger.mjs`：tools 46/46 · rows 101 · 已实现 95 / 降级 6 / 砍掉 0 = 5.9%，通过。
- `node scripts/check-rune-release-assets.mjs`：版本 0.3.8 Windows x64 资产闭环通过（沿用已发布 release 资产，本轮未重建）。
- `cargo build --locked`（debug）通过；隔离数据目录 `QRAFT_RUNE_DATA_DIR` 下 `--snap` 无头冒烟：`welcome` 423,872 B / `editor` 160,607 B / `markdown` 269,804 B 非空（截图仅本地临时目录，不入库）。

## 7. 未纳入 / 边界（如实登记）

- 本轮未重建 release 包 / NSIS 安装器、未重新签名与公证；`check.sh` 与 debug 构建/无头冒烟在源码树完成；release 资产沿用第 59 轮已验证产物并通过资产校验。
- 60k 行级大文档每次文本变化仍同步重建派生缓存（约 17–25 ms/test profile），未实现后台去抖/增量分析；滚动、鼠标移动、悬停、标签切换等不变更文本的帧已消除重复全文扫描。
- Office `VMerge`/`col_widths` 达到数据与布局权重对齐；Word 纵向合并的真实跨行单元格高度仍按行内容渲染（GPUI 当前同样仅解析 `vMerge`、未做跨行高度合并），不宣称版式重排级一致。
- 架构边界沿用既有能力台账：外部 LSP 协议、加密 PDF 读取、Base64 音视频内嵌播放、非 Windows 视频转 GIF、编辑器吸顶/参考线由 rune-kit 绘制钩子边界决定；本轮未扩张。GPUI 专有部分（如完整富装饰模型、字形 minimap 预烘焙字体、文件操作级统一撤销栈）不属 rune-kit CodeEditor 现有能力范围，未在本轮伪造覆盖。
- 编辑器右键菜单「字符命名/大小写」通过 rune-kit `field_menu` 接入并由既有纯函数覆盖，未新增 GUI 指针级自动化用例；`link_at` 解析由纯函数用例覆盖。
