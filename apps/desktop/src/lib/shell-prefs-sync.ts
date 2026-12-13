/**
 * 跨壳偏好快照 —— 在 Tauri localStorage 与 GPUI `prefs.json` 之间双向同步。
 *
 * 背景：Tauri 的收藏 / 最近使用 / 主题 / 字体存在 WebView2 localStorage，
 * GPUI 无法直接读取；共享 `config.json` 的 `tool_prefs.shell_ui` 是两个进程
 * 都能读写的唯一通道。
 *
 * 同步规则：
 * - 快照带 `updatedAt`（毫秒）与 `source`（tauri / gpui）。
 * - 本地记录上次同步时间；远端快照更新且来源为 GPUI 时，先应用到 Tauri。
 * - 否则以 Tauri 本地值为准，写入新快照。
 * - 任一侧修改都会刷新 `updatedAt`，形成「最后写入者胜出」的可解释冲突策略。
 */

import {
  applyPalette,
  getStoredPaletteId,
  getStoredThemeMode,
  setPalette,
  setThemeMode,
  type PaletteId,
  type ThemeMode,
} from './color-theme';
import {
  applyFontFamily,
  applyFontSizeLevel,
  applyFontWeightLevel,
  applyMonoFontFamily,
  FONT_FAMILY_STORAGE_KEY,
  FONT_SIZE_STORAGE_KEY,
  FONT_WEIGHT_STORAGE_KEY,
  MONO_FONT_FAMILY_STORAGE_KEY,
} from './theme';
import { useConfigStore } from '@/store/configStore';
import { useUiStore } from '@/store/uiStore';
import type { CatalogCategoryId } from '@/lib/tool-catalog';

const SNAPSHOT_KEY = 'tool_prefs.shell_ui';
const SYNCED_AT_KEY = 'qraft_shell_prefs_synced_at';
const SHELL_PREFS_CHANGED_EVENT = 'qraft:shell-prefs-changed';

const FONT_SCALES = ['small', 'standard', 'large', 'xlarge', 'xxlarge'] as const;
const FONT_WEIGHTS = ['light', 'regular', 'medium', 'semibold', 'bold'] as const;
const PALETTES: PaletteId[] = [
  'obsidian',
  'deep-sea',
  'twilight',
  'emerald-night',
  'daylight',
  'custom',
  'system',
];
const THEME_MODES: ThemeMode[] = ['light', 'dark', 'system'];

export interface ShellPrefsSnapshot {
  favorites: string[];
  recents: string[];
  sidebarCollapsed: boolean;
  expandedCategories: string[];
  smartDetection: boolean;
  palette: string;
  themeMode: string;
  fontUi: string;
  fontMono: string;
  fontScale: string;
  fontWeight: string;
  updatedAt?: number;
  source?: 'tauri' | 'gpui';
}

/** 去掉时间戳/来源后的业务载荷，用于判断两侧是否真的有差异。 */
export function snapshotPayload(snapshot: ShellPrefsSnapshot): string {
  return JSON.stringify({
    favorites: snapshot.favorites,
    recents: snapshot.recents,
    sidebarCollapsed: snapshot.sidebarCollapsed,
    expandedCategories: snapshot.expandedCategories,
    smartDetection: snapshot.smartDetection,
    palette: snapshot.palette,
    themeMode: snapshot.themeMode,
    fontUi: snapshot.fontUi,
    fontMono: snapshot.fontMono,
    fontScale: snapshot.fontScale,
    fontWeight: snapshot.fontWeight,
  });
}

/** 远端快照是否由 GPUI 写入且比本地同步点更新。 */
export function isRemoteNewer(
  remote: ShellPrefsSnapshot | undefined,
  syncedAt: number,
): remote is ShellPrefsSnapshot & { updatedAt: number } {
  return Boolean(remote?.source === 'gpui' && remote.updatedAt && remote.updatedAt > syncedAt);
}

