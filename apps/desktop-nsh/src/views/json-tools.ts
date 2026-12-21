//! JSON 格式化器纯函数工具：转义/去转义、嵌套展开、时间戳互转（与 Tauri 语义一致）。

/** 转义：把文本转为 JSON 字符串字面量（含首尾双引号，JSON.stringify 语义）。 */
export function escapeJsonString(input: string): string {
  return JSON.stringify(input);
}

/** 去除转义：带首尾引号的字符串字面量直接解析，否则补引号后解析。 */
export function unescapeJsonString(input: string): string {
  const trimmed = input.trim();
  if (trimmed.length >= 2 && trimmed.startsWith('"') && trimmed.endsWith('"')) {
    return JSON.parse(trimmed) as string;
  }
  return JSON.parse(`"${trimmed}"`) as string;
}

export interface NestedExpandResult {
  value: unknown;
  count: number;
}

/** 递归展开深度上限：只防构造性病态输入。 */
const MAX_NESTED_DEPTH = 10;

function expandNode(value: unknown, depth: number, counter: { count: number }): unknown {
  if (typeof value === "string") {
    const trimmed = value.trim();
    if (depth < MAX_NESTED_DEPTH && (trimmed.startsWith("{") || trimmed.startsWith("["))) {
      try {
        const parsed: unknown = JSON.parse(trimmed);
        if (parsed !== null && typeof parsed === "object") {
          counter.count += 1;
          return expandNode(parsed, depth + 1, counter);
        }
      } catch {
        /* 不是合法 JSON：保持原字符串 */
      }
    }
    return value;
  }
  if (Array.isArray(value)) {
    return value.map((item) => expandNode(item, depth, counter));
  }
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [key, child] of Object.entries(value as Record<string, unknown>)) {
      out[key] = expandNode(child, depth, counter);
    }
    return out;
  }
  return value;
}

/** 展开值内全部嵌套 JSON 字符串（仅对象 / 数组叶子）。 */
export function expandNestedJson(value: unknown): NestedExpandResult {
  const counter = { count: 0 };
  return { value: expandNode(value, 0, counter), count: counter.count };
}

export interface TimestampConvertResult {
  value: unknown;
  count: number;
}

const MIN_TS = 1_000_000_000;
const MAX_TS = 10_000_000_000_000;
const MS_THRESHOLD = 1_000_000_000_000;
const DIGITS_RE = /^-?\d{10,13}$/;
const DATETIME_RE = /^\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}(:\d{2})?$/;
const ISO_PREFIX_RE = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/;

function pad2(value: number): string {
  return value < 10 ? `0${value}` : String(value);
}

