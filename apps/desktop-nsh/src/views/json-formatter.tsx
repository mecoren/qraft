//! JSON 格式化器：实时格式化 / 压缩 / 排序 / 多格式转换 / 修复 / 树视图 / JSONPath / 历史。

import { Clipboard, Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup, Select } from "nsh/base";

import * as api from "../api";
import { consumeHandoff, handoff } from "../handoff";
import { pick, t, tFmt } from "../i18n";
import { copyText, registerToolActions } from "../tool-session";
import { shell, toast } from "../state";
import { Btn, Icon, SmallField } from "../ui";
import { TabStrip, ToolHeader } from "../workspace-chrome";
import {
  collectExpandablePaths,
  convertDatesToTimestamps,
  convertTimestampsToDates,
  escapeJsonString,
  expandNestedJson,
  findJsonPrecisionIssues,
  unescapeJsonString,
} from "./json-tools";
import { charCount } from "./shared";

const SORT_OPTIONS = [
  { value: "none", title: "—" },
  { value: "alpha_asc", title: "A→Z" },
  { value: "alpha_desc", title: "Z→A" },
  { value: "alpha_insensitive_asc", title: "a→z (ignore case)" },
  { value: "alpha_insensitive_desc", title: "z→a (ignore case)" },
  { value: "natural_asc", title: "Natural ↑" },
  { value: "natural_desc", title: "Natural ↓" },
  { value: "length_asc", title: "Length ↑" },
  { value: "length_desc", title: "Length ↓" },
  { value: "hex_asc", title: "Hex ↑" },
  { value: "hex_desc", title: "Hex ↓" },
  { value: "reverse", title: "Reverse" },
  { value: "random", title: "Random" },
];

const CONVERT_OPTIONS = [
  { value: "", title: "—" },
  { value: "yaml", title: "YAML" },
  { value: "xml", title: "XML" },
  { value: "toml", title: "TOML" },
  { value: "json5", title: "JSON5" },
  { value: "properties", title: "Properties" },
  { value: "url", title: "URL params" },
  { value: "csv", title: "CSV" },
  { value: "typescript", title: "TypeScript" },
  { value: "java", title: "Java" },
  { value: "go", title: "Go" },
  { value: "rust", title: "Rust" },
  { value: "python", title: "Python" },
  { value: "csharp", title: "C#" },
];

interface JsonStats {
  objects?: number;
  arrays?: number;
  keys?: number;
  depth?: number;
}

interface HistoryItem {
  text: string;
  ts: number;
}

const inputSig = signal('{"name":"Qraft","ok":true,"items":[1,2,3]}');
const outputSig = signal("");
const errorSig = signal<string | null>(null);
const statsSig = signal<JsonStats | null>(null);
const indentSig = signal(String(shell().jsonIndent.size || 2));
const useTabsSig = signal(shell().jsonIndent.useTabs);
const minifySig = signal(false);
const sortSig = signal("none");
const convertSig = signal("");
const viewSig = signal<"text" | "tree" | "jsonpath">("text");
const querySig = signal("$.name");
const queryEngineSig = signal<"jsonpath" | "jmespath">("jsonpath");
const queryOutSig = signal<JsonQueryOutcome | null>(null);
const querySeqRef = { value: 0 };
const historySig = signal<HistoryItem[]>([]);
const historyOpenSig = signal(false);
const expandedSig = signal<Record<string, boolean>>({ $: true });
const seqRef = { value: 0 };

interface JsonDoc {
  id: number;
  title: string;
  autoTitle: string | null;
  pinned: boolean;
  content: string;
}

interface JsonDocsState {
  docs: JsonDoc[];
  active: number | null;
  closeConfirm: number | null;
  rename: { id: number; value: string } | null;
  hydrated: boolean;
}

const DOCS_PREF_KEY = "json_formatter_docs_v1";
const TITLE_MAX = 32;
const TITLE_MIN_CHARS = 3;
const SAMPLE_JSON = '{"name":"Qraft","ok":true,"items":[1,2,3]}';

let nextDocId = 1;

function newDocId(): number {
  nextDocId += 1;
  return nextDocId;
}

function autoDocTitle(id: number): string {
  return `json-${id}`;
}

const firstDoc: JsonDoc = {
  id: 1,
  title: "json-1",
  autoTitle: "json-1",
  pinned: false,
  content: SAMPLE_JSON,
};

const docsState = signal<JsonDocsState>({
  docs: [firstDoc],
  active: firstDoc.id,
  closeConfirm: null,
  rename: null,
  hydrated: false,
});

function displayDocs(docs: JsonDoc[]): JsonDoc[] {
  return [...docs.filter((doc) => doc.pinned), ...docs.filter((doc) => !doc.pinned)];
}

function patchDocs(p: Partial<JsonDocsState>): void {
  docsState.set({ ...docsState(), ...p });
}

