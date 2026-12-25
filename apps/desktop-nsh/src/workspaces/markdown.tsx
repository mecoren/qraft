//! Markdown 工作区：多文档标签、源码 / 分屏 / 预览、大纲联动、5 套排版主题、
//! Mermaid 围栏 → 原生 SVG 图片、KaTeX 公式（nsh-base `math`）、HTML / Markdown 导出
//! 与与 GPUI 同 key 的 `tool_prefs` 持久化。

import { Clipboard, Scroll, Text, View, colorScheme, effect, signal, token } from "nsh";
import {
  Editor,
  ResizablePanel,
  ResizablePanelGroup,
  RichEditor,
  StarterKit,
  TableKit,
  TextView,
  command,
  createRichEditor,
  markdown as markdownPlugin,
  search as richSearch,
  toggleMark,
  type EditorRef,
  type EditorSearchResult,
  type RichCommand,
  type RichEditorRef,
  type RichEditorSession,
  type RichNodeJSON,
} from "nsh/base";

import * as api from "../api";
import type { CatalogEntry } from "../api";
import { showEditorContextMenu } from "../editor-context-menu";
import { pick, t } from "../i18n";
import {
  markdownAssetVersion,
  resolveMarkdownAssets,
  resolveMarkdownAssetsSync,
  restoreMarkdownAssets,
  saveMarkdownImageBytes,
  saveMarkdownImageFile,
} from "../markdown-assets";
import { toast, toastError } from "../state";
import { Btn, Icon, SmallField, Segmented } from "../ui";
import {
  ActionButton,
  CloseConfirmBar,
  PanelHeader,
  StatusBar,
  TabStrip,
  ToolHeader,
  WorkspaceToolbar,
} from "../workspace-chrome";

const DOCS_PREF_KEY = "markdown_preview_docs_v1";
const UI_PREF_KEY = "markdown_editor_ui_v1";
const MAX_MARKDOWN_BYTES = 20 * 1024 * 1024;
const OUTLINE_WIDTH_DEFAULT = 220;
const OUTLINE_WIDTH_MIN = 160;
const OUTLINE_WIDTH_MAX = 420;
const FONT_DEFAULT = 13;

type ViewMode = "split" | "source" | "preview" | "wysiwyg";
type PreviewTheme = "qraft" | "github" | "newsprint" | "pixyll" | "night";

const PREVIEW_THEMES: Array<{ id: PreviewTheme; zh: string; en: string }> = [
  { id: "qraft", zh: "Qraft", en: "Qraft" },
  { id: "github", zh: "GitHub", en: "GitHub" },
  { id: "newsprint", zh: "报刊", en: "Newsprint" },
  { id: "pixyll", zh: "Pixyll", en: "Pixyll" },
  { id: "night", zh: "夜间", en: "Night" },
];

export interface OutlineItem {
  level: number;
  text: string;
  line: number;
}

interface MdDoc {
  id: number;
  title: string;
  autoTitle: string | null;
  pinned: boolean;
  content: string;
  savedContent: string | null;
  path: string | null;
  mtimeMs: number | null;
  encoding: string;
}

interface MdState {
  docs: MdDoc[];
  active: number | null;
  mode: ViewMode;
  theme: PreviewTheme;
  outlineOpen: boolean;
  outlineListOpen: boolean;
  outlineWidth: number;
  closeConfirm: number | null;
  conflict: { id: number; path: string } | null;
  rename: { id: number; value: string } | null;
  cursorLine: number;
  cursorCol: number;
  selectionChars: number;
  hydrated: boolean;
}

let markdownEditorGetter: (() => EditorRef | undefined) | undefined;

/** Markdown 源码查找条（Ctrl+F；与文本编辑器查找不同：简单 next/prev + 高亮）。 */
export const mdFindOpen = signal(false);
export const mdFindQuery = signal("");

export function shortcutMarkdownToggleFind(): void {
  const next = !mdFindOpen();
  mdFindOpen.set(next);
  if (!next) mdFindQuery.set("");
}

/** 标题栏 File 菜单可用状态。 */
export function markdownMenuState(): { hasDoc: boolean } {
  const state = markdownState();
  return {
    hasDoc: state.active !== null && state.docs.some((doc) => doc.id === state.active),
  };
}

function markdownEditor(): EditorRef | undefined {
  return markdownEditorGetter?.();
}

/* 所见即所得（nsh/base RichEditor）会话与视图引用：仅挂载期间有效。 */
let richSessionGetter: (() => RichEditorSession | undefined) | undefined;
let richRefGetter: (() => RichEditorRef | undefined) | undefined;
let richFlusher: (() => void) | undefined;

function richSession(): RichEditorSession | undefined {
  return richSessionGetter?.();
}

function flushWysiwyg(): void {
  richFlusher?.();
}

/** 富文本文档节点文本（递归拼接 text 子节点）。 */
function richNodeText(node: RichNodeJSON): string {
  if (typeof node.text === "string") return node.text;
  const children = (node.content ?? []) as RichNodeJSON[];
  let out = "";
  for (const child of children) out += richNodeText(child);
  return out;
}

/** ProseMirror 节点尺寸（用于把标题映射到文档位置）。 */
function richNodeSize(node: RichNodeJSON): number {
  if (typeof node.text === "string") return node.text.length;
  const children = (node.content ?? []) as RichNodeJSON[];
  if (children.length === 0) return 1;
  let size = 2;
  for (const child of children) size += richNodeSize(child);
  return size;
}

/** 富文本文档中的标题位置（顺序与 Markdown 源大纲一致）。 */
function richHeadingPositions(
  session: RichEditorSession,
): Array<{ level: number; text: string; pos: number }> {
  const doc = session.doc as RichNodeJSON;
  const out: Array<{ level: number; text: string; pos: number }> = [];
  let offset = 0;
  for (const node of (doc.content ?? []) as RichNodeJSON[]) {
    if (node.type === "heading") {
      const attrs = (node.attrs ?? {}) as Record<string, unknown>;
      out.push({
        level: Number(attrs.level ?? 1),
        text: richNodeText(node),
        pos: offset + 1,
      });
    }
    offset += richNodeSize(node);
  }
  return out;
}

let nextId = 1;
function newId(): number {
  nextId += 1;
  return nextId;
}

function sampleDoc(id: number): MdDoc {
  const isEn = pick("zh", "en") === "en";
  const title = isEn ? "Welcome.md" : "欢迎.md";
  const content = isEn
    ? "---\ntitle: Qraft Markdown\nauthor: Qraft\ntags: [markdown, nsh]\n---\n\n# Qraft Markdown\n\nA **local-first** Markdown workspace built on NSH 0.11.\n\n## Features\n\n- Multi-document tabs with outline\n- Source / split / preview modes\n- Five typography themes\n- Native KaTeX math: $E = mc^2$\n\n> Tip: drop a `.md` file anywhere into the window to open it.\n\n```rust\nfn main() {\n    println!(\"Hello, Qraft\");\n}\n```\n\n| Feature | Status |\n| --- | --- |\n| Preview | Ready |\n| Export | HTML / MD |\n"
    : "---\ntitle: Qraft Markdown\nauthor: Qraft\ntags: [markdown, nsh]\n---\n\n# Qraft Markdown\n\n基于 NSH 0.11 的**本地优先** Markdown 工作区。\n\n## 功能\n\n- 多文档标签与大纲联动\n- 源码 / 分屏 / 预览三种视图\n- 5 套排版主题\n- 原生 KaTeX 公式：$E = mc^2$\n\n> 提示：把 `.md` 文件拖进窗口即可打开。\n\n```rust\nfn main() {\n    println!(\"Hello, Qraft\");\n}\n```\n\n| 功能 | 状态 |\n| --- | --- |\n| 预览 | 就绪 |\n| 导出 | HTML / MD |\n";
  return {
    id,
    title,
    autoTitle: title,
    pinned: false,
    content,
    savedContent: content,
    path: null,
    mtimeMs: null,
    encoding: "utf-8",
  };
}

const firstDoc = sampleDoc(1);

