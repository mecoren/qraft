//! 专用数据处理视图：JSON↔CSV、JSON 数组表格、进制转换、重复行、列表比对、文件夹分析。

import { List, Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup, Select } from "nsh/base";

import * as api from "../api";
import { consumeHandoff, handoff } from "../handoff";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import { toast, toastError } from "../state";
import { charCount } from "./shared";
import {
  applySessionResult,
  clearInput,
  copyOutput,
  copyText,
  fillSample,
  runTool,
  sessionOf,
  setInput,
  setParam,
  setSessionRunning,
  toolSpec,
} from "../tool-session";
import { Btn, Icon, SmallField, Toggle } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";

function ChoiceSelect(props: {
  value: string;
  choices: api.ChoiceSpec[];
  onChange: (value: string) => void;
  testID?: string;
}) {
  const items = () =>
    props.choices.map((choice) => ({ value: choice.value, title: pick(choice.zh, choice.en) }));
  return (
    <Select
      items={items()}
      value={props.value}
      onChange={({ value }) => {
        if (value !== null) props.onChange(value);
      }}
      testID={props.testID}
      offset={4}
      searchable={props.choices.length > 20}
      searchPlaceholder={pick("搜索…", "Search…")}
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[300px]"
      listClass="flex-col"
      itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
      trigger={
        <View class="h-7 min-w-[110px] max-w-[220px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent">
          <Text class="text-[12px] text-foreground truncate">
            {items().find((item) => item.value === props.value)?.title ?? props.value}
          </Text>
          <Icon name="chevron-down" size={12} color="muted-foreground" />
        </View>
      }
    />
  );
}

function Seg(props: {
  value: string;
  options: Array<{ value: string; label: string }>;
  onChange: (value: string) => void;
  testIDPrefix: string;
}) {
  return (
    <View class="flex-row items-center h-7 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
      <Each of={props.options} key={(option) => option.value}>
        {(option) => {
          const current = option();
          const active = () => props.value === current.value;
          return (
            <Btn
              onPress={() => props.onChange(current.value)}
              testID={`${props.testIDPrefix}-${current.value}`}
              classList={{ "bg-card border border-card-hover-border": active() }}
              class="h-6 px-2.5 rounded-[6px] border border-transparent"
            >
              <Text
                class={`text-[12px] ${
                  active() ? "font-medium text-foreground" : "text-muted-foreground"
                }`}
              >
                {current.label}
              </Text>
            </Btn>
          );
        }}
      </Each>
    </View>
  );
}

function Flag(props: {
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
  testID?: string;
}) {
  return (
    <View class="flex-row items-center gap-1.5" testID={props.testID}>
      <Toggle checked={props.checked} onChange={props.onChange} label={props.label} />
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
    </View>
  );
}

function useHandoffTool(toolId: string): void {
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== toolId) return;
    const timer = setTimeout(() => {
      const text = consumeHandoff(toolId);
      if (text !== null) {
        setInput(toolId, text);
        if (toolSpec(toolId).live) void runTool(toolId, true);
      }
    }, 0);
    return () => clearTimeout(timer);
  });
}

async function downloadText(defaultName: string, extensions: string[], content: string): Promise<void> {
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: pick("另存为", "Save as"),
      defaultName,
      filterName: pick("文件", "File"),
      extensions,
    });
    if (!picked) return;
    const path = api.extensionOf(picked) === "" ? `${picked}.${extensions[0] ?? "txt"}` : picked;
    await api.request("files.write_text", { path, content });
  } catch {
    /* 用户取消或写盘失败由下一次保存反馈 */
  }
}

/* ------------------------------- JSON ↔ CSV ------------------------------- */

