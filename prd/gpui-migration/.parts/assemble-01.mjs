#!/usr/bin/env node
// 把 01a–01e 分册组装成 prd/gpui-migration/01-ui-parity-inventory.md。
// 只做确定性拼接：封面 + 目录 + 分册正文（标题降一级）+ 附录（分册自检与事实偏差汇总）。
// 台账行原样保留，行号/ID 不做任何改写；校验交给 scripts/check-gpui-ledger.mjs。
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, '..', '01-ui-parity-inventory.md');

const PARTS = [
  ['01a-shell.md', '壳层与布局（SHELL / SHORTCUT）'],
  ['01b-shell.md', '壳层：对话框 / 状态 / 主题 / i18n / UI 原语（DIA / STATE / UI / THEME / I18N / SYS）'],
  ['01c-tools-1.md', '工具台账第 1 组（16 个工具）'],
  ['01d-tools-2.md', '工具台账第 2 组（16 个工具）'],
  ['01e-tools-3.md', '工具台账第 3 组（复杂 / 重资产工具，14 个）'],
];

const EXPECTED_HEADER = /^\|\s*ID\s*\|/;

function demote(line) {
  if (/^#{1,5} /.test(line)) return '#' + line;
  return line;
}

function parseRow(line) {
  // 单元格内可能含转义的竖线（如 `'a' \| 'b'`），按未转义竖线切分后再还原。
  const cells = line
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split(/(?<!\\)\|/)
    .map((c) => c.trim().replace(/\\\|/g, '|'));
  if (cells.length !== 7) return null;
  return { id: cells[0], milestone: cells[5], status: cells[6] };
}

const files = [];
const toc = [];
const stats = new Map();
const rows = [];
let body = '';

for (const [file, label] of PARTS) {
  const path = join(here, file);
  if (!existsSync(path)) throw new Error(`缺少分册：${file}`);
  const lines = readFileSync(path, 'utf8').split(/\r?\n/);

  let title = label;
  const idx = lines.findIndex((l) => l.startsWith('# '));
  if (idx >= 0) {
    title = lines[idx].slice(2).trim();
    lines.splice(idx, 1);
  }

  const partRows = [];
  for (const raw of lines) {
    if (EXPECTED_HEADER.test(raw)) {
      // 表头之后紧跟分隔行，数据行在分隔行之后；这里逐行判断是否为数据行。
    }
    const cells = raw.startsWith('|') ? parseRow(raw) : null;
    if (cells && /^[A-Z]/.test(cells.id) && cells.id !== 'ID') partRows.push(cells);
  }
  rows.push(...partRows);

  const counts = { part: file, label, rows: partRows.length, status: {}, milestone: {} };
  for (const r of partRows) {
    const st = r.status.split(/[\s（(]/)[0];
    counts.status[st] = (counts.status[st] || 0) + 1;
    const ms = r.milestone.split(/[\s（(]/)[0];
    counts.milestone[ms] = (counts.milestone[ms] || 0) + 1;
  }
  stats.set(file, counts);
  files.push({ file, title });

  body += `\n## ${label}\n\n`;
  const sectionAnchors = [];
  for (const raw of lines) {
    const demoted = demote(raw);
    if (/^### \d+\./.test(demoted) || /^### [a-z0-9_]+ ·/.test(demoted)) {
      sectionAnchors.push(demoted.slice(4).trim());
    }
    body += demoted + '\n';
  }
  for (const a of sectionAnchors) toc.push({ part: label, section: a });
}

const totalRows = rows.length;
const statusTotals = {};
const msTotals = {};
for (const r of rows) {
  const st = r.status.split(/[\s（(]/)[0];
  statusTotals[st] = (statusTotals[st] || 0) + 1;
  const ms = r.milestone.split(/[\s（(]/)[0];
  msTotals[ms] = (msTotals[ms] || 0) + 1;
}

const pct = (n) => `${((n / totalRows) * 100).toFixed(1)}%`;
const STATUS_ORDER = ['已实现', '降级', '砍掉', '待实现'];
const fmtStatus = (counts) =>
  STATUS_ORDER.filter((k) => counts[k]).map((k) => `${k} ${counts[k]}`).join(' / ');
const coverageTable = [
  '| 分册 | 主题 | 台账行数 | 占比 | 状态分布 |',
  '| --- | --- | --- | --- | --- |',
  ...[...stats.values()].map(
    (s) =>
      `| ${s.part} | ${s.label} | ${s.rows} | ${pct(s.rows)} | ${fmtStatus(s.status)} |`,
  ),
  `| **合计** |  | **${totalRows}** | 100% | ${fmtStatus(statusTotals)} |`,
].join('\n');

const msTable = [
  '| 里程碑 | 台账行数 | 说明 |',
  '| --- | --- | --- |',
  ...[
    ['M0', '工程基座：crate、主题/i18n codegen、最小窗口、无头测试与截图工具链'],
    ['M1', '壳层与导航：标题栏、菜单栏、侧栏、路由、欢迎/扩展页、面板外壳'],
    ['M2', '浮层与检索：命令面板、搜索、历史、设置、关于、重命名、模态栈'],
    ['M3', '简单工具（<250 行）'],
    ['M4', '中等工具（250–600 行）'],
    ['M5', '复杂工具（>600 行）'],
    ['M6', '编辑器与代码工作区（含 text_editor / diff / 查找替换）'],
    ['M7', '重资产与降级工具（PDF / Office / Markdown / 图像 / 视频）'],
    ['M8', '系统集成与发布'],
    ['M9', '验收：全量对照、性能、回退演练'],
  ]
    .map(([ms, desc]) => `| ${ms} | ${msTotals[ms] || 0} | ${desc} |`),
].join('\n');

const tocText = toc
  .map((t) => `- ${t.section}`)
  .join('\n');

const appendix = `## 附录 A 分册自检与事实偏差汇总

本附录记录计划阶段勘察中发现的「任务描述/旧评估文档」与仓库现状不一致之处。这些偏差不改变迁移目标，但会改变工作量与验收口径；已同步登记到 \`00-master-plan.md\` §3 基线与差异登记表。

| 编号 | 偏差 | 证据 | 影响 |
| --- | --- | --- | --- |
| BASE-01 | UI 工具为 46 个（不是 47） | \`apps/desktop-tauri/src/tools/registry.ts\` 46 个 \`registerTool\`；\`apps/desktop-tauri/src/lib/tool-catalog.ts\` 48 条目 = 46 工具 + extensions + settings | 里程碑按 46 个工具排批次（GPUI 本版 43） |
| BASE-02 | \`<CodeEditor\` 引用 63 处 / 69 文件（旧评估 56/34） | \`rg -c '<CodeEditor'\` 汇总 | M6 编辑器替换面比旧评估大 |
| BASE-03 | popout 实际 5 个自定义尺寸，且对全部非 special 工具开放 | \`apps/desktop-tauri/src/lib/popout-window.ts:52\`、\`apps/desktop-tauri/src/lib/tool-catalog.ts:496/516/566/589/615\` | M2/M8 按「任意工具可 popout」实现 |
| BASE-04 | 不存在 \`apps/desktop-tauri/src/hooks/useToolShortcut.ts\`、\`apps/desktop-tauri/src/lib/shortcuts*\` | hook 在 \`apps/desktop-tauri/src/hooks/useShortcut.ts:133-140\`；默认键表在 \`apps/desktop-tauri/src/types/config.ts:149-183\` | 快捷键台账以实际文件为准 |
| BASE-05 | ToolPanel 无工具自身标题栏；工具名与 popout 按钮在标题栏 | \`apps/desktop-tauri/src/components/layout/Titlebar.tsx:73-99\` | M1 布局按标题栏承载工具名实现 |
| BASE-06 | App.tsx 无更新器事件订阅；Ctrl+F 搜索已定义未接线 | \`apps/desktop-tauri/src/App.tsx:452\`；更新检查在 \`UpdateSection\` 自管 | M2 搜索与 M8 更新器按实际行为实现或登记差异 |
| BASE-07 | \`jwt_parser\` 目录登记 backendId 但零 IPC（纯前端解析） | \`apps/desktop-tauri/src/lib/tool-catalog.ts:220\`、\`apps/desktop-tauri/src/tools/JwtParser.tsx\` | 原样对齐：GPUI 侧也走纯前端等价实现，不新增 IPC |
| BASE-08 | 历史清空无确认（设置项 \`confirm_on_clear\` 有读无调用）、命令面板清史无确认 | \`apps/desktop-tauri/src/components/HistoryPanel.tsx:39\` | 原样对齐（不擅自加确认），差异登记 DIFF-SHELL-xx |
| BASE-09 | SettingsPanel 使用原生 \`input type=checkbox\`；\`install_mode_label\` 中文硬编码 | \`apps/desktop-tauri/src/components/SettingsPanel.tsx\` | GPUI 用原生开关是对的；文案在 GPUI 侧走 i18n，登记 DIFF-I18N-01 |
| BASE-10 | \`DARK_PALETTES\` 在 sonner 与 code-editor 重复定义 | \`apps/desktop-tauri/src/components/ui/sonner.tsx\`、\`apps/desktop-tauri/src/components/ui/code-editor.tsx\` | GPUI theme 模块单一来源，登记 DIFF-THEME-01 |
| BASE-11 | 工具英文片段比中文多 5 个键 | \`apps/desktop-tauri/src/i18n/locales/tools/*.en.json\` 对 zh 的键差 | i18n codegen 以 zh 为准，缺键走 zh 回退（已登记 I18N-014 待 M3 校正） |
| BASE-12 | \`IpParser\`、\`ListComparer\` 仍是旧式 \`ConfigSection title\` + label/hint；ListComparer \`SelectTrigger\` 缺 \`h-7\`；ImageConverter 用原生 range/color | \`apps/desktop-tauri/src/tools/IpParser.tsx:250\`、\`apps/desktop-tauri/src/tools/ListComparer.tsx:136\`、\`apps/desktop-tauri/src/tools/ImageConverter.tsx:404/424\` | GPUI 按仓库统一标准（caption 微标签 + h-7）实现，登记 DIFF-UI-01..03 |
| BASE-13 | \`gpui\` 真实 crate 是 \`gpui-pre 0.3.14\`（经 gpui-kit 0.11.0 传递） | \`gpui-kit-0.11.0/Cargo.toml:275-277\` | API 订正均以 gpui-pre 0.3.14 源码为准 |
| BASE-14 | \`gpui-component\` 已带 \`theme::color::oklch()\`（OKLab→sRGB） | \`gpui-component-0.11.0/src/theme/color.rs:149\` | 主题 codegen 生成 \`oklch(L,C,H)\` 常量，M0 抽样逐像素核对后再定是否自研换算 |
`;

const cover = `# Qraft GPUI 迁移 · UI 逐行平价台账

> 状态：\`04-capability-decision-table.md\` 已于 2026-12-04 经用户确认（CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 暂缓）；GPUI 本版范围 43 个工具，Tauri 基线 46 个。
> 编写日期：2026-12-03 · 基线 commit：\`8395859\`（branch \`main\`）
> 依据：\`prd/gpui-migration/.spec.md\`（列定义、ID 命名空间、里程碑、状态词、证据规则）。

## 这份台账是什么

把 Qraft 现有 Tauri v2 + React 壳层与 46 个工具（GPUI 本版范围 43）的**每一个可见子项**（视图、组件、对话框、菜单项、快捷键、状态位、持久化字段、i18n 片段）展开成一行，标注 \`file:line\` 证据、GPUI 目标模块/组件、里程碑与状态。M0–M9 每一批开工前从本台账取行，收工后回填状态；「已实现」必须同时有代码路径与无头测试/截图证据。

不允许「看起来像但点不动」：每行最终只能是 \`已实现\`（有证据）、\`降级\`（能力降级决策表已批准）、\`砍掉\`（同一决策表已批准）三者之一；\`待实现\` 只能存在于未开工批次。

## 怎么用

1. 开工批次：\`rg '^\\| (SHELL|DIA|TOOL-<toolId>)' 01-ui-parity-inventory.md\` 取该批全部行。
2. 每行读证据列指向的源码（\`sed -n '<line>p'\`），按 GPUI 目标列落代码。
3. 收工：状态列改为 \`已实现 / 降级 / 砍掉\`，在差异登记表（\`00-master-plan.md\` §9）登记任何偏离，并跑：
   - \`node scripts/check-gpui-ledger.mjs\`（行数、ID、7 列、证据 file:line 存在性、46 工具覆盖（含砍掉行））
   - \`node scripts/check-gpui-ledger.mjs --strict\`（警告也当失败，CI 用）

## 覆盖度自检

${coverageTable}

状态含义：\`降级\` = GPUI 侧以更弱但可用的形态交付（登记 DIFF 编号）；\`砍掉\` = GPUI 侧不交付（登记 CAP/DIFF 编号）；\`已实现\` = 已有代码路径。2026-12-05 收口轮已按 GPUI 实际代码逐行回填，零 \`待实现\`；2026-12-09 第十一轮 P2 清零后按 \`check-gpui-ledger --strict\` 重新校对本表。

> **2026-12-15 行级收口**：PDF 组本轮补齐表单填写、叠加标注与页面转图片，13 行由「砍掉(CAP-02)」改为「已实现（单文档）」、1 行改为降级；PDF 仅剩多文档/Tab 与可见页虚拟化按 CAP 保留。状态分布：已实现 660 / 降级 404 / 砍掉 203（第三十轮复核 14 行）。
>
> **2026-12-15 第三十一轮复核**：PDF 缩放交互（\`TOOL-pdf_editor-025\`）与保存/页码/缩放区（\`-012\`）转为已实现；Office xlsx 单元格编辑与规模限制（\`TOOL-office_editor-014\`）由「砍掉(CAP-03)」转为已实现，表格渲染行（\`-013\`）改记内联编辑，导出（\`-015\`）转为已实现。状态分布：已实现 664 / 降级 402 / 砍掉 201。
>
> **2026-12-15 第三十二轮复核**：PDF 标签栏/合并与打开按钮/多文档会话（\`TOOL-pdf_editor-002/003/005\`）与 Office 标签项/多文档会话（\`TOOL-office_editor-002/005\`）复核——多文档会话与可交互标签栏落地；PDF 多文档由 2 行转已实现、标签栏保留 DIFF；Office 2 行转已实现；所有「已实现（单文档）」改为「已实现」（每标签编辑态由快照保持）。第二轮补记：PDF/Office 标签补齐 Enter/Space 键盘切换、焦点环与关闭按钮键盘激活，PDF 额外支持中键关闭与脏关闭确认，Office 标签带「标题 · 大小」tooltip；同时修复 PDF 预览 canvas 缺 \`top_0/left_0\` 导致页面位图加载后标注坐标区域错位的问题（无头断言锁定 canvas ↔ 预览元素 bounds 一致）。第三轮补记：标签栏补齐 \`TabList\`/\`Tab\`/\`aria-selected\` 语义与激活标签自动滚入视野（\`track_scroll\` + \`scroll_to_item\`，PDF/Office 各 1 个 12 标签无头用例）；PDF/Office 标签项（\`-002\`）保留 DIFF：GPUI 全局滚动条常显（Tauri Tab 栏为 hover 细滚动条）且滚入为即时而非 8px 平滑动画。可见页虚拟化继续按 \`CAP-02\` 砍掉。状态分布不变：已实现 667 / 降级 403 / 砍掉 197。
>
> **2026-12-16 第三十三轮台账复核**：按当前 GPUI 源码逐项复核 35 条旧「砍掉」记录，33 条实际已实现（hash_calculator 文件流式/进度/取消/拖放/快捷键 handoff；gzip_codec 文件通道/拖放/处理/下载；regex_tester 单元测试/调试器/代码生成；xml_formatter 缩进/属性换行/快捷键；json_formatter 快捷键与持久化；json_minifier 与 timestamp_converter handoff；base64 快捷键与 handoff；uuid/html 快捷键；certificate ASN.1 折叠；folder_analyzer 单文件解析面板；color_converter 明暗梯度；text_editor 对比差异分组与 5 项大文件只读视图能力；office_editor 另存入口与会话内存语义），2 条降级（base64 二进制预览保留图片预览 + 下载卡，音频/视频/PDF 不可内嵌播放；office_editor 搜索锚点已进索引但点击仅打开工具不滚动定位）。剩余「砍掉」集中于 CAP-04 Markdown WYSIWYG/多文档、CAP-02 PDF 可见页虚拟化、CAP-03 Office 版式依赖形态、DIFF-ARCH-05 前后端分流/后端契约等。状态分布更新为：已实现 700 / 降级 405 / 砍掉 162。
>
> **2026-12-17 编辑器补齐复核**：文本编辑器 \`TOOL-text_editor-019\` 转为已实现（括号配对着色 / 吸顶滚动 / Minimap 及设置热更新）；Markdown \`002/008\` 转已实现（大纲、主题选择），\`003/004/007/009/013/015\` 按当前能力更新为降级并收窄差异。状态分布：已实现 703 / 降级 407 / 砍掉 157。
>
> **2026-12-17 第二轮（Markdown 工作区 + PDF 连续多页）**：Markdown \`004/005/012/013\`（标签右键菜单/重命名/关闭三选、路径栏、Tauri 同款状态栏、首次示例文档与光标选区缓存）与 PDF \`013/023/024\`（连续页 slot、页尺寸索引布局、可见页虚拟化与滚出释放）转已实现。状态分布：已实现 710 / 降级 401 / 砍掉 156（合计 1267；零待实现）。
>
> **2026-12-17 第三轮（输入交互 + 持久化 + 大小上限对齐）**：\`TOOL-text_editor-007\` 转为已实现（左栏「打开的编辑器」行接入原生拖放，\`move_tab\` 按显示序执行固定区约束，与 Tauri \`reorderTabs\` 一致）；\`TOOL-pdf_editor-006\` 转为已实现（读前 \`metadata\` 校验 100MB 上限 + 本地化 \`err_file_too_large\`）；Markdown 大纲宽度/显隐持久化到 \`tool_prefs.markdown_editor_ui_v1\`；Markdown 20MB / Office 100MB 上限对齐 Tauri；\`.parts\` 分册与组装脚本重新同步（此前 33 轮状态/封面仅在组装稿）。状态分布：已实现 712 / 降级 399 / 砍掉 156。

### 里程碑分布

${msTable}

## 目录

${tocText}

## 阅读顺序与分册边界

- **01a 壳层与布局**：应用根/路由、标题栏、工具菜单栏、侧栏、工具面板外壳、欢迎页/扩展页、壳层组件、popout 窗口、文件打开与拖放、全局/工具快捷键。GPUI 侧对应 M1 与 M8。
- **01b 壳层浮层与基础设施**：命令面板、搜索、历史、设置、关于、重命名/错误边界/Toast、7 个 store 与持久化、35 个 UI 原语、主题 token 与 7 套 palette、i18n、系统集成可见行为。
- **01c/01d/01e 工具台账**：46 个工具按三组分工，逐工具记录配置区、主区分栏/编辑器、动作、状态提示、IPC 调用与独有交互；\`text_editor\` 为深挖行；\`pdf_editor / office_editor / markdown_editor\` 保留台账行但状态=砍掉(CAP-02/03/04)，本版不实现。
- 跨分册共享的 CodeEditor / ConfigSection / CopyAction / SendToMenu 契约在 01c 开头「跨工具前提」统一声明，其余分册引用不重复。

`;

writeFileSync(out, cover + body + '\n' + appendix, 'utf8');
console.log(`wrote ${out}`);
console.log(`rows=${totalRows} status=${JSON.stringify(statusTotals)}`);
console.log(`milestones=${JSON.stringify(msTotals)}`);