export const markdownState = signal<MdState>({
  docs: [firstDoc],
  active: firstDoc.id,
  mode: "split",
  theme: "qraft",
  outlineOpen: true,
  outlineListOpen: true,
  outlineWidth: OUTLINE_WIDTH_DEFAULT,
  closeConfirm: null,
  conflict: null,
  rename: null,
  cursorLine: 0,
  cursorCol: 0,
  selectionChars: 0,
  hydrated: false,
});

function patch(p: Partial<MdState>): void {
  markdownState.set({ ...markdownState(), ...p });
}

function isDirty(doc: MdDoc): boolean {
  return doc.savedContent !== null && doc.savedContent !== doc.content;
}

function clampOutlineWidth(width: number): number {
  if (!Number.isFinite(width)) return OUTLINE_WIDTH_DEFAULT;
  return Math.min(OUTLINE_WIDTH_MAX, Math.max(OUTLINE_WIDTH_MIN, width));
}

let persistTimer: ReturnType<typeof setTimeout> | null = null;

function schedulePersist(): void {
  if (persistTimer) return;
  persistTimer = setTimeout(() => {
    persistTimer = null;
    void persistDocsNow();
  }, 800);
}

async function persistDocsNow(): Promise<void> {
  if (persistTimer) {
    clearTimeout(persistTimer);
    persistTimer = null;
  }
  if (!markdownState().hydrated) return;
  const state = markdownState();
  const value = {
    docs: state.docs.map((doc) => ({
      id: String(doc.id),
      title: doc.title,
      autoTitle: doc.autoTitle,
      pinned: doc.pinned,
      content: doc.content,
      path: doc.path,
      encoding: doc.encoding || "utf-8",
      mtimeMs: doc.mtimeMs,
      savedContent: doc.savedContent,
    })),
    activeDocId: state.active === null ? null : String(state.active),
  };
  try {
    await api.request("prefs.save_tool", { key: DOCS_PREF_KEY, value });
  } catch {
    /* 持久化失败不阻塞编辑 */
  }
}

function persistUiNow(): void {
  const state = markdownState();
  void api
    .request("markdown.save_ui", {
      ui: {
        outlineWidth: clampOutlineWidth(state.outlineWidth),
        outlineOpen: state.outlineOpen,
        outlineListOpen: state.outlineListOpen,
        mode: state.mode,
        theme: state.theme,
      },
    })
    .catch(() => {});
}

/** 退出 / 关窗前冲刷未保存的 Markdown 草稿与 UI 偏好（憋掉 800ms 防抖）。 */
export async function flushMarkdownWorkspace(): Promise<void> {
  flushWysiwyg();
  await persistDocsNow();
  persistUiNow();
}

let hydrateStarted = false;

async function ensureHydrated(): Promise<void> {
  if (hydrateStarted) return;
  hydrateStarted = true;
  const before = markdownState();
  try {
    const [loaded, ui] = await Promise.all([
      api.request<{
        docs?: Array<{
          id: string;
          title: string;
          autoTitle?: string | null;
          pinned?: boolean;
          content?: string;
          path?: string | null;
          mtimeMs?: number | null;
          savedContent?: string | null;
          encoding?: string;
        }>;
        activeDocId?: string | null;
      } | null>("prefs.load_tool", { key: DOCS_PREF_KEY }),
      Promise.resolve(api.boot().markdownUi),
    ]);
    const docs: MdDoc[] = (loaded?.docs ?? []).map((doc) => {
      const parsed = Number.parseInt(doc.id, 10);
      const id = Number.isFinite(parsed) ? parsed : newId();
      if (id > nextId) nextId = id;
      return {
        id,
        title: doc.title,
        autoTitle: doc.autoTitle ?? null,
        pinned: doc.pinned ?? false,
        content: doc.content ?? "",
        savedContent: doc.savedContent ?? null,
        path: doc.path ?? null,
        mtimeMs: doc.mtimeMs ?? null,
        encoding: doc.encoding ?? "utf-8",
      };
    });
    const current = markdownState();
    const docsUntouched =
      current.docs === before.docs &&
      current.active === before.active &&
      current.docs.every((doc) => doc.content === (before.docs.find((item) => item.id === doc.id)?.content ?? doc.content));
    let active = current.active;
    if (docsUntouched && docs.length > 0) {
      const wanted = loaded?.activeDocId ? Number.parseInt(loaded.activeDocId, 10) : NaN;
      active = docs.find((doc) => doc.id === wanted)?.id ?? docs[0].id;
    }
    patch({
      hydrated: true,
      ...(docsUntouched && docs.length > 0 ? { docs, active } : {}),
      outlineWidth:
        current.outlineWidth === before.outlineWidth
          ? clampOutlineWidth(ui.outlineWidth ?? OUTLINE_WIDTH_DEFAULT)
          : current.outlineWidth,
      outlineOpen:
        current.outlineOpen === before.outlineOpen ? (ui.outlineOpen ?? true) : current.outlineOpen,
      outlineListOpen:
        current.outlineListOpen === before.outlineListOpen
          ? (ui.outlineListOpen ?? true)
          : current.outlineListOpen,
      mode: current.mode === before.mode ? (ui.mode ?? current.mode) : current.mode,
      theme: current.theme === before.theme ? (ui.theme ?? current.theme) : current.theme,
    });
  } catch {
    patch({ hydrated: true });
  }
}

/* ------------------------------- 大纲 / 统计 ------------------------------- */

/** 提取标题大纲（跳过围栏代码块；ATX 标题 `#`..`######`）。 */
export function outlineItems(source: string): OutlineItem[] {
  const items: OutlineItem[] = [];
  let fence: { ch: string; count: number } | null = null;
  const lines = source.split("\n");
  let start = 0;
  if (lines[0]?.trim() === "---") {
    for (let index = 1; index < lines.length; index += 1) {
      if (lines[index]?.trim() === "---") {
        start = index + 1;
        break;
      }
    }
  }
  for (let index = start; index < lines.length; index += 1) {
    const line = lines[index];
    const trimmed = line.trimStart();
    const indent = line.length - trimmed.length;
    const first = trimmed[0];
    const fenceChar = first === "`" || first === "~" ? first : null;
    if (fenceChar) {
      let count = 0;
      while (trimmed[count] === fenceChar) count += 1;
      if (count >= 3) {
        if (fence && fence.ch === fenceChar && count >= fence.count) {
          fence = null;
        } else if (!fence) {
          fence = { ch: fenceChar, count };
        }
        continue;
      }
    }
    if (fence || indent > 3) continue;
    let hashes = 0;
    while (trimmed[hashes] === "#") hashes += 1;
    if (hashes < 1 || hashes > 6) continue;
    const rest = trimmed.slice(hashes);
    if (rest !== "" && !rest.startsWith(" ") && !rest.startsWith("\t")) continue;
    const text = rest.trim().replace(/#+$/, "").trim();
    if (!text) continue;
    items.push({ level: hashes, text, line: index });
  }
  return items;
}

let outlineCache: { source: string; items: OutlineItem[] } | null = null;

/** 单文档大纲缓存：同一源码多次读取（大纲 / 计数 / 状态栏）不重复解析。 */
export function cachedOutlineItems(source: string): OutlineItem[] {
  if (outlineCache && outlineCache.source === source) return outlineCache.items;
  const items = outlineItems(source);
  outlineCache = { source, items };
  return items;
}

/** (字符数, 词数, 行数, 阅读分钟)。 */
export function documentStats(source: string): [number, number, number, number] {
  const chars = Array.from(source).length;
  let words = 0;
  let cjk = 0;
  let inWord = false;
  for (const ch of source) {
    const code = ch.codePointAt(0) ?? 0;
    const isCjk =
      (code >= 0x4e00 && code <= 0x9fff) ||
      (code >= 0x3400 && code <= 0x4dbf) ||
      (code >= 0x3040 && code <= 0x30ff) ||
      (code >= 0xac00 && code <= 0xd7af);
    if (isCjk) {
      cjk += 1;
      inWord = false;
    } else if (/[0-9A-Za-z_]/.test(ch)) {
      if (!inWord) {
        words += 1;
        inWord = true;
      }
    } else {
      inWord = false;
    }
  }
  const total = words + cjk;
  const minutes = Math.max(1, Math.ceil(total / 200));
  return [chars, total, source === "" ? 0 : source.split("\n").length, minutes];
}

let statsCache: { source: string; value: [number, number, number, number] } | null = null;

/** 文档统计缓存：同源码多次读取（工具栏行数 / 状态栏）不重复扫描全文。 */
export function cachedDocumentStats(source: string): [number, number, number, number] {
  if (statsCache && statsCache.source === source) return statsCache.value;
  const value = documentStats(source);
  statsCache = { source, value };
  return value;
}

/* ------------------------------- Mermaid 预处理 ------------------------------- */

const mermaidCache = signal<Record<string, string>>({});
const mermaidPending = new Set<string>();

function preprocessMermaid(source: string, dark: boolean): string {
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
          }
        })
        .catch(() => {
          mermaidPending.delete(key);
        });
    }
  }
  return out.join("\n");
}

