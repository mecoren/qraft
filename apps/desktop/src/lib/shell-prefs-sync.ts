/**
 * 跨壳偏好快照 —— 把 Tauri 的 localStorage 偏好导出到共享 `config.json`。
 *
 * Tauri 的收藏 / 最近使用 / 调色板 / 字体存在 WebView2 localStorage，GPUI
 * 无法直接读取；因此 Tauri 启动完成后把当前值写入
 * `tool_prefs.shell_ui`，GPUI 首次没有 `prefs.json` 时从该快照导入。
 *
 * 只导出、不反向应用：Tauri 仍以 localStorage 为准，避免两套存储互相覆盖。
 * 目标键已存在时不覆盖，防止把 GPUI 侧更新过的快照写回旧值。
 */

import { getStoredPaletteId, getStoredThemeMode } from './color-theme';
import {
  getStoredFontFamily,
  getStoredFontSizeLevel,
  getStoredFontWeightLevel,
  getStoredMonoFontFamily,
} from './theme';
import { useConfigStore } from '@/store/configStore';
import { useUiStore } from '@/store/uiStore';

const FONT_SCALES = ['small', 'standard', 'large', 'xlarge', 'xxlarge'] as const;
const FONT_WEIGHTS = ['light', 'regular', 'medium', 'semibold', 'bold'] as const;

interface ShellPrefsSnapshot {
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
}

function readSnapshot(): ShellPrefsSnapshot {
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
    fontUi: getStoredFontFamily() ?? '',
    fontMono: getStoredMonoFontFamily() ?? '',
    fontScale: FONT_SCALES[size],
    fontWeight: FONT_WEIGHTS[weight],
  };
}

/**
 * 首次启动时把 Tauri 偏好写入共享 config；已有快照时跳过。
 *
 * 在 App 挂载、config 加载完成后调用；测试环境不触发 IPC。
 */
export function exportShellPrefsToConfig(): void {
  if (import.meta.env.MODE === 'test') return;
  const config = useConfigStore.getState().config;
  if (!config) return;
  if (config.tool_prefs?.shell_ui) return;
  void useConfigStore.getState().setConfig('tool_prefs.shell_ui', readSnapshot());
}
