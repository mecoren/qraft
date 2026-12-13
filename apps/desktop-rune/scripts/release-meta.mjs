#!/usr/bin/env node
/**
 * 发版元数据采集：git HEAD、工作区脏标记、rustc 版本、rune-dev 快照指纹。
 *
 * 打包（package.mjs）与 SBOM（rune-sbom.mjs）共用同一份口径，避免 VERSION.txt
 * 与 SBOM 各写一套。快照指纹取 rune-dev/Cargo.lock 的 SHA-256：rune 框架尚未
 * 发布 crates.io，仓库同级目录的 rune-dev 快照不是 git 仓库，没有 commit 可读，
 * 但 lock 文件能唯一定位依赖树。打包与复验必须调用 requireSnapshot：缺失时
 * `missing` 不是可发布的元数据，不能静默写进 VERSION.txt/SBOM。
 *
 * 用法：
 *   import { collectReleaseMeta } from './release-meta.mjs';
 */
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const APP = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = resolve(APP, '../..');
const RUNE_DEV = resolve(ROOT, '..', 'rune-dev');

/** 读取子进程标准输出；失败/缺失时返回空串，由调用方决定是否致命。 */
function stdout(command, args, cwd) {
  const result = spawnSync(command, args, { cwd, encoding: 'utf8' });
  return result.status === 0 ? (result.stdout ?? '').trim() : '';
}

/**
 * 采集当前 checkout 的发版元数据。
 *
 * # Returns
 *
 * `{ commit, short, dirty, rustc, snapshotSha256, snapshotPresent }`：
 * commit 为 git HEAD（非 git 环境为 `unknown`），dirty 表示工作区有未提交改动，
 * snapshotSha256 是 rune-dev/Cargo.lock 的 SHA-256（缺失为 `missing`）。
 */
export function collectReleaseMeta() {
  const commit = stdout('git', ['rev-parse', 'HEAD'], ROOT) || 'unknown';
  const short = commit === 'unknown' ? 'unknown' : commit.slice(0, 7);
  const dirty = stdout('git', ['status', '--porcelain'], ROOT).length > 0;
  // rustc 从工具目录采集：`apps/desktop-rune/rust-toolchain.toml` 固定构建工具链，
  // 仓库根是 stable 别名会随环境漂移，导致 VERSION.txt 记录的编译器与实际构建不一致。
  const rustc = stdout('rustc', ['--version'], APP) || 'unknown';
  const snapshotLock = join(RUNE_DEV, 'Cargo.lock');
  const snapshotPresent = existsSync(snapshotLock);
  const snapshotSha256 = snapshotPresent
    ? createHash('sha256').update(readFileSync(snapshotLock)).digest('hex')
    : 'missing';
  return { commit, short, dirty, rustc, snapshotSha256, snapshotPresent };
}

/** 人类可读的 git 描述：`bdceb15` 或 `bdceb15 (dirty)`。 */
export function gitDescription(meta) {
  return meta.dirty ? `${meta.short} (dirty)` : meta.short;
}

/**
 * 断言 rune-dev 快照存在，返回原 meta 以便链式使用。
 *
 * # Throws
 *
 * 快照缺失（不在仓库同级目录）时抛错：此时无法生成或核验
 * `rune-snapshot-sha256`，继续打包会把 `missing` 写进发布资产。
 */
export function requireSnapshot(meta) {
  if (!meta.snapshotPresent) {
    throw new Error(
      `缺少 rune-dev 快照：期望 ${join(RUNE_DEV, 'Cargo.lock')}；无法生成或核验快照指纹`,
    );
  }
  return meta;
}
