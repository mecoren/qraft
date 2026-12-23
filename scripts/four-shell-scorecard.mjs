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
const BASELINE = '2026-12-23 第 61 轮 NSH 三核心维度冲分（N1 7 套主题+System 自动档+WCAG 对比度/焦点环断言；N2 Storage 跨窗回写+标题栏菜单 Alt+F/V 键盘操作；N3 内建语言服务（符号/F12/hover/语义补全/诊断）+ 粘性作用域/Minimap/括号着色；N4 Office Word 版式还原+嵌入图片/xlsx 列宽合并；N5 可访问性 role/focus ring/清单；N6 NSH 视觉矩阵 8 场景×2 宽度 + RMSE 门禁 + visual-regression CI；N7 独立能力台账 100 行 8.0% 降级 + check-nsh-ledger；N8 publicKey 签名清单 + 三平台 hosted compile 诊断矩阵；N9 重建 release/签名打包/qraft-core 基准/长会话 RSS 采样/空载 3 轮性能复测）；2026-12-23 第 60 轮 GPUI 冲分（N1 7 套主题+焦点环/WCAG 断言；N2 内建语言服务符号/F12/语义补全/诊断；N3 Office Word 版式+嵌入图片/xlsx 列宽合并、Markdown front matter/内联 HTML/alerts/任务回写；N4 可访问性键盘/角色断言；N5 独立能力台账 104 行 7.7% 降级 + 独立双语扫描 + parity 20/20；N6 性能/包体/发行复测）；2026-12-23 第 61 轮 GPUI 继续冲分（N1 移除 DirectWrite 缺失字体全量扫描，启动 firstFrame 271ms / RSS 77.1MB / CPU 0%；N2 Office PPT 图片 + xlsx 跨行合并 + Markdown 表格网格编辑；N3 i18n 独立扫描 0 违规（2351 键/key 字面量/生成数据）+ 允许清单；N4 UIA 真实树 65 节点/64 交互/0 未命名；N5 长会话 36 切换稳态 +3.3%；N6 release 重建 + SBOM 1052 组件 + 便携 zip/SHA256 校验；GPUI 94.55）；2026-12-22 第 56/57/58/59 轮交付（GPUI 升级 gpui-kit 1.1.0 + 恢复 5 档字号/字重；NSH 多文档工作区/搜索增强/词级补全 + release 重打包；Rune 第 58 轮 dev 9c801146bf 三阶段交付；Rune 第 59 轮冲满分：N1 qraft-core 直连基准 25.2μs/无 IPC、N2 内建语言服务、N3 Markdown 富文本扩展 + Office 版式、N4 焦点环与 WCAG 断言、N5 独立能力台账 101 行 8.9% 降级 + 三平台 hosted 编译矩阵 + 发版资产核验、N6 包体 opt-level="s" 与跨壳往返）';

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
    scores: [10, 9, 9, 9.5],
    evidence:
      'Tauri：TipTap WYSIWYG + pdf.js 表单/标注 + Office 版式（docx-preview/SheetJS）+ Mermaid/KaTeX + DOMPurify HTML。GPUI：PDF 连续页虚拟化 + 表单/标注/提取/合并、Mermaid/KaTeX、白名单内联 HTML；第 60 轮 N3 的 Office Word 版式 + xlsx 列宽/跨列合并、Markdown front matter/内联 HTML/alerts/任务回写继续保留；第 61 轮补齐 Office 幻灯片图片解析与渲染（logic/office.rs slide rels + ppt/media；office_editor role=Image）、xlsx 跨行合并整块绘制（CAP-07）、Markdown 预览表格单元格网格编辑并回写源码（CAP-08，保留对齐行/CRLF/围栏）；仍无 TipTap 级所见即所得编辑（HTML 块按 CAP-01 降级），9.0 触发：7–8 档全满足且 Office 版式/表格网格/富内容多项 9–10 子门槛达成，保留 0.5 应对完整 WYSIWYG。NSH：TipTap 级 RichEditor WYSIWYG + Mermaid/KaTeX + 白名单 HTML + PDF 表单/标注/提取/合并 + Office 工作区；第 61 轮复用共享 `office_layout` 还原 Word 标题级别/对齐/缩进/段间距/粗斜下划线删除线/字号颜色高亮/表格跨列底纹/嵌入图片与 xlsx 列宽/跨列·跨行合并单元格（`office.open/save` DTO + 版式/段落双视图 + `office_layout_exposes_word_styles_tables_images_and_sheet_merges` 与 `App.test.tsx` 版式测试）；9.5 触发：WYSIWYG / Mermaid / KaTeX / PDF 全工作流 / Office 版式还原全部满足，保留 0.5 余量应对完整 HTML 块级编辑（当前为白名单 HTML 预览）。',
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
    scores: [10, 9.5, 9.5, 9.5],
    evidence:
      'Tauri：Monaco + ts/css/html 语言 worker + Minimap + 吸顶 + 折叠 + 多光标。GPUI：语法高亮/多光标/折叠/查找替换/词级补全/hover/Minimap/吸顶/括号着色/>20MB 只读；第 60 轮 N2 移植内建语言服务 logic/lang_service.rs（Rust/JS/TS/Python/Go/Java/C/JSON/Markdown 文档符号索引、F12 转到定义并选中定义名、符号→关键字→内建语义补全优先合并词级候选、JSON 语法/括号配平/未闭合围栏诊断 + 状态栏诊断徽标 editor-diagnostics-badge，语言变更同步重装 provider）；语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件 9–10 档子门槛全部达成，未接外部 LSP 协议按保守计 9.5。NSH：nsh/base Editor 原生折叠/多光标/查找/大文件/目录树/历史/对比；第 61 轮接通内建语言服务（复用 `lang_service` + `Qraft.langService` 同步小请求：Rust/JS/TS/Python/Go/Java/C/JSON/Markdown 文档符号、F12/Mod-click 转到定义、hover 符号/声明/引用计数、语义补全与词级合并、JSON/括号/Markdown 诊断 + 状态栏诊断徽标，按内容/语言缓存且超 1M 字符降级），补齐粘性作用域条、Minimap 缩略图、括号配对四色着色、`editor-goto-definition` 工具栏按钮与 UI/纯函数回归；9.5 触发：语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件全部达成，未接外部 LSP 协议按保守留 0.5。',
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
    scores: [7, 8, 7, 7],
    evidence:
      'Tauri：DOM/ARIA + Radix 原语，NVDA 未执行。GPUI：AccessKit/aria/UIAutomation 接线，第 60 轮补齐全部 7 档主题 + 4 强调色 WCAG 对比度与焦点环 ≥3:1 自动断言、主按钮前景对比度自适应、主题预设按钮 Enter/Space/方向键/Tab 键盘路径与焦点环、Office 版式文档/标题 role 断言、编辑器诊断徽标 role=Alert；第 61 轮补侧栏 role=Navigation +「工具导航」可读名称（sidebar.rs）、标题栏三窗控可读名称回归（sidebar_and_titlebar_expose_accessible_names），新增 scripts/gpui-a11y.ps1 经 AccessKit→UIAutomationClient 实读 release UIA 树 65 节点 / 64 交互 / 0 未命名（非 NVDA，dist/gpui-a11y-r61.json）；NVDA/IME 真机清单仍未执行（外部环境 BLOCKED），8.0 触发：7–8 档全满足（DOM/ARIA + 原语键盘语义 + 焦点环/WCAG/缩放 + UIA 树 A 证据）。Rune：rune accessibility feature、约 140 处 role/label、可录制快捷键与焦点归还；第 53/54 轮补全全局快捷键连发过滤、错误横幅 role=alert + assertive live、侧栏 navigation/current、分类 expanded、全量输入 label、tablist/selected/pressed、分页按钮可读 label 与更新忙碌防误关；第 59 轮 N4：焦点环由 50% 提至 90% 主题色（叠加后对比度 Obsidian 3.79 / Daylight 3.30 ≥3:1，WCAG 2.4.11），`accessible_focus_ring` 为低对比自定义强调色自动混亮，`Theme` 主按钮前景按对比度自动选择深/浅墨色，新增 `all_palettes_meet_wcag_contrast_and_focus_ring_thresholds` 自动断言全部 7 档+4 强调色（正文 ≥7:1 / 次文本 ≥4.5:1 / 主按钮 ≥4.5:1 / 状态色 ≥3:1 / 焦点环 ≥3:1）；Word 版式页与标题暴露 `role=document/heading`，UIA 树断言覆盖；键盘路径（模态焦点陷阱、Tab/Enter/Space/Esc、标签切换、焦点归还）回归全绿；NVDA/IME 真机依赖外部环境仍 BLOCKED（清单记录于验收文档），7.0 落 7–8 档「DOM/ARIA + 键盘语义，NVDA 未执行；焦点环/高对比/缩放有证据」。NSH：第 61 轮补齐侧栏 `role=navigation`、导航/分类/工具行 `role=button` + `selected/expanded`、标签 `role=tablist/tab/selected`、弹层 `role=dialog` + 名称、标题栏 `role=menubar` + `expanded`、Word 标题 `role=header`、诊断/hover `role=status`、全部 `Btn`/列表行/标签/菜单焦点环；7 套预设 + 自定义强调色 WCAG 对比度/焦点环 ≥3:1 自动断言通过，`Alt+F/Alt+V` 菜单键盘路径与 5 档字号缩放回归通过，清单见 `prd/nsh-migration/11-a11y-checklist.md`；7.0 触发：DOM/ARIA + 原语键盘语义 + 焦点环/高对比/缩放有 A 证据，NVDA/IME 真机依赖外部环境仍 BLOCKED。`node scripts/check-three-shell-external.mjs` 仍为 PASS 0 / BLOCKED 13。',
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
      '四壳均 46/46 工具注册且目录一致；本轮复跑：`check-gpui-parity --release` 20/20、`check-rune-parity --release` 23/23（tools 46/46、versions 0.3.8、shortcuts 46/46、todo 0）、`check-nsh-parity` 16/16（nsh 0.10.1 (b799cb0) 隔离 PATH 下复跑；含主题 WCAG、能力台账、视觉矩阵/发版签名门禁）；版本号经 `scripts/bump-version.sh` 单一来源同步。',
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
    scores: [10, 9.5, 9.5, 9.5],
    evidence:
      'Tauri 为完整参考（46 工具，JSON 树/表格/历史/修复、正则调试器、比较块复制、证书/公钥、图片批处理等）。GPUI 旧 1267 行组件级台账已含架构映射计数（43.8%）；第 61 轮能力级独立台账 prd/gpui-migration/71-capability-ledger.md（scripts/check-gpui-capability-ledger.mjs 校验 46/46 工具、ID 唯一、证据 file:line 落界）：**105 行 = 已实现 100 / 降级 5 / 砍掉 0，降级+砍掉 4.8% ≤30%**，CAP-03/07/08 转已实现（PPT 图片、xlsx 跨行合并、Markdown 表格网格编辑）；剩余边界 Markdown HTML 块富编辑、外部 LSP、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF；9–10 档「≤30% 降级/砍掉且核心工作流完整」满足，因仍有 5 项书面降级边界保留 0.5 余量计 9.5。Rune 46 工具共享 qraft-core 执行器与 GPUI 纯逻辑，第 53 轮 N4 补齐正则调试器、比较块双向复制、JSON 目标格式转换/精度告警/JSONPath、文本统计 7 项、IPv4 掩码；第 59 轮 N5 新增独立全量能力台账 `prd/rune-migration/60-rune-capability-ledger.md`（`scripts/check-rune-ledger.mjs` 校验 46/46 工具覆盖、ID 唯一、证据 `file:line` 落界）：**101 行 = 已实现 92 / 降级 9 / 砍掉 0，降级+砍掉 8.9% ≤30%**，边界为 Markdown HTML 块富编辑、外部 LSP、PPT 图片/动画、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、工作表行跨合并、编辑器吸顶/参考线、富文本表格网格化；9–10 档「≤30% 降级/砍掉且核心工作流完整」满足，保留 0.5 余量计 9.5。NSH 46 工具专用视图齐全，第 55/56 轮补齐 JSON 精度告警/比较差异块双向应用/多文档工作区、全局搜索分组高亮分页与逐文件替换、编辑器词级补全；第 61 轮新增独立全量能力台账 `prd/nsh-migration/10-capability-ledger.md`（`scripts/check-nsh-ledger.mjs` 校验 46/46 工具、ID 唯一、证据 `file:line` 落界）：**100 行 = 已实现 92 / 降级 8 / 砍掉 0，降级+砍掉 8.0% ≤30%**（边界：Markdown HTML 块富编辑/图片落盘打印、外部 LSP、PPT 图片动画、加密 PDF、Base64 媒体预览、非 Windows 视频转 GIF、旧 Office 二进制版式），并补齐编辑器语言服务/Minimap/吸顶/括号着色与 Office 版式；9.5 触发：≤30% 降级且核心工作流完整满足，保留 0.5 余量计 9.5。',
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
    scores: [10, 10, 9.5, 9.5],
    evidence:
      'Tauri：PDF 表单/标注/提取/合并 + Office 版式 + >20MB 大文件只读 + 40 扩展名关联。GPUI：PDF 表单/标注/提取/合并 + 多文档标签 + >20MB 只读 + 40 关联；第 60 轮 N3 的 Office Word 版式还原（logic/office_layout.rs + office_editor.rs：标题/对齐/缩进/段间距/字符样式/表格跨列底纹/嵌入图片）与 xlsx 列宽/跨列合并继续保留；第 61 轮补齐 xlsx 跨行合并整块绘制与 PPT 幻灯片嵌入图片（logic/office.rs slide rels + ppt/media，office_editor role=Image，对齐参考壳；动画/绝对定位参考壳亦未实现），保留 docx 段落编辑/xlsx 单元格编辑导出；9–10 档「PDF 全工作流 + Office 版式还原 + 大文件 + 文件关联」满足且已知文档工作流缺口清零，计 10.0。Rune：与 GPUI 共享 PDF 表单/标注/提取/合并/页码范围/签名域只读；第 53 轮 N3 补 PDF 跨页全文搜索/连续页当前页同步/缩放、Word 标题大纲与原文档段落重写、幻灯片画布翻页、工作表行号/横向滚动/粘性表头；第 58 轮补齐 Markdown 源码查找/替换/外部修改轮询/保存冲突三选；第 59 轮 N3 补齐 Office 版式还原（`logic/office_layout.rs`：Word 标题/字符样式/对齐/缩进/间距/表格跨列底纹/嵌入图片；xlsx 列宽/合并单元格/数字右对齐）、Markdown 富文本扩展（任务/图片/公式/表格 + HTML 回退）与预览内查找高亮；多文档标签、>20MB 只读、40 扩展名关联齐全；9–10 档「PDF 全能力 + Office 版式 + 大文件 + 文件关联」满足，PPT 版式/富文本表格网格仍为已登记降级，计 9.5。NSH：PDF hayro 懒渲染/表单/标注/提取/合并/全文导出、Office 多标签编辑、大文件只读、40 关联；第 61 轮补齐 Office 版式还原（共享 `office_layout`：Word 标题/字符样式/对齐/缩进/间距/表格跨列底纹/嵌入图片，xlsx 列宽/跨列·跨行合并）与版式/段落双视图；9.5 触发：PDF 全工作流 + Office 版式还原 + 大文件 + 40 关联全部满足，旧格式/PPT 图片动画按已登记边界保留 0.5 余量。',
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
    scores: [9.5, 9, 8.5, 8.5],
    evidence:
      'Tauri：更新器 + minisign + 40 HKCU 关联 + 单实例 + 窗口态 + 6 平台/架构资产；Windows 签名与 dmg 公证为外部 BLOCKED；9.5 触发：9–10 档功能全满足，但签名/公证为单项外部 gate。GPUI：复用 Tauri latest.json + NSIS 验签、40 关联、单实例、窗口态、release workflow 六平台矩阵；实际只验 Windows，未签名；9 触发：9–10 档功能齐备，但仅 Windows 实测 + 外部 gate/B 证据留 0.5–1 分余量。Rune：下载/验签（同 Tauri 公钥与 semver 比对）/NSIS `/P /UPDATE` 安装、40 关联、单实例参数转发、窗口态、popout 独立窗；仅 Windows x64、未签名；8.5 触发：达成 9–10 档除平台矩阵/签名外的全部子门槛，单平台限制不升 9。NSH：nsh/updater + latest.json/latest-nsh.json + GitHub Releases 回退 + 40 HKCU 关联 + 单实例/窗口态/popout；第 61 轮在 `nsh.json` 配置 `updater.publicKey`，`package-windows.mjs` 强制 `NSH_UPDATER_SECRET_KEY` → `nsh update-manifest --key` 生成 `latest.json.sig` 并纳入 SHA256SUMS，`check-nsh-release-assets.mjs` 强制校验签名清单（本地实跑通过）；新增 `nsh-hosted-compile.yml` Windows/Ubuntu/macOS 编译诊断矩阵；8.5 触发：达成 9–10 档除真实多平台发布资产/签名外的全部子门槛，仅 Windows x64 实测 + 安装器未签名 + 真实 Release 下载→验签→安装端到端外部 BLOCKED，不升 9。',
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
    scores: [10, 10, 9, 10],
    evidence:
      'Tauri：config.json + history.jsonl + localStorage 已发布契约与迁移。GPUI：首次从 Tauri localStorage/config 导入，之后 prefs.json，市场矩阵/配置兼容有测试。Rune：独立 `%APPDATA%\\cn.wait.qraft.rune`，支持从 Tauri/GPUI 只读导入（收藏/最近/主题）与 prefs/history 字段兼容，MD/比较/JSON 历史工作区持久化；第 54 轮 N5 偏好导出/导入（`version` 校验、拒绝未来版本、窗口几何保留、即时应用）；第 59 轮 N0+N6：GPUI 新增只读导入 Rune 备份（`parse_rune_backup`/`apply_rune_backup`，字段映射、快捷键转换、未来版本拒绝、测试覆盖），Rune 新增 `export_json_roundtrips_gpui_rune_backup_schema` 断言导出键与 GPUI `RunePrefsFile` 逐项一致并可 `from_export_json` 往返，叠加既有 `import_from_dir_reads_gpui_and_tauri_without_writing_back`，形成 Rune↔GPUI↔Tauri 迁移测试闭环（Tauri 参考壳冻结不写入）；9–10 档「双向兼容/迁移测试 + 已发布格式不破坏」基本满足，Tauri 侧不读 Rune 备份按保守计 9.0。NSH：prefs.json 与 GPUI 同格式合并写回、tool prefs + 工作区持久化，边界文档化。',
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
    scores: [10, 10, 9.5, 10],
    evidence:
      'Tauri：2342 keys + `en-locale-sweep` 强制扫描 + 双更新日志。GPUI：2351 keys 生成式双语表 + 目录/关于/search/regex，gen-* --check 一致；第 60 轮 N5 新增 scripts/check-gpui-i18n.mjs 独立扫描；第 61 轮升级为生成表 missing-from-source=0、key 字面量 2214 处全命中、生成式双语数据（catalog/search/about）成对且英文无中文、生产源码中文硬编码 0 违规 / 透明允许清单 101 处（8 类：手动双语表/语言自名/示例文档/技术诊断等），同步修复 Base64 滤镜标签、Markdown 任务 aria/图片占位、tree 错误码、7 处工具服务错误与 JSON 回退标签；ci.yml/parity 接入 search/regex 生成物（20/20）；10.0 触发：全量中英 + CI 扫描 + 双更新日志 + 文档 + 0 违规自动门禁全部满足。Rune：46 工具/壳层/浮层内联 `bi(lang, zh, en)` 双语成对 + 共享 GPUI 生成表（2342 键）用于工具目录/正则模板，`check-rune-parity --release` 校验生成物与双更新日志；第 59 轮 N0 新增独立 `scripts/check-rune-i18n.mjs` 扫描（**1278 对 bi + 21 处动态转发 + 27 快捷键 + 25 正则 + 2 模板 + 2342 生成键，全部通过**），并接入 `ci.yml` rune-static、`release.yml` rune-parity 与 `release.mjs --check`；9.5 计（全量中英 + CI 扫描 + 双日志/文档，保留 0.5 余量应对非 key 内联文案人工审校）。NSH：GPUI 2342 键 + 补充 512 条双语 + 13 项 parity 含 zh/en key 命中检查（nsh 0.10.1 (b799cb0) 环境 13/13，zh/en 2342 键一致 + EXTRA 512 + EXTRA_KEYS 13 全命中）。',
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
    scores: [10, 9, 9, 9],
    evidence:
      'Tauri：GitHub Release 六平台资产 + latest.json + minisign + SBOM/校验 + release workflow + rc/灰度/回滚。GPUI：便携 zip + SBOM（本地 1052 组件；CI cargo-cyclonedx）+ SHA256 校验 + 体积门禁 + 六平台 release workflow；第 61 轮新增 scripts/gpui-sbom.mjs，dist/gpui-r61-release 便携 zip（25,262,097 B / 24.09MiB，sha256 df549a3f…1289ee）+ SBOM + SHA256SUMS 经 check-gpui-release-assets 重算与 SBOM 结构校验通过；Windows 实测，Setup 因本机无 makensis 沿用 2026-12-16 包；9.0 触发：便携/校验/SBOM/体积门禁/六平台 workflow/灰度回滚文档满足，仅 Windows 实测与未签名保留 1 分。Rune：便携 zip/NSIS Setup + SHA256 + SBOM（526 组件）+ VERSIONINFO/git/rune 快照 + `verify-portable --require-clean` 5/5 + release/installer 脚本与 CI 自托管编译/发布 + rc 文档；第 59 轮 N5 新增 `scripts/check-rune-release-assets.mjs`（校验 zip/Setup/SHA256/SBOM/版本/预算 24.54MiB≤31MiB、18.59MiB≤24MB 通过）并扩展 `rune-hosted-compile.yml` 为 Windows/Linux/macOS 三平台含 release 无打包编译矩阵（诊断 continue-on-error，本轮未在外部 runner 实跑），`ci.yml`/`release.yml` 接入 i18n 与能力台账门禁；仅 Windows x64 发布、未签名（Authenticode/公证外部 BLOCKED）；9 分：发行校验与 CI 门禁子门槛满足，单平台与签名缺口保留 1 分。NSH：第 61 轮重建 `dist/nsh`（便携 zip / 更新归档 / Qraft.exe / SBOM 465 组件，`check-nsh-release-assets` PASS 且校验签名清单 `latest.json.sig`）；`nsh.json` 配置 `updater.publicKey` + 本地 `NSH_UPDATER_SECRET_KEY` 实跑签名清单；release workflow 构建 NSIS Setup + SHA256 复算 + 资产校验，新增 `nsh-hosted-compile.yml` 三平台编译诊断矩阵，发版文档含 rc 灰度/回滚预案；9.0 触发：便携/Setup+校验+SBOM+版本元数据+CI 发版+资产校验+签名清单+灰度/回滚满足，仅 Windows x64 发布、安装器未签名与真实 Release 端到端外部 BLOCKED，保留 1 分。',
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
    scores: [9, 8, 9.5, 6],
    evidence:
      'Tauri 164ms（热缓存，进程→主窗口）。GPUI：2026-12-23 第 61 轮 release（exe 71,057,920 B / 便携 zip 25,262,097 B）`gpui-perf.ps1` 3 轮（`dist/perf-2026-12-23-gpui-r61.json`，负载 27%→38%）：external 294/265/246ms 中位 **265ms**、firstFrame 261/277/271ms 中位 **271ms**、RSS 77.2/77.1/77.1MB、空闲 CPU 0/0/0%；启动 trace app-init 483→172ms（移除 DirectWrite 缺失字体全量字体扫描），platform-new 39ms / run-callback 167ms / window closure 138ms / shell 8ms；进入 180–300ms 档，计 8.0（≤550ms 门禁余量 279ms）。Rune：Round 58 release（78,819,840 B）统一协议 3 轮中位 60ms external / 30.6ms first frame（`dist/perf-2026-12-22-rune.json`）；第 59 轮 N6 以 `opt-level = "s"` 重建 release（exe 64,216,576 B）后，`three-shell-perf.ps1 -Shell rune -Rounds 3` 两次采样：`dist/rune-r59/rune-perf-r59.json`（负载 25%→74%）中位 192ms external / 113.5ms firstFrame / 69.54MB / 0%；`rune-perf-r59-retry.json`（负载 31%→13%）中位 272ms external（首轮冷扫 499ms，热轮 147/272ms）/ **110.3ms firstFrame** / 68.42MB / 0%。firstFrame 中位 110.3ms ≤180ms 且 ≤550ms 预算、RSS ≤100MB、CPU 0%，但 external 受负载/冷扫高于 180ms、相比 Round 58 的 30.6ms 首帧有明显回退，按 9–10 档留余量计 9.5。NSH：2026-12-23 第 61 轮重建包（81,799,680 B）`nsh-perf.ps1` 3 轮启动中位 **406ms**（422.5 / 406 / 374.5，`dist/perf-2026-12-23-nsh.json`，采样负载 17%→31%；RSS 中位 84.79MB、空闲 CPU 中位 0.043%；预算 ≤550ms 通过）→ P1 6（300–600ms 档且门禁通过取 6）。不同协议/负载读数保留口径，不直接相减排序。',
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
    scores: [2, 10, 10, 9.5],
    evidence:
      'Tauri 全进程树 563–572MB / 7 进程（2026-12-16 同协议；旧单主进程 33.2MB + WebView2 约 350MB ≈ 383MB 口径不再单独使用）。GPUI 2026-12-23 第 61 轮重建包统一协议 3 轮 **77.2/77.1/77.1MB（中位 77.1MB，≤80MB target 且 ≤100MB 预算）**（`dist/perf-2026-12-23-gpui-r61.json`，负载 27%→38%，A 证据稳定无已知缺口），10.0。Rune 2026-12-22 统一协议：Round 58 中位 71.56MB；第 59 轮 N6 `opt-level = "s"` 新包两次 3 轮采样中位 69.54MB（69.54/68.42MB，三轮 67.56–69.55MB，≤100MB；历史 83–90MB 波动已登记）。NSH 2026-12-23 第 61 轮重建包 **84.79MB**（三轮 85.07 / 84.67 / 84.79MB、空闲 CPU 0.043 / 0.087 / 0%，`dist/perf-2026-12-23-nsh.json`，采样负载 17%→31%；≤100MB 门槛内，P2 9.5）。四壳均无遥测后台常驻。',  },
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
      'Tauri 0.47–1.4%（同协议 0.31–1.25%，跨 4–6 与 7–8 两档取下档取 6）。GPUI 2026-12-23 第 61 轮重建包 3 轮 0/0/0%（中位 **0%**，`dist/perf-2026-12-23-gpui-r61.json`，负载 27%→38%；按需帧补丁生效，≤0.2% 门槛全部满足），10.0。Rune 2026-12-22 3 轮均 0%（CPU-first 不透明表面规避 AMD DX12 驱动空转）。NSH 2026-12-23 第 61 轮重建包 3 轮 0.043/0.087/0%（中位 0.043%，≤0.2% 门槛，`dist/perf-2026-12-23-nsh.json`，采样负载 17%→31%）。',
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
    scores: [10, 8, 7, 4],
    evidence:
      'Tauri Windows Setup 13.80MB / zip 15.80MB，6 平台/架构资产。GPUI 2026-12-23 第 61 轮重建 release（19m24s）：exe **71,057,920 B（67.77MiB）/ 便携 zip 25,262,097 B（25.26MB / 24.09MiB，sha256 df549a3f…1289ee）**，`check-gpui-budgets --strict` 通过（exe 71.06≤90MB / zip 25.26≤32MB）；`dist/gpui-r61-release` 含 SBOM 1052 组件 + SHA256SUMS（check-gpui-release-assets 通过）；Setup 18,031,313 B 仍为 2026-12-16 体积优化档包（本机无 makensis，未重打）；六平台 release workflow，实际只验 Windows；8.0（24.09MiB 单平台 20–25MiB 档，Setup 未重打且无多平台资产不升）。Rune 第 59 轮 N6 以 `opt-level = "s"` + fat LTO 重建 release（构建 33m40s）：exe **64,216,576 B（61.24MiB）**、便携 zip **25,732,248 B（24.54MiB，sha256 695c959a…413cd，较 Round 58 30.28MiB 降 5.74MiB）**、Setup **19,496,863 B（18.59MiB，降 4.03MiB，≤24MB）**，`verify-portable` 5/5、`check-rune-release-assets` 通过（SBOM 526 组件）；仅 Windows x64 发布（`rune-hosted-compile.yml` 已配 Linux/macOS release 编译诊断矩阵，未在外部 runner 实跑/产出资产）。7.0 触发：单平台 zip 落入 20–25MiB 档（≤31MiB 软目标余量 6.1MiB），Setup/SBOM/verify-portable/资产核验完整；无多平台发布资产与签名不升 8+。NSH 2026-12-23 第 61 轮重建包：Qraft.exe **81,799,680 B（78.01MiB）/ 便携 zip 32,993,594 B（31.47MiB，sha256 b3ee843a…e4126）/ 更新归档 44,208,237 B**（已按 features 剔除无 shader 视图的 dxcompiler.dll），TSX bundle 678.9 KB js / 765.5 KB bytecode；仅 Windows x64 发布资产（新增 `nsh-hosted-compile.yml` 三平台编译诊断矩阵，非发布资产）；`check-nsh-release-assets --dir dist/nsh` PASS（含 `latest.json.sig`）/ SBOM 465；单平台且 zip 25–40MB 档按 4.0 计。',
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
    scores: [8, 10, 10, 9.5],
    evidence:
      'Tauri 长会话 3 轮共 36 次工具切换：全树 564→824MB / 7 进程，keepalive 8 名额使挂载工具恒为 5，增长 36–46% 后不再线性上升。GPUI 大文件只读视图 60 万行/39.4MB 仅增约 7MB、PDF 虚拟化/LRU 缓存、编辑器诊断按内容/语言缓存与补全 10 万字符窗口；第 61 轮新增 `scripts/gpui-long-session.ps1`：同进程 12 工具 × 3 轮共 36 次切换，baseline 77.19MB → 第 1 轮后 steady 132.79MB → final 137.21MB / peak 142.93MB，steadyGrowth 3.3%（≤20% 门禁通过；首轮 +55MB 来自 Markdown 示例首次 Mermaid SVG 字体库缓存，其后有界平台化；`dist/gpui-long-session-r61.json`）；10.0 触发：多轮长会话 + 大文件/流式虚拟化 + RSS 增长有界无回归。Rune 大文件行窗口、PDF 连续页只写可见页位图、虚拟列表有界挂载回归、第 54 轮 release 72.15MB 稳定（Round 52 57.23MB）。NSH 大文件流式行窗口（`nsh test` 100k 行/20MB 只读视图与虚拟行）、PDF 按可见页懒渲染位图缓存、Mermaid 16 条缓存、虚拟列表；第 61 轮新增 `QRAFT_NSH_SMOKE_CYCLE` + `scripts/nsh-long-session.ps1`：2 轮 ×46 工具共 92 次打开，RSS 45.75→峰值 78.83MB，预热后稳态 78.79→78.77MB（−0.03%）、尾部极差 0MB（`dist/nsh-long-session-2026-12-23.json`，`-Enforce` 通过）；9.5 触发：多轮长会话 + 大文件/流式虚拟化验证 + RSS 增长有界无回归满足，样本深度略少于 Rune 计 9.5。',
  },
];

