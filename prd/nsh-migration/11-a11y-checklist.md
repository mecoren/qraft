# NSH 可访问性与输入清单（第 61 轮 N4）

> 适用：`apps/desktop-nsh`（nsh 0.10.1，TSX + `nsh/base` 原语）。
> 机器检验：`scripts/check-nsh-theme.mjs`（WCAG 对比度）与 `App.test.tsx` 的
> `theme palettes cover seven presets and meet wcag contrast thresholds`；
> 外部环境清单（NVDA / 中文 IME 真机）按 BLOCKED 如实登记。

## 已落地的可访问性接线

| 维度 | 实现 | 证据 |
| --- | --- | --- |
| 主题对比度 | 7 套预设色板全部满足：正文 ≥7:1、次文本 ≥4.5:1、主按钮前景 ≥4.5:1、状态色 ≥3:1、焦点环 ≥3:1；自定义强调色实时按对比度自适应主按钮前景与焦点环 | `src/theme.ts` `contrastRatio` / `accessibleForeground` / `accessibleFocusRing`；`src/palettes.ts`；`scripts/check-nsh-theme.mjs` |
| 焦点环 | 所有 `Btn` 变体与侧栏导航 / 分类 / 工具行、标签页、标题栏菜单触发器、设置/关于导航项统一 `focus-visible:ring-2 focus-visible:ring-ring`（`ring` 由主题对比度门禁保证 ≥3:1） | `src/ui.tsx`、`src/sidebar.tsx`、`src/workspace-chrome.tsx`、`src/shell.tsx`、`src/settings-sections.tsx` |
| 角色与名称 | 侧栏 `role="navigation"`；导航行/分类行/工具行 `role="button"` + `accessibilityState selected/expanded`；标签条 `role="tablist"` + 标签 `role="tab"` + `selected`；弹层 `role="dialog"` + 名称（命令面板 / 搜索 / 设置 / 关于 / 检查更新）；标题栏菜单 `role="menubar"` + 触发器 `expanded`；Word 标题 `role="header"`；编辑器诊断 / hover 卡片 `role="status"`；Office 版式区域 `role="region"` | `src/sidebar.tsx`、`src/workspace-chrome.tsx`、`src/overlays.tsx`、`src/shell.tsx`、`src/workspaces/office.tsx`、`src/workspaces/editor.tsx` |
| 键盘路径 | 全局快捷键 27 项 + 标题栏 `Alt+F` / `Alt+V` 打开 File / View 菜单（随后方向键 + Enter 选择）；`Editor` 内建 F12 / Mod-click 转到定义、补全 Up/Down/Enter/Tab/Esc、折叠、多光标；标签条与弹层 Esc 关闭；设置快捷键捕获重绑 | `src/shell.tsx` `registerShortcuts`、`src/workspaces/editor.tsx`、`App.test.tsx` 菜单/补全/设置用例 |
| 字号缩放 | 5 档字号 × 5 档字重落到根令牌（`setFontScale`），编辑器字号 10–24 可调，默认 13 | `src/state.ts`、`src/workspaces/editor.tsx`、`App.test.tsx` |
| 减少动效 | `motionMs()` 跟随「减少动效」开关与系统 `reduceMotion()`，关闭时过渡 0ms | `src/ui.tsx` |
| Word 版式 | 标题 `role="header"` + 完整文本 `accessibilityLabel`；版式区域 `role="region"`；表格单元格可读 | `src/workspaces/office.tsx`、`App.test.tsx` |
| 编辑器语言服务 | 诊断计数徽标 `role="status"` + `accessibilityLabel`；hover 卡片 `role="status"`；粘性作用域条 `accessibilityLabel` | `src/workspaces/editor.tsx`、`src/workspaces/editor-language.ts` |
| Windows UIA 树走查（非 NVDA） | NSH Windows runtime 暴露真实 UIA 树；标题栏菜单（应用菜单）、侧栏（主导航 / 所有工具 / 文本编辑器 / 设置 / 关于）与全部交互控件可读名称，未命名交互控件 0 | `scripts/nsh-a11y.ps1`（第 62 轮 release：nodes=82 / interactive=52 / unnamedInteractive=0 / passed=True，`dist/nsh-a11y-r62.json`） |