export function JsonCsvView(props: { entry: api.CatalogEntry }) {
  const id = "json_csv_converter";
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const direction = () => params().direction ?? "json_to_csv";
  const opt = (key: string) => spec().options.find((option) => option.key === key);
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2 border-b border-border">
        <Seg
          value={direction()}
          options={[
            { value: "json_to_csv", label: "JSON → CSV" },
            { value: "csv_to_json", label: "CSV → JSON" },
          ]}
          onChange={(value) => setParam(id, "direction", value)}
          testIDPrefix="jcsv-direction"
        />
        <Text class="text-[12px] text-muted-foreground">{pick("分隔符", "Delimiter")}</Text>
        <ChoiceSelect
          value={params().delimiter ?? "comma"}
          choices={opt("delimiter")?.choices ?? []}
          onChange={(value) => setParam(id, "delimiter", value)}
          testID="jcsv-delimiter"
        />
        <If when={direction() === "csv_to_json"}>
          <Flag
            checked={params().header !== "false"}
            label={pick("首行是表头", "First row is header")}
            onChange={(checked) => setParam(id, "header", checked ? "true" : "false")}
          />
          <Flag
            checked={params().infer === "true"}
            label={pick("数字/布尔推断", "Infer numbers/booleans")}
            onChange={(checked) => setParam(id, "infer", checked ? "true" : "false")}
          />
        </If>
        <If when={direction() === "json_to_csv"}>
          <Flag
            checked={params().deep === "true"}
            label={pick("深度扁平化", "Deep flatten")}
            onChange={(checked) => setParam(id, "deep", checked ? "true" : "false")}
          />
        </If>
        <View class="flex-1" />
        <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="jcsv-sample">
          <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
        </Btn>
        <Btn variant="ghost" onPress={() => clearInput(id)} class="h-7 px-2">
          <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
        </Btn>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={direction() === "json_to_csv" ? "JSON" : "CSV"}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${charCount(session().input)}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder={
                direction() === "json_to_csv"
                  ? pick("输入 JSON 数组…", "Enter a JSON array…")
                  : pick("输入 CSV 文本…", "Enter CSV text…")
              }
              testID="jcsv-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={direction() === "json_to_csv" ? "CSV" : "JSON"}>
            <SendToMenu id={id} text={() => session().output} />
            <Btn
              variant="action"
              onPress={() =>
                void downloadText(
                  direction() === "json_to_csv" ? "converted.csv" : "converted.json",
                  [direction() === "json_to_csv" ? "csv" : "json"],
                  session().output,
                )
              }
              class="h-[22px] px-1.5"
              testID="jcsv-download"
            >
              <Icon name="save" size={12} />
              <Text class="text-[12px] text-muted-foreground">{pick("下载", "Download")}</Text>
            </Btn>
            <Btn variant="action" onPress={() => void copyOutput(id)} class="h-[22px] px-1.5">
              <Icon name="copy" size={12} />
            </Btn>
          </PanelHeader>
          <If when={session().error !== null}>
            <Text
              class="shrink-0 text-[12px] text-destructive px-3 py-1.5 border-b border-border"
              testID="jcsv-error"
            >
              {`${t("错误")}: ${session().error ?? ""}`}
            </Text>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={session().output}
              placeholder={pick("转换结果会显示在这里", "Converted output appears here")}
              testID="jcsv-output"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
            />
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- JSON 数组表格 ------------------------------- */

interface TableExtra {
  columns?: string[];
  rows?: string[][];
  rowCount?: number;
  colCount?: number;
  truncated?: boolean;
}

const tableSort = signal<{ col: number; desc: boolean }>({ col: -1, desc: false });
const RENDER_LIMIT = 2000;

export function JsonTableView(props: { entry: api.CatalogEntry }) {
  const id = "json_array_table";
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const extra = () => (session().extra as TableExtra | null) ?? {};
  const params = () => session().params;
  const opt = (key: string) => spec().options.find((option) => option.key === key);
  const columns = () => extra().columns ?? [];
  const rawRows = () => extra().rows ?? [];
  const rows = () => {
    const data = [...rawRows()];
    const sort = tableSort();
    if (sort.col >= 0) {
      const col = sort.col;
      data.sort((a, b) => {
        const left = a[col] ?? "";
        const right = b[col] ?? "";
        const ln = Number(left);
        const rn = Number(right);
        const cmp =
          Number.isFinite(ln) && Number.isFinite(rn) && left.trim() !== "" && right.trim() !== ""
            ? ln - rn
            : left.localeCompare(right);
        return sort.desc ? -cmp : cmp;
      });
    }
    return data;
  };
  const tsv = () => rows().map((row) => row.join("\t")).join("\n");
  const csv = () => {
    const cell = (value: string): string =>
      /[",\n\r]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
    return rows()
      .map((row) => row.map(cell).join(","))
      .join("\n");
  };
  const renderRows = () =>
    rows()
      .slice(0, RENDER_LIMIT)
      .map((cells, index) => ({ key: `${index}-${cells.join("\u0001")}`, cells }));
  const markdown = () => {
    const cols = columns();
    if (cols.length === 0) return "";
    const header = `| ${cols.join(" | ")} |\n| ${cols.map(() => "---").join(" | ")} |`;
    const body = rows()
      .map((row) => `| ${row.map((cell) => cell.replaceAll("|", "\\|")).join(" | ")} |`)
      .join("\n");
    return `${header}\n${body}`;
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2 border-b border-border">
        <Text class="text-[12px] text-muted-foreground">{pick("分隔符", "Delimiter")}</Text>
        <ChoiceSelect
          value={params().delimiter ?? "comma"}
          choices={opt("delimiter")?.choices ?? []}
          onChange={(value) => setParam(id, "delimiter", value)}
          testID="jtable-delimiter"
        />
        <Flag
          checked={params().deep === "true"}
          label={pick("深度扁平化", "Deep flatten")}
          onChange={(checked) => setParam(id, "deep", checked ? "true" : "false")}
        />
        <Flag
          checked={params().first_row_header === "true"}
          label={pick("首行作为表头", "First row as header")}
          onChange={(checked) => setParam(id, "first_row_header", checked ? "true" : "false")}
        />
        <View class="flex-1" />
        <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="jtable-sample">
          <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
        </Btn>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={pick("JSON 数组", "JSON array")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${charCount(session().input)}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder='[{"name":"Ada","role":"admin"}]'
              testID="jtable-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("表格", "Table")}>
            <Text class="text-[11px] font-mono text-muted-foreground" testID="jtable-count">
              {`${rows().length} × ${columns().length}`}
            </Text>
            <SendToMenu id={id} text={() => session().output} />
            <Btn
              variant="action"
              onPress={() => void copyText(tsv())}
              class="h-[22px] px-1.5"
              testID="jtable-copy-tsv"
            >
              <Text class="text-[12px] text-muted-foreground">TSV</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => void copyText(markdown())}
              class="h-[22px] px-1.5"
              testID="jtable-copy-md"
            >
              <Text class="text-[12px] text-muted-foreground">Markdown</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => void downloadText("table.csv", ["csv"], csv())}
              class="h-[22px] px-1.5"
              testID="jtable-download"
            >
              <Icon name="save" size={12} />
              <Text class="text-[12px] text-muted-foreground">CSV</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => void downloadText("table.tsv", ["tsv"], tsv())}
              class="h-[22px] px-1.5"
              testID="jtable-download-tsv"
            >
              <Icon name="save" size={12} />
              <Text class="text-[12px] text-muted-foreground">TSV</Text>
            </Btn>
          </PanelHeader>
          <If when={session().error !== null}>
            <Text
              class="shrink-0 text-[12px] text-destructive px-3 py-1.5 border-b border-border"
              testID="jtable-error"
            >
              {`${t("错误")}: ${session().error ?? ""}`}
            </Text>
          </If>
          <View class="flex-1 min-h-0 w-full flex-col" testID="jtable-table">
            <If
              when={columns().length > 0}
              else={
                <View class="w-full h-[220px] items-center justify-center">
                  <Text class="text-[12px] text-muted-foreground">
                    {pick("输入 JSON 数组后显示表格", "Enter a JSON array to see the table")}
                  </Text>
                </View>
              }
            >
              <If when={rows().length > RENDER_LIMIT}>
                <Text
                  class="px-2 py-1 text-[11px] text-muted-foreground border-b border-border"
                  testID="jtable-render-note"
                >
                  {`${pick("仅渲染前", "Rendering first")} ${RENDER_LIMIT} ${pick("行（共", "rows of")} ${rows().length} ${pick("行），导出包含全部", "rows); exports include all")}`}
                </Text>
              </If>
              <View class="w-full flex-row border-b border-border bg-muted">
                <Each of={columns()} key={(column, index) => `${index}-${column}`}>
                  {(column, index) => (
                    <View
                      class="flex-1 min-w-[96px] h-8 flex-row items-center px-2 hover:bg-accent"
                      onPress={() => {
                        const col = index();
                        const current = tableSort();
                        if (current.col === col) {
                          tableSort.set({ col, desc: !current.desc });
                        } else {
                          tableSort.set({ col, desc: false });
                        }
                      }}
                      testID={`jtable-th-${index()}`}
                    >
                      <Text class="text-[12px] font-medium text-foreground truncate">
                        {column()}
                      </Text>
                    </View>
                  )}
                </Each>
              </View>
              <List
                each={renderRows()}
                keyExtractor={(row) => row.key}
                estimatedItemSize={30}
                class="flex-1 min-h-0 w-full"
                testID="jtable-list"
              >
                {(row) => (
                  <View class="w-full h-[30px] flex-row items-center border-b border-border hover:bg-accent">
                    <Each of={row().cells} key={(cell, index) => `${index}-${cell}`}>
                      {(cell) => (
                        <Text class="flex-1 min-w-[96px] px-2 text-[12px] font-mono text-foreground truncate">
                          {cell()}
                        </Text>
                      )}
                    </Each>
                  </View>
                )}
              </List>
            </If>
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- 进制转换 ------------------------------- */

interface BaseRow {
  base: number;
  label: string;
  value: string;
  target: boolean;
}

export function NumberBaseView(props: { entry: api.CatalogEntry }) {
  const id = "number_base_converter";
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const rows = () => (extra().rows as BaseRow[] | undefined) ?? [];
  const params = () => session().params;
  const opt = (key: string) => spec().options.find((option) => option.key === key);
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row flex-wrap items-center gap-2">
          <Text class="w-24 shrink-0 text-[12px] text-muted-foreground">
            {pick("数字", "Number")}
          </Text>
          <SmallField
            value={session().input}
            onChange={(value) => setInput(id, value)}
            placeholder={spec().placeholder}
            class="w-[240px] font-mono"
            testID="numbase-input"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("源进制", "From")}</Text>
          <ChoiceSelect
            value={params().from_base ?? "10"}
            choices={opt("from_base")?.choices ?? []}
            onChange={(value) => setParam(id, "from_base", value)}
            testID="numbase-from"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("目标进制", "To")}</Text>
          <ChoiceSelect
            value={params().to_base ?? "16"}
            choices={opt("to_base")?.choices ?? []}
            onChange={(value) => setParam(id, "to_base", value)}
            testID="numbase-to"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("位宽", "Width")}</Text>
          <ChoiceSelect
            value={params().bit_width ?? "0"}
            choices={opt("bit_width")?.choices ?? []}
            onChange={(value) => setParam(id, "bit_width", value)}
            testID="numbase-width"
          />
          <Flag
            checked={params().grouped !== "false"}
            label={pick("分组显示", "Group digits")}
            onChange={(checked) => setParam(id, "grouped", checked ? "true" : "false")}
          />
          <View class="flex-1" />
          <SendToMenu id={id} text={() => session().output} />
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="numbase-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
        </View>
        <If when={extra().overflow === true}>
          <Text class="text-[12px] text-warning" testID="numbase-overflow">
            {pick("数值超出指定位宽", "Value overflows the chosen bit width")}
          </Text>
        </If>
        <If when={session().error !== null}>
          <Text class="text-[12px] text-destructive" testID="numbase-error">
            {`${t("错误")}: ${session().error ?? ""}`}
          </Text>
        </If>
      </View>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-2 p-3">
          <Each of={rows()} key={(row) => row.base}>
            {(row) => (
              <View
                class="w-full flex-row items-center gap-3 px-3 py-2 rounded-[8px] border border-border bg-background"
                testID={`numbase-row-${row().base}`}
              >
                <Text class="w-[92px] shrink-0 text-[12px] text-muted-foreground">
                  {row().label}
                </Text>
                <Text class="flex-1 min-w-0 text-[13px] font-mono text-foreground">
                  {row().value}
                </Text>
                <If when={row().target}>
                  <View class="h-5 px-1.5 items-center justify-center rounded-[4px] border border-primary">
                    <Text class="text-[10px] text-primary">{pick("目标", "Target")}</Text>
                  </View>
                </If>
                <Btn
                  variant="action"
                  onPress={() => void copyText(row().value)}
                  class="h-[22px] px-1"
                  testID={`numbase-copy-${row().base}`}
                >
                  <Icon name="copy" size={12} />
                </Btn>
              </View>
            )}
          </Each>
          <If when={rows().length > 0}>
            <View class="flex-row items-center gap-2">
              <Btn
                variant="action"
                onPress={() => void copyText(session().output)}
                class="h-7 px-2"
                testID="numbase-copy-all"
              >
                <Icon name="copy" size={12} />
                <Text class="text-[12px] text-muted-foreground">
                  {pick("复制全部", "Copy all")}
                </Text>
              </Btn>
              <Text class="text-[11px] font-mono text-muted-foreground">
                {`${session().elapsedMs.toFixed(2)} ms`}
              </Text>
            </View>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/* ------------------------------- 重复行检测 ------------------------------- */

