#!/usr/bin/env node
/**
 * 把 rune 便携包上传到 tag 对应的 GitHub Release（CI 自托管 runner 调用）。
 *
 * release.yml 的 Tauri 构建矩阵可能还在跑，Release 尚未创建，因此这里先按 tag
 * 轮询 Release（默认最多 45 分钟），再逐个资产「先删同名、后上传」，幂等可重跑。
 * 走 GitHub REST：元数据 api.github.com，资产上传 uploads.github.com（gh api
 * 不支持该域名）。
 *
 * 用法：
 *   GITHUB_TOKEN=... GITHUB_REPOSITORY=owner/repo GITHUB_REF_NAME=v0.3.8 \
 *     node scripts/upload-release.mjs [--wait-minutes 45] [--dry-run]
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '../..');
const DIST = join(ROOT, 'dist');
const version = JSON.parse(readFileSync(join(ROOT, 'apps/desktop-tauri/package.json'), 'utf8')).version;
const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(name);
  return index === -1 ? fallback : Number(args[index + 1]);
};

const dryRun = args.includes('--dry-run');
const token = process.env.GITHUB_TOKEN ?? '';
const repo = process.env.GITHUB_REPOSITORY ?? '';
const tag = process.env.GITHUB_REF_NAME ?? `v${version}`;
const waitMinutes = option('--wait-minutes', 45);
const api = 'https://api.github.com';
const uploads = 'https://uploads.github.com';

const assets = [
  join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Portable.zip`),
  join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Portable.zip.sha256`),
  join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Setup.exe`),
  join(DIST, `Qraft-${version}-Windows-Amd64-Rune-Setup.exe.sha256`),
  join(DIST, 'qraft-rune-sbom.cdx.json'),
];

function fail(message) {
  console.error(`FAIL ${message}`);
  process.exit(1);
}

if (!dryRun && (!token || !repo)) {
  fail('需要 GITHUB_TOKEN 与 GITHUB_REPOSITORY（或使用 --dry-run）');
}
if (!tag.startsWith(`v${version}`)) {
  fail(`tag ${tag} 与 package.json 版本 ${version} 不一致`);
}
for (const asset of assets) {
  if (!existsSync(asset)) fail(`缺少资产：${asset}（先运行 node scripts/package.mjs）`);
  if (statSync(asset).size === 0) fail(`资产为空：${asset}`);
}

const headers = {
  Authorization: `Bearer ${token}`,
  Accept: 'application/vnd.github+json',
  'X-GitHub-Api-Version': '2022-11-28',
  'User-Agent': 'qraft-rune-release',
};

const sleep = (ms) => new Promise((resolvePromise) => setTimeout(resolvePromise, ms));

/** 分页列出 Releases，按 tag_name 精确匹配（draft 也能命中）。 */
async function findRelease() {
  if (dryRun) return { id: 0, assets: [] };
  for (let page = 1; page <= 10; page += 1) {
    const response = await fetch(`${api}/repos/${repo}/releases?per_page=100&page=${page}`, {
      headers,
    });
    if (!response.ok) {
      if (response.status === 404) return null;
      throw new Error(`list releases failed: ${response.status} ${await response.text()}`);
    }
    const releases = await response.json();
    if (!Array.isArray(releases) || releases.length === 0) return null;
    const match = releases.find((release) => release.tag_name === tag);
    if (match) return match;
  }
  return null;
}

async function deleteExisting(releaseId, name) {
  const response = await fetch(`${api}/repos/${repo}/releases/${releaseId}/assets`, {
    headers,
  });
  if (!response.ok) throw new Error(`list assets failed: ${response.status}`);
  const existing = await response.json();
  const match = existing.find((asset) => asset.name === name);
  if (!match) return;
  const deleted = await fetch(`${api}/repos/${repo}/releases/assets/${match.id}`, {
    method: 'DELETE',
    headers,
  });
  if (!deleted.ok && deleted.status !== 404) {
    throw new Error(`delete ${name} failed: ${deleted.status}`);
  }
  console.log(`removed old: ${name}`);
}

async function upload(releaseId, path) {
  const name = path.slice(DIST.length + 1);
  const body = readFileSync(path);
  const digest = createHash('sha256').update(body).digest('hex');
  if (dryRun) {
    console.log(`DRY  upload ${name} ${(body.length / 1024 / 1024).toFixed(1)} MB ${digest}`);
    return;
  }
  await deleteExisting(releaseId, name);
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    const response = await fetch(
      `${uploads}/repos/${repo}/releases/${releaseId}/assets?name=${encodeURIComponent(name)}`,
      { method: 'POST', headers: { ...headers, 'Content-Type': 'application/octet-stream' }, body },
    );
    if (response.ok) {
      console.log(`uploaded: ${name} ${(body.length / 1024 / 1024).toFixed(1)} MB ${digest}`);
      return;
    }
    const detail = await response.text();
    if (attempt === 3) throw new Error(`upload ${name} failed: ${response.status} ${detail}`);
    console.warn(`upload ${name} attempt ${attempt} failed: ${response.status}; retrying`);
    await sleep(3000 * attempt);
  }
}

async function main() {
  if (dryRun) {
    console.log(`DRY  tag ${tag} · ${assets.length} assets · wait ${waitMinutes} min`);
    for (const asset of assets) await upload(0, asset);
    return;
  }

  const deadline = Date.now() + waitMinutes * 60_000;
  let release = null;
  while (!release) {
    release = await findRelease();
    if (release) break;
    if (Date.now() > deadline) {
      fail(
        `等待 ${waitMinutes} 分钟仍未找到 tag ${tag} 的 Release；确认 Tauri 发布作业已创建 Release`,
      );
    }
    console.log(`release ${tag} 尚未创建，20s 后重试…`);
    await sleep(20_000);
  }
  console.log(`release id: ${release.id}`);
  for (const asset of assets) await upload(release.id, asset);
  console.log(`done: ${tag} 资产已上传（${assets.length} 个）`);
}

main().catch((error) => fail(error.stack ?? String(error)));
