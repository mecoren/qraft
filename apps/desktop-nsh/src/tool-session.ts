//! 通用工具会话：按 toolId 保留输入 / 输出 / 配置，统一执行、历史记录与文件动作。

import { Clipboard, signal } from "nsh";

import * as api from "./api";
import { t } from "./i18n";
import { notifyHistory, toast, toastError } from "./state";

export interface ToolSession {
  input: string;
  output: string;
  error: string | null;
  params: Record<string, string>;
  running: boolean;
  elapsedMs: number;
  preview: api.PreviewImage | null;
  extra: unknown;
  alerts: string[];
}

/** 保留本地状态的专用视图注册给全局快捷键的动作（执行 / 清空输入 / 复制输出）。 */
export interface ToolShortcutActions {
  execute?: () => void;
  clearInput?: () => void;
  copyOutput?: () => void;
}

const shortcutActions = new Map<string, ToolShortcutActions>();

/** 注册工具视图快捷键动作；返回注销函数（组件卸载清理）。 */
export function registerToolActions(toolId: string, actions: ToolShortcutActions): () => void {
  shortcutActions.set(toolId, actions);
  return () => {
    if (shortcutActions.get(toolId) === actions) shortcutActions.delete(toolId);
  };
}

export function localShortcutActions(toolId: string): ToolShortcutActions | undefined {
  return shortcutActions.get(toolId);
}

const sessions = signal<Record<string, ToolSession>>({});

/** 每个工具的运行序号：仅最新一次运行的响应落地（防抖/并发竞态守卫）。 */
const runSeq = new Map<string, number>();

/** 自动运行防抖计时器（per toolId）。 */
const autoTimers = new Map<string, ReturnType<typeof setTimeout>>();
const AUTO_DEBOUNCE_MS = 320;

export function toolSpec(toolId: string): api.ToolSpec {
  return api.boot().specs[toolId];
}

function defaultSession(toolId: string): ToolSession {
  const spec = toolSpec(toolId);
  return {
    input: "",
    output: "",
    error: null,
    params: { ...(spec?.defaults ?? {}) },
    running: false,
    elapsedMs: 0,
    preview: null,
    extra: null,
    alerts: [],
  };
}

export function sessionOf(toolId: string): ToolSession {
  return sessions()[toolId] ?? defaultSession(toolId);
}

export function ensureSession(toolId: string): ToolSession {
  if (!sessions()[toolId]) {
    sessions.set({ ...sessions(), [toolId]: defaultSession(toolId) });
  }
  return sessionOf(toolId);
}

function patchSession(toolId: string, patch: Partial<ToolSession>): void {
  const current = sessionOf(toolId);
  sessions.set({ ...sessions(), [toolId]: { ...current, ...patch } });
}

/** 标记「需要重新执行」：运行中或防抖后自动执行（仅 spec.live）。 */
function scheduleAutoRun(toolId: string): void {
  const spec = toolSpec(toolId);
  if (!spec?.live) return;
  const existing = autoTimers.get(toolId);
  if (existing) clearTimeout(existing);
  autoTimers.set(
    toolId,
    setTimeout(() => {
      autoTimers.delete(toolId);
      const current = sessionOf(toolId);
      if (spec.needsInput && current.input.trim() === "") return;
      void runTool(toolId, true);
    }, AUTO_DEBOUNCE_MS),
  );
}

export function setInput(toolId: string, value: string): void {
  patchSession(toolId, { input: value });
  scheduleAutoRun(toolId);
}

export function setParam(toolId: string, key: string, value: string): void {
  const current = sessionOf(toolId);
  patchSession(toolId, { params: { ...current.params, [key]: value } });
  scheduleAutoRun(toolId);
}

export function clearInput(toolId: string): void {
  patchSession(toolId, { input: "", error: null });
  const spec = toolSpec(toolId);
  if (spec?.live && !spec.needsInput) scheduleAutoRun(toolId);
}

export function clearOutput(toolId: string): void {
  patchSession(toolId, {
    output: "",
    error: null,
    elapsedMs: 0,
    preview: null,
    extra: null,
    alerts: [],
  });
}

