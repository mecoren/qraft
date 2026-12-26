//! PDF 工作区：多文档标签、hayro 页面栅格化、50–300% 缩放与适合宽度、翻页、
//! AcroForm 表单编辑、叠加标注、页面提取 / 合并 / 页面图片 / 文本导出。

import { Clipboard, Image, Scroll, Text, View, effect, signal, type ScrollRef } from "nsh";
import { Input } from "nsh/base";

import * as api from "../api";
import type { CatalogEntry, PdfField, PdfTabPayload } from "../api";
import { pick, t } from "../i18n";
import { contentWidth, toast, toastError } from "../state";
import { Btn, Icon, SearchAnchor, SmallField } from "../ui";
import {
  ActionButton,
  CloseConfirmBar,
  StatusBar,
  TabStrip,
  ToolHeader,
  WorkspaceToolbar,
} from "../workspace-chrome";

const ZOOM_MIN = 50;
const ZOOM_MAX = 300;
const ZOOM_STEP = 25;
const SIDE_WIDTH = 320;

export type OverlayKind = "text" | "note" | "highlight" | "strike";

export interface PdfOverlay {
  id: string;
  kind: OverlayKind;
  page: number;
  x: number;
  y: number;
  text: string;
  fontSize: number | null;
  width: number | null;
  height: number | null;
  color: string | null;
}

export interface PdfTab {
  id: number;
  path: string | null;
  title: string;
  bytesLen: number;
  info: api.PdfInfo;
  pageCount: number;
  pageSizes: Array<[number, number]>;
  fields: PdfField[];
  values: Record<string, string>;
  overlays: PdfOverlay[];
  currentPage: number;
  zoom: number;
  viewMode: "viewer" | "text";
  modified: boolean;
}

interface PdfState {
  tabs: PdfTab[];
  active: number | null;
  extractRange: string;
  overlayKind: OverlayKind;
  overlayText: string;
  overlayX: string;
  overlayY: string;
  overlayW: string;
  overlayH: string;
  closeConfirm: number | null;
  placeMode: boolean;
  selectedOverlay: string | null;
}

export const pdfState = signal<PdfState>({
  tabs: [],
  active: null,
  extractRange: "",
  overlayKind: "text",
  overlayText: "",
  overlayX: "0.1",
  overlayY: "0.1",
  overlayW: "0.2",
  overlayH: "0.03",
  closeConfirm: null,
  placeMode: false,
  selectedOverlay: null,
});

interface RenderEntry {
  status: "loading" | "done" | "error";
  dataUri?: string;
  error?: string;
}

const renderCache = signal<Record<string, RenderEntry>>({});
const renderRequests = new Set<string>();
const textCache = signal<Record<number, { status: "loading" | "done" | "error"; text?: string }>>({});
const textRequests = new Set<number>();
const renderTick = signal(0);
const viewerScroll = signal<{ offsetY: number; viewportH: number; rangeStart: number; rangeEnd: number }>({
  offsetY: 0,
  viewportH: 640,
  rangeStart: 0,
  rangeEnd: 1,
});

let pdfScrollToPage: ((tabId: number, page: number) => void) | undefined;

let overlaySeq = 1;

function patch(p: Partial<PdfState>): void {
  pdfState.set({ ...pdfState(), ...p });
}

function patchTab(id: number, f: (tab: PdfTab) => Partial<PdfTab>): void {
  const state = pdfState();
  patch({
    tabs: state.tabs.map((tab) => (tab.id === id ? { ...tab, ...f(tab) } : tab)),
  });
}

export function activePdfTab(): PdfTab | undefined {
  const state = pdfState();
  if (state.active === null) return undefined;
  return state.tabs.find((tab) => tab.id === state.active);
}

function renderKey(tabId: number, page: number, zoom: number): string {
  return `${tabId}:${page}:${zoom}`;
}

/** 请求渲染指定页（同一 tab/page/zoom 只请求一次；失败的请求可重试）。 */
function ensurePageRender(tabId: number, page: number, zoom: number): void {
  const key = renderKey(tabId, page, zoom);
  if (renderRequests.has(key) || renderCache()[key]?.status === "done") return;
  renderRequests.add(key);
  renderCache.set({ ...renderCache(), [key]: { status: "loading" } });
  void api
    .request<{ width: number; height: number; dataUri: string }>("pdf.render", {
      tabId,
      page,
      zoom,
    })
    .then((result) => {
      renderCache.set({ ...renderCache(), [key]: { status: "done", dataUri: result.dataUri } });
    })
    .catch((error) => {
      renderRequests.delete(key);
      renderCache.set({
        ...renderCache(),
        [key]: { status: "error", error: error instanceof Error ? error.message : String(error) },
      });
    });
}

function ensureText(tabId: number): void {
  if (textRequests.has(tabId)) return;
  textRequests.add(tabId);
  textCache.set({ ...textCache(), [tabId]: { status: "loading" } });
  void api
    .request<string>("pdf.text", { tabId })
    .then((text) => {
      textCache.set({ ...textCache(), [tabId]: { status: "done", text } });
    })
    .catch(() => {
      textRequests.delete(tabId);
      textCache.set({ ...textCache(), [tabId]: { status: "error" } });
    });
}

function clampZoom(zoom: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, zoom));
}

export function fitWidthZoom(pageWidthPt: number, availableWidth: number): number {
  if (pageWidthPt <= 0 || availableWidth <= 0) return 100;
  const ratio = Math.round((availableWidth / pageWidthPt) * 100);
  return clampZoom(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, ratio)));
}

/* ------------------------------- 动作 ------------------------------- */