/* ------------------------------- 预览主题 ------------------------------- */

interface PreviewPalette {
  background: string;
  foreground: string;
  muted: string;
  border: string;
  surface: string;
  primary: string;
}

function previewPalette(theme: PreviewTheme): PreviewPalette {
  switch (theme) {
    case "github":
      return {
        background: "#ffffff",
        foreground: "#1f2328",
        muted: "#656d76",
        border: "#d0d7de",
        surface: "#f6f8fa",
        primary: "#0969da",
      };
    case "newsprint":
      return {
        background: "#f5f2e8",
        foreground: "#1b1b1b",
        muted: "#5b5b5b",
        border: "#d8d0bd",
        surface: "#ece7d8",
        primary: "#8b3a1a",
      };
    case "pixyll":
      return {
        background: "#ffffff",
        foreground: "#333333",
        muted: "#777777",
        border: "#eeeeee",
        surface: "#f7f7f7",
        primary: "#0088cc",
      };
    case "night":
      return {
        background: "#16181d",
        foreground: "#e6e6e6",
        muted: "#9aa0a6",
        border: "#2c313a",
        surface: "#232730",
        primary: "#7aa2f7",
      };
    default:
      return {
        background: token("background"),
        foreground: token("foreground"),
        muted: token("muted-foreground"),
        border: token("border"),
        surface: token("muted"),
        primary: token("primary"),
      };
  }
}

function previewIsDark(theme: PreviewTheme): boolean {
  if (theme === "night") return true;
  if (theme === "qraft") return colorScheme() === "dark";
  return false;
}

/* ------------------------------- 文档动作 ------------------------------- */

export async function openMarkdownPath(path: string): Promise<void> {
  try {
    const file = await api.request<{
      content: string;
      bytes: number;
      mtimeMs: number;
      encoding: string;
    }>("files.read_text_encoded", {
      path,
      maxBytes: MAX_MARKDOWN_BYTES,
      encoding: "",
    });
    const state = markdownState();
    const existing = state.docs.find((doc) => doc.path === path);
    if (existing) {
      patch({ active: existing.id, closeConfirm: null, rename: null, conflict: null });
      return;
    }
    const doc: MdDoc = {
      id: newId(),
      title: api.fileTitle(path),
      autoTitle: null,
      pinned: false,
      content: file.content,
      savedContent: file.content,
      path,
      mtimeMs: file.mtimeMs,
      encoding: file.encoding || "utf-8",
    };
    patch({
      docs: [...state.docs, doc],
      active: doc.id,
      closeConfirm: null,
      rename: null,
      conflict: null,
    });
    void persistDocsNow();
  } catch (error) {
    toastError(error);
  }
}

export async function openMarkdownDialog(): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: "Markdown",
      extensions: ["md", "markdown"],
      multiple: true,
    });
    for (const path of paths) await openMarkdownPath(path);
  } catch (error) {
    toastError(error);
  }
}

export function newMarkdownTab(): void {
  const title = t("未命名.md");
  const doc: MdDoc = {
    id: newId(),
    title,
    autoTitle: title,
    pinned: false,
    content: "",
    savedContent: "",
    path: null,
    mtimeMs: null,
    encoding: "utf-8",
  };
  const state = markdownState();
  patch({
    docs: [...state.docs, doc],
    active: doc.id,
    closeConfirm: null,
    rename: null,
    conflict: null,
  });
  void persistDocsNow();
}

function selectMarkdownTab(id: number): void {
  if (markdownState().docs.some((doc) => doc.id === id)) {
    patch({ active: id, closeConfirm: null, rename: null, conflict: null });
    void checkMarkdownExternalChange();
  }
}

/** 激活 / 轮询时检测活动标签是否被外部修改（与编辑器同口径）。 */
export async function checkMarkdownExternalChange(): Promise<void> {
  const state = markdownState();
  if (state.conflict) return;
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc?.path || doc.mtimeMs === null) return;
  try {
    const stat = await api.request<{ exists: boolean; mtimeMs: number }>("files.stat", {
      path: doc.path,
    });
    if (!stat.exists) return;
    if (stat.mtimeMs !== doc.mtimeMs) {
      patch({ conflict: { id: doc.id, path: doc.path } });
    }
  } catch {
    /* 外部变更检查失败不阻塞编辑 */
  }
}

export function requestCloseMarkdownTab(id: number): void {
  flushWysiwyg();
  const doc = markdownState().docs.find((item) => item.id === id);
  if (doc && isDirty(doc)) {
    patch({ closeConfirm: id });
  } else {
    closeMarkdownNow(id);
  }
}

function closeMarkdownNow(id: number): void {
  const state = markdownState();
  let docs = state.docs.filter((doc) => doc.id !== id);
  let active = state.active;
  if (docs.length === 0) {
    const sample = sampleDoc(newId());
    docs = [sample];
    active = sample.id;
  } else if (active === id) {
    active = docs[docs.length - 1].id;
  }
  patch({
    docs,
    active,
    closeConfirm: null,
    rename: null,
    conflict: state.conflict?.id === id ? null : state.conflict,
  });
  void persistDocsNow();
}

function toggleMarkdownPin(id: number): void {
  const state = markdownState();
  const docs = state.docs
    .map((item) => (item.id === id ? { ...item, pinned: !item.pinned } : item))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned));
  patch({ docs });
  void persistDocsNow();
}

function moveMarkdownTab(id: number, direction: -1 | 1): void {
  const state = markdownState();
  const docs = [...state.docs];
  const index = docs.findIndex((doc) => doc.id === id);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= docs.length) return;
  if (docs[index].pinned !== docs[target].pinned) return;
  [docs[index], docs[target]] = [docs[target], docs[index]];
  patch({ docs });
  void persistDocsNow();
}

function reorderMarkdownTab(id: number, targetIndex: number): void {
  const state = markdownState();
  const docs = [...state.docs];
  const from = docs.findIndex((doc) => doc.id === id);
  if (from < 0 || targetIndex < 0 || targetIndex >= docs.length || from === targetIndex) return;
  if (docs[from].pinned !== docs[targetIndex].pinned) return;
  const [item] = docs.splice(from, 1);
  docs.splice(targetIndex, 0, item);
  patch({ docs });
  void persistDocsNow();
}

function renameMarkdownTab(id: number): void {
  const target = markdownState().docs.find((item) => item.id === id);
  if (target) patch({ rename: { id, value: target.title } });
}

function activeDoc(): MdDoc | undefined {
  const state = markdownState();
  if (state.active === null) return undefined;
  return state.docs.find((doc) => doc.id === state.active);
}

function updateActiveContent(text: string): void {
  const state = markdownState();
  if (state.active === null) return;
  updateDocContent(state.active, text);
}

/** 未命名文档自动标题：取首行（去标题井号），过短不采纳、过长截断（对齐 Tauri `deriveMdTitle`）。 */
function deriveMarkdownTitle(content: string): string | null {
  for (const line of parseFrontMatter(content).body.split("\n")) {
    const heading = /^#{1,6}\s+(.*)$/.exec(line.trim());
    const text = (heading ? heading[1] : line.trim()).trim();
    if (!text) continue;
    if (Array.from(text).length <= 4) return null;
    const chars = Array.from(text);
    return chars.length > 40 ? `${chars.slice(0, 40).join("")}…` : text;
  }
  return null;
}

