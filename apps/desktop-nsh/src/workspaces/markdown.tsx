//! Markdown 工作区：多文档标签、源码 / 分屏 / 预览、大纲联动、5 套排版主题、
//! Mermaid 围栏 → 原生 SVG 图片、KaTeX 公式（nsh-base `math`）、HTML / Markdown 导出
//! 与与 GPUI 同 key 的 `tool_prefs` 持久化。

import { Clipboard, Scroll, Text, View, colorScheme, effect, signal, token } from "nsh";
import {
  Editor,
  ResizablePanel,
  ResizablePanelGroup,
  TextView,
  type EditorRef,
  type EditorSearchResult,
} from "nsh/base";

import * as api from "../api";
import type { CatalogEntry } from "../api";
import { pick, t } from "../i18n";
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

type ViewMode = "split" | "source" | "preview";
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
  rename: { id: number; value: string } | null;
  cursorLine: number;
  cursorCol: number;
  selectionChars: number;
  hydrated: boolean;
}

let markdownEditorGetter: (() => EditorRef | undefined) | undefined;

function markdownEditor(): EditorRef | undefined {
  return markdownEditorGetter?.();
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
    ? "# Qraft Markdown\n\nA **local-first** Markdown workspace built on NSH 0.10.\n\n## Features\n\n- Multi-document tabs with outline\n- Source / split / preview modes\n- Five typography themes\n- Native KaTeX math: $E = mc^2$\n\n> Tip: drop a `.md` file anywhere into the window to open it.\n\n```rust\nfn main() {\n    println!(\"Hello, Qraft\");\n}\n```\n\n| Feature | Status |\n| --- | --- |\n| Preview | Ready |\n| Export | HTML / MD |\n"
    : "# Qraft Markdown\n\n基于 NSH 0.10 的**本地优先** Markdown 工作区。\n\n## 功能\n\n- 多文档标签与大纲联动\n- 源码 / 分屏 / 预览三种视图\n- 5 套排版主题\n- 原生 KaTeX 公式：$E = mc^2$\n\n> 提示：把 `.md` 文件拖进窗口即可打开。\n\n```rust\nfn main() {\n    println!(\"Hello, Qraft\");\n}\n```\n\n| 功能 | 状态 |\n| --- | --- |\n| 预览 | 就绪 |\n| 导出 | HTML / MD |\n";
  return {
    id,
    title,
    autoTitle: title,
    pinned: false,
    content,
    savedContent: content,
    path: null,
    mtimeMs: null,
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
      encoding: "utf-8",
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
      },
    })
    .catch(() => {});
}

let hydrateStarted = false;

