//! 文本编辑器工作区：多文档标签、nsh-base 语法高亮编辑器、本地文件读写、
//! 查找替换、软换行、字号档位与行/列状态栏；`editor-workspace.json` 与 GPUI 同格式持久化。

import { Clipboard, Scroll, Text, View, effect, signal } from "nsh";
import { Editor, ResizablePanel, ResizablePanelGroup, type EditorRef, type EditorSearchResult } from "nsh/base";

import * as api from "../api";
import type { CatalogEntry } from "../api";
import { t, tFmt } from "../i18n";
import { toast, toastError } from "../state";
import { SmallField } from "../ui";
import {
  ActionButton,
  CloseConfirmBar,
  StatusBar,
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

export interface EditorDoc {
  id: number;
  path: string | null;
  title: string;
  language: string;
  content: string;
  savedContent: string;
  savedAtMs: number;
  cursorLine: number;
  cursorCol: number;
  selectionChars: number;
}

interface EditorState {
  docs: EditorDoc[];
  active: number;
  wrap: boolean;
  fontSize: number;
  findOpen: boolean;
  findQuery: string;
  replaceQuery: string;
  matchCount: number;
  closeConfirm: number | null;
  sidebarOpen: boolean;
  sidebarWidth: number;
  hydrated: boolean;
}

let editorApiGetter: (() => EditorRef | undefined) | undefined;

function editorApi(): EditorRef | undefined {
  return editorApiGetter?.();
}

let nextId = 1;

function newId(): number {
  nextId += 1;
  return nextId;
}

function untitledDoc(id = newId()): EditorDoc {
  return {
    id,
    path: null,
    title: t("未命名.txt"),
    language: "plaintext",
    content: "",
    savedContent: "",
    savedAtMs: 0,
    cursorLine: 0,
    cursorCol: 0,
    selectionChars: 0,
  };
}

const initialDoc = untitledDoc(1);

export const editorState = signal<EditorState>({
  docs: [initialDoc],
  active: initialDoc.id,
  wrap: false,
  fontSize: FONT_DEFAULT,
  findOpen: false,
  findQuery: "",
  replaceQuery: "",
  matchCount: 0,
  closeConfirm: null,
  sidebarOpen: true,
  sidebarWidth: SIDEBAR_DEFAULT,
  hydrated: false,
});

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
    tabs: state.docs.map((doc) => ({
      path: doc.path,
      draft: Array.from(doc.content).slice(0, WORKSPACE_MAX_CHARS).join(""),
      dirty: isDirty(doc),
      title: doc.title,
      language: doc.language,
      wordWrap: state.wrap,
      encoding: "utf-8",
      savedContent: doc.savedContent,
    })),
    active,
    sidebarVisible: state.sidebarOpen,
    sidebarWidth: state.sidebarWidth,
  };
  try {
    await api.request("editor.save", body);
  } catch {
    /* 工作区持久化失败不阻塞编辑 */
  }
}

let hydrateStarted = false;

async function ensureHydrated(): Promise<void> {
  if (hydrateStarted) return;
  hydrateStarted = true;
  try {
    const loaded = await api.request<{
      tabs: Array<{
        path: string | null;
        draft: string;
        dirty: boolean;
        title: string;
        language: string;
        wordWrap: boolean | null;
        savedContent: string;
      }>;
      activeIndex: number;
      sidebarVisible: boolean;
      sidebarWidth: number;
    }>("editor.load");
    const docs: EditorDoc[] = loaded.tabs.map((tab) => ({
      id: newId(),
      path: tab.path,
      title: tab.title || t("未命名.txt"),
      language: tab.language || "plaintext",
      content: tab.draft ?? "",
      savedContent: tab.savedContent ?? (tab.dirty ? "" : tab.draft ?? ""),
      savedAtMs: 0,
      cursorLine: 0,
      cursorCol: 0,
      selectionChars: 0,
    }));
    const state = editorState();
    const nextDocs = docs.length > 0 ? docs : state.docs;
    const activeId =
      docs.length > 0
        ? docs[Math.min(loaded.activeIndex, docs.length - 1)]?.id ?? docs[0].id
        : state.active;
    patch({
      hydrated: true,
      docs: nextDocs,
      active: activeId,
      sidebarOpen: loaded.sidebarVisible ?? true,
      sidebarWidth: Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, loaded.sidebarWidth ?? SIDEBAR_DEFAULT)),
    });
  } catch {
    patch({ hydrated: true });
  }
}

