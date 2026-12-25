//! Markdown 预览管线共享预处理：Mermaid 围栏 → 内联 SVG data URI（按源码+主题缓存）。

import { signal } from "nsh";

import * as api from "./api";

const mermaidCache = signal<Record<string, string>>({});
const mermaidVersion = signal(0);
const mermaidPending = new Set<string>();

/** Mermaid 渲染缓存版本：异步 SVG 落地后自增，供外部预览缓存失效。 */
export function mermaidCacheVersion(): number {
  return mermaidVersion();
}

/** 把 ```mermaid / ~~~mermaid 围栏替换为已渲染的 SVG 图片；未命中时后台渲染并触发重绘。 */
export function preprocessMermaid(source: string, dark: boolean): string {
  if (!source.includes("```mermaid") && !source.includes("~~~mermaid")) return source;
  const cache = mermaidCache();
  const lines = source.split("\n");
  const out: string[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trimStart();
    const marker = trimmed.startsWith("```mermaid")
      ? "```"
      : trimmed.startsWith("~~~mermaid")
        ? "~~~"
        : null;
    if (!marker) {
      out.push(line);
      i += 1;
      continue;
    }
    const body: string[] = [];
    let closed = false;
    i += 1;
    while (i < lines.length) {
      if (lines[i].trimStart().startsWith(marker)) {
        closed = true;
        i += 1;
        break;
      }
      body.push(lines[i]);
      i += 1;
    }
    const bodyText = `${body.join("\n")}\n`;
    const key = `${dark ? "d" : "l"}:${bodyText}`;
    const uri = cache[key];
    if (closed && uri) {
      out.push(`![mermaid](${uri})`);
      continue;
    }
    out.push(line, ...body);
    if (closed) out.push(marker);
    if (closed && !uri && !mermaidPending.has(key)) {
      mermaidPending.add(key);
      void api
        .request<string | null>("markdown.mermaid", { source: bodyText, dark })
        .then((rendered) => {
          mermaidPending.delete(key);
          if (rendered) {
            mermaidCache.set({ ...mermaidCache(), [key]: rendered });
            mermaidVersion.set(mermaidVersion() + 1);
          }
        })
        .catch(() => {
          mermaidPending.delete(key);
        });
    }
  }
  return out.join("\n");
}
