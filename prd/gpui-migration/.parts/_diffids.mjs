import fs from 'node:fs';
const parts = ['01a-shell', '01b-shell', '01c-tools-1', '01d-tools-2', '01e-tools-3'].map(
  (p) => `prd/gpui-migration/.parts/${p}.md`,
);
const idre = /^\|\s*([A-Z][A-Z0-9]*(?:-[a-z0-9_]+)?-\d{3})\b/;
const ids = (f) =>
  fs
    .readFileSync(f, 'utf8')
    .split(/\r?\n/)
    .map((l) => l.match(idre))
    .filter(Boolean)
    .map((m) => m[1]);

const p = new Set();
parts.forEach((f) => ids(f).forEach((i) => p.add(i)));

const a = ids('prd/gpui-migration/01-ui-parity-inventory.md');
const extra = a.filter((i) => !p.has(i));

console.log('parts unique', p.size, 'assembled rows', a.length, 'extra', extra.length, extra.slice(0, 25));
console.log('dups in assembled', a.length - new Set(a).size);
