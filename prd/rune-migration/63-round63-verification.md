# Rune 第 63 轮：富文本 HTML 块编辑与 Office 版式补齐验收（2026-12-23）

> 基线：第 62 轮 Rune **95.55**（Tauri 89.00 / GPUI 95.40 / NSH 94.05）。
> 范围：`apps/desktop-rune`（`logic/markdown_rich.rs`、`ui/documents.rs`、`tools/documents.rs`、`app_tests.rs`）、能力台账与评分/文档。
> 外部 gate（NVDA/IME 真机、Windows Authenticode、macOS 公证、macOS/Linux 发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 HTML 块富文本编辑 | `markdown_rich.rs` 新增 `HTML_BLOCK_LANG = "qraft-html"`：`markdown_to_rich` 把顶层 HTML 块编码为可编辑代码块（与普通代码块之间插入空段落避免合并），`rich_to_markdown` 遇到该语言标记时还原原始 HTML 块、不写围栏；移除 `RichUnsupported` 回退与调用方错误分支（`markdown_to_rich` 直接返回 `RichDoc`） | `apps/desktop-rune/src/logic/markdown_rich.rs`（`rich_edits_html_blocks_and_roundtrips`）；`apps/desktop-rune/src/tools/documents.rs`；UI 回归 `markdown_rich_mode_supports_tables_and_html_blocks` |
| N2 幻灯片图片 | `slides_body` 遍历 `Slide.images`，经 `app.image_cache` 解码渲染 240×135 contain 图片（`role=image` / `label=alt`；缺缓存时显示 alt 占位）；空页判断计入图片 | `apps/desktop-rune/src/ui/documents.rs`（`slides_body`）；`pdf_search_zoom_and_office_views_render` 新增 `office-slide-image-0` 与 UIA `role=image`/alt 断言 |
| N3 工作表行跨合并 | `sheet_body` 对 `row_span>1` 起始格按 `24×row_span` 整块绘制并提升绘制层（`paint_order(2)`），被覆盖行透明背景 + 同宽占位保持后续列对齐；`sheet_cell_el` 增加高度参数 | `apps/desktop-rune/src/ui/documents.rs`；`office_word_layout_and_sheet_merge_render` 断言合并起始格高度 48px 与占位 |
| N4 台账 | 能力台账 CAP-01 / CAP-03 / CAP-07 转已实现：101 行 = 已实现 95 / 降级 6 / 砍掉 0 = **5.9%** ≤30% | `prd/rune-migration/60-rune-capability-ledger.md`、`node scripts/check-rune-ledger.mjs` |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **632 passed / 0 failed / 2 ignored**（ignored 为联网更新检查） |
| `node scripts/check-rune-parity.mjs --release` | tools 46/46 · versions 0.3.8 · shortcuts 46/46 · todo 0 · release **24/24** — 通过 |
| `node scripts/check-rune-i18n.mjs` | bi 1273 对 + 动态转发 21 处 · 快捷键 27 · 正则 25 · 模板 2 · 生成键 2351 — 通过 |
| `node scripts/check-rune-ledger.mjs` | tools 46/46 · rows 101 · 已实现 95 / 降级 6 / 砍掉 0 = **5.9%** ≤30% — 通过 |
| `node scripts/check-rune-release-assets.mjs` | 便携 zip 24.54MiB / Setup 18.59MiB / SBOM 526 组件 / SHA256 一致 — 通过 |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs --json`：Rune **95.55 → 96.35**：

- U3 9.0→9.5：第 63 轮 HTML 块可编辑并原样回写（CAP-01 转已实现），富文本模型覆盖标题/引用/列表/任务/代码/表格/图片/公式/行内样式，保留 0.5 应对富文本表格网格化；
- F3 9.5→10.0：幻灯片嵌入图片解析/渲染与工作表行跨合并整块绘制补齐，9–10 档「PDF 全能力 + Office 版式（Word/xlsx/pptx 图片 + 行跨合并）+ 大文件 + 文件关联」满足；
- F2 维持 10.0（台账 95/6/0 = 5.9%）；F4 8.5 / F7 9.0（外部平台/签名 gate）；P4 7.0（24.54MiB 单平台）等其余分项维持。

## 4. 遗留边界

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode、macOS 公证、macOS/Linux 发布资产（仅 hosted compile 诊断矩阵）。
- 本轮未重建 Rune release：release 产物沿用第 59 轮 `opt-level = "s"` 构建（exe 64,216,576 B / 便携 zip 25,732,248 B / Setup 19,496,863 B）；本轮代码变更经 `cargo test --locked`、parity/i18n/ledger/release-assets 验证。
- 能力边界（6 项降级）：外部 LSP、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、编辑器吸顶/参考线、富文本表格网格化。
