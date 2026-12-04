import fs from 'node:fs';

const lines = fs.readFileSync('prd/gpui-migration/01-ui-parity-inventory.md', 'utf8').split(/\r?\n/);
const idre = /^\|\s*([A-Z][A-Z0-9]*(?:-[a-z0-9_]+)?-\d{3})\b/;
const rows = [];
for (const l of lines) {
  const m = l.match(idre);
  if (!m) continue;
  const cells = l
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split(/(?<!\\)\|/)
    .map((c) => c.trim().replace(/\\\|/g, '|'));
  if (cells.length !== 7) continue;
  rows.push({ id: m[1], ms: cells[5], status: cells[6], target: cells[4] });
}
const nonPending = rows.filter((r) => !r.status.startsWith('待实现'));
for (const r of nonPending) console.log(`${r.id}\t${r.ms}\t${r.status}\t${r.target.slice(0, 90)}`);
console.log('total', rows.length, 'nonPending', nonPending.length);
