# GPUI 第 62 轮：三核心维度收口验收（2026-12-23）

> 基线：第 61 轮 GPUI **94.55**（Tauri 89.00 / Rune 93.50 / NSH 90.00）。
> 范围：`apps/desktop-gpui`、`scripts/gpui-a11y.ps1`、GPUI 能力台账与评分/文档。
> 外部 gate（NVDA/IME 真机、Windows Authenticode、macOS 公证、非 Windows 真机发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 功能/UI | Base64 工具解码 PDF 首页预览：`render_preview` 复用 `logic/pdf_render::render_page_png`（hayro 纯 Rust 栅格化，≤64MB 输入），失败回退下载卡片；能力台账 CAP-05 拆为「图片与 PDF 内嵌预览（已实现）」+ CAP-09「音视频内嵌播放（降级）」，台账 106 行 = 101 / 5 / 0（4.7%） | `apps/desktop-gpui/src/ui/tools/base64_codec.rs`（`render_preview` / 回归 `renders_first_page_preview_for_decoded_pdf`）、`prd/gpui-migration/71-capability-ledger.md` |
| N2 可访问性 | `scripts/gpui-a11y.ps1` 改为 RootElement 按 PID 轮询窗口并重试读取 Descendants，规避慢启动时 `FromHandle` 早于 AccessKit 树就绪返回 0 节点；重建后真实 release UIA 树复测通过 | `scripts/gpui-a11y.ps1`、`dist/gpui-a11y-r62.json` |
| N3 构建/发行 | release 重建（21m49s，`opt-level = "s"` + fat LTO + strip）：exe 71,058,432 B / 便携 zip 25,263,776 B（24.09MiB）；`dist/gpui-r62-release` 含 SBOM 1052 组件 + SHA256SUMS，资产/预算门禁通过 | `dist/perf-2026-12-23-gpui-r62.json`、`dist/gpui-r62-release/` |
| N4 性能/长会话 | `gpui-perf.ps1` 3 轮（负载回落窗口 r62c）external 434/262/251ms（中位 262ms）、firstFrame 322/272/265ms（中位 272ms）、RSS 76.6MB、空闲 CPU 0/0/0%（r62 另一轮 250/257ms）；长会话 3 轮 36 切换 steadyGrowth 3.5% | `dist/perf-2026-12-23-gpui-r62c.json`、`dist/perf-2026-12-23-gpui-r62.json`、`dist/gpui-long-session-r62.json` |
| N5 静态门禁 | fmt / clippy / test / parity / i18n / ledger / budgets / release-assets / external | 见下节 |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **684 passed / 0 failed ×2**（23.19s / 24.05s；首轮并发构建负载下 `pdf_dirty_close_save_and_extract_merge_open_tabs` 1 例时序超时，单测与后续全量均通过） |
| `node scripts/check-gpui-parity.mjs` | **20/20** |
| `node scripts/check-gpui-i18n.mjs` | zh 2351 / en 2351 · 静态引用 1721 · key 字面量 2214 · 硬编码 0 违规 · 动态键 123 — 通过 |
| `node scripts/check-gpui-capability-ledger.mjs` | tools 46/46 · rows 106 · 已实现 101 / 降级 5 / 砍掉 0 = **4.7%** ≤30% — 通过 |
| `node scripts/check-gpui-release-assets.mjs --dir dist/gpui-r62-release --version 0.3.8` | 通过（zip + SBOM 1052 组件，SHA256 重算一致） |
| `node scripts/check-gpui-budgets.mjs --exe ... --zip ... --strict` | 通过（exe 71.06≤90MB / zip 25.26≤32MB） |
| `powershell -File scripts/gpui-a11y.ps1 -JsonOut dist/gpui-a11y-r62.json` | **nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True**（非 NVDA） |
| `powershell -File scripts/gpui-long-session.ps1 -Cycles 3` | 36/36 切换，baseline 78.91MB → steady 132.01MB → final 136.68MB / peak 143.71MB，steadyGrowth **3.5%** ≤20% — 通过 |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs --json`：GPUI **94.55 → 95.40**：

- U4 9.5→10.0：rubric 顶档为「LSP/语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件」；GPUI 内建语言服务满足「LSP/语言服务」口径，外部 LSP 作为非目标登记。
- F2 9.5→10.0：能力台账 106 行 = 已实现 101 / 降级 5 / 砍掉 0 = 4.7% ≤30%，核心工作流完整，满足 rubric 顶档；Base64 PDF 首页预览补强 CAP-05。
- 其余分项维持：U3 9.0（无 TipTap 级 WYSIWYG）、U5 8.0（NVDA/IME 外部 BLOCKED）、F4 9.0 / F7 9.0（仅 Windows 实测、未签名）、P1 8.0（262/272ms，180–300ms 档）、P2 10.0（RSS 76.6MB）/ P3 10.0（空闲 CPU 0%）/ P5 10.0 / P6 10.0、P4 8.0（24.09MiB 单平台）。

## 4. 遗留边界

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode、macOS 公证、非 Windows 真机发布资产；本地无 `makensis`，Setup 沿用 2026-12-16 包。
- 能力边界（5 项降级）：Markdown HTML 块所见即所得编辑、外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF。
- 启动 180–300ms 档由 gpui 平台层 D3D/DComp 建窗 200ms+ 主导，应用壳仅约 8ms；若继续下探需平台层/上游优化。
