//! Office 工作区：docx / xlsx / pptx 多文档标签、Word 版式还原（标题/对齐/缩进/间距/
//! 字符样式/表格跨列底纹/嵌入图片）与段落编辑写回、工作表列宽/合并单元格、幻灯片大纲、
//! 文本 / CSV 导出。

import { Clipboard, Image, Scroll, Text, View, computed, signal } from "nsh";

import * as api from "../api";
import type {
  CatalogEntry,
  OfficeDataDto,
  OfficeLayoutDto,
  OfficeParagraphLayout,
  OfficeRunLayout,
  OfficeSheetLayout,
  OfficeTabPayload,
  OfficeTableCellLayout,
  OfficeWordLayout,
} from "../api";
import { pick, t } from "../i18n";
import { toast, toastError } from "../state";
import { Btn, Icon, SearchAnchor, SmallField } from "../ui";
import {
  ActionButton,
  CloseConfirmBar,
  StatusBar,
  TabStrip,
  ToolHeader,
  WorkspaceToolbar,
} from "../workspace-chrome";

const DISPLAY_ROWS = 2000;
const DISPLAY_COLS = 100;
const ROW_HEIGHT = 26;
const VIEWPORT_EST_HEIGHT = 900;
const VIEWPORT_EST_WIDTH = 1400;
const ROW_OVERSCAN = 10;
const COL_OVERSCAN = 2;

export interface OfficeTab {
  id: number;
  path: string | null;
  title: string;
  extension: string;
  format: OfficeTabPayload["format"];
  bytesLen: number;
  data: OfficeDataDto;
  layout: OfficeLayoutDto | null;
  viewMode: "layout" | "edit";
  sheetIndex: number;
  selectedCell: [number, number];
  modified: boolean;
  editable: boolean;
}

interface OfficeState {
  tabs: OfficeTab[];
  active: number | null;
  closeConfirm: number | null;
}

export const officeState = signal<OfficeState>({ tabs: [], active: null, closeConfirm: null });

function patch(p: Partial<OfficeState>): void {
  officeState.set({ ...officeState(), ...p });
}

function patchTab(id: number, f: (tab: OfficeTab) => Partial<OfficeTab>): void {
  const state = officeState();
  patch({
    tabs: state.tabs.map((tab) => (tab.id === id ? { ...tab, ...f(tab) } : tab)),
  });
}

export function activeOfficeTab(): OfficeTab | undefined {
  const state = officeState();
  if (state.active === null) return undefined;
  return state.tabs.find((tab) => tab.id === state.active);
}

export function cellAddress(row: number, col: number): string {
  let name = "";
  let index = col;
  for (;;) {
    name = String.fromCharCode(65 + (index % 26)) + name;
    if (index < 26) break;
    index = Math.floor(index / 26) - 1;
  }
  return `${name}${row + 1}`;
}

export function formatLabel(format: OfficeTab["format"]): string {
  switch (format) {
    case "word":
      return "Word";
    case "sheet":
      return "Excel";
    case "slides":
      return "PowerPoint";
    default:
      return "Legacy";
  }
}

/* ------------------------------- 动作 ------------------------------- */

export async function openOfficePath(path: string): Promise<void> {
  const state = officeState();
  const existing = state.tabs.find((tab) => tab.path === path);
  if (existing) {
    // 重新打开同一路径：从磁盘重读并按新会话替换旧标签，保留视图模式。
    try {
      const payload = await api.request<OfficeTabPayload>("office.open", { path });
      const next: OfficeTab = {
        id: payload.id,
        path: payload.path,
        title: payload.title,
        extension: payload.extension,
        format: payload.format,
        bytesLen: payload.bytesLen,
        data: payload.data,
        layout: payload.layout ?? null,
        viewMode: existing.viewMode,
        sheetIndex: payload.sheetIndex,
        selectedCell: payload.selectedCell,
        modified: payload.modified,
        editable: payload.editable,
      };
      const current = officeState();
      patch({
        tabs: current.tabs.map((tab) => (tab.id === existing.id ? next : tab)),
        active: next.id,
      });
      void api.request("office.close", { tabId: existing.id }).catch(() => {});
    } catch (error) {
      toastError(error);
    }
    return;
  }
  try {
    const payload = await api.request<OfficeTabPayload>("office.open", { path });
    const tab: OfficeTab = {
      id: payload.id,
      path: payload.path,
      title: payload.title,
      extension: payload.extension,
      format: payload.format,
      bytesLen: payload.bytesLen,
      data: payload.data,
      layout: payload.layout ?? null,
      viewMode: payload.layout?.word ? "layout" : "edit",
      sheetIndex: payload.sheetIndex,
      selectedCell: payload.selectedCell,
      modified: payload.modified,
      editable: payload.editable,
    };
    const next = officeState();
    patch({ tabs: [...next.tabs, tab], active: tab.id });
  } catch (error) {
    toastError(error);
  }
}

export async function openOfficeDialog(): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: t("打开文件"),
      filterName: "Office",
      extensions: [
        "docx",
        "docm",
        "doc",
        "xlsx",
        "xlsm",
        "xls",
        "xlsb",
        "ods",
        "pptx",
        "pptm",
        "ppt",
      ],
      multiple: true,
    });
    for (const path of paths) await openOfficePath(path);
  } catch (error) {
    toastError(error);
  }
}

function closeOfficeTab(id: number): void {
  const tab = officeState().tabs.find((item) => item.id === id);
  if (tab?.modified) {
    patch({ closeConfirm: id });
    return;
  }
  closeOfficeNow(id);
}

