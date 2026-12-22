#!/usr/bin/env node
/**
 * desktop-rune 一键发版编排：把 04-release-process.md §2–§3 的手工步骤串成
 * 单命令，任一步非零退出即中止，不产出半成品清单。
 *
 * 默认顺序：干净工作区 → check.sh → 46 冒烟 ×2 → 对齐校验 → cargo audit →
 * `cargo build --release --locked --no-default-features` → 打包 → 独立复验 → 上传清单。
 * 只做本地构建与校验；上传仍由人执行（脚本打印 gh 命令），避免误发。
 *
 * 用法：
 *   node scripts/release.mjs                # 完整发版预检
 *   node scripts/release.mjs --check        # 静态自检（不编译）
 *   node scripts/release.mjs --skip-smoke --skip-audit --allow-dirty
 *
 * 退出码：0 = 全部步骤通过；1 = 任一步失败或前置条件不满足。
 */
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { collectReleaseMeta, gitDescription } from './release-meta.mjs';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '../..');
const DIST = join(ROOT, 'dist');
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const args = new Set(process.argv.slice(2));
const skip = (name) => args.has(`--skip-${name}`);
const failures = [];

function run(label, command, commandArgs, cwd = APP) {
  console.log(`\n==> ${label}`);
  console.log(`    ${command} ${commandArgs.join(' ')}`);
  const result = spawnSync(command, commandArgs, { cwd, stdio: 'inherit' });
  if (result.status !== 0) {
    failures.push(label);
    console.error(`FAIL ${label}（退出码 ${result.status ?? result.signal}）`);
    return false;
  }
  return true;
}

/** `--check`：只做静态接线校验，不触发编译/打包。 */
function check() {
  const required = [
    'scripts/release-meta.mjs',
    'scripts/verify-portable.mjs',
    'scripts/package.mjs',
    'scripts/package-installer.ps1',
    'scripts/installer.nsi',
    'scripts/check-rune-installer.mjs',
    'scripts/rune-sbom.mjs',
    'scripts/upload-release.mjs',
    'scripts/fetch-rune-snapshot.sh',
  ];
  for (const file of required) {
    if (!existsSync(join(APP, file))) fail(`缺少 ${file}`);
  }
  for (const file of required.filter((file) => file.endsWith('.mjs'))) {
    const result = spawnSync(process.execPath, ['--check', join(APP, file)], {
      encoding: 'utf8',
    });
    if (result.status !== 0) fail(`${file} 语法错误：${(result.stderr ?? '').trim()}`);
  }
  // 发版文档必须写清 --locked、快照指纹与上传作业，防止文档漂移。
  const processDoc = readFileSync(join(ROOT, 'prd/rune-migration/04-release-process.md'), 'utf8');
  for (const anchor of [
    '--locked',
    'rune-snapshot-sha256',
    'upload-release.mjs',
    'verify-portable.mjs',
    'package-installer.ps1',
    'Rune-Setup.exe',
    'installerMb',
    'fetch-rune-snapshot.sh',
  ]) {
    if (!processDoc.includes(anchor)) fail(`04-release-process.md 缺少发版口径：${anchor}`);
  }
  const workflow = readFileSync(join(ROOT, '.github/workflows/rune-compile.yml'), 'utf8');
  for (const anchor of [
    'verify-portable.mjs',
    'package-installer.ps1',
    'Rune-Setup.exe',
    'upload-release.mjs',
    'contents: write',
    'fetch-rune-snapshot.sh',
  ]) {
    if (!workflow.includes(anchor)) fail(`rune-compile.yml 缺少发版接线：${anchor}`);
  }
  // 静态对齐门禁本身也跑一遍（版本/工具/快捷键/发版接线/双语/能力台账）。
  run(
    'rune parity (static)',
    process.execPath,
    [join(ROOT, 'scripts/check-rune-parity.mjs'), '--release'],
    ROOT,
  );
  run(
    'rune bilingual sweep',
    process.execPath,
    [join(ROOT, 'scripts/check-rune-i18n.mjs')],
    ROOT,
  );
  run(
    'rune capability ledger',
    process.execPath,
    [join(ROOT, 'scripts/check-rune-ledger.mjs')],
    ROOT,
  );
  report();
  console.log('\nrelease --check: 静态接线通过（未编译）');
}

function fail(message) {
  failures.push(message);
  console.error(`FAIL ${message}`);
}

function report() {
  if (failures.length > 0) {
    console.error(`\n${failures.length} 项失败：\n- ${failures.join('\n- ')}`);
    process.exit(1);
  }
}