export async function openPdfPath(path: string): Promise<void> {
  const state = pdfState();
  const existing = state.tabs.find((tab) => tab.path === path);
  if (existing) {
    // 重新打开同一路径：从磁盘重读并按新会话替换旧标签，保留视图偏好。
    try {
      const payload = await api.request<PdfTabPayload>("pdf.open", { path });
      const next: PdfTab = {
        id: payload.id,
        path: payload.path,
        title: payload.title,
        bytesLen: payload.bytesLen,
        info: payload.info,
        pageCount: payload.pageCount,
        pageSizes: payload.pageSizes,
        fields: payload.fields,
        values: payload.values,
        overlays: [],
        currentPage: Math.min(existing.currentPage, Math.max(0, payload.pageCount - 1)),
        zoom: existing.zoom,
        viewMode: existing.viewMode,
        modified: false,
      };
      const current = pdfState();
      patch({
        tabs: current.tabs.map((tab) => (tab.id === existing.id ? next : tab)),
        active: next.id,
      });
      renderRequests.clear();
      renderCache.set({});
      renderTick.set(renderTick() + 1);
      void api.request("pdf.close", { tabId: existing.id }).catch(() => {});
    } catch (error) {
      toastError(error);
    }
    return;
  }
  try {
    const payload = await api.request<PdfTabPayload>("pdf.open", { path });
    const tab: PdfTab = {
      id: payload.id,
      path: payload.path,
      title: payload.title,
      bytesLen: payload.bytesLen,
      info: payload.info,
      pageCount: payload.pageCount,
      pageSizes: payload.pageSizes,
      fields: payload.fields,
      values: payload.values,
      overlays: [],
      currentPage: 0,
      zoom: 100,
      viewMode: "viewer",
      modified: false,
    };
    const next = pdfState();
    patch({ tabs: [...next.tabs, tab], active: tab.id });
  } catch (error) {
    toastError(error);
  }
}

export async function openPdfDialog(): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: "PDF",
      extensions: ["pdf"],
      multiple: true,
    });
    for (const path of paths) await openPdfPath(path);
  } catch (error) {
    toastError(error);
  }
}

function closePdfTab(id: number): void {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (tab?.modified) {
    patch({ closeConfirm: id });
    return;
  }
  closePdfNow(id);
}

/** 拖拽排序：移动 PDF 标签到目标位置。 */
function reorderPdfTab(id: number, targetIndex: number): void {
  const state = pdfState();
  const tabs = [...state.tabs];
  const from = tabs.findIndex((tab) => tab.id === id);
  if (from < 0 || targetIndex < 0 || targetIndex >= tabs.length || from === targetIndex) return;
  const [item] = tabs.splice(from, 1);
  tabs.splice(targetIndex, 0, item);
  patch({ tabs });
}

function closePdfNow(id: number): void {
  void api.request("pdf.close", { tabId: id }).catch(() => {});
  const state = pdfState();
  const tabs = state.tabs.filter((tab) => tab.id !== id);
  const active = state.active === id ? (tabs[tabs.length - 1]?.id ?? null) : state.active;
  patch({
    tabs,
    active,
    closeConfirm: state.closeConfirm === id ? null : state.closeConfirm,
    placeMode: state.active === id ? false : state.placeMode,
  });
  for (const key of Object.keys(renderCache())) {
    if (key.startsWith(`${id}:`)) {
      renderRequests.delete(key);
      const next = { ...renderCache() };
      delete next[key];
      renderCache.set(next);
    }
  }
  textRequests.delete(id);
  const nextText = { ...textCache() };
  delete nextText[id];
  textCache.set(nextText);
}

function setPage(id: number, page: number): void {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  if (page >= 0 && page < tab.pageCount) {
    patchTab(id, () => ({ currentPage: page }));
    pdfScrollToPage?.(id, page);
  }
}

function adjustZoom(id: number, delta: number): void {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  patchTab(id, () => ({ zoom: clampZoom(tab.zoom + delta * ZOOM_STEP) }));
}

function setZoom(id: number, zoom: number): void {
  patchTab(id, () => ({ zoom: clampZoom(zoom) }));
}

function fitWidth(id: number): void {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  const pageWidth = tab.pageSizes[tab.currentPage]?.[0] ?? 595;
  const available = Math.max(240, contentWidth() - SIDE_WIDTH - 64);
  setZoom(id, fitWidthZoom(pageWidth, available));
}

function setFormValue(name: string, value: string): void {
  const state = pdfState();
  if (state.active === null) return;
  patchTab(state.active, (tab) => ({
    values: { ...tab.values, [name]: value },
    modified: true,
  }));
}

function addOverlay(): void {
  const state = pdfState();
  if (state.active === null) return;
  const tab = state.tabs.find((item) => item.id === state.active);
  if (!tab) return;
  const parse = (value: string, fallback: number): number => {
    const parsed = Number(value.trim());
    return Number.isFinite(parsed) ? parsed : fallback;
  };
  const x = Math.min(0.95, Math.max(0, parse(state.overlayX, 0.1)));
  const y = Math.min(0.95, Math.max(0, parse(state.overlayY, 0.1)));
  const width = Math.min(1, Math.max(0.01, parse(state.overlayW, 0.2)));
  const height = Math.min(1, Math.max(0.005, parse(state.overlayH, 0.03)));
  const kind = state.overlayKind;
  const text = state.overlayText.trim();
  if ((kind === "text" || kind === "note") && text === "") {
    toast("info", t("请输入标注文本"));
    return;
  }
  const item: PdfOverlay = {
    id: `ov-${overlaySeq++}-${Date.now()}`,
    kind,
    page: tab.currentPage + 1,
    x,
    y,
    text,
    fontSize: kind === "text" || kind === "note" ? 0.02 : null,
    width,
    height,
    color: null,
  };
  patchTab(tab.id, (current) => ({
    overlays: [...current.overlays, item],
    modified: true,
  }));
}

function removeOverlay(overlayId: string): void {
  const state = pdfState();
  if (state.active === null) return;
  patchTab(state.active, (tab) => ({
    overlays: tab.overlays.filter((item) => item.id !== overlayId),
    modified: true,
  }));
  if (state.selectedOverlay === overlayId) patch({ selectedOverlay: null });
  if (overlayEditing() === overlayId) overlayEditing.set(null);
}

