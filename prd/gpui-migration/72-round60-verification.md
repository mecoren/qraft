# GPUI 第 60 轮：三核心维度冲满分验收（2026-12-23）

> 范围：`apps/desktop-gpui`、`scripts/check-gpui-*.mjs`、`scripts/four-shell-scorecard.mjs`、对应文档/账本。
> 基线：2026-12-22 四壳评分 Tauri 89.00 / GPUI 81.70–83.40 / Rune 93.50 / NSH 78.60。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 主题 | 7 套预设色板接通（System + Obsidian / Deep Sea / Twilight / Emerald Night / Daylight / Custom）、Oklch→sRGB 转换、焦点环 90% 对比度自适应、主按钮前景对比度自适应、设置页 5 个预设主题按钮（键盘可达） | `apps/desktop-gpui/src/theme/mod.rs`、`apps/desktop-gpui/src/ui/settings.rs` |
| N2 语言服务 | 内建 `logic/lang_service.rs`（符号索引/F12 定义/语义补全/诊断）、补全 provider 合并语义与词级候选、hover 符号信息、状态栏诊断徽标（按内容/语言变化缓存） | `apps/desktop-gpui/src/logic/lang_service.rs`、`ui/tools/text_editor/completion.rs`、`text_editor/mod.rs`、`text_editor/render.rs`、`state/actions.rs` |
| N3 富内容 | `logic/office_layout.rs` Word 版式还原 + 嵌入图片解码、xlsx 列宽/跨列合并；`logic/html.rs` 白名单内联 HTML、`logic/markdown_ext.rs` front matter/alerts/任务框回写 | `apps/desktop-gpui/src/logic/office_layout.rs`、`logic/html.rs`、`logic/markdown_ext.rs`、`ui/tools/office_editor.rs`、`ui/tools/markdown_editor.rs` |
| N4 可访问性 | 7 档主题 + 4 强调色 WCAG 自动断言、焦点环 ≥3:1、主按钮 ≥4.5:1、预设按钮 Enter/Space/方向键/Tab、Office 文档/标题 role、编辑器诊断 role=alert | `prd/gpui-migration/evidence/a11y-ime-checklist.md` §5 |
| N5 能力台账/双语 | `71-capability-ledger.md`（104 行、46/46 工具、降级 8 = 7.7%）、`check-gpui-capability-ledger.mjs`、`check-gpui-i18n.mjs`（2342 键一致 + 1702 静态引用 + 123 动态键）、接入 CI/parity | `check-gpui-parity --release` **20/20** |

## 2. 验证命令与结果

| 命令 | 结果 |
| --- | --- |
| `cd apps/desktop-gpui && cargo fmt --check` | 通过 |
| `cd apps/desktop-gpui && cargo clippy --all-targets -- -D warnings` | 通过 |
| `cd apps/desktop-gpui && cargo test --locked` | **678 passed / 0 failed** ×2（36.77s / 27.83s） |
| `node scripts/check-gpui-parity.mjs --release` | **20/20**（工具 46/46、主题/i18n/catalog/about 生成物一致、能力台账、双语扫描、能力级台账） |
| `node scripts/check-gpui-i18n.mjs` | 通过（zh 2342 / en 2342 键一致、源码静态引用 1702 处全部命中、动态键 123 处） |
| `node scripts/check-gpui-capability-ledger.mjs` | 通过（46/46 工具、104 行、已实现 96 / 降级 8 / 砍掉 0 = 7.7% ≤30%） |
| `node scripts/check-gpui-ledger.mjs --strict` | 通过 |
| `node scripts/check-gpui-tools.mjs` | 46/46 |
| `cargo bench -p qraft-core --bench tool_execute -- --quick` | `gpui_execute_small` **26.5μs**（26.351–27.216μs）≤0.2ms；1MB **36.7ms**（36.642–36.976ms）；10MB **368.4ms**（368.38–368.70ms） |
| `powershell ... gpui-perf.ps1 -Rounds 3 -IdleSeconds 10` | external 807/470/456ms 中位 **470ms**；firstFrame 504/508/491ms 中位 **504ms**；RSS 81.1/79.3/79.3MB 中位 **79.3MB**；空闲 CPU 0/0/0.31% 中位 **0%**（负载 9%→8%，`dist/perf-2026-12-23-gpui.json`） |
| `node scripts/check-gpui-budgets.mjs --exe ... --zip ... --strict` | 通过：exe **71,003,136 B（71.00MB）** ≤90MB；便携 zip **25,245,577 B（25.25MB）** ≤32MB；sha256 `a4f95d66…af425` |

## 2.1 四壳评分刷新

- 独立评分卡：GPUI **83.40 → 90.80**（Tauri 89.00 / GPUI 90.80 / Rune 93.50 / NSH 78.60）；U1 6→10、U3 7→8.5、U4 8.5→9.5、U5 4→7、F2 8→9.5、F3 8.5→9.5、F6 8.5→9.5、P3 9→9.5、P5 9.5→10；报告 `docs/four-shell-comparison-2026-12-23.md`。

## 3. 新增回归用例

- 主题：`theme::tests::preset_palettes_are_distinct_and_tinted`、`theme::tests::all_palettes_meet_wcag_contrast_and_focus_ring_thresholds`、`accent_foreground_uses_wcag_contrast`、`settings_overlay_switches_palette`、`theme_preset_buttons_are_keyboard_operable`
- 编辑器：`logic::lang_service::tests::*`（4）、`completion::tests::semantic_completions_rank_before_word_fallback_and_dedupe`、`hover_markdown_reports_symbol_kind_line_and_fallback`、`editor_language_service_goto_definition_and_diagnostics`
- 富内容：`logic::office_layout::tests::*`（3）、`logic::markdown_ext::tests::*`（4）、`logic::html::tests::*`（5）、`office_word_layout_renders_headings_tables_and_images`、`markdown_front_matter_alerts_and_task_toggle`

## 4. 边界与未变项

- 外部 gate 仍 BLOCKED：Windows Authenticode 签名、macOS 公证、macOS/Linux 真机、NVDA/IME 真机走查。
- 书面降级按 `prd/gpui-migration/71-capability-ledger.md` CAP-01~CAP-08 登记，不伪造完整 WYSIWYG/外部 LSP/PPT 版式。
- 未修改 Tauri 参考壳（冻结）与已发布数据契约。
