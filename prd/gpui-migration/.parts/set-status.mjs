#!/usr/bin/env node
/**
 * 台账状态回填工具（计划期辅助，不是运行时依赖）。
 *
 * 只改目标行的第 7 列，且同时更新分册与组装后的 01，避免下次
 * `assemble-01.mjs` 覆盖回填结果。
 *
 * 用法：node prd/gpui-migration/.parts/set-status.mjs
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const FILES = [
  'prd/gpui-migration/.parts/01a-shell.md',
  'prd/gpui-migration/.parts/01b-shell.md',
  'prd/gpui-migration/01-ui-parity-inventory.md',
];

const UPDATES = new Map([
  ['SHELL-003', '已实现'],
  ['SHELL-004', '已实现'],
  ['SHELL-005', '已实现'],
  ['SHELL-006', '已实现'],
  ['SHELL-009', '已实现'],
  ['SHELL-010', '已实现'],
  ['SHELL-011', '已实现'],
  ['SHELL-013', '已实现'],
  ['SHELL-014', '已实现'],
  ['SHELL-057', '已实现'],
  ['SHELL-059', '已实现'],
  ['SHELL-061', '已实现'],
  ['SHELL-101', '已实现'],
  ['SHELL-102', '已实现'],
  ['SHELL-104', '已实现'],
  ['SHELL-110', '已实现'],
  ['SHELL-114', '已实现'],
  ['SHELL-118', '已实现'],
  ['SHELL-119', '已实现'],
  ['SHELL-125', '已实现'],
  ['SHELL-128', '已实现'],
  ['SHELL-133', '已实现'],
  ['SHELL-134', '已实现'],
  ['SHELL-135', '已实现'],
  ['SHELL-138', '已实现'],
  ['SHELL-155', '已实现'],
  ['SHELL-158', '已实现'],
  ['SHELL-160', '已实现'],
  ['SHELL-161', '已实现'],
  ['SHELL-162', '已实现'],
  ['SHELL-163', '已实现'],
  ['SHELL-164', '已实现'],
  ['SHELL-166', '已实现'],
  ['SHELL-167', '已实现'],
  ['SHELL-168', '已实现'],
  ['SHELL-169', '已实现'],
  ['SHELL-170', '已实现'],
  ['SHELL-171', '已实现'],
  ['SHELL-173', '已实现'],
  ['SHELL-174', '已实现'],
  ['SHELL-182', '已实现'],
  ['SHELL-185', '已实现'],
  ['THEME-001', '已实现'],
  ['I18N-001', '已实现'],
  ['I18N-003', '已实现'],
  ['I18N-004', '已实现'],
  ['I18N-005', '已实现'],
  ['I18N-006', '已实现'],
  ['I18N-008', '降级(DIFF-I18N-02)'],
  ['I18N-009', '已实现'],
  ['I18N-015', '已实现'],
  ['I18N-023', '已实现'],
  ['I18N-024', '降级(DIFF-ARCH-04)'],
  ['SHELL-058', '降级(DIFF-UI-05)'],
]);

let changed = 0;
for (const rel of FILES) {
  const path = join(ROOT, rel);
  const lines = readFileSync(path, 'utf8').split('\n');
  let local = 0;
  for (let i = 0; i < lines.length; i += 1) {
    const match = /^\|\s*([A-Z][A-Z0-9]*(?:-[a-z0-9_]+)?-\d{3})\s*\|/.exec(lines[i]);
    if (!match) continue;
    const status = UPDATES.get(match[1]);
    if (!status) continue;
    const cells = lines[i].split('|');
    if (cells.length < 8) continue;
    cells[cells.length - 2] = ` ${status} `;
    lines[i] = cells.join('|');
    local += 1;
    changed += 1;
  }
  writeFileSync(path, lines.join('\n'));
  console.log(`${rel}: ${local} rows`);
}
console.log(`total ${changed} rows updated`);
