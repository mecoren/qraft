#!/usr/bin/env node
/**
 * Rune 壳全量能力台账校验器（第 59 轮 N5）。
 *
 * 校验 `prd/rune-migration/60-rune-capability-ledger.md`：
 *   - 46 个目录工具（非 special）每个至少一行 `TOOL-<toolId>-NNN`；
 *   - ID 唯一，状态仅为 已实现 / 降级 / 砍掉；
 *   - 证据必须是仓库内真实存在的 `file:line`（行号不越界）；
 *   - 降级 + 砍掉 行数占比 ≤ 30%。
 *
 * 用法：node scripts/check-rune-ledger.mjs
 */
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const LEDGER = 'prd/rune-migration/60-rune-capability-ledger.md';
const CATALOG = 'apps/desktop-tauri/src/lib/tool-catalog.ts';
const VALID_STATUS = new Set(['已实现', '降级', '砍掉']);
const MAX_DEGRADED_RATIO = 0.3;

const errors = [];
const err = (msg) => errors.push(msg);

/** 非 special 工具 id（与 check-rune-parity.mjs 同口径）。 */
function expectedTools() {
  const text = readFileSync(join(ROOT, CATALOG), 'utf8');
  const matches = [...text.matchAll(/^\s+id:\s*'([a-z0-9_]+)'/gm)];
  const ids = [];
  matches.forEach((match, index) => {
    const start = match.index ?? 0;
    const end = matches[index + 1]?.index ?? text.length;
    const block = text.slice(start, end);
    if (!/\bspecial\s*:/.test(block)) ids.push(match[1]);
  });
  return ids;
}

if (!existsSync(join(ROOT, LEDGER))) {
  console.error(`缺少台账文件：${LEDGER}`);
  process.exit(1);
}

const lines = readFileSync(join(ROOT, LEDGER), 'utf8').split(/\r?\n/);
const fileCache = new Map();
const lineCount = (rel) => {
  if (!fileCache.has(rel)) {
    const abs = join(ROOT, rel);
    fileCache.set(abs, existsSync(abs) ? readFileSync(abs, 'utf8').split(/\r?\n/).length : null);
  }
  return fileCache.get(rel);
};

const seen = new Set();
const covered = new Set();
let total = 0;
let degraded = 0;
let cut = 0;
const toolPattern = /^TOOL-([a-z0-9_]+)-\d{3}$/;
const capPattern = /^CAP-\d{2}$/;

for (const [index, line] of lines.entries()) {
  if (!line.startsWith('|')) continue;
  const cells = line
    .split('|')
    .slice(1, -1)
    .map((cell) => cell.trim());
  if (cells.length !== 6) continue;
  if (cells[0] === 'ID' || /^-+$/.test(cells[0])) continue;
  const [id, tool, capability, status, evidence, note] = cells;
  const lineNo = index + 1;
  const toolMatch = toolPattern.exec(id);
  if (!toolMatch && !capPattern.test(id)) {
    err(`第 ${lineNo} 行：ID 格式非法（${id}）`);
    continue;
  }
  if (seen.has(id)) err(`第 ${lineNo} 行：ID 重复（${id}）`);
  seen.add(id);
  if (!VALID_STATUS.has(status)) {
    err(`第 ${lineNo} 行：状态非法（${status}）`);
  }
  if (!capability || !note) err(`第 ${lineNo} 行：能力/说明不得为空`);
  if (toolMatch) {
    covered.add(toolMatch[1]);
    if (tool !== toolMatch[1]) {
      err(`第 ${lineNo} 行：TOOL id 的工具（${toolMatch[1]}）与工具列（${tool}）不一致`);
    }
  }
  const rawEvidence = evidence.replace(/`/g, '').trim();
  const match = /^([A-Za-z0-9_@./-]+\.(?:rs|tsx?|mjs|json|md|toml|yml|yaml)):(\d+)(?:-(\d+))?$/.exec(
    rawEvidence,
  );
  if (!match) {
    err(`第 ${lineNo} 行：证据需为 file:line（${evidence}）`);
  } else {
    const [, rel, startText, endText] = match;
    const count = lineCount(rel);
    if (count === null) {
      err(`第 ${lineNo} 行：证据文件不存在（${rel}）`);
    } else {
      const start = Number(startText);
      const end = endText ? Number(endText) : start;
      if (start < 1 || end < start || end > count) {
        err(`第 ${lineNo} 行：证据行号越界（${rel}:${startText}，文件共 ${count} 行）`);
      }
    }
  }
  total += 1;
  if (status === '降级') degraded += 1;
  if (status === '砍掉') cut += 1;
}

const expected = expectedTools();
const missing = expected.filter((tool) => !covered.has(tool));
if (missing.length > 0) err(`以下工具缺少 TOOL-<toolId>-NNN 台账行：${missing.join(', ')}`);
const extraTools = [...covered].filter((tool) => !expected.includes(tool));
if (extraTools.length > 0) err(`台账包含目录外工具：${extraTools.join(', ')}`);

const ratio = total > 0 ? (degraded + cut) / total : 1;
if (total === 0) err('台账没有任何数据行');
if (ratio > MAX_DEGRADED_RATIO) {
  err(
    `降级+砍掉占比 ${(ratio * 100).toFixed(1)}% 超过 ${MAX_DEGRADED_RATIO * 100}% 门槛（${degraded + cut}/${total}）`,
  );
}

if (errors.length > 0) {
  console.error(`rune ledger: ${errors.length} 项失败`);
  for (const message of errors) console.error(`  - ${message}`);
  process.exit(1);
}

console.log(
  `rune ledger: tools ${covered.size}/${expected.length} · rows ${total} · 已实现 ${total - degraded - cut} · 降级 ${degraded} · 砍掉 ${cut} · 降级+砍掉 ${(ratio * 100).toFixed(1)}%（≤30%）— 通过`,
);
