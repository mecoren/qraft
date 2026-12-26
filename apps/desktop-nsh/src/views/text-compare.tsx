//! 文本比较：双输入实时 diff（忽略空白/大小写/换行）、交换、统计与统一补丁复制。

import { Clipboard, Scroll, Text, View, effect, signal } from "nsh";
import {
  DiffView,
  Input,
  ResizablePanel,
  ResizablePanelGroup,
  type DiffViewRef,
} from "nsh/base";

import * as api from "../api";
import { consumeHandoffPayload, handoff } from "../handoff";
import { pick, t } from "../i18n";
import { toast, toastError } from "../state";
import { copyText, registerToolActions } from "../tool-session";
import { Btn, Icon, SearchAnchor, SmallField } from "../ui";
import { TabStrip, ToolHeader } from "../workspace-chrome";

interface DiffRow {
  kind: "equal" | "delete" | "insert";
  leftNo: number | null;
  rightNo: number | null;
  left: string | null;
  right: string | null;
}

interface CompareExtra {
  rows: DiffRow[];
  identical: boolean;
  stats: { added: number; removed: number; unchanged: number; similarity: number };
  text: string;
}

const leftSig = signal("");
const rightSig = signal("");
const ignoreWsSig = signal(true);
const ignoreCaseSig = signal(false);
const ignoreEolSig = signal(false);
const layoutSig = signal<"split" | "unified">("split");
const foldSig = signal(false);
const diffSig = signal<CompareExtra | null>(null);
const errorSig = signal<string | null>(null);
const seqRef = { value: 0 };

interface FallbackBlock {
  index: number;
  firstRow: number;
  leftStart: number | null;
  leftEnd: number | null;
  rightStart: number | null;
  rightEnd: number | null;
  leftBefore: number;
  rightBefore: number;
}

let fallbackBlockCache: {
  rows: DiffRow[];
  blocks: FallbackBlock[];
  byRow: Map<number, FallbackBlock>;
} | null = null;

/** 把 ignoreCase 回退行按连续变更分组，供逐块替换与折叠复用（按 rows 引用缓存）。 */
function fallbackBlocks(rows: DiffRow[]): {
  blocks: FallbackBlock[];
  byRow: Map<number, FallbackBlock>;
} {
  if (fallbackBlockCache && fallbackBlockCache.rows === rows) return fallbackBlockCache;
  const blocks: FallbackBlock[] = [];
  const byRow = new Map<number, FallbackBlock>();
  let leftSeen = 0;
  let rightSeen = 0;
  let index = 0;
  while (index < rows.length) {
    const row = rows[index];
    if (row.kind === "equal") {
      leftSeen = row.leftNo ?? leftSeen;
      rightSeen = row.rightNo ?? rightSeen;
      index += 1;
      continue;
    }
    const firstRow = index;
    const leftBefore = leftSeen;
    const rightBefore = rightSeen;
    const leftNos: number[] = [];
    const rightNos: number[] = [];
    while (index < rows.length && rows[index].kind !== "equal") {
      const current = rows[index];
      if (current.leftNo !== null) {
        leftNos.push(current.leftNo);
        leftSeen = current.leftNo;
      }
      if (current.rightNo !== null) {
        rightNos.push(current.rightNo);
        rightSeen = current.rightNo;
      }
      index += 1;
    }
    const block: FallbackBlock = {
      index: blocks.length,
      firstRow,
      leftStart: leftNos.length > 0 ? Math.min(...leftNos) : null,
      leftEnd: leftNos.length > 0 ? Math.max(...leftNos) : null,
      rightStart: rightNos.length > 0 ? Math.min(...rightNos) : null,
      rightEnd: rightNos.length > 0 ? Math.max(...rightNos) : null,
      leftBefore,
      rightBefore,
    };
    blocks.push(block);
    byRow.set(firstRow, block);
  }
  fallbackBlockCache = { rows, blocks, byRow };
  return fallbackBlockCache;
}

let fallbackVisibleCache: {
  rows: DiffRow[];
  ignoreCase: boolean;
  fold: boolean;
  items: Array<{ row: DiffRow; index: number }>;
} | null = null;

function visibleFallbackItems(
  rows: DiffRow[],
  ignoreCase: boolean,
  fold: boolean,
): Array<{ row: DiffRow; index: number }> {
  if (
    fallbackVisibleCache &&
    fallbackVisibleCache.rows === rows &&
    fallbackVisibleCache.ignoreCase === ignoreCase &&
    fallbackVisibleCache.fold === fold
  ) {
    return fallbackVisibleCache.items;
  }
  const items = rows.map((row, index) => ({ row, index }));
  const visible =
    !ignoreCase || !fold || fallbackBlocks(rows).blocks.length === 0
      ? items
      : items.filter((item) => item.row.kind !== "equal");
  fallbackVisibleCache = { rows, ignoreCase, fold, items: visible };
  return visible;
}

function splitCompareLines(text: string): string[] {
  return text === "" ? [] : text.split(/\r\n|\r|\n/);
}