function updateOverlayText(tabId: number, overlayId: string, text: string): void {
  patchTab(tabId, (tab) => ({
    overlays: tab.overlays.map((item) => (item.id === overlayId ? { ...item, text } : item)),
    modified: true,
  }));
}

/** 在页面点击位置（归一化坐标 0..1）放置当前标注并关闭落点模式。 */
function placeOverlayAt(tabId: number, pageIndex: number, nx: number, ny: number): void {
  const state = pdfState();
  const tab = state.tabs.find((item) => item.id === tabId);
  if (!tab) return;
  const kind = state.overlayKind;
  const trimmed = state.overlayText.trim();
  const text =
    (kind === "text" || kind === "note") && trimmed === "" ? pick("标注", "Note") : trimmed;
  const widthRaw = Number(state.overlayW.trim());
  const heightRaw = Number(state.overlayH.trim());
  const item: PdfOverlay = {
    id: `ov-${overlaySeq++}-${Date.now()}`,
    kind,
    page: pageIndex + 1,
    x: Math.min(0.95, Math.max(0, nx)),
    y: Math.min(0.95, Math.max(0, ny)),
    text,
    fontSize: kind === "text" || kind === "note" ? 0.02 : null,
    width: Number.isFinite(widthRaw) ? Math.min(1, Math.max(0.01, widthRaw)) : 0.2,
    height: Number.isFinite(heightRaw) ? Math.min(1, Math.max(0.005, heightRaw)) : 0.03,
    color: null,
  };
  patchTab(tabId, (current) => ({
    overlays: [...current.overlays, item],
    modified: true,
    currentPage: pageIndex,
  }));
  patch({ placeMode: false });
}

function ensurePdfExtension(path: string): string {
  return api.extensionOf(path) === "" ? `${path}.pdf` : path;
}

async function savePdfAs(id: number): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  const closeAfter = pdfState().closeConfirm === id;
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: tab.title,
      filterName: "PDF",
      extensions: ["pdf"],
    });
    if (!picked) return;
    await writePdfTo(id, ensurePdfExtension(picked), closeAfter);
  } catch (error) {
    toastError(error);
  }
}

async function writePdfTo(id: number, path: string, closeAfter = false): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  const overlaySnapshot = tab.overlays;
  const valuesSnapshot = tab.values;
  try {
    const result = await api.request<api.PdfSaveResult>("pdf.save", {
      tabId: id,
      path,
      values: tab.values,
      overlays: tab.overlays.map((item) => ({
        id: item.id,
        kind: item.kind,
        page: item.page,
        x: item.x,
        y: item.y,
        text: item.text,
        fontSize: item.fontSize,
        width: item.width,
        height: item.height,
        color: item.color,
      })),
    });
    patchTab(id, (current) => {
      const sameOverlays = current.overlays === overlaySnapshot;
      const sameValues = current.values === valuesSnapshot;
      return {
        path,
        title: api.fileTitle(path),
        bytesLen: result.bytesLen,
        pageCount: result.pageCount,
        fields: result.fields,
        values: sameValues ? result.values : current.values,
        overlays: sameOverlays ? [] : current.overlays,
        modified: !(sameOverlays && sameValues),
        currentPage: Math.min(tab.currentPage, Math.max(0, result.pageCount - 1)),
      };
    });
    renderRequests.clear();
    renderCache.set({});
    renderTick.set(renderTick() + 1);
    const message =
      result.errors.length === 0 ? t("已保存") : `${t("已保存")}: ${result.errors.join("; ")}`;
    toast("success", message);
    if (closeAfter) closePdfNow(id);
  } catch (error) {
    toastError(error);
  }
}

function savePdfTab(id: number): void {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  if (tab.path) {
    void writePdfTo(id, tab.path);
  } else {
    void savePdfAs(id);
  }
}

export function savePdfActive(): void {
  const active = pdfState().active;
  if (active !== null) savePdfTab(active);
}

async function extractPagesRange(id: number): Promise<void> {
  const state = pdfState();
  const tab = state.tabs.find((item) => item.id === id);
  if (!tab) return;
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: `${tab.title.replace(/\.pdf$/i, "")}.pdf`,
      filterName: "PDF",
      extensions: ["pdf"],
    });
    if (!picked) return;
    await api.request("pdf.extract", {
      tabId: id,
      range: state.extractRange.trim(),
      path: ensurePdfExtension(picked),
    });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

async function mergePdfFiles(): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: "PDF",
      extensions: ["pdf"],
      multiple: true,
    });
    if (paths.length < 2) {
      toast("info", t("请选择至少两个 PDF 文件"));
      return;
    }
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: "merged.pdf",
      filterName: "PDF",
      extensions: ["pdf"],
    });
    if (!picked) return;
    await api.request("pdf.merge", { paths, path: ensurePdfExtension(picked) });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

async function mergeOpenPdfTabs(): Promise<void> {
  const ids = pdfState().tabs.map((tab) => tab.id);
  if (ids.length < 2) {
    toast("info", pick("至少需要两个已打开的 PDF 标签", "Need at least two open PDF tabs"));
    return;
  }
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: "merged.pdf",
      filterName: "PDF",
      extensions: ["pdf"],
    });
    if (!picked) return;
    await api.request("pdf.merge_tabs", { tabIds: ids, path: ensurePdfExtension(picked) });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

/** 解析页面范围（如 `1-3,5`），忽略非法片段并夹取到文档页数内。 */
export function parsePdfRange(range: string, maxPage: number): number[] {
  const pages: number[] = [];
  for (const part of range.split(",")) {
    const match = /^(\d+)(?:\s*-\s*(\d+))?$/.exec(part.trim());
    if (!match) continue;
    const start = Math.max(1, Number(match[1]));
    const end = Math.min(maxPage, Number(match[2] ?? match[1]));
    for (let page = start; page <= end; page += 1) {
      if (!pages.includes(page)) pages.push(page);
    }
  }
  return pages;
}