## 自动断言（本机 A 证据）

- `node scripts/check-nsh-theme.mjs`：7 套预设（obsidian / deep-sea / twilight / emerald-night /
  nord / sepia / daylight）35 项语义 token、正文/次文本/主按钮/状态色/焦点环全部通过。
- `theme palettes cover seven presets and meet wcag contrast thresholds`（`nsh test`）：
  运行时 `paletteTokens()` 对每套预设断言 ≥7 / ≥4.5 / ≥4.5 / ≥3 / ≥3；System 亮/暗分别落到
  Daylight / Obsidian；高亮自定义强调色 `#FFFF00` 在亮底上自动混暗焦点环并选择深墨色前景。
- 键盘路径回归：`titlebar menus open from keyboard and expose accessible items`、
  `settings palette presets and virtualized history list work`、`editor workspace wires diagnostics
  badge, sticky scope and minimap` 等 `nsh test` 用例。
- 真实 Windows UIA 树自动走查：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r62.json`
  → **nodes=82 / interactive=52 / unnamedInteractive=0 / passed=True**（`ControlType.Window | Qraft | NshWindow` 下
  `MenuBar 应用菜单`、`Group 主导航`、`Button 所有工具 / 文本编辑器 / 设置 / 关于` 等名称可读）；
  与 GPUI `scripts/gpui-a11y.ps1`、Rune `scripts/rune-a11y.ps1` 同口径。

## 外部环境清单（BLOCKED，本机无读屏/多输入法真机）

| 项 | 状态 | 原因 / 复验步骤 |
| --- | --- | --- |
| NVDA 屏幕阅读器走查（NSH） | BLOCKED | 需要 Windows 交互桌面 + NVDA 运行环境；清单：欢迎页 / 侧栏导航 / 命令面板 / 设置 / 关于 / 编辑器诊断徽标 / Office 版式标题 / 弹层关闭焦点归还。执行后把录屏与结论回填本文件与 `docs/three-shell-external-validation.md` |
| 中文 IME 走查（NSH / 微软拼音输入法） | BLOCKED | 需要真实输入法环境；清单：编辑器/搜索框/设置输入框组合输入、上屏、Esc 取消、快捷键不误触；验证后更新外部验证表 |
| 高对比系统主题 | 部分 | 主题 token 对比度已自动断言；Windows 强制高对比色（HC Black/White）需真机人工确认系统配色是否覆盖应用主题 |

外部验证门禁：`node scripts/check-three-shell-external.mjs` 保持 `nvda-nsh` / `ime-nsh` 为 BLOCKED，
未写成已通过。

## 第 64 轮自动化补充（2026-12-23）

- 系统高对比：`ext/qraft-native/src/platform.rs` 新增 `systemContrast()`（Windows `SPI_GETHIGHCONTRAST` + `GetSysColor`，支持 `QRAFT_NSH_HIGH_CONTRAST=night-sky` 预设）；`src/theme.ts` `highContrastTokens` 映射全部语义 token 并在 `applyThemeTokens` 同时覆盖 light/dark；`App.test.tsx` 的 `high contrast tokens follow system colors and meet wcag thresholds` 与强制高对比根背景用例通过。
- IME 组合/提交：`App.test.tsx` `sidebar search commits IME composition and stays focused` 通过（`app.compose` Preedit 不写查询值 → Enter 提交「你好」并保持焦点）。
- 缩放：5 档字号/字重与 `setFontScale` 回归仍在 `nsh test` 326 全量中通过。
- 结论：本地自动化 A 证据补齐；NVDA 与真实 Microsoft 拼音真机走查仍为外部 BLOCKED（外部验证表状态不变）。