/** 拖拽排序：移动 Office 标签到目标位置。 */
function reorderOfficeTab(id: number, targetIndex: number): void {
  const state = officeState();
  const tabs = [...state.tabs];
  const from = tabs.findIndex((tab) => tab.id === id);
  if (from < 0 || targetIndex < 0 || targetIndex >= tabs.length || from === targetIndex) return;
  const [item] = tabs.splice(from, 1);
  tabs.splice(targetIndex, 0, item);
  patch({ tabs });
}

function closeOfficeNow(id: number): void {
  void api.request("office.close", { tabId: id }).catch(() => {});
  const state = officeState();
  const tabs = state.tabs.filter((tab) => tab.id !== id);
  const active = state.active === id ? (tabs[tabs.length - 1]?.id ?? null) : state.active;
  patch({
    tabs,
    active,
    closeConfirm: state.closeConfirm === id ? null : state.closeConfirm,
  });
}

function selectOfficeTab(id: number): void {
  if (officeState().tabs.some((tab) => tab.id === id)) {
    patch({ active: id });
  }
}

function selectSheet(tabId: number, sheetIndex: number): void {
  patchTab(tabId, () => ({ sheetIndex, selectedCell: [0, 0] }));
}

function selectCell(tabId: number, row: number, col: number): void {
  patchTab(tabId, () => ({ selectedCell: [row, col] }));
}

function setOfficeViewMode(tabId: number, mode: "layout" | "edit"): void {
  patchTab(tabId, () => ({ viewMode: mode }));
}

function setWordParagraph(tabId: number, index: number, value: string): void {
  patchTab(tabId, (tab) => {
    if (tab.data.kind !== "word") return {};
    const paragraphs = tab.data.paragraphs.map((item, i) => (i === index ? value : item));
    if (paragraphs[index] === tab.data.paragraphs[index]) return {};
    return { data: { kind: "word", paragraphs }, modified: true };
  });
}

function setCellValue(tabId: number, row: number, col: number, value: string): void {
  patchTab(tabId, (tab) => {
    if (tab.data.kind !== "workbook") return {};
    const sheets = tab.data.sheets.map((sheet, index) => {
      if (index !== tab.sheetIndex) return sheet;
      const rows = sheet.rows.map((cells) => [...cells]);
      while (rows.length <= row) rows.push([]);
      const target = rows[row];
      while (target.length <= col) target.push("");
      if (target[col] === value) return sheet;
      target[col] = value;
      return {
        ...sheet,
        rows,
        totalRows: Math.max(sheet.totalRows, row + 1),
        totalCols: Math.max(sheet.totalCols, col + 1),
      };
    });
    return { data: { ...tab.data, sheets }, modified: true };
  });
}

function stemOf(title: string): string {
  const index = title.lastIndexOf(".");
  return index > 0 ? title.slice(0, index) : title;
}

async function buildOfficeText(tab: OfficeTab): Promise<string> {
  return api.request<string>("office.plain_text", {
    tabId: tab.id,
    data: tab.data,
  });
}

async function copyOfficeText(tabId: number): Promise<void> {
  const tab = officeState().tabs.find((item) => item.id === tabId);
  if (!tab) return;
  try {
    const text = await buildOfficeText(tab);
    await Clipboard.writeText(text);
    toast("success", t("已复制"));
  } catch (error) {
    toastError(error);
  }
}

