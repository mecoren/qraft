#!/usr/bin/env node
/**
 * desktop-rune 双语缺失独立扫描（CI 静态门禁）。
 *
 * 与 `check-rune-parity.mjs` 的生成物一致性校验互补：本脚本直接解析 Rune 源码里的
 * 所有双语调用点与双语表，逐项检查空串、英文侧混入中文、表项缺键/多键：
 * 1. `bi(lang, zh, en)`：支持行尾逗号、跨行调用和 `if ... { "…" } else { "…" }`
 *    条件字面量；转发形参的动态调用只计数并给出明细，不误报；
 * 2. `prefs.rs` 的 27 项 `SHORTCUT_ACTIONS` 三元组；
 * 3. `logic/regex_reference.rs` 的 `zh` / `en` 成对文案；
 * 4. `i18n.rs` 的 `t_with` 模板键（中英两份必须同键且非空）；
 * 5. `apps/desktop-gpui/src/i18n/generated` 生成表：中英键集合一致、无空值。
 *
 * 用法：`node scripts/check-rune-i18n.mjs`（退出码 0 = 通过，1 = 存在缺失）。
 */
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const RUNE_SRC = join(ROOT, 'apps/desktop-rune/src');
const GENERATED = join(ROOT, 'apps/desktop-gpui/src/i18n/generated');
const CJK = /[\u3000-\u303f\u3400-\u4dbf\u4e00-\u9fff\uff00-\uffef]/;
const errors = [];
const rel = (path) => relative(ROOT, path).replaceAll('\\', '/');
const lineAt = (text, index) => text.slice(0, index).split('\n').length;

function walk(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.rs'))
    .map((entry) => join(entry.parentPath ?? dir, entry.name));
}

