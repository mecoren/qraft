#!/usr/bin/env node
/**
 * desktop-rune 对齐度校验（CI 静态门禁 / 发版前置）。
 *
 * 真相源与校验项：
 * 1. 工具覆盖：`apps/desktop-tauri/src/lib/tool-catalog.ts` 的 46 个非 special 条目必须与
 *    - `apps/desktop-gpui/src/catalog/generated.rs` 的生成条目一致（rune 直接复用该生成物）；
 *    - `apps/desktop-rune/src/tools/run.rs` 的 `match id` 分发、或 `tools/documents.rs`
 *      的文档工具集一致；分发里多出的目录外 id 只告警（可能是待清理的死分支）。
 * 2. 版本同步：package.json / 根 Cargo.toml / rune / gpui / tauri.conf.json 五处一致。
 * 3. 快捷键文档：README 表格里的每个键位都能在 `prefs.rs` 默认绑定或 `app.rs` /
 *    `tool_panel.rs` 的键位分支中找到。这里只做「存在性」校验，修饰键语义由单测与手测覆盖。
 * 4. 占位扫描：`src` 下不得出现 TODO / FIXME；`placeholder_*` 是字段规格，不算占位。
 * 5. 发版接线（`--release`）：打包脚本、发版流程文档、CI 静态作业与发布清单章节存在。
 *
 * 用法：
 *   node scripts/check-rune-parity.mjs             # 校验
 *   node scripts/check-rune-parity.mjs --write     # 校验并刷新 parity-report.md
 *   node scripts/check-rune-parity.mjs --release   # 连发版接线一起校验
 *
 * 退出码：0 = 全部通过（允许告警）；1 = 存在不一致或缺少文件。
 */
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const RUNE = 'apps/desktop-rune';
const REPORT = 'prd/rune-migration/parity-report.md';
const args = new Set(process.argv.slice(2));
const errors = [];
const warnings = [];

const read = (rel) => {
  try {
    return readFileSync(join(ROOT, rel), 'utf8');
  } catch {
    errors.push(`缺少文件：${rel}`);
    return '';
  }
};
const readOrNull = (rel) => (existsSync(join(ROOT, rel)) ? read(rel) : null);

// ---------------------------------------------------------------- 工具覆盖

/** 目录条目：`id: '...'` 起始到下一个条目前的块；`special` 标记设置/扩展等导航页。 */
function parseCatalog(text) {
  const entries = [];
  for (const match of text.matchAll(/^\s+id:\s*'([a-z0-9_]+)'/gm)) {
    const start = match.index ?? 0;
    const next = text.indexOf("id: '", start + match[0].length);
    const block = text.slice(start, next === -1 ? undefined : next);
    entries.push({ id: match[1], special: /\bspecial\s*:/.test(block) });
  }
  return entries;
}

