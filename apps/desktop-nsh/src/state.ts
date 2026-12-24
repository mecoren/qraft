//! 壳层全局状态：路由、侧栏、收藏 / 最近、浮层、Toast、更新检查与偏好持久化。

import { Clipboard, Storage, appInfo, setColorScheme, setFontScale, windowSize } from "nsh";
import { signal } from "nsh";
import {
  checkForUpdate,
  downloadUpdate,
  installAndRestart,
  installOnQuit,
} from "nsh/updater";

import * as api from "./api";
import {
  categoryById,
  categoryLabel,
  defaultToolId,
  displayDescription,
  displayName,
  find,
  search as catalogSearch,
} from "./catalog";
import { detectClipboardTools, type DetectionResult } from "./clipboard-detect";
import { requestHandoff } from "./handoff";
import { lang, pick, setLang, t } from "./i18n";
import { SHORTCUT_DEFAULTS, fontSizeScale } from "./settings-data";
import { applyThemeTokens, palettePreset } from "./theme";

export type ViewName = "welcome" | "tool" | "extensions" | "history";
export type OverlayName = null | "palette" | "search" | "settings" | "about" | "update";
export type ToastKind = "info" | "success" | "error";
export type UpdateStatus =
  | { status: "idle" }
  | { status: "checking" }
  | { status: "latest"; message: string }
  | {
      status: "available";
      message: string;
      notes: string;
      online: { version: string; notes: string; canInstall: boolean; url: string } | null;
      installing: boolean;
      progress: number | null;
      installError: string | null;
    }
  | { status: "error"; message: string };

export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
}

export interface ShellState {
  view: ViewName;
  currentTool: string | null;
  overlay: OverlayName;
  sidebarCollapsed: boolean;
  sidebarQuery: string;
  paletteQuery: string;
  paletteCursor: number;
  globalQuery: string;
  searchCursor: number;
  searchMode: "feature" | "text";
  searchCase: boolean;
  searchWord: boolean;
  searchRegex: boolean;
  searchReplace: string;
  language: string;
  palette: string;
  themeMode: string;
  favorites: string[];
  recents: string[];
  expandedCategories: string[];
  fontUi: string;
  fontMono: string;
  fontScale: string;
  fontWeight: string;
  animations: boolean;
  customAccent: string;
  settingsSection: string;
  aboutSection: string;
  smartDetection: boolean;
  maxHistory: number;
  confirmOnClear: boolean;
  editorDisplay: api.EditorDisplayPrefs;
  namingConvention: api.NamingConventionPrefs;
  jsonIndent: api.JsonIndentPrefs;
  shortcuts: Record<string, string>;
  updateStatus: UpdateStatus;
  toasts: Toast[];
  historyTick: number;
  fileAssocRegistered: boolean;
  paths: { configDir: string; historyFile: string; prefsFile: string };
  detectedTools: DetectionResult[];
  detectedText: string;
  detectDismissed: boolean;
}

export interface PaletteItem {
  key: string;
  icon: string;
  label: string;
  description?: string;
  badge?: string;
  group?: string;
  /** 跨语言 / 关键词匹配域（避免中文界面搜英文动作名无结果）。 */
  match?: string;
  run: () => void;
}

const BOOT = api.boot();
const PREFS = BOOT.prefs;

export const version: string = appInfo().version ?? "0.3.8";

const initialLang = setLang(PREFS.language || "zh-CN");

/** popout 请求：ToolHeader 只写入 id，由壳层（shell）打开独立窗口渲染工具。 */
export const popoutRequest = signal<string | null>(null);

/** 标题栏菜单（File / View）当前打开项：菜单触发器与 Alt+F / Alt+V 共用。 */
export const titlebarMenu = signal<"file" | "view" | null>(null);

/** 旧 toolId / 旧默认快捷键一次性迁移，并剔除不可收藏的固定编辑器。 */
function migrateToolIdList(list: string[]): string[] {
  const migrated = list.map((id) => (id === "markdown_preview" ? "markdown_editor" : id));
  return [...new Set(migrated)].filter((id) => id !== defaultToolId());
}

function migrateShortcuts(raw?: Record<string, string>): Record<string, string> {
  const merged = { ...SHORTCUT_DEFAULTS, ...(raw ?? {}) };
  if (merged.cycle_naming_case === "Shift+Alt+C") {
    merged.cycle_naming_case = "Ctrl+Shift+U";
  }
  return merged;
}

