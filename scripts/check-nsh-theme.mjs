#!/usr/bin/env node
/**
 * NSH 主题生成物与 WCAG 对比度门禁（第 61 轮 U1）。
 *
 * 校验 `apps/desktop-nsh/src/palettes.ts` 与 `src/theme.ts`：
 *   - ≥7 套预设色板（唯一 id、亮/暗 mode、完整语义 token）；
 *   - 每套色板正文 ≥7:1、次文本 ≥4.5:1、主按钮前景 ≥4.5:1、状态色 ≥3:1、焦点环 ≥3:1；
 *   - 主题运行时包含 System 自动档（亮 Daylight / 暗 Obsidian）、自定义强调色实时覆盖、
 *     焦点环 / 主按钮前景按对比度自适应。
 *
 * 用法：node scripts/check-nsh-theme.mjs
 */
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PALETTES = 'apps/desktop-nsh/src/palettes.ts';
const THEME = 'apps/desktop-nsh/src/theme.ts';

const REQUIRED_TOKENS = [
  'background',
  'foreground',
  'card',
  'card-foreground',
  'popover',
  'popover-foreground',
  'primary',
  'primary-foreground',
  'secondary',
  'secondary-foreground',
  'muted',
  'muted-foreground',
  'accent',
  'accent-foreground',
  'border',
  'input',
  'ring',
  'destructive',
  'destructive-foreground',
  'warning',
  'success',
  'sidebar',
  'sidebar-foreground',
  'sidebar-primary',
  'sidebar-primary-foreground',
  'sidebar-accent',
  'sidebar-accent-foreground',
  'sidebar-border',
  'sidebar-ring',
  'ink-2',
  'ink-3',
  'surface-2',
  'accent-ink',
  'card-hover-border',
  'secondary-hover',
];

function parseColor(value) {
  const hex = String(value).trim().replace(/^#/, '');
  if (!/^[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(hex)) return null;
  return {
    r: parseInt(hex.slice(0, 2), 16),
    g: parseInt(hex.slice(2, 4), 16),
    b: parseInt(hex.slice(4, 6), 16),
  };
}

function luminance(color) {
  const channel = (value) => {
    const s = value / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b);
}

function contrast(first, second) {
  const a = parseColor(first);
  const b = parseColor(second);
  if (!a || !b) return 1;
  const l1 = luminance(a);
  const l2 = luminance(b);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

function parsePresets(source) {
  const presets = [];
  const blocks = source.split(/\n\s*\{\s*\n\s*id:/).slice(1);
  for (const block of blocks) {
    const id = /^ "([^"]+)"/.exec(block)?.[1] ?? /^"([^"]+)"/.exec(block)?.[1];
    const mode = /mode:\s*"(dark|light)"/.exec(block)?.[1];
    const tokens = {};
    for (const match of block.matchAll(/^\s*"([a-z0-9-]+)":\s*"(#[0-9a-fA-F]+)",?$/gm)) {
      tokens[match[1]] = match[2];
    }
    if (id && mode) presets.push({ id, mode, tokens });
  }
  return presets;
}

const errors = [];
const err = (message) => errors.push(message);

const palettesSource = readFileSync(resolve(ROOT, PALETTES), 'utf8');
const themeSource = readFileSync(resolve(ROOT, THEME), 'utf8');
const presets = parsePresets(palettesSource);

if (presets.length < 7) {
  err(`预设色板 ${presets.length} 套，期望 ≥7 套`);
}
const ids = new Set();
for (const preset of presets) {
  if (ids.has(preset.id)) err(`色板 id 重复：${preset.id}`);
  ids.add(preset.id);
  if (!['dark', 'light'].includes(preset.mode)) err(`${preset.id} mode 非法：${preset.mode}`);
  for (const key of REQUIRED_TOKENS) {
    if (!preset.tokens[key]) err(`${preset.id} 缺少语义 token：${key}`);
  }
  const t = preset.tokens;
  if (!t.background || !t.foreground) continue;
  const checks = [
    ['正文', 'foreground', 'background', 7],
    ['次文本', 'muted-foreground', 'background', 4.5],
    ['主按钮前景', 'primary-foreground', 'primary', 4.5],
    ['紧急状态', 'destructive', 'background', 3],
    ['警告状态', 'warning', 'background', 3],
    ['成功状态', 'success', 'background', 3],
    ['焦点环', 'ring', 'background', 3],
  ];
  for (const [label, fg, bg, min] of checks) {
    if (!t[fg] || !t[bg]) continue;
    const ratio = contrast(t[fg], t[bg]);
    if (ratio + 1e-9 < min) {
      err(
        `${preset.id} ${label} ${fg}(${t[fg]}) / ${bg}(${t[bg]}) 对比度 ${ratio.toFixed(2)} < ${min}`,
      );
    }
  }
}

const themeChecks = [
  ['System 自动档（亮 Daylight / 暗 Obsidian）', /paletteId === "system"[\s\S]*dark \? "obsidian" : "daylight"/],
  ['自定义强调色实时覆盖', /export function accentTokens[\s\S]*customAccent/],
  ['焦点环对比度自适应', /export function accessibleFocusRing[\s\S]*contrastRatio\(mixed, background\) >= 3/],
  ['主按钮前景对比度自适应', /export function accessibleForeground[\s\S]*contrastRatio\(accent, light\) >= contrastRatio\(accent, dark\)/],
];
for (const [label, pattern] of themeChecks) {
  if (!pattern.test(themeSource)) err(`theme.ts 缺少：${label}`);
}
if (!/export function paletteTokens[\s\S]*paletteTokens\(palette, false, customAccent\)[\s\S]*paletteTokens\(palette, true, customAccent\)/.test(themeSource)) {
  err('applyThemeTokens 未分别下发 light / dark token');
}

if (errors.length > 0) {
  console.error(`nsh theme: ${errors.length} 项失败`);
  for (const message of errors) console.error(`  - ${message}`);
  process.exit(1);
}

console.log(
  `nsh theme: ${presets.length} 套预设（${presets.map((p) => `${p.id}/${p.mode}`).join(', ')}）· 语义 token ${REQUIRED_TOKENS.length} 项 · WCAG 对比度与 System/Custom 自适应通过`,
);