function updateDocContent(id: number, text: string): void {
  const state = markdownState();
  const doc = state.docs.find((item) => item.id === id);
  if (!doc || doc.content === text) return;
  let title = doc.title;
  if (
    !doc.path &&
    doc.autoTitle !== null &&
    doc.title === doc.autoTitle &&
    /^(未命名|Untitled)\.md$/i.test(doc.autoTitle)
  ) {
    const derived = deriveMarkdownTitle(text);
    if (derived) title = derived;
  }
  patch({
    docs: state.docs.map((item) => (item.id === id ? { ...item, content: text, title } : item)),
  });
  schedulePersist();
}

function saveDialogName(doc: MdDoc): string {
  return doc.title.endsWith(".md") || doc.title.endsWith(".markdown")
    ? doc.title
    : `${doc.title}.md`;
}

async function writeMarkdownFile(
  id: number,
  rawPath: string,
  saveAndClose: boolean,
  force = false,
): Promise<void> {
  flushWysiwyg();
  const doc = markdownState().docs.find((item) => item.id === id);
  if (!doc) return;
  let path = rawPath;
  if (api.extensionOf(path) === "") path = `${path}.md`;
  const expectedMtimeMs = doc.path === path && !force ? (doc.mtimeMs ?? 0) : 0;
  const snapshot = doc.content;
  let saved: { bytes: number; mtimeMs: number };
  try {
    saved = await api.request<{ bytes: number; mtimeMs: number }>("files.write_text_encoded", {
      path,
      content: snapshot,
      encoding: doc.encoding || "utf-8",
      expectedMtimeMs,
      force,
    });
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (expectedMtimeMs > 0 && message.includes("ERR_FILE_MODIFIED")) {
      patch({ conflict: { id, path } });
      return;
    }
    toastError(error);
    return;
  }
  patch({
    conflict: markdownState().conflict?.id === id ? null : markdownState().conflict,
  });
  toast("success", t("已保存"));
  if (saveAndClose) {
    closeMarkdownNow(id);
    return;
  }
  const state = markdownState();
  patch({
    docs: state.docs.map((item) =>
      item.id === id
          ? {
            ...item,
            path,
            title: api.fileTitle(path),
            savedContent: snapshot,
            mtimeMs: saved.mtimeMs,
          }
        : item,
    ),
  });
  void persistDocsNow();
}

/** 保存冲突后从磁盘重新载入当前 Markdown 文档。 */
async function reloadMarkdownDoc(id: number): Promise<void> {
  const doc = markdownState().docs.find((item) => item.id === id);
  if (!doc?.path) return;
  try {
    const file = await api.request<{ content: string; mtimeMs: number; encoding: string }>(
      "files.read_text_encoded",
      { path: doc.path, maxBytes: 20 * 1024 * 1024, encoding: "" },
    );
    patch({
      docs: markdownState().docs.map((item) =>
        item.id === id
          ? {
              ...item,
              content: file.content,
              savedContent: file.content,
              mtimeMs: file.mtimeMs,
              encoding: file.encoding || item.encoding || "utf-8",
            }
          : item,
      ),
      conflict: null,
    });
  } catch (error) {
    toastError(error);
  }
}

export function saveMarkdownActive(): void {
  flushWysiwyg();
  const doc = activeDoc();
  if (!doc) return;
  if (doc.path) {
    void writeMarkdownFile(doc.id, doc.path, false);
  } else {
    void saveMarkdownAs(doc.id);
  }
}

/** 菜单 / 快捷键：另存为当前 Markdown 文档。 */
export function saveMarkdownAsActive(): void {
  flushWysiwyg();
  const doc = activeDoc();
  if (doc) void saveMarkdownAs(doc.id);
}

/** 菜单 / 快捷键：关闭当前 Markdown 标签（脏文档进入三选确认）。 */
export function closeMarkdownActive(): void {
  flushWysiwyg();
  const state = markdownState();
  if (state.active !== null) requestCloseMarkdownTab(state.active);
}

async function saveMarkdownAs(id: number): Promise<void> {
  flushWysiwyg();
  const doc = markdownState().docs.find((item) => item.id === id);
  if (!doc) return;
  const closeAfter = markdownState().closeConfirm === id;
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: saveDialogName(doc),
      filterName: "Markdown",
      extensions: ["md", "markdown"],
    });
    if (!path) return;
    await writeMarkdownFile(id, path, closeAfter);
  } catch (error) {
    toastError(error);
  }
}

function setMode(mode: ViewMode): void {
  patch({ mode });
  persistUiNow();
}

function setPreviewTheme(theme: PreviewTheme): void {
  patch({ theme });
  persistUiNow();
}

function toggleOutline(): void {
  patch({ outlineOpen: !markdownState().outlineOpen });
  persistUiNow();
}

function toggleOutlineList(): void {
  patch({ outlineListOpen: !markdownState().outlineListOpen });
  persistUiNow();
}

function confirmRename(): void {
  const state = markdownState();
  if (!state.rename) return;
  const title = state.rename.value.trim();
  if (!title) return;
  patch({
    docs: state.docs.map((doc) =>
      doc.id === state.rename?.id ? { ...doc, title, autoTitle: null } : doc,
    ),
    rename: null,
  });
  void persistDocsNow();
}

async function copyHtml(): Promise<void> {
  flushWysiwyg();
  const doc = activeDoc();
  if (!doc) return;
  try {
    const html = await api.request<string>("markdown.html", {
      title: doc.title,
      source: await resolveMarkdownAssets(doc.content),
    });
    await Clipboard.writeText(html);
    toast("success", t("已复制 HTML"));
  } catch (error) {
    toastError(error);
  }
}

async function exportHtml(): Promise<void> {
  flushWysiwyg();
  const doc = activeDoc();
  if (!doc) return;
  try {
    const html = await api.request<string>("markdown.html", {
      title: doc.title,
      source: await resolveMarkdownAssets(doc.content),
    });
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: `${doc.title}.html`,
      filterName: "HTML",
      extensions: ["html"],
    });
    if (!picked) return;
    const path = api.extensionOf(picked) === "" ? `${picked}.html` : picked;
    await api.request("files.write_text", { path, content: html });
    toast("success", t("已导出 HTML"));
  } catch (error) {
    toastError(error);
  }
}

/** 解析 YAML front matter（文档开头 `---` 包围的简单 key: value 元数据）。 */
export interface FrontMatter {
  raw: string;
  body: string;
  meta: Array<{ key: string; value: string }>;
}

export function parseFrontMatter(source: string): FrontMatter {
  const match = /^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/.exec(source);
  if (!match) return { raw: "", body: source, meta: [] };
  const meta = match[1]
    .split(/\r?\n/)
    .map((line) => {
      const index = line.indexOf(":");
      if (index <= 0) return null;
      const key = line.slice(0, index).trim();
      const value = line.slice(index + 1).trim();
      return key ? { key, value } : null;
    })
    .filter((item): item is { key: string; value: string } => item !== null);
  return { raw: match[0], body: source.slice(match[0].length), meta };
}

/** Markdown 富文本块中承载原始 HTML 块的语言标记（确保 HTML 在所见即所得中可编辑并原样回写）。 */
const HTML_BLOCK_LANG = "qraft-html";

const HTML_BLOCK_TAGS = new Set([
  "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption",
  "center", "col", "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt",
  "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2",
  "h3", "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend", "li",
  "link", "main", "menu", "menuitem", "nav", "noframes", "ol", "optgroup", "option", "p",
  "param", "pre", "script", "search", "section", "style", "summary", "table", "tbody",
  "td", "textarea", "tfoot", "th", "thead", "title", "tr", "track", "ul",
]);

function isHtmlBlockStart(line: string): boolean {
  const trimmed = line.trimStart();
  if (trimmed.startsWith("<!--") || trimmed.startsWith("<?") || trimmed.startsWith("<!")) {
    return true;
  }
  const match = /^<([A-Za-z][A-Za-z0-9-]*)(?:[\s/>]|$)/.exec(trimmed);
  return match !== null && HTML_BLOCK_TAGS.has(match[1].toLowerCase());
}

