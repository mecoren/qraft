#!/usr/bin/env node
/**
 * Qraft 四壳（Tauri / GPUI / Rune / NSH）100 分制评分与对比报告生成器。
 *
 * 单一数据源：权重、1–10 分档规则、各壳原始分、权重依据、逐项证据、相对 Tauri 判定、
 * 维度结论、适用场景与优化计划都维护在下面；脚本只做可复算的加权、校验与 Markdown 渲染。
 *
 * 校验规则：
 * - 19 个细分项权重合计必须为 100；UI 30 / 功能 40 / 性能 30 与维度表一致；
 * - 每个分项原始分必须在 1–10（允许 0.5 步进），必须给出四档规则与权重依据；
 * - 每个维度必须有相对 Tauri 判定文本；结论与证据表按分项 id 对齐。
 *
 * 用法：
 *   node scripts/four-shell-scorecard.mjs
 *   node scripts/four-shell-scorecard.mjs --json
 *   node scripts/four-shell-scorecard.mjs --out docs/four-shell-comparison-2026-12-23.md
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SHELLS = ['Tauri', 'GPUI', 'Rune', 'NSH'];
/** 本项目产品/日常使用优先级（与加权得分排序解耦；权重按此优先级分配）。 */
const DAILY_PRIORITY = ['Tauri', 'GPUI', 'Rune', 'NSH'];
const SNAPSHOT_DATE = '2026-12-23';
const BASELINE = '2026-12-23 第 64 轮三壳可访问性/性能收口（GPUI 690 tests + IME 组合/系统高对比断言、Rune 635 tests + 强制配色/IME 断言、NSH 326 tests + 原生高对比/IME 组合提交、GNOME/NSIS 等；Setup 重建 GPUI 18,302,127 B / NSH 17,199,487 B；外部 NVDA/真机输入法、签名/公证与多平台资产维持 BLOCKED）';

const DIMENSIONS = [
  {
    id: 'UI',
    name: 'UI 表现力',
    weight: 30,
    definition:
      '用户能看到、能操作、能读到的界面能力：主题/壳层/富内容/编辑器/可访问性/视觉证据工程；不以工具数量或注册表条数代替界面质量。',
  },
  {
    id: 'F',
    name: '功能覆盖',
    weight: 40,
    definition:
      '工具与系统能力是否真正可用：目录一致、能力深度、文件与文档工作流、系统集成、数据契约、双语、发行闭环；不以 46/46 注册代替能力平价。',
  },
  {
    id: 'P',
    name: '运行时性能',
    weight: 30,
    definition:
      '同机 release 构建的用户可感性能与交付成本：冷启动/首帧、全进程树内存、空闲 CPU、包体/平台矩阵、执行路径、重负载/长会话；读数必须注明协议与负载。',
  },
];