/** 用一侧变更块覆盖对侧对应行区间（对侧为空区间时按块前锚点插入）。 */
function applyFallbackBlock(useSide: "left" | "right", block: FallbackBlock): void {
  const leftNow = leftSig();
  const rightNow = rightSig();
  const sourceText = useSide === "left" ? leftNow : rightNow;
  const targetText = useSide === "left" ? rightNow : leftNow;
  const sourceStart = useSide === "left" ? block.leftStart : block.rightStart;
  const sourceEnd = useSide === "left" ? block.leftEnd : block.rightEnd;
  const targetStart = useSide === "left" ? block.rightStart : block.leftStart;
  const targetEnd = useSide === "left" ? block.rightEnd : block.leftEnd;
  const targetBefore = useSide === "left" ? block.rightBefore : block.leftBefore;
  const sourceLines =
    sourceStart !== null && sourceEnd !== null
      ? splitCompareLines(sourceText).slice(sourceStart - 1, sourceEnd)
      : [];
  const targetLines = splitCompareLines(targetText);
  let nextLines: string[];
  if (targetStart !== null && targetEnd !== null) {
    nextLines = [
      ...targetLines.slice(0, targetStart - 1),
      ...sourceLines,
      ...targetLines.slice(targetEnd),
    ];
  } else {
    const at = Math.max(0, Math.min(targetBefore, targetLines.length));
    nextLines = [...targetLines.slice(0, at), ...sourceLines, ...targetLines.slice(at)];
  }
  const eol = targetText.includes("\r\n") ? "\r\n" : "\n";
  const nextTarget = nextLines.join(eol);
  if (useSide === "left") setActiveCompareSides(leftNow, nextTarget);
  else setActiveCompareSides(nextTarget, rightNow);
  void runDiff();
}

interface CompareDoc {
  id: number;
  title: string;
  autoTitle: string | null;
  pinned: boolean;
  original: string;
  modified: string;
  /** 左右两侧最近打开的本地文件路径（用于显示文件名与推断高亮语言）。 */
  leftPath?: string | null;
  rightPath?: string | null;
  leftLanguage?: string;
  rightLanguage?: string;
}

interface CompareDocsState {
  docs: CompareDoc[];
  active: number | null;
  closeConfirm: number | null;
  rename: { id: number; value: string } | null;
  hydrated: boolean;
}

interface CompareOptions {
  ignoreWhitespace?: boolean;
  ignoreCase?: boolean;
  ignoreEol?: boolean;
}

const DOCS_PREF_KEY = "text_compare_docs_v1";
const OPTIONS_PREF_KEY = "text_compare_options_v1";
const TITLE_MAX = 32;
const TITLE_MIN_CHARS = 3;

let nextCompareDocId = 1;

function newCompareDocId(): number {
  nextCompareDocId += 1;
  return nextCompareDocId;
}

const firstCompareDoc: CompareDoc = {
  id: 1,
  title: "compare-1",
  autoTitle: "compare-1",
  pinned: false,
  original: "",
  modified: "",
};

const compareDocsState = signal<CompareDocsState>({
  docs: [firstCompareDoc],
  active: firstCompareDoc.id,
  closeConfirm: null,
  rename: null,
  hydrated: false,
});

function displayCompareDocs(docs: CompareDoc[]): CompareDoc[] {
  return [...docs.filter((doc) => doc.pinned), ...docs.filter((doc) => !doc.pinned)];
}

function patchCompareDocs(p: Partial<CompareDocsState>): void {
  compareDocsState.set({ ...compareDocsState(), ...p });
}

/** 由原始侧内容首行派生标签标题（长度 4–32；不满足时回退自动命名）。 */
function deriveCompareTitle(content: string): string | null {
  for (const line of content.split("\n")) {
    const trimmed = line.trim();
    if (trimmed) {
      if (trimmed.length <= TITLE_MIN_CHARS) return null;
      return trimmed.length > TITLE_MAX ? `${trimmed.slice(0, TITLE_MAX)}…` : trimmed;
    }
  }
  return null;
}

function nextCompareAutoNumber(docs: CompareDoc[]): number {
  let max = 0;
  for (const doc of docs) {
    for (const name of [doc.title, doc.autoTitle]) {
      const m = /^compare-(\d+)$/.exec(name ?? "");
      if (m) max = Math.max(max, Number(m[1]));
    }
  }
  return max + 1;
}

let comparePersistTimer: ReturnType<typeof setTimeout> | null = null;

function scheduleComparePersist(): void {
  if (comparePersistTimer) return;
  comparePersistTimer = setTimeout(() => {
    comparePersistTimer = null;
    void persistCompareDocsNow();
  }, 800);
}

async function persistCompareDocsNow(): Promise<void> {
  if (comparePersistTimer) {
    clearTimeout(comparePersistTimer);
    comparePersistTimer = null;
  }
  if (!compareDocsState().hydrated) return;
  const state = compareDocsState();
  const value = {
    docs: state.docs.map((doc) => ({
      id: String(doc.id),
      title: doc.title,
      autoTitle: doc.autoTitle,
      pinned: doc.pinned,
      original: doc.original,
      modified: doc.modified,
      leftPath: doc.leftPath ?? null,
      rightPath: doc.rightPath ?? null,
      leftLanguage: doc.leftLanguage ?? "plaintext",
      rightLanguage: doc.rightLanguage ?? "plaintext",
    })),
    activeDocId: state.active === null ? null : String(state.active),
  };
  try {
    await api.request("prefs.save_tool", { key: DOCS_PREF_KEY, value });
  } catch {
    /* 文档持久化失败不阻塞编辑 */
  }
}