/* ------------------------------- 动作 ------------------------------- */

export async function openEditorPath(path: string): Promise<void> {
  try {
    const file = await api.request<api.TextFilePayload>("files.read_text", {
      path,
      maxBytes: MAX_EDITOR_BYTES,
    });
    const state = editorState();
    const existing = state.docs.find((doc) => doc.path === path);
    if (existing) {
      patch({ active: existing.id, closeConfirm: null });
      return;
    }
    const doc: EditorDoc = {
      id: newId(),
      path,
      title: api.fileTitle(path),
      language: api.languageForPath(path),
      content: file.content,
      savedContent: file.content,
      savedAtMs: Date.now(),
      cursorLine: 0,
      cursorCol: 0,
      selectionChars: 0,
    };
    patch({ docs: [...state.docs, doc], active: doc.id, closeConfirm: null });
    void persistNow();
  } catch (error) {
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
  patch({ docs: [...state.docs, doc], active: doc.id, closeConfirm: null });
  void persistNow();
}

/** 接收 Send-to 交接文本：以新标签打开（视为未保存草稿）。 */
export function openEditorText(text: string): void {
  const doc = { ...untitledDoc(), content: text };
  const state = editorState();
  patch({ docs: [...state.docs, doc], active: doc.id, closeConfirm: null });
  void persistNow();
}

export function selectEditorTab(id: number): void {
  const state = editorState();
  if (state.docs.some((doc) => doc.id === id)) {
    patch({ active: id, closeConfirm: null });
    void persistNow();
  }
}

export function requestCloseEditorTab(id: number): void {
  const doc = editorState().docs.find((item) => item.id === id);
  if (doc && isDirty(doc)) {
    patch({ closeConfirm: id });
  } else {
    closeEditorNow(id);
  }
}

export function closeEditorNow(id: number): void {
  const state = editorState();
  let docs = state.docs.filter((doc) => doc.id !== id);
  let active = state.active;
  if (docs.length === 0) {
    const fresh = untitledDoc();
    docs = [fresh];
    active = fresh.id;
  } else if (active === id) {
    active = docs[docs.length - 1].id;
  }
  patch({ docs, active, closeConfirm: null });
  void persistNow();
}

async function writeEditorFile(id: number, path: string, saveAndClose: boolean): Promise<void> {
  const doc = editorState().docs.find((item) => item.id === id);
  if (!doc) return;
  try {
    await api.request("files.write_text", { path, content: doc.content });
  } catch (error) {
    toastError(error);
    return;
  }
  if (saveAndClose) {
    closeEditorNow(id);
  } else {
    const state = editorState();
    patch({
      docs: state.docs.map((item) =>
        item.id === id
          ? {
              ...item,
              path,
              title: api.fileTitle(path),
              language: api.languageForPath(path),
              savedContent: item.content,
              savedAtMs: Date.now(),
            }
          : item,
      ),
    });
    void persistNow();
  }
  toast("success", t("已保存"));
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

export function setEditorContent(text: string): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc || doc.content === text) return;
  updateActiveDoc(() => ({ content: text }));
  schedulePersist();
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

export interface EditorSearchOptions {
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
}

function buildEditorSearch(query: string, opts: EditorSearchOptions): RegExp | null {
  if (query === "") return null;
  let pattern = opts.regex ? query : query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  if (opts.wholeWord) pattern = `\\b(?:${pattern})\\b`;
  try {
    return new RegExp(pattern, opts.caseSensitive ? "g" : "gi");
  } catch {
    return null;
  }
}

/** 搜索所有打开标签的文本内容（最多 100 条命中；正则非法时 error=true）。 */
export function searchEditorTabs(
  query: string,
  opts: EditorSearchOptions,
): { hits: EditorTextHit[]; error: boolean } {
  const matcher = buildEditorSearch(query, opts);
  if (!matcher) return { hits: [], error: query !== "" };
  const hits: EditorTextHit[] = [];
  for (const doc of editorState().docs) {
    const lines = doc.content.split("\n");
    for (let lineIndex = 0; lineIndex < lines.length && hits.length < 100; lineIndex += 1) {
      const line = lines[lineIndex] ?? "";
      matcher.lastIndex = 0;
      let match: RegExpExecArray | null;
      while ((match = matcher.exec(line)) !== null && hits.length < 100) {
        hits.push({
          docId: doc.id,
          title: doc.title,
          path: doc.path,
          line: lineIndex + 1,
          col: match.index + 1,
          preview: line.trim().slice(0, 120),
        });
        if (match[0].length === 0) matcher.lastIndex += 1;
      }
    }
  }
  return { hits, error: false };
}

/** 在所有打开标签中替换全部匹配（返回替换次数；正则非法时 error=true）。 */
export function replaceInEditorTabs(
  query: string,
  replacement: string,
  opts: EditorSearchOptions,
): { replaced: number; error: boolean } {
  const matcher = buildEditorSearch(query, opts);
  if (!matcher) return { replaced: 0, error: query !== "" };
  let replaced = 0;
  const docs = editorState().docs.map((doc) => {
    matcher.lastIndex = 0;
    const next = doc.content.replace(matcher, () => {
      replaced += 1;
      return replacement;
    });
    return next === doc.content ? doc : { ...doc, content: next };
  });
  if (replaced > 0) {
    patch({ docs });
    void persistNow();
  }
  return { replaced, error: false };
}

function setEditorCursor(line: number, col: number, selectionChars: number): void {
  const state = editorState();
  const doc = state.docs.find((item) => item.id === state.active);
  if (!doc) return;
  if (doc.cursorLine === line && doc.cursorCol === col && doc.selectionChars === selectionChars) {
    return;
  }
  updateActiveDoc(() => ({ cursorLine: line, cursorCol: col, selectionChars }));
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
  patch({ wrap: !editorState().wrap });
}

function toggleEditorSidebar(): void {
  patch({ sidebarOpen: !editorState().sidebarOpen });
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

/* ------------------------------- 渲染 ------------------------------- */

export function EditorWorkspace(props: { entry: CatalogEntry }) {
  effect(() => {
    void ensureHydrated();
  });
  let editorRef!: EditorRef;
  editorApiGetter = () => editorRef;
  const state = () => editorState();
  const activeDoc = () => {
    const current = state();
    return current.docs.find((doc) => doc.id === current.active) ?? untitledDoc(current.active);
  };
  const tabs = () =>
    state().docs.map((doc) => ({ id: doc.id, title: doc.title, dirty: isDirty(doc) }));
  const findQuery = () => state().findQuery.trim();

  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <TabStrip
        tabs={tabs()}
        active={state().active}
        onSelect={selectEditorTab}
        onClose={requestCloseEditorTab}
      />
      <WorkspaceToolbar>
        <ActionButton
          label={t("打开的编辑器")}
          icon="list"
          onPress={toggleEditorSidebar}
          testID="editor-toggle-sidebar"
        />
        <ActionButton label={t("新建")} icon="file-plus" onPress={newEditorTab} />
        <ActionButton label={t("打开")} icon="folder-open" onPress={() => void openEditorDialog()} />
        <ActionButton label={t("保存")} icon="save" onPress={saveEditorActive} testID="editor-save" />
        <ActionButton label={t("另存为")} onPress={() => void saveEditorAs(state().active)} />
        <ActionButton
          label={t("查找替换")}
          icon="search"
          onPress={toggleFind}
          testID="editor-toggle-find"
        />
        <ActionButton label={t("自动换行")} onPress={toggleWrap} />
        <ActionButton label={t("字号 -")} onPress={() => adjustFont(-1)} />
        <ActionButton label={t("字号 +")} onPress={() => adjustFont(1)} />
        <ActionButton label={t("复制")} icon="copy" onPress={() => void copyActiveEditor()} />
        <View class="flex-1" />
        <Text class="text-[12px] font-mono text-muted-foreground">{`${Math.round(
          state().fontSize,
        )} px`}</Text>
      </WorkspaceToolbar>
      <If when={state().findOpen}>
        <EditorFindBar />
      </If>
      <If when={state().closeConfirm !== null}>
        {() => {
          const id = state().closeConfirm ?? 0;
          const doc = state().docs.find((item) => item.id === id);
          return (
            <CloseConfirmBar
              title={doc?.title ?? ""}
              onSaveClose={() => {
                if (doc?.path) {
                  void writeEditorFile(id, doc.path, true);
                } else {
                  void saveEditorAs(id);
                }
              }}
              onDiscard={() => closeEditorNow(id)}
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
            <EditorSidebar />
          </ResizablePanel>
          <ResizablePanel class="min-w-0 min-h-0 flex-col">
            <View class="flex-1 min-h-0 min-w-0 w-full" testID="editor-workspace">
              <Editor
                ref={editorRef}
                language={activeDoc().language}
                value={activeDoc().content}
                onChange={({ value }) => setEditorContent(value)}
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
                softWrap={state().wrap}
                readOnly={false}
                search={
                  state().findOpen && state().findQuery.trim() !== ""
                    ? { query: state().findQuery }
                    : undefined
                }
                onSearchChange={(event: { result: EditorSearchResult }) => {
                  const count = event.result.count;
                  if (editorState().matchCount !== count) patch({ matchCount: count });
                }}
                class="flex-1 w-full h-full"
              />
            </View>
          </ResizablePanel>
        </ResizablePanelGroup>
      </View>
      <EditorStatusBar doc={activeDoc} />
    </View>
  );
}

function EditorFindBar() {
  const state = () => editorState();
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

function EditorSidebar() {
  const state = () => editorState();
  return (
    <View class="w-full h-full min-h-0 flex-col border-r border-border bg-card">
      <View class="h-7 shrink-0 flex-row items-center justify-between border-b border-input px-1.5">
        <Text class="text-[12px] font-medium text-muted-foreground">{t("打开的编辑器")}</Text>
        <Text class="text-[12px] text-muted-foreground">{String(state().docs.length)}</Text>
      </View>
      <Scroll class="flex-1 min-h-0">
        <View class="w-full flex-col gap-px p-1.5">
          <If when={state().docs.length === 0}>
            <Text class="text-[12px] text-muted-foreground px-1.5 py-2">
              {t("无打开的编辑器")}
            </Text>
          </If>
          <Each of={state().docs} key={(doc) => doc.id}>
            {(doc) => (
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
                <ActionButton
                  icon="x"
                  accessibilityLabel={t("关闭")}
                  onPress={() => requestCloseEditorTab(doc().id)}
                  class="h-[22px] px-1"
                />
              </View>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

function byteLength(text: string): number {
  return new TextEncoder().encode(text).length;
}

function lineCount(text: string): number {
  return text === "" ? 0 : text.split("\n").length;
}

function EditorStatusBar(props: { doc: () => EditorDoc }) {
  const left = () => {
    const doc = props.doc();
    if (doc.selectionChars > 0) {
      return `Ln ${doc.cursorLine + 1}.${doc.cursorCol + 1} · ${doc.selectionChars} ${t(
        "已选",
      )} · ${byteLength(doc.content)} ${t("字节")}`;
    }
    return `Ln ${doc.cursorLine + 1}.${doc.cursorCol + 1} · ${
      Array.from(doc.content).length
    } ${t("字符")} · ${lineCount(doc.content)} ${t("行")}`;
  };
  const right = () => {
    const doc = props.doc();
    const saved = isDirty(doc) ? t("未保存") : doc.savedAtMs > 0 ? t("已保存") : t("就绪");
    return `UTF-8 · LF · ${doc.language} · ${api.formatBytes(byteLength(doc.content))} · ${saved}`;
  };
  return <StatusBar left={left()} right={right()} />;
}
