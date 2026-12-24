//! 设置与关于页的静态定义：快捷键表、字体档位、编辑器展示项、开源许可与组件清单。
//!
//! 文案 key 复用 GPUI 生成的 2342 键中英表（与 Tauri 同源），组件清单按 nsh 实际技术栈维护。

export interface ShortcutDef {
  key: string;
  labelKey: string;
  pending?: boolean;
}

/** 27 项可自定义快捷键（与 Tauri `SHORTCUT_KEYS` 顺序与默认值一致）。 */
export const SHORTCUT_DEFS: ShortcutDef[] = [
  { key: "open_command_palette", labelKey: "settings.sc_open_command_palette" },
  { key: "toggle_sidebar", labelKey: "settings.sc_toggle_sidebar" },
  { key: "execute_tool", labelKey: "settings.sc_execute_tool" },
  { key: "clear_input", labelKey: "settings.sc_clear_input" },
  { key: "copy_output", labelKey: "settings.sc_copy_output" },
  { key: "toggle_settings", labelKey: "settings.sc_toggle_settings" },
  { key: "switch_tool", labelKey: "settings.sc_switch_tool" },
  { key: "open_history", labelKey: "settings.sc_open_history" },
  { key: "search", labelKey: "settings.sc_search", pending: true },
  { key: "close_panel", labelKey: "settings.sc_close_panel" },
  { key: "save_file", labelKey: "settings.sc_save_file" },
  { key: "global_search", labelKey: "settings.sc_global_search" },
  { key: "cycle_naming_case", labelKey: "settings.sc_cycle_naming_case" },
  { key: "toggle_case", labelKey: "settings.sc_toggle_case" },
  { key: "new_file", labelKey: "settings.sc_new_file" },
  { key: "open_file", labelKey: "settings.sc_open_file" },
  { key: "save_all", labelKey: "settings.sc_save_all" },
  { key: "close_editor", labelKey: "settings.sc_close_editor" },
  { key: "close_all_editors", labelKey: "settings.sc_close_all_editors" },
  { key: "toggle_editor_sidebar", labelKey: "settings.sc_toggle_editor_sidebar" },
  { key: "next_tab", labelKey: "settings.sc_next_tab" },
  { key: "previous_tab", labelKey: "settings.sc_previous_tab" },
  { key: "reopen_closed_tab", labelKey: "settings.sc_reopen_closed_tab" },
  { key: "navigate_edit_back", labelKey: "settings.sc_navigate_edit_back" },
  { key: "navigate_edit_forward", labelKey: "settings.sc_navigate_edit_forward" },
  { key: "diff_prev_change", labelKey: "settings.sc_diff_prev_change" },
  { key: "diff_next_change", labelKey: "settings.sc_diff_next_change" },
];

/** 快捷键默认值（与 Rust `SHORTCUT_DEFAULTS` 一致）。 */
export const SHORTCUT_DEFAULTS: Record<string, string> = {
  open_command_palette: "Ctrl+K",
  toggle_sidebar: "Ctrl+B",
  execute_tool: "Ctrl+Enter",
  clear_input: "Ctrl+L",
  copy_output: "Ctrl+Shift+C",
  toggle_settings: "Ctrl+,",
  switch_tool: "Ctrl+P",
  open_history: "Ctrl+H",
  search: "Ctrl+F",
  close_panel: "Esc",
  save_file: "Ctrl+S",
  global_search: "Ctrl+Shift+F",
  cycle_naming_case: "Ctrl+Shift+U",
  toggle_case: "Ctrl+Shift+L",
  new_file: "Ctrl+N",
  open_file: "Ctrl+O",
  save_all: "Ctrl+Shift+S",
  close_editor: "Ctrl+W",
  close_all_editors: "Ctrl+Shift+W",
  toggle_editor_sidebar: "Ctrl+B",
  next_tab: "Ctrl+Tab",
  previous_tab: "Ctrl+Shift+Tab",
  reopen_closed_tab: "Ctrl+Shift+T",
  navigate_edit_back: "Alt+Left",
  navigate_edit_forward: "Alt+Right",
  diff_prev_change: "F7",
  diff_next_change: "Shift+F7",
};

export interface FontSizeLevel {
  id: string;
  labelKey: string;
  scale: number;
}

export const FONT_SIZE_LEVELS: FontSizeLevel[] = [
  { id: "small", labelKey: "settings.font_size_xs", scale: 0.875 },
  { id: "standard", labelKey: "settings.font_size_standard", scale: 1 },
  { id: "large", labelKey: "settings.font_size_l", scale: 1.125 },
  { id: "xlarge", labelKey: "settings.font_size_xl", scale: 1.25 },
  { id: "xxlarge", labelKey: "settings.font_size_xxl", scale: 1.375 },
];

