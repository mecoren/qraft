# NSH 第 63 轮：Markdown WYSIWYG HTML 块编辑验收（2026-12-23）

> 基线：第 62 轮 NSH **94.05**（Tauri 89.00 / GPUI 95.40 / Rune 95.55）。
> 范围：`apps/desktop-nsh/src/workspaces/markdown.tsx`、`App.test.tsx`、能力台账与评分/文档。
> 外部 gate（NVDA/IME、Authenticode、真实 Release 端到端、多平台发布资产）仍按 BLOCKED 登记。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 HTML 块编解码 | `markdown.tsx` 新增 `encodeHtmlBlocks` / `decodeHtmlBlocks`：跳过围栏代码，识别顶层 HTML 块（块级标签、`<!-- -->`、`<!CDATA[`、`<? ?>`、`<! >`、`script/pre/style/textarea` raw text），按块内最长反引号动态选围栏编码为 `qraft-html` 代码块；写回时解码还原原始 HTML 块并跳过普通代码围栏 | `apps/desktop-nsh/src/workspaces/markdown.tsx`（`encodeHtmlBlocks` / `decodeHtmlBlocks`） |
| N2 WYSIWYG 接线 | `WysiwygPane` 初始化用 `encodeHtmlBlocks(front.body)` 作为 RichEditor 内容，`apply()` 用 `decodeHtmlBlocks(session.getMarkdown())` 写回文档；HTML 块在所见即所得中作为可编辑代码块直接修改并原样回写（保留 front matter） | `apps/desktop-nsh/src/workspaces/markdown.tsx`（`WysiwygPane`）；`App.test.tsx` 回归 `markdown wysiwyg mode keeps html blocks editable and roundtrips source` + `markdown html block codec skips fences and roundtrips comments` |
| N3 台账 | 能力台账 CAP-01 转已实现：101 行 = 已实现 94 / 降级 7 / 砍掉 0 = **6.9%** ≤30%；README 与边界同步 | `prd/nsh-migration/10-capability-ledger.md`、`apps/desktop-nsh/README.md`、`node scripts/check-nsh-ledger.mjs` |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型/静态检查 | `cd apps/desktop-nsh && nsh check` | 通过（0 类型错误） |
| 无头测试（隔离 ×2） | 隔离 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE` + `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`，全新 `{}` 文件 | **322 passed / 0 failed ×2**（48.7s / 40.6s；Rust 277 + TSX 45） |
| Rust 格式/clippy/单测 | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt 通过；clippy 通过（仅既有 MSRV 警告）；**277 passed / 0 failed** |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` | **16/16**（含主题、能力台账 101 行 6.9%、视觉矩阵与签名门禁） |
| 能力台账 | `node scripts/check-nsh-ledger.mjs` | tools 46/46 · rows 101 · 已实现 94 / 降级 7 / 砍掉 0 · **6.9%** ≤30% — 通过 |
| 主题 WCAG | `node scripts/check-nsh-theme.mjs` | 7 套预设 / 35 项 token 全部通过 |
| 发版资产 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | PASS（沿用第 62 轮 release 包 exe 58,064,384 B / zip 22,606,757 B / archive 34,212,695 B / SBOM 465 / `latest.json.sig`） |
| 外部验证 | `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs --json`：NSH **94.05 → 94.40**：

- U3 9.5→10.0：TipTap 级 RichEditor WYSIWYG + Mermaid/KaTeX + PDF 全工作流 + Office 版式还原 + 第 63 轮 HTML 块 WYSIWYG 编辑补齐，rubric 9–10 档全部满足并有 A 证据；
- 其余维持：U4 10.0、U5 8.0（NVDA/IME 外部 BLOCKED）、F2 10.0（台账 94/7/0 = 6.9%）、F4 8.5 / F7 9.0（外部多平台/签名 gate）、P1 6.0（410.3ms 300–600ms 档）、P2 10.0（84.71MB）、P3 10.0（0%）、P4 8.0（21.56MiB 单平台）、P5 10.0、P6 10.0。

## 4. 遗留边界

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode、真实 GitHub Release 下载→验签→安装→重启、Linux/macOS/ARM64 发布资产（仅 hosted compile 诊断矩阵）、安装器未签名。
- 本轮未重建 NSH release：便携包 / exe / 更新归档 / SBOM 沿用第 62 轮产物（profile.runner opt-level=z）；TSX 变更经隔离 `nsh test` ×2、`nsh check` 与 parity 16/16 验证。
- 能力边界（7 项降级）：Markdown 粘贴图片落盘/打印、外部 LSP、幻灯片动画、加密 PDF、Base64 音视频播放、非 Windows 视频转 GIF、旧 Office 二进制版式。
