# GPUI 第 63 轮：Markdown HTML 块内联编辑与编辑器收口验收（2026-12-23）

> 基线：第 62 轮 GPUI **95.40**（Tauri 89.00 / Rune 95.55 / NSH 94.05）。
> 范围：`apps/desktop-gpui`（`logic/markdown_ext.rs`、`ui/tools/markdown_editor.rs`）、能力台账与评分/文档。
> 外部 gate（NVDA/IME 真机、Windows Authenticode、macOS 公证、非 Windows 真机发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 HTML 块可编辑 | `markdown_ext.rs` 新增 `html_block_spans` / `html_block_text` / `replace_html_block` 与 `convert_preserving_html_blocks`：预览预处理只转换非 HTML 块区段，HTML 块（块级标签/注释/CDATA/PI/raw text 标签；跳过围栏代码）保留原文并按字节范围定位替换；`preview_markdown` 仍不执行任何 HTML | `apps/desktop-gpui/src/logic/markdown_ext.rs`（`html_block_spans` / `replace_html_block` / 回归 `html_blocks_stay_editable_source_and_roundtrip`） |
| N2 预览内联编辑 | `markdown_editor.rs` 新增 `html_editing` / `html_input` 状态与 `begin_html_edit` / `commit_html_edit`；`Block::Html` 渲染为可点击源码卡片，点击进入复用输入框，回车回写源码并刷新预览，保留后续块与围栏；切换/载入文档时重置编辑态 | `apps/desktop-gpui/src/ui/tools/markdown_editor.rs`（`begin_html_edit` / `Block::Html` 分支 / UI 回归 `markdown_html_block_inline_edit_writes_source`） |
| N3 台账 | 能力台账 CAP-01 转已实现：106 行 = 已实现 102 / 降级 4 / 砍掉 0 = **3.8%** ≤30% | `prd/gpui-migration/71-capability-ledger.md`、`node scripts/check-gpui-capability-ledger.mjs` |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **686 passed / 0 failed ×2**（30.51s / 26.70s） |
| `node scripts/check-gpui-parity.mjs` | **20/20** |
| `node scripts/check-gpui-i18n.mjs` | zh 2351 / en 2351 · 静态引用 1721 · key 字面量 2214 · 硬编码 0 违规 · 动态键 123 — 通过 |
| `node scripts/check-gpui-capability-ledger.mjs` | tools 46/46 · rows 106 · 已实现 102 / 降级 4 / 砍掉 0 = **3.8%** ≤30% — 通过 |
| `node scripts/check-gpui-budgets.mjs --exe apps/desktop-gpui/target/release/qraft-gpui.exe --zip dist/gpui-r62-release/Qraft-GPUI-0.3.8-Windows-Amd64.zip --strict` | 通过（沿用第 62 轮 release 产物） |
| `node scripts/check-gpui-release-assets.mjs --dir dist/gpui-r62-release --version 0.3.8` | 通过 |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs --json`：GPUI **95.40 → 95.75**：

- U3 9.0→9.5：第 63 轮补齐预览 HTML 块内联编辑（CAP-01 转已实现），9–10 档仅剩「完整 WYSIWYG」一项保留 0.5 余量；
- 其余分项维持：U4 10.0、U5 8.0（NVDA/IME 外部 BLOCKED）、F2 10.0（台账 102/4/0 = 3.8%）、F4 9.0 / F7 9.0（仅 Windows 实测/未签名）、P1 8.0（262/272ms）/ P2 10.0 / P3 10.0 / P4 8.0（24.09MiB 单平台）/ P5 10.0 / P6 10.0。

## 4. 遗留边界

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode、macOS 公证、非 Windows 真机发布资产。
- 本轮未重建 GPUI release：release exe / 便携 zip / SBOM 沿用第 62 轮产物（exe 71,058,432 B / zip 25,263,776 B / SBOM 1052 组件）；本轮代码变更经 `cargo test --locked` 与 parity/i18n/ledger 验证。
- 能力边界（4 项降级）：外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF。