export function fontSizeScale(id: string): number {
  return FONT_SIZE_LEVELS.find((level) => level.id === id)?.scale ?? 1;
}

export interface FontWeightLevel {
  id: string;
  labelKey: string;
  weight: number;
}

export const FONT_WEIGHT_LEVELS: FontWeightLevel[] = [
  { id: "light", labelKey: "settings.font_weight_light", weight: 300 },
  { id: "regular", labelKey: "settings.font_weight_regular", weight: 400 },
  { id: "medium", labelKey: "settings.font_weight_medium", weight: 500 },
  { id: "semibold", labelKey: "settings.font_weight_semibold", weight: 600 },
  { id: "bold", labelKey: "settings.font_weight_bold", weight: 700 },
];

export function fontWeightValue(id: string): number {
  return FONT_WEIGHT_LEVELS.find((level) => level.id === id)?.weight ?? 400;
}

export interface EditorDisplaySwitch {
  key:
    | "bracketPairColorization"
    | "stickyScroll"
    | "indentationGuides"
    | "wordWrap"
    | "minimap";
  labelKey: string;
  hintKey: string;
}

export const EDITOR_DISPLAY_SWITCHES: EditorDisplaySwitch[] = [
  {
    key: "bracketPairColorization",
    labelKey: "settings.editor_bracketPairColorization",
    hintKey: "settings.editor_bracketPairColorization_hint",
  },
  {
    key: "stickyScroll",
    labelKey: "settings.editor_stickyScroll",
    hintKey: "settings.editor_stickyScroll_hint",
  },
  {
    key: "indentationGuides",
    labelKey: "settings.editor_indentationGuides",
    hintKey: "settings.editor_indentationGuides_hint",
  },
  {
    key: "wordWrap",
    labelKey: "settings.editor_wordWrap",
    hintKey: "settings.editor_wordWrap_hint",
  },
  {
    key: "minimap",
    labelKey: "settings.editor_minimap",
    hintKey: "settings.editor_minimap_hint",
  },
];

export const EDITOR_FONT_SIZES = [12, 13, 14, 16, 18, 20];
export const EDITOR_TAB_SIZES = [2, 4, 8];

export const NAMING_CONVENTIONS: Array<{ id: string; label: string }> = [
  { id: "kebab-case", label: "kebab-case" },
  { id: "SNAKE_CASE", label: "SNAKE_CASE" },
  { id: "Camel Case", label: "Camel Case" },
  { id: "CamelCase", label: "CamelCase" },
  { id: "camelCase", label: "camelCase" },
  { id: "snake_case", label: "snake_case" },
  { id: "space case", label: "space case" },
];

export interface LicenseEntry {
  name: string;
  license: string;
  homepage?: string;
}

/** 关于页「开源许可」清单（按 nsh 壳实际栈维护）。 */
export const LICENSES: LicenseEntry[] = [
  { name: "Native Shell (nsh)", license: "Apache-2.0", homepage: "https://nsh.dev" },
  { name: "Rust", license: "MIT / Apache-2.0", homepage: "https://www.rust-lang.org" },
  { name: "Tokio", license: "MIT License", homepage: "https://tokio.rs" },
  { name: "Serde", license: "MIT / Apache-2.0", homepage: "https://serde.rs" },
  { name: "Chrono", license: "MIT / Apache-2.0", homepage: "https://github.com/chronotope/chrono" },
  { name: "regex", license: "MIT / Apache-2.0", homepage: "https://github.com/rust-lang/regex" },
  { name: "QuickJS", license: "MIT License", homepage: "https://bellard.org/quickjs" },
  { name: "hayro", license: "MIT License", homepage: "https://github.com/LaurenzV/hayro" },
  { name: "lopdf", license: "MIT License", homepage: "https://github.com/J-F-Liu/lopdf" },
  { name: "calamine", license: "MIT License", homepage: "https://github.com/tafia/calamine" },
  { name: "oxipng", license: "MIT License", homepage: "https://github.com/shssoichiro/oxipng" },
  { name: "image", license: "MIT / Apache-2.0", homepage: "https://github.com/image-rs/image" },
  { name: "pulldown-cmark", license: "MIT License", homepage: "https://github.com/pulldown-cmark/pulldown-cmark" },
  { name: "mermaid-svg", license: "MIT License", homepage: "https://crates.io/crates/mermaid-svg" },
  { name: "qrcode", license: "MIT / Apache-2.0", homepage: "https://github.com/kennytm/qrcode-rust" },
  { name: "rqrr", license: "MIT / Apache-2.0", homepage: "https://github.com/WanzenBug/rqrr" },
  { name: "Lucide Icons", license: "ISC License", homepage: "https://lucide.dev" },
];