const pdfImageScale = signal<1 | 2 | 3>(1);
const overlayEditing = signal<string | null>(null);

async function exportPageImage(id: number, format: "png" | "jpeg" = "png"): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  const ext = format === "jpeg" ? "jpg" : "png";
  const rangePages = parsePdfRange(pdfState().extractRange, tab.pageCount);
  const pages = rangePages.length > 0 ? rangePages : [tab.currentPage + 1];
  const scale = pdfImageScale();
  const zoom = Math.min(300, Math.round(tab.zoom * scale));
  const stem = tab.title.replace(/\.pdf$/i, "");
  try {
    if (pages.length === 1) {
      const page = pages[0];
      const picked = await api.request<string | null>("files.pick_save", {
        title: t("另存为"),
        defaultName: `${stem}-p${page}.${ext}`,
        filterName: format === "jpeg" ? "JPEG" : "PNG",
        extensions: format === "jpeg" ? ["jpg", "jpeg"] : ["png"],
      });
      if (!picked) return;
      let path = api.extensionOf(picked) === "" ? `${picked}.${ext}` : picked;
      const actualFormat =
        format === "jpeg" || ["jpg", "jpeg"].includes(api.extensionOf(path)) ? "jpeg" : "png";
      if (api.extensionOf(path) === "" || !["png", "jpg", "jpeg"].includes(api.extensionOf(path))) {
        path = format === "jpeg" ? `${path}.jpg` : `${path}.png`;
      }
      await api.request("pdf.export_png", {
        tabId: id,
        page,
        zoom,
        format: actualFormat,
        path,
      });
      toast("success", t("已保存"));
      return;
    }
    const folder = await api.request<string | null>("files.pick_folder", {
      title: pick("选择导出目录", "Choose export folder"),
    });
    if (!folder) return;
    const base = folder.replace(/[\\/]+$/, "");
    for (const page of pages) {
      await api.request("pdf.export_png", {
        tabId: id,
        page,
        zoom,
        format,
        path: `${base}/${stem}-p${page}.${ext}`,
      });
    }
    toast(
      "success",
      pick(`已导出 ${pages.length} 页`, `Exported ${pages.length} pages`),
    );
  } catch (error) {
    toastError(error);
  }
}

async function copyPdfText(id: number): Promise<void> {
  try {
    const text = await api.request<string>("pdf.text", { tabId: id });
    await Clipboard.writeText(text);
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

async function exportPdfText(id: number): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  try {
    const text = await api.request<string>("pdf.text", { tabId: id });
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: `${tab.title.replace(/\.pdf$/i, "")}.txt`,
      filterName: t("文本"),
      extensions: ["txt"],
    });
    if (!picked) return;
    const path = api.extensionOf(picked) === "" ? `${picked}.txt` : picked;
    await api.request("files.write_text", { path, content: text });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

/* ------------------------------- 渲染 ------------------------------- */

export function PdfWorkspace(props: { entry: CatalogEntry }) {
  effect(() => {
    const state = pdfState();
    renderTick();
    if (state.active === null) return;
    const tab = state.tabs.find((item) => item.id === state.active);
    if (!tab) return;
    if (tab.viewMode === "text") {
      const target = tab;
      setTimeout(() => ensureText(target.id), 0);
    }
  });
  const tab = () => activePdfTab();

  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <If when={tab() !== undefined} else={<PdfEmptyState />}>
        <>
          <TabStrip
            tabs={pdfState().tabs.map((item) => ({
              id: item.id,
              title: `${item.title}${item.modified ? " •" : ""}`,
            }))}
            active={pdfState().active ?? 0}
            onSelect={(id) => patch({ active: id, placeMode: false })}
            onClose={closePdfTab}
            onReorder={reorderPdfTab}
          />
          <PdfToolbar tab={tab} />
          <If when={pdfState().closeConfirm !== null}>
            {() => {
              const id = pdfState().closeConfirm ?? 0;
              const target = pdfState().tabs.find((item) => item.id === id);
              return (
                <CloseConfirmBar
                  title={target?.title ?? ""}
                  onSaveClose={() => {
                    if (target?.path) {
                      void writePdfTo(id, target.path, true);
                    } else {
                      void savePdfAs(id);
                    }
                  }}
                  onDiscard={() => closePdfNow(id)}
                  onCancel={() => patch({ closeConfirm: null })}
                />
              );
            }}
          </If>
          <Each of={tab() ? [tab()!] : []} key={(current) => current.id}>
            {(current) => (
              <View class="flex-1 min-h-0 w-full flex-row">
                <PdfViewer tabId={current().id} />
                <View
                  class="h-full shrink-0 border-l border-border bg-card"
                  style={{ width: SIDE_WIDTH }}
                >
                  <Scroll class="flex-1 min-h-0" wheelMomentum>
                    <PdfSidePanel tabId={current().id} />
                  </Scroll>
                </View>
              </View>
            )}
          </Each>
          <PdfStatusBar tab={tab} />
        </>
      </If>
    </View>
  );
}

function PdfEmptyState() {
  return (
    <>
      <View class="flex-1 min-h-0 w-full items-center justify-center p-6">
        <View class="flex-col items-center justify-center gap-2">
          <Icon name="file-text" size={40} />
          <Text class="text-[15px] font-medium text-foreground">{t("打开 PDF 文件")}</Text>
          <Text class="text-[12px] text-muted-foreground">
            {t("支持多文档标签、页面渲染、表单与标注；也可将文件拖入窗口")}
          </Text>
          <View class="flex-row items-center gap-2">
            <Btn variant="primary" onPress={() => void openPdfDialog()} testID="pdf-open">
              <Icon name="folder-open" size={14} color="primary-foreground" />
              <Text class="text-[12px] text-primary-foreground">{t("打开文件")}</Text>
            </Btn>
            <ActionButton
              label={t("合并 PDF")}
              icon="package"
              onPress={() => void mergePdfFiles()}
            />
          </View>
        </View>
      </View>
      <StatusBar left={t("未打开文档")} right="NSH 0.11 · hayro" />
    </>
  );
}

