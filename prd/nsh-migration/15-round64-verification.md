# NSH 第 64 轮：系统高对比、IME 组合/提交与安装器验收（2026-12-23）

> 基线：第 63 轮 NSH **94.40**（Tauri 89.00 / GPUI 95.75 / Rune 96.35）。
> 范围：`apps/desktop-nsh`（`ext/qraft-native`、`src/api.ts`、`src/theme.ts`、`App.test.tsx`）、安装器与评分/文档。
> 外部 gate（NVDA 真机、Microsoft 拼音真机走查、Authenticode、真实 Release 端到端、多平台发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 原生系统高对比 | `ext/qraft-native/src/platform.rs` 新增 `SystemContrast` / `contrast_preset` / `system_contrast` / `system_contrast_json`：Windows 用 `SPI_GETHIGHCONTRAST` 检测并 `GetSysColor` 读取系统色；支持 `QRAFT_NSH_HIGH_CONTRAST=night-sky|aquatic|desert|dusk` 强制预设；`lib.rs` 导出 `systemContrast()` 并在 `nsh check` 重建类型声明 | `platform.rs`（`contrast_presets_expose_all_system_colors`）；`ext/qraft-native/Cargo.toml` windows-sys 增加 `Win32_UI_Accessibility` |
| N2 高对比 token 接线 | `src/api.ts` 新增 `SystemContrast` / `systemContrast()`（同步缓存）；`theme.ts` 新增 `highContrastTokens` 映射所有 NSH 语义 token 并关闭半透明装饰色；`applyThemeTokens` 在高对比激活时同时覆盖 light/dark token | `src/api.ts`、`src/theme.ts`；`high contrast tokens follow system colors and meet wcag thresholds`、`high contrast system colors reach the app root when forced` |
| N3 IME 组合/提交 | `App.test.tsx` 新增 `sidebar search commits IME composition and stays focused`：`app.compose("id:sidebar-search","nihao")` 预编辑不写查询值 → 再次组合「你好」→ Enter 提交并断言值「你好」、焦点保持 | `App.test.tsx`；`nsh test --filter "IME composition"` 通过 |
| N4 Windows 安装器 | 用本机便携 NSIS 3.10 新增 `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe`（17,199,487 B / 16.40MiB，sha256 `733ed8fa…95994`）并登记 `dist/nsh/SHA256SUMS.txt` | `dist/nsh/Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe`；`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` PASS |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `nsh check` | 0 类型错误（重建 `qraft-native` 类型声明） |
| `ext/qraft-native`：`cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` + `cargo test --locked` | fmt/clippy 通过；**278 passed / 0 failed** |
| 隔离 `nsh test` | **326 passed / 0 failed ×2**（42.1s / 47.1s，隔离配置目录）；期间将既有 `editor guards binary files` 用例的逐键输入改为 `app.paste` 单词提交，消除外部构建 77% 高负载下的编辑器键入竞态（隔离与全量复跑通过） |
| 定向用例 | `sidebar search commits IME composition and stays focused`、`high contrast tokens follow system colors and meet wcag thresholds`、`QRAFT_NSH_HIGH_CONTRAST=night-sky ... high contrast system colors reach the app root when forced` 通过 |
| `node scripts/check-nsh-parity.mjs`（PATH 含 nsh 0.10.1） | **16/16** |
| `node scripts/check-nsh-theme.mjs` | 7 套预设 / 35 项 token WCAG 通过 |
| `node scripts/check-nsh-ledger.mjs` | tools 46/46 · rows 101 · 已实现 94 / 降级 7 = **6.9%** — 通过 |
| `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（含新 Setup / 便携 zip / 更新归档 / SBOM / `latest.json.sig`） |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs`：NSH **94.40 → 94.55**：

- U5 8.0→8.5：7–8 档全满足且达成 IME 组合/提交、系统高对比/强制配色与缩放自动化实测子门槛；NVDA 与真实 Microsoft 拼音真机走查仍为外部 BLOCKED；
- 其余分项维持：U3 10.0、U4 10.0、F2/F3 10.0、F4 8.5、F7 9.0、P1 6.0、P2/P3/P5/P6 10.0、P4 8.0。

## 4. 遗留边界

- 外部 BLOCKED：NVDA 真机、Microsoft 拼音真机走查、Windows Authenticode、真实 GitHub Release 下载→验签→安装→重启、Linux/macOS/ARM64 发布资产（13 项保持）；安装器已本地产出但未签名，静默安装/真实更新闭环仍需外部环境。
- 本轮未重建 NSH release：便携包/exe/更新归档/SBOM 沿用第 62 轮产物（exe 55.37MiB / zip 21.56MiB / SBOM 465）；Setup 由当前包目录生成并纳入 SHA256SUMS；源码变更经 `nsh check`、ext 278 tests、隔离 `nsh test` **326 passed ×2**、parity/theme/ledger/release-assets 验证。
- 能力边界（7 项降级）：Markdown 粘贴图片落盘/打印、外部 LSP、幻灯片动画、加密 PDF、Base64 音视频播放、非 Windows 视频转 GIF、旧 Office 二进制版式。
