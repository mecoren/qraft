//! 文本编辑器工作区：多文档标签、nsh-base 语法高亮编辑器、本地文件读写、
//! 查找替换、软换行、字号档位与行/列状态栏；`editor-workspace.json` 与 GPUI 同格式持久化。

import { Clipboard, Scroll, Text, View, colorScheme, computed, effect, signal } from "nsh";
import {
  DiffView,
  Editor,
  Popover,
  ResizablePanel,
  ResizablePanelGroup,
  Select,
  TextView,
  type DiffViewRef,
  type EditorCompletionItem,
  type EditorCompletionRequest,
  type EditorDefinitionRequest,
  type EditorEdit,
  type EditorHoverEvent,
  type EditorPosition,
  type EditorRef,
  type EditorSearchResult,
} from "nsh/base";

import * as api from "../api";
import type { CatalogEntry } from "../api";
import { showEditorContextMenu } from "../editor-context-menu";
import { pick, t, tFmt } from "../i18n";
import { markdownAssetVersion, resolveMarkdownAssetsSync } from "../markdown-assets";
import { mermaidCacheVersion, preprocessMermaid } from "../markdown-preview";
import { shell, toast, toastError } from "../state";
import { FolderTreeSection } from "./editor-folder";
import {
  cachedBracketDecorations,
  cachedLanguageAnalysis,
  cachedMinimapRows,
  definitionSelection,
  editorDiagnostics,
  languageCompletionItems,
  languageDefinition,
  languageHover,
  mergeEditorCompletions,
  stickyScopeAt,
  type LanguageHoverDto,
} from "./editor-language";
import { LargeFileView } from "./editor-large";
import { parseFrontMatter } from "./markdown";
import {
  DEFAULT_NAMING_ENABLED,
  DEFAULT_NAMING_ORDER,
  cycleNamingCase,
  toggleCase,
} from "./naming-case";
import { SmallField, Btn, Icon, SearchAnchor } from "../ui";
import {
  ActionButton,
  CloseConfirmBar,
  TabStrip,
  ToolHeader,
  WorkspaceToolbar,
} from "../workspace-chrome";

export const MAX_EDITOR_BYTES = 20 * 1024 * 1024;
const FONT_MIN = 10;
const FONT_MAX = 24;
const FONT_DEFAULT = 13;
const SIDEBAR_MIN = 140;
const SIDEBAR_MAX = 360;
const SIDEBAR_DEFAULT = 200;
const WORKSPACE_MAX_CHARS = 200_000;
const LARGE_FILE_BYTES = 2 * 1024 * 1024;

const ENCODINGS: Array<{ value: string; title: string }> = [
  { value: "utf-8", title: "UTF-8" },
  { value: "utf-8-bom", title: "UTF-8 BOM" },
  { value: "gb18030", title: "GB18030" },
  { value: "big5", title: "Big5" },
  { value: "shift_jis", title: "Shift-JIS" },
  { value: "euc-kr", title: "EUC-KR" },
  { value: "windows-1252", title: "Windows-1252" },
  { value: "utf-16le", title: "UTF-16 LE" },
  { value: "utf-16be", title: "UTF-16 BE" },
];

const LANGUAGES: Array<{ value: string; title: string }> = [
  { value: "auto", title: "自动" },
  { value: "plaintext", title: "Plain Text" },
  { value: "rust", title: "Rust" },
  { value: "typescript", title: "TypeScript" },
  { value: "tsx", title: "TSX" },
  { value: "javascript", title: "JavaScript" },
  { value: "jsx", title: "JSX" },
  { value: "json", title: "JSON" },
  { value: "markdown", title: "Markdown" },
  { value: "html", title: "HTML" },
  { value: "css", title: "CSS" },
  { value: "scss", title: "SCSS" },
  { value: "vue", title: "Vue" },
  { value: "svelte", title: "Svelte" },
  { value: "python", title: "Python" },
  { value: "go", title: "Go" },
  { value: "java", title: "Java" },
  { value: "kotlin", title: "Kotlin" },
  { value: "c", title: "C" },
  { value: "cpp", title: "C++" },
  { value: "csharp", title: "C#" },
  { value: "ruby", title: "Ruby" },
  { value: "php", title: "PHP" },
  { value: "swift", title: "Swift" },
  { value: "lua", title: "Lua" },
  { value: "toml", title: "TOML" },
  { value: "yaml", title: "YAML" },
  { value: "sql", title: "SQL" },
  { value: "xml", title: "XML" },
  { value: "ini", title: "INI / Properties" },
  { value: "shell", title: "Shell" },
  { value: "bash", title: "Bash" },
  { value: "powershell", title: "PowerShell" },
  { value: "dockerfile", title: "Dockerfile" },
  { value: "makefile", title: "Makefile" },
  { value: "diff", title: "Diff" },
  { value: "graphql", title: "GraphQL" },
  { value: "protobuf", title: "Protobuf" },
  { value: "dart", title: "Dart" },
  { value: "scala", title: "Scala" },
  { value: "perl", title: "Perl" },
  { value: "r", title: "R" },
];

export interface EditorDoc {
  id: number;
  path: string | null;
  title: string;
  language: string;
  languageAuto: boolean;
  content: string;
  savedContent: string;
  savedAtMs: number;
  cursorLine: number;
  cursorCol: number;
  selectionChars: number;
  pinned: boolean;
  encoding: string;
  eol: "lf" | "crlf";
  indent: "2" | "4" | "tab";
  /** 是否跟随全局缩进设置（手动改缩进后固定为该档）。 */
  indentAuto?: boolean;
  mtimeMs: number;
  largeFile: boolean;
  wordWrap: boolean;
}

interface EditorState {
  docs: EditorDoc[];
  active: number;
  wrap: boolean;
  fontSize: number;
  findOpen: boolean;
  findQuery: string;
  findCaseSensitive: boolean;
  findWholeWord: boolean;
  findRegex: boolean;
  replaceQuery: string;
  matchCount: number;
  closeConfirm: number | null;
  closeAll: boolean;
  conflict: { id: number; mode: "modified" | "external"; diskMtimeMs: number } | null;
  externalDismissed: { id: number; mtimeMs: number } | null;
  rename: { id: number; value: string } | null;
  recentlyClosed: EditorDoc[];
  sidebarOpen: boolean;
  sidebarWidth: number;
  folders: string[];
  expandedDirs: string[];
  hydrated: boolean;
}

let editorApiGetter: (() => EditorRef | undefined) | undefined;

function editorApi(): EditorRef | undefined {
  return editorApiGetter?.();
}

let diffRefGetter: (() => DiffViewRef | undefined) | undefined;

let nextId = 1;

function newId(): number {
  nextId += 1;
  return nextId;
}

/** 全局编辑器缩进设置（设置 → 编辑器显示）。 */
function globalEditorIndent(): "2" | "4" | "tab" {
  const display = shell().editorDisplay;
  return display && display.insertSpaces === false
    ? "tab"
    : display && display.tabSize === 4
      ? "4"
      : "2";
}

/** 标签当前生效缩进：未覆盖时跟随全局设置。 */
function resolvedIndent(doc: EditorDoc): "2" | "4" | "tab" {
  return doc.indentAuto ? globalEditorIndent() : doc.indent;
}

function untitledDoc(id = newId()): EditorDoc {
  const indent = globalEditorIndent();
  return {
    id,
    path: null,
    title: t("未命名.txt"),
    language: "plaintext",
    languageAuto: true,
    content: "",
    savedContent: "",
    savedAtMs: 0,
    cursorLine: 0,
    cursorCol: 0,
    selectionChars: 0,
    pinned: false,
    encoding: "utf-8",
    eol: "lf",
    indent,
    indentAuto: true,
    mtimeMs: 0,
    largeFile: false,
    wordWrap: shell().editorDisplay.wordWrap,
  };
}

const initialDoc = untitledDoc(1);

export const editorState = signal<EditorState>({
  docs: [initialDoc],
  active: initialDoc.id,
  wrap: shell().editorDisplay.wordWrap,
  fontSize: Math.min(FONT_MAX, Math.max(FONT_MIN, shell().editorDisplay.fontSize || FONT_DEFAULT)),
  findOpen: false,
  findQuery: "",
  findCaseSensitive: false,
  findWholeWord: false,
  findRegex: false,
  replaceQuery: "",
  matchCount: 0,
  closeConfirm: null,
  closeAll: false,
  conflict: null,
  externalDismissed: null,
  rename: null,
  recentlyClosed: [],
  sidebarOpen: true,
  sidebarWidth: SIDEBAR_DEFAULT,
  folders: [],
  expandedDirs: [],
  hydrated: false,
});

/** 二进制文件提示：打开被识别为二进制的文件时先停留在提示条，确认后允许有损打开。 */
const binaryPrompt = signal<string | null>(null);
/** 编辑器内 Markdown 分栏预览开关（仅 Markdown 文档显示）。 */
const mdPreview = signal(false);
/** Markdown 全宽预览模式（隐藏源码编辑区，仅保留预览面板）。 */
const mdPreviewFull = signal(false);
/** 关闭其他/右侧标签的待确认动作（有脏标签时先弹确认条）。 */
const closeBatch = signal<{ action: "others" | "right"; id: number } | null>(null);
/** 保存冲突对比面板：磁盘版本 vs 当前编辑。 */
const conflictCompare = signal<{ docId: number; oldText: string } | null>(null);
/** 当前 hover 的语言服务信息（符号种类 / 声明位置 / 引用计数）。 */
const editorHover = signal<LanguageHoverDto | null>(null);

/** 状态栏元数据指纹（内容/光标变化不触发 4 个 Select 重算，仅语言/编码等变化时更新）。 */
const activeMetaKey = computed(() => {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return "";
  return [
    doc.id,
    doc.language,
    doc.languageAuto ? "1" : "0",
    doc.encoding,
    doc.eol,
    doc.indent,
    doc.largeFile ? "1" : "0",
    doc.path ? "1" : "0",
    doc.indentAuto ? "1" : "0",
  ].join("|");
});

function normalizeEol(text: string): { content: string; eol: "lf" | "crlf" } {
  if (text.includes("\r\n")) {
    return { content: text.replace(/\r\n/g, "\n"), eol: "crlf" };
  }
  return { content: text.replace(/\r/g, "\n"), eol: "lf" };
}

function applyEol(text: string, eol: "lf" | "crlf"): string {
  const normalized = text.replace(/\r\n/g, "\n");
  return eol === "crlf" ? normalized.replace(/\n/g, "\r\n") : normalized;
}

function detectIndent(text: string): "2" | "4" | "tab" {
  for (const line of text.split("\n")) {
    if (line.startsWith("\t")) return "tab";
    const spaces = /^( +)/.exec(line)?.[1]?.length ?? 0;
    if (spaces >= 4) return "4";
    if (spaces >= 2) return "2";
  }
  return "2";
}

function convertIndent(text: string, from: "2" | "4" | "tab", to: "2" | "4" | "tab"): string {
  if (from === to) return text;
  const fromWidth = from === "tab" ? 4 : Number(from);
  const toWidth = to === "tab" ? 4 : Number(to);
  return text
    .split("\n")
    .map((line) => {
      const match = /^[ \t]*/.exec(line);
      const lead = match?.[0] ?? "";
      if (lead === "") return line;
      let width = 0;
      for (const ch of lead) width += ch === "\t" ? fromWidth : 1;
      const levels = Math.round(width / fromWidth);
      const target = Math.max(0, levels * toWidth);
      const next = to === "tab" ? "\t".repeat(Math.round(target / 4)) : " ".repeat(target);
      return `${next}${line.slice(lead.length)}`;
    })
    .join("\n");
}

function patch(p: Partial<EditorState>): void {
  editorState.set({ ...editorState(), ...p });
}

function isDirty(doc: EditorDoc): boolean {
  return doc.content !== doc.savedContent;
}

function updateActiveDoc(f: (doc: EditorDoc) => Partial<EditorDoc>): void {
  const state = editorState();
  patch({
    docs: state.docs.map((doc) => (doc.id === state.active ? { ...doc, ...f(doc) } : doc)),
  });
}

let persistTimer: ReturnType<typeof setTimeout> | null = null;

function schedulePersist(): void {
  if (persistTimer) return;
  persistTimer = setTimeout(() => {
    persistTimer = null;
    void persistNow();
  }, 800);
}

/** 合并写回 `editor-workspace.json`（保留 GPUI 的 folders 等字段）。 */
export async function persistNow(): Promise<void> {
  if (persistTimer) {
    clearTimeout(persistTimer);
    persistTimer = null;
  }
  if (!editorState().hydrated) return;
  const state = editorState();
  const active = Math.max(
    0,
    state.docs.findIndex((doc) => doc.id === state.active),
  );
  const body = {
    tabs: state.docs.map((doc) => {
      // 超过 200k 字符的标签整份剥离（与 Tauri 一致），避免重启后只恢复截断前缀。
      const oversized = doc.content.length > WORKSPACE_MAX_CHARS;
      return {
        path: doc.path,
        draft: oversized ? "" : doc.content,
        dirty: isDirty(doc),
        title: doc.title,
        pinned: doc.pinned,
        language: doc.language,
        wordWrap: doc.wordWrap,
        indent: doc.indent,
        indentAuto: doc.indentAuto ?? false,
        encoding: doc.encoding,
        eol: doc.eol,
        largeFile: doc.largeFile,
        languageAuto: doc.languageAuto,
        mtimeMs: doc.mtimeMs,
        savedContent: oversized ? "" : doc.savedContent,
      };
    }),
    active,
    sidebarVisible: state.sidebarOpen,
    sidebarWidth: state.sidebarWidth,
    wordWrap: state.wrap,
    fontSize: state.fontSize,
    folders: state.folders,
    expandedDirs: state.expandedDirs,
  };
  try {
    await api.request("editor.save", body);
  } catch {
    /* 工作区持久化失败不阻塞编辑 */
  }
}

/** 退出 / 关窗前冲刷未落盘的工作区状态（跳过 800ms 防抖）。 */
export function flushEditorWorkspace(): Promise<void> {
  return persistNow();
}

let hydrateStarted = false;

/** 主窗在 popout 关闭后按持久化快照重新水合编辑器工作区（无本地改动时生效）。 */
export async function reloadEditorWorkspace(): Promise<void> {
  hydrateStarted = false;
  await ensureHydrated();
}

/**
 * 恢复被备份剥离内容的有路径标签：按磁盘重读内容与 mtime，避免显示空文档或保存截断前缀。
 * 仅在用户仍未改动该标签时生效。
 */
async function hydrateDocFromDisk(id: number): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc?.path || doc.content !== "" || doc.savedContent !== "") return;
  try {
    const file = await api.request<{
      content: string;
      bytes: number;
      mtimeMs: number;
      encoding: string;
    }>("files.read_text_encoded", {
      path: doc.path,
      maxBytes: MAX_EDITOR_BYTES,
      encoding: "",
    });
    const state = editorState();
    const current = state.docs.find((item) => item.id === id);
    if (!current || current.content !== "" || current.savedContent !== "") return;
    const normalized = normalizeEol(file.content);
    patch({
      docs: state.docs.map((item) =>
        item.id === id
          ? {
              ...item,
              content: normalized.content,
              savedContent: normalized.content,
              eol: normalized.eol,
              encoding: file.encoding || item.encoding,
              indent: detectIndent(normalized.content),
              mtimeMs: file.mtimeMs,
              largeFile: file.bytes > LARGE_FILE_BYTES,
            }
          : item,
      ),
    });
    void persistNow();
  } catch {
    /* 文件已删除或不可读时保留空标签 */
  }
}

