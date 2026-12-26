//! 路由与全局快捷键动作：系统打开 / 拖放 / 启动参数，以及 Ctrl+S / Ctrl+O 等分派。

import * as api from "./api";
import { find } from "./catalog";
import { pick, t } from "./i18n";
import {
  checkUpdate,
  closeOverlay,
  leaveAuxiliaryView,
  openOverlay,
  openTool,
  requestPopout,
  shell,
  showExtensions,
  showHistory,
  showWelcome,
  toast,
  toastError,
} from "./state";
import {
  base64ModeForPath,
  clearInput,
  copyOutput,
  fillSample,
  loadInputFile,
  localShortcutActions,
  runTool,
  runWithParams,
  saveOutput,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
} from "./tool-session";
import { openEditorDialog, openEditorPath, saveEditorActive } from "./workspaces/editor";
import { openMarkdownDialog, openMarkdownPath, saveMarkdownActive } from "./workspaces/markdown";
import { openOfficeDialog, openOfficePath, saveOfficeActive } from "./workspaces/office";
import { openPdfDialog, openPdfPath, savePdfActive } from "./workspaces/pdf";
import { runHashFile } from "./views/codecs";

/** 打开本地文件：按扩展名路由到默认工具并载入工作区（与 Tauri / GPUI 同口径）。 */
export async function openExternalPath(path: string): Promise<void> {
  const toolId = api.routeTool(path);
  openTool(toolId);
  switch (toolId) {
    case "text_editor":
      await openEditorPath(path);
      break;
    case "markdown_editor":
      await openMarkdownPath(path);
      break;
    case "pdf_editor":
      await openPdfPath(path);
      break;
    case "office_editor":
      await openOfficePath(path);
      break;
    case "image_metadata":
      await loadInputFile("image_metadata", path);
      break;
    default:
      await loadInputFile(toolId, path);
  }
}

async function openIntoCurrentTool(toolId: string, path: string): Promise<void> {
  switch (toolId) {
    case "text_editor":
      await openEditorPath(path);
      break;
    case "markdown_editor":
      await openMarkdownPath(path);
      break;
    case "pdf_editor":
      await openPdfPath(path);
      break;
    case "office_editor":
      await openOfficePath(path);
      break;
    case "hash_calculator":
      setParam(toolId, "source", "file");
      setInput(toolId, path);
      void runHashFile(toolId, path, { ...sessionOf(toolId).params, source: "file" });
      break;
    case "gzip_codec": {
      const action = path.toLowerCase().endsWith(".gz") ? "decompress" : "compress";
      runWithParams(toolId, path, { source: "file", action });
      break;
    }
    case "base64_codec":
      runWithParams(toolId, path, { action: "encode", mode: base64ModeForPath(path) });
      break;
    case "qrcode_tool":
      runWithParams(toolId, path, { action: "read" });
      break;
    default:
      await loadInputFile(toolId, path);
  }
}

/** 窗口文件拖放：当前工具接受则载入当前工具，否则按扩展名路由。 */
export async function handleDrop(uris: string[]): Promise<boolean> {
  const paths = uris.map((uri) => api.decodeDropUri(uri)).filter((path) => path !== "");
  const path = paths[0];
  if (!path) return false;
  const state = shell();
  if (state.view === "tool" && state.currentTool) {
    const toolId = state.currentTool;
    if (api.acceptsFile(toolId, path)) {
      await openIntoCurrentTool(toolId, path);
      return true;
    }
  }
  await openExternalPath(path);
  return true;
}

function resolvePath(arg: string, cwd: string): string {
  if (/^[A-Za-z]:[\\/]/.test(arg) || arg.startsWith("/") || arg.startsWith("\\\\")) {
    return arg;
  }
  if (!cwd) return arg;
  const separator = cwd.includes("\\") ? "\\" : "/";
  return `${cwd.replace(/[\\/]$/, "")}${separator}${arg}`;
}

/** 解析启动参数中的待打开文件（`--open <path>` 或首个位置参数）。 */
export function extractOpenPath(args: string[], cwd: string): string | null {
  // nsh 开发宿主把宿主参数放在 `--` 之前，应用参数在 `--` 之后；打包应用无 `--`。
  const separator = args.lastIndexOf("--");
  const effective = separator >= 0 ? args.slice(separator + 1) : args;
  const openIndex = effective.indexOf("--open");
  if (openIndex >= 0) {
    const value = effective[openIndex + 1];
    if (value && !value.startsWith("-")) return resolvePath(value, cwd);
  }
  for (const arg of effective) {
    if (!arg || arg.startsWith("-")) continue;
    const resolved = resolvePath(arg, cwd);
    if (api.pathIsFile(resolved)) return resolved;
  }
  return null;
}

/** 处理首次启动 / 第二实例参数。 */
export async function handleLaunch(launch: { args: string[]; cwd: string }): Promise<void> {
  const path = extractOpenPath(launch.args ?? [], launch.cwd ?? "");
  if (path) await openExternalPath(path);
}

/* ------------------------------- 快捷键 ------------------------------- */

export function shortcutSave(): void {
  const state = shell();
  if (state.view !== "tool" || !state.currentTool) return;
  switch (state.currentTool) {
    case "text_editor":
      saveEditorActive();
      break;
    case "markdown_editor":
      saveMarkdownActive();
      break;
    case "pdf_editor":
      savePdfActive();
      break;
    case "office_editor":
      saveOfficeActive();
      break;
    default:
      void saveOutput(state.currentTool);
  }
}

