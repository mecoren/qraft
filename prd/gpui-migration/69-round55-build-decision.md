# GPUI 第 55 轮发布产物重建与主题/启动收口（2026-12-21）

> 目标：用 2026-12-21 最新源码（含 `41a3045` Custom accent 设置页 + 可访问性）重建 release 产物，
> 更新 `dist/gpui-portable-v0.3.8.zip`，并收口计划表中的「7 套主题/字号字重 vs Linear 单设计语言」与启动回退来源。

## 1. 产物与门禁

| 项 | 结果 |
| --- | --- |
| `cargo build --release --locked`（apps/desktop-gpui） | 成功，43m33s（同机其他会话并发构建） |
| release exe | **70,223,872 B（70.22 MB）**（旧 2026-12-16 包 70,007,808 B，+216,064 B） |
| 便携 zip | **24,970,428 B（24.97 MB / 23.81 MiB）**（旧 24,879,053 B，+91,375 B），sha256 `319b2486…e41be9` |
| `node scripts/check-gpui-budgets.mjs --exe ... --zip ... --strict` | exe 70.22MB ≤90MB、zip 24.97MB ≤32MB 通过 |
| `cargo fmt --check` / `check-gpui-parity --release` | 通过 / **18/18** |
| `cargo test --locked` | **652 passed**（源码未改动，2026-12-21 第 54 轮 S5 记录 + 本轮复跑） |

## 2. 启动探针（更新后便携包，2026-12-21）

命令：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/gpui-perf.ps1 -Exe dist/gpui-portable-v0.3.8/qraft-gpui.exe -Rounds 3 -IdleSeconds 10 -JsonOut dist/gpui-perf-r55-b.json`
（采样前系统 `LoadPercentage` 9%；第一次探针在负载 38% 时中位 664ms）。

| 轮次 | externalMs | firstFrameMs | rssMb | idleCpuPct |
| --- | ---: | ---: | ---: | ---: |
| 1 | 700 | 610 | 79.0 | 0 |
| 2 | 591 | 603 | 79.1 | 0 |
| 3 | 622 | 636 | 79.2 | 0.16 |
| 中位 | **622** | **610** | **79.1** | **0** |

启动 trace（第 3 轮）：`app-init 491ms → window-open 493ms → window:closure 625ms → shell:ready 631ms → first-frame 632ms`；
应用壳层构造/主题/控件仅约 6ms，**90% 以上耗时在 `gpui::init` 与平台建窗**（DirectWrite/GPU/驱动初始化）。
同一时段对旧默认档二进制（`dist/gpui-default-backup.exe`，84MB opt-level=3 + thin LTO）做同脚本 A/B：
首帧 668/634/632ms，中位 **634ms**；本次体积优化档中位 **610ms**，未比默认档慢。

- 结论：启动 610ms 高于 `gpui-budgets.json` 的 550ms 启动门禁，但**回退默认档在同环境更慢（634ms）且体积更大**；
  不执行无收益的回退，保留体积优化档（壳 `opt-level="s"` + 依赖 2 + fat LTO），
  将 550ms 门禁超限登记为环境/上游平台层问题（与 `65-size-profile.md` 的「676 vs 715ms」同向），
  后续需在真正空载窗口或减少平台初始化成本后复测。RSS 79.1MB、空闲 CPU 0% 均在预算内。

## 3. 主题与字体档位决策（书面非目标）

- 本轮评估恢复 7 套可区分主题与 5 档字号/字重：`gpui-kit 1.0` 移除了 content zoom，现有
  `font_scale_factor` 固定 1.0、`apply_typography` 固定 15px/NORMAL 是刻意维持的 Linear 类型尺度；
  7 套色板需要重做全局 token / 全站视觉回归，收益不足以抵消回归风险。
- 决策：**Linear 单设计语言（System/Light/Dark + Custom accent）与固定类型尺度继续作为明确非目标**；
  设置页文案已同步为「字族可换；字号、字重与行高遵循固定类型尺度，不随设置偏移」，
  `PORTABLE-README.md` 已有同口径登记（`CAP-UPSTREAM-01`）。如后续产品需要 7 套主题矩阵，单独立项设计任务。
- 对应 `U1 主题与视觉定制` 评分维持 5.5（Custom accent + 字族可选，字号/字重与多套预设仍缺）。

## 4. 第 56 轮更新（2026-12-22）

- 按端到端全流程交付要求恢复「字号 / 字重」设置功能：设置页字体分区加入 Tauri 同款 5 档字号（小/标准/大/XL/XXL）
  与 5 档字重（细/常规/中/半粗/粗）分段控件，`apply_typography` 恢复 `15px × 0.875–1.375` rem 基准与 300–700 字重，
  palette 切换与系统外观变化后重新应用；默认 `standard` + `regular` 仍为 Linear 15px / 400 外观，默认视觉不变。
- **Linear 单设计语言（System/Light/Dark 两外观 + Custom accent，旧 7 个色板 ID 统一折算）仍为书面非目标**；
  仅「固定类型尺度」一项被上述功能恢复取代。`prd/gpui-migration/70-round56-delivery.md` 记录第 56 轮验证与产物。