function saveCompareOptions(): void {
  const value = {
    ignoreWhitespace: ignoreWsSig(),
    ignoreCase: ignoreCaseSig(),
    ignoreEol: ignoreEolSig(),
  };
  void api.request("prefs.save_tool", { key: OPTIONS_PREF_KEY, value }).catch(() => {});
}

let compareHydrateStarted = false;

async function ensureCompareHydrated(): Promise<void> {
  if (compareHydrateStarted) return;
  compareHydrateStarted = true;
  const before = compareDocsState();
  const beforeOptions = {
    ws: ignoreWsSig(),
    cs: ignoreCaseSig(),
    eol: ignoreEolSig(),
  };
  try {
    const [loaded, options] = await Promise.all([
      api.request<{
        docs?: Array<{
          id?: string | number;
          title?: string;
          autoTitle?: string | null;
          pinned?: boolean;
          original?: string;
          modified?: string;
          leftPath?: string | null;
          rightPath?: string | null;
          leftLanguage?: string;
          rightLanguage?: string;
        }>;
        activeDocId?: string | null;
      } | null>("prefs.load_tool", { key: DOCS_PREF_KEY }),
      api.request<CompareOptions | null>("prefs.load_tool", { key: OPTIONS_PREF_KEY }),
    ]);
    const docs: CompareDoc[] = (loaded?.docs ?? [])
      .filter((doc) => doc && (typeof doc.id === "string" || typeof doc.id === "number"))
      .map((doc) => {
        const parsed = Number.parseInt(String(doc.id), 10);
        const id = Number.isFinite(parsed) ? parsed : newCompareDocId();
        if (id > nextCompareDocId) nextCompareDocId = id;
        const title = typeof doc.title === "string" && doc.title ? doc.title : "compare-1";
        return {
          id,
          title,
          autoTitle: typeof doc.autoTitle === "string" && doc.autoTitle ? doc.autoTitle : null,
          pinned: doc.pinned === true,
          original: typeof doc.original === "string" ? doc.original : "",
          modified: typeof doc.modified === "string" ? doc.modified : "",
          leftPath: typeof doc.leftPath === "string" && doc.leftPath ? doc.leftPath : null,
          rightPath: typeof doc.rightPath === "string" && doc.rightPath ? doc.rightPath : null,
          leftLanguage: typeof doc.leftLanguage === "string" ? doc.leftLanguage : "plaintext",
          rightLanguage: typeof doc.rightLanguage === "string" ? doc.rightLanguage : "plaintext",
        };
      });
    const current = compareDocsState();
    const untouched =
      current.docs === before.docs &&
      current.active === before.active &&
      current.docs.every(
        (doc) =>
          doc.original === (before.docs.find((item) => item.id === doc.id)?.original ?? doc.original) &&
          doc.modified === (before.docs.find((item) => item.id === doc.id)?.modified ?? doc.modified),
      );
    if (untouched && docs.length > 0) {
      const wanted = loaded?.activeDocId ? Number.parseInt(loaded.activeDocId, 10) : NaN;
      const active =
        docs.find((doc) => doc.id === wanted)?.id ?? displayCompareDocs(docs)[0]?.id ?? docs[0].id;
      patchCompareDocs({ hydrated: true, docs, active });
      const doc = docs.find((item) => item.id === active);
      if (doc) {
        leftSig.set(doc.original);
        rightSig.set(doc.modified);
        void runDiff();
      }
    } else {
      patchCompareDocs({ hydrated: true });
    }
    if (options && typeof options === "object") {
      if (ignoreWsSig() === beforeOptions.ws && typeof options.ignoreWhitespace === "boolean") {
        ignoreWsSig.set(options.ignoreWhitespace);
      }
      if (ignoreCaseSig() === beforeOptions.cs && typeof options.ignoreCase === "boolean") {
        ignoreCaseSig.set(options.ignoreCase);
      }
      if (ignoreEolSig() === beforeOptions.eol && typeof options.ignoreEol === "boolean") {
        ignoreEolSig.set(options.ignoreEol);
      }
    }
  } catch {
    patchCompareDocs({ hydrated: true });
  }
}

/** 关闭 popout 前冲刷防抖中的文档状态。 */
export async function flushTextCompareWorkspace(): Promise<void> {
  await persistCompareDocsNow();
}

/** 主窗在 popout 关闭后按持久化快照重新水合文档（无本地改动时生效）。 */
export async function reloadTextCompareWorkspace(): Promise<void> {
  compareHydrateStarted = false;
  await ensureCompareHydrated();
}