async function ensureHydrated(): Promise<void> {
  if (hydrateStarted) return;
  hydrateStarted = true;
  const before = editorState();
  try {
    const loaded = await api.request<{
      tabs: Array<{
        path: string | null;
        draft: string;
        dirty: boolean;
        title: string;
        pinned?: boolean;
        language: string;
        wordWrap: boolean | null;
        languageAuto?: boolean;
        indent?: string | null;
        indentAuto?: boolean;
        encoding?: string;
        eol?: string;
        largeFile?: boolean;
        mtimeMs?: number;
        savedContent: string;
      }>;
      activeIndex: number;
      sidebarVisible: boolean;
      sidebarWidth: number;
      wordWrap?: boolean;
      fontSize?: number;
      folders?: string[];
      expandedDirs?: string[];
    }>("editor.load");
    const docs: EditorDoc[] = loaded.tabs.map((tab) => ({
      id: newId(),
      path: tab.path,
      title: tab.title || t("未命名.txt"),
        language: tab.language || "plaintext",
        languageAuto: tab.languageAuto ?? true,
        content: tab.draft ?? "",
        savedContent: tab.savedContent ?? (tab.dirty ? "" : tab.draft ?? ""),
        savedAtMs: 0,
        cursorLine: 0,
        cursorCol: 0,
        selectionChars: 0,
        pinned: tab.pinned ?? false,
        encoding: tab.encoding ?? "utf-8",
        eol: tab.eol === "crlf" ? "crlf" : "lf",
        indent: tab.indent === "4" || tab.indent === "tab" ? tab.indent : "2",
        indentAuto: tab.indentAuto ?? false,
        mtimeMs: tab.mtimeMs ?? 0,
      largeFile: tab.largeFile ?? false,
      wordWrap: tab.wordWrap ?? loaded.wordWrap ?? shell().editorDisplay.wordWrap,
    }));
    const state = editorState();
    const contentUntouched = state.docs.every(
      (doc) =>
        doc.content ===
        (before.docs.find((item) => item.id === doc.id)?.content ?? doc.content),
    );
    const docsUntouched =
      state.docs === before.docs &&
      state.active === before.active &&
      contentUntouched &&
      state.docs.every((doc) => {
        const previous = before.docs.find((item) => item.id === doc.id);
        return previous !== undefined && doc.title === previous.title;
      });
    const nextDocs = docs.length > 0 && docsUntouched ? docs : state.docs;
    const activeId =
      docs.length > 0 && docsUntouched
        ? docs[Math.min(loaded.activeIndex, docs.length - 1)]?.id ?? docs[0].id
        : state.active;
    patch({
      hydrated: true,
      docs: nextDocs,
      active: activeId,
      wrap: state.wrap === before.wrap ? (loaded.wordWrap ?? shell().editorDisplay.wordWrap) : state.wrap,
      fontSize:
        state.fontSize === before.fontSize
          ? Math.min(
              FONT_MAX,
              Math.max(FONT_MIN, loaded.fontSize ?? shell().editorDisplay.fontSize ?? state.fontSize),
            )
          : state.fontSize,
      sidebarOpen:
        state.sidebarOpen === before.sidebarOpen
          ? (loaded.sidebarVisible ?? true)
          : state.sidebarOpen,
      sidebarWidth:
        state.sidebarWidth === before.sidebarWidth
          ? Math.min(
              SIDEBAR_MAX,
              Math.max(SIDEBAR_MIN, loaded.sidebarWidth ?? SIDEBAR_DEFAULT),
            )
          : state.sidebarWidth,
      folders:
        state.folders.length === 0 && loaded.folders ? loaded.folders : state.folders,
      expandedDirs:
        state.expandedDirs.length === 0 && loaded.expandedDirs
          ? loaded.expandedDirs
          : state.expandedDirs,
    });
    if (docs.length > 0 && docsUntouched) {
      for (const doc of docs) {
        if (doc.path && doc.content === "" && doc.savedContent === "") {
          void hydrateDocFromDisk(doc.id);
        }
      }
    }
  } catch {
    patch({ hydrated: true });
  }
}

/* ------------------------------- 动作 ------------------------------- */

export async function openEditorPath(path: string, allowLossy = false): Promise<void> {
  const state = editorState();
  const existing = state.docs.find((doc) => doc.path === path);
  if (existing) {
    patch({
      active: existing.id,
      closeConfirm: null,
      closeAll: false,
      conflict: null,
      externalDismissed: null,
      rename: null,
    });
    return;
  }
  try {
    const stat = await api.request<{ exists: boolean; mtimeMs: number; bytes: number }>(
      "files.stat",
      { path },
    );
    if (stat.exists && stat.bytes > LARGE_FILE_BYTES) {
      const doc: EditorDoc = {
        id: newId(),
        path,
        title: api.fileTitle(path),
        language: api.languageForPath(path),
        languageAuto: true,
        content: "",
        savedContent: "",
        savedAtMs: 0,
        cursorLine: 0,
        cursorCol: 0,
        selectionChars: 0,
        pinned: false,
        encoding: "utf-8",
        eol: "lf",
        indent: "2",
        mtimeMs: stat.mtimeMs,
        largeFile: true,
        wordWrap: shell().editorDisplay.wordWrap,
      };
      patch({
        docs: [...editorState().docs, doc],
        active: doc.id,
        closeConfirm: null,
        conflict: null,
        rename: null,
      });
      void persistNow();
      return;
    }
    const file = await api.request<{
      content: string;
      bytes: number;
      mtimeMs: number;
      encoding: string;
    }>("files.read_text_encoded", {
      path,
      maxBytes: LARGE_FILE_BYTES,
      encoding: "",
      allowLossy,
    });
    const normalized = normalizeEol(file.content);
    const doc: EditorDoc = {
      id: newId(),
      path,
      title: api.fileTitle(path),
      language: api.languageForPath(path),
      languageAuto: true,
      content: normalized.content,
      savedContent: normalized.content,
      savedAtMs: Date.now(),
      cursorLine: 0,
      cursorCol: 0,
      selectionChars: 0,
      pinned: false,
      encoding: file.encoding || "utf-8",
      eol: normalized.eol,
      indent: detectIndent(normalized.content),
      mtimeMs: file.mtimeMs,
      largeFile: false,
      wordWrap: shell().editorDisplay.wordWrap,
    };
    patch({
      docs: [...editorState().docs, doc],
      active: doc.id,
      closeConfirm: null,
      conflict: null,
      rename: null,
    });
    void persistNow();
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (!allowLossy && message.includes("ERR_BINARY_FILE")) {
      binaryPrompt.set(path);
      return;
    }
    toastError(error);
  }
}

export async function openEditorDialog(): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: t("文件"),
      extensions: [],
      multiple: true,
    });
    for (const path of paths) {
      await openEditorPath(path);
    }
  } catch (error) {
    toastError(error);
  }
}

export function newEditorTab(): void {
  const doc = untitledDoc();
  const state = editorState();
  patch({
    docs: [...state.docs, doc],
    active: doc.id,
    closeConfirm: null,
    conflict: null,
    rename: null,
  });
  void persistNow();
}

/** 接收 Send-to 交接文本：以新标签打开（视为未保存草稿）。 */
export function openEditorText(text: string): void {
  const normalized = normalizeEol(text);
  const doc = {
    ...untitledDoc(),
    content: normalized.content,
    eol: normalized.eol,
    indent: detectIndent(normalized.content),
  };
  const state = editorState();
  patch({
    docs: [...state.docs, doc],
    active: doc.id,
    closeConfirm: null,
    conflict: null,
    rename: null,
  });
  void persistNow();
}

export function selectEditorTab(id: number): void {
  const state = editorState();
  if (state.docs.some((doc) => doc.id === id)) {
    patch({
      active: id,
      closeConfirm: null,
      closeAll: false,
      conflict: null,
      externalDismissed: null,
      rename: null,
    });
    historyPanel.set(null);
    historyCompare.set(null);
    tabCompare.set(null);
    closeBatch.set(null);
    conflictCompare.set(null);
    void persistNow();
    void checkExternalChange();
  }
}

export function requestCloseEditorTab(id: number): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (doc && (isDirty(doc) || doc.pinned)) {
    closeBatch.set(null);
    patch({ closeConfirm: id, closeAll: false });
  } else {
    closeEditorNow(id);
  }
}

export function closeEditorNow(id: number): void {
  const state = editorState();
  const closing = state.docs.find((doc) => doc.id === id);
  let docs = state.docs.filter((doc) => doc.id !== id);
  let active = state.active;
  comparePick.set(comparePick().filter((item) => item !== id));
  const activeCompare = tabCompare();
  if (activeCompare && (activeCompare.leftId === id || activeCompare.rightId === id)) {
    tabCompare.set(null);
  }
  if (historyPanel()?.docId === id) {
    historyPanel.set(null);
    historyCompare.set(null);
  }
  if (conflictCompare()?.docId === id) conflictCompare.set(null);
  closeBatch.set(null);
  if (closing) {
    const recent = [closing, ...state.recentlyClosed.filter((doc) => doc.id !== id)].slice(0, 20);
    patch({ recentlyClosed: recent });
  }
  if (docs.length === 0) {
    const fresh = untitledDoc();
    docs = [fresh];
    active = fresh.id;
  } else if (active === id) {
    active = docs[docs.length - 1].id;
  }
  patch({
    docs,
    active,
    closeConfirm: null,
    closeAll: false,
    conflict: null,
    rename: null,
    externalDismissed: state.externalDismissed?.id === id ? null : state.externalDismissed,
  });
  void persistNow();
}

/** 重开最近关闭的标签。 */
export function reopenClosedEditorTab(): void {
  const state = editorState();
  const closed = state.recentlyClosed[0];
  if (!closed) {
    toast("info", pick("没有可重开的标签", "No closed tabs to reopen"));
    return;
  }
  const restored: EditorDoc = { ...closed, id: newId(), pinned: closed.pinned, largeFile: closed.largeFile };
  patch({
    docs: [...state.docs, restored],
    active: restored.id,
    recentlyClosed: state.recentlyClosed.slice(1),
    closeConfirm: null,
    conflict: null,
    rename: null,
  });
  void persistNow();
}

/** 固定/取消固定标签；固定标签始终排在未固定标签之前。 */
function toggleEditorPin(id: number): void {
  const state = editorState();
  const docs = state.docs
    .map((doc) => (doc.id === id ? { ...doc, pinned: !doc.pinned } : doc))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned));
  patch({ docs });
  void persistNow();
}

/** 在同一固定分组内移动标签。 */
function moveEditorTab(id: number, direction: -1 | 1): void {
  const state = editorState();
  const docs = [...state.docs];
  const index = docs.findIndex((doc) => doc.id === id);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= docs.length) return;
  if (docs[index].pinned !== docs[target].pinned) return;
  [docs[index], docs[target]] = [docs[target], docs[index]];
  patch({ docs });
  void persistNow();
}

/** 拖拽排序：在同一固定分组内把标签移动到目标位置。 */
function reorderEditorTab(id: number, targetIndex: number): void {
  const state = editorState();
  const docs = [...state.docs];
  const from = docs.findIndex((doc) => doc.id === id);
  if (from < 0 || targetIndex < 0 || targetIndex >= docs.length || from === targetIndex) return;
  if (docs[from].pinned !== docs[targetIndex].pinned) return;
  const [item] = docs.splice(from, 1);
  docs.splice(targetIndex, 0, item);
  patch({ docs });
  void persistNow();
}

/** 批量关闭后收敛激活标签、最近关闭栈与相关面板；至少保留一个未命名标签。 */
function finalizeEditorDocs(nextDocs: EditorDoc[], active: number | null, closed: EditorDoc[]): void {
  let docs = nextDocs;
  let activeId = active;
  if (docs.length === 0) {
    const fresh = untitledDoc();
    docs = [fresh];
    activeId = fresh.id;
  } else if (activeId === null || !docs.some((doc) => doc.id === activeId)) {
    activeId = docs[docs.length - 1].id;
  }
  const ids = new Set(docs.map((doc) => doc.id));
  comparePick.set(comparePick().filter((id) => ids.has(id)));
  const activeCompare = tabCompare();
  if (activeCompare && (!ids.has(activeCompare.leftId) || !ids.has(activeCompare.rightId))) {
    tabCompare.set(null);
  }
  if (historyPanel() && !ids.has(historyPanel()?.docId ?? -1)) {
    historyPanel.set(null);
    historyCompare.set(null);
  }
  const conflict = editorState().conflict;
  const conflictCompareState = conflictCompare();
  if (conflictCompareState && !ids.has(conflictCompareState.docId)) conflictCompare.set(null);
  patch({
    docs,
    active: activeId ?? docs[0].id,
    closeConfirm: null,
    closeAll: false,
    conflict: conflict && ids.has(conflict.id) ? conflict : null,
    rename: null,
    recentlyClosed: [...closed, ...editorState().recentlyClosed].slice(0, 20),
  });
  closeBatch.set(null);
  void persistNow();
}

function closeEditorTabsBatch(action: "others" | "right", id: number): void {
  const state = editorState();
  const targetIndex = state.docs.findIndex((doc) => doc.id === id);
  if (targetIndex < 0) return;
  const closing = state.docs.filter((doc, index) => {
    if (doc.pinned) return false;
    return action === "others" ? doc.id !== id : index > targetIndex;
  });
  if (closing.length === 0) {
    closeBatch.set(null);
    return;
  }
  const closingIds = new Set(closing.map((doc) => doc.id));
  const kept = state.docs.filter((doc) => !closingIds.has(doc.id));
  finalizeEditorDocs(kept, state.active, closing);
}

/** 关闭其他标签：存在脏标签时先确认，固定标签始终保留。 */
function requestCloseEditorOthers(id: number): void {
  const state = editorState();
  const closing = state.docs.filter((doc) => !doc.pinned && doc.id !== id);
  const dirty = closing.find((doc) => isDirty(doc));
  if (dirty) {
    closeBatch.set({ action: "others", id });
    patch({ closeConfirm: dirty.id, closeAll: false });
    return;
  }
  closeEditorTabsBatch("others", id);
}

/** 关闭右侧标签：存在脏标签时先确认，固定标签始终保留。 */
function requestCloseEditorRight(id: number): void {
  const state = editorState();
  const targetIndex = state.docs.findIndex((doc) => doc.id === id);
  if (targetIndex < 0) return;
  const closing = state.docs.filter((doc, index) => !doc.pinned && index > targetIndex);
  const dirty = closing.find((doc) => isDirty(doc));
  if (dirty) {
    closeBatch.set({ action: "right", id });
    patch({ closeConfirm: dirty.id, closeAll: false });
    return;
  }
  closeEditorTabsBatch("right", id);
}

/** 关闭已保存：只关干净的非固定标签，无需确认。 */
function closeSavedEditorTabs(): void {
  const state = editorState();
  const closing = state.docs.filter((doc) => !doc.pinned && !isDirty(doc));
  if (closing.length === 0) {
    toast("info", pick("没有可关闭的已保存标签", "No saved tabs to close"));
    return;
  }
  const closingIds = new Set(closing.map((doc) => doc.id));
  const kept = state.docs.filter((doc) => !closingIds.has(doc.id));
  finalizeEditorDocs(kept, state.active, closing);
}

function saveEditorTab(id: number): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  if (doc.path) void writeEditorFile(id, doc.path, false);
  else void saveEditorAs(id);
}

function revealEditorTab(id: number): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc?.path) return;
  void api.request("files.reveal_entry", { path: doc.path }).catch(toastError);
}

async function copyEditorTabPath(id: number): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc?.path) return;
  try {
    await Clipboard.writeText(doc.path);
    toast("success", pick("已复制路径", "Path copied"));
  } catch (error) {
    toastError(error);
  }
}

function renameEditorTab(id: number): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (doc) patch({ rename: { id, value: doc.title } });
}

