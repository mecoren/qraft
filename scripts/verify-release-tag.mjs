#!/usr/bin/env node
/**
 * 发版 tag 前置校验：tag ↔ 7 处版本来源 ↔ 双更新日志 ↔ main 分支。
 *
 * 用法：
 *   node scripts/verify-release-tag.mjs v0.3.8
 *   node scripts/verify-release-tag.mjs v0.3.8 --skip-git   # 无仓库/浅克隆环境
 *
 * release.yml 的 audit job 在 tag 触发时调用；check-gpui-parity 以 `--skip-git`
 * 复用同一套版本与日志契约，避免两处口径漂移。
 */
import { existsSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

function read(path) {
  const absolute = resolve(ROOT, path);
  if (!existsSync(absolute)) throw new Error(`缺少文件：${path}`);
  return readFileSync(absolute, 'utf8');
}

/** 从 Cargo.toml 取指定 section 的 version 字段。 */
function cargoVersion(path, section) {
  const source = read(path);
  const start = source.indexOf(`[${section}]`);
  if (start === -1) throw new Error(`${path} 缺少 [${section}]`);
  const next = source.indexOf('\n[', start + 1);
  const block = source.slice(start, next === -1 ? undefined : next);
  const match = block.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) throw new Error(`${path} 缺少 version`);
  return match[1];
}

function git(args) {
  return spawnSync('git', args, { cwd: ROOT, encoding: 'utf8' });
}

const args = process.argv.slice(2);
const skipGit = args.includes('--skip-git');
const tag = args.find((arg) => !arg.startsWith('--'));

if (!tag) {
  console.error('用法：node scripts/verify-release-tag.mjs vX.Y.Z [--skip-git]');
  process.exit(1);
}

const tagMatch = tag.match(/^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/);
if (!tagMatch) {
  console.error(`✗ tag 格式非法：${tag}（期望 vX.Y.Z）`);
  process.exit(1);
}
const version = tagMatch[1];

const versions = {
  'apps/desktop-tauri/package.json': JSON.parse(read('apps/desktop-tauri/package.json')).version,
  'apps/desktop-tauri/src-tauri/tauri.conf.json': JSON.parse(
    read('apps/desktop-tauri/src-tauri/tauri.conf.json'),
  ).version,
  'Cargo.toml [workspace.package]': cargoVersion('Cargo.toml', 'workspace.package'),
  'apps/desktop-tauri/src-tauri/Cargo.toml': cargoVersion(
    'apps/desktop-tauri/src-tauri/Cargo.toml',
    'package',
  ),
  'apps/desktop-gpui/Cargo.toml': cargoVersion('apps/desktop-gpui/Cargo.toml', 'package'),
  'apps/desktop-rune/Cargo.toml': cargoVersion('apps/desktop-rune/Cargo.toml', 'package'),
  'apps/desktop-nsh/nsh.json': JSON.parse(read('apps/desktop-nsh/nsh.json')).version,
};

const mismatched = Object.entries(versions).filter(([, value]) => value !== version);
if (mismatched.length > 0) {
  console.error(`✗ tag ${tag} 与版本来源不一致：`);
  for (const [path, value] of mismatched) console.error(`  ${path}=${value}（期望 ${version}）`);
  process.exit(1);
}

if (!read('CHANGELOG.md').includes(`## [${version}]`)) {
  console.error(`✗ CHANGELOG.md 缺少 [${version}] 段`);
  process.exit(1);
}

if (!read('apps/desktop-tauri/src/lib/changelog.ts').includes(`version: '${version}'`)) {
  console.error(`✗ apps/desktop-tauri/src/lib/changelog.ts 缺少 ${version} 条目`);
  process.exit(1);
}

// GPUI「关于 → 更新日志」来自生成物；版本或日期漂移说明没重跑
// `node scripts/gen-gpui-about.mjs`。
const about = read('apps/desktop-gpui/src/about/generated.rs');
const aboutStart = about.indexOf(`version: "${version}"`);
if (aboutStart === -1) {
  console.error(`✗ apps/desktop-gpui/src/about/generated.rs 缺少 ${version} 条目`);
  process.exit(1);
}
const changelogDate = read('CHANGELOG.md').match(
  new RegExp(`## \\[${version.replaceAll('.', '\\.')}\\] - (\\d{4}-\\d{2}-\\d{2})`),
);
if (!changelogDate) {
  console.error(`✗ CHANGELOG.md 的 [${version}] 段缺少日期`);
  process.exit(1);
}
if (!about.slice(aboutStart, aboutStart + 200).includes(`date: "${changelogDate[1]}"`)) {
  console.error(
    `✗ GPUI About 的 ${version} 日期与 CHANGELOG 不一致（期望 ${changelogDate[1]}），请重跑 gen-gpui-about`,
  );
  process.exit(1);
}

if (!skipGit) {
  const commit = git(['rev-parse', `refs/tags/${tag}^{commit}`]);
  if (commit.status !== 0) {
    console.error(`✗ 本地不存在 tag ${tag}（CI 请使用 fetch-depth: 0）`);
    process.exit(1);
  }

  const main = git(['rev-parse', '--verify', 'origin/main']);
  if (main.status !== 0) {
    console.error('✗ 缺少 origin/main，请先 git fetch origin main');
    process.exit(1);
  }

  const ancestor = git([
    'merge-base',
    '--is-ancestor',
    commit.stdout.trim(),
    main.stdout.trim(),
  ]);
  if (ancestor.status !== 0) {
    console.error(`✗ tag ${tag} 不在 origin/main 上`);
    process.exit(1);
  }
}

console.log(
  `✓ ${tag}：7 处版本一致，双更新日志齐全${skipGit ? '' : '，tag 在 origin/main'}`,
);
