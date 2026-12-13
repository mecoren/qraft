#!/usr/bin/env node
/**
 * desktop-rune 依赖清单（CycloneDX 1.5，最小可用子集）。
 *
 * Tauri 壳由 CI 用 cargo-cyclonedx 生成 SBOM；rune 依赖树单独维护一份
 * Cargo.lock，且 rune-dev 快照在仓库外，通用工具无法完整解析。这里直接读
 * lock 文件生成应用 + 全部 crates.io/path 依赖的组件列表，供发版资产审计。
 *
 * 用法：
 *   node scripts/rune-sbom.mjs [输出路径]
 * 默认输出 dist/qraft-rune-sbom.cdx.json。
 */
import { createHash } from 'node:crypto';
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '../..');
const out = resolve(process.argv[2] ?? join(ROOT, 'dist', 'qraft-rune-sbom.cdx.json'));
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop/package.json'), 'utf8')).version;
const lock = readFileSync(join(APP, 'Cargo.lock'), 'utf8');

const packages = [];
for (const block of lock.split('[[package]]').slice(1)) {
  const name = /^name = "(.+)"$/m.exec(block)?.[1];
  const ver = /^version = "(.+)"$/m.exec(block)?.[1];
  if (!name || !ver) continue;
  packages.push({ name, version: ver, source: /^source = "(.+)"$/m.exec(block)?.[1] });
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

const bom = {
  bomFormat: 'CycloneDX',
  specVersion: '1.5',
  serialNumber: serial,
  version: 1,
  metadata: {
    timestamp: new Date().toISOString(),
    component: {
      type: 'application',
      name: 'qraft-rune',
      version,
      purl: `pkg:cargo/desktop-rune@${version}`,
      licenses: [{ license: { id: 'MIT' } }],
    },
    properties: [
      {
        name: 'qraft:rune-snapshot',
        value: 'rune-dev path snapshot (commit per prd/rune-migration/01-acceptance.md)',
      },
    ],
  },
  components,
};

mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, `${JSON.stringify(bom, null, 2)}\n`);
console.log(`SBOM: ${out}（${components.length} 个组件，qraft-rune ${version}）`);