/** 快捷键表独立信号：仅快捷键变更时触发重新绑定（不随其它壳层状态高频重跑）。 */
export const shortcutsSignal = signal<Record<string, string>>(migrateShortcuts(PREFS.shortcuts));

/** 全局搜索跳转高亮锚点：命中设置字段 / 工具区块后滚动到位并短暂高亮。 */
export const searchAnchor = signal<string | null>(null);
let searchAnchorTimer: ReturnType<typeof setTimeout> | null = null;

export function pulseSearchAnchor(anchor: string | null): void {
  searchAnchor.set(anchor);
  if (searchAnchorTimer) clearTimeout(searchAnchorTimer);
  searchAnchorTimer = anchor
    ? setTimeout(() => {
        searchAnchor.set(null);
        searchAnchorTimer = null;
      }, 1600)
    : null;
}

export function requestPopout(toolId: string): void {
  popoutRequest.set(toolId);
}

export const shell = signal<ShellState>({
  view: "welcome",
  currentTool: null,
  overlay: null,
  sidebarCollapsed: PREFS.sidebarCollapsed,
  sidebarQuery: "",
  paletteQuery: "",
  paletteCursor: 0,
  globalQuery: "",
  searchCursor: 0,
  searchMode: "text",
  searchCase: false,
  searchWord: false,
  searchRegex: false,
  searchReplace: "",
  language: initialLang,
  palette: PREFS.palette || "daylight",
  themeMode: PREFS.themeMode || "system",
  favorites: migrateToolIdList(PREFS.favorites ?? []).filter(
    (id) => find(id)?.special === undefined,
  ),
  recents: migrateToolIdList(PREFS.recents ?? []).filter((id) => find(id)?.special === undefined),
  expandedCategories: PREFS.expandedCategories ?? [],
  fontUi: PREFS.fontUi ?? "",
  fontMono: PREFS.fontMono ?? "",
  fontScale: PREFS.fontScale || "standard",
  fontWeight: PREFS.fontWeight || "regular",
  animations: PREFS.animations ?? true,
  customAccent: PREFS.customAccent ?? "",
  settingsSection: "theme",
  aboutSection: "info",
  smartDetection: PREFS.smartDetection ?? false,
  maxHistory: PREFS.maxHistory ?? 100,
  confirmOnClear: PREFS.confirmOnClear ?? true,
  editorDisplay: {
    bracketPairColorization: PREFS.editorDisplay?.bracketPairColorization ?? true,
    stickyScroll: PREFS.editorDisplay?.stickyScroll ?? true,
    indentationGuides: PREFS.editorDisplay?.indentationGuides ?? true,
    wordWrap: PREFS.editorDisplay?.wordWrap ?? true,
    minimap: PREFS.editorDisplay?.minimap ?? true,
    fontSize: PREFS.editorDisplay?.fontSize ?? 13,
    tabSize: PREFS.editorDisplay?.tabSize ?? 2,
    insertSpaces: PREFS.editorDisplay?.insertSpaces ?? true,
  },
  namingConvention: {
    enabled: PREFS.namingConvention?.enabled ?? [],
    order: PREFS.namingConvention?.order ?? [],
  },
  jsonIndent: {
    useTabs: PREFS.jsonIndent?.useTabs ?? false,
    size: PREFS.jsonIndent?.size ?? 2,
  },
  shortcuts: migrateShortcuts(PREFS.shortcuts),
  updateStatus: { status: "idle" },  toasts: [],
  historyTick: 0,
  fileAssocRegistered: BOOT.fileAssocRegistered,
  paths: PREFS.paths,
  detectedTools: [],
  detectedText: "",
  detectDismissed: false,
});

function applyColorScheme(mode: string): void {
  setColorScheme(mode === "light" ? "light" : mode === "dark" ? "dark" : "system");
}

// 首帧前应用主题令牌与外观（模块加载早于首帧；之后仅在设置变更时更新）。
applyThemeTokens(
  PREFS.fontUi ?? "",
  PREFS.fontMono ?? "",
  PREFS.customAccent ?? "",
  PREFS.palette ?? "daylight",
);
applyColorScheme(PREFS.themeMode || "system");
const initialScale = fontSizeScale(PREFS.fontScale || "standard");
if (initialScale !== 1) setFontScale(initialScale);

