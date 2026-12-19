#!/usr/bin/env node
/**
 * 四壳（Tauri / GPUI / Rune / NSH）功能与发版对标报告。
 *
 * 报告只使用仓库内可验证事实，不做主观评分：
 * - 复用三个既有校验器的退出码与输出，不在这里重复实现规则；
 * - 从 `tool-catalog.ts`、GPUI 生成目录、Rune 分发与 NSH spec 生成 46 工具存在性矩阵；
 * - 汇总版本、双更新日志、发版接线与已知边界文档入口。
 *
 * 任一门禁失败 → 退出码 1；`--out` 控制报告路径（默认仓库根
 * `three-shell-parity-report.md`，CI 以 artifact 上传，不入库）。
 *
 * 用法：
 *   node scripts/three-shell-parity-report.mjs
 *   node scripts/three-shell-parity-report.mjs --out prd/three-shell-parity-report.md
 */
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const outArg = process.argv.indexOf('--out');
const outPath = resolve(
  ROOT,
  outArg !== -1 && process.argv[outArg + 1] ? process.argv[outArg + 1] : 'three-shell-parity-report.md',
);

const read = (path) => readFileSync(resolve(ROOT, path), 'utf8');
const version = JSON.parse(read('apps/desktop-tauri/package.json')).version;

function run(label, args) {
  const result = spawnSync(process.execPath, args, { cwd: ROOT, encoding: 'utf8' });
  const output = `${result.stdout ?? ''}${result.stderr ?? ''}`.trim();
  return { label, args, passed: result.status === 0, status: result.status, output };
}

const checks = [
  run('GPUI 双壳对齐', ['scripts/check-gpui-parity.mjs']),
  run('GPUI 能力台账', ['scripts/check-gpui-ledger.mjs', '--strict']),
  run('Rune 对齐与发版接线', ['scripts/check-rune-parity.mjs', '--release']),
  run('tag / 版本 / 双更新日志', ['scripts/verify-release-tag.mjs', `v${version}`, '--skip-git']),
];

// ---------------------------------------------------------------- 工具矩阵

