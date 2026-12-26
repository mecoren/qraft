//! 专用图像 / 二维码视图：二维码生成与读取、图片格式转换 / PNG 压缩 / 色盲模拟 / 元数据。

import { Image, Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup, Select } from "nsh/base";

import * as api from "../api";
import { bytesToBase64, readClipboardImageBytes } from "../clipboard-image";
import { consumeHandoff, handoff } from "../handoff";
import { pick, t, tFmt } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import { charCount } from "./shared";
import { shell, toast, toastError } from "../state";
import {
  chooseInputFile,
  clearInput,
  clearOutput,
  copyOutput,
  copyText,
  fillSample,
  loadInputFile,
  runTool,
  saveOutput,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
  runWithParams,
  type ToolSession,
} from "../tool-session";
import { Btn, Icon, SmallField, Tip, Toggle } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";

/** 输入是否指向图片（路径扩展名或 data URI）——二维码输入图片时自动切到读取模式。 */
function looksLikeImageInput(value: string): boolean {
  const trimmed = value.trim();
  if (trimmed === "") return false;
  if (trimmed.startsWith("data:image/")) return true;
  return /\.(png|jpe?g|gif|webp|bmp|tiff?)$/i.test(trimmed);
}

/** 剪贴板图片 → 写入数据目录并把路径作为当前工具输入（对齐 Tauri 图片工具读剪贴板）。 */
async function pasteClipboardImage(
  toolId: string,
  params: Record<string, string> = {},
): Promise<void> {
  try {
    const bytes = await readClipboardImageBytes();
    if (!bytes) {
      toast("info", pick("剪贴板中没有图片", "No image on the clipboard"));
      return;
    }
    const dir = shell().paths.configDir.replace(/[\\/]+$/, "");
    const path = `${dir}/clipboard-image-${Date.now()}.png`;
    await api.request("files.save_base64", { path, data: bytesToBase64(bytes) });
    if (Object.keys(params).length > 0) {
      runWithParams(toolId, path, params);
    } else {
      await loadInputFile(toolId, path);
    }
    toast("success", pick("已粘贴剪贴板图片", "Pasted clipboard image"));
  } catch (error) {
    toastError(error);
  }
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
        <View class="h-7 min-w-[110px] max-w-[200px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent">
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
}) {
  return (
    <View class="flex-row items-center gap-1.5">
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

/* ------------------------------- 二维码 ------------------------------- */

const qrDragOver = signal(false);

/** 按指定格式导出二维码（不改变当前预览格式）：PNG 写原始字节，SVG 写文本。 */
async function exportQrCode(id: string, kind: "png" | "svg"): Promise<void> {
  const session = sessionOf(id);
  if (session.input.trim() === "") {
    toast("info", pick("请输入要编码的内容", "Enter content to encode"));
    return;
  }
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id,
      input: session.input,
      params: { ...session.params, action: "generate", format: kind },
    });
    if (!result.ok) {
      toastError(result.error ?? pick("二维码生成失败", "QR generation failed"));
      return;
    }
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("导出二维码", "Export QR code"),
      defaultName: kind === "png" ? "qrcode.png" : "qrcode.svg",
      filterName: kind.toUpperCase(),
      extensions: [kind],
    });
    if (!path) return;
    if (kind === "png") {
      await api.request("files.save_base64", { path, data: result.output.trim() });
    } else {
      await api.request("tools.save", { id, output: result.output, path });
    }
    toast("success", pick("已导出二维码", "QR code exported"));
  } catch (error) {
    toastError(error);
  }
}

