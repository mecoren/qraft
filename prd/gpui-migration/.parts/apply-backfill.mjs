#!/usr/bin/env node
/**
 * 台账状态回填（2026-12-05 收口轮）。
 *
 * 输入 `status-01a.txt` … `status-01e.txt`：每行 `ID 状态`（状态不含空格）。
 * 同时改写 01a–01e 分册与组装后的 `01-ui-parity-inventory.md`，避免再次
 * `assemble-01.mjs` 时覆盖回填结果。
 *
 * 用法：node prd/gpui-migration/.parts/apply-backfill.mjs
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(here, '../../..');

const MAP_FILES = ['01a', '01b', '01c', '01d', '01e'].map((part) => join(here, `status-${part}.txt`));
const FILES = [
  'prd/gpui-migration/.parts/01a-shell.md',
  'prd/gpui-migration/.parts/01b-shell.md',
  'prd/gpui-migration/.parts/01c-tools-1.md',
  'prd/gpui-migration/.parts/01d-tools-2.md',
  'prd/gpui-migration/.parts/01e-tools-3.md',
  'prd/gpui-migration/01-ui-parity-inventory.md',
];

const updates = new Map();
for (const path of MAP_FILES) {
  if (!existsSync(path)) {
    console.error(`缺少回填映射：${path}`);
    process.exit(1);
  }
  for (const line of readFileSync(path, 'utf8').split('\n')) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith('#')) continue;
    const [id, status] = trimmed.split(/\s+/);
    if (!id || !status) {
      console.error(`映射行格式错误：${line}`);
      process.exit(1);
    }
    updates.set(id, status);
  }
}

const validStatus = /^(已实现|降级|砍掉)(\((CAP-\d+[a-z]?|DIFF-[A-Z0-9]+-\d+[a-z]?)\))?$/;
for (const [id, status] of updates) {
  if (!validStatus.test(status)) {
    console.error(`非法状态：${id} = ${status}`);
    process.exit(1);
  }
}

const idRe = /^\|\s*([A-Z][A-Z0-9]*(?:-[a-z0-9_]+)?-\d{3})\s*\|/;
const seen = new Set();
let changed = 0;
for (const rel of FILES) {
  const path = join(ROOT, rel);
  const lines = readFileSync(path, 'utf8').split('\n');
  let local = 0;
  for (let i = 0; i < lines.length; i += 1) {
    const match = idRe.exec(lines[i]);
    if (!match) continue;
    const status = updates.get(match[1]);
    if (!status) continue;
    const cells = lines[i].split('|');
    if (cells.length < 8) continue;
    cells[cells.length - 2] = ` ${status} `;
    lines[i] = cells.join('|');
    seen.add(match[1]);
    local += 1;
    changed += 1;
  }
  writeFileSync(path, lines.join('\n'));
  console.log(`${rel}: ${local}`);
}

const missing = [...updates.keys()].filter((id) => !seen.has(id));
if (missing.length > 0) {
  console.error(`映射 ID 未在台账命中：${missing.join(', ')}`);
  process.exit(1);
}
console.log(`total ${changed} rows / ${updates.size} ids`);