const RELATIVE = {
  UI:
    'GPUI 第 61 轮后 28.35/30：主题/壳层/视觉证据/编辑器维持高分，富内容升 9.0（Word 版式 + PPT 图片 + xlsx 行/列合并 + Markdown 表格网格编辑），可访问性 8.0（UIA 树自动走查 65 节点/0 未命名，NVDA/IME 外部 BLOCKED）；Rune 第 59 轮后主题/壳层/富内容/编辑器/视觉证据基本对齐（富内容 9.0、编辑器 9.5、视觉证据 10），可访问性 7.0 仍受 NVDA/IME 外部 gate 限制；NSH 第 61 轮后主题/壳层/富内容/编辑器/视觉证据接近满分（7 套主题+System/WCAG 对比度、跨窗回写+菜单键盘、内建语言服务+Minimap/吸顶/括号着色、Office 版式、视觉矩阵 16/16 非空且 RMSE 0%），可访问性 7.0 受 NVDA/IME 外部 gate 与完整 HTML 块/外部 LSP 留余量（UI 28.40/30 由脚本复算）',
  F:
    'GPUI 第 61 轮后 38.60/40：能力台账 105 行降级 4.8%，文档工作流 10.0（PPT 图片/xlsx 行合并/Markdown 表格网格），i18n 10.0（生成数据/key 字面量/内联扫描 0 违规），发行 9.0（本地 zip+SBOM+校验通过，仍仅 Windows 实测）；Rune 第 59 轮后核心对齐、能力台账降级 8.9% 且 Office 版式/富内容/迁移/i18n CI 补齐，剩余仅 Windows 单平台、签名/公证外部 gate 与已登记降级项；NSH 第 61 轮后核心对齐：能力台账 100 行 8.0% 降级、Office 版式还原、编辑器语言服务、publicKey 签名清单与 hosted 编译矩阵；剩余 Windows 单平台/未签名与真实 Release 外部 gate（F 37.85/40 由脚本复算）',
  P:
    'Rune 启动/内存/CPU/执行路径/长会话超越，包体/平台落后；GPUI 第 61 轮后 27.60/30：启动 265/271ms（8.0）、内存 77.1MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10（36 次切换稳态 +3.3%）；包体/平台 8.0 仍单平台；NSH 第 61 轮后内存/CPU 达标（84.79MB / 空闲 CPU 0%）、执行路径与长会话补齐 A 证据，启动（406ms）与单平台包体（zip 31.47MiB）仍落后（P 23.75/30 由脚本复算）',
};

