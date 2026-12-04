// 按 toolId 统计工具源码行数并分档，用于校准 00 计划 M3/M4/M5 工具数量。
import fs from 'node:fs';
import path from 'node:path';

const reg = fs.readFileSync('src/tools/registry.ts', 'utf8');
const re = /registerTool\(\s*['"]([a-z0-9_]+)['"]\s*,\s*\(\)\s*=>\s*import\(\s*['"]\.\/([^'"]+)['"]/g;
const tools = [];
let m;
while ((m = re.exec(reg))) tools.push({ id: m[1], file: 'src/tools/' + m[2] });

const resolve = (base) => {
  for (const cand of [base + '.tsx', base + '.ts', base + '/index.tsx', base + '/index.ts']) {
    if (fs.existsSync(cand)) return cand;
  }
  return null;
};

const count = (f) => {
  if (!f || !fs.existsSync(f)) return -1;
  return fs.readFileSync(f, 'utf8').split('\n').length;
};

// 对目录式工具（import 到 index.tsx 时）统计整个目录的生产源码（排除测试）
const dirLines = (p) => {
  const dir = path.dirname(p);
  const files = fs.readdirSync(dir, { recursive: true }).filter((f) => /\.(tsx?|ts)$/.test(f));
  let n = 0;
  let used = 0;
  for (const f of files) {
    if (/\.(test|spec)\.(tsx?|ts)$/.test(f)) continue;
    n += count(path.join(dir, f));
    used++;
  }
  return { n, used };
};

const rows = [];
for (const t of tools) {
  const f = resolve(t.file) || t.file;
  const isIndex = /\/index\.(tsx?|ts)$/.test(f) || /\/[A-Za-z]+\.(tsx?|ts)$/.test(f);
  let lines = count(f);
  // 只有入口位于 src/tools 子目录（如 pdf/、markdown-editor/、code-editor-workspace/）时才按目录统计生产源码；
  // src/tools 根目录下的单文件工具不做目录聚合，否则会把整个工具目录算进去。
  if (fs.existsSync(f) && path.dirname(f) !== 'src/tools') {
    lines = dirLines(f).n;
  }
  rows.push({ id: t.id, file: f, lines });
}
rows.sort((a, b) => b.lines - a.lines);
for (const r of rows) console.log(String(r.lines).padStart(6) + '  ' + r.id + '  ' + r.file);
const bucket = (lo, hi) => rows.filter((r) => r.lines >= lo && r.lines < hi).length;
console.log('---');
console.log('<250 :', bucket(0, 250));
console.log('250-600 :', bucket(250, 600));
console.log('>=600 :', bucket(600, 1e9));
console.log('total :', rows.length);
