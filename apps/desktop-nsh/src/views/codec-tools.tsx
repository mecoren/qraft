//! 编解码与压缩专用视图：AES 加解密、Basic Auth、GZip、HTML 实体。
//! 均在本机内存计算；AES / Basic Auth / HTML / GZip 支持自动运行与结构化结果。

import { Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import { toast, toastError } from "../state";
import {
  chooseInputFile,
  clearInput,
  clearOutput,
  copyOutput,
  copyText,
  fillSample,
  runTool,
  runWithParams,
  sessionOf,
  setInput,
  setParam,
} from "../tool-session";
import { Btn, Icon, SmallField } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";
import { ConfigLine, DropZone, Seg, fileBaseName, lineCount, useHandoffTool } from "./shared";

const INPUT_CLASS =
  "w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary";

function translateError(raw: string | null | undefined): string {
  if (!raw) return "";
  return raw.startsWith("tools.") ? t(raw) : raw;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function clearBoth(id: string): void {
  clearInput(id);
  clearOutput(id);
}

/* ------------------------------- AES 加解密 ------------------------------- */

export function AesCryptoView(props: { entry: api.CatalogEntry }) {
  const id = "aes_crypto";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const action = () => params().action ?? "encrypt";
  const error = () => translateError(session().error);
  const rawMode = () => params().mode === "raw";
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <ConfigLine label={pick("方向", "Direction")}>
          <Seg
            value={action()}
            options={[
              { value: "encrypt", label: pick("加密", "Encrypt") },
              { value: "decrypt", label: pick("解密", "Decrypt") },
            ]}
            onChange={(value) => setParam(id, "action", value)}
            testIDPrefix="dir"
          />
        </ConfigLine>
        <ConfigLine label={pick("密钥来源", "Key source")}>
          <Seg
            value={params().mode ?? "passphrase"}
            options={[
              { value: "passphrase", label: pick("口令派生", "Passphrase") },
              { value: "raw", label: pick("原始密钥", "Raw key") },
            ]}
            onChange={(value) => setParam(id, "mode", value)}
            testIDPrefix="key-source"
          />
        </ConfigLine>
        <ConfigLine label={rawMode() ? pick("原始密钥", "Raw key") : pick("口令", "Passphrase")}>
          <SmallField
            masked
            value={params().key ?? ""}
            onChange={(value) => setParam(id, "key", value)}
            placeholder={
              rawMode()
                ? pick("hex 64 位或 base64 44 字符", "64-char hex or 44-char base64")
                : pick("输入口令…", "Enter passphrase…")
            }
            class="w-72 max-w-full"
            accessibilityLabel={rawMode() ? pick("原始密钥", "Raw key") : pick("口令", "Passphrase")}
            testID="aes-key"
          />
          <Text class="text-[11px] text-muted-foreground">
            {pick("AES-256-GCM · 仅本机内存计算", "AES-256-GCM · in-memory only")}
          </Text>
        </ConfigLine>
        <View class="w-full flex-row items-center gap-2">
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="aes-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => clearBoth(id)} class="h-7 px-2" testID="aes-clear">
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
          <PanelHeader
            title={
              action() === "decrypt"
                ? pick("密文信封", "Ciphertext envelope")
                : pick("明文", "Plaintext")
            }
          >
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${lineCount(session().input)} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder={
                action() === "decrypt"
                  ? pick("粘贴 Base64 密文信封…", "Paste the Base64 ciphertext envelope…")
                  : pick("输入要加密的明文…", "Enter plaintext to encrypt…")
              }
              testID="aes-input"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader
            title={
              action() === "decrypt"
                ? pick("明文结果", "Plaintext")
                : pick("密文信封", "Ciphertext envelope")
            }
          >
            <SendToMenu id={id} text={() => sessionOf(id).output} />
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="aes-copy"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={error() !== ""}>
            <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="aes-error">
              <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
            </View>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={error() !== "" ? "" : session().output}
              placeholder={pick("结果会显示在这里", "Output appears here")}
              testID="aes-output"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- Basic Auth ------------------------------- */

const authMode = signal<"encode" | "decode">("encode");
const authUser = signal("");
const authPass = signal("");
const authEncoded = signal("");
const authOutput = signal("");
const authError = signal<string | null>(null);
const authDecoded = signal<{ user: string; pass: string } | null>(null);
const authSeq = { value: 0 };

async function runBasicAuth(): Promise<void> {
  const seq = ++authSeq.value;
  const mode = authMode();
  try {
    if (mode === "encode") {
      const user = authUser();
      const pass = authPass();
      if (user === "" || pass === "") {
        authOutput.set("");
        authError.set(null);
        authDecoded.set(null);
        return;
      }
      const result = await api.request<api.ToolRunResult>("tools.run", {
        id: "basic_auth_generator",
        input: "",
        params: { action: "encode", username: user, password: pass },
      });
      if (seq !== authSeq.value) return;
      if (result.ok) {
        authOutput.set(result.output);
        authError.set(null);
        authDecoded.set(null);
      } else {
        authOutput.set("");
        authError.set(translateError(result.error ?? t("运行失败")));
      }
    } else {
      const raw = authEncoded().trim();
      if (raw === "") {
        authOutput.set("");
        authError.set(null);
        authDecoded.set(null);
        return;
      }
      const result = await api.request<api.ToolRunResult>("tools.run", {
        id: "basic_auth_generator",
        input: raw,
        params: { action: "decode" },
      });
      if (seq !== authSeq.value) return;
      if (result.ok) {
        const extra = (result.extra as { username?: string; password?: string } | null) ?? null;
        authOutput.set(result.output);
        authDecoded.set({ user: extra?.username ?? "", pass: extra?.password ?? "" });
        authError.set(null);
      } else {
        authOutput.set("");
        authDecoded.set(null);
        authError.set(translateError(result.error ?? t("运行失败")));
      }
    }
  } catch (error) {
    if (seq !== authSeq.value) return;
    authOutput.set("");
    authDecoded.set(null);
    authError.set(error instanceof Error ? error.message : String(error));
  }
}

function clearBasicAuth(): void {
  authUser.set("");
  authPass.set("");
  authEncoded.set("");
  authOutput.set("");
  authError.set(null);
  authDecoded.set(null);
}

export function BasicAuthView(props: { entry: api.CatalogEntry }) {
  effect(() => {
    authMode();
    authUser();
    authPass();
    authEncoded();
    const timer = setTimeout(() => void runBasicAuth(), 180);
    return () => clearTimeout(timer);
  });
  const mode = () => authMode();
  const error = () => translateError(authError());
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <ConfigLine label={pick("方向", "Direction")}>
          <Seg
            value={mode()}
            options={[
              { value: "encode", label: pick("生成", "Encode") },
              { value: "decode", label: pick("解码", "Decode") },
            ]}
            onChange={(value) => authMode.set(value as "encode" | "decode")}
            testIDPrefix="dir"
          />
        </ConfigLine>
        <If when={mode() === "encode"}>
          <ConfigLine label={pick("用户名", "Username")}>
            <SmallField
              value={authUser()}
              onChange={authUser.set}
              placeholder={pick("输入用户名…", "Enter username…")}
              class="w-72 max-w-full"
              accessibilityLabel={pick("用户名", "Username")}
              testID="auth-user"
            />
          </ConfigLine>
          <ConfigLine label={pick("密码", "Password")}>
            <SmallField
              masked
              value={authPass()}
              onChange={authPass.set}
              placeholder={pick("输入密码…", "Enter password…")}
              class="w-72 max-w-full"
              accessibilityLabel={pick("密码", "Password")}
              testID="auth-password"
            />
            <Text class="text-[11px] text-muted-foreground">
              {pick("仅本机内存计算，不落盘不上传", "Computed in memory only")}
            </Text>
          </ConfigLine>
        </If>
        <If when={mode() === "decode"}>
          <ConfigLine label={pick("凭据", "Encoded input")}>
            <SmallField
              value={authEncoded()}
              onChange={authEncoded.set}
              placeholder="Basic dXNlcjpwYXNz 或 dXNlcjpwYXNz"
              class="w-[420px] max-w-full font-mono"
              accessibilityLabel={pick("Authorization 头或 Base64", "Authorization header or Base64")}
              testID="auth-encoded-input"
            />
            <Text class="text-[11px] text-muted-foreground">
              {pick("接受 Authorization 前缀或裸 Base64", "Accepts Basic prefix or bare Base64")}
            </Text>
          </ConfigLine>
        </If>
        <View class="w-full flex-row items-center gap-2">
          <Btn variant="ghost" onPress={clearBasicAuth} class="h-7 px-2" testID="auth-clear">
            <Text class="text-[12px] text-foreground">{pick("清空", "Clear")}</Text>
          </Btn>
          <Text class="text-[11px] text-muted-foreground">
            {pick("本机计算，不落盘不上传", "Local-only computation")}
          </Text>
          <View class="flex-1" />
        </View>
      </View>
      <If when={mode() === "encode"}>
        <View class="flex-1 min-h-0 w-full flex-col">
          <PanelHeader title="Authorization">
            <SendToMenu id="basic_auth_generator" text={() => authOutput()} />
            <Btn
              variant="action"
              onPress={() => void copyText(authOutput())}
              class="h-[22px] px-1.5"
              testID="auth-copy"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={error() !== ""}>
            <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="auth-error">
              <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
            </View>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={error() !== "" ? "" : authOutput()}
              placeholder={pick("输入用户名和密码后自动生成", "Enter username and password to generate")}
              testID="auth-output"
              class={INPUT_CLASS}
            />
          </View>
        </View>
      </If>
      <If when={mode() === "decode"}>
        <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
          <View class="w-full flex-col gap-3 p-3">
            <If when={error() !== ""}>
              <View
                class="w-full rounded-[10px] border border-destructive bg-card p-3"
                testID="auth-decode-error"
              >
                <Text class="text-[12px] text-destructive">{error()}</Text>
              </View>
            </If>
            <If when={error() === ""}>
              <View class="w-full flex-col gap-2 rounded-[10px] border border-border bg-background p-3">
                <View class="w-full flex-row items-center gap-2">
                  <Text class="w-24 shrink-0 text-[12px] text-muted-foreground">
                    {pick("用户名", "Username")}
                  </Text>
                  <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground" testID="auth-decoded-user">
                    {authDecoded()?.user || "-"}
                  </Text>
                  <Btn
                    variant="action"
                    onPress={() => void copyText(authDecoded()?.user ?? "")}
                    class="h-[22px] px-1"
                    accessibilityLabel={t("复制")}
                  >
                    <Icon name="copy" size={12} />
                  </Btn>
                </View>
                <View class="w-full flex-row items-center gap-2">
                  <Text class="w-24 shrink-0 text-[12px] text-muted-foreground">
                    {pick("密码", "Password")}
                  </Text>
                  <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground" testID="auth-decoded-password">
                    {authDecoded()?.pass || "-"}
                  </Text>
                  <Btn
                    variant="action"
                    onPress={() => void copyText(authDecoded()?.pass ?? "")}
                    class="h-[22px] px-1"
                    accessibilityLabel={t("复制")}
                  >
                    <Icon name="copy" size={12} />
                  </Btn>
                </View>
              </View>
            </If>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

/* ------------------------------- GZip ------------------------------- */

const gzipDragOver = signal(false);

interface GzipExtra {
  action?: string;
  source?: string;
  inputBytes?: number;
  outputBytes?: number;
  savedPercent?: number;
}

async function saveGzipResult(id: string): Promise<void> {
  const session = sessionOf(id);
  if (!session.output) return;
  const action = session.params.action ?? "compress";
  const source = session.params.source ?? "text";
  const inputName = (session.input.split(/[\\/]/).pop() ?? "file").trim() || "file";
  const defaultName =
    action === "compress"
      ? source === "file"
        ? `${inputName}.gz`
        : "output.txt.gz"
      : source === "file"
        ? inputName.replace(/\.gz$/i, "") || `${inputName}.out`
        : "decompressed.txt";
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("另存为", "Save as"),
      defaultName,
      filterName: t("文件"),
      extensions: action === "compress" ? ["gz"] : ["txt"],
    });
    if (!path) return;
    if (action === "compress" && source === "file") {
      await api.request("files.save_base64", {
        path,
        data: `data:application/gzip;base64,${session.output.trim()}`,
      });
    } else {
      await api.request("files.write_text", { path, content: session.output });
    }
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

export function GzipView(props: { entry: api.CatalogEntry }) {
  const id = "gzip_codec";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const action = () => params().action ?? "compress";
  const source = () => params().source ?? "text";
  const fileish = () => source() === "file";
  const extra = () => (session().extra as GzipExtra | null) ?? {};
  const error = () => translateError(session().error);
  const ratioText = () => {
    const data = extra();
    if (session().error || data.inputBytes === undefined) return "";
    const before = formatBytes(data.inputBytes ?? 0);
    const after = formatBytes(data.outputBytes ?? 0);
    const percent = Math.round(data.savedPercent ?? 0);
    return pick(
      `${before} → ${after} · 节省 ${percent}%`,
      `${before} → ${after} · saved ${percent}%`,
    );
  };
  return (
    <View
      class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden"
      onFileDrop={({ uris }) => {
        const path = (uris ?? [])
          .map((uri) => api.decodeDropUri(uri))
          .find((item) => item !== "");
        if (!path) return;
        gzipDragOver.set(false);
        const nextAction = path.toLowerCase().endsWith(".gz") ? "decompress" : "compress";
        runWithParams(id, path, { source: "file", action: nextAction });
      }}
      onFileDragEnter={() => gzipDragOver.set(true)}
      onFileDragLeave={() => gzipDragOver.set(false)}
    >
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <ConfigLine label={pick("方向", "Action")}>
          <Seg
            value={action()}
            options={[
              { value: "compress", label: pick("压缩", "Compress") },
              { value: "decompress", label: pick("解压", "Decompress") },
            ]}
            onChange={(value) => setParam(id, "action", value)}
            testIDPrefix="dir"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("输入源", "Source")}</Text>
          <Seg
            value={source()}
            options={[
              { value: "text", label: pick("文本", "Text") },
              { value: "file", label: pick("文件", "File") },
            ]}
            onChange={(value) => setParam(id, "source", value)}
            testIDPrefix="gzip-source"
          />
        </ConfigLine>
        <If when={ratioText() !== ""}>
          <ConfigLine label={pick("体积", "Size")}>
            <Text class="text-[12px] font-mono text-muted-foreground" testID="gzip-ratio">
              {ratioText()}
            </Text>
          </ConfigLine>
        </If>
        <View class="w-full flex-row items-center gap-2">
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="gzip-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => clearBoth(id)} class="h-7 px-2" testID="gzip-clear">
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
          <PanelHeader title={fileish() ? pick("文件路径", "File path") : pick("输入", "Input")}>
            <If when={fileish()}>
              <Btn
                variant="action"
                onPress={() => void chooseInputFile(id)}
                class="h-[22px] px-1.5"
                testID="gzip-pick"
              >
                <Icon name="folder-open" size={12} />
                <Text class="text-[12px] text-muted-foreground">
                  {pick("选择文件", "Choose file")}
                </Text>
              </Btn>
            </If>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {fileish()
                ? ""
                : `${lineCount(session().input)} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <If when={fileish()}>
            <View class="flex-1 min-h-0 w-full p-1.5 flex-col gap-2">
              <SmallField
                value={session().input}
                onChange={(value) => setInput(id, value)}
                placeholder={pick("选择或输入文件路径…", "Choose or enter a file path…")}
                class="w-full"
                testID="gzip-file-path"
              />
              <DropZone
                testID="gzip-dropzone"
                active={gzipDragOver()}
                label={
                  session().input.trim() !== ""
                    ? fileBaseName(session().input)
                    : pick("拖放文件到此处", "Drop a file here")
                }
                hint={pick(
                  "或点击选择文件：.gz 自动解压，其余自动压缩",
                  "or click to choose a file: .gz decompresses, others compress",
                )}
                onPick={() => void chooseInputFile(id)}
              />
              <If when={session().output !== "" && session().error === null}>
                <Btn
                  variant="primary"
                  onPress={() => void saveGzipResult(id)}
                  class="h-7 px-3 shrink-0"
                  testID="gzip-download"
                >
                  <Icon name="download" size={12} color="primary-foreground" />
                  <Text class="text-[12px] text-primary-foreground">
                    {action() === "compress"
                      ? pick("另存为 .gz", "Save as .gz")
                      : pick("另存解压结果", "Save decompressed")}
                  </Text>
                </Btn>
              </If>
            </View>
          </If>
          <If when={!fileish()}>
            <View class="flex-1 min-h-0 w-full p-1.5">
              <Input autoCorrect={false}
                multiline
                value={session().input}
                onChange={({ value }) => setInput(id, value)}
                placeholder={
                  action() === "compress"
                    ? pick("输入要压缩的文本…", "Enter text to compress…")
                    : pick("粘贴 Base64 编码的 GZip 数据…", "Paste Base64 GZip data…")
                }
                testID="gzip-input"
                class={INPUT_CLASS}
              />
            </View>
          </If>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("结果", "Result")}>
            <SendToMenu id={id} text={() => sessionOf(id).output} />
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="gzip-copy"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={error() !== ""}>
            <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="gzip-error">
              <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
            </View>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={error() !== "" ? "" : session().output}
              placeholder={pick("结果会显示在这里", "Output appears here")}
              testID="gzip-output"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/* ------------------------------- HTML 编解码 ------------------------------- */

export function HtmlView(props: { entry: api.CatalogEntry }) {
  const id = "html_codec";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const action = () => params().action ?? "encode";
  const mode = () => params().mode ?? "minimal";
  const error = () => translateError(session().error);
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <ConfigLine label={pick("方向", "Action")}>
          <Seg
            value={action()}
            options={[
              { value: "encode", label: pick("编码", "Encode") },
              { value: "decode", label: pick("解码", "Decode") },
            ]}
            onChange={(value) => setParam(id, "action", value)}
            testIDPrefix="dir"
          />
          <If when={action() === "encode"}>
            <Text class="text-[12px] text-muted-foreground">{pick("编码模式", "Mode")}</Text>
            <Seg
              value={mode()}
              options={[
                { value: "minimal", label: pick("最小", "Minimal") },
                { value: "non_ascii", label: pick("非 ASCII", "Non-ASCII") },
                { value: "all", label: pick("全部", "All") },
              ]}
              onChange={(value) => setParam(id, "mode", value)}
              testIDPrefix="html-escape-level"
            />
          </If>
        </ConfigLine>
        <View class="w-full flex-row items-center gap-2">
          <Btn variant="ghost" onPress={() => fillSample(id)} class="h-7 px-2" testID="html-sample">
            <Text class="text-[12px] text-foreground">{pick("样例", "Sample")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => clearBoth(id)} class="h-7 px-2" testID="html-clear">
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
              {`${lineCount(session().input)} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder={
                action() === "encode"
                  ? pick("输入文本或 HTML…", "Enter text or HTML…")
                  : pick("输入 HTML 实体…", "Enter HTML entities…")
              }
              testID="html-input"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("结果", "Result")}>
            <SendToMenu id={id} text={() => sessionOf(id).output} />
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="html-copy"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={error() !== ""}>
            <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="html-error">
              <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
            </View>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={error() !== "" ? "" : session().output}
              placeholder={pick("结果会显示在这里", "Output appears here")}
              testID="html-output"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}
