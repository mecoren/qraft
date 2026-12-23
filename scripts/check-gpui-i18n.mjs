#!/usr/bin/env node
/**
 * desktop-gpui 双语缺失独立扫描（CI 静态门禁）。
 *
 * 与 `gen-gpui-i18n.mjs --check` 的生成物一致性校验互补：本脚本直接解析
 * 生成的双语表和壳内所有 `i18n::t*` 调用点，逐项检查：
 * 1. zh-CN / en-US 键集合一致、无空值、英文侧不混入中文；
 * 2. `i18n::t(lang, "key")` / `t_with` / `t_plural` 的静态键在生成表中存在；
 * 3. 动态键调用单独计数并在报告里给明细（不误报）。
 *
 * 用法：`node scripts/check-gpui-i18n.mjs`（退出码 0 = 通过，1 = 存在缺失）。
 */
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SRC = join(ROOT, 'apps/desktop-gpui/src');
const GENERATED = join(SRC, 'i18n/generated');
const CJK = /[\u3000-\u303f\u3400-\u4dbf\u4e00-\u9fff\uff00-\uffef]/;
/// 语言选择行本身展示双语名（Tauri 同契约），允许英文值包含中文标签。
const ALLOW_CJK_EN_KEYS = new Set(['settings.language_label']);
const errors = [];
const rel = (path) => relative(ROOT, path).split(String.fromCharCode(92)).join('/');
const lineAt = (text, index) => text.slice(0, index).split('\n').length;

function decodeRustString(raw) {
  let out = '';
  for (let index = 0; index < raw.length; index += 1) {
    const char = raw[index];
    if (char !== String.fromCharCode(92)) {
      out += char;
      continue;
    }
    const next = raw[++index] ?? '';
    switch (next) {
      case 'n':
        out += '\n';
        break;
      case 'r':
        out += '\r';
        break;
      case 't':
        out += '\t';
        break;
      case String.fromCharCode(92):
        out += String.fromCharCode(92);
        break;
      case '"':
        out += '"';
        break;
      case "'":
        out += "'";
        break;
      case '0':
        out += '\0';
        break;
      case 'u': {
        const match = /^\{([0-9a-fA-F_]+)\}/.exec(raw.slice(index + 1));
        if (match) {
          out += String.fromCodePoint(Number.parseInt(match[1].replaceAll('_', ''), 16));
          index += match[0].length;
        }
        break;
      }
      default:
        out += next;
    }
  }
  return out;
}

function readGenerated(file) {
  const path = join(GENERATED, file);
  const text = readFileSync(path, 'utf8');
  const keys = new Map();
  for (const line of text.split(/\r?\n/)) {
    const match = /^\s*\("((?:\\.|[^"])*)", "((?:\\.|[^"])*)"\),\s*$/.exec(line);
    if (!match) continue;
    keys.set(decodeRustString(match[1]), decodeRustString(match[2]));
  }
  return keys;
}

function walk(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => join(entry.parentPath ?? dir, entry.name));
}

/**
 * 轻量 Rust 词法切片（仅字符串/标识符/括号，跳过注释与字符字面量）。
 * 支持普通、raw、byte、C 字符串；用于扫描用户可见硬编码与 key 字面量。
 */
