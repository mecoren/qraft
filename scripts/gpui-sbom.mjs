#!/usr/bin/env node
/**
 * desktop-gpui 依赖清单（CycloneDX 1.5，最小可用子集）。
 *
 * 与 Rune 壳同口径：GPUI 使用独立 workspace 与 Cargo.lock，CI 由 cargo-cyclonedx
 * 生成全量清单；本地发版/验收时用本脚本从 Cargo.lock 生成可复算 SBOM，
 * 写入 metadata.properties（版本、git commit/dirty、rustc），供资产校验审计。
 *
 * 用法：
 *   node scripts/gpui-sbom.mjs [输出路径]
 * 默认输出 dist/qraft-gpui-sbom-windows-x64.cdx.json。
 */
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const APP = join(ROOT, 'apps', 'desktop-gpui');
const out = resolve(process.argv[2] ?? join(ROOT, 'dist', 'qraft-gpui-sbom-windows-x64.cdx.json'));
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const lock = readFileSync(join(APP, 'Cargo.lock'), 'utf8');

function git(args, fallback = '') {
  const result = spawnSync('git', args, { cwd: ROOT, encoding: 'utf8' });
  return result.status === 0 ? result.stdout.trim() : fallback;
}

const packages = [];
for (const block of lock.split('[[package]]').slice(1)) {
  const name = /^name = "(.+)"$/m.exec(block)?.[1];
  const ver = /^version = "(.+)"$/m.exec(block)?.[1];
  if (!name || !ver) continue;
  packages.push({ name, version: ver, source: /^source = "(.+)"$/m.exec(block)?.[1] });
}
packages.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

const digest = createHash('sha256').update(`${version}\n${lock}`).digest('hex');
const serial = `urn:uuid:${digest.slice(0, 8)}-${digest.slice(8, 12)}-5${digest.slice(13, 16)}-a${digest.slice(17, 20)}-${digest.slice(20, 32)}`;
const commit = git(['rev-parse', 'HEAD'], 'unknown');
const dirty = git(['status', '--porcelain'], '').length > 0;
const rustc = spawnSync('rustc', ['--version'], { encoding: 'utf8' }).stdout?.trim() ?? 'unknown';

const components = packages.map((pkg) => ({
  type: 'library',
  'bom-ref': `pkg:cargo/${pkg.name}@${pkg.version}`,
  name: pkg.name,
  version: pkg.version,
  purl: `pkg:cargo/${pkg.name}@${pkg.version}`,
  ...(pkg.source ? { properties: [{ name: 'cargo:source', value: pkg.source }] } : {}),
}));

const bom = {
  bomFormat: 'CycloneDX',
  specVersion: '1.5',
  serialNumber: serial,
  version: 1,
  metadata: {
    timestamp: new Date().toISOString(),
    component: {
      type: 'application',
      name: 'qraft-gpui',
      version,
      purl: `pkg:cargo/desktop-gpui@${version}`,
      licenses: [{ license: { id: 'MIT' } }],
    },
    properties: [
      { name: 'qraft:git-commit', value: commit },
      { name: 'qraft:git-dirty', value: String(dirty) },
      { name: 'qraft:rustc', value: rustc },
      { name: 'qraft:platform', value: 'windows/x64' },
    ],
  },
  components,
};

mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, `${JSON.stringify(bom, null, 2)}\n`);
console.log(`SBOM: ${out}（${components.length} 个组件，qraft-gpui ${version}）`);
