#!/usr/bin/env node
// 把用户 2026-12-04 的能力决策落到工具台账行（pdf/office/markdown 三工具体裁）。
import fs from 'node:fs';

const root = new URL('../../..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const partsDir = `${root}/prd/gpui-migration/.parts`;
const files = ['01c-tools-1.md', '01d-tools-2.md', '01e-tools-3.md'];

const cap = { pdf_editor: 'CAP-02', office_editor: 'CAP-03', markdown_editor: 'CAP-04' };
const counts = {};
let total = 0;

for (const f of files) {
  const p = `${partsDir}/${f}`;
  const raw = fs.readFileSync(p, 'utf8');
  const eol = raw.includes('\r\n') ? '\r\n' : '\n';
  const lines = raw.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/^\| TOOL-(pdf_editor|office_editor|markdown_editor)-(\d{3}) \|/);
    if (!m) continue;
    const target = `| 砍掉(${cap[m[1]]}) |`;
    if (lines[i].trimEnd().endsWith(target)) continue;
    // 状态列是最后一列：整体替换为决策后的状态（原可能是 待实现 或 降级（登记））
    const next = lines[i].replace(/\|\s*[^|]*\s*\|\s*$/, target);
    if (next === lines[i]) throw new Error(`无法定位状态列：${lines[i].slice(0, 80)}`);
    lines[i] = next;
    counts[m[1]] = (counts[m[1]] ?? 0) + 1;
    total++;
  }
  fs.writeFileSync(p, lines.join(eol), 'utf8');
}
console.log('status patched:', JSON.stringify(counts), 'total', total);

// assemble-01 的封面文字同步
const ap = `${partsDir}/assemble-01.mjs`;
let a = fs.readFileSync(ap, 'utf8');
const pairs = [
  ['> 状态：\\`04-capability-decision-table.md\\` 待用户确认；本台账随 M0–M9 分批回填状态列。',
   '> 状态：\\`04-capability-decision-table.md\\` 已于 2026-12-04 经用户确认（CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 暂缓）；GPUI 本版范围 43 个工具，Tauri 基线 46 个。'],
  ['把 Qraft 现有 Tauri v2 + React 壳层与 46 个工具的**每一个可见子项**',
   '把 Qraft 现有 Tauri v2 + React 壳层与 46 个工具（GPUI 本版范围 43）的**每一个可见子项**'],
  ['（行数、ID、7 列、证据 file:line 存在性、46 工具覆盖）',
   '（行数、ID、7 列、证据 file:line 存在性、46 工具覆盖（含砍掉行））'],
  ['\\`text_editor / pdf_editor / office_editor\\` 为深挖行。',
   '\\`text_editor\\` 为深挖行；\\`pdf_editor / office_editor / markdown_editor\\` 保留台账行但状态=砍掉(CAP-02/03/04)，本版不实现。'],
  ['里程碑按 46 个工具排批次',
   '里程碑按 46 个工具排批次（GPUI 本版 43）'],
];
for (const [from, to] of pairs) {
  if (!a.includes(from)) throw new Error(`assemble-01 未找到：${from}`);
  a = a.replace(from, to);
}
fs.writeFileSync(ap, a, 'utf8');
console.log('assemble-01 cover patched');