/** 由内容首行派生标签标题（长度 4–32；不满足时回退自动命名）。 */
function deriveTitle(content: string): string | null {
  for (const line of content.split("\n")) {
    const trimmed = line.trim();
    if (trimmed) {
      if (trimmed.length <= TITLE_MIN_CHARS) return null;
      return trimmed.length > TITLE_MAX ? `${trimmed.slice(0, TITLE_MAX)}…` : trimmed;
    }
  }
  return null;
}

function nextAutoNumber(docs: JsonDoc[]): number {
  let max = 0;
  for (const doc of docs) {
    for (const name of [doc.title, doc.autoTitle]) {
      const m = /^json-(\d+)$/.exec(name ?? "");
      if (m) max = Math.max(max, Number(m[1]));
    }
  }
  return max + 1;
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
  if (!docsState().hydrated) return;
  const state = docsState();
  const value = {
    docs: state.docs.map((doc) => ({
      id: String(doc.id),
      title: doc.title,
      autoTitle: doc.autoTitle,
      pinned: doc.pinned,
      content: doc.content,
    })),
    activeDocId: state.active === null ? null : String(state.active),
  };
  try {
    await api.request("prefs.save_tool", { key: DOCS_PREF_KEY, value });
  } catch {
    /* 文档持久化失败不阻塞编辑 */
  }
}

let hydrateStarted = false;

async function ensureDocsHydrated(): Promise<void> {
  if (hydrateStarted) return;
  hydrateStarted = true;
  const before = docsState();
  try {
    const loaded = await api.request<{
      docs?: Array<{
        id?: string | number;
        title?: string;
        autoTitle?: string | null;
        pinned?: boolean;
        content?: string;
      }>;
      activeDocId?: string | null;
    } | null>("prefs.load_tool", { key: DOCS_PREF_KEY });
    const docs: JsonDoc[] = (loaded?.docs ?? [])
      .filter((doc) => doc && (typeof doc.id === "string" || typeof doc.id === "number"))
      .map((doc) => {
        const parsed = Number.parseInt(String(doc.id), 10);
        const id = Number.isFinite(parsed) ? parsed : newDocId();
        if (id > nextDocId) nextDocId = id;
        const title = typeof doc.title === "string" && doc.title ? doc.title : autoDocTitle(id);
        return {
          id,
          title,
          autoTitle: typeof doc.autoTitle === "string" && doc.autoTitle ? doc.autoTitle : null,
          pinned: doc.pinned === true,
          content: typeof doc.content === "string" ? doc.content : "",
        };
      });
    const current = docsState();
    const untouched =
      current.docs === before.docs &&
      current.active === before.active &&
      current.docs.every(
        (doc) => doc.content === (before.docs.find((item) => item.id === doc.id)?.content ?? doc.content),
      );
    if (untouched && docs.length > 0) {
      const wanted = loaded?.activeDocId ? Number.parseInt(loaded.activeDocId, 10) : NaN;
      const active = docs.find((doc) => doc.id === wanted)?.id ?? displayDocs(docs)[0]?.id ?? docs[0].id;
      patchDocs({ hydrated: true, docs, active });
      const doc = docs.find((item) => item.id === active);
      if (doc) {
        inputSig.set(doc.content);
        void runFormat();
      }
    } else {
      patchDocs({ hydrated: true });
    }
  } catch {
    patchDocs({ hydrated: true });
  }
}

/** 写入当前文档内容并派生标题 / 防抖持久化（输入与所有内容变换统一走这里）。 */
function setActiveContent(text: string): void {
  const state = docsState();
  const id = state.active;
  inputSig.set(text);
  if (id === null) return;
  const doc = state.docs.find((item) => item.id === id);
  if (!doc) return;
  const next: Partial<JsonDoc> = { content: text };
  if (doc.autoTitle !== null) next.title = deriveTitle(text) ?? doc.autoTitle;
  patchDocs({ docs: state.docs.map((item) => (item.id === id ? { ...item, ...next } : item)) });
  schedulePersist();
}

function newJsonDoc(): void {
  const state = docsState();
  const auto = `json-${nextAutoNumber(state.docs)}`;
  const doc: JsonDoc = { id: newDocId(), title: auto, autoTitle: auto, pinned: false, content: "" };
  patchDocs({ docs: [...state.docs, doc], active: doc.id, closeConfirm: null, rename: null });
  inputSig.set("");
  outputSig.set("");
  errorSig.set(null);
  statsSig.set(null);
  expandedSig.set({ $: true });
  schedulePersist();
}

function selectJsonDoc(id: number): void {
  if (docsState().active === id) return;
  const doc = docsState().docs.find((item) => item.id === id);
  if (!doc) return;
  patchDocs({ active: id, closeConfirm: null });
  inputSig.set(doc.content);
  outputSig.set("");
  errorSig.set(null);
  statsSig.set(null);
  expandedSig.set({ $: true });
  void runFormat();
  schedulePersist();
}

function requestCloseJsonDoc(id: number): void {
  patchDocs({ closeConfirm: id, rename: null });
}