async function exportOfficeText(tabId: number): Promise<void> {
  const tab = officeState().tabs.find((item) => item.id === tabId);
  if (!tab) return;
  try {
    const text = await buildOfficeText(tab);
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: `${stemOf(tab.title)}.txt`,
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

async function exportSheetCsv(tabId: number): Promise<void> {
  const tab = officeState().tabs.find((item) => item.id === tabId);
  if (!tab || tab.data.kind !== "workbook") return;
  const sheet = tab.data.sheets[tab.sheetIndex];
  if (!sheet) return;
  try {
    const picked = await api.request<string | null>("files.pick_save", {
      title: t("另存为"),
      defaultName: `${sheet.name}.csv`,
      filterName: "CSV",
      extensions: ["csv"],
    });
    if (!picked) return;
    const path = api.extensionOf(picked) === "" ? `${picked}.csv` : picked;
    const csv = await api.request<string>("office.sheet_csv", {
      truncated: tab.data.truncated,
      sheets: tab.data.sheets,
      sheetIndex: tab.sheetIndex,
    });
    await api.request("files.write_text", { path, content: csv });
    toast("success", t("已保存"));
  } catch (error) {
    toastError(error);
  }
}

function isExportable(tab: OfficeTab): boolean {
  return tab.data.kind === "workbook" || (tab.data.kind === "word" && tab.editable);
}

function saveOfficeTab(tabId: number): void {
  const tab = officeState().tabs.find((item) => item.id === tabId);
  if (!tab) return;
  if (tab.data.kind === "workbook") {
    // 工作簿导出重建最小 OOXML（丢失样式/公式/合并等）：只允许另存为新文件，避免覆盖原始工作簿。
    void saveOfficeAs(tabId);
    return;
  }
  const closeAfter = officeState().closeConfirm === tabId;
  if (tab.path && isExportable(tab)) {
    void writeOfficeTo(tabId, tab.path, closeAfter);
  } else {
    void saveOfficeAs(tabId);
  }
}

async function saveOfficeAs(tabId: number): Promise<void> {
  const tab = officeState().tabs.find((item) => item.id === tabId);
  if (!tab) return;
  const closeAfter = officeState().closeConfirm === tabId;
  if (tab.data.kind === "workbook") {
    try {
      const picked = await api.request<string | null>("files.pick_save", {
        title: t("另存为"),
        defaultName: `${stemOf(tab.title)}.xlsx`,
        filterName: "Excel",
        extensions: ["xlsx"],
      });
      if (!picked) return;
      const path = api.extensionOf(picked) === "" ? `${picked}.xlsx` : picked;
      if (tab.path && path.toLowerCase() === tab.path.toLowerCase()) {
        toast(
          "error",
          pick(
            "无法覆盖原始工作簿，请另存为新文件",
            "Cannot overwrite the original workbook; save to a new file",
          ),
        );
        return;
      }
      if (tab.data.truncated) {
        toast(
          "info",
          pick(
            "工作簿超出 2000 行 / 100 列上限，导出仅包含已加载部分",
            "Workbook exceeds the 2000-row / 100-column limit; only the loaded part is exported",
          ),
        );
      }
      await writeOfficeTo(tabId, path, closeAfter);
    } catch (error) {
      toastError(error);
    }
    return;
  }
  if (tab.data.kind === "word" && tab.editable) {
    try {
      const picked = await api.request<string | null>("files.pick_save", {
        title: t("另存为"),
        defaultName: `${stemOf(tab.title)}.docx`,
        filterName: "Word",
        extensions: ["docx"],
      });
      if (!picked) return;
      const path = api.extensionOf(picked) === "" ? `${picked}.docx` : picked;
      await writeOfficeTo(tabId, path, closeAfter);
    } catch (error) {
      toastError(error);
    }
    return;
  }
  await exportOfficeText(tabId);
  if (closeAfter) closeOfficeNow(tabId);
}

async function writeOfficeTo(tabId: number, path: string, closeAfter = false): Promise<void> {
  const tab = officeState().tabs.find((item) => item.id === tabId);
  if (!tab) return;
  const snapshot = tab.data;
  try {
    const result = await api.request<{
      bytesLen: number;
      title: string;
      extension: string;
      layout?: OfficeLayoutDto | null;
    }>(
      "office.save",
      { tabId, path, data: snapshot },
    );
    patchTab(tabId, (current) => ({
      path,
      title: result.title,
      bytesLen: result.bytesLen,
      modified: current.data === snapshot ? false : current.modified,
      ...(result.extension ? { extension: result.extension } : {}),
      ...(result.layout !== undefined ? { layout: result.layout } : {}),
    }));
    toast("success", t("已保存"));
    if (closeAfter) closeOfficeNow(tabId);
  } catch (error) {
    toastError(error);
  }
}

export function saveOfficeActive(): void {
  const active = officeState().active;
  if (active !== null) saveOfficeTab(active);
}

/* ------------------------------- 渲染 ------------------------------- */

export function OfficeWorkspace(props: { entry: CatalogEntry }) {
  const tab = () => activeOfficeTab();
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <If when={tab() !== undefined} else={<OfficeEmptyState />}>
        <>
          <TabStrip
            tabs={officeState().tabs.map((item) => ({
              id: item.id,
              title: `${item.title}${item.modified ? " •" : ""}`,
              icon:
                item.format === "sheet"
                  ? "table"
                  : item.format === "slides"
                    ? "list"
                    : item.format === "word"
                      ? "file-text"
                      : "file-code",
            }))}
            active={officeState().active ?? 0}
            onSelect={selectOfficeTab}
            onClose={closeOfficeTab}
            onReorder={reorderOfficeTab}
          />
          <OfficeToolbar tab={tab} />
          <If when={officeState().closeConfirm !== null}>
            {() => {
              const id = officeState().closeConfirm ?? 0;
              const target = officeState().tabs.find((item) => item.id === id);
              return (
                <CloseConfirmBar
                  title={target?.title ?? ""}
                  onSaveClose={() => saveOfficeTab(id)}
                  onDiscard={() => closeOfficeNow(id)}
                  onCancel={() => patch({ closeConfirm: null })}
                />
              );
            }}
          </If>
          <OfficeDetailBar tab={tab} />
          <Each of={tab() ? [tab()!] : []} key={(current) => current.id}>
            {(current) => (
              <View class="flex-1 min-h-0 w-full flex-row">
                <OfficeBody tabId={current().id} />
              </View>
            )}
          </Each>
          <OfficeStatusBar tab={tab} />
        </>
      </If>
    </View>
  );
}

function OfficeDetailBar(props: { tab: () => OfficeTab | undefined }) {
  const detail = () => {
    const current = props.tab();
    if (!current) return "";
    const data = current.data;
    if (data.kind === "word") {
      return `${data.paragraphs.length} ${t("段落")}`;
    }
    if (data.kind === "workbook") {
      const sheet = data.sheets[current.sheetIndex];
      return `${data.sheets.length} ${t("工作表")} · ${sheet?.totalRows ?? 0} ${t("行")} × ${sheet?.totalCols ?? 0} ${t("列")}${data.truncated ? ` · ${pick("已截断", "truncated")}` : ""}`;
    }
    if (data.kind === "slides") {
      return `${data.slides.length} ${t("幻灯片")}${data.truncated ? ` · ${pick("已截断", "truncated")}` : ""}`;
    }
    return t("只读");
  };
  return (
    <View
      class="h-7 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-muted"
      testID="office-detail"
    >
      <Icon name={props.tab()?.editable ? "file-code" : "lock"} size={12} color="muted-foreground" />
      <Text class="flex-1 min-w-0 text-[11px] font-mono text-muted-foreground truncate">
        {detail()}
      </Text>
      <Text class="text-[11px] text-muted-foreground">
        {props.tab()?.editable ? pick("可编辑", "Editable") : t("只读")}
      </Text>
    </View>
  );
}

function OfficeEmptyState() {
  return (
    <>
      <View class="flex-1 min-h-0 w-full items-center justify-center p-6">
        <View class="flex-col items-center justify-center gap-2">
          <Icon name="file-text" size={40} />
          <Text class="text-[15px] font-medium text-foreground">{t("打开 Office 文件")}</Text>
          <Text class="text-[12px] text-muted-foreground">
            {t("支持 docx / xlsx / pptx 等文档，可编辑段落与单元格并导出")}
          </Text>
          <Btn variant="primary" onPress={() => void openOfficeDialog()} testID="office-open">
            <Icon name="folder-open" size={14} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">{t("打开文件")}</Text>
          </Btn>
        </View>
      </View>
      <StatusBar left={t("未打开文档")} right="NSH 0.11 · calamine / OOXML" />
    </>
  );
}

function OfficeToolbar(props: { tab: () => OfficeTab | undefined }) {
  return (
    <WorkspaceToolbar>
      <ActionButton label={t("打开")} icon="folder-open" onPress={() => void openOfficeDialog()} />
      <ActionButton
        label={t("保存")}
        icon="save"
        onPress={() => {
          const current = props.tab();
          if (current) saveOfficeTab(current.id);
        }}
        testID="office-save"
      />
      <ActionButton
        label={t("另存为")}
        onPress={() => {
          const current = props.tab();
          if (current) void saveOfficeAs(current.id);
        }}
      />
      <ActionButton
        label={t("复制文本")}
        icon="copy"
        onPress={() => {
          const current = props.tab();
          if (current) void copyOfficeText(current.id);
        }}
      />
      <ActionButton
        label={t("导出文本")}
        onPress={() => {
          const current = props.tab();
          if (current) void exportOfficeText(current.id);
        }}
      />
      <If when={props.tab()?.data.kind === "workbook"}>
        <ActionButton
          label={t("导出当前表 CSV")}
          onPress={() => {
            const current = props.tab();
            if (current) void exportSheetCsv(current.id);
          }}
        />
      </If>
      <If when={props.tab()?.data.kind === "word" && props.tab()?.layout?.word !== null && props.tab()?.layout?.word !== undefined}>
        <ActionButton
          label={pick("版式", "Layout")}
          active={props.tab()?.viewMode === "layout"}
          onPress={() => {
            const current = props.tab();
            if (current) setOfficeViewMode(current.id, "layout");
          }}
          testID="office-view-layout"
        />
        <ActionButton
          label={pick("段落", "Paragraphs")}
          active={props.tab()?.viewMode === "edit"}
          onPress={() => {
            const current = props.tab();
            if (current) setOfficeViewMode(current.id, "edit");
          }}
          testID="office-view-edit"
        />
      </If>
      <View class="flex-1" />
      <Text class="text-[12px] font-mono text-muted-foreground">
        {`${formatLabel(props.tab()?.format ?? "legacy")} · .${props.tab()?.extension ?? ""}`}
      </Text>
    </WorkspaceToolbar>
  );
}

function OfficeBody(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  return (
    <If
      when={tab()?.data.kind === "word"}
      else={
        <If
          when={tab()?.data.kind === "workbook"}
          else={
            <If
              when={tab()?.data.kind === "slides"}
              else={<OfficeTextView tabId={props.tabId} />}
            >
              <OfficeSlidesView tabId={props.tabId} />
            </If>
          }
        >
          <SearchAnchor
            anchor="office_editor:sheet"
            class="flex-1 min-h-0 w-full flex-col"
          >
            <OfficeWorkbookView tabId={props.tabId} />
          </SearchAnchor>
        </If>
      }
    >
      <SearchAnchor
        anchor="office_editor:word"
        class="flex-1 min-h-0 w-full flex-col"
      >
        <OfficeWordView tabId={props.tabId} />
      </SearchAnchor>
    </If>
  );
}

function cssHex(value: string | null | undefined): string | undefined {
  if (!value) return undefined;
  const trimmed = value.trim();
  if (trimmed.startsWith("#")) return trimmed;
  return /^[0-9a-fA-F]{6}$/.test(trimmed) ? `#${trimmed}` : undefined;
}

function WordRunView(props: {
  run: OfficeRunLayout;
  images: OfficeWordLayout["images"];
  headingSize: number | null;
}) {
  const run = props.run;
  if (run.image) {
    const image = props.images[run.image];
    if (image) {
      const width = Math.max(32, Math.min(480, Math.round((run.imageWidthPt ?? 180) * 1.333)));
      const ratio =
        run.imageWidthPt && run.imageHeightPt && run.imageWidthPt > 0
          ? run.imageHeightPt / run.imageWidthPt
          : 0.6;
      const height = Math.max(24, Math.round(width * ratio));
      return <Image src={image.dataUri} style={{ width, height, marginRight: 4 }} />;
    }
    return <Text class="text-[12px] text-muted-foreground">{`[${run.text || "image"}]`}</Text>;
  }
  const size = run.sizeHalfPoints
    ? Math.max(9, Math.min(40, run.sizeHalfPoints / 2))
    : (props.headingSize ?? 12);
  const classes = [
    "text-foreground",
    run.bold ? "font-semibold" : "",
    run.italic ? "italic" : "",
    run.underline ? "underline" : "",
    run.strike ? "line-through" : "",
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <Text
      class={classes}
      style={{
        fontSize: size,
        lineHeight: size + 6,
        ...(run.color ? { color: cssHex(run.color) } : {}),
        ...(run.highlight ? { backgroundColor: cssHex(run.highlight) } : {}),
      }}
    >
      {run.text}
    </Text>
  );
}

function WordParagraphLayoutView(props: {
  paragraph: OfficeParagraphLayout;
  images: OfficeWordLayout["images"];
  testID?: string;
}) {
  const paragraph = props.paragraph;
  const headingSize = paragraph.level > 0 ? Math.max(14, 26 - (paragraph.level - 1) * 2) : null;
  const alignClass =
    paragraph.align === "center"
      ? "justify-center text-center"
      : paragraph.align === "right"
        ? "justify-end text-right"
        : paragraph.align === "justify"
          ? "text-justify"
          : "";
  const marginTop = Math.min(36, paragraph.spaceBeforeTwips / 15);
  const marginBottom = Math.min(36, paragraph.spaceAfterTwips / 15);
  const paddingLeft = Math.min(96, paragraph.indentLeftTwips / 15) + (paragraph.list ? 14 : 0);
  return (
    <View
      class={`w-full flex-row flex-wrap items-center gap-x-[2px] ${alignClass}`}
      style={{ marginTop, marginBottom, paddingLeft }}
      role={paragraph.level > 0 ? "header" : undefined}
      accessibilityLabel={paragraph.runs.map((run) => run.text).join("").slice(0, 120)}
      testID={props.testID}
    >
      <If when={paragraph.list}>
        <Text class="text-[12px] text-muted-foreground mr-1">•</Text>
      </If>
      <Each
        of={paragraph.runs.map((run, index) => ({ key: `${index}`, run }))}
        key={(item) => item.key}
      >
        {(item) => (
          <WordRunView run={item().run} images={props.images} headingSize={headingSize} />
        )}
      </Each>
    </View>
  );
}

export interface WordTableRenderCell {
  col: number;
  colSpan: number;
  rowSpan: number;
  cell: OfficeTableCellLayout;
}

/**
 * Word 表格纵向合并（`vMerge`）与列宽展开：restart 单元格累加后续 continue 行的 rowSpan，
 * continue 单元格隐藏，返回每行可见单元格与按 `tblGrid` 权重列宽。
 */
let wordTableGridCache: {
  rows: OfficeTableCellLayout[][];
  colWidths?: number[];
  value: { cols: number; weights: number[]; rows: WordTableRenderCell[][] };
} | null = null;

export function wordTableGrid(
  rows: OfficeTableCellLayout[][],
  colWidths?: number[],
): { cols: number; weights: number[]; rows: WordTableRenderCell[][] } {
  if (wordTableGridCache && wordTableGridCache.rows === rows && wordTableGridCache.colWidths === colWidths) {
    return wordTableGridCache.value;
  }
  let cols = 1;
  for (const row of rows) {
    cols = Math.max(cols, row.reduce((sum, cell) => sum + Math.max(1, cell.span), 0));
  }
  const grid: Array<Array<WordTableRenderCell | null>> = rows.map(() =>
    Array<WordTableRenderCell | null>(cols).fill(null),
  );
  const active = new Map<number, WordTableRenderCell>();
  for (let rowIndex = 0; rowIndex < rows.length; rowIndex += 1) {
    let col = 0;
    for (const cell of rows[rowIndex]) {
      const span = Math.max(1, cell.span);
      if (cell.vMerge === "continue") {
        const origin = active.get(col);
        if (origin) {
          origin.rowSpan += 1;
          for (let index = col; index < col + span; index += 1) active.set(index, origin);
          col += span;
          continue;
        }
      }
      const entry: WordTableRenderCell = { col, colSpan: span, rowSpan: 1, cell };
      grid[rowIndex][col] = entry;
      for (let index = col; index < Math.min(cols, col + span); index += 1) {
        if (cell.vMerge === "restart") active.set(index, entry);
        else active.delete(index);
      }
      col += span;
    }
    for (let index = col; index < cols; index += 1) active.delete(index);
  }
  const weights = Array.from({ length: cols }, (_, index) => {
    const width = colWidths?.[index] ?? 0;
    return width > 0 ? width : 0;
  });
  for (let index = 0; index < cols; index += 1) {
    if (weights[index] === 0) weights[index] = 1;
  }
  const value = {
    cols,
    weights,
    rows: grid.map((row) => row.filter((item): item is WordTableRenderCell => item !== null)),
  };
  wordTableGridCache = { rows, colWidths, value };
  return value;
}

function WordTableLayoutView(props: {
  rows: OfficeTableCellLayout[][];
  colWidths?: number[];
  images: OfficeWordLayout["images"];
}) {
  const grid = () => wordTableGrid(props.rows, props.colWidths);
  const cellWeight = (cell: WordTableRenderCell): number => {
    const weights = grid().weights;
    let total = 0;
    for (let index = cell.col; index < cell.col + cell.colSpan; index += 1) {
      total += weights[index] ?? 1;
    }
    return Math.max(1, total);
  };
  return (
    <View class="w-full flex-col border-l border-t border-border" testID="office-layout-table">
      <Each
        of={grid().rows.map((row, index) => ({ key: String(index), row, index }))}
        key={(item) => item.key}
      >
        {(rowItem) => (
          <View class="w-full flex-row">
            <Each
              of={rowItem().row.map((cell) => ({ key: `${cell.col}`, cell }))}
              key={(item) => item.key}
            >
              {(cellItem) => (
                <View
                  class="min-w-0 border-r border-b border-border p-1.5 flex-col gap-1"
                  style={{
                    flexGrow: cellWeight(cellItem().cell),
                    flexBasis: 0,
                    backgroundColor: cssHex(cellItem().cell.cell.shading),
                  }}
                  testID={`office-layout-cell-${rowItem().index}-${cellItem().cell.col}`}
                >
                  <Each
                    of={cellItem().cell.cell.paragraphs.map((paragraph, index) => ({
                      key: String(index),
                      paragraph,
                    }))}
                    key={(item) => item.key}
                  >
                    {(paragraphItem) => (
                      <WordParagraphLayoutView
                        paragraph={paragraphItem().paragraph}
                        images={props.images}
                      />
                    )}
                  </Each>
                </View>
              )}
            </Each>
          </View>
        )}
      </Each>
    </View>
  );
}

function WordLayoutView(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  const wordLayout = () => tab()?.layout?.word ?? null;
  const blocks = () => wordLayout()?.blocks ?? [];
  return (
    <Scroll class="flex-1 min-h-0" wheelMomentum>
      <View
        class="w-full flex-col gap-1 p-5"
        role="region"
        accessibilityLabel={pick("Word 文档版式", "Word document layout")}
        testID="office-word-layout"
      >
        <If when={wordLayout()?.truncated}>
          <Text class="text-[12px] text-muted-foreground">
            {pick("版式内容超过上限，仅显示前部分。", "Layout truncated.")}
          </Text>
        </If>
        <Each
          of={blocks().map((block, index) => ({ key: `${index}`, block, index }))}
          key={(item) => item.key}
        >
          {(item) => {
            const block = item().block;
            return block.kind === "paragraph" ? (
              <WordParagraphLayoutView
                paragraph={block}
                images={wordLayout()?.images ?? {}}
                testID={`office-layout-paragraph-${item().index}`}
              />
            ) : (
              <WordTableLayoutView
                rows={block.rows}
                colWidths={block.colWidths}
                images={wordLayout()?.images ?? {}}
              />
            );
          }}
        </Each>
      </View>
    </Scroll>
  );
}

function OfficeWordView(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  const showLayout = () =>
    tab()?.viewMode === "layout" &&
    tab()?.layout?.word !== null &&
    tab()?.layout?.word !== undefined;
  return (
    <If when={showLayout()} else={<EditWordParagraphs tabId={props.tabId} />}>
      <WordLayoutView tabId={props.tabId} />
    </If>
  );
}

function EditWordParagraphs(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  const paragraphs = () => {
    const data = tab()?.data;
    return data?.kind === "word"
      ? data.paragraphs.map((text, index) => ({ key: String(index), index, text }))
      : [];
  };
  return (
    <Scroll class="flex-1 min-h-0" wheelMomentum>
      <View class="w-full flex-col gap-1.5 p-3">
        <If when={!tab()?.editable}>
          <Text class="text-[12px] text-muted-foreground">
            {t("当前格式仅支持只读文本；docx / docm 可直接编辑段落并保存。")}
          </Text>
        </If>
        <Each of={paragraphs()} key={(paragraph) => paragraph.key}>
          {(paragraph) => (
            <View class="w-full flex-row items-start gap-2">
              <Text class="w-8 shrink-0 pt-[5px] text-[12px] font-mono text-muted-foreground">
                {String(paragraph().index + 1)}
              </Text>
              <If
                when={tab()?.editable}
                else={
                  <View class="flex-1 min-w-0 pt-[2px]">
                    <Text class="text-[12px] text-foreground">{paragraph().text}</Text>
                  </View>
                }
              >
                <SmallField
                  value={paragraph().text}
                  onChange={(value) => setWordParagraph(props.tabId, paragraph().index, value)}
                  placeholder={t("空段落")}
                  class="flex-1 min-w-0"
                  testID={`office-paragraph-${paragraph().index}`}
                />
              </If>
            </View>
          )}
        </Each>
      </View>
    </Scroll>
  );
}

interface SheetCellEntry {
  key: string;
  row: number;
  col: number;
  rowSpan: number;
  colSpan: number;
  left: number;
  top: number;
  width: number;
  height: number;
  value: string;
}

/** 工作表版式网格：列宽（字符数 → px）、合并单元格（跨列/跨行占位），按可视窗口生成单元格。 */
export function sheetGridLayout(
  sheet: { rows: string[][] } | undefined,
  layout: OfficeSheetLayout | undefined,
  rows: number,
  cols: number,
  scrollTop: number,
  scrollLeft: number,
): {
  widths: number[];
  totalWidth: number;
  cells: SheetCellEntry[];
  rowIndices: number[];
} {
  const widths: number[] = [];
  for (let col = 0; col < cols; col += 1) {
    const raw = layout?.colWidths?.[col];
    const chars = raw && raw > 0 ? raw : 8.43;
    widths.push(Math.max(64, Math.min(320, Math.round(chars * 7 + 16))));
  }
  const offsets: number[] = [];
  let totalWidth = 0;
  for (const width of widths) {
    offsets.push(totalWidth);
    totalWidth += width;
  }
  const merges = (layout?.merges ?? [])
    .filter((merge) => merge.row < rows && merge.col < cols)
    .map((merge) => ({
      row: merge.row,
      col: merge.col,
      rowSpan: Math.max(1, Math.min(merge.rowSpan, rows - merge.row)),
      colSpan: Math.max(1, Math.min(merge.colSpan, cols - merge.col)),
    }))
    .filter((merge) => merge.rowSpan > 1 || merge.colSpan > 1);
  const firstRow = Math.max(
    0,
    Math.min(
      Math.floor(scrollTop / ROW_HEIGHT) - ROW_OVERSCAN,
      Math.max(0, rows - 1),
    ),
  );
  const lastRow = Math.min(
    rows,
    Math.ceil((scrollTop + VIEWPORT_EST_HEIGHT) / ROW_HEIGHT) + ROW_OVERSCAN,
  );
  let firstCol = 0;
  while (
    firstCol < cols - 1 &&
    (offsets[firstCol] ?? 0) + (widths[firstCol] ?? 0) < scrollLeft - 64
  ) {
    firstCol += 1;
  }
  firstCol = Math.max(0, firstCol - COL_OVERSCAN);
  let lastCol = firstCol + 1;
  while (lastCol < cols && (offsets[lastCol] ?? totalWidth) < scrollLeft + VIEWPORT_EST_WIDTH) {
    lastCol += 1;
  }
  lastCol = Math.min(cols, lastCol + COL_OVERSCAN);
  const visibleMerges = merges.filter(
    (merge) =>
      merge.row < lastRow &&
      merge.row + merge.rowSpan > firstRow &&
      merge.col < lastCol &&
      merge.col + merge.colSpan > firstCol,
  );
  const origin = new Map<string, { rowSpan: number; colSpan: number }>();
  const covered = new Set<string>();
  for (const merge of visibleMerges) {
    origin.set(`${merge.row}:${merge.col}`, {
      rowSpan: merge.rowSpan,
      colSpan: merge.colSpan,
    });
    const rowFrom = Math.max(merge.row, firstRow);
    const rowTo = Math.min(merge.row + merge.rowSpan, lastRow);
    const colFrom = Math.max(merge.col, firstCol);
    const colTo = Math.min(merge.col + merge.colSpan, lastCol);
    for (let row = rowFrom; row < rowTo; row += 1) {
      for (let col = colFrom; col < colTo; col += 1) {
        if (row !== merge.row || col !== merge.col) covered.add(`${row}:${col}`);
      }
    }
  }
  const cells: SheetCellEntry[] = [];
  const added = new Set<string>();
  const pushCell = (row: number, col: number): void => {
    const key = `${row}:${col}`;
    if (covered.has(key) || added.has(key)) return;
    added.add(key);
    const span = origin.get(key) ?? { rowSpan: 1, colSpan: 1 };
    const left = offsets[col] ?? 0;
    const right = offsets[col + span.colSpan] ?? totalWidth;
    cells.push({
      key,
      row,
      col,
      rowSpan: span.rowSpan,
      colSpan: span.colSpan,
      left,
      top: row * ROW_HEIGHT,
      width: right - left,
      height: span.rowSpan * ROW_HEIGHT,
      value: layout?.formatted?.[key] ?? sheet?.rows[row]?.[col] ?? "",
    });
  };
  for (const merge of visibleMerges) pushCell(merge.row, merge.col);
  for (let row = firstRow; row < lastRow; row += 1) {
    for (let col = firstCol; col < lastCol; col += 1) {
      pushCell(row, col);
    }
  }
  const rowIndices: number[] = [];
  for (let row = firstRow; row < lastRow; row += 1) rowIndices.push(row);
  return { widths, totalWidth, cells, rowIndices };
}

function OfficeWorkbookView(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  const workbook = () => {
    const data = tab()?.data;
    return data?.kind === "workbook" ? data : undefined;
  };
  const sheets = () => workbook()?.sheets ?? [];
  const sheet = () => sheets()[tab()?.sheetIndex ?? 0];
  const sheetLayout = () => tab()?.layout?.sheets?.[tab()?.sheetIndex ?? 0];
  const scrollTop = signal(0);
  const scrollLeft = signal(0);
  const displayRows = () => Math.min(sheet()?.rows.length ?? 0, DISPLAY_ROWS);
  const displayCols = () => {
    const rows = sheet()?.rows ?? [];
    const maxCols = rows.reduce((max, cells) => Math.max(max, cells.length), 1);
    return Math.min(DISPLAY_COLS, Math.max(1, maxCols));
  };
  const grid = computed(() =>
    sheetGridLayout(sheet(), sheetLayout(), displayRows(), displayCols(), scrollTop(), scrollLeft()),
  );
  const cellValue = (row: number, col: number): string =>
    sheet()?.rows[row]?.[col] ?? "";
  const rowIndices = () => grid().rowIndices;
  const colIndices = () => Array.from({ length: displayCols() }, (_, index) => index);
  const selected = () => tab()?.selectedCell ?? [0, 0];
  const truncatedNote = () => {
    const current = sheet();
    if (!current) return "";
    if (
      current.rows.length > DISPLAY_ROWS ||
      current.totalRows > DISPLAY_ROWS ||
      current.totalCols > DISPLAY_COLS
    ) {
      return `${t("仅显示前")} ${displayRows()} / ${current.totalRows} · ${displayCols()} ${t(
        "列",
      )} / ${current.totalCols}`;
    }
    return "";
  };

  return (
    <View class="flex-1 min-h-0 w-full flex-col">
      <View class="h-[34px] shrink-0 w-full flex-row items-center gap-1 px-2 border-b border-border bg-muted">
        <Each of={sheets().map((sheet, index) => ({ key: `${index}`, index, sheet }))} key={(entry) => entry.key}>
          {(item) => {
            const active = () => (tab()?.sheetIndex ?? 0) === item().index;
            return (
              <Btn
                onPress={() => selectSheet(props.tabId, item().index)}
                testID={`office-sheet-${item().index}`}
                class={`h-[26px] px-2 rounded-[6px] border ${
                  active()
                    ? "border-primary bg-card"
                    : "border-transparent"
                } hover:bg-accent`}
              >
                <Text
                  class={`text-[12px] ${
                    active() ? "text-primary" : "text-muted-foreground"
                  }`}
                >
                  {item().sheet.name}
                </Text>
              </Btn>
            );
          }}
        </Each>
      </View>
      <View class="h-9 shrink-0 w-full flex-row items-center gap-1.5 px-2 border-b border-border">
        <Text class="w-[52px] text-[12px] font-mono text-accent-ink">
          {cellAddress(selected()[0], selected()[1])}
        </Text>
        <SmallField
          value={cellValue(selected()[0], selected()[1])}
          onChange={(value) => setCellValue(props.tabId, selected()[0], selected()[1], value)}
          placeholder={t("单元格内容")}
          class="flex-1"
          testID="office-cell-editor"
        />
      </View>
      <Scroll
        class="flex-1 min-h-0"
        wheelMomentum
        onScroll={(event) => {
          const nextY = Math.max(0, event.offset.y);
          const nextX = Math.max(0, event.offset.x);
          if (Math.abs(nextY - scrollTop()) > 0.5) scrollTop.set(nextY);
          if (Math.abs(nextX - scrollLeft()) > 0.5) scrollLeft.set(nextX);
        }}
      >
        <View class="flex-col" style={{ width: 44 + grid().totalWidth }}>
          <View class="h-6 flex-row border-b border-border">
            <View class="w-11 h-full shrink-0 bg-muted" />
            <Each of={colIndices()} key={(col) => String(col)}>
              {(col) => (
                <View
                  class="h-full shrink-0 items-center justify-center border-r border-border bg-muted"
                  style={{ width: grid().widths[col()] ?? 112 }}
                >
                  <Text class="text-[11px] font-mono text-muted-foreground">
                    {cellAddress(0, col()).replace(/\d+$/, "")}
                  </Text>
                </View>
              )}
            </Each>
          </View>
          <View
            class="relative"
            style={{ width: 44 + grid().totalWidth, height: displayRows() * ROW_HEIGHT }}
            testID="office-sheet-layout"
          >
            <Each of={rowIndices()} key={(row) => String(row)}>
              {(row) => (
                <View
                  class="absolute w-11 items-center justify-center border-b border-r border-border bg-muted"
                  style={{ left: 0, top: row() * ROW_HEIGHT, height: ROW_HEIGHT }}
                >
                  <Text class="text-[11px] font-mono text-muted-foreground">
                    {String(row() + 1)}
                  </Text>
                </View>
              )}
            </Each>
            <Each of={grid().cells} key={(cell) => cell.key}>
              {(cell) => {
                const current = cell();
                const isSelected = () =>
                  selected()[0] === current.row && selected()[1] === current.col;
                return (
                  <View
                    class={`absolute items-center px-1 border-r border-b ${
                      isSelected() ? "border-primary bg-secondary" : "border-border bg-card"
                    }`}
                    style={{
                      left: 44 + current.left,
                      top: current.top,
                      width: current.width,
                      height: current.height,
                    }}
                    onPress={() => selectCell(props.tabId, current.row, current.col)}
                    accessibilityLabel={`${cellAddress(current.row, current.col)} ${cellValue(current.row, current.col)}`}
                    testID={`office-cell-${current.row}-${current.col}`}
                  >
                    <Text class="text-[12px] text-foreground truncate">{current.value}</Text>
                  </View>
                );
              }}
            </Each>
          </View>
        </View>
      </Scroll>
      <If when={truncatedNote() !== ""}>
        <Text class="px-2 py-1 text-[11px] text-muted-foreground">{truncatedNote()}</Text>
      </If>
    </View>
  );
}

function OfficeSlidesView(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  const slides = () => {
    const data = tab()?.data;
    return data?.kind === "slides" ? data : undefined;
  };
  return (
    <Scroll class="flex-1 min-h-0" wheelMomentum>
      <View class="w-full flex-col gap-3 p-3">
        <If when={slides()?.truncated}>
          <Text class="text-[12px] text-muted-foreground">
            {t("幻灯片数量超过上限，仅显示前部分。")}
          </Text>
        </If>
        <Each
          of={(slides()?.slides ?? []).map((slide, index) => ({
            key: `${index}`,
            index,
            title: slide.title,
            lines: slide.lines.map((line, lineIndex) => ({ key: `${lineIndex}`, text: line })),
            images: (slide.images ?? []).map((image, imageIndex) => ({
              key: `${imageIndex}`,
              dataUri: image.dataUri,
              alt: image.alt,
            })),
          }))}
          key={(slide) => slide.key}
        >
          {(slide) => (
            <View class="flex-col gap-1 p-2.5 rounded-[7px] border border-border" testID={`office-slide-${slide().index}`}>
              <Text class="text-[12px] font-medium text-foreground">
                {`${t("幻灯片")} ${slide().index + 1} · ${slide().title}`}
              </Text>
              <Each of={slide().lines} key={(line) => line.key}>
                {(line) => <Text class="text-[12px] text-ink-2">{line().text}</Text>}
              </Each>
              <If when={slide().images.length > 0}>
                <View class="flex-row flex-wrap gap-2 pt-1">
                  <Each of={slide().images} key={(image) => image.key}>
                    {(image) => (
                      <Image
                        src={image().dataUri}
                        style={{ width: 240, height: 135, objectFit: "contain", borderRadius: 4 }}
                      />
                    )}
                  </Each>
                </View>
              </If>
            </View>
          )}
        </Each>
      </View>
    </Scroll>
  );
}

function OfficeTextView(props: { tabId: number }) {
  const tab = () => officeState().tabs.find((item) => item.id === props.tabId);
  const text = () => {
    const data = tab()?.data;
    return data?.kind === "text" ? data.text : "";
  };
  return (
    <Scroll class="flex-1 min-h-0" wheelMomentum>
      <View class="w-full p-3">
        <Text class="text-[12px] text-foreground">{text()}</Text>
      </View>
    </Scroll>
  );
}

function OfficeStatusBar(props: { tab: () => OfficeTab | undefined }) {
  const left = () => {
    const current = props.tab();
    if (!current) return "";
    return `${current.title} · ${formatLabel(current.format)} · ${api.formatBytes(
      current.bytesLen,
    )}${current.modified ? ` · ${t("未保存")}` : ""}`;
  };
  const right = () => {
    const current = props.tab();
    if (!current) return "";
    const data = current.data;
    if (data.kind === "word") return `${data.paragraphs.length} ${t("段落")}`;
    if (data.kind === "workbook") {
      const rows = data.sheets[current.sheetIndex]?.rows.length ?? 0;
      return `${data.sheets.length} ${t("工作表")} · ${rows} ${t("行")}`;
    }
    if (data.kind === "slides") return `${data.slides.length} ${t("幻灯片")}`;
    return t("只读");
  };
  return <StatusBar left={left()} right={right()} />;
}