function confirmEditorRename(): void {
  const state = editorState();
  if (!state.rename) return;
  const title = state.rename.value.trim();
  if (!title) return;
  patch({
    docs: state.docs.map((doc) => (doc.id === state.rename?.id ? { ...doc, title } : doc)),
    rename: null,
  });
  void persistNow();
}

async function writeEditorFile(
  id: number,
  path: string,
  saveAndClose: boolean,
  force = false,
): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  if (doc.largeFile) {
    toast("info", pick("大文件只读模式，不能保存", "Large files are read-only"));
    return;
  }
  const snapshot = doc.content;
  const encoding = doc.encoding || "utf-8";
  try {
    const payload = applyEol(snapshot, doc.eol);
    const result = await api.request<{ bytes: number; mtimeMs: number }>(
      "files.write_text_encoded",
      {
        path,
        content: payload,
        encoding,
        expectedMtimeMs: force ? 0 : doc.mtimeMs,
        force,
      },
    );
    const state = editorState();
    patch({
      docs: state.docs.map((item) =>
        item.id === id
          ? {
              ...item,
              path,
              title: api.fileTitle(path),
              language: item.languageAuto ? api.languageForPath(path) : item.language,
              savedContent: snapshot,
              savedAtMs: Date.now(),
              mtimeMs: result.mtimeMs,
              encoding,
            }
          : item,
      ),
      conflict: state.conflict?.id === id ? null : state.conflict,
      externalDismissed: state.externalDismissed?.id === id ? null : state.externalDismissed,
    });
    if (saveAndClose) {
      closeEditorNow(id);
    } else {
      void persistNow();
    }
    toast("success", t("已保存"));
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (message.includes("ERR_FILE_MODIFIED")) {
      patch({ conflict: { id, mode: "modified", diskMtimeMs: 0 } });
      return;
    }
    toastError(error);
  }
}

/** 保存冲突「覆盖」：跳过 mtime 校验直接写盘。 */
function overwriteEditorConflict(): void {
  const state = editorState();
  const current = state.conflict;
  if (!current) return;
  const doc = state.docs.find((item) => item.id === current.id);
  if (!doc?.path) {
    conflictCompare.set(null);
    patch({ conflict: null });
    return;
  }
  conflictCompare.set(null);
  patch({ conflict: null });
  void writeEditorFile(doc.id, doc.path, false, true);
}

/** 外部修改/冲突「重新载入」：以磁盘内容覆盖当前标签。 */
async function reloadEditorDoc(id: number): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc?.path) return;
  if (doc.largeFile) {
    try {
      const stat = await api.request<{ exists: boolean; mtimeMs: number; bytes: number }>(
        "files.stat",
        { path: doc.path },
      );
      updateDoc(id, () => ({ mtimeMs: stat.mtimeMs, savedAtMs: Date.now() }));
    } catch (error) {
      toastError(error);
    }
    return;
  }
  try {
    const file = await api.request<{
      content: string;
      bytes: number;
      mtimeMs: number;
      encoding: string;
    }>("files.read_text_encoded", {
      path: doc.path,
      maxBytes: MAX_EDITOR_BYTES,
      encoding: "",
    });
    const normalized = normalizeEol(file.content);
    const state = editorState();
    patch({
      docs: state.docs.map((item) =>
        item.id === id
          ? {
              ...item,
              content: normalized.content,
              savedContent: normalized.content,
              eol: normalized.eol,
              encoding: file.encoding || "utf-8",
              indent: detectIndent(normalized.content),
              mtimeMs: file.mtimeMs,
              largeFile: file.bytes > LARGE_FILE_BYTES,
              savedAtMs: Date.now(),
            }
          : item,
      ),
      conflict: state.conflict?.id === id ? null : state.conflict,
      externalDismissed: state.externalDismissed?.id === id ? null : state.externalDismissed,
    });
    if (conflictCompare()?.docId === id) conflictCompare.set(null);
    void persistNow();
    toast("success", pick("已重新载入", "Reloaded"));
  } catch (error) {
    toastError(error);
  }
}

/** 检查所有已存盘标签是否被外部修改（当前标签优先；单次批量 stat，减少空转 IPC）。 */
export async function checkExternalChange(): Promise<void> {
  const state = editorState();
  if (state.conflict) return;
  const ordered = [
    ...state.docs.filter((item) => item.id === state.active),
    ...state.docs.filter((item) => item.id !== state.active),
  ].filter((doc) => Boolean(doc.path) && doc.mtimeMs > 0 && !doc.largeFile);
  if (ordered.length === 0) return;
  try {
    const stats = await api.request<
      Array<{ exists: boolean; mtimeMs: number; bytes: number }>
    >("files.stat_many", { paths: ordered.map((doc) => doc.path ?? "") });
    for (let index = 0; index < ordered.length; index += 1) {
      const doc = ordered[index];
      const stat = stats[index];
      if (!stat?.exists || stat.mtimeMs === doc.mtimeMs) continue;
      if (
        state.externalDismissed?.id === doc.id &&
        state.externalDismissed.mtimeMs === stat.mtimeMs
      ) {
        continue;
      }
      patch({
        conflict: { id: doc.id, mode: "external", diskMtimeMs: stat.mtimeMs },
      });
      return;
    }
  } catch {
    /* 外部变更检查失败不阻塞编辑 */
  }
}

export function saveEditorActive(): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  if (doc.path) {
    void writeEditorFile(doc.id, doc.path, false);
  } else {
    void saveEditorAs(doc.id);
  }
}

export async function saveEditorAs(id: number): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  const closeAfter = editorState().closeConfirm === id;
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: doc.path ? api.fileTitle(doc.path) : doc.title,
      filterName: t("文件"),
      extensions: [],
    });
    if (!path) return;
    await writeEditorFile(id, path, closeAfter);
  } catch (error) {
    toastError(error);
  }
}

/** 按内容嗅探语言（未命名标签自动语言，对齐 Tauri `resolveAutoLanguage`）。 */
function sniffContentLanguage(text: string): string | null {
  const trimmed = text.trimStart();
  if (!trimmed) return null;
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
    try {
      JSON.parse(trimmed);
      return "json";
    } catch {
      /* 不是合法 JSON */
    }
  }
  if (/^<\?xml/i.test(trimmed) || /^<[a-zA-Z][^>]*>/.test(trimmed)) return "xml";
  if (/^#{1,6}\s/m.test(trimmed) || trimmed.startsWith("---\n")) return "markdown";
  return null;
}

/** 按内容生成未命名标签标题（JSON 取 name/title/id，其余取首行前 24 字）。 */
function deriveUntitledTitle(text: string, language: string): string | null {
  const trimmed = text.trim();
  if (!trimmed) return null;
  let stem = "";
  if (language === "json" && (trimmed.startsWith("{") || trimmed.startsWith("["))) {
    try {
      const value = JSON.parse(trimmed) as Record<string, unknown> | unknown[];
      if (Array.isArray(value)) {
        stem = `array-${value.length}`;
      } else {
        const candidate = [value.name, value.title, value.id].find(
          (item) => typeof item === "string" && item.trim() !== "",
        );
        if (typeof candidate === "string") stem = candidate.trim();
      }
    } catch {
      /* 保留首行兜底 */
    }
  }
  if (!stem) {
    const first =
      trimmed
        .split(/\r?\n/)
        .map((line) => line.trim())
        .find((line) => line !== "") ?? "";
    stem = first.replace(/^[#>*\-+\s]+/, "").trim();
  }
  if (!stem) return null;
  const ext =
    language === "json" ? "json" : language === "markdown" ? "md" : language === "xml" ? "xml" : "txt";
  return `${Array.from(stem).slice(0, 24).join("")}.${ext}`;
}

export function setEditorContent(text: string): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc || doc.content === text) return;
  editorHover.set(null);
  const update: Partial<EditorDoc> = { content: text };
  if (!doc.path && doc.languageAuto) {
    const language = sniffContentLanguage(text) ?? doc.language;
    if (language !== doc.language) update.language = language;
    const title = deriveUntitledTitle(text, language);
    if (title && title !== doc.title) update.title = title;
  }
  updateActiveDoc(() => update);
  schedulePersist();
}

/** 按指定编码重新从磁盘载入（显式放弃当前未保存修改）。 */
async function reopenEditorWithEncoding(id: number, encoding: string): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc?.path) return;
  try {
    const file = await api.request<{
      content: string;
      bytes: number;
      mtimeMs: number;
      encoding: string;
    }>("files.read_text_encoded", {
      path: doc.path,
      maxBytes: MAX_EDITOR_BYTES,
      encoding,
    });
    const normalized = normalizeEol(file.content);
    updateDoc(id, () => ({
      content: normalized.content,
      savedContent: normalized.content,
      eol: normalized.eol,
      encoding: file.encoding || encoding,
      indent: detectIndent(normalized.content),
      mtimeMs: file.mtimeMs,
    }));
    void persistNow();
    toast("success", pick("已按所选编码重新载入", "Reloaded with the selected encoding"));
  } catch (error) {
    toastError(error);
  }
}

async function setEditorEncoding(id: number, encoding: string): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  if (!doc.path || doc.largeFile) {
    updateDoc(id, () => ({ encoding }));
    void persistNow();
    return;
  }
  if (isDirty(doc)) {
    updateDoc(id, () => ({ encoding }));
    void persistNow();
    toast(
      "info",
      pick(
        "编码已记录，保存时生效；重新载入文件以按该编码读取",
        "Encoding recorded for saving; reload the file to read it with this encoding",
      ),
    );
    return;
  }
  try {
    const file = await api.request<{
      content: string;
      bytes: number;
      mtimeMs: number;
      encoding: string;
    }>("files.read_text_encoded", {
      path: doc.path,
      maxBytes: MAX_EDITOR_BYTES,
      encoding,
    });
    const normalized = normalizeEol(file.content);
    const state = editorState();
    patch({
      docs: state.docs.map((item) =>
        item.id === id
          ? {
              ...item,
              content: normalized.content,
              savedContent: normalized.content,
              eol: normalized.eol,
              encoding: file.encoding || encoding,
              indent: detectIndent(normalized.content),
              mtimeMs: file.mtimeMs,
            }
          : item,
      ),
    });
    void persistNow();
  } catch (error) {
    toastError(error);
  }
}

function setEditorEol(id: number, eol: "lf" | "crlf"): void {
  updateDoc(id, () => ({ eol }));
  void persistNow();
}

function setEditorIndent(id: number, indent: "2" | "4" | "tab" | "auto"): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  if (indent === "auto") {
    if (doc.indentAuto) return;
    const resolved = globalEditorIndent();
    const content = convertIndent(doc.content, doc.indent, resolved);
    updateDoc(id, () => ({ indent: resolved, indentAuto: true, content }));
    schedulePersist();
    return;
  }
  if (!doc.indentAuto && doc.indent === indent) return;
  const from = resolvedIndent(doc);
  const content = convertIndent(doc.content, from, indent);
  updateDoc(id, () => ({ indent, indentAuto: false, content }));
  schedulePersist();
}

function setEditorLanguage(id: number, language: string): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  if (language === "auto") {
    const next = doc.path ? api.languageForPath(doc.path) : sniffContentLanguage(doc.content) ?? "plaintext";
    updateDoc(id, () => ({ language: next, languageAuto: true }));
  } else {
    updateDoc(id, () => ({ language, languageAuto: false }));
  }
  void persistNow();
}

function updateDoc(id: number, f: (doc: EditorDoc) => Partial<EditorDoc>): void {
  const state = editorState();
  patch({
    docs: state.docs.map((doc) => (doc.id === id ? { ...doc, ...f(doc) } : doc)),
  });
}

/* ------------------------------- 全局文本搜索 / 替换（跨打开标签） ------------------------------- */

export interface EditorTextHit {
  docId: number;
  title: string;
  path: string | null;
  line: number;
  col: number;
  preview: string;
}

/** 单文件分组内的命中行（含首个命中区间，供行内高亮切片）。 */
export interface EditorSearchMatch extends EditorTextHit {
  matchStart: number;
  matchEnd: number;
}

/** 按打开标签分组的文本搜索结果（count 为真实命中行数，matches 受批次上限截断）。 */
export interface EditorSearchGroup {
  docId: number;
  title: string;
  path: string | null;
  count: number;
  matches: EditorSearchMatch[];
  truncated: boolean;
}

export interface EditorSearchOptions {
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
}

/** 单个文件每次渲染的命中行批次（与 Tauri `MATCH_BATCH_SIZE` 同口径）。 */
export const EDITOR_SEARCH_BATCH = 50;
const MAX_SEARCH_PREVIEW_CHARS = 300;

let editorSearchMatcherCache: {
  query: string;
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
  matcher: RegExp | null;
} | null = null;

function buildEditorSearch(query: string, opts: EditorSearchOptions): RegExp | null {
  if (query === "") return null;
  if (
    editorSearchMatcherCache &&
    editorSearchMatcherCache.query === query &&
    editorSearchMatcherCache.caseSensitive === opts.caseSensitive &&
    editorSearchMatcherCache.wholeWord === opts.wholeWord &&
    editorSearchMatcherCache.regex === opts.regex
  ) {
    return editorSearchMatcherCache.matcher;
  }
  let pattern = opts.regex ? query : query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  if (opts.wholeWord) pattern = `\\b(?:${pattern})\\b`;
  let matcher: RegExp | null = null;
  try {
    matcher = new RegExp(pattern, opts.caseSensitive ? "g" : "gi");
  } catch {
    matcher = null;
  }
  editorSearchMatcherCache = {
    query,
    caseSensitive: opts.caseSensitive,
    wholeWord: opts.wholeWord,
    regex: opts.regex,
    matcher,
  };
  return matcher;
}

function buildEditorSearchMatch(
  doc: { id: number; title: string; path: string | null },
  rawLine: string,
  lineIndex: number,
  hitStart: number,
  hitLen: number,
): EditorSearchMatch {
  let preview = rawLine;
  let matchStart = hitStart;
  if (rawLine.length > MAX_SEARCH_PREVIEW_CHARS) {
    const start = Math.max(0, hitStart - Math.floor((MAX_SEARCH_PREVIEW_CHARS - hitLen) / 2));
    preview = rawLine.slice(start, start + MAX_SEARCH_PREVIEW_CHARS);
    matchStart = hitStart - start;
  }
  return {
    docId: doc.id,
    title: doc.title,
    path: doc.path,
    line: lineIndex + 1,
    col: hitStart + 1,
    preview,
    matchStart,
    matchEnd: Math.min(preview.length, matchStart + hitLen),
  };
}

type EditorSearchGroupsResult = {
  groups: EditorSearchGroup[];
  total: number;
  loaded: number;
  error: boolean;
};

const editorLinesCache = new WeakMap<object, string[]>();

function editorDocLines(doc: { content: string }): string[] {
  const cached = editorLinesCache.get(doc);
  if (cached) return cached;
  const lines = doc.content.split("\n");
  editorLinesCache.set(doc, lines);
  return lines;
}

let searchGroupsCache: {
  query: string;
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
  limit: number;
  docs: ReadonlyArray<{ content: string }>;
  result: EditorSearchGroupsResult;
} | null = null;

/**
 * 搜索所有打开标签（按文件分组；每文件最多返回 limit 条命中行）。
 * `count` 为真实命中行数（一行内多处只计 1 行），`truncated` 表示 matches 被批次上限截断。
 * 结果按（查询、选项、批次上限、文档引用）缓存，避免渲染期多次调用重复全量扫描；
 * 逐文档按行拆分缓存（文档不可变，WeakMap 随文档回收）。
 */
