#!/usr/bin/env node
/**
 * 从 `src/lib/tool-catalog.ts` 生成 GPUI 侧工具目录（只读数据，不做 UI）。
 *
 * 使用 TypeScript AST 而不是正则：描述是多行字符串、EN_TOOLS 是对象字面量，
 * 正则容易被引号/缩进变化打穿。图标/关键词不进入 Rust（GPUI 用自有图标表）。
 *
 * 生成物：src-tauri/qraft-gpui/src/catalog/generated.rs
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SOURCE = resolve(ROOT, 'src/lib/tool-catalog.ts');
const OUT = resolve(ROOT, 'src-tauri/qraft-gpui/src/catalog/generated.rs');
const checkOnly = process.argv.includes('--check');

const text = readFileSync(SOURCE, 'utf8');
const file = ts.createSourceFile('tool-catalog.ts', text, ts.ScriptTarget.Latest, true);

function findVariable(name) {
  let found;
  const visit = (node) => {
    if (found) return;
    if (ts.isVariableDeclaration(node) && ts.isIdentifier(node.name) && node.name.text === name) {
      found = node.initializer;
      return;
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

function stringValue(node) {
  if (!node) return null;
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text;
  if (ts.isParenthesizedExpression(node)) return stringValue(node.expression);
  return null;
}

function numberValue(node) {
  if (!node) return null;
  if (ts.isNumericLiteral(node)) return Number(node.text);
  if (ts.isPrefixUnaryExpression(node) && node.operator === ts.SyntaxKind.MinusToken) {
    return -Number(node.operand.text);
  }
  return null;
}

function property(object, name) {
  for (const prop of object.properties ?? []) {
    if (ts.isPropertyAssignment(prop) && prop.name && prop.name.text === name) {
      return prop.initializer;
    }
  }
  return null;
}

function unwrapExpression(node) {
  let current = node;
  while (
    current &&
    (ts.isAsExpression(current) ||
      ts.isSatisfiesExpression(current) ||
      ts.isParenthesizedExpression(current) ||
      ts.isTypeAssertionExpression(current))
  ) {
    current = current.expression;
  }
  return current;
}

function identifierValue(node) {
  if (!node) return null;
  if (ts.isIdentifier(node)) return node.text;
  return null;
}

function stringArray(node) {
  if (!node || !ts.isArrayLiteralExpression(node)) return [];
  return node.elements.map(stringValue).filter((value) => typeof value === 'string');
}

function readEntries(name) {
  const array = unwrapExpression(findVariable(name));
  if (!array || !ts.isArrayLiteralExpression(array)) throw new Error(`cannot find ${name}`);
  return array.elements.filter(ts.isObjectLiteralExpression).map((object) => ({
    id: stringValue(property(object, 'id')),
    name: stringValue(property(object, 'name')),
    description: stringValue(property(object, 'description')),
    category: stringValue(property(object, 'category')),
    icon: identifierValue(property(object, 'icon')),
    keywords: stringArray(property(object, 'keywords')),
    backendId: stringValue(property(object, 'backendId')),
    special: stringValue(property(object, 'special')),
    heavy: Boolean(property(object, 'heavy')),
    popout: (() => {
      const size = property(object, 'popoutSize');
      if (!size || !ts.isObjectLiteralExpression(size)) return null;
      return {
        width: numberValue(property(size, 'width')),
        height: numberValue(property(size, 'height')),
      };
    })(),
  }));
}

function readCategories() {
  const array = unwrapExpression(findVariable('CATALOG_CATEGORIES'));
  if (!array || !ts.isArrayLiteralExpression(array)) {
    throw new Error('cannot find CATALOG_CATEGORIES');
  }
  return array.elements.filter(ts.isObjectLiteralExpression).map((object) => {
    const label = property(object, 'label');
    const labelValue = label && ts.isObjectLiteralExpression(label) ? label : null;
    return {
      id: stringValue(property(object, 'id')),
      icon: identifierValue(property(object, 'icon')),
      labelZh: labelValue ? stringValue(property(labelValue, 'zh')) : null,
      labelEn: labelValue ? stringValue(property(labelValue, 'en')) : null,
    };
  });
}

const raw = readEntries('RAW_TOOL_CATALOG');
const enNode = findVariable('EN_TOOLS');
if (!enNode || !ts.isObjectLiteralExpression(enNode)) throw new Error('cannot find EN_TOOLS');

const english = new Map();
for (const prop of enNode.properties) {
  if (!ts.isPropertyAssignment(prop) || !ts.isObjectLiteralExpression(prop.initializer)) continue;
  const id = prop.name.text;
  const value = prop.initializer;
  english.set(id, {
    name: stringValue(property(value, 'name')) ?? '',
    description: stringValue(property(value, 'description')) ?? '',
  });
}

const CATEGORIES = [
  ['encoder', 'Encoder'],
  ['tester', 'Tester'],
  ['formatter', 'Formatter'],
  ['generator', 'Generator'],
  ['graphic', 'Graphic'],
  ['editor', 'Editor'],
  ['text', 'Text'],
  ['converter', 'Converter'],
];
const categoryMap = new Map(CATEGORIES);
const sourceCategories = readCategories();
const categoryMeta = new Map(
  sourceCategories.map((category) => [category.id, category]),
);
for (const [id] of CATEGORIES) {
  if (!categoryMeta.has(id)) throw new Error(`missing category ${id} in CATALOG_CATEGORIES`);
}

/**
 * Lucide 组件名 → gpui-kit 内置图标路径名（kebab-case）。
 * gpui-kit 的 Lucide 版本略旧，少数图标名已重命名，这里给出等价替换。
 */