function PdfToolbar(props: { tab: () => PdfTab | undefined }) {
  return (
    <WorkspaceToolbar>
      <ActionButton label={t("打开")} icon="folder-open" onPress={() => void openPdfDialog()} />
      <ActionButton
        label={t("保存")}
        icon="save"
        onPress={() => {
          const current = props.tab();
          if (current) savePdfTab(current.id);
        }}
        testID="pdf-save"
      />
      <ActionButton
        label={t("另存为")}
        onPress={() => {
          const current = props.tab();
          if (current) void savePdfAs(current.id);
        }}
      />
      <View class="w-1.5" />
      <ActionButton
        label={t("缩小")}
        onPress={() => {
          const current = props.tab();
          if (current) adjustZoom(current.id, -1);
        }}
      />
      <Text class="w-11 text-[12px] font-mono text-foreground">
        {`${props.tab()?.zoom ?? 100}%`}
      </Text>
      <ActionButton
        label={t("放大")}
        onPress={() => {
          const current = props.tab();
          if (current) adjustZoom(current.id, 1);
        }}
      />
      <ActionButton
        label={t("适合宽度")}
        onPress={() => {
          const current = props.tab();
          if (current) fitWidth(current.id);
        }}
      />
      <ActionButton
        label={pick("合并已开标签", "Merge open tabs")}
        onPress={() => void mergeOpenPdfTabs()}
        testID="pdf-merge-open"
      />
      <View class="w-1.5" />
      <ActionButton
        label={t("上一页")}
        icon="chevron-up"
        onPress={() => {
          const current = props.tab();
          if (current) setPage(current.id, Math.max(0, current.currentPage - 1));
        }}
      />
      <Text class="text-[12px] font-mono text-foreground">
        {`${(props.tab()?.currentPage ?? 0) + 1} / ${Math.max(1, props.tab()?.pageCount ?? 1)}`}
      </Text>
      <ActionButton
        label={t("下一页")}
        icon="chevron-down"
        onPress={() => {
          const current = props.tab();
          if (current) setPage(current.id, Math.min(current.pageCount - 1, current.currentPage + 1));
        }}
      />
      <View class="flex-1" />
      <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
        <Btn
          onPress={() => {
            const current = props.tab();
            if (current) patchTab(current.id, () => ({ viewMode: "viewer" }));
          }}
          testID="pdf-view-viewer"
          class={`h-7 px-2.5 rounded-[6px] ${
            props.tab()?.viewMode !== "text"
              ? "bg-card border border-card-hover-border"
              : ""
          }`}
        >
          <Text
            class={`text-[12px] ${
              props.tab()?.viewMode !== "text"
                ? "font-medium text-foreground"
                : "text-muted-foreground"
            }`}
          >
            {t("页面")}
          </Text>
        </Btn>
        <Btn
          onPress={() => {
            const current = props.tab();
            if (current) patchTab(current.id, () => ({ viewMode: "text" }));
          }}
          testID="pdf-view-text"
          class={`h-7 px-2.5 rounded-[6px] ${
            props.tab()?.viewMode === "text"
              ? "bg-card border border-card-hover-border"
              : ""
          }`}
        >
          <Text
            class={`text-[12px] ${
              props.tab()?.viewMode === "text"
                ? "font-medium text-foreground"
                : "text-muted-foreground"
            }`}
          >
            {t("文本")}
          </Text>
        </Btn>
      </View>
    </WorkspaceToolbar>
  );
}