export interface ComponentItem {
  name: string;
  license: string;
  version?: string;
  description?: string;
  homepage?: string;
  repo?: string;
}

export interface ComponentGroup {
  titleKey: string;
  items: ComponentItem[];
}

/** 关于页「开源组件」清单：界面层 / 原生层两组（版本与 ext Cargo.lock 同步）。 */
export const COMPONENT_GROUPS: ComponentGroup[] = [
  {
    titleKey: "chrome.about.tab_frontend",
    items: [
      {
        name: "Native Shell TSX runtime (nsh)",
        license: "Apache-2.0",
        version: "0.11.0 (b57d470 nightly)",
        description: "TSX runtime, native host and bundler; no WebView",
        homepage: "https://nsh.dev",
        repo: "https://github.com/longbridge/nsh",
      },
      {
        name: "nsh/base (nsh Kit)",
        license: "Apache-2.0",
        version: "0.11.0 (b57d470 nightly)",
        description: "Editor, RichEditor, DiffView, TextView, List and dialog widgets",
        homepage: "https://nsh.dev/elements",
        repo: "https://github.com/longbridge/nsh",
      },
      {
        name: "QuickJS engine",
        license: "MIT License",
        description: "JavaScript engine running TSX on native hosts",
        homepage: "https://bellard.org/quickjs",
        repo: "https://github.com/quickjs-ng/quickjs",
      },
      {
        name: "Lucide icon set",
        license: "ISC License",
        description: "Open-source outline icon set",
        homepage: "https://lucide.dev",
        repo: "https://github.com/lucide-icons/lucide",
      },
    ],
  },
  {
    titleKey: "chrome.about.tab_rust",
    items: [
      {
        name: "nsh-core / nsh-base / nsh-platform-windows",
        license: "Apache-2.0",
        version: "0.11.0 (b57d470 nightly)",
        description: "Native module macros, widgets and Win32 platform layer",
        homepage: "https://nsh.dev",
        repo: "https://github.com/longbridge/nsh",
      },
      {
        name: "qraft-core / qraft-runtime",
        license: "MIT License",
        version: "0.3.8",
        description: "Tool engine, shared runtime and persistence",
        homepage: "https://github.com/mecoren/qraft",
        repo: "https://github.com/mecoren/qraft",
      },
      { name: "Tokio", license: "MIT License", version: "1.54.2", description: "Async runtime for blocking tools and I/O", homepage: "https://tokio.rs", repo: "https://github.com/tokio-rs/tokio" },
      { name: "hayro", license: "MIT License", version: "0.10.0", description: "PDF parsing and rasterization", homepage: "https://github.com/LaurenzV/hayro", repo: "https://github.com/LaurenzV/hayro" },
      { name: "lopdf", license: "MIT License", version: "0.48.0", description: "PDF document model and editing", homepage: "https://github.com/J-F-Liu/lopdf", repo: "https://github.com/J-F-Liu/lopdf" },
      { name: "calamine", license: "MIT License", version: "0.40.0", description: "Excel and OpenDocument spreadsheets", homepage: "https://github.com/tafia/calamine", repo: "https://github.com/tafia/calamine" },
      { name: "oxipng", license: "MIT License", version: "9.1.5", description: "PNG lossless optimizer", homepage: "https://github.com/shssoichiro/oxipng", repo: "https://github.com/shssoichiro/oxipng" },
      { name: "image", license: "MIT / Apache-2.0", version: "0.25.10", description: "Image decoding and encoding", homepage: "https://github.com/image-rs/image", repo: "https://github.com/image-rs/image" },
      { name: "qrcode / rqrr", license: "MIT / Apache-2.0", version: "0.14.1 / 0.7.1", description: "QR code generation and decoding", homepage: "https://crates.io/crates/qrcode", repo: "https://github.com/kennytm/qrcode-rust" },
      { name: "aes-gcm / pbkdf2 / hmac / sha2 / blake3", license: "MIT / Apache-2.0", version: "0.10.3 / 0.12.2 / 0.12.1 / 0.10.9 / 1.8.9", description: "Authenticated encryption, KDF and hashing", homepage: "https://github.com/RustCrypto", repo: "https://github.com/RustCrypto" },
      { name: "chrono-tz", license: "MIT / Apache-2.0", version: "0.9.0", description: "IANA timezone database for chrono", homepage: "https://github.com/chronotope/chrono-tz", repo: "https://github.com/chronotope/chrono-tz" },
    ],
  },
];