/** 解析 Rust 字符串字面量（含 `\n`、`\"`、`\\`、`\u{...}` 与行续接）。 */
function decodeRustString(raw) {
  let out = '';
  for (let index = 0; index < raw.length; index += 1) {
    const char = raw[index];
    if (char !== '\\') {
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
      case '\\':
        out += '\\';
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
      case 'x': {
        const hex = raw.slice(index + 1, index + 3);
        if (/^[0-9a-fA-F]{2}$/.test(hex)) {
          out += String.fromCharCode(Number.parseInt(hex, 16));
          index += 2;
        }
        break;
      }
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

/**
 * 轻量 Rust 词法切片：只需要标识符、字符串和成对括号，跳过注释与字符字面量。
 * 返回 `{ type: 'ident' | 'string' | 'punct', value, offset }`。
 */
function tokenize(text) {
  const tokens = [];
  let index = 0;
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
      // 字符字面量（`'a'` / `'\''`）与生命周期（`'a`）：都不影响 bi() 解析。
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

/** 取 `openIndex` 处开括号到匹配闭括号之间的参数切片（按顶层逗号分隔）。 */
function parseCallArguments(tokens, openIndex) {
  const open = tokens[openIndex]?.value;
  const close = open === '(' ? ')' : open === '{' ? '}' : ']';
  const args = [];
  let current = [];
  let depth = 0;
  for (let index = openIndex + 1; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (token.type === 'punct') {
      if ('({['.includes(token.value)) {
        depth += 1;
      } else if (')}]'.includes(token.value)) {
        if (depth === 0 && token.value === close) {
          if (current.length > 0) args.push(current);
          return { args, end: index };
        }
        depth -= 1;
      } else if (token.value === ',' && depth === 0) {
        args.push(current);
        current = [];
        continue;
      }
    }
    current.push(token);
  }
  return { args, end: tokens.length - 1 };
}

/** 校验一段双语文案；`side` 为 `zh` / `en`。 */
function validateValue(value, side, where) {
  if (!value.trim()) {
    errors.push(`${where}：${side} 文案为空`);
    return false;
  }
  if (side === 'en' && CJK.test(value)) {
    errors.push(`${where}：英文侧混入中文「${value}」`);
    return false;
  }
  return true;
}

let staticPairs = 0;
let dynamicCalls = 0;
const dynamicSamples = [];
const files = walk(RUNE_SRC);

for (const file of files) {
  const text = readFileSync(file, 'utf8');
  const tokens = tokenize(text);
  let index = 0;
  while (index < tokens.length) {
    const token = tokens[index];
    if (
      token.type !== 'ident' ||
      token.value !== 'bi' ||
      tokens[index + 1]?.value !== '(' ||
      tokens[index - 1]?.value === 'fn'
    ) {
      index += 1;
      continue;
    }
    const { args } = parseCallArguments(tokens, index + 1);
    const line = lineAt(text, token.offset);
    const where = `${rel(file)}:${line}`;
    if (args.length !== 3) {
      errors.push(`${where}：bi() 参数数量为 ${args.length}，应为 3`);
      index += 1;
      continue;
    }
    const zhStrings = args[1].filter((part) => part.type === 'string').map((part) => part.value);
    const enStrings = args[2].filter((part) => part.type === 'string').map((part) => part.value);
    if (zhStrings.length === 0 && enStrings.length === 0) {
      dynamicCalls += 1;
      if (dynamicSamples.length < 8) {
        dynamicSamples.push(`${where} ${text.slice(token.offset, tokens[index].offset + 12).split('\n')[0].trim()}`);
      }
    } else if (zhStrings.length === 0 || enStrings.length === 0) {
      errors.push(`${where}：bi() 只有单侧字面量，另一侧为动态表达式`);
    } else {
      if (zhStrings.length !== enStrings.length) {
        errors.push(
          `${where}：bi() 中英分支数量不一致（zh ${zhStrings.length} / en ${enStrings.length}）`,
        );
      }
      const count = Math.min(zhStrings.length, enStrings.length);
      for (let pair = 0; pair < count; pair += 1) {
        const zh = zhStrings[pair];
        const en = enStrings[pair];
        const before = errors.length;
        validateValue(zh, 'zh', where);
        validateValue(en, 'en', where);
        if (errors.length === before) staticPairs += 1;
      }
    }
    index += 1;
  }
}

// ---------------------------------------------------------------- 快捷键表

let shortcutRows = 0;
{
  const path = join(RUNE_SRC, 'prefs.rs');
  const text = readFileSync(path, 'utf8');
  const start = text.indexOf('pub const SHORTCUT_ACTIONS');
  const end = text.indexOf('];', start);
  if (start === -1 || end === -1) {
    errors.push('prefs.rs：找不到 SHORTCUT_ACTIONS 表');
  } else {
    const block = text.slice(start, end);
    const entryPattern = /\(\s*"([^"]+)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)/g;
    for (const match of block.matchAll(entryPattern)) {
      shortcutRows += 1;
      const where = `prefs.rs:${lineAt(text, start + match.index)} SHORTCUT_ACTIONS[${match[1]}]`;
      const before = errors.length;
      validateValue(decodeRustString(match[2]), 'zh', where);
      validateValue(decodeRustString(match[3]), 'en', where);
      if (errors.length === before && !match[1].trim()) errors.push(`${where}：动作键为空`);
    }
    if (shortcutRows !== 27) {
      errors.push(`prefs.rs：SHORTCUT_ACTIONS 解析到 ${shortcutRows} 项，应为 27`);
    }
  }
}

// ---------------------------------------------------------------- 正则参考表

let regexRows = 0;
{
  const path = join(RUNE_SRC, 'logic/regex_reference.rs');
  const text = readFileSync(path, 'utf8');
  const zh = [...text.matchAll(/^\s*zh:\s*"((?:[^"\\]|\\.)*)",/gm)];
  const en = [...text.matchAll(/^\s*en:\s*"((?:[^"\\]|\\.)*)",/gm)];
  if (zh.length === 0 || zh.length !== en.length) {
    errors.push(`logic/regex_reference.rs：zh（${zh.length}）与 en（${en.length}）条目数不一致`);
  }
  for (let index = 0; index < Math.min(zh.length, en.length); index += 1) {
    const where = `logic/regex_reference.rs:${lineAt(text, zh[index].index)} 正则参考[${index}]`;
    const before = errors.length;
    validateValue(decodeRustString(zh[index][1]), 'zh', where);
    validateValue(decodeRustString(en[index][1]), 'en', where);
    if (errors.length === before) regexRows += 1;
  }
}