function tokenizeRust(text) {
  const tokens = [];
  let index = 0;
  const isIdent = (char) => /[A-Za-z0-9_]/.test(char ?? '');
  while (index < text.length) {
    const char = text[index];
    if (char === '/' && text[index + 1] === '/') {
      const end = text.indexOf('\n', index);
      index = end === -1 ? text.length : end + 1;
      continue;
    }
    if (char === '/' && text[index + 1] === '*') {
      let depth = 1;
      index += 2;
      while (index < text.length && depth > 0) {
        if (text[index] === '/' && text[index + 1] === '*') {
          depth += 1;
          index += 2;
        } else if (text[index] === '*' && text[index + 1] === '/') {
          depth -= 1;
          index += 2;
        } else {
          index += 1;
        }
      }
      continue;
    }
    const rawPrefix = /^(?:b|c)?r(#*)"/.exec(text.slice(index));
    if (rawPrefix && !isIdent(text[index - 1])) {
      const hashes = rawPrefix[1];
      const contentStart = index + rawPrefix[0].length;
      const closing = `"${hashes}`;
      const end = text.indexOf(closing, contentStart);
      const stop = end === -1 ? text.length : end;
      tokens.push({
        type: 'string',
        value: text.slice(contentStart, stop),
        offset: index,
      });
      index = end === -1 ? text.length : end + closing.length;
      continue;
    }
    if (char === '"') {
      const start = index + 1;
      index += 1;
      while (index < text.length) {
        if (text[index] === '\\') {
          index += 2;
          continue;
        }
        if (text[index] === '"') break;
        index += 1;
      }
      tokens.push({
        type: 'string',
        value: decodeRustString(text.slice(start, index)),
        offset: start,
      });
      index += 1;
      continue;
    }
    if (char === "'") {
      const charLiteral = /^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^'\\])'/.exec(
        text.slice(index),
      );
      if (charLiteral) {
        index += charLiteral[0].length;
        continue;
      }
      index += 1;
      continue;
    }
    if (/[A-Za-z_]/.test(char)) {
      let end = index + 1;
      while (end < text.length && /[A-Za-z0-9_]/.test(text[end])) end += 1;
      tokens.push({ type: 'ident', value: text.slice(index, end), offset: index });
      index = end;
      continue;
    }
    if ('(){}[],'.includes(char)) {
      tokens.push({ type: 'punct', value: char, offset: index });
    }
    index += 1;
  }
  return tokens;
}

/** 计算 `#[cfg(test)]` 块覆盖的 offset 区间，扫描硬编码时跳过测试字符串。 */
function testRanges(tokens) {
  const ranges = [];
  for (let index = 0; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (token.type !== 'ident' || token.value !== 'cfg') continue;
    if (
      tokens[index + 1]?.value !== '(' ||
      tokens[index + 2]?.value !== 'test' ||
      tokens[index + 3]?.value !== ')'
    ) {
      continue;
    }
    let open = index + 4;
    while (open < tokens.length && tokens[open].value !== '{') open += 1;
    if (open >= tokens.length) continue;
    let depth = 0;
    let close = open;
    for (; close < tokens.length; close += 1) {
      if (tokens[close].value === '{') depth += 1;
      if (tokens[close].value === '}') {
        depth -= 1;
        if (depth === 0) break;
      }
    }
    ranges.push([token.offset, tokens[close]?.offset ?? tokens[tokens.length - 1].offset]);
  }
  return ranges;
}

/** 内联文案允许清单：只允许语言自名/手动双语表/示例文档/技术诊断四类，逐文件透明登记。 */
const INLINE_ALLOWLIST = new Map([
  ['apps/desktop-gpui/src/ui/settings.rs', 'manual-bilingual'],
  ['apps/desktop-gpui/src/ui/welcome.rs', 'manual-bilingual'],
  ['apps/desktop-gpui/src/ui/history.rs', 'manual-bilingual'],
  ['apps/desktop-gpui/src/ui/shell.rs', 'language-endonym + manual-bilingual'],
  ['apps/desktop-gpui/src/logic/markdown_ext.rs', 'bilingual-alert-labels'],
  ['apps/desktop-gpui/src/logic/json_entity.rs', 'bilingual-entity-labels'],
  ['apps/desktop-gpui/src/ui/tools/text_editor/mod.rs', 'manual-bilingual'],
  ['apps/desktop-gpui/src/ui/tools/text_editor/model.rs', 'language-display-names'],
  ['apps/desktop-gpui/src/ui/tools/office_editor.rs', 'manual-bilingual'],
  ['apps/desktop-gpui/src/ui/tools/markdown_editor.rs', 'sample-document'],
  ['apps/desktop-gpui/src/boot/updater.rs', 'diagnostic-detail'],
  ['apps/desktop-gpui/src/logic/image_meta.rs', 'diagnostic-detail'],
  ['apps/desktop-gpui/src/logic/pdf_form.rs', 'diagnostic-detail'],
  ['apps/desktop-gpui/src/logic/pdf_overlay.rs', 'diagnostic-detail'],
  ['apps/desktop-gpui/src/ui/tools/png_compressor.rs', 'diagnostic-detail'],
  ['apps/desktop-gpui/src/i18n/mod.rs', 'locale-date-format'],
]);
const KEY_LITERAL = /^(?:chrome|settings|tools|catalog|about)\.[a-z0-9_.]+$/;
const GENERATED_DATA = [
  ['apps/desktop-gpui/src/catalog/generated.rs', ['name', 'description']],
  ['apps/desktop-gpui/src/catalog/search_generated.rs', ['title', 'desc']],
  ['apps/desktop-gpui/src/about/generated.rs', ['summary', 'description']],
];

const zh = readGenerated('zh_cn.rs');
const en = readGenerated('en_us.rs');
if (zh.size === 0 || en.size === 0) {
  errors.push(`生成表为空：zh=${zh.size} en=${en.size}`);
}

for (const [key, value] of zh) {
  if (!value.trim()) errors.push(`zh_cn.rs：键 ${key} 文案为空`);
  if (!en.has(key)) errors.push(`en_us.rs：缺少键 ${key}`);
}
for (const [key, value] of en) {
  if (!value.trim()) errors.push(`en_us.rs：键 ${key} 文案为空`);
  if (CJK.test(value) && !ALLOW_CJK_EN_KEYS.has(key)) {
    errors.push(`en_us.rs：键 ${key} 英文侧混入中文「${value}」`);
  }
  if (!zh.has(key)) errors.push(`zh_cn.rs：缺少键 ${key}`);
}

let staticRefs = 0;
let dynamicRefs = 0;
const dynamicSamples = [];
const generatedDir = join(SRC, 'i18n/generated');
const files = walk(SRC).filter((file) => !file.startsWith(generatedDir));
for (const file of files) {
  const text = readFileSync(file, 'utf8');
  for (const match of text.matchAll(/i18n::t(?:_with|_plural)?\s*\(/g)) {
    const start = match.index;
    const where = `${rel(file)}:${lineAt(text, start)}`;
    let index = start + match[0].length;
    let depth = 1;
    let firstComma = -1;
    let quote = null;
    for (; index < text.length && depth > 0; index += 1) {
      const char = text[index];
      if (quote) {
        if (char === String.fromCharCode(92)) index += 1;
        else if (char === quote) quote = null;
        continue;
      }
      if (char === '"' || char === "'") {
        quote = char;
      } else if ('([{'.includes(char)) {
        depth += 1;
      } else if (')]}'.includes(char)) {
        depth -= 1;
      } else if (char === ',' && depth === 1 && firstComma === -1) {
        firstComma = index;
      }
    }
    if (firstComma === -1) continue;
    const tail = text.slice(firstComma + 1);
    const literal = /^\s*"((?:\\.|[^"])*)"/.exec(tail);
    if (literal) {
      const key = decodeRustString(literal[1]);
      staticRefs += 1;
      if (!zh.has(key)) errors.push(`${where}：引用了不存在的 i18n 键「${key}」`);
    } else {
      dynamicRefs += 1;
      if (dynamicSamples.length < 12) {
        const preview = tail.split('\n')[0].trim().slice(0, 80);
        dynamicSamples.push(`${where} ${preview}`);
      }
    }
  }
}

