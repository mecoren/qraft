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

if (errors.length > 0) {
  console.error(`gpui i18n: ${errors.length} 项失败`);
  for (const message of errors) console.error(`  - ${message}`);
  process.exit(1);
}

console.log(
  `gpui i18n: zh ${zh.size} 键 / en ${en.size} 键一致 · 源码静态引用 ${staticRefs} 处全部命中 · 动态键 ${dynamicRefs} 处 — 通过`,
);
if (dynamicSamples.length > 0) {
  console.log('动态键明细（前 12 条，供人工审校）：');
  for (const sample of dynamicSamples) console.log(`  - ${sample}`);
}
