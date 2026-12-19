#!/usr/bin/env node
/**
 * independent 复验 desktop-rune 便携包：不复用 package.mjs 的内存状态，而是
 * 重新读 zip / .sha256 / VERSION.txt / exe VERSIONINFO / SBOM，逐项对照。
 *
 * 校验项：
 * 1. zip 存在、体积合理，`.sha256` 与重新计算的 SHA-256 逐字符一致；
 * 2. zip 条目恰好是 exe / README / VERSION.txt / SBOM，且无目录壳与路径穿越；
 * 3. exe 的 FileVersion 与 `apps/desktop-tauri/package.json` 版本一致；
 * 4. VERSION.txt 的版本 / git HEAD / rustc / rune-dev 快照指纹与当前 checkout 一致；
 * 5. SBOM 是 CycloneDX 1.5、组件数等于 Cargo.lock 包数、serial 可由版本+lock 复算；
 * 6. 可选 `--require-clean`：工作区有未提交改动时拒绝发版。
 *
 * 用法：
 *   node scripts/verify-portable.mjs [--zip <path>] [--require-clean]
 *   node scripts/verify-portable.mjs --history   # 核验 dist 下全部 zip+sha 对（回滚资产）
 */
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { collectReleaseMeta, requireSnapshot } from './release-meta.mjs';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '../..');
const DIST = join(ROOT, 'dist');
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const args = process.argv.slice(2);
const option = (name) => {
  const index = args.indexOf(name);
  return index === -1 ? undefined : args[index + 1];
};
const has = (name) => args.includes(name);
const failures = [];
const fail = (message) => failures.push(message);
const ok = (message) => console.log(`OK   ${message}`);

/** PowerShell 单引号字符串转义：内部单引号写两次。 */
const ps = (text) => text.replaceAll("'", "''");

function powershell(script) {
  const result = spawnSync(
    'powershell',
    ['-NoProfile', '-NonInteractive', '-Command', script],
    { encoding: 'utf8' },
  );
  if (result.status !== 0) {
    throw new Error(`powershell failed: ${(result.stderr ?? '').trim() || result.status}`);
  }
  return (result.stdout ?? '').trim();
}

function sha256(path) {
  return createHash('sha256').update(readFileSync(path)).digest('hex');
}

function zipEntries(zip) {
  const output = powershell(
    [
      'Add-Type -AssemblyName System.IO.Compression.FileSystem',
      `$z=[IO.Compression.ZipFile]::OpenRead('${ps(zip)}')`,
      "$z.Entries | ForEach-Object { $_.FullName + '|' + $_.Length }",
      '$z.Dispose()',
    ].join('; '),
  );
  return output
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) => {
      const [name, size] = line.split('|');
      return { name, size: Number(size) };
    });
}

function fileVersion(exe) {
  return powershell(`(Get-Item -LiteralPath '${ps(exe)}').VersionInfo.FileVersion`);
}

/** SBOM serial 由「版本 + Cargo.lock」派生，必须与 rune-sbom.mjs 完全同口径。 */
function expectedSerial(lockText) {
  const digest = createHash('sha256').update(`${version}\n${lockText}`).digest('hex');
  return `urn:uuid:${digest.slice(0, 8)}-${digest.slice(8, 12)}-5${digest.slice(13, 16)}-a${digest.slice(17, 20)}-${digest.slice(20, 32)}`;
}