function formatLocal(ms: number): string {
  const date = new Date(ms);
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())} ${pad2(
    date.getHours(),
  )}:${pad2(date.getMinutes())}:${pad2(date.getSeconds())}`;
}

function toMillis(value: number): number | null {
  if (!Number.isFinite(value)) return null;
  const abs = Math.abs(value);
  if (abs < MIN_TS || abs >= MAX_TS) return null;
  const truncated = Math.trunc(value);
  return abs >= MS_THRESHOLD ? truncated : truncated * 1000;
}

function convertToDateNode(value: unknown, counter: { count: number }): unknown {
  if (typeof value === "number" || (typeof value === "string" && DIGITS_RE.test(value.trim()))) {
    const ms = toMillis(typeof value === "number" ? value : Number(value.trim()));
    if (ms !== null) {
      counter.count += 1;
      return formatLocal(ms);
    }
    return value;
  }
  if (Array.isArray(value)) {
    return value.map((item) => convertToDateNode(item, counter));
  }
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [key, child] of Object.entries(value as Record<string, unknown>)) {
      out[key] = convertToDateNode(child, counter);
    }
    return out;
  }
  return value;
}

/** 时间戳 → 可读时间（YYYY-MM-DD HH:mm:ss，本地时区）；区间外数值原样保留。 */
export function convertTimestampsToDates(value: unknown): TimestampConvertResult {
  const counter = { count: 0 };
  return { value: convertToDateNode(value, counter), count: counter.count };
}

function parseDateTime(text: string): number | null {
  const trimmed = text.trim();
  if (!DATETIME_RE.test(trimmed) && !ISO_PREFIX_RE.test(trimmed)) return null;
  const normalized = trimmed.includes("T") ? trimmed : trimmed.replace(" ", "T");
  const ms = Date.parse(normalized);
  return Number.isNaN(ms) ? null : ms;
}

function convertToTsNode(value: unknown, counter: { count: number }): unknown {
  if (typeof value === "string") {
    const ms = parseDateTime(value);
    if (ms !== null) {
      counter.count += 1;
      return ms;
    }
    return value;
  }
  if (Array.isArray(value)) {
    return value.map((item) => convertToTsNode(item, counter));
  }
  if (value !== null && typeof value === "object") {
    const out: Record<string, unknown> = {};
    for (const [key, child] of Object.entries(value as Record<string, unknown>)) {
      out[key] = convertToTsNode(child, counter);
    }
    return out;
  }
  return value;
}

/** 可读时间 → 毫秒时间戳；普通字符串与纯日期原样保留。 */
export function convertDatesToTimestamps(value: unknown): TimestampConvertResult {
  const counter = { count: 0 };
  return { value: convertToTsNode(value, counter), count: counter.count };
}

/** 递归收集所有可展开容器的路径（供树视图「展开全部」）。 */
export function collectExpandablePaths(value: unknown, path: string, out: Record<string, boolean>): void {
  if (Array.isArray(value) && value.length > 0) {
    out[path] = true;
    value.forEach((item, index) => collectExpandablePaths(item, `${path}.${index}`, out));
  } else if (value !== null && typeof value === "object" && Object.keys(value).length > 0) {
    out[path] = true;
    for (const [key, child] of Object.entries(value as Record<string, unknown>)) {
      collectExpandablePaths(child, `${path}.${key}`, out);
    }
  }
}

export interface JsonPrecisionIssue {
  kind: "integer" | "decimal";
  token: string;
}

const MAX_SAFE_BIGINT = BigInt(Number.MAX_SAFE_INTEGER);

/**
 * 扫描 JSON 源文本中的数值 token，返回可能因 IEEE-754 双精度转换丢失精度的项：
 * 超出 ±(2^53-1) 的整数，或超过 15 位有效数字的小数/科学计数法。
 */
export function findJsonPrecisionIssues(input: string): JsonPrecisionIssue[] {
  const issues: JsonPrecisionIssue[] = [];
  let index = 0;
  while (index < input.length) {
    const ch = input[index];
    if (ch === '"') {
      index += 1;
      while (index < input.length) {
        if (input[index] === "\\") {
          index += 2;
          continue;
        }
        if (input[index] === '"') {
          index += 1;
          break;
        }
        index += 1;
      }
      continue;
    }
    if (ch === "-" || (ch !== undefined && ch >= "0" && ch <= "9")) {
      const start = index;
      if (input[index] === "-") index += 1;
      while (index < input.length && input[index]! >= "0" && input[index]! <= "9") index += 1;
      let hasFraction = false;
      if (input[index] === ".") {
        hasFraction = true;
        index += 1;
        while (index < input.length && input[index]! >= "0" && input[index]! <= "9") index += 1;
      }
      let hasExponent = false;
      if (input[index] === "e" || input[index] === "E") {
        hasExponent = true;
        index += 1;
        if (input[index] === "+" || input[index] === "-") index += 1;
        while (index < input.length && input[index]! >= "0" && input[index]! <= "9") index += 1;
      }
      const token = input.slice(start, index);
      if (!hasFraction && !hasExponent) {
        if (token.length <= 309) {
          try {
            const value = BigInt(token);
            if (value > MAX_SAFE_BIGINT || value < -MAX_SAFE_BIGINT) {
              issues.push({ kind: "integer", token });
            }
          } catch {
            /* 非数值 token：忽略 */
          }
        }
      } else {
        const mantissa = token.replace(/^[-+]/, "").split(/[eE]/)[0] ?? "";
        const digits = mantissa.replace(".", "").replace(/^0+/, "");
        if (digits.length > 15) issues.push({ kind: "decimal", token });
      }
      continue;
    }
    index += 1;
  }
  return issues;
}
