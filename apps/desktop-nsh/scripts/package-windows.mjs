#!/usr/bin/env node
/**
 * desktop-nsh Windows 便携打包。
 *
 * 用法（在仓库根目录）：
 *   node apps/desktop-nsh/scripts/package-windows.mjs
 *   node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --out-dir extras/nsh --installer
 *
 * 产物：
 *   <out-dir>/qraft-nsh.exe
 *   <out-dir>/Qraft-NSH-<ver>-Windows-x64.zip（exe + README + VERSION）
 *   <out-dir>/latest-nsh.json
 *   <out-dir>/SHA256SUMS.txt
 *   --installer 且本机有 makensis 时：Qraft-NSH-<ver>-Windows-Amd64-Setup.exe
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = resolve(appRoot, '..', '..');
const argv = process.argv.slice(2);

function arg(name, fallback) {
  const index = argv.indexOf(name);
  return index === -1 ? fallback : argv[index + 1];
}

const skipBuild = argv.includes('--skip-build');
const withInstaller = argv.includes('--installer');
const version = JSON.parse(readFileSync(join(repoRoot, 'apps/desktop/package.json'), 'utf8')).version;
const outDir = resolve(repoRoot, arg('--out-dir', 'dist/nsh'));
const exe = join(appRoot, 'target', 'release', 'qraft-nsh.exe');

if (!skipBuild) {
  execFileSync('cargo', ['build', '--release', '--locked'], {
    cwd: appRoot,
    stdio: 'inherit',
  });
}
if (!existsSync(exe)) {
  console.error(`缺少 release 可执行文件：${exe}\n先运行：cd apps/desktop-nsh && cargo build --release --locked`);
  process.exit(1);
}

mkdirSync(outDir, { recursive: true });
const stage = mkdtempSync(join(tmpdir(), 'qraft-nsh-package-'));
const exeOut = join(outDir, 'qraft-nsh.exe');
copyFileSync(exe, exeOut);
copyFileSync(exe, join(stage, 'qraft-nsh.exe'));
copyFileSync(join(appRoot, 'README.md'), join(stage, 'README.md'));
writeFileSync(
  join(stage, 'VERSION.txt'),
  `Qraft NSH ${version}\nbuilt ${new Date().toISOString()}\nplatform windows/x64\n`,
);

const zipName = `Qraft-NSH-${version}-Windows-x64.zip`;
const zipOut = join(outDir, zipName);
rmSync(zipOut, { force: true });
const ps = [
  'Add-Type -AssemblyName System.IO.Compression.FileSystem',
  `[System.IO.Compression.ZipFile]::CreateFromDirectory('${stage.replaceAll("'", "''")}', '${zipOut.replaceAll("'", "''")}')`,
].join('; ');
execFileSync('powershell', ['-NoProfile', '-Command', ps], { stdio: 'inherit' });
rmSync(stage, { recursive: true, force: true });

let installerOut = null;
if (withInstaller) {
  const script = join(appRoot, 'scripts', 'package-nsh-installer.ps1');
  const makensis = [
    'C:/Program Files (x86)/NSIS/makensis.exe',
    'C:/Program Files/NSIS/makensis.exe',
  ].find((candidate) => existsSync(candidate))
    ?? (() => {
      try {
        return execFileSync('where', ['makensis'], { encoding: 'utf8' })
          .split(/\r?\n/)
          .map((line) => line.trim())
          .find(Boolean);
      } catch {
        return null;
      }
    })();
  if (makensis) {
    execFileSync(
      'powershell',
      [
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-File',
        script,
        '-Version',
        version,
        '-Arch',
        'Amd64',
        '-Exe',
        exe,
        '-OutDir',
        outDir,
        '-Makensis',
        makensis,
      ],
      { stdio: 'inherit' },
    );
    installerOut = join(outDir, `Qraft-NSH-${version}-Windows-Amd64-Setup.exe`);
    if (!existsSync(installerOut)) installerOut = null;
  } else {
    console.warn('未找到 makensis，跳过 NSIS 安装器（便携 zip 已生成）');
  }
}

const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');
const exeSha = sha(exeOut);
const baseUrl =
  process.env.RELEASE_BASE_URL?.trim() ||
  `https://github.com/mecoren/qraft/releases/download/v${version}`;
const manifest = {
  version,
  notes: 'desktop-nsh: Native Shell 0.10 native shell, release build.',
  platforms: {
    'windows-x86_64': {
      url: `${baseUrl.replace(/\/$/, '')}/${basename(exeOut)}`,
      sha256: exeSha,
      size: statSync(exeOut).size,
    },
  },
};
const manifestPath = join(outDir, 'latest-nsh.json');
writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');

const assets = [exeOut, zipOut, manifestPath];
if (installerOut) assets.push(installerOut);
const sums = assets.map((file) => `${sha(file)}  ${basename(file)}`).join('\n');
writeFileSync(join(outDir, 'SHA256SUMS.txt'), `${sums}\n`);

console.log(`version:  ${version}`);
console.log(`exe:      ${exeOut} (${statSync(exeOut).size} bytes)`);
console.log(`zip:      ${zipOut} (${statSync(zipOut).size} bytes)`);
if (installerOut) console.log(`installer:${installerOut} (${statSync(installerOut).size} bytes)`);
console.log(`manifest: ${manifestPath}`);
console.log(`sha256:   ${exeSha}`);
