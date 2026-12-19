//! 字符命名风格转换：kebab-case / SNAKE_CASE / Camel Case / CamelCase /
//! camelCase / snake_case / space case 循环切换与大小写切换（与 Tauri 同口径）。

export type NamingConventionId =
  | "kebab-case"
  | "SNAKE_CASE"
  | "Camel Case"
  | "CamelCase"
  | "camelCase"
  | "snake_case"
  | "space case";

interface NamingConvention {
  id: NamingConventionId;
  detect: (text: string) => boolean;
  convert: (words: string[]) => string;
}

function capitalize(word: string): string {
  if (!word) return word;
  return word[0].toUpperCase() + word.slice(1).toLowerCase();
}

export const NAMING_CONVENTIONS: NamingConvention[] = [
  {
    id: "kebab-case",
    detect: (text) => /^[a-z0-9]+(-[a-z0-9]+)+$/.test(text),
    convert: (words) => words.map((w) => w.toLowerCase()).join("-"),
  },
  {
    id: "SNAKE_CASE",
    detect: (text) => /^[A-Z0-9]+(_[A-Z0-9]+)+$/.test(text),
    convert: (words) => words.map((w) => w.toUpperCase()).join("_"),
  },
  {
    id: "Camel Case",
    detect: (text) => /^[A-Z][a-z0-9]*([ ][A-Z][a-z0-9]*)+$/.test(text),
    convert: (words) => words.map((w) => capitalize(w)).join(" "),
  },
  {
    id: "CamelCase",
    detect: (text) => /^[A-Z][a-zA-Z0-9]*([A-Z][a-zA-Z0-9]*)+$/.test(text),
    convert: (words) => words.map((w) => capitalize(w)).join(""),
  },
  {
    id: "camelCase",
    detect: (text) => /^[a-z][a-z0-9]*([A-Z][a-zA-Z0-9]*)+$/.test(text),
    convert: (words) => words.map((w, i) => (i === 0 ? w.toLowerCase() : capitalize(w))).join(""),
  },
  {
    id: "snake_case",
    detect: (text) => /^[a-z0-9]+(_[a-z0-9]+)+$/.test(text),
    convert: (words) => words.map((w) => w.toLowerCase()).join("_"),
  },
  {
    id: "space case",
    detect: (text) => /^[a-z0-9]+([ ][a-z0-9]+)+$/.test(text),
    convert: (words) => words.map((w) => w.toLowerCase()).join(" "),
  },
];

const CONVENTION_MAP = new Map<string, NamingConvention>(
  NAMING_CONVENTIONS.map((convention) => [convention.id, convention]),
);

export const DEFAULT_NAMING_ENABLED: string[] = [
  "SNAKE_CASE",
  "CamelCase",
  "camelCase",
  "snake_case",
];
export const DEFAULT_NAMING_ORDER: string[] = [
  "snake_case",
  "camelCase",
  "SNAKE_CASE",
  "CamelCase",
  "kebab-case",
  "space case",
  "Camel Case",
];

export function splitWords(text: string): string[] {
  return text
    .split(/[\s_-]+/)
    .flatMap((segment) =>
      segment
        .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
        .replace(/([A-Z]+)([A-Z][a-z0-9]+)/g, "$1 $2")
        .split(" "),
    )
    .filter((word) => word.length > 0);
}

export function toggleCase(text: string): string {
  if (text === text.toUpperCase()) return text.toLowerCase();
  return text.toUpperCase();
}

export function cycleNamingCase(text: string, enabled: string[], order: string[]): string {
  if (enabled.length === 0) return toggleCase(text);
  const ordered = order
    .filter((id) => enabled.includes(id))
    .filter((id, index, arr) => arr.indexOf(id) === index);
  if (ordered.length === 0) return toggleCase(text);
  const current = NAMING_CONVENTIONS.find((convention) => convention.detect(text));
  let startIndex = 0;
  if (current && ordered.includes(current.id)) {
    startIndex = (ordered.indexOf(current.id) + 1) % ordered.length;
  }
  const nextConvention = CONVENTION_MAP.get(ordered[startIndex]);
  if (!nextConvention) return toggleCase(text);
  const words = splitWords(text);
  if (words.length === 0) return text;
  return nextConvention.convert(words);
}
