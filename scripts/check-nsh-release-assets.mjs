#!/usr/bin/env node
/**
 * desktop-nsh 发布资产校验：重算 SHA256SUMS.txt 中每个文件并核对 latest-nsh.json 与 SBOM。
 *
 * 用法：node scripts/check-nsh-release-assets.mjs --dir dist/nsh
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const argv = process.argv.slice(2);
const dirIndex = argv.indexOf('--dir');
const dir = resolve(root, dirIndex === -1 ? 'dist/nsh' : argv[dirIndex + 1]);

if (!existsSync(dir)) {
  console.error(`目录不存在：${dir}`);
  process.exit(1);
}

const sumsPath = join(dir, 'SHA256SUMS.txt');
const manifestPath = join(dir, 'latest-nsh.json');
if (!existsSync(sumsPath)) {
  console.error('缺少 SHA256SUMS.txt');
  process.exit(1);
}
if (!existsSync(manifestPath)) {
  console.error('缺少 latest-nsh.json');
  process.exit(1);
}

const failures = [];
const listed = new Set();
for (const line of readFileSync(sumsPath, 'utf8').split(/\r?\n/)) {
  const trimmed = line.trim();
  if (!trimmed) continue;
  const match = trimmed.match(/^([0-9a-f]{64})\s+(.+)$/i);
  if (!match) {
    failures.push(`非法行：${trimmed}`);
    continue;
  }
  const [, expected, name] = match;
  listed.add(name);
  const file = join(dir, name);
  if (!existsSync(file)) {
    failures.push(`缺少文件：${name}`);
    continue;
  }
  const actual = createHash('sha256').update(readFileSync(file)).digest('hex');
  if (actual !== expected.toLowerCase()) failures.push(`${name} 哈希不匹配`);
}

for (const required of [
  'Qraft/Qraft.exe',
  'Qraft/nsh/app.json',
  'latest-nsh.json',
  'latest.json',
  'qraft-nsh-sbom.cdx.json',
]) {
  if (!listed.has(required)) failures.push(`SHA256SUMS 未登记 ${required}`);
}
if (![...listed].some((name) => /^Qraft-NSH-.*-Windows-x64\.zip$/.test(name))) {
  failures.push('缺少便携 zip');
}
const updateArchive = [...listed].find((name) => /^Qraft-.*-windows-x86_64\.zip$/.test(name));
if (!updateArchive) failures.push('缺少 nsh 更新归档');

const sbomPath = join(dir, 'qraft-nsh-sbom.cdx.json');
if (existsSync(sbomPath)) {
  try {
    const sbom = JSON.parse(readFileSync(sbomPath, 'utf8'));
    if (sbom.bomFormat !== 'CycloneDX' || sbom.specVersion !== '1.5') {
      failures.push('SBOM 不是 CycloneDX 1.5');
    }
    if (!Array.isArray(sbom.components) || sbom.components.length === 0) {
      failures.push('SBOM 缺少 components');
    }
    const props = new Map((sbom.metadata?.properties ?? []).map((p) => [p.name, p.value]));
    if (!props.get('qraft:nsh-version')) failures.push('SBOM 缺少 qraft:nsh-version');
    if (!props.get('qraft:git-commit')) failures.push('SBOM 缺少 qraft:git-commit');
  } catch {
    failures.push('SBOM 不是合法 JSON');
  }
}

const latestPath = join(dir, 'latest.json');
const signaturePath = join(dir, 'latest.json.sig');
if (existsSync(signaturePath) && !listed.has('latest.json.sig')) {
  failures.push('SHA256SUMS 未登记 latest.json.sig');
}
if (existsSync(signaturePath) && readFileSync(signaturePath, 'utf8').trim() === '') {
  failures.push('latest.json.sig 为空');
}
const nshConfig = JSON.parse(readFileSync(join(root, 'apps/desktop-nsh/nsh.json'), 'utf8'));
if (nshConfig.updater?.publicKey && !existsSync(signaturePath)) {
  failures.push('nsh.json 已配置 updater.publicKey 但缺少 latest.json.sig');
}
if (existsSync(latestPath)) {
  try {
    const latest = JSON.parse(readFileSync(latestPath, 'utf8'));
    const asset = latest.platforms?.['windows-x86_64'];
    if (!asset) {
      failures.push('latest.json 缺少 windows-x86_64');
    } else if (updateArchive) {
      if (!String(asset.url ?? '').endsWith(`/${updateArchive}`)) {
        failures.push('latest.json url 未指向更新归档');
      }
      const file = join(dir, updateArchive);
      const sha = createHash('sha256').update(readFileSync(file)).digest('hex');
      if (asset.sha256 !== sha) failures.push('latest.json sha256 与更新归档不一致');
      if (asset.size !== statSync(file).size) failures.push('latest.json size 与更新归档不一致');
    }
  } catch {
    failures.push('latest.json 不是合法 JSON');
  }
}

const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const platform = manifest.platforms?.['windows-x86_64'];
if (!platform) {
  failures.push('latest-nsh.json 缺少 windows-x86_64');
} else {
  const zip = [...listed].find((name) => /^Qraft-NSH-.*-Windows-x64[.]zip$/.test(name));
  if (zip) {
    const file = join(dir, zip);
    const sha = createHash('sha256').update(readFileSync(file)).digest('hex');
    if (platform.sha256 !== sha) failures.push('manifest sha256 与便携 zip 不一致');
    if (platform.size !== statSync(file).size) failures.push('manifest size 与便携 zip 不一致');
  }
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`FAIL ${failure}`);
  process.exit(1);
}
console.log(`PASS nsh release assets: ${[...listed].map((name) => basename(name)).join(', ')}`);
