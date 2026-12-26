//! 网络与媒体专用视图：IPv4 子网计算器（结果行 + 子网拆分）与视频转 GIF（路径/参数/结果预览）。

import { Image, Scroll, Text, View, effect, signal } from "nsh";
import { Input } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import { toastError } from "../state";
import {
  chooseInputFile,
  clearInput,
  clearOutput,
  copyOutput,
  copyText,
  fillSample,
  runTool,
  runWithParams,
  saveOutput,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
} from "../tool-session";
import { Btn, Icon, SmallField } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";
import { ChoiceSelect, ConfigLine, DropZone, useHandoffTool } from "./shared";

const INPUT_CLASS =
  "w-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary";

function translateError(raw: string | null | undefined): string {
  if (!raw) return "";
  return raw.startsWith("tools.") ? t(raw) : raw;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/* ------------------------------- IPv4 子网计算器 ------------------------------- */

interface SubnetRow {
  key?: string;
  value?: string;
}

interface SubnetSplit {
  prefix?: number;
  subnetCount?: number;
  hostsPerSubnet?: number;
  truncated?: boolean;
  subnets?: Array<{
    index?: number;
    network?: string;
    broadcast?: string;
    firstHost?: string;
    lastHost?: string;
  }>;
}

interface SubnetExtra {
  prefix?: number;
  rows?: SubnetRow[];
  split?: SubnetSplit;
}

export function Ipv4SubnetView(props: { entry: api.CatalogEntry }) {
  const id = "ipv4_subnet_calculator";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const extra = () => (session().extra as SubnetExtra | null) ?? {};
  const rows = () => extra().rows ?? [];
  const split = () => extra().split;
  const error = () => translateError(session().error);
  // 默认选中首个可拆分前缀（与 Tauri 默认展示子网拆分一致）。
  effect(() => {
    const prefix = extra().prefix;
    if (prefix === undefined || prefix >= 32) return;
    const raw = params().split_prefix;
    if (raw !== undefined && raw !== "") return;
    const timer = setTimeout(() => setParam(id, "split_prefix", String(prefix + 1)), 0);
    return () => clearTimeout(timer);
  });
  const rowLabel = (key?: string) => {
    if (!key) return "";
    return key.startsWith("tools.") ? t(key) : key;
  };
  const splitChoices = () => {
    const prefix = extra().prefix;
    if (prefix === undefined || prefix >= 32) return [];
    const out: api.ChoiceSpec[] = [];
    for (let next = prefix + 1; next <= 32; next += 1) {
      out.push({ value: String(next), zh: `/${next}`, en: `/${next}` });
    }
    return out;
  };
  const effectiveSplit = () => {
    const prefix = extra().prefix;
    if (prefix === undefined || prefix >= 32) return "";
    const raw = params().split_prefix ?? "";
    const parsed = Number(raw);
    if (raw !== "" && Number.isFinite(parsed) && parsed > prefix && parsed <= 32) {
      return String(parsed);
    }
    return String(prefix + 1);
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <ConfigLine label="CIDR">
          <SmallField
            value={session().input}
            onChange={(value) => setInput(id, value)}
            placeholder="192.168.1.10/24"
            class="w-60 font-mono"
            accessibilityLabel="CIDR"
            testID="subnet-input"
          />
          <Text class="text-[11px] text-muted-foreground">
            {pick("支持 CIDR 与点分掩码", "Accepts CIDR or dotted mask")}
          </Text>
        </ConfigLine>
        <ConfigLine label={pick("子网拆分", "Split prefix")}>
          <If when={splitChoices().length > 0}>
            <ChoiceSelect
              value={effectiveSplit()}
              choices={splitChoices()}
              onChange={(value) => setParam(id, "split_prefix", value)}
              testID="subnet-split-prefix"
            />
            <Text class="text-[11px] text-muted-foreground">
              {pick("按新前缀列出前 8 个子网", "Lists the first 8 subnets of the new prefix")}
            </Text>
          </If>
          <If when={splitChoices().length === 0}>
            <Text class="text-[12px] text-muted-foreground">
              {pick("输入有效 IPv4/CIDR 后可拆分", "Enter a valid IPv4/CIDR to split")}
            </Text>
          </If>
        </ConfigLine>
        <View class="w-full flex-row items-center gap-2">
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="subnet-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn
            variant="ghost"
            onPress={() => {
              clearInput(id);
              clearOutput(id);
            }}
            class="h-7 px-2"
            testID="subnet-clear"
          >
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
          <View class="flex-1" />
          <SendToMenu id={id} text={() => sessionOf(id).output} />
          <Btn
            variant="action"
            onPress={() => void copyText(session().output)}
            class="h-[22px] px-1.5"
            testID="subnet-copy"
          >
            <Icon name="copy" size={12} />
            <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
          </Btn>
        </View>
      </View>
      <If when={error() !== ""}>
        <View class="shrink-0 w-full px-3 py-2 border-b border-border" testID="subnet-error">
          <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
        </View>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-3 p-3">
          <View
            class="w-full flex-col gap-1"
            testID="subnet-rows"
          >
            <If
              when={rows().length > 0}
              else={
                <View class="w-full h-[160px] items-center justify-center">
                  <Text class="text-[12px] text-muted-foreground">
                    {pick("输入 IPv4/CIDR 后显示网络信息", "Enter an IPv4/CIDR to see subnet details")}
                  </Text>
                </View>
              }
            >
              <Each of={rows()} key={(row, index) => `${row.key ?? ""}-${index}`}>
                {(row) => (
                  <View class="w-full flex-row items-center gap-2 px-2 py-1.5 rounded-[6px] border border-border bg-background">
                    <Text class="w-[160px] shrink-0 text-[12px] text-muted-foreground">
                      {rowLabel(row().key)}
                    </Text>
                    <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">
                      {row().value ?? ""}
                    </Text>
                    <Btn
                      variant="action"
                      onPress={() => void copyText(row().value ?? "")}
                      class="h-[22px] px-1"
                      accessibilityLabel={t("复制")}
                    >
                      <Icon name="copy" size={11} />
                    </Btn>
                  </View>
                )}
              </Each>
            </If>
          </View>
          <If when={split() !== undefined}>
            <View
              class="w-full flex-col gap-2 rounded-[10px] border border-border bg-background p-3"
              testID="subnet-split"
            >
              <Text class="text-[12px] font-medium text-foreground">
                {`${pick("子网拆分", "Subnet split")} /${split()?.prefix ?? ""}`}
              </Text>
              <View class="w-full flex-row flex-wrap items-center gap-x-4 gap-y-1">
                <Text class="text-[12px] text-muted-foreground" testID="subnet-split-count">
                  {`${pick("子网数", "Subnets")}: ${split()?.subnetCount ?? 0}`}
                </Text>
                <Text class="text-[12px] text-muted-foreground" testID="subnet-split-hosts">
                  {`${pick("每子网可用主机", "Usable hosts per subnet")}: ${split()?.hostsPerSubnet ?? 0}`}
                </Text>
                <If when={split()?.truncated === true}>
                  <Text class="text-[11px] text-muted-foreground">
                    {pick("仅显示前 8 个子网", "Showing the first 8 subnets")}
                  </Text>
                </If>
              </View>
              <View class="w-full flex-col gap-1">
                <Each
                  of={split()?.subnets ?? []}
                  key={(item, index) => `${item.network ?? ""}-${index}`}
                >
                  {(item) => (
                    <View
                      class="w-full flex-row items-center justify-between gap-2 px-2 py-1.5 rounded-[6px] border border-border"
                      testID="subnet-split-item"
                    >
                      <Text class="text-[12px] font-mono text-foreground">
                        {`${item().network ?? ""}/${split()?.prefix ?? ""}`}
                      </Text>
                      <Text class="text-[11px] font-mono text-muted-foreground">
                        {`${item().firstHost ?? ""} - ${item().lastHost ?? ""}`}
                      </Text>
                    </View>
                  )}
                </Each>
              </View>
            </View>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/* ------------------------------- 视频转 GIF ------------------------------- */

interface VideoExtra {
  outputPath?: string;
  width?: number;
  height?: number;
  frames?: number;
  bytes?: number;
  elapsedMs?: number;
  base64?: string | null;
  mime?: string | null;
}

async function pickGifOutput(id: string): Promise<void> {
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("另存为", "Save as"),
      defaultName: "output.gif",
      filterName: t("文件"),
      extensions: ["gif"],
    });
    if (path) setParam(id, "output", path);
  } catch (error) {
    toastError(error);
  }
}

