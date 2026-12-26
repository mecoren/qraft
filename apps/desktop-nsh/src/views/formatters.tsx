//! 格式化与校验专用视图：XML / YAML / TOML / SQL 格式化器与 XML / XSD 测试器。
//! 实时自动运行（320ms 防抖）、配置栏微标签、双栏输入输出、统计与错误行定位。

import { Scroll, Text, View, type JSX } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import {
  clearInput,
  copyOutput,
  copyText,
  fillSample,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
} from "../tool-session";
import { Btn, Icon } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";
import {
  ChoiceSelect,
  ConfigLine,
  Flag,
  Seg,
  errorLocation,
  lineCount,
  useHandoffTool,
  utf8Bytes,
} from "./shared";

const INPUT_CLASS =
  "w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary";

/** 实时格式化器共用工作台：配置区 + 输入 / 输出双栏 + 错误条 + 统计。 */
function FormatterWorkbench(props: {
  id: string;
  entry: api.CatalogEntry;
  prefix: string;
  placeholder: string;
  input: string;
  output: string;
  error: string;
  errorLoc: string;
  stats: string;
  config?: JSX.Element;
}) {
  const session = () => sessionOf(props.id);
  const lines = () => `${lineCount(props.output)} ${pick("行", "lines")} · ${utf8Bytes(props.output)} B`;
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        {props.config}
        <View class="w-full flex-row items-center gap-2">
          <Btn
            variant="ghost"
            onPress={() => fillSample(props.id)}
            class="h-7 px-2"
            testID={`${props.prefix}-sample`}
          >
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn
            variant="ghost"
            onPress={() => clearInput(props.id)}
            class="h-7 px-2"
            testID={`${props.prefix}-clear`}
          >
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
          <View class="flex-1" />
          <Text class="text-[12px] font-mono text-muted-foreground">
            {session().running
              ? pick("运行中…", "Running…")
              : `${pick("自动运行", "Auto")} · ${session().elapsedMs.toFixed(1)} ms`}
          </Text>
        </View>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={pick("输入", "Input")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${lineCount(props.input)} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={props.input}
              onChange={({ value }) => setInput(props.id, value)}
              placeholder={props.placeholder}
              testID={`${props.prefix}-input`}
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("格式化结果", "Formatted output")}>
            <If when={props.stats !== ""}>
              <Text
                class="text-[11px] font-mono text-muted-foreground"
                testID={`${props.prefix}-stats`}
              >
                {props.stats}
              </Text>
            </If>
            <SendToMenu id={props.id} text={() => sessionOf(props.id).output} />
            <Btn
              variant="action"
              onPress={() => void copyOutput(props.id)}
              class="h-[22px] px-1.5"
              testID={`${props.prefix}-copy`}
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={props.error !== ""}>
            <View
              class="shrink-0 w-full flex-row items-center gap-2 px-3 py-1.5 border-b border-border"
              testID={`${props.prefix}-error`}
            >
              <Text class="flex-1 min-w-0 text-[12px] text-destructive">
                {`${t("错误")}: ${props.error}`}
              </Text>
              <If when={props.errorLoc !== ""}>
                <Text
                  class="text-[11px] font-mono text-destructive"
                  testID={`${props.prefix}-error-loc`}
                >
                  {props.errorLoc}
                </Text>
              </If>
            </View>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={props.error !== "" ? "" : props.output}
              placeholder={pick("结果会显示在这里", "Output appears here")}
              testID={`${props.prefix}-output`}
              class={INPUT_CLASS}
            />
          </View>
          <View class="h-6 shrink-0 w-full flex-row items-center justify-end gap-2 px-2 border-t border-input">
            <Text class="text-[11px] font-mono text-muted-foreground">{lines()}</Text>
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- XML 格式化 ------------------------------- */

export function XmlFormatterView(props: { entry: api.CatalogEntry }) {
  const id = "xml_formatter";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  return (
    <FormatterWorkbench
      id={id}
      entry={props.entry}
      prefix="xmlfmt"
      placeholder={pick("粘贴 XML 文档…", "Paste an XML document…")}
      input={session().input}
      output={session().output}
      error={session().error ?? ""}
      errorLoc={errorLocation(session().error)}
      stats=""
      config={
        <View class="w-full flex-col gap-2">
          <ConfigLine label={pick("缩进", "Indent")}>
            <Seg
              value={params().indent ?? "two"}
              options={[
                { value: "two", label: pick("2 空格", "2 spaces") },
                { value: "four", label: pick("4 空格", "4 spaces") },
                { value: "tab", label: "Tab" },
                { value: "minify", label: pick("压缩", "Minify") },
              ]}
              onChange={(value) => setParam(id, "indent", value)}
              testIDPrefix="xmlfmt-indent"
            />
          </ConfigLine>
          <ConfigLine label={pick("属性换行", "Attributes")}>
            <Flag
              checked={params().attr_newline === "true"}
              label={pick("属性换行", "Newline per attribute")}
              onChange={(checked) => setParam(id, "attr_newline", checked ? "true" : "false")}
              testID="xmlfmt-attr-newline"
            />
          </ConfigLine>
        </View>
      }
    />
  );
}

/* ------------------------------- YAML 格式化 ------------------------------- */

interface YamlStats {
  documents?: number;
  keys?: number;
  depth?: number;
}

export function YamlFormatterView(props: { entry: api.CatalogEntry }) {
  const id = "yaml_formatter";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const stats = () => {
    const data = (session().extra as { stats?: YamlStats } | null)?.stats;
    if (!data) return "";
    return pick(
      `${data.documents ?? 0} 个文档 · ${data.keys ?? 0} 个键 · 深度 ${data.depth ?? 0}`,
      `${data.documents ?? 0} docs · ${data.keys ?? 0} keys · depth ${data.depth ?? 0}`,
    );
  };
  return (
    <FormatterWorkbench
      id={id}
      entry={props.entry}
      prefix="yamlfmt"
      placeholder={pick("粘贴 YAML 文档…", "Paste a YAML document…")}
      input={session().input}
      output={session().output}
      error={session().error ?? ""}
      errorLoc={errorLocation(session().error)}
      stats={stats()}
      config={
        <View class="w-full flex-col gap-2">
          <ConfigLine label={pick("缩进", "Indent")}>
            <Seg
              value={params().indent ?? "two"}
              options={[
                { value: "two", label: pick("2 空格", "2 spaces") },
                { value: "four", label: pick("4 空格", "4 spaces") },
                { value: "minify", label: pick("压缩", "Minify") },
              ]}
              onChange={(value) => setParam(id, "indent", value)}
              testIDPrefix="yamlfmt-indent"
            />
          </ConfigLine>
          <ConfigLine label={pick("键排序", "Sort keys")}>
            <Flag
              checked={params().sort_keys === "true"}
              label={pick("递归键排序", "Sort keys recursively")}
              onChange={(checked) => setParam(id, "sort_keys", checked ? "true" : "false")}
              testID="yamlfmt-sort-keys"
            />
          </ConfigLine>
        </View>
      }
    />
  );
}

/* ------------------------------- TOML 格式化 ------------------------------- */

interface TomlMeta {
  durationMs?: number;
  inputBytes?: number;
  outputBytes?: number;
}

export function TomlFormatterView(props: { entry: api.CatalogEntry }) {
  const id = "toml_formatter";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const meta = () => (session().extra as { meta?: TomlMeta } | null)?.meta;
  const stats = () => {
    const value = meta();
    if (!value || session().error) return "";
    return pick(
      `${value.durationMs ?? 0} ms · 输入 ${value.inputBytes ?? 0} B · 输出 ${value.outputBytes ?? 0} B`,
      `${value.durationMs ?? 0} ms · in ${value.inputBytes ?? 0} B · out ${value.outputBytes ?? 0} B`,
    );
  };
  return (
    <FormatterWorkbench
      id={id}
      entry={props.entry}
      prefix="tomlfmt"
      placeholder={pick("粘贴 TOML 文档…", "Paste a TOML document…")}
      input={session().input}
      output={session().output}
      error={session().error ?? ""}
      errorLoc={errorLocation(session().error)}
      stats={stats()}
      config={
        <View class="w-full flex-col gap-2">
          <ConfigLine label={pick("缩进", "Indent")}>
            <Seg
              value={params().indent ?? "2"}
              options={[
                { value: "2", label: pick("2 空格", "2 spaces") },
                { value: "4", label: pick("4 空格", "4 spaces") },
              ]}
              onChange={(value) => setParam(id, "indent", value)}
              testIDPrefix="tomlfmt-indent"
            />
          </ConfigLine>
          <ConfigLine label={pick("排版", "Layout")}>
            <Flag
              checked={params().align_entries === "true"}
              label={pick("对齐等号", "Align entries")}
              onChange={(checked) => setParam(id, "align_entries", checked ? "true" : "false")}
              testID="tomlfmt-align-entries"
            />
            <Flag
              checked={params().reorder_keys === "true"}
              label={pick("重排键", "Reorder keys")}
              onChange={(checked) => setParam(id, "reorder_keys", checked ? "true" : "false")}
              testID="tomlfmt-reorder-keys"
            />
          </ConfigLine>
        </View>
      }
    />
  );
}

/* ------------------------------- SQL 格式化 ------------------------------- */

export function SqlFormatterView(props: { entry: api.CatalogEntry }) {
  const id = "sql_formatter";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const dialectChoices = () =>
    toolSpec(id).options.find((option) => option.key === "dialect")?.choices ?? [];
  return (
    <FormatterWorkbench
      id={id}
      entry={props.entry}
      prefix="sqlfmt"
      placeholder={pick("粘贴 SQL 语句…", "Paste a SQL statement…")}
      input={session().input}
      output={session().output}
      error={session().error ?? ""}
      errorLoc={errorLocation(session().error)}
      stats=""
      config={
        <View class="w-full flex-col gap-2">
          <ConfigLine label={pick("方言", "Dialect")}>
            <ChoiceSelect
              value={params().dialect ?? "standard"}
              choices={dialectChoices()}
              onChange={(value) => setParam(id, "dialect", value)}
              testID="sqlfmt-dialect"
            />
          </ConfigLine>
          <ConfigLine label={pick("关键字", "Keywords")}>
            <Seg
              value={params().keyword_case ?? "upper"}
              options={[
                { value: "upper", label: pick("大写", "Uppercase") },
                { value: "lower", label: pick("小写", "Lowercase") },
                { value: "preserve", label: pick("保持", "Preserve") },
              ]}
              onChange={(value) => setParam(id, "keyword_case", value)}
              testIDPrefix="sqlfmt-case"
            />
          </ConfigLine>
          <ConfigLine label={pick("排版", "Layout")}>
            <If when={params().minify !== "true"}>
              <Seg
                value={params().indent ?? "two"}
                options={[
                  { value: "two", label: pick("2 空格", "2 spaces") },
                  { value: "four", label: pick("4 空格", "4 spaces") },
                  { value: "tab", label: "Tab" },
                ]}
                onChange={(value) => setParam(id, "indent", value)}
                testIDPrefix="sqlfmt-indent"
              />
            </If>
            <Flag
              checked={params().minify === "true"}
              label={pick("压缩", "Minify")}
              onChange={(checked) => setParam(id, "minify", checked ? "true" : "false")}
              testID="sqlfmt-minify"
            />
          </ConfigLine>
        </View>
      }
    />
  );
}

/* ------------------------------- XML / XSD 测试器 ------------------------------- */

interface XsdIssue {
  message?: string;
  line?: number | null;
}

interface XsdExtra {
  kind?: string;
  message?: string;
  line?: number | null;
  issues?: XsdIssue[];
}

/** 行号徽标（`L3`），仅在有行号时渲染。 */
function IssueLineBadge(props: { line?: number | null; testID?: string }) {
  return (
    <If when={typeof props.line === "number"}>
      <View class="h-5 px-1.5 items-center justify-center rounded-[4px] bg-destructive/15">
        <Text class="text-[11px] font-mono text-destructive" testID={props.testID}>
          {`L${props.line ?? 0}`}
        </Text>
      </View>
    </If>
  );
}

export function XmlXsdTesterView(props: { entry: api.CatalogEntry }) {
  const id = "xml_xsd_tester";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const extra = () => (session().extra as XsdExtra | null) ?? {};
  const issues = () => extra().issues ?? [];
  const kind = () => {
    if (session().error) return "error";
    return String(extra().kind ?? "idle");
  };
  const bothEmpty = () => session().input.trim() === "" && (params().xsd ?? "").trim() === "";
  const clearAll = () => {
    clearInput(id);
    setParam(id, "xsd", "");
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row items-start gap-2" testID="xsd-verdict">
          <If when={kind() === "idle"}>
            <Icon name="info" size={14} color="muted-foreground" />
            <Text class="flex-1 min-w-0 text-[12px] text-muted-foreground" testID="xsd-verdict-text">
              {bothEmpty()
                ? pick("输入 XSD 与 XML 后自动校验", "Enter XSD and XML to validate")
                : pick("单侧输入：良构性检查通过", "Single input: well-formed")}
            </Text>
          </If>
          <If when={kind() === "valid"}>
            <Icon name="check" size={14} color="success" />
            <Text class="flex-1 min-w-0 text-[12px] text-foreground" testID="xsd-verdict-text">
              {pick("XML 通过 XSD 校验", "XML is valid against the XSD")}
            </Text>
          </If>
          <If when={kind() === "xml_invalid" || kind() === "xsd_invalid"}>
            <Icon name="x" size={14} color="destructive" />
            <View class="flex-1 min-w-0 flex-row items-start gap-2">
              <IssueLineBadge line={extra().line} testID="xsd-issue-line" />
              <Text class="flex-1 min-w-0 text-[12px] text-destructive" testID="xsd-verdict-text">
                {`${kind() === "xml_invalid" ? pick("XML 非法", "Invalid XML") : pick("XSD 非法", "Invalid XSD")}：${extra().message ?? ""}`}
              </Text>
            </View>
          </If>
          <If when={kind() === "invalid"}>
            <Icon name="x" size={14} color="destructive" />
            <View class="flex-1 min-w-0 flex-col gap-1" testID="xsd-issues">
              <Text class="text-[12px] text-destructive">
                {pick(`XML 未通过校验（${issues().length} 条）`, `XML is invalid (${issues().length})`)}
              </Text>
              <Scroll class="w-full max-h-[96px]" wheelMomentum>
                <View class="w-full flex-col gap-0.5">
                  <Each of={issues()} key={(issue, index) => `${index}-${issue.line ?? 0}`}>
                    {(issue) => (
                      <View class="w-full flex-row items-start gap-2">
                        <IssueLineBadge line={issue().line} testID="xsd-issue-line" />
                        <Text class="flex-1 min-w-0 text-[12px] text-destructive">
                          {issue().message ?? ""}
                        </Text>
                      </View>
                    )}
                  </Each>
                </View>
              </Scroll>
            </View>
          </If>
          <If when={kind() === "error"}>
            <Icon name="x" size={14} color="destructive" />
            <Text class="flex-1 min-w-0 text-[12px] text-destructive" testID="xsd-error">
              {session().error ?? ""}
            </Text>
          </If>
        </View>
        <View class="w-full flex-row items-center gap-2">
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="xsd-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={clearAll} class="h-7 px-2" testID="xsd-clear">
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
          <View class="flex-1" />
          <Text class="text-[12px] font-mono text-muted-foreground">
            {session().running
              ? pick("校验中…", "Validating…")
              : `${pick("自动运行", "Auto")} · ${session().elapsedMs.toFixed(1)} ms`}
          </Text>
          <Btn
            variant="action"
            onPress={() => void copyText(session().output)}
            class="h-[22px] px-1.5"
            testID="xsd-copy"
          >
            <Icon name="copy" size={12} />
            <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
          </Btn>
        </View>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title="XSD">
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${lineCount(params().xsd ?? "")} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={params().xsd ?? ""}
              onChange={({ value }) => setParam(id, "xsd", value)}
              placeholder={`<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">…`}
              testID="xsd-input"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title="XML">
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${lineCount(session().input)} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder={pick("粘贴要校验的 XML…", "Paste the XML to validate…")}
              testID="xml-input"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}
