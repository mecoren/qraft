#!/usr/bin/env node
/**
 * 打包 GPUI 便携版。
 *
 * 本地（默认）：
 *   node scripts/package-gpui-portable.mjs
 *   QRAFT_TARGET_DIR=D:/target node scripts/package-gpui-portable.mjs
 *   → dist/gpui-portable-v<version>.zip（Windows）/ .tar.gz（其他平台）
 *
 * 发布（release.yml 的 gpui job 调用）：
 *   node scripts/package-gpui-portable.mjs --release \
 *     --bin apps/desktop-gpui/target/<triple>/release/qraft-gpui[.exe] \
 *     --platform windows|linux|macos --arch x64|arm64 --out-dir extras/gpui
 *   → Qraft-GPUI-<version>-<Platform>-<Arch>.zip（Windows/macOS）
 *   → Qraft-GPUI-<version>-<Platform>-<Arch>.tar.gz（Linux）
 *
 * 归档内容固定为二进制 + README.md + VERSION.txt，文件平铺在归档根，
 * 与 Tauri 的便携包一致（不带目录壳，避免 zip-slip）。
 */
import { spawnSync } from 'node:child_process';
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

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;

const PLATFORM_LABELS = { windows: 'Windows', linux: 'Linux', macos: 'macOS' };
const HOST_PLATFORMS = { win32: 'windows', darwin: 'macos', linux: 'linux' };

function parseArgs(argv) {
  const options = { release: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--release') {
      options.release = true;
    } else if (arg.startsWith('--')) {
      options[arg.slice(2)] = argv[i + 1];
      i += 1;
    }
  }
  return options;
}

const options = parseArgs(process.argv.slice(2));
const platform = options.platform ?? HOST_PLATFORMS[process.platform];
const arch = options.arch ?? process.arch;

if (!PLATFORM_LABELS[platform]) {
  console.error(`不支持的平台：${platform}（可选 windows / linux / macos）`);
  process.exit(1);
}
if (!['x64', 'arm64'].includes(arch)) {
  console.error(`不支持的架构：${arch}（可选 x64 / arm64）`);
  process.exit(1);
}

const exeName = platform === 'windows' ? 'qraft-gpui.exe' : 'qraft-gpui';
const binary = options.bin
  ? resolve(ROOT, options.bin)
  : join(
      process.env.QRAFT_TARGET_DIR ?? join(ROOT, 'apps/desktop-gpui', 'target'),
      'release',
      exeName,
    );

if (!existsSync(binary)) {
  console.error(
    `release 二进制不存在：${binary}\n先运行：cd apps/desktop-gpui && cargo build --release`,
  );
  process.exit(1);
}

function archLabel() {
  if (platform === 'windows') return arch === 'x64' ? 'Amd64' : 'Arm64';
  if (platform === 'linux') return arch === 'x64' ? 'x86_64' : 'aarch64';
  return arch;
}

let stage;
let archive;
let cleanupStage = false;

if (options.release) {
  const outDir = resolve(ROOT, options['out-dir'] ?? 'extras/gpui');
  const ext = platform === 'linux' ? '.tar.gz' : '.zip';
  const name = `Qraft-GPUI-${version}-${PLATFORM_LABELS[platform]}-${archLabel()}${ext}`;
  mkdirSync(outDir, { recursive: true });
  archive = join(outDir, name);
  stage = mkdtempSync(join(tmpdir(), 'qraft-gpui-'));
  cleanupStage = true;
} else {
  const outDir = join(ROOT, 'dist', `gpui-portable-v${version}`);
  const ext = platform === 'linux' ? '.tar.gz' : '.zip';
  archive = join(ROOT, 'dist', `gpui-portable-v${version}${ext}`);
  rmSync(outDir, { recursive: true, force: true });
  mkdirSync(outDir, { recursive: true });
  stage = outDir;
}

copyFileSync(binary, join(stage, exeName));
copyFileSync(join(ROOT, 'prd', 'gpui-migration', 'PORTABLE-README.md'), join(stage, 'README.md'));
writeFileSync(
  join(stage, 'VERSION.txt'),
  `Qraft GPUI ${version}\nbuilt ${new Date().toISOString()}\nplatform ${platform}/${arch}\n`,
);

const delay = (ms) => new Promise((resolvePromise) => setTimeout(resolvePromise, ms));
const archiveReady = () => existsSync(archive) && statSync(archive).size > 1_000_000;

/** 定位 7-Zip：标准 zip（Deflate -mx=9）比 Compress-Archive 省约 1 MB。 */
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

/** Windows 压缩：优先 7-Zip Deflate，失败回退 Compress-Archive / tar（Defender 可能短暂锁定 exe）。 */
async function zipWithPowerShell() {
  const quote = (value) => value.replace(/'/g, "''");
  for (let attempt = 0; attempt < 4; attempt += 1) {
    if (attempt > 0) {
      await delay(1500);
      console.warn(`打包第 ${attempt + 1} 次尝试（文件可能被扫描占用）`);
    }
    rmSync(archive, { force: true });
    const sevenZip = findSevenZip();
    if (sevenZip) {
      const archiveResult = spawnSync(
        sevenZip,
        ['a', '-tzip', '-mx=9', '-mm=Deflate', '-bso0', '-bsp0', '-y', archive, '.'],
        { cwd: stage, stdio: 'ignore' },
      );
      if (archiveResult.status === 0 && archiveReady()) return true;
      rmSync(archive, { force: true });
    }
    const ps = spawnSync(
      'powershell',
      [
        '-NoProfile',
        '-Command',
        `Compress-Archive -Path '${quote(stage)}\\*' -DestinationPath '${quote(archive)}' -Force`,
      ],
      { stdio: 'ignore' },
    );
    if (ps.status === 0 && archiveReady()) return true;
  }
  const tar = spawnSync('tar', ['-a', '-c', '-f', archive, '-C', stage, '.'], { stdio: 'ignore' });
  return tar.status === 0 && archiveReady();
}

async function createArchive() {
  rmSync(archive, { force: true });
  if (platform === 'windows') return zipWithPowerShell();
  if (platform === 'linux') {
    // Windows 下的 GNU tar 会把 `D:\...` 当成远程主机名，转 POSIX 路径并
    // 加 --force-local；Linux CI 走原生路径，不传该参数。
    const forward = (value) => value.replace(/\\/g, '/');
    const args = ['-czf', forward(archive)];
    if (process.platform === 'win32') args.push('--force-local');
    args.push('-C', forward(stage), '.');
    const tar = spawnSync('tar', args, { stdio: 'ignore' });
    return tar.status === 0 && archiveReady();
  }
  const zip = spawnSync('zip', ['-r', '-q', archive, '.'], { cwd: stage, stdio: 'ignore' });
  return zip.status === 0 && archiveReady();
}

if (!(await createArchive())) {
  console.error(`压缩失败：${archive} 不可用`);
  process.exit(1);
}

if (cleanupStage) rmSync(stage, { recursive: true, force: true });

const sha256 = createHash('sha256').update(readFileSync(archive)).digest('hex');
const mb = (statSync(archive).size / (1024 * 1024)).toFixed(1);
console.log(`portable: ${archive} (${mb} MB, ${basename(archive)})`);
console.log(`sha256: ${sha256}`);
