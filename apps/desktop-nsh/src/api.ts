//! `qraft-native` 原生扩展桥接：启动数据、同步小工具与 JSON 路由调用。

import { Qraft } from "qraft-native";

export interface ChoiceSpec {
  value: string;
  zh: string;
  en: string;
}

export interface OptionSpec {
  key: string;
  label: string;
  kind: "text" | "password" | "seg" | "choice" | "select" | "bool";
  placeholder: string | null;
  multiline?: boolean;
  default: string;
  choices: ChoiceSpec[];
  visibleWhen?: { key: string; values: string[] } | null;
}

export interface ToolSpec {
  inputLabel: string;
  outputLabel: string;
  placeholder: string;
  runLabel: string;
  needsInput: boolean;
  live: boolean;
  options: OptionSpec[];
  workspaceKind: "generic" | "text_editor" | "markdown" | "pdf" | "office";
  inputKind: "text" | "file" | "folder" | "image" | "none";
  filterName: string;
  extensions: string[];
  previewsImage: boolean;
  isBackend: boolean;
  defaults: Record<string, string>;
  sample: { input: string; params: Record<string, string> };
}

export interface CatalogEntry {
  id: string;
  nameZh: string;
  nameEn: string;
  descriptionZh: string;
  descriptionEn: string;
  category: string;
  icon: string;
  keywords: string[];
  special: string | null;
  heavy: boolean;
  popoutSize: [number, number] | null;
}

export interface CategoryInfo {
  id: string;
  labelZh: string;
  labelEn: string;
  icon: string;
}

export interface EditorDisplayPrefs {
  bracketPairColorization: boolean;
  stickyScroll: boolean;
  indentationGuides: boolean;
  wordWrap: boolean;
  minimap: boolean;
  fontSize: number;
  tabSize: number;
  insertSpaces: boolean;
}

export interface NamingConventionPrefs {
  enabled: string[];
  order: string[];
}

export interface JsonIndentPrefs {
  useTabs: boolean;
  size: number;
}

export interface PrefsSnapshot {
  language: string;
  palette: string;
  themeMode: string;
  sidebarCollapsed: boolean;
  favorites: string[];
  recents: string[];
  expandedCategories: string[];
  fontUi: string;
  fontMono: string;
  fontScale: string;
  fontWeight: string;
  customAccent: string;
  animations: boolean;
  paths: { configDir: string; historyFile: string; prefsFile: string };
  smartDetection: boolean;
  maxHistory: number;
  confirmOnClear: boolean;
  editorDisplay: EditorDisplayPrefs;
  namingConvention: NamingConventionPrefs;
  jsonIndent: JsonIndentPrefs;
  shortcuts: Record<string, string>;
}

export interface WindowStateEntry {
  width: number;
  height: number;
  x: number | null;
  y: number | null;
  prev_x: number | null;
  prev_y: number | null;
  maximized: boolean;
  visible: boolean;
  decorated: boolean;
  fullscreen: boolean;
}

export interface MarkdownUiPrefs {
  outlineWidth: number;
  outlineOpen: boolean;
  outlineListOpen: boolean;
  mode?: "split" | "source" | "preview" | "wysiwyg";
  theme?: "qraft" | "github" | "newsprint" | "pixyll" | "night";
}

export interface BootstrapData {
  catalog: CatalogEntry[];
  categories: CategoryInfo[];
  defaultToolId: string;
  specs: Record<string, ToolSpec>;
  prefs: PrefsSnapshot;
  fileAssocRegistered: boolean;
  windowState: WindowStateEntry | null;
  markdownUi: MarkdownUiPrefs;
}

export interface ToolRunResult {
  ok: boolean;
  output: string;
  error: string | null;
  elapsedMs: number;
  extra?: unknown;
  alerts?: string[];
}

export interface PreviewImage {
  width: number;
  height: number;
  encodedLen: number;
  dataUri: string;
}

export interface HistoryRow {
  tool_id?: string;
  input_summary?: string;
  output_summary?: string;
  timestamp?: number;
  duration_ms?: number;
}

export interface PdfInfo {
  title: string | null;
  author: string | null;
  subject: string | null;
  creator: string | null;
  producer: string | null;
  creationDate: string | null;
  modificationDate: string | null;
}

export interface PdfField {
  name: string;
  label: string;
  kind: "text" | "checkbox" | "radio" | "dropdown" | "optionlist" | "button" | "signature";
  readOnly: boolean;
  value: string;
  checked: boolean | null;
  options: string[];
}

export interface PdfTabPayload {
  id: number;
  path: string | null;
  title: string;
  bytesLen: number;
  info: PdfInfo;
  pageCount: number;
  pageSizes: Array<[number, number]>;
  fields: PdfField[];
  values: Record<string, string>;
}

export interface PdfSaveResult {
  bytesLen: number;
  pageCount: number;
  fields: PdfField[];
  values: Record<string, string>;
  errors: string[];
}

export interface SheetDto {
  name: string;
  rows: string[][];
  totalRows: number;
  totalCols: number;
  truncated: boolean;
}

