# GPUI 第 64 轮：系统高对比与 IME 组合/提交验收（2026-12-23）

> 基线：第 63 轮 GPUI **95.75**（Tauri 89.00 / Rune 96.35 / NSH 94.40）。
> 范围：`apps/desktop-gpui`（`platform.rs`、`theme/mod.rs`、`ui/shell.rs`）、发行安装器与评分/文档。
> 外部 gate（NVDA 真机、Microsoft 拼音真机走查、签名/公证、非 Windows 真机发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 系统高对比 | `platform.rs` 新增 `SystemContrast` / `contrast_preset` / `system_contrast()`：Windows 用 `SPI_GETHIGHCONTRAST` 判断 Contrast Themes 开启并用 `GetSysColor` 读取系统窗口/文本/高亮/按钮/链接色；支持 `QRAFT_GPUI_HIGH_CONTRAST=night-sky|aquatic|desert|dusk` 强制预设用于自动化验证 | `apps/desktop-gpui/src/platform.rs`（`contrast_presets_cover_system_palette`）；`apps/desktop-gpui/Cargo.toml` windows-sys 增加 `Win32_Graphics_Gdi` / `Win32_UI_Accessibility` |
| N2 高对比主题 | `theme/mod.rs` 新增 `apply_high_contrast`：把系统色写入 gpui-component Theme 的背景/前景/边框/输入/焦点环/侧栏/按钮/滚动条与遗留 tokens；`apply_theme` 在 `Theme::sync_base` 前自动接入 | `apps/desktop-gpui/src/theme/mod.rs`、`apps/desktop-gpui/src/ui/shell.rs`；`high_contrast_theme_uses_system_colors_and_meets_wcag`、`high_contrast_system_colors_apply_to_shell` |
| N3 IME 组合/提交 | 新增应用级 IME 回归：聚焦侧栏搜索输入 → `replace_and_mark_text_in_range` 预编辑 `nihao` 不写入查询值 → `replace_text_in_range(None, "你好")` 提交后查询值「你好」，同时保留既有 `is_ime_composing` 防快捷键误触守卫 | `apps/desktop-gpui/src/ui/shell.rs`（`sidebar_search_commits_ime_composition`）；`platform.rs`（`ime_composition_length_maps_to_active`） |
| N4 发行安装器 | 用本机便携 NSIS 3.10 重打 Windows x64 安装器（18,302,127 B / 17.45MiB，sha256 `42493a91…350dd`），并入 `dist/gpui-r62-release/Qraft-GPUI-0.3.8-SHA256SUMS.txt`（3 项） | `dist/gpui-r62-release/Qraft-GPUI-0.3.8-Windows-Amd64-Setup.exe`；`node scripts/check-gpui-release-assets.mjs --dir dist/gpui-r62-release --version 0.3.8` 通过 |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **690 passed / 0 failed**（39.40s / 31.41s ×2） |
| 定向 IME / 高对比 | `sidebar_search_commits_ime_composition`、`high_contrast_theme_uses_system_colors_and_meets_wcag`、`high_contrast_system_colors_apply_to_shell`（含 `QRAFT_GPUI_HIGH_CONTRAST=night-sky` 实跑）通过 |
| `node scripts/check-gpui-parity.mjs --release` | **20/20** |
| `node scripts/check-gpui-i18n.mjs` | zh 2351 / en 2351 · 静态引用 1721 · key 字面量 2214 · 硬编码 0 违规 — 通过 |
| `node scripts/check-gpui-capability-ledger.mjs` | tools 46/46 · rows 106 · 已实现 102 / 降级 4 = **3.8%** — 通过 |
| `node scripts/check-gpui-budgets.mjs --exe apps/desktop-gpui/target/release/qraft-gpui.exe --zip dist/gpui-r62-release/Qraft-GPUI-0.3.8-Windows-Amd64.zip --strict` | 通过（exe 71.06MB ≤90MB / zip 25.26MB ≤32MB） |
| `node scripts/check-gpui-release-assets.mjs --dir dist/gpui-r62-release --version 0.3.8` | 通过（3 项：便携 zip / Setup / SBOM，哈希一致） |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs`：GPUI **95.75 → 95.90**：

- U5 8.0→8.5：7–8 档全满足（UIA 65/64/0 + 焦点环/WCAG/缩放）且达成 IME 组合/提交与系统高对比/强制配色自动化实测子门槛；NVDA 与真实 Microsoft 拼音真机走查仍为外部 BLOCKED，按规则取 8.5；
- 其余分项维持：U3 9.5、U4 10.0、F2/F3/F6 10.0、F4/F7 9.0、P1 8.0、P2/P3/P5/P6 10.0、P4 8.0。

## 4. 遗留边界

- 外部 BLOCKED：NVDA 真机、Microsoft 拼音真机组合输入走查、Windows Authenticode、macOS 公证、非 Windows 真机发布资产（13 项保持）。
- 本轮未重建 GPUI release exe/zip：沿用第 62 轮 release 产物（exe 71,058,432 B / zip 25,263,776 B / SBOM 1052）；Setup 由当前 release exe 重打；源码变更经 690 tests、fmt/clippy、parity/i18n/ledger 验证。
- 能力边界（4 项降级）：外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF。
