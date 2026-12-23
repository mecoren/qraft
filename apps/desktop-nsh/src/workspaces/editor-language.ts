//! 编辑器内建语言服务桥接（`qraft-native::lang_service`）与纯函数辅助：
//! 文档符号、诊断、F12 定义、语义补全、hover、粘性作用域、Minimap 密度与括号着色。

import { Qraft } from "qraft-native";
import type {
  EditorCompletionItem,
  EditorCompletionKind,
  EditorDecoration,
  EditorDiagnostic,
  EditorPosition,
} from "nsh/base";

export interface LanguageSymbolDto {
  name: string;
  kind: string;
  line: number;
  column: number;
}

export interface LanguageDiagnosticDto {
  line: number;
  column: number;
  message: string;
  severity: "error" | "warning";
}

export interface LanguageCompletionDto {
  label: string;
  kind: string;
}

export interface LanguageHoverDto {
  name: string;
  kind: string;
  line: number;
  column: number;
  references: number;
}

export interface LanguageAnalysis {
  symbols: LanguageSymbolDto[];
  diagnostics: LanguageDiagnosticDto[];
}

const MAX_LANGUAGE_CHARS = 1_000_000;

function invoke<T>(request: Record<string, unknown>): T | null {
  try {
    const raw = Qraft.langService(JSON.stringify(request));
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

function languageAllowed(text: string): boolean {
  return text.length <= MAX_LANGUAGE_CHARS;
}

let analysisCache: { text: string; language: string; value: LanguageAnalysis } | null = null;

/** 符号 + 诊断一次分析（按内容/语言缓存，渲染不重复扫描；超 1M 字符跳过）。 */
export function cachedLanguageAnalysis(text: string, language: string): LanguageAnalysis {
  if (analysisCache && analysisCache.text === text && analysisCache.language === language) {
    return analysisCache.value;
  }
  const empty: LanguageAnalysis = { symbols: [], diagnostics: [] };
  const response = languageAllowed(text)
    ? invoke<Partial<LanguageAnalysis>>({
        action: "analyze",
        text,
        language,
      })
    : null;
  const value: LanguageAnalysis = {
    symbols: response?.symbols ?? empty.symbols,
    diagnostics: response?.diagnostics ?? empty.diagnostics,
  };
  analysisCache = { text, language, value };
  return value;
}

function splitLines(text: string): string[] {
  return text.split("\n");
}

/** 1-based 字符列 → 0-based UTF-16 列（与 EditorPosition 口径一致）。 */
function utf16Column(lineText: string, charColumn: number): number {
  const chars = Array.from(lineText);
  const prefix = chars.slice(0, Math.max(0, charColumn - 1)).join("");
  return prefix.length;
}

/** 服务 DTO 位置（1-based 行 / 字符列）→ EditorPosition（0-based 行 / UTF-16 列）。 */
export function positionFromDto(text: string, line: number, column: number): EditorPosition {
  const lines = splitLines(text);
  const lineIndex = Math.max(0, Math.min(lines.length - 1, line - 1));
  return { line: lineIndex, column: utf16Column(lines[lineIndex] ?? "", column) };
}

function rangeOfName(text: string, symbol: LanguageSymbolDto) {
  const start = positionFromDto(text, symbol.line, symbol.column);
  return {
    start,
    end: { line: start.line, column: start.column + symbol.name.length },
  };
}

/** 语言诊断 → nsh/base EditorDiagnostic（行内标记 + 状态栏徽标计数）。 */
export function editorDiagnostics(text: string, language: string): EditorDiagnostic[] {
  const analysis = cachedLanguageAnalysis(text, language);
  return analysis.diagnostics.map((diag) => {
    const start = positionFromDto(text, diag.line, diag.column);
    return {
      range: {
        start,
        end: { line: start.line, column: start.column + 1 },
      },
      severity: diag.severity === "error" ? "error" : "warning",
      message: diag.message,
      source: "qraft-lang",
    };
  });
}

/** 光标处定义查询（F12 / Mod-click / hover）。 */
export function languageDefinition(
  text: string,
  language: string,
  offset: number,
): LanguageSymbolDto | null {
  if (!languageAllowed(text)) return null;
  const response = invoke<{ definition?: LanguageSymbolDto | null }>({
    action: "definition",
    text,
    language,
    offset,
  });
  return response?.definition ?? null;
}

/** hover 信息（符号种类 / 声明位置 / 引用计数）。 */
export function languageHover(
  text: string,
  language: string,
  offset: number,
): LanguageHoverDto | null {
  if (!languageAllowed(text)) return null;
  const response = invoke<{ hover?: LanguageHoverDto | null }>({
    action: "hover",
    text,
    language,
    offset,
  });
  return response?.hover ?? null;
}

/** 语义补全候选（符号 → 关键字 → 内建）。 */
export function languageCompletionItems(
  text: string,
  language: string,
  offset: number,
  limit = 50,
): LanguageCompletionDto[] {
  if (!languageAllowed(text)) return [];
  const response = invoke<{ items?: LanguageCompletionDto[] }>({
    action: "completions",
    text,
    language,
    offset,
    limit,
  });
  return response?.items ?? [];
}

const COMPLETION_KIND: Record<string, EditorCompletionKind> = {
  fn: "function",
  type: "struct",
  const: "constant",
  var: "variable",
  mod: "module",
  heading: "text",
  key: "property",
  keyword: "keyword",
  text: "text",
};

/** 合并语义补全 + 词级补全：语义在前，去重，保持前缀匹配与上限。 */
export function mergeEditorCompletions(
  semantic: LanguageCompletionDto[],
  words: EditorCompletionItem[],
  query: string,
  limit = 50,
): EditorCompletionItem[] {
  const seen = new Set<string>();
  const out: EditorCompletionItem[] = [];
  const prefix = query.toLowerCase();
  const add = (item: EditorCompletionItem) => {
    if (out.length >= limit || seen.has(item.label)) return;
    if (prefix !== "" && !item.label.toLowerCase().startsWith(prefix)) return;
    seen.add(item.label);
    out.push(item);
  };
  for (const item of semantic) {
    add({
      label: item.label,
      kind: COMPLETION_KIND[item.kind] ?? "keyword",
      insertText: item.label,
      filterText: item.label,
      sortText: `0${String(out.length).padStart(3, "0")}${item.label}`,
    });
  }
  for (const item of words) add(item);
  return out;
}

/** 当前光标所在的最近符号（粘性作用域条：函数 / 类型 / 标题 / JSON 键）。 */
export function stickyScopeAt(
  symbols: LanguageSymbolDto[],
  cursorLine: number,
): LanguageSymbolDto | null {
  const target = cursorLine + 1;
  let best: LanguageSymbolDto | null = null;
  for (const symbol of symbols) {
    if (symbol.line <= target && (best === null || symbol.line >= best.line)) {
      best = symbol;
    }
  }
  return best;
}

export interface MinimapRow {
  line: number;
  density: number;
  indent: number;
}

/** Minimap 采样行：按行数聚合为至多 `maxRows` 行（密度 0–1、缩进 0–8），避免整文档渲染。 */
export function minimapRows(content: string, maxRows = 60): MinimapRow[] {
  const lines = splitLines(content);
  if (lines.length === 0) return [];
  const step = Math.max(1, Math.ceil(lines.length / maxRows));
  const rows: MinimapRow[] = [];
  for (let start = 0; start < lines.length && rows.length < maxRows; start += step) {
    let total = 0;
    let indent = 0;
    const end = Math.min(lines.length, start + step);
    for (let index = start; index < end; index += 1) {
      const line = lines[index] ?? "";
      const trimmed = line.trim();
      total += Math.min(80, trimmed.length);
      if (trimmed.length > 0 && indent === 0) {
        indent = Math.min(8, line.length - line.trimStart().length);
      }
    }
    rows.push({
      line: start + 1,
      density: Math.min(1, total / Math.max(1, step * 80)),
      indent,
    });
  }
  return rows;
}

export interface BracketMark {
  line: number;
  column: number;
  depth: number;
}

const OPEN_BRACKETS = "([{";
const CLOSE_BRACKETS = ")]}";

/**
 * 括号配对扫描（忽略字符串与注释，追踪嵌套深度），返回开/闭括号的 0-based 行列。
 * 最多返回 `limit` 个标记，避免大文件抖动。
 */
export function bracketMarks(content: string, limit = 4000): BracketMark[] {
  const marks: BracketMark[] = [];
  const stack: Array<{ char: string; line: number; column: number; depth: number }> = [];
  let line = 0;
  let column = 0;
  let quote: string | null = null;
  let lineComment = false;
  let blockComment = false;
  let escaped = false;
  const bytes = content;
  for (let index = 0; index < bytes.length; index += 1) {
    const ch = bytes[index] ?? "";
    if (ch === "\n") {
      line += 1;
      column = 0;
      lineComment = false;
      escaped = false;
      continue;
    }
    if (lineComment) {
      column += 1;
      continue;
    }
    if (blockComment) {
      if (ch === "*" && bytes[index + 1] === "/") {
        blockComment = false;
        index += 1;
        column += 2;
      } else {
        column += 1;
      }
      continue;
    }
    if (quote !== null) {
      if (escaped) {
        escaped = false;
      } else if (ch === "\\") {
        escaped = true;
      } else if (ch === quote) {
        quote = null;
      }
      column += 1;
      continue;
    }
    if (ch === "/" && bytes[index + 1] === "/") {
      lineComment = true;
      index += 1;
      column += 2;
      continue;
    }
    if (ch === "/" && bytes[index + 1] === "*") {
      blockComment = true;
      index += 2;
      column += 2;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
      column += 1;
      continue;
    }
    const openIndex = OPEN_BRACKETS.indexOf(ch);
    if (openIndex >= 0) {
      stack.push({ char: ch, line, column, depth: stack.length });
    } else if (CLOSE_BRACKETS.indexOf(ch) >= 0) {
      const want = OPEN_BRACKETS[CLOSE_BRACKETS.indexOf(ch)];
      const topIndex = stack.map((entry) => entry.char).lastIndexOf(want);
      if (topIndex >= 0) {
        const open = stack[topIndex];
        stack.length = topIndex;
        if (marks.length + 2 <= limit) {
          marks.push({ line: open.line, column: open.column, depth: open.depth % 4 });
          marks.push({ line, column, depth: open.depth % 4 });
        }
      }
    }
    column += 1;
  }
  return marks;
}

const BRACKET_CLASSES = [
  "text-accent-ink",
  "text-warning",
  "text-success",
  "text-destructive",
];

/** 括号着色 → EditorDecoration（按嵌套深度循环四色）。 */
export function bracketDecorations(content: string): EditorDecoration[] {
  return bracketMarks(content).map((mark) => ({
    range: {
      start: { line: mark.line, column: mark.column },
      end: { line: mark.line, column: mark.column + 1 },
    },
    class: BRACKET_CLASSES[mark.depth % BRACKET_CLASSES.length],
  }));
}

let minimapCache: { text: string; maxRows: number; value: MinimapRow[] } | null = null;

/** 缓存版 Minimap 采样（内容未变不重算）。 */
export function cachedMinimapRows(content: string, maxRows = 60): MinimapRow[] {
  if (minimapCache && minimapCache.text === content && minimapCache.maxRows === maxRows) {
    return minimapCache.value;
  }
  const value = minimapRows(content, maxRows);
  minimapCache = { text: content, maxRows, value };
  return value;
}

let bracketCache: { text: string; value: EditorDecoration[] } | null = null;

/** 缓存版括号着色装饰（内容未变不重扫）。 */
export function cachedBracketDecorations(content: string): EditorDecoration[] {
  if (bracketCache && bracketCache.text === content) return bracketCache.value;
  const value = bracketDecorations(content);
  bracketCache = { text: content, value };
  return value;
}

/** F12 定义跳转目标（0-based 行与 UTF-16 列 + 名称长度）。 */
export function definitionSelection(text: string, symbol: LanguageSymbolDto): {
  start: EditorPosition;
  end: EditorPosition;
} {
  return rangeOfName(text, symbol);
}

/** 诊断计数（状态栏徽标）。 */
export function diagnosticCount(text: string, language: string): number {
  return cachedLanguageAnalysis(text, language).diagnostics.length;
}