function confirmCloseJsonDoc(): void {
  const state = docsState();
  const id = state.closeConfirm;
  if (id === null) return;
  let docs = state.docs.filter((doc) => doc.id !== id);
  let active = state.active;
  if (docs.length === 0) {
    const auto = "json-1";
    const doc: JsonDoc = { id: newDocId(), title: auto, autoTitle: auto, pinned: false, content: "" };
    docs = [doc];
    active = doc.id;
  } else if (active === id) {
    const order = displayDocs(state.docs);
    const index = order.findIndex((doc) => doc.id === id);
    const remaining = displayDocs(docs);
    active = remaining[Math.min(Math.max(index, 0), remaining.length - 1)]?.id ?? docs[0].id;
  }
  patchDocs({ docs, active, closeConfirm: null });
  const doc = docs.find((item) => item.id === active);
  inputSig.set(doc?.content ?? "");
  outputSig.set("");
  errorSig.set(null);
  statsSig.set(null);
  expandedSig.set({ $: true });
  void runFormat();
  schedulePersist();
}

function toggleJsonPin(id: number): void {
  patchDocs({
    docs: docsState().docs.map((doc) =>
      doc.id === id ? { ...doc, pinned: !doc.pinned } : doc,
    ),
  });
  schedulePersist();
}

function requestJsonRename(id: number): void {
  const doc = docsState().docs.find((item) => item.id === id);
  if (doc) patchDocs({ rename: { id, value: doc.title }, closeConfirm: null });
}

function confirmJsonRename(): void {
  const rename = docsState().rename;
  if (!rename) return;
  const title = rename.value.trim();
  if (title) {
    patchDocs({
      docs: docsState().docs.map((doc) =>
        doc.id === rename.id ? { ...doc, title, autoTitle: null } : doc,
      ),
      rename: null,
    });
    schedulePersist();
  } else {
    patchDocs({ rename: null });
  }
}

function moveJsonDoc(id: number, direction: -1 | 1): void {
  const order = displayDocs(docsState().docs);
  const index = order.findIndex((doc) => doc.id === id);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= order.length) return;
  if (order[index].pinned !== order[target].pinned) return;
  [order[index], order[target]] = [order[target], order[index]];
  patchDocs({ docs: order });
  schedulePersist();
}

function reorderJsonDoc(id: number, targetIndex: number): void {
  const order = displayDocs(docsState().docs);
  const from = order.findIndex((doc) => doc.id === id);
  if (from < 0 || targetIndex < 0 || targetIndex >= order.length || from === targetIndex) return;
  if (order[from].pinned !== order[targetIndex].pinned) return;
  const [moved] = order.splice(from, 1);
  order.splice(targetIndex, 0, moved);
  patchDocs({ docs: order });
  schedulePersist();
}

function simpleRepair(raw: string): string {
  let text = raw
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/(^|[^:])\/\/[^\n]*/g, "$1");
  text = text.replace(/,\s*([}\]])/g, "$1");
  text = text.replace(/'([^'\\]*(?:\\.[^'\\]*)*)'/g, (_match, inner: string) => {
    return `"${inner.replace(/"/g, '\\"')}"`;
  });
  text = text.replace(/([{,]\s*)([A-Za-z_$][A-Za-z0-9_$]*)\s*:/g, '$1"$2":');
  return text;
}

async function runFormat(): Promise<void> {
  const seq = ++seqRef.value;
  const input = inputSig();
  if (input.trim() === "") {
    outputSig.set("");
    statsSig.set(null);
    errorSig.set(null);
    return;
  }
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: "json_formatter",
      input,
      params: {
        indent: indentSig(),
        use_tabs: useTabsSig() ? "true" : "false",
        minify: minifySig() ? "true" : "false",
        sort_keys: sortSig() !== "none" ? "true" : "false",
        sort_mode: sortSig() === "none" ? "alpha_asc" : sortSig(),
        convert_to: convertSig(),
      },
    });
    if (seq !== seqRef.value) return;
    if (result.ok) {
      outputSig.set(result.output);
      const extra = result.extra as { stats?: JsonStats } | null;
      statsSig.set(extra?.stats ?? null);
      errorSig.set(null);
    } else {
      errorSig.set(result.error ?? t("运行失败"));
      outputSig.set("");
    }
  } catch (error) {
    if (seq !== seqRef.value) return;
    errorSig.set(error instanceof Error ? error.message : String(error));
  }
}

let outputParseCache: { source: string; value: unknown } | null = null;

/** 解析格式化输出：按源码缓存，避免树视图与查询视图重复 JSON.parse。 */
function parseOutput(): unknown {
  const source = outputSig();
  if (outputParseCache && outputParseCache.source === source) return outputParseCache.value;
  try {
    const value: unknown = JSON.parse(source);
    outputParseCache = { source, value };
    return value;
  } catch {
    outputParseCache = { source, value: null };
    return null;
  }
}

let precisionCache: { source: string; issues: ReturnType<typeof findJsonPrecisionIssues> } | null =
  null;