export function searchEditorGroups(
  query: string,
  opts: EditorSearchOptions,
  limit = EDITOR_SEARCH_BATCH,
): EditorSearchGroupsResult {
  const docs = editorState().docs;
  if (
    searchGroupsCache &&
    searchGroupsCache.query === query &&
    searchGroupsCache.caseSensitive === opts.caseSensitive &&
    searchGroupsCache.wholeWord === opts.wholeWord &&
    searchGroupsCache.regex === opts.regex &&
    searchGroupsCache.limit === limit &&
    searchGroupsCache.docs.length === docs.length &&
    searchGroupsCache.docs.every((doc, index) => doc === docs[index])
  ) {
    return searchGroupsCache.result;
  }
  const matcher = buildEditorSearch(query, opts);
  const result: EditorSearchGroupsResult = !matcher
    ? { groups: [], total: 0, loaded: 0, error: query !== "" }
    : (() => {
        const groups: EditorSearchGroup[] = [];
        let total = 0;
        let loaded = 0;
        for (const doc of docs) {
          const lines = editorDocLines(doc);
          const matches: EditorSearchMatch[] = [];
          let count = 0;
          for (let lineIndex = 0; lineIndex < lines.length; lineIndex += 1) {
            const line = lines[lineIndex] ?? "";
            matcher.lastIndex = 0;
            let first: RegExpExecArray | null = null;
            let match: RegExpExecArray | null;
            while ((match = matcher.exec(line)) !== null) {
              if (!first) first = match;
              if (match[0].length === 0) matcher.lastIndex += 1;
            }
            if (!first) continue;
            count += 1;
            if (matches.length < limit) {
              matches.push(
                buildEditorSearchMatch(doc, line, lineIndex, first.index, first[0].length),
              );
            }
          }
          if (count > 0) {
            total += count;
            loaded += matches.length;
            groups.push({
              docId: doc.id,
              title: doc.title,
              path: doc.path,
              count,
              matches,
              truncated: matches.length < count,
            });
          }
        }
        return { groups, total, loaded, error: false };
      })();
  searchGroupsCache = {
    query,
    caseSensitive: opts.caseSensitive,
    wholeWord: opts.wholeWord,
    regex: opts.regex,
    limit,
    docs,
    result,
  };
  return result;
}

/** 行内命中区间（供搜索结果的预览行高亮；与搜索/替换同匹配器）。 */
export function editorSearchRanges(
  line: string,
  query: string,
  opts: EditorSearchOptions,
): Array<{ start: number; end: number }> {
  const matcher = buildEditorSearch(query, opts);
  if (!matcher) return [];
  const ranges: Array<{ start: number; end: number }> = [];
  matcher.lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = matcher.exec(line)) !== null) {
    if (match[0].length > 0) ranges.push({ start: match.index, end: match.index + match[0].length });
    if (match[0].length === 0) matcher.lastIndex += 1;
  }
  return ranges;
}

/** 搜索所有打开标签的文本内容（扁平命中；正则非法时 error=true）。 */
export function searchEditorTabs(
  query: string,
  opts: EditorSearchOptions,
): { hits: EditorTextHit[]; error: boolean } {
  const { groups, error } = searchEditorGroups(query, opts);
  const hits: EditorTextHit[] = [];
  for (const group of groups) {
    for (const match of group.matches) {
      hits.push({
        docId: match.docId,
        title: match.title,
        path: match.path,
        line: match.line,
        col: match.col,
        preview: match.preview,
      });
    }
  }
  return { hits, error };
}

/**
 * 按行替换（`^`/`$` 逐行匹配；正则模式保留 `$1`/`${name}` 反向引用；普通模式原样插入替换文本）。
 * 口径对齐 Tauri `replaceInContent`。
 */
function replaceInContent(
  content: string,
  query: string,
  replacement: string,
  opts: EditorSearchOptions,
): { content: string; replacements: number } {
  const matcher = buildEditorSearch(query, opts);
  if (!matcher) return { content, replacements: 0 };
  let replacements = 0;
  const next = content
    .split("\n")
    .map((line) => {
      matcher.lastIndex = 0;
      const hits: Array<{ start: number; end: number }> = [];
      let match: RegExpExecArray | null;
      while ((match = matcher.exec(line)) !== null) {
        hits.push({ start: match.index, end: match.index + match[0].length });
        if (match[0].length === 0) matcher.lastIndex += 1;
      }
      if (hits.length === 0) return line;
      replacements += hits.length;
      if (opts.regex) {
        let pattern = query;
        if (opts.wholeWord) pattern = `\\b(?:${pattern})\\b`;
        try {
          return line.replace(new RegExp(pattern, opts.caseSensitive ? "g" : "gi"), replacement);
        } catch {
          return line;
        }
      }
      let out = line;
      for (let index = hits.length - 1; index >= 0; index -= 1) {
        out = out.slice(0, hits[index].start) + replacement + out.slice(hits[index].end);
      }
      return out;
    })
    .join("\n");
  return { content: next, replacements };
}

/** 在单个打开标签内替换全部匹配（逐文件替换；大文件只读标签不参与）。 */
export function replaceInEditorDoc(
  docId: number,
  query: string,
  replacement: string,
  opts: EditorSearchOptions,
): { replaced: number; error: boolean } {
  const matcher = buildEditorSearch(query, opts);
  if (!matcher) return { replaced: 0, error: query !== "" };
  const state = editorState();
  const doc = state.docs.find((item) => item.id === docId);
  if (!doc || doc.largeFile) return { replaced: 0, error: false };
  const outcome = replaceInContent(doc.content, query, replacement, opts);
  if (outcome.replacements === 0 || outcome.content === doc.content) {
    return { replaced: 0, error: false };
  }
  patch({
    docs: state.docs.map((item) =>
      item.id === docId ? { ...item, content: outcome.content } : item,
    ),
  });
  void persistNow();
  return { replaced: outcome.replacements, error: false };
}

/** 在所有打开标签中替换全部匹配（返回替换次数；正则非法时 error=true；大文件只读标签跳过）。 */
export function replaceInEditorTabs(
  query: string,
  replacement: string,
  opts: EditorSearchOptions,
): { replaced: number; error: boolean } {
  const matcher = buildEditorSearch(query, opts);
  if (!matcher) return { replaced: 0, error: query !== "" };
  let replaced = 0;
  const docs = editorState().docs.map((doc) => {
    if (doc.largeFile) return doc;
    const outcome = replaceInContent(doc.content, query, replacement, opts);
    replaced += outcome.replacements;
    return outcome.content === doc.content ? doc : { ...doc, content: outcome.content };
  });
  if (replaced > 0) {
    patch({ docs });
    void persistNow();
  }
  return { replaced, error: false };
}

/* ------------------------------- 词级补全（当前文档标识符） ------------------------------- */

const COMPLETION_MIN_PREFIX = 2;
const COMPLETION_MAX_ITEMS = 50;
const COMPLETION_SCAN_RADIUS = 100_000;

/** 大文件只扫描光标前后各 10 万字符（与 GPUI 词级补全同口径）。 */
function completionScanWindow(content: string, offset: number): string {
  if (content.length <= COMPLETION_SCAN_RADIUS * 2) return content;
  const start = Math.max(0, offset - COMPLETION_SCAN_RADIUS);
  return content.slice(start, Math.min(content.length, offset + COMPLETION_SCAN_RADIUS));
}

/**
 * 当前文档词级补全：标识符为 `[A-Za-z0-9_]`，前缀至少 2 字符；
 * 候选为文档内以该前缀开头的更长词（去重，按长度再字典序，最多 50 条）。
 */
export function editorWordCompletions(
  content: string,
  query: string,
  limit = COMPLETION_MAX_ITEMS,
): EditorCompletionItem[] {
  if (query.length < COMPLETION_MIN_PREFIX) return [];
  const words = new Set<string>();
  const matcher = /[A-Za-z0-9_]+/g;
  let match: RegExpExecArray | null;
  while ((match = matcher.exec(content)) !== null) {
    const word = match[0];
    if (word.length > query.length && word.startsWith(query)) words.add(word);
  }
  return Array.from(words)
    .sort((a, b) => a.length - b.length || a.localeCompare(b))
    .slice(0, limit)
    .map((word) => ({
      label: word,
      kind: "text" as const,
      insertText: word,
      filterText: word,
      sortText: `${String(word.length).padStart(4, "0")}${word}`,
    }));
}

function setEditorCursor(line: number, col: number, selectionChars: number): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  if (doc.cursorLine === line && doc.cursorCol === col && doc.selectionChars === selectionChars) {
    return;
  }
  if (!doc.largeFile) recordEditLocation(doc.id, line, col);
  updateActiveDoc(() => ({ cursorLine: line, cursorCol: col, selectionChars }));
}

/** 全局搜索命中跳转：切到目标标签并把光标定位到 1 基行列（等待编辑器就绪）。 */
export async function revealEditorPosition(
  docId: number,
  line: number,
  column: number,
  length = 0,
): Promise<void> {
  if (!editorState().docs.some((doc) => doc.id === docId)) return;
  if (editorState().active !== docId) selectEditorTab(docId);
  const targetLine = Math.max(0, line - 1);
  const targetCol = Math.max(0, column - 1);
  const selectionEnd = targetCol + Math.max(0, length);
  for (let attempt = 0; attempt < 25; attempt += 1) {
    const view = editorApi();
    if (view) {
      try {
        view.goToLine(targetLine);
        view.setSelections([
          {
            anchor: { line: targetLine, column: targetCol },
            head: { line: targetLine, column: selectionEnd },
          },
        ]);
        view.revealPosition({ line: targetLine, column: targetCol }, false);
        view.focus();
        setEditorCursor(targetLine, targetCol, Math.max(0, length));
        return;
      } catch {
        /* 编辑器尚未就绪 */
      }
    }
    await new Promise((resolve) => setTimeout(resolve, 80));
  }
}

function toggleFind(): void {
  const state = editorState();
  patch({ findOpen: !state.findOpen, ...(state.findOpen ? { findQuery: "" } : {}) });
}

function adjustFont(delta: number): void {
  const next = Math.min(FONT_MAX, Math.max(FONT_MIN, editorState().fontSize + delta));
  patch({ fontSize: next });
}

function toggleWrap(): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  updateDoc(doc.id, (item) => ({ wordWrap: !item.wordWrap }));
  void persistNow();
}

function toggleEditorSidebar(): void {
  patch({ sidebarOpen: !editorState().sidebarOpen });
  void persistNow();
}

/** 左栏文件夹树：新增 / 移除根文件夹与展开目录状态持久化。 */
function addEditorFolder(path: string): void {
  const state = editorState();
  patch({
    folders: state.folders.includes(path) ? state.folders : [...state.folders, path],
    expandedDirs: state.expandedDirs.includes(path)
      ? state.expandedDirs
      : [...state.expandedDirs, path],
  });
  void persistNow();
}

/** 菜单 / 工具栏：选择并打开文件夹到左栏文件树。 */
export async function openEditorFolderDialog(): Promise<void> {
  try {
    const path = await api.request<string | null>("files.pick_folder", {
      title: pick("选择文件夹", "Choose folder"),
    });
    if (path) addEditorFolder(path);
  } catch (error) {
    toastError(error);
  }
}

function removeEditorFolder(path: string): void {
  const state = editorState();
  patch({
    folders: state.folders.filter((item) => item !== path),
    expandedDirs: state.expandedDirs.filter(
      (item) =>
        item !== path &&
        !item.startsWith(`${path}/`) &&
        !item.startsWith(`${path}\\`),
    ),
  });
  void persistNow();
}

function toggleEditorDir(path: string, expanded: boolean): void {
  const state = editorState();
  const set = new Set(state.expandedDirs);
  if (expanded) set.add(path);
  else set.delete(path);
  patch({ expandedDirs: [...set] });
  void persistNow();
}

function renameEditorPaths(oldPath: string, newPath: string): void {
  const state = editorState();
  const rewrite = (value: string): string => {
    if (value === oldPath) return newPath;
    if (value.startsWith(`${oldPath}/`)) return `${newPath}${value.slice(oldPath.length)}`;
    if (value.startsWith(`${oldPath}\\`)) return `${newPath}${value.slice(oldPath.length)}`;
    return value;
  };
  patch({
    docs: state.docs.map((doc) => {
      if (!doc.path) return doc;
      const nextPath = rewrite(doc.path);
      return nextPath === doc.path
        ? doc
        : { ...doc, path: nextPath, title: api.fileTitle(nextPath) };
    }),
    folders: state.folders.map(rewrite),
    expandedDirs: state.expandedDirs.map(rewrite),
  });
  void persistNow();
}

function deleteEditorPaths(path: string): void {
  const state = editorState();
  const under = (value: string | null): boolean =>
    value !== null &&
    (value === path || value.startsWith(`${path}/`) || value.startsWith(`${path}\\`));
  let docs = state.docs.filter((doc) => !under(doc.path));
  let active = state.active;
  if (docs.length === 0) {
    const fresh = untitledDoc();
    docs = [fresh];
    active = fresh.id;
  } else if (!docs.some((doc) => doc.id === active)) {
    active = docs[docs.length - 1].id;
  }
  patch({
    docs,
    active,
    folders: state.folders.filter((item) => !under(item)),
    expandedDirs: state.expandedDirs.filter((item) => !under(item)),
    closeConfirm: state.closeConfirm !== null && under(state.docs.find((doc) => doc.id === state.closeConfirm)?.path ?? null) ? null : state.closeConfirm,
  });
  void persistNow();
}

/** 全局快捷键入口：切换「打开的编辑器」侧栏。 */
export function shortcutEditorToggleSidebar(): void {
  toggleEditorSidebar();
}

/** 全局快捷键入口：关闭当前激活标签（脏标签进入三选确认）。 */
export function shortcutEditorCloseActive(): void {
  requestCloseEditorTab(editorState().active);
}

/** 全局快捷键入口：循环切换标签（delta = ±1）。 */
export function shortcutEditorCycleTab(delta: number): void {
  const state = editorState();
  if (state.docs.length === 0) return;
  const index = Math.max(
    0,
    state.docs.findIndex((doc) => doc.id === state.active),
  );
  const next = state.docs[(index + delta + state.docs.length) % state.docs.length];
  if (next) selectEditorTab(next.id);
}

/** 全局快捷键入口：按序号切换标签（Alt+1..9，0-based）。 */
export function shortcutEditorSelectIndex(index: number): void {
  const doc = editorState().docs[index];
  if (doc) selectEditorTab(doc.id);
}

