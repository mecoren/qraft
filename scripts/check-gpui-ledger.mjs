#!/usr/bin/env node
/**
 * GPUI 迁移台账校验器
 *
 * 用途：在 CI 与本地校验 `prd/gpui-migration/01-ui-parity-inventory.md`（以及
 * `.parts/*.md` 分片）的逐行台账是否「零悬空」：
 *   - 每个数据行列数对齐表头，7 列齐全
 *   - ID 全局唯一，命名空间合法（SHELL/DIA/STATE/SHORTCUT/UI/THEME/I18N/SYS/TOOL-<toolId>）
 *   - 状态只能是 待实现/降级/砍掉/已实现（允许括注 CAP-xx/DIFF-xx）
 *   - `--strict` 额外要求：零「待实现」；降级/砍掉必须带 CAP-xx 或 DIFF-xx 编号
 *   - 里程碑必须是 M0–M9
 *   - 证据列必须带真实 `file:line`，文件存在且行号不超过文件行数
 *   - 46 个已注册工具每个至少有一行 `TOOL-<toolId>-xxx`
 *
 * 用法：
 *   node scripts/check-gpui-ledger.mjs                       # 校验组装后的 01
 *   node scripts/check-gpui-ledger.mjs --parts               # 校验 .parts 分片
 *   node scripts/check-gpui-ledger.mjs a.md b.md             # 校验指定文件
 *   node scripts/check-gpui-ledger.mjs --strict              # 警告也视为失败
 */