function manifest(assets) {
  const meta = collectReleaseMeta();
  const asset = (path) => {
    const buffer = readFileSync(path);
    return {
      name: path.slice(DIST.length + 1),
      bytes: buffer.length,
      sha256: createHash('sha256').update(buffer).digest('hex'),
    };
  };
  const payload = {
    name: 'Qraft Rune',
    version,
    tag: `v${version}`,
    builtAt: new Date().toISOString(),
    git: {
      commit: meta.commit,
      short: meta.short,
      dirty: meta.dirty,
      description: gitDescription(meta),
    },
    rustc: meta.rustc,
    runeSnapshotSha256: meta.snapshotSha256,
    assets: assets.map(asset),
  };
  const path = join(DIST, `rune-release-manifest-v${version}.json`);
  writeFileSync(path, `${JSON.stringify(payload, null, 2)}\n`);
  console.log(`\nmanifest: ${path}`);
  for (const item of payload.assets) {
    console.log(`  ${item.name}  ${(item.bytes / 1024 / 1024).toFixed(1)} MB  ${item.sha256}`);
  }
  console.log(
    '\n上传（人工执行，确认资产名与 Release 后再运行）：\n' +
      `  gh release upload v${version} ${payload.assets
        .map((item) => `dist/${item.name}`)
        .join(' ')} --clobber`,
  );
}

function full() {
  const meta = collectReleaseMeta();
  if (meta.dirty && !args.has('--allow-dirty')) {
    fail('工作区有未提交改动：先提交/合并再发版（本地演练可加 --allow-dirty）');
    report();
  }
  if (!run('quality gate (fmt/clippy/test)', 'bash', ['scripts/check.sh'])) return report();
  if (!skip('smoke')) {
    for (const round of ['1/2', '2/2']) {
      if (!run(`46-tool smoke ${round}`, 'cargo', ['test', '--', 'every_tool_opens_and_renders'])) {
        return report();
      }
    }
  }
  if (
    !run(
      'rune parity (release)',
      process.execPath,
      [join(ROOT, 'scripts/check-rune-parity.mjs'), '--release'],
      ROOT,
    )
  ) {
    return report();
  }
  if (!skip('audit')) {
    if (
      !run('cargo audit', 'cargo', [
        'audit',
        '--file',
        'Cargo.lock',
        '--ignore',
        'RUSTSEC-2026-0194',
        '--ignore',
        'RUSTSEC-2026-0195',
      ])
    ) {
      return report();
    }
  }
  if (
    !run('release build (--locked, no tooling)', 'cargo', [
      'build',
      '--release',
      '--locked',
      '--no-default-features',
    ])
  ) {
    return report();
  }
  if (!run('package portable', process.execPath, ['scripts/package.mjs'])) return report();
  if (
    !run('verify portable', process.execPath, ['scripts/verify-portable.mjs', '--require-clean'])
  ) {
    return report();
  }
  if (!skip('installer')) {
    // Tauri 自带的 makensis 在有 Tauri 开发环境的机器上自动命中；CI 显式传 -Makensis。
    if (
      !run('package installer', 'powershell', [
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-File',
        'scripts/package-installer.ps1',
        '-Arch',
        'Amd64',
      ])
    ) {
      return report();
    }
    const installerPath = join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Setup.exe`);
    // 安装器体积预算：与 GPUI 同档 24MB；超预算直接失败，防止回退随 Release 发出。
    const installerMb = existsSync(installerPath) ? statSync(installerPath).size / 1_000_000 : 0;
    if (installerMb === 0) {
      fail(`安装器缺失或为空：${installerPath}`);
      return report();
    }
    if (installerMb > 24) {
      fail(`安装器 ${installerMb.toFixed(1)}MB 超出 installerMb 预算 24MB`);
      return report();
    }
    console.log(`installer: ${installerMb.toFixed(1)} MB（预算 24MB）`);
  }
  const assets = [
    join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Portable.zip`),
    join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Portable.zip.sha256`),
    join(DIST, 'qraft-rune-sbom.cdx.json'),
  ];
  if (!skip('installer')) {
    assets.push(
      join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Setup.exe`),
      join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Setup.exe.sha256`),
    );
  }
  manifest(assets);
  report();
  console.log(
    '\nrelease: 全部步骤通过；下一步按 docs/release-checklist.md §8 解压启动冒烟并上传。',
  );
}

if (args.has('--check')) {
  check();
} else {
  full();
}