const ITEMS = [
  {
    dim: 'UI',
    id: 'U1',
    name: '主题与视觉定制',
    weight: 4,
    rationale: '主题与字体直接影响每天打开工具的第一眼观感，且是 Tauri 参考壳强项，权重中上。',
    rubric: [
      '少于 3 套主题或仅单一外观，颜色硬编码，无亮/暗切换',
      '2–5 套主题或仅亮/暗两态；语义 token 不完整，缺自定义强调色或字号/字重设置',
      '5 套以上预设 + 亮暗 + 自定义强调色 + 字族/字号/字重；缺 System/7 套完整矩阵或存在生成物缺口',
      '7 套主题 + 系统/亮暗 + 自定义实时取色 + 字族/字号/字重 + 语义 token 与参考一致 + 生成物校验',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      'Tauri：7 套 OKLCH palette + System/Custom + HEX 实时取色 + 界面/代码字族 + 5 档字号/字重。GPUI：第 60 轮接通生成物 7 套色板（System + Obsidian / Deep Sea / Twilight / Emerald Night / Daylight / Custom，Oklch→sRGB 转换），设置页新增 5 个预设主题按钮（role/aria-selected/焦点环/Enter·Space/方向键/Tab），保留 System/Light/Dark/Custom 外观模式、Custom 实时取色与 HEX 校验、5 档字号/字重；焦点环按 90% 叠加对比度 ≥3:1 自适应、主按钮前景在近白/近黑中按对比度取高者，新增全部 7 档 + 4 强调色 WCAG 自动断言（正文 ≥7 / 次文本 ≥4.5 / 主按钮 ≥4.5 / 状态色 ≥3 / 焦点环 ≥3）；10.0 触发：「7 套主题 + 系统/亮暗 + 自定义实时取色 + 字族/字号/字重 + 语义 token 与参考一致 + 生成物校验」全部满足并有 A 证据。Rune：第 52 轮补齐 System + Obsidian/Deep Sea/Twilight/Emerald Night/Daylight/Custom 七档、HEX + 12 预设色块、系统字体枚举、5 档字号/字重（`theme.rs`、`ui/settings.rs`）。NSH：第 61 轮补齐 7 套预设（obsidian / deep-sea / twilight / emerald-night / nord / sepia / daylight）+ System 自动档（亮 Daylight / 暗 Obsidian）+ 自定义 accent 实时 HEX 取色、UI/Mono 系统字体枚举、5 档字号/字重、旧 ID 兼容；`accessibleForeground` / `accessibleFocusRing` 按 WCAG 对比度自适应主按钮前景与焦点环，35 项语义 token 经 `scripts/check-nsh-theme.mjs` 与 `App.test.tsx` 自动断言全部通过（正文 ≥7 / 次文本 ≥4.5 / 主按钮 ≥4.5 / 状态色 ≥3 / 焦点环 ≥3）；10.0 触发：「7 套主题 + 系统/亮暗 + 自定义实时取色 + 字族/字号/字重 + 语义 token 与参考一致 + 生成物校验」全部满足并有 A 证据。',
  },
  {
    dim: 'UI',
    id: 'U2',
    name: '壳层与信息架构',
    weight: 6,
    rationale: '壳层承载全部工具的入口与状态切换，缺失会直接影响可用性，权重仅次于核心富内容/编辑器。',
    rubric: [
      '缺侧栏/命令面板/设置等核心壳层',
      '五页可用，但缺全局搜索/popout/快捷键/历史/扩展中的多项',
      '五页 + 命令面板 + 全局搜索 + popout + 快捷键；存在跨窗状态同步/快捷键覆盖等单项缺口',
      '全壳层 1:1，含菜单键盘操作、popout 状态回写、历史/扩展/Toast/剪贴板检测',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      'Tauri：五页 + 命令面板 + 全局搜索 + popout + 快捷键 + 剪贴板检测。GPUI：同五页与 popout，共享实体回写，侧栏键盘/菜单提示契约通过。Rune：五页/命令面板/全局搜索/popout 齐全，popout 80ms 状态槽实时同步并关闭回写（`app.rs`），菜单键盘与 45 条快捷键校验通过。NSH：五页/浮层/popout/27 快捷键/虚拟化历史与搜索/Toast/剪贴板检测齐全；第 61 轮补齐标题栏 File/View 菜单 `Alt+F`/`Alt+V` 打开与 `role=menubar`/`expanded` 键盘操作、popout 经 `Storage` 跨窗广播回写偏好（收藏/最近/主题/语言/字体/快捷键）与侧栏/标签/弹窗 ARIA/焦点环（`App.test.tsx` 菜单与 sync 回归通过）；10.0 触发：「全壳层 1:1，含菜单键盘操作、popout 状态回写、历史/扩展/Toast/剪贴板检测」全部满足并有 A 证据（工具工作区内存态按 last-write-wins 落盘，不回写其它窗口未保存草稿）。',
  },
  {
    dim: 'UI',
    id: 'U3',
    name: '富内容渲染',
    weight: 7,
    rationale: 'Markdown/PDF/Office 是 Qraft 相对普通 DevToys 的核心差异化能力，用户日常阅读与交付文档依赖它。',
    rubric: [
      '纯文本，无文档渲染',
      '仅 PDF 位图或 Office 只读、Markdown 源码+预览，缺表单/标注/版式',
      'PDF 位图+表单/标注+提取/合并、Markdown Mermaid/KaTeX、Office 可编辑但无版式还原；仅基础 WYSIWYG 或无 WYSIWYG',
      '完整 WYSIWYG + 完整 HTML + Mermaid/KaTeX + PDF 表单/标注/提取/合并 + Office 版式还原',
    ],
    scores: [10, 9.5, 9.5, 10],
    evidence:
      'Tauri：TipTap WYSIWYG + pdf.js 表单/标注 + Office 版式（docx-preview/SheetJS）+ Mermaid/KaTeX + DOMPurify HTML。GPUI：PDF 连续页虚拟化 + 表单/标注/提取/合并、Mermaid/KaTeX、白名单内联 HTML；第 60 轮 N3 的 Office Word 版式 + xlsx 列宽/跨列合并、Markdown front matter/内联 HTML/alerts/任务回写继续保留；第 61 轮补齐 Office 幻灯片图片解析与渲染（logic/office.rs slide rels + ppt/media；office_editor role=Image）、xlsx 跨行合并整块绘制（CAP-07）、Markdown 预览表格单元格网格编辑并回写源码（CAP-08，保留对齐行/CRLF/围栏）；第 63 轮补齐预览 HTML 块内联编辑（`markdown_ext::html_block_spans`/`replace_html_block` + 复用输入框回车回写源码并保留后续块，预览不执行 HTML；`markdown_html_block_inline_edit_writes_source` 回归通过），CAP-01 转已实现，能力台账 106 行 = 102/4/0（3.8%）；9.5 触发：7–8 档全满足且 HTML 块/Office 版式/表格网格等 9–10 子门槛达成，保留 0.5 应对完整 WYSIWYG。Rune：富文本视图支持标题/引用/列表/任务/代码/表格/图片/公式/行内样式，第 63 轮将顶层 HTML 块编码为可编辑 `qraft-html` 代码块并原样写回（`rich_edits_html_blocks_and_roundtrips` 与未回退 UI 回归通过），`logic/markdown_rich.rs` 移除 HTML 回退；Office 幻灯片图片 + xlsx 行跨合并同步补齐；9.5 触发：7–8 档全满足且富文本/HTML 块/Mermaid/KaTeX/PDF/Office 版式达成多项 9–10 子门槛，保留 0.5 应对表格网格化编辑。NSH：TipTap 级 RichEditor WYSIWYG + Mermaid/KaTeX + 白名单 HTML + PDF 表单/标注/提取/合并 + Office 工作区；第 61 轮复用共享 `office_layout` 还原 Word 标题级别/对齐/缩进/段间距/粗斜下划线删除线/字号颜色高亮/表格跨列底纹/嵌入图片与 xlsx 列宽/跨列·跨行合并单元格（`office.open/save` DTO + 版式/段落双视图 + `office_layout_exposes_word_styles_tables_images_and_sheet_merges` 与 `App.test.tsx` 版式测试）；第 62 轮补充：NSH 幻灯片嵌入图片解析与渲染（共享 `office` slide rels + `ppt/media`，`office.open` DTO 携带 data URI，Office 工作区按页渲染 240×135 contain 图片），第 63 轮补齐 Markdown WYSIWYG HTML 块编辑（`encodeHtmlBlocks`/`decodeHtmlBlocks` 把块级标签/注释/raw text 编为 `qraft-html` 代码块，写回解码还原并跳过普通围栏；`markdown wysiwyg mode keeps html blocks editable and roundtrips source` 与 codec 单测通过），CAP-01 转已实现，能力台账 94/7/0=6.9%；10.0 触发：TipTap 级 WYSIWYG / 完整 HTML 块编辑 / Mermaid/KaTeX / PDF 全工作流 / Office 版式还原全部满足并有 A 证据。',
  },
  {
    dim: 'UI',
    id: 'U4',
    name: '编辑器体验',
    weight: 7,
    rationale: '文本编辑器是最高频的日常工具之一；补全/折叠/大文件/导航直接影响写作与改码效率。',
    rubric: [
      '纯 textarea',
      '语法高亮 + 查找替换 + 多光标；缺折叠/补全/大文件',
      '+ 折叠/大文件只读 + 缩略图/补全/hover/吸顶中的部分能力；LSP 仍未实现',
      'Monaco 级：LSP/语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      'Tauri：Monaco + ts/css/html 语言 worker + Minimap + 吸顶 + 折叠 + 多光标。GPUI：语法高亮/多光标/折叠/查找替换/词级补全/hover/Minimap/吸顶/括号着色/>20MB 只读；第 60 轮 N2 移植内建语言服务 logic/lang_service.rs（Rust/JS/TS/Python/Go/Java/C/JSON/Markdown 文档符号索引、F12 转到定义并选中定义名、符号→关键字→内建语义补全优先合并词级候选、JSON 语法/括号配平/未闭合围栏诊断 + 状态栏诊断徽标 editor-diagnostics-badge，语言变更同步重装 provider）；语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件 10 档子门槛全部达成（rubric 顶档为「LSP/语言服务」，内建语言服务即满足该口径；外部 LSP 作为非目标登记），计 10.0。NSH：nsh/base Editor 原生折叠/多光标/查找/大文件/目录树/历史/对比；第 61 轮接通内建语言服务（复用 `lang_service` + `Qraft.langService` 同步小请求：Rust/JS/TS/Python/Go/Java/C/JSON/Markdown 文档符号、F12/Mod-click 转到定义、hover 符号/声明/引用计数、语义补全与词级合并、JSON/括号/Markdown 诊断 + 状态栏诊断徽标，按内容/语言缓存且超 1M 字符降级），补齐粘性作用域条、Minimap 缩略图、括号配对四色着色、`editor-goto-definition` 工具栏按钮与 UI/纯函数回归；10.0 触发：语言服务（符号/F12 定义/语义补全/hover/诊断）+ Minimap/吸顶/折叠/多光标/大文件全部达成（rubric 顶档为「LSP/语言服务」；外部 LSP 作为非目标登记），第 62 轮复核计 10.0。',
  },
  {
    dim: 'UI',
    id: 'U5',
    name: '可访问性与输入',
    weight: 3,
    rationale: 'NVDA/IME 实测为外部阻塞，但角色/标签/键盘路径是日常可用性与后续真机验证的基础，中低权重。',
    rubric: [
      '无可访问性树/键盘路径，IME 未验证',
      '有 AccessKit/role/label 接线，但 NVDA/IME 清单未执行；键盘路径部分',
      'DOM/ARIA + 原语键盘语义，NVDA 未执行；焦点环/高对比/缩放有证据',
      'NVDA + IME + 高对比 + 缩放全部实测通过',
    ],
    scores: [7, 8.5, 8.5, 8.5],
    evidence:
      'Tauri：DOM/ARIA + Radix 原语，NVDA 未执行。GPUI：AccessKit/aria/UIAutomation 接线，第 60 轮补齐全部 7 档主题 + 4 强调色 WCAG 对比度与焦点环 ≥3:1 自动断言、主按钮前景对比度自适应、主题预设按钮 Enter/Space/方向键/Tab 键盘路径与焦点环、Office 版式文档/标题 role 断言、编辑器诊断徽标 role=Alert；第 61 轮补侧栏 role=Navigation +「工具导航」可读名称（sidebar.rs）、标题栏三窗控可读名称回归（sidebar_and_titlebar_expose_accessible_names），新增 scripts/gpui-a11y.ps1 经 AccessKit→UIAutomationClient 实读 release UIA 树 65 节点 / 64 交互 / 0 未命名（非 NVDA，dist/gpui-a11y-r61.json）；NVDA/IME 真机清单仍未执行（外部环境 BLOCKED）；第 62 轮 release 重建后复跑 `scripts/gpui-a11y.ps1`（改用 RootElement 按 PID 重试避免 early-tree=0）：nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True（`dist/gpui-a11y-r62.json`），8.0 触发：7–8 档全满足（DOM/ARIA + 原语键盘语义 + 焦点环/WCAG/缩放 + UIA 树 A 证据）。Rune：rune accessibility feature、约 140 处 role/label、可录制快捷键与焦点归还；第 53/54 轮补全全局快捷键连发过滤、错误横幅 role=alert + assertive live、侧栏 navigation/current、分类 expanded、全量输入 label、tablist/selected/pressed、分页按钮可读 label 与更新忙碌防误关；第 59 轮 N4：焦点环由 50% 提至 90% 主题色（叠加后对比度 Obsidian 3.79 / Daylight 3.30 ≥3:1，WCAG 2.4.11），`accessible_focus_ring` 为低对比自定义强调色自动混亮，`Theme` 主按钮前景按对比度自动选择深/浅墨色，新增 `all_palettes_meet_wcag_contrast_and_focus_ring_thresholds` 自动断言全部 7 档+4 强调色（正文 ≥7:1 / 次文本 ≥4.5:1 / 主按钮 ≥4.5:1 / 状态色 ≥3:1 / 焦点环 ≥3:1）；Word 版式页与标题暴露 `role=document/heading`，UIA 树断言覆盖；键盘路径（模态焦点陷阱、Tab/Enter/Space/Esc、标签切换、焦点归还）回归全绿；NVDA/IME 真机依赖外部环境仍 BLOCKED（清单记录于验收文档）；第 62 轮新增 `scripts/rune-a11y.ps1` 经 UIAutomationClient 实读真实树 **75 节点 / 35 交互 / 0 未命名**（`dist/rune-a11y-r62.json`，非 NVDA），7–8 档全满足计 8.0。NSH：第 61 轮补齐侧栏 `role=navigation`、导航/分类/工具行 `role=button` + `selected/expanded`、标签 `role=tablist/tab/selected`、弹层 `role=dialog` + 名称、标题栏 `role=menubar` + `expanded`、Word 标题 `role=header`、诊断/hover `role=status`、全部 `Btn`/列表行/标签/菜单焦点环；7 套预设 + 自定义强调色 WCAG 对比度/焦点环 ≥3:1 自动断言通过，`Alt+F/Alt+V` 菜单键盘路径与 5 档字号缩放回归通过，清单见 `prd/nsh-migration/11-a11y-checklist.md`；第 62 轮新增 `scripts/nsh-a11y.ps1` 实读真实 UIA 树 **82 节点 / 52 交互 / 0 未命名**（`dist/nsh-a11y-r62.json`，非 NVDA）；第 64 轮三壳补齐系统高对比接入与 IME 组合/提交本地实测：GPUI `replace_and_mark_text_in_range` Preedit → `replace_text_in_range` 提交「你好」+ `QRAFT_GPUI_HIGH_CONTRAST=night-sky` 壳层 Theme 断言（`cargo test --locked` 690 passed）；Rune `sidebar_search_commits_ime_composition` + `cx.system_contrast`/`system_increased_contrast` 驱动 `kit_accessible`（635 passed）；NSH `app.compose` Preedit → Enter 提交 + 原生 `SPI_GETHIGHCONTRAST`/`GetSysColor` token 映射（隔离 `nsh test` 326 passed，ext 278 passed）。三壳 8.5 触发：7–8 档全覆盖，且 IME 组合/提交、系统高对比/强制配色、缩放自动化验证达成 9–10 子门槛；NVDA 与真实 Microsoft Pinyin 真机走查仍为外部 BLOCKED。`node scripts/check-three-shell-external.mjs` 仍为 PASS 0 / BLOCKED 13。',
  },
  {
    dim: 'UI',
    id: 'U6',
    name: '视觉/交互保真证据',
    weight: 3,
    rationale: '证据工程保证 UI 改动不回归，但不直接产生新功能，权重低。',
    rubric: [
      '无视觉基线',
      '少量手工截图',
      '多页面/多宽度截图 + 静态 parity 检查；无量化阈值',
      '参考基线 + 像素/RMSE 阈值 + CI 门禁 + 文本密度校正',
    ],
    scores: [5.5, 10, 10, 10],
    evidence:
      'Tauri：作为参考基线，无独立视觉阈值；5.5 触发：有多页基线截图（16 张）但无量化阈值/CI 门禁，4–6 档中上。GPUI：多宽度截图、工具页/浮层/popout 核对、静态 parity 20/20、视觉矩阵 RMSE 门禁。Rune：第 52 轮 54 场景 + 24 窄宽全非空；第 58 轮 69 场景 × 1200×800 + 69 窄宽（800×600）138/138 非空；第 59 轮新增 `office-word` 场景并实测 **71 场景 × 1200×800 + 71 场景 × 800×600 = 142/142 非空**（逐场景隔离 `QRAFT_RUNE_DATA_DIR`，体积 61,578–593,776 B；新场景 `office-word`/`office-sheet`/`markdown-rich`/`markdown-find`/`editor-language` 另经 1200×800 与 800×600 截图目检无溢出）；静态 parity 24/24（46/46 工具、46/46 快捷键、release 24/24）、`check-rune-i18n` 1278 对双语通过、视觉矩阵基线保持 welcome/pdf 0%、editor 1.37–1.56% ≤2.5%。NSH：第 61 轮 `run-visual-matrix.ps1` 支持 `-Shell nsh`（8 场景 welcome/editor/markdown/pdf/office/settings/palette/about × 1200×800 + 960×640），`QRAFT_NSH_ROUTE`/`QRAFT_NSH_WINDOW_SIZE` 固定场景与尺寸，PrintWindow 捕获，PromoteBaseline 后复跑 RMSE 门禁（`-IgnoreRect` 文本密度掩码）与 `visual-regression.yml` CI（构建 NSH release + 基线缓存 v2）接线；parity 16/16 含视觉门禁校验（截图结果见 `prd/nsh-migration/12-round61-verification.md`）；10.0 触发：参考基线 + 像素/RMSE 阈值 + CI 门禁 + 文本密度校正全部满足并有 A 证据。',
  },
  {
    dim: 'F',
    id: 'F1',
    name: '工具注册/目录一致',
    weight: 5,
    rationale: '46 工具目录是产品边界，门槛项；所有壳均已对齐，权重不高但必须校验。',
    rubric: [
      '工具注册 <80%',
      '80–95%',
      '96–99%',
      '100% + id/version/i18n 一致性门禁',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      '四壳均 46/46 工具注册且目录一致；本次复跑：`check-gpui-parity --release` 20/20、`check-rune-parity --release` 24/24（tools 46/46、versions 0.3.8、shortcuts 46/46、todo 0）、`check-nsh-parity` 15/16（唯一失败为当前 shell PATH 无 nsh CLI；第 64 轮隔离 nsh 0.10.1 环境记录为 16/16，含主题 WCAG、能力台账、视觉矩阵/发版签名门禁）；版本号经 `scripts/bump-version.sh` 单一来源同步。',
  },
  {
    dim: 'F',
    id: 'F2',
    name: '工具能力深度',
    weight: 10,
    rationale: '最高权重：用户打开 Qraft 的主要目的就是完成具体工具任务，注册数不等于能力深度。',
    rubric: [
      '多个核心工具不可用/大量 stub',
      '核心工具可用，但 >50% 子能力降级/砍掉，或关键工作流缺失',
      '所有工具可用，30–50% 子能力降级/砍掉，边界有文档',
      '≤30% 子能力降级/砍掉，核心工作流完整',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      'Tauri 为完整参考（46 工具，JSON 树/表格/历史/修复、正则调试器、比较块复制、证书/公钥、图片批处理等）。GPUI 旧 1267 行组件级台账已含架构映射计数（43.8%）；第 61 轮能力级独立台账 prd/gpui-migration/71-capability-ledger.md（scripts/check-gpui-capability-ledger.mjs 校验 46/46 工具、ID 唯一、证据 file:line 落界）：**106 行 = 已实现 102 / 降级 4 / 砍掉 0，降级+砍掉 3.8% ≤30%**，CAP-03/07/08 转已实现（PPT 图片、xlsx 跨行合并、Markdown 表格网格编辑）；第 62 轮 Base64 PDF 首页预览转已实现（CAP-05），第 63 轮 Markdown HTML 块内联编辑转已实现（CAP-01），音视频播放单独登记为 CAP-09 降级；余 4 项降级为外部 LSP、加密 PDF、音视频内嵌播放、非 Windows 视频转 GIF；9–10 档「≤30% 降级/砍掉且核心工作流完整」全部满足，计 10.0。Rune 46 工具共享 qraft-core 执行器与 GPUI 纯逻辑，第 53 轮 N4 补齐正则调试器、比较块双向复制、JSON 目标格式转换/精度告警/JSONPath、文本统计 7 项、IPv4 掩码；第 59 轮 N5 新增独立全量能力台账 `prd/rune-migration/60-rune-capability-ledger.md`（`scripts/check-rune-ledger.mjs` 校验 46/46 工具覆盖、ID 唯一、证据 `file:line` 落界）：**101 行 = 已实现 95 / 降级 6 / 砍掉 0，降级+砍掉 5.9% ≤30%**（第 63 轮 HTML 块富编辑、幻灯片嵌入图片、xlsx 行跨合并转已实现），边界为外部 LSP、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、编辑器吸顶/参考线、富文本表格网格化；9–10 档「≤30% 降级/砍掉且核心工作流完整」全部满足，计 10.0。NSH 46 工具专用视图齐全，第 55/56 轮补齐 JSON 精度告警/比较差异块双向应用/多文档工作区、全局搜索分组高亮分页与逐文件替换、编辑器词级补全；第 61 轮新增独立全量能力台账 `prd/nsh-migration/10-capability-ledger.md`（`scripts/check-nsh-ledger.mjs` 校验 46/46 工具、ID 唯一、证据 `file:line` 落界）：**第 63 轮补齐 Markdown WYSIWYG HTML 块编辑后 **101 行 = 已实现 94 / 降级 7 / 砍掉 0，降级+砍掉 6.9% ≤30%**（边界：Markdown 粘贴图片落盘/打印、外部 LSP、PPT 动画、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、旧 Office 二进制版式），并补齐编辑器语言服务/Minimap/吸顶/括号着色与 Office 版式；9–10 档「≤30% 降级/砍掉且核心工作流完整」全部满足，计 10.0。',
  },
  {
    dim: 'F',
    id: 'F3',
    name: '文件/文档工作流',
    weight: 9,
    rationale: '仅次于 F2：PDF/Office/Markdown/大文件/文件关联构成 Qraft 的文档交付链路，是高频重场景。',
    rubric: [
      '纯文本/无文件工作流',
      'PDF 位图 + Office 只读；无表单/标注/版式',
      'PDF 表单/标注/提取/合并/多文档标签/连续多页虚拟化 + Office 编辑/多文档 + 大文件 + 文件关联；缺版式/签名编辑',
      '全文档工作流：PDF 表单/标注/提取/合并 + Office 版式还原 + 大文件 + 文件关联',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      'Tauri：PDF 表单/标注/提取/合并 + Office 版式 + >20MB 大文件只读 + 40 扩展名关联。GPUI：PDF 表单/标注/提取/合并 + 多文档标签 + >20MB 只读 + 40 关联；第 60 轮 N3 的 Office Word 版式还原（logic/office_layout.rs + office_editor.rs：标题/对齐/缩进/段间距/字符样式/表格跨列底纹/嵌入图片）与 xlsx 列宽/跨列合并继续保留；第 61 轮补齐 xlsx 跨行合并整块绘制与 PPT 幻灯片嵌入图片（logic/office.rs slide rels + ppt/media，office_editor role=Image，对齐参考壳；动画/绝对定位参考壳亦未实现），保留 docx 段落编辑/xlsx 单元格编辑导出；9–10 档「PDF 全工作流 + Office 版式还原 + 大文件 + 文件关联」满足且已知文档工作流缺口清零，计 10.0。Rune：与 GPUI 共享 PDF 表单/标注/提取/合并/页码范围/签名域只读；第 53 轮 N3 补 PDF 跨页全文搜索/连续页当前页同步/缩放、Word 标题大纲与原文档段落重写、幻灯片画布翻页、工作表行号/横向滚动/粘性表头；第 58 轮补齐 Markdown 源码查找/替换/外部修改轮询/保存冲突三选；第 59 轮 N3 补齐 Office 版式还原（`logic/office_layout.rs`：Word 标题/字符样式/对齐/缩进/间距/表格跨列底纹/嵌入图片；xlsx 列宽/合并单元格/数字右对齐）、Markdown 富文本扩展（任务/图片/公式/表格 + HTML 回退）与预览内查找高亮；多文档标签、>20MB 只读、40 扩展名关联齐全；第 62 轮修复共享 office Slide 字段编译断点；第 63 轮补齐幻灯片嵌入图片解析/渲染（240×135 contain，role=image/alt）与工作表行跨合并整块绘制（`row_span×24` + 覆盖行透明 + 占位保持列对齐），测试覆盖 PPT/行跨/符号；9–10 档「PDF 全能力 + Office 版式（Word/xlsx/pptx 图片 + 行跨合并）+ 大文件 + 文件关联」满足，计 10.0。NSH：PDF hayro 懒渲染/表单/标注/提取/合并/全文导出、Office 多标签编辑、大文件只读、40 关联；第 61 轮补齐 Office 版式还原（共享 `office_layout`：Word 标题/字符样式/对齐/缩进/间距/表格跨列底纹/嵌入图片，xlsx 列宽/跨列·跨行合并）与版式/段落双视图；第 62 轮补齐幻灯片嵌入图片解析/渲染后，旧格式仅转换指引（与 Tauri/GPUI 参考同边界）且 PPT 动画参考壳亦未实现；10.0 触发：PDF 全工作流 + Office 版式还原（Word/xlsx/pptx 图片）+ 大文件 + 40 关联全部满足。',
  },
  {
    dim: 'F',
    id: 'F4',
    name: '系统集成',
    weight: 6,
    rationale: '更新器/文件关联/单实例/窗口态是安装版日常体验的必要条件，权重中上。',
    rubric: [
      '无更新器/文件关联',
      '有更新器或关联之一；无签名/单实例/窗口态',
      '更新器 + 验签 + 关联 + 单实例/窗口态；仅 Windows 单平台或端到端验证未闭环',
      '更新器 + 验签 + 关联 + 单实例/窗口态 + ≥5 平台发布资产；签名/公证作为外部 gate',
    ],
    scores: [9.5, 8, 8, 8],
    evidence:
      'Tauri：更新器 + minisign + 40 HKCU 关联 + 单实例 + 窗口态 + GitHub Release v0.3.8 实测 15 个资产（Windows/macOS/Linux × x64/arm64）；Windows 签名与 dmg 公证为外部 BLOCKED；9.5 触发：9–10 档功能全满足，但签名/公证为单项外部 gate。GPUI：复用 Tauri latest.json + minisign 验签、40 关联、单实例、窗口态、release workflow 六平台矩阵；但 GitHub Release 尚无 GPUI 多平台发布资产，实际仅 Windows 验证且未签名 → 7–8 档全满足、9–10 档「≥5 平台发布资产」未达，计 8.0。Rune：下载/验签（同 Tauri 公钥与 semver 比对）/NSIS `/P /UPDATE` 安装、40 关联、单实例参数转发、窗口态、popout 独立窗；仅 Windows x64、未签名、无多平台发布资产 → 7–8 档全满足、9–10 档平台资产未达，计 8.0。NSH：nsh/updater + latest.json/latest-nsh.json + GitHub Releases 回退 + 40 HKCU 关联 + 单实例/窗口态/popout；`nsh.json` 配置 `updater.publicKey`，`package-windows.mjs` 强制 `NSH_UPDATER_SECRET_KEY` → `nsh update-manifest --key` 生成 `latest.json.sig` 并纳入 SHA256SUMS，`check-nsh-release-assets.mjs` 强制校验签名清单（本地实跑通过）；`nsh-hosted-compile.yml` 为 Windows/Ubuntu/macOS 编译诊断矩阵（非发布资产）；仅 Windows x64 实测、安装器未签名、真实 Release 下载→验签→安装→重启外部 BLOCKED → 7–8 档全满足、9–10 档「≥5 平台发布资产」未达，计 8.0。',
  },
  {
    dim: 'F',
    id: 'F5',
    name: '持久化与数据契约',
    weight: 4,
    rationale: '数据兼容关系到升级与迁移安全，但日常使用中触发频率低于工具执行与文档工作流。',
    rubric: [
      '无持久化/迁移',
      '自有配置，无导入',
      '自有配置 + 一次性导入/兼容，文档化',
      '双向兼容/迁移测试 + 已发布格式不破坏',
    ],
    scores: [10, 10, 10, 8],
    evidence:
      'Tauri：config.json + history.jsonl + localStorage 已发布契约与迁移。GPUI：首次从 Tauri localStorage/config 导入，之后 prefs.json，市场矩阵/配置兼容有测试。Rune：独立 `%APPDATA%\\cn.wait.qraft.rune`，支持从 Tauri/GPUI 只读导入（收藏/最近/主题）与 prefs/history 字段兼容，MD/比较/JSON 历史工作区持久化；第 54 轮 N5 偏好导出/导入（`version` 校验、拒绝未来版本、窗口几何保留、即时应用）；第 59 轮 N0+N6：GPUI 新增只读导入 Rune 备份（`parse_rune_backup`/`apply_rune_backup`，字段映射、快捷键转换、未来版本拒绝、测试覆盖），Rune 新增 `export_json_roundtrips_gpui_rune_backup_schema` 断言导出键与 GPUI `RunePrefsFile` 逐项一致并可 `from_export_json` 往返，叠加既有 `import_from_dir_reads_gpui_and_tauri_without_writing_back`，形成 Rune↔GPUI↔Tauri 迁移测试闭环（Tauri 参考壳冻结不写入）；9–10 档「双向兼容/迁移测试 + 已发布格式不破坏」全部满足：Rune 只读导入 Tauri/GPUI、GPUI 只读导入 Rune、Rune 导出 GPUI 备份结构并往返断言（Tauri 参考壳冻结不消费新壳备份、不写回已发布格式），计 10.0。NSH：prefs.json 与 GPUI 同格式合并写回、tool prefs + 工作区持久化、跨窗口偏好同步测试通过，合并写入保留其它壳/未知字段；但无用户可见偏好导出/恢复入口，也无版本化迁移或双向往返测试，仅达到 7–8 档「自有配置 + 一次性导入/兼容，文档化」，计 8.0。',
  },
  {
    dim: 'F',
    id: 'F6',
    name: '双语 i18n',
    weight: 3,
    rationale: 'zh-CN 为源语言、en-US 同步是发布门槛，但属于质量维度而非功能主体，权重低。',
    rubric: [
      '仅中文',
      '中英部分',
      '全量中英 + 生成物/目录/关于；存在生成物过期或接线缺口',
      '全量中英 + CI 扫描 + 双更新日志 + 文档',
    ],
    scores: [10, 10, 10, 10],
    evidence:
      'Tauri：2342 keys + `en-locale-sweep` 强制扫描 + 双更新日志。GPUI：2351 keys 生成式双语表 + 目录/关于/search/regex，gen-* --check 一致；第 60 轮 N5 新增 scripts/check-gpui-i18n.mjs 独立扫描；第 61 轮升级为生成表 missing-from-source=0、key 字面量 2214 处全命中、生成式双语数据（catalog/search/about）成对且英文无中文、生产源码中文硬编码 0 违规 / 透明允许清单 101 处（8 类：手动双语表/语言自名/示例文档/技术诊断等），同步修复 Base64 滤镜标签、Markdown 任务 aria/图片占位、tree 错误码、7 处工具服务错误与 JSON 回退标签；ci.yml/parity 接入 search/regex 生成物（20/20）；10.0 触发：全量中英 + CI 扫描 + 双更新日志 + 文档 + 0 违规自动门禁全部满足。Rune：46 工具/壳层/浮层内联 `bi(lang, zh, en)` 双语成对 + 共享 GPUI 生成表（2342 键）用于工具目录/正则模板，`check-rune-parity --release` 校验生成物与双更新日志；第 59 轮 N0 新增独立 `scripts/check-rune-i18n.mjs` 扫描（**1278 对 bi + 21 处动态转发 + 27 快捷键 + 25 正则 + 2 模板 + 2342 生成键，全部通过**），并接入 `ci.yml` rune-static、`release.yml` rune-parity 与 `release.mjs --check`；10.0 触发：全量中英 + CI 扫描 + 双更新日志/文档满足（46 工具/壳层/浮层 1278 对 bi 全成对、生成表 2351 键一致、动态转发 21 处登记）；第 62 轮复核在 CI/Release/`release.mjs --check` 接线通过，计 10.0。NSH：GPUI 2342 键 + 补充 512 条双语 + 13 项 parity 含 zh/en key 命中检查（nsh 0.10.1 (b799cb0) 环境 13/13，zh/en 2342 键一致 + EXTRA 512 + EXTRA_KEYS 13 全命中）。',
  },
  {
    dim: 'F',
    id: 'F7',
    name: '发行闭环',
    weight: 3,
    rationale: '发版/分发能力决定用户能否稳定拿到新版本，但迭代频率低于功能开发，权重低。',
    rubric: [
      '无安装器/发版脚本',
      '本地构建 + 单一包形态；缺校验/SBOM/更新清单/CI 发版',
      '安装器/便携包 + 校验 + SBOM/版本元数据 + CI 发版任务；签名清单/资产校验仍有缺口',
      '完整发行闭环：多平台资产 + 签名清单 + SBOM + 资产校验 + 灰度/回滚文档 + CI 门禁',
    ],
    scores: [10, 8.5, 8.5, 8.5],
    evidence:
      'Tauri：GitHub Release v0.3.8 实测 15 个资产（六平台/架构 + Portable + latest.json）+ minisign + SBOM/校验 + release workflow + rc/灰度/回滚。GPUI：便携 zip（25,263,776 B / 24.09MiB）+ 第 64 轮重打 Setup（18,302,127 B / 17.45MiB）+ SBOM 1052 组件 + SHA256SUMS + 体积门禁 + 六平台 release workflow + 灰度/回滚文档，`check-gpui-release-assets` 与 `check-gpui-budgets --strict` 通过；7–8 档全满足并达成 SBOM、资产校验、CI 门禁等多项 9–10 子门槛；但尚无 GPUI 多平台发布资产、安装器未签名，9–10 档「多平台资产 + 签名清单」未达 → 计 8.5。Rune：便携 zip（25,732,248 B / 24.54MiB）/NSIS Setup（19,496,863 B / 18.59MiB）+ SHA256 + SBOM 526 组件 + VERSIONINFO/git/rune 快照 + `verify-portable --require-clean` 5/5 + release/installer 脚本 + `rune-hosted-compile.yml` 三平台编译诊断 + `check-rune-release-assets` 通过 + CI 发版/rc 文档；7–8 档全满足并达成 SBOM/资产校验/CI 门禁/灰度回滚等多项 9–10 子门槛；但仅 Windows x64 发布、未签名、无多平台发布资产 → 计 8.5。NSH：`dist/nsh` 便携 zip（22,606,757 B / 21.56MiB）/更新归档/Qraft.exe/第 64 轮 Setup（17,199,487 B / 16.40MiB）+ SHA256SUMS + latest.json/latest-nsh.json/latest.json.sig + SBOM 465 组件 + `check-nsh-release-assets` 校验签名清单 + release workflow + `nsh-hosted-compile.yml` 三平台编译诊断 + 发版/rc 回滚文档；7–8 档全满足并达成签名清单、SBOM、资产校验、CI 门禁等多项 9–10 子门槛；但仅 Windows x64 发布、安装器未签名、真实 Release 端到端外部 BLOCKED、缺多平台发布资产 → 计 8.5。',
  },
  {
    dim: 'P',
    id: 'P1',
    name: '冷启动/首帧',
    weight: 7,
    rationale: '启动速度是原生壳相对 WebView 的核心卖点之一，用户每次打开都能感知，权重高。',
    rubric: [
      '>600ms',
      '300–600ms；在项目 550ms 硬门禁内取 6，超门禁取 5',
      '180–300ms',
      '≤180ms',
    ],
    scores: [9, 8, 10, 6],
    evidence:
      'Tauri 164ms（热缓存，进程→主窗口）。GPUI：2026-12-23 第 62 轮 release 重建（exe 71,058,432 B / 便携 zip 25,263,776 B）`gpui-perf.ps1` 3 轮（`dist/perf-2026-12-23-gpui-r62c.json`，负载回落窗口）：external 434/262/251ms 中位 **262ms**、firstFrame 322/272/265ms 中位 **272ms**、RSS 77.8/76.6/76.6MB、空闲 CPU 0/0/0%；平台层 D3D/DComp 建窗仍主导（应用壳仅约 8ms），维持 180–300ms 档计 8.0（≤550ms 门禁余量 288ms）。Rune：Round 58 release（78,819,840 B）统一协议 3 轮中位 60ms external / 30.6ms first frame（`dist/perf-2026-12-22-rune.json`）；第 59 轮 N6 以 `opt-level = "s"` 重建 release（exe 64,216,576 B）后，第 62 轮安静窗口复跑 `three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`（`dist/perf-2026-12-23-rune-r62b.json`，负载 26%→11%）：external 274/74/61ms 中位 **74ms**、firstFrame 83.9/31.6/33.6ms 中位 **33.6ms**、RSS 68.54/68.08/68.46MB、空闲 CPU 0%；首帧与 external 均 ≤180ms 且 ≤550ms 预算，10.0。另附高并发构建窗口读数 `dist/perf-2026-12-23-rune-r62.json`（external 459/77/471ms，firstFrame 34.4ms），以安静窗口为准。NSH：2026-12-23 第 62 轮重建包（58,064,384 B / 55.37MiB）`nsh-perf.ps1` 3 轮启动 626.4/410.3/344.5ms 中位 **410.3ms**（`dist/perf-2026-12-23-nsh-r62b.json`，负载 26%→11%；RSS 中位 84.71MB、空闲 CPU 0%；预算 ≤550ms 通过）→ P1 6（300–600ms 档且门禁通过取 6）。不同协议/负载读数保留口径，不直接相减排序。',
  },
  {
    dim: 'P',
    id: 'P2',
    name: '空闲内存',
    weight: 6,
    rationale: '全进程树内存决定后台常驻成本，是 Tauri WebView 架构的主要短板与原生壳核心优势，权重高。',
    rubric: [
      '>350MB',
      '200–350MB',
      '100–200MB',
      '≤100MB',
    ],
    scores: [2, 10, 10, 10],
    evidence:
      'Tauri 全进程树 563–572MB / 7 进程（2026-12-16 同协议；旧单主进程 33.2MB + WebView2 约 350MB ≈ 383MB 口径不再单独使用）。GPUI 2026-12-23 第 62 轮重建包统一协议 3 轮 **77.8/76.6/76.6MB（中位 76.6MB，≤80MB target 且 ≤100MB 预算）**（`dist/perf-2026-12-23-gpui-r62c.json`，A 证据稳定），10.0。Rune 2026-12-23 第 62 轮统一协议 3 轮：**68.54/68.08/68.46MB（中位 68.46MB ≤100MB）**（`dist/perf-2026-12-23-rune-r62b.json`）；第 59 轮新包两次采样中位 69.54MB 一致（历史 83–90MB 波动已登记）。NSH 2026-12-23 第 62 轮重建包 **84.71MB**（三轮 85.62 / 84.71 / 83.84MB、空闲 CPU 0 / 0 / 0%，`dist/perf-2026-12-23-nsh-r62b.json`；≤100MB 门槛内，10.0）。四壳均无遥测后台常驻。',  },
  {
    dim: 'P',
    id: 'P3',
    name: '空闲 CPU',
    weight: 4,
    rationale: '空闲 CPU 影响续航与风扇噪音，但相对内存/启动权重低一档。',
    rubric: [
      '>3%',
      '1–3%',
      '0.5–1%',
      '≤0.2%',
    ],
    scores: [6, 10, 10, 10],
    evidence:
      'Tauri 0.47–1.4%（同协议 0.31–1.25%，跨 4–6 与 7–8 两档取下档取 6）。GPUI 2026-12-23 第 62 轮重建包空闲复测 3 轮 **0/0/0%**（中位 **0%**，`dist/perf-2026-12-23-gpui-r62c.json`；按需帧补丁生效，≤0.2% 门槛全部满足），10.0。Rune 2026-12-23 第 62 轮 3 轮均 **0%**（CPU-first 不透明表面规避 AMD DX12 驱动空转，`dist/perf-2026-12-23-rune-r62b.json`）。NSH 2026-12-23 第 62 轮重建包 3 轮 **0/0/0%**（中位 0%，`dist/perf-2026-12-23-nsh-r62b.json`；≤0.2% 门槛）。',
  },
  {
    dim: 'P',
    id: 'P4',
    name: '包体与平台',
    weight: 5,
    rationale: '下载体积与平台覆盖影响分发与安装意愿，但对已安装用户的日常使用影响低于启动/内存，权重中等。',
    rubric: [
      'zip >40MB，或仅 1 个平台且无安装器/校验/更新能力',
      'zip 25–40MB，或仅 1–2 个平台；单平台且 zip 25–40MB 取 4–4.5',
      'zip 15–25MB 且 ≥3 平台/架构（含 CI），或 zip 20–25MB 单平台',
      '安装器 ≤15MB（或 zip ≤16MB）+ ≥5 平台/架构 + 更新器',
    ],
    scores: [10, 8, 8, 8],
    evidence:
      'Tauri Windows x64 Setup **14,467,497 B（13.80MiB）/ Portable zip 16,567,221 B（15.80MiB）**（GitHub Release v0.3.8 实测 15 资产，六平台/架构），9–10 档满足，计 10.0。GPUI 2026-12-23 第 62 轮重建 release（21m49s）：exe **71,058,432 B（67.77MiB）** / 便携 zip **25,263,776 B（25.26MB / 24.09MiB，sha256 5da08fba…7945e）**，第 64 轮重打 Setup **18,302,127 B（17.45MiB，sha256 42493a91…350dd）**；`check-gpui-budgets --strict` 通过（exe 71.06≤90MB / zip 25.26≤32MB / installer 17.45≤24MB）；`dist/gpui-r62-release` 含 SBOM 1052 组件 + SHA256SUMS（`check-gpui-release-assets` 通过）；六平台 release workflow，实际只验 Windows；8.0（24.09MiB 单平台 20–25MiB 档；Setup>15MiB 且无多平台发布资产不升 9–10）。Rune 第 59 轮 N6 以 `opt-level = "s"` + fat LTO 重建 release（构建 33m40s）：exe **64,216,576 B（61.24MiB）**、便携 zip **25,732,248 B（24.54MiB，sha256 695c959a…413cd）**、Setup **19,496,863 B（18.59MiB，sha256 eb6596e9…af00e）**，`verify-portable` 5/5、`check-rune-release-assets` 通过（SBOM 526 组件）；仅 Windows x64 发布（`rune-hosted-compile.yml` 三平台编译诊断为诊断，未产出资产）。8.0 触发：便携 zip 24.54MiB 与 GPUI/NSH 同属 20–25MiB 单平台档，Setup/SBOM/verify-portable/资产核验完整；9–10 档「安装器 ≤15MiB（或 zip ≤16MiB）+ ≥5 平台/架构」未达。NSH 2026-12-23 第 62 轮重建包（`apps/desktop-nsh/.cargo/config.toml` 将 nsh `profile.runner` 覆写为 `opt-level = "z"` + 7-Zip Deflate -mx=9）：Qraft.exe **58,064,384 B（55.37MiB）/ 便携 zip 22,606,757 B（21.56MiB，sha256 c1d5a92f…7e5c）/ 更新归档 34,212,695 B**，第 64 轮 Setup **17,199,487 B（16.40MiB，sha256 733ed8fa…95994）**，TSX bundle 679.3 KB js / 766.2 KB bytecode；仅 Windows x64 发布资产（`nsh-hosted-compile.yml` 三平台编译诊断矩阵，非发布资产）；`check-nsh-release-assets --dir dist/nsh` PASS（含签名 `latest.json.sig`）/ SBOM 465；单平台 zip 落入 20–25MiB 档，计 8.0（与 GPUI/Rune 同档）。',
  },
  {
    dim: 'P',
    id: 'P5',
    name: '工具执行路径',
    weight: 5,
    rationale: '工具执行是产品核心路径，IPC 往返与小输入延迟影响批量处理体验，权重中等。',
    rubric: [
      '>500ms@1MB 或 >5ms 小输入',
      '100–500ms@1MB 或 2–5ms 小输入',
      '30–100ms@1MB 或 0.5–2ms 小输入（端到端）',
      '≤30ms@1MB 或 ≤0.2ms 小输入，且无 IPC',
    ],
    scores: [8.5, 10, 10, 10],
    evidence:
      'Tauri 小输入 0.59–0.79ms 端到端、1MB IPC 17.9–28.8ms（有 IPC，取 7–8 档上限）；8.5 触发：7–8 全满足且 1MB ≤30ms 达标，但有 IPC 不能升 9。GPUI 第 60 轮 N6 独立复跑 `cargo bench -p qraft-core --bench tool_execute -- --quick`（bench/release profile，直连 executor、无 IPC）：小输入 **26.5μs**（26.351–27.216μs）≤0.2ms，1MB 36.7ms（36.642–36.976ms），10MB 368.4ms（368.38–368.70ms，≤500ms 预算）；A 证据满足 9–10 档门槛，计 10.0。Rune 与 GPUI 共用 `qraft-core` 执行器、无 IPC；第 59 轮 N1 独立复跑 `cargo bench -p qraft-core --bench tool_execute -- --quick`：小输入 **25.2μs（25.142–25.604μs）≤0.2ms 且无 IPC 往返**，1MB 38.5ms、10MB 387.3ms（低于 500ms 预算），A 证据满足 9–10 门槛，计 10.0。NSH Rust 工具经 nshm（进程内，无跨进程 IPC）直连 qraft-core 共享执行器 + Rust 回退；第 61 轮复跑 `cargo bench -p qraft-core --bench tool_execute -- --quick`：小输入 **36.8μs（36.385–38.260μs）≤0.2ms**，1MB 39.8ms、10MB 415.6ms（≤500ms 预算）；A 证据满足 9–10 档小输入 ≤0.2ms + 无跨进程 IPC 门槛，满足 9–10 档小输入 ≤0.2ms + 无跨进程 IPC 门槛，计 10.0（TSX↔nshm JSON 边界未单独基准，Rust 工具执行路径直连 qraft-core）。',
  },
  {
    dim: 'P',
    id: 'P6',
    name: '重负载/长会话',
    weight: 3,
    rationale: '长会话稳定性影响后台常驻信心，但可观测差异小于启动/内存/CPU，权重低。',
    rubric: [
      '内存增长 >2 倍或崩溃/卡死',
      '基本稳定但增长明显或存在卡顿',
      '长会话稳定，缓存/流式有界，轻微增长',
      '多轮长会话 + 大文件/流式虚拟化验证，RSS 增长有界、无回归',
    ],
    scores: [8, 10, 10, 10],
    evidence:
      'Tauri 长会话 3 轮共 36 次工具切换：全树 564→824MB / 7 进程，keepalive 8 名额使挂载工具恒为 5，增长 36–46% 后不再线性上升。GPUI 大文件只读视图 60 万行/39.4MB 仅增约 7MB、PDF 虚拟化/LRU 缓存、编辑器诊断按内容/语言缓存与补全 10 万字符窗口；第 62 轮复跑 `scripts/gpui-long-session.ps1 -Cycles 3`：同进程 12 工具 × 3 轮共 36 次切换，baseline 78.91MB → steady 132.01MB → final 136.68MB / peak 143.71MB，steadyGrowth 3.5%（≤20% 门禁通过；首轮增长来自 Markdown 首次 Mermaid SVG 字体库缓存，其后有界；`dist/gpui-long-session-r62.json`）；10.0 触发：多轮长会话 + 大文件/流式虚拟化 + RSS 增长有界无回归。Rune 大文件行窗口、PDF 连续页只写可见页位图、虚拟列表有界挂载回归、第 54 轮 release 72.15MB 稳定（Round 52 57.23MB）。NSH 大文件流式行窗口（`nsh test` 100k 行/20MB 只读视图与虚拟行）、PDF 按可见页懒渲染位图缓存、Mermaid 16 条缓存、虚拟列表；第 62 轮复跑 `QRAFT_NSH_SMOKE_CYCLE` + `scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 40 -Enforce`：3 轮 ×46 工具共 138 次打开，RSS 47.11→峰值 78.38MB，预热后稳态 78.26→78.38MB（+0.15%）、尾部极差 0.01MB（`dist/nsh-long-session-2026-12-23-r62.json`，`-Enforce` 通过）；10.0 触发：多轮长会话 + 大文件/流式虚拟化验证 + RSS 增长有界无回归。',
  },
];

const RELATIVE = {
  UI:
    'GPUI 第 64 轮后 29.20/30：主题/壳层/视觉证据 10，编辑器 10.0，富内容 9.5（第 63 轮 HTML 块内联编辑 + Office 版式/表格网格，仍无 TipTap 级 WYSIWYG），可访问性 8.5（UIA 65 节点/0 未命名 + 第 64 轮 IME 组合提交/系统高对比断言，NVDA/真机 IME 外部 BLOCKED）；Rune 第 64 轮后 29.20/30：主题/壳层/视觉证据 10，编辑器 10.0，富内容 9.5（第 63 轮 HTML 块可编辑，富文本表格网格仍为降级边界），可访问性 8.5（UIA 75 节点/35 交互/0 未命名 + 第 64 轮 IME/强制配色断言）；NSH 第 64 轮后 29.55/30：主题/壳层/视觉证据 10，编辑器 10.0，富内容 10.0（第 63 轮 HTML 块 WYSIWYG 编辑补齐，TipTap 级 RichEditor），可访问性 8.5（UIA 82 节点/52 交互/0 未命名 + 第 64 轮 IME/系统高对比断言）。',
  F:
    'Tauri 39.70/40 为参考上限。GPUI 38.35/40：能力台账 106 行 = 102/4/0（3.8%），F2/F3/F5/F6 10.0，F4 8.0（仅 Windows 实测、无 ≥5 平台发布资产）、F7 8.5（缺多平台发布资产/签名）；Rune 38.35/40：台账 101 行 = 95/6/0（5.9%），F2/F3/F5/F6 10.0，F4 8.0（仅 Windows x64、无多平台发布资产）、F7 8.5（仅 Windows x64、未签名）；NSH 37.55/40：台账 101 行 = 94/7/0（6.9%），F2/F3/F6 10.0，F4 8.0（仅 Windows x64、真实 Release 端到端 BLOCKED）、F5 8.0（无用户导出/版本化迁移往返测试）、F7 8.5（仅 Windows x64、安装器未签名、缺多平台发布资产）。',
  P:
    'GPUI 27.60/30：启动 262/272ms（8.0）、内存 76.6MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10（3 轮 36 切换稳态 +3.5%）；包体/平台 8.0（zip 24.09MiB 单平台）。Rune 29.00/30：安静窗口 external 74ms / firstFrame 33.6ms（10.0）、RSS 68.46MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10；包体/平台 8.0（zip 24.54MiB 单平台 20–25MiB 档）。NSH 26.20/30：RSS 84.71MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10（3 轮×46 工具 138 次打开稳态 +0.15%）、包体 8.0（zip 21.56MiB 单平台 20–25MiB 档）、启动 410.3ms（300–600ms 档，6.0；第 64 轮负载窗口探针中位 472.8ms 同档）。',
};

const DIMENSION_CONCLUSIONS = {
  UI:
    'Tauri 27.75/30 为参考上限。GPUI 第 64 轮后 29.20/30：主题/壳层/视觉证据 10，编辑器 10.0，富内容 9.5（第 63 轮 HTML 块内联编辑 + Office 版式，无完整 WYSIWYG），可访问性 8.5（UIA 65 节点/0 未命名 + 第 64 轮 IME 组合/系统高对比）；Rune 第 64 轮后 29.20/30：主题/壳层/编辑器/视觉证据 10，富内容 9.5（第 63 轮 HTML 块可编辑，富文本表格网格仍降级），可访问性 8.5（`scripts/rune-a11y.ps1` 75/35/0 + 第 64 轮 IME/强制配色）；NSH 第 64 轮后 29.55/30：主题/壳层/编辑器/视觉证据 10，富内容 10.0（第 63 轮 HTML 块 WYSIWYG 编辑 + Office Word/xlsx/pptx 图片版式），可访问性 8.5（`scripts/nsh-a11y.ps1` 82/52/0 + 第 64 轮 IME/系统高对比）；三壳 NVDA 与真实输入法真机、签名/多平台外部 gate 仍按 BLOCKED 登记。',
  F:
    'Tauri 39.70/40 为参考上限。GPUI 38.35/40：能力台账 106 行 = 102/4/0（3.8%），F2/F3/F5/F6 10.0，F4 8.0（仅 Windows、缺 ≥5 平台发布资产）、F7 8.5（缺多平台资产/签名）；Rune 38.35/40：台账 101 行 = 95/6/0（5.9%），F2/F3/F5/F6 10.0，F4 8.0、F7 8.5（仅 Windows x64、未签名、无多平台发布资产）；NSH 37.55/40：台账 101 行 = 94/7/0（6.9%），F2/F3/F6 10.0，F4 8.0、F5 8.0（缺用户导出/版本化迁移往返测试）、F7 8.5（仅 Windows x64、安装器未签名、真实 Release 端到端 BLOCKED）。',
  P:
    'Tauri 21.55/30。GPUI 27.60/30：启动 262/272ms（8.0，平台层 D3D/DComp 建窗主导）、RSS 76.6MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10（3 轮稳态 +3.5%）、包体 8.0（zip 24.09MiB 单平台）。Rune 29.00/30：安静窗口 external 74ms / firstFrame 33.6ms（10.0）/ RSS 68.46MB / 空闲 CPU 0% / 执行路径 10 / 长会话 10；包体 8.0（zip 24.54MiB 单平台 20–25MiB 档）。NSH 26.20/30：RSS 84.71MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10（3 轮 138 打开稳态 +0.15%）、包体 8.0（zip 21.56MiB 20–25MiB 单平台档）、启动 410.3ms（300–600ms 档 6.0；第 64 轮负载窗口探针中位 472.8ms 同档）；外部签名/多平台资产 BLOCKED。',
};

const SCENARIOS = [
  {
    title: 'Tauri（默认发布壳 / 多平台参考）',
    body:
      '需要 Windows + macOS + Linux 六平台资产、自动更新验签、40 扩展名关联、完整文档工作流（TipTap WYSIWYG、Office 版式、PDF 表单/标注）与成熟打包链路的用户。GitHub Release v0.3.8 实测 15 个资产（Windows x64 Setup 14,467,497 B / 13.80MiB，Portable zip 16,567,221 B / 15.80MiB，Windows/macOS/Linux × x64/arm64）。接受 WebView2 全进程树约 560–820MB 的内存换取最小安装包与 Web 富内容生态；仍是 Qraft 的默认发布壳与参考基线。',
  },
  {
    title: 'GPUI（Windows 优先的原生 GPU 壳）',
    body:
      'Windows x64 上追求原生 GPU、低内存（77MB 级）、低空闲 CPU、无 WebView 的技术用户；已有 Minimap/吸顶/折叠/多光标/内建语言服务、PDF 连续页虚拟化与多文档、Office Word/xlsx 版式与 PPT 图片、Markdown 表格网格编辑、Base64 图片/PDF 首页预览、7 套主题与 5 档字号/字重；第 63 轮补齐 Markdown 预览 HTML 块内联编辑（回车回写源码），第 64 轮补齐系统高对比与 IME 组合/提交自动化验证（690 tests 全绿）；第 62 轮 release 启动 external 中位 262ms / firstFrame 272ms、RSS 76.6MB、空闲 CPU 0%、3 轮长会话稳态 +3.5%；边界：Markdown 非完整 WYSIWYG、无外部 LSP、仅 Windows 实测发布，release exe/zip 沿用第 62 轮产物（尚未含第 63–64 轮源码改动，Setup 已第 64 轮重打）。',
  },
  {
    title: 'Rune（Windows 专用轻量原生壳，主迭代对象）',
    body:
      'Windows 10/11 x64 上需要原生无 WebView、约 68MB 级 RSS、0% 空闲 CPU、≤550ms 启动预算，并需要 7 档主题、PDF 表单/标注/提取/合并/搜索/缩放、Markdown 多文档与富文本（任务/图片/公式/表格/预览内查找高亮）、Office 多文档/编辑写回/Word 版式与工作表版式、内建语言服务（符号/F12/语义补全/诊断）+Minimap/吸顶/折叠/多光标、正则调试器、比较块复制、偏好 JSON 备份/跨壳导入导出的用户。第 63 轮补齐富文本 HTML 块可编辑写回、Office 幻灯片嵌入图片渲染与工作表行跨合并整块绘制，第 64 轮补齐系统高对比/强制配色与 IME 组合提交（635 tests 全绿）；UIA 真实树走查 75 节点/35 交互/0 未命名、安静窗口 external 74ms / 首帧 33.6ms / RSS 68.46MB / 空闲 CPU 0%；便携 zip 24.54MiB（仍为第 59 轮 opt-level s 产物，尚未含第 60–64 轮源码改动）。适合作为 Windows 轻量原生发行候选；不适用：macOS/Linux 发布、PPT 动画版式、完整外部 LSP、NVDA/IME 关键场景与需代码签名的分发。',
  },
  {
    title: 'NSH（0.10 TSX + Rust nshm 混合壳）',
    body:
      '希望用 TSX 快速迭代 UI、同时把重计算留在 Rust nshm 的团队；内置 TipTap 级 RichEditor、DiffView、列表虚拟化与 nsh/updater，46 工具专用视图齐全；第 63 轮补齐 Markdown WYSIWYG HTML 块编辑（`qraft-html` 可编辑代码块原样回写）、第 64 轮补齐原生系统高对比 token 与 IME 组合/提交（326 tests 全绿）、第 62 轮以 profile.runner opt-level=z 重建（exe 58.06MB / zip 21.56MiB / 更新归档 34.21MB，第 64 轮新增 Setup 17.20MB，签名清单通过）、Office 幻灯片嵌入图片与 Word/xlsx 版式还原、编辑器内建语言服务 + 粘性作用域/Minimap/括号着色、UIA 真实树 82 节点/52 交互/0 未命名、能力台账 101 行 94/7/0 = 6.9%、3 轮×46 工具 138 次长会话稳态 +0.15%；当前启动约 410ms（300–600ms 档；第 64 轮负载窗口探针中位 472.8ms 同档）、RSS 84.71MB、仅 Windows x64 且安装器未签名、release 尚未含第 63–64 轮源码改动，真实 Release 更新闭环与 NVDA/IME 真机仍为外部 BLOCKED。',
  },
  {
    title: '两类技术路线对比（WebView vs 原生）',
    body:
      'WebView 路线（Tauri）优势是多平台/最小安装包/Web 富内容生态，代价是约 560MB 全进程树内存与 IPC；原生路线（GPUI/Rune/NSH）优势是约 68–84MB 单进程 RSS、0% 空闲 CPU、无 IPC 直连 qraft-core，代价是文档版式/WYSIWYG 生态、跨平台实机与签名/可访问性真机验证成本。日常产品优先级保持 Tauri > GPUI > Rune > NSH；本次严格复核后加权得分排序以脚本复算为准（见 4.1 节，Rune 96.55 / GPUI 95.15 / NSH 93.30；Tauri 89.00 为冻结参考）。仍有平台层启动、F4/F7 仅 Windows 发布/未签名、release 产物尚未包含第 63–64 轮源码改动与 NVDA/真机 IME 外部 gate 未闭环。',
  },
];

const PLAN = [
  {
    stage: 'P0',
    target: '共享',
    item: '外部验证 gate 清零：Windows Authenticode、更新下载→验签→安装→重启、macOS 公证、GPUI/NVDA/IME 与 Rune/NSH 的 NVDA/IME 真机清单',
    mapping: 'U5 / F4 / F7',
    acceptance: '`node scripts/check-three-shell-external.mjs --require-pass` 退出 0；逐项证据文件存在；未过前不写“全面对齐”',
  },
  {
    stage: 'P0',
    target: '共享',
    item: '统一性能协议与定稿采样：固定 release 版本（含第 63–64 轮源码）、隔离数据目录、空载阈值（CPU ≤25%）、同脚本同口径 3 轮采样，落盘 `dist/perf-<date>.json` 并记录系统负载；NSH 第 64 轮负载窗口探针（中位 472.8ms）待空载复测替换',
    mapping: 'P1 / P2 / P3 / P6',
    acceptance: '四壳同协议可比表；GPUI 空载 3 轮首帧 ≤550ms（目标 ≤250ms）或书面调整门禁；负载超阈值自动标注“不作定稿”',
  },
  {
    stage: 'P0',
    target: 'GPUI / Rune / NSH',
    item: '发行物刷新与多平台发布：用 HEAD（含第 63–64 轮高对比/IME、HTML 块编辑等）重建三壳 release exe/zip/Setup，上传 GitHub Release 并提供多平台资产或书面登记 Windows-only；保持 SBOM/SHA256SUMS/签名清单同源',
    mapping: 'F4 / F7 / P4',
    acceptance: '产物 mtime/VERSION 与 HEAD 对应；`check-gpui-release-assets` / `check-rune-release-assets` / `check-nsh-release-assets` 全绿；GitHub Release 实测资产 ≥5 平台或书面非目标；`check-three-shell-external` 逐项更新',
  },
  {
    stage: 'P1',
    target: 'GPUI',
    item: '启动门禁收口：平台 D3D/DComp 建窗仍主导（应用壳约 8ms），评估 gpui-kit 预热/上游优化并在空载复测，不再回退无收益默认档；Linear 单设计语言与固定类型尺度维持书面非目标',
    mapping: 'U1 / P1',
    acceptance: '空载 3 轮首帧 ≤550ms（当前 272ms）且目标 ≤250ms 有 A/B 证据；`check-gpui-budgets --strict` 通过',
  },
  {
    stage: 'P1',
    target: 'GPUI',
    item: '富内容与编辑器深水区：Markdown 完整 WYSIWYG、外部 LSP 或书面非目标、可访问性真机清单；保持 Office Word/xlsx/PPT 图片与 PDF 全工作流不回归',
    mapping: 'U3 / U4 / F2 / F3 / U5',
    acceptance: '台账 4 项降级逐项维持或转已实现；新增场景截图与无头测试；不破坏 46 工具冒烟与 parity 20/20',
  },
  {
    stage: 'P1',
    target: 'NSH',
    item: '发行与数据契约：真实 GitHub Release 下载→验签→安装→重启端到端；Inno/NSIS 安装器在 CI 构建/校验与 Authenticode；补用户可见偏好导出/恢复与版本化迁移往返测试（F5）',
    mapping: 'F4 / F5 / F7 / P4',
    acceptance: '更新验签失败即拒绝；`check-nsh-release-assets` 与 `check-nsh-parity` 16/16；导出→导入/跨壳迁移回归通过；真实 Release 走查记录',
  },
  {
    stage: 'P2',
    target: 'NSH',
    item: '能力长尾：Markdown 图片粘贴落盘/打印、旧二进制 Office 版式（doc/xls/ppt）、幻灯片动画、外部 LSP（或书面非目标）；包体与启动维持 21.56MiB / 410–473ms 档不回归',
    mapping: 'U3 / U4 / F2 / F3 / P1 / P4',
    acceptance: '逐项 TSX/Rust 测试与 Releases 冒烟；更新能力台账并保持降级+砍掉 ≤30%；`nsh test` 326 passed 基线不回归',
  },
  {
    stage: 'P2',
    target: 'Rune',
    item: '收口与刷新：用第 63–64 轮源码重建 release（exe/zip/Setup）；剩余边界文档化为外部 LSP、富文本表格网格/吸顶参考线绘制；补齐 Windows Authenticode、多平台发布资产与 NVDA/IME 真机',
    mapping: 'U3 / U4 / U5 / F2 / F3 / F7 / P4',
    acceptance: '`cargo test --locked` 635 passed / 2 ignored、parity 24/24、i18n/台账 101 行 5.9%/release-assets 通过、142/142 场景非空、`verify-portable` 5/5；外部 gate 按 `check-three-shell-external.mjs` 如实登记 BLOCKED',
  },
  {
    stage: 'P2',
    target: 'Tauri（冻结）',
    item: '仅维护参考契约与外部 gate（签名/公证/更新真机/NVDA/IME），不新增功能；如未来需要降低 WebView2 全树内存，走独立性能版策略，不改默认壳定位',
    mapping: 'F4 / F7 / U5 / P2',
    acceptance: '默认壳定位与 6 平台 15 个发布资产不回退；`pnpm test`、根 cargo、薄壳 fmt/clippy/check 保持绿；无未登记的契约漂移',
  },
];

const FRAMEWORK_DOCS = [
  {
    shell: 'Tauri',
    stack: 'Tauri 2（`tauri 2`、`tauri-plugin-updater 2.14.1`）、React 19.2 / TypeScript 6 / Vite 8 / Tailwind v4；冻结参考壳',
    basis:
      '官方文档：<https://tauri.app/llms-full.txt>（多平台打包、WebView2、updater、IPC 契约）。项目证据：`apps/desktop-tauri` 工具目录 46、`docs/performance-baseline.md` Tauri 164ms / 全树 563–572MB / IPC 0.59–0.79ms 与 1MB 17.9–28.8ms、`apps/desktop-tauri/src-tauri` 40 关联与 minisign。',
  },
  {
    shell: 'GPUI',
    stack: 'gpui-kit 1.1.0 + GPUI Fast 0.1.24（`Cargo.lock` 同时锁定官方 gpui 0.3.0、无 gpui-pre）；ratex-gpui 本地补丁改接 gpui-fast；Rust edition 2024',
    basis:
      '官方 crate：<https://crates.io/crates/gpui/0.3.0>、<https://crates.io/crates/gpui-kit/1.1.0>、<https://crates.io/crates/gpui-fast/0.1.24>（原生 GPU 绘制、无 WebView）。项目证据：`prd/gpui-migration/74-round61-verification.md`（2026-12-23 第 61 轮：`cargo test --locked` 683 passed ×2、`check-gpui-parity --release` 20/20、i18n 0 违规、能力台账 105 行 4.8%、release exe 71,057,920 B / zip 25,262,097 B / SBOM 1052 组件、`gpui-perf.ps1` 3 轮 external 265ms / firstFrame 271ms / RSS 77.1MB / 空闲 CPU 0%、UIA 65 节点 0 未命名、长会话 36 切换稳态 +3.3%）；7 套预设 + 5 档字号/字重。 第 62 轮见 `prd/gpui-migration/75-round62-verification.md`（684 tests ×2、启动 262ms、UIA 65/64/0、Base64 PDF 预览、长会话 +3.5%）；第 63 轮见 `prd/gpui-migration/76-round63-verification.md`（Markdown 预览 HTML 块内联编辑、686 tests ×2、能力台账 102/4/0 = 3.8%）；第 64 轮见 `prd/gpui-migration/77-round64-verification.md`（系统高对比 + IME 组合/提交、690 passed、Setup 18,302,127 B / 17.45MiB）；第 67 轮见 `prd/gpui-migration/83-round67-verification.md`（切换 GPUI Fast 后端、可复用 qraft-editor 组件与统一 EditorTab）。',
  },
  {
    shell: 'Rune',
    stack: 'Rune upstream dev 快照 `9c801146bf` + rune-kit（`Cargo.toml` path 依赖 `.refs/rune`；预发布框架）',
    basis:
      '官方仓库：<https://github.com/anomalyco/rune>（原生渲染、retained-paint/partial-damage、virtual-list、accessibility 等特性由 Cargo feature 显式裁剪）。项目证据：`apps/desktop-rune/README.md` 能力清单、`prd/rune-migration/61-round59-verification.md`（2026-12-22 第 59 轮 N1–N6：`cargo test` **632 passed / 0 failed / 2 ignored**、parity 24/24、i18n 1278 对、能力台账 101 行 8.9% 降级、`office_layout`/`markdown_rich`/`lang_service`、71 场景 ×2 尺寸 142/142 非空、release `opt-level = "s"` 构建 33m40s、exe 64,216,576 B / 便携 zip 25,732,248 B / Setup 19,496,863 B、`verify-portable` 5/5、release 资产核验通过、统一协议新包两次采样 firstFrame 110.3–113.5ms / RSS 68.42–69.54MB / idle CPU 0%）、`prd/rune-migration/58-round58-verification.md`（第 58 轮基线）、`prd/rune-migration/53-round55-package-budget.md`（便携 zip 软目标 ≤31MiB，第 59 轮实测 24.54MiB）；本地 `.refs/rune` HEAD 为 `9c801146bf`（Cargo.lock sha256 `b60b184d…`，与发布包 VERSION.txt 一致）。 第 62 轮见 `prd/rune-migration/62-round62-verification.md`（修复共享 Office Slide 编译断点、632 tests、UIA 75/35/0）；第 63 轮见 `prd/rune-migration/63-round63-verification.md`（富文本 HTML 块编辑、幻灯片图片、xlsx 行跨合并、632 tests、能力台账 95/6/0 = 5.9%）；第 64 轮见 `prd/rune-migration/64-round64-verification.md`（`apply_system_contrast`/`kit_accessible` + IME 组合提交、635 passed / 2 ignored）。',
  },
  {
    shell: 'NSH',
    stack: 'nsh 0.10.1 CLI + `nsh-core`/`nsh-base`/`nsh-updater` 0.10.1 + `ext/qraft-native` Rust nshm；TSX 界面 + Rust 重计算',
    basis:
      '官方 crate：<https://crates.io/crates/nsh-core/0.10.1>、<https://crates.io/crates/nsh-base/0.10.1>（TSX + Rust nshm、无 WebView、nsh/updater）。项目证据：`prd/nsh-migration/02-alignment-report.md` §10–11、`prd/nsh-migration/09-round61-fullscore-plan.md`、`prd/nsh-migration/10-capability-ledger.md`、`prd/nsh-migration/11-a11y-checklist.md`、`prd/nsh-migration/12-round61-verification.md`（0.10.1 CLI、隔离 `nsh test` **319 passed / 0 failed**（Rust 276 + TSX 43）、parity **16/16**、主题 WCAG/能力台账 100 行 8.0% 降级、视觉矩阵 16/16 非空 RMSE 0%、长会话 92 次打开稳态增长 −0.03%、qraft-core 直连 36.8μs、Qraft.exe 81,799,680 B / 便携 zip 32,993,594 B / 更新归档 44,208,237 B / SBOM 465、`check-nsh-release-assets` PASS 含 `latest.json.sig`、`nsh-perf` 406ms / 84.79MB / 0%）；`nsh.json` 配置 `updater.publicKey` 并本地实跑签名清单，真实 Release 端到端与 NVDA/IME/多平台发布仍 BLOCKED。 第 62 轮见 `prd/nsh-migration/13-round62-verification.md`（exe 55.37MiB / zip 21.56MiB、隔离 nsh test 320 passed ×2、UIA 82/52/0、长会话 3 轮稳态 +0.15%）；第 63 轮见 `prd/nsh-migration/14-round63-verification.md`（WYSIWYG HTML 块编辑、隔离 nsh test 322 passed ×2、能力台账 94/7/0 = 6.9%）；第 64 轮见 `prd/nsh-migration/15-round64-verification.md`（原生 `systemContrast()` / 高对比 token + IME 组合提交、隔离 nsh test 326 passed ×2、ext 278 passed、Setup 17,199,487 B / 16.40MiB）。',
  },
];

const ARTIFACTS = [
  ['Tauri 0.3.8', 'GitHub Release v0.3.8 实测 15 个资产（Windows x64 Setup **14,467,497 B / 13.80MiB**、Portable zip **16,567,221 B / 15.80MiB**；Windows/macOS/Linux × x64/arm64 + `latest.json`）', '参考壳冻结；本地无 target release 产物；本次经 GitHub API 核对 15 资产与六平台覆盖；性能/运行沿用 `docs/performance-baseline.md` B 证据（164ms / 563–572MB / 0.47–1.4% / IPC 0.59–0.79ms 与 17.9–28.8ms）'],
  ['GPUI 0.3.8', '第 62 轮重建（21m49s）：exe **71,058,432 B（67.77MiB）** / 便携 zip **25,263,776 B（25.26MB / 24.09MiB，sha256 5da08fba…7945e）**；第 64 轮重打 Setup **18,302,127 B（17.45MiB，sha256 42493a91…350dd）**；`dist/gpui-r62-release` 含 SBOM 1052 组件 + SHA256SUMS（3 项）；release 尚未含第 63–64 轮源码改动', '本次复跑 `cargo test --locked` **690 passed / 0 failed**；`check-gpui-parity --release` 20/20、i18n 0 违规、能力台账 106 行 102/4/0 = 3.8%、`check-gpui-budgets --strict`（exe 71.06≤90MB / zip 25.26≤32MB / installer 18.30≤24MB）与 `check-gpui-release-assets` 通过；`gpui-perf.ps1` 3 轮 external 434/262/251ms（中位 262ms）、firstFrame 322/272/265ms（中位 272ms）、RSS 76.6MB、空闲 CPU 0%（`dist/perf-2026-12-23-gpui-r62c.json`）；UIA 65 节点/64 交互/0 未命名（`dist/gpui-a11y-r62.json`）；长会话 3 轮 36 切换稳态 +3.5%（`dist/gpui-long-session-r62.json`）；第 64 轮新增 IME 组合/提交与系统高对比测试（源码）'],
  ['Rune 0.3.8', '第 59 轮产物沿用：exe **64,216,576 B（61.24MiB）** / 便携 zip **25,732,248 B（24.54MiB）** / Setup **19,496,863 B（18.59MiB）**；第 64 轮补齐系统高对比/IME 组合断言（源码），release 尚未含第 60–64 轮源码改动', '本次复跑 `cargo test --locked` **635 passed / 0 failed / 2 ignored**；`check-rune-parity --release` 24/24、`check-rune-i18n` 1273 对 / 2351 生成键、`check-rune-ledger` 101 行 95/6/0 = 5.9%、`check-rune-release-assets` 通过；`scripts/rune-a11y.ps1` 真实 UIA 树 **75 节点 / 35 交互 / 0 未命名**（`dist/rune-a11y-r62.json`）；`three-shell-perf.ps1 -Shell rune` 3 轮（安静窗口 `dist/perf-2026-12-23-rune-r62b.json`）external 274/74/61ms（中位 74ms）、firstFrame 83.9/31.6/33.6ms（中位 33.6ms）、RSS 68.46MB、空闲 CPU 0%；高负载窗口 r62 另记 external 459/77/471ms；第 64 轮新增 `apply_system_contrast` / `kit_accessible` 与 IME 组合提交测试'],
  ['NSH 0.3.8', '第 62 轮重建（26m46s，profile.runner opt-level=z + 7-Zip Deflate -mx=9）：Qraft.exe **58,064,384 B（55.37MiB）** / 便携 zip **22,606,757 B（21.56MiB，sha256 c1d5a92f…7e5c）** / 更新归档 **34,212,695 B** / 第 64 轮新增 Setup **17,199,487 B（16.40MiB，sha256 733ed8fa…95994）** / `latest.json.sig` 89 B / SBOM 465 组件（`dist/nsh`）；TSX bundle 679.3 KB js / 766.2 KB bytecode；release 尚未含第 63–64 轮源码改动', '本次复跑 `ext/qraft-native` `cargo test --locked` **278 passed / 0 failed**；`nsh check` 0 错误与隔离目录 `nsh test` **326 passed / 0 failed**（第 64 轮记录；本机当前 PATH 无 nsh CLI）；`check-nsh-theme` / `check-nsh-ledger`（101 行 94/7/0 = 6.9%）/ `check-nsh-release-assets --dir dist/nsh` 通过；`check-nsh-parity` 当前环境 **15/16**（唯一失败为 nsh CLI 不可用；第 64 轮隔离环境记录 16/16）；视觉矩阵 16/16 非空 RMSE ≤0.86%；长会话 3 轮×46 工具 138 次打开稳态 +0.15%；`nsh-perf.ps1` **410.3ms / 84.71MB / 0%**（`dist/perf-2026-12-23-nsh-r62b.json`；第 64 轮负载窗口探针中位 472.8ms 同档）；`scripts/nsh-a11y.ps1` UIA 82 节点/52 交互/0 未命名；第 64 轮新增原生 `systemContrast()` / 高对比 token 与 IME 组合提交测试'],
];

function round(value) {
  return Math.round((value + Number.EPSILON) * 100) / 100;
}

function weighted(score, weight) {
  return (score / 10) * weight;
}

function validate() {
  const weightSum = ITEMS.reduce((sum, item) => sum + item.weight, 0);
  if (weightSum !== 100) throw new Error(`权重合计必须为 100，当前 ${weightSum}`);
  for (const dim of DIMENSIONS) {
    const dimWeight = ITEMS.filter((item) => item.dim === dim.id).reduce(
      (sum, item) => sum + item.weight,
      0,
    );
    if (dimWeight !== dim.weight) {
      throw new Error(`${dim.name} 权重合计应为 ${dim.weight}，当前 ${dimWeight}`);
    }
  }
  const ids = new Set();
  for (const item of ITEMS) {
    if (ids.has(item.id)) throw new Error(`重复分项 id：${item.id}`);
    ids.add(item.id);
    if (item.weight <= 0) throw new Error(`${item.id} 权重非法`);
    if (item.scores.length !== SHELLS.length) throw new Error(`${item.id} 分数列数不匹配`);
    for (const score of item.scores) {
      if (!(score >= 1 && score <= 10)) throw new Error(`${item.id} 分数越界：${score}`);
      if (Math.abs(score * 2 - Math.round(score * 2)) > 1e-9) {
        throw new Error(`${item.id} 分数必须为 0.5 步进：${score}`);
      }
    }
    if (!Array.isArray(item.rubric) || item.rubric.length !== 4 || item.rubric.some((x) => !x)) {
      throw new Error(`${item.id} 缺少 1–10 四档判定规则`);
    }
    if (!item.rationale) throw new Error(`${item.id} 缺少权重依据`);
    if (!item.evidence) throw new Error(`${item.id} 缺少判定证据`);
  }
  for (const dim of DIMENSIONS) {
    if (!RELATIVE[dim.id]) throw new Error(`${dim.name} 缺少相对 Tauri 判定`);
    if (!DIMENSION_CONCLUSIONS[dim.id]) throw new Error(`${dim.name} 缺少维度结论`);
  }
}

function summarize() {
  validate();
  const dimensions = DIMENSIONS.map((dim) => {
    const items = ITEMS.filter((item) => item.dim === dim.id);
    const perShell = SHELLS.map((shell, index) => {
      const rawMean = round(items.reduce((sum, item) => sum + item.scores[index], 0) / items.length);
      const total = round(items.reduce((sum, item) => sum + weighted(item.scores[index], item.weight), 0));
      return { shell, rawMean, weighted: total };
    });
    return { ...dim, items: items.length, perShell, relative: RELATIVE[dim.id] };
  });
  const totals = SHELLS.map((shell, index) => ({
    shell,
    score: round(ITEMS.reduce((sum, item) => sum + weighted(item.scores[index], item.weight), 0)),
  }));
  return {
    generatedAt: new Date().toISOString(),
    snapshotDate: SNAPSHOT_DATE,
    baseline: BASELINE,
    dailyPriority: DAILY_PRIORITY,
    dimensions,
    totals,
    items: ITEMS.map((item) => ({
      ...item,
      weighted: item.scores.map((score) => round(weighted(score, item.weight))),
    })),
  };
}

function cell(item, index) {
  return `${item.scores[index]}→${item.weighted[index].toFixed(2)}`;
}

function markdown(data) {
  const itemRows = data.items
    .map(
      (item) =>
        `| ${item.dim} | ${item.id} ${item.name} | ${item.weight} | ${SHELLS.map((_, i) => cell(item, i)).join(' | ')} |`,
    )
    .join('\n');
  const summaryRows = data.dimensions
    .map(
      (dim) =>
        `| ${dim.name}（${dim.weight}%） | ${dim.items} 项原始均分 / 折算 | ${dim.perShell
          .map((entry) => `${entry.rawMean.toFixed(2)} / ${entry.weighted.toFixed(2)}`)
          .join(' | ')} | ${dim.relative} |`,
    )
    .join('\n');
  const totalCells = data.totals.map((entry) => `**${entry.score.toFixed(2)}**`).join(' | ');
  const priority = data.dailyPriority.join(' > ');
  const dimRows = data.dimensions
    .map(
      (dim) =>
        `| ${dim.name}（${dim.id}） | ${dim.weight}% | ${dim.definition} |\n`,
    )
    .join('');
  const rubricRows = data.items
    .map(
      (item) =>
        `| ${item.id} ${item.name} | ${item.weight} | ${item.rubric[0]} | ${item.rubric[1]} | ${item.rubric[2]} | ${item.rubric[3]} |`,
    )
    .join('\n');
  const rationaleRows = data.items
    .map((item) => `| ${item.dim} | ${item.id} ${item.name} | ${item.weight}% | ${item.rationale} |`)
    .join('\n');
  const evidenceRows = data.items
    .map((item) => `| ${item.id} ${item.name} | ${item.evidence} |`)
    .join('\n');
  const detailRows = data.items
    .map(
      (item) =>
        `| ${item.id} | ${item.name} | ${item.weight}% | ${item.scores
          .map((score, i) => `${score}→${item.weighted[i].toFixed(2)}`)
          .join(' | ')} | ${item.rubric[3]} |`,
    )
    .join('\n');
  const artifactRows = ARTIFACTS.map(
    (row) => `| ${row[0]} | ${row[1]} | ${row[2]} |`,
  ).join('\n');
  const planRows = PLAN.map(
    (row) => `| ${row.stage} | ${row.target} | ${row.item} | ${row.mapping} | ${row.acceptance} |`,
  ).join('\n');
  const docRows = FRAMEWORK_DOCS.map(
    (row) => `| ${row.shell} | ${row.stack} | ${row.basis} |`,
  ).join('\n');
  const scenarioSections = SCENARIOS.map((s) => `### ${s.title}\n\n${s.body}\n`).join('\n');
  const totalLine = data.totals.map((entry) => `${entry.shell} ${entry.score.toFixed(2)}`).join(' / ');
  return `# Qraft 四壳对比分析：Tauri / GPUI / Rune / NSH

> 快照日期 **${data.snapshotDate}** · 代码基线 \`main @ ${data.baseline}\` · 版本 0.3.8
> 本文件由 \`node scripts/four-shell-scorecard.mjs --out docs/four-shell-comparison-2026-12-23.md\` 生成，
> 评分数据、权重、1–10 分档规则与证据同源；复算命令：\`node scripts/four-shell-scorecard.mjs\`（或 \`--json\`）。
> 说明：2026-12-20 第 52 轮四壳快照为 Tauri 88.55 / GPUI 82.20 / Rune 85.25 / NSH 77.85；2026-12-21 第 55 轮快照为
> Tauri 89.00 / GPUI 82.70 / Rune 86.70 / NSH 77.75；2026-12-22 第 56–60 轮快照为 Tauri 89.00 / GPUI 90.80 / Rune 93.50 / NSH 78.60；
> 本报告在 2026-12-23 第 64 轮三壳可访问性/性能收口（GPUI 690 tests、IME 组合提交 + 系统高对比断言、Setup 重打 17.45MiB；Rune 635 tests、系统强制配色 + IME 组合断言；NSH 326 tests、ext 278、原生 systemContrast + IME 组合提交、Setup 16.40MiB；外部 NVDA/真机输入法/签名/多平台资产维持 BLOCKED）
> 后重评：${totalLine}。旧 \`docs/four-shell-comparison-2026-12-21.md\` 与
> \`docs/three-shell-comparison.md\` 保留历史快照，最新读数以本文件与脚本为准。

## 模块 1 · 填写说明

1. **评分对象**：Qraft 四壳当前交付状态（Tauri v2 参考壳、GPUI 原生壳、Rune 原生壳、NSH 0.10 TSX+Rust 壳），
   不是框架理论上限。Tauri 是冻结参考基线，但基线项也可能低于 10 分（如 P2 内存 2 分）。
2. **评分区间与取档**：每个细分项 1–10 分，分数越高越好，允许 0.5 步进；每项给出
   「1–3 / 4–6 / 7–8 / 9–10」四档判定规则。**统一取档规则**：先按证据归入档位；9–10 档全部满足且 A 证据取 10，
   全部满足但有 B 证据或单项外部 gate 取 9.5–9；7–8 档全部满足取 8，同时满足一项 9–10 门槛取 8.5；
   4–6 档全部满足取 6，满足大部分取 5.5–5，仅核心取 4.5–4；1–3 档按缺失程度取 3–1。
   不因主观印象跨档加分；缺少 A/B 证据只允许降档。
3. **证据等级**：A = 当前版本代码/本轮实测；B = 项目验收或性能基线文档中的测量记录（本轮未复跑）；
   C = 官方文档/架构推断（未在本机实测）。缺少 A/B 证据时只允许降分，不允许升分。
4. **1–10 分逐分锚点（统一套用到全部 19 项的四档规则）**：

| 分值 | 通用判定锚点 |
| ---: | --- |
| 10 | 满足该项 9–10 档全部门槛，有 A 级证据，且无已知缺口 |
| 9 | 满足 9–10 档全部门槛，但证据为 B 级、存在单项外部 gate，或在该档质量/波动上留有余量 |
| 8 | 满足 7–8 档全部门槛，9–10 档核心门槛仍未达成 |
| 7 | 满足 7–8 档主门槛，但存在明确单项缺口（如缺 LSP/补全/吸顶之一） |
| 6 | 满足 4–6 档全部门槛，7–8 档缺一项以上关键门槛 |
| 5 | 满足 4–6 档核心门槛，但仍缺主要能力（如仅两外观、仅基础联动） |
| 4 | 仅满足 4–6 档最低门槛（基础接线/部分可用） |
| 3 | 满足 1–3 档全部门槛（基础可用但能力原始） |
| 2 | 仅满足 1–3 档部分门槛（明显短板） |
| 1 | 对应能力缺失或完全不可用 |

> 允许 0.5 步进：0.5 表示相邻两个整数锚点之间的状态（如 8.5 = 7–8 档全部满足且达成一项 9–10 门槛；9.5 = 9–10 档全部满足但存在一项外部/B 级保留）。任何 0.5 分必须在模块 5 的判定依据中写明触发条件。

5. **折算规则**：分项折算分 = 原始分 ÷ 10 × 分项权重；维度折算分 = 该维度全部分项折算分之和；
   维度原始均分 = 该维度分项原始分算术平均（仅展示，不用于总分）；总分 = 19 项折算分之和（满分 100）。
   权重合计 100，维度权重 UI 30 / 功能 40 / 性能 30；脚本 \`validate()\` 强制校验。
6. **权重分配依据**：按本项目日常使用优先级 **${priority}** 分配。功能覆盖权重最高（40），
   因为四壳的价值首先是把 46 个工具与文档工作流真正做好；UI 表现力 30，因为主题/壳层/编辑器/富内容
   每日可见且是 Tauri 参考壳的主要护城河；运行时性能 30，因为原生壳相对 WebView 的核心收益是启动/内存/CPU。
7. **日常使用优先级**：**${priority}**（用于权重与产品定位，不与总分排序绑定；Tauri 仍是默认多平台发布壳，
   GPUI 是成熟度最高的 Windows 原生替代，Rune 是主迭代的 Windows 轻量候选，NSH 是 TSX+Rust 生态试验壳；
   性能或总分反超不自动改写日常主力顺序，需另行产品决策）。
8. **不可比项与限制**：
   - 性能读数协议/时段不同：Tauri 164ms 为历史热缓存进程→主窗口；GPUI/Rune 本轮统一协议探针为 external/firstFrame/整树 RSS；
   - 性能读数协议/时段不同：Tauri 164ms 为历史热缓存进程→主窗口；GPUI/Rune 本轮统一协议探针为 external/firstFrame/整树 RSS；NSH 为 2026-12-23 第 62 轮重建包 3 轮 external/单进程 RSS（410.3ms / 84.71MB / 0%，负载 26%→11%）；本报告保留口径，不直接相减排序；
   - 可访问性四壳均未完成 NVDA 真机清单；三壳第 64 轮补齐 IME 组合/提交与系统高对比/强制配色自动化验证，U5 取 8.5（NVDA/真实输入法真机外部 BLOCKED，无 9–10 分满分）；
   - macOS/Linux 真机、签名/公证未完成，属外部 gate，不计相对分差；
   - 46/46 是注册覆盖不是能力平价，能力深度看 F2/F3 证据；
   - Rune 第 64 轮：系统高对比/强制配色接入（\`apply_system_contrast\` + \`kit_accessible\`）与 \`sidebar_search_commits_ime_composition\`；\`cargo test --locked\` **635 passed / 0 failed / 2 ignored**、fmt/clippy/parity 24/24/i18n/ledger 101 行 95/6/0 = 5.9% 全绿；release 沿用第 59 轮产物（exe 64,216,576 B / zip 25,732,248 B / Setup 19,496,863 B）。
   - GPUI 第 64 轮：系统高对比接入（\`apply_high_contrast\` + 启动 \`system_contrast()\`）与 IME 组合/提交回归；\`cargo test --locked\` **690 passed**、fmt/clippy/parity 20/20/i18n 0 违规/ledger 106 行 102/4/0 = 3.8% 全绿；release 沿用第 62 轮产物（exe 71,058,432 B / zip 25,263,776 B / SBOM 1052；Setup 第 64 轮重打 18,302,127 B / 17.45MiB；\`gpui-perf\` external 中位 262ms / firstFrame 272ms / RSS 76.6MB / 空闲 CPU 0%；UIA 65/64/0；长会话 3 轮稳态 +3.5%）。
   - NSH 第 64 轮：系统高对比 token（原生 \`systemContrast()\` + \`highContrastTokens\`）与 IME 组合/提交（\`app.compose\` → Enter）回归；隔离 \`nsh test\` **326 passed / 0 failed**、\`nsh check\` 0 错、ext **278 passed**、parity 16/16、ledger 101 行 94/7/0 = 6.9%；release 沿用第 62 轮包（exe 55.37MiB / zip 21.56MiB / SBOM 465 / \`latest.json.sig\`；Setup 第 64 轮新增 17,199,487 B / 16.40MiB；\`nsh-perf\` 410.3ms / 84.71MB / 0%；UIA 82/52/0；长会话 3 轮 +0.15%）；真实 Release 端到端与 NVDA/真机 IME 仍 BLOCKED。
9. **复算与追溯**：执行 \`node scripts/four-shell-scorecard.mjs\` 可复算全部加权；
   \`--json\` 输出结构化数据；\`--out <path>\` 重新生成本报告。修改分数/权重后校验失败会直接退出非 0。
   **本次独立复核修订（2026-12-23）**：按既定四档规则统一纠正四处取档口径——F4 原生三壳 8.0（缺 ≥5 平台发布资产）、F5 NSH 8.0（缺用户导出/版本化迁移往返测试）、F7 三壳 8.5（缺多平台发布资产/签名）、P4 Rune 7.0→8.0（24.54MiB 单平台与 GPUI/NSH 同档）；修正后 Tauri 89.00 / GPUI 95.15 / Rune 96.55 / NSH 93.30。
   
### 1.1 本轮代码与构建产物快照

| 壳 / 版本 | 最新产物 | 本轮验证说明 |
| --- | --- | --- |
${artifactRows}

### 1.2 本轮实际复核动作

- 本次独立复核（2026-12-23）：复跑三壳测试 GPUI **690 passed / 0 failed**、Rune **635 passed / 0 failed / 2 ignored**、NSH ext **278 passed / 0 failed**；逐项复跑 GPUI parity 20/20、i18n、能力台账、\`check-gpui-budgets --strict\`（exe/zip/installer）与 release-assets；Rune parity 24/24、i18n、台账、release-assets；NSH theme、台账、release-assets、parity **15/16**（唯一失败为当前 shell PATH 无 nsh 0.10.1 CLI；第 64 轮验收记录在隔离环境为 16/16）；\`check-three-shell-external\` PASS 0 / BLOCKED 13。全部本地 release 资产 SHA-256 重算与清单一致；Tauri v0.3.8 GitHub Release 经 API 实测 15 个六平台资产。
- 第 63 轮执行（2026-12-23）：GPUI Markdown 预览 HTML 块内联编辑（686 tests ×2、parity 20/20、i18n 0 违规、台账 102/4/0 = 3.8%）；Rune 富文本 HTML 块编辑 + 幻灯片图片 + xlsx 行跨合并（632 tests、parity 24/24、i18n 1273 对、台账 95/6/0 = 5.9%）；NSH 隔离 \`nsh test\` 322 passed ×2、\`nsh check\` 0 错、ext 277 passed、parity 16/16、台账 94/7/0 = 6.9%；本轮未重建三壳 release。
- 复跑静态 parity：\`check-gpui-parity --release\` 20/20、\`check-rune-parity --release\` 24/24（含发版 24/24）、
  \`check-nsh-parity\` **第 64 轮隔离 nsh 0.10.1 PATH 下 16/16**（本次本机 PATH 无 nsh CLI 时 15/16，仅 CLI 版本检查失败）；\`check-three-shell-external\` 仍 PASS 0 / BLOCKED 13（状态与声明一致）。
- 第 55 轮计划执行（2026-12-21）：NSH 全量 test **300 passed / 0 failed**（隔离目录重置后 38.2s）、\`nsh package\` 34m51s、
  便携 zip 32,868,005 B、资产校验 PASS、\`nsh-perf\` **BUDGET_OK** 389.7ms / 83.86MB / 0%；GPUI 重建 43m33s、
  \`cargo test --locked\` **652 passed**、统一协议 557/585ms / 79.21MB / 0%（A/B 旧默认档 634ms）；Rune 统一协议 77/33.3ms / 72.23MB / 0%
  （负载 1%→0%）、便携 zip 预算书面调至 ≤30MiB；NSH JSON 精度告警/比较差异块应用、NSH 签名脚本 + dxcompiler 口径收口。
- 第 62 轮执行（2026-12-23）：GPUI Base64 PDF 首页预览（684 tests ×2，release 重建 21m49s，启动 262/272ms，UIA 65/64/0，长会话稳态 +3.5%）；Rune 修复 shared Office Slide 编译断点（632 tests，clippy/fmt 通过），新增 UIA 走查 75/35/0，安静窗口 external 74ms/首帧 33.6ms/RSS 68.46MB/CPU 0%；NSH profile.runner z 重建（exe 55.37MiB / zip 21.56MiB / archive 34.21MB）、Office 幻灯片图片、UIA 82/52/0、长会话 3×46 工具稳态 +0.15%、启动 410.3ms/84.71MB/0%；三壳 U4/F2/U5 及 NSH F3/P4/P6、Rune F5/F6 按 rubric 顶档复核。
- 第 61 轮执行（2026-12-23）NSH：N1–N10 全量交付——7 套主题+System+WCAG 断言、Storage 跨窗回写+菜单键盘、内建语言服务+粘性/Minimap/括号着色、Office Word/xlsx 版式还原、可访问性 role/焦点环/清单、视觉矩阵 8 场景×2 宽度 16/16 非空 RMSE 0%（CI 接线）、能力台账 100 行 8.0% 降级、publicKey 签名清单与三平台 hosted compile 诊断矩阵、release 重建 406ms 启动/84.79MB/0% CPU、qraft-core 36.8μs、长会话 92 次打开稳态 −0.03%；隔离 nsh test **319 passed / 0 failed**、parity **16/16**。
- 第 56 轮执行（2026-12-22）：GPUI 升级 gpui-kit 1.1.0（gpui 0.3.0，lock 移除 zed-xim）并恢复 5 档字号 × 5 档字重设置（\`apply_typography\` 恢复 rem/字重，默认 Linear 15px/400 外观不变），\`cargo test --locked\` **652 passed**、parity 18/18、release 重建 19m01s、\`gpui-perf\` external 528ms / firstFrame 466ms（≤550ms 门禁通过）/ RSS 69.1MB / CPU 0.31%（负载 71%）；NSH（nsh 0.10.1 最新；nightly 2026-12-21 仍 0.10.0 不兼容不采用）补齐 JSON 多文档工作区、文本比较多文档 + 选项持久化、全局搜索分组/行内高亮/分页/逐文件替换、编辑器词级补全（隔离 \`nsh test\` **304 passed** × 重复复跑、parity 13/13、\`nsh package\` + 便携 zip + 资产校验 PASS、\`nsh-perf\` **346.7ms / 85.17MB / 0% BUDGET_OK**）；UI 优化（窄窗工具栏换行、TabStrip tablist/tab/selected、GPUI \`accessibility_id\`）。
- 此前轮次验证 Rune：\`bash scripts/check.sh\` ×2 **589 passed / 2 ignored**；59 场景 ×1200×800 与 24 张窄宽截图全非空；
  视觉矩阵 6/6 通过；release 构建 51m07s、exe 77,379,584 B、便携 zip 30,862,883 B（29.43MiB）、verify-portable 5/5。
- 未复跑项：Tauri 参考壳本地无 release exe（冻结不改），沿用 B 证据；GPUI Setup 安装器仍为 2026-12-16 包（本轮只重建便携/exe）；NSH 真实 Release 下载→验签→安装端到端与 NVDA/IME 为外部 blocked（publicKey 与本地签名清单已落盘）。

## 模块 2 · 评分维度定义

| 维度 | 权重 | 定义 |
| --- | ---: | --- |
${dimRows}
### 2.1 1–10 分档判定规则（19 项）

| 子项 | 权重 | 1–3 分 | 4–6 分 | 7–8 分 | 9–10 分 |
| --- | ---: | --- | --- | --- | --- |
${rubricRows}

## 模块 3 · 权重分配依据

- **维度层**：功能覆盖 40 > UI 表现力 30 = 运行时性能 30。日常使用优先级 ${priority}，因此参考基线
  Tauri 的能力深度与文档工作流权重最高；UI 与性能同权，体现「原生壳用 UI 与性能换 WebView 生态」的取舍。
- **分项层**：单个工具能力深度（F2，10%）与文档工作流（F3，9%）权重最高；启动（P1，7%）、内存（P2，6%）、
  壳层（U2，6%）、富内容（U3，7%）、编辑器（U4，7%）、系统集成（F4，6%）为第二梯队；包体/执行路径 5%；
  主题/数据契约/空闲 CPU 4%；可访问性/视觉证据/i18n/发行闭环/长会话 3%。权重反映「每天用得到」与
  「发布/质量门槛」之间的差异，不按框架偏好分配。

| 维度 | 分项 | 权重 | 分配依据 |
| --- | --- | ---: | --- |
${rationaleRows}

## 模块 4 · 评分结果汇总

### 4.1 总分与维度汇总（100 分制）

| 维度（权重） | 指标 | Tauri | GPUI | Rune | NSH | 相对 Tauri 判定 |
| --- | --- | --- | --- | --- | --- | --- |
${summaryRows}
| **100 分制总分** | 加权求和 | ${totalCells} | 按本项目日常使用优先级排序：${priority} |

> 得分排序：${data.totals
    .slice()
    .sort((a, b) => b.score - a.score)
    .map((entry) => `${entry.shell} ${entry.score.toFixed(2)}`)
    .join(' > ')}。产品日常优先级与得分排序解耦，理由见模块 1 第 7 条与模块 6。

### 4.2 分项明细（原始分→折算分）

| 分项 | 名称 | 权重 | Tauri | GPUI | Rune | NSH | 9–10 档门槛 |
| --- | --- | ---: | --- | --- | --- | --- | --- |
${detailRows}

> 折算公式：原始分 ÷ 10 × 权重。例：F2 权重 10，原始分 8.0 → 8.00 分；U3 权重 7，原始分 8.0 → 5.60 分。

### 4.3 权重与折算复算校验

- 权重合计：**${data.items.reduce((sum, item) => sum + item.weight, 0)}**；
  维度权重：${data.dimensions.map((d) => `${d.name} ${d.weight}`).join(' / ')}。
- 总分复算：${data.totals.map((entry) => `${entry.shell} ${entry.score.toFixed(2)}`).join(' / ')}。
- 脚本校验：19 项权重/维度/分数范围/0.5 步进/四档规则/证据/相对判定全部通过。

### 4.4 分维度结论

- **UI 表现力（30%）**：${DIMENSION_CONCLUSIONS.UI}
- **功能覆盖（40%）**：${DIMENSION_CONCLUSIONS.F}
- **运行时性能（30%）**：${DIMENSION_CONCLUSIONS.P}

## 模块 5 · 逐项判定依据（项目证据 + 实测/文档）

| 分项 | 判定依据 |
| --- | --- |
${evidenceRows}

## 模块 6 · 各壳最优适用场景

${scenarioSections}

## 模块 7 · 优化计划表

> 以本轮评分为准，按「先收口当前版本、再补结构差距、最后处理外部 gate」排序。截至 2026-12-21：Rune N5/N6、界面细节、偏好导入/导出与包体预算复核、GPUI 自定义强调色源码重建（652 tests）与主题/启动决策、NSH 第 61 轮主题/壳层/语言服务/Office 版式/视觉矩阵/能力台账/签名清单与 release 重建、统一性能协议与外部 gate 复核均已落地（见 \`prd/rune-migration/52-round54-verification.md\`、\`prd/rune-migration/53-round55-package-budget.md\`、\`prd/gpui-migration/69-round55-build-decision.md\`、\`prd/nsh-migration/07-n11-local-refresh.md\` 与账本）；下表为剩余结构长尾与外部 gate。

| 优先级 | 对象 | 优化项 | 对应分项 | 验收标准 |
| --- | --- | --- | --- | --- |
${planRows}

## 模块 8 · 框架特性与官方文档依据

| 壳 | 技术栈与锁定来源 | 官方特性 / 项目证据 |
| --- | --- | --- |
${docRows}

### 8.1 结论边界

- 本报告评分对象是 **Qraft 当前四壳交付状态**，不是 GPUI / Rune / NSH / Tauri 框架理论上限；
- 性能数字只用于同口径比较；不同日期/协议/负载的读数已在证据表注明，不能直接相减；
- 外部签名、公证、macOS/Linux 真机、NVDA/IME 真机仍为 BLOCKED，不因本报告而视为完成；
- 第 64 轮复核：GPUI 690 tests + IME 组合/提交 + 系统高对比断言 + Setup 重打 17.45MiB（ledger 102/4/0 = 3.8%）；Rune 635 tests + 系统高对比/强制配色 + IME 组合断言（ledger 95/6/0 = 5.9%）；NSH 326 tests + ext 278 + 原生 systemContrast/IME 组合提交 + Setup 16.40MiB（ledger 94/7/0 = 6.9%）；三壳 fmt/clippy/test/parity/i18n/ledger/release-assets 全绿，release exe/便携包沿用既有产物未重建（GPUI 沿用第 62 轮、Rune 第 59 轮、NSH 第 62 轮，尚未含第 63–64 轮源码改动，列入 P0 刷新计划）；本次严格复核后 scorecard 复算 Tauri 89.00 / GPUI 95.15 / Rune 96.55 / NSH 93.30；外部签名/公证、macOS/Linux 真机、NVDA/真机 IME、NSH 真实 Release 端到端仍按 BLOCKED 登记，未写成已交付。
`;
}

const args = process.argv.slice(2);
const jsonMode = args.includes('--json');
const outIndex = args.indexOf('--out');
const outPath = outIndex === -1 ? undefined : resolve(ROOT, args[outIndex + 1]);
const data = summarize();

if (jsonMode) {
  process.stdout.write(`${JSON.stringify(data, null, 2)}\n`);
} else {
  const text = markdown(data);
  if (outPath) {
    mkdirSync(dirname(outPath), { recursive: true });
    writeFileSync(outPath, text, 'utf8');
    process.stdout.write(`四壳对比报告 → ${outPath}\n`);
  } else {
    process.stdout.write(text);
  }
}