/** 收集从 `start` 开始的 HTML 块，返回 [结束下标, 块文本]。 */
function collectHtmlBlock(lines: string[], start: number): [number, string] {
  const first = lines[start];
  const lower = first.trimStart().toLowerCase();
  let endMarker: string | null = null;
  if (lower.startsWith("<!--")) endMarker = "-->";
  else if (lower.startsWith("<![cdata[")) endMarker = "]]>";
  else if (lower.startsWith("<?")) endMarker = "?>";
  else if (lower.startsWith("<!")) endMarker = ">";
  else {
    const rawEnd = /^<(script|pre|style|textarea)(?:[\s>]|$)/.exec(lower);
    if (rawEnd) endMarker = `</${rawEnd[1]}>`;
  }
  const block: string[] = [];
  let index = start;
  while (index < lines.length) {
    const line = lines[index];
    if (endMarker === null && index > start && line.trim() === "") break;
    block.push(line);
    index += 1;
    if (endMarker !== null && line.toLowerCase().includes(endMarker)) break;
  }
  return [index, block.join("\n")];
}

/** 把源码中的顶层 HTML 块编码为带 `qraft-html` 标记的代码块，供 RichEditor 直接编辑。 */
export function encodeHtmlBlocks(markdown: string): string {
  const lines = markdown.split("\n");
  const out: string[] = [];
  let fenceChar = "";
  let fenceLen = 0;
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    const fence = /^\s*(`{3,}|~{3,})(.*)$/.exec(line);
    if (fenceChar) {
      out.push(line);
      if (
        fence &&
        fence[1][0] === fenceChar &&
        fence[1].length >= fenceLen &&
        fence[2].trim() === ""
      ) {
        fenceChar = "";
        fenceLen = 0;
      }
      continue;
    }
    if (fence) {
      fenceChar = fence[1][0];
      fenceLen = fence[1].length;
      out.push(line);
      continue;
    }
    if (!isHtmlBlockStart(line)) {
      out.push(line);
      continue;
    }
    const [end, body] = collectHtmlBlock(lines, index);
    const longest = (body.match(/`+/g) ?? []).reduce((max, run) => Math.max(max, run.length), 0);
    const ticks = "`".repeat(Math.max(3, longest + 1));
    out.push(`${ticks}${HTML_BLOCK_LANG}`, body, ticks);
    index = end - 1;
  }
  return out.join("\n");
}

/** 把 RichEditor 序列化出的 `qraft-html` 代码块还原为原始 HTML 块。 */
export function decodeHtmlBlocks(markdown: string): string {
  const lines = markdown.split("\n");
  const out: string[] = [];
  for (let index = 0; index < lines.length; index += 1) {
    const open = /^\s*(`{3,}|~{3,})\s*qraft-html\s*$/.exec(lines[index]);
    if (!open) {
      out.push(lines[index]);
      continue;
    }
    const marker = open[1];
    index += 1;
    while (index < lines.length) {
      const close = /^\s*(`{3,}|~{3,})\s*$/.exec(lines[index]);
      if (
        close &&
        close[1][0] === marker[0] &&
        close[1].length >= marker.length
      ) {
        break;
      }
      out.push(lines[index]);
      index += 1;
    }
  }
  return out.join("\n");
}

async function wrapMarkdown(before: string, after: string, placeholder: string): Promise<void> {
  const editor = markdownEditor();
  if (!editor) return;
  const selected = (await editor.selectedText()) ?? "";
  editor.insert(`${before}${selected || placeholder}${after}`);
}

async function insertMarkdownBlock(template: string, placeholder: string): Promise<void> {
  const editor = markdownEditor();
  if (!editor) return;
  const selected = (await editor.selectedText()) ?? "";
  editor.insert(template.replace("$SELECTION", selected || placeholder));
}

async function copyRich(): Promise<void> {
  flushWysiwyg();
  const doc = activeDoc();
  if (!doc) return;
  try {
    const html = await api.request<string>("markdown.html", {
      title: doc.title,
      source: await resolveMarkdownAssets(doc.content),
    });
    await Clipboard.write({ text: doc.content, html });
    toast("success", pick("已复制富文本", "Copied rich text"));
  } catch (error) {
    toastError(error);
  }
}

/** 把粘贴进源码编辑器的图片落盘为本地资产并在光标处插入 `mdasset:` 引用。 */
async function insertPastedMarkdownImages(files: File[]): Promise<void> {
  const images = files.filter((file) => file.type.startsWith("image/"));
  if (images.length === 0) return;
  const docId = markdownState().active;
  const refs: string[] = [];
  for (const file of images) {
    const ref = await saveMarkdownImageFile(file);
    if (ref) refs.push(ref);
  }
  if (refs.length === 0 || docId === null || markdownState().active !== docId) return;
  markdownEditor()?.insert(refs.join("\n"));
  toast(
    "success",
    pick(`已保存 ${refs.length} 张图片到本地资产`, `Saved ${refs.length} image(s) to local assets`),
  );
}

async function exportMarkdown(): Promise<void> {
  flushWysiwyg();
  const doc = activeDoc();
  if (!doc) return;
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: saveDialogName(doc),
      filterName: "Markdown",
      extensions: ["md", "markdown"],
    });
    if (!picked) return;
    const path = api.extensionOf(picked) === "" ? `${picked}.md` : picked;
    await api.request("files.write_text", { path, content: doc.content });
    toast("success", t("已导出 Markdown"));
  } catch (error) {
    toastError(error);
  }
}

/* ------------------------------- 渲染 ------------------------------- */

