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
const version = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')).version;
const targetDir = process.env.QRAFT_TARGET_DIR ?? 'C:/qraft-target';
const exe = join(
  targetDir,
  'release',
  process.platform === 'win32' ? 'qraft-gpui.exe' : 'qraft-gpui',
);
const outDir = join(ROOT, 'dist', `gpui-portable-v${version}`);
const zipPath = join(ROOT, 'dist', `gpui-portable-v${version}.zip`);

if (!existsSync(exe)) {
  console.error(`release 二进制不存在：${exe}\n先运行：cargo build -p qraft-gpui --release`);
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

rmSync(zipPath, { force: true });
const ps = spawnSync(
  'powershell',
  [
    '-NoProfile',
    '-Command',
    `Compress-Archive -Path '${outDir}\\*' -DestinationPath '${zipPath}' -Force`,
  ],
  { stdio: 'inherit' },
);
if (ps.status !== 0) {
  console.error('压缩失败');
  process.exit(ps.status ?? 1);
}

const mb = (statSync(zipPath).size / (1024 * 1024)).toFixed(1);
console.log(`portable: ${zipPath} (${mb} MB)`);
