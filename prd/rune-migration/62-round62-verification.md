# Rune 第 62 轮：编译断点修复与三核心维度复核（2026-12-23）

> 基线：第 59 轮 Rune **93.50**（Tauri 89.00 / GPUI 90.80 / NSH 78.60）。
> 范围：`apps/desktop-rune`（仅修复共享 Office 模型编译断点与测试夹具）、`scripts/rune-a11y.ps1`、评分/文档。
> 本轮未重建 Rune release（release 产物沿用第 59 轮 `opt-level = "s"` 构建）；外部 gate 仍按 BLOCKED 登记。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 编译修复 | GPUI 第 61 轮给共享 `logic::office::Slide` 新增 `images` 字段后，Rune 的 `app.rs` 场景夹具与 `app_tests.rs` 中 4 处 `Slide { .. }` 字面量缺字段导致 `cargo test/clippy` 失败；补 `images: Vec::new()`（仅场景/测试数据，不改变运行时行为） | `apps/desktop-rune/src/app.rs`、`src/app_tests.rs`；`cargo fmt --check` / `clippy` / `cargo test` 全绿 |
| N2 可访问性 | 新增 `scripts/rune-a11y.ps1`：经 UIAutomationClient 读取 Rune AccessKit Windows adapter 的真实 UIA 树（非 NVDA），断言侧栏导航/行、设置/关于、标题栏窗控可读且交互控件无未命名；隔离 `QRAFT_RUNE_DATA_DIR` | `dist/rune-a11y-r62.json`：**nodes=75 / interactive=35 / unnamedInteractive=0 / passed=True** |
| N3 性能复测 | `three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`（隔离数据目录；安静窗口负载 26%→11%） | `dist/perf-2026-12-23-rune-r62b.json`：external **274/74/61ms（中位 74ms）**、firstFrame **83.9/31.6/33.6ms（中位 33.6ms）**、RSS **68.46MB**、空闲 CPU **0%**；高负载窗口 `rune-r62.json` 另记 external 459/77/471ms（before 19%→after 100%） |
| N4 静态门禁 | parity / i18n / ledger / release-assets / external | 见下节 |

## 2. 验证结果

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **632 passed / 0 failed / 2 ignored**（ignored 为联网更新检查） |
| `node scripts/check-rune-parity.mjs --release` | tools 46/46 · versions 0.3.8 · shortcuts 46/46 · todo 0 · release **24/24** — 通过 |
| `node scripts/check-rune-i18n.mjs` | bi 1278 对 + 动态转发 21 处 · 快捷键 27 · 正则 25 · 模板 2 · 生成键 2351 — 通过 |
| `node scripts/check-rune-ledger.mjs` | tools 46/46 · rows 101 · 已实现 92 / 降级 9 / 砍掉 0 = **8.9%** ≤30% — 通过 |
| `node scripts/check-rune-release-assets.mjs` | 便携 zip 24.54MiB / Setup 18.59MiB / SBOM 526 组件 / SHA256 一致 — 通过 |
| `node apps/desktop-rune/scripts/release.mjs --check` | 静态接线通过（未编译） |
| `powershell -File scripts/rune-a11y.ps1 -JsonOut dist/rune-a11y-r62.json` | **75 节点 / 35 交互 / 0 未命名 / passed=True**（非 NVDA） |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

## 3. 评分变化

`node scripts/four-shell-scorecard.mjs --json`：Rune **93.50 → 95.55**：

- U4 9.5→10.0：内建语言服务 + Minimap/吸顶（粘性作用域条）/折叠/多光标/大文件全部满足 rubric 顶档「LSP/语言服务」口径，外部 LSP 为非目标。
- U5 7.0→8.0：新增真实 UIA 树走查 75 节点 / 35 交互 / 0 未命名（与 GPUI 同口径，NVDA/IME 真机仍 BLOCKED 不升 9+）。
- F2 9.5→10.0：能力台账 101 行 = 92 / 9 / 0 = 8.9% ≤30%，核心工作流完整，满足 rubric 顶档。
- F5 9.0→10.0：Rune↔GPUI 双向导入/导出往返测试 + Tauri 只读导入闭环（Tauri 参考壳冻结不消费新壳备份，不写回已发布格式）。
- F6 9.5→10.0：46 工具/壳层内联 `bi()` 1278 对全部成对 + 独立扫描 + CI/Release/`release.mjs --check` 接线 + 双更新日志/文档。
- P1 9.5→10.0：安静窗口 external 74ms / firstFrame 33.6ms 均 ≤180ms 且 ≤550ms 预算（`dist/perf-2026-12-23-rune-r62b.json`）。
- 其余维持：U3 9.0（HTML 块回退/无完整 WYSIWYG）、F3 9.5（PPT 图片/工作表行跨合并/富文本表格网格降级边界）、P4 7.0（24.54MiB 单平台、release 沿用第 59 轮产物）。

## 4. 遗留边界

- 外部 BLOCKED：NVDA/IME 真机、Windows Authenticode、macOS 公证、macOS/Linux 发布资产（仅 hosted compile 诊断矩阵）。
- 能力边界（9 项降级）：Markdown HTML 块编辑、外部 LSP、PPT 图片/动画、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、工作表行跨合并、编辑器缩进参考线/吸顶（Markdown 源码视图）、富文本表格网格化。
- 本轮未重建 Rune release：修复仅涉及场景/测试夹具字段，生产可执行行为未变；dist 产物保持第 59 轮 `opt-level = "s"` 档（exe 61.24MiB / zip 24.54MiB / Setup 18.59MiB）。
