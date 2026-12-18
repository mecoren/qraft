//! 设计令牌：几何、字号、动效节拍（与 Qraft 前端 / GPUI / Argus 同源）。

export const SPACE_XXS = 2;
export const SPACE_XS = 4;
export const SPACE_SM = 6;
export const SPACE_MD = 8;
export const SPACE_LG = 12;
export const SPACE_XL = 16;
export const SPACE_XXL = 22;
export const SPACE_XXXL = 32;

export const RADIUS_XS = 6;
export const RADIUS_SM = 6;
export const RADIUS_MD = 7;
export const RADIUS_LG = 14;
export const RADIUS_PILL = 999;

export const WINDOW_DEFAULT_WIDTH = 1200;
export const WINDOW_DEFAULT_HEIGHT = 800;
export const WINDOW_MIN_WIDTH = 720;
export const WINDOW_MIN_HEIGHT = 480;
export const TITLEBAR_HEIGHT = 32;
export const SIDEBAR_WIDTH = 224;
export const SIDEBAR_COLLAPSED = 56;
export const SIDEBAR_ROW_HEIGHT = 32;

export const CONTROL_HEIGHT = 32;
export const CONTROL_SMALL = 24;
export const TOOLBAR_ACTION_SIZE = 28;
export const PALETTE_WIDTH = 560;
export const SEARCH_WIDTH = 620;
export const SETTINGS_WIDTH = 880;
export const SETTINGS_HEIGHT = 600;
export const ABOUT_WIDTH = 720;
export const UPDATE_WIDTH = 520;

export const TOOL_PANEL_PX = 12;
export const TOOL_PANEL_PT = 8;
export const TOOL_PANEL_PB = 12;

export const FONT_MICRO = 11;
export const FONT_CAPTION = 12;
export const FONT_META = 13;
export const FONT_SMALL = 12;
export const FONT_BODY = 15;
export const FONT_SUBTITLE = 14;
export const FONT_TITLE = 15;
export const FONT_PAGE = 26;
export const FONT_HERO = 26;

export const ICON_XS = 12;
export const ICON_SM = 14;
export const ICON_MD = 16;
export const ICON_LG = 20;
export const ICON_HERO = 40;

export const FONT_SANS_FAMILY = "Segoe UI Variable Text";
export const FONT_DISPLAY_FAMILY = "Segoe UI Variable Display";
export const FONT_MONO_FAMILY = "Cascadia Mono";

export const WELCOME_PADDING_X = 20;

/* 动效节拍：83 / 167 / 250 ms；工具行 200 ms 悬停过渡。 */
export const INSTANT_MS = 83;
export const FAST_MS = 167;
export const BASE_MS = 167;
export const SLOW_MS = 250;
export const TOOL_CARD_HOVER_MS = 200;
export const SIDEBAR_COLLAPSE_MS = 167;
export const TOAST_ENTER_MS = 250;
export const TOAST_EXIT_MS = 167;
export const TOAST_LIFETIME_MS = 5000;
export const DIFF_DEBOUNCE_MS = 120;
