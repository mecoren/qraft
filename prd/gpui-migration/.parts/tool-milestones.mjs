// 从台账统计每个工具的里程碑（取该工具行里出现最多的里程碑）与行数，校准 00 计划 §5 的数量。
import fs from 'node:fs';

const t = fs.readFileSync('prd/gpui-migration/01-ui-parity-inventory.md', 'utf8').split(/\r?\n/);
const byTool = new Map();
for (const line of t) {
  if (!line.startsWith('| TOOL-')) continue;
  const c = line.replace(/^\|/, '').replace(/\|$/, '').split('|').map((s) => s.trim());
  if (c.length !== 7) continue;
  const id = c[0];
  const m = id.match(/^TOOL-([a-z0-9_]+)-\d+$/);
  if (!m) continue;
  const tool = m[1];
  const ms = c[5].split(/[\s（(]/)[0];
  if (!byTool.has(tool)) byTool.set(tool, { rows: 0, ms: {} });
  const e = byTool.get(tool);
  e.rows++;
  e.ms[ms] = (e.ms[ms] || 0) + 1;
}
const dist = {};
for (const [tool, e] of byTool) {
  const top = Object.entries(e.ms).sort((a, b) => b[1] - a[1])[0][0];
  dist[top] = dist[top] || [];
  dist[top].push(`${tool}(${e.rows})`);
}
for (const k of Object.keys(dist).sort()) {
  console.log(`${k} (${dist[k].length} tools): ${dist[k].join(', ')}`);
}
console.log('tools total:', byTool.size, 'rows:', [...byTool.values()].reduce((a, b) => a + b.rows, 0));