/** 写入当前文档单侧内容并派生标题 / 防抖持久化。 */
function setActiveCompareSide(side: "left" | "right", next: string): void {
  if (side === "left") leftSig.set(next);
  else rightSig.set(next);
  const state = compareDocsState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  const nextOriginal = side === "left" ? next : doc.original;
  const patchDoc: Partial<CompareDoc> = side === "left" ? { original: next } : { modified: next };
  if (doc.autoTitle !== null) {
    patchDoc.title = deriveCompareTitle(nextOriginal) ?? doc.autoTitle;
  }
  patchCompareDocs({
    docs: state.docs.map((item) => (item.id === doc.id ? { ...item, ...patchDoc } : item)),
  });
  scheduleComparePersist();
}

/** 两侧一起写回（差异块应用 / 交换操作）。 */
function setActiveCompareSides(original: string, modified: string): void {
  leftSig.set(original);
  rightSig.set(modified);
  const state = compareDocsState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  const patchDoc: Partial<CompareDoc> = { original, modified };
  if (doc.autoTitle !== null) {
    patchDoc.title = deriveCompareTitle(original) ?? doc.autoTitle;
  }
  patchCompareDocs({
    docs: state.docs.map((item) => (item.id === doc.id ? { ...item, ...patchDoc } : item)),
  });
  scheduleComparePersist();
}

function newCompareDoc(): void {
  const state = compareDocsState();
  const auto = `compare-${nextCompareAutoNumber(state.docs)}`;
  const doc: CompareDoc = {
    id: newCompareDocId(),
    title: auto,
    autoTitle: auto,
    pinned: false,
    original: "",
    modified: "",
  };
  patchCompareDocs({
    docs: [...state.docs, doc],
    active: doc.id,
    closeConfirm: null,
    rename: null,
  });
  leftSig.set("");
  rightSig.set("");
  diffSig.set(null);
  errorSig.set(null);
  scheduleComparePersist();
}

function selectCompareDoc(id: number): void {
  if (compareDocsState().active === id) return;
  const doc = compareDocsState().docs.find((item) => item.id === id);
  if (!doc) return;
  patchCompareDocs({ active: id, closeConfirm: null });
  leftSig.set(doc.original);
  rightSig.set(doc.modified);
  diffSig.set(null);
  errorSig.set(null);
  void runDiff();
  scheduleComparePersist();
}

function requestCloseCompareDoc(id: number): void {
  patchCompareDocs({ closeConfirm: id, rename: null });
}

function confirmCloseCompareDoc(): void {
  const state = compareDocsState();
  const id = state.closeConfirm;
  if (id === null) return;
  let docs = state.docs.filter((doc) => doc.id !== id);
  let active = state.active;
  if (docs.length === 0) {
    const auto = "compare-1";
    const doc: CompareDoc = {
      id: newCompareDocId(),
      title: auto,
      autoTitle: auto,
      pinned: false,
      original: "",
      modified: "",
    };
    docs = [doc];
    active = doc.id;
  } else if (active === id) {
    const order = displayCompareDocs(state.docs);
    const index = order.findIndex((doc) => doc.id === id);
    const remaining = displayCompareDocs(docs);
    active = remaining[Math.min(Math.max(index, 0), remaining.length - 1)]?.id ?? docs[0].id;
  }
  patchCompareDocs({ docs, active, closeConfirm: null });
  const doc = docs.find((item) => item.id === active);
  leftSig.set(doc?.original ?? "");
  rightSig.set(doc?.modified ?? "");
  diffSig.set(null);
  errorSig.set(null);
  void runDiff();
  scheduleComparePersist();
}

function toggleComparePin(id: number): void {
  patchCompareDocs({
    docs: compareDocsState().docs.map((doc) =>
      doc.id === id ? { ...doc, pinned: !doc.pinned } : doc,
    ),
  });
  scheduleComparePersist();
}

function requestCompareRename(id: number): void {
  const doc = compareDocsState().docs.find((item) => item.id === id);
  if (doc) patchCompareDocs({ rename: { id, value: doc.title }, closeConfirm: null });
}

function confirmCompareRename(): void {
  const rename = compareDocsState().rename;
  if (!rename) return;
  const title = rename.value.trim();
  if (title) {
    patchCompareDocs({
      docs: compareDocsState().docs.map((doc) =>
        doc.id === rename.id ? { ...doc, title, autoTitle: null } : doc,
      ),
      rename: null,
    });
    scheduleComparePersist();
  } else {
    patchCompareDocs({ rename: null });
  }
}

function moveCompareDoc(id: number, direction: -1 | 1): void {
  const order = displayCompareDocs(compareDocsState().docs);
  const index = order.findIndex((doc) => doc.id === id);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= order.length) return;
  if (order[index].pinned !== order[target].pinned) return;
  [order[index], order[target]] = [order[target], order[index]];
  patchCompareDocs({ docs: order });
  scheduleComparePersist();
}

function reorderCompareDoc(id: number, targetIndex: number): void {
  const order = displayCompareDocs(compareDocsState().docs);
  const from = order.findIndex((doc) => doc.id === id);
  if (from < 0 || targetIndex < 0 || targetIndex >= order.length || from === targetIndex) return;
  if (order[from].pinned !== order[targetIndex].pinned) return;
  const [moved] = order.splice(from, 1);
  order.splice(targetIndex, 0, moved);
  patchCompareDocs({ docs: order });
  scheduleComparePersist();
}

