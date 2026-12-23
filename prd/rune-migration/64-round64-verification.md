# Rune 第 64 轮：系统高对比与 IME 组合/提交验收（2026-12-23）

> 基线：第 63 轮 Rune **96.35**（Tauri 89.00 / GPUI 95.75 / NSH 94.40）。
> 范围：`apps/desktop-rune`（`theme.rs`、`app.rs`、`app_tests.rs`）与评分/文档。
> 外部 gate（NVDA 真机、Microsoft 拼音真机走查、签名/公证、macOS/Linux 发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 系统高对比主题 | `theme.rs` 新增 `Theme::apply_system_contrast`：把 `rune::SystemContrast` 的 window/text/highlight/highlight_text/button/button_text/link 映射到应用自绘颜色并关闭半透明装饰；新增 `Theme::kit_accessible(increased_contrast, forced)`：调用 `Kit::increased_contrast()` 并设置 `forced` 供控件绘制 2px 实线边框/系统高亮焦点环 | `apps/desktop-rune/src/theme.rs`、`apps/desktop-rune/src/app.rs`（`ThemeCache` 接入）；`system_contrast_override_and_accessible_kit_are_high_contrast`、`app_view_tracks_system_contrast_and_increased_contrast` |
| N2 运行时接线 | `app::view` 读取 `cx.system_increased_contrast()` / `cx.system_contrast()`，纳入 `ThemeCache` 重建键，系统切换即时失效重建；`theme.rs` 覆盖自绘高对比色并同步 kit | `apps/desktop-rune/src/app.rs` |
| N3 IME 组合/提交 | 新增 `sidebar_search_commits_ime_composition`：聚焦侧栏搜索输入 → `Ime::Preedit("nihao")` 不写入查询值 → `Ime::Commit("你好")` 上屏并通过断言；保留既有 rune-window 实时 HWND IME 测试作为平台层证据 | `apps/desktop-rune/src/app_tests.rs` |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **635 passed / 0 failed / 2 ignored**（1.59s / 2.78s ×2） |
| 定向用例 | `system_contrast_override_and_accessible_kit_are_high_contrast`、`app_view_tracks_system_contrast_and_increased_contrast`、`sidebar_search_commits_ime_composition` 通过 |
| `node scripts/check-rune-parity.mjs --release` | tools 46/46 · versions 0.3.8 · shortcuts 46/46 · todo 0 · release **24/24** 通过 |
| `node scripts/check-rune-i18n.mjs` | bi 1273 对 + 动态转发 21 处 · 快捷键 27 · 正则 25 · 模板 2 · 生成键 2351 — 通过 |
| `node scripts/check-rune-ledger.mjs` | tools 46/46 · rows 101 · 已实现 95 / 降级 6 = **5.9%** — 通过 |
| `node scripts/check-rune-release-assets.mjs` | 便携 zip 24.54MiB / Setup 18.59MiB / SBOM 526 组件 / SHA256 一致 — 通过 |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs`：Rune **96.35 → 96.50**：

- U5 8.0→8.5：7–8 档全满足且达成 IME 组合/提交、系统高对比/强制配色与缩放自动化实测子门槛；NVDA 与真实 Microsoft 拼音真机走查仍为外部 BLOCKED；
- 其余分项维持：U3 9.5、U4 10.0、F2/F3/F5/F6 10.0、F4 8.5、F7 9.0、P1 10.0、P2/P3/P5/P6 10.0、P4 7.0。

## 4. 遗留边界

- 外部 BLOCKED：NVDA 真机、Microsoft 拼音真机走查、Windows Authenticode、macOS 公证、macOS/Linux 发布资产（13 项保持）。
- 本轮未重建 Rune release：沿用第 59 轮 `opt-level = "s"` 产物（exe 64,216,576 B / 便携 zip 25,732,248 B / Setup 19,496,863 B）；源码变更经 635 tests、fmt/clippy、parity/i18n/ledger/release-assets 验证。
- 能力边界（6 项降级）：外部 LSP、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、编辑器吸顶/参考线、富文本表格网格化。
