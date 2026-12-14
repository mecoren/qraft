#!/usr/bin/env node
/**
 * GPUI 发布预算门禁。
 *
 * 体积（exe / 便携 zip）与运行时指标（启动 / RSS / 空闲 CPU）统一从
 * `scripts/gpui-budgets.json` 读取；任一已提供的指标超预算即退出 1。
 *
 * 用法：
 *   node scripts/check-gpui-budgets.mjs
 *   node scripts/check-gpui-budgets.mjs --exe apps/desktop-gpui/target/release/qraft-gpui.exe --zip dist/gpui-portable-v0.3.8.zip --strict
 *   node scripts/check-gpui-budgets.mjs --metrics dist/gpui-perf.json
 *
 * `--strict` 要求显式提供的文件/指标必须存在；未提供的检查跳过（本地开发友好）。
 */
import { existsSync, readFileSync, statSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);

function arg(name) {
  const index = args.indexOf(name);
  return index === -1 ? undefined : args[index + 1];
}
const strict = args.includes('--strict');
const budgetPath = resolve(root, 'scripts/gpui-budgets.json');
const budget = JSON.parse(readFileSync(budgetPath, 'utf8'));
const failures = [];
const checks = [];

function mb(path) {
  return statSync(path).size / 1_000_000;
}

function median(values) {
  const sorted = values.filter(Number.isFinite).sort((a, b) => a - b);
  if (sorted.length === 0) return undefined;
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0
    ? (sorted[middle - 1] + sorted[middle]) / 2
    : sorted[middle];
}

function check(name, actual, limit, unit) {
  if (actual === undefined) return;
  const ok = actual <= limit;
  checks.push({
    name,
    actual: `${actual.toFixed(2)}${unit}`,
    limit: `${limit}${unit}`,
    ok,
  });
  if (!ok) failures.push(`${name} ${actual.toFixed(2)}${unit} > ${limit}${unit}`);
}

if (!budget.budget || !budget.target) {
  throw new Error('gpui-budgets.json 缺少 budget / target');
}
for (const key of ['exeMb', 'zipMb', 'installerMb', 'startupMs', 'rssMb', 'idleCpuPct']) {
  if (typeof budget.budget[key] !== 'number' || budget.budget[key] <= 0) {
    throw new Error(`gpui-budgets.json budget.${key} 非法`);
  }
}

const exe = arg('--exe');
if (exe) {
  const path = resolve(root, exe);
  if (!existsSync(path)) {
    if (strict) failures.push(`缺少 exe：${exe}`);
  } else {
    check('exe', mb(path), budget.budget.exeMb, 'MB');
  }
} else if (strict) {
  failures.push('--strict 需要 --exe');
}

const zip = arg('--zip');
if (zip) {
  const path = resolve(root, zip);
  if (!existsSync(path)) {
    if (strict) failures.push(`缺少 zip：${zip}`);
  } else {
    check('zip', mb(path), budget.budget.zipMb, 'MB');
  }
} else if (strict) {
  failures.push('--strict 需要 --zip');
}

const installer = arg('--installer');
if (installer) {
  const path = resolve(root, installer);
  if (!existsSync(path)) {
    if (strict) failures.push(`缺少 installer：${installer}`);
  } else {
    check('installer', mb(path), budget.budget.installerMb, 'MB');
  }
}

const metricsPath = arg('--metrics');
if (metricsPath) {
  const path = resolve(root, metricsPath);
  if (!existsSync(path)) {
    if (strict) failures.push(`缺少 metrics：${metricsPath}`);
  } else {
    const metrics = JSON.parse(
      readFileSync(path, 'utf8').replace(/^\uFEFF/, ''),
    );
    const rounds = Array.isArray(metrics.rounds) ? metrics.rounds : [];
    const startup =
      metrics.medianFirstFrameMs ??
      metrics.firstFrameMs ??
      metrics.medianStartupMs ??
      metrics.startupMs ??
      median(rounds.map((round) => round.firstFrameMs ?? round.externalMs ?? round.startupMs));
    const rss =
      metrics.medianRssMb ?? metrics.rssMb ?? median(rounds.map((round) => round.rssMb));
    const cpu =
      metrics.medianIdleCpuPct ??
      metrics.idleCpuPct ??
      median(rounds.map((round) => round.idleCpuPct ?? round.idleCpu));
    check('startup', startup, budget.budget.startupMs, 'ms');
    check('rss', rss, budget.budget.rssMb, 'MB');
    check('idleCpu', cpu, budget.budget.idleCpuPct, '%');
  }
}

for (const item of checks) {
  console.log(
    `${item.ok ? '✓' : '✗'} ${item.name}: ${item.actual}（预算 ${item.limit}）`,
  );
}
console.log(
  `\n目标（非门禁）：exe ≤${budget.target.exeMb}MB · zip ≤${budget.target.zipMb}MB · ` +
    `installer ≤${budget.target.installerMb}MB · 启动 ≤${budget.target.startupMs}ms · ` +
    `RSS ≤${budget.target.rssMb}MB · 空闲 CPU ≤${budget.target.idleCpuPct}%`,
);
if (checks.length === 0) {
  console.log('未提供 --exe / --zip / --installer / --metrics，仅校验预算文件。');
}

if (failures.length > 0) {
  console.error(`\n预算超限：\n${failures.map((item) => `- ${item}`).join('\n')}`);
  process.exit(1);
}
console.log('\nGPUI 预算门禁：通过');