const ICON_ALIASES = {
  FileCode2: 'file-code',
  Fingerprint: 'fingerprint-pattern',
  Wand2: 'wand-sparkles',
};

function kebabCase(name) {
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1-$2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1-$2')
    .replace(/([a-zA-Z])([0-9])/g, '$1-$2')
    .toLowerCase();
}

function iconPath(name) {
  if (!name) return 'file';
  return kebabCase(ICON_ALIASES[name] ?? name);
}

const entries = raw.map((entry) => {
  if (!entry.id || !entry.name || !entry.description) {
    throw new Error(`incomplete catalog entry: ${JSON.stringify(entry)}`);
  }
  if (!categoryMap.has(entry.category)) {
    throw new Error(`unknown category ${entry.category} for ${entry.id}`);
  }
  const en = english.get(entry.id);
  return {
    ...entry,
    nameEn: en?.name || entry.name,
    descriptionEn: en?.description || entry.description,
  };
});

function rustString(value) {
  let out = '"';
  for (const char of value) {
    const code = char.codePointAt(0);
    switch (char) {
      case '\\':
        out += '\\\\';
        break;
      case '"':
        out += '\\"';
        break;
      case '\n':
        out += '\\n';
        break;
      case '\r':
        out += '\\r';
        break;
      case '\t':
        out += '\\t';
        break;
      default:
        out += code < 0x20 || code === 0x7f ? `\\u{${code.toString(16)}}` : char;
    }
  }
  return `${out}"`;
}

