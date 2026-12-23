#!/usr/bin/env node
/**
 * desktop-nsh 依赖清单（CycloneDX 1.5，最小可用子集）。
 *
 * NSH 壳由 TSX bundle（app bundle）与 Rust nshm（ext/qraft-native）组成；
 * 这里读取 ext 的 Cargo.lock 生成全部 Rust 依赖组件 + 发版元数据，
 * 与便携包一起分发并随 SHA256SUMS 覆盖。
 *
 * 用法：
 *   node apps/desktop-nsh/scripts/nsh-sbom.mjs [输出路径]
 * 默认输出 dist/qraft-nsh-sbom.cdx.json。
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '..', '..');
const out = resolve(process.argv[2] ?? join(ROOT, 'dist', 'qraft-nsh-sbom.cdx.json'));
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const nshJson = JSON.parse(readFileSync(join(APP, 'nsh.json'), 'utf8'));
const lock = readFileSync(join(APP, 'ext/qraft-native/Cargo.lock'), 'utf8');

const packages = [];
for (const block of lock.split('[[package]]').slice(1)) {
  const name = /^name = "(.+)"$/m.exec(block)?.[1];
  const pkgVersion = /^version = "(.+)"$/m.exec(block)?.[1];
  if (!name || !pkgVersion) continue;
  packages.push({
    name,
    version: pkgVersion,
    source: /^source = "(.+)"$/m.exec(block)?.[1],
  });
}
packages.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

// 稳定 serial：同一版本 + 同一 lock 生成同一 UUID（便于比对两份 SBOM）。
const digest = createHash('sha256').update(`${version}\n${lock}`).digest('hex');
const serial = `urn:uuid:${digest.slice(0, 8)}-${digest.slice(8, 12)}-5${digest.slice(13, 16)}-a${digest.slice(17, 20)}-${digest.slice(20, 32)}`;

const components = packages.map((pkg) => ({
  type: 'library',
  'bom-ref': `pkg:cargo/${pkg.name}@${pkg.version}`,
  name: pkg.name,
  version: pkg.version,
  purl: `pkg:cargo/${pkg.name}@${pkg.version}`,
  ...(pkg.source ? { properties: [{ name: 'cargo:source', value: pkg.source }] } : {}),
}));

function git(args) {
  try {
    return execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
}

const commit = git(['rev-parse', 'HEAD']) || 'unknown';
const dirty = git(['status', '--porcelain']) !== '';
const nshVersion = String(nshJson.nsh ?? '').replace(/^>=\s*/, '') || '0.11.0';

const bom = {
  bomFormat: 'CycloneDX',
  specVersion: '1.5',
  serialNumber: serial,
  version: 1,
  metadata: {
    timestamp: new Date().toISOString(),
    component: {
      type: 'application',
      name: 'qraft-nsh',
      version,
      purl: `pkg:cargo/qraft-native@${version}`,
      licenses: [{ license: { id: 'MIT' } }],
    },
    properties: [
      { name: 'qraft:git-commit', value: commit },
      { name: 'qraft:git-dirty', value: String(dirty) },
      { name: 'qraft:nsh-version', value: nshVersion },
      { name: 'qraft:platform', value: 'windows-x64' },
    ],
  },
  components,
};

mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, `${JSON.stringify(bom, null, 2)}\n`);
console.log(`SBOM: ${out}（${components.length} 个组件，qraft-nsh ${version}）`);