function readLocalSyncedAt(): number {
  const raw = localStorage.getItem(SYNCED_AT_KEY);
  const value = raw === null ? 0 : Number.parseInt(raw, 10);
  return Number.isNaN(value) ? 0 : value;
}

function writeLocalSyncedAt(value: number): void {
  localStorage.setItem(SYNCED_AT_KEY, String(value));
}

function getStoredFontSizeLevel(): number {
  const raw = localStorage.getItem(FONT_SIZE_STORAGE_KEY);
  const value = raw === null ? 1 : Number.parseInt(raw, 10);
  return Number.isNaN(value) ? 1 : value;
}

function getStoredFontWeightLevel(): number {
  const raw = localStorage.getItem(FONT_WEIGHT_STORAGE_KEY);
  const value = raw === null ? 1 : Number.parseInt(raw, 10);
  return Number.isNaN(value) ? 1 : value;
}

function readSnapshot(now = Date.now()): ShellPrefsSnapshot {
  const ui = useUiStore.getState();
  const size = Math.max(0, Math.min(FONT_SCALES.length - 1, getStoredFontSizeLevel()));
  const weight = Math.max(0, Math.min(FONT_WEIGHTS.length - 1, getStoredFontWeightLevel()));
  return {
    favorites: ui.favorites,
    recents: ui.recents,
    sidebarCollapsed: ui.sidebarCollapsed,
    expandedCategories: ui.expandedCategories,
    smartDetection: ui.smartDetectionEnabled,
    palette: getStoredPaletteId(),
    themeMode: getStoredThemeMode(),
    fontUi: getStoredFontFamily(),
    fontMono: getStoredMonoFontFamily(),
    fontScale: FONT_SCALES[size],
    fontWeight: FONT_WEIGHTS[weight],
    updatedAt: now,
    source: 'tauri',
  };
}

function indexOfOrDefault(values: readonly string[], value: string, fallback: number): number {
  const index = values.indexOf(value);
  return index === -1 ? fallback : index;
}

function getStoredFontFamily(): string {
  return localStorage.getItem(FONT_FAMILY_STORAGE_KEY) ?? '';
}

function getStoredMonoFontFamily(): string {
  return localStorage.getItem(MONO_FONT_FAMILY_STORAGE_KEY) ?? '';
}

/** 把共享快照应用到 Tauri 的 store / localStorage / DOM。 */
export function applyShellPrefsSnapshot(snapshot: ShellPrefsSnapshot): void {
  useUiStore.setState({
    favorites: snapshot.favorites ?? [],
    recents: (snapshot.recents ?? []).slice(0, 12),
    sidebarCollapsed: Boolean(snapshot.sidebarCollapsed),
    expandedCategories: (snapshot.expandedCategories ?? []) as CatalogCategoryId[],
    smartDetectionEnabled: Boolean(snapshot.smartDetection),
  });

  if (THEME_MODES.includes(snapshot.themeMode as ThemeMode)) {
    setThemeMode(snapshot.themeMode as ThemeMode);
  }
  if (PALETTES.includes(snapshot.palette as PaletteId)) {
    setPalette(snapshot.palette as PaletteId);
  } else {
    applyPalette(getStoredPaletteId());
  }

  if (snapshot.fontUi) {
    localStorage.setItem(FONT_FAMILY_STORAGE_KEY, snapshot.fontUi);
  } else {
    localStorage.removeItem(FONT_FAMILY_STORAGE_KEY);
  }
  applyFontFamily(snapshot.fontUi || null);

  if (snapshot.fontMono) {
    localStorage.setItem(MONO_FONT_FAMILY_STORAGE_KEY, snapshot.fontMono);
  } else {
    localStorage.removeItem(MONO_FONT_FAMILY_STORAGE_KEY);
  }
  applyMonoFontFamily(snapshot.fontMono || null);

  const scaleIndex = indexOfOrDefault(FONT_SCALES, snapshot.fontScale, 1);
  localStorage.setItem(FONT_SIZE_STORAGE_KEY, String(scaleIndex));
  applyFontSizeLevel(scaleIndex);

  const weightIndex = indexOfOrDefault(FONT_WEIGHTS, snapshot.fontWeight, 1);
  localStorage.setItem(FONT_WEIGHT_STORAGE_KEY, String(weightIndex));
  applyFontWeightLevel(weightIndex);
}