const lines = [
  '// @generated by scripts/gen-gpui-catalog.mjs — do not edit by hand.',
  '// source: src/lib/tool-catalog.ts',
  '',
  '#[derive(Clone, Copy, Debug, PartialEq, Eq)]',
  'pub enum Category {',
  ...CATEGORIES.map(([, variant]) => `    ${variant},`),
  '}',
  '',
  'impl Category {',
  '    pub const ALL: &[Self] = &[',
  ...CATEGORIES.map(([, variant]) => `        Self::${variant},`),
  '    ];',
  '',
  '    pub const fn id(self) -> &\'static str {',
  '        match self {',
  ...CATEGORIES.map(
    ([id, variant]) => `            Self::${variant} => ${rustString(id)},`,
  ),
  '        }',
  '    }',
  '',
  '    pub const fn label_zh(self) -> &\'static str {',
  '        match self {',
  ...CATEGORIES.map(
    ([id, variant]) =>
      `            Self::${variant} => ${rustString(categoryMeta.get(id).labelZh ?? id)},`,
  ),
  '        }',
  '    }',
  '',
  '    pub const fn label_en(self) -> &\'static str {',
  '        match self {',
  ...CATEGORIES.map(
    ([id, variant]) =>
      `            Self::${variant} => ${rustString(categoryMeta.get(id).labelEn ?? id)},`,
  ),
  '        }',
  '    }',
  '',
  '    pub const fn icon(self) -> &\'static str {',
  '        match self {',
  ...CATEGORIES.map(
    ([id, variant]) =>
      `            Self::${variant} => ${rustString(iconPath(categoryMeta.get(id).icon))},`,
  ),
  '        }',
  '    }',
  '}',
  '',
  '#[derive(Clone, Copy, Debug)]',
  'pub struct Entry {',
  '    pub id: &\'static str,',
  '    pub name_zh: &\'static str,',
  '    pub name_en: &\'static str,',
  '    pub description_zh: &\'static str,',
  '    pub description_en: &\'static str,',
  '    pub category: Category,',
  '    /// gpui-kit 内置 Lucide 图标路径名（不含 `icons/` 前缀与 `.svg`）。',
  '    pub icon: &\'static str,',
  '    pub keywords: &\'static [&\'static str],',
  '    pub backend_id: Option<&\'static str>,',
  '    pub special: Option<&\'static str>,',
  '    pub heavy: bool,',
  '    pub popout_size: Option<(u32, u32)>,',
  '}',
  '',
  'pub const DEFAULT_TOOL_ID: &str = "text_editor";',
  '',
  '/// GPUI 本版交付的工具（pdf/office 砍入口、markdown 暂缓）。',
  'pub const CUT_TOOL_IDS: &[&str] = &["pdf_editor", "office_editor", "markdown_editor"];',
  '',
  '#[rustfmt::skip]',
  'pub static ENTRIES: &[Entry] = &[',
];

for (const entry of entries) {
  lines.push('    Entry {');
  lines.push(`        id: ${rustString(entry.id)},`);
  lines.push(`        name_zh: ${rustString(entry.name)},`);
  lines.push(`        name_en: ${rustString(entry.nameEn)},`);
  lines.push(`        description_zh: ${rustString(entry.description)},`);
  lines.push(`        description_en: ${rustString(entry.descriptionEn)},`);
  lines.push(`        category: Category::${categoryMap.get(entry.category)},`);
  lines.push(`        icon: ${rustString(iconPath(entry.icon))},`);
  lines.push(
    `        keywords: &[${entry.keywords.map((keyword) => rustString(keyword)).join(', ')}],`,
  );
  lines.push(
    `        backend_id: ${entry.backendId ? `Some(${rustString(entry.backendId)})` : 'None'},`,
  );
  lines.push(`        special: ${entry.special ? `Some(${rustString(entry.special)})` : 'None'},`);
  lines.push(`        heavy: ${entry.heavy},`);
  lines.push(
    `        popout_size: ${
      entry.popout && entry.popout.width && entry.popout.height
        ? `Some((${entry.popout.width}, ${entry.popout.height}))`
        : 'None'
    },`,
  );
  lines.push('    },');
}
lines.push('];', '');

const content = lines.join('\n');
if (checkOnly) {
  const current = existsSync(OUT) ? readFileSync(OUT, 'utf8') : '';
  if (current !== content) {
    console.error('生成物过期：src-tauri/qraft-gpui/src/catalog/generated.rs');
    process.exit(1);
  }
  console.log(`catalog: ${entries.length} entries，生成物一致 ✓`);
} else {
  mkdirSync(dirname(OUT), { recursive: true });
  writeFileSync(OUT, content);
  const specials = entries.filter((entry) => entry.special).length;
  console.log(`catalog: ${entries.length} entries（${specials} special），已写入`);
}