async function copyActiveEditor(): Promise<void> {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc || !doc.content) return;
  try {
    await Clipboard.writeText(doc.content);
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

let markdownPreviewCache: {
  content: string;
  dark: boolean;
  assets: number;
  mermaid: number;
  source: string;
} | null = null;

/** 编辑器内 Markdown 预览源：去 front matter、Mermaid 转图、mdasset 资产解析（按输入与缓存版本复用）。 */
function editorMarkdownPreviewSource(content: string): string {
  const dark = colorScheme() === "dark";
  const assets = markdownAssetVersion();
  const mermaid = mermaidCacheVersion();
  if (
    markdownPreviewCache &&
    markdownPreviewCache.content === content &&
    markdownPreviewCache.dark === dark &&
    markdownPreviewCache.assets === assets &&
    markdownPreviewCache.mermaid === mermaid
  ) {
    return markdownPreviewCache.source;
  }
  const body = parseFrontMatter(content).body;
  const source = resolveMarkdownAssetsSync(preprocessMermaid(body, dark));
  markdownPreviewCache = { content, dark, assets, mermaid, source };
  return source;
}

/** 复制编辑器当前 Markdown 预览对应的 HTML 文档。 */
async function copyActiveMarkdownHtml(): Promise<void> {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  try {
    const source = editorMarkdownPreviewSource(doc.content);
    const html = await api.request<string>("markdown.html", {
      title: "Qraft Markdown",
      source,
    });
    await Clipboard.writeText(html);
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

/* ------------------------------- 本地历史 / 标签对比 ------------------------------- */

interface FileSnapshotMeta {
  id: string;
  savedAtMs: number;
  originalBytes: number;
}

interface HistoryPanelState {
  docId: number;
  path: string;
  items: FileSnapshotMeta[];
  selected: string | null;
  loading: boolean;
  confirmClear: boolean;
}

interface HistoryCompareState {
  docId: number;
  title: string;
  snapshotId: string;
  label: string;
  oldText: string;
}

interface TabCompareState {
  leftId: number;
  rightId: number;
  swap: boolean;
}

const historyPanel = signal<HistoryPanelState | null>(null);
const historyCompare = signal<HistoryCompareState | null>(null);
const comparePick = signal<number[]>([]);
const tabCompare = signal<TabCompareState | null>(null);
const tabCompareIgnoreWs = signal(false);
const tabCompareLayout = signal<"split" | "unified">("split");
const tabCompareFold = signal(false);

function formatSnapshotTime(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "-";
  const date = new Date(ms);
  return Number.isNaN(date.getTime()) ? String(ms) : date.toLocaleString();
}

function closeHistoryPanel(): void {
  historyPanel.set(null);
  historyCompare.set(null);
}

/** 保存冲突「对比」：读取磁盘当前内容并与标签内的当前编辑并排比较。 */
async function compareEditorConflict(): Promise<void> {
  const state = editorState();
  const conflict = state.conflict;
  if (!conflict || conflict.mode !== "modified") return;
  const doc = state.docs.find((item) => item.id === conflict.id);
  if (!doc?.path) return;
  try {
    const file = await api.request<{ content: string; encoding: string }>(
      "files.read_text_encoded",
      { path: doc.path, maxBytes: MAX_EDITOR_BYTES, encoding: "" },
    );
    historyPanel.set(null);
    historyCompare.set(null);
    tabCompare.set(null);
    conflictCompare.set({ docId: doc.id, oldText: normalizeEol(file.content).content });
  } catch (error) {
    toastError(error);
  }
}

async function openHistoryPanel(targetId?: number): Promise<void> {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === (targetId ?? state.active));
  if (!doc?.path) {
    toast("info", pick("请先保存文件后再查看历史版本", "Save the file before viewing history"));
    return;
  }
  tabCompare.set(null);
  conflictCompare.set(null);
  historyCompare.set(null);
  historyPanel.set({
    docId: doc.id,
    path: doc.path,
    items: [],
    selected: null,
    loading: true,
    confirmClear: false,
  });
  try {
    const items = await api.request<FileSnapshotMeta[]>("files.history_list", {
      path: doc.path,
    });
    const current = historyPanel();
    if (!current || current.path !== doc.path) return;
    historyPanel.set({
      ...current,
      items,
      selected: items[0]?.id ?? null,
      loading: false,
    });
  } catch (error) {
    toastError(error);
    historyPanel.set(null);
  }
}

async function compareHistorySnapshot(): Promise<void> {
  const panel = historyPanel();
  if (!panel || !panel.selected) return;
  const item = panel.items.find((entry) => entry.id === panel.selected);
  try {
    const snapshot = await api.request<{ content: string; encoding: string; bytes: number }>(
      "files.history_read",
      { path: panel.path, id: panel.selected },
    );
    const doc = editorState().docs.find((entry) => entry.id === panel.docId);
    const parsedId = Number(panel.selected);
    historyCompare.set({
      docId: panel.docId,
      title: doc?.title ?? api.fileTitle(panel.path),
      snapshotId: panel.selected,
      label: formatSnapshotTime(
        item?.savedAtMs ?? (Number.isFinite(parsedId) ? parsedId : 0),
      ),
      oldText: snapshot.content,
    });
  } catch (error) {
    toastError(error);
  }
}

async function restoreHistorySnapshot(): Promise<void> {
  const panel = historyPanel();
  const targetId = historyCompare()?.snapshotId ?? panel?.selected;
  if (!panel || !targetId) return;
  try {
    const snapshot = await api.request<{ content: string; encoding: string; bytes: number }>(
      "files.history_read",
      { path: panel.path, id: targetId },
    );
    const state = editorState();
    const source = state.docs.find((entry) => entry.id === panel.docId);
    const normalized = normalizeEol(snapshot.content);
    const doc: EditorDoc = {
      ...untitledDoc(),
      title: `${source?.title ?? api.fileTitle(panel.path)} (${pick("历史版本", "history")})`,
      content: normalized.content,
      savedContent: "",
      encoding: snapshot.encoding || "utf-8",
      eol: normalized.eol,
      indent: detectIndent(normalized.content),
    };
    patch({
      docs: [...state.docs, doc],
      active: doc.id,
      closeConfirm: null,
      conflict: null,
      rename: null,
    });
    void persistNow();
    toast("success", pick("已恢复到新标签", "Restored into a new tab"));
  } catch (error) {
    toastError(error);
  }
}

async function clearHistorySnapshots(): Promise<void> {
  const panel = historyPanel();
  if (!panel) return;
  if (!panel.confirmClear) {
    historyPanel.set({ ...panel, confirmClear: true });
    return;
  }
  try {
    await api.request("files.history_clear", { path: panel.path });
    historyPanel.set({ ...panel, items: [], selected: null, confirmClear: false });
    historyCompare.set(null);
    toast("success", pick("已清空历史版本", "History cleared"));
  } catch (error) {
    toastError(error);
  }
}

function toggleComparePick(id: number): void {
  const current = comparePick();
  if (current.includes(id)) {
    comparePick.set(current.filter((item) => item !== id));
    return;
  }
  const next = [...current, id];
  while (next.length > 2) next.shift();
  comparePick.set(next);
}

function openTabCompare(): void {
  const ids = comparePick();
  if (ids.length < 2) {
    toast("info", pick("请在侧栏选择两个标签后对比", "Pick two tabs in the sidebar to compare"));
    return;
  }
  const state = editorState();
  const left = state.docs.find((doc) => doc.id === ids[0]);
  const right = state.docs.find((doc) => doc.id === ids[1]);
  if (!left || !right) {
    toast("info", pick("所选标签已关闭", "A selected tab was closed"));
    comparePick.set([]);
    return;
  }
  if (left.largeFile || right.largeFile) {
    toast("info", pick("大文件只读视图不参与文本对比", "Large-file views cannot be compared as text"));
    return;
  }
  historyPanel.set(null);
  historyCompare.set(null);
  tabCompare.set({ leftId: left.id, rightId: right.id, swap: false });
}

function swapTabCompare(): void {
  const current = tabCompare();
  if (!current) return;
  tabCompare.set({ ...current, swap: !current.swap });
}

async function copyTabCompareDiff(): Promise<void> {
  const current = tabCompare();
  if (!current) return;
  const state = editorState();
  const a = state.docs.find((doc) => doc.id === (current.swap ? current.rightId : current.leftId));
  const b = state.docs.find((doc) => doc.id === (current.swap ? current.leftId : current.rightId));
  if (!a || !b) return;
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: "text_compare",
      input: `${a.content}\n---\n${b.content}`,
      params: { ignore_whitespace: "false", ignore_case: "false", ignore_eol: "false" },
    });
    const extra = (result.extra as { text?: string } | null) ?? {};
    await Clipboard.writeText(extra.text ?? result.output ?? "");
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

async function exportTabComparePatch(): Promise<void> {
  const current = tabCompare();
  if (!current) return;
  const state = editorState();
  const a = state.docs.find((doc) => doc.id === (current.swap ? current.rightId : current.leftId));
  const b = state.docs.find((doc) => doc.id === (current.swap ? current.leftId : current.rightId));
  if (!a || !b) return;
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: "text_compare",
      input: `${a.content}\n---\n${b.content}`,
      params: { ignore_whitespace: "false", ignore_case: "false", ignore_eol: "false" },
    });
    const extra = (result.extra as { text?: string } | null) ?? {};
    const patch = extra.text ?? result.output ?? "";
    if (!patch) return;
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("导出补丁", "Export patch"),
      defaultName: "changes.patch",
      filterName: "Patch",
      extensions: ["patch", "diff"],
    });
    if (!path) return;
    await api.request("files.write_text", { path, content: patch });
    toast("success", pick("已导出补丁", "Patch exported"));
  } catch (error) {
    toastError(error);
  }
}

function closeTabCompare(): void {
  tabCompare.set(null);
}

/* ------------------------------- 命名风格 / 大小写 / 位置历史 / 批量动作 ------------------------------- */

interface EditLocation {
  docId: number;
  line: number;
  column: number;
  atMs: number;
}

const locationBack: EditLocation[] = [];
const locationForward: EditLocation[] = [];
let suppressLocation = false;
const LOCATION_GAP_MS = 2000;
const LOCATION_JUMP_LINES = 10;
const LOCATION_MAX = 100;

function recordEditLocation(docId: number, line: number, column: number): void {
  if (suppressLocation) return;
  const entry: EditLocation = { docId, line, column, atMs: Date.now() };
  const top = locationBack[locationBack.length - 1];
  if (top && top.docId === docId) {
    const withinGap = entry.atMs - top.atMs < LOCATION_GAP_MS;
    const nearby = Math.abs(line - top.line) < LOCATION_JUMP_LINES;
    if (withinGap || nearby) {
      locationBack[locationBack.length - 1] = entry;
      return;
    }
  }
  locationBack.push(entry);
  if (locationBack.length > LOCATION_MAX) {
    locationBack.splice(0, locationBack.length - LOCATION_MAX);
  }
  locationForward.length = 0;
}

function positionBefore(a: EditorPosition, b: EditorPosition): boolean {
  return a.line < b.line || (a.line === b.line && a.column <= b.column);
}

function offsetOfPosition(lines: string[], position: EditorPosition): number {
  let offset = 0;
  for (let line = 0; line < position.line; line += 1) {
    offset += (lines[line]?.length ?? 0) + 1;
  }
  return offset + position.column;
}

function textInRange(lines: string[], start: EditorPosition, end: EditorPosition): string {
  if (start.line === end.line) {
    return (lines[start.line] ?? "").slice(start.column, end.column);
  }
  const parts: string[] = [];
  for (let line = start.line; line <= end.line; line += 1) {
    const text = lines[line] ?? "";
    if (line === start.line) parts.push(text.slice(start.column));
    else if (line === end.line) parts.push(text.slice(0, end.column));
    else parts.push(text);
  }
  return parts.join("\n");
}

function applyEditorEdits(value: string, edits: EditorEdit[]): string {
  const lines = value.split("\n");
  const positioned = edits
    .map((edit) => ({
      start: offsetOfPosition(lines, edit.range.start),
      end: offsetOfPosition(lines, edit.range.end),
      text: edit.text,
    }))
    .sort((a, b) => b.start - a.start);
  let out = value;
  for (const item of positioned) {
    out = `${out.slice(0, item.start)}${item.text}${out.slice(item.end)}`;
  }
  return out;
}

async function transformEditorSelection(
  transform: (text: string) => string,
  emptyMessage: string,
): Promise<void> {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  const view = editorApi();
  if (!doc || !view || doc.largeFile) {
    toast("info", emptyMessage);
    return;
  }
  try {
    const value = await view.value();
    const selections = await view.selections();
    const lines = value.split("\n");
    const edits: EditorEdit[] = [];
    for (const selection of selections) {
      let start = selection.anchor;
      let end = selection.head;
      if (!positionBefore(start, end)) {
        const swap = start;
        start = end;
        end = swap;
      }
      if (start.line === end.line && start.column === end.column) {
        const lineText = lines[start.line] ?? "";
        let left = start.column;
        let right = start.column;
        const isWordChar = (ch: string) => /[A-Za-z0-9_$-]/.test(ch);
        while (left > 0 && isWordChar(lineText[left - 1] ?? "")) left -= 1;
        while (right < lineText.length && isWordChar(lineText[right] ?? "")) right += 1;
        if (left === right) continue;
        start = { line: start.line, column: left };
        end = { line: start.line, column: right };
      }
      const text = textInRange(lines, start, end);
      const next = transform(text);
      if (next !== text) edits.push({ range: { start, end }, text: next });
    }
    if (edits.length > 0) {
      const nextContent = applyEditorEdits(value, edits);
      view.edit(edits);
      updateDoc(doc.id, () => ({ content: nextContent }));
      schedulePersist();
    }
    view.focus();
  } catch (error) {
    toastError(error);
  }
}

/** 全局快捷键：在启用的命名风格间循环切换选中文本（无选区取光标所在单词）。 */
export function shortcutEditorCycleNamingCase(): void {
  const prefs = shell().namingConvention;
  const enabled = prefs.enabled.length > 0 ? prefs.enabled : DEFAULT_NAMING_ENABLED;
  const order = prefs.order.length > 0 ? prefs.order : DEFAULT_NAMING_ORDER;
  void transformEditorSelection(
    (text) => cycleNamingCase(text, enabled, order),
    pick("请先在编辑器中选中文本", "Select text in the editor first"),
  );
}

/** 全局快捷键：切换选中文本大小写（无选区取光标所在单词）。 */
export function shortcutEditorToggleCase(): void {
  void transformEditorSelection(
    toggleCase,
    pick("请先在编辑器中选中文本", "Select text in the editor first"),
  );
}

async function revealEditLocation(target: EditLocation): Promise<void> {
  suppressLocation = true;
  try {
    if (
      editorState().active !== target.docId &&
      editorState().docs.some((doc) => doc.id === target.docId)
    ) {
      selectEditorTab(target.docId);
    }
    for (let attempt = 0; attempt < 25; attempt += 1) {
      const view = editorApi();
      if (view) {
        try {
          view.goToLine(target.line);
          view.setSelections([
            {
              anchor: { line: target.line, column: target.column },
              head: { line: target.line, column: target.column },
            },
          ]);
          view.revealPosition({ line: target.line, column: target.column }, false);
          view.focus();
          setEditorCursor(target.line, target.column, 0);
        } catch {
          /* 编辑器尚未就绪 */
        }
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, 80));
    }
  } finally {
    suppressLocation = false;
  }
}

/** 全局快捷键 / 菜单：回到上一个编辑位置（跨标签）。 */
export function shortcutEditorNavigateBack(): void {
  const state = editorState();
  const current = state.docs.find((doc) => doc.id === state.active);
  if (current && !current.largeFile) {
    const top = locationBack[locationBack.length - 1];
    if (
      !top ||
      top.docId !== current.id ||
      top.line !== current.cursorLine ||
      top.column !== current.cursorCol
    ) {
      locationBack.push({
        docId: current.id,
        line: current.cursorLine,
        column: current.cursorCol,
        atMs: Date.now(),
      });
    }
  }
  if (locationBack.length < 2) {
    toast("info", pick("没有上一个编辑位置", "No previous edit location"));
    return;
  }
  const popped = locationBack.pop();
  if (popped) locationForward.push(popped);
  const target = locationBack[locationBack.length - 1];
  if (target) void revealEditLocation(target);
}

/** 全局快捷键 / 菜单：前进到下一个编辑位置（跨标签）。 */
export function shortcutEditorNavigateForward(): void {
  const target = locationForward.pop();
  if (!target) {
    toast("info", pick("没有下一个编辑位置", "No next edit location"));
    return;
  }
  const state = editorState();
  const current = state.docs.find((doc) => doc.id === state.active);
  if (current && !current.largeFile) {
    locationBack.push({
      docId: current.id,
      line: current.cursorLine,
      column: current.cursorCol,
      atMs: Date.now(),
    });
    if (locationBack.length > LOCATION_MAX) {
      locationBack.splice(0, locationBack.length - LOCATION_MAX);
    }
  }
  void revealEditLocation(target);
}

