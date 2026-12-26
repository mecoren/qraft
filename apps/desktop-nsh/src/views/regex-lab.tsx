//! 正则表达式实验室（对齐 Tauri RegexTester 的匹配 / 替换 / 单元测试 / 工具 / 解释）。

import { Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { toastError } from "../state";
import { copyText, registerToolActions } from "../tool-session";
import { Btn, Icon, SearchAnchor, SmallField } from "../ui";
import { ToolHeader } from "../workspace-chrome";
import { QUICK_REFERENCE, type QuickRefToken } from "./regex-quick-ref";
import { QUICK_TEMPLATE_IDS, REGEX_TEMPLATES, type RegexTemplate } from "./regex-templates";

interface Range {
  0?: number;
  1?: number;
}

interface RegexGroupSpan {
  text: string;
  start: number;
  end: number;
}

interface RegexNamedGroup {
  name: string;
  text: string;
  start: number;
  end: number;
}

interface RegexMatch {
  index: number;
  text: string;
  range: [number, number];
  groups: Array<RegexGroupSpan | null>;
  namedGroups: RegexNamedGroup[];
}

interface RegexExplainNode {
  token: string;
  title: string;
  description: string;
  span: [number, number];
  children: RegexExplainNode[];
  quantifiable: boolean;
}

interface RegexLiveOutput {
  ok: boolean;
  compileError: { column: number; title: string; message: string } | null;
  matches: RegexMatch[];
  matchCount: number;
  truncatedText: boolean;
  matchesTruncated: boolean;
  substitutionResult: string | null;
  explain: RegexExplainNode[];
  groups: Array<{ index: number; name: string }>;
  durationMs: number;
}

interface RegexTestResult {
  description: string;
  passed: boolean;
  reason: string;
}

interface RegexTestsOutput {
  ok: boolean;
  compileError: { column: number; title: string; message: string } | null;
  results: RegexTestResult[];
  passed: number;
  failed: number;
}

interface CodegenOutput {
  language: string;
  code: string;
}

interface RegexDebugStep {
  step?: number;
  kind?: string;
  position?: number;
  detail?: string;
  [key: string]: unknown;
}

interface RegexDebugOutput {
  ok?: boolean;
  error?: string | null;
  steps?: RegexDebugStep[];
  [key: string]: unknown;
}

interface TestCase {
  description: string;
  text: string;
  shouldMatch: boolean;
  expectedMatch?: string | null;
  expectedGroups?: Array<string | null>;
}

const FLAGS: Array<{ flag: string; label: string }> = [
  { flag: "g", label: "global" },
  { flag: "i", label: "ignore case" },
  { flag: "m", label: "multiline" },
  { flag: "s", label: "dotall" },
  { flag: "x", label: "extended" },
  { flag: "U", label: "ungreedy" },
  { flag: "u", label: "unicode" },
  { flag: "y", label: "sticky" },
  { flag: "R", label: "CRLF" },
];

const TEMPLATES = REGEX_TEMPLATES;
const QUICK_TEMPLATES: RegexTemplate[] = QUICK_TEMPLATE_IDS.map((id) =>
  REGEX_TEMPLATES.find((item) => item.id === id),
).filter((item): item is RegexTemplate => item !== undefined);
const templateOpenSig = signal(false);
const templateQuerySig = signal("");
const quickRefOpenSig = signal(false);
const quickRefQuerySig = signal("");
const quickRefCollapsedSig = signal<Record<string, boolean>>({});
const testsClearConfirmSig = signal(false);

/** 按语法 / 本地化说明过滤快速参考；空查询返回全部分类。 */
function filteredQuickReference(): Array<{ id: string; tokens: QuickRefToken[] }> {
  const query = quickRefQuerySig().trim().toLowerCase();
  if (!query) return QUICK_REFERENCE;
  return QUICK_REFERENCE.map((category) => ({
    ...category,
    tokens: category.tokens.filter(
      (token) =>
        token.syntax.toLowerCase().includes(query) ||
        t(`tools.regex_tester.qr_${token.qrKey}`).toLowerCase().includes(query),
    ),
  })).filter((category) => category.tokens.length > 0);
}

/** 按名称 / 表达式 / 分类过滤模板（「更多模板」面板使用）。 */
function filteredTemplates(): RegexTemplate[] {
  const query = templateQuerySig().trim().toLowerCase();
  if (!query) return REGEX_TEMPLATES;
  return REGEX_TEMPLATES.filter((item) =>
    `${item.zh} ${item.en} ${item.pattern} ${item.flags} ${item.category}`
      .toLowerCase()
      .includes(query),
  );
}

const LANGUAGES: Array<{ value: string; title: string }> = [
  { value: "rust", title: "Rust" },
  { value: "javascript", title: "JavaScript" },
  { value: "python", title: "Python" },
  { value: "java", title: "Java" },
  { value: "csharp", title: "C#" },
  { value: "go", title: "Go" },
];

const MODES: Array<{ id: string; label: string }> = [
  { id: "match", label: "match" },
  { id: "substitution", label: "substitution" },
  { id: "tests", label: "tests" },
  { id: "tools", label: "tools" },
  { id: "explain", label: "explain" },
];

const patternSig = signal("(?P<year>\\d{4})-(?P<month>\\d{2})-(?P<day>\\d{2})");
const flagsSig = signal("g");
const testTextSig = signal("Date: 2026-12-18\nAnother: 2025-01-02");
const substitutionSig = signal("$year-$month-$day");
const modeSig = signal("match");
const liveOutSig = signal<RegexLiveOutput | null>(null);
const liveErrorSig = signal<string | null>(null);
const codeLangSig = signal("rust");
const codeOutSig = signal<CodegenOutput | null>(null);
const testsCasesSig = signal<TestCase[]>([
  { description: "valid date", text: "2026-12-18", shouldMatch: true },
  { description: "invalid month", text: "2026-13-40", shouldMatch: false },
]);
const testsOutSig = signal<RegexTestsOutput | null>(null);
const debugOutSig = signal<RegexDebugOutput | null>(null);
const seqRef = { value: 0 };
const codeSeq = { value: 0 };

function activeFlags(list: string[], flag: string): boolean {
  return list.includes(flag);
}

function flagsString(): string {
  return flagsSig();
}

function toggleFlag(flag: string): void {
  const current = flagsSig();
  const next = current.includes(flag)
    ? current.replace(flag, "")
    : `${current}${flag}`;
  flagsSig.set(next);
  void runLive();
}

async function runLive(): Promise<void> {
  const seq = ++seqRef.value;
  try {
    const output = await api.request<RegexLiveOutput>("regex.live", {
      pattern: patternSig(),
      flags: flagsString(),
      testText: testTextSig(),
      substitution: modeSig() === "substitution" ? substitutionSig() : "",
    });
    if (seq !== seqRef.value) return;
    liveOutSig.set(output);
    liveErrorSig.set(null);
  } catch (error) {
    if (seq !== seqRef.value) return;
    liveOutSig.set(null);
    liveErrorSig.set(error instanceof Error ? error.message : String(error));
  }
}

async function runCodegen(): Promise<void> {
  const seq = ++codeSeq.value;
  try {
    const output = await api.request<CodegenOutput>("regex.codegen", {
      language: codeLangSig(),
      pattern: patternSig(),
      flags: flagsString(),
      substitution: substitutionSig(),
    });
    if (seq !== codeSeq.value) return;
    codeOutSig.set(output);
  } catch {
    codeOutSig.set(null);
  }
}

async function runTests(): Promise<void> {
  try {
    const output = await api.request<RegexTestsOutput>("regex.tests", {
      pattern: patternSig(),
      flags: flagsString(),
      cases: testsCasesSig(),
    });
    testsOutSig.set(output);
  } catch (error) {
    testsOutSig.set(null);
    toastError(error);
  }
}

async function runDebug(): Promise<void> {
  try {
    const output = await api.request<RegexDebugOutput>("regex.debug", {
      pattern: patternSig(),
      flags: flagsString(),
      text: testTextSig(),
    });
    debugOutSig.set(output);
  } catch {
    debugOutSig.set(null);
  }
}

function applyTemplate(id: string): void {
  const template = TEMPLATES.find((item) => item.id === id);
  if (!template) return;
  patternSig.set(template.pattern);
  flagsSig.set(template.flags);
  testTextSig.set(template.sample);
  templateOpenSig.set(false);
  void runLive();
}

/** 把快速参考 token 追加到表达式末尾并立即重算。 */
function applyQuickRef(token: QuickRefToken): void {
  patternSig.set(`${patternSig()}${token.syntax}`);
  void runLive();
}

/** 局部更新单个测试用例（描述 / 文本 / 期望匹配）。 */
function updateTestCase(index: number, patch: Partial<TestCase>): void {
  testsCasesSig.set(
    testsCasesSig().map((item, idx) => (idx === index ? { ...item, ...patch } : item)),
  );
}

/** 递归解释树节点：token 行 + 子节点缩进展开（分组/量词嵌套）。 */
function ExplainNodeView(props: { node: RegexExplainNode; depth: number }) {
  return (
    <View class="w-full flex-col">
      <View class="w-full flex-row items-start gap-2 px-2 py-1.5 rounded-[6px] hover:bg-accent">
        <Text class="w-[120px] shrink-0 text-[11px] font-mono text-accent-ink truncate">
          {props.node.token}
        </Text>
        <View class="flex-1 min-w-0 flex-col gap-0.5">
          <Text class="text-[12px] font-medium text-foreground">{props.node.title}</Text>
          <Text class="text-[12px] text-muted-foreground">{props.node.description}</Text>
        </View>
      </View>
      <If when={(props.node.children?.length ?? 0) > 0}>
        <View class="w-full flex-col" style={{ paddingLeft: 14 }}>
          <Each
            of={props.node.children ?? []}
            key={(child) => `${child.span[0]}-${child.token}`}
          >
            {(child) => <ExplainNodeView node={child()} depth={props.depth + 1} />}
          </Each>
        </View>
      </If>
    </View>
  );
}

export function RegexLabView(props: { entry: api.CatalogEntry }) {
  effect(() =>
    registerToolActions("regex_tester", {
      execute: () => void runLive(),
      clearInput: () => {
        testTextSig.set("");
        liveOutSig.set(null);
        liveErrorSig.set(null);
      },
      copyOutput: () => {
        const out = liveOutSig();
        if (out) {
          const text = out.matches.map((item) => item.text).join("\n");
          if (text) void copyText(text);
        }
      },
    }),
  );
  effect(() => {
    patternSig();
    flagsSig();
    testTextSig();
    substitutionSig();
    modeSig();
    const timer = setTimeout(() => void runLive(), 220);
    return () => clearTimeout(timer);
  });
  effect(() => {
    patternSig();
    flagsSig();
    substitutionSig();
    codeLangSig();
    const timer = setTimeout(() => void runCodegen(), 220);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const timer = setTimeout(() => {
      void api
        .request<Record<string, unknown> | null>("prefs.load_tool", {
          key: "regex_tester_session_v1",
        })
        .then((saved) => {
          if (!saved || typeof saved !== "object") return;
          if (typeof saved.pattern === "string") patternSig.set(saved.pattern);
          if (typeof saved.flags === "string") flagsSig.set(saved.flags);
          if (typeof saved.testText === "string") testTextSig.set(saved.testText);
          if (typeof saved.substitution === "string") substitutionSig.set(saved.substitution);
          if (Array.isArray(saved.cases)) testsCasesSig.set(saved.cases as TestCase[]);
        })
        .catch(() => {});
    }, 0);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const payload = {
      pattern: patternSig(),
      flags: flagsSig(),
      testText: testTextSig(),
      substitution: substitutionSig(),
      cases: testsCasesSig(),
    };
    const timer = setTimeout(() => {
      void api
        .request("prefs.save_tool", { key: "regex_tester_session_v1", value: payload })
        .catch(() => {});
    }, 500);
    return () => clearTimeout(timer);
  });
  const output = () => liveOutSig();
  const error = () => liveErrorSig();
  const matches = () => output()?.matches ?? [];
  const totalMatches = () => output()?.matchCount ?? 0;
  const mode = () => modeSig();
  const runButton = () => {
    void runLive();
    if (mode() === "tests") void runTests();
    if (mode() === "tools") {
      void runCodegen();
      void runDebug();
    }
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="min-h-10 shrink-0 w-full flex-row flex-wrap items-center gap-2 px-3 py-1 border-b border-border">
        <Btn variant="primary" onPress={runButton} class="h-7 px-3" testID="regex-run">
          <Icon name="play" size={14} color="primary-foreground" />
          <Text class="text-[12px] text-primary-foreground">{pick("执行", "Run")}</Text>
        </Btn>
        <Text class="text-[12px] text-muted-foreground">
          {error()
            ? `${t("错误")}: ${error()}`
            : output()
              ? `${totalMatches()} ${pick("处匹配", "matches")} · ${output()?.durationMs ?? 0} ms${
                  output()?.matchesTruncated ? pick(" · 结果已截断", " · truncated") : ""
                }`
              : t("就绪")}
        </Text>
        <View class="flex-1" />
        <Btn
          onPress={() => quickRefOpenSig.set(!quickRefOpenSig())}
          classList={{
            "bg-sidebar-accent border-primary": quickRefOpenSig(),
            "border-border": !quickRefOpenSig(),
          }}
          class="h-6 px-2 rounded-[6px] border hover:bg-accent"
          testID="regex-quickref-toggle"
        >
          <Text class="text-[11px] text-ink-2">{t("tools.regex_tester.quick_reference")}</Text>
        </Btn>
        <Btn
          onPress={() => templateOpenSig.set(!templateOpenSig())}
          classList={{
            "bg-sidebar-accent border-primary": templateOpenSig(),
            "border-border": !templateOpenSig(),
          }}
          class="h-6 px-2 rounded-[6px] border hover:bg-accent"
          testID="regex-templates-more"
        >
          <Text class="text-[11px] text-ink-2">
            {`${pick("模板", "Templates")} (${TEMPLATES.length})`}
          </Text>
        </Btn>
        <Each of={QUICK_TEMPLATES} key={(template) => template.id}>
          {(template) => (
            <Btn
              onPress={() => applyTemplate(template().id)}
              class="h-6 px-1.5 rounded-[6px] border border-border hover:bg-accent"
              testID={`regex-template-${template().id}`}
            >
              <Text class="text-[11px] text-ink-2">{pick(template().zh, template().en)}</Text>
            </Btn>
          )}
        </Each>
      </View>
      <If when={templateOpenSig()}>
        <View
          class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border bg-muted"
          testID="regex-templates-panel"
        >
          <View class="w-full flex-row items-center gap-2">
            <SmallField
              value={templateQuerySig()}
              onChange={templateQuerySig.set}
              placeholder={pick("搜索模板…", "Search templates…")}
              class="flex-1"
              testID="regex-template-search"
            />
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${filteredTemplates().length}/${TEMPLATES.length}`}
            </Text>
            <Btn
              variant="action"
              onPress={() => templateOpenSig.set(false)}
              class="h-[22px] px-1.5"
              testID="regex-templates-close"
            >
              <Icon name="x" size={11} />
            </Btn>
          </View>
          <Scroll class="max-h-[150px] w-full" wheelMomentum>
            <View class="w-full flex-col gap-1">
              <If
                when={filteredTemplates().length > 0}
                else={
                  <Text class="text-[12px] text-muted-foreground px-1 py-2">
                    {pick("没有匹配的模板。", "No matching templates.")}
                  </Text>
                }
              >
                <Each of={filteredTemplates()} key={(template) => template.id}>
                  {(template) => (
                    <View
                      class="w-full flex-row items-center gap-2 px-2 py-1 rounded-[6px] hover:bg-accent"
                      onPress={() => applyTemplate(template().id)}
                      testID={`regex-template-item-${template().id}`}
                      accessibilityLabel={pick(template().zh, template().en)}
                    >
                      <Text class="w-[170px] shrink-0 text-[12px] text-foreground truncate">
                        {pick(template().zh, template().en)}
                      </Text>
                      <Text class="flex-1 min-w-0 text-[11px] font-mono text-muted-foreground truncate">
                        {template().pattern}
                      </Text>
                      <Text class="shrink-0 text-[11px] font-mono text-ink-3">{template().flags}</Text>
                    </View>
                  )}
                </Each>
              </If>
            </View>
          </Scroll>
        </View>
      </If>
      <If when={quickRefOpenSig()}>
        <View
          class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border bg-muted"
          testID="regex-quickref-panel"
        >
          <View class="w-full flex-row items-center gap-2">
            <SmallField
              value={quickRefQuerySig()}
              onChange={quickRefQuerySig.set}
              placeholder={t("tools.regex_tester.quick_reference_search")}
              class="flex-1"
              testID="regex-quickref-search"
            />
            <Btn
              variant="action"
              onPress={() => quickRefOpenSig.set(false)}
              class="h-[22px] px-1.5"
              testID="regex-quickref-close"
            >
              <Icon name="x" size={11} />
            </Btn>
          </View>
          <Scroll class="max-h-[180px] w-full" wheelMomentum>
            <View class="w-full flex-col gap-2">
              <If
                when={filteredQuickReference().length > 0}
                else={
                  <Text class="text-[12px] text-muted-foreground px-1 py-2">
                    {t("tools.regex_tester.quick_reference_empty")}
                  </Text>
                }
              >
                <Each of={filteredQuickReference()} key={(category) => category.id}>
                  {(category) => {
                    const current = category();
                    const collapsed = () =>
                      quickRefQuerySig().trim() === "" &&
                      quickRefCollapsedSig()[current.id] === true;
                    return (
                      <View class="w-full flex-col gap-1">
                        <View
                          class="w-full flex-row items-center gap-1 px-1 py-0.5 rounded-[5px] hover:bg-accent"
                          onPress={() =>
                            quickRefCollapsedSig.set({
                              ...quickRefCollapsedSig(),
                              [current.id]: !quickRefCollapsedSig()[current.id],
                            })
                          }
                          testID={`regex-quickref-category-${current.id}`}
                        >
                          <Icon name={collapsed() ? "chevron-right" : "chevron-down"} size={11} />
                          <Text class="text-[12px] font-medium text-foreground">
                            {t(`tools.regex_tester.ref_${current.id}`)}
                          </Text>
                        </View>
                        <If when={!collapsed()}>
                          <View class="w-full flex-row flex-wrap gap-1">
                            <Each of={current.tokens} key={(token) => token.qrKey}>
                              {(token) => {
                                const item = token();
                                return (
                                  <Btn
                                    onPress={() => applyQuickRef(item)}
                                    class="h-6 px-1.5 rounded-[6px] border border-border bg-card hover:bg-accent"
                                    testID={`regex-quickref-token-${current.id}-${item.qrKey}`}
                                    accessibilityLabel={`${item.syntax} ${t(`tools.regex_tester.qr_${item.qrKey}`)}`}
                                  >
                                    <Text class="text-[11px] font-mono text-foreground">
                                      {item.syntax}
                                    </Text>
                                    <Text class="text-[11px] text-muted-foreground max-w-[150px] truncate">
                                      {t(`tools.regex_tester.qr_${item.qrKey}`)}
                                    </Text>
                                  </Btn>
                                );
                              }}
                            </Each>
                          </View>
                        </If>
                      </View>
                    );
                  }}
                </Each>
              </If>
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
        <ResizablePanel minSize={220} class="min-w-0 min-h-0 flex-col border-r border-border">
          <SearchAnchor
            anchor="regex_tester:config"
            class="shrink-0 w-full flex-col gap-2 p-2 border-b border-border"
          >
            <View class="w-full flex-row items-center gap-2">
              <Text class="text-[12px] text-muted-foreground">{pick("表达式", "Pattern")}</Text>
              <SmallField
                value={patternSig()}
                onChange={(value) => {
                  patternSig.set(value);
                }}
                placeholder="\\d+"
                class="flex-1 min-w-0 font-mono"
                testID="regex-pattern"
              />
              <Btn
                variant="action"
                onPress={() => void runLive()}
                class="h-7 px-1.5"
                testID="regex-apply"
              >
                <Icon name="play" size={12} />
              </Btn>
            </View>
            <View class="w-full flex-row flex-wrap items-center gap-1">
              <Each of={FLAGS} key={(item) => item.flag}>
                {(item) => {
                  const current = item();
                  const active = () => flagsString().includes(current.flag);
                  return (
                    <Btn
                      onPress={() => toggleFlag(current.flag)}
                      testID={`regex-flag-${current.flag}`}
                      classList={{
                        "border-primary bg-sidebar-accent": active(),
                        "border-border": !active(),
                      }}
                      class="h-6 px-2 rounded-[6px] border"
                    >
                      <Text
                        class={`text-[11px] font-mono ${active() ? "font-medium text-foreground" : "text-muted-foreground"}`}
                      >
                        {current.flag}
                      </Text>
                    </Btn>
                  );
                }}
              </Each>
            </View>
            <If when={output()?.compileError !== null && output() !== null}>
              <Text class="text-[12px] text-destructive" testID="regex-error">
                {`${output()?.compileError?.title ?? ""} (col ${output()?.compileError?.column ?? 0}): ${output()?.compileError?.message ?? ""}`}
              </Text>
            </If>
          </SearchAnchor>
          <View class="flex-1 min-h-0 w-full p-2">
            <SearchAnchor anchor="regex_tester:input" class="flex-1 min-h-0 w-full flex-col">
              <Input autoCorrect={false}
                multiline
                value={testTextSig()}
                onChange={({ value }) => testTextSig.set(value)}
                onSubmit={() => void runLive()}
                placeholder={pick("输入要测试的文本…", "Test text…")}
                testID="regex-text"
                class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
              />
            </SearchAnchor>
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <SearchAnchor
            anchor="regex_tester:output"
            class="flex-1 min-h-0 min-w-0 flex-col"
          >
          <View class="h-8 shrink-0 w-full flex-row items-center gap-1 px-2 border-b border-border">
            <Each of={MODES} key={(item) => item.id}>
              {(item) => {
                const current = item();
                const active = () => mode() === current.id;
                return (
                  <Btn
                    onPress={() => modeSig.set(current.id)}
                    testID={`regex-mode-${current.id}`}
                    classList={{
                      "bg-sidebar-accent": active(),
                    }}
                    class="h-6 px-2 rounded-[6px]"
                  >
                    <Text
                      class={`text-[12px] ${active() ? "font-medium text-foreground" : "text-muted-foreground"}`}
                    >
                      {pick(
                        current.id === "match"
                          ? "匹配"
                          : current.id === "substitution"
                            ? "替换"
                            : current.id === "tests"
                              ? "测试"
                              : current.id === "tools"
                                ? "工具"
                                : "解释",
                        current.id,
                      )}
                    </Text>
                  </Btn>
                );
              }}
            </Each>
            <View class="flex-1" />
            <Btn
              variant="action"
              onPress={() =>
                void copyText(
                  mode() === "substitution"
                    ? output()?.substitutionResult ?? ""
                    : matches().map((m) => m.text).join("\n"),
                )
              }
              class="h-6 px-1.5"
            >
              <Icon name="copy" size={12} />
            </Btn>
          </View>
          <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
            <View class="w-full flex-col gap-1 p-2">
              <If when={mode() === "match"}>
                <If
                  when={matches().length > 0}
                  else={
                    <Text class="text-[12px] text-muted-foreground px-1 py-2">
                      {pick("没有匹配项", "No matches")}
                    </Text>
                  }
                >
                  <Each of={matches()} key={(match) => `${match.index}-${match.range[0]}`}>
                    {(match) => {
                      const current = match();
                      return (
                        <View class="w-full flex-col gap-0.5 px-2 py-1.5 rounded-[6px] border border-border bg-background">
                          <View class="w-full flex-row items-center gap-2">
                            <Text class="text-[11px] font-mono text-muted-foreground">
                              {`#${current.index} · ${current.range[0]}..${current.range[1]}`}
                            </Text>
                            <Text class="flex-1 text-[12px] font-mono text-foreground truncate">
                              {current.text}
                            </Text>
                            <Btn
                              variant="action"
                              onPress={() => void copyText(current.text)}
                              class="h-5 px-1"
                            >
                              <Icon name="copy" size={11} />
                            </Btn>
                          </View>
                          <If when={current.groups.length > 0}>
                            <View class="w-full flex-row flex-wrap gap-x-3 gap-y-0.5">
                              <Each of={current.groups} key={(group, index) => `${index}-${group?.start ?? -1}`}>
                                {(group, index) => (
                                  <Text class="text-[11px] font-mono text-muted-foreground">
                                    {`$${index() + 1} = ${group() ? `${group()?.text} @${group()?.start}` : "∅"}`}
                                  </Text>
                                )}
                              </Each>
                            </View>
                          </If>
                          <If when={current.namedGroups.length > 0}>
                            <View
                              class="w-full flex-row flex-wrap gap-x-3 gap-y-0.5"
                              testID={`regex-named-groups-${current.index}`}
                            >
                              <Each of={current.namedGroups} key={(group) => `${group.name}-${group.start}`}>
                                {(group) => (
                                  <Text class="text-[11px] font-mono text-accent-ink">
                                    {`${group().name} = ${group().text} @${group().start}`}
                                  </Text>
                                )}
                              </Each>
                            </View>
                          </If>
                        </View>
                      );
                    }}
                  </Each>
                </If>
              </If>
              <If when={mode() === "substitution"}>
                <View class="w-full flex-col gap-2">
                  <SmallField
                    value={substitutionSig()}
                    onChange={(value) => substitutionSig.set(value)}
                    placeholder={pick("替换模板，支持 $1 / ${name}", "Replacement template ($1 / ${name})")}
                    class="w-full font-mono"
                    testID="regex-substitution"
                  />
                  <Text
                    class="text-[12px] font-mono text-foreground"
                    testID="regex-substitution-result"
                  >
                    {output()?.substitutionResult ?? ""}
                  </Text>
                </View>
              </If>
              <If when={mode() === "tests"}>
                <View class="w-full flex-col gap-2">
                  <View class="w-full flex-row flex-wrap items-center gap-2">
                    <Btn variant="primary" onPress={() => void runTests()} class="h-7" testID="regex-tests-run">
                      <Text class="text-[12px] text-primary-foreground">
                        {pick("运行测试", "Run tests")}
                      </Text>
                    </Btn>
                    <Btn
                      onPress={() => {
                        const next = [
                          ...testsCasesSig(),
                          {
                            description: "case",
                            text: testTextSig(),
                            shouldMatch: (output()?.matchCount ?? 0) > 0,
                          },
                        ];
                        testsCasesSig.set(next);
                      }}
                      class="h-7"
                      testID="regex-tests-add"
                    >
                      <Icon name="plus" size={12} />
                      <Text class="text-[12px] text-foreground">
                        {pick("添加当前用例", "Add current case")}
                      </Text>
                    </Btn>
                    <If when={testsCasesSig().length > 0}>
                      <Btn
                        variant="action"
                        onPress={() => testsClearConfirmSig.set(true)}
                        class="h-7"
                        testID="regex-tests-clear"
                      >
                        <Icon name="trash" size={12} />
                        <Text class="text-[12px] text-destructive">
                          {pick("清空用例", "Clear cases")}
                        </Text>
                      </Btn>
                    </If>
                    <If when={testsOutSig() !== null}>
                      <Text class="text-[12px] text-muted-foreground" testID="regex-tests-summary">
                        {`${testsOutSig()?.passed ?? 0} ✓ / ${testsOutSig()?.failed ?? 0} ✗`}
                      </Text>
                    </If>
                  </View>
                  <If when={testsClearConfirmSig()}>
                    <View
                      class="w-full flex-row items-center gap-2 px-2 py-1.5 rounded-[6px] border border-border bg-background"
                      testID="regex-tests-clear-confirm"
                    >
                      <Text class="flex-1 text-[12px] text-foreground">
                        {pick("确认清空全部测试用例？", "Clear all test cases?")}
                      </Text>
                      <Btn
                        variant="action"
                        onPress={() => testsClearConfirmSig.set(false)}
                        class="h-6 px-2"
                        testID="regex-tests-clear-cancel"
                      >
                        <Text class="text-[12px] text-foreground">{pick("取消", "Cancel")}</Text>
                      </Btn>
                      <Btn
                        variant="danger"
                        onPress={() => {
                          testsCasesSig.set([]);
                          testsOutSig.set(null);
                          testsClearConfirmSig.set(false);
                        }}
                        class="h-6 px-2"
                        testID="regex-tests-clear-ok"
                      >
                        <Text class="text-[12px] text-destructive">{pick("清空", "Clear")}</Text>
                      </Btn>
                    </View>
                  </If>
                  <If when={testsCasesSig().length === 0}>
                    <Text class="text-[12px] text-muted-foreground px-1 py-2" testID="regex-tests-empty">
                      {pick(
                        "还没有测试用例，点击「添加当前用例」开始。",
                        "No test cases yet. Add the current case to begin.",
                      )}
                    </Text>
                  </If>
                  <Each of={testsCasesSig()} key={(_, index) => `case-${index}`}>
                    {(item, index) => {
                      const current = item();
                      const result = () => testsOutSig()?.results[index()];
                      return (
                        <View class="w-full flex-col gap-1.5 px-2 py-1.5 rounded-[6px] border border-border">
                          <View class="w-full flex-row items-center gap-2">
                            <SmallField
                              value={current.description}
                              onChange={(value) => updateTestCase(index(), { description: value })}
                              placeholder={pick("用例描述", "Case description")}
                              class="flex-1 min-w-0"
                              testID={`regex-case-desc-${index()}`}
                            />
                            <Btn
                              variant="action"
                              onPress={() =>
                                updateTestCase(index(), { shouldMatch: !current.shouldMatch })
                              }
                              accessibilityState={{ selected: current.shouldMatch }}
                              testID={`regex-case-match-${index()}`}
                              classList={{
                                "border-primary bg-sidebar-accent": current.shouldMatch,
                                "border-border": !current.shouldMatch,
                              }}
                              class="h-7 px-2 rounded-[6px] border"
                            >
                              <Text
                                class={`text-[11px] ${
                                  current.shouldMatch
                                    ? "font-medium text-foreground"
                                    : "text-muted-foreground"
                                }`}
                              >
                                {current.shouldMatch
                                  ? pick("应匹配", "match")
                                  : pick("不匹配", "no match")}
                              </Text>
                            </Btn>
                            <If when={result() !== undefined}>
                              <Text
                                class={`text-[11px] ${
                                  result()?.passed ? "text-success" : "text-destructive"
                                }`}
                                testID={`regex-case-result-${index()}`}
                              >
                                {result()?.passed ? "✓" : `✗ ${result()?.reason ?? ""}`}
                              </Text>
                            </If>
                            <Btn
                              variant="action"
                              onPress={() =>
                                testsCasesSig.set(testsCasesSig().filter((_, idx) => idx !== index()))
                              }
                              class="h-6 px-1"
                              accessibilityLabel={pick("删除用例", "Remove case")}
                              testID={`regex-case-remove-${index()}`}
                            >
                              <Icon name="x" size={11} />
                            </Btn>
                          </View>
                          <Input autoCorrect={false}
                            multiline
                            value={current.text}
                            onChange={({ value }) => updateTestCase(index(), { text: value })}
                            placeholder={pick("测试文本", "Test text")}
                            testID={`regex-case-text-${index()}`}
                            class="w-full h-[48px] p-1.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground"
                          />
                        </View>
                      );
                    }}
                  </Each>
                </View>
              </If>
              <If when={mode() === "tools"}>
                <View class="w-full flex-col gap-2">
                  <View class="w-full flex-row items-center gap-2">
                    <Text class="text-[12px] text-muted-foreground">{pick("语言", "Language")}</Text>
                    <Each of={LANGUAGES} key={(language) => language.value}>
                      {(language) => {
                        const current = language();
                        const active = () => codeLangSig() === current.value;
                        return (
                          <Btn
                            onPress={() => {
                              codeLangSig.set(current.value);
                              void runCodegen();
                            }}
                            classList={{
                              "bg-sidebar-accent border-card-hover-border": active(),
                              "border-border": !active(),
                            }}
                            class="h-6 px-2 rounded-[6px] border"
                          >
                            <Text class="text-[11px] text-foreground">{current.title}</Text>
                          </Btn>
                        );
                      }}
                    </Each>
                    <View class="flex-1" />
                    <Btn variant="action" onPress={() => void runDebug()} class="h-6 px-2" testID="regex-debug">
                      <Text class="text-[12px] text-foreground">{pick("调试回放", "Debug")}</Text>
                    </Btn>
                  </View>
                  <View class="w-full flex-col rounded-[8px] border border-border bg-background p-2">
                    <Text class="text-[12px] font-mono text-foreground" testID="regex-codegen">
                      {codeOutSig()?.code ?? ""}
                    </Text>
                  </View>
                  <If when={debugOutSig() !== null}>
                    <View class="w-full flex-col gap-1">
                      <Text class="text-[12px] font-medium text-foreground">
                        {pick("调试步骤", "Debug steps")}
                      </Text>
                      <Each of={debugOutSig()?.steps ?? []} key={(step, index) => `${index}-${String(step?.position ?? "")}`}>
                        {(step, index) => (
                          <Text class="text-[11px] font-mono text-muted-foreground">
                            {`${index() + 1}. ${JSON.stringify(step())}`}
                          </Text>
                        )}
                      </Each>
                    </View>
                  </If>
                </View>
              </If>
              <If when={mode() === "explain"}>
                <If
                  when={(output()?.explain ?? []).length > 0}
                  else={
                    <Text class="text-[12px] text-muted-foreground px-1 py-2">
                      {pick("输入表达式查看逐 token 解释", "Enter a pattern to see the explanation")}
                    </Text>
                  }
                >
                  <Each of={output()?.explain ?? []} key={(node) => `${node.span[0]}-${node.token}`}>
                    {(node) => <ExplainNodeView node={node()} depth={0} />}
                  </Each>
                </If>
              </If>
            </View>
          </Scroll>
          </SearchAnchor>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/** 阻止未使用告警：Range 占位类型保留给文档/未来扩展。 */
export type { Range };