import { readFileSync, readdirSync, existsSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const LEDGER = 'prd/gpui-migration/01-ui-parity-inventory.md';
const PARTS_DIR = 'prd/gpui-migration/.parts';
const CATALOG = 'apps/desktop-tauri/src/lib/tool-catalog.ts';

const VALID_STATUS = ['待实现', '降级', '砍掉', '已实现'];
const VALID_NAMESPACES = new Set([
  'SHELL',
  'DIA',
  'STATE',
  'SHORTCUT',
  'UI',
  'THEME',
  'I18N',
  'SYS',
]);
const ID_RE = /^([A-Z][A-Z0-9]*)(?:-([a-z0-9_]+))?-(\d{3})$/;
const ROW_RE = /^\|/;
const LINE_REF_RE =
  /([A-Za-z0-9_@./-]+\.(?:tsx?|rs|css|json|mjs|cjs|md|toml|html|ts|yml|yaml)):(\d+)(?:-(\d+))?/g;
const PATH_ONLY_RE = /([A-Za-z0-9_@./-]+\.(?:tsx?|rs|css|json|mjs|cjs|md|toml|html|yml|yaml))/g;

const args = process.argv.slice(2);
const strict = args.includes('--strict');
const useParts = args.includes('--parts');
const explicit = args.filter((a) => !a.startsWith('--'));

const errors = [];
const warnings = [];

function err(file, line, msg) {
  errors.push(`${file}:${line} ${msg}`);
}

function warn(file, line, msg) {
  warnings.push(`${file}:${line} ${msg}`);
}

/** 收集工具目录里注册的 toolId（catalog 的 `id: 'xxx'` 与 registry 的 registerTool 双源）。 */
function collectToolIds() {
  const ids = new Set();
  const catalogPath = join(ROOT, CATALOG);
  if (!existsSync(catalogPath)) {
    warn(CATALOG, 0, '找不到工具目录文件，跳过覆盖度检查');
    return ids;
  }
  const lines = readFileSync(catalogPath, 'utf8').split('\n');
  // special 是设置/扩展等应用内页面，不是工具，不参与覆盖度
  const specialEntries = new Set();
  lines.forEach((line, i) => {
    if (/^\s+special: '/.test(line)) {
      for (let j = i; j >= Math.max(0, i - 12); j -= 1) {
        const m = /^\s+id: '([a-z0-9_]+)'/.exec(lines[j]);
        if (m) {
          specialEntries.add(m[1]);
          break;
        }
      }
    }
  });
  lines.forEach((line) => {
    const m = /^\s+id: '([a-z0-9_]+)'/.exec(line);
    if (m && !specialEntries.has(m[1])) ids.add(m[1]);
  });
  const registryPath = join(ROOT, 'apps/desktop-tauri/src/tools/registry.ts');
  if (existsSync(registryPath)) {
    const reg = readFileSync(registryPath, 'utf8');
    for (const m of reg.matchAll(/registerTool\(\s*'([a-z0-9_]+)'/g)) ids.add(m[1]);
  }
  return ids;
}

/** 仓库文件索引：把证据里的裸文件名（无目录）解析到唯一真实路径。 */
const fileIndex = new Map();
function buildFileIndex() {
  const roots = ['apps', 'crates', 'scripts', 'prd'];
  const walk = (rel) => {
    const abs = join(ROOT, rel);
    if (!existsSync(abs)) return;
    for (const entry of readdirSync(abs, { withFileTypes: true })) {
      if (entry.name.startsWith('.') || entry.name === 'target' || entry.name === 'node_modules')
        continue;
      const childRel = `${rel}/${entry.name}`;
      if (entry.isDirectory()) {
        walk(childRel);
      } else {
        if (!fileIndex.has(entry.name)) fileIndex.set(entry.name, []);
        fileIndex.get(entry.name).push(childRel);
      }
    }
  };
  for (const r of roots) walk(r);
}
buildFileIndex();

/** 校验一个证据单元格：file:line 必须存在且行号落界；只有路径给警告。 */
function checkEvidence(file, lineNo, cell) {
  const refs = [...cell.matchAll(LINE_REF_RE)];
  if (refs.length === 0) {
    const paths = [...cell.matchAll(PATH_ONLY_RE)];
    const globs = [...cell.matchAll(/([A-Za-z0-9_@./-]*\*[A-Za-z0-9_@./*-]*)/g)];
    if (globs.length > 0) {
      const dir = globs[0][1].split('*')[0].replace(/\/[^/]*$/, '');
      if (existsSync(join(ROOT, dir))) {
        warn(file, lineNo, `聚合证据（glob）：${globs[0][1]}`);
        return;
      }
    }
    if (paths.length === 0) {
      err(file, lineNo, '证据列没有任何文件引用');
      return;
    }
    warn(file, lineNo, `证据列缺少行号：${paths[0][1]}`);
  }
  for (const ref of refs) {
    const [, rawPath, startRaw, endRaw] = ref;
    if (rawPath.startsWith('http')) continue;
    let relPath = rawPath;
    let abs = join(ROOT, relPath);
    if (!existsSync(abs)) {
      // 裸文件名（证据单元格里沿用前文目录的简写）：按唯一后缀解析
      const candidates = fileIndex.get(rawPath.split('/').pop()) ?? [];
      if (candidates.length === 1) {
        relPath = candidates[0];
        abs = join(ROOT, relPath);
        warn(file, lineNo, `证据使用裸文件名，已按唯一匹配解析：${rawPath} → ${relPath}`);
      } else if (candidates.length > 1) {
        err(
          file,
          lineNo,
          `证据裸文件名不唯一：${rawPath}（候选 ${candidates.slice(0, 3).join(', ')}…）`,
        );
        continue;
      } else {
        err(file, lineNo, `证据文件不存在：${rawPath}`);
        continue;
      }
    }
    if (!statSync(abs).isFile()) {
      err(file, lineNo, `证据路径不是文件：${relPath}`);
      continue;
    }
    const total = readFileSync(abs, 'utf8').split('\n').length;
    const start = Number(startRaw);
    const end = endRaw ? Number(endRaw) : start;
    if (start < 1 || end > total || end < start) {
      err(
        file,
        lineNo,
        `证据行号越界：${relPath}:${startRaw}${endRaw ? `-${endRaw}` : ''}（文件共 ${total} 行）`,
      );
    }
  }
}

/** 解析一个 markdown 文件里的所有 7 列台账表。 */
function checkFile(file) {
  const abs = join(ROOT, file);
  if (!existsSync(abs)) {
    err(file, 0, '文件不存在');
    return [];
  }
  const lines = readFileSync(abs, 'utf8').split('\n');
  const rows = [];
  let headerCount = 0;
  let inTable = false;
  for (let i = 0; i < lines.length; i += 1) {
    const text = lines[i];
    const lineNo = i + 1;
    if (!ROW_RE.test(text)) {
      inTable = false;
      headerCount = 0;
      continue;
    }
    const cells = text
      .split(/(?<!\\)\|/)
      .slice(1, -1)
      .map((c) => c.trim().replace(/\\\|/g, '|'));
    // 表头：首格是 ID
    if (cells[0] === 'ID') {
      inTable = true;
      headerCount = cells.length;
      if (headerCount !== 7) err(file, lineNo, `表头应为 7 列，实际 ${headerCount} 列`);
      continue;
    }
    // 分隔行
    if (cells.every((c) => /^:?-{3,}:?$/.test(c))) continue;
    if (!inTable) continue;
    if (cells.length !== headerCount) {
      err(file, lineNo, `数据行 ${cells.length} 列，表头 ${headerCount} 列`);
      continue;
    }
    const [id, item, evidence, current, target, milestone, status] = cells;
    const idMatch = ID_RE.exec(id);
    if (!idMatch) {
      err(file, lineNo, `ID 不合法：${id}`);
      continue;
    }
    const [, ns, sub] = idMatch;
    if (ns === 'TOOL') {
      if (!sub) err(file, lineNo, `TOOL ID 缺少 toolId：${id}`);
    } else if (!VALID_NAMESPACES.has(ns)) {
      err(file, lineNo, `命名空间不合法：${ns}`);
    }
    if (!item) err(file, lineNo, '子项为空');
    checkEvidence(file, lineNo, evidence);
    if (!current) err(file, lineNo, '现状为空');
    if (!target) err(file, lineNo, 'GPUI 目标为空');
    if (!/M[0-9]/.test(milestone) && !(milestone === '—' && status === '已实现')) {
      err(file, lineNo, `里程碑不合法：${milestone}`);
    }
    const statusHead = status.replace(/[（(].*$/s, '').trim();
    if (!VALID_STATUS.includes(statusHead)) {
      err(file, lineNo, `状态不合法：${status}`);
    }
    if (strict && statusHead === '待实现') {
      err(file, lineNo, `--strict 不允许待实现：${id}`);
    }
    if (
      strict &&
      (statusHead === '降级' || statusHead === '砍掉') &&
      !/(CAP-\d+|DIFF-[A-Z0-9]+-\d+)/.test(status)
    ) {
      err(file, lineNo, `${statusHead} 必须带 CAP-xx 或 DIFF-xx 编号：${id}`);
    }
    rows.push({ id, ns, sub, milestone, status: statusHead, lineNo });
  }
  return rows;
}

const toolIds = collectToolIds();
let files;
if (explicit.length > 0) {
  files = explicit;
} else if (useParts) {
  files = readdirSync(join(ROOT, PARTS_DIR))
    .filter((f) => f.endsWith('.md'))
    .sort()
    .map((f) => `${PARTS_DIR}/${f}`);
} else {
  files = [LEDGER];
}

const allRows = [];
for (const f of files) allRows.push(...checkFile(f));

// 全局重复 ID
const seen = new Map();
for (const row of allRows) {
  if (seen.has(row.id)) {
    err('ledger', row.lineNo, `ID 重复：${row.id}（先出现在第 ${seen.get(row.id)} 行）`);
  } else {
    seen.set(row.id, row.lineNo);
  }
}

// 工具覆盖度
const coveredTools = new Set(allRows.filter((r) => r.ns === 'TOOL').map((r) => r.sub));
const missingTools = [...toolIds].filter((id) => !coveredTools.has(id));
for (const id of missingTools) err('ledger', 0, `工具未覆盖：${id}`);

// 命名空间覆盖度
const namespaces = new Set(allRows.map((r) => r.ns));
for (const ns of ['SHELL', 'DIA', 'STATE', 'SHORTCUT', 'UI', 'THEME', 'I18N', 'SYS']) {
  if (!namespaces.has(ns)) warn('ledger', 0, `命名空间没有任何行：${ns}`);
}

// 汇总
const byStatus = {};
const byMilestone = {};
for (const r of allRows) {
  byStatus[r.status] = (byStatus[r.status] || 0) + 1;
  byMilestone[r.milestone] = (byMilestone[r.milestone] || 0) + 1;
}
console.log(`校验文件：${files.join(', ')}`);
console.log(
  `台账行数：${allRows.length}；唯一 ID：${seen.size}；覆盖工具：${coveredTools.size}/${toolIds.size}`,
);
console.log(
  `状态分布：${Object.entries(byStatus)
    .map(([k, v]) => `${k}=${v}`)
    .join(' ')}`,
);
console.log(
  `里程碑分布：${Object.entries(byMilestone)
    .map(([k, v]) => `${k}=${v}`)
    .join(' ')}`,
);
if (missingTools.length > 0) console.log(`未覆盖工具：${missingTools.join(', ')}`);
if (warnings.length > 0) {
  console.log(`\n警告 ${warnings.length} 条：`);
  for (const w of warnings.slice(0, 50)) console.log(`  ⚠ ${w}`);
  if (warnings.length > 50) console.log(`  … 其余 ${warnings.length - 50} 条省略`);
}
if (errors.length > 0) {
  console.error(`\n错误 ${errors.length} 条：`);
  for (const e of errors.slice(0, 100)) console.error(`  ✗ ${e}`);
  if (errors.length > 100) console.error(`  … 其余 ${errors.length - 100} 条省略`);
  process.exit(1);
}
if (strict && warnings.length > 0) {
  console.error('\n--strict：警告视为失败');
  process.exit(1);
}
console.log('\n台账校验通过 ✓');