/** 标题栏 File 菜单可用状态（与 Tauri 一致：无文档/大文件只读时禁用保存与关闭）。 */
export function editorMenuState(): { hasDoc: boolean; canSave: boolean; canSaveAll: boolean } {
  const docs = editorState().docs;
  const active = docs.find((doc) => doc.id === editorState().active);
  return {
    hasDoc: docs.length > 0,
    canSave: Boolean(active && !active.largeFile && (isDirty(active) || !active.path)),
    canSaveAll: docs.some((doc) => isDirty(doc) && !doc.largeFile),
  };
}

/** 全局快捷键：保存全部脏标签（未命名标签逐个走另存为）。 */
export function shortcutEditorSaveAll(): void {
  void saveAllEditorTabs();
}

async function saveAllEditorTabs(): Promise<void> {
  const docs = editorState().docs.filter((doc) => isDirty(doc) && !doc.largeFile);
  if (docs.length === 0) {
    toast("info", pick("没有需要保存的更改", "Nothing to save"));
    return;
  }
  for (const doc of docs) {
    if (doc.path) {
      await writeEditorFile(doc.id, doc.path, false);
    } else {
      await saveEditorAs(doc.id);
    }
  }
}

/** 全局快捷键 / 菜单：关闭全部非固定标签（有脏标签时先确认，不保存则整批关闭）。 */
export function shortcutEditorCloseAll(): void {
  const state = editorState();
  const dirty = state.docs.find((doc) => isDirty(doc) && !doc.pinned);
  if (dirty) {
    patch({ closeConfirm: dirty.id, closeAll: true });
    return;
  }
  closeAllEditorTabs();
}

/** 关闭全部非固定标签并保留固定标签；无剩余标签时回到未命名标签。 */
export function closeAllEditorTabs(): void {
  const state = editorState();
  const closing = state.docs.filter((doc) => !doc.pinned);
  const pinned = state.docs.filter((doc) => doc.pinned);
  let docs = pinned;
  let active = docs[0]?.id ?? null;
  if (docs.length === 0) {
    const fresh = untitledDoc();
    docs = [fresh];
    active = fresh.id;
  } else if (!docs.some((doc) => doc.id === state.active)) {
    active = docs[docs.length - 1].id;
  }
  const recentlyClosed = [...closing.reverse(), ...state.recentlyClosed].slice(0, 20);
  comparePick.set([]);
  tabCompare.set(null);
  historyPanel.set(null);
  historyCompare.set(null);
  closeBatch.set(null);
  conflictCompare.set(null);
  patch({
    docs,
    active: active ?? docs[0].id,
    closeConfirm: null,
    closeAll: false,
    conflict: null,
    rename: null,
    recentlyClosed,
  });
  void persistNow();
}

/** 全局快捷键：切换查找替换条。 */
export function shortcutEditorToggleFind(): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (doc?.largeFile) return;
  toggleFind();
}

/** 全局快捷键：对比视图下一个 / 上一个差异。 */
export function shortcutEditorDiffNext(): void {
  try {
    void diffRefGetter?.()?.nextHunk();
  } catch {
    /* 无激活对比视图 */
  }
}

export function shortcutEditorDiffPrev(): void {
  try {
    void diffRefGetter?.()?.previousHunk();
  } catch {
    /* 无激活对比视图 */
  }
}

/* ------------------------------- 渲染 ------------------------------- */

export function EditorWorkspace(props: { entry: CatalogEntry }) {
  effect(() => {
    void ensureHydrated();
  });
  effect(() => {
    const timer = setInterval(() => void checkExternalChange(), 4000);
    return () => clearInterval(timer);
  });
  let editorRef!: EditorRef;
  editorApiGetter = () => editorRef;
  const state = () => editorState();
  const activeDoc = () => {
    const current = state();
    return current.docs.find((doc) => doc.id === current.active) ?? untitledDoc(current.active);
  };
  const isMarkdownDoc = () => activeDoc().language === "markdown" && !activeDoc().largeFile;
  const markdownPreviewSource = () => editorMarkdownPreviewSource(activeDoc().content);
  const languageSymbols = () => {
    const doc = activeDoc();
    return doc.largeFile ? [] : cachedLanguageAnalysis(doc.content, doc.language).symbols;
  };
  const stickyScope = () => {
    const doc = activeDoc();
    if (doc.largeFile || !shell().editorDisplay.stickyScroll) return null;
    return stickyScopeAt(languageSymbols(), doc.cursorLine);
  };
  const jumpToEditorLine = (line: number) => {
    editorApi()?.goToLine(Math.max(0, line));
    editorApi()?.focus();
  };
  const tabs = () =>
    state().docs.map((doc) => ({
      id: doc.id,
      title: doc.title,
      dirty: isDirty(doc),
      pinned: doc.pinned,
    }));
  const findQuery = () => state().findQuery.trim();

  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <TabStrip
        tabs={tabs()}
        active={state().active}
        onSelect={selectEditorTab}
        onClose={requestCloseEditorTab}
        onCloseOthers={requestCloseEditorOthers}
        onCloseRight={requestCloseEditorRight}
        onCloseSaved={closeSavedEditorTabs}
        onCloseAll={shortcutEditorCloseAll}
        onTogglePin={toggleEditorPin}
        onRename={renameEditorTab}
        onMove={moveEditorTab}
        onReorder={reorderEditorTab}
        onSave={saveEditorTab}
        onHistory={(id) => void openHistoryPanel(id)}
        onReveal={revealEditorTab}
        onCopyPath={(id) => void copyEditorTabPath(id)}
        hasPath={(id) => Boolean(editorState().docs.find((doc) => doc.id === id)?.path)}
      />
      <WorkspaceToolbar>
        <ActionButton
          label={t("打开的编辑器")}
          icon="list"
          onPress={toggleEditorSidebar}
          testID="editor-toggle-sidebar"
        />
        <ActionButton label={t("新建")} icon="file-plus" onPress={newEditorTab} testID="editor-new" />
        <ActionButton
          label={pick("重开", "Reopen")}
          icon="rotate-ccw"
          onPress={reopenClosedEditorTab}
          testID="editor-reopen"
        />
        <ActionButton label={t("打开")} icon="folder-open" onPress={() => void openEditorDialog()} />
        <ActionButton label={t("保存")} icon="save" onPress={saveEditorActive} testID="editor-save" />
        <ActionButton label={t("另存为")} onPress={() => void saveEditorAs(state().active)} />
        <ActionButton
          label={t("查找替换")}
          icon="search"
          onPress={toggleFind}
          testID="editor-toggle-find"
        />
        <ActionButton
          label={pick("补全", "Complete")}
          icon="sparkles"
          onPress={() => editorApi()?.showCompletions()}
          testID="editor-complete"
        />
        <ActionButton
          label={pick("转到定义", "Go to Definition")}
          icon="arrow-up-from-line"
          onPress={() => editorApi()?.run("goToDefinition")}
          testID="editor-goto-definition"
        />
        <ActionButton label={t("自动换行")} onPress={toggleWrap} />
        <If when={isMarkdownDoc()}>
          <ActionButton
            label={pick("预览", "Preview")}
            icon="eye"
            active={mdPreview()}
            onPress={() => {
              const next = !mdPreview();
              mdPreview.set(next);
              if (!next) mdPreviewFull.set(false);
            }}
            testID="editor-md-preview"
          />
        </If>
        <ActionButton label={t("字号 -")} onPress={() => adjustFont(-1)} />
        <ActionButton label={t("字号 +")} onPress={() => adjustFont(1)} />
        <ActionButton label={t("复制")} icon="copy" onPress={() => void copyActiveEditor()} />
        <View class="flex-1" />
        <Text class="text-[12px] font-mono text-muted-foreground">{`${Math.round(
          state().fontSize,
        )} px`}</Text>
      </WorkspaceToolbar>
      <If when={state().findOpen && !activeDoc().largeFile}>
        <EditorFindBar />
      </If>
      <If when={state().rename !== null}>
        <EditorRenameBar />
      </If>
      <If when={historyPanel() !== null}>
        <HistoryPanelBar />
      </If>
      <If when={state().conflict !== null}>
        {() => {
          const conflict = state().conflict;
          const id = conflict?.id ?? 0;
          return conflict?.mode === "modified" ? (
            <View
              class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
              testID="editor-conflict-bar"
            >
              <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
                {pick("文件已被外部修改，保存冲突。", "File changed on disk; save conflict.")}
              </Text>
              <Btn variant="primary" onPress={overwriteEditorConflict} class="h-7" testID="editor-conflict-overwrite">
                <Text class="text-[12px] text-primary-foreground">
                  {pick("覆盖保存", "Overwrite")}
                </Text>
              </Btn>
              <ActionButton
                label={pick("对比", "Compare")}
                onPress={() => void compareEditorConflict()}
                testID="editor-conflict-compare"
              />
              <ActionButton
                label={pick("重新载入", "Reload")}
                onPress={() => void reloadEditorDoc(id)}
                testID="editor-conflict-reload"
              />
              <ActionButton label={t("取消")} onPress={() => patch({ conflict: null })} />
            </View>
          ) : (
            <View
              class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
              testID="editor-external-bar"
            >
              <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
                {pick("文件在磁盘上已被外部修改。", "File was modified on disk.")}
              </Text>
              <ActionButton
                label={pick("重新载入", "Reload")}
                onPress={() => void reloadEditorDoc(id)}
                testID="editor-external-reload"
              />
              <ActionButton
                label={pick("忽略", "Dismiss")}
                onPress={() =>
                  patch({
                    conflict: null,
                    externalDismissed: { id, mtimeMs: conflict?.diskMtimeMs ?? 0 },
                  })
                }
                testID="editor-external-dismiss"
              />
            </View>
          );
        }}
      </If>
      <If when={binaryPrompt() !== null}>
        {() => {
          const path = binaryPrompt() ?? "";
          return (
            <View
              class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
              testID="editor-binary-bar"
            >
              <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
                {pick(
                  "检测到二进制文件，按文本打开可能显示为乱码。",
                  "Binary file detected; opening as text may show garbled characters.",
                )}
              </Text>
              <Btn
                variant="primary"
                onPress={() => {
                  binaryPrompt.set(null);
                  void openEditorPath(path, true);
                }}
                class="h-7"
                testID="editor-binary-open-anyway"
              >
                <Text class="text-[12px] text-primary-foreground">
                  {pick("仍然打开", "Open anyway")}
                </Text>
              </Btn>
              <ActionButton
                label={t("取消")}
                onPress={() => binaryPrompt.set(null)}
                testID="editor-binary-cancel"
              />
            </View>
          );
        }}
      </If>
      <If when={state().closeConfirm !== null}>
        {() => {
          const id = state().closeConfirm ?? 0;
          const doc = state().docs.find((item) => item.id === id);
          return (
            <CloseConfirmBar
              title={doc?.title ?? ""}
              hideSave={state().closeAll || closeBatch() !== null}
              onSaveClose={() => {
                if (doc?.path) {
                  void writeEditorFile(id, doc.path, true);
                } else {
                  void saveEditorAs(id);
                }
              }}
              onDiscard={() => {
                const batch = closeBatch();
                if (state().closeAll) {
                  closeBatch.set(null);
                  closeAllEditorTabs();
                } else if (batch) {
                  closeEditorTabsBatch(batch.action, batch.id);
                } else {
                  closeEditorNow(id);
                }
              }}
              onCancel={() => {
                closeBatch.set(null);
                patch({ closeConfirm: null, closeAll: false });
              }}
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
            size={state().sidebarWidth}
            minSize={SIDEBAR_MIN}
            maxSize={SIDEBAR_MAX}
            fixed
            visible={state().sidebarOpen}
            onResize={({ size }) => {
              const width = Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, size));
              if (Math.abs(width - state().sidebarWidth) > 1) {
                patch({ sidebarWidth: width });
                void persistNow();
              }
            }}
            class="min-w-0 min-h-0 flex-col"
          >
            <SearchAnchor
              anchor="text_editor:sidebar"
              class="flex-1 min-h-0 min-w-0 flex-col"
            >
              <EditorSidebar />
            </SearchAnchor>
          </ResizablePanel>
          <ResizablePanel class="min-w-0 min-h-0 flex-col">
            <If when={historyCompare() !== null}>
              <HistoryComparePanel />
            </If>
            <If when={tabCompare() !== null}>
              <TabComparePanel />
            </If>
            <If when={conflictCompare() !== null}>
              <ConflictComparePanel />
            </If>
            <If
              when={
                historyCompare() === null && tabCompare() === null && conflictCompare() === null
              }
            >
              <View class="flex-1 min-h-0 min-w-0 w-full flex-row">
                <If when={!(isMarkdownDoc() && mdPreview() && mdPreviewFull())}>
                <SearchAnchor
                  anchor="text_editor:workspace"
                  class="flex-1 min-h-0 min-w-0 flex-col relative"
                  testID="editor-workspace"
                >
                  <If when={stickyScope() !== null}>
                    {() => {
                      const scope = stickyScope();
                      return (
                        <View
                          class="h-6 shrink-0 w-full flex-row items-center gap-1.5 px-2 border-b border-border bg-secondary"
                          testID="editor-sticky-scope"
                          accessibilityLabel={`${scope?.kind ?? ""} ${scope?.name ?? ""}`}
                          onPress={() => jumpToEditorLine((scope?.line ?? 1) - 1)}
                        >
                          <Text class="text-[11px] font-mono text-accent-ink">{scope?.kind ?? ""}</Text>
                          <Text class="flex-1 min-w-0 text-[11px] font-mono text-foreground truncate">
                            {scope?.name ?? ""}
                          </Text>
                          <Text class="text-[11px] font-mono text-ink-3">{`L${scope?.line ?? 0}`}</Text>
                        </View>
                      );
                    }}
                  </If>
                  <View class="flex-1 min-h-0 min-w-0 w-full flex-row">
                    <View
                      class="flex-1 min-h-0 min-w-0"
                      testID="editor-input"
                      onContextMenu={(event: { pagePosition: { x: number; y: number } }) => {
                        if (activeDoc().largeFile) return;
                        showEditorContextMenu({
                          x: event.pagePosition.x,
                          y: event.pagePosition.y,
                          onFind: toggleFind,
                          onFindSelection: () => {
                            void (async () => {
                              const selected = await editorApi()?.selectedText();
                              if (!selected || !selected.trim()) {
                                toast(
                                  "info",
                                  pick("请先在编辑器中选中文本", "Select text in the editor first"),
                                );
                                return;
                              }
                              patch({ findOpen: true, findQuery: selected });
                            })();
                          },
                          onGoToDefinition: () => editorApi()?.run("goToDefinition"),
                          onShowCompletions: () => editorApi()?.showCompletions(),
                          onCycleNamingCase: shortcutEditorCycleNamingCase,
                          onToggleCase: shortcutEditorToggleCase,
                          onFold: () => editorApi()?.run("fold"),
                          onUnfold: () => editorApi()?.run("unfold"),
                          onFoldAll: () => editorApi()?.run("foldAll"),
                          onUnfoldAll: () => editorApi()?.run("unfoldAll"),
                          onToggleWrap: toggleWrap,
                          wrap: activeDoc().wordWrap,
                        });
                      }}
                    >
                      <If
                        when={activeDoc().largeFile}
                        else={
                          <Editor
                            ref={editorRef}
                            language={activeDoc().language}
                            value={activeDoc().content}
                            onChange={({ value }) => setEditorContent(value)}
                            diagnostics={
                              activeDoc().largeFile
                                ? undefined
                                : editorDiagnostics(activeDoc().content, activeDoc().language)
                            }
                            decorations={cachedBracketDecorations(activeDoc().content)}
                            indentGuides={shell().editorDisplay.indentationGuides}
                            onHover={(event: EditorHoverEvent) => {
                              const doc = activeDoc();
                              if (doc.largeFile) return;
                              editorHover.set(languageHover(doc.content, doc.language, event.offset));
                            }}
                            onHoverEnd={() => editorHover.set(null)}
                            onDefinitionRequest={(event: EditorDefinitionRequest) => {
                              const doc = activeDoc();
                              if (doc.largeFile) return;
                              const def = languageDefinition(doc.content, doc.language, event.offset);
                              if (!def) {
                                editorApi()?.hideDefinitionLink();
                                toast("info", pick("未找到定义", "No definition found"));
                                return;
                              }
                              if (event.trigger === "hover") {
                                editorApi()?.presentDefinitionLink(event.id, event.range);
                                return;
                              }
                              const range = definitionSelection(doc.content, def);
                              editorApi()?.goToLine(range.start.line);
                              editorApi()?.setSelections([
                                { anchor: range.start, head: range.end },
                              ]);
                              editorApi()?.focus();
                              toast(
                                "info",
                                `${def.kind} ${def.name} · L${def.line}:${def.column}`,
                              );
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
                              setEditorCursor(primary.head.line, primary.head.column, chars);
                            }}
                            fontSize={state().fontSize}
                            lineHeight={Math.max(18, state().fontSize + 7)}
                            softWrap={activeDoc().wordWrap}
                            readOnly={false}
                            tabSize={
                              resolvedIndent(activeDoc()) === "tab"
                                ? 4
                                : Number(resolvedIndent(activeDoc()))
                            }
                            hardTabs={resolvedIndent(activeDoc()) === "tab"}
                            completion
                            onCompletionRequest={(event: EditorCompletionRequest) => {
                              const doc = activeDoc();
                              const window = completionScanWindow(doc.content, event.offset);
                              const words = editorWordCompletions(window, event.query);
                              const semantic = languageCompletionItems(
                                doc.content,
                                doc.language,
                                event.offset,
                                50,
                              );
                              const items = mergeEditorCompletions(semantic, words, event.query);
                              // 工具栏触发时编辑器获取焦点在下一拍生效，延后一拍呈现候选。
                              setTimeout(() => editorApi()?.presentCompletions(event.id, items), 0);
                            }}
                            search={
                              state().findOpen && state().findQuery.trim() !== ""
                                ? {
                                    query: state().findQuery,
                                    caseSensitive: state().findCaseSensitive,
                                    wholeWord: state().findWholeWord,
                                    regex: state().findRegex,
                                  }
                                : undefined
                            }
                            onSearchChange={(event: { result: EditorSearchResult }) => {
                              const count = event.result.count;
                              if (editorState().matchCount !== count) patch({ matchCount: count });
                            }}
                            onFindWithSelection={({ query }) => {
                              if (activeDoc().largeFile || !query) return;
                              patch({ findOpen: true, findQuery: query });
                            }}
                            class="flex-1 w-full h-full"
                          />
                        }
                      >
                        <Each of={[`${activeDoc().id}:${activeDoc().path ?? ""}`]} key={(key) => key}>
                          {(key) => {
                            const current = activeDoc();
                            return (
                              <LargeFileView
                                path={current.path ?? ""}
                                fontSize={state().fontSize}
                              />
                            );
                          }}
                        </Each>
                      </If>
                    </View>
                    <If when={!activeDoc().largeFile && shell().editorDisplay.minimap}>
                      <View
                        class="w-[16px] shrink-0 min-h-0 flex-col gap-[1px] px-[2px] py-1 border-l border-border bg-sidebar overflow-hidden"
                        testID="editor-minimap"
                        accessibilityLabel={pick("文档缩略图", "Document minimap")}
                      >
                        <Each
                          of={cachedMinimapRows(activeDoc().content, 64)}
                          key={(row) => String(row.line)}
                        >
                          {(row) => (
                            <View
                              class="h-[2px] shrink-0 rounded-[1px] bg-ink-3 hover:bg-accent-ink"
                              style={{
                                width: `${Math.max(14, Math.round(row().density * 100))}%`,
                                marginLeft: `${row().indent * 3}%`,
                              }}
                              onPress={() => jumpToEditorLine(row().line - 1)}
                            />
                          )}
                        </Each>
                      </View>
                    </If>
                  </View>
                  <If when={editorHover() !== null}>
                    {() => {
                      const info = editorHover();
                      return (
                        <View
                          class="absolute bottom-2 right-5 px-2.5 py-1.5 rounded-[8px] border border-border bg-popover shadow-md flex-col gap-0.5"
                          testID="editor-hover-card"
                          role="status"
                          accessibilityLabel={`${info?.kind ?? ""} ${info?.name ?? ""}`}
                        >
                          <View class="flex-row items-center gap-1.5">
                            <Text class="text-[11px] font-mono text-accent-ink">{info?.kind ?? ""}</Text>
                            <Text class="text-[12px] font-medium text-foreground">{info?.name ?? ""}</Text>
                            <Text class="text-[11px] font-mono text-muted-foreground">
                              {`L${info?.line ?? 0}:${info?.column ?? 0}`}
                            </Text>
                          </View>
                          <Text class="text-[11px] text-muted-foreground">
                            {`${info?.references ?? 0} ${pick("处引用", "references")}`}
                          </Text>
                        </View>
                      );
                    }}
                  </If>
                </SearchAnchor>
                </If>
                <If when={isMarkdownDoc() && mdPreview()}>
                  <SearchAnchor
                    anchor="text_editor:preview"
                    class={
                      mdPreviewFull()
                        ? "flex-1 min-h-0 flex-col"
                        : "w-[44%] min-w-[220px] min-h-0 flex-col border-l border-border"
                    }
                    testID="editor-md-preview-pane"
                  >
                    <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
                      <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
                        {pick("Markdown 预览", "Markdown preview")}
                      </Text>
                      <ActionButton
                        label={pick("复制 HTML", "Copy HTML")}
                        icon="copy"
                        onPress={() => void copyActiveMarkdownHtml()}
                        testID="editor-md-preview-copy"
                      />
                      <ActionButton
                        label={
                          mdPreviewFull()
                            ? pick("分栏", "Split")
                            : pick("全宽预览", "Full width")
                        }
                        icon={mdPreviewFull() ? "list" : "eye"}
                        active={mdPreviewFull()}
                        onPress={() => mdPreviewFull.set(!mdPreviewFull())}
                        testID="editor-md-preview-full"
                      />
                      <ActionButton
                        label={t("关闭")}
                        onPress={() => {
                          mdPreview.set(false);
                          mdPreviewFull.set(false);
                        }}
                        testID="editor-md-preview-close"
                      />
                    </View>
                    <View
                      class="flex-1 min-h-0 w-full"
                      testID="editor-md-preview-content"
                    >
                      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
                        <View class="w-full p-3">
                          <TextView
                            markdown={markdownPreviewSource()}
                            selectable
                            classes={{
                              blockquote: "text-muted-foreground",
                              codeBlock: "bg-muted",
                              codeBlockCode: "text-foreground",
                              link: "text-primary",
                              table: "border-border",
                            }}
                          />
                        </View>
                      </Scroll>
                    </View>
                  </SearchAnchor>
                </If>
              </View>
            </If>
          </ResizablePanel>
        </ResizablePanelGroup>
      </View>
      <EditorStatusBar doc={activeDoc} />
    </View>
  );
}

