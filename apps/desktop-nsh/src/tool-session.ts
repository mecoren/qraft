//! 通用工具会话：按 toolId 保留输入 / 输出 / 配置，统一执行、历史记录与文件动作。

import { Clipboard } from "nsh";
import { signal } from "nsh";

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
}

const sessions = signal<Record<string, ToolSession>>({});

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

export function setInput(toolId: string, value: string): void {
  patchSession(toolId, { input: value });
}

export function setParam(toolId: string, key: string, value: string): void {
  const current = sessionOf(toolId);
  patchSession(toolId, { params: { ...current.params, [key]: value } });
}

export function clearInput(toolId: string): void {
  patchSession(toolId, { input: "", error: null });
}

export function clearOutput(toolId: string): void {
  patchSession(toolId, { output: "", error: null, elapsedMs: 0, preview: null });
}

/** 执行当前工具会话（同步纯逻辑 / 后端由 Rust 异步执行）。 */
export async function runTool(toolId: string): Promise<void> {
  const spec = toolSpec(toolId);
  const current = sessionOf(toolId);
  if (spec.needsInput && current.input.trim() === "") {
    toast("info", t("请输入内容"));
    return;
  }
  if (current.running) return;
  patchSession(toolId, { running: true, error: null, elapsedMs: 0, preview: null });
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: toolId,
      input: current.input,
      params: current.params,
    });
    if (result.ok) {
      let preview: api.PreviewImage | null = null;
      if (spec.previewsImage && result.output) {
        preview = await api
          .request<api.PreviewImage | null>("tools.preview", {
            id: toolId,
            output: result.output,
          })
          .catch(() => null);
      }
      patchSession(toolId, {
        running: false,
        output: result.output,
        error: null,
        elapsedMs: result.elapsedMs,
        preview,
      });
      notifyHistory();
    } else {
      patchSession(toolId, {
        running: false,
        error: result.error ?? t("运行失败"),
        elapsedMs: result.elapsedMs,
      });
    }
  } catch (error) {
    patchSession(toolId, {
      running: false,
      error: error instanceof Error ? error.message : String(error),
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

/** 保存当前工具输出为本地文件（系统保存对话框）。 */
export async function saveOutput(toolId: string): Promise<void> {
  const session = sessionOf(toolId);
  if (!session.output) {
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
    extensions = ["svg", "txt"];
    defaultName = "qrcode.svg";
  } else if (toolId === "video_to_gif") {
    extensions = ["gif"];
    defaultName = "output.gif";
  }
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName,
      filterName: extensions.length > 0 ? t("文件") : "",
      extensions,
    });
    if (!path) return;
    await api.request("tools.save", { id: toolId, output: session.output, path });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

/** 按扩展名把本地文件载入当前通用工具（图片 / 文件夹 / 文本）。 */
export async function loadInputFile(toolId: string, path: string): Promise<void> {
  const spec = toolSpec(toolId);
  ensureSession(toolId);
  if (spec.inputKind === "folder" || spec.inputKind === "file" || spec.inputKind === "image") {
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