export interface SlideImageDto {
  dataUri: string;
  alt: string;
}

export interface SlideDto {
  title: string;
  lines: string[];
  images?: SlideImageDto[];
}

export type OfficeDataDto =
  | { kind: "word"; paragraphs: string[] }
  | { kind: "workbook"; truncated: boolean; sheets: SheetDto[] }
  | { kind: "slides"; truncated: boolean; slides: SlideDto[] }
  | { kind: "text"; text: string };

export interface OfficeRunLayout {
  text: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  sizeHalfPoints: number | null;
  color: string | null;
  highlight: string | null;
  image: string | null;
  imageWidthPt: number | null;
  imageHeightPt: number | null;
}

export interface OfficeParagraphLayout {
  level: number;
  align: "left" | "center" | "right" | "justify";
  indentLeftTwips: number;
  spaceBeforeTwips: number;
  spaceAfterTwips: number;
  list: boolean;
  runs: OfficeRunLayout[];
}

export interface OfficeTableCellLayout {
  span: number;
  vMerge?: "restart" | "continue" | null;
  shading: string | null;
  paragraphs: OfficeParagraphLayout[];
}

export type OfficeLayoutBlock =
  | ({ kind: "paragraph" } & OfficeParagraphLayout)
  | { kind: "table"; rows: OfficeTableCellLayout[][]; colWidths?: number[] };

export interface OfficeWordLayout {
  truncated: boolean;
  blocks: OfficeLayoutBlock[];
  images: Record<string, { dataUri: string; alt: string }>;
}

export interface OfficeMergeLayout {
  row: number;
  col: number;
  rowSpan: number;
  colSpan: number;
}

export interface OfficeSheetLayout {
  colWidths: number[];
  merges: OfficeMergeLayout[];
  formatted?: Record<string, string>;
}

export interface OfficeLayoutDto {
  word: OfficeWordLayout | null;
  sheets: OfficeSheetLayout[];
}

export interface OfficeTabPayload {
  id: number;
  path: string | null;
  title: string;
  extension: string;
  format: "word" | "sheet" | "slides" | "legacy";
  bytesLen: number;
  data: OfficeDataDto;
  layout?: OfficeLayoutDto | null;
  sheetIndex: number;
  selectedCell: [number, number];
  modified: boolean;
  editable: boolean;
}

export interface TextFilePayload {
  content: string;
  bytes: number;
  mtimeMs: number;
}

/** Windows 高对比 / forced-colors 的系统配色（`#rrggbb`）。 */
export interface SystemContrast {
  active: boolean;
  window: string;
  text: string;
  highlight: string;
  highlightText: string;
  disabled: string;
  button: string;
  buttonText: string;
  link: string;
}

let cachedBoot: BootstrapData | null = null;

/** 启动引导数据（同步一次，模块级缓存）。 */
export function boot(): BootstrapData {
  if (!cachedBoot) {
    cachedBoot = JSON.parse(Qraft.bootstrap()) as BootstrapData;
  }
  return cachedBoot;
}

let cachedContrast: SystemContrast | null = null;

/** 系统高对比配色（同步一次，模块级缓存；未开启时 active=false）。 */
export function systemContrast(): SystemContrast {
  if (!cachedContrast) {
    try {
      cachedContrast = JSON.parse(Qraft.systemContrast()) as SystemContrast;
    } catch {
      cachedContrast = {
        active: false,
        window: "",
        text: "",
        highlight: "",
        highlightText: "",
        disabled: "",
        button: "",
        buttonText: "",
        link: "",
      };
    }
  }
  return cachedContrast;
}

/** 异步 JSON 路由：请求体序列化，响应解析；原生错误原样抛出。 */
export async function request<T>(route: string, body: unknown = {}): Promise<T> {
  const raw = await Qraft.request(route, JSON.stringify(body ?? {}));
  return JSON.parse(raw) as T;
}

/** 翻译（key 或中文原文）。 */
export function tr(key: string): string {
  return Qraft.tr(key);
}

/** 切换 Rust 侧语言标志。 */
export function setNativeLanguage(lang: string): void {
  Qraft.setLanguage(lang);
}

/** 读取环境变量（视觉验证 / 冒烟钩子，如 `QRAFT_NSH_ROUTE`）。 */
export function env(name: string): string {
  return Qraft.env(name);
}

export const routeTool = (path: string): string => Qraft.routeTool(path);
export const languageForPath = (path: string): string => Qraft.languageForPath(path);
export const acceptsFile = (toolId: string, path: string): boolean =>
  Qraft.acceptsFile(toolId, path);
export const fileTitle = (path: string): string => Qraft.fileTitle(path);
export const extensionOf = (path: string): string => Qraft.extensionOf(path);
export const decodeDropUri = (uri: string): string => Qraft.decodeDropUri(uri);
export const pathIsFile = (path: string): boolean => Qraft.pathIsFile(path);
export const formatBytes = (bytes: number): string => Qraft.formatBytes(bytes);