export function MarkdownWorkspace(props: { entry: CatalogEntry }) {
  effect(() => {
    void ensureHydrated();
  });
  effect(() => {
    const timer = setInterval(() => void checkMarkdownExternalChange(), 4000);
    return () => clearInterval(timer);
  });
  let editorRef!: EditorRef;
  markdownEditorGetter = () => editorRef;
  const state = () => markdownState();
  const doc = () => activeDoc() ?? sampleDoc(state().active ?? 0);
  const isDirtyActive = () => isDirty(doc());
  const modeOptions = () => [
    { value: "source", label: t("源码") },
    { value: "split", label: t("分屏") },
    { value: "preview", label: t("预览") },
    { value: "wysiwyg", label: pick("所见", "WYSIWYG") },
  ];
  const tabs = () =>
    state().docs.map((item) => ({
      id: item.id,
      title: item.title,
      dirty: isDirty(item),
      pinned: item.pinned,
    }));
  const frontMatter = () => parseFrontMatter(doc().content);

  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <TabStrip
        tabs={tabs()}
        active={state().active ?? 0}
        onSelect={selectMarkdownTab}
        onClose={requestCloseMarkdownTab}
        onTogglePin={toggleMarkdownPin}
        onRename={renameMarkdownTab}
        onMove={moveMarkdownTab}
        onReorder={reorderMarkdownTab}
      />
      <WorkspaceToolbar>
        <ActionButton label={t("新建")} icon="file-plus" onPress={newMarkdownTab} />
        <ActionButton
          label={t("打开")}
          icon="folder-open"
          onPress={() => void openMarkdownDialog()}
        />
        <ActionButton label={t("保存")} icon="save" onPress={saveMarkdownActive} testID="md-save" />
        <ActionButton
          label={t("另存为")}
          onPress={() => {
            const current = activeDoc();
            if (current) void saveMarkdownAs(current.id);
          }}
        />
        <ActionButton
          label={t("重命名")}
          onPress={() => {
            const current = activeDoc();
            if (current) patch({ rename: { id: current.id, value: current.title } });
          }}
          testID="md-rename"
        />
        <Segmented
          options={modeOptions()}
          value={state().mode}
          onChange={(value) => setMode(value as ViewMode)}
          testID="md-mode"
          class="h-7"
        />
        <ActionButton
          label={state().outlineOpen ? t("隐藏大纲") : t("显示大纲")}
          onPress={toggleOutline}
          testID="md-toggle-outline"
        />
        <View class="flex-1" />
        <View class="flex-row items-center gap-0.5 shrink-0">
          <Each of={PREVIEW_THEMES} key={(theme) => theme.id}>
            {(theme) => {
              const item = theme();
              const active = () => state().theme === item.id;
              return (
                <Btn
                  variant="action"
                  onPress={() => setPreviewTheme(item.id)}
                  testID={`md-theme-${item.id}`}
                  class={`h-[26px] px-[7px] rounded-[6px] border ${
                    active() ? "border-primary bg-card" : "border-transparent"
                  } hover:bg-accent`}
                >
                  <Text
                    class={`text-[12px] ${
                      active() ? "text-primary" : "text-muted-foreground"
                    }`}
                  >
                    {pick(item.zh, item.en)}
                  </Text>
                </Btn>
              );
            }}
          </Each>
        </View>
      </WorkspaceToolbar>
      <If when={state().mode !== "preview"}>
        <MarkdownFormatBar />
      </If>
      <If when={frontMatter().meta.length > 0}>
        <View
          class="shrink-0 w-full flex-row flex-wrap items-center gap-1.5 px-3 py-1 border-b border-border bg-muted"
          testID="md-frontmatter"
        >
          <Text class="text-[11px] font-medium text-muted-foreground">Front Matter</Text>
          <Each of={frontMatter().meta} key={(entry) => entry.key}>
            {(entry) => (
              <View class="h-5 px-1.5 flex-row items-center gap-1 rounded-[5px] border border-border bg-card">
                <Text class="text-[11px] text-muted-foreground">{entry().key}</Text>
                <Text class="text-[11px] font-mono text-foreground">{entry().value}</Text>
              </View>
            )}
          </Each>
        </View>
      </If>
      <If when={state().rename !== null}>
        <RenameBar />
      </If>
      <If when={state().conflict !== null}>
        {() => {
          const conflict = state().conflict;
          if (!conflict) return <View />;
          return (
            <View
              class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
              testID="markdown-conflict-bar"
            >
              <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
                {pick("文件已被外部修改，保存冲突。", "File changed on disk; save conflict.")}
              </Text>
              <Btn
                variant="primary"
                onPress={() => {
                  patch({ conflict: null });
                  void writeMarkdownFile(conflict.id, conflict.path, false, true);
                }}
                class="h-7"
                testID="markdown-conflict-overwrite"
              >
                <Text class="text-[12px] text-primary-foreground">
                  {pick("覆盖保存", "Overwrite")}
                </Text>
              </Btn>
              <ActionButton
                label={pick("重新载入", "Reload")}
                onPress={() => void reloadMarkdownDoc(conflict.id)}
                testID="markdown-conflict-reload"
              />
              <ActionButton
                label={t("取消")}
                onPress={() => patch({ conflict: null })}
                testID="markdown-conflict-cancel"
              />
            </View>
          );
        }}
      </If>
      <If when={state().closeConfirm !== null}>
        {() => {
          const id = state().closeConfirm ?? 0;
          const target = state().docs.find((item) => item.id === id);
          return (
            <CloseConfirmBar
              title={target?.title ?? ""}
              onSaveClose={() => {
                if (target?.path) {
                  void writeMarkdownFile(id, target.path, true);
                } else {
                  void saveMarkdownAs(id);
                }
              }}
              onDiscard={() => closeMarkdownNow(id)}
              onCancel={() => patch({ closeConfirm: null })}
            />
          );
        }}
      </If>
      <View class="flex-1 min-h-0 w-full flex-row">
        <ResizablePanelGroup
          axis="horizontal"
          class="flex-1 min-h-0 w-full flex-row"
          handleClass="w-[2px] bg-border"
          handleAccessibilityLabel={t("调整分栏")}
        >
          <ResizablePanel
            size={clampOutlineWidth(state().outlineWidth)}
            minSize={OUTLINE_WIDTH_MIN}
            maxSize={OUTLINE_WIDTH_MAX}
            fixed
            visible={state().outlineOpen}
            onResize={({ size }) => {
              const width = clampOutlineWidth(size);
              if (Math.abs(width - state().outlineWidth) > 1) {
                patch({ outlineWidth: width });
                persistUiNow();
              }
            }}
            class="min-w-0 min-h-0 flex-col"
          >
            <OutlinePanel doc={doc} />
          </ResizablePanel>
          <ResizablePanel class="min-w-0 min-h-0 flex-col">
            <ResizablePanelGroup
              axis="horizontal"
              class="flex-1 min-h-0 w-full flex-row"
              handleClass="w-[2px] bg-border"
              handleAccessibilityLabel={t("调整分栏")}
            >
              <ResizablePanel
                minSize={200}
                visible={state().mode !== "preview" && state().mode !== "wysiwyg"}
                class="min-w-0 min-h-0 flex-col border-r border-border"
              >
                <PanelHeader title={t("Markdown 源码")}>
                  <Btn
                    variant="action"
                    onPress={shortcutMarkdownToggleFind}
                    class="h-[22px] px-1"
                    accessibilityLabel={t("查找")}
                    testID="md-find-toggle"
                  >
                    <Icon name="search" size={12} />
                  </Btn>
                  <Text class="text-[11px] font-mono text-muted-foreground">
                    {`${cachedDocumentStats(doc().content)[2]} ${t("行")}`}
                  </Text>
                </PanelHeader>
                <If when={mdFindOpen()}>
                  <View
                    class="h-9 shrink-0 w-full flex-row items-center gap-1.5 px-2 border-b border-border bg-muted"
                    testID="md-find-bar"
                  >
                    <SmallField
                      value={mdFindQuery()}
                      onChange={(value) => mdFindQuery.set(value)}
                      placeholder={t("查找")}
                      class="w-[200px]"
                      testID="md-find-query"
                    />
                    <ActionButton
                      label={t("上一个")}
                      onPress={() => markdownEditor()?.run("findPrevious")}
                      testID="md-find-prev"
                    />
                    <ActionButton
                      label={t("下一个")}
                      onPress={() => markdownEditor()?.run("findNext")}
                      testID="md-find-next"
                    />
                    <View class="flex-1" />
                    <ActionButton
                      label={t("关闭")}
                      icon="x"
                      onPress={shortcutMarkdownToggleFind}
                    />
                  </View>
                </If>
                <View
                  class="flex-1 min-h-0 w-full"
                  testID="markdown-source"
                  onContextMenu={(event: { pagePosition: { x: number; y: number } }) => {
                    showEditorContextMenu({
                      x: event.pagePosition.x,
                      y: event.pagePosition.y,
                      onFind: shortcutMarkdownToggleFind,
                      onFindSelection: () => {
                        void (async () => {
                          const selected = await markdownEditor()?.selectedText();
                          if (!selected || !selected.trim()) return;
                          mdFindOpen.set(true);
                          mdFindQuery.set(selected);
                        })();
                      },
                    });
                  }}
                >
                  <Editor
                    ref={editorRef}
                    language="markdown"
                    value={doc().content}
                    fontSize={FONT_DEFAULT}
                    lineHeight={FONT_DEFAULT + 7}
                    softWrap
                    readOnly={false}
                    search={
                      mdFindOpen() && mdFindQuery().trim() !== ""
                        ? { query: mdFindQuery() }
                        : undefined
                    }
                    onChange={({ value }) => updateActiveContent(value)}
                    onFindWithSelection={({ query }) => {
                      if (!query) return;
                      mdFindOpen.set(true);
                      mdFindQuery.set(query);
                    }}
                    onPaste={(event) => {
                      if (event.files.some((file) => file.type.startsWith("image/"))) {
                        void insertPastedMarkdownImages(event.files);
                      }
                    }}
                    onSelectionChange={({ selections }) => {
                      const primary = selections[selections.length - 1];
                      if (!primary) return;
                      const chars = selections.reduce((sum, selection) => {
                        if (selection.anchor.line === selection.head.line) {
                          return sum + Math.abs(selection.head.column - selection.anchor.column);
                        }
                        return sum;
                      }, 0);
                      const current = state();
                      if (
                        current.cursorLine !== primary.head.line ||
                        current.cursorCol !== primary.head.column ||
                        current.selectionChars !== chars
                      ) {
                        patch({
                          cursorLine: primary.head.line,
                          cursorCol: primary.head.column,
                          selectionChars: chars,
                        });
                      }
                    }}
                    class="flex-1 w-full h-full"
                  />
                </View>
              </ResizablePanel>
              <ResizablePanel
                visible={state().mode !== "source" && state().mode !== "wysiwyg"}
                class="min-w-0 min-h-0 flex-col"
              >
                <PreviewPanel doc={doc} />
              </ResizablePanel>
              <ResizablePanel
                visible={state().mode === "wysiwyg"}
                class="min-w-0 min-h-0 flex-col"
              >
                <WysiwygPanel doc={doc} />
              </ResizablePanel>
            </ResizablePanelGroup>
          </ResizablePanel>
        </ResizablePanelGroup>
      </View>
      <MarkdownStatusBar doc={doc} dirty={isDirtyActive()} />
    </View>
  );
}