/**
 * 执行一次同步；配置未加载时直接返回。
 *
 * 先应用更新的 GPUI 快照，否则把 Tauri 本地值写回共享 config。
 */
export function syncShellPrefsToConfig(force = false): void {
  if (import.meta.env.MODE === 'test') return;
  const config = useConfigStore.getState().config;
  if (!config) return;

  const remote = config.tool_prefs?.shell_ui as ShellPrefsSnapshot | undefined;
  const syncedAt = readLocalSyncedAt();

  if (isRemoteNewer(remote, syncedAt)) {
    applyingRemoteUntil = Date.now() + 100;
    applyShellPrefsSnapshot(remote);
    writeLocalSyncedAt(remote.updatedAt);
    return;
  }

  const local = readSnapshot();
  if (!force && remote && snapshotPayload(remote) === snapshotPayload(local)) {
    writeLocalSyncedAt(remote.updatedAt ?? local.updatedAt ?? 0);
    return;
  }

  const next = { ...local, updatedAt: Date.now(), source: 'tauri' as const };
  void useConfigStore.getState().setConfig(SNAPSHOT_KEY, next);
  writeLocalSyncedAt(next.updatedAt);
}

let syncTimer: ReturnType<typeof setTimeout> | null = null;
let applyingRemoteUntil = 0;

/** 合并高频变更（拖动侧栏/连续切换主题）为一次写盘。 */
export function scheduleShellPrefsSync(delayMs = 250): void {
  if (syncTimer !== null) clearTimeout(syncTimer);
  syncTimer = setTimeout(() => {
    syncTimer = null;
    syncShellPrefsToConfig();
  }, delayMs);
}

/**
 * 启动双向同步：启动同步一次，并订阅 store / DOM 属性 / 窗口焦点变化。
 *
 * DOM 属性负责捕获主题、字体族、字号、字重这类直接写 localStorage 与
 * 根元素样式的变更；store 订阅负责收藏/最近/侧栏。返回清理函数。
 */
export function startShellPrefsSync(): () => void {
  syncShellPrefsToConfig();

  const unsubscribe = useUiStore.subscribe((state, previous) => {
    const changed =
      state.favorites !== previous.favorites ||
      state.recents !== previous.recents ||
      state.sidebarCollapsed !== previous.sidebarCollapsed ||
      state.expandedCategories !== previous.expandedCategories ||
      state.smartDetectionEnabled !== previous.smartDetectionEnabled;
    if (changed) scheduleShellPrefsSync();
  });

  const onChanged = (): void => {
    if (Date.now() < applyingRemoteUntil) return;
    scheduleShellPrefsSync();
  };
  const observer = typeof MutationObserver === 'undefined' ? null : new MutationObserver(onChanged);
  observer?.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['data-palette', 'class', 'style'],
  });

  window.addEventListener(SHELL_PREFS_CHANGED_EVENT, onChanged);
  window.addEventListener('focus', onChanged);
  window.addEventListener('beforeunload', onChanged);

  return () => {
    if (syncTimer !== null) {
      clearTimeout(syncTimer);
      syncTimer = null;
    }
    unsubscribe();
    observer?.disconnect();
    window.removeEventListener(SHELL_PREFS_CHANGED_EVENT, onChanged);
    window.removeEventListener('focus', onChanged);
    window.removeEventListener('beforeunload', onChanged);
  };
}

/** 兼容旧调用点：启动完成后同步一次。 */
export function exportShellPrefsToConfig(): void {
  syncShellPrefsToConfig();
}
