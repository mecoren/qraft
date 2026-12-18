//! 工具目录：数据来自 Rust `qraft-native`（与 Tauri / GPUI 同源生成物），
//! 前端只负责按当前语言显示、分类过滤与模糊搜索。

import { boot, type CatalogEntry, type CategoryInfo } from "./api";
import { lang } from "./i18n";

export type CategoryId =
  | "encoder"
  | "tester"
  | "formatter"
  | "generator"
  | "graphic"
  | "editor"
  | "text"
  | "converter";

export type Entry = CatalogEntry;

export function entries(): CatalogEntry[] {
  return boot().catalog;
}

export function categories(): CategoryInfo[] {
  return boot().categories;
}

export function defaultToolId(): string {
  return boot().defaultToolId;
}

export function find(id: string): CatalogEntry | undefined {
  return entries().find((entry) => entry.id === id);
}

export function tools(): CatalogEntry[] {
  return entries().filter((entry) => !entry.special);
}

export function visibleTools(): CatalogEntry[] {
  return tools();
}

export function byCategory(category: string): CatalogEntry[] {
  return tools().filter((entry) => entry.category === category);
}

export function displayName(entry: CatalogEntry): string {
  return lang() === "en-US" ? entry.nameEn : entry.nameZh;
}

export function displayDescription(entry: CatalogEntry): string {
  return lang() === "en-US" ? entry.descriptionEn : entry.descriptionZh;
}

export function categoryById(id: string): CategoryInfo | undefined {
  return categories().find((category) => category.id === id);
}

export function categoryLabel(category: CategoryInfo): string {
  return lang() === "en-US" ? category.labelEn : category.labelZh;
}

export function displayCategoryLabel(category: CategoryInfo): string {
  return categoryLabel(category);
}

export function popoutSize(entry: CatalogEntry): [number, number] {
  return entry.popoutSize ?? [900, 640];
}

/* ------------------------------- 搜索（与 Rust catalog::search 同算法） ------------------------------- */

function isWordBoundary(prev: string | undefined, cur: string): boolean {
  const isAlnum = (ch: string) => /[0-9A-Za-z]/.test(ch);
  return isAlnum(cur) && (prev === undefined || !isAlnum(prev));
}

function fuzzyScore(query: string, target: string): number | null {
  if (query.length === 0) return 0;
  const q = query.toLowerCase();
  const t = target.toLowerCase();
  if (q.length > t.length) return null;
  const qChars = Array.from(q);
  const tChars = Array.from(t);
  const index = t.indexOf(q);
  if (index >= 0) {
    const charIndex = Array.from(t.slice(0, index)).length;
    return 100 + Math.max(0, 40 - charIndex * 4) + Math.max(0, 20 - Math.floor(tChars.length / 5));
  }
  let score = 0;
  let cursor = 0;
  let lastMatched: number | null = null;
  let run = 0;
  for (let qi = 0; qi < qChars.length; qi += 1) {
    const qc = qChars[qi];
    let found = -1;
    for (let i = cursor; i < tChars.length; i += 1) {
      if (tChars[i] === qc) {
        found = i;
        break;
      }
    }
    if (found < 0) return null;
    if (qi > 0 && lastMatched !== null && found === lastMatched + 1) {
      run += 1;
      score += 4 * run;
    } else {
      run = 0;
      score += 1;
    }
    if (isWordBoundary(found > 0 ? tChars[found - 1] : undefined, qc)) score += 6;
    if (found === 0) score += 4;
    if (lastMatched !== null && found > lastMatched + 9) score -= 2;
    lastMatched = found;
    cursor = found + 1;
  }
  score += Math.max(0, 12 - Math.floor(tChars.length / 12));
  return score;
}

/** 全目录模糊搜索（按相关度降序，同分保持目录顺序）。 */
export function search(query: string): CatalogEntry[] {
  const q = query.trim().toLowerCase();
  if (!q) return entries();
  const scored = entries()
    .map((entry, order) => {
      const target = [
        entry.nameZh,
        entry.nameEn,
        entry.descriptionZh,
        entry.descriptionEn,
        ...entry.keywords,
      ].join(" ");
      const score = fuzzyScore(q, target);
      return score === null ? null : { entry, score, order };
    })
    .filter((item): item is { entry: CatalogEntry; score: number; order: number } => item !== null);
  scored.sort((a, b) => b.score - a.score || a.order - b.order);
  return scored.map((item) => item.entry);
}