function update(patch: Partial<ShellState>): void {
  shell.set({ ...shell(), ...patch });
}

function persistPrefs(patch: Record<string, unknown>): void {
  broadcastSession(patch);
  void api.request("shell.update_prefs", patch).catch(() => {
    /* 偏好落盘失败不阻塞交互，与旧壳一致 */
  });
}

/* ------------------------------- 跨窗状态同步 ------------------------------- */

const SYNC_KEY = "qraft.session.sync.v1";
let syncSequence = 0;

function broadcastSession(patch: Record<string, unknown>): void {
  try {
    if (typeof Storage === "undefined" || typeof Storage.setItem !== "function") return;
    syncSequence += 1;
    const payload = { rev: Date.now() * 1000 + (syncSequence % 1000), patch };
    void Storage.setItem(SYNC_KEY, JSON.stringify(payload)).catch(() => {
      /* 存储配额 / 平台拒绝时仅保留本地持久化 */
    });
  } catch {
    /* 跨窗同步不可用时不影响本地操作 */
  }
}

function asStringArray(value: unknown): string[] | null {
  return Array.isArray(value) && value.every((item) => typeof item === "string")
    ? (value as string[])
    : null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * 合并另一个窗口（popout / 主窗）广播的偏好补丁：更新信号、主题、语言、字体与快捷键。
 * 不再次落盘或广播，避免双向回声；供 Storage `change` 事件与单测调用。
 */
export function applySyncedPrefs(patch: Record<string, unknown>): void {
  const next: Partial<ShellState> = {};
  const strings = [
    "palette",
    "themeMode",
    "fontUi",
    "fontMono",
    "fontScale",
    "fontWeight",
    "customAccent",
  ] as const;
  for (const key of strings) {
    if (typeof patch[key] === "string") next[key] = patch[key] as string;
  }
  const booleans = ["sidebarCollapsed", "animations", "smartDetection", "confirmOnClear"] as const;
  for (const key of booleans) {
    if (typeof patch[key] === "boolean") next[key] = patch[key] as boolean;
  }
  if (typeof patch.maxHistory === "number" && Number.isFinite(patch.maxHistory)) {
    next.maxHistory = patch.maxHistory;
  }
  const arrays: Array<"favorites" | "recents" | "expandedCategories"> = [
    "favorites",
    "recents",
    "expandedCategories",
  ];
  for (const key of arrays) {
    const list = asStringArray(patch[key]);
    if (list) next[key] = list;
  }
  if (isRecord(patch.editorDisplay)) {
    next.editorDisplay = { ...shell().editorDisplay, ...(patch.editorDisplay as Partial<api.EditorDisplayPrefs>) };
  }
  if (isRecord(patch.namingConvention)) {
    next.namingConvention = {
      ...shell().namingConvention,
      ...(patch.namingConvention as Partial<api.NamingConventionPrefs>),
    };
  }
  if (isRecord(patch.jsonIndent)) {
    next.jsonIndent = { ...shell().jsonIndent, ...(patch.jsonIndent as Partial<api.JsonIndentPrefs>) };
  }
  let nextShortcuts: Record<string, string> | null = null;
  if (isRecord(patch.shortcuts)) {
    nextShortcuts = { ...shell().shortcuts };
    for (const [key, value] of Object.entries(patch.shortcuts)) {
      if (typeof value === "string") nextShortcuts[key] = value;
    }
    next.shortcuts = nextShortcuts;
  }
  if (typeof patch.language === "string") {
    next.language = setLang(patch.language);
  }
  if (Object.keys(next).length === 0) return;
  update(next);
  if (
    typeof patch.palette === "string" ||
    typeof patch.themeMode === "string" ||
    typeof patch.fontUi === "string" ||
    typeof patch.fontMono === "string" ||
    typeof patch.customAccent === "string"
  ) {
    const state = shell();
    applyThemeTokens(state.fontUi, state.fontMono, state.customAccent, state.palette);
    applyColorScheme(state.themeMode);
  }
  if (typeof patch.fontScale === "string") {
    setFontScale(fontSizeScale(patch.fontScale));
  }
  if (nextShortcuts) shortcutsSignal.set(nextShortcuts);
}

let syncSetupDone = false;

/** 监听其它窗口广播的偏好变更（popout 状态回写）；每个窗口注册一次。 */
export function setupCrossWindowSync(): void {
  if (syncSetupDone) return;
  syncSetupDone = true;
  try {
    if (typeof Storage === "undefined" || typeof Storage.on !== "function") return;
    Storage.on("change", (event) => {
      if (event.key !== SYNC_KEY || !event.value) return;
      try {
        const payload = JSON.parse(event.value) as { patch?: unknown };
        if (isRecord(payload) && isRecord(payload.patch)) {
          applySyncedPrefs(payload.patch);
        }
      } catch {
        /* 忽略无法解析的广播 */
      }
    });
  } catch {
    /* 平台不支持 Storage 事件时退回单窗模式 */
  }
}

/* ------------------------------- Toast ------------------------------- */

let nextToastId = 1;

export function toast(kind: ToastKind, message: string): void {
  const id = nextToastId;
  nextToastId += 1;
  const next = [...shell().toasts, { id, kind, message }];
  update({ toasts: next.slice(Math.max(0, next.length - 4)) });
  setTimeout(() => dismissToast(id), 5000);
}

export function dismissToast(id: number): void {
  update({ toasts: shell().toasts.filter((item) => item.id !== id) });
}

export function toastError(error: unknown): void {
  const message = error instanceof Error ? error.message : String(error);
  toast("error", message);
}

/* ------------------------------- 路由 ------------------------------- */

export function openTool(id: string): void {
  const entry = find(id);
  if (!entry) return;
  if (entry.special === "settings") {
    openOverlay("settings");
    return;
  }
  if (entry.special === "extensions") {
    update({ view: "extensions", overlay: null });
    return;
  }
  update({ view: "tool", currentTool: id, overlay: null });
  pushRecent(id);
}

export function showWelcome(): void {
  update({ view: "welcome", overlay: null });
}

export function showExtensions(): void {
  update({ view: "extensions", overlay: null });
}

export function showHistory(): void {
  update({ view: "history", overlay: null, historyTick: shell().historyTick + 1 });
}

/** Esc 从历史 / 扩展等辅助页返回当前工具或欢迎页（不触碰输入内容）。 */
export function leaveAuxiliaryView(): void {
  const state = shell();
  update({ view: state.currentTool ? "tool" : "welcome", overlay: null });
}

export function openOverlay(overlay: Exclude<OverlayName, null>): void {
  if (overlay === "palette") {
    update({ overlay, paletteQuery: "", paletteCursor: 0 });
    void refreshClipboardDetection();
  } else if (overlay === "search") {
    update({
      overlay,
      globalQuery: "",
      searchCursor: 0,
      searchMode: "text",
      searchCase: false,
      searchWord: false,
      searchRegex: false,
      searchReplace: "",
    });
  } else {
    update({ overlay });
  }
}

export function closeOverlay(): void {
  update({ overlay: null });
}

export function toggleOverlay(overlay: Exclude<OverlayName, null>): void {
  if (shell().overlay === overlay) {
    closeOverlay();
  } else {
    openOverlay(overlay);
  }
}

/* ------------------------------- 主题 / 语言 / 字体 ------------------------------- */

export function setThemeMode(mode: string): void {
  update({ themeMode: mode });
  applyColorScheme(mode);
  persistPrefs({ themeMode: mode });
}

/** 切换预设色板（`preset:<id>` / `system`）；`daylight` 等旧 ID 表示 Linear 默认外观。 */
export function setPalettePreset(paletteId: string): void {
  const preset = palettePreset(paletteId);
  const themeMode =
    paletteId === "system" ? "system" : preset ? preset.mode : shell().themeMode;
  update({ palette: paletteId, themeMode });
  applyThemeTokens(shell().fontUi, shell().fontMono, shell().customAccent, paletteId);
  applyColorScheme(themeMode);
  persistPrefs({ palette: paletteId, themeMode });
}

export function setLanguageCode(value: string): void {
  const normalized = setLang(value);
  update({ language: normalized });
  persistPrefs({ language: normalized });
}

export function toggleLanguage(): void {
  setLanguageCode(lang() === "en-US" ? "zh-CN" : "en-US");
}

export function setAnimations(enabled: boolean): void {
  update({ animations: enabled });
  persistPrefs({ animations: enabled });
}

export function setFontUi(font: string): void {
  update({ fontUi: font });
  applyThemeTokens(font, shell().fontMono, shell().customAccent, shell().palette);
  persistPrefs({ fontUi: font });
}

export function setFontMono(font: string): void {
  update({ fontMono: font });
  applyThemeTokens(shell().fontUi, font, shell().customAccent, shell().palette);
  persistPrefs({ fontMono: font });
}

export function setCustomAccent(accent: string): void {
  update({ customAccent: accent });
  applyThemeTokens(shell().fontUi, shell().fontMono, accent, shell().palette);
  persistPrefs({ customAccent: accent });
}

export function setFontScaleLevel(level: string): void {
  update({ fontScale: level });
  setFontScale(fontSizeScale(level));
  persistPrefs({ fontScale: level });
}

export function setFontWeightLevel(level: string): void {
  update({ fontWeight: level });
  persistPrefs({ fontWeight: level });
}

export function setSmartDetection(enabled: boolean): void {
  update({ smartDetection: enabled });
  persistPrefs({ smartDetection: enabled });
  if (enabled) {
    void refreshClipboardDetection();
  } else {
    update({ detectedTools: [], detectedText: "" });
  }
}

export function setMaxHistory(value: number): void {
  const clamped = Math.max(0, Math.min(10000, Math.round(value) || 0));
  update({ maxHistory: clamped });
  persistPrefs({ maxHistory: clamped });
}

export function setConfirmOnClear(enabled: boolean): void {
  update({ confirmOnClear: enabled });
  persistPrefs({ confirmOnClear: enabled });
}

export function setEditorDisplay(patch: Partial<api.EditorDisplayPrefs>): void {
  const next = { ...shell().editorDisplay, ...patch };
  update({ editorDisplay: next });
  persistPrefs({ editorDisplay: next });
}

export function setNamingConvention(patch: Partial<api.NamingConventionPrefs>): void {
  const next = { ...shell().namingConvention, ...patch };
  update({ namingConvention: next });
  persistPrefs({ namingConvention: next });
}

export function setJsonIndent(patch: Partial<api.JsonIndentPrefs>): void {
  const next = { ...shell().jsonIndent, ...patch };
  update({ jsonIndent: next });
  persistPrefs({ jsonIndent: next });
}

export function setShortcut(key: string, value: string): void {
  const next = { ...shell().shortcuts, [key]: value };
  update({ shortcuts: next });
  shortcutsSignal.set(next);
  persistPrefs({ shortcuts: { [key]: value } });
}

/** 重置指定配置段（shortcuts / editor / json_formatter / general）为默认值。 */
export async function resetConfigSection(section: string): Promise<void> {
  try {
    await api.request("shell.reset_prefs", { section });
    if (section === "shortcuts") {
      const defaults = { ...SHORTCUT_DEFAULTS };
      update({ shortcuts: { ...defaults } });
      shortcutsSignal.set(defaults);
    } else if (section === "editor") {
      update({
        editorDisplay: {
          bracketPairColorization: true,
          stickyScroll: true,
          indentationGuides: true,
          wordWrap: true,
          minimap: true,
          fontSize: 13,
          tabSize: 2,
          insertSpaces: true,
        },
        namingConvention: {
          enabled: ["SNAKE_CASE", "CamelCase", "camelCase", "snake_case"],
          order: [
            "snake_case",
            "camelCase",
            "SNAKE_CASE",
            "CamelCase",
            "kebab-case",
            "space case",
            "Camel Case",
          ],
        },
      });
    } else if (section === "json_formatter") {
      update({ jsonIndent: { useTabs: false, size: 2 } });
    }
    toast("success", t("已恢复默认设置"));
  } catch (error) {
    toastError(error);
  }
}

export function setSettingsSection(section: string): void {
  update({ settingsSection: section });
}

export function setAboutSection(section: string): void {
  update({ aboutSection: section });
}

/* ------------------------------- 侧栏 / 分类 / 收藏 / 最近 ------------------------------- */

export function toggleSidebar(): void {
  const collapsed = !shell().sidebarCollapsed;
  update({ sidebarCollapsed: collapsed });
  persistPrefs({ sidebarCollapsed: collapsed });
}

export function setSidebarQuery(query: string): void {
  update({ sidebarQuery: query });
}

export function toggleCategory(id: string): void {
  const current = shell().expandedCategories;
  const next = current.includes(id) ? current.filter((item) => item !== id) : [...current, id];
  update({ expandedCategories: next });
  persistPrefs({ expandedCategories: next });
}

export function expandCategory(id: string): void {
  if (shell().expandedCategories.includes(id)) return;
  const next = [...shell().expandedCategories, id];
  update({ expandedCategories: next });
  persistPrefs({ expandedCategories: next });
}

export function isFavorite(toolId: string): boolean {
  return shell().favorites.includes(toolId);
}

export function toggleFavorite(toolId: string): void {
  const entry = find(toolId);
  if (!entry || entry.special || toolId === defaultToolId()) return;
  const current = shell().favorites;
  const next = current.includes(toolId)
    ? current.filter((id) => id !== toolId)
    : [...current, toolId];
  update({ favorites: next });
  persistPrefs({ favorites: next });
}

/** 收藏排序：上移 / 下移一位（右键菜单与设置持久化）。 */
export function moveFavorite(toolId: string, direction: "up" | "down"): void {
  const list = [...shell().favorites];
  const index = list.indexOf(toolId);
  if (index < 0) return;
  const target = direction === "up" ? index - 1 : index + 1;
  if (target < 0 || target >= list.length) return;
  [list[index], list[target]] = [list[target], list[index]];
  update({ favorites: list });
  persistPrefs({ favorites: list });
}

/* ------------------------------- 剪贴板智能检测 ------------------------------- */

/** 读取剪贴板并刷新智能检测建议（设置开启时；窗口聚焦 / 打开命令面板时调用）。 */
export async function refreshClipboardDetection(): Promise<void> {
  if (!shell().smartDetection) return;
  try {
    const raw = await Clipboard.readText();
    const text = raw.trim();
    if (!text) {
      if (shell().detectedTools.length > 0 || shell().detectedText !== "") {
        update({ detectedTools: [], detectedText: "" });
      }
      return;
    }
    if (text === shell().detectedText && shell().detectedTools.length > 0) {
      if (shell().detectDismissed) update({ detectDismissed: false });
      return;
    }
    const results = detectClipboardTools(text);
    update({ detectedTools: results, detectedText: text, detectDismissed: false });
  } catch {
    /* 剪贴板读取失败不影响主流程 */
  }
}

export function dismissDetect(): void {
  update({ detectDismissed: true });
}

export function pushRecent(toolId: string): void {
  const next = [toolId, ...shell().recents.filter((id) => id !== toolId)].slice(0, 12);
  update({ recents: next });
  persistPrefs({ recents: next });
}

/* ------------------------------- 命令面板 / 全局搜索 ------------------------------- */

export function paletteActions(): PaletteItem[] {
  const state = shell();
  const actions: PaletteItem[] = [];
  if (state.view === "tool" && state.currentTool) {
    const currentTool = state.currentTool;
    actions.push({
      key: "popout",
      icon: "external-link",
      label: pick("在新窗口打开当前工具", "Open current tool in new window"),
      group: "action",
      match: "popout new window 新窗口 弹出",
      run: () => requestPopout(currentTool),
    });
  }
  actions.push(
    { key: "home", icon: "house", label: t("首页"), group: "action", match: "首页 home welcome", run: showWelcome },
    { key: "settings", icon: "settings", label: t("设置"), group: "action", match: "设置 settings preferences", run: () => openOverlay("settings") },
    { key: "history", icon: "history", label: t("历史"), group: "action", match: "历史 history", run: showHistory },
    {
      key: "clear-history",
      icon: "trash",
      label: pick("清空历史", "Clear history"),
      group: "action",
      match: "清空历史 clear history",
      run: () => void clearHistory(),
    },
    { key: "extensions", icon: "puzzle", label: t("扩展"), group: "action", match: "扩展 extensions plugins", run: showExtensions },
    { key: "about", icon: "info", label: t("关于"), group: "action", match: "关于 about version", run: () => openOverlay("about") },
  );
  return actions;
}

/** 命令面板条目：检测分组（不筛选）+ 动作 + 工具模糊搜索（中英/关键词 + 分类徽标）。 */
export function paletteItems(): PaletteItem[] {
  const state = shell();
  const query = state.paletteQuery.trim().toLowerCase();
  const detected: PaletteItem[] =
    state.smartDetection && !state.detectDismissed
      ? state.detectedTools
          .map((detection) => ({ detection, entry: find(detection.toolId) }))
          .filter((item) => item.entry !== undefined)
          .map(({ detection, entry }) => {
            const matched = entry as NonNullable<typeof entry>;
            return {
              key: `detect-${matched.id}`,
              icon: matched.icon,
              label: displayName(matched),
              description: t(detection.reason),
              group: "detect",
              run: () => {
                requestHandoff(matched.id, state.detectedText);
                openTool(matched.id);
              },
            };
          })
      : [];
  const actions = paletteActions().filter(
    (action) =>
      !query ||
      action.label.toLowerCase().includes(query) ||
      (action.match ?? "").toLowerCase().includes(query),
  );
  const tools = catalogSearch(state.paletteQuery).map<PaletteItem>((entry) => {
    const category = categoryById(entry.category);
    return {
      key: entry.id,
      icon: entry.icon,
      label: displayName(entry),
      description: displayDescription(entry),
      badge: category ? categoryLabel(category) : entry.category,
      group: "tool",
      run: () => openTool(entry.id),
    };
  });
  // 与 Tauri 同序：剪贴板检测 → 工具（模糊匹配）→ 操作；不再截断到 24 条。
  return [...detected, ...tools, ...actions];
}

export function searchResults() {
  return catalogSearch(shell().globalQuery).slice(0, 18);
}

export function setPaletteQuery(query: string): void {
  update({ paletteQuery: query, paletteCursor: 0 });
}

export function setGlobalQuery(query: string): void {
  update({ globalQuery: query, searchCursor: 0 });
}

export function setSearchMode(mode: "feature" | "text"): void {
  update({ searchMode: mode, searchCursor: 0 });
}

export function toggleSearchCase(): void {
  update({ searchCase: !shell().searchCase, searchCursor: 0 });
}

export function toggleSearchWord(): void {
  update({ searchWord: !shell().searchWord, searchCursor: 0 });
}

export function toggleSearchRegex(): void {
  update({ searchRegex: !shell().searchRegex, searchCursor: 0 });
}

export function setSearchReplace(value: string): void {
  update({ searchReplace: value });
}

export function setSearchCursor(index: number): void {
  update({ searchCursor: index });
}

export function movePaletteCursor(delta: number): void {
  const total = paletteItems().length;
  if (total === 0) return;
  const current = Math.min(shell().paletteCursor, total - 1);
  update({ paletteCursor: (((current + delta) % total) + total) % total });
}

export function moveSearchCursor(delta: number, totalOverride?: number): void {
  const total = totalOverride ?? searchResults().length;
  if (total <= 0) return;
  const current = Math.min(shell().searchCursor, total - 1);
  update({ searchCursor: (((current + delta) % total) + total) % total });
}

export function submitPaletteCursor(): void {
  const items = paletteItems();
  if (items.length === 0) return;
  const index = Math.min(shell().paletteCursor, items.length - 1);
  const item = items[index];
  if (!item) return;
  closeOverlay();
  item.run();
}

export function submitSearchCursor(): void {
  const results = searchResults();
  if (results.length === 0) return;
  const index = Math.min(shell().searchCursor, results.length - 1);
  const entry = results[index];
  if (entry) openTool(entry.id);
}

/* ------------------------------- 更新检查 ------------------------------- */

type UpdateResponse =
  | { status: "available"; version: string; notes: string }
  | { status: "latest" }
  | { status: "error"; message: string };

/** 更新检查 / 安装进行中（用于禁用重复触发按钮）。 */
export function updateBusy(): boolean {
  const status = shell().updateStatus;
  if (status.status === "checking") return true;
  return status.status === "available" && Boolean((status as { installing?: boolean }).installing);
}

export async function checkUpdate(): Promise<void> {
  openOverlay("update");
  update({ updateStatus: { status: "checking" } });
  try {
    const response = await api.request<UpdateResponse>("shell.check_update", {
      currentVersion: version,
    });
    if (response.status === "available") {
      const isEn = lang() === "en-US";
      const message = isEn
        ? `New version v${response.version} available (current v${version})`
        : `发现新版本 v${response.version}（当前 v${version}）`;
      let online: {
        version: string;
        notes: string;
        canInstall: boolean;
        url: string;
      } | null = null;
      try {
        const found = await checkForUpdate({ locale: isEn ? "en" : "zh-CN" });
        if (found) {
          online = {
            version: found.version,
            notes: found.notes ?? "",
            canInstall: found.canInstall,
            url: found.url,
          };
        }
      } catch {
        /* 开发运行或更新源不可达时回退为打开发布页 */
      }
      update({
        updateStatus: {
          status: "available",
          message,
          notes: response.notes ?? "",
          online,
          installing: false,
          progress: null,
          installError: null,
        },
      });
    } else if (response.status === "latest") {
      update({ updateStatus: { status: "latest", message: t("当前已是最新版本") } });
    } else {
      update({ updateStatus: { status: "error", message: response.message } });
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    update({ updateStatus: { status: "error", message } });
  }
}

/** 通过 nsh/updater 下载并安装在线更新（下载进度回填弹窗，完成后自动重启）。 */
export async function installOnlineUpdate(): Promise<void> {
  const current = shell().updateStatus;
  if (current.status !== "available" || !current.online?.canInstall) return;
  update({ updateStatus: { ...current, installing: true, progress: 0, installError: null } });
  try {
    await downloadUpdate((progress) => {
      const latest = shell().updateStatus;
      if (latest.status === "available") {
        const percent =
          progress.total && progress.total > 0
            ? Math.round((progress.received / progress.total) * 100)
            : null;
        update({ updateStatus: { ...latest, progress: percent } });
      }
    });
    await installAndRestart();
  } catch (error) {
    const latest = shell().updateStatus;
    if (latest.status === "available") {
      update({
        updateStatus: {
          ...latest,
          installing: false,
          installError: error instanceof Error ? error.message : String(error),
        },
      });
    }
  }
}

/** 通过 nsh/updater 下载更新并安排退出时安装（不打断当前工作）。 */
export async function installOnlineOnQuit(): Promise<void> {
  const current = shell().updateStatus;
  if (current.status !== "available" || !current.online?.canInstall) return;
  update({ updateStatus: { ...current, installing: true, progress: 0, installError: null } });
  try {
    await downloadUpdate((progress) => {
      const latest = shell().updateStatus;
      if (latest.status === "available") {
        const percent =
          progress.total && progress.total > 0
            ? Math.round((progress.received / progress.total) * 100)
            : null;
        update({ updateStatus: { ...latest, progress: percent } });
      }
    });
    await installOnQuit();
    const latest = shell().updateStatus;
    if (latest.status === "available") {
      update({ updateStatus: { ...latest, installing: false, progress: 100, installError: null } });
    }
    toast("success", pick("已安排退出时安装更新", "Update installs when Qraft quits"));
  } catch (error) {
    const latest = shell().updateStatus;
    if (latest.status === "available") {
      update({
        updateStatus: {
          ...latest,
          installing: false,
          installError: error instanceof Error ? error.message : String(error),
        },
      });
    }
  }
}

/* ------------------------------- 历史 / 文件关联 ------------------------------- */

export function notifyHistory(): void {
  update({ historyTick: shell().historyTick + 1 });
}

export async function clearHistory(): Promise<boolean> {
  try {
    await api.request("shell.clear_history");
    notifyHistory();
    toast("success", t("历史已清空"));
    return true;
  } catch (error) {
    toastError(error);
    return false;
  }
}

export async function fileAssocAction(action: "register" | "unregister"): Promise<void> {
  try {
    const response = await api.request<{ registered: boolean }>("shell.file_assoc", { action });
    update({ fileAssocRegistered: response.registered });
    toast("success", t(action === "register" ? "已注册文件关联" : "已撤销文件关联"));
  } catch (error) {
    toastError(error);
  }
}

export async function refreshFileAssoc(): Promise<void> {
  try {
    const response = await api.request<{ registered: boolean }>("shell.file_assoc", {
      action: "status",
    });
    update({ fileAssocRegistered: response.registered });
  } catch {
    /* 状态查询失败保持原值 */
  }
}

/* ------------------------------- 窗口 ------------------------------- */

export function collapsedForWindow(): boolean {
  // 窄窗不再强制轨栏：用户可在 720px 窗口内展开侧栏（与 Tauri 同口径）。
  return shell().sidebarCollapsed;
}

export function sidebarVisualWidth(): number {
  return collapsedForWindow() ? 56 : 224;
}

/** 主区内容宽度（窗口宽 - 侧栏），欢迎页网格 / PDF 适合宽度复用。 */
export function contentWidth(): number {
  return Math.max(320, windowSize().width - sidebarVisualWidth());
}
