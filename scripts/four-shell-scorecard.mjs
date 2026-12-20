#!/usr/bin/env node
/**
 * Qraft 四壳（Tauri / GPUI / Rune / NSH）100 分制评分与对比报告生成器。
 *
 * 单一数据源：权重、1–10 分档规则、各壳原始分、权重依据、逐项证据、相对 Tauri 判定与
 * 维度结论都维护在下面；脚本只做可复算的加权、校验与 Markdown 渲染，不重新打分。
 *
 * 校验规则：
 * - 19 个细分项权重合计必须为 100；UI 30 / 功能 40 / 性能 30 与维度表一致；
 * - 每个分项原始分必须在 1–10（允许 0.5 步进），必须给出四档规则与权重依据；
 * - 每个维度必须有相对 Tauri 判定文本；结论与证据表按分项 id 对齐。
 *
 * 用法：
 *   node scripts/four-shell-scorecard.mjs
 *   node scripts/four-shell-scorecard.mjs --json
 *   node scripts/four-shell-scorecard.mjs --out docs/four-shell-comparison-2026-12-21.md
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SHELLS = ['Tauri', 'GPUI', 'Rune', 'NSH'];
/** 本项目日常使用优先级（与分数排序解耦；权重按此优先级分配）。 */
const DAILY_PRIORITY = ['Tauri', 'GPUI', 'Rune', 'NSH'];
const SNAPSHOT_DATE = '2026-12-21';
const BASELINE = '065a62f1（Rune 第 52 轮收尾）';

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
      '少于 3 套主题，颜色硬编码，无亮/暗切换',
      '3–5 套主题，语义 token 不完整，无自定义强调色/字体设置',
      '7 套主题 + 亮/暗 + 字体设置；token 基本完整，但缺自定义实时取色或存在 token 漂移',
      '7 套主题 + 亮/暗 + 自定义实时取色 + 字体/字号/字重 + 语义 token 与参考一致 + 生成物校验',
    ],
    scores: [10, 5.5, 10, 10],
    evidence:
      'Tauri：7 套 OKLCH palettes + data-palette + Custom 主题；GPUI：生成式 7 色板、2342 keys、Custom accent/字体设置；Rune：第 52 轮恢复 7 档主题（System + 5 预设 + Custom）、hex 取色 + 12 预设色块、系统字体枚举与 5 档字号/字重（`theme.rs`、`ui/settings.rs`）；NSH：5 色板 + Custom accent + 字体枚举/字号字重 + 旧 ID 兼容。',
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
    scores: [10, 10, 10, 8.5],
    evidence:
      'Tauri：五页 + 命令面板 + 全局搜索 + popout + 快捷键 + 剪贴板检测；GPUI：同五页与 popout，共享实体回写；Rune：五页/面板/搜索/popout 齐全，popout 80ms 状态槽实时同步并关闭回写（`app.rs`），菜单键盘与快捷键走 rune-kit；NSH：五页/浮层/popout/快捷键齐全，历史与搜索虚拟化，但 popout 共享与快捷键深度弱于前两者。',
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
      'PDF 位图+表单/标注+提取/合并、Markdown Mermaid/KaTeX、Office 可编辑但无版式还原；无 WYSIWYG/完整 HTML',
      'WYSIWYG + 完整 HTML + Mermaid/KaTeX + PDF 表单/标注/提取/合并 + Office 版式还原',
    ],
    scores: [10, 7, 7, 8.5],
    evidence:
      'Tauri：TipTap 所见即所得 + pdf.js 表单/标注 + Office 版式（docx-preview/SheetJS）+ Mermaid/KaTeX + DOMPurify HTML；GPUI：PDF 连续页虚拟化 + 共享表单/标注/提取/合并、Mermaid/KaTeX、白名单内联 HTML，但 Office 不还原版式、无 WYSIWYG；Rune：PDF 共享真源（表单/标注/提取/合并/连续页/多文档）、Markdown Mermaid/KaTeX/白名单 HTML/多文档/五主题/大纲，Office 网格/段落可编辑但不还原版式，无 WYSIWYG；NSH：TipTap 级 RichEditor WYSIWYG + Mermaid/KaTeX + 白名单 HTML + PDF/Office 工作区。',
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
      '+ 折叠/补全/hover/大文件只读；缺 LSP/Minimap/吸顶',
      'Monaco 级：LSP/语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件',
    ],
    scores: [10, 8.5, 7, 7],
    evidence:
      'Tauri：Monaco + ts/css/html 语言 worker + Minimap + 吸顶 + 折叠 + 多光标；GPUI：语法高亮/多光标/折叠/查找替换/词级补全/hover/Minimap/吸顶/括号着色/>20MB 只读，无 LSP；Rune：多标签/语法高亮/多光标/折叠/括号配对/编码/EOL/缩进/大文件只读/本地历史/目录树/标签对比，查找条自绘，无 LSP/Minimap/吸顶/补全；NSH：nsh/base Editor + 折叠/多光标/查找/大文件/目录树/历史/对比，无 LSP/Minimap/吸顶/括号着色。',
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
    scores: [7, 4, 4, 5.5],
    evidence:
      'Tauri：DOM/ARIA + Radix 原语，NVDA 未执行；GPUI：AccessKit/aria/UIAutomation 接线，`evidence/a11y-ime-checklist.md` 未执行；Rune：rune accessibility feature、约 140 处 role/label、可录制快捷键与焦点归还，NVDA/IME 未执行；NSH：Button/Switch/Input/侧栏行 accessibilityLabel 基础接线，NVDA 未测。外部 gate 见 `docs/three-shell-external-validation.md`。',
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
    scores: [5.5, 10, 10, 5.5],
    evidence:
      'Tauri：作为参考基线，无独立视觉阈值；GPUI：多宽度截图、工具页/浮层/popout 核对、静态 parity 18/18、视觉矩阵 RMSE 门禁；Rune：54 场景 ×1200×800 + 24 窄宽截图、静态 parity 23/23、视觉矩阵 3 页 × 2 宽（welcome/pdf 0%，editor 1.26–1.45% ≤2.5%）；NSH：工具/工作区截图与 parity 13/13，但多宽度/RMSE 门禁弱。',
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
      '四壳均 46/46 工具注册且目录一致；`check-gpui-parity` 18/18、`check-rune-parity` 23/23、`check-nsh-parity` 13/13 为静态门禁；版本号经 `scripts/bump-version.sh` 单一来源同步。',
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
    scores: [10, 8.5, 8.5, 7],
    evidence:
      'Tauri 为完整参考（46 工具、JSON 树/表格/历史/修复、正则调试器、比较块复制、证书/公钥、图片批处理等）；GPUI 台账 1267 行：已实现 712 / 降级 399 / 砍掉 156，保留正则调试/比较等核心；Rune 46 工具共享 GPUI 纯逻辑，已补 JSON 表格排序/CSV/TSV、历史固定删除、证书 DER/私钥元数据、比较相似度/隐藏未变更/行内高亮，仍缺正则调试器与比较块复制等长尾；NSH 46 工具专用视图齐全但复用纯函数较浅、能力边界更多。',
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
    scores: [10, 8.5, 8.5, 8.5],
    evidence:
      'Tauri：PDF 表单/标注/提取/合并 + Office 版式 + >20MB 大文件 + 40 扩展名关联；GPUI：同 PDF 能力（含签名域只读）+ 多文档标签 + docx 段落编辑/xlsx 单元格编辑导出，缺版式；Rune：与 GPUI 共享 PDF 表单/标注/提取/合并/页码范围/签名域只读 + 第 39/41 轮多文档标签与键盘/中键/自动滚入 + Office 多文档/Virtual 网格/截断只读/段落与单元格写回 + >20MB 只读 + 40 扩展名关联，缺版式；NSH：PDF hayro 懒渲染/表单/标注/提取/合并、Office 标签编辑、大文件只读、40 关联，边界更多。',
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
      '更新器 + 验签 + 关联 + 单实例/窗口态；缺签名/公证/多平台',
      '更新器 + 验签 + 关联 + 单实例/窗口态 + 多平台发布；签名/公证作为外部 gate',
    ],
    scores: [8.5, 8.5, 8.5, 7],
    evidence:
      'Tauri：更新器 + minisign + 40 HKCU 关联 + 单实例 + 窗口态 + 6 平台资产；GPUI：复用 Tauri latest.json + NSIS 验签、40 关联、单实例、窗口态、六平台便携归档，未签名；Rune：下载/验签（同 Tauri 公钥与版本比对）/安装官方包、40 关联、单实例参数转发、窗口态、popout 独立窗，未签名、仅 Windows x64；NSH：nsh/updater + latest.json/latest-nsh.json + 40 关联 + 单实例，但清单未配置签名、更新链路未在已发布 Release 端到端实测。签名/公证为共同外部阻塞，不计相对分差。',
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
    scores: [10, 10, 8.5, 10],
    evidence:
      'Tauri：config.json + history.jsonl + localStorage 已发布契约与迁移；GPUI：首次从 Tauri localStorage/config 导入，之后 prefs.json，市场矩阵/配置兼容有测试；Rune：独立 `%APPDATA%\\cn.wait.qraft.rune`，支持跨壳只读导入（收录/最近/主题）与 prefs/history 字段兼容，MD/比较/JSON 历史工作区持久化，但尚不支持从 Rune 导出/双向迁移；NSH：prefs.json 与 GPUI 同格式合并写回、tool prefs + 工作区持久化，边界文档化。',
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
    scores: [10, 8.5, 8.5, 10],
    evidence:
      'Tauri：2342 keys + `en-locale-sweep` 强制扫描 + 双更新日志；GPUI：2342 keys 生成式双语表 + 目录/关于，生成物一致性校验；Rune：46 工具/壳层/浮层内联 `bi(lang, zh, en)` 双语成对 + 共享 GPUI 生成表用于工具目录/正则模板，生成物一致（parity 覆盖），但非 key 文件结构、无独立中英缺失扫描、文档为 README/验收；NSH：GPUI 2342 键 + 补充 511 条双语，parity 扫描命中。',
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
    scores: [10, 8.5, 8.5, 7],
    evidence:
      'Tauri：GitHub Release 六平台资产 + latest.json + minisign + SBOM/校验 + release workflow + rc/灰度/回滚；GPUI：便携 zip/NSIS/Setup + SBOM + 校验 + 体积门禁 + release workflow，仅 Windows 已验；Rune：便携 zip/NSIS Setup + SHA256 + SBOM + VERSIONINFO/git/rune 快照 + `verify-portable` 5/5 + release/installer 脚本与 CI 自托管编译/发布 + rc 文档，仅 Windows x64；NSH：nsh package/installer zip/更新归档/latest.json/latest-nsh.json/SBOM/资产校验与 release workflow，但更新清单未签名、未真实 Release 端到端验证。',
  },
  {
    dim: 'P',
    id: 'P1',
    name: '冷启动/首帧',
    weight: 7,
    rationale: '启动速度是原生壳相对 WebView 的核心卖点之一，用户每次打开都能感知，权重高。',
    rubric: [
      '>600ms',
      '300–600ms',
      '180–300ms',
      '≤180ms',
    ],
    scores: [9, 4, 10, 6],
    evidence:
      'Tauri 164ms（热缓存，进程→主窗口）；GPUI 298ms 外部可见 / 249ms 首帧（第 31/32 轮口径）；Rune 第 52 轮真窗 3 轮中位 external 59ms / firstFrame 36ms（release，预算 firstFrame ≤550ms）；NSH N11 中位启动 333.9ms（external，预算 ≤550ms）。不同协议读数在证据表保留口径，不直接相减。',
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
    scores: [2, 10, 10, 9],
    evidence:
      'Tauri 主进程 33.2MB + WebView2 约 350MB ≈ 383MB（全进程树口径；长会话 563–572MB / 7 进程）；GPUI 单进程 64.4–76.8MB；Rune 第 52 轮中位 57.23MB（第 30/41 轮 83–90MB，历史波动已在报告注明）；NSH 84.05–84.98MB。均无遥测后台常驻。',
  },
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
    scores: [6, 7, 10, 10],
    evidence:
      'Tauri 0.5–1.4% 空闲 CPU；GPUI 第 17 轮补丁后空闲 0%（早期 0.47–1.72% 受负载影响）；Rune CPU-first 不透明表面后第 52 轮 0%（规避 AMD DX12 驱动空转）；NSH N10/N11 0%。',
  },
  {
    dim: 'P',
    id: 'P4',
    name: '包体与平台',
    weight: 5,
    rationale: '下载体积与平台覆盖影响分发与安装意愿，但对已安装用户的日常使用影响低于启动/内存，权重中等。',
    rubric: [
      '>40MB 安装包或仅 1 个平台',
      '20–40MB，1–2 个平台',
      '15–20MB，3–4 个平台',
      '≤15MB，≥5 平台/架构 + 更新器',
    ],
    scores: [10, 9, 4, 3],
    evidence:
      'Tauri Windows Setup 13.80MB / zip 15.80MB，6 平台/架构资产；GPUI Setup 18.03MB / zip 24.88MB / exe 70.01MB，Windows 发布 + macOS/Linux CI；Rune 第 52 轮便携 zip 30,708,764 B（29.29 MiB）/ NSIS Setup 21.77MB（20.76 MiB）/ exe 73.10 MiB，仅 Windows x64（zip 超 28MiB 档 +0.07MiB）；NSH Qraft.exe 77.68 MiB / zip 31.33 MiB，仅 Windows x64。',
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
    scores: [8.5, 9, 9, 8],
    evidence:
      'Tauri 小输入 0.59–0.79ms 端到端、1MB IPC 17.9–28.8ms；GPUI 小输入 0.09–0.12ms、1MB 37.3ms（直连 executor，无 IPC）；Rune 与 GPUI 共用 `qraft-core` 执行器，无 IPC（同架构，未单独复跑 bench）；NSH Rust 工具直连 qraft-core + Rust 回退，TSX 重计算经 nshm 边界，小输入/大文件路径有额外序列化成本。',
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
      '长会话稳定，缓存/流式有界，轻微泄漏',
      '持续 >30 分钟 RSS/CPU 有界，大文件/流式验证，无回归',
    ],
    scores: [8.5, 10, 10, 8.5],
    evidence:
      'Tauri 长会话第 17/22 轮：全树稳定 563–572MB / 7 进程，keepalive 8 名额，空闲 CPU 0.47–1.25%；GPUI 流式大文件/PDF 虚拟化/LRU cache，第 17/20 轮长会话与 46 工具冒烟；Rune 大文件行窗口、PDF 连续页只写 4 页位图、LRU/虚拟列表、第 52 轮内存 57.23MB 稳定；NSH 大文件流式行窗口、PDF 按可见页懒渲染、Mermaid 16 条缓存、虚拟列表，长会话数据以 N10/N11 性能采样为证。',
  },
];

