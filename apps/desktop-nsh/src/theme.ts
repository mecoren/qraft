//! Linear 设计语言 → NSH 主题 token。
//!
//! 暗色：暖黑画布 `#0E0E10`、表面 `#161618/#1D1D20`、7% 白发丝线、三档 ink、
//! indigo `#5E6AD2`（仅选中态与唯一主按钮）。亮色：纸白画布 `#F7F8FA`、白色面板、
//! `#EFF0F3` 抬升面、7% 墨色发丝线。旧调色板 ID 保留用于持久化兼容，统一落到
//! Linear 暗色 / 亮色。

import { setTheme } from "nsh";

import { PALETTE_PRESETS, type PalettePreset } from "./palettes";
import { FONT_MONO_FAMILY, FONT_SANS_FAMILY } from "./tokens";

export interface Rgba {
  r: number;
  g: number;
  b: number;
  a: number;
}

/** 解析 `#rrggbb` / `#rgb`。 */
export function parseHex(value: string): Rgba | null {
  const hex = value.trim().replace(/^#/, "");
  const expand = (part: string) => parseInt(part.length === 1 ? part + part : part, 16);
  if (hex.length === 3) {
    return { r: expand(hex[0]), g: expand(hex[1]), b: expand(hex[2]), a: 1 };
  }
  if (hex.length === 6) {
    return {
      r: expand(hex.slice(0, 2)),
      g: expand(hex.slice(2, 4)),
      b: expand(hex.slice(4, 6)),
      a: 1,
    };
  }
  return null;
}

/** source-over 叠色（sRGB），与旧主题 `mix` 同口径。 */
export function mix(base: Rgba, overlay: Rgba, alpha: number): Rgba {
  const a = Math.max(0, Math.min(1, alpha)) * overlay.a;
  const outA = a + base.a * (1 - a);
  if (outA <= 0.0001) return { r: 0, g: 0, b: 0, a: 0 };
  return {
    r: (overlay.r * a + base.r * base.a * (1 - a)) / outA,
    g: (overlay.g * a + base.g * base.a * (1 - a)) / outA,
    b: (overlay.b * a + base.b * base.a * (1 - a)) / outA,
    a: outA,
  };
}

function hex2(value: number): string {
  return Math.max(0, Math.min(255, Math.round(value))).toString(16).padStart(2, "0");
}

/** Rgba → `#rrggbbaa`（NSH 主题颜色 token 通用格式）。 */
export function toHex(color: Rgba): string {
  return `#${hex2(color.r)}${hex2(color.g)}${hex2(color.b)}${hex2(color.a * 255)}`;
}

const opaque = (hex: number, a = 1): Rgba => ({
  r: (hex >> 16) & 0xff,
  g: (hex >> 8) & 0xff,
  b: hex & 0xff,
  a,
});

/** 构建一套 Linear 主题 token（light / dark 两套外观的 CSS 变量值）。 */
export function buildTokens(dark: boolean): Record<string, string> {
  const white = opaque(0xffffff);
  if (dark) {
    const ink = opaque(0xededef);
    const hairline = { ...white, a: 0.07 };
    const accent = opaque(0x5e6ad2);
    const border = hairline;
    const secondary = opaque(0x1d1d20);
    return {
      background: toHex(opaque(0x0e0e10)),
      foreground: toHex(ink),
      card: toHex(opaque(0x161618)),
      "card-foreground": toHex(ink),
      popover: toHex(opaque(0x161618)),
      "popover-foreground": toHex(ink),
      primary: toHex(accent),
      "primary-foreground": toHex(ink),
      secondary: toHex(secondary),
      "secondary-foreground": toHex(ink),
      muted: toHex(opaque(0x161618)),
      "muted-foreground": toHex(opaque(0xa0a0a8)),
      accent: toHex({ ...white, a: 0.05 }),
      "accent-foreground": toHex(ink),
      border: toHex(border),
      input: toHex(hairline),
      ring: toHex(accent),
      destructive: toHex(opaque(0xf2784b)),
      "destructive-foreground": toHex(ink),
      warning: toHex(opaque(0xf0bf4c)),
      success: toHex(opaque(0x4cb782)),
      sidebar: toHex(opaque(0x0e0e10)),
      "sidebar-foreground": toHex(ink),
      "sidebar-primary": toHex(accent),
      "sidebar-primary-foreground": toHex(ink),
      "sidebar-accent": toHex({ ...white, a: 0.08 }),
      "sidebar-accent-foreground": toHex(ink),
      "sidebar-border": toHex(hairline),
      "sidebar-ring": toHex(accent),
      "ink-2": toHex(opaque(0xa0a0a8)),
      "ink-3": toHex(opaque(0x75757d)),
      "surface-2": toHex(secondary),
      "accent-ink": toHex(opaque(0x8f98f5)),
      "card-hover-border": toHex(mix(border, ink, 0.14)),
      "secondary-hover": toHex(mix(secondary, ink, 0.05)),
    };
  }
  const ink = opaque(0x1c1c1f);
  const hairline = { ...opaque(0x0e0e10), a: 0.07 };
  const accent = opaque(0x5e6ad2);
  const border = hairline;
  const secondary = opaque(0xeff0f3);
  return {
    background: toHex(opaque(0xf7f8fa)),
    foreground: toHex(ink),
    card: toHex(opaque(0xffffff)),
    "card-foreground": toHex(ink),
    popover: toHex(opaque(0xffffff)),
    "popover-foreground": toHex(ink),
    primary: toHex(accent),
    "primary-foreground": toHex(opaque(0xfafafb)),
    secondary: toHex(secondary),
    "secondary-foreground": toHex(ink),
    muted: toHex(secondary),
    "muted-foreground": toHex(opaque(0x5e5f67)),
    accent: toHex({ ...ink, a: 0.05 }),
    "accent-foreground": toHex(ink),
    border: toHex(border),
    input: toHex(hairline),
    ring: toHex(accent),
    destructive: toHex(opaque(0xd14a20)),
    "destructive-foreground": toHex(ink),
    warning: toHex(opaque(0xb7791f)),
    success: toHex(opaque(0x178f5f)),
    sidebar: toHex(opaque(0xf7f8fa)),
    "sidebar-foreground": toHex(ink),
    "sidebar-primary": toHex(accent),
    "sidebar-primary-foreground": toHex(opaque(0xfafafb)),
    "sidebar-accent": toHex({ ...ink, a: 0.08 }),
    "sidebar-accent-foreground": toHex(ink),
    "sidebar-border": toHex(hairline),
    "sidebar-ring": toHex(accent),
    "ink-2": toHex(opaque(0x5e5f67)),
    "ink-3": toHex(opaque(0x73757f)),
    "surface-2": toHex(secondary),
    "accent-ink": toHex(opaque(0x4f5bc4)),
    "card-hover-border": toHex(mix(border, ink, 0.14)),
    "secondary-hover": toHex(mix(secondary, ink, 0.05)),
  };
}

export const LIGHT_TOKENS = buildTokens(false);
export const DARK_TOKENS = buildTokens(true);

function luminance(color: Rgba): number {
  const channel = (value: number) => {
    const s = value / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b);
}

/** 用自定义强调色覆盖主题 token（未提供或非法十六进制时保持 Linear 默认）。 */
export function accentTokens(
  base: Record<string, string>,
  dark: boolean,
  customAccent: string,
): Record<string, string> {
  const accent = parseHex(customAccent);
  if (!accent) return base;
  const foreground = luminance(accent) > 0.55 ? opaque(0x0e0e10) : opaque(0xfafafb);
  const ink = dark ? opaque(0xededef) : opaque(0x1c1c1f);
  return {
    ...base,
    primary: toHex(accent),
    "primary-foreground": toHex(foreground),
    ring: toHex(accent),
    "sidebar-primary": toHex(accent),
    "sidebar-primary-foreground": toHex(foreground),
    "sidebar-ring": toHex(accent),
    accent: toHex({ ...accent, a: dark ? 0.16 : 0.12 }),
    "sidebar-accent": toHex({ ...accent, a: dark ? 0.2 : 0.16 }),
    "accent-ink": toHex(mix(accent, ink, dark ? 0.35 : 0.15)),
    "card-hover-border": toHex(mix(accent, ink, 0.25)),
  };
}

/** 解析预设色板 ID（`preset:<id>`）；旧调色板 ID 统一回退 Linear 默认。 */
export function palettePreset(id: string): PalettePreset | null {
  if (!id.startsWith("preset:")) return null;
  const key = id.slice("preset:".length);
  return PALETTE_PRESETS.find((preset) => preset.id === key) ?? null;
}

/** 把主题与字体族落到 NSH 主题（`setTheme`）；外观切换由 `setColorScheme` 驱动。 */
export function applyThemeTokens(
  fontUi: string,
  fontMono: string,
  customAccent = "",
  palette = "daylight",
): void {
  const sans = fontUi.trim() || FONT_SANS_FAMILY;
  const mono = fontMono.trim() || FONT_MONO_FAMILY;
  const preset = palettePreset(palette);
  const light = preset
    ? accentTokens(preset.tokens, preset.mode === "dark", customAccent)
    : accentTokens(LIGHT_TOKENS, false, customAccent);
  const dark = preset
    ? accentTokens(preset.tokens, preset.mode === "dark", customAccent)
    : accentTokens(DARK_TOKENS, true, customAccent);
  setTheme({
    cssVars: {
      theme: {
        radius: "6px",
        "font-sans": sans,
        "font-mono": mono,
      },
      light,
      dark,
    },
  });
}

/** 当前主题 token 十六进制值（设置页色板展示；依赖 token() 订阅）。 */
export function swatchList(getToken: (name: string) => string): Array<[string, string]> {
  return [
    ["画布 Canvas", getToken("background")],
    ["表面 Surface 1", getToken("card")],
    ["抬升 Surface 2", getToken("surface-2")],
    ["主文本 Ink", getToken("foreground")],
    ["次文本 Ink 2", getToken("ink-2")],
    ["弱文本 Ink 3", getToken("ink-3")],
    ["强调 Accent", getToken("primary")],
    ["强调文本 Accent Ink", getToken("accent-ink")],
    ["紧急 Urgent", getToken("destructive")],
    ["警告 Warn", getToken("warning")],
    ["正常 Ok", getToken("success")],
  ];
}