function EditorRenameBar() {
  const state = () => editorState();
  return (
    <View class="h-10 shrink-0 w-full flex-row items-center gap-1.5 px-3 border-b border-border bg-muted">
      <SmallField
        value={state().rename?.value ?? ""}
        onChange={(value) => {
          const current = state().rename;
          if (current) patch({ rename: { id: current.id, value } });
        }}
        placeholder={pick("标签名称", "Tab title")}
        class="flex-1"
        testID="editor-rename-input"
      />
      <Btn variant="primary" onPress={confirmEditorRename} class="h-7" testID="editor-rename-confirm">
        <Text class="text-[12px] text-primary-foreground">{t("确定")}</Text>
      </Btn>
      <ActionButton label={t("取消")} onPress={() => patch({ rename: null })} />
    </View>
  );
}

function EditorFindBar() {
  const state = () => editorState();
  const flag = (label: string, active: boolean, testID: string, onPress: () => void) => (
    <Btn
      variant="action"
      onPress={onPress}
      classList={{ "bg-sidebar-accent border-primary": active }}
      class="h-6 px-1.5 rounded-[5px] border border-border"
      accessibilityLabel={label}
      testID={testID}
    >
      <Text class="text-[11px] font-mono text-foreground">{label}</Text>
    </Btn>
  );
  return (
    <View class="h-[38px] shrink-0 w-full flex-row items-center gap-1.5 px-3 border-b border-border bg-muted">
      <SmallField
        value={state().findQuery}
        onChange={(value) => patch({ findQuery: value })}
        placeholder={t("查找")}
        class="w-[200px]"
        testID="editor-find-query"
      />
      <SmallField
        value={state().replaceQuery}
        onChange={(value) => patch({ replaceQuery: value })}
        placeholder={t("替换为")}
        class="w-[180px]"
        testID="editor-find-replace"
      />
      {flag(
        "Aa",
        state().findCaseSensitive,
        "editor-find-case",
        () => patch({ findCaseSensitive: !state().findCaseSensitive }),
      )}
      {flag(
        "ab",
        state().findWholeWord,
        "editor-find-word",
        () => patch({ findWholeWord: !state().findWholeWord }),
      )}
      {flag(".*", state().findRegex, "editor-find-regex", () =>
        patch({ findRegex: !state().findRegex }),
      )}
      <ActionButton
        label={t("上一个")}
        onPress={() => editorApi()?.run("findPrevious")}
      />
      <ActionButton label={t("下一个")} onPress={() => editorApi()?.run("findNext")} />
      <ActionButton
        label={t("替换")}
        onPress={() => {
          editorApi()?.replace(state().replaceQuery);
        }}
      />
      <ActionButton
        label={t("全部替换")}
        onPress={() => {
          void editorApi()
            ?.replaceAll(state().replaceQuery)
            .then((outcome) => {
              toast("success", tFmt("已替换 {{count}} 处", [String(outcome.count)]));
            })
            .catch(toastError);
        }}
      />
      <Text class="text-[12px] font-mono text-muted-foreground">
        {state().findQuery.trim() === "" ? "" : `${state().matchCount} ${t("匹配")}`}
      </Text>
      <View class="flex-1" />
      <ActionButton label={t("关闭")} icon="x" onPress={toggleFind} />
    </View>
  );
}