/** 执行当前工具会话（同步纯逻辑 / 后端由 Rust 异步执行）。`silent` 用于自动运行不弹输入空提示。 */
export async function runTool(toolId: string, silent = false): Promise<void> {
  const spec = toolSpec(toolId);
  const current = sessionOf(toolId);
  if (spec.needsInput && current.input.trim() === "") {
    if (!silent) toast("info", t("请输入内容"));
    return;
  }
  const seq = (runSeq.get(toolId) ?? 0) + 1;
  runSeq.set(toolId, seq);
  patchSession(toolId, { running: true, error: null, elapsedMs: 0 });
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: toolId,
      input: current.input,
      params: current.params,
    });
    if (runSeq.get(toolId) !== seq) return;
    if (result.ok) {
      let preview: api.PreviewImage | null = null;
      const extraObj = (result.extra ?? null) as Record<string, unknown> | null;
      let previewSource = result.output;
      if (extraObj && typeof extraObj.dataUri === "string") {
        previewSource = extraObj.dataUri;
      } else if (
        extraObj &&
        typeof extraObj.base64 === "string" &&
        typeof extraObj.mime === "string" &&
        extraObj.mime.startsWith("image/")
      ) {
        previewSource = `data:${extraObj.mime};base64,${extraObj.base64}`;
      }
      const svgOutput = previewSource.trim().startsWith("<svg");
      if (spec.previewsImage || svgOutput || previewSource.startsWith("data:image/")) {
        if (svgOutput) {
          const svg = previewSource.trim();
          preview = {
            width: 220,
            height: 220,
            encodedLen: svg.length,
            dataUri: `data:image/svg+xml,${encodeURIComponent(svg)}`,
          };
        } else if (previewSource) {
          preview = await api
            .request<api.PreviewImage | null>("tools.preview", {
              id: toolId,
              output: previewSource,
            })
            .catch(() => null);
        }
        if (runSeq.get(toolId) !== seq) return;
      }
      patchSession(toolId, {
        running: false,
        output: result.output,
        error: null,
        elapsedMs: result.elapsedMs,
        preview,
        extra: result.extra ?? null,
        alerts: result.alerts ?? [],
      });
      notifyHistory();
    } else {
      patchSession(toolId, {
        running: false,
        error: result.error ?? t("运行失败"),
        elapsedMs: result.elapsedMs,
        extra: null,
        alerts: result.alerts ?? [],
      });
    }
  } catch (error) {
    if (runSeq.get(toolId) !== seq) return;
    patchSession(toolId, {
      running: false,
      error: error instanceof Error ? error.message : String(error),
    });
  }
}

/** 外部异步 / 流式任务：标记运行状态（不覆盖已有输出）。 */
export function setSessionRunning(toolId: string, running: boolean): void {
  ensureSession(toolId);
  patchSession(toolId, { running, ...(running ? { error: null } : {}) });
}

/** 外部异步 / 流式任务：落地一次完整运行结果（与 runTool 同语义）。 */
export function applySessionResult(toolId: string, result: api.ToolRunResult): void {
  ensureSession(toolId);
  if (result.ok) {
    patchSession(toolId, {
      running: false,
      output: result.output,
      error: null,
      elapsedMs: result.elapsedMs,
      preview: null,
      extra: result.extra ?? null,
      alerts: result.alerts ?? [],
    });
    notifyHistory();
  } else {
    patchSession(toolId, {
      running: false,
      error: result.error ?? t("运行失败"),
      elapsedMs: result.elapsedMs,
      extra: null,
      alerts: result.alerts ?? [],
    });
  }
}

/** 填入当前工具样例并执行一次。 */
export function fillSample(toolId: string): void {
  const spec = toolSpec(toolId);
  ensureSession(toolId);
  patchSession(toolId, { input: spec.sample.input, params: { ...spec.sample.params } });
  void runTool(toolId);
}