function MarkdownFormatBar() {
  const isRich = () => markdownState().mode === "wysiwyg";
  const runRich = (cmd: RichCommand) => {
    const session = richSession();
    if (!session) return;
    session.run(cmd);
    flushWysiwyg();
  };
  const insertRich = (source: string) => {
    const session = richSession();
    if (!session) return;
    session.insertContent(source, "markdown");
    flushWysiwyg();
  };
  const action = (richAction: () => void, sourceAction: () => void) => () => {
    if (isRich()) {
      richAction();
      return;
    }
    sourceAction();
  };
  const button = (label: string, testID: string, onPress: () => void) => (
    <Btn variant="action" onPress={onPress} class="h-6 px-1.5 rounded-[5px]" testID={testID}>
      <Text class="text-[11px] text-foreground">{label}</Text>
    </Btn>
  );
  return (
    <View
      class="min-h-8 shrink-0 w-full flex-row flex-wrap items-center gap-0.5 px-2 py-0.5 border-b border-border bg-card"
      testID="md-format-bar"
    >
      {button(
        "H1",
        "md-fmt-h1",
        action(
          () => runRich(command("toggleHeading", { level: 1 })),
          () => markdownEditor()?.insert("# "),
        ),
      )}
      {button(
        "H2",
        "md-fmt-h2",
        action(
          () => runRich(command("toggleHeading", { level: 2 })),
          () => markdownEditor()?.insert("## "),
        ),
      )}
      {button(
        "H3",
        "md-fmt-h3",
        action(
          () => runRich(command("toggleHeading", { level: 3 })),
          () => markdownEditor()?.insert("### "),
        ),
      )}
      {button(
        pick("粗体", "Bold"),
        "md-fmt-bold",
        action(
          () => runRich(toggleMark("bold")),
          () => void wrapMarkdown("**", "**", "bold"),
        ),
      )}
      {button(
        pick("斜体", "Italic"),
        "md-fmt-italic",
        action(
          () => runRich(toggleMark("italic")),
          () => void wrapMarkdown("*", "*", "italic"),
        ),
      )}
      {button(
        pick("删除线", "Strike"),
        "md-fmt-strike",
        action(
          () => runRich(toggleMark("strike")),
          () => void wrapMarkdown("~~", "~~", "strike"),
        ),
      )}
      {button(
        pick("代码", "Code"),
        "md-fmt-code",
        action(
          () => runRich(toggleMark("code")),
          () => void wrapMarkdown("`", "`", "code"),
        ),
      )}
      {button(
        pick("代码块", "Code block"),
        "md-fmt-codeblock",
        action(
          () => runRich(command("toggleCodeBlock")),
          () => void insertMarkdownBlock("```\n$SELECTION\n```\n", "code"),
        ),
      )}
      {button(
        pick("引用", "Quote"),
        "md-fmt-quote",
        action(
          () => runRich(command("toggleBlockquote")),
          () => markdownEditor()?.insert("> "),
        ),
      )}
      {button(
        pick("无序列表", "Bullet list"),
        "md-fmt-bullet",
        action(
          () => runRich(command("toggleBulletList")),
          () => markdownEditor()?.insert("- "),
        ),
      )}
      {button(
        pick("有序列表", "Numbered list"),
        "md-fmt-ordered",
        action(
          () => runRich(command("toggleOrderedList")),
          () => markdownEditor()?.insert("1. "),
        ),
      )}
      {button(
        pick("任务", "Task"),
        "md-fmt-task",
        action(
          () => runRich(command("toggleTaskList")),
          () => markdownEditor()?.insert("- [ ] "),
        ),
      )}
      {button(
        pick("表格", "Table"),
        "md-fmt-table",
        action(
          () =>
            runRich(
              command("insertTable", { rows: 2, cols: 2, withHeaderRow: true }),
            ),
          () =>
            void insertMarkdownBlock(
              "\n| Column | Value |\n| --- | --- |\n| $SELECTION |  |\n",
              "Cell",
            ),
        ),
      )}
      {button(
        pick("链接", "Link"),
        "md-fmt-link",
        action(
          () => insertRich("[link](https://)"),
          () => void wrapMarkdown("[", "](https://)", "link"),
        ),
      )}
      {button(
        pick("分隔线", "Divider"),
        "md-fmt-hr",
        action(
          () => runRich(command("setHorizontalRule")),
          () => markdownEditor()?.insert("\n---\n"),
        ),
      )}
    </View>
  );
}

function RenameBar() {
  const state = () => markdownState();
  return (
    <View class="h-10 shrink-0 w-full flex-row items-center gap-1.5 px-3 border-b border-border bg-muted">
      <SmallField
        value={state().rename?.value ?? ""}
        onChange={(value) => {
          const current = state().rename;
          if (current) patch({ rename: { id: current.id, value } });
        }}
        placeholder={t("文档名称")}
        class="flex-1"
        testID="md-rename-input"
      />
      <Btn variant="primary" onPress={confirmRename} class="h-7">
        <Text class="text-[12px] text-primary-foreground">{t("确定")}</Text>
      </Btn>
      <ActionButton label={t("取消")} onPress={() => patch({ rename: null })} />
    </View>
  );
}

function activeOutlineLine(items: OutlineItem[], cursorLine: number): number {
  let active = -1;
  for (const item of items) {
    if (item.line <= cursorLine) active = item.line;
    else break;
  }
  return active;
}

