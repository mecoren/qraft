#!/usr/bin/env node
/**
 * 打包 GPUI 便携版：release exe + 运行说明 → dist/gpui-portable-v<version>.zip。
 *
 * 用法：
 *   node scripts/package-gpui-portable.mjs
 *   QRAFT_TARGET_DIR=D:/target node scripts/package-gpui-portable.mjs
 */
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

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop/package.json'), 'utf8')).version;
const targetDir = process.env.QRAFT_TARGET_DIR ?? join(ROOT, 'apps/desktop-gpui/target');
const exe = join(
  targetDir,
  'release',
  process.platform === 'win32' ? 'qraft-gpui.exe' : 'qraft-gpui',
);
const outDir = join(ROOT, 'dist', `gpui-portable-v${version}`);
const zipPath = join(ROOT, 'dist', `gpui-portable-v${version}.zip`);

if (!existsSync(exe)) {
  console.error(
    `release 二进制不存在：${exe}\n先运行：cd apps/desktop-gpui && cargo build --release`,
  );
  process.exit(1);
}

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });
copyFileSync(exe, join(outDir, 'qraft-gpui.exe'));
copyFileSync(join(ROOT, 'prd', 'gpui-migration', 'PORTABLE-README.md'), join(outDir, 'README.md'));
writeFileSync(
  join(outDir, 'VERSION.txt'),
  `Qraft GPUI ${version}\nbuilt ${new Date().toISOString()}\n`,
);

const delay = (ms) => new Promise((resolvePromise) => setTimeout(resolvePromise, ms));
const hasExe = () => existsSync(zipPath) && statSync(zipPath).size > 1_000_000;

// 新复制的 exe 会被 Defender 瞬时扫描锁定，Compress-Archive/tar 可能读到空条目；
// 每次失败后等待并重新压缩，最多 4 轮。
let zipped = false;
for (let attempt = 0; attempt < 4 && !zipped; attempt += 1) {
  if (attempt > 0) {
    await delay(1500);
    console.warn(`打包第 ${attempt + 1} 次尝试（文件可能被扫描占用）`);
  }
  rmSync(zipPath, { force: true });
  const ps = spawnSync(
    'powershell',
    [
      '-NoProfile',
      '-Command',
      `Compress-Archive -Path '${outDir}\\*' -DestinationPath '${zipPath}' -Force`,
    ],
    { stdio: 'ignore' },
  );
  zipped = ps.status === 0 && hasExe();
  if (!zipped) {
    const tar = spawnSync('tar', ['-a', '-c', '-f', zipPath, '-C', outDir, '.'], {
      stdio: 'ignore',
    });
    zipped = tar.status === 0 && hasExe();
  }
}
if (!zipped) {
  console.error('压缩失败：多次重试后 zip 仍缺少 exe');
  process.exit(1);
}

const mb = (statSync(zipPath).size / (1024 * 1024)).toFixed(1);
console.log(`portable: ${zipPath} (${mb} MB)`);
