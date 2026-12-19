#!/usr/bin/env node
/**
 * 把 `apps/desktop-tauri/src/styles/globals.css` 的主题块生成为 Rust 颜色常量。
 *
 * 只处理颜色 token（oklch / hex / rgb / hsl / var / transparent），跳过
 * `color-mix()`、阴影、渐变与字体栈；分层透明度 `--layer-*` 单独输出。
 *
 * 生成物：apps/desktop-gpui/src/theme/generated.rs
 *
 * 用法：
 *   node scripts/gen-gpui-theme.mjs
 *   node scripts/gen-gpui-theme.mjs --check
 */
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const CSS_PATH = resolve(ROOT, 'apps/desktop-tauri/src/styles/globals.css');
const OUT_PATH = resolve(ROOT, 'apps/desktop-gpui/src/theme/generated.rs');
const checkOnly = process.argv.includes('--check');

const PALETTES = [
  ['DEFAULT', ':root'],
  ['OBSIDIAN', 'obsidian'],
  ['DEEP_SEA', 'deep-sea'],
  ['TWILIGHT', 'twilight'],
  ['EMERALD_NIGHT', 'emerald-night'],
  ['DAYLIGHT', 'daylight'],
  ['CUSTOM', 'custom'],
];

const css = readFileSync(CSS_PATH, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** 收集 `selector { ... }` 块；只为 `:root` 与 `[data-palette='x']` 建索引。 */
function collectBlocks(source) {
  const blocks = new Map();
  const re = /([^{}]+)\{([^{}]*)\}/g;
  let match;
  while ((match = re.exec(source)) !== null) {
    // 选择器前可能残留上一条 at-rule（如 `@custom-variant ...;`），
    // 取最后一个 `;`/`}` 之后的片段才是当前块的选择器。
    const selector = match[1].split(/[;}]/).pop().trim();
    const body = match[2];
    for (const part of selector.split(',').map((s) => s.trim())) {
      const palette = /^\[data-palette=['"]([a-z-]+)['"]\]$/.exec(part);
      if (part === ':root') {
        blocks.set(':root', { ...(blocks.get(':root') ?? {}), ...parseDeclarations(body) });
      } else if (palette) {
        blocks.set(palette[1], { ...(blocks.get(palette[1]) ?? {}), ...parseDeclarations(body) });
      }
    }
  }
  return blocks;
}

function parseDeclarations(body) {
  const declarations = {};
  for (const part of body.split(';')) {
    const index = part.indexOf(':');
    if (index === -1) continue;
    const name = part.slice(0, index).trim();
    const value = part.slice(index + 1).trim();
    if (name.startsWith('--') && value) declarations[name.slice(2)] = value;
  }
  return declarations;
}

const blocks = collectBlocks(css);
const root = blocks.get(':root') ?? {};

function resolver(overrides) {
  const merged = { ...root, ...overrides };
  const resolveVar = (name) => {
    // 循环检测按「单次解析」隔离：`seen` 若跨 token 共享，会让先被别的
    // token 通过 var() 引用过的名字在后来的顶层解析里被误判成循环而丢弃
    // （历史 bug：`--kpi-accent: var(--primary)` 导致 primary 丢失）。
    const seen = new Set();
    const walk = (candidate) => {
      if (seen.has(candidate)) return null;
      seen.add(candidate);
      const value = merged[candidate];
      if (value === undefined) return null;
      const ref = /^var\(\s*--([a-z0-9-]+)\s*(?:,\s*(.*))?\)$/.exec(value);
      if (ref) {
        const resolved = walk(ref[1]);
        return resolved ?? (ref[2] ? parseColor(ref[2]) : null);
      }
      return parseColor(value);
    };
    return walk(name);
  };
  return { merged, resolveVar };
}

/** CSS 颜色 → { kind: 'oklch', l,c,h,a } | { kind:'rgba', value: 0xRRGGBBAA } | null */
function parseColor(raw) {
  const value = raw.trim();
  if (!value) return null;
  if (value === 'transparent') return { kind: 'rgba', value: 0x00000000 };

  const oklch = /^oklch\(\s*([\d.]+)\s*(?:,|\s)\s*([\d.]+)\s*(?:,|\s)\s*([\d.]+)(?:\s*\/\s*([\d.]+)(%?))?\s*\)$/i.exec(
    value,
  );
  if (oklch) {
    const alpha = oklch[4] === undefined ? 1 : Number(oklch[4]) / (oklch[5] === '%' ? 100 : 1);
    return {
      kind: 'oklch',
      l: Number(oklch[1]),
      c: Number(oklch[2]),
      h: Number(oklch[3]),
      a: alpha,
    };
  }

  const hex = /^#([0-9a-f]{3,8})$/i.exec(value);
  if (hex) {
    let digits = hex[1];
    if (digits.length === 3) digits = [...digits].map((d) => d + d).join('');
    if (digits.length === 4) digits = [...digits].map((d) => d + d).join('');
    if (digits.length === 6) digits += 'ff';
    if (digits.length === 8) return { kind: 'rgba', value: Number.parseInt(digits, 16) >>> 0 };
    return null;
  }

  const rgb = /^rgba?\(\s*([\d.]+)\s*(?:,|\s)\s*([\d.]+)\s*(?:,|\s)\s*([\d.]+)(?:\s*[,/]\s*([\d.]+)(%?))?\s*\)$/i.exec(
    value,
  );
  if (rgb) {
    const alpha = rgb[4] === undefined ? 1 : Number(rgb[4]) / (rgb[5] === '%' ? 100 : 1);
    const [r, g, b] = [rgb[1], rgb[2], rgb[3]].map((n) => Math.round(Number(n)));
    const a = Math.round(alpha * 255);
    return { kind: 'rgba', value: (((r << 24) | (g << 16) | (b << 8) | a) >>> 0) };
  }

  const hsl = /^hsla?\(\s*([\d.]+)\s*(?:,|\s)\s*([\d.]+)%\s*(?:,|\s)\s*([\d.]+)%(?:\s*[,/]\s*([\d.]+)(%?))?\s*\)$/i.exec(
    value,
  );
  if (hsl) {
    const alpha = hsl[4] === undefined ? 1 : Number(hsl[4]) / (hsl[5] === '%' ? 100 : 1);
    const [r, g, b] = hslToRgb(Number(hsl[1]), Number(hsl[2]) / 100, Number(hsl[3]) / 100);
    return { kind: 'rgba', value: (((r << 24) | (g << 16) | (b << 8) | Math.round(alpha * 255)) >>> 0) };
  }

  return null;
}

function hslToRgb(h, s, l) {
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const hp = ((h % 360) + 360) % 360 / 60;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  const [r1, g1, b1] =
    hp < 1 ? [c, x, 0] : hp < 2 ? [x, c, 0] : hp < 3 ? [0, c, x] : hp < 4 ? [0, x, c] : hp < 5 ? [x, 0, c] : [c, 0, x];
  const m = l - c / 2;
  return [r1, g1, b1].map((v) => Math.round((v + m) * 255));
}

function rustFloat(value) {
  return Number.isInteger(value) ? `${value}.0` : String(value);
}

/** 0xRRGGBBAA → 带下划线的 Rust 字面量，避免 clippy::unreadable_literal。 */
function rustHex(value) {
  const digits = value.toString(16).padStart(8, '0');
  return `0x${digits.slice(0, 4)}_${digits.slice(4)}`;
}

function collectPalette(overrides) {
  const { merged, resolveVar } = resolver(overrides);
  const colors = [];
  const layers = [];
  for (const name of Object.keys(merged).sort()) {
    const value = merged[name];
    if (value.endsWith('%') && /^--?layer-/.test(`--${name}`)) {
      layers.push([name, Number(value.slice(0, -1)) / 100]);
      continue;
    }
    const color = resolveVar(name);
    if (!color) continue;
    colors.push([name, color]);
  }
  return { colors, layers };
}

const palettes = PALETTES.map(([constName, selector]) => ({
  constName,
  selector,
  ...collectPalette(selector === ':root' ? {} : (blocks.get(selector) ?? {})),
}));

const hash = createHash('sha256').update(css).digest('hex');

function generate() {
  const lines = [
    '// @generated by scripts/gen-gpui-theme.mjs — do not edit by hand.',
    `// source: apps/desktop-tauri/src/styles/globals.css · sha256: ${hash}`,
    '//',
    '// 颜色 token 只保留可静态解析的部分；color-mix()/阴影/字体在 Rust 侧派生。',
    '',
    '#[derive(Clone, Copy, Debug)]',
    'pub enum ColorSpec {',
    '    Oklch(f32, f32, f32, f32),',
    '    Rgba(u32),',
    '}',
    '',
  ];
  for (const palette of palettes) {
    lines.push('#[rustfmt::skip]');
    lines.push(
      `pub static ${palette.constName}: &[(&str, ColorSpec)] = &[`,
    );
    for (const [name, color] of palette.colors) {
      const value =
        color.kind === 'oklch'
          ? `ColorSpec::Oklch(${rustFloat(color.l)}, ${rustFloat(color.c)}, ${rustFloat(color.h)}, ${rustFloat(color.a)})`
          : `ColorSpec::Rgba(${rustHex(color.value)})`;
      lines.push(`    (${JSON.stringify(name)}, ${value}),`);
    }
    lines.push('];', '');
  }
  lines.push('/// 分层透明度：`--layer-base` / `--layer-content`。');
  for (const palette of palettes) {
    lines.push('#[rustfmt::skip]');
    lines.push(`pub static ${palette.constName}_LAYERS: &[(&str, f32)] = &[`);
    for (const [name, value] of palette.layers) {
      lines.push(`    (${JSON.stringify(name)}, ${rustFloat(value)}),`);
    }
    lines.push('];', '');
  }
  return lines.join('\n');
}

const content = generate();
if (checkOnly) {
  const current = existsSync(OUT_PATH) ? readFileSync(OUT_PATH, 'utf8') : '';
  if (current !== content) {
    console.error('生成物过期：apps/desktop-gpui/src/theme/generated.rs');
    process.exit(1);
  }
  console.log(`theme: ${palettes.length} palettes，生成物一致 ✓`);
} else {
  mkdirSync(dirname(OUT_PATH), { recursive: true });
  writeFileSync(OUT_PATH, content);
  const counts = palettes.map((p) => `${p.constName}=${p.colors.length}`).join(' ');
  console.log(`theme: ${palettes.length} palettes（${counts}），已写入`);
}