const DIMENSION_CONCLUSIONS = {
  UI:
    'Tauri 27.75/30 为参考上限。Rune 28.05/30：第 59 轮 N2 内建语言服务（符号/F12/语义补全/诊断）+ hover/粘性作用域把编辑器升至 9.5，N3 Markdown 富文本扩展 + 预览查找高亮 + Office Word/工作表版式升至 9.0，N4 焦点环 90% 与全调色板 WCAG 对比度自动断言把可访问性 4.5→7.0（NVDA/IME 真机外部 BLOCKED 限制不升 9+），主题/壳层/视觉证据保持 10；结论为“主体基本对齐，外部可访问性真机未闭环”。GPUI 第 61 轮后 28.35/30：主题/壳层/视觉证据 10，编辑器 9.5（内建语言服务，无外部 LSP），富内容 9.0（Word 版式 + PPT 图片 + xlsx 行/列合并 + Markdown 表格网格编辑），可访问性 8.0（WCAG 焦点环/对比度 + UIA 树自动走查，NVDA/IME 外部 BLOCKED）。NSH 第 61 轮后 UI 跃升：7 套主题 + System 自动档 + WCAG 对比度/焦点环自动断言、跨窗回写与菜单键盘、内建语言服务（符号/F12/hover/语义补全/诊断）+ 粘性作用域/Minimap/括号着色、Office 版式还原、16/16 视觉矩阵+RMSE CI；仅 U3 完整 HTML 块、U4 外部 LSP 与 U5 NVDA/IME 外部 gate 留余量，UI 维度由 23.00→28.40（复算）。',
  F:
    'Tauri 39.70/40 为参考上限。Rune 37.30/40：第 53/54 轮补齐正则调试器、比较块复制、JSON 转换/精度告警、PDF 搜索/缩放、Office 大纲/表格；第 59 轮 N5 独立能力台账（101 行、降级+砍掉 8.9% ≤30%）、N3 Office Word/工作表版式与富文本扩展、N0/N6 Rune↔GPUI 迁移与 i18n 扫描接入 CI 使 F2 9.5 / F3 9.5 / F5 9.0 / F6 9.5 / F7 9.0；扣分集中在仅 Windows 单平台与未签名/公证（外部 gate）及已登记降级项，结论为“核心对齐、外部闭环未完成”。GPUI 第 61 轮后 38.60/40：目录/持久化/关联满分，能力台账 105 行降级 4.8%，文档工作流 10.0，i18n 10.0（生成数据/key 字面量/内联扫描 0 违规），发行 9.0（本地便携 zip+SBOM+校验通过，仅 Windows/未签名留 1 分）；剩余 5 项能力降级（HTML 块/LSP/加密 PDF/媒体预览/非 Windows GIF）。NSH 第 61 轮后功能覆盖升至 37.85/40（复算）：独立能力台账 100 行 8.0% 降级 ≤30%、Office Word/xlsx 版式还原、编辑器语言服务、publicKey 配置与本地签名清单、check-nsh-release-assets 强制签名校验、三平台 hosted compile 诊断矩阵与 release workflow 接线；剩余 Windows 单平台/未签名、真实 Release 端到端与已登记 8 行边界。',
  P:
    'Tauri 21.55/30。Rune 28.15/30：启动/首帧 9.5（N6 `opt-level = "s"` 新包两次 3 轮采样 firstFrame 中位 110.3–113.5ms ≤180ms 且 ≤550ms 预算，external 受系统负载 192–272ms 高于 180ms、较 Round 58 的 30.6ms 首帧有回退，留余量）、内存 10（68.42–69.54MB ≤100MB）、空闲 CPU 10（0%）、执行路径 10.0（N1 qraft-core 直连 25.2μs 小输入 ≤0.2ms 且无 IPC）、长会话 10；包体/平台 7.0（zip 24.54MiB、Setup 18.59MiB，较第 58 轮 30.28/22.62MiB 各降 5.74/4.03MiB，进入 20–25MiB 单平台档，仍仅 Windows 单平台与未签名），结论为“总分超越但非全面超越”。GPUI 第 61 轮后 27.60/30：启动 265/271ms（8.0，移除 DirectWrite 全量字体扫描后 app-init 483→172ms）、内存 77.1MB（10）、空闲 CPU 0%（10）、执行路径 10、长会话 10（36 次切换稳态 +3.3%）；包体/平台 8.0（24.09MiB 单平台）仍落后。NSH 第 61 轮后 23.75/30（复算）：内存 84.79MB、空闲 CPU 0%、执行路径 qraft-core 直连 36.8μs（无跨进程 IPC）、长会话 92 次工具打开稳态增长 −0.03%/尾部极差 0MB、启动 406ms（300–600ms 档）、包体单平台 zip 31.47MiB 仍落后；外部签名/多平台资产为 BLOCKED。',
};