// ---------------------------------------------------------------- t_with 模板表

let templateKeys = 0;
{
  const path = join(RUNE_SRC, 'i18n.rs');
  const text = readFileSync(path, 'utf8');
  const start = text.indexOf('pub fn t_with');
  const end = text.indexOf('\n}', start);
  const block = start === -1 || end === -1 ? '' : text.slice(start, end);
  const zhKeys = new Set();
  const enKeys = new Set();
  const pattern = /\((true|false),\s*"([^"]+)"\)\s*=>\s*\{?\s*"((?:[^"\\]|\\.)*)"/g;
  for (const match of block.matchAll(pattern)) {
    const key = match[2];
    const value = decodeRustString(match[3]);
    const side = match[1] === 'true' ? 'zh' : 'en';
    const where = `i18n.rs t_with[${key}]`;
    validateValue(value, side, where);
    (side === 'zh' ? zhKeys : enKeys).add(key);
  }
  if (zhKeys.size === 0) errors.push('i18n.rs：未解析到 t_with 双语模板');
  for (const key of zhKeys) {
    if (!enKeys.has(key)) errors.push(`i18n.rs：t_with 键 ${key} 缺少英文模板`);
  }
  for (const key of enKeys) {
    if (!zhKeys.has(key)) errors.push(`i18n.rs：t_with 键 ${key} 缺少中文模板`);
  }
  templateKeys = Math.min(zhKeys.size, enKeys.size);
}

// ---------------------------------------------------------------- 生成表

let generatedKeys = 0;
{
  const readTable = (name) => {
    const path = join(GENERATED, name);
    const text = readFileSync(path, 'utf8');
    const entries = new Map();
    for (const match of text.matchAll(
      /^\s*\("((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"\),$/gm,
    )) {
      const key = decodeRustString(match[1]);
      entries.set(key, decodeRustString(match[2]));
    }
    const count = Number(/pub const KEY_COUNT: usize = (\d+);/.exec(text)?.[1] ?? -1);
    const missing = Number(/missing-from-source: (\d+)/.exec(text)?.[1] ?? -1);
    return { entries, count, missing, name };
  };
  const zh = readTable('zh_cn.rs');
  const en = readTable('en_us.rs');
  for (const table of [zh, en]) {
    if (table.count !== table.entries.size) {
      errors.push(`${table.name}：KEY_COUNT=${table.count} 与实际 ${table.entries.size} 项不一致`);
    }
    if (table.missing !== 0) {
      errors.push(`${table.name}：missing-from-source=${table.missing}，存在缺失回退`);
    }
    for (const [key, value] of table.entries) {
      if (!value.trim()) errors.push(`${table.name}：键 ${key} 文案为空`);
    }
  }
  for (const key of zh.entries.keys()) {
    if (!en.entries.has(key)) errors.push(`en_us.rs：缺少键 ${key}`);
  }
  for (const key of en.entries.keys()) {
    if (!zh.entries.has(key)) errors.push(`zh_cn.rs：缺少键 ${key}`);
  }
  generatedKeys = zh.entries.size;
}

// ---------------------------------------------------------------- 汇总

const dynamicNote =
  dynamicCalls > 0
    ? `动态转发 ${dynamicCalls} 处（${dynamicSamples.map((sample) => sample.split(' ')[0]).join(' / ')}）`
    : '动态转发 0 处';
if (errors.length > 0) {
  for (const error of errors) console.error(`error: ${error}`);
  console.error(`rune i18n: ${errors.length} 处缺失 — 失败`);
  process.exit(1);
}
console.log(
  `rune i18n: bi ${staticPairs} 对 + ${dynamicNote} · shortcuts ${shortcutRows} · regex ${regexRows} · templates ${templateKeys} · generated ${generatedKeys} 键 — 通过`,
);