function HistoryPanelBar() {
  const panel = () => historyPanel();
  return (
    <View
      class="shrink-0 w-full flex-col border-b border-border bg-muted"
      testID="editor-history-bar"
    >
      <View class="h-8 w-full flex-row items-center gap-2 px-3">
        <Icon name="history" size={13} color="muted-foreground" />
        <Text class="text-[12px] font-medium text-foreground">
          {pick("历史版本", "File history")}
        </Text>
        <Text class="flex-1 min-w-0 text-[11px] font-mono text-muted-foreground truncate">
          {`${panel()?.path ?? ""} · ${panel()?.items.length ?? 0} ${pick("个版本", "versions")}`}
        </Text>
        <ActionButton
          label={pick("对比当前", "Compare")}
          onPress={() => void compareHistorySnapshot()}
          testID="editor-history-compare"
          class="h-[24px]"
        />
        <ActionButton
          label={pick("恢复为新标签", "Restore")}
          onPress={() => void restoreHistorySnapshot()}
          testID="editor-history-restore"
          class="h-[24px]"
        />
        <ActionButton
          label={
            panel()?.confirmClear ? pick("确认清空？", "Confirm clear?") : pick("清空", "Clear")
          }
          onPress={() => void clearHistorySnapshots()}
          testID={panel()?.confirmClear ? "editor-history-clear-confirm" : "editor-history-clear"}
          class="h-[24px]"
        />
        <ActionButton
          label={t("关闭")}
          icon="x"
          onPress={closeHistoryPanel}
          testID="editor-history-close"
          class="h-[24px]"
        />
      </View>
      <Scroll class="w-full max-h-[128px]" wheelMomentum>
        <View class="w-full flex-col gap-px px-2 pb-1.5">
          <If when={panel()?.loading === true}>
            <Text class="text-[12px] text-muted-foreground px-1 py-1.5">
              {pick("加载中…", "Loading…")}
            </Text>
          </If>
          <If when={panel()?.loading === false && (panel()?.items.length ?? 0) === 0}>
            <Text
              class="text-[12px] text-muted-foreground px-1 py-1.5"
              testID="editor-history-empty"
            >
              {pick(
                "暂无历史版本（覆盖保存前会自动快照旧内容）",
                "No history yet (old content is snapshotted before overwriting)",
              )}
            </Text>
          </If>
          <Each of={panel()?.items ?? []} key={(item) => item.id}>
            {(item) => {
              const active = () => panel()?.selected === item().id;
              return (
                <View
                  class={`w-full h-7 flex-row items-center gap-2 px-2 rounded-[5px] ${
                    active() ? "bg-sidebar-accent" : "hover:bg-accent"
                  }`}
                  onPress={() => {
                    const current = panel();
                    if (current) historyPanel.set({ ...current, selected: item().id });
                  }}
                  testID={`editor-history-item-${item().id}`}
                  accessibilityLabel={formatSnapshotTime(item().savedAtMs)}
                >
                  <Text
                    class={`flex-1 min-w-0 text-[12px] truncate ${
                      active() ? "font-medium text-foreground" : "text-foreground"
                    }`}
                  >
                    {formatSnapshotTime(item().savedAtMs)}
                  </Text>
                  <Text class="text-[11px] font-mono text-muted-foreground">
                    {api.formatBytes(item().originalBytes)}
                  </Text>
                </View>
              );
            }}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

function HistoryComparePanel() {
  const compare = () => historyCompare();
  let diffRef!: DiffViewRef;
  diffRefGetter = () => diffRef;
  const currentDoc = () => {
    const state = editorState();
    return state.docs.find((item) => item.id === compare()?.docId) ?? null;
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 w-full flex-col" testID="editor-history-diff">
      <View class="h-8 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-input">
        <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
          {`${compare()?.title ?? ""} · ${pick("历史版本", "History")} ${compare()?.label ?? ""} ↔ ${pick("当前编辑", "Current")}`}
        </Text>
        <ActionButton
          label={pick("恢复为新标签", "Restore")}
          onPress={() => void restoreHistorySnapshot()}
          testID="editor-history-diff-restore"
        />
        <ActionButton
          label={t("关闭")}
          icon="x"
          onPress={() => historyCompare.set(null)}
          testID="editor-history-diff-close"
        />
      </View>
      <View class="flex-1 min-h-0 w-full">
        <DiffView
          ref={diffRef}
          oldValue={compare()?.oldText ?? ""}
          newValue={currentDoc()?.content ?? ""}
          layout="split"
          language={currentDoc()?.language ?? "plaintext"}
          fontSize={editorState().fontSize}
          lineHeight={Math.max(18, editorState().fontSize + 7)}
          expandAll
          class="flex-1 min-h-0 w-full"
        />
      </View>
    </View>
  );
}

function ConflictComparePanel() {
  const compare = () => conflictCompare();
  let diffRef!: DiffViewRef;
  diffRefGetter = () => diffRef;
  const currentDoc = () => {
    const state = editorState();
    return state.docs.find((item) => item.id === compare()?.docId) ?? null;
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 w-full flex-col" testID="editor-conflict-diff">
      <View class="h-8 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-input">
        <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
          {`${currentDoc()?.title ?? ""} · ${pick("磁盘版本", "On disk")} ↔ ${pick("当前编辑", "Current")}`}
        </Text>
        <ActionButton
          label={pick("覆盖保存", "Overwrite")}
          onPress={() => overwriteEditorConflict()}
          testID="editor-conflict-diff-overwrite"
        />
        <ActionButton
          label={pick("重新载入", "Reload")}
          onPress={() => {
            const id = compare()?.docId;
            if (id !== undefined) void reloadEditorDoc(id);
          }}
          testID="editor-conflict-diff-reload"
        />
        <ActionButton
          label={t("关闭")}
          icon="x"
          onPress={() => conflictCompare.set(null)}
          testID="editor-conflict-diff-close"
        />
      </View>
      <View class="flex-1 min-h-0 w-full">
        <DiffView
          ref={diffRef}
          oldValue={compare()?.oldText ?? ""}
          newValue={currentDoc()?.content ?? ""}
          layout="split"
          language={currentDoc()?.language ?? "plaintext"}
          fontSize={editorState().fontSize}
          lineHeight={Math.max(18, editorState().fontSize + 7)}
          expandAll
          class="flex-1 min-h-0 w-full"
        />
      </View>
    </View>
  );
}

function TabComparePanel() {
  const compare = () => tabCompare();
  let diffRef!: DiffViewRef;
  diffRefGetter = () => diffRef;
  const docs = () => {
    const state = editorState();
    const current = compare();
    if (!current) return { left: null, right: null };
    const first = state.docs.find((doc) => doc.id === current.leftId) ?? null;
    const second = state.docs.find((doc) => doc.id === current.rightId) ?? null;
    return current.swap ? { left: second, right: first } : { left: first, right: second };
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 w-full flex-col" testID="editor-tab-compare">
      <View class="h-8 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-input">
        <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
          {`${docs().left?.title ?? ""} ↔ ${docs().right?.title ?? ""}`}
        </Text>
        <ActionButton
          label={pick("忽略空白", "Ignore whitespace")}
          active={tabCompareIgnoreWs()}
          onPress={() => tabCompareIgnoreWs.set(!tabCompareIgnoreWs())}
          testID="editor-compare-ignore-ws"
        />
        <ActionButton
          label={tabCompareLayout() === "split" ? pick("统一视图", "Unified") : pick("并排", "Split")}
          active={tabCompareLayout() === "unified"}
          onPress={() =>
            tabCompareLayout.set(tabCompareLayout() === "split" ? "unified" : "split")
          }
          testID="editor-compare-layout"
        />
        <ActionButton
          label={pick("折叠未变更", "Fold unchanged")}
          active={tabCompareFold()}
          onPress={() => tabCompareFold.set(!tabCompareFold())}
          testID="editor-compare-fold"
        />
        <ActionButton
          label={pick("交换", "Swap")}
          icon="arrow-left-right"
          onPress={swapTabCompare}
          testID="editor-compare-swap"
        />
        <ActionButton
          label={pick("复制差异", "Copy diff")}
          icon="copy"
          onPress={() => void copyTabCompareDiff()}
          testID="editor-compare-copy"
        />
        <ActionButton
          label={pick("导出补丁", "Export patch")}
          icon="save"
          onPress={() => void exportTabComparePatch()}
          testID="editor-compare-patch"
        />
        <ActionButton
          label={t("关闭")}
          icon="x"
          onPress={closeTabCompare}
          testID="editor-compare-close"
        />
      </View>
      <View class="flex-1 min-h-0 w-full">
        <DiffView
          ref={diffRef}
          oldValue={docs().left?.content ?? ""}
          newValue={docs().right?.content ?? ""}
          layout={tabCompareLayout()}
          ignoreWhitespace={tabCompareIgnoreWs()}
          language={docs().left?.language ?? "plaintext"}
          fontSize={editorState().fontSize}
          lineHeight={Math.max(18, editorState().fontSize + 7)}
          expandAll={!tabCompareFold()}
          contextLines={tabCompareFold() ? 3 : undefined}
          class="flex-1 min-h-0 w-full"
        />
      </View>
    </View>
  );
}

function EditorSidebar() {
  const state = () => editorState();
  return (
    <View class="w-full h-full min-h-0 flex-col border-r border-border bg-card">
      <View class="h-7 shrink-0 flex-row items-center justify-between gap-1 border-b border-input px-1.5">
        <Text class="min-w-0 flex-1 text-[12px] font-medium text-muted-foreground truncate">
          {t("打开的编辑器")}
        </Text>
        <Text class="text-[12px] text-muted-foreground">{String(state().docs.length)}</Text>
        <ActionButton
          icon="save"
          accessibilityLabel={pick("全部保存", "Save all")}
          onPress={shortcutEditorSaveAll}
          testID="editor-save-all"
          class="h-[22px] px-1"
        />
        <ActionButton
          icon="x"
          accessibilityLabel={pick("全部关闭", "Close all")}
          onPress={shortcutEditorCloseAll}
          testID="editor-close-all"
          class="h-[22px] px-1"
        />
      </View>
      <View class="h-7 shrink-0 w-full flex-row items-center gap-1 px-1.5 border-b border-input">
        <ActionButton
          label={pick("历史", "History")}
          icon="history"
          onPress={() => void openHistoryPanel()}
          testID="editor-history"
          class="h-[22px] px-1"
        />
        <ActionButton
          label={pick(`对比 (${comparePick().length})`, `Compare (${comparePick().length})`)}
          icon="diff"
          onPress={openTabCompare}
          testID="editor-compare-run"
          class="h-[22px] px-1"
        />
      </View>
      <Scroll class="flex-1 min-h-0" wheelMomentum>
        <View class="w-full flex-col gap-px p-1.5">
          <If when={state().docs.length === 0}>
            <Text class="text-[12px] text-muted-foreground px-1.5 py-2">
              {t("无打开的编辑器")}
            </Text>
          </If>
          <Each of={state().docs} key={(doc) => doc.id}>
            {(doc) => {
              const index = () => state().docs.findIndex((item) => item.id === doc().id);
              const picked = () => comparePick().includes(doc().id);
              return (
                <View
                  class={`w-full h-7 flex-row items-center gap-1 rounded-[6px] hover:bg-accent ${
                    doc().id === state().active ? "bg-secondary" : ""
                  }`}
                >
                  <View
                    class="flex-1 min-w-0 h-7 flex-row items-center gap-1 px-1.5 rounded-[6px]"
                    onPress={() => selectEditorTab(doc().id)}
                    accessibilityLabel={doc().title}
                  >
                    <Text
                      class={`text-[12px] truncate ${
                        doc().id === state().active
                          ? "text-foreground"
                          : "text-muted-foreground"
                      }`}
                    >
                      {doc().title}
                    </Text>
                    <If when={isDirty(doc())}>
                      <View class="size-1.5 shrink-0 rounded-full bg-primary" />
                    </If>
                  </View>
                  <Btn
                    variant="action"
                    onPress={() => toggleComparePick(doc().id)}
                    testID={`editor-compare-pick-${index()}`}
                    accessibilityLabel={pick("加入对比", "Add to compare")}
                    classList={{ "border border-primary bg-sidebar-accent": picked() }}
                    class="h-[22px] px-1 rounded-[6px]"
                  >
                    <Icon name="diff" size={11} />
                  </Btn>
                  <ActionButton
                    icon="x"
                    accessibilityLabel={t("关闭")}
                    onPress={() => requestCloseEditorTab(doc().id)}
                    class="h-[22px] px-1"
                  />
                </View>
              );
            }}
          </Each>
        </View>
        <View class="w-full border-t border-border">
          <FolderTreeSection
            folders={state().folders}
            expandedDirs={state().expandedDirs}
            onAddFolder={addEditorFolder}
            onRemoveFolder={removeEditorFolder}
            onToggleDir={toggleEditorDir}
            onOpenFile={(path) => void openEditorPath(path)}
            onPathRenamed={renameEditorPaths}
            onPathDeleted={deleteEditorPaths}
          />
        </View>
      </Scroll>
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

function lineCount(text: string): number {
  return text === "" ? 0 : text.split("\n").length;
}

function EditorStatusBar(props: { doc: () => EditorDoc }) {
  const meta = () => activeMetaKey().split("|");
  const docId = () => Number(meta()[0] || "0");
  const currentLanguage = () => {
    const parts = meta();
    if (!parts[0]) return "plaintext";
    return parts[2] === "1" ? "auto" : parts[1] || "plaintext";
  };
  const currentEncoding = () => meta()[3] || "utf-8";
  const currentEol = () => (meta()[4] === "crlf" ? "crlf" : "lf");
  const currentIndent = () => {
    const value = meta()[5];
    return value === "4" || value === "tab" ? value : "2";
  };
  const currentIndentAuto = () => meta()[8] === "1";
  const hasPath = () => meta()[7] === "1";
  const left = () => {
    const current = props.doc();
    if (current.selectionChars > 0) {
      return `Ln ${current.cursorLine + 1}.${current.cursorCol + 1} · ${current.selectionChars} ${t(
        "已选",
      )} · ${byteLength(current.content)} ${t("字节")}`;
    }
    return `Ln ${current.cursorLine + 1}.${current.cursorCol + 1} · ${
      Array.from(current.content).length
    } ${t("字符")} · ${lineCount(current.content)} ${t("行")}`;
  };
  const savedLabel = () => {
    const current = props.doc();
    return isDirty(current)
      ? t("未保存")
      : current.savedAtMs > 0
        ? t("已保存")
        : t("就绪");
  };
  const diagnosticsCount = () => {
    const current = props.doc();
    if (current.largeFile) return 0;
    return cachedLanguageAnalysis(current.content, current.language).diagnostics.length;
  };
  const itemsForLanguage = () => {
    const list: Array<{ value: string; title: string }> = [
      { value: "auto", title: pick("自动", "Auto") },
    ];
    for (const item of LANGUAGES) {
      if (item.value === "auto") continue;
      list.push(item);
    }
    return list;
  };
  const eolItems = [
    { value: "lf", title: "LF" },
    { value: "crlf", title: "CRLF" },
  ];
  const indentItems = () => [
    { value: "auto", title: pick("跟随设置", "Follow settings") },
    { value: "2", title: pick("2 空格", "2 spaces") },
    { value: "4", title: pick("4 空格", "4 spaces") },
    { value: "tab", title: "Tab" },
  ];
  const compact = (
    testID: string,
    value: string,
    items: Array<{ value: string; title: string }>,
    onChange: (value: string) => void,
  ) => (
    <Select
      items={items}
      value={value}
      onChange={({ value: next }) => {
        if (next !== null) onChange(next);
      }}
      testID={testID}
      offset={4}
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[280px]"
      listClass="flex-col"
      itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
      trigger={
        <View
          class="h-[20px] px-1.5 flex-row items-center gap-1 rounded-[4px] hover:bg-accent"
          testID={`${testID}-trigger`}
        >
          <Text class="text-[11px] font-mono text-muted-foreground">
            {items.find((item) => item.value === value)?.title ?? value}
          </Text>
          <Icon name="chevron-down" size={10} color="muted-foreground" />
        </View>
      }
    />
  );
  const languageTitle = () => {
    const value = currentLanguage();
    if (value === "auto") return pick("自动", "Auto");
    return LANGUAGES.find((item) => item.value === value)?.title ?? value;
  };
  const indentTitle = () => {
    if (currentIndentAuto()) {
      const global = globalEditorIndent();
      const label = global === "tab" ? "Tab" : pick(`${global} 空格`, `${global} spaces`);
      return `${pick("跟随设置", "Follow settings")} · ${label}`;
    }
    const value = currentIndent();
    return value === "tab" ? "Tab" : pick(`${value} 空格`, `${value} spaces`);
  };
  return (
    <View class="h-[26px] shrink-0 w-full flex-row items-center justify-between gap-2 px-3 border-t border-border bg-card">
      <Text class="text-[12px] font-mono text-muted-foreground truncate">{left()}</Text>
      <View class="flex-row items-center gap-1.5 shrink-0">
        <Popover
          placement="top"
          align="end"
          offset={4}
          popupClass="rounded-[10px] border border-border bg-popover p-2 shadow-md w-[240px]"
          trigger={
            <View
              class="h-[20px] px-1.5 flex-row items-center gap-1 rounded-[4px] hover:bg-accent"
              testID="editor-format-trigger"
              accessibilityLabel={pick("文本格式", "Text format")}
            >
              <Text
                class="text-[11px] font-mono text-muted-foreground"
                testID="editor-format-summary"
              >
                {`${languageTitle()} · ${currentEncoding()} · ${currentEol().toUpperCase()} · ${indentTitle()}`}
              </Text>
              <Icon name="chevron-down" size={10} color="muted-foreground" />
            </View>
          }
        >
          <View class="w-full flex-col gap-2" testID="editor-format-popover">
            <View class="w-full flex-row items-center gap-2">
              <Text class="w-[64px] text-[12px] text-muted-foreground">
                {pick("语言", "Language")}
              </Text>
              {compact("editor-language", currentLanguage(), itemsForLanguage(), (value) =>
                setEditorLanguage(docId(), value),
              )}
            </View>
            <View class="w-full flex-row items-center gap-2">
              <Text class="w-[64px] text-[12px] text-muted-foreground">
                {pick("编码", "Encoding")}
              </Text>
              {compact("editor-encoding", currentEncoding(), ENCODINGS, (value) =>
                setEditorEncoding(docId(), value),
              )}
            </View>
            <View class="w-full flex-row items-center gap-2">
              <Text class="w-[64px] text-[12px] text-muted-foreground">EOL</Text>
              {compact("editor-eol", currentEol(), eolItems, (value) =>
                setEditorEol(docId(), value === "crlf" ? "crlf" : "lf"),
              )}
            </View>
            <If when={hasPath() && isDirty(props.doc())}>
              <Btn
                variant="ghost"
                onPress={() => void reopenEditorWithEncoding(docId(), currentEncoding())}
                class="h-6 px-1.5"
                testID="editor-encoding-reload"
              >
                <Text class="text-[11px] text-muted-foreground">
                  {pick("按所选编码重新载入（放弃修改）", "Reload with encoding (discard edits)")}
                </Text>
              </Btn>
            </If>
            <View class="w-full flex-row items-center gap-2">
              <Text class="w-[64px] text-[12px] text-muted-foreground">
                {pick("缩进", "Indent")}
              </Text>
              {compact(
                "editor-indent",
                currentIndentAuto() ? "auto" : currentIndent(),
                indentItems(),
                (value) => {
                  const next =
                    value === "auto" ? "auto" : value === "tab" ? "tab" : value === "4" ? "4" : "2";
                  setEditorIndent(docId(), next);
                },
              )}
            </View>
          </View>
        </Popover>
        <View
          class="h-[20px] px-1.5 flex-row items-center gap-1 rounded-[4px]"
          testID="editor-diagnostics-badge"
          role="status"
          accessibilityLabel={`${diagnosticsCount()} ${pick("诊断", "diagnostics")}`}
        >
          <Icon
            name={diagnosticsCount() > 0 ? "alert" : "check"}
            size={10}
            color={diagnosticsCount() > 0 ? "warning" : "muted-foreground"}
          />
          <Text
            class={`text-[11px] font-mono ${diagnosticsCount() > 0 ? "text-warning" : "text-muted-foreground"}`}
          >
            {`${diagnosticsCount()} ${pick("诊断", "diagnostics")}`}
          </Text>
        </View>
        <Text class="text-[11px] font-mono text-muted-foreground" testID="editor-saved-state">
          {`${api.formatBytes(byteLength(props.doc().content))} · ${savedLabel()}`}
        </Text>
      </View>
    </View>
  );
}