export function QrCodeView(props: { entry: api.CatalogEntry }) {
  const id = "qrcode_tool";
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const action = () => session().params.action ?? "generate";
  const format = () => session().params.format ?? "svg";
  const previewSrc = () => {
    if (session().preview) return session().preview?.dataUri ?? "";
    const output = session().output.trim();
    if (output.startsWith("data:image/")) return output;
    return "";
  };
  const run = () => void runTool(id);
  return (
    <View
      class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden"
      onFileDrop={({ uris }) => {
        const path = (uris ?? [])
          .map((uri) => api.decodeDropUri(uri))
          .find((item) => item !== "");
        if (!path) return;
        qrDragOver.set(false);
        runWithParams(id, path, { action: "read" });
      }}
      onFileDragEnter={() => qrDragOver.set(true)}
      onFileDragLeave={() => qrDragOver.set(false)}
    >
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row flex-wrap items-center gap-x-3 gap-y-2">
          <Seg
            value={action()}
            options={[
              { value: "generate", label: pick("生成", "Generate") },
              { value: "read", label: pick("读取", "Read") },
            ]}
            onChange={(value) => setParam(id, "action", value)}
            testIDPrefix="qr-action"
          />
          <If when={action() === "generate"}>
            <Seg
              value={format()}
              options={[
                { value: "svg", label: "SVG" },
                { value: "png", label: "PNG" },
              ]}
              onChange={(value) => setParam(id, "format", value)}
              testIDPrefix="qr-format"
            />
          </If>
          <View class="flex-1" />
          <Btn
            variant="primary"
            onPress={run}
            disabled={session().running}
            class="h-7 px-3"
            testID="qr-run"
          >
            <Icon name="play" size={12} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">{pick("执行", "Run")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="qr-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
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
          <PanelHeader title={action() === "generate" ? pick("二维码内容", "QR content") : pick("图片路径 / Base64", "Image path / Base64")}>
            <Btn
              variant="action"
              onPress={() => void pasteClipboardImage(id, { action: "read" })}
              class="h-[22px] px-1.5"
              testID="qr-paste"
            >
              <Icon name="image" size={12} />
              <Text class="text-[12px] text-muted-foreground">
                {pick("粘贴图片", "Paste image")}
              </Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => {
                if (action() === "generate") setParam(id, "action", "read");
                void chooseInputFile(id);
              }}
              class="h-[22px] px-1.5"
              testID="qr-pick"
            >
              <Icon name="folder-open" size={12} />
              <Text class="text-[12px] text-muted-foreground">
                {pick("选择图片", "Choose image")}
              </Text>
            </Btn>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => {
                setInput(id, value);
                if (action() === "generate" && looksLikeImageInput(value)) {
                  setParam(id, "action", "read");
                }
              }}
              onSubmit={run}
              placeholder={
                action() === "generate"
                  ? pick("输入要编码的文本或 URL…", "Enter text or URL to encode…")
                  : pick("输入 PNG/JPEG 路径或 Base64…", "Enter PNG/JPEG path or Base64…")
              }
              testID="qr-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={action() === "generate" ? pick("二维码预览", "QR preview") : pick("解码结果", "Decoded text")}>
            <If when={action() === "generate"}>
              <Btn
                variant="action"
                onPress={() => void exportQrCode(id, "png")}
                disabled={session().input.trim() === ""}
                class="h-[22px] px-1.5 shrink-0"
                testID="qr-export-png"
                accessibilityLabel={pick("导出 PNG", "Export PNG")}
                tooltip={<Tip text={pick("导出 PNG", "Export PNG")} />}
              >
                <Icon name="download" size={12} />
                <Text class="text-[12px] text-muted-foreground">PNG</Text>
              </Btn>
              <Btn
                variant="action"
                onPress={() => void exportQrCode(id, "svg")}
                disabled={session().input.trim() === ""}
                class="h-[22px] px-1.5 shrink-0"
                testID="qr-export-svg"
                accessibilityLabel={pick("导出 SVG", "Export SVG")}
                tooltip={<Tip text={pick("导出 SVG", "Export SVG")} />}
              >
                <Icon name="download" size={12} />
                <Text class="text-[12px] text-muted-foreground">SVG</Text>
              </Btn>
            </If>
            <SendToMenu id={id} text={() => session().output} />
            <Btn
              variant="action"
              onPress={() => void saveOutput(id)}
              class="h-[22px] px-1.5"
              testID="qr-save"
            >
              <Icon name="save" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("保存结果")}</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="qr-copy"
            >
              <Icon name="copy" size={12} />
            </Btn>
          </PanelHeader>
          <If when={session().error !== null}>
            <Text
              class="shrink-0 text-[12px] text-destructive px-3 py-1.5 border-b border-border"
              testID="qr-error"
            >
              {`${t("错误")}: ${session().error ?? ""}`}
            </Text>
          </If>
          <If when={action() === "generate" && previewSrc() !== ""}>
            <View
              class="flex-1 min-h-0 w-full flex-col items-center justify-center gap-2 p-3"
              testID="qr-preview"
            >
              <Image
                src={previewSrc()}
                style={{ width: 220, height: 220 }}
                class="rounded-[6px] border border-border"
              />
              <Text class="text-[11px] font-mono text-muted-foreground">
                {`${format().toUpperCase()} · ${charCount(session().output)} ${pick("字符", "chars")}`}
              </Text>
            </View>
          </If>
          <If when={action() === "read" || previewSrc() === ""}>
            <View class="flex-1 min-h-0 w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                readonly
                value={action() === "read" ? session().output : session().output}
                placeholder={
                  action() === "read"
                    ? pick("识别出的文本会显示在这里", "Decoded text appears here")
                    : pick("生成结果会显示在这里", "Generated output appears here")
                }
                testID="qr-output"
                class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
              />
            </View>
          </If>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- 图片工具 ------------------------------- */

