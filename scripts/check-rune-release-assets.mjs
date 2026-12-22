#!/usr/bin/env node
/**
 * Rune 发版资产核验（第 59 轮 N5）。
 *
 * 校验 `dist/` 下当前版本的 Windows x64 发版资产闭环：
 *   - 便携 zip + `.sha256`、Setup exe + `.sha256`、CycloneDX SBOM 均存在且非空；
 *   - `.sha256` 声明的摘要与文件重算结果逐字符一致；
 *   - zip ≤ 31 MiB（第 57 轮书面调整后的预算）、Setup ≤ 24 MB；
 *   - SBOM 为 CycloneDX 1.5 JSON 且组件数 > 0；
 *   - 版本号来自 `apps/desktop-tauri/package.json` 单一来源。
 *
 * 说明：Authenticode 代码签名、macOS 公证、≥5 平台发布资产属外部 gate（本机无法签发/产出），
 * 在验收文档中如实登记，不由本脚本伪造通过。
 *
 * 用法：node scripts/check-rune-release-assets.mjs [--version X.Y.Z]
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const DIST = join(ROOT, 'dist');
const args = process.argv.slice(2);
const versionIndex = args.indexOf('--version');
const version =
  versionIndex === -1
    ? JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version
    : args[versionIndex + 1];

const ZIP_BUDGET = 31 * 1024 * 1024;
const SETUP_BUDGET = 24 * 1000 * 1000;
const failures = [];
const ok = (message) => console.log(`OK   ${message}`);
const fail = (message) => {
  failures.push(message);
  console.error(`FAIL ${message}`);
};
const sha256 = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

const zip = join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Portable.zip`);
const setup = join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Setup.exe`);
const sbom = join(DIST, 'qraft-rune-sbom.cdx.json');

function checkAsset(path, budget, label) {
  if (!existsSync(path)) {
    fail(`缺少${label}：${path}`);
    return false;
  }
  const size = statSync(path).size;
  if (size === 0) {
    fail(`${label}为空：${path}`);
    return false;
  }
  if (budget && size > budget) {
    fail(`${label} ${size} B 超过预算 ${budget} B`);
    return false;
  }
  ok(`${label} ${size} B（${(size / 1024 / 1024).toFixed(2)} MiB）`);
  return true;
}

function checkChecksum(path, label) {
  const shaPath = `${path}.sha256`;
  if (!existsSync(shaPath)) {
    fail(`缺少${label}校验和：${shaPath}`);
    return;
  }
  const declared = readFileSync(shaPath, 'utf8').trim().split(/\s+/)[0];
  if (!/^[0-9a-f]{64}$/.test(declared)) {
    fail(`${label}.sha256 格式非法`);
    return;
  }
  const actual = sha256(path);
  if (declared !== actual) {
    fail(`${label} SHA-256 不一致：声明 ${declared} != 实际 ${actual}`);
    return;
  }
  ok(`${label} SHA-256 ${actual}`);
}

if (checkAsset(zip, ZIP_BUDGET, '便携 zip')) checkChecksum(zip, '便携 zip');
if (checkAsset(setup, SETUP_BUDGET, 'Setup 安装器')) checkChecksum(setup, 'Setup 安装器');

if (!existsSync(sbom)) {
  fail(`缺少 SBOM：${sbom}`);
} else {
  try {
    const bom = JSON.parse(readFileSync(sbom, 'utf8'));
    const components = Array.isArray(bom.components) ? bom.components.length : 0;
    if (bom.bomFormat !== 'CycloneDX' || !String(bom.specVersion ?? '').startsWith('1.5')) {
      fail(`SBOM 规格异常：bomFormat=${bom.bomFormat} specVersion=${bom.specVersion}`);
    } else if (components === 0) {
      fail('SBOM components 为空');
    } else {
      ok(`SBOM CycloneDX ${bom.specVersion} · ${components} 组件`);
    }
  } catch (error) {
    fail(`SBOM 解析失败：${error.message}`);
  }
}

if (failures.length > 0) {
  console.error(`\nrune release assets: ${failures.length} 项失败`);
  process.exit(1);
}
console.log(`\nrune release assets: 版本 ${version} · Windows x64 资产闭环 — 通过`);