/** 精度提示扫描：按输入缓存（整段字符扫描不必每次重渲染重跑）。 */
function precisionIssuesFor(source: string): ReturnType<typeof findJsonPrecisionIssues> {
  if (precisionCache && precisionCache.source === source) return precisionCache.issues;
  const issues = findJsonPrecisionIssues(source);
  precisionCache = { source, issues };
  return issues;
}

interface JsonQueryOutcome {
  ok: boolean;
  result?: unknown;
  error?: string;
}

/** 经 Rust 双引擎执行查询（JSONPath / JMESPath），序号守卫丢弃过期响应。 */
async function runJsonQuery(
  doc: string,
  expression: string,
  engine: "jsonpath" | "jmespath",
  seq: number,
): Promise<void> {
  try {
    const out = await api.request<JsonQueryOutcome>("json.query", { doc, expression, engine });
    if (seq !== querySeqRef.value) return;
    queryOutSig.set(out);
  } catch (error) {
    if (seq !== querySeqRef.value) return;
    queryOutSig.set({ ok: false, error: error instanceof Error ? error.message : String(error) });
  }
}

function JsonNode(props: { value: unknown; label?: string; path: string; depth: number }) {
  const isObject = () =>
    props.value !== null && typeof props.value === "object" && !Array.isArray(props.value);
  const isArray = () => Array.isArray(props.value);
  const expandable = () =>
    (isObject() && Object.keys(props.value as object).length > 0) ||
    (isArray() && (props.value as unknown[]).length > 0);
  const expanded = () => expandedSig()[props.path] ?? props.depth < 1;
  const toggle = () => {
    const current = expandedSig();
    expandedSig.set({ ...current, [props.path]: !expanded() });
  };
  const primitive = () => {
    if (typeof props.value === "string") return `"${props.value}"`;
    return String(props.value);
  };
  const entries = (): Array<[string, unknown]> => {
    if (isArray()) return (props.value as unknown[]).map((item, index) => [String(index), item]);
    if (isObject()) return Object.entries(props.value as Record<string, unknown>);
    return [];
  };
  const valueColor = () =>
    typeof props.value === "string"
      ? "text-success"
      : typeof props.value === "number"
        ? "text-accent-ink"
        : typeof props.value === "boolean"
          ? "text-warning"
          : "text-muted-foreground";
  return (
    <View class="flex-col" style={{ paddingLeft: props.depth > 0 ? 14 : 0 }}>
      <View class="flex-row items-start gap-1.5 py-[2px]">
        <If when={expandable()}>
          <View
            class="w-4 h-5 shrink-0 items-center justify-center rounded-[4px] hover:bg-accent"
            onPress={toggle}
            testID={`json-tree-toggle-${props.path}`}
          >
            <Icon name={expanded() ? "chevron-down" : "chevron-right"} size={11} />
          </View>
        </If>
        <If when={!expandable()}>
          <View class="w-4 h-5 shrink-0" />
        </If>
        {props.label !== undefined ? (
          <Text class="text-[12px] font-mono text-accent-ink shrink-0">{props.label}:</Text>
        ) : null}
        <If when={expandable()} else={<Text class={`text-[12px] font-mono ${valueColor()}`}>{primitive()}</Text>}>
          <Text class="text-[12px] font-mono text-muted-foreground">
            {isArray()
              ? `[${(props.value as unknown[]).length}]`
              : `{${Object.keys(props.value as object).length}}`}
          </Text>
        </If>
      </View>
      <If when={expandable() && expanded()}>
        <Each of={entries()} key={(entry) => `${props.path}.${entry[0]}`}>
          {(entry) => (
            <JsonNode
              value={entry()[1]}
              label={entry()[0]}
              path={`${props.path}.${entry()[0]}`}
              depth={props.depth + 1}
            />
          )}
        </Each>
      </If>
    </View>
  );
}

