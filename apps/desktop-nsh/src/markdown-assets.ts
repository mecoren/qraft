//! Markdown 本地图片资产（对齐 Tauri `markdown_assets` 契约）：
//! 粘贴 / 拖入的位图经 Rust `markdown.save_image` 落盘到 `app_data_dir/markdown_assets/`，
//! 源码以 `mdasset:<文件名>` 引用；预览 / 复制 / 导出前解析为 data URL（纯本地，零网络）。

import { signal } from "nsh";

import * as api from "./api";
import { bytesToBase64 } from "./clipboard-image";

const EXT_BY_MIME: Readonly<Record<string, string>> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/webp": "webp",
};

const MIME_BY_EXT: Readonly<Record<string, string>> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
};

const MAX_CACHE = 120;
const REF_PATTERN = /mdasset:([A-Za-z0-9._-]+)/g;

const cache = new Map<string, string>();
const pending = new Map<string, Promise<string | null>>();
const scheduled = new Set<string>();

/** 资产缓存版本：新增解析结果后自增，驱动预览刷新。 */
export const markdownAssetVersion = signal(0);

function bump(): void {
  markdownAssetVersion.set(markdownAssetVersion() + 1);
}

/** 从粘贴 / 拖入的图片 MIME 推断落盘扩展名；不支持的类型返回 null。 */
export function markdownImageExt(type: string): string | null {
  return EXT_BY_MIME[type.toLowerCase()] ?? null;
}

/** 清空会话缓存（测试用）。 */
export function clearMarkdownAssetCache(): void {
  cache.clear();
  pending.clear();
  scheduled.clear();
  bump();
}

function remember(name: string, dataUri: string): void {
  if (cache.has(name)) cache.delete(name);
  cache.set(name, dataUri);
  while (cache.size > MAX_CACHE) {
    const oldest = cache.keys().next().value;
    if (oldest === undefined) break;
    cache.delete(oldest);
  }
}

/** 异步读取单个资产为 data URL（带会话缓存与去重）。缺失返回 null。 */
function loadAsset(name: string): Promise<string | null> {
  const hit = cache.get(name);
  if (hit) return Promise.resolve(hit);
  const inflight = pending.get(name);
  if (inflight) return inflight;
  const task = api
    .request<string>("markdown.read_image", { name })
    .then((base64) => {
      const ext = (name.split(".").pop() ?? "png").toLowerCase();
      const uri = `data:${MIME_BY_EXT[ext] ?? "image/png"};base64,${base64}`;
      remember(name, uri);
      return uri;
    })
    .catch(() => null)
    .finally(() => pending.delete(name));
  pending.set(name, task);
  return task;
}

/** 收集文本中的 `mdasset:` 资产名（去重）。 */
export function markdownAssetNames(markdown: string): string[] {
  const names = new Set<string>();
  for (const match of markdown.matchAll(REF_PATTERN)) {
    if (match[1]) names.add(match[1]);
  }
  return Array.from(names);
}

/** 同步解析：命中缓存立即替换；未命中的资产后台读取完成后自增版本触发重渲染。 */
export function resolveMarkdownAssetsSync(markdown: string): string {
  if (!markdown.includes("mdasset:")) return markdown;
  const missing: string[] = [];
  const resolved = markdown.replace(REF_PATTERN, (whole, name: string) => {
    const uri = cache.get(name);
    if (uri) return uri;
    if (!pending.has(name) && !scheduled.has(name)) {
      scheduled.add(name);
      missing.push(name);
    }
    return whole;
  });
  if (missing.length > 0) {
    setTimeout(() => {
      void Promise.all(missing.map((name) => loadAsset(name))).then((loaded) => {
        for (const name of missing) scheduled.delete(name);
        if (loaded.some((uri) => uri !== null)) bump();
      });
    }, 0);
  }
  return resolved;
}

/** 异步全量解析（HTML 导出 / 复制用）：等待所有引用读取完成后替换。 */
export async function resolveMarkdownAssets(markdown: string): Promise<string> {
  const names = markdownAssetNames(markdown);
  if (names.length === 0) return markdown;
  await Promise.all(names.map((name) => loadAsset(name)));
  return markdown.replace(REF_PATTERN, (whole, name: string) => cache.get(name) ?? whole);
}

/** 把已解析的 data URL 还原为 `mdasset:` 引用（WYSIWYG 写回时使用）。 */
export function restoreMarkdownAssets(markdown: string): string {
  let next = markdown;
  for (const [name, uri] of cache) {
    if (next.includes(uri)) next = next.split(uri).join(`mdasset:${name}`);
  }
  return next;
}

/** 保存一张图片字节并返回可插入的 Markdown 引用；写盘失败时内联 data URL 兜底。 */
export async function saveMarkdownImageBytes(
  bytes: Uint8Array,
  mime = "image/png",
): Promise<string | null> {
  const ext = markdownImageExt(mime);
  if (!ext || bytes.length === 0) return null;
  const base64 = bytesToBase64(bytes);
  const mimeOut = MIME_BY_EXT[ext] ?? "image/png";
  try {
    const name = await api.request<string>("markdown.save_image", { base64, ext });
    if (name) {
      remember(name, `data:${mimeOut};base64,${base64}`);
      bump();
      return `![image](mdasset:${name})`;
    }
  } catch {
    // 写盘失败：走内联 data URL
  }
  return `![image](data:${mimeOut};base64,${base64})`;
}

/** 保存一张粘贴 / 拖入的图片文件并返回 Markdown 引用。 */
export async function saveMarkdownImageFile(file: File): Promise<string | null> {
  if (!markdownImageExt(file.type)) return null;
  const bytes = new Uint8Array(await file.arrayBuffer());
  return saveMarkdownImageBytes(bytes, file.type);
}
