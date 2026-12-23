#!/usr/bin/env node
/**
 * GPUI 发布物料完整性校验。
 *
 * 校验 `Qraft-GPUI-<ver>-SHA256SUMS.txt` 与实际产物一致：
 * - 清单里每个文件都存在且 SHA-256 重算一致；
 * - 目录中的归档 / 安装器 / SBOM 都进入清单；
 * - 清单不登记自身。
 *
 * 用法：
 *   node scripts/check-gpui-release-assets.mjs --dir dist/gpui-portable --version 0.3.8
 *   node scripts/check-gpui-release-assets.mjs --dir extras   # 版本读 tauri.conf.json
 */
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);

function arg(name) {
  const index = args.indexOf(name);
  return index === -1 ? undefined : args[index + 1];
}

const dir = resolve(root, arg('--dir') ?? 'dist');
const version =
  arg('--version') ??
  JSON.parse(readFileSync(resolve(root, 'apps/desktop-tauri/src-tauri/tauri.conf.json'), 'utf8'))
    .version;
const manifestName = `Qraft-GPUI-${version}-SHA256SUMS.txt`;
const manifestPath = join(dir, manifestName);
const failures = [];

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function isReleaseAsset(name) {
  if (/^qraft-gpui-sbom-.+\.cdx\.json$/.test(name)) return true;
  return /^Qraft-GPUI-.+(\.zip|\.tar\.gz|\.exe)$/.test(name) && name !== manifestName;
}

if (!existsSync(manifestPath)) {
  console.error(`✗ 缺少校验和清单：${manifestPath}`);
  process.exit(1);
}

const listed = new Map();
for (const rawLine of readFileSync(manifestPath, 'utf8').split(/\r?\n/)) {
  const line = rawLine.trim();
  if (!line) continue;
  const match = /^([0-9a-fA-F]{64})\s+\*?(.+)$/.exec(line);
  if (!match) {
    failures.push(`清单行格式无效：${line}`);
    continue;
  }
  const [, expected, name] = match;
  if (name === manifestName) {
    failures.push(`清单不应包含自身：${name}`);
    continue;
  }
  const assetPath = join(dir, name);
  if (!existsSync(assetPath)) {
    failures.push(`清单文件不存在：${name}`);
    continue;
  }
  const actual = sha256(assetPath);
  if (actual.toLowerCase() !== expected.toLowerCase()) {
    failures.push(`哈希不一致：${name}（清单 ${expected} / 实际 ${actual}）`);
  }
  listed.set(name, actual);
}

const assets = readdirSync(dir).filter((name) => isReleaseAsset(name));
for (const name of assets) {
  if (!listed.has(name)) failures.push(`产物未登记到校验和清单：${name}`);
}

for (const name of listed.keys()) {
  if (!/^qraft-gpui-sbom-.+\.cdx\.json$/.test(name)) continue;
  try {
    const bom = JSON.parse(readFileSync(join(dir, name), 'utf8'));
    if (bom.bomFormat !== 'CycloneDX' || bom.specVersion !== '1.5') {
      failures.push(`SBOM 规格异常：${name}（${bom.bomFormat}/${bom.specVersion}）`);
    }
    if (!Array.isArray(bom.components) || bom.components.length === 0) {
      failures.push(`SBOM 组件为空：${name}`);
    }
  } catch (error) {
    failures.push(`SBOM 解析失败：${name}（${error.message}）`);
  }
}

console.log(`清单：${manifestName}`);
console.log(`登记文件：${listed.size}；目录产物：${assets.length}`);
if (failures.length > 0) {
  for (const failure of failures) console.error(`✗ ${failure}`);
  console.error(`校验失败：${failures.length} 项`);
  process.exit(1);
}
console.log('✓ GPUI 发布物料完整且哈希一致');