function splitHandoff(text: string): [string, string] {
  if (text.includes("\n---\n")) {
    const [left, ...rest] = text.split("\n---\n");
    return [left ?? "", rest.join("\n---\n")];
  }
  return [text, ""];
}

/** 打开文件写入单侧内容，同时记录路径与推断的语法语言。 */
function setActiveCompareFile(side: "left" | "right", next: string, path: string): void {
  if (side === "left") leftSig.set(next);
  else rightSig.set(next);
  const state = compareDocsState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  const language = api.languageForPath(path);
  const nextOriginal = side === "left" ? next : doc.original;
  const patchDoc: Partial<CompareDoc> =
    side === "left"
      ? { original: next, leftPath: path, leftLanguage: language }
      : { modified: next, rightPath: path, rightLanguage: language };
  if (doc.autoTitle !== null) {
    patchDoc.title = deriveCompareTitle(nextOriginal) ?? doc.autoTitle;
  }
  patchCompareDocs({
    docs: state.docs.map((item) => (item.id === doc.id ? { ...item, ...patchDoc } : item)),
  });
  scheduleComparePersist();
}

/** 单侧文本文件名（无路径时为空串）。 */
function compareFileName(path: string | null | undefined): string {
  if (!path) return "";
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** 清空单侧内容并解除文件身份（恢复为手工文本）。 */
function clearCompareSide(side: "left" | "right"): void {
  setActiveCompareSide(side, "");
  const state = compareDocsState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  const patchDoc: Partial<CompareDoc> =
    side === "left"
      ? { leftPath: null, leftLanguage: "plaintext" }
      : { rightPath: null, rightLanguage: "plaintext" };
  patchCompareDocs({
    docs: state.docs.map((item) => (item.id === doc.id ? { ...item, ...patchDoc } : item)),
  });
  scheduleComparePersist();
}

async function pasteCompareSide(side: "left" | "right"): Promise<void> {
  try {
    const text = await Clipboard.readText();
    if (typeof text !== "string") return;
    setActiveCompareSide(side, text);
  } catch (error) {
    toastError(error);
  }
}

/** 把指定路径的本地文本文件读入一侧（打开对话框与拖放共用）。 */
async function openCompareFilePath(side: "left" | "right", path: string): Promise<void> {
  try {
    const file = await api.request<{ content: string }>("files.read_text_encoded", {
      path,
      maxBytes: 2 * 1024 * 1024,
      encoding: "",
    });
    setActiveCompareFile(side, file.content, path);
  } catch (error) {
    toastError(error);
  }
}

/** 单侧打开本地文本文件（与 Tauri 文本比较的逐侧打开文件入口一致）。 */
async function openCompareFile(side: "left" | "right"): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: pick("打开文件", "Open file"),
      filterName: pick("文本文件", "Text files"),
      extensions: [],
      multiple: false,
    });
    const path = paths[0];
    if (!path) return;
    await openCompareFilePath(side, path);
  } catch (error) {
    toastError(error);
  }
}

/** 把统一补丁导出为 .patch / .diff 文件。 */
async function exportComparePatch(): Promise<void> {
  const patch = diffSig()?.text ?? "";
  if (!patch) return;
  try {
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

async function runDiff(): Promise<void> {
  const seq = ++seqRef.value;
  const left = leftSig();
  const right = rightSig();
  if (left === "" && right === "") {
    diffSig.set(null);
    return;
  }
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: "text_compare",
      input: `${left}\n---\n${right}`,
      params: {
        ignore_whitespace: ignoreWsSig() ? "true" : "false",
        ignore_case: ignoreCaseSig() ? "true" : "false",
        ignore_eol: ignoreEolSig() ? "true" : "false",
      },
    });
    if (seq !== seqRef.value) return;
    if (result.ok) {
      diffSig.set((result.extra as CompareExtra | null) ?? null);
      errorSig.set(null);
    } else {
      errorSig.set(result.error ?? t("运行失败"));
    }
  } catch (error) {
    if (seq !== seqRef.value) return;
    errorSig.set(error instanceof Error ? error.message : String(error));
  }
}

