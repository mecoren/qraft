#!/usr/bin/env node
/**
 * 四壳独立审计评分复算器（2026-12-22 核验版）。
 *
 * 只维护权重与原始分，维度折算、原始均分与 100 分制总分全部由本脚本计算并校验：
 * - 19 项权重合计 = 100，维度权重 UI 30 / 功能 40 / 性能 30；
 * - 原始分范围 1–10，允许 0.5 步进；
 * - 默认输出 Markdown 汇总表，`--json` 输出结构化结果。
 *
 * 用法：
 *   node scripts/four-shell-audit-check.mjs
 *   node scripts/four-shell-audit-check.mjs --json
 */
const SHELLS = ['Tauri', 'GPUI', 'Rune', 'NSH'];
const DIMENSIONS = [
  { id: 'UI', name: 'UI 表现力', weight: 30, items: 6 },
  { id: 'F', name: '功能覆盖', weight: 40, items: 7 },
  { id: 'P', name: '运行时性能', weight: 30, items: 6 },
];
const ITEMS = [
  { id: 'U1', dim: 'UI', name: '主题与视觉定制', weight: 4, scores: [10, 6, 10, 8.5] },
  { id: 'U2', dim: 'UI', name: '壳层与信息架构', weight: 6, scores: [10, 10, 10, 8.5] },
  { id: 'U3', dim: 'UI', name: '富内容渲染', weight: 7, scores: [10, 7, 8, 8.5] },
  { id: 'U4', dim: 'UI', name: '编辑器体验', weight: 7, scores: [10, 8.5, 7.5, 7.5] },
  { id: 'U5', dim: 'UI', name: '可访问性与输入', weight: 3, scores: [7, 4, 4.5, 5.5] },
  { id: 'U6', dim: 'UI', name: '视觉/交互保真证据', weight: 3, scores: [5.5, 10, 10, 5.5] },
  { id: 'F1', dim: 'F', name: '工具注册/目录一致', weight: 5, scores: [10, 10, 10, 10] },
  { id: 'F2', dim: 'F', name: '工具能力深度', weight: 10, scores: [10, 8, 8.5, 7.5] },
  { id: 'F3', dim: 'F', name: '文件/文档工作流', weight: 9, scores: [10, 8.5, 8.5, 8.5] },
  { id: 'F4', dim: 'F', name: '系统集成', weight: 6, scores: [9.5, 8, 8, 7] },
  { id: 'F5', dim: 'F', name: '持久化与数据契约', weight: 4, scores: [10, 8, 8.5, 8] },
  { id: 'F6', dim: 'F', name: '双语 i18n', weight: 3, scores: [10, 8.5, 8.5, 10] },
  { id: 'F7', dim: 'F', name: '发行闭环', weight: 3, scores: [10, 7.5, 8.5, 7] },
  { id: 'P1', dim: 'P', name: '冷启动/首帧', weight: 7, scores: [9, 6, 10, 6] },
  { id: 'P2', dim: 'P', name: '空闲内存', weight: 6, scores: [2, 9, 10, 9] },
  { id: 'P3', dim: 'P', name: '空闲 CPU', weight: 4, scores: [6, 9, 10, 10] },
  { id: 'P4', dim: 'P', name: '包体与平台', weight: 5, scores: [10, 8, 4.5, 4] },
  { id: 'P5', dim: 'P', name: '工具执行路径', weight: 5, scores: [8.5, 9.5, 9, 8] },
  { id: 'P6', dim: 'P', name: '重负载/长会话', weight: 3, scores: [8, 9.5, 10, 8.5] },
];

const round = (value) => Math.round((value + Number.EPSILON) * 100) / 100;
const weighted = (score, weight) => (score / 10) * weight;

function validate() {
  const weightSum = ITEMS.reduce((sum, item) => sum + item.weight, 0);
  if (weightSum !== 100) throw new Error(`权重合计必须为 100，当前 ${weightSum}`);
  for (const dim of DIMENSIONS) {
    const items = ITEMS.filter((item) => item.dim === dim.id);
    if (items.length !== dim.items) throw new Error(`${dim.id} 分项数应为 ${dim.items}`);
    const dimWeight = items.reduce((sum, item) => sum + item.weight, 0);
    if (dimWeight !== dim.weight) throw new Error(`${dim.id} 权重应为 ${dim.weight}，当前 ${dimWeight}`);
  }
  if (new Set(ITEMS.map((item) => item.id)).size !== ITEMS.length) throw new Error('分项 id 重复');
  for (const item of ITEMS) {
    if (item.scores.length !== SHELLS.length) throw new Error(`${item.id} 分数列数不匹配`);
    for (const score of item.scores) {
      if (!(score >= 1 && score <= 10)) throw new Error(`${item.id} 分数越界：${score}`);
      if (Math.abs(score * 2 - Math.round(score * 2)) > 1e-9) {
        throw new Error(`${item.id} 必须 0.5 步进：${score}`);
      }
    }
  }
}

function summarize() {
  validate();
  const items = ITEMS.map((item) => ({
    ...item,
    weighted: item.scores.map((score) => round(weighted(score, item.weight))),
  }));
  const dimensions = DIMENSIONS.map((dim) => {
    const dimItems = items.filter((item) => item.dim === dim.id);
    return {
      ...dim,
      perShell: SHELLS.map((shell, index) => ({
        shell,
        rawMean: round(dimItems.reduce((sum, item) => sum + item.scores[index], 0) / dimItems.length),
        weighted: round(dimItems.reduce((sum, item) => sum + weighted(item.scores[index], item.weight), 0)),
      })),
    };
  });
  const totals = SHELLS.map((shell, index) => ({
    shell,
    score: round(ITEMS.reduce((sum, item) => sum + weighted(item.scores[index], item.weight), 0)),
  }));
  return { shells: SHELLS, dimensions, items, totals };
}

const data = summarize();
if (process.argv.includes('--json')) {
  process.stdout.write(`${JSON.stringify(data, null, 2)}\n`);
} else {
  const header = `| 维度（权重） | 指标 | ${SHELLS.join(' | ')} |`;
  const divider = `| --- | --- | ${SHELLS.map(() => '---').join(' | ')} |`;
  const rows = data.dimensions.map(
    (dim) =>
      `| ${dim.name}（${dim.weight}%） | ${dim.items} 项原始均分 / 折算 | ${dim.perShell
        .map((entry) => `${entry.rawMean.toFixed(2)} / ${entry.weighted.toFixed(2)}`)
        .join(' | ')} |`,
  );
  const totals = `| **100 分制总分** | 加权求和 | ${data.totals
    .map((entry) => `**${entry.score.toFixed(2)}**`)
    .join(' | ')} |`;
  process.stdout.write(`${[header, divider, ...rows, totals].join('\n')}\n`);
  process.stdout.write(`\n分项原始分→折算分：\n`);
  for (const item of data.items) {
    process.stdout.write(
      `${item.id} ${item.name} (${item.weight}%): ${item.scores
        .map((score, index) => `${SHELLS[index]} ${score}→${item.weighted[index].toFixed(2)}`)
        .join(' · ')}\n`,
    );
  }
}