/** 复验单个便携包；返回报告字段供汇总。 */
function verifyZip(zip, { requireClean }) {
  const meta = requireSnapshot(collectReleaseMeta());
  const label = zip.slice(DIST.length + 1);

  if (!existsSync(zip)) {
    fail(`缺少便携包：${zip}`);
    return null;
  }
  const size = statSync(zip).size;
  if (size < 20 * 1024 * 1024) fail(`${label} 体积异常：${size} B`);

  // 1) 校验和
  const shaPath = `${zip}.sha256`;
  if (!existsSync(shaPath)) {
    fail(`缺少校验和：${shaPath}`);
  } else {
    const declared = readFileSync(shaPath, 'utf8').trim().split(/\s+/)[0];
    const actual = sha256(zip);
    if (!/^[0-9a-f]{64}$/.test(declared)) fail(`${label}.sha256 格式非法`);
    else if (declared !== actual) fail(`${label} SHA-256 不一致：${declared} != ${actual}`);
    else ok(`${label} SHA-256 ${actual}`);
  }

  // 2) 条目清单
  const expectedEntries = ['README.md', 'VERSION.txt', 'qraft-rune-sbom.cdx.json', 'qraft-rune.exe'];
  let entries = [];
  try {
    entries = zipEntries(zip);
  } catch (error) {
    fail(`${label} 无法读取条目：${error.message}`);
    return null;
  }
  const names = entries.map((entry) => entry.name).sort();
  if (names.some((name) => /[\\/]/.test(name) || name.includes('..'))) {
    fail(`${label} 含目录壳或路径穿越条目：${names.join(', ')}`);
  }
  if (names.join('\n') !== expectedEntries.join('\n')) {
    fail(`${label} 条目不符：期望 ${expectedEntries.join(', ')}；实际 ${names.join(', ')}`);
  } else {
    ok(`${label} 条目 4/4（无目录壳）`);
  }

  // 解压到独立临时目录，逐个复验内容
  const staging = mkdtempSync(join(tmpdir(), 'qraft-rune-verify-'));
  try {
    powershell(
      [
        'Add-Type -AssemblyName System.IO.Compression.FileSystem',
        `[IO.Compression.ZipFile]::ExtractToDirectory('${ps(zip)}', '${ps(staging)}')`,
      ].join('; '),
    );

    const exe = join(staging, 'qraft-rune.exe');
    const readme = join(staging, 'README.md');
    const versionFile = join(staging, 'VERSION.txt');
    const sbomPath = join(staging, 'qraft-rune-sbom.cdx.json');

    // 3) exe VERSIONINFO
    if (!existsSync(exe)) {
      fail(`${label} 缺少 qraft-rune.exe`);
    } else {
      const actualVersion = fileVersion(exe);
      if (actualVersion !== version) {
        fail(`${label} exe FileVersion ${actualVersion} != package.json ${version}`);
      } else {
        ok(`${label} exe FileVersion ${actualVersion}`);
      }
      if (statSync(exe).size < 20 * 1024 * 1024) fail(`${label} exe 体积异常`);
    }

    // 4) VERSION.txt
    const versionText = existsSync(versionFile) ? readFileSync(versionFile, 'utf8') : '';
    const field = (name) =>
      new RegExp(`^${name} (.+)$`, 'm').exec(versionText)?.[1]?.trim() ?? '';
    if (field('Qraft Rune') !== version) fail(`${label} VERSION.txt 版本不是 ${version}`);
    else if (field('exe FileVersion') !== version) fail(`${label} VERSION.txt exe 版本不一致`);
    else if (field('git').split(' ')[0] !== meta.short) {
      fail(`${label} VERSION.txt git ${field('git')} 与当前 HEAD ${meta.short} 不一致`);
    } else if (field('rune-snapshot-sha256') !== meta.snapshotSha256) {
      fail(`${label} rune-dev 快照指纹与当前快照不一致（需重新构建）`);
    } else if (!field('rustc')) {
      fail(`${label} VERSION.txt 缺少 rustc`);
    } else {
      ok(`${label} VERSION.txt 版本/git/rune 快照/rustc 齐全`);
    }
    if (requireClean && meta.dirty) fail('工作区有未提交改动：发版必须从干净 checkout 打包');

    // 5) SBOM
    if (!existsSync(sbomPath)) {
      fail(`${label} 缺少 SBOM`);
    } else {
      let bom;
      try {
        bom = JSON.parse(readFileSync(sbomPath, 'utf8'));
      } catch (error) {
        fail(`${label} SBOM 不是合法 JSON：${error.message}`);
      }
      if (bom) {
        if (bom.bomFormat !== 'CycloneDX' || bom.specVersion !== '1.5') {
          fail(`${label} SBOM 不是 CycloneDX 1.5`);
        }
        if (bom.metadata?.component?.version !== version) {
          fail(`${label} SBOM 应用版本不是 ${version}`);
        }
        const lockText = readFileSync(join(APP, 'Cargo.lock'), 'utf8');
        const lockCount = lockText.split('[[package]]').slice(1).filter((block) =>
          /^name = ".+"$/m.test(block) && /^version = ".+"$/m.test(block),
        ).length;
        const components = Array.isArray(bom.components) ? bom.components.length : -1;
        if (components !== lockCount) {
          fail(`${label} SBOM 组件数 ${components} != Cargo.lock 包数 ${lockCount}`);
        }
        if (bom.serialNumber !== expectedSerial(lockText)) {
          fail(`${label} SBOM serial 与「版本 + Cargo.lock」复算不一致`);
        }
        const properties = new Map(
          (bom.metadata?.properties ?? []).map((item) => [item.name, item.value]),
        );
        if (properties.get('qraft:git-commit') !== meta.commit) {
          fail(`${label} SBOM git commit 与当前 HEAD 不一致`);
        }
        if (properties.get('qraft:rune-snapshot-sha256') !== meta.snapshotSha256) {
          fail(`${label} SBOM rune 快照指纹与当前快照不一致`);
        }
        if (!properties.get('qraft:rustc')) fail(`${label} SBOM 缺少 qraft:rustc`);
        if (failures.every((message) => !message.startsWith(label))) {
          ok(`${label} SBOM ${components} 组件 / serial / 元数据一致`);
        }
      }
    }

    // README 随包可读
    if (!existsSync(readme) || !readFileSync(readme, 'utf8').includes('Qraft')) {
      fail(`${label} README.md 缺失或内容异常`);
    }
  } catch (error) {
    fail(`${label} 解压复验失败：${error.message}`);
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }

  return { name: label, size, sha256: sha256(zip) };
}