export function JsonFormatterView(props: { entry: api.CatalogEntry }) {
  effect(() =>
    registerToolActions("json_formatter", {
      execute: () => void runFormat(),
      clearInput: () => {
        setActiveContent("");
        outputSig.set("");
        errorSig.set(null);
      },
      copyOutput: () => {
        const value = outputSig();
        if (value) void copyText(value);
      },
    }),
  );
  effect(() => {
    const timer = setTimeout(() => void ensureDocsHydrated(), 0);
    return () => clearTimeout(timer);
  });
  effect(() => {
    inputSig();
    indentSig();
    useTabsSig();
    minifySig();
    sortSig();
    convertSig();
    const timer = setTimeout(() => void runFormat(), 260);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const timer = setTimeout(() => {
      void api
        .request<HistoryItem[] | null>("prefs.load_tool", { key: "json_formatter_history_v1" })
        .then((items) => historySig.set(Array.isArray(items) ? items : []))
        .catch(() => {});
    }, 0);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== "json_formatter") return;
    const timer = setTimeout(() => {
      const text = consumeHandoff("json_formatter");
      if (text !== null) setActiveContent(text);
    }, 0);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const view = viewSig();
    const doc = outputSig();
    const expression = querySig().trim();
    const engine = queryEngineSig();
    if (view !== "jsonpath") return;
    if (!doc.trim() || expression === "") {
      querySeqRef.value += 1;
      return;
    }
    const seq = ++querySeqRef.value;
    const timer = setTimeout(() => void runJsonQuery(doc, expression, engine, seq), 160);
    return () => clearTimeout(timer);
  });
  const runRepair = () => {
    const raw = inputSig();
    try {
      JSON.parse(raw);
      void runFormat();
      return;
    } catch {
      /* try repair */
    }
    const repaired = simpleRepair(raw);
    try {
      const parsed = JSON.parse(repaired);
      setActiveContent(JSON.stringify(parsed, null, 2));
    } catch {
      errorSig.set(pick("无法自动修复该 JSON", "Unable to repair this JSON"));
    }
  };
  const tabs = () =>
    displayDocs(docsState().docs).map((doc) => ({
      id: doc.id,
      title: doc.title,
      pinned: doc.pinned,
    }));
  const saveHistory = () => {
    const text = inputSig().trim();
    if (!text) return;
    const list = [{ text, ts: Date.now() }, ...historySig().filter((item) => item.text !== text)].slice(0, 50);
    historySig.set(list);
    void api.request("prefs.save_tool", { key: "json_formatter_history_v1", value: list }).catch(() => {});
  };
  const clearHistory = () => {
    historySig.set([]);
    void api.request("prefs.save_tool", { key: "json_formatter_history_v1", value: [] }).catch(() => {});
  };
  const selectTrigger = (value: string, title: string, testID: string) => (
    <View
      class="h-7 min-w-[96px] max-w-[160px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent"
      testID={`${testID}-trigger`}
    >
      <Text class="text-[12px] text-foreground truncate">{title}</Text>
      <Icon name="chevron-down" size={12} color="muted-foreground" />
    </View>
  );
  const output = () => outputSig();
  const precisionIssues = () => precisionIssuesFor(inputSig());
  const parsed = () => parseOutput();
  /** 查询视图结果文本：错误按引擎回显为错误文案，成功输出缩进 JSON。 */
  const queryText = () => {
    if (querySig().trim() === "") return "";
    const out = queryOutSig();
    if (out === null) return "";
    if (!out.ok) {
      return tFmt(
        queryEngineSig() === "jmespath"
          ? "tools.json_formatter.jmespath_expression_error"
          : "tools.json_formatter.jsonpath_expression_error",
        [out.error ?? ""],
      );
    }
    return JSON.stringify(out.result, null, 2) ?? "";
  };
  const escapeInput = () => {
    const raw = inputSig();
    if (!raw) return;
    outputSig.set(escapeJsonString(raw));
    statsSig.set(null);
    errorSig.set(null);
  };
  const unescapeInput = () => {
    const raw = inputSig().trim();
    if (!raw) return;
    try {
      outputSig.set(unescapeJsonString(raw));
      statsSig.set(null);
      errorSig.set(null);
    } catch (error) {
      errorSig.set(error instanceof Error ? error.message : String(error));
    }
  };
  const transformInput = (
    transform: (value: unknown) => { value: unknown; count: number },
    emptyMessage: string,
  ) => {
    const raw = inputSig().trim();
    if (!raw) return;
    try {
      const outcome = transform(JSON.parse(raw));
      if (outcome.count === 0) {
        errorSig.set(emptyMessage);
        return;
      }
      setActiveContent(JSON.stringify(outcome.value, null, 2));
      errorSig.set(null);
      toast("success", pick(`已转换 ${outcome.count} 项`, `Converted ${outcome.count} item(s)`));
    } catch (error) {
      errorSig.set(error instanceof Error ? error.message : String(error));
    }
  };
  const expandNested = () =>
    transformInput(expandNestedJson, pick("没有可展开的嵌套 JSON", "No nested JSON to expand"));
  const convertTimestamps = (direction: "to-date" | "to-timestamp") =>
    transformInput(
      direction === "to-date" ? convertTimestampsToDates : convertDatesToTimestamps,
      direction === "to-date"
        ? pick("没有可转换的时间戳", "No timestamps to convert")
        : pick("没有可转换的时间文本", "No date-times to convert"),
    );
  const fillFromClipboard = async () => {
    try {
      const text = await Clipboard.readText();
      if (text) setActiveContent(text);
    } catch (error) {
      errorSig.set(error instanceof Error ? error.message : String(error));
    }
  };
  const expandTree = () => {
    const root = parsed();
    if (root === null) return;
    const map: Record<string, boolean> = {};
    collectExpandablePaths(root, "$", map);
    expandedSig.set(map);
  };
  const collapseTree = () => {
    expandedSig.set({ $: false });
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <TabStrip
        tabs={tabs()}
        active={docsState().active ?? 0}
        onSelect={selectJsonDoc}
        onClose={requestCloseJsonDoc}
        onTogglePin={toggleJsonPin}
        onRename={requestJsonRename}
        onMove={moveJsonDoc}
        onReorder={reorderJsonDoc}
        onNew={newJsonDoc}
        newTestID="json-new-doc"
      />
      <If when={docsState().rename !== null}>
        <View
          class="h-10 shrink-0 w-full flex-row items-center gap-1.5 px-3 border-b border-border bg-muted"
          testID="json-rename-bar"
        >
          <SmallField
            value={docsState().rename?.value ?? ""}
            onChange={(value) => {
              const current = docsState().rename;
              if (current) patchDocs({ rename: { id: current.id, value } });
            }}
            placeholder={t("文档名称")}
            class="flex-1"
            testID="json-rename-input"
          />
          <Btn variant="primary" onPress={confirmJsonRename} class="h-7" testID="json-rename-ok">
            <Text class="text-[12px] text-primary-foreground">{t("确定")}</Text>
          </Btn>
          <Btn
            onPress={() => patchDocs({ rename: null })}
            class="h-7"
            testID="json-rename-cancel"
          >
            <Text class="text-[12px] text-secondary-foreground">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <If when={docsState().closeConfirm !== null}>
        <View
          class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
          testID="json-close-confirm"
        >
          <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
            {(() => {
              const target = docsState().docs.find((doc) => doc.id === docsState().closeConfirm);
              return pick(
                `关闭「${target?.title ?? ""}」？`,
                `Close "${target?.title ?? ""}"?`,
              );
            })()}
          </Text>
          <Btn
            variant="primary"
            onPress={confirmCloseJsonDoc}
            class="h-7"
            testID="json-close-confirm-close"
          >
            <Text class="text-[12px] text-primary-foreground">{pick("关闭", "Close")}</Text>
          </Btn>
          <Btn
            onPress={() => patchDocs({ closeConfirm: null })}
            class="h-7"
            testID="json-close-confirm-cancel"
          >
            <Text class="text-[12px] text-secondary-foreground">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <View class="shrink-0 w-full flex-row flex-wrap items-center gap-1.5 px-3 py-1.5 border-b border-border">
        <Btn
          variant="primary"
          onPress={() => void runFormat()}
          class="h-7 px-3"
          testID="json-format"
        >
          <Text class="text-[12px] text-primary-foreground">{pick("格式化", "Format")}</Text>
        </Btn>
        <Btn
          onPress={runRepair}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-repair"
        >
          <Text class="text-[12px] text-foreground">{pick("修复", "Repair")}</Text>
        </Btn>
        <Btn
          onPress={escapeInput}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-escape"
        >
          <Text class="text-[12px] text-foreground">{pick("转义", "Escape")}</Text>
        </Btn>
        <Btn
          onPress={unescapeInput}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-unescape"
        >
          <Text class="text-[12px] text-foreground">{pick("去转义", "Unescape")}</Text>
        </Btn>
        <Btn
          onPress={expandNested}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-expand-nested"
        >
          <Text class="text-[12px] text-foreground">{pick("展开嵌套", "Expand nested")}</Text>
        </Btn>
        <Btn
          onPress={() => convertTimestamps("to-date")}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-ts-to-date"
        >
          <Text class="text-[12px] text-foreground">{pick("→时间", "→Date")}</Text>
        </Btn>
        <Btn
          onPress={() => convertTimestamps("to-timestamp")}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-ts-to-timestamp"
        >
          <Text class="text-[12px] text-foreground">{pick("→时间戳", "→Timestamp")}</Text>
        </Btn>
        <Btn
          onPress={() => void fillFromClipboard()}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="json-paste"
        >
          <Text class="text-[12px] text-foreground">{pick("粘贴", "Paste")}</Text>
        </Btn>
        <Btn
          onPress={() => {
            minifySig.set(!minifySig());
          }}
          classList={{ "border-primary bg-sidebar-accent": minifySig() }}
          class="h-7 px-2 rounded-[6px] border border-border"
          testID="json-minify"
        >
          <Text class="text-[12px] text-foreground">{pick("压缩", "Minify")}</Text>
        </Btn>
        <Text class="text-[12px] text-muted-foreground">{pick("缩进", "Indent")}</Text>
        <SmallField
          value={indentSig()}
          onChange={(value) => {
            if (/^\d*$/.test(value)) indentSig.set(String(Math.min(8, Number(value || "0"))));
          }}
          class="w-[48px] text-right font-mono"
          testID="json-indent"
        />
        <Btn
          onPress={() => useTabsSig.set(!useTabsSig())}
          classList={{ "border-primary bg-sidebar-accent": useTabsSig() }}
          class="h-7 px-2 rounded-[6px] border border-border"
          testID="json-use-tabs"
        >
          <Text class="text-[12px] text-foreground">Tab</Text>
        </Btn>
        <Text class="text-[12px] text-muted-foreground">{pick("排序", "Sort")}</Text>
        <Select
          items={SORT_OPTIONS}
          value={sortSig()}
          onChange={({ value }) => {
            if (value !== null) sortSig.set(value);
          }}
          offset={4}
          testID="json-sort"
          accessibilityLabel={pick("排序", "Sort")}
          popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[280px]"
          listClass="flex-col"
          itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
          trigger={selectTrigger(sortSig(), SORT_OPTIONS.find((item) => item.value === sortSig())?.title ?? sortSig(), "json-sort")}
        />
        <Text class="text-[12px] text-muted-foreground">{pick("转换为", "Convert")}</Text>
        <Select
          items={CONVERT_OPTIONS}
          value={convertSig()}
          onChange={({ value }) => {
            if (value !== null) convertSig.set(value);
          }}
          offset={4}
          testID="json-convert"
          accessibilityLabel={pick("转换为", "Convert to")}
          popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[280px]"
          listClass="flex-col"
          itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
          trigger={selectTrigger(convertSig(), CONVERT_OPTIONS.find((item) => item.value === convertSig())?.title ?? "—", "json-convert")}
        />
        <View class="flex-1" />
        <Btn
          onPress={() => historyOpenSig.set(!historyOpenSig())}
          classList={{ "border-primary bg-sidebar-accent": historyOpenSig() }}
          class="h-7 px-2 rounded-[6px] border border-border"
          testID="json-history"
        >
          <Icon name="history" size={12} />
          <Text class="text-[12px] text-foreground">{pick("历史", "History")}</Text>
        </Btn>
      </View>
      <If when={errorSig() !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-1 border-b border-border" testID="json-error">
          {errorSig() ?? ""}
        </Text>
      </If>
      <If when={precisionIssues().length > 0}>
        <Text class="shrink-0 text-[12px] text-warning px-3 py-1 border-b border-border" testID="json-precision-warning">
          {`${pick("精度提示", "Precision notice")}: ${precisionIssues().length} ${pick(
            "处大整数/高精度小数格式化后可能丢失精度",
            "large integer/high-precision value(s) may lose precision after formatting",
          )} (${precisionIssues().slice(0, 3).map((issue) => issue.token).join(", ")})`}
        </Text>
      </If>
      <If when={historyOpenSig()}>
        <View class="shrink-0 w-full max-h-[140px] flex-col border-b border-border bg-muted">
          <View class="h-7 shrink-0 flex-row items-center gap-2 px-3">
            <Text class="flex-1 text-[12px] font-medium text-foreground">
              {pick("格式化历史", "Formatting history")}
            </Text>
            <Btn variant="action" onPress={saveHistory} class="h-[22px] px-1.5" testID="json-history-save">
              <Text class="text-[11px] text-muted-foreground">{pick("保存当前", "Save current")}</Text>
            </Btn>
            <Btn variant="action" onPress={clearHistory} class="h-[22px] px-1.5" testID="json-history-clear">
              <Text class="text-[11px] text-muted-foreground">{pick("清空", "Clear")}</Text>
            </Btn>
          </View>
          <Scroll class="flex-1 min-h-0 w-full">
            <View class="w-full flex-col px-2 pb-1">
              <Each of={historySig()} key={(item, index) => `${index}-${item.ts}`}>
                {(item) => (
                  <View
                    class="w-full h-7 flex-row items-center gap-2 px-1 rounded-[6px] hover:bg-accent"
                    onPress={() => {
                      setActiveContent(item().text);
                      historyOpenSig.set(false);
                    }}
                  >
                    <Text class="flex-1 text-[11px] font-mono text-foreground truncate">
                      {item().text.replaceAll("\n", " ")}
                    </Text>
                    <Btn
                      variant="action"
                      onPress={() => {
                        historySig.set(historySig().filter((entry) => entry.ts !== item().ts));
                      }}
                      class="h-[20px] px-1"
                    >
                      <Icon name="x" size={11} />
                    </Btn>
                  </View>
                )}
              </Each>
            </View>
          </Scroll>
        </View>
      </If>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
            <Text class="flex-1 text-[12px] font-medium text-foreground">{pick("输入", "Input")}</Text>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${charCount(inputSig())} ${t("字符")}`}
            </Text>
          </View>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={inputSig()}
              onChange={({ value }) => setActiveContent(value)}
              placeholder={t("粘贴 JSON（或 XML / YAML / TOML / JSON5 / Properties / URL 参数）…")}
              testID="json-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <View
            class="min-h-7 shrink-0 w-full flex-row flex-wrap items-center gap-1 px-2 py-0.5 border-b border-input"
            testID="json-output-toolbar"
          >
            <Each of={["text", "tree", "jsonpath"]} key={(item) => item}>
              {(item) => {
                const current = item();
                const active = () => viewSig() === current;
                return (
                  <Btn
                    onPress={() => viewSig.set(current as "text" | "tree" | "jsonpath")}
                    testID={`json-view-${current}`}
                    classList={{ "bg-sidebar-accent": active() }}
                    class="h-6 px-2 rounded-[6px]"
                  >
                    <Text class={`text-[12px] ${active() ? "font-medium text-foreground" : "text-muted-foreground"}`}>
                      {current === "text" ? pick("文本", "Text") : current === "tree" ? pick("树", "Tree") : "JSONPath"}
                    </Text>
                  </Btn>
                );
              }}
            </Each>
            <View class="flex-1" />
            <If when={viewSig() === "tree"}>
              <Btn
                variant="action"
                onPress={expandTree}
                class="h-[22px] px-1.5"
                testID="json-tree-expand-all"
              >
                <Text class="text-[11px] text-muted-foreground">
                  {pick("展开全部", "Expand all")}
                </Text>
              </Btn>
              <Btn
                variant="action"
                onPress={collapseTree}
                class="h-[22px] px-1.5"
                testID="json-tree-collapse-all"
              >
                <Text class="text-[11px] text-muted-foreground">
                  {pick("折叠全部", "Collapse all")}
                </Text>
              </Btn>
            </If>
            <If when={statsSig() !== null}>
              <Text class="text-[11px] font-mono text-muted-foreground" testID="json-stats">
                {`{${statsSig()?.objects ?? 0}} [${statsSig()?.arrays ?? 0}] k${statsSig()?.keys ?? 0} d${statsSig()?.depth ?? 0}`}
              </Text>
            </If>
            <Btn variant="action" onPress={() => void copyText(output())} class="h-[22px] px-1.5" testID="json-copy">
              <Icon name="copy" size={12} />
            </Btn>
          </View>
          <If when={viewSig() === "text"}>
            <View class="flex-1 min-h-0 w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                readonly
                value={output()}
                placeholder={t("结果会显示在这里")}
                testID="json-output"
                class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
              />
            </View>
          </If>
          <If when={viewSig() === "tree"}>
            <Scroll class="flex-1 min-h-0 w-full">
              <View class="w-full p-2" testID="json-tree">
                <If
                  when={parsed() !== null}
                  else={
                    <Text class="text-[12px] text-muted-foreground">
                      {pick("输入有效 JSON 后显示树视图", "Valid JSON shows the tree view")}
                    </Text>
                  }
                >
                  <JsonNode value={parsed()} path="$" depth={0} />
                </If>
              </View>
            </Scroll>
          </If>
          <If when={viewSig() === "jsonpath"}>
            <View class="flex-1 min-h-0 w-full flex-col gap-2 p-2" testID="json-query-panel">
              <View class="w-full flex-row flex-wrap items-center gap-2">
                <View
                  class="flex-row items-center gap-1 rounded-[8px] border border-border bg-background p-0.5"
                  role="tablist"
                  accessibilityLabel={t("tools.json_formatter.query_engine_aria")}
                >
                  <Each of={["jsonpath", "jmespath"] as const} key={(engine) => engine}>
                    {(engine) => {
                      const current = engine();
                      const active = () => queryEngineSig() === current;
                      const titleKey =
                        current === "jmespath"
                          ? "tools.json_formatter.query_engine_jmespath_title"
                          : "tools.json_formatter.query_engine_jsonpath_title";
                      return (
                        <Btn
                          onPress={() => queryEngineSig.set(current)}
                          testID={`json-engine-${current}`}
                          accessibilityLabel={t(titleKey)}
                          accessibilityState={{ selected: active() }}
                          classList={{ "bg-sidebar-accent": active() }}
                          class="h-6 px-2 rounded-[6px]"
                        >
                          <Text
                            class={`text-[12px] ${
                              active() ? "font-medium text-foreground" : "text-muted-foreground"
                            }`}
                          >
                            {t(
                              current === "jmespath"
                                ? "tools.json_formatter.query_engine_jmespath"
                                : "tools.json_formatter.query_engine_jsonpath",
                            )}
                          </Text>
                        </Btn>
                      );
                    }}
                  </Each>
                </View>
                <SmallField
                  value={querySig()}
                  onChange={querySig.set}
                  placeholder={
                    queryEngineSig() === "jmespath"
                      ? "store.book[?price > `15`].price"
                      : "$.store.book[*].price"
                  }
                  class="flex-1 min-w-[140px] font-mono"
                  testID="json-query-expr"
                />
                <Btn
                  variant="action"
                  onPress={() => void copyText(queryText())}
                  class="h-[22px] px-1.5"
                  accessibilityLabel={pick("复制查询结果", "Copy query result")}
                >
                  <Icon name="copy" size={12} />
                </Btn>
              </View>
              <View class="flex-1 min-h-0 w-full">
                <Input autoCorrect={false}
                  multiline
                  readonly
                  value={queryText()}
                  placeholder={pick("输入查询表达式后显示结果", "Results appear after entering a query")}
                  testID="json-query-result"
                  class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
                />
              </View>
            </View>
          </If>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}