// 生成表头：源 locale 缺失时生成器会静默回退到另一语言，必须在此拦截。
for (const file of ['zh_cn.rs', 'en_us.rs']) {
  const header = readFileSync(join(GENERATED, file), 'utf8')
    .split(/\r?\n/)
    .slice(0, 6)
    .join('\n');
  const missing = /missing-from-source:\s*(\d+)/.exec(header);
  if (!missing || Number(missing[1]) !== 0) {
    errors.push(`生成表 ${file} 存在 missing-from-source=${missing?.[1] ?? '?'}，源 locale 缺键`);
  }
}

// 生成式双语数据：成对字段数量一致、非空、英文侧不得残留中文。
for (const [relativePath, fields] of GENERATED_DATA) {
  const text = readFileSync(join(ROOT, relativePath), 'utf8');
  for (const field of fields) {
    const zhMatches = [...text.matchAll(new RegExp(`${field}_zh:\\s*"((?:\\\\.|[^"])*)"`, 'g'))];
    const enMatches = [...text.matchAll(new RegExp(`${field}_en:\\s*"((?:\\\\.|[^"])*)"`, 'g'))];
    if (zhMatches.length !== enMatches.length) {
      errors.push(`${relativePath}：${field}_zh/${field}_en 数量不一致`);
    }
    for (const match of zhMatches) {
      if (field !== 'desc' && !decodeRustString(match[1]).trim()) {
        errors.push(`${relativePath}：${field}_zh 为空`);
      }
    }
    for (const match of enMatches) {
      const value = decodeRustString(match[1]);
      if (field !== 'desc' && !value.trim()) errors.push(`${relativePath}：${field}_en 为空`);
      if (CJK.test(value)) errors.push(`${relativePath}：${field}_en 混入中文「${value}」`);
    }
  }
}

