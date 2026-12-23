# GPUI 无障碍 / 中文 IME 验证清单

> 状态：**未执行**（需要 Windows 屏幕阅读器与中文输入法真机环境）。
> 目的：把 `prd/gpui-migration/00-master-plan.md` A3 的 a11y/IME 验收项落成可复现步骤；
> 在完成前，GPUI 关于页的「能力边界」与本文均不得声称已通过无障碍验收。

## 1. 环境

| 项 | 要求 |
| --- | --- |
| 系统 | Windows 11 x64（与 release 基线一致） |
| 屏幕阅读器 | NVDA 2024.4+ 或 Windows 讲述人 |
| 输入法 | Microsoft 拼音（中文，全拼/双拼各一轮） |
| 构建 | `cargo build --release`（`apps/desktop-gpui`） |
| 隔离数据 | `QRAFT_APP_IDENTIFIER=cn.wait.qraft.a11y`，避免污染正式 `prefs.json` |

## 2. 屏幕阅读器

| # | 步骤 | 期望 |
| --- | --- | --- |
| A1 | 启动后 Tab 进入侧栏 | 朗读「工具导航」及当前工具名；焦点环可见 |
| A2 | 侧栏上下移动 | 朗读工具名/分类；不重复朗读整页 |
| A3 | 打开设置 → 主题 | 朗读分区名、调色板名称、当前选中态 |
| A4 | 打开关于 → 能力边界 | 朗读分区标题与每张能力卡标题/正文 |
| A5 | 标题栏窗控 | 最小化/最大化/关闭分别朗读 aria label |
| A6 | 关闭浮层 | Esc 只关顶层，焦点回到触发按钮 |

## 3. 中文 IME

| # | 步骤 | 期望 |
| --- | --- | --- |
| I1 | 文本编辑器输入「中文测试」 | 候选窗跟随光标；组合态不上屏、不丢字 |
| I2 | 输入过程中按 Esc | 取消组合，不关闭编辑器/浮层 |
| I3 | 输入后移动光标再输入 | 不重复上屏，不把拼音写进文档 |
| I4 | Markdown 源码区输入中文 | 预览在组合结束后刷新，不逐拼音刷新 |
| I5 | 搜索/命令面板输入中文 | 过滤正常，候选窗不被浮层遮挡 |

## 4. 记录

| 日期 | 构建 | NVDA/讲述人 | IME | 结果 | 问题 |
| --- | --- | --- | --- | --- | --- |
| 待填 | 0.3.8 | — | — | 未执行 | — |

> 通过标准：A1–A6、I1–I5 全部无 P1/P2 问题；问题按 `prd/gpui-migration/42-parity-report.md`
> 的格式登记，修复后重跑本清单。

## 5. 自动化覆盖（2026-12-23 第 60 轮）

以下项目已由无头测试与静态断言覆盖（A 证据）；真机 NVDA/IME 仍待人工执行：

| 项 | 覆盖方式 | 测试 |
| --- | --- | --- |
| 7 档主题 + 4 强调色 WCAG 对比度（正文 ≥7 / 次文本 ≥4.5 / 主按钮 ≥4.5 / 状态色 ≥3 / 焦点环 ≥3） | `theme::tests::all_palettes_meet_wcag_contrast_and_focus_ring_thresholds` | `cargo test --locked theme::tests` |
| 主题预设按钮键盘路径（Enter/Space 激活、方向键/Tab 切换、焦点环 2px 主题色） | `ui::shell::tests::theme_preset_buttons_are_keyboard_operable` | 同上全量 |
| Office Word 版式页 `role=document`、标题 `role=heading` | `ui::shell::tests::office_word_layout_renders_headings_tables_and_images` | 同上全量 |
| 编辑器状态栏诊断徽标 `role=alert` + aria_label | `ui::shell::tests::editor_language_service_goto_definition_and_diagnostics` | 同上全量 |
| Markdown 任务框按钮 `role=button` + aria_label + 键盘/鼠标切换 | `ui::shell::tests::markdown_front_matter_alerts_and_task_toggle` | 同上全量 |
| 设置主题预设 `accessibility_id` / `aria-selected` | `settings_overlay_switches_palette` | 同上全量 |
| 侧栏 `role=navigation` + aria_label「工具导航」、标题栏最小化/最大化/关闭可读名称 | `ui::shell::tests::sidebar_and_titlebar_expose_accessible_names` | 同上全量 |
| Windows 真实 UIA 树自动走查（非 NVDA）：AccessKit → UIAutomationClient，节点/交互可读名称断言 | `scripts/gpui-a11y.ps1`（2026-12-23 第 62 轮 release 重建后：nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True，`dist/gpui-a11y-r62.json`；脚本改为 RootElement 按 PID 重试，规避启动慢时 FromHandle 早于 AccessKit 树就绪） | release 执行 |
| IME 合成长度判定纯函数（`GCS_COMPSTR` 字节长度 >0 视为合成中） | `platform::tests::ime_composition_length_maps_to_active`；真实拼音候选窗与 I1–I5 仍待真机执行 | 同上全量 |
| 系统高对比主题（第 64 轮） | `platform::system_contrast()`（`SPI_GETHIGHCONTRAST` + `GetSysColor`）→ `theme::apply_high_contrast` 覆盖 Theme/legacy tokens；`QRAFT_GPUI_HIGH_CONTRAST=night-sky` 实跑壳体主题断言 | `high_contrast_theme_uses_system_colors_and_meets_wcag`、`high_contrast_system_colors_apply_to_shell`、`contrast_presets_cover_system_palette` |
| IME 组合/提交（第 64 轮） | `replace_and_mark_text_in_range` Preedit 不写查询值 → `replace_text_in_range(None,"你好")` 提交后查询值更新；真实候选窗与 I1–I5 仍待真机执行 | `ui::shell::tests::sidebar_search_commits_ime_composition` |
| 字号/缩放（第 64 轮复核） | 5 档字号 × 5 档字重落到 rem/权重；`font_scale_and_weight_prefs_apply_to_rem_and_weight` 通过 | `cargo test --locked` 690 passed |

> 结论：自动断言通过 ≠ NVDA/IME 真机通过；A1–A6、I1–I5 仍按第 4 节待外部环境执行。
