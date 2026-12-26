//! 专用编解码视图：Base64（多模式 / 文件通道 / 预览）与哈希（算法切换 / 文件通道），
//! 以及证书 / 公钥结构化解析（可复制行、有效期状态、自动解析）。

import { Image, Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup, Select } from "nsh/base";

import * as api from "../api";
import { consumeHandoff, handoff } from "../handoff";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import { toastError } from "../state";
import {
  applySessionResult,
  base64ModeForPath,
  chooseInputFile,
  clearInput,
  copyOutput,
  copyText,
  fillSample,
  runTool,
  runWithParams,
  saveOutput,
  sessionOf,
  setInput,
  setParam,
  setSessionRunning,
  toolSpec,
  usesFilePathInput,
} from "../tool-session";
import { Btn, Icon, SearchAnchor, SmallField, Toggle } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";
import { DropZone, charCount, fileBaseName, utf8Bytes } from "./shared";

interface Row {
  key?: string;
  label?: string;
  value?: string;
}

function rowLabel(row: Row): string {
  const label = row.key ?? row.label ?? "";
  return label.startsWith("tools.") ? t(label) : label;
}

function RowsList(props: { rows: Row[]; testID?: string }) {
  return (
    <View class="w-full flex-col gap-1" testID={props.testID}>
      <Each of={props.rows} key={(row, index) => `${row.key ?? row.label ?? ""}-${index}`}>
        {(row) => (
          <View class="w-full flex-row items-start gap-2 px-2 py-1.5 rounded-[6px] hover:bg-accent">
            <View class="w-[150px] shrink-0">
              <Text class="text-[12px] text-muted-foreground">{rowLabel(row())}</Text>
            </View>
            <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">
              {row().value ?? ""}
            </Text>
            <Btn
              variant="action"
              onPress={() => void copyText(row().value ?? "")}
              class="h-[22px] px-1"
              accessibilityLabel={t("复制")}
            >
              <Icon name="copy" size={12} />
            </Btn>
          </View>
        )}
      </Each>
    </View>
  );
}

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
        <View class="h-7 min-w-[120px] max-w-[220px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent">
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

function useHandoffTool(toolId: string, autoRun: boolean): void {
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== toolId) return;
    const timer = setTimeout(() => {
      const text = consumeHandoff(toolId);
      if (text !== null) {
        setInput(toolId, text);
        if (autoRun) void runTool(toolId, true);
      }
    }, 0);
    return () => clearTimeout(timer);
  });
}

/* ------------------------------- Base64 ------------------------------- */

const base64DragOver = signal(false);