let inlineStrings = 0;
let inlineAllowed = 0;
let keyLiterals = 0;
const allowlistHits = new Map();
for (const file of files) {
  if (file.startsWith(generatedDir)) continue;
  const relativePath = rel(file);
  if (relativePath.includes('/generated/') || relativePath.includes('generated.rs')) continue;
  const text = readFileSync(file, 'utf8');
  const tokens = tokenizeRust(text);
  const skipped = testRanges(tokens);
  const inTest = (offset) => skipped.some(([start, end]) => offset >= start && offset <= end);
  for (const token of tokens) {
    if (token.type !== 'string' || inTest(token.offset)) continue;
    const value = token.value;
    if (KEY_LITERAL.test(value)) {
      keyLiterals += 1;
      if (!zh.has(value)) {
        errors.push(`${relativePath}:${lineAt(text, token.offset)}：字面量键不存在「${value}」`);
      }
    }
    if (CJK.test(value)) {
      inlineStrings += 1;
      const category = INLINE_ALLOWLIST.get(relativePath);
      if (category) {
        inlineAllowed += 1;
        allowlistHits.set(category, (allowlistHits.get(category) ?? 0) + 1);
      } else {
        errors.push(
          `${relativePath}:${lineAt(text, token.offset)}：用户可见中文硬编码「${value.slice(0, 40)}」`,
        );
      }
    }
  }
}

if (errors.length > 0) {
  console.error(`gpui i18n: ${errors.length} 项失败`);
  for (const message of errors) console.error(`  - ${message}`);
  process.exit(1);
}

console.log(
  `gpui i18n: zh ${zh.size} 键 / en ${en.size} 键一致 · 源码静态引用 ${staticRefs} 处全部命中 · key 字面量 ${keyLiterals} 处 · 硬编码扫描 ${inlineStrings - inlineAllowed} 违规 / 允许清单 ${inlineAllowed} 处（${allowlistHits.size} 类）· 动态键 ${dynamicRefs} 处 — 通过`,
);
if (dynamicSamples.length > 0) {
  console.log('动态键明细（前 12 条，供人工审校）：');
  for (const sample of dynamicSamples) console.log(`  - ${sample}`);
}
