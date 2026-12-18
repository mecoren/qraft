//! PDF 工作区：多文档标签、hayro 页面栅格化、50–300% 缩放与适合宽度、翻页、
//! AcroForm 表单编辑、叠加标注、页面提取 / 合并 / 页面图片 / 文本导出。

import { Clipboard, Image, Scroll, Text, View, effect, signal } from "nsh";
import { Input } from "nsh/base";

import * as api from "../api";
import type { CatalogEntry, PdfField, PdfTabPayload } from "../api";
import { t } from "../i18n";
import { contentWidth, toast, toastError } from "../state";
import { Btn, Icon, SmallField } from "../ui";
import {
  ActionButton,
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

function renderKey(tab: PdfTab): string {
  return `${tab.id}:${tab.currentPage}:${tab.zoom}`;
}

function ensureRender(tab: PdfTab): void {
  const key = renderKey(tab);
  if (renderRequests.has(key)) return;
  renderRequests.add(key);
  renderCache.set({ ...renderCache(), [key]: { status: "loading" } });
  void api
    .request<{ width: number; height: number; dataUri: string }>("pdf.render", {
      tabId: tab.id,
      page: tab.currentPage,
      zoom: tab.zoom,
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
    patch({ active: existing.id });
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
  void api.request("pdf.close", { tabId: id }).catch(() => {});
  const state = pdfState();
  const tabs = state.tabs.filter((tab) => tab.id !== id);
  const active = state.active === id ? (tabs[tabs.length - 1]?.id ?? null) : state.active;
  patch({ tabs, active });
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
}

function ensurePdfExtension(path: string): string {
  return api.extensionOf(path) === "" ? `${path}.pdf` : path;
}

async function savePdfAs(id: number): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: tab.title,
      filterName: "PDF",
      extensions: ["pdf"],
    });
    if (!picked) return;
    await writePdfTo(id, ensurePdfExtension(picked));
  } catch (error) {
    toastError(error);
  }
}

async function writePdfTo(id: number, path: string): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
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
    patchTab(id, () => ({
      path,
      title: api.fileTitle(path),
      bytesLen: result.bytesLen,
      pageCount: result.pageCount,
      fields: result.fields,
      values: result.values,
      overlays: [],
      modified: false,
      currentPage: Math.min(tab.currentPage, Math.max(0, result.pageCount - 1)),
    }));
    renderRequests.clear();
    renderCache.set({});
    renderTick.set(renderTick() + 1);
    const message =
      result.errors.length === 0 ? t("已保存") : `${t("已保存")}: ${result.errors.join("; ")}`;
    toast("success", message);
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

async function exportPageImage(id: number): Promise<void> {
  const tab = pdfState().tabs.find((item) => item.id === id);
  if (!tab) return;
  const page = tab.currentPage + 1;
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: `${tab.title.replace(/\.pdf$/i, "")}-p${page}.png`,
      filterName: "PNG",
      extensions: ["png"],
    });
    if (!picked) return;
    const path = api.extensionOf(picked) === "" ? `${picked}.png` : picked;
    await api.request("pdf.export_png", {
      tabId: id,
      page,
      zoom: tab.zoom,
      path,
    });
    toast("success", t("已保存"));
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
    const target = tab;
    setTimeout(() => {
      if (target.viewMode === "viewer") {
        ensureRender(target);
      } else {
        ensureText(target.id);
      }
    }, 0);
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
            onSelect={(id) => patch({ active: id })}
            onClose={closePdfTab}
          />
          <PdfToolbar tab={tab} />
          <Each of={tab() ? [tab()!] : []} key={(current) => current.id}>
            {(current) => (
              <View class="flex-1 min-h-0 w-full flex-row">
                <PdfViewer tabId={current().id} />
                <View
                  class="h-full shrink-0 border-l border-border bg-card"
                  style={{ width: SIDE_WIDTH }}
                >
                  <Scroll class="flex-1 min-h-0">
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
      <StatusBar left={t("未打开文档")} right="NSH 0.10 · hayro" />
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
  const tab = () => {
    const state = pdfState();
    return state.tabs.find((item) => item.id === props.tabId);
  };
  const pageSize = () => {
    const current = tab();
    if (!current) return [595, 842] as [number, number];
    return current.pageSizes[current.currentPage] ?? ([595, 842] as [number, number]);
  };
  const fitted = () => {
    const current = tab();
    const zoom = current?.zoom ?? 100;
    const [pageW, pageH] = pageSize();
    const scale = zoom / 100;
    const displayW = Math.max(64, pageW * scale);
    const displayH = Math.max(64, pageH * scale);
    const maxW = Math.max(200, contentWidth() - SIDE_WIDTH - 64);
    const width = Math.min(displayW, maxW);
    const height = displayH * (width / displayW);
    return { width, height };
  };
  const entry = () => {
    const current = tab();
    if (!current) return undefined;
    return renderCache()[renderKey(current)];
  };
  const text = () => textCache()[props.tabId];

  return (
    <If
      when={tab()?.viewMode === "text"}
      else={
        <View class="flex-1 min-h-0 h-full w-full bg-muted">
          <Scroll class="flex-1 min-h-0 w-full h-full">
            <View class="w-full flex-row items-start justify-center p-4">
              <If
                when={entry()?.status === "done"}
                else={
                  <View
                    class="items-center justify-center p-3 bg-card"
                    style={{ width: fitted().width, height: fitted().height }}
                  >
                    <Text
                      class={`text-[12px] ${
                        entry()?.status === "error" ? "text-destructive" : "text-muted-foreground"
                      }`}
                    >
                      {entry()?.status === "error"
                        ? `${t("错误")}: ${entry()?.error ?? ""}`
                        : t("渲染中…")}
                    </Text>
                  </View>
                }
              >
                <Image
                  src={entry()?.dataUri ?? ""}
                  style={{ width: fitted().width, height: fitted().height }}
                  class="rounded-[2px] shadow-md"
                />
              </If>
            </View>
          </Scroll>
        </View>
      }
    >
      <View class="flex-1 min-h-0 h-full w-full p-3">
        <Input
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
        <View class="flex-row flex-wrap items-center gap-1.5">
          <ActionButton label={t("合并 PDF")} onPress={() => void mergePdfFiles()} />
          <ActionButton
            label={t("导出当前页 PNG")}
            onPress={() => void exportPageImage(props.tabId)}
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

      <View class="flex-col gap-1.5 p-2 rounded-[7px] border border-border">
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
        </View>
        <Each of={tab()?.overlays ?? []} key={(item) => item.id}>
          {(item) => (
            <View class="flex-row items-center gap-1.5">
              <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
                {`p${item().page} · ${kindLabel(item().kind)} · ${item().text}`}
              </Text>
              <ActionButton
                label={t("删除")}
                onPress={() => removeOverlay(item().id)}
              />
            </View>
          )}
        </Each>
      </View>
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