interface DuplicateExtra {
  total?: number;
  unique?: number;
  duplicates?: number;
  rows?: Array<{ value: string; count: number; line: string }>;
}

export function DuplicateView(props: { entry: api.CatalogEntry }) {
  const id = "duplicate_detector";
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const extra = () => (session().extra as DuplicateExtra | null) ?? {};
  const params = () => session().params;
  const opt = (key: string) => spec().options.find((option) => option.key === key);
  const rows = () => extra().rows ?? [];
  /** 导出重复项表为 UTF-8 BOM TSV（Excel 直接打开不乱码，与 Tauri 同口径）。 */
  const exportTsv = async (): Promise<void> => {
    const list = rows();
    if (list.length === 0) return;
    try {
      const path = await api.request<string | null>("files.pick_save", {
        title: pick("导出 TSV", "Export TSV"),
        defaultName: "duplicates.tsv",
        filterName: "TSV",
        extensions: ["tsv"],
      });
      if (!path) return;
      const header = `${pick("值", "Value")}\t${pick("数量", "Count")}`;
      const body = list.map((row) => `${row.value}\t${row.count}`).join("\n");
      await api.request("files.write_text", {
        path,
        content: `\uFEFF${header}\n${body}\n`,
      });
      toast("success", pick("已导出 TSV", "Exported TSV"));
    } catch (error) {
      toastError(error);
    }
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row flex-wrap items-center gap-x-3 gap-y-2">
          <Seg
            value={params().action ?? "detect"}
            options={[
              { value: "detect", label: pick("检测", "Detect") },
              { value: "remove", label: pick("去重", "Remove") },
            ]}
            onChange={(value) => setParam(id, "action", value)}
            testIDPrefix="dup-action"
          />
          <Seg
            value={params().match_mode ?? "line"}
            options={[
              { value: "line", label: pick("整行", "Line") },
              { value: "substring", label: pick("子串", "Substring") },
            ]}
            onChange={(value) => setParam(id, "match_mode", value)}
            testIDPrefix="dup-match"
          />
          <If when={(params().match_mode ?? "line") === "substring"}>
            <SmallField
              value={params().offset ?? "0"}
              onChange={(value) => setParam(id, "offset", value.replace(/\D/g, ""))}
              placeholder={pick("偏移", "Offset")}
              class="w-[64px]"
              testID="dup-offset"
            />
            <SmallField
              value={params().length ?? "1"}
              onChange={(value) => setParam(id, "length", value.replace(/\D/g, ""))}
              placeholder={pick("长度", "Length")}
              class="w-[64px]"
              testID="dup-length"
            />
          </If>
          <If when={(params().action ?? "detect") === "remove"}>
            <ChoiceSelect
              value={params().dedupe_mode ?? "keep_first"}
              choices={opt("dedupe_mode")?.choices ?? []}
              onChange={(value) => setParam(id, "dedupe_mode", value)}
              testID="dup-dedupe-mode"
            />
          </If>
          <Flag
            checked={params().include_uniques !== "false"}
            label={pick("包含唯一项", "Include uniques")}
            onChange={(checked) => setParam(id, "include_uniques", checked ? "true" : "false")}
          />
          <Flag
            checked={params().case_sensitive !== "false"}
            label={pick("区分大小写", "Case sensitive")}
            onChange={(checked) => setParam(id, "case_sensitive", checked ? "true" : "false")}
          />
          <Flag
            checked={params().trim === "true"}
            label={pick("去除首尾空白", "Trim")}
            onChange={(checked) => setParam(id, "trim", checked ? "true" : "false")}
          />
          <View class="flex-1" />
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="dup-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
        </View>
        <View class="w-full flex-row flex-wrap items-center gap-2">
          <Text class="text-[12px] font-mono text-muted-foreground" testID="dup-stats">
            {`${extra().total ?? 0} ${pick("行", "lines")} · ${extra().unique ?? 0} ${pick("唯一", "unique")} · ${extra().duplicates ?? 0} ${pick("重复组", "duplicate groups")}`}
          </Text>
          <View class="flex-1" />
          <SendToMenu id={id} text={() => session().output} />
          <Btn
            variant="action"
            onPress={() => void copyText(session().output)}
            class="h-7 px-2"
            testID="dup-copy"
          >
            <Icon name="copy" size={12} />
            <Text class="text-[12px] text-muted-foreground">
              {pick("复制结果", "Copy output")}
            </Text>
          </Btn>
          <Btn
            variant="action"
            onPress={() => void exportTsv()}
            disabled={rows().length === 0}
            class="h-7 px-2"
            testID="dup-export"
          >
            <Icon name="download" size={12} />
            <Text class="text-[12px] text-muted-foreground">
              {pick("导出 TSV", "Export TSV")}
            </Text>
          </Btn>
          <If when={(params().action ?? "detect") === "remove"}>
            <Btn
              variant="primary"
              onPress={() => setInput(id, session().output)}
              class="h-7 px-2.5"
              testID="dup-apply"
            >
              <Text class="text-[12px] text-primary-foreground">
                {pick("写回输入", "Apply to input")}
              </Text>
            </Btn>
          </If>
        </View>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={pick("输入文本", "Input text")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${charCount(session().input)}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder={pick("粘贴多行文本…", "Paste multi-line text…")}
              testID="dup-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("重复项", "Duplicates")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${rows().length}`}
            </Text>
          </PanelHeader>
          <Scroll class="flex-1 min-h-0 w-full" testID="dup-rows" wheelMomentum>
            <View class="w-full flex-col gap-1 p-2">
              <If
                when={rows().length > 0}
                else={
                  <View class="w-full h-[200px] items-center justify-center">
                    <Text class="text-[12px] text-muted-foreground">
                      {pick("输入多行文本后显示重复项", "Enter lines to see duplicates")}
                    </Text>
                  </View>
                }
              >
              <Each of={rows()} key={(row, index) => `${index}-${row.value}`}>
                {(row) => (
                  <View class="w-full flex-row items-center gap-2 px-2 py-1.5 rounded-[6px] border border-border bg-background">
                    <View
                      class={`h-5 min-w-[34px] px-1 items-center justify-center rounded-[4px] border ${
                        row().count > 1 ? "border-warning" : "border-border"
                      }`}
                    >
                      <Text class="text-[11px] font-mono text-foreground">{`×${row().count}`}</Text>
                    </View>
                    <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground truncate">
                      {row().line || row().value}
                    </Text>
                    <Btn
                      variant="action"
                      onPress={() => void copyText(row().value)}
                      class="h-[22px] px-1"
                    >
                      <Icon name="copy" size={11} />
                    </Btn>
                  </View>
                )}
              </Each>
              </If>
            </View>
          </Scroll>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- 列表比对 ------------------------------- */

interface ListExtra {
  mode?: string;
  rows?: Array<{ value: string; count: number }>;
}

export function ListCompareView(props: { entry: api.CatalogEntry }) {
  const id = "list_comparer";
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const extra = () => (session().extra as ListExtra | null) ?? {};
  const params = () => session().params;
  const rows = () => extra().rows ?? [];
  const splitInput = (): [string, string] => {
    const raw = session().input;
    const index = raw.indexOf("\n---\n");
    if (index >= 0) return [raw.slice(0, index), raw.slice(index + 5)];
    return [raw, ""];
  };
  const updateSide = (side: "left" | "right", value: string) => {
    const [left, right] = splitInput();
    setInput(id, side === "left" ? `${value}\n---\n${right}` : `${left}\n---\n${value}`);
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2 border-b border-border">
        <Seg
          value={params().mode ?? "intersection"}
          options={[
            { value: "intersection", label: pick("交集", "Intersection") },
            { value: "union", label: pick("并集", "Union") },
            { value: "only_a", label: pick("仅 A", "Only A") },
            { value: "only_b", label: pick("仅 B", "Only B") },
          ]}
          onChange={(value) => setParam(id, "mode", value)}
          testIDPrefix="lcmp-mode"
        />
        <Flag
          checked={params().case_sensitive === "true"}
          label={pick("区分大小写", "Case sensitive")}
          onChange={(checked) => setParam(id, "case_sensitive", checked ? "true" : "false")}
        />
        <Flag
          checked={params().trim !== "false"}
          label={pick("去除首尾空白", "Trim")}
          onChange={(checked) => setParam(id, "trim", checked ? "true" : "false")}
        />
        <Flag
          checked={params().with_counts === "true"}
          label={pick("显示次数", "Show counts")}
          onChange={(checked) => setParam(id, "with_counts", checked ? "true" : "false")}
        />
        <View class="flex-1" />
        <SendToMenu id={id} text={() => session().output} />
        <Btn
          variant="action"
          onPress={() => void copyText(session().output)}
          class="h-7 px-2"
          testID="lcmp-copy"
        >
          <Icon name="copy" size={12} />
          <Text class="text-[12px] text-muted-foreground">
            {pick("复制结果", "Copy output")}
          </Text>
        </Btn>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <View class="flex-1 min-h-0 w-full flex-col">
            <PanelHeader title={pick("列表 A", "List A")} />
            <View class="flex-1 min-h-0 w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                value={splitInput()[0]}
                onChange={({ value }) => updateSide("left", value)}
                placeholder={pick("每行一项…", "One item per line…")}
                testID="lcmp-left"
                class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
              />
            </View>
          </View>
        </ResizablePanel>
        <ResizablePanel minSize={180} class="min-w-0 min-h-0 flex-col border-r border-border">
          <View class="flex-1 min-h-0 w-full flex-col">
            <PanelHeader title={pick("列表 B", "List B")} />
            <View class="flex-1 min-h-0 w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                value={splitInput()[1]}
                onChange={({ value }) => updateSide("right", value)}
                placeholder={pick("每行一项…", "One item per line…")}
                testID="lcmp-right"
                class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
              />
            </View>
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("比对结果", "Result")}>
            <Text class="text-[11px] font-mono text-muted-foreground" testID="lcmp-count">
              {`${rows().length} ${pick("项", "items")}`}
            </Text>
          </PanelHeader>
          <Scroll class="flex-1 min-h-0 w-full" testID="lcmp-rows" wheelMomentum>
            <View class="w-full flex-col gap-1 p-2">
              <If
                when={rows().length > 0}
                else={
                  <View class="w-full h-[200px] items-center justify-center">
                    <Text class="text-[12px] text-muted-foreground">
                      {pick("输入列表 A 与 B 后显示比对结果", "Enter lists A and B to compare")}
                    </Text>
                  </View>
                }
              >
              <Each of={rows()} key={(row, index) => `${index}-${row.value}`}>
                {(row) => (
                  <View class="w-full flex-row items-center gap-2 px-2 py-1.5 rounded-[6px] border border-border bg-background">
                    <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground truncate">
                      {row().value}
                    </Text>
                    <If when={params().with_counts === "true"}>
                      <Text class="text-[11px] font-mono text-muted-foreground">{`×${row().count}`}</Text>
                    </If>
                    <Btn
                      variant="action"
                      onPress={() => void copyText(row().value)}
                      class="h-[22px] px-1"
                    >
                      <Icon name="copy" size={11} />
                    </Btn>
                  </View>
                )}
              </Each>
              </If>
            </View>
          </Scroll>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- 文件夹分析 ------------------------------- */

interface FolderPoll {
  done?: boolean;
  processed?: number;
  message?: string;
  error?: string;
  result?: api.ToolRunResult;
}

const folderBusy = signal(false);
const folderProgress = signal("");
const folderScanRef: {
  id: string;
  timer: ReturnType<typeof setInterval> | null;
} = { id: "", timer: null };

async function runFolderStreaming(
  id: string,
  path: string,
  params: Record<string, string>,
): Promise<void> {
  if (folderScanRef.timer) {
    clearInterval(folderScanRef.timer);
    folderScanRef.timer = null;
  }
  if (folderScanRef.id) {
    void api.request("folder.cancel", { scanId: folderScanRef.id }).catch(() => {});
  }
  const scanId = `folder-${Date.now()}-${Math.floor(Math.random() * 1_000_000)}`;
  folderScanRef.id = scanId;
  folderBusy.set(true);
  folderProgress.set(pick("准备中…", "Preparing…"));
  setSessionRunning(id, true);
  try {
    await api.request("folder.start", { path, params, scanId });
  } catch (error) {
    folderBusy.set(false);
    folderProgress.set("");
    folderScanRef.id = "";
    applySessionResult(id, {
      ok: false,
      output: "",
      error: error instanceof Error ? error.message : String(error),
      elapsedMs: 0,
    });
    return;
  }
  folderScanRef.timer = setInterval(() => {
    void api
      .request<FolderPoll | null>("folder.poll", { scanId })
      .then((update) => {
        if (!update) return;
        if (update.message) {
          folderProgress.set(
            update.processed ? `${update.message} · ${update.processed}` : update.message,
          );
        }
        if (update.done) {
          if (folderScanRef.timer) {
            clearInterval(folderScanRef.timer);
            folderScanRef.timer = null;
          }
          folderScanRef.id = "";
          folderBusy.set(false);
          folderProgress.set("");
          if (update.result) {
            applySessionResult(id, update.result);
          } else {
            applySessionResult(id, {
              ok: false,
              output: "",
              error: update.error ?? "分析失败",
              elapsedMs: 0,
            });
          }
        }
      })
      .catch(() => {});
  }, 150);
}

async function cancelFolderStreaming(): Promise<void> {
  if (!folderScanRef.id) return;
  await api.request("folder.cancel", { scanId: folderScanRef.id }).catch(() => {});
}

type FolderViewKind = "scan" | "search" | "file";
type FolderScanTab = "ext" | "category" | "text" | "largest";

const folderViewMode = signal<"structured" | "text">("structured");
const folderScanTab = signal<FolderScanTab>("ext");

interface FolderScanExtra {
  root?: string;
  total_files?: number;
  total_dirs?: number;
  total_bytes?: number;
  elapsed_ms?: number;
  truncated?: boolean;
  cancelled?: boolean;
  by_extension?: Array<{ ext?: string; files?: number; bytes?: number }>;
  by_category?: Array<{ category?: string; files?: number; bytes?: number }>;
  largest_files?: Array<{ path?: string; bytes?: number }>;
  text_metrics?: {
    files_analyzed?: number;
    files_skipped_large?: number;
    files_skipped_binary?: number;
    lines?: number;
    words?: number;
    chars?: number;
    by_extension?: Array<{
      ext?: string;
      files?: number;
      lines?: number;
      words?: number;
      chars?: number;
    }>;
  } | null;
}

interface FolderSearchExtra {
  pattern?: string;
  total_matches?: number;
  files_with_matches?: number;
  truncated?: boolean;
  cancelled?: boolean;
  results?: Array<{
    path?: string;
    ext?: string;
    match_count?: number;
    matches?: Array<{ line_number?: number; column?: number; preview?: string }>;
  }>;
}

interface FolderInspectExtra {
  path?: string;
  file_name?: string;
  ext?: string;
  category?: string;
  magic?: string | null;
  size_bytes?: number;
  is_text?: boolean;
  encoding?: string | null;
  lines?: number | null;
  words?: number | null;
  chars?: number | null;
  sha256?: string;
  preview?: string[];
  duration_ms?: number;
}

const FOLDER_CATEGORY_LABELS: Record<string, [string, string]> = {
  code: ["代码", "Code"],
  document: ["文档", "Document"],
  image: ["图片", "Image"],
  video: ["视频", "Video"],
  audio: ["音频", "Audio"],
  archive: ["压缩包", "Archive"],
  binary: ["二进制", "Binary"],
  other: ["其他", "Other"],
};

function folderCategoryLabel(category: string): string {
  const pair = FOLDER_CATEGORY_LABELS[category];
  return pair ? pick(pair[0], pair[1]) : category || pick("未知", "Unknown");
}

function folderHumanBytes(bytes: number): string {
  return api.formatBytes(Number.isFinite(bytes) ? bytes : 0);
}

/** 按报告字段判定结果类型（scan / search / file 三种 extra 结构互不兼容）。 */
function folderReportKind(extra: Record<string, unknown> | null): FolderViewKind | null {
  if (!extra) return null;
  if (typeof extra.sha256 === "string") return "file";
  if (Array.isArray(extra.results)) return "search";
  if (Array.isArray(extra.by_extension) || Array.isArray(extra.largest_files)) return "scan";
  return null;
}

async function pickFolderAnalyzerPath(id: string, mode: string): Promise<void> {
  try {
    if (mode === "file") {
      const paths = await api.request<string[]>("files.pick", {
        title: pick("选择文件", "Choose file"),
        filterName: pick("所有文件", "All files"),
        extensions: [],
        multiple: false,
      });
      const path = paths[0];
      if (path) setInput(id, path);
      return;
    }
    const path = await api.request<string | null>("files.pick_folder", {
      title: pick("选择文件夹", "Choose folder"),
    });
    if (path) setInput(id, path);
  } catch (error) {
    toastError(error);
  }
}

/** 扫描结果面板：概览统计 + 扩展名 / 分类 / 文本指标 / 最大文件四页签。 */
function FolderScanPanel(props: { report: FolderScanExtra }) {
  const report = () => props.report;
  const metrics = () => report().text_metrics ?? null;
  const cards = () => [
    { key: "files", label: pick("文件", "Files"), value: String(report().total_files ?? 0), testID: "fldr-stat-files" },
    { key: "dirs", label: pick("目录", "Folders"), value: String(report().total_dirs ?? 0), testID: "fldr-stat-dirs" },
    { key: "size", label: pick("总大小", "Total size"), value: folderHumanBytes(report().total_bytes ?? 0), testID: "fldr-stat-size" },
    { key: "elapsed", label: pick("耗时", "Elapsed"), value: `${report().elapsed_ms ?? 0} ms`, testID: "fldr-stat-elapsed" },
  ];
  const tabs: Array<{ id: FolderScanTab; zh: string; en: string }> = [
    { id: "ext", zh: "按扩展名", en: "By extension" },
    { id: "category", zh: "按分类", en: "By category" },
    { id: "text", zh: "文本指标", en: "Text metrics" },
    { id: "largest", zh: "最大文件", en: "Largest files" },
  ];
  const tableRow = (cells: Array<{ text: string; flex?: boolean; right?: boolean }>, mono = true) => (
    <View class="w-full flex-row items-center gap-2 px-2 py-1 border-b border-border">
      <Each of={cells} key={(cell, index) => `${index}-${cell.text}`}>
        {(cell) => (
          <Text
            class={`${cell().flex ? "flex-1 min-w-0 truncate" : "shrink-0"} ${
              cell().right ? "w-[88px] text-right" : ""
            } text-[12px] ${mono ? "font-mono" : ""} text-foreground`}
          >
            {cell().text}
          </Text>
        )}
      </Each>
    </View>
  );
  return (
    <View class="flex-1 min-h-0 w-full flex-col gap-2 p-2" testID="fldr-scan-results">
      <View class="w-full flex-row flex-wrap gap-2">
        <Each of={cards()} key={(card) => card.key}>
          {(card) => (
            <View
              class="flex-1 min-w-[110px] flex-col gap-0.5 p-2 rounded-[8px] border border-border bg-background"
              testID={card().testID}
            >
              <Text class="text-[11px] text-muted-foreground">{card().label}</Text>
              <Text class="text-[15px] font-mono text-foreground">{card().value}</Text>
            </View>
          )}
        </Each>
      </View>
      <If when={report().truncated === true || report().cancelled === true}>
        <Text class="text-[12px] text-warning" testID="fldr-partial-warning">
          {`${report().truncated ? pick("条目过多，结果已截断。", "Too many entries: results truncated. ") : ""}${
            report().cancelled ? pick("分析已取消，以下为部分结果。", "Analysis cancelled: partial results follow.") : ""
          }`}
        </Text>
      </If>
      <View class="w-full flex-row items-center flex-wrap gap-1">
        <Each of={tabs} key={(tab) => tab.id}>
          {(tab) => {
            const active = () => folderScanTab() === tab().id;
            return (
              <Btn
                onPress={() => folderScanTab.set(tab().id)}
                classList={{ "bg-sidebar-accent border-primary": active(), "border-border": !active() }}
                class="h-6 px-2 rounded-[6px] border"
                testID={`fldr-tab-${tab().id}`}
              >
                <Text class={`text-[12px] ${active() ? "font-medium text-foreground" : "text-muted-foreground"}`}>
                  {pick(tab().zh, tab().en)}
                </Text>
              </Btn>
            );
          }}
        </Each>
      </View>
      <Scroll class="flex-1 min-h-0 w-full rounded-[8px] border border-border" testID="fldr-scan-table" wheelMomentum>
        <View class="w-full flex-col">
          <If when={folderScanTab() === "ext"}>
            <Each of={report().by_extension ?? []} key={(row, index) => `ext-${index}-${row.ext ?? ""}`}>
              {(row) =>
                tableRow([
                  { text: row().ext || pick("无扩展名", "(no extension)"), flex: true },
                  { text: String(row().files ?? 0), right: true },
                  { text: folderHumanBytes(row().bytes ?? 0), right: true },
                ])
              }
            </Each>
          </If>
          <If when={folderScanTab() === "category"}>
            <Each of={report().by_category ?? []} key={(row, index) => `cat-${index}-${row.category ?? ""}`}>
              {(row) =>
                tableRow([
                  { text: folderCategoryLabel(row().category ?? ""), flex: true },
                  { text: String(row().files ?? 0), right: true },
                  { text: folderHumanBytes(row().bytes ?? 0), right: true },
                ])
              }
            </Each>
          </If>
          <If when={folderScanTab() === "text"}>
            <View class="w-full flex-col gap-1 p-2">
              <Text class="text-[12px] text-muted-foreground" testID="fldr-text-summary">
                {`${pick("已分析", "Analyzed")} ${metrics()?.files_analyzed ?? 0} · ${pick("跳过过大", "Skipped large")} ${
                  metrics()?.files_skipped_large ?? 0
                } · ${pick("跳过二进制", "Skipped binary")} ${metrics()?.files_skipped_binary ?? 0}`}
              </Text>
              <Text class="text-[13px] font-mono text-foreground" testID="fldr-text-totals">
                {`${metrics()?.lines ?? 0} ${pick("行", "lines")} · ${metrics()?.words ?? 0} ${pick("词", "words")} · ${
                  metrics()?.chars ?? 0
                } ${pick("字符", "chars")}`}
              </Text>
              <Each of={metrics()?.by_extension ?? []} key={(row, index) => `text-${index}-${row.ext ?? ""}`}>
                {(row) =>
                  tableRow([
                    { text: row().ext || pick("无扩展名", "(no extension)"), flex: true },
                    { text: `${row().files ?? 0} ${pick("文件", "files")}`, right: true },
                    { text: `${row().lines ?? 0} ${pick("行", "L")}`, right: true },
                  ])
                }
              </Each>
            </View>
          </If>
          <If when={folderScanTab() === "largest"}>
            <Each of={report().largest_files ?? []} key={(row, index) => `large-${index}-${row.path ?? ""}`}>
              {(row) =>
                tableRow([
                  { text: row().path ?? "", flex: true },
                  { text: folderHumanBytes(row().bytes ?? 0), right: true },
                ])
              }
            </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/** 内容搜索结果面板：摘要 + 按文件分组命中行（L行:C列 + 预览）。 */
function FolderSearchPanel(props: { report: FolderSearchExtra }) {
  const report = () => props.report;
  const results = () => report().results ?? [];
  return (
    <View class="flex-1 min-h-0 w-full flex-col gap-2 p-2" testID="fldr-search-results">
      <View class="w-full flex-row flex-wrap items-center gap-2">
        <Text class="text-[12px] text-muted-foreground" testID="fldr-search-summary">
          {`${report().pattern ?? ""} · ${report().total_matches ?? 0} ${pick("处匹配", "matches")} · ${
            report().files_with_matches ?? 0
          } ${pick("个文件", "files")}`}
        </Text>
        <If when={report().truncated === true || report().cancelled === true}>
          <Text class="text-[12px] text-warning" testID="fldr-search-partial">
            {`${report().truncated ? pick("结果已截断", "Truncated") : ""}${
              report().cancelled ? pick(" · 已取消", " · Cancelled") : ""
            }`}
          </Text>
        </If>
      </View>
      <Scroll class="flex-1 min-h-0 w-full rounded-[8px] border border-border" testID="fldr-search-table" wheelMomentum>
        <View class="w-full flex-col p-1.5 gap-1">
          <If
            when={results().length > 0}
            else={
              <Text class="text-[12px] text-muted-foreground px-2 py-3">
                {pick("没有命中内容", "No matches")}
              </Text>
            }
          >
            <Each of={results()} key={(file, index) => `${index}-${file.path ?? ""}`}>
              {(file) => (
                <View class="w-full flex-col gap-0.5 py-1 border-b border-border" testID={`fldr-search-file-${file().path ?? ""}`}>
                  <Text class="text-[12px] font-mono text-foreground">
                    {`${file().path ?? ""} (${file().match_count ?? 0})`}
                  </Text>
                  <Each
                    of={file().matches ?? []}
                    key={(match, idx) => `${idx}-${match.line_number ?? 0}-${match.column ?? 0}`}
                  >
                    {(match) => (
                      <Text class="text-[12px] font-mono text-muted-foreground">
                        {`L${match().line_number ?? 0}:C${match().column ?? 0}  ${match().preview ?? ""}`}
                      </Text>
                    )}
                  </Each>
                </View>
              )}
            </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/** 单文件解析面板：键值详情 + SHA-256 复制 + 内容预览。 */
function FolderInspectPanel(props: { report: FolderInspectExtra }) {
  const report = () => props.report;
  const rows = () => {
    const r = report();
    const base: Array<[string, string, string?]> = [
      [pick("路径", "Path"), r.path ?? ""],
      [
        pick("类型", "Type"),
        r.magic
          ? `${folderCategoryLabel(r.category ?? "")} (${r.magic})`
          : folderCategoryLabel(r.category ?? ""),
      ],
      [pick("大小", "Size"), `${folderHumanBytes(r.size_bytes ?? 0)} (${r.size_bytes ?? 0} B)`],
    ];
    if (r.is_text) {
      base.push([pick("编码", "Encoding"), r.encoding ?? "-"]);
      base.push([
        pick("行 / 词 / 字符", "Lines / words / chars"),
        `${r.lines ?? 0} / ${r.words ?? 0} / ${r.chars ?? 0}`,
      ]);
    }
    base.push(["SHA-256", r.sha256 ?? "", r.sha256 ?? ""]);
    return base;
  };
  const preview = () => report().preview ?? [];
  return (
    <View class="flex-1 min-h-0 w-full flex-col gap-2 p-2" testID="fldr-inspect-panel">
      <View class="w-full flex-col gap-1">
        <Each of={rows()} key={(row, index) => `${index}-${row[0]}`}>
          {(row) => (
            <View class="w-full flex-row items-start gap-2">
              <Text class="w-[132px] shrink-0 text-[12px] text-muted-foreground">{row()[0]}</Text>
              <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">{row()[1]}</Text>
              <If when={(row()[2] ?? "") !== ""}>
                <Btn
                  variant="action"
                  onPress={() => void copyText(row()[2] ?? "")}
                  class="h-[20px] px-1"
                  testID="fldr-copy-sha"
                >
                  <Icon name="copy" size={11} />
                </Btn>
              </If>
            </View>
          )}
        </Each>
      </View>
      <If when={preview().length > 0}>
        <Scroll class="flex-1 min-h-0 w-full rounded-[8px] border border-border" wheelMomentum>
          <View class="w-full flex-col p-2" testID="fldr-inspect-preview">
            <Each of={preview()} key={(_line, index) => String(index)}>
              {(line) => <Text class="text-[12px] font-mono text-foreground">{line()}</Text>}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

export function FolderAnalyzerView(props: { entry: api.CatalogEntry }) {
  const id = "folder_analyzer";
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const mode = () => params().mode ?? "scan";
  effect(() => {
    return () => {
      if (folderScanRef.timer) {
        clearInterval(folderScanRef.timer);
        folderScanRef.timer = null;
      }
      if (folderScanRef.id) {
        void api.request("folder.cancel", { scanId: folderScanRef.id }).catch(() => {});
        folderScanRef.id = "";
      }
    };
  });
  const report = () => (session().extra as Record<string, unknown> | null) ?? null;
  const reportKind = () => folderReportKind(report());
  const startScan = () => {
    folderViewMode.set("structured");
    if (session().input.trim() === "" || mode() === "file") {
      void runTool(id);
      return;
    }
    void runFolderStreaming(id, session().input.trim(), session().params);
  };
  const busy = () => session().running || folderBusy();
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row flex-wrap items-center gap-x-3 gap-y-2">
          <Seg
            value={mode()}
            options={[
              { value: "scan", label: pick("分析", "Analyze") },
              { value: "search", label: pick("搜索内容", "Search") },
              { value: "file", label: pick("文件分析", "File inspect") },
            ]}
            onChange={(value) => setParam(id, "mode", value)}
            testIDPrefix="fldr-mode"
          />
          <Flag
            checked={params().include_hidden === "true"}
            label={pick("包含隐藏文件", "Include hidden")}
            onChange={(checked) => setParam(id, "include_hidden", checked ? "true" : "false")}
          />
          <If when={mode() === "search"}>
            <SmallField
              value={params().pattern ?? "TODO"}
              onChange={(value) => setParam(id, "pattern", value)}
              placeholder={pick("搜索内容", "Search pattern")}
              class="w-[160px]"
              testID="fldr-pattern"
            />
            <Flag
              checked={params().is_regex === "true"}
              label={pick("正则", "Regex")}
              onChange={(checked) => setParam(id, "is_regex", checked ? "true" : "false")}
            />
            <Flag
              checked={params().case_insensitive === "true"}
              label={pick("忽略大小写", "Ignore case")}
              onChange={(checked) => setParam(id, "case_insensitive", checked ? "true" : "false")}
            />
          </If>
        </View>
        <View class="w-full flex-row items-center gap-2">
          <SmallField
            value={session().input}
            onChange={(value) => setInput(id, value)}
            placeholder={pick("文件夹或文件路径", "Folder or file path")}
            class="flex-1 font-mono"
            testID="fldr-path"
          />
          <Btn
            variant="action"
            onPress={() => void pickFolderAnalyzerPath(id, mode())}
            class="h-7 px-2"
            testID="fldr-pick"
          >
            <Icon name="folder-open" size={13} />
            <Text class="text-[12px] text-foreground">
              {mode() === "file" ? pick("选择文件", "Choose file") : pick("选择文件夹", "Choose folder")}
            </Text>
          </Btn>
          <Btn
            variant="primary"
            onPress={startScan}
            disabled={busy()}
            class="h-7 px-3"
            testID="fldr-run"
          >
            <Icon name="play" size={12} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">{pick("分析", "Analyze")}</Text>
          </Btn>
          <If when={folderBusy()}>
            <Btn
              variant="danger"
              onPress={() => void cancelFolderStreaming()}
              class="h-7 px-3"
              testID="fldr-cancel"
            >
              <Text class="text-[12px] text-destructive">{t("取消")}</Text>
            </Btn>
          </If>
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="fldr-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
        </View>
        <If when={folderBusy()}>
          <Text class="text-[12px] font-mono text-muted-foreground" testID="fldr-progress">
            {`${pick("分析中", "Analyzing")} · ${folderProgress()}`}
          </Text>
        </If>
        <If when={session().error !== null}>
          <Text class="text-[12px] text-destructive" testID="fldr-error">
            {`${t("错误")}: ${session().error ?? ""}`}
          </Text>
        </If>
      </View>
      <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
        <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
          {pick("分析结果", "Analysis")}
        </Text>
        <If when={!busy() && reportKind() !== null}>
          <Btn
            onPress={() => folderViewMode.set("structured")}
            classList={{
              "bg-sidebar-accent border-primary": folderViewMode() === "structured",
              "border-border": folderViewMode() !== "structured",
            }}
            class="h-6 px-2 rounded-[6px] border"
            testID="fldr-view-structured"
          >
            <Text
              class={`text-[12px] ${
                folderViewMode() === "structured" ? "font-medium text-foreground" : "text-muted-foreground"
              }`}
            >
              {pick("结构化", "Structured")}
            </Text>
          </Btn>
          <Btn
            onPress={() => folderViewMode.set("text")}
            classList={{
              "bg-sidebar-accent border-primary": folderViewMode() === "text",
              "border-border": folderViewMode() !== "text",
            }}
            class="h-6 px-2 rounded-[6px] border"
            testID="fldr-view-text"
          >
            <Text
              class={`text-[12px] ${
                folderViewMode() === "text" ? "font-medium text-foreground" : "text-muted-foreground"
              }`}
            >
              {pick("文本", "Text")}
            </Text>
          </Btn>
        </If>
      </View>
      <If when={!busy() && reportKind() === "scan" && folderViewMode() === "structured"}>
        <FolderScanPanel report={report() as FolderScanExtra} />
      </If>
      <If when={!busy() && reportKind() === "search" && folderViewMode() === "structured"}>
        <FolderSearchPanel report={report() as FolderSearchExtra} />
      </If>
      <If when={!busy() && reportKind() === "file" && folderViewMode() === "structured"}>
        <FolderInspectPanel report={report() as FolderInspectExtra} />
      </If>
      <If when={busy() || reportKind() === null || folderViewMode() === "text"}>
        <View class="flex-1 min-h-0 w-full p-1.5">
          <Input autoCorrect={false}
            multiline
            readonly
            value={busy() ? pick("分析中…", "Analyzing…") : session().output}
            placeholder={pick("分析结果会显示在这里", "Analysis appears here")}
            testID="fldr-output"
            class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
          />
        </View>
      </If>
      <View class="h-[26px] shrink-0 w-full flex-row items-center gap-2 px-3 border-t border-border">
        <Text class="flex-1 text-[11px] font-mono text-muted-foreground">
          {session().error
            ? ""
            : `${pick("耗时", "Elapsed")} ${session().elapsedMs.toFixed(2)} ms · ${pick("输入", "Input")} ${spec().inputKind}`}
        </Text>
        <SendToMenu id={id} text={() => session().output} />
        <Btn
          variant="action"
          onPress={() => void copyOutput(id)}
          class="h-[20px] px-1.5"
          testID="fldr-copy"
        >
          <Icon name="copy" size={11} />
        </Btn>
      </View>
    </View>
  );
}