const SCENARIOS = [
  {
    title: 'Tauri（默认发布壳 / 多平台参考）',
    body:
      '需要 Windows + macOS + Linux 六平台资产、自动更新验签、40 扩展名关联、完整文档工作流（TipTap WYSIWYG、Office 版式、PDF 表单/标注）与成熟打包链路的用户。接受 WebView2 全进程树约 560–820MB 的内存换取最小安装包（Setup 13.80MB）与 Web 富内容生态。仍是 Qraft 的默认发布壳与参考基线。',
  },
  {
    title: 'GPUI（Windows 优先的原生 GPU 壳）',
    body:
      'Windows x64 上追求原生 GPU、低内存（77MB 级）、低空闲 CPU、无 WebView 的技术用户；已有 Minimap/吸顶/词级补全/hover/括号着色/内建语言服务、PDF 连续页虚拟化与多文档、Office Word/xlsx 版式与 PPT 图片、Markdown 表格网格编辑、7 套主题与 5 档字号/字重；适合大文件编辑与长会话。2026-12-23 第 61 轮 release 启动 external 中位 265ms / firstFrame 271ms、RSS 77.1MB、空闲 CPU 0%；边界：Markdown 非完整 WYSIWYG、无外部 LSP、仅 Windows 实测发布。',
  },
  {
    title: 'Rune（Windows 专用轻量原生壳，主迭代对象）',
    body:
      'Windows 10/11 x64 上需要原生无 WebView、约 68–70MB 级 RSS、0% 空闲 CPU、≤550ms 启动预算，并需要 7 档主题、PDF 表单/标注/提取/合并/搜索/缩放、Markdown 多文档与富文本（任务/图片/公式/表格/预览内查找高亮）、Office 多文档/编辑写回/Word 版式与工作表版式、内建语言服务（符号/F12/语义补全/诊断）+Minimap/吸顶/折叠/多光标、正则调试器、比较块复制、偏好 JSON 备份/跨壳导入导出的用户。第 59 轮 `opt-level = "s"` 将 exe 降至 61.24MiB、便携 zip 24.54MiB、Setup 18.59MiB（仍 ≤31MiB/24MB 预算），代价是首帧由 30.6ms 升至约 110ms（仍 ≤180ms 档）。适合作为 Windows 轻量原生发行候选；不适用：macOS/Linux 发布、PPT 图片/动画版式、完整外部 LSP、NVDA/IME 关键场景与需代码签名的分发。',
  },
  {
    title: 'NSH（0.10 TSX + Rust nshm 混合壳）',
    body:
      '希望用 TSX 快速迭代 UI、同时把重计算留在 Rust nshm 的团队；内置 TipTap 级 RichEditor、DiffView、列表虚拟化与 nsh/updater，46 工具专用视图齐全；第 61 轮补齐 7 套主题 + System 自动档与 WCAG 断言、Storage 跨窗偏好回写与标题栏菜单键盘、内建语言服务（符号/F12/hover/语义补全/诊断）+ 粘性作用域/Minimap/括号着色、Office Word/xlsx 版式还原、视觉矩阵 16/16 非空 + RMSE 0% 门禁、能力台账 100 行 8.0% 降级、publicKey 签名清单与三平台 hosted compile 诊断矩阵；适合生态试验与快速页面开发，当前 zip 31.47MiB / 启动约 406ms、仅 Windows x64 且安装器未签名，真实 Release 更新闭环与 NVDA/IME 真机仍为外部 BLOCKED。',
  },
  {
    title: '两类技术路线对比（WebView vs 原生）',
    body:
      'WebView 路线（Tauri）优势是多平台/最小安装包/Web 富内容生态，代价是约 560MB 全进程树内存与 IPC；原生路线（GPUI/Rune/NSH）优势是 72–85MB 单进程 RSS、0% 空闲 CPU、无 IPC 直连 qraft-core，代价是文档版式/WYSIWYG 生态、跨平台实机与签名/可访问性真机验证成本。日常产品优先级保持 Tauri > GPUI > Rune > NSH；第 61 轮后本次加权得分排序以脚本复算为准（见 4.1 节）；仍有 P1 平台层启动 504ms、F7 仅 Windows 实测/未签名与 NVDA/IME 外部 gate 未闭环），NSH 第 61 轮补齐 7 套主题+System/WCAG、跨窗回写+菜单键盘、内建语言服务+Minimap/吸顶/括号着色、Office 版式还原与视觉矩阵 RMSE 门禁（16/16 非空 0%），能力台账 100 行 8.0% 降级、publicKey 签名清单与 hosted 编译矩阵，UI/功能/性能三核心维度显著收口，剩余包体/启动与外部 gate 见各分项边界。',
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
    item: '统一性能协议补全：固定版本、隔离数据目录、空载阈值、同脚本同口径 3 轮采样，落盘 `dist/perf-<date>.json` 并记录系统负载；补 Tauri 本地发布包（冻结）与 GPUI 启动 550ms 门禁',
    mapping: 'P1 / P2 / P3 / P6',
    acceptance: '四壳同协议可比表；GPUI 空载 3 轮首帧 ≤550ms 或书面调整门禁；负载超阈值自动标注“不作定稿”',
  },
  {
    stage: 'P1',
    target: 'GPUI',
    item: '启动门禁收口：trace 显示 `app-init` 约 491ms、平台建窗主导；评估 gpui-kit 升级/预热/上游优化并在空载复测，不再回退无收益默认档；Linear 单设计语言与固定类型尺度维持书面非目标',
    mapping: 'U1 / P1',
    acceptance: '空载 3 轮首帧 ≤550ms 或书面调整门禁并留 A/B 证据（本轮旧默认档 634ms vs 新包 585–610ms）；budget 门禁通过',
  },
  {
    stage: 'P1',
    target: 'GPUI',
    item: '富内容与编辑器深水区：Markdown WYSIWYG、Office 版式还原（至少 docx 段落样式/表格）、编辑器语言服务或明确 LSP 非目标；补齐可访问性真机',
    mapping: 'U3 / U4 / F2 / F3 / U5',
    acceptance: '台账将对应 CAP 行转为已实现或书面非目标；新增场景截图与无头测试；不破坏 46 工具冒烟与 18/18 parity',
  },
  {
    stage: 'P1',
    target: 'NSH',
    item: '发行闭环：配置生产 updater `publicKey` 与 `NSH_UPDATER_SECRET_KEY` 并真实 Release 端到端（下载/验签/安装/重启）；Inno Setup 安装器在 CI 构建/校验；保持打包/校验/签名同源',
    mapping: 'F4 / F7 / P4',
    acceptance: '更新验签失败即拒绝；`check-nsh-release-assets` 与 `check-nsh-parity` 全绿；真实 Release 走查记录',
  },
  {
    stage: 'P2',
    target: 'NSH',
    item: '能力长尾：JSON 多文档/固定/重命名；文本比较多文档/同步滚动；全局搜索逐文件替换/分页/行内高亮；编辑器缩略图/吸顶/补全；Markdown 图片粘贴资源/打印',
    mapping: 'U4 / F2 / F3',
    acceptance: '逐项 TSX/Rust 测试与 Releases 冒烟；更新 `06-n11-parity-gap-plan.md` 边界；包体不超 40MB',
  },
  {
    stage: 'P2',
    target: 'Rune',
    item: '第 59 轮 N1–N6 已落地：N2 内建语言服务、N3 Markdown 富文本扩展 + Office Word/工作表版式、N4 焦点环/高对比断言、N5 能力台账/i18n CI/三平台编译矩阵/发版资产核验、N6 opt-level="s" 包体下探（zip 24.54MiB）+ 跨壳迁移往返；剩余外部 gate 为 NVDA/IME 真机、Windows Authenticode、macOS 公证、≥5 平台发布资产与外部 LSP 协议',
    mapping: 'U3 / U4 / U5 / F2 / F3 / F5 / F6 / F7 / P4 / P5',
    acceptance: '已达成：`cargo test` 632 passed、parity 24/24、i18n/台账/资产校验通过、142/142 场景非空、release 重建并 `verify-portable` 5/5；外部 gate 按 `check-three-shell-external.mjs` 如实登记 BLOCKED',
  },
  {
    stage: 'P2',
    target: 'Tauri（冻结）',
    item: '仅维护参考契约与外部 gate（签名/公证/更新真机/NVDA/IME），不新增功能；如未来需要降低 WebView2 全树内存，走独立性能版策略，不改默认壳定位',
    mapping: 'F4 / F7 / U5 / P2',
    acceptance: '默认壳定位与 6 平台资产不回退；`pnpm test`、根 cargo、薄壳 fmt/clippy/check 保持绿；无未登记的契约漂移',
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
    stack: 'gpui-kit 1.1.0 + 官方 gpui 0.3.0（`Cargo.lock` 锁定）；本地 `vendor/gpui_platform_windows` 按需帧补丁；Rust edition 2024',
    basis:
      '官方 crate：<https://crates.io/crates/gpui/0.3.0>、<https://crates.io/crates/gpui-kit/1.1.0>（原生 GPU 绘制、无 WebView）。项目证据：`prd/gpui-migration/74-round61-verification.md`（2026-12-23 第 61 轮：`cargo test --locked` 683 passed ×2、`check-gpui-parity --release` 20/20、i18n 0 违规、能力台账 105 行 4.8%、release exe 71,057,920 B / zip 25,262,097 B / SBOM 1052 组件、`gpui-perf.ps1` 3 轮 external 265ms / firstFrame 271ms / RSS 77.1MB / 空闲 CPU 0%、UIA 65 节点 0 未命名、长会话 36 切换稳态 +3.3%）；本地 `vendor/gpui_platform_windows` 按需帧 + DirectWrite 单次字体集合补丁；7 套预设 + 5 档字号/字重。',
  },
  {
    shell: 'Rune',
    stack: 'Rune upstream dev 快照 `9c801146bf` + rune-kit（`Cargo.toml` path 依赖 `.refs/rune`；预发布框架）',
    basis:
      '官方仓库：<https://github.com/anomalyco/rune>（原生渲染、retained-paint/partial-damage、virtual-list、accessibility 等特性由 Cargo feature 显式裁剪）。项目证据：`apps/desktop-rune/README.md` 能力清单、`prd/rune-migration/61-round59-verification.md`（2026-12-22 第 59 轮 N1–N6：`cargo test` **632 passed / 0 failed / 2 ignored**、parity 24/24、i18n 1278 对、能力台账 101 行 8.9% 降级、`office_layout`/`markdown_rich`/`lang_service`、71 场景 ×2 尺寸 142/142 非空、release `opt-level = "s"` 构建 33m40s、exe 64,216,576 B / 便携 zip 25,732,248 B / Setup 19,496,863 B、`verify-portable` 5/5、release 资产核验通过、统一协议新包两次采样 firstFrame 110.3–113.5ms / RSS 68.42–69.54MB / idle CPU 0%）、`prd/rune-migration/58-round58-verification.md`（第 58 轮基线）、`prd/rune-migration/53-round55-package-budget.md`（便携 zip 软目标 ≤31MiB，第 59 轮实测 24.54MiB）；本地 `.refs/rune` HEAD 为 `9c801146bf`（Cargo.lock sha256 `b60b184d…`，与发布包 VERSION.txt 一致）。',
  },
  {
    shell: 'NSH',
    stack: 'nsh 0.10.1 CLI + `nsh-core`/`nsh-base`/`nsh-updater` 0.10.1 + `ext/qraft-native` Rust nshm；TSX 界面 + Rust 重计算',
    basis:
      '官方 crate：<https://crates.io/crates/nsh-core/0.10.1>、<https://crates.io/crates/nsh-base/0.10.1>（TSX + Rust nshm、无 WebView、nsh/updater）。项目证据：`prd/nsh-migration/02-alignment-report.md` §10–11、`prd/nsh-migration/09-round61-fullscore-plan.md`、`prd/nsh-migration/10-capability-ledger.md`、`prd/nsh-migration/11-a11y-checklist.md`、`prd/nsh-migration/12-round61-verification.md`（0.10.1 CLI、隔离 `nsh test` **319 passed / 0 failed**（Rust 276 + TSX 43）、parity **16/16**、主题 WCAG/能力台账 100 行 8.0% 降级、视觉矩阵 16/16 非空 RMSE 0%、长会话 92 次打开稳态增长 −0.03%、qraft-core 直连 36.8μs、Qraft.exe 81,799,680 B / 便携 zip 32,993,594 B / 更新归档 44,208,237 B / SBOM 465、`check-nsh-release-assets` PASS 含 `latest.json.sig`、`nsh-perf` 406ms / 84.79MB / 0%）；`nsh.json` 配置 `updater.publicKey` 并本地实跑签名清单，真实 Release 端到端与 NVDA/IME/多平台发布仍 BLOCKED。',
  },
];