async function ensureHydrated(): Promise<void> {
  if (hydrateStarted) return;
  hydrateStarted = true;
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
      };
    });
    const state = markdownState();
    const nextDocs = docs.length > 0 ? docs : state.docs;
    let active = state.active;
    if (docs.length > 0) {
      const wanted = loaded?.activeDocId ? Number.parseInt(loaded.activeDocId, 10) : NaN;
      active = docs.find((doc) => doc.id === wanted)?.id ?? docs[0].id;
    }
    patch({
      hydrated: true,
      docs: nextDocs,
      active,
      outlineWidth: clampOutlineWidth(ui.outlineWidth ?? OUTLINE_WIDTH_DEFAULT),
      outlineOpen: ui.outlineOpen ?? true,
      outlineListOpen: ui.outlineListOpen ?? true,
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
  for (let index = 0; index < lines.length; index += 1) {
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
    const file = await api.request<api.TextFilePayload>("files.read_text", {
      path,
      maxBytes: MAX_MARKDOWN_BYTES,
    });
    const state = markdownState();
    const existing = state.docs.find((doc) => doc.path === path);
    if (existing) {
      patch({ active: existing.id, closeConfirm: null });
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
    };
    patch({ docs: [...state.docs, doc], active: doc.id, closeConfirm: null });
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

function newMarkdownTab(): void {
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
  };
  const state = markdownState();
  patch({ docs: [...state.docs, doc], active: doc.id, closeConfirm: null });
  void persistDocsNow();
}

function selectMarkdownTab(id: number): void {
  if (markdownState().docs.some((doc) => doc.id === id)) {
    patch({ active: id, closeConfirm: null });
  }
}

function requestCloseMarkdownTab(id: number): void {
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
  patch({ docs, active, closeConfirm: null });
  void persistDocsNow();
}

function activeDoc(): MdDoc | undefined {
  const state = markdownState();
  if (state.active === null) return undefined;
  return state.docs.find((doc) => doc.id === state.active);
}

function updateActiveContent(text: string): void {
  const state = markdownState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc || doc.content === text) return;
  patch({
    docs: state.docs.map((item) =>
      item.id === state.active ? { ...item, content: text } : item,
    ),
  });
  schedulePersist();
}

function saveDialogName(doc: MdDoc): string {
  return doc.title.endsWith(".md") || doc.title.endsWith(".markdown")
    ? doc.title
    : `${doc.title}.md`;
}

async function writeMarkdownFile(id: number, rawPath: string, saveAndClose: boolean): Promise<void> {
  const doc = markdownState().docs.find((item) => item.id === id);
  if (!doc) return;
  let path = rawPath;
  if (api.extensionOf(path) === "") path = `${path}.md`;
  try {
    await api.request("files.write_text", { path, content: doc.content });
  } catch (error) {
    toastError(error);
    return;
  }
  toast("success", t("已保存"));
  if (saveAndClose) {
    closeMarkdownNow(id);
    return;
  }
  const state = markdownState();
  patch({
    docs: state.docs.map((item) =>
      item.id === id
        ? { ...item, path, title: api.fileTitle(path), savedContent: item.content }
        : item,
    ),
  });
  void persistDocsNow();
}

export function saveMarkdownActive(): void {
  const doc = activeDoc();
  if (!doc) return;
  if (doc.path) {
    void writeMarkdownFile(doc.id, doc.path, false);
  } else {
    void saveMarkdownAs(doc.id);
  }
}

async function saveMarkdownAs(id: number): Promise<void> {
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
  const doc = activeDoc();
  if (!doc) return;
  try {
    const html = await api.request<string>("markdown.html", {
      title: doc.title,
      source: doc.content,
    });
    await Clipboard.writeText(html);
    toast("success", t("已复制 HTML"));
  } catch (error) {
    toastError(error);
  }
}

async function exportHtml(): Promise<void> {
  const doc = activeDoc();
  if (!doc) return;
  try {
    const html = await api.request<string>("markdown.html", {
      title: doc.title,
      source: doc.content,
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

async function exportMarkdown(): Promise<void> {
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
  let editorRef!: EditorRef;
  markdownEditorGetter = () => editorRef;
  const state = () => markdownState();
  const doc = () => activeDoc() ?? sampleDoc(state().active ?? 0);
  const isDirtyActive = () => isDirty(doc());
  const modeOptions = () => [
    { value: "source", label: t("源码") },
    { value: "split", label: t("分屏") },
    { value: "preview", label: t("预览") },
  ];
  const tabs = () =>
    state().docs.map((item) => ({
      id: item.id,
      title: item.title,
      dirty: isDirty(item),
    }));

  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <TabStrip
        tabs={tabs()}
        active={state().active ?? 0}
        onSelect={selectMarkdownTab}
        onClose={requestCloseMarkdownTab}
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
      </WorkspaceToolbar>
      <If when={state().rename !== null}>
        <RenameBar />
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
                visible={state().mode !== "preview"}
                class="min-w-0 min-h-0 flex-col border-r border-border"
              >
                <PanelHeader title={t("Markdown 源码")}>
                  <ActionButton
                    label={t("加粗")}
                    class="h-[22px]"
                    onPress={async () => {
                      const selected = (await editorRef?.selectedText()) ?? "";
                      editorRef?.insert(`**${selected}**`);
                    }}
                  />
                  <ActionButton
                    label={t("斜体")}
                    class="h-[22px]"
                    onPress={async () => {
                      const selected = (await editorRef?.selectedText()) ?? "";
                      editorRef?.insert(`*${selected}*`);
                    }}
                  />
                  <ActionButton
                    label={t("代码")}
                    class="h-[22px]"
                    onPress={async () => {
                      const selected = (await editorRef?.selectedText()) ?? "";
                      editorRef?.insert(`\`${selected}\``);
                    }}
                  />
                  <ActionButton
                    label={t("引用")}
                    class="h-[22px]"
                    onPress={() => editorRef?.insert("> ")}
                  />
                </PanelHeader>
                <View class="flex-1 min-h-0 w-full" testID="markdown-source">
                  <Editor
                    ref={editorRef}
                    language="markdown"
                    value={doc().content}
                    fontSize={FONT_DEFAULT}
                    lineHeight={FONT_DEFAULT + 7}
                    softWrap
                    readOnly={false}
                    onChange={({ value }) => updateActiveContent(value)}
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
                visible={state().mode !== "source"}
                class="min-w-0 min-h-0 flex-col"
              >
                <PreviewPanel doc={doc} />
              </ResizablePanel>
            </ResizablePanelGroup>
          </ResizablePanel>
        </ResizablePanelGroup>
      </View>
      <MarkdownStatusBar doc={doc} dirty={isDirtyActive()} />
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

function OutlinePanel(props: { doc: () => MdDoc }) {
  const items = () => outlineItems(props.doc().content);
  return (
    <View class="w-full h-full min-h-0 flex-col border-r border-border bg-card" testID="markdown-outline">
      <PanelHeader title={t("大纲")}>
        <Text class="text-[12px] text-muted-foreground">{String(items().length)}</Text>
      </PanelHeader>
      <Scroll class="flex-1 min-h-0">
        <View class="w-full flex-col gap-px p-1.5">
          <If when={items().length === 0}>
            <Text class="text-[12px] text-muted-foreground px-1.5 py-2">{t("暂无标题")}</Text>
          </If>
          <Each of={items()} key={(item) => `${item.line}-${item.level}-${item.text}`}>
            {(item) => (
              <View
                classList={{
                  "text-foreground": item().level <= 1,
                  "text-muted-foreground": item().level > 1,
                }}
                class="w-full h-[26px] flex-row items-center rounded-[6px] hover:bg-accent"
                style={{
                  paddingLeft: (item().level - 1) * 10 + 6,
                  paddingRight: 6,
                }}
                onPress={() => {
                  if (markdownState().mode === "preview") {
                    setMode("split");
                    return;
                  }
                  markdownEditor()?.goToLine(item().line);
                }}
                accessibilityLabel={item().text}
              >
                <Text
                  classList={{ "font-medium": item().level <= 1 }}
                  class="text-[12px] truncate"
                >
                  {item().text}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

function PreviewPanel(props: { doc: () => MdDoc }) {
  const state = () => markdownState();
  const palette = () => previewPalette(state().theme);
  const dark = () => previewIsDark(state().theme);
  const markdown = () => preprocessMermaid(props.doc().content, dark());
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
      <PanelHeader title={t("预览")}>
        <ActionButton
          label={t("复制 HTML")}
          icon="copy"
          class="h-[22px]"
          onPress={() => void copyHtml()}
        />
        <ActionButton
          label={t("导出 HTML")}
          class="h-[22px]"
          onPress={() => void exportHtml()}
        />
        <ActionButton
          label={t("导出 Markdown")}
          class="h-[22px]"
          onPress={() => void exportMarkdown()}
        />
      </PanelHeader>
      <View class="flex-1 min-h-0 w-full" testID="markdown-preview">
        <Scroll class="flex-1 min-h-0">
          <View class="w-full p-4">
            <TextView markdown={markdown()} selectable classes={classes()} />
          </View>
        </Scroll>
      </View>
    </View>
  );
}

function byteLength(text: string): number {
  return new TextEncoder().encode(text).length;
}

function MarkdownStatusBar(props: { doc: () => MdDoc; dirty: boolean }) {
  const left = () => {
    const state = markdownState();
    const doc = props.doc();
    const [chars, words, lines, minutes] = documentStats(doc.content);
    const wordsLabel = pick("词", "words");
    return `Ln ${state.cursorLine + 1}.${state.cursorCol + 1} · ${words} ${wordsLabel} · ${chars} ${t(
      "字符",
    )} · ${lines} ${t("行")} · ${minutes} ${t("分钟阅读")}`;
  };
  const right = () => {
    const doc = props.doc();
    const headings = outlineItems(doc.content).length;
    const saved = props.dirty ? t("未保存") : t("已保存");
    return `${headings} ${t("标题")} · ${api.formatBytes(byteLength(doc.content))} · UTF-8 · ${saved}`;
  };
  return <StatusBar left={left()} right={right()} />;
}
