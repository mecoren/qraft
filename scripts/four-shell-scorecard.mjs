#!/usr/bin/env node
/**
 * Qraft 四壳（Tauri / GPUI / Rune / NSH）100 分制评分汇总（P3 自动化）。
 *
 * 评分快照与 `docs/performance-baseline.md`、各壳验收文档保持同源；本脚本只做
 * 可复算的加权，不重新打分。所有能力项权重合计必须为 100，分项原始分必须在 1–10。
 *
 * 原始分口径：2026-12-20 四壳复评 + Rune 第 52 轮（U1 主题/字体 6/6 要件）更新。
 *
 * 用法：
 *   node scripts/four-shell-scorecard.mjs
 *   node scripts/four-shell-scorecard.mjs --json
 *   node scripts/four-shell-scorecard.mjs --out dist/four-shell-scorecard.md
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SHELLS = ['Tauri', 'GPUI', 'Rune', 'NSH'];
const DIMENSIONS = [
  { id: 'UI', name: 'UI 表现力', weight: 30 },
  { id: 'F', name: '功能覆盖', weight: 40 },
  { id: 'P', name: '运行时性能', weight: 30 },
];
const ITEMS = [
  { dim: 'UI', id: 'U1', name: '主题与视觉定制', weight: 4, scores: [10, 5.5, 10, 10] },
  { dim: 'UI', id: 'U2', name: '壳层与信息架构', weight: 6, scores: [10, 10, 10, 8.5] },
  { dim: 'UI', id: 'U3', name: '富内容渲染', weight: 7, scores: [10, 7, 7, 8.5] },
  { dim: 'UI', id: 'U4', name: '编辑器体验', weight: 7, scores: [10, 8.5, 7, 7] },
  { dim: 'UI', id: 'U5', name: '可访问性', weight: 3, scores: [7, 4, 4, 5.5] },
  { dim: 'UI', id: 'U6', name: '视觉证据工程', weight: 3, scores: [5.5, 10, 10, 5.5] },
  { dim: 'F', id: 'F1', name: '目录覆盖', weight: 5, scores: [10, 10, 10, 10] },
  { dim: 'F', id: 'F2', name: '能力深度', weight: 10, scores: [10, 8.5, 8.5, 7] },
  { dim: 'F', id: 'F3', name: '文件/文档工作流', weight: 9, scores: [10, 8.5, 8.5, 8.5] },
  { dim: 'F', id: 'F4', name: '系统集成', weight: 6, scores: [8.5, 8.5, 8.5, 7] },
  { dim: 'F', id: 'F5', name: '持久化与数据契约', weight: 4, scores: [10, 10, 8.5, 10] },
  { dim: 'F', id: 'F6', name: '双语 i18n', weight: 3, scores: [10, 8.5, 8.5, 10] },
  { dim: 'F', id: 'F7', name: '发行闭环', weight: 3, scores: [10, 8.5, 8.5, 7] },
  { dim: 'P', id: 'P1', name: '冷启动/首帧', weight: 7, scores: [9, 4, 10, 6] },
  { dim: 'P', id: 'P2', name: '空闲内存', weight: 6, scores: [2, 10, 10, 9] },
  { dim: 'P', id: 'P3', name: '空闲 CPU', weight: 4, scores: [6, 7, 10, 10] },
  { dim: 'P', id: 'P4', name: '包体与平台', weight: 5, scores: [10, 9, 4, 3] },
  { dim: 'P', id: 'P5', name: '工具执行路径', weight: 5, scores: [8.5, 9, 9, 8] },
  { dim: 'P', id: 'P6', name: '重负载/长会话', weight: 3, scores: [8.5, 10, 10, 8.5] },
];

function validate() {
  const weightSum = ITEMS.reduce((sum, item) => sum + item.weight, 0);
  if (weightSum !== 100) throw new Error(`权重合计必须为 100，当前 ${weightSum}`);
  for (const dim of DIMENSIONS) {
    const dimWeight = ITEMS.filter((item) => item.dim === dim.id).reduce(
      (sum, item) => sum + item.weight,
      0,
    );
    if (dimWeight !== dim.weight) {
      throw new Error(`${dim.name} 权重合计应为 ${dim.weight}，当前 ${dimWeight}`);
    }
  }
  for (const item of ITEMS) {
    if (item.weight <= 0) throw new Error(`${item.id} 权重非法`);
    if (item.scores.length !== SHELLS.length) throw new Error(`${item.id} 分数列数不匹配`);
    for (const score of item.scores) {
      if (!(score >= 1 && score <= 10)) throw new Error(`${item.id} 分数越界：${score}`);
    }
  }
}

function weighted(score, weight) {
  return (score / 10) * weight;
}

function round(value) {
  return Math.round((value + Number.EPSILON) * 100) / 100;
}

function summarize() {
  validate();
  const dimensions = DIMENSIONS.map((dim) => {
    const items = ITEMS.filter((item) => item.dim === dim.id);
    const perShell = SHELLS.map((shell, index) => {
      const rawMean = items.reduce((sum, item) => sum + item.scores[index], 0) / items.length;
      const total = items.reduce((sum, item) => sum + weighted(item.scores[index], item.weight), 0);
      return { shell, rawMean: round(rawMean), weighted: round(total) };
    });
    return { ...dim, items: items.length, perShell };
  });
  const totals = SHELLS.map((shell, index) => ({
    shell,
    score: round(ITEMS.reduce((sum, item) => sum + weighted(item.scores[index], item.weight), 0)),
  }));
  return { generatedAt: new Date().toISOString(), items: ITEMS, dimensions, totals };
}

function markdown(data) {
  const cell = (index, item) => `${item.scores[index]}→${weighted(item.scores[index], item.weight).toFixed(2)}`;
  const itemRows = data.items
    .map(
      (item) =>
        `| ${item.dim} | ${item.id} ${item.name} | ${item.weight} | ${SHELLS.map((_, i) => cell(i, item)).join(' | ')} |`,
    )
    .join('\n');
  const dimRows = data.dimensions
    .map(
      (dim) =>
        `| ${dim.name}（${dim.weight}%） | ${dim.items} 项 | ${dim.perShell
          .map((entry) => `${entry.rawMean.toFixed(2)} / ${entry.weighted.toFixed(2)}`)
          .join(' | ')} |`,
    )
    .join('\n');
  const totalRow = data.totals.map((entry) => `${entry.shell} **${entry.score.toFixed(2)}**`).join(' · ');
  return `# Qraft 四壳评分汇总

> 生成：${data.generatedAt}。单元格为「原始分→折算分」；折算 = 原始分 ÷ 10 × 权重。

| 维度 | 指标 | 权重 | ${SHELLS.join(' | ')} |
| --- | --- | ---: | --- | --- | --- | --- |
${itemRows}

## 维度汇总

| 维度 | 项数 | ${SHELLS.join(' | ')} |
| --- | ---: | --- | --- | --- | --- |
${dimRows}

## 100 分制总分

${totalRow}
`;
}

const args = process.argv.slice(2);
const jsonMode = args.includes('--json');
const outIndex = args.indexOf('--out');
const outPath = outIndex === -1 ? undefined : resolve(ROOT, args[outIndex + 1]);
const data = summarize();

if (jsonMode) {
  process.stdout.write(`${JSON.stringify(data, null, 2)}\n`);
} else {
  const text = markdown(data);
  if (outPath) {
    mkdirSync(dirname(outPath), { recursive: true });
    writeFileSync(outPath, text, 'utf8');
    process.stdout.write(`评分汇总 → ${outPath}\n`);
  } else {
    process.stdout.write(text);
  }
}
