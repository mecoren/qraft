#!/usr/bin/env node
/**
 * GPUI 工具覆盖校验（CI 门禁用）。
 *
 * 真相源：
 * - `apps/desktop-tauri/src/lib/tool-catalog.ts` 的目录条目（id + special 标记）
 * - `apps/desktop-gpui/src/ui/tools/mod.rs` 的 `tool_views!` 注册表
 * - `apps/desktop-gpui/src/catalog/generated.rs` 的 CUT_TOOL_IDS（第十八轮起为空）
 *
 * 校验：每个非 special 且未砍掉的工具 id 必须在 GPUI 注册表出现；
 * 注册表不得出现目录之外的 id。退出码非 0 即失败。
 */
import { readFileSync, existsSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const catalogPath = resolve(root, 'apps/desktop-tauri/src/lib/tool-catalog.ts');
const modPath = resolve(root, 'apps/desktop-gpui/src/ui/tools/mod.rs');
const generatedPath = resolve(root, 'apps/desktop-gpui/src/catalog/generated.rs');

for (const path of [catalogPath, modPath, generatedPath]) {
  if (!existsSync(path)) {
    console.error(`missing file: ${path}`);
    process.exit(1);
  }
}

const catalog = readFileSync(catalogPath, 'utf8');
const mod = readFileSync(modPath, 'utf8');
const generated = readFileSync(generatedPath, 'utf8');

/** 目录条目：`id: '...'`；`special` 标记的导航页（extensions/settings）不计。 */
const catalogIds = new Set();
for (const match of catalog.matchAll(/^\s+id:\s*'([a-z0-9_]+)'/gm)) {
  const start = match.index ?? 0;
  const next = catalog.indexOf("id: '", start + match[0].length);
  const block = catalog.slice(start, next === -1 ? undefined : next);
  if (/\bspecial\s*:/.test(block)) continue;
  catalogIds.add(match[1]);
}
const cutMatch = generated.match(/CUT_TOOL_IDS[^=]*=\s*&\[([^\]]*)\]/s);
const cutIds = new Set(
  (cutMatch ? cutMatch[1] : '').match(/"([^"]+)"/g)?.map((s) => s.replaceAll('"', '')) ?? [],
);

const expected = [...catalogIds].filter((id) => !cutIds.has(id));

const registered = new Set();
for (const match of mod.matchAll(/@\s*"([a-z0-9_]+)"/g)) {
  registered.add(match[1]);
}

const missing = expected.filter((id) => !registered.has(id));
const extra = [...registered].filter((id) => !catalogIds.has(id));

if (missing.length > 0 || extra.length > 0) {
  if (missing.length > 0) console.error('missing GPUI views:', missing.join(', '));
  if (extra.length > 0) console.error('unknown GPUI views:', extra.join(', '));
  process.exit(1);
}

console.log(
  `gpui tools: ${registered.size} registered, ${expected.length} expected (${cutIds.size} cut) — OK`,
);
