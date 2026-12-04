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
const coverageTable = [
  '| 分册 | 主题 | 台账行数 | 占比 | 状态分布 |',
  '| --- | --- | --- | --- | --- |',
  ...[...stats.values()].map(
    (s) =>
      `| ${s.part} | ${s.label} | ${s.rows} | ${pct(s.rows)} | ${Object.entries(s.status)
        .map(([k, v]) => `${k} ${v}`)
        .join(' / ')} |`,
  ),
  `| **合计** |  | **${totalRows}** | 100% | ${Object.entries(statusTotals)
    .map(([k, v]) => `${k} ${v}`)
    .join(' / ')} |`,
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
| BASE-01 | UI 工具为 46 个（不是 47） | \`src/tools/registry.ts\` 46 个 \`registerTool\`；\`src/lib/tool-catalog.ts\` 48 条目 = 46 工具 + extensions + settings | 里程碑按 46 个工具排批次（GPUI 本版 43） |
| BASE-02 | \`<CodeEditor\` 引用 63 处 / 69 文件（旧评估 56/34） | \`rg -c '<CodeEditor'\` 汇总 | M6 编辑器替换面比旧评估大 |
| BASE-03 | popout 实际 5 个自定义尺寸，且对全部非 special 工具开放 | \`src/lib/popout-window.ts:52\`、\`src/lib/tool-catalog.ts:496/516/566/589/615\` | M2/M8 按「任意工具可 popout」实现 |
| BASE-04 | 不存在 \`src/hooks/useToolShortcut.ts\`、\`src/lib/shortcuts*\` | hook 在 \`src/hooks/useShortcut.ts:133-140\`；默认键表在 \`src/types/config.ts:149-183\` | 快捷键台账以实际文件为准 |
| BASE-05 | ToolPanel 无工具自身标题栏；工具名与 popout 按钮在标题栏 | \`src/components/layout/Titlebar.tsx:73-99\` | M1 布局按标题栏承载工具名实现 |
| BASE-06 | App.tsx 无更新器事件订阅；Ctrl+F 搜索已定义未接线 | \`src/App.tsx:452\`；更新检查在 \`UpdateSection\` 自管 | M2 搜索与 M8 更新器按实际行为实现或登记差异 |
| BASE-07 | \`jwt_parser\` 目录登记 backendId 但零 IPC（纯前端解析） | \`src/lib/tool-catalog.ts:220\`、\`src/tools/JwtParser.tsx\` | 原样对齐：GPUI 侧也走纯前端等价实现，不新增 IPC |
| BASE-08 | 历史清空无确认（设置项 \`confirm_on_clear\` 有读无调用）、命令面板清史无确认 | \`src/components/HistoryPanel.tsx:39\` | 原样对齐（不擅自加确认），差异登记 DIFF-SHELL-xx |
| BASE-09 | SettingsPanel 使用原生 \`input type=checkbox\`；\`install_mode_label\` 中文硬编码 | \`src/components/SettingsPanel.tsx\` | GPUI 用原生开关是对的；文案在 GPUI 侧走 i18n，登记 DIFF-I18N-01 |
| BASE-10 | \`DARK_PALETTES\` 在 sonner 与 code-editor 重复定义 | \`src/components/ui/sonner.tsx\`、\`src/components/ui/code-editor.tsx\` | GPUI theme 模块单一来源，登记 DIFF-THEME-01 |
| BASE-11 | 工具英文片段比中文多 5 个键 | \`src/i18n/locales/tools/*.en.json\` 对 zh 的键差 | i18n codegen 以 zh 为准，缺键走 zh 回退（已登记 I18N-014 待 M3 校正） |
| BASE-12 | \`IpParser\`、\`ListComparer\` 仍是旧式 \`ConfigSection title\` + label/hint；ListComparer \`SelectTrigger\` 缺 \`h-7\`；ImageConverter 用原生 range/color | \`src/tools/IpParser.tsx:250\`、\`src/tools/ListComparer.tsx:136\`、\`src/tools/ImageConverter.tsx:404/424\` | GPUI 按仓库统一标准（caption 微标签 + h-7）实现，登记 DIFF-UI-01..03 |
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

状态含义：\`待实现\` = 计划中未开工；\`降级\` = GPUI 侧以更弱但可用的形态交付（须能力决策表批准）；\`砍掉\` = GPUI 侧不交付（须批准）；\`已实现\` = 已有代码 + 证据。当前全部为 \`待实现 / 降级 / 砍掉\`，属计划阶段正常状态。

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