/** 目录条目块：id / category / special；只取四空格缩进的条目。 */
function parseCatalog(text) {
  const entries = [];
  const pattern = /^ {4}id: '([a-z0-9_]+)',\n([\s\S]*?)(?=^ {4}id: '|^\]|(?![\s\S]))/gm;
  for (const match of text.matchAll(pattern)) {
    const block = match[2];
    entries.push({
      id: match[1],
      category: /^ {4}category: '([a-z]+)'/m.exec(block)?.[1] ?? '?',
      special: /^ {4}special:/m.test(block),
    });
  }
  return entries;
}

/** GPUI 生成物：`Entry { id: ..., category: Category::X, special: Some(..) }`。 */
function parseGenerated(text) {
  return text
    .split(/\n {4}Entry \{/)
    .slice(1)
    .map((chunk) => ({
      id: /\n {8}id: "([a-z0-9_]+)"/.exec(chunk)?.[1],
      category: /\n {8}category: Category::([A-Za-z]+)/.exec(chunk)?.[1]?.toLowerCase() ?? '?',
      special: /\n {8}special: Some\(/.test(chunk),
    }))
    .filter((entry) => entry.id);
}

function parseRuneDispatch(text) {
  const start = text.indexOf('let outcome = match id {');
  if (start === -1) return [];
  const end = text.indexOf('\n    };', start);
  return [...text.slice(start, end === -1 ? undefined : end).matchAll(/^\s*"([a-z0-9_]+)"\s*=>/gm)].map(
    (match) => match[1],
  );
}

function parseNshSpecTools(text) {
  const start = text.indexOf('pub fn spec(id: &str) -> ToolSpec {');
  if (start === -1) return [];
  const end = text.indexOf('_ => build(', start);
  return [...text.slice(start, end === -1 ? undefined : end).matchAll(/^\s{8}"([a-z0-9_]+)"\s*=>/gm)].map(
    (match) => match[1],
  );
}

function parseDocumentTools(text) {
  const start = text.indexOf('matches!(tool_id,');
  if (start === -1) return [];
  const end = text.indexOf(')', start);
  return [...text.slice(start, end).matchAll(/"([a-z0-9_]+)"/g)].map((match) => match[1]);
}

const catalog = parseCatalog(read('apps/desktop-tauri/src/lib/tool-catalog.ts'));
const generated = parseGenerated(read('apps/desktop-gpui/src/catalog/generated.rs'));
const runeTools = new Set([
  ...parseRuneDispatch(read('apps/desktop-rune/src/tools/run.rs')),
  ...parseDocumentTools(read('apps/desktop-rune/src/tools/documents.rs')),
]);
const gpuiTools = new Set(generated.filter((entry) => !entry.special).map((entry) => entry.id));
const nshTools = new Set(
  parseNshSpecTools(read('apps/desktop-nsh/ext/qraft-native/src/tools/spec.rs')),
);
const tools = catalog.filter((entry) => !entry.special);
const renderTest = /fn every_tool_opens_and_renders\s*\(/.test(
  read('apps/desktop-rune/src/app_tests.rs'),
);

const rows = tools.map((tool) => ({
  ...tool,
  tauri: true,
  gpui: gpuiTools.has(tool.id),
  rune: runeTools.has(tool.id),
  nsh: nshTools.has(tool.id),
  render: renderTest,
}));
const missingGpui = rows.filter((row) => !row.gpui).map((row) => row.id);
const missingRune = rows.filter((row) => !row.rune).map((row) => row.id);
const missingNsh = rows.filter((row) => !row.nsh).map((row) => row.id);
const matrixPassed =
  missingGpui.length === 0 &&
  missingRune.length === 0 &&
  missingNsh.length === 0 &&
  renderTest;

// ---------------------------------------------------------------- 发版接线

const releaseWorkflow = read('.github/workflows/release.yml');
const runeWorkflow = read('.github/workflows/rune-compile.yml');
const weeklyWorkflow = existsSync(resolve(ROOT, '.github/workflows/three-shell-parity.yml'))
  ? read('.github/workflows/three-shell-parity.yml')
  : '';
const releaseFacts = [
  ['版本单一来源', checks[3].passed, `v${version} · 6 处版本 + 双更新日志`],
  [
    '多平台资产',
    /gpui:/.test(releaseWorkflow) && /tauri-action|tauri build/.test(releaseWorkflow),
    'Tauri（release.yml）+ GPUI 六平台矩阵 + Rune Windows x64',
  ],
  [
    'Rune 打包 / 复验 / 上传',
    ['package.mjs', 'package-installer.ps1', 'verify-portable.mjs', 'upload-release.mjs'].every(
      (name) => runeWorkflow.includes(name),
    ),
    'zip + NSIS Setup.exe + SHA256 + SBOM（安装器 ≤ 24MB 预算），独立复验后上传 Release',
  ],
  [
    '灰度 / 回滚',
    /prerelease/.test(releaseWorkflow) && /回滚/.test(read('prd/rune-migration/04-release-process.md')),
    'rc tag → Pre-release → soak → 稳定；回滚保留最近两个稳定版',
  ],
  [
    '定期对标',
    weeklyWorkflow.includes('schedule:') && weeklyWorkflow.includes('three-shell-parity'),
    '每周一对齐报告 artifact + job summary',
  ],
];

const shellRows = [
  ['Tauri', 'React 19 + Rust；46 工具；NSIS/dmg/deb/AppImage；latest.json + minisign'],
  ['GPUI', 'gpui-kit 1.0 / 官方 gpui 0.3.0；46 工具；六平台便携归档；预算门禁'],
  ['Rune', 'rune + rune-kit；46 工具；Windows x64 便携归档 + NSIS 安装器；tag 自托管打包'],
  ['NSH', 'nsh 0.10.1 TSX + Rust nshm；46 工具；Windows x64 便携 zip；安装器与更新闭环登记为边界'],
];
const ledgerSummary = /状态分布：([^\n]+)/.exec(checks[1].output)?.[1] ?? '未知';

const commit = spawnSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: ROOT, encoding: 'utf8' })
  .stdout?.trim() || 'unknown';
const generatedAt = new Date().toISOString().replace('T', ' ').slice(0, 19) + ' UTC';
const allPassed = checks.every((check) => check.passed) && matrixPassed;

const checkBlocks = checks
  .map(
    (check) =>
      `### ${check.label}\n\n\`\`\`text\n${check.output || '(无输出)'}\n\`\`\`\n\n结果：**${check.passed ? '通过' : `失败（退出码 ${check.status}）`}**`,
  )
  .join('\n\n');

const matrixRows = rows
  .map(
    (row) =>
      `| \`${row.id}\` | ${row.category} | ${row.tauri ? '✓' : '—'} | ${row.gpui ? '✓' : '—'} | ${row.rune ? '✓' : '—'} | ${row.nsh ? '✓' : '—'} | ${row.render ? '✓' : '待验'} |`,
  )
  .join('\n');

const releaseRows = releaseFacts
  .map(([item, ok, detail]) => `| ${item} | ${ok ? '✓' : '✗'} | ${detail} |`)
  .join('\n');

const report = `# Qraft 四壳功能与发版对标报告

> 自动生成：${generatedAt} · 版本 \`${version}\` · commit \`${commit}\`
> 生成命令：\`node scripts/three-shell-parity-report.mjs\`
> 定时任务：\`.github/workflows/three-shell-parity.yml\`（每周一 01:00 UTC / 09:00 北京时间）

## 1. 结论

**${allPassed ? '静态门禁全部通过' : '存在未通过项'}**：${rows.length} 个目录工具中，
GPUI 覆盖 ${rows.length - missingGpui.length}/${rows.length}，Rune 覆盖
${rows.length - missingRune.length}/${rows.length}，NSH 覆盖 ${rows.length - missingNsh.length}/${rows.length}；
Rune 无头渲染用例：${renderTest ? '存在' : '缺失'}。

能力台账快照：${ledgerSummary}。

| 壳 | 技术栈与交付形态 |
| --- | --- |
${shellRows.map(([name, detail]) => `| ${name} | ${detail} |`).join('\n')}

## 2. 自动校验

${checkBlocks}

## 3. 46 工具存在性矩阵

口径：Tauri 目录为真相源；GPUI 读生成目录；Rune 读执行分发与文档工具集；
NSH 读 Rust spec 的 toolId 分发。「无头渲染」表示 Rune 的 46 工具渲染用例存在
（逐工具断言在 CI 的 \`every_tool_opens_and_renders\` 中执行）。

| 工具 | 分类 | Tauri | GPUI | Rune | NSH | 无头渲染 |
| --- | --- | --- | --- | --- | --- | --- |
${matrixRows}

## 4. 发版流程对齐

| 环节 | 状态 | 口径 |
| --- | --- | --- |
${releaseRows}

## 5. 已知边界与外部依赖

- 四壳布局与信息架构以 Qraft Tauri 为基准；Argus 的任务管理器业务页面不复刻，
  只对齐其组件工艺、动效与性能。
- Rune / NSH 仅发布 Windows x64；NSH 安装器与更新下载验签闭环仍登记为边界。
  macOS / Linux 真机、安装器签名 / 公证、屏幕阅读器验收见
  \`docs/three-shell-external-validation.md\`。
- PDF 表单/批注编辑、Office 版式还原、Markdown WYSIWYG、编辑器 LSP / Minimap 等按
  \`prd/gpui-migration/04-capability-decision-table.md\` 与
  \`prd/rune-migration/31-round38-verification.md\` 的登记保持边界（GPUI/Rune 已有页面位图、提取合并与 Office 文本写回）。
- 本报告由脚本生成；需要长期留档时把结论并入验收记录，报告本身不入库。

---

_生成于 ${generatedAt}，数据源为当前 checkout；失败项请直接看第 2 节退出输出。_
`;

mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath, report, 'utf8');
process.stdout.write(
  `四壳对标报告：${allPassed ? '通过' : '失败'} · 工具 ${rows.length} · GPUI ${rows.length - missingGpui.length}/${rows.length} · Rune ${rows.length - missingRune.length}/${rows.length} · NSH ${rows.length - missingNsh.length}/${rows.length} → ${outPath}\n`,
);
process.exit(allPassed ? 0 : 1);