interface BatchRow {
  path: string;
  status: "done" | "error";
  output: string;
  error: string;
  elapsedMs: number;
  saving: number | null;
}

/** 图片压缩节省百分比（负值表示变大；无字节统计返回 null）。 */
function imageSaving(extra: Record<string, unknown> | null | undefined): number | null {
  const input = Number(extra?.inputBytes ?? 0);
  const output = Number(extra?.outputBytes ?? 0);
  if (!(input > 0) || !(output > 0)) return null;
  return Math.round((1 - output / input) * 100);
}

/** 把图片 data URI 另存为文件（色盲对比各格与 PNG 原图/结果对比使用）。 */
async function saveImageDataUri(dataUri: string, defaultName: string): Promise<void> {
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("另存为", "Save as"),
      defaultName,
      filterName: "PNG",
      extensions: ["png"],
    });
    if (!path) return;
    const comma = dataUri.indexOf(",");
    await api.request("files.save_base64", {
      path,
      data: comma >= 0 ? dataUri.slice(comma + 1) : dataUri,
    });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

const batchRows = signal<BatchRow[]>([]);
const batchRunning = signal(false);

async function runImageBatch(toolId: string, params: Record<string, string>): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: pick("选择图片", "Choose images"),
      filterName: "Image",
      extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif"],
      multiple: true,
    });
    if (paths.length === 0) return;
    batchRunning.set(true);
    const rows: BatchRow[] = [];
    for (const path of paths) {
      try {
        const result = await api.request<api.ToolRunResult>("tools.run", {
          id: toolId,
          input: path,
          params,
        });
        const extraObj = (result.extra ?? null) as Record<string, unknown> | null;
        rows.push({
          path,
          status: result.ok ? "done" : "error",
          output: result.output,
          error: result.error ?? "",
          elapsedMs: result.elapsedMs,
          saving: imageSaving(extraObj),
        });
      } catch (error) {
        rows.push({
          path,
          status: "error",
          output: "",
          error: error instanceof Error ? error.message : String(error),
          elapsedMs: 0,
          saving: null,
        });
      }
      batchRows.set([...rows]);
    }
    batchRunning.set(false);
  } catch (error) {
    batchRunning.set(false);
    batchRows.set([
      {
        path: "",
        status: "error",
        output: "",
        error: error instanceof Error ? error.message : String(error),
        elapsedMs: 0,
        saving: null,
      },
    ]);
  }
}

async function saveBatchOutput(row: BatchRow): Promise<void> {
  const ext = api.extensionOf(row.path) || "png";
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("另存为", "Save as"),
      defaultName: api.fileTitle(row.path).replace(/\.[^.]+$/, "") + "-out." + ext,
      filterName: "Image",
      extensions: ["png", "jpg", "jpeg", "webp", "bmp"],
    });
    if (!path) return;
    await api.request("files.save_base64", { path, data: row.output });
  } catch {
    /* 保存失败由下次操作反馈 */
  }
}

/** 批量另存到目录：统一选择输出文件夹后逐张写入，重名自动追加序号。 */
async function saveBatchToDirectory(
  toolId: string,
  params: Record<string, string>,
): Promise<void> {
  const done = batchRows().filter((row) => row.status === "done" && row.output);
  if (done.length === 0) {
    toast("info", pick("没有可保存的批量结果", "No batch results to save"));
    return;
  }
  try {
    const dir = await api.request<string | null>("files.pick_folder", {
      title: pick("选择输出目录", "Choose output folder"),
    });
    if (!dir) return;
    const used = new Set<string>();
    let saved = 0;
    for (const row of done) {
      const base = api.fileTitle(row.path).replace(/\.[^.]+$/, "") || "image";
      let ext = api.extensionOf(row.path) || "png";
      if (toolId === "image_converter") {
        const format = params.format ?? "png";
        ext = format === "jpeg" ? "jpg" : format;
      } else if (toolId === "png_compressor" || toolId === "color_blindness_simulator") {
        ext = "png";
      }
      let name = `${base}-out.${ext}`;
      let suffix = 2;
      while (used.has(name)) {
        name = `${base}-out-${suffix}.${ext}`;
        suffix += 1;
      }
      used.add(name);
      const target = `${dir.replace(/[\\/]+$/, "")}/${name}`;
      await api.request("files.save_base64", { path: target, data: row.output });
      saved += 1;
    }
    toast("success", pick(`已另存 ${saved} 个文件到目录`, `Saved ${saved} files to folder`));
  } catch (error) {
    toast("error", error instanceof Error ? error.message : String(error));
  }
}

