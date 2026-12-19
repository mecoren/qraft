#!/usr/bin/env node
/**
 * 打包 desktop-rune 便携版：release exe + 便携说明 + VERSION → 版本化 zip + SHA256。
 *
 * 命名与 `scripts/release-asset-map.sh` 的规范化资产同构：
 *   Qraft-<版本>-Windows-Amd64-Rune-Portable.zip
 *
 * 用法：
 *   cd apps/desktop-rune && cargo build --release
 *   node scripts/package.mjs
 *   QRAFT_TARGET_DIR=D:/target node scripts/package.mjs
 *
 * 仅支持 Windows x64：本壳的 Mica、媒体与文件关联路径均为 Windows 优先实现，
 * 其它平台未做发布验证，打包脚本直接拒绝而不是产出未经验证的资产。
 */
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { collectReleaseMeta, gitDescription, requireSnapshot } from './release-meta.mjs';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '../..');
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const targetDir = process.env.QRAFT_TARGET_DIR ?? join(APP, 'target');
const exe = join(targetDir, 'release', 'qraft-rune.exe');
const staging = join(ROOT, 'dist', `rune-portable-v${version}`);
const zipPath = join(ROOT, 'dist', `Qraft-${version}-Windows-Amd64-Rune-Portable.zip`);
const checksumPath = `${zipPath}.sha256`;

if (process.platform !== 'win32') {
  console.error('desktop-rune 便携包仅支持 Windows x64（其它平台未做发布验证）。');
  process.exit(1);
}
if (!existsSync(exe)) {
  console.error(
    `release 二进制不存在：${exe}\n先运行：cd apps/desktop-rune && cargo build --release`,
  );
  process.exit(1);
}

// 拒绝「旧 exe + 新版本号」：exe 的 VERSIONINFO 由 build.rs 注入，
// 与 package.json 不一致说明没有按新版本重建（Tauri 由构建系统自动注入版本）。
const fileVersion = spawnSync(
  'powershell',
  [
    '-NoProfile',
    '-Command',
    `(Get-Item -LiteralPath '${exe.replaceAll("'", "''")}').VersionInfo.FileVersion`,
  ],
  { encoding: 'utf8' },
).stdout?.trim();
if (!fileVersion) {
  console.error(`无法读取 exe 版本（缺少 VERSIONINFO）：${exe}\n请先 cargo build --release`);
  process.exit(1);
}
if (fileVersion !== version) {
  console.error(
    `exe 版本 ${fileVersion} 与 package.json ${version} 不一致：请先 cargo build --release 重建`,
  );
  process.exit(1);
}

rmSync(staging, { recursive: true, force: true });
mkdirSync(staging, { recursive: true });
copyFileSync(exe, join(staging, 'qraft-rune.exe'));
copyFileSync(join(ROOT, 'prd/rune-migration/PORTABLE-README.md'), join(staging, 'README.md'));

// 依赖清单（CycloneDX）：同时放进 zip 与 dist 根，随 Release 一起分发。
const sbomPath = join(ROOT, 'dist', 'qraft-rune-sbom.cdx.json');
const sbom = spawnSync(process.execPath, [join(APP, 'scripts/rune-sbom.mjs'), sbomPath], {
  stdio: 'inherit',
});
if (sbom.status !== 0 || !existsSync(sbomPath)) {
  console.error('SBOM 生成失败');
  process.exit(1);
}
copyFileSync(sbomPath, join(staging, 'qraft-rune-sbom.cdx.json'));

const meta = requireSnapshot(collectReleaseMeta());
writeFileSync(
  join(staging, 'VERSION.txt'),
  [
    `Qraft Rune ${version}`,
    `exe FileVersion ${fileVersion}`,
    `built ${new Date().toISOString()}`,
    `git ${gitDescription(meta)}`,
    `rustc ${meta.rustc}`,
    `rune-snapshot-sha256 ${meta.snapshotSha256}`,
    '',
  ].join('\n'),
);

const delay = (ms) => new Promise((resolvePromise) => setTimeout(resolvePromise, ms));
const hasExe = () => existsSync(zipPath) && statSync(zipPath).size > 1_000_000;

/** 定位 7-Zip：标准 zip（Deflate）最大压缩比 Compress-Archive 省约 1 MB。 */
function findSevenZip() {
  const found = spawnSync('where', ['7z'], { encoding: 'utf8' });
  if (found.status === 0) {
    const first = found.stdout
      .split(/\r?\n/)
      .map((line) => line.trim())
      .find(Boolean);
    if (first && existsSync(first)) return first;
  }
  return [
    'C:/Program Files/7-Zip/7z.exe',
    'C:/Program Files (x86)/7-Zip/7z.exe',
  ].find((candidate) => existsSync(candidate)) ?? null;
}

// 新复制的 exe 会被 Defender 瞬时扫描锁定，Compress-Archive/tar 可能读到空条目；
// 每次失败后等待并重新压缩，最多 4 轮。
let zipped = false;
for (let attempt = 0; attempt < 4 && !zipped; attempt += 1) {
  if (attempt > 0) {
    await delay(1500);
    console.warn(`打包第 ${attempt + 1} 次尝试（文件可能被扫描占用）`);
  }
  rmSync(zipPath, { force: true });
  const sevenZip = findSevenZip();
  if (sevenZip) {
    const archive = spawnSync(
      sevenZip,
      ['a', '-tzip', '-mx=9', '-mm=Deflate', '-bso0', '-bsp0', '-y', zipPath, '.'],
      { cwd: staging, stdio: 'ignore' },
    );
    zipped = archive.status === 0 && hasExe();
    if (zipped) continue;
    rmSync(zipPath, { force: true });
  }
  const ps = spawnSync(
    'powershell',
    [
      '-NoProfile',
      '-Command',
      `Compress-Archive -Path '${staging}\\*' -DestinationPath '${zipPath}' -Force`,
    ],
    { stdio: 'ignore' },
  );
  zipped = ps.status === 0 && hasExe();
  if (!zipped) {
    const tar = spawnSync('tar', ['-a', '-c', '-f', zipPath, '-C', staging, '.'], {
      stdio: 'ignore',
    });
    zipped = tar.status === 0 && hasExe();
  }
}
if (!zipped) {
  console.error('压缩失败：多次重试后 zip 仍缺少 exe');
  process.exit(1);
}

const digest = createHash('sha256').update(readFileSync(zipPath)).digest('hex');
writeFileSync(checksumPath, `${digest}  Qraft-${version}-Windows-Amd64-Rune-Portable.zip\n`);

const mb = (statSync(zipPath).size / (1024 * 1024)).toFixed(1);
console.log(`portable: ${zipPath} (${mb} MB)`);
console.log(`sha256:   ${digest}`);