function OutlinePanel(props: { doc: () => MdDoc }) {
  const items = () => cachedOutlineItems(props.doc().content);
  const activeLine = () => activeOutlineLine(items(), markdownState().cursorLine);
  return (
    <View class="w-full h-full min-h-0 flex-col border-r border-border bg-card" testID="markdown-outline">
      <PanelHeader title={t("大纲")}>
        <Btn
          variant="action"
          onPress={toggleOutlineList}
          class="h-[20px] px-1"
          accessibilityLabel={
            markdownState().outlineListOpen
              ? pick("折叠大纲列表", "Collapse outline")
              : pick("展开大纲列表", "Expand outline")
          }
          testID="md-outline-toggle-list"
        >
          <Icon
            name={markdownState().outlineListOpen ? "chevron-down" : "chevron-right"}
            size={12}
          />
        </Btn>
        <Text class="text-[12px] text-muted-foreground">{String(items().length)}</Text>
      </PanelHeader>
      <Scroll class="flex-1 min-h-0" smoothWheel>
        <View class="w-full flex-col gap-px p-1.5">
          <If when={!markdownState().outlineListOpen}>
            <Text class="text-[12px] text-muted-foreground px-1.5 py-2" testID="md-outline-collapsed">
              {pick("大纲列表已折叠", "Outline list collapsed")}
            </Text>
          </If>
          <If when={markdownState().outlineListOpen && items().length === 0}>
            <Text class="text-[12px] text-muted-foreground px-1.5 py-2">{t("暂无标题")}</Text>
          </If>
          <If when={markdownState().outlineListOpen}>
          <Each of={items()} key={(item) => `${item.line}-${item.level}-${item.text}`}>
            {(item) => (
              <View
                focusable
                role="button"
                classList={{
                  "bg-sidebar-accent": activeLine() === item().line,
                  "text-foreground": item().level <= 1 || activeLine() === item().line,
                  "text-muted-foreground": item().level > 1 && activeLine() !== item().line,
                }}
                class="w-full h-[26px] flex-row items-center rounded-[6px] hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
                style={{
                  paddingLeft: (item().level - 1) * 10 + 6,
                  paddingRight: 6,
                }}
                onPress={() => {
                  const mode = markdownState().mode;
                  if (mode === "preview") {
                    setMode("split");
                    return;
                  }
                  if (mode === "wysiwyg") {
                    const session = richSession();
                    const view = richRefGetter?.();
                    if (session && view) {
                      const target = richHeadingPositions(session).find(
                        (heading) => heading.text === item().text && heading.level === item().level,
                      );
                      if (target) view.scrollToPosition(target.pos, { block: "start" });
                    }
                    return;
                  }
                  markdownEditor()?.goToLine(item().line);
                }}
                accessibilityLabel={item().text}
                accessibilityState={{ selected: activeLine() === item().line }}
                testID={`md-outline-item-${item().line}`}
              >
                <Text
                  classList={{
                    "font-medium": item().level <= 1 || activeLine() === item().line,
                  }}
                  class="text-[12px] truncate"
                >
                  {item().text}
                </Text>
              </View>
            )}
          </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

function WysiwygPanel(props: { doc: () => MdDoc }) {
  return (
    <View class="flex-1 min-h-0 min-w-0 h-full w-full flex-col" testID="markdown-wysiwyg">
      <PanelHeader title={pick("所见即所得", "WYSIWYG")}>
        <Text class="text-[11px] font-mono text-muted-foreground">
          {`${cachedDocumentStats(props.doc().content)[2]} ${t("行")}`}
        </Text>
      </PanelHeader>
      <View class="flex-1 min-h-0 w-full">
        <Each of={[props.doc().id]} key={(id) => id}>
          {(id) => {
            void id;
            return <WysiwygPane doc={props.doc} />;
          }}
        </Each>
      </View>
    </View>
  );
}

function WysiwygPane(props: { doc: () => MdDoc }) {
  const initial = props.doc();
  const docId = initial.id;
  const front = parseFrontMatter(initial.content);
  let richRef!: RichEditorRef;
  const session = createRichEditor({
    extensions: [StarterKit, TableKit],
    content: resolveMarkdownAssetsSync(encodeHtmlBlocks(front.body)),
    format: "markdown",
    plugins: [markdownPlugin(), richSearch()],
  });
  richSessionGetter = () => session;
  richRefGetter = () => richRef;
  let timer: ReturnType<typeof setTimeout> | null = null;
  const apply = () => {
    try {
      const body = restoreMarkdownAssets(decodeHtmlBlocks(session.getMarkdown()));
      const next = front.raw ? `${front.raw}${body}` : body;
      updateDocContent(docId, next);
    } catch {
      /* 序列化失败保持原文 */
    }
  };
  const flush = () => {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
    apply();
  };
  richFlusher = flush;
  const schedule = () => {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = null;
      apply();
    }, 160);
  };
  effect(() => {
    return () => {
      flush();
      if (richFlusher === flush) richFlusher = undefined;
    };
  });
  return (
    <RichEditor
      ref={richRef}
      editor={session}
      placeholder={pick("开始写作…", "Start writing…")}
      onChange={() => schedule()}
      onPasteFiles={(event) => {
        const images = event.paste.files.filter((file) => file.mime.startsWith("image/"));
        if (images.length === 0) return;
        void (async () => {
          for (const file of images) {
            const ref = await saveMarkdownImageBytes(file.data, file.mime);
            if (ref) session.insertContent(ref, "markdown");
          }
          flush();
        })();
      }}
      class="flex-1 min-h-0 w-full h-full"
      classes={{
        root: "flex-1 min-h-0 w-full",
        content: "px-6 py-5",
        nodes: {
          heading: "font-semibold text-foreground",
          "heading[level=1]": "text-[26px]",
          "heading[level=2]": "text-[20px]",
          "heading[level=3]": "text-[16px]",
          paragraph: "text-[14px] text-foreground",
          blockquote: "text-muted-foreground",
          codeBlock: "font-mono text-[12px] bg-muted rounded-[8px]",
          bulletList: "pl-6",
          orderedList: "pl-6",
          table: "border-border",
          tableCell: "border border-border",
          tableHeader: "border border-border bg-muted font-semibold",
        },
        marks: {
          bold: "font-semibold",
          italic: "italic",
          strike: "line-through",
          code: "font-mono text-[12px] bg-muted rounded-[4px]",
          link: "text-primary underline",
        },
        bulletMarker: "text-muted-foreground",
        orderedMarker: "text-muted-foreground",
        taskCheckbox: "border border-border rounded-[3px]",
        taskCheckmark: "text-primary",
      }}
    />
  );
}

function PreviewPanel(props: { doc: () => MdDoc }) {
  const state = () => markdownState();
  const palette = () => previewPalette(state().theme);
  const dark = () => previewIsDark(state().theme);
  const markdown = () => {
    markdownAssetVersion();
    return resolveMarkdownAssetsSync(
      preprocessMermaid(parseFrontMatter(props.doc().content).body, dark()),
    );
  };
  const classes = () => {
    const p = palette();
    return {
      root: `text-[${p.foreground}]`,
      blockquote: `text-[${p.muted}]`,
      codeBlock: `bg-[${p.surface}]`,
      codeBlockCode: `text-[${p.foreground}]`,
      link: `text-[${p.primary}]`,
      table: `border-[${p.border}]`,
    };
  };
  return (
    <View
      class="flex-1 min-h-0 min-w-0 h-full w-full flex-col"
      style={{ backgroundColor: palette().background }}
    >
      <PanelHeader title={t("预览")} wrap>
        <ActionButton
          label={pick("复制富文本", "Copy rich text")}
          icon="copy"
          class="h-[22px]"
          onPress={() => void copyRich()}
          testID="md-copy-rich"
        />
        <ActionButton
          label={pick("复制 HTML 源码", "Copy HTML source")}
          class="h-[22px]"
          onPress={() => void copyHtml()}
          testID="md-copy-html"
        />
        <ActionButton
          label={t("导出 HTML")}
          class="h-[22px]"
          onPress={() => void exportHtml()}
          testID="md-export-html"
        />
        <ActionButton
          label={t("导出 Markdown")}
          class="h-[22px]"
          onPress={() => void exportMarkdown()}
          testID="md-export-md"
        />
      </PanelHeader>
      <View class="flex-1 min-h-0 w-full" testID="markdown-preview">
        <Scroll class="flex-1 min-h-0" smoothWheel>
          <View class="w-full p-4">
            <TextView markdown={markdown()} selectable classes={classes()} />
          </View>
        </Scroll>
      </View>
    </View>
  );
}

let byteEncoder: TextEncoder | null = null;
let byteLengthCache: { text: string; bytes: number } | null = null;

function byteLength(text: string): number {
  if (byteLengthCache && byteLengthCache.text === text) return byteLengthCache.bytes;
  byteEncoder ??= new TextEncoder();
  const bytes = byteEncoder.encode(text).length;
  byteLengthCache = { text, bytes };
  return bytes;
}

function MarkdownStatusBar(props: { doc: () => MdDoc; dirty: boolean }) {
  const left = () => {
    const state = markdownState();
    const doc = props.doc();
    const [chars, words, lines, minutes] = cachedDocumentStats(doc.content);
    const wordsLabel = pick("词", "words");
    return `Ln ${state.cursorLine + 1}.${state.cursorCol + 1} · ${words} ${wordsLabel} · ${chars} ${t(
      "字符",
    )} · ${lines} ${t("行")} · ${minutes} ${t("分钟阅读")}`;
  };
  const right = () => {
    const doc = props.doc();
    const headings = cachedOutlineItems(doc.content).length;
    const saved = props.dirty ? t("未保存") : t("已保存");
    return `${headings} ${t("标题")} · ${api.formatBytes(byteLength(doc.content))} · UTF-8 · ${saved}`;
  };
  return <StatusBar left={left()} right={right()} />;
}