const ARTIFACTS = [
  ['Tauri 0.3.8', 'GitHub Release 六平台资产（Windows x64/x86_64 Setup 13.80MB / zip 15.80MB）', '参考壳冻结；本地无 target release 产物，按发布资产与历史基线 B 证据'],
  ['GPUI 0.3.8', '第 61 轮重建（19m24s）：exe **71,057,920 B（67.77MiB）** / 便携 zip **25,262,097 B（25.26MB / 24.09MiB，sha256 df549a3f…1289ee）**；`dist/gpui-r61-release` 含 SBOM 1052 组件 + SHA256SUMS；Setup 18,031,313 B 仍为 2026-12-16 包（本机无 makensis，未重打）', '`cargo fmt --check` / `clippy --all-targets -- -D warnings` 通过、`cargo test --locked` **683 passed ×2**、`check-gpui-parity --release` 20/20、i18n 0 违规 / 能力台账 105 行 4.8%；`gpui-perf.ps1` 3 轮 external 294/265/246ms、firstFrame 261/277/271ms、RSS 77.1MB、空闲 CPU 0%（`dist/perf-2026-12-23-gpui-r61.json`，负载 27%→38%）；`check-gpui-budgets --strict` 与 `check-gpui-release-assets` 通过；UIA 65 节点/64 交互/0 未命名；长会话 36 切换稳态 +3.3%'],
  ['Rune 0.3.8', '第 59 轮刷新（`opt-level = "s"` + fat LTO）：exe **64,216,576 B（61.24MiB）** / 便携 zip **25,732,248 B（24.54MiB）** / Setup **19,496,863 B（18.59MiB）**（release 构建 33m40s；较第 58 轮 78,819,840 / 31,754,380 / 23,718,428 B 明显下探，仍 ≤31MiB/24MB 预算）', '`fmt --check` + `clippy --all-targets -- -D warnings` 通过；`cargo test` **632 passed / 0 failed / 2 ignored**；71 场景 ×1200×800 + 71 窄宽（800×600）**142/142 非空**；`verify-portable` **5/5 OK**（SBOM 526 组件）；`check-rune-parity --release` 24/24、`check-rune-i18n` 1278 对、`check-rune-ledger` 101 行 8.9%、`check-rune-release-assets` 通过；统一协议新包两次 3 轮采样 firstFrame 113.5 / 110.3ms、RSS 69.54 / 68.42MB、idle CPU 0%（`dist/rune-r59/rune-perf-r59.json` 与 `rune-perf-r59-retry.json`，负载 25→74% / 31→13%）'],
  ['NSH 0.3.8', '第 61 轮重建：Qraft.exe **81,799,680 B（78.01MiB）** / 便携 zip **32,993,594 B（31.47MiB，sha256 b3ee843a…e4126）** / 更新归档 **44,208,237 B** / `latest.json.sig` 89 B / SBOM 465 组件（`dist/nsh`）；TSX bundle 678.9 KB js / 765.5 KB bytecode', '`nsh check` 通过（0 类型错误）；隔离目录 `nsh test` **319 passed / 0 failed**（Rust 276 + TSX 43）；parity **16/16**（nsh 0.10.1 (b799cb0)）；`check-nsh-theme` / `check-nsh-ledger`（100 行 8.0%）通过；视觉矩阵 16/16 非空 RMSE 0%；长会话 2 轮×46 工具稳态 −0.03%；`check-nsh-release-assets --dir dist/nsh` PASS（含签名清单）；`nsh-perf.ps1` **406ms / 84.79MB / 0%**（`dist/perf-2026-12-23-nsh.json`）；`package-windows` 强制 `NSH_UPDATER_SECRET_KEY` 签名`'],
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
> 本报告在 2026-12-23 第 61 轮 NSH 冲分（7 套主题+System/WCAG、跨窗回写+菜单键盘、内建语言服务+粘性/Minimap/括号着色、Office 版式还原、可访问性 role/焦点环、视觉矩阵 16/16 非空+RMSE CI、能力台账 100 行 8.0% 降级、publicKey 签名清单/三平台编译诊断矩阵、release 重建/基准/长会话/签名打包）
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
     NSH 为 2026-12-23 第 61 轮重建包空载 3 轮 external/单进程 RSS（406ms / 84.79MB / 0%）；本报告保留口径，不直接相减排序；
   - 可访问性四壳均未完成 NVDA/IME 真机清单，U5 无 9–10 分；
   - macOS/Linux 真机、签名/公证未完成，属外部 gate，不计相对分差；
   - 46/46 是注册覆盖不是能力平价，能力深度看 F2/F3 证据；
   - Rune 第 53/54 轮 N1–N6 已收口并重建 release（exe 77,379,584 B / zip 30,862,883 B）；\`check.sh\` ×2 589 passed / 2 ignored、59 场景 + 24 窄宽截图、verify-portable 5/5；2026-12-21 统一协议复测 77ms / 33.3ms / 72.23MB / 0%（负载 1%→0%，首轮 2523ms 为首扫）；第 55 轮书面将便携 zip 目标调至 ≤30MiB；
   - GPUI 2026-12-22 以 gpui-kit 1.1.0 重建 release（exe 70,628,352 B / 便携 zip 25,131,457 B）：\`cargo test --locked\` 652 passed、fmt/clippy 通过、parity 18/18、size budget 通过；\`gpui-perf.ps1\` 3 轮 external 中位 528ms / firstFrame 466ms / RSS 69.1MB / 空闲 CPU 0.31%（负载 71%）；**550ms 启动门禁首次通过**；设置页恢复 5 档字号/字重，Linear 单设计语言（两外观 + Custom accent）仍为书面非目标（\`prd/gpui-migration/69-round55-build-decision.md\` §4、\`70-round56-delivery.md\`）。
   - NSH 0.10.1 CLI 已全量验证：隔离目录 \`nsh test\` **319 passed / 0 failed**（Rust 276 + TSX 43）、parity **16/16**、\`nsh check\` 通过；\`dist/nsh\` 已刷新为第 61 轮产物（exe 81,799,680 B / 便携 zip 32,993,594 B / 更新归档 44,208,237 B / SBOM 465 / 签名 \`latest.json.sig\`），\`check-nsh-release-assets\` PASS；\`nsh-perf\` **406ms / 84.79MB / 0%**（\`dist/perf-2026-12-23-nsh.json\`）；\`updater.publicKey\` 已配置、本地签名清单链路通过，真实 Release 下载→验签→安装与 NVDA/IME 仍 BLOCKED。
9. **复算与追溯**：执行 \`node scripts/four-shell-scorecard.mjs\` 可复算全部加权；
   \`--json\` 输出结构化数据；\`--out <path>\` 重新生成本报告。修改分数/权重后校验失败会直接退出非 0。

### 1.1 本轮代码与构建产物快照

| 壳 / 版本 | 最新产物 | 本轮验证说明 |
| --- | --- | --- |
${artifactRows}

### 1.2 本轮实际复核动作

- 复跑静态 parity：\`check-gpui-parity --release\` 18/18、\`check-rune-parity --release\` 23/23（含发版 23/23）、
  \`check-nsh-parity\` **16/16**（nsh 0.10.1 (b799cb0) 隔离 PATH 下复跑）；\`check-three-shell-external\` 仍 PASS 0 / BLOCKED 13（状态与声明一致）。
- 第 55 轮计划执行（2026-12-21）：NSH 全量 test **300 passed / 0 failed**（隔离目录重置后 38.2s）、\`nsh package\` 34m51s、
  便携 zip 32,868,005 B、资产校验 PASS、\`nsh-perf\` **BUDGET_OK** 389.7ms / 83.86MB / 0%；GPUI 重建 43m33s、
  \`cargo test --locked\` **652 passed**、统一协议 557/585ms / 79.21MB / 0%（A/B 旧默认档 634ms）；Rune 统一协议 77/33.3ms / 72.23MB / 0%
  （负载 1%→0%）、便携 zip 预算书面调至 ≤30MiB；NSH JSON 精度告警/比较差异块应用、NSH 签名脚本 + dxcompiler 口径收口。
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
- Rune 第 59 轮 N1–N6 已闭环：\`logic/lang_service.rs\`、\`logic/markdown_rich.rs\`、\`logic/office_layout.rs\`、7 档+强调色 WCAG 对比度自动断言、独立能力台账 101 行 8.9% 降级、i18n/台账接入 CI 与 release 门禁、三平台 hosted 编译矩阵（release 无打包编译，诊断）、\`check-rune-release-assets\` 通过；\`opt-level = "s"\` 重建 release（exe 64,216,576 B / zip 25,732,248 B / Setup 19,496,863 B），\`verify-portable\` 5/5（条目 4/4 无目录壳 / SBOM 526 组件）；GPUI 自定义强调色源码已重建入包并过 652 tests，启动 550ms 门禁超 35ms 已登记（旧默认档 A/B 634ms）；NSH 第 61 轮已落盘 7 套主题+System/WCAG、跨窗回写+菜单键盘、语言服务/Minimap/吸顶/括号着色、Office 版式还原、视觉矩阵 16/16 RMSE 0%、能力台账 100 行 8.0%、publicKey 签名清单与 hosted 编译矩阵，dist/nsh 重打包通过资产校验（含 latest.json.sig），隔离 nsh test 319 passed、parity 16/16；
  外部签名/公证、macOS/Linux 真机、NVDA/IME 真机、NSH 真实 Release 端到端与 NVDA/IME 真机仍按 BLOCKED 登记，未写成已交付。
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