export function shortcutOpenFile(): void {
  const state = shell();
  if (state.view !== "tool" || !state.currentTool) return;
  switch (state.currentTool) {
    case "text_editor":
      void openEditorDialog();
      break;
    case "markdown_editor":
      void openMarkdownDialog();
      break;
    case "pdf_editor":
      void openPdfDialog();
      break;
    case "office_editor":
      void openOfficeDialog();
      break;
    default: {
      const spec = toolSpec(state.currentTool);
      if (spec && spec.inputKind !== "text") {
        void (async () => {
          try {
            if (spec.inputKind === "folder") {
              const path = await api.request<string | null>("files.pick_folder", {
                title: t("选择文件夹"),
              });
              if (path) await loadInputFile(state.currentTool as string, path);
            } else {
              const paths = await api.request<string[]>("files.pick", {
                title: t("打开文件"),
                filterName: t(spec.filterName),
                extensions: spec.extensions,
                multiple: false,
              });
              if (paths[0]) await loadInputFile(state.currentTool as string, paths[0]);
            }
          } catch (error) {
            toastError(error);
          }
        })();
      }
      break;
    }
  }
}

const LOCAL_ACTION_TOOLS = new Set([
  "json_formatter",
  "text_compare",
  "regex_tester",
  "json_minifier",
]);

/**
 * 分派工具快捷键动作：本地状态视图走注册表；未注册 / 工作区给出“不支持”回声。
 * 返回 true 表示已处理（含提示），false 表示按通用会话动作继续。
 */
function dispatchLocalAction(action: "execute" | "clearInput" | "copyOutput"): boolean {
  const state = shell();
  if (state.view !== "tool" || !state.currentTool) return true;
  const toolId = state.currentTool;
  const handlers = localShortcutActions(toolId);
  if (handlers) {
    const handler = handlers[action];
    if (handler) {
      handler();
      return true;
    }
    toast("info", unsupportedActionLabel(action));
    return true;
  }
  if (!LOCAL_ACTION_TOOLS.has(toolId) && !toolSpec(toolId)?.workspaceKind) return false;
  toast("info", unsupportedActionLabel(action));
  return true;
}

function unsupportedActionLabel(action: "execute" | "clearInput" | "copyOutput"): string {
  const names = {
    execute: pick("执行", "run"),
    clearInput: pick("清空输入", "clear input"),
    copyOutput: pick("复制输出", "copy output"),
  };
  return pick(
    `当前工具不支持快捷${names[action]}`,
    `This tool does not support the ${names[action]} shortcut`,
  );
}

export function shortcutClearInput(): void {
  if (dispatchLocalAction("clearInput")) return;
  const state = shell();
  if (state.view === "tool" && state.currentTool) clearInput(state.currentTool);
}

export function shortcutExecute(): void {
  if (dispatchLocalAction("execute")) return;
  const state = shell();
  if (state.view === "tool" && state.currentTool) void runTool(state.currentTool);
}

export function shortcutCopyOutput(): void {
  if (dispatchLocalAction("copyOutput")) return;
  const state = shell();
  if (state.view === "tool" && state.currentTool) void copyOutput(state.currentTool);
}

export function shortcutEscape(): void {
  const state = shell();
  if (state.overlay !== null) {
    if (
      state.overlay === "update" &&
      state.updateStatus.status === "available" &&
      state.updateStatus.installing
    ) {
      return;
    }
    closeOverlay();
  } else if (state.view === "history" || state.view === "extensions") {
    leaveAuxiliaryView();
  }
}

/* ------------------------------- 环境变量钩子（验证 / 性能脚本） ------------------------------- */

let smokeCycleRunning = false;

/**
 * 长会话冒烟：按目录顺序循环打开全部 46 工具（每次停留 80ms），
 * 仅由 `QRAFT_NSH_SMOKE_CYCLE=<轮数>` 触发，供 `scripts/nsh-long-session.ps1` 采样 RSS 增长。
 */
async function runSmokeCycle(rounds: number): Promise<void> {
  if (smokeCycleRunning) return;
  smokeCycleRunning = true;
  try {
    const tools = api.boot().catalog.filter((entry) => !entry.special);
    for (let round = 0; round < rounds; round += 1) {
      for (const entry of tools) {
        openTool(entry.id);
        await new Promise((resolve) => setTimeout(resolve, 80));
      }
    }
  } finally {
    smokeCycleRunning = false;
  }
}

/** 启动路由钩子：`QRAFT_NSH_ROUTE` / `QRAFT_NSH_SAMPLE` / `QRAFT_NSH_POPOUT` / `QRAFT_NSH_SMOKE_CYCLE`。 */
export async function applyEnvRoute(): Promise<void> {
  const route = api.env("QRAFT_NSH_ROUTE").trim();
  if (route) {
    switch (route) {
      case "":
      case "welcome":
      case "home":
        showWelcome();
        break;
      case "settings":
        openOverlay("settings");
        break;
      case "about":
        openOverlay("about");
        break;
      case "palette":
        openOverlay("palette");
        break;
      case "search":
        openOverlay("search");
        break;
      case "history":
        showHistory();
        break;
      case "extensions":
        showExtensions();
        break;
      case "update":
        await checkUpdate();
        break;
      default:
        openTool(route);
        break;
    }
  }
  if (api.env("QRAFT_NSH_SAMPLE") === "1") {
    const state = shell();
    if (state.view === "tool" && state.currentTool) {
      fillSample(state.currentTool);
    }
  }
  const popout = api.env("QRAFT_NSH_POPOUT").trim();
  if (popout && find(popout)) {
    openTool(popout);
    requestPopout(popout);
  }
  const smokeRounds = Number(api.env("QRAFT_NSH_SMOKE_CYCLE").trim());
  if (Number.isFinite(smokeRounds) && smokeRounds > 0) {
    void runSmokeCycle(Math.max(1, Math.min(3, Math.floor(smokeRounds))));
  }
}
