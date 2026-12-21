# 第 56 轮 · desktop-gpui 端到端三阶段交付（2026-12-22）

> 范围：`apps/desktop-gpui`（GPUI + GPUI Kit 原生壳）。
> 基准：`apps/desktop-tauri` 为功能 / 业务能力唯一真相源；保持现有 Linear 设计语言（System/Light/Dark + Custom accent，旧色板 ID 折算到 Linear 亮/暗）。
> 计划与账本：`prd/round56-nsh-gpui-delivery.md`、`.goal-loop-ledger.md`「第 56 轮 NSH/GPUI 三阶段交付」。

## 1. 技术栈核验与升级

| 依赖 | 互联网最新（2026-12-22 核验） | 项目锁定 |
| --- | --- | --- |
| gpui-kit | **1.1.0**（crates.io 2026-12-21T03:08Z；GitHub release `v1.1.0`） | `gpui = { package = "gpui-kit", version = "=1.1.0", features = ["syntect"] }`（dev-deps 同步 `test-support`）；`Cargo.lock` 锁定 gpui-kit / gpui-base / gpui-component / gpui-kit-assets 1.1.0、gpui-fast 0.1.24 |
| gpui | **0.3.0**（crates.io 2026-12-09） | 由 gpui-kit `gpui-pre` 特性钉 `=0.3.0`（`Cargo.lock` 校验） |
| gpui-fast（可选后端） | **0.1.24**（crates.io 2026-12-21） | 未启用；保留官方 gpui 0.3.0 + `vendor/gpui_platform_windows` 按需帧补丁，避免空闲 CPU 回归 |
| ratex-gpui（本地补丁） | 0.4.2 改接官方 gpui 0.3.0 | `vendor/ratex-gpui` |

- 升级 1.1.0 带来：Table/List/Tree 多选、TabBar 拖拽排序（`on_reorder`）、可选底部 dock、所有带标签组件 `accessibility_id`、Setting 搜索清除按钮、Editor undo group / 补全 additional text edits / code action 禁用原因、输入/文本选择/对话框/RTL 修复与韩语；无不兼容 1.0 变更。
- `Cargo.lock` 移除 `zed-xim`/`xim-parser`/`xim-ctext`（Linux XIM 依赖退出依赖图）。
- 代码编译零改动通过：`cargo check --locked --all-targets`（4m38s）；`cargo test --locked` **652 passed**。

## 2. 阶段一 · 功能对齐（Tauri 唯一基准）

| 节点 | 交付内容 | 验证 |
| --- | --- | --- |
| G1 字号 / 字重设置 | 设置页字体分区新增 5 档字号（小/标准/大/特大/超大）与 5 档字重（细/常规/中等/半粗/粗体）分段控件（Linear 分段样式 + `aria_label` + `accessibility_id`）；`font_scale_factor` 恢复 `0.875–1.375`、`apply_typography` 恢复 `15px × factor` rem 基准与 300–700 字重，palette 切换 / 系统外观监听后重应用；默认 `standard` + `regular` 仍为 Linear 15px/400 外观；About 框架标签更新 `gpui-kit 1.1` | 重写用例 `font_scale_and_weight_prefs_apply_to_rem_and_weight`（large=16.875px + semibold → standard=15px + regular）；`cargo test --locked` **652 passed** |
| 书面非目标（不变） | Linear 单设计语言（两外观 + Custom accent）与 7 套预设色板；CAP-03 Office 版式还原；CAP-04 Markdown TipTap 级 WYSIWYG；LSP 语言服务 | `prd/gpui-migration/69-round55-build-decision.md` §4 更新口径（仅固定类型尺度由 G1 取代） |

## 3. 阶段二 · UI 优化

- 采用 gpui-kit 1.1.0 `accessibility_id`：字号/字重分段组（`settings-font-group-false` 字号 / `settings-font-group-true` 字重）、每个档位选项（`settings-font-false-{value}` / `settings-font-true-{value}`，如 `settings-font-false-small`、`settings-font-true-semibold`）与字体族 Select（`settings-font-ui` / `settings-font-mono`）补齐稳定可访问 ID。
- 设置页搜索清除按钮（1.1.0 内置）、对话框/文本选择/输入法相关修复随升级生效。

## 4. 阶段三 · 性能与发版产物

| 项 | 读数 |
| --- | --- |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | 通过 / 通过 |
| `cargo test --locked` | **652 passed / 0 failed**（多次复跑：23.34s / 16.58s / 15.58s） |
| `check-gpui-parity --release` | **18/18**（锁版契约更新为 gpui-kit 1.1.0） |
| `check-gpui-ledger --strict` / `check-gpui-tools` | 通过（1267 行 712/399/156）/ 46/46 工具 |
| release 构建（`cargo build --release --locked`） | 通过：19m01s；`qraft-gpui.exe` **70,628,352 B（67.36MiB）**；`package-gpui-portable.mjs` 生成 `dist/gpui-portable-v0.3.8.zip` **25,131,457 B（25.13MB / 23.96MiB）**，sha256 `3e22841b…715f0` |
| `check-gpui-budgets.mjs --strict` | **通过**：exe 70.63MB ≤90MB；zip 25.13MB ≤32MB（目标值 exe ≤60MB / zip ≤26MB / 启动 ≤250ms / RSS ≤80MB / CPU ≤0.5% 仅非门禁） |
| `gpui-perf.ps1 -Rounds 3 -IdleSeconds 10` | `dist/perf-2026-12-22-gpui.json`（采样时系统负载 71%）：external 594 / 486 / 528ms，firstFrame 466 / 402 / 483ms → 中位 **528ms / 466ms（≤550ms 启动门禁首次通过）**；RSS 69.5 / 69.1 / 69.0 → 中位 **69.1MB**（≤100MB）；空闲 CPU 0.16 / 0.31 / 0.31 → 中位 **0.31%**（预算 ≤1%；低负载历史 A 证据 0%，本次未达 9–10 档 ≤0.2%） |
| 首次采样 | 首轮在并发构建（负载 100% / 另一编译进程占用）时启动窗口未在 20s 内出现（`no main window`），负载回落后复测通过；该次失败记录不作为产物缺陷 |

## 5. 边界与未变项

- 外部 gate 仍 BLOCKED：Windows Authenticode 签名、macOS 公证、macOS/Linux 真机、NVDA/IME 真机走查（`node scripts/check-three-shell-external.mjs` PASS 0 / BLOCKED 13）。
- 未变：GPUI Setup 安装器不随本轮重打（仍为 2026-12-16 体积优化档包）；Tauri 参考壳冻结不改。