function history() {
  if (!existsSync(DIST)) {
    console.error('dist/ 不存在：先运行 node scripts/package.mjs');
    process.exit(1);
  }
  const zips = readdirSync(DIST)
    .filter((name) => /^Qraft-.+-Windows-Amd64-Rune-Portable\.zip$/.test(name))
    .sort();
  if (zips.length === 0) {
    console.error('dist/ 下没有 rune 便携包');
    process.exit(1);
  }
  for (const name of zips) {
    const zip = join(DIST, name);
    const shaPath = `${zip}.sha256`;
    if (!existsSync(shaPath)) {
      fail(`${name} 缺少 .sha256（回滚资产不完整）`);
      continue;
    }
    const declared = readFileSync(shaPath, 'utf8').trim().split(/\s+/)[0];
    const actual = sha256(zip);
    if (declared !== actual) fail(`${name} SHA-256 不一致`);
    else ok(`${name} SHA-256 ${actual}`);
  }
  const versions = zips.map((name) => /^Qraft-(.+)-Windows-Amd64-Rune-Portable\.zip$/.exec(name)?.[1]);
  console.log(`history: ${zips.length} 个便携包（${versions.join(', ')}）`);
  if (zips.length < 2) {
    console.warn('warn: 少于两个历史便携包，回滚演练需要至少保留上一稳定版');
  }
}

function main() {
  if (has('--history')) {
    history();
  } else {
    const zip = option('--zip')
      ? resolve(option('--zip'))
      : join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Portable.zip`);
    verifyZip(zip, { requireClean: has('--require-clean') });
  }
  if (failures.length > 0) {
    for (const message of failures) console.error(`FAIL ${message}`);
    process.exit(1);
  }
  console.log(`\nverified: ${failures.length === 0 ? 'ok' : 'failed'}`);
}

main();