function PdfViewer(props: { tabId: number }) {
  let scrollRef!: ScrollRef;
  const tab = () => {
    const state = pdfState();
    return state.tabs.find((item) => item.id === props.tabId);
  };
  const layoutFor = (current: PdfTab, page: number) => {
    const size = current.pageSizes[page] ?? ([595, 842] as [number, number]);
    const scale = current.zoom / 100;
    const displayW = Math.max(64, size[0] * scale);
    const displayH = Math.max(64, size[1] * scale);
    const maxW = Math.max(200, contentWidth() - SIDE_WIDTH - 64);
    const width = Math.min(displayW, maxW);
    const height = displayH * (width / displayW);
    return { width, height };
  };
  const pageNumbers = () => {
    const current = tab();
    if (!current) return [] as number[];
    return Array.from({ length: current.pageCount }, (_, index) => index);
  };
  const text = () => textCache()[props.tabId];
  pdfScrollToPage = (tabId, page) => {
    const current = pdfState().tabs.find((item) => item.id === tabId);
    if (!current) return;
    let y = 16;
    for (let index = 0; index < Math.min(page, current.pageCount); index += 1) {
      y += layoutFor(current, index).height + 12;
    }
    scrollRef?.scrollTo({ y, animated: true });
  };
  effect(() => {
    const current = tab();
    const scroll = viewerScroll();
    if (!current || current.viewMode !== "viewer") return;
    const last = Math.max(0, current.pageCount - 1);
    const start = Math.max(0, Math.min(scroll.rangeStart, last));
    const end = Math.max(start, Math.min(scroll.rangeEnd, last));
    const pages = new Set<number>([
      start,
      end,
      Math.max(0, Math.min(current.currentPage, last)),
    ]);
    const tabId = current.id;
    const zoom = current.zoom;
    const timer = setTimeout(() => {
      for (const page of pages) ensurePageRender(tabId, page, zoom);
    }, 0);
    return () => clearTimeout(timer);
  });
  const onWheel = (event: {
    delta: { x: number; y: number };
    deltaMode: "points" | "lines";
    modifiers: { control: boolean };
  }) => {
    const current = tab();
    if (!current) return;
    if (event.modifiers.control) {
      adjustZoom(current.id, event.delta.y < 0 ? 1 : -1);
      return;
    }
    const step = event.deltaMode === "lines" ? 36 : 1;
    const next = Math.max(0, viewerScroll().offsetY + event.delta.y * step);
    scrollRef?.scrollTo({ y: next, animated: false });
  };
  const onScroll = (event: {
    offset: { x: number; y: number };
    size: { width: number; height: number };
  }) => {
    const current = tab();
    if (!current) return;
    const top = event.offset.y - 200;
    const bottom = event.offset.y + event.size.height + 200;
    let cursor = 16;
    let start = current.pageCount - 1;
    let end = 0;
    for (let index = 0; index < current.pageCount; index += 1) {
      const layout = layoutFor(current, index);
      const pageTop = cursor;
      const pageBottom = cursor + layout.height;
      cursor = pageBottom + 12;
      if (pageBottom >= top && pageTop <= bottom) {
        if (index < start) start = index;
        if (index > end) end = index;
      }
    }
    if (current.pageCount === 0) {
      start = 0;
      end = 0;
    }
    const previous = viewerScroll();
    const next = {
      offsetY: event.offset.y,
      viewportH: event.size.height,
      rangeStart: start,
      rangeEnd: end,
    };
    if (
      Math.abs(previous.offsetY - next.offsetY) > 0.5 ||
      Math.abs(previous.viewportH - next.viewportH) > 0.5 ||
      previous.rangeStart !== next.rangeStart ||
      previous.rangeEnd !== next.rangeEnd
    ) {
      viewerScroll.set(next);
    }
    if (start !== current.currentPage) {
      patchTab(current.id, () => ({ currentPage: start }));
    }
  };

  return (
    <If
      when={tab()?.viewMode === "text"}
      else={
        <SearchAnchor
          anchor="pdf_editor:pages"
          class="flex-1 min-h-0 h-full w-full flex-col"
        >
        <View class="flex-1 min-h-0 h-full w-full bg-muted" onWheel={onWheel} testID="pdf-viewer">
          <Scroll
            ref={scrollRef}
            class="flex-1 min-h-0 w-full h-full"
            wheelMomentum
            onScroll={onScroll}
            testID="pdf-scroll"
          >
            <View class="w-full flex-col items-center gap-3 p-4">
              <Each of={pageNumbers()} key={(page) => page}>
                {(page) => {
                  const current = tab();
                  if (!current) return null;
                  const index = page();
                  const layout = layoutFor(current, index);
                  const key = renderKey(current.id, index, current.zoom);
                  const entry = () => renderCache()[key];
                  return (
                    <View
                      class="relative items-center justify-center bg-card rounded-[2px] shadow-md"
                      style={{ width: layout.width, height: layout.height }}
                      testID={`pdf-page-${index + 1}`}
                      onPress={(event) => {
                        if (!pdfState().placeMode) return;
                        const x = event.position.x / Math.max(1, layout.width);
                        const y = event.position.y / Math.max(1, layout.height);
                        placeOverlayAt(current.id, index, x, y);
                      }}
                    >
                      <If
                        when={entry()?.status === "done"}
                        else={
                          <Text
                            class={`text-[12px] ${
                              entry()?.status === "error"
                                ? "text-destructive"
                                : "text-muted-foreground"
                            }`}
                          >
                            {entry()?.status === "error"
                              ? `${t("错误")}: ${entry()?.error ?? ""}`
                              : t("渲染中…")}
                          </Text>
                        }
                      >
                        <Image
                          src={entry()?.dataUri ?? ""}
                          style={{ width: layout.width, height: layout.height }}
                          class="rounded-[2px]"
                        />
                      </If>
                      <Each
                        of={(tab()?.overlays ?? []).filter((item) => item.page === index + 1)}
                        key={(item) => item.id}
                      >
                        {(item, itemIndex) => {
                          const overlay = item();
                          const label =
                            overlay.text ||
                            (overlay.kind === "note"
                              ? t("便签")
                              : overlay.kind === "highlight"
                                ? t("高亮")
                                : overlay.kind === "strike"
                                  ? t("删除线")
                                  : t("文本"));
                          const tone =
                            overlay.kind === "note"
                              ? "border border-warning bg-card"
                              : overlay.kind === "highlight"
                                ? "bg-warning"
                                : overlay.kind === "strike"
                                  ? "bg-destructive"
                                  : "border border-primary bg-primary";
                          const textTone =
                            overlay.kind === "highlight"
                              ? "text-background"
                              : overlay.kind === "strike"
                                ? "text-destructive-foreground"
                                : overlay.kind === "text"
                                  ? "text-primary-foreground"
                                  : "text-foreground";
                          const selected = () => pdfState().selectedOverlay === overlay.id;
                          return (
                            <View
                              class={`absolute rounded-[3px] items-center flex-row gap-1 px-1 ${tone} ${
                                selected() ? "ring-2 ring-ring" : ""
                              }`}
                              style={{
                                left: layout.width * overlay.x,
                                top: layout.height * overlay.y,
                                width: Math.max(28, layout.width * (overlay.width ?? 0.18)),
                                height: Math.max(16, layout.height * (overlay.height ?? 0.06)),
                              }}
                              testID={`pdf-overlay-${index + 1}-${itemIndex()}`}
                              onPress={() => {
                                if (pdfState().placeMode) return;
                                patch({ selectedOverlay: overlay.id });
                                overlayEditing.set(overlay.id);
                              }}
                            >
                              <Text class={`flex-1 min-w-0 text-[10px] truncate ${textTone}`}>{label}</Text>
                              <If when={selected()}>
                                <Btn
                                  variant="action"
                                  onPress={() => removeOverlay(overlay.id)}
                                  class="h-4 w-4 rounded-[3px]"
                                  accessibilityLabel={t("删除")}
                                  testID={`pdf-overlay-remove-${index + 1}-${itemIndex()}`}
                                >
                                  <Icon name="x" size={9} color={textTone === "text-foreground" ? "foreground" : "background"} />
                                </Btn>
                              </If>
                            </View>
                          );
                        }}
                      </Each>
                    </View>
                  );
                }}
              </Each>
            </View>
          </Scroll>
        </View>
        </SearchAnchor>
      }
    >
      <View class="flex-1 min-h-0 h-full w-full p-3">
        <Input autoCorrect={false}
          multiline
          readonly
          value={
            text()?.status === "done"
              ? (text()?.text ?? "")
              : text()?.status === "error"
                ? t("无法读取文本")
                : t("渲染中…")
          }
          class="w-full h-full flex-1 p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground"
        />
      </View>
    </If>
  );
}