/** `generated.rs`：`Entry { ... id: "..." ... special: Some(..|None) }`。 */
function parseGenerated(text) {
  return text
    .split(/\n    Entry \{/)
    .slice(1)
    .map((chunk) => ({
      id: /\n\s*id: "([a-z0-9_]+)"/.exec(chunk)?.[1],
      special: /special: Some\(/.test(chunk),
    }))
    .filter((entry) => entry.id);
}

/** `run.rs` 顶层分发臂：只取 `let outcome = match id { ... };` 块，避免参数值字符串混入。 */
function parseRunDispatch(text) {
  const start = text.indexOf('let outcome = match id {');
  if (start === -1) return { ids: [], found: false };
  const end = text.indexOf('\n    };', start);
  const block = text.slice(start, end === -1 ? undefined : end);
  return {
    ids: [...block.matchAll(/^\s*"([a-z0-9_]+)"\s*=>/gm)].map((match) => match[1]),
    found: true,
  };
}

/** 文档类工具：`is_document_tool` 的 `matches!(tool_id, "...")`。 */
function parseDocumentTools(text) {
  const start = text.indexOf('matches!(tool_id,');
  if (start === -1) return [];
  const end = text.indexOf(')', start);
  return [...text.slice(start, end).matchAll(/"([a-z0-9_]+)"/g)].map((match) => match[1]);
}

const catalogText = read('apps/desktop-tauri/src/lib/tool-catalog.ts');
const generatedText = read('apps/desktop-gpui/src/catalog/generated.rs');
const runText = read(`${RUNE}/src/tools/run.rs`);
const documentsText = read(`${RUNE}/src/tools/documents.rs`);
const catalogModText = read(`${RUNE}/src/catalog/mod.rs`);

const catalog = parseCatalog(catalogText);
const catalogAll = catalog.map((entry) => entry.id);
const expected = catalog.filter((entry) => !entry.special).map((entry) => entry.id);

const generated = parseGenerated(generatedText);
const generatedAll = generated.map((entry) => entry.id);
const generatedTools = generated.filter((entry) => !entry.special).map((entry) => entry.id);

const dispatch = parseRunDispatch(runText);
if (!dispatch.found) errors.push('run.rs 找不到 `let outcome = match id {` 分发块');
const documentTools = parseDocumentTools(documentsText);

const implemented = new Set([
  ...dispatch.ids.filter((id) => expected.includes(id)),
  ...documentTools.filter((id) => expected.includes(id)),
]);
const missingTools = expected.filter((id) => !implemented.has(id));
const extraDispatch = dispatch.ids.filter((id) => !catalogAll.includes(id));
const missingGenerated = expected.filter((id) => !generatedTools.includes(id));
const extraGenerated = generatedTools.filter((id) => !expected.includes(id));

if (missingTools.length > 0) {
  errors.push(`目录工具未实现：${missingTools.join(', ')}`);
}
if (missingGenerated.length > 0 || extraGenerated.length > 0) {
  errors.push(
    `generated.rs 与 tool-catalog.ts 不一致（缺 ${missingGenerated.join(', ') || '无'}；多 ${extraGenerated.join(', ') || '无'}）`,
  );
}
if (extraDispatch.length > 0) {
  warnings.push(`分发存在目录外 id（疑似死分支）：${extraDispatch.join(', ')}`);
}

const toolCount = /pub const TOOL_COUNT: usize = (\d+);/.exec(catalogModText)?.[1];
if (toolCount !== String(expected.length)) {
  errors.push(`TOOL_COUNT=${toolCount ?? '?'}，目录实际 ${expected.length}`);
}

// ---------------------------------------------------------------- 版本同步

const cargoPackageVersion = (text) => {
  const section = text.split(/^\[/m).find((chunk) => chunk.startsWith('workspace.package]'));
  const source = section ?? text;
  return /^version\s*=\s*"([^"]+)"/m.exec(source)?.[1];
};

const versionSources = [
  ['apps/desktop-tauri/package.json', JSON.parse(read('apps/desktop-tauri/package.json')).version],
  ['Cargo.toml [workspace.package]', cargoPackageVersion(read('Cargo.toml'))],
  [`${RUNE}/Cargo.toml`, cargoPackageVersion(read(`${RUNE}/Cargo.toml`))],
  [
    'apps/desktop-gpui/Cargo.toml',
    cargoPackageVersion(read('apps/desktop-gpui/Cargo.toml')),
  ],
  [
    'apps/desktop-tauri/src-tauri/tauri.conf.json',
    JSON.parse(read('apps/desktop-tauri/src-tauri/tauri.conf.json')).version,
  ],
];
const versions = new Set(versionSources.map(([, version]) => version));
if (versions.size !== 1 || versions.has(undefined)) {
  errors.push(
    `版本不一致：${versionSources.map(([file, version]) => `${file}=${version ?? '?'}`).join('；')}`,
  );
}
const version = versionSources[1][1];

// ---------------------------------------------------------------- 快捷键文档

/** 从 README 的「## 快捷键」表格第一列取所有反引号键位。 */
function parseReadmeChords(text) {
  const start = text.indexOf('## 快捷键');
  if (start === -1) return [];
  const end = text.indexOf('\n## ', start + 1);
  const section = text.slice(start, end === -1 ? undefined : end);
  const chords = [];
  for (const line of section.split('\n')) {
    if (!line.startsWith('|')) continue;
    const first = line.split('|')[1] ?? '';
    for (const match of first.matchAll(/`([^`]+)`/g)) {
      const chord = match[1].trim();
      if (/Ctrl|Alt|Shift/.test(chord)) chords.push(chord);
    }
  }
  return chords;
}

const shortcutSource = [
  read(`${RUNE}/src/prefs.rs`),
  read(`${RUNE}/src/app.rs`),
  read(`${RUNE}/src/ui/tool_panel.rs`),
  read(`${RUNE}/src/tools/editor.rs`),
].join('\n');

/** `Key::Command('k' | 'p')` 这类分支逐个取字符。 */
const commandKeys = new Set();
for (const match of shortcutSource.matchAll(/Key::Command\(([^)]*)\)/g)) {
  for (const char of match[1].matchAll(/'([^']+)'/g)) commandKeys.add(char[1]);
}
const namedKeys = new Set(
  [...shortcutSource.matchAll(/Key::(Enter|Escape|Up|Down|Left|Right|Tab|Backspace|Delete|Home|End|PageUp|PageDown)/g)].map(
    (match) => match[1].toLowerCase(),
  ),
);
const prefsChords = new Set(
  [...shortcutSource.matchAll(/"(?:mod|shift|alt|super)(?:\+[a-z0-9,]+)+"/g)].map((match) =>
    match[0].slice(1, -1),
  ),
);
const clickCovered = /on_input_press/.test(shortcutSource) && /add_caret/.test(shortcutSource);

const shortcutRows = [];
const readme = read(`${RUNE}/README.md`);
for (const chord of parseReadmeChords(readme)) {
  const keys = chord.includes('↑↓')
    ? ['up', 'down']
    : chord.includes('点击')
      ? ['__click__']
      : chord.includes('↑')
        ? ['up']
        : chord.includes('↓')
          ? ['down']
          : [chord.split('+').at(-1).toLowerCase()];

  for (const key of keys) {
    let covered;
    if (key === '__click__') {
      covered = clickCovered;
    } else if (namedKeys.has(key)) {
      covered = true;
    } else if (key === 'space') {
      covered =
        /Key::Command\(' '\)/.test(shortcutSource) ||
        /Key::Text\(text\) if text == " "/.test(shortcutSource);
    } else {
      covered = commandKeys.has(key) || [...prefsChords].some((binding) => binding.endsWith(`+${key}`));
    }
    shortcutRows.push({ chord, key, covered });
    if (!covered) errors.push(`README 快捷键无源码处理点：${chord}（键 ${key}）`);
  }
}

// ---------------------------------------------------------------- 占位扫描

function walk(dir) {
  return readdirSync(dir, { recursive: true })
    .map((entry) => join(dir, String(entry)))
    .filter((path) => path.endsWith('.rs'));
}

const placeholders = [];
for (const path of walk(join(ROOT, RUNE, 'src'))) {
  readFileSync(path, 'utf8')
    .split('\n')
    .forEach((line, index) => {
      if (/\b(TODO|FIXME)\b/.test(line)) {
        placeholders.push(`${path.slice(ROOT.length + 1)}:${index + 1} ${line.trim()}`);
      }
    });
}
if (placeholders.length > 0) errors.push(`未登记占位 ${placeholders.length} 处：${placeholders.join('；')}`);

// ---------------------------------------------------------------- 发版接线

const releaseRows = [];
if (args.has('--release')) {
  const runNode = (script, ...rest) =>
    spawnSync(process.execPath, [join(ROOT, script), ...rest], {
      cwd: ROOT,
      encoding: 'utf8',
    }).status === 0;
  const checkSyntax = (script) =>
    spawnSync(process.execPath, ['--check', join(ROOT, script)], {
      cwd: ROOT,
      encoding: 'utf8',
    }).status === 0;
  const checks = [
    [`${RUNE}/scripts/package.mjs`, () => existsSync(join(ROOT, `${RUNE}/scripts/package.mjs`))],
    [
      'Rune Windows 安装器漂移',
      () => runNode(`${RUNE}/scripts/check-rune-installer.mjs`),
    ],
    [
      'prd/rune-migration/04-release-process.md',
      () => existsSync(join(ROOT, 'prd/rune-migration/04-release-process.md')),
    ],
    [
      '.github/workflows/ci.yml rune-static',
      () => /rune-static:/.test(read('.github/workflows/ci.yml')),
    ],
    [
      '.github/workflows/rune-compile.yml 编译作业',
      () => {
        const workflow = readOrNull('.github/workflows/rune-compile.yml') ?? '';
        return (
          workflow.includes('[self-hosted, rune-dev]') &&
          workflow.includes('bash scripts/check.sh') &&
          workflow.includes('every_tool_opens_and_renders')
        );
      },
    ],
    [
      'docs/release-checklist.md rune 章节',
      () => {
        const doc = read('docs/release-checklist.md');
        return [
          'Rune 便携版',
          'Windows-Amd64-Rune-Portable.zip',
          '.sha256',
          'qraft-rune-sbom.cdx.json',
          '回滚',
          '46 工具',
        ].every((anchor) => doc.includes(anchor));
      },
    ],
    [
      'package.mjs 版本化命名',
      () => /Windows-Amd64-Rune-Portable/.test(readOrNull(`${RUNE}/scripts/package.mjs`) ?? ''),
    ],
    [
      'package.mjs 校验 exe 版本',
      () => /FileVersion/.test(readOrNull(`${RUNE}/scripts/package.mjs`) ?? ''),
    ],
    [
      'package.mjs 生成 SBOM',
      () => /rune-sbom\.mjs/.test(readOrNull(`${RUNE}/scripts/package.mjs`) ?? ''),
    ],
    [
      'verify-portable.mjs 独立复验',
      () => {
        const script = readOrNull(`${RUNE}/scripts/verify-portable.mjs`) ?? '';
        return (
          /FileVersion/.test(script) && /serialNumber/.test(script) && /--history/.test(script)
        );
      },
    ],
    [
      'release.mjs 一键编排',
      () => {
        const script = readOrNull(`${RUNE}/scripts/release.mjs`) ?? '';
        return (
          /verify-portable\.mjs/.test(script) &&
          /--locked/.test(script) &&
          /--require-clean/.test(script)
        );
      },
    ],
    [
      'upload-release.mjs 上传链路',
      () => {
        const script = readOrNull(`${RUNE}/scripts/upload-release.mjs`) ?? '';
        return /uploads\.github\.com/.test(script) && /deleteExisting/.test(script);
      },
    ],
    [
      'rune-compile.yml tag 打包上传',
      () => {
        const workflow = readOrNull('.github/workflows/rune-compile.yml') ?? '';
        return [
          'contents: write',
          'cargo build --release --locked',
          'node scripts/package.mjs',
          'verify-portable.mjs --require-clean',
          'upload-release.mjs --wait-minutes',
        ].every((anchor) => workflow.includes(anchor));
      },
    ],
    [
      '可复现元数据接线',
      () => {
        const sbom = readOrNull(`${RUNE}/scripts/rune-sbom.mjs`) ?? '';
        const pkg = readOrNull(`${RUNE}/scripts/package.mjs`) ?? '';
        const doc = readOrNull('prd/rune-migration/04-release-process.md') ?? '';
        return (
          /qraft:git-commit/.test(sbom) &&
          /qraft:rune-snapshot-sha256/.test(sbom) &&
          /rune-snapshot-sha256/.test(pkg) &&
          /rune-snapshot-sha256/.test(doc) &&
          /--locked/.test(doc)
        );
      },
    ],
    [
      'PORTABLE-README 与实现一致',
      () => {
        const doc = readOrNull('prd/rune-migration/PORTABLE-README.md') ?? '';
        // 第二十七轮已实现的能力不得再被写成「未实现」；四项能力各留一个锚点。
        return (
          ['表单', 'docx/xlsx', '内联 HTML', '实时同步'].every((anchor) => doc.includes(anchor)) &&
          !/PDF 表单\/标注编辑.*未实现/.test(doc) &&
          !/popout 每个窗口持有独立工具状态/.test(doc)
        );
      },
    ],
    [
      `${RUNE}/README.md 打包接线`,
      () => /package\.mjs/.test(read(`${RUNE}/README.md`)),
    ],
    [
      'README 编辑器文件语义锚点',
      () =>
        ['文件编码', 'LF/CRLF', '语言模式', '自动换行'].every((anchor) =>
          read(`${RUNE}/README.md`).includes(anchor),
        ),
    ],
    [
      'README 大文件只读视图锚点',
      () => {
        const readme = read(`${RUNE}/README.md`);
        return ['只读大文件视图', '20MB', '行窗口', '转到行', 'editor-large'].every((anchor) =>
          readme.includes(anchor),
        );
      },
    ],
    [
      `CHANGELOG.md 含 ${version}`,
      () => (readOrNull('CHANGELOG.md') ?? '').includes(version),
    ],
    [
      `changelog.ts 含 ${version}`,
      () => (readOrNull('apps/desktop-tauri/src/lib/changelog.ts') ?? '').includes(version),
    ],
    [
      'rune 脚本语法',
      () =>
        [
          `${RUNE}/scripts/package.mjs`,
          `${RUNE}/scripts/rune-sbom.mjs`,
          `${RUNE}/scripts/gen-icons.mjs`,
          `${RUNE}/scripts/release-meta.mjs`,
          `${RUNE}/scripts/verify-portable.mjs`,
          `${RUNE}/scripts/release.mjs`,
          `${RUNE}/scripts/upload-release.mjs`,
        ].every((script) => checkSyntax(script)),
    ],
    ['主题生成物一致', () => runNode('scripts/gen-gpui-theme.mjs', '--check')],
    ['i18n 生成物一致', () => runNode('scripts/gen-gpui-i18n.mjs', '--check')],
    ['双语缺失独立扫描', () => runNode('scripts/check-rune-i18n.mjs')],
  ];
  for (const [label, ok] of checks) {
    releaseRows.push({ label, ok: ok() });
    if (!releaseRows.at(-1).ok) errors.push(`发版接线缺失：${label}`);
  }
}

// ---------------------------------------------------------------- 报告

const status = errors.length === 0 ? '通过' : '失败';
const section = (title, body) => `## ${title}\n\n${body}\n`;
const table = (headers, rows) =>
  [
    `| ${headers.join(' | ')} |`,
    `| ${headers.map(() => '---').join(' | ')} |`,
    ...rows.map((row) => `| ${row.join(' | ')} |`),
  ].join('\n');

const report = [
  '# desktop-rune 对齐度报告',
  '',
  '> 由 `node scripts/check-rune-parity.mjs --write` 生成，勿手改。',
  `> 版本 ${version ?? '?'} · 校验结果：**${status}** · 生成于 ${new Date().toISOString()}`,
  '',
  section(
    '1. 工具覆盖',
    [
      `目录 ${expected.length} 个工具（46 口径），rune 实现 ${implemented.size} 个。`,
      '',
      table(
        ['类别', '数量', '明细'],
        [
          ['目录工具', expected.length, '`apps/desktop-tauri/src/lib/tool-catalog.ts`'],
          ['rune 分发', dispatch.ids.length, `run.rs \`match id\` 臂`],
          ['文档工具', documentTools.length, documentTools.join(' / ') || '无'],
          ['缺失', missingTools.length, missingTools.join(', ') || '无'],
          ['目录外分发', extraDispatch.length, extraDispatch.join(', ') || '无（告警级）'],
        ],
      ),
    ].join('\n'),
  ),
  section(
    '2. 版本同步',
    table(
      ['文件', '版本'],
      versionSources.map(([file, value]) => [file, value ?? '?']),
    ),
  ),
  section(
    '3. 快捷键文档',
    table(
      ['README 键位', '源码键', '结果'],
      shortcutRows.map((row) => [
        `\`${row.chord}\``,
        row.key === '__click__' ? 'on_input_press' : `\`${row.key}\``,
        row.covered ? '有' : '缺失',
      ]),
    ),
  ),
  section('4. 占位扫描', placeholders.length === 0 ? 'TODO / FIXME：0 处。' : placeholders.join('\n')),
  ...(releaseRows.length > 0
    ? [
        section(
          '5. 发版接线',
          table(
            ['检查项', '结果'],
            releaseRows.map((row) => [row.label, row.ok ? '有' : '缺失']),
          ),
        ),
      ]
    : []),
  section(
    '6. 复现',
    [
      '```bash',
      'node scripts/check-rune-parity.mjs --release --write',
      'cd apps/desktop-rune && bash scripts/check.sh',
      '```',
      '',
      '编译门禁依赖本机 rune-dev 快照（`apps/desktop-rune/Cargo.toml` 的兄弟目录 path 依赖），',
      'GitHub CI 只跑本静态校验；完整构建在本地/发版机器执行。',
    ].join('\n'),
  ),
].join('\n');

if (args.has('--write')) {
  writeFileSync(join(ROOT, REPORT), report);
}

const summary = [
  `tools ${implemented.size}/${expected.length}`,
  `versions ${version ?? '?'}`,
  `shortcuts ${shortcutRows.filter((row) => row.covered).length}/${shortcutRows.length}`,
  `todo ${placeholders.length}`,
  ...(releaseRows.length > 0
    ? [`release ${releaseRows.filter((row) => row.ok).length}/${releaseRows.length}`]
    : []),
].join(' · ');

for (const warning of warnings) console.warn(`warn: ${warning}`);
for (const error of errors) console.error(`error: ${error}`);
console.log(`rune parity: ${summary} — ${status}`);
process.exit(errors.length === 0 ? 0 : 1);