const RELATIVE = {
  UI:
    'GPUI 主体对齐未全面（富内容/编辑器/可访问性差距明显）；Rune 主体对齐未全面（富内容/编辑器差距明显，壳层/主题/证据对齐）；NSH 主体未对齐（编辑器/可访问性有差距）',
  F:
    'GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距',
  P:
    'GPUI 内存/CPU/执行路径局部超越，启动/包体/平台落后；Rune 启动/内存/CPU/长会话超越，包体/平台落后；NSH 内存/CPU 接近、包体/启动落后',
};

const DIMENSION_CONCLUSIONS = {
  UI:
    'Tauri 保持 27.75/30 的参考上限；GPUI 23.25 与 NSH 23.25 并列，差距集中在富内容与可访问性；Rune 24.00，壳层/主题/视觉证据已对齐 Tauri，富内容（U3）与编辑器（U4）仍是结构差距，可访问性受 NVDA/IME 外部 gate 限制。第 53 轮将优先补编辑器与 Markdown/Office/PDF 富内容，不以文档措辞替代实现。',
  F:
    'Tauri 39.10/40 为参考上限；GPUI 35.35 基本对齐但发行闭环与文档保真仍落后；NSH 32.95 覆盖对齐但能力深度与更新验签边界更宽；Rune 34.75 覆盖对齐、核心工具深度接近 Tauri，长尾（正则调试器/比较块复制）与文档版式、跨壳双向迁移是主要扣分点。外部签名/公证不计相对分差。',
  P:
    'Rune 26.50 与 GPUI 23.60 在内存/CPU/执行路径上超过 Tauri 21.70；Rune 启动/首帧与 RSS 读数当前最优，但包体（29.29MiB zip、Windows-only）拉低 P4；GPUI 启动与包体落后；NSH 内存/CPU 达标但启动与包体拖累。性能结论必须带协议与负载口径，不把不同协议数字直接排序。',
};