export function TextCompareView(props: { entry: api.CatalogEntry }) {
  let diffRef!: DiffViewRef;
  effect(() =>
    registerToolActions("text_compare", {
      execute: () => void runDiff(),
      clearInput: () => {
        setActiveCompareSides("", "");
        diffSig.set(null);
      },
      copyOutput: () => {
        const patch = diffSig()?.text ?? "";
        if (patch) void copyText(patch);
      },
    }),
  );
  effect(() => {
    const timer = setTimeout(() => void ensureCompareHydrated(), 0);
    return () => clearTimeout(timer);
  });
  effect(() => {
    leftSig();
    rightSig();
    ignoreWsSig();
    ignoreCaseSig();
    ignoreEolSig();
    const timer = setTimeout(() => void runDiff(), 220);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== "text_compare") return;
    const timer = setTimeout(() => {
      const payload = consumeHandoffPayload("text_compare");
      if (payload === null) return;
      if (payload.side === "left") {
        setActiveCompareSide("left", payload.text);
      } else if (payload.side === "right") {
        setActiveCompareSide("right", payload.text);
      } else {
        const [left, right] = splitHandoff(payload.text);
        setActiveCompareSides(left, right);
      }
    }, 0);
    return () => clearTimeout(timer);
  });
  const tabs = () =>
    displayCompareDocs(compareDocsState().docs).map((doc) => ({
      id: doc.id,
      title: doc.title,
      pinned: doc.pinned,
    }));
  const toggleOption = (kind: "ws" | "case" | "eol"): void => {
    if (kind === "ws") ignoreWsSig.set(!ignoreWsSig());
    else if (kind === "case") ignoreCaseSig.set(!ignoreCaseSig());
    else ignoreEolSig.set(!ignoreEolSig());
    saveCompareOptions();
  };
  const extra = () => diffSig();
  const stats = () => extra()?.stats;
  const rows = () => extra()?.rows ?? [];
  const compareLanguage = () => {
    const state = compareDocsState();
    const doc = state.docs.find((item) => item.id === state.active);
    return doc?.leftLanguage || doc?.rightLanguage || "plaintext";
  };
  const fallback = () => fallbackBlocks(rows());
  const visibleFallbackRows = () => visibleFallbackItems(rows(), ignoreCaseSig(), foldSig());
  const diffOld = () => {
    const text = leftSig();
    return ignoreEolSig() ? text.replace(/\r\n/g, "\n").replace(/\r/g, "\n") : text;
  };
  const diffNew = () => {
    const text = rightSig();
    return ignoreEolSig() ? text.replace(/\r\n/g, "\n").replace(/\r/g, "\n") : text;
  };
  const toggle = (
    label: string,
    active: boolean,
    onPress: () => void,
    testID: string,
  ) => (
    <Btn
      onPress={onPress}
      testID={testID}
      classList={{ "border-primary bg-sidebar-accent": active }}
      class="h-6 px-2 rounded-[6px] border border-border"
    >
      <Text class={`text-[11px] ${active ? "font-medium text-foreground" : "text-muted-foreground"}`}>
        {label}
      </Text>
    </Btn>
  );
  const inputPanel = (side: "left" | "right") => {
    const value = () => (side === "left" ? leftSig() : rightSig());
    const setValue = (next: string) => setActiveCompareSide(side, next);
    const activeDoc = () => {
      const state = compareDocsState();
      return state.docs.find((item) => item.id === state.active) ?? null;
    };
    const file = () =>
      compareFileName(side === "left" ? activeDoc()?.leftPath : activeDoc()?.rightPath);
    return (
      <View
        class={`flex-1 min-h-0 min-w-0 flex-col ${side === "left" ? "border-b border-border" : ""}`}
        onFileDrop={({ uris }) => {
          const path = (uris ?? [])
            .map((uri) => api.decodeDropUri(uri))
            .find((item) => item !== "");
          if (path) void openCompareFilePath(side, path);
        }}
        testID={`compare-pane-${side}`}
      >
        <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
          <Text class="shrink-0 text-[12px] font-medium text-foreground">
            {side === "left" ? pick("原始文本 A", "Original A") : pick("修改文本 B", "Modified B")}
          </Text>
          <If when={file() !== ""}>
            <Text
              class="flex-1 min-w-0 truncate text-[11px] font-mono text-muted-foreground"
              testID={`compare-file-${side}`}
              accessibilityLabel={file()}
            >
              {file()}
            </Text>
          </If>
          <If when={file() === ""}>
            <View class="flex-1" />
          </If>
          <Btn
            variant="action"
            onPress={() => void pasteCompareSide(side)}
            class="h-[22px] px-1.5"
            testID={`compare-paste-${side}`}
          >
            <Text class="text-[11px] text-muted-foreground">{pick("粘贴", "Paste")}</Text>
          </Btn>
          <Btn
            variant="action"
            onPress={() => void openCompareFile(side)}
            class="h-[22px] px-1.5"
            testID={`compare-open-${side}`}
          >
            <Icon name="folder-open" size={12} />
            <Text class="text-[11px] text-muted-foreground">{pick("打开", "Open")}</Text>
          </Btn>
          <Btn
            variant="action"
            onPress={() => clearCompareSide(side)}
            class="h-[22px] px-1.5"
            testID={`compare-clear-${side}`}
          >
            <Text class="text-[11px] text-muted-foreground">{t("清空")}</Text>
          </Btn>
        </View>
        <View class="flex-1 min-h-0 w-full p-1.5">
          <Input autoCorrect={false}
            multiline
            value={value()}
            onChange={({ value: next }) => setValue(next)}
            placeholder={t("在这里输入或粘贴内容…")}
            testID={`compare-input-${side}`}
            class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
          />
        </View>
      </View>
    );
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <TabStrip
        tabs={tabs()}
        active={compareDocsState().active ?? 0}
        onSelect={selectCompareDoc}
        onClose={requestCloseCompareDoc}
        onTogglePin={toggleComparePin}
        onRename={requestCompareRename}
        onMove={moveCompareDoc}
        onReorder={reorderCompareDoc}
        onNew={newCompareDoc}
        newTestID="compare-new-doc"
      />
      <If when={compareDocsState().rename !== null}>
        <View
          class="h-10 shrink-0 w-full flex-row items-center gap-1.5 px-3 border-b border-border bg-muted"
          testID="compare-rename-bar"
        >
          <SmallField
            value={compareDocsState().rename?.value ?? ""}
            onChange={(value) => {
              const current = compareDocsState().rename;
              if (current) patchCompareDocs({ rename: { id: current.id, value } });
            }}
            placeholder={t("文档名称")}
            class="flex-1"
            testID="compare-rename-input"
          />
          <Btn variant="primary" onPress={confirmCompareRename} class="h-7" testID="compare-rename-ok">
            <Text class="text-[12px] text-primary-foreground">{t("确定")}</Text>
          </Btn>
          <Btn
            onPress={() => patchCompareDocs({ rename: null })}
            class="h-7"
            testID="compare-rename-cancel"
          >
            <Text class="text-[12px] text-secondary-foreground">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <If when={compareDocsState().closeConfirm !== null}>
        <View
          class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
          testID="compare-close-confirm"
        >
          <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
            {(() => {
              const target = compareDocsState().docs.find(
                (doc) => doc.id === compareDocsState().closeConfirm,
              );
              return pick(
                `关闭「${target?.title ?? ""}」？`,
                `Close "${target?.title ?? ""}"?`,
              );
            })()}
          </Text>
          <Btn
            variant="primary"
            onPress={confirmCloseCompareDoc}
            class="h-7"
            testID="compare-close-confirm-close"
          >
            <Text class="text-[12px] text-primary-foreground">{pick("关闭", "Close")}</Text>
          </Btn>
          <Btn
            onPress={() => patchCompareDocs({ closeConfirm: null })}
            class="h-7"
            testID="compare-close-confirm-cancel"
          >
            <Text class="text-[12px] text-secondary-foreground">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <SearchAnchor
        anchor="text_compare:config"
        class="min-h-10 shrink-0 w-full flex-row flex-wrap items-center gap-1.5 px-3 py-1 border-b border-border"
        testID="compare-toolbar"
      >
        {toggle(pick("忽略空白", "Ignore whitespace"), ignoreWsSig(), () => toggleOption("ws"), "compare-opt-ws")}
        {toggle(pick("忽略大小写", "Ignore case"), ignoreCaseSig(), () => toggleOption("case"), "compare-opt-case")}
        {toggle(pick("忽略换行符", "Ignore EOL"), ignoreEolSig(), () => toggleOption("eol"), "compare-opt-eol")}
        <Btn
          onPress={() => {
            setActiveCompareSides(rightSig(), leftSig());
          }}
          class="h-6 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="compare-swap"
        >
          <Icon name="arrow-left-right" size={12} />
          <Text class="text-[11px] text-foreground">{pick("交换", "Swap")}</Text>
        </Btn>
        <View class="flex-1" />
        {toggle(
          pick("折叠未变", "Fold unchanged"),
          foldSig(),
          () => foldSig.set(!foldSig()),
          "compare-fold",
        )}
        <If when={!ignoreCaseSig()}>
          {toggle(
            pick("并排", "Split"),
            layoutSig() === "split",
            () => layoutSig.set("split"),
            "compare-layout-split",
          )}
          {toggle(
            pick("统一", "Unified"),
            layoutSig() === "unified",
            () => layoutSig.set("unified"),
            "compare-layout-unified",
          )}
          <Btn
            onPress={() => void diffRef.previousHunk()}
            class="h-6 px-2 rounded-[6px] border border-border hover:bg-accent"
            testID="compare-prev-hunk"
            accessibilityLabel={pick("上一个差异", "Previous change")}
          >
            <Icon name="arrow-up" size={11} />
          </Btn>
          <Btn
            onPress={() => void diffRef.nextHunk()}
            class="h-6 px-2 rounded-[6px] border border-border hover:bg-accent"
            testID="compare-next-hunk"
            accessibilityLabel={pick("下一个差异", "Next change")}
          >
            <Icon name="arrow-down" size={11} />
          </Btn>
        </If>
        <If when={stats() !== undefined}>
          <Text class="text-[11px] font-mono text-muted-foreground" testID="compare-stats">
            {`+${stats()?.added ?? 0} -${stats()?.removed ?? 0} · ${stats()?.similarity ?? 0}%`}
          </Text>
        </If>
        <Btn
          variant="action"
          onPress={() => void copyText(extra()?.text ?? "")}
          class="h-[22px] px-1.5"
          testID="compare-copy"
        >
          <Icon name="copy" size={12} />
          <Text class="text-[11px] text-muted-foreground">{pick("复制补丁", "Copy patch")}</Text>
        </Btn>
        <Btn
          variant="action"
          onPress={() => void exportComparePatch()}
          class="h-[22px] px-1.5"
          testID="compare-export-patch"
        >
          <Icon name="save" size={12} />
          <Text class="text-[11px] text-muted-foreground">{pick("导出补丁", "Export patch")}</Text>
        </Btn>
      </SearchAnchor>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <SearchAnchor
            anchor="text_compare:input"
            class="flex-1 min-h-0 min-w-0 flex-col"
          >
            {inputPanel("left")}
            {inputPanel("right")}
          </SearchAnchor>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <SearchAnchor
            anchor="text_compare:output"
            class="flex-1 min-h-0 min-w-0 flex-col"
          >
          <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
            <Text class="flex-1 text-[12px] font-medium text-foreground">
              {pick("差异结果", "Diff")}
            </Text>
            <Text class="text-[11px] text-muted-foreground">
              {extra()?.identical ? pick("两侧相同", "Identical") : ""}
            </Text>
          </View>
          <If when={errorSig() !== null}>
            <Text class="text-[12px] text-destructive px-2 py-1">{errorSig() ?? ""}</Text>
          </If>
          <If when={ignoreCaseSig()}>
            <Scroll class="flex-1 min-h-0 w-full" wheelMomentum testID="compare-rows">
              <View class="w-full flex-col py-1">
                <Each
                  of={visibleFallbackRows()}
                  key={(item) => `${item.index}-${item.row.kind}-${item.row.leftNo ?? 0}-${item.row.rightNo ?? 0}`}
                >
                  {(item) => {
                    const current = item().row;
                    const block = fallback().byRow.get(item().index) ?? null;
                    const bg =
                      current.kind === "delete"
                        ? "bg-destructive/10"
                        : current.kind === "insert"
                          ? "bg-success/10"
                          : "";
                    const sign = current.kind === "delete" ? "-" : current.kind === "insert" ? "+" : " ";
                    const lineNo =
                      current.kind === "delete"
                        ? String(current.leftNo ?? "")
                        : String(current.rightNo ?? current.leftNo ?? "");
                    return (
                      <View class={`w-full flex-row items-start gap-2 px-2 ${bg}`}>
                        <Text class="w-[34px] shrink-0 text-right text-[11px] font-mono text-ink-3">
                          {lineNo}
                        </Text>
                        <Text class="w-[10px] shrink-0 text-[11px] font-mono text-muted-foreground">
                          {sign}
                        </Text>
                        <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">
                          {current.kind === "delete" ? current.left ?? "" : current.right ?? current.left ?? ""}
                        </Text>
                        <If when={block !== null}>
                          <View class="flex-row items-center gap-1 shrink-0">
                            <Btn
                              variant="action"
                              onPress={() => {
                                if (block) applyFallbackBlock("left", block);
                              }}
                              class="h-[22px] px-1.5"
                              testID={`compare-use-left-${block?.index ?? 0}`}
                              accessibilityLabel={pick("用左侧替换右侧", "Use left for right")}
                            >
                              <Text class="text-[11px] text-muted-foreground">
                                {pick("← 用左侧", "← Use left")}
                              </Text>
                            </Btn>
                            <Btn
                              variant="action"
                              onPress={() => {
                                if (block) applyFallbackBlock("right", block);
                              }}
                              class="h-[22px] px-1.5"
                              testID={`compare-use-right-${block?.index ?? 0}`}
                              accessibilityLabel={pick("用右侧替换左侧", "Use right for left")}
                            >
                              <Text class="text-[11px] text-muted-foreground">
                                {pick("用右侧 →", "Use right →")}
                              </Text>
                            </Btn>
                          </View>
                        </If>
                      </View>
                    );
                  }}
                </Each>
              </View>
            </Scroll>
          </If>
          <If when={!ignoreCaseSig()}>
            <View class="flex-1 min-h-0 w-full" testID="compare-diffview">
              <DiffView
                ref={diffRef}
                oldValue={diffOld()}
                newValue={diffNew()}
                ignoreWhitespace={ignoreWsSig()}
                layout={layoutSig()}
                language={compareLanguage()}
                fontSize={12}
                lineHeight={18}
                expandAll={!foldSig()}
                contextLines={foldSig() ? 3 : undefined}
                onChange={({ change }) => {
                  setActiveCompareSides(change.oldValue, change.newValue);
                }}
                renderHunkActions={(hunk) => (
                  <View class="flex-row items-center gap-1">
                    <Btn
                      variant="action"
                      onPress={() => diffRef.revertHunk(hunk.index)}
                      class="h-[22px] px-1.5"
                      testID={`compare-use-left-${hunk.index}`}
                      accessibilityLabel={pick("用左侧替换右侧", "Use left for right")}
                    >
                      <Text class="text-[11px] text-muted-foreground">
                        {pick("← 用左侧", "← Use left")}
                      </Text>
                    </Btn>
                    <Btn
                      variant="action"
                      onPress={() => diffRef.acceptHunk(hunk.index)}
                      class="h-[22px] px-1.5"
                      testID={`compare-use-right-${hunk.index}`}
                      accessibilityLabel={pick("用右侧替换左侧", "Use right for left")}
                    >
                      <Text class="text-[11px] text-muted-foreground">
                        {pick("用右侧 →", "Use right →")}
                      </Text>
                    </Btn>
                  </View>
                )}
                class="flex-1 min-h-0 w-full"
              />
            </View>
          </If>
          </SearchAnchor>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}