function PdfSidePanel(props: { tabId: number }) {
  const state = () => pdfState();
  const tab = () => state().tabs.find((item) => item.id === props.tabId);
  const fieldValue = (name: string) => tab()?.values[name] ?? "";
  const kindOptions = () => [
    { value: "text", label: t("文本") },
    { value: "note", label: t("便签") },
    { value: "highlight", label: t("高亮") },
    { value: "strike", label: t("删除线") },
  ];
  const kindLabel = (kind: OverlayKind): string => {
    if (kind === "note") return t("便签");
    if (kind === "highlight") return t("高亮");
    if (kind === "strike") return t("删除线");
    return t("文本");
  };
  const fieldKindLabel = (kind: PdfField["kind"]): string => {
    switch (kind) {
      case "text":
        return "Text";
      case "checkbox":
        return "Checkbox";
      case "radio":
        return "Radio";
      case "dropdown":
        return "Dropdown";
      case "optionlist":
        return "List";
      case "button":
        return "Button";
      default:
        return "Signature";
    }
  };

  return (
    <View class="w-full flex-col gap-2 p-3">
      <View class="flex-col gap-1 p-2 rounded-[7px] border border-border bg-muted">
        <Text class="text-[12px] font-semibold text-foreground truncate">
          {tab()?.title ?? ""}
        </Text>
        <Text class="text-[12px] text-muted-foreground">
          {`${tab()?.pageCount ?? 0} ${t("页")} · ${api.formatBytes(tab()?.bytesLen ?? 0)} · ${
            tab()?.info.title ?? "-"
          }`}
        </Text>
        <If when={(tab()?.info.author ?? "") !== ""}>
          <Text class="text-[12px] text-muted-foreground">
            {`${t("作者")}: ${tab()?.info.author ?? ""}`}
          </Text>
        </If>
      </View>

      <View class="flex-col gap-1.5 p-2 rounded-[7px] border border-border">
        <Text class="text-[12px] font-semibold text-muted-foreground">
          {t("页面操作")}
        </Text>
        <View class="flex-row items-center gap-1.5">
          <SmallField
            value={state().extractRange}
            onChange={(value) => patch({ extractRange: value })}
            placeholder={t("页码范围，如 1-3,5")}
            class="flex-1"
            testID="pdf-extract-range"
          />
          <ActionButton
            label={t("提取")}
            onPress={() => void extractPagesRange(props.tabId)}
          />
        </View>
        <View class="flex-row items-center flex-wrap gap-1.5">
          <Text class="text-[12px] text-muted-foreground">{pick("图片倍率", "Image scale")}</Text>
          <Each of={[1, 2, 3] as const} key={(value) => String(value)}>
            {(value) => (
              <Btn
                onPress={() => pdfImageScale.set(value())}
                testID={`pdf-image-scale-${value()}`}
                classList={{
                  "border-primary bg-sidebar-accent": pdfImageScale() === value(),
                }}
                class="h-6 px-2 rounded-[6px] border border-border"
              >
                <Text class="text-[11px] text-foreground">{`${value()}×`}</Text>
              </Btn>
            )}
          </Each>
          <Text class="text-[11px] text-muted-foreground">
            {pick("范围留空导出当前页", "Empty range exports current page")}
          </Text>
        </View>
        <View class="flex-row flex-wrap items-center gap-1.5">
          <ActionButton label={t("合并 PDF")} onPress={() => void mergePdfFiles()} />
          <ActionButton
            label={pick("合并已开标签", "Merge open tabs")}
            onPress={() => void mergeOpenPdfTabs()}
            testID="pdf-side-merge-open"
          />
          <ActionButton
            label={pick("导出 PNG", "Export PNG")}
            onPress={() => void exportPageImage(props.tabId, "png")}
            testID="pdf-export-png"
          />
          <ActionButton
            label={pick("导出 JPEG", "Export JPEG")}
            onPress={() => void exportPageImage(props.tabId, "jpeg")}
            testID="pdf-export-jpeg"
          />
          <ActionButton label={t("复制全文")} onPress={() => void copyPdfText(props.tabId)} />
          <ActionButton label={t("导出文本")} onPress={() => void exportPdfText(props.tabId)} />
        </View>
      </View>

      <If when={(tab()?.fields.length ?? 0) > 0}>
        <View class="flex-col gap-1.5 p-2 rounded-[7px] border border-border">
          <Text class="text-[12px] font-semibold text-muted-foreground">
            {`${t("表单")} (${tab()?.fields.length ?? 0})`}
          </Text>
          <Each of={tab()?.fields ?? []} key={(field) => field.name}>
            {(field) => (
              <View class="w-full flex-col gap-[3px]">
                <Text class="text-[12px] text-muted-foreground">{field().label}</Text>
                <PdfFieldControl
                  field={field()}
                  value={fieldValue(field().name)}
                  onChange={(value) => setFormValue(field().name, value)}
                  kindLabel={fieldKindLabel(field().kind)}
                />
              </View>
            )}
          </Each>
        </View>
      </If>

      <SearchAnchor
        anchor="pdf_editor:overlays"
        class="flex-col gap-1.5 p-2 rounded-[7px] border border-border"
      >
        <Text class="text-[12px] font-semibold text-muted-foreground">
          {`${t("标注")} (${tab()?.overlays.length ?? 0})`}
        </Text>
        <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
          <Each of={kindOptions()} key={(option) => option.value}>
            {(option) => (
              <Btn
                onPress={() => patch({ overlayKind: option().value as OverlayKind })}
                classList={{
                  "bg-card border border-card-hover-border":
                    state().overlayKind === option().value,
                }}
                class="h-7 px-2 rounded-[6px]"
              >
                <Text
                  classList={{
                    "font-medium text-foreground": state().overlayKind === option().value,
                    "text-muted-foreground": state().overlayKind !== option().value,
                  }}
                  class="text-[12px]"
                >
                  {option().label}
                </Text>
              </Btn>
            )}
          </Each>
        </View>
        <SmallField
          value={state().overlayText}
          onChange={(value) => patch({ overlayText: value })}
          placeholder={t("标注文本")}
          class="w-full"
          testID="pdf-overlay-text"
        />
        <View class="flex-row flex-wrap items-center gap-1.5">
          <SmallField
            value={state().overlayX}
            onChange={(value) => patch({ overlayX: value })}
            placeholder="x"
            class="w-[54px]"
          />
          <SmallField
            value={state().overlayY}
            onChange={(value) => patch({ overlayY: value })}
            placeholder="y"
            class="w-[54px]"
          />
          <SmallField
            value={state().overlayW}
            onChange={(value) => patch({ overlayW: value })}
            placeholder="w"
            class="w-[54px]"
          />
          <SmallField
            value={state().overlayH}
            onChange={(value) => patch({ overlayH: value })}
            placeholder="h"
            class="w-[54px]"
          />
          <ActionButton label={t("添加")} icon="plus" onPress={addOverlay} testID="pdf-overlay-add" />
          <ActionButton
            label={
              state().placeMode
                ? pick("点击页面落点（开启）", "Click page to place (on)")
                : pick("点击页面落点", "Click page to place")
            }
            active={state().placeMode}
            onPress={() => patch({ placeMode: !state().placeMode })}
            testID="pdf-place-toggle"
          />
        </View>
        <Each of={tab()?.overlays ?? []} key={(item) => item.id}>
          {(item, index) => (
            <View class="w-full flex-col gap-1">
              <View class="flex-row items-center gap-1.5">
                <View
                  class={`size-2 shrink-0 rounded-full ${
                    item().kind === "note"
                      ? "bg-warning"
                      : item().kind === "highlight"
                        ? "bg-success"
                        : item().kind === "strike"
                          ? "bg-destructive"
                          : "bg-primary"
                  }`}
                />
                <Text
                  class="flex-1 min-w-0 text-[12px] text-foreground truncate"
                  testID={`pdf-overlay-row-${index()}`}
                >
                  {`p${item().page} · ${kindLabel(item().kind)} · ${item().text}`}
                </Text>
                <ActionButton
                  label={pick("编辑", "Edit")}
                  onPress={() =>
                    overlayEditing.set(overlayEditing() === item().id ? null : item().id)
                  }
                  testID={`pdf-overlay-edit-${index()}`}
                />
                <ActionButton
                  label={t("删除")}
                  onPress={() => removeOverlay(item().id)}
                />
              </View>
              <If when={overlayEditing() === item().id}>
                <SmallField
                  value={item().text}
                  onChange={(value) => updateOverlayText(props.tabId, item().id, value)}
                  placeholder={t("标注文本")}
                  class="w-full"
                  testID={`pdf-overlay-edit-field-${index()}`}
                />
              </If>
            </View>
          )}
        </Each>
      </SearchAnchor>
    </View>
  );
}

