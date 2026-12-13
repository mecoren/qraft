import { beforeEach, describe, expect, it } from 'vitest';

import {
  applyShellPrefsSnapshot,
  isRemoteNewer,
  snapshotPayload,
  type ShellPrefsSnapshot,
} from './shell-prefs-sync';
import { useUiStore } from '@/store/uiStore';
import {
  FONT_FAMILY_STORAGE_KEY,
  FONT_SIZE_STORAGE_KEY,
  FONT_WEIGHT_STORAGE_KEY,
  MONO_FONT_FAMILY_STORAGE_KEY,
} from './theme';

function snapshot(overrides: Partial<ShellPrefsSnapshot> = {}): ShellPrefsSnapshot {
  return {
    favorites: ['base64_codec'],
    recents: ['base64_codec'],
    sidebarCollapsed: true,
    expandedCategories: ['text'],
    smartDetection: true,
    palette: 'obsidian',
    themeMode: 'dark',
    fontUi: 'Inter',
    fontMono: 'JetBrains Mono',
    fontScale: 'large',
    fontWeight: 'semibold',
    updatedAt: 100,
    source: 'gpui',
    ...overrides,
  };
}

beforeEach(() => {
  localStorage.clear();
  useUiStore.setState({
    favorites: [],
    recents: [],
    sidebarCollapsed: false,
    expandedCategories: [],
    smartDetectionEnabled: false,
  });
});

describe('shell prefs sync', () => {
  it('accepts only newer gpui snapshots', () => {
    expect(isRemoteNewer(snapshot({ updatedAt: 101 }), 100)).toBe(true);
    expect(isRemoteNewer(snapshot({ updatedAt: 100 }), 100)).toBe(false);
    expect(isRemoteNewer(snapshot({ updatedAt: 200, source: 'tauri' }), 0)).toBe(false);
    expect(isRemoteNewer(undefined, 0)).toBe(false);
  });

  it('ignores timestamps and source when comparing payloads', () => {
    const a = snapshot({ updatedAt: 1, source: 'tauri' });
    const b = snapshot({ updatedAt: 2, source: 'gpui' });
    expect(snapshotPayload(a)).toBe(snapshotPayload(b));
    expect(snapshotPayload(a)).not.toBe(snapshotPayload({ ...a, favorites: [] }));
  });

  it('applies a shared snapshot to the tauri store and localStorage', () => {
    applyShellPrefsSnapshot(snapshot());

    const state = useUiStore.getState();
    expect(state.favorites).toEqual(['base64_codec']);
    expect(state.recents).toEqual(['base64_codec']);
    expect(state.sidebarCollapsed).toBe(true);
    expect(state.expandedCategories).toEqual(['text']);
    expect(state.smartDetectionEnabled).toBe(true);
    expect(localStorage.getItem(FONT_FAMILY_STORAGE_KEY)).toBe('Inter');
    expect(localStorage.getItem(MONO_FONT_FAMILY_STORAGE_KEY)).toBe('JetBrains Mono');
    expect(localStorage.getItem(FONT_SIZE_STORAGE_KEY)).toBe('2');
    expect(localStorage.getItem(FONT_WEIGHT_STORAGE_KEY)).toBe('3');
  });

  it('falls back to defaults for unknown font levels', () => {
    applyShellPrefsSnapshot(snapshot({ fontScale: 'unknown', fontWeight: 'unknown' }));
    expect(localStorage.getItem(FONT_SIZE_STORAGE_KEY)).toBe('1');
    expect(localStorage.getItem(FONT_WEIGHT_STORAGE_KEY)).toBe('1');
  });
});