const vtgDragOver = signal(false);

export function VideoToGifView(props: { entry: api.CatalogEntry }) {
  const id = "video_to_gif";
  const session = () => sessionOf(id);
  const params = () => session().params;
  const extra = () => (session().extra as VideoExtra | null) ?? {};
  const error = () => translateError(session().error);
  const dataUri = () => {
    const data = extra();
    if (!data.base64) return "";
    return `data:${data.mime ?? "image/gif"};base64,${data.base64}`;
  };
  const info = () => {
    const data = extra();
    if (data.frames === undefined) return "";
    return `${data.width ?? 0}×${data.height ?? 0} · ${data.frames ?? 0} ${pick("帧", "frames")} · ${formatBytes(data.bytes ?? 0)} · ${data.elapsedMs ?? 0} ms`;
  };
  const fpsChoices = () =>
    toolSpec(id).options.find((option) => option.key === "fps")?.choices ?? [];
  const widthChoices = () =>
    toolSpec(id).options.find((option) => option.key === "width")?.choices ?? [];
  return (
    <View
      class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden"
      onFileDrop={({ uris }) => {
        const path = (uris ?? [])
          .map((uri) => api.decodeDropUri(uri))
          .find((item) => item !== "");
        if (!path) return;
        vtgDragOver.set(false);
        runWithParams(id, path, {});
      }}
      onFileDragEnter={() => vtgDragOver.set(true)}
      onFileDragLeave={() => vtgDragOver.set(false)}
    >
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <ConfigLine label={pick("视频文件", "Video")}>
          <SmallField
            value={session().input}
            onChange={(value) => setInput(id, value)}
            placeholder={pick("选择或输入视频 / GIF 路径…", "Choose or enter a video / GIF path…")}
            class="flex-1 max-w-[520px]"
            testID="vtg-input"
          />
          <Btn
            variant="action"
            onPress={() => void chooseInputFile(id)}
            class="h-7 px-2"
            testID="vtg-pick"
          >
            <Icon name="folder-open" size={12} />
            <Text class="text-[12px] text-muted-foreground">
              {pick("选择文件", "Choose file")}
            </Text>
          </Btn>
        </ConfigLine>
        <ConfigLine label={pick("片段", "Range")}>
          <Text class="text-[12px] text-muted-foreground">{pick("开始", "Start")}</Text>
          <SmallField
            value={params().start ?? "0"}
            onChange={(value) => setParam(id, "start", value)}
            class="w-20"
            testID="vtg-start"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("时长（秒）", "Duration (s)")}</Text>
          <SmallField
            value={params().duration ?? "3"}
            onChange={(value) => setParam(id, "duration", value)}
            class="w-20"
            testID="vtg-duration"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("帧率", "FPS")}</Text>
          <ChoiceSelect
            value={params().fps ?? "10"}
            choices={fpsChoices()}
            onChange={(value) => setParam(id, "fps", value)}
            testID="vtg-fps"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("宽度", "Width")}</Text>
          <ChoiceSelect
            value={params().width ?? "480"}
            choices={widthChoices()}
            onChange={(value) => setParam(id, "width", value)}
            testID="vtg-width"
          />
        </ConfigLine>
        <ConfigLine label={pick("输出路径", "Output")}>
          <SmallField
            value={params().output ?? "qraft-output.gif"}
            onChange={(value) => setParam(id, "output", value)}
            class="flex-1 max-w-[420px]"
            testID="vtg-output-path"
          />
          <Btn
            variant="action"
            onPress={() => void pickGifOutput(id)}
            class="h-7 px-2"
            testID="vtg-pick-output"
          >
            <Icon name="save" size={12} />
            <Text class="text-[12px] text-muted-foreground">{pick("选择…", "Browse…")}</Text>
          </Btn>
        </ConfigLine>
        <View class="w-full flex-row items-center gap-2">
          <Btn
            variant="primary"
            onPress={() => void runTool(id)}
            disabled={session().running}
            class="h-7 px-3"
            testID="vtg-convert"
          >
            <Icon name="play" size={12} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">
              {session().running ? pick("转换中…", "Converting…") : pick("转换为 GIF", "Convert to GIF")}
            </Text>
          </Btn>
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="vtg-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn
            variant="ghost"
            onPress={() => {
              clearInput(id);
              clearOutput(id);
            }}
            class="h-7 px-2"
            testID="vtg-clear"
          >
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
          <View class="flex-1" />
          <Text class="text-[12px] font-mono text-muted-foreground">
            {session().running
              ? pick("编码中…", "Encoding…")
              : session().elapsedMs > 0
                ? `${session().elapsedMs.toFixed(0)} ms`
                : pick("就绪", "Ready")}
          </Text>
        </View>
      </View>
      <If when={error() !== ""}>
        <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="vtg-error">
          <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
        </View>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-3 p-3">
          <If when={session().input.trim() === "" && dataUri() === ""}>
            <View class="w-full h-[200px] flex-row" testID="vtg-dropzone-wrap">
              <DropZone
                testID="vtg-dropzone"
                active={vtgDragOver()}
                label={pick("拖放视频或 GIF 到此处", "Drop a video or GIF here")}
                hint={pick(
                  "或点击选择文件 · 支持 MP4 / MOV / AVI / WMV / MKV / WebM / GIF",
                  "or click to choose a file · MP4 / MOV / AVI / WMV / MKV / WebM / GIF",
                )}
                onPick={() => void chooseInputFile(id)}
              />
            </View>
          </If>
          <If when={dataUri() !== ""}>
            <View
              class="w-full flex-row flex-wrap items-start gap-3"
              testID="vtg-preview"
            >
              <Image
                src={dataUri()}
                style={{ width: 240, height: 180 }}
                class="rounded-[8px] border border-border"
              />
              <View class="flex-col gap-1">
                <Text class="text-[12px] font-medium text-foreground" testID="vtg-result-info">
                  {info()}
                </Text>
                <Text class="text-[11px] font-mono text-muted-foreground">
                  {extra().outputPath ?? params().output ?? ""}
                </Text>
                <Btn
                  variant="action"
                  onPress={() => void saveOutput(id)}
                  class="h-7 px-2 w-fit"
                  testID="vtg-save"
                >
                  <Icon name="download" size={12} />
                  <Text class="text-[12px] text-muted-foreground">
                    {pick("另存为…", "Save as…")}
                  </Text>
                </Btn>
              </View>
            </View>
          </If>
          <View class="w-full flex-col">
            <PanelHeader title={pick("结果说明", "Result")}>
              <SendToMenu id={id} text={() => sessionOf(id).output} />
              <Btn
                variant="action"
                onPress={() => void copyOutput(id)}
                class="h-[22px] px-1.5"
                testID="vtg-copy"
              >
                <Icon name="copy" size={12} />
                <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
              </Btn>
            </PanelHeader>
            <View class="w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                readonly
                value={error() !== "" ? "" : session().output}
                placeholder={pick(
                  "选择视频后点击「转换为 GIF」",
                  "Choose a video then press Convert to GIF",
                )}
                testID="vtg-output"
                class={`${INPUT_CLASS} h-[140px]`}
              />
            </View>
          </View>
        </View>
      </Scroll>
    </View>
  );
}