function PdfFieldControl(props: {
  field: PdfField;
  value: string;
  onChange: (value: string) => void;
  kindLabel: string;
}) {
  const field = props.field;
  if (field.kind === "button" || field.kind === "signature") {
    return <Text class="text-[12px] text-foreground">{`[${props.kindLabel}]`}</Text>;
  }
  if (field.kind === "checkbox") {
    if (field.readOnly) {
      return (
        <Text class="text-[12px] text-foreground">{props.value === "true" ? "✓" : "—"}</Text>
      );
    }
    return (
      <View class="flex-row items-center gap-2">
        <Btn
          onPress={() => props.onChange(props.value === "true" ? "false" : "true")}
          class={`h-6 px-2 rounded-[6px] border ${
            props.value === "true" ? "border-primary bg-secondary" : "border-border"
          }`}
        >
          <Text class="text-[12px] text-foreground">
            {props.value === "true" ? "✓" : "—"}
          </Text>
        </Btn>
      </View>
    );
  }
  if (field.kind === "text") {
    if (field.readOnly) {
      return <Text class="text-[12px] text-foreground">{props.value}</Text>;
    }
    return (
      <SmallField value={props.value} onChange={props.onChange} class="w-full" />
    );
  }
  // radio / dropdown / optionlist
  if (field.readOnly) {
    return <Text class="text-[12px] text-foreground">{props.value}</Text>;
  }
  return (
    <View class="flex-row flex-wrap items-center gap-1">
      <Each of={field.options} key={(option) => option}>
        {(option) => {
          const active = () => props.value === option();
          return (
            <Btn
              onPress={() => props.onChange(option())}
              class={`h-6 px-1.5 rounded-[6px] border ${
                active()
                  ? "border-card-hover-border bg-secondary"
                  : "border-border"
              }`}
            >
              <Text
                class={`text-[12px] ${active() ? "text-foreground" : "text-ink-2"}`}
              >
                {option()}
              </Text>
            </Btn>
          );
        }}
      </Each>
    </View>
  );
}

function PdfStatusBar(props: { tab: () => PdfTab | undefined }) {
  const left = () => {
    const current = props.tab();
    if (!current) return "";
    return `${current.title} · ${current.pageCount} ${t("页")} · ${api.formatBytes(
      current.bytesLen,
    )} · ${current.zoom}%${current.modified ? ` · ${t("未保存")}` : ""}`;
  };
  const right = () => {
    const current = props.tab();
    if (!current) return "";
    return `${current.fields.length}${t("表单域")} · ${current.overlays.length}${t("标注")}`;
  };
  return <StatusBar left={left()} right={right()} />;
}