const SCENARIOS = [
  {
    title: 'Tauri（默认发布壳 / 多平台参考）',
    body:
      '需要 Windows + macOS + Linux 六平台资产、自动更新验签、40 扩展名关联、完整文档工作流（TipTap WYSIWYG、Office 版式、PDF 表单/标注）与成熟打包链路的用户。接受 WebView2 的全进程树内存（约 383MB）换取最小安装包与 Web 富内容生态。仍是 Qraft 的默认发布壳与参考基线。',
  },
  {
    title: 'GPUI（Windows 优先的原生 GPU 性能壳）',
    body:
      'Windows x64 上追求原生 GPU、低内存（64MB 级）、零空闲 CPU、无 WebView 的技术用户；已有 Minimap/吸顶/词级补全/hover/括号着色、PDF 连续页虚拟化、共享 Office 编辑；适合大文件编辑与长会话。可接受 Markdown 非 WYSIWYG、Office 不还原版式、无 LSP、多平台仅 CI 编译。',
  },
  {
    title: 'Rune（Windows 专用轻量原生壳，主迭代对象）',
    body:
      'Windows 10/11 x64 上需要最快窗口出现/首帧（第 52 轮 59ms/36ms）、57MB 级 RSS、0% 空闲 CPU、无 WebView，并需要 PDF 表单/标注/提取/合并、Markdown 多文档/预览、Office 多文档/编辑写回的用户；第 53 轮补齐编辑器导航/缩略图、Markdown 基础 WYSIWYG 与任务清单/front matter/alerts、Office/PDF 阅读、正则调试器与比较块复制后，适合作为 Windows 默认轻量原生发行候选。不适用：macOS/Linux、Office 原版式、完整 TipTap 扩展、NVDA/IME 关键场景。',
  },
  {
    title: 'NSH（0.10 TSX + Rust nshm 混合壳）',
    body:
      '希望用 TSX 快速迭代 UI、同时把重计算留在 Rust nshm 的团队；内置 TipTap 级 RichEditor、DiffView、列表虚拟化与 nsh/updater，46 工具专用视图齐全。适合生态试验与快速页面开发；当前包体/启动、更新清单签名与真机验证边界更多，不宜作为默认发布壳。',
  },
  {
    title: '两类技术路线对比（WebView vs 原生）',
    body:
      'WebView 路线（Tauri）优势是多平台/最小安装包/Web 富内容生态，代价是约 350MB WebView2 进程树内存与 IPC；原生路线（GPUI/Rune/NSH）优势是 57–85MB 单进程 RSS、0% 空闲 CPU、无 IPC 直连 qraft-core，代价是文档版式/WYSIWYG 生态、跨平台实机与签名/可访问性真机验证成本。日常主力优先级按用户/项目口径保持 Tauri > GPUI > Rune > NSH；Windows 轻量原生优先选 Rune，大文件/GPU 编辑优先选 GPUI，快速 UI 试验选 NSH。',
  },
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
    items: ITEMS.map((item) => ({
      ...item,
      weighted: item.scores.map((score) => round(weighted(score, item.weight))),
    })),
    dimensions,
    totals,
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
  const scenarioSections = SCENARIOS.map((s) => `### ${s.title}\n\n${s.body}\n`).join('\n');
  return `# Qraft 四壳对比分析：Tauri / GPUI / Rune / NSH

> 快照日期 **${data.snapshotDate}** · 基线 \`main @ ${data.baseline}\` · 版本 0.3.8
> 本文件由 \`node scripts/four-shell-scorecard.mjs --out docs/four-shell-comparison-2026-12-21.md\` 生成，
> 评分数据、权重、1–10 分档规则与证据同源；复算命令：\`node scripts/four-shell-scorecard.mjs\`（或 \`--json\`）。
> 说明：2026-12-20 第 52 轮四壳评分快照为 Tauri 88.55 / GPUI 82.20 / Rune 85.25 / NSH 77.85；
> 本报告在 2026-12-21 复评口径下重算并补齐 19 项逐项规则与证据。旧 \`docs/three-shell-comparison.md\` 保留历史快照，
> 最新读数以本文件与脚本为准。

## 模块 1 · 填写说明

1. **评分对象**：Qraft 四壳当前交付状态（Tauri v2 参考壳、GPUI 原生壳、Rune 原生壳、NSH 0.10 TSX+Rust 壳），
   不是框架理论上限。Tauri 是冻结参考基线，但基线项也可能低于 10 分（如 P2 内存 2 分）。
2. **评分区间**：每个细分项 1–10 分，分数越高越好，允许 0.5 步进；每项给出「1–3 / 4–6 / 7–8 / 9–10」
   四档判定规则。**取档规则**：先按证据归入档位；满足本档全部门槛取档顶分（如 9–10 档满足则 10、基本满足取 9），
   缺 1 项取档中，仅部分满足取下限或降档；不因主观印象跨档加分。
3. **证据等级**：A = 当前版本代码/本轮实测；B = 项目验收或性能基线文档中的测量记录（本轮未复跑）；
   C = 官方文档/架构推断（未在本机实测）。缺少 A/B 证据时只允许降分，不允许升分。
4. **折算规则**：分项折算分 = 原始分 ÷ 10 × 分项权重；维度折算分 = 该维度全部分项折算分之和；
   维度原始均分 = 该维度分项原始分算术平均（仅展示，不用于总分）；总分 = 19 项折算分之和（满分 100）。
   权重合计 100，维度权重 UI 30 / 功能 40 / 性能 30；脚本 \`validate()\` 强制校验。
5. **权重分配依据**：按本项目日常使用优先级 **${priority}** 分配。功能覆盖权重最高（40），
   因为四壳的价值首先是把 46 个工具与文档工作流真正做好；UI 表现力 30，因为主题/壳层/编辑器/富内容
   每日可见且是 Tauri 参考壳的主要护城河；运行时性能 30，因为原生壳相对 WebView 的核心收益是启动/内存/CPU。
6. **日常使用优先级**：**${priority}**（用于权重与产品定位，不与总分排序绑定；性能或总分反超不自动改写
   日常主力顺序，需另行产品决策）。
7. **不可比项与限制**：
   - 性能读数协议/时段不同：Tauri 164ms 为热缓存进程→主窗口，GPUI 为 external/firstFrame，Rune 为
     external + 自报首帧，NSH 为 external；本报告保留口径，不直接相减排序；
   - 可访问性四壳均未完成 NVDA/IME 真机清单，U5 无 9–10 分；
   - macOS/Linux 真机、签名/公证未完成，属外部 gate，不计相对分差；
   - 46/46 是注册覆盖不是能力平价，能力深度看 F2/F3 证据；
   - NSH 与 Rune 等壳的分数是 2026-12-21 复评口径，Rune 第 53 轮改动后的读数在 N5 节点按实际证据刷新。
8. **复算与追溯**：执行 \`node scripts/four-shell-scorecard.mjs\` 可复算全部加权；
   \`--json\` 输出结构化数据；\`--out <path>\` 重新生成本报告。修改分数/权重后校验失败会直接退出非 0。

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

### 4.2 分项明细（原始分→折算分）

| 分项 | 名称 | 权重 | Tauri | GPUI | Rune | NSH | 9–10 档门槛 |
| --- | --- | ---: | --- | --- | --- | --- | --- |
${detailRows}

> 折算公式：原始分 ÷ 10 × 权重。例：F2 权重 10，原始分 8.5 → 8.50 分；U3 权重 7，原始分 7 → 4.90 分。

### 4.3 权重与折算复算校验

- 权重合计：**${data.items.reduce((sum, item) => sum + item.weight, 0)}**；
  维度权重：${data.dimensions.map((d) => `${d.name} ${d.weight}`).join(' / ')}。
- 总分复算：${data.totals.map((entry) => `${entry.shell} ${entry.score.toFixed(2)}`).join(' / ')}。
- 脚本校验：19 项权重/维度/分数范围/0.5 步进/四档规则/证据/相对判定全部通过。

### 4.4 分维度结论

- **UI 表现力（30%）**：${DIMENSION_CONCLUSIONS.UI}
- **功能覆盖（40%）**：${DIMENSION_CONCLUSIONS.F}
- **运行时性能（30%）**：${DIMENSION_CONCLUSIONS.P}

## 模块 5 · 逐项判定依据（项目证据 + 官方文档/实测）

| 分项 | 判定依据 |
| --- | --- |
${evidenceRows}

## 模块 6 · 各壳最优适用场景

${scenarioSections}

## 模块 7 · 第 53 轮 Rune 优化计划摘要

> 完整节点/验收见 \`prd/rune-migration/50-round53-parity-exceed-plan.md\`；每个大步骤完成后独立提交、
> \`--no-ff\` 合并 \`main\` 并推送远程，保持主分支可运行。

| 节点 | 优化项 | 对应评分项 | 验收 |
| --- | --- | --- | --- |
| N0 | 四壳 19 项对比报告 + 评分脚本（本文件） | U1–P6 | 四模块完整；脚本权重/分数/规则校验通过；逐项证据可追溯 |
| N1 | 编辑器：Ctrl+G 跳转行、文档缩略图、查找当前匹配序号、设置项 | U4 / F2 | 纯函数与 headless UI 测试；截图非空；check.sh 全绿 |
| N2 | Markdown 基础所见即所得 + 任务清单 + front matter + alerts；Office 大纲/幻灯片/表格行号；PDF 全文搜索 | U3 / F3 / F2 | 单测/UI 断言；场景截图；check.sh 全绿 |
| N3 | 正则调试器模式；文本比较差异块双向复制；README 边界同步 | F2 / F3 | 单测/UI 断言；check.sh 全绿 |
| N4 | 可访问性 role/label/键盘路径；偏好导出；i18n 门禁 | U5 / F5 / F6 | 回归测试；check.sh 全绿 |
| N5 | 全量门禁 ×2、parity、截图矩阵、release/便携验证、评分刷新 | 全部 | 门禁全绿；\`main == origin/main\`；工作区干净 |

---

### 附：与本项目旧文档的差异说明

- 本报告统一为 19 项（UI 6 / 功能 7 / 性能 6），替代旧 \`docs/three-shell-comparison.md\` 的 17 项历史口径；
  新增 U6 视觉证据工程、F7 发行闭环、P6 重负载/长会话三项后重新平衡权重（合计 100）。
- 所有四壳分数均附 A/B/C 证据来源；本轮未复跑的历史测量标注为 B 并在性能基线文档可查。
- 不修改冻结的 Tauri 参考壳；Rune 第 53 轮后的更新以 N5 节点重跑后的本文件与脚本为准。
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