export async function copyOutput(toolId: string): Promise<void> {
  const session = sessionOf(toolId);
  if (!session.output) return;
  try {
    await Clipboard.writeText(session.output);
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

/** 把输出复制到剪贴板（供结构化面板逐项复制调用）。 */
export async function copyText(text: string): Promise<void> {
  if (!text) return;
  try {
    await Clipboard.writeText(text);
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

/** 提取结构化 extra 中的二进制 data URI / base64（保存结果时优先写原始字节）。 */
export function extraBinaryData(session: ToolSession): string | null {
  const extra = session.extra as Record<string, unknown> | null;
  if (!extra || typeof extra !== "object") return null;
  if (typeof extra.dataUri === "string" && extra.dataUri.startsWith("data:")) {
    return extra.dataUri;
  }
  if (typeof extra.base64 === "string" && extra.base64.length > 0) {
    const mime = typeof extra.mime === "string" ? extra.mime : "application/octet-stream";
    return `data:${mime};base64,${extra.base64}`;
  }
  if (session.output.trim().startsWith("data:")) return session.output.trim();
  return null;
}

/** 保存当前工具输出为本地文件（系统保存对话框）。 */
export async function saveOutput(toolId: string): Promise<void> {
  const session = sessionOf(toolId);
  if (!session.output && !extraBinaryData(session)) {
    toast("info", t("没有可保存的输出"));
    return;
  }
  let extensions: string[] = [];
  let defaultName = "output.txt";
  if (toolId === "image_converter") {
    extensions = ["png", "jpg", "jpeg", "webp", "bmp"];
    const format = session.params.format;
    defaultName =
      format === "jpeg"
        ? "output.jpg"
        : format === "webp"
          ? "output.webp"
          : format === "bmp"
            ? "output.bmp"
            : "output.png";
  } else if (toolId === "png_compressor" || toolId === "color_blindness_simulator") {
    extensions = ["png"];
    defaultName = "output.png";
  } else if (toolId === "qrcode_tool") {
    extensions = session.params.format === "png" ? ["png"] : ["svg", "txt"];
    defaultName = session.params.format === "png" ? "qrcode.png" : "qrcode.svg";
  } else if (toolId === "video_to_gif") {
    extensions = ["gif"];
    defaultName = "output.gif";
  }
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName,
      filterName: extensions.length > 0 ? t("文件") : t("文件"),
      extensions,
    });
    if (!path) return;
    const binary = extraBinaryData(session);
    if (binary) {
      await api.request("files.save_base64", { path, data: binary });
    } else if (session.extra && (session.extra as Record<string, unknown>).base64) {
      const extra = session.extra as Record<string, unknown>;
      await api.request("files.save_base64", { path, data: extra.base64 as string });
    } else {
      await api.request("tools.save", { id: toolId, output: session.output, path });
    }
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

/** 当前工具是否走文件路径输入（含 source=file / base64 文件模式）。 */
export function usesFilePathInput(toolId: string): boolean {
  const spec = toolSpec(toolId);
  if (!spec) return false;
  if (spec.inputKind === "folder" || spec.inputKind === "file" || spec.inputKind === "image") {
    return true;
  }
  const params = sessionOf(toolId).params;
  if (spec.options.some((option) => option.key === "source") && params.source === "file") {
    return true;
  }
  return (
    toolId === "base64_codec" &&
    (params.action ?? "decode") === "encode" &&
    ["binary", "file", "image", "audio", "video", "pdf"].includes(params.mode ?? "text")
  );
}

/** 按扩展名把本地文件载入当前通用工具（图片 / 文件夹 / 文本）。 */
export async function loadInputFile(toolId: string, path: string): Promise<void> {
  const spec = toolSpec(toolId);
  ensureSession(toolId);
  if (usesFilePathInput(toolId)) {
    setInput(toolId, path);
    await runTool(toolId);
    return;
  }
  try {
    const file = await api.request<api.TextFilePayload>("files.read_text", {
      path,
      maxBytes: 20 * 1024 * 1024,
    });
    setInput(toolId, file.content);
    await runTool(toolId);
  } catch (error) {
    toastError(error);
  }
}

/** 打开文件选择框并载入当前通用工具。 */
export async function chooseInputFile(toolId: string): Promise<void> {
  const spec = toolSpec(toolId);
  try {
    if (spec.inputKind === "folder") {
      const path = await api.request<string | null>("files.pick_folder", {
        title: t("选择文件夹"),
      });
      if (path) await loadInputFile(toolId, path);
      return;
    }
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: t(spec.filterName),
      extensions: spec.extensions,
      multiple: false,
    });
    const path = paths[0];
    if (path) await loadInputFile(toolId, path);
  } catch (error) {
    toastError(error);
  }
}

/** 取消当前工具的自动运行计时器（切换工具 / 卸载时清理）。 */
export function cancelAutoRun(toolId: string): void {
  const timer = autoTimers.get(toolId);
  if (timer) {
    clearTimeout(timer);
    autoTimers.delete(toolId);
  }
}

/** 以新参数 + 输入立即执行（文件拖放 / 路径载入），取消待触发的防抖自动运行避免重复执行。 */
export function runWithParams(
  toolId: string,
  input: string,
  patch: Record<string, string>,
): void {
  cancelAutoRun(toolId);
  const current = sessionOf(toolId);
  patchSession(toolId, { input, params: { ...current.params, ...patch }, error: null });
  void runTool(toolId);
}

/** Base64 文件编码模式：按扩展名推断 image / audio / video / pdf，其余用 binary。 */
export function base64ModeForPath(path: string): string {
  const ext = (path.trim().split(/[\\/]/).pop() ?? "").split(".").pop()?.toLowerCase() ?? "";
  if (["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "tif", "tiff"].includes(ext)) {
    return "image";
  }
  if (["mp3", "wav", "ogg", "flac", "aac", "m4a"].includes(ext)) return "audio";
  if (["mp4", "webm", "mov", "mkv", "avi", "m4v"].includes(ext)) return "video";
  if (ext === "pdf") return "pdf";
  return "binary";
}
