//! 双语 i18n：zh-CN 为源语言，en-US 由 Rust 生成表提供；`t()` 读取 `lang` 信号，
//! 任何调用它的 JSX 表达式都会在切换语言时重新求值。

import { signal } from "nsh";

import { setNativeLanguage, tr as nativeTr } from "./api";

export type Lang = "zh-CN" | "en-US";

export const lang = signal<Lang>("zh-CN");

function normalize(value: string): Lang {
  return value.trim().toLowerCase().startsWith("en") ? "en-US" : "zh-CN";
}

/** 设置当前语言（同时更新 Rust 侧标志，供工具错误与示例文案使用）。 */
export function setLang(next: string): Lang {
  const normalized = normalize(next);
  setNativeLanguage(normalized);
  lang.set(normalized);
  return normalized;
}

/** 翻译：先读语言信号以便订阅，再查询 Rust 表；未命中回退原文。 */
export function t(key: string): string {
  lang();
  return nativeTr(key);
}

/** 在中英文成对文案中取当前语言值。 */
export function pick(zh: string, en: string): string {
  return lang() === "en-US" ? en : zh;
}

export function isEnglish(): boolean {
  return lang() === "en-US";
}

/** 替换 `{{count}}` / `{{query}}` / `{{message}}` / `{{percent}}` 等命名占位符与 `{}`。 */
export function tFmt(key: string, args: string[]): string {
  let out = t(key);
  for (const arg of args) {
    const named = /\{\{[A-Za-z0-9_]+\}\}/.exec(out);
    if (named) {
      out = out.slice(0, named.index) + arg + out.slice(named.index + named[0].length);
      continue;
    }
    const index = out.indexOf("{}");
    if (index >= 0) out = out.slice(0, index) + arg + out.slice(index + 2);
  }
  return out;
}
