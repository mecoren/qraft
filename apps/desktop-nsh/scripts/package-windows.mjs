#!/usr/bin/env node
/**
 * desktop-nsh Windows 便携打包（TSX 混合壳，nsh 0.11.0）。
 *
 * 用法（在仓库根目录）：
 *   node apps/desktop-nsh/scripts/package-windows.mjs
 *   node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir extras/nsh
 *
 * 产物：
 *   <out-dir>/Qraft/                         应用目录（Qraft.exe + nsh/ 运行时/包 + SBOM）
 *   <out-dir>/Qraft-NSH-<ver>-Windows-x64.zip（便携包）
 *   <out-dir>/qraft-nsh-sbom.cdx.json         CycloneDX 1.5 依赖清单
 *   <out-dir>/Qraft-<ver>-windows-x86_64.zip  nsh package 更新归档（nsh/updater 用）
 *   <out-dir>/latest.json                     nsh/updater 更新清单（`nsh update-manifest`）
 *   <out-dir>/latest-nsh.json
 *   <out-dir>/SHA256SUMS.txt
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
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
const version = JSON.parse(readFileSync(join(repoRoot, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const outDir = resolve(repoRoot, arg('--out-dir', 'dist/nsh'));
const packageDir = resolve(
  repoRoot,
  arg('--package-dir', join('apps/desktop-nsh/.nsh/out/Qraft')),
);

if (!skipBuild) {
  execFileSync('nsh', ['package', '--target', 'windows', '--out', '.nsh/out'], {
    cwd: appRoot,
    stdio: 'inherit',
  });
}
const exe = join(packageDir, 'Qraft.exe');
if (!existsSync(exe)) {
  console.error(
    `缺少应用包目录：${packageDir}\n先运行：cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`,
  );
  process.exit(1);
}

mkdirSync(outDir, { recursive: true });
const portableDir = join(outDir, 'Qraft');
rmSync(portableDir, { recursive: true, force: true });
cpSync(packageDir, portableDir, { recursive: true });
// 与 nsh-cli 的口径一致：未保留 shader 视图的 app 不随包分发 dxcompiler.dll（约 22MB）；
// 某些发行版 nsh CLI 运行时会无条件带上它，这里按 nsh.json features 统一剔除。
const nshConfig = JSON.parse(readFileSync(join(appRoot, 'nsh.json'), 'utf8'));
const keepsShader = Array.isArray(nshConfig.features) && nshConfig.features.includes('shader');
if (!keepsShader) {
  for (const name of [
    'dxcompiler.dll',
    'dxcompiler.LICENSE-LLVM.txt',
    'dxcompiler.LICENSE-MIT.txt',
    'dxcompiler.LICENSE-MS.txt',
  ]) {
    rmSync(join(portableDir, name), { force: true });
  }
}

writeFileSync(
  join(portableDir, 'VERSION.txt'),
  `Qraft NSH ${version}\nbuilt ${new Date().toISOString()}\nplatform windows/x64\n`,
);

const sbomPath = join(outDir, 'qraft-nsh-sbom.cdx.json');
execFileSync(process.execPath, [join(appRoot, 'scripts/nsh-sbom.mjs'), sbomPath], {
  stdio: 'inherit',
});
cpSync(sbomPath, join(portableDir, 'qraft-nsh-sbom.cdx.json'));

const zipName = `Qraft-NSH-${version}-Windows-x64.zip`;
const zipOut = join(outDir, zipName);
rmSync(zipOut, { force: true });
// 优先 7-Zip Deflate -mx=9（与 GPUI/Rune 便携包同口径，较 Compress-Archive 省约 0.5MB）。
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
const sevenZip = findSevenZip();
let zipped = false;
if (sevenZip) {
  const archive = spawnSync(
    sevenZip,
    ['a', '-tzip', '-mx=9', '-mm=Deflate', '-bso0', '-bsp0', '-y', zipOut, '.'],
    { cwd: portableDir, stdio: 'ignore' },
  );
  zipped = archive.status === 0 && existsSync(zipOut) && statSync(zipOut).size > 1_000_000;
  if (!zipped) rmSync(zipOut, { force: true });
}
if (!zipped) {
  const ps = [
    'Add-Type -AssemblyName System.IO.Compression.FileSystem',
    `[System.IO.Compression.ZipFile]::CreateFromDirectory('${portableDir.replaceAll("'", "''")}', '${zipOut.replaceAll("'", "''")}')`,
  ].join('; ');
  execFileSync('powershell', ['-NoProfile', '-Command', ps], { stdio: 'inherit' });
}

const baseUrl =
  process.env.RELEASE_BASE_URL?.trim() ||
  `https://github.com/mecoren/qraft/releases/download/v${version}`;

const updateArchiveName = `Qraft-${version}-windows-x86_64.zip`;
const updateSource = join(dirname(packageDir), updateArchiveName);
if (!existsSync(updateSource)) {
  console.error(
    `缺少 nsh 更新归档：${updateSource}\n` +
      '先运行：cd apps/desktop-nsh && nsh package --target windows --out .nsh/out（nsh.json 已配置 updater）',
  );
  process.exit(1);
}
const updateArchiveOut = join(outDir, updateArchiveName);
if (resolve(updateSource) !== resolve(updateArchiveOut)) cpSync(updateSource, updateArchiveOut);

const updaterSecretKey = process.env.NSH_UPDATER_SECRET_KEY?.trim();
const nshConfigForUpdate = JSON.parse(readFileSync(join(appRoot, 'nsh.json'), 'utf8'));
const hasUpdaterPublicKey = Boolean(nshConfigForUpdate.updater?.publicKey);
if (hasUpdaterPublicKey && !updaterSecretKey) {
  console.error(
    'nsh.json 已配置 updater.publicKey：打包更新清单必须设置 NSH_UPDATER_SECRET_KEY=<secret 文件路径>（CI 用仓库 Secret 注入），拒绝生成 unsigned 清单',
  );
  process.exit(1);
}
const latestJsonPath = join(outDir, 'latest.json');
const signaturePath = join(outDir, 'latest.json.sig');
rmSync(signaturePath, { force: true });
const manifestArgs = [
  'update-manifest',
  '--entry',
  appRoot,
  '--out',
  outDir,
  '--base-url',
  baseUrl.replace(/\/$/, ''),
];
if (updaterSecretKey) {
  manifestArgs.push('--key', updaterSecretKey);
}
manifestArgs.push(updateArchiveOut);
execFileSync('nsh', manifestArgs, { cwd: appRoot, stdio: 'inherit' });
if ((updaterSecretKey || hasUpdaterPublicKey) && !existsSync(signaturePath)) {
  console.error('已配置 NSH_UPDATER_SECRET_KEY / updater.publicKey，但 nsh update-manifest 未生成 latest.json.sig');
  process.exit(1);
}

const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');
const zipSha = sha(zipOut);
const manifest = {
  version,
  notes: 'desktop-nsh: Native Shell 0.11.0 (TSX shell + Rust nshm), release build.',
  platforms: {
    'windows-x86_64': {
      url: `${baseUrl.replace(/\/$/, '')}/${zipName}`,
      sha256: zipSha,
      size: statSync(zipOut).size,
    },
  },
};
const manifestPath = join(outDir, 'latest-nsh.json');
writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');

const exeOut = join(portableDir, 'Qraft.exe');
const assets = [
  exeOut,
  join(portableDir, 'nsh/app.json'),
  zipOut,
  updateArchiveOut,
  latestJsonPath,
  manifestPath,
  sbomPath,
];
if (existsSync(signaturePath)) assets.push(signaturePath);
const sums = assets.map((file) => `${sha(file)}  ${relativeToOut(file)}`).join('\n');
writeFileSync(join(outDir, 'SHA256SUMS.txt'), `${sums}\n`);

function relativeToOut(file) {
  return file
    .slice(outDir.length + 1)
    .replaceAll('\\', '/');
}

console.log(`version:  ${version}`);
console.log(`app:      ${portableDir}`);
console.log(`exe:      ${exeOut} (${statSync(exeOut).size} bytes)`);
console.log(`zip:      ${zipOut} (${statSync(zipOut).size} bytes)`);
console.log(`manifest: ${manifestPath}`);
console.log(`nsh manifest: ${latestJsonPath}`);
console.log(`sha256:   ${zipSha}`);
console.log(`files:    ${assets.map((file) => basename(file)).join(', ')}`);