export function Base64View(props: { entry: api.CatalogEntry }) {
  const id = "base64_codec";
  useHandoffTool(id, true);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const options = () => spec().options;
  const modeOption = () => options().find((option) => option.key === "mode");
  const action = () => session().params.action ?? "decode";
  const mode = () => session().params.mode ?? "text";
  const fileish = () => usesFilePathInput(id);
  let inputNode: { focus(): void; setSelection(start: number, end?: number): void } | undefined;
  const decodedMime = () => {
    const output = session().output.trim();
    const match = /^data:([^;,]+)[;,]/.exec(output);
    if (match) return match[1];
    const extra = session().extra as Record<string, unknown> | null;
    return extra && typeof extra.mime === "string" ? extra.mime : "";
  };
  const binaryKind = () => {
    const mime = decodedMime();
    if (mime.startsWith("image/")) return "image";
    if (mime.startsWith("audio/")) return "audio";
    if (mime.startsWith("video/")) return "video";
    if (mime === "application/pdf") return "pdf";
    return "";
  };
  const dataUri = () => {
    const output = session().output.trim();
    const extra = session().extra as Record<string, unknown> | null;
    if (binaryKind() === "image") {
      if (output.startsWith("data:")) return output;
      // 核心 binary 解码把字节放在 extra.base64（output 为空），由 mime 组装 data URI。
      if (
        extra &&
        typeof extra.base64 === "string" &&
        typeof extra.mime === "string" &&
        extra.mime.startsWith("image/")
      ) {
        return `data:${extra.mime};base64,${extra.base64}`;
      }
    }
    if (extra && typeof extra.dataUri === "string") return extra.dataUri;
    if (output.startsWith("data:image/")) return output;
    return "";
  };
  const binaryBytes = () => {
    const extra = session().extra as Record<string, unknown> | null;
    if (extra && typeof extra.bytes === "number") return extra.bytes;
    return utf8Bytes(session().output);
  };
  const errorOffset = () => {
    const match = /\[offset=(\d+)\]/.exec(session().error ?? "");
    return match ? Number(match[1]) : null;
  };
  const errorLineCol = () => {
    const offset = errorOffset();
    if (offset === null) return "";
    const before = session().input.slice(0, offset);
    const lines = before.split("\n");
    return `${lines.length}:${Array.from(lines[lines.length - 1] ?? "").length + 1}`;
  };
  const focusErrorOffset = () => {
    const offset = errorOffset();
    if (offset === null || !inputNode) return;
    inputNode.focus();
    inputNode.setSelection(offset, offset + 1);
  };
  const hexCase = () => session().params.hex_case ?? "lower";
  return (
    <View
      class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden"
      onFileDrop={({ uris }) => {
        const path = (uris ?? [])
          .map((uri) => api.decodeDropUri(uri))
          .find((item) => item !== "");
        if (!path) return;
        base64DragOver.set(false);
        runWithParams(id, path, { action: "encode", mode: base64ModeForPath(path) });
      }}
      onFileDragEnter={() => base64DragOver.set(true)}
      onFileDragLeave={() => base64DragOver.set(false)}
    >
      <ToolHeader entry={props.entry} />
      <SearchAnchor
        anchor="base64_codec:config"
        class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border"
      >
        <View class="w-full flex-row flex-wrap items-center gap-2">
          <Text class="w-24 shrink-0 text-[12px] text-muted-foreground">{pick("方向", "Action")}</Text>
          <Seg
            value={action()}
            options={[
              { value: "encode", label: pick("编码", "Encode") },
              { value: "decode", label: pick("解码", "Decode") },
            ]}
            onChange={(value) => setParam(id, "action", value)}
            testIDPrefix="b64-action"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("模式", "Mode")}</Text>
          <ChoiceSelect
            value={mode()}
            choices={modeOption()?.choices ?? []}
            onChange={(value) => setParam(id, "mode", value)}
            testID="b64-mode"
          />
          <If when={mode() === "hex"}>
            <ChoiceSelect
              value={hexCase()}
              choices={
                options().find((option) => option.key === "hex_case")?.choices ?? []
              }
              onChange={(value) => setParam(id, "hex_case", value)}
              testID="b64-hex-case"
            />
          </If>
        </View>
        <View class="w-full flex-row flex-wrap items-center gap-x-3 gap-y-1.5">
          <Flag
            checked={session().params.url_safe === "true"}
            label={pick("URL 安全", "URL safe")}
            onChange={(checked) => setParam(id, "url_safe", checked ? "true" : "false")}
          />
          <Flag
            checked={session().params.strict === "true"}
            label={pick("严格模式", "Strict")}
            onChange={(checked) => setParam(id, "strict", checked ? "true" : "false")}
          />
          <If when={["binary", "image", "audio", "video", "pdf"].includes(mode())}>
            <Flag
              checked={session().params.data_url !== "false"}
              label={pick("Data URL 前缀", "Data URL prefix")}
              onChange={(checked) => setParam(id, "data_url", checked ? "true" : "false")}
            />
          </If>
          <View class="flex-1" />
          <Btn
            variant="primary"
            onPress={() => void runTool(id)}
            disabled={session().running}
            class="h-7 px-3"
            testID="b64-run"
          >
            <Icon name="play" size={12} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">{pick("执行", "Run")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="b64-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => clearInput(id)} class="h-7 px-2">
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
        </View>
      </SearchAnchor>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={fileish() ? pick("文件路径", "File path") : pick("输入", "Input")}>
            <If when={fileish()}>
              <Btn
                variant="action"
                onPress={() => void chooseInputFile(id)}
                class="h-[22px] px-1.5"
                testID="b64-pick-input"
              >
                <Icon name="folder-open" size={12} />
                <Text class="text-[12px] text-muted-foreground">
                  {pick("选择文件", "Choose file")}
                </Text>
              </Btn>
            </If>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${charCount(session().input)}`}
            </Text>
          </PanelHeader>
          <SearchAnchor anchor="base64_codec:input" class="flex-1 min-h-0 w-full flex-col p-1.5">
            <If
              when={fileish()}
              else={
                <Input autoCorrect={false}
                  ref={(node) => {
                    inputNode = node;
                  }}
                  multiline
                  value={session().input}
                  onChange={({ value }) => setInput(id, value)}
                  onSubmit={() => void runTool(id)}
                  placeholder={pick("输入文本或 Base64…", "Enter text or Base64…")}
                  testID="b64-input"
                  class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
                />
              }
            >
              <View class="flex-1 min-h-0 w-full flex-col gap-2">
                <SmallField
                  value={session().input}
                  onChange={(value) => setInput(id, value)}
                  placeholder={pick("选择或输入文件路径…", "Choose or enter a file path…")}
                  class="w-full font-mono"
                  testID="b64-file-path"
                />
                <DropZone
                  testID="b64-dropzone"
                  active={base64DragOver()}
                  label={
                    session().input.trim() !== ""
                      ? fileBaseName(session().input)
                      : pick("拖放文件到此处", "Drop a file here")
                  }
                  hint={pick(
                    "或点击选择文件：按扩展名切换图片/音频/视频/PDF/二进制模式",
                    "or click to choose a file: picks image/audio/video/PDF/binary mode by extension",
                  )}
                  onPick={() => void chooseInputFile(id)}
                />
              </View>
            </If>
          </SearchAnchor>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("结果", "Result")}>
            <SendToMenu id={id} text={() => session().output} />
            <Btn
              variant="action"
              onPress={() => void saveOutput(id)}
              class="h-[22px] px-1.5"
              testID="b64-save-output"
            >
              <Icon name="save" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("保存结果")}</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="b64-copy-output"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={session().error !== null}>
            <View
              class="shrink-0 w-full flex-row items-center gap-2 px-3 py-1.5 border-b border-border"
              testID="b64-error"
            >
              <Text class="flex-1 min-w-0 text-[12px] text-destructive">
                {`${t("错误")}: ${session().error ?? ""}`}
              </Text>
              <If when={errorLineCol() !== ""}>
                <Text class="text-[11px] font-mono text-muted-foreground" testID="b64-error-location">
                  {`L${errorLineCol()}`}
                </Text>
                <Btn variant="action" onPress={focusErrorOffset} class="h-[22px] px-1.5" testID="b64-error-jump">
                  <Text class="text-[12px] text-muted-foreground">{pick("定位", "Jump")}</Text>
                </Btn>
              </If>
            </View>
          </If>
          <If when={session().alerts.length > 0}>
            <View
              class="shrink-0 w-full flex-col gap-1 px-3 py-1.5 border-b border-border bg-muted"
              testID="b64-alerts"
            >
              <Each of={session().alerts} key={(message) => message}>
                {(message) => (
                  <Text class="text-[12px] text-warning">{`⚠ ${message()}`}</Text>
                )}
              </Each>
            </View>
          </If>
          <If when={dataUri() !== ""}>
            <View
              class="h-[220px] shrink-0 w-full flex-col items-center justify-center gap-1 p-2 border-b border-border bg-muted"
              testID="b64-preview"
            >
              <Image
                src={dataUri()}
                style={{ width: 168, height: 168 }}
                class="rounded-[6px]"
              />
              <Text class="text-[11px] font-mono text-muted-foreground">
                {`${pick("二进制预览", "Binary preview")} · ${api.formatBytes(binaryBytes())}`}
              </Text>
            </View>
          </If>
          <If when={binaryKind() !== "" && binaryKind() !== "image"}>
            <View
              class="shrink-0 w-full flex-row items-center gap-2 px-3 py-2 border-b border-border bg-muted"
              testID="b64-binary-card"
            >
              <Icon
                name={binaryKind() === "video" ? "video" : "file-text"}
                size={16}
                color="muted-foreground"
              />
              <View class="flex-1 min-w-0 flex-col">
                <Text class="text-[12px] font-medium text-foreground">{decodedMime()}</Text>
                <Text class="text-[11px] font-mono text-muted-foreground">
                  {`${api.formatBytes(binaryBytes())} · ${pick("点击保存结果另存为文件", "Save the result to a file")}`}
                </Text>
              </View>
              <Btn
                variant="action"
                onPress={() => void saveOutput(id)}
                class="h-[22px] px-1.5"
                testID="b64-binary-save"
              >
                <Icon name="save" size={12} />
                <Text class="text-[12px] text-muted-foreground">{pick("另存为", "Save as")}</Text>
              </Btn>
            </View>
          </If>
          <SearchAnchor anchor="base64_codec:output" class="flex-1 min-h-0 w-full flex-col">
            <If when={session().output !== "" && session().error === null}>
              <Text
                class="shrink-0 px-3 pt-1.5 text-[11px] font-mono text-muted-foreground"
                testID="b64-bytes"
              >
                {`${pick("输入", "Input")} ${api.formatBytes(utf8Bytes(session().input))} → ${pick("输出", "Output")} ${api.formatBytes(utf8Bytes(session().output))}`}
              </Text>
            </If>
            <View class="flex-1 min-h-0 w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                readonly
                value={
                  session().running
                    ? pick("运行中…", "Running…")
                    : session().output
                }
                placeholder={pick("结果会显示在这里", "Result appears here")}
                testID="b64-output"
                class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
              />
            </View>
          </SearchAnchor>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- 哈希 ------------------------------- */

interface HashProgress {
  percent: number;
  processed: number;
  total: number;
}

interface HashPoll {
  done: boolean;
  processed: number;
  total: number;
  percent: number;
  result?: api.ToolRunResult;
  error?: string;
}

const hashScanIdSig = signal<string | null>(null);
const hashProgressSig = signal<HashProgress | null>(null);
const hashBusySig = signal(false);
const hashDragOver = signal(false);
const hashSeq = { value: 0 };

/** 文件哈希流式任务：64KB 分块进度 + 取消，终态与 runTool 同语义落盘。 */
export async function runHashFile(
  toolId: string,
  path: string,
  params: Record<string, string>,
): Promise<void> {
  const seq = ++hashSeq.value;
  hashBusySig.set(true);
  hashProgressSig.set({ percent: 0, processed: 0, total: 0 });
  setSessionRunning(toolId, true);
  try {
    const started = await api.request<{ scanId: string }>("hash.start", { path, params });
    hashScanIdSig.set(started.scanId);
    for (;;) {
      if (seq !== hashSeq.value) return;
      await new Promise((resolve) => setTimeout(resolve, 80));
      if (seq !== hashSeq.value) return;
      const poll = await api.request<HashPoll | null>("hash.poll", { scanId: started.scanId });
      if (!poll) break;
      hashProgressSig.set({ percent: poll.percent, processed: poll.processed, total: poll.total });
      if (poll.done) {
        hashScanIdSig.set(null);
        if (poll.result) {
          applySessionResult(toolId, poll.result);
        } else {
          applySessionResult(toolId, {
            ok: false,
            output: "",
            error: poll.error ?? pick("哈希计算失败", "Hash failed"),
            elapsedMs: 0,
            extra: null,
            alerts: [],
          });
        }
        break;
      }
    }
  } catch (error) {
    if (seq !== hashSeq.value) return;
    hashScanIdSig.set(null);
    applySessionResult(toolId, {
      ok: false,
      output: "",
      error: error instanceof Error ? error.message : String(error),
      elapsedMs: 0,
      extra: null,
      alerts: [],
    });
  } finally {
    if (seq === hashSeq.value) {
      hashBusySig.set(false);
      hashProgressSig.set(null);
      setSessionRunning(toolId, false);
    }
  }
}

async function cancelHashFile(): Promise<void> {
  hashSeq.value += 1;
  const scanId = hashScanIdSig();
  hashScanIdSig.set(null);
  hashBusySig.set(false);
  hashProgressSig.set(null);
  // 取消后 in-flight 轮询按序号丢弃 finally，这里显式结束会话运行态（避免运行按钮永久禁用）。
  setSessionRunning("hash_calculator", false);
  if (scanId) {
    try {
      await api.request("hash.cancel", { scanId });
    } catch {
      /* 任务可能已结束 */
    }
    // 后台轻量轮询到终态以触发 Rust 侧任务表清理（结果不落入会话）。
    void (async () => {
      for (let attempt = 0; attempt < 100; attempt += 1) {
        await new Promise((resolve) => setTimeout(resolve, 120));
        try {
          const poll = await api.request<HashPoll | null>("hash.poll", { scanId });
          if (!poll || poll.done) break;
        } catch {
          break;
        }
      }
    })();
  }
}

/** 选择文件后直接走流式哈希（大文件恒定内存，带进度/取消）。 */
async function pickHashFile(toolId: string): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: t("文件"),
      extensions: [],
      multiple: false,
    });
    const path = paths[0];
    if (!path) return;
    setInput(toolId, path);
    await runHashFile(toolId, path, { ...sessionOf(toolId).params });
  } catch (error) {
    toastError(error);
  }
}

export function HashView(props: { entry: api.CatalogEntry }) {
  const id = "hash_calculator";
  useHandoffTool(id, false);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const algOption = () => spec().options.find((option) => option.key === "algorithm");
  const algorithm = () => session().params.algorithm ?? "sha256";
  const source = () => session().params.source ?? "text";
  const runHash = () => {
    if (source() === "file" && session().input.trim() !== "") {
      if (!hashBusySig()) void runHashFile(id, session().input.trim(), { ...session().params });
      return;
    }
    void runTool(id);
  };
  const setAlgorithm = (value: string) => {
    setParam(id, "algorithm", value);
    if (session().input.trim() !== "") runHash();
  };
  const setSource = (value: string) => {
    setParam(id, "source", value);
    if (session().input.trim() !== "") runHash();
  };
  return (
    <View
      class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden"
      onFileDrop={({ uris }) => {
        const path = (uris ?? [])
          .map((uri) => api.decodeDropUri(uri))
          .find((item) => item !== "");
        if (!path) return;
        hashDragOver.set(false);
        setParam(id, "source", "file");
        setInput(id, path);
        void runHashFile(id, path, { ...sessionOf(id).params, source: "file" });
      }}
      onFileDragEnter={() => hashDragOver.set(true)}
      onFileDragLeave={() => hashDragOver.set(false)}
    >
      <ToolHeader entry={props.entry} />
      <SearchAnchor
        anchor="hash_calculator:config"
        class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border"
      >
        <View class="w-full flex-row flex-wrap items-center gap-2">
          <Text class="w-24 shrink-0 text-[12px] text-muted-foreground">
            {pick("算法", "Algorithm")}
          </Text>
          <Each of={algOption()?.choices ?? []} key={(choice) => choice.value}>
            {(choice) => {
              const item = choice();
              const active = () => algorithm() === item.value;
              return (
                <Btn
                  onPress={() => setAlgorithm(item.value)}
                  testID={`hash-alg-${item.value}`}
                  classList={{
                    "border-card-hover-border bg-sidebar-accent": active(),
                    "border-border": !active(),
                  }}
                  class="h-7 px-2.5 rounded-[6px] border"
                >
                  <Text
                    class={`text-[12px] ${
                      active() ? "font-medium text-foreground" : "text-ink-2"
                    }`}
                  >
                    {pick(item.zh, item.en)}
                  </Text>
                </Btn>
              );
            }}
          </Each>
          <View class="flex-1" />
          <Seg
            value={source()}
            options={[
              { value: "text", label: pick("文本", "Text") },
              { value: "file", label: pick("文件", "File") },
            ]}
            onChange={setSource}
            testIDPrefix="hash-source"
          />
        </View>
        <View class="w-full flex-row flex-wrap items-center gap-2">
          <Btn
            variant="primary"
            onPress={runHash}
            disabled={session().running || hashBusySig()}
            class="h-7 px-3"
            testID="hash-run"
          >
            <Icon name="play" size={12} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">{pick("计算", "Compute")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="hash-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => clearInput(id)} class="h-7 px-2">
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
          <View class="flex-1" />
          <Text class="max-w-full truncate text-[12px] font-mono text-muted-foreground">
            {session().error
              ? `${t("错误")}: ${session().error}`
              : session().elapsedMs > 0
                ? `${session().elapsedMs.toFixed(2)} ms`
                : pick("就绪", "Ready")}
          </Text>
        </View>
      </SearchAnchor>
      <View class="flex-1 min-h-0 w-full flex-col gap-2 p-3">
        <View class="w-full flex-row items-center gap-2">
          <Text class="w-24 shrink-0 text-[12px] text-muted-foreground">
            {source() === "file" ? pick("文件路径", "File path") : pick("文本", "Text")}
          </Text>
          <If when={source() === "file"}>
            <SmallField
              value={session().input}
              onChange={(value) => setInput(id, value)}
              placeholder={pick("文件路径", "File path")}
              class="flex-1 font-mono"
              testID="hash-input"
            />
            <Btn
              variant="action"
              onPress={() => void pickHashFile(id)}
              class="h-7 px-2"
              testID="hash-pick"
            >
              <Icon name="folder-open" size={13} />
              <Text class="text-[12px] text-foreground">{pick("选择文件", "Choose file")}</Text>
            </Btn>
          </If>
        </View>
        <If when={source() === "file"}>
          <DropZone
            testID="hash-dropzone"
            active={hashDragOver()}
            label={
              session().input.trim() !== ""
                ? fileBaseName(session().input)
                : pick("拖放文件到此处", "Drop a file here")
            }
            hint={pick(
              "或点击选择文件 · 流式计算大文件哈希",
              "or click to choose a file · streams large files",
            )}
            onPick={() => void pickHashFile(id)}
          />
        </If>
        <If when={source() === "file" && (hashBusySig() || hashProgressSig() !== null)}>
          <View
            class="w-full flex-row items-center gap-3 px-2 py-1.5 rounded-[6px] border border-border bg-background"
            testID="hash-progress-row"
          >
            <View
              class="flex-1 h-[6px] rounded-full bg-secondary overflow-hidden"
              role="progressbar"
              accessibilityLabel={t("tools.hash_calculator.progress_aria")}
            >
              <View
                class="h-full rounded-full bg-primary"
                style={{ width: `${hashProgressSig()?.percent ?? 0}%` }}
              />
            </View>
            <Text
              class="shrink-0 text-[12px] font-mono tabular-nums text-muted-foreground"
              testID="hash-progress"
            >
              {`${hashProgressSig()?.percent ?? 0}%`}
            </Text>
            <Text class="shrink-0 text-[11px] font-mono text-muted-foreground">
              {`${api.formatBytes(hashProgressSig()?.processed ?? 0)} / ${api.formatBytes(
                hashProgressSig()?.total ?? 0,
              )}`}
            </Text>
            <Btn
              variant="danger"
              onPress={() => void cancelHashFile()}
              class="h-6 px-2"
              testID="hash-cancel"
            >
              <Text class="text-[11px] text-destructive">
                {t("tools.hash_calculator.cancel")}
              </Text>
            </Btn>
          </View>
        </If>
        <If when={source() === "text"}>
          <SearchAnchor anchor="hash_calculator:input" class="flex-1 min-h-0 w-full flex-col">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              onSubmit={() => void runTool(id)}
              placeholder={pick("输入要计算哈希的文本…", "Enter text to hash…")}
              testID="hash-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </SearchAnchor>
        </If>
        <SearchAnchor
          anchor="hash_calculator:output"
          class="shrink-0 w-full flex-col gap-2 rounded-[10px] border border-border bg-background p-3"
        >
          <View class="w-full flex-row items-center gap-2">
            <Text class="text-[12px] font-medium text-foreground">
              {`${algorithm().toUpperCase()} ${pick("摘要", "digest")}`}
            </Text>
            <View class="flex-1" />
            <SendToMenu id={id} text={() => session().output} />
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="hash-copy"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{pick("复制", "Copy")}</Text>
            </Btn>
          </View>
          <Input autoCorrect={false}
            multiline
            readonly
            value={session().output}
            placeholder={pick("哈希值会显示在这里", "Hash appears here")}
            testID="hash-output"
            class="w-full h-[84px] p-2 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground"
          />
        </SearchAnchor>
      </View>
    </View>
  );
}

/* ------------------------------- 证书 / 公钥解析 ------------------------------- */

const certAsn1Open = signal(false);

interface CertExtension {
  name: string;
  oid: string;
  critical: boolean;
  summary: string;
}

function StructuredKeyView(props: {
  entry: api.CatalogEntry;
  toolId: "certificate_decoder" | "public_key_decoder";
}) {
  const id = props.toolId;
  useHandoffTool(id, true);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const rows = () => (extra().rows as Row[] | undefined) ?? [];
  const extensions = () => (extra().extensions as CertExtension[] | undefined) ?? [];
  const validity = () => String(extra().validity ?? "unknown");
  const days = () => {
    const value = extra().daysRemaining;
    return typeof value === "number" ? value : null;
  };
  const selfSigned = () => extra().selfSigned === true;
  const isCert = id === "certificate_decoder";
  let autoTimer: ReturnType<typeof setTimeout> | null = null;
  const updateInput = (value: string) => {
    setInput(id, value);
    if (autoTimer) clearTimeout(autoTimer);
    if (value.trim() === "") return;
    autoTimer = setTimeout(() => {
      autoTimer = null;
      void runTool(id, true);
    }, 320);
  };
  const validityLabel = () => {
    if (validity() === "valid") return pick("有效", "Valid");
    if (validity() === "expired") return pick("已过期", "Expired");
    if (validity() === "not_yet_valid") return pick("尚未生效", "Not yet valid");
    return pick("未知", "Unknown");
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row flex-wrap items-center gap-2 px-3 py-2 border-b border-border">
        <Btn
          variant="primary"
          onPress={() => void runTool(id)}
          disabled={session().running}
          class="h-7 px-3"
          testID={`${isCert ? "cert" : "pubkey"}-run`}
        >
          <Icon name="play" size={12} color="primary-foreground" />
          <Text class="text-[12px] text-primary-foreground">{pick("解析", "Parse")}</Text>
        </Btn>
        <Btn
          variant="ghost"
          onPress={() => fillSample(id)}
          class="h-7 px-2"
          testID={`${isCert ? "cert" : "pubkey"}-sample`}
        >
          <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
        </Btn>
        <Btn variant="ghost" onPress={() => clearInput(id)} class="h-7 px-2">
          <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
        </Btn>
        <If when={isCert && session().output !== "" && session().error === null}>
          <View
            class="h-6 px-2 items-center justify-center rounded-[6px] border border-border"
            testID="cert-status"
          >
            <Text
              class={`text-[11px] ${
                validity() === "valid"
                  ? "text-success"
                  : validity() === "expired"
                    ? "text-destructive"
                    : "text-warning"
              }`}
            >
              {`${validityLabel()}${selfSigned() ? ` · ${pick("自签名", "self-signed")}` : ""}${days() !== null ? ` · ${days()} ${pick("天", "days")}` : ""}`}
            </Text>
          </View>
        </If>
        <View class="flex-1" />
        <SendToMenu id={id} text={() => session().output} />
        <Btn
          variant="action"
          onPress={() => void copyText(String(extra().report ?? session().output))}
          class="h-7 px-2"
          testID={`${isCert ? "cert" : "pubkey"}-copy-report`}
        >
          <Icon name="copy" size={12} />
          <Text class="text-[12px] text-muted-foreground">
            {pick("复制报告", "Copy report")}
          </Text>
        </Btn>
      </View>
      <If when={session().error !== null}>
        <Text
          class="shrink-0 text-[12px] text-destructive px-3 py-1.5 border-b border-border"
          testID={`${isCert ? "cert" : "pubkey"}-error`}
        >
          {`${t("错误")}: ${session().error ?? ""}`}
        </Text>
      </If>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={pick(isCert ? "证书 PEM / DER" : "公钥 / 私钥 PEM", isCert ? "Certificate PEM / DER" : "Public / private key PEM")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${charCount(session().input)}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => updateInput(value)}
              placeholder={spec().placeholder}
              testID={`${isCert ? "cert" : "pubkey"}-input`}
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("解析结果", "Parsed fields")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${rows().length} ${pick("项", "fields")}`}
            </Text>
          </PanelHeader>
          <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
            <View class="w-full p-2">
              <If
                when={rows().length > 0}
                else={
                  <View class="w-full h-[200px] items-center justify-center">
                    <Text class="text-[12px] text-muted-foreground">
                      {pick("粘贴内容后自动解析，或点击解析。", "Paste content to parse automatically, or press Parse.")}
                    </Text>
                  </View>
                }
              >
                <RowsList rows={rows()} testID={`${isCert ? "cert" : "pubkey"}-rows`} />
                <If when={isCert && extensions().length > 0}>
                  <View
                    class="w-full flex-col gap-1 mt-2 pt-2 border-t border-border"
                    testID="cert-extensions"
                  >
                    <View class="w-full flex-row items-center gap-2 px-2">
                      <Text class="text-[12px] font-medium text-foreground">
                        {pick("扩展", "Extensions")}
                      </Text>
                      <Text class="text-[11px] font-mono text-muted-foreground">
                        {`${extensions().length}`}
                      </Text>
                    </View>
                    <Each of={extensions()} key={(ext, index) => `${ext.oid}-${index}`}>
                      {(ext) => (
                        <View
                          class="w-full flex-row items-start gap-2 px-2 py-1 rounded-[6px] hover:bg-accent"
                          testID="cert-extension"
                        >
                          <View class="flex-1 min-w-0 flex-row flex-wrap items-center gap-1">
                            <Text class="text-[12px] font-medium text-foreground">
                              {ext().name || ext().oid}
                            </Text>
                            <If when={ext().critical}>
                              <Text
                                class="text-[11px] text-destructive"
                                testID="cert-ext-critical"
                              >
                                {pick("(关键)", "(critical)")}
                              </Text>
                            </If>
                            <Text class="text-[11px] font-mono text-muted-foreground">
                              {ext().oid}
                            </Text>
                            <If when={ext().summary !== ""}>
                              <Text class="text-[11px] text-muted-foreground">
                                {` — ${ext().summary}`}
                              </Text>
                            </If>
                          </View>
                          <Btn
                            variant="action"
                            onPress={() => void copyText(ext().summary || ext().oid)}
                            class="h-[22px] px-1"
                            accessibilityLabel={t("复制")}
                          >
                            <Icon name="copy" size={12} />
                          </Btn>
                        </View>
                      )}
                    </Each>
                  </View>
                </If>
                <If when={String(extra().asn1 ?? "") !== ""}>
                  <View
                    class="w-full flex-col gap-1 mt-2 pt-2 border-t border-border"
                    testID="cert-asn1"
                  >
                    <View class="w-full flex-row items-center gap-2 px-2">
                      <Btn
                        variant="action"
                        onPress={() => certAsn1Open.set(!certAsn1Open())}
                        class="h-[22px] px-1.5"
                        testID="cert-asn1-toggle"
                      >
                        <Icon
                          name={certAsn1Open() ? "chevron-down" : "chevron-right"}
                          size={11}
                        />
                        <Text class="text-[12px] font-medium text-foreground">ASN.1 Dump</Text>
                      </Btn>
                      <View class="flex-1" />
                      <Btn
                        variant="action"
                        onPress={() => void copyText(String(extra().asn1 ?? ""))}
                        class="h-[22px] px-1.5"
                        testID="cert-asn1-copy"
                      >
                        <Icon name="copy" size={11} />
                      </Btn>
                    </View>
                    <If when={certAsn1Open()}>
                      <Text
                        class="text-[11px] font-mono text-muted-foreground px-2"
                        testID="cert-asn1-text"
                      >
                        {String(extra().asn1 ?? "")}
                      </Text>
                    </If>
                  </View>
                </If>
              </If>
            </View>
          </Scroll>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

export function CertificateView(props: { entry: api.CatalogEntry }) {
  return <StructuredKeyView entry={props.entry} toolId="certificate_decoder" />;
}

export function PublicKeyView(props: { entry: api.CatalogEntry }) {
  return <StructuredKeyView entry={props.entry} toolId="public_key_decoder" />;
}