function MetaRows(props: { rows: Array<{ label: string; value: string }>; testID?: string }) {
  return (
    <View class="w-full flex-col gap-1" testID={props.testID}>
      <Each of={props.rows} key={(row) => row.label}>
        {(row) => (
          <View class="w-full flex-row items-start gap-2 px-2 py-1 rounded-[6px] hover:bg-accent">
            <Text class="w-[140px] shrink-0 text-[12px] text-muted-foreground">{row().label}</Text>
            <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">
              {row().value}
            </Text>
            <Btn
              variant="action"
              onPress={() => void copyText(row().value)}
              class="h-[20px] px-1"
            >
              <Icon name="copy" size={11} />
            </Btn>
          </View>
        )}
      </Each>
    </View>
  );
}

function ImageMetaView(props: { entry: api.CatalogEntry; session: () => ToolSession }) {
  const id = "image_metadata";
  const extra = () => (props.session().extra as Record<string, unknown> | null) ?? {};
  const inputFileName = () => {
    const input = props.session().input.trim();
    if (input === "" || input.startsWith("data:") || !api.pathIsFile(input)) return "";
    return api.fileTitle(input);
  };
  const baseRows = () => {
    const data = extra();
    return [
      ...(inputFileName()
        ? [{ label: pick("文件名", "File name"), value: inputFileName() }]
        : []),
      { label: pick("格式", "Format"), value: String(data.formatLabel ?? data.format ?? "") },
      {
        label: pick("尺寸", "Dimensions"),
        value: `${data.width ?? 0} × ${data.height ?? 0}`,
      },
      { label: pick("位深", "Bit depth"), value: String(data.bitDepth ?? "") },
      { label: pick("颜色", "Color"), value: String(data.colorInfo ?? "") },
      { label: pick("DPI", "DPI"), value: String(data.dpi ?? "") },
      {
        label: pick("交错", "Interlaced"),
        value: data.interlaced === true ? pick("是", "Yes") : pick("否", "No"),
      },
      {
        label: pick("动画", "Animated"),
        value: data.animate === true ? pick("是", "Yes") : pick("否", "No"),
      },
      { label: pick("帧数", "Frames"), value: String(data.frameCount ?? "") },
      {
        label: pick("透明", "Transparency"),
        value: data.transparency === true ? pick("是", "Yes") : pick("否", "No"),
      },
      ...(data.backgroundColor
        ? [{ label: pick("背景色", "Background"), value: String(data.backgroundColor) }]
        : []),
      { label: pick("文件大小", "File size"), value: api.formatBytes(Number(data.fileSize ?? 0)) },
    ];
  };
  const exif = () =>
    (extra().exif as Array<{ tag: string; name: string; value: string }> | undefined) ?? [];
  const texts = () =>
    (extra().textEntries as Array<{ keyword: string; text: string; compressed?: boolean }> | undefined) ?? [];
  const chunks = () =>
    (extra().pngChunks as Array<{ type: string; bytes: number }> | undefined) ?? [];
  return (
    <View class="flex-1 min-h-0 w-full flex-col">
      <PanelHeader title={pick("元数据", "Metadata")}>
        <Btn
          variant="action"
          onPress={() => void copyOutput(id)}
          class="h-[22px] px-1.5"
          testID="img-meta-copy"
        >
          <Icon name="copy" size={12} />
          <Text class="text-[12px] text-muted-foreground">
            {pick("复制报告", "Copy report")}
          </Text>
        </Btn>
      </PanelHeader>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-3 p-2" testID="img-meta-rows">
          <MetaRows rows={baseRows()} testID="img-meta-base" />
          <If when={exif().length > 0}>
            <View class="w-full flex-col gap-1">
              <Text class="text-[12px] font-medium text-foreground">
                {`EXIF (${exif().length})`}
              </Text>
              <MetaRows
                rows={exif().map((item) => ({ label: `${item.name} · ${item.tag}`, value: item.value }))}
              />
            </View>
          </If>
          <If when={texts().length > 0}>
            <View class="w-full flex-col gap-1">
              <Text class="text-[12px] font-medium text-foreground">
                {`${pick("文本块", "Text entries")} (${texts().length})`}
              </Text>
              <MetaRows
                rows={texts().map((item) => ({
                  label: item.keyword,
                  value: item.compressed ? `${item.text} (zlib)` : item.text,
                }))}
              />
            </View>
          </If>
          <If when={chunks().length > 0}>
            <View class="w-full flex-col gap-1">
              <Text class="text-[12px] font-medium text-foreground">
                {`PNG Chunks (${chunks().length})`}
              </Text>
              <MetaRows
                rows={chunks().map((item) => ({
                  label: item.type,
                  value: `${item.bytes} ${pick("字节", "bytes")}`,
                }))}
              />
            </View>
          </If>
          <If when={String(extra().error ?? "") !== ""}>
            <Text class="text-[12px] text-warning">{String(extra().error ?? "")}</Text>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

function ImageWorkbench(props: {
  entry: api.CatalogEntry;
  toolId:
    | "image_converter"
    | "png_compressor"
    | "color_blindness_simulator"
    | "image_metadata";
}) {
  const id = props.toolId;
  useHandoffTool(id);
  const spec = () => toolSpec(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const opt = (key: string) => spec().options.find((option) => option.key === key);
  const previewSrc = () => session().preview?.dataUri ?? "";
  const startBatch = () => void runImageBatch(id, { ...params() });
  const stats = () => {
    const data = extra();
    if (session().error) return `${t("错误")}: ${session().error}`;
    if (session().running) return pick("运行中…", "Running…");
    const parts: string[] = [];
    if (data.width && data.height) parts.push(`${Number(data.width)}×${Number(data.height)}`);
    if (data.inputBytes && data.outputBytes) {
      parts.push(
        `${api.formatBytes(Number(data.inputBytes))} → ${api.formatBytes(Number(data.outputBytes))}`,
      );
    } else if (data.outputBytes) {
      parts.push(api.formatBytes(Number(data.outputBytes)));
    }
    if (id === "png_compressor") {
      const pct = imageSaving(data);
      if (pct !== null) {
        parts.push(
          pct >= 0
            ? tFmt("tools.png_compressor.saving_percent", [String(pct)])
            : pick(`增大 ${-pct}%`, `grew ${-pct}%`),
        );
      }
    }
    if (session().elapsedMs > 0) parts.push(`${session().elapsedMs.toFixed(2)} ms`);
    return parts.join(" · ") || pick("就绪", "Ready");
  };
  const supportsBatch = id === "image_converter" || id === "png_compressor";
  const bgPresets = (): api.ChoiceSpec[] => {
    const items: Array<[string, string, string]> = [
      ["#ffffff", "白色", "White"],
      ["#000000", "黑色", "Black"],
      ["#f5f5f5", "浅灰", "Light gray"],
      ["#1e1e1e", "深灰", "Dark gray"],
      ["#5e6ad2", "靛蓝", "Indigo"],
    ];
    return items.map(([value, zh, en]) => {
      const label = pick(zh, en);
      return { value, zh: label, en: label };
    });
  };
  return (
    <View
      class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden"
      testID="img-workbench"
      onFileDrop={({ uris }) => {
        const path = (uris ?? [])
          .map((uri) => api.decodeDropUri(uri))
          .find((item) => item !== "");
        if (!path) return;
        setInput(id, path);
        if (!spec().live) void runTool(id);
      }}
    >
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row flex-wrap items-center gap-x-3 gap-y-2">
          <If when={id === "image_converter"}>
            <Text class="text-[12px] text-muted-foreground">{pick("格式", "Format")}</Text>
            <ChoiceSelect
              value={params().format ?? "png"}
              choices={opt("format")?.choices ?? []}
              onChange={(value) => setParam(id, "format", value)}
              testID="img-format"
            />
            <If when={["jpeg", "webp", "jpg"].includes(params().format ?? "png")}>
              <Text class="text-[12px] text-muted-foreground">{pick("质量", "Quality")}</Text>
              <SmallField
                value={params().quality ?? "92"}
                onChange={(value) => setParam(id, "quality", value.replace(/\D/g, ""))}
                class="w-[60px] text-right font-mono"
                testID="img-quality"
              />
              <Flag
                checked={params().bg_enabled === "true"}
                label={pick("背景合成", "Background")}
                onChange={(checked) => setParam(id, "bg_enabled", checked ? "true" : "false")}
              />
              <If when={params().bg_enabled === "true"}>
                <SmallField
                  value={params().bg_color ?? "#ffffff"}
                  onChange={(value) => setParam(id, "bg_color", value)}
                  class="w-[92px] font-mono"
                  testID="img-bg-color"
                />
                <ChoiceSelect
                  value={params().bg_color ?? "#ffffff"}
                  choices={bgPresets()}
                  onChange={(value) => setParam(id, "bg_color", value)}
                  testID="img-bg-preset"
                />
              </If>
            </If>
            <Text class="text-[12px] text-muted-foreground">{pick("缩放 %", "Scale %")}</Text>
            <SmallField
              value={params().scale ?? "100"}
              onChange={(value) => setParam(id, "scale", value.replace(/\D/g, ""))}
              class="w-[60px] text-right font-mono"
              testID="img-scale"
            />
            <Text class="text-[12px] text-muted-foreground">{pick("宽度", "Width")}</Text>
            <SmallField
              value={params().width ?? "0"}
              onChange={(value) => setParam(id, "width", value.replace(/\D/g, ""))}
              class="w-[60px] text-right font-mono"
              testID="img-width"
            />
          </If>
          <If when={id === "png_compressor"}>
            <Seg
              value={params().mode ?? "lossless"}
              options={[
                { value: "lossless", label: pick("无损", "Lossless") },
                { value: "lossy", label: pick("有损", "Lossy") },
              ]}
              onChange={(value) => setParam(id, "mode", value)}
              testIDPrefix="png-mode"
            />
            <If when={(params().mode ?? "lossless") === "lossless"}>
              <ChoiceSelect
                value={params().level ?? "2"}
                choices={opt("level")?.choices ?? []}
                onChange={(value) => setParam(id, "level", value)}
                testID="png-level"
              />
            </If>
            <If when={params().mode === "lossy"}>
              <ChoiceSelect
                value={params().colors ?? "192"}
                choices={opt("colors")?.choices ?? []}
                onChange={(value) => setParam(id, "colors", value)}
                testID="png-colors"
              />
              <Flag
                checked={params().dither === "true"}
                label={pick("抖动", "Dither")}
                onChange={(checked) => setParam(id, "dither", checked ? "true" : "false")}
              />
            </If>
          </If>
          <If when={id === "color_blindness_simulator"}>
            <ChoiceSelect
              value={params().mode ?? "deuteranopia"}
              choices={opt("mode")?.choices ?? []}
              onChange={(value) => setParam(id, "mode", value)}
              testID="blind-mode"
            />
          </If>
          <View class="flex-1" />
          <Btn
            variant="primary"
            onPress={() => void runTool(id)}
            disabled={session().running}
            class="h-7 px-3"
            testID="img-run"
          >
            <Icon name="play" size={12} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">{pick("执行", "Run")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="img-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn
            variant="ghost"
            onPress={() => void pasteClipboardImage(id)}
            class="h-7 px-2"
            testID="img-paste"
          >
            <Icon name="image" size={12} />
            <Text class="text-[12px] text-foreground">{pick("粘贴图片", "Paste image")}</Text>
          </Btn>
          <If when={supportsBatch}>
            <Btn
              variant="ghost"
              onPress={() => {
                clearInput(id);
                clearOutput(id);
              }}
              class="h-7 px-2"
              testID="img-clear"
            >
              <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
            </Btn>
            <Btn
              variant="ghost"
              onPress={startBatch}
              disabled={batchRunning()}
              class="h-7 px-2"
              testID="img-batch"
            >
              <Icon name="boxes" size={12} />
              <Text class="text-[12px] text-foreground">
                {batchRunning() ? pick("批处理中…", "Batch…") : pick("批量", "Batch")}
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
          <PanelHeader title={pick("图片路径 / Base64", "Image path / Base64")}>
            <Btn
              variant="action"
              onPress={() => void chooseInputFile(id)}
              class="h-[22px] px-1.5"
              testID="img-pick"
            >
              <Icon name="folder-open" size={12} />
              <Text class="text-[12px] text-muted-foreground">
                {pick("选择图片", "Choose image")}
              </Text>
            </Btn>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => {
                setInput(id, value);
                if (!spec().live) {
                  /* png_compressor 手动执行 */
                }
              }}
              placeholder={spec().placeholder}
              testID="img-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
          <If when={batchRows().length > 0}>
            <View class="shrink-0 w-full max-h-[180px] flex-col border-t border-border">
              <View class="h-7 shrink-0 flex-row items-center gap-2 px-2">
                <Text class="flex-1 text-[12px] font-medium text-foreground">
                  {`${pick("批量结果", "Batch")} (${batchRows().length})`}
                </Text>
                <Btn
                  variant="action"
                  onPress={() => void saveBatchToDirectory(id, params())}
                  class="h-[20px] px-1.5"
                  testID="img-batch-save-dir"
                >
                  <Icon name="folder-open" size={11} />
                  <Text class="text-[11px] text-muted-foreground">
                    {pick("另存目录", "Save all")}
                  </Text>
                </Btn>
                <Btn
                  variant="action"
                  onPress={() => batchRows.set([])}
                  class="h-[20px] px-1"
                >
                  <Icon name="x" size={11} />
                </Btn>
              </View>
              <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
                <View class="w-full flex-col gap-1 px-2 pb-2">
                  <Each of={batchRows()} key={(row, index) => `${index}-${row.path}`}>
                    {(row) => (
                      <View class="w-full flex-row items-center gap-2 px-1.5 py-1 rounded-[5px] bg-background border border-border">
                        <View
                          class={`size-1.5 shrink-0 rounded-full ${
                            row().status === "done" ? "bg-success" : "bg-destructive"
                          }`}
                        />
                        <Text class="flex-1 min-w-0 text-[11px] font-mono text-foreground truncate">
                          {api.fileTitle(row().path)}
                        </Text>
                        <Text class="text-[10px] font-mono text-muted-foreground">
                          {row().status === "done"
                            ? `${row().elapsedMs.toFixed(0)} ms${
                                row().saving !== null ? ` · ${row().saving}%` : ""
                              }`
                            : pick("失败", "Failed")}
                        </Text>
                        <If when={row().status === "done"}>
                          <Btn
                            variant="action"
                            onPress={() => void saveBatchOutput(row())}
                            class="h-[20px] px-1"
                          >
                            <Icon name="save" size={11} />
                          </Btn>
                        </If>
                      </View>
                    )}
                  </Each>
                </View>
              </Scroll>
            </View>
          </If>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <If when={id === "image_metadata"} else={
            <If when={id === "color_blindness_simulator"} else={
              <ImageOutput
                sim={session}
                entry={props.entry}
                testID="img-preview"
                compare={id === "png_compressor"}
              />
            }>
              <ColorBlindnessOutput sim={session} testID="img-preview" />
            </If>
          }>
            <ImageMetaView entry={props.entry} session={session} />
          </If>
          <View class="h-[26px] shrink-0 w-full flex-row items-center gap-2 px-3 border-t border-border">
            <Text class="flex-1 text-[11px] font-mono text-muted-foreground truncate" testID="img-stats">
              {stats()}
            </Text>
            <SendToMenu id={id} text={() => session().output} />
            <If when={id !== "image_metadata"}>
              <Btn
                variant="action"
                onPress={() => void saveOutput(id)}
                class="h-[20px] px-1.5"
                testID="img-save"
              >
                <Icon name="save" size={11} />
                <Text class="text-[11px] text-muted-foreground">{pick("保存", "Save")}</Text>
              </Btn>
              <Btn
                variant="action"
                onPress={() => void copyOutput(id)}
                class="h-[20px] px-1.5"
                testID="img-copy"
              >
                <Icon name="copy" size={11} />
              </Btn>
            </If>
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

function ImageOutput(props: {
  sim: () => ToolSession;
  entry: api.CatalogEntry;
  testID: string;
  compare?: boolean;
}) {
  const preview = () => props.sim().preview;
  const extra = () => (props.sim().extra as Record<string, unknown> | null) ?? {};
  const src = () => preview()?.dataUri ?? "";
  const original = () =>
    typeof extra().originalDataUri === "string" ? (extra().originalDataUri as string) : "";
  const showCompare = () => Boolean(props.compare) && original() !== "";
  const savingLabel = () => {
    if (!props.compare) return "";
    const pct = imageSaving(extra());
    if (pct === null) return "";
    return pct >= 0
      ? tFmt("tools.png_compressor.saving_percent", [String(pct)])
      : pick(`增大 ${-pct}%`, `grew ${-pct}%`);
  };
  return (
    <>
      <PanelHeader
        title={
          props.compare
            ? pick("原图 / 压缩结果对比", "Original / compressed compare")
            : pick("输出预览", "Output preview")
        }
      >
        <Text class="text-[11px] font-mono text-muted-foreground">
          {preview()
            ? `${preview()?.width ?? 0}×${preview()?.height ?? 0} · ${api.formatBytes(
                preview()?.encodedLen ?? 0,
              )}${savingLabel() ? ` · ${savingLabel()}` : ""}`
            : ""}
        </Text>
      </PanelHeader>
      <View class="flex-1 min-h-0 w-full items-center justify-center p-4" testID={props.testID}>
        <If
          when={src() !== ""}
          else={
            <View class="flex-col items-center gap-2">
              <Icon name="image" size={30} color="muted-foreground" />
              <Text class="text-[12px] text-muted-foreground">
                {props.sim().running
                  ? pick("处理中…", "Processing…")
                  : pick("选择图片并执行后显示预览", "Choose an image and run to preview")}
              </Text>
            </View>
          }
        >
          <If
            when={showCompare()}
            else={
              <Image
                src={src()}
                style={{ width: 280, height: 200 }}
                class="rounded-[6px] border border-border"
              />
            }
          >
            <View class="w-full flex-row flex-wrap items-start justify-center gap-3">
              <View
                class="flex-col items-center gap-1.5 p-2 rounded-[8px] border border-border bg-background"
                testID="png-original"
              >
                <Text class="text-[12px] font-medium text-foreground">
                  {tFmt("tools.png_compressor.pane_original", [
                    api.formatBytes(Number(extra().inputBytes ?? 0)),
                  ])}
                </Text>
                <Image
                  src={original()}
                  style={{ width: 220, height: 160 }}
                  class="rounded-[6px] border border-border"
                />
                <Btn
                  variant="action"
                  onPress={() => void saveImageDataUri(original(), "original.png")}
                  class="h-[22px] px-1.5"
                  testID="png-save-original"
                >
                  <Icon name="save" size={12} />
                  <Text class="text-[11px] text-muted-foreground">
                    {pick("保存原图", "Save original")}
                  </Text>
                </Btn>
              </View>
              <View
                class="flex-col items-center gap-1.5 p-2 rounded-[8px] border border-border bg-background"
                testID="png-result"
              >
                <Text class="text-[12px] font-medium text-foreground">
                  {t("tools.png_compressor.pane_result")}
                </Text>
                <Image
                  src={src()}
                  style={{ width: 220, height: 160 }}
                  class="rounded-[6px] border border-border"
                />
                <Text class="text-[11px] font-mono text-muted-foreground" testID="png-saving">
                  {`${api.formatBytes(Number(extra().outputBytes ?? 0))} · ${savingLabel()}`}
                </Text>
              </View>
            </View>
          </If>
        </If>
      </View>
    </>
  );
}

function ColorBlindnessOutput(props: { sim: () => ToolSession; testID: string }) {
  const extra = () => (props.sim().extra as Record<string, unknown> | null) ?? {};
  const tiles = () => {
    const data = extra();
    const original = typeof data.original === "string" ? data.original : "";
    const variants = Array.isArray(data.variants)
      ? (data.variants as Array<{ mode?: string; dataUri?: string }>)
      : [];
    const list: Array<{ mode: string; label: string; src: string }> = [];
    if (original) {
      list.push({
        mode: "original",
        label: t("tools.color_blindness_simulator.original"),
        src: original,
      });
    }
    for (const mode of ["protanopia", "deuteranopia", "tritanopia"]) {
      const hit = variants.find((item) => item.mode === mode);
      if (hit && typeof hit.dataUri === "string") {
        list.push({
          mode,
          label: t(`tools.color_blindness_simulator.deficiency_${mode}`),
          src: hit.dataUri,
        });
      }
    }
    return list;
  };
  return (
    <>
      <PanelHeader title={pick("原图 + 3 种色盲模拟对比", "Original + 3 color blindness simulations")}>
        <Text class="text-[11px] font-mono text-muted-foreground" testID="blind-count">
          {`${tiles().length}`}
        </Text>
      </PanelHeader>
      <Scroll class="flex-1 min-h-0 w-full" testID="blind-grid" wheelMomentum>
        <View
          class={`w-full min-h-full flex-row flex-wrap ${
            tiles().length > 0 ? "items-start" : "items-center"
          } justify-center gap-3 p-3`}
          testID={props.testID}
        >
          <If
            when={tiles().length > 0}
            else={
              <View class="flex-col items-center justify-center gap-2 p-6">
                <Icon name="image" size={30} color="muted-foreground" />
                <Text class="text-[12px] text-muted-foreground">
                  {props.sim().running
                    ? pick("处理中…", "Processing…")
                    : pick(
                        "选择图片并执行后显示 2×2 对比",
                        "Choose an image and run to see the 2×2 comparison",
                      )}
                </Text>
              </View>
            }
          >
            <Each of={tiles()} key={(tile) => tile.mode}>
              {(tile) => {
                const item = tile();
                return (
                  <View
                    class="flex-col gap-1.5 p-2 rounded-[8px] border border-border bg-background"
                    testID={`blind-tile-${item.mode}`}
                  >
                    <View class="w-full flex-row items-center gap-2">
                      <Text class="flex-1 text-[12px] font-medium text-foreground">
                        {item.label}
                      </Text>
                      <Btn
                        variant="action"
                        onPress={() => void saveImageDataUri(item.src, `${item.mode}.png`)}
                        class="h-[22px] px-1.5"
                        accessibilityLabel={`${pick("保存", "Save")} ${item.label}`}
                        testID={`blind-save-${item.mode}`}
                      >
                        <Icon name="save" size={12} />
                      </Btn>
                    </View>
                    <Image
                      src={item.src}
                      style={{ width: 200, height: 150 }}
                      class="rounded-[6px] border border-border"
                    />
                  </View>
                );
              }}
            </Each>
          </If>
        </View>
      </Scroll>
    </>
  );
}

export function ImageConverterView(props: { entry: api.CatalogEntry }) {
  return <ImageWorkbench entry={props.entry} toolId="image_converter" />;
}

export function PngCompressorView(props: { entry: api.CatalogEntry }) {
  return <ImageWorkbench entry={props.entry} toolId="png_compressor" />;
}

export function ColorBlindnessView(props: { entry: api.CatalogEntry }) {
  return <ImageWorkbench entry={props.entry} toolId="color_blindness_simulator" />;
}

export function ImageMetadataView(props: { entry: api.CatalogEntry }) {
  return <ImageWorkbench entry={props.entry} toolId="image_metadata" />;
}
