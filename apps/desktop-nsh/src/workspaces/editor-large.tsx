//! 大文件流式只读查看器：Rust 行锚点索引 + 行窗口读取 + 虚拟行渲染 +
//! 流式全文搜索（进度 / 取消）与转到行。文件从不整读进内存。

import { Scroll, Text, View, effect, signal, type ScrollRef } from "nsh";
import { Input } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { copyText } from "../tool-session";
import { Btn, Icon, SmallField } from "../ui";

const WINDOW_LINES = 200;
const GUTTER_WIDTH = 56;
const MAX_CONTENT_HEIGHT = 8_000_000;

interface LfCalibration {
  line: number;
  offset: number;
}

interface LfInfo {
  path: string;
  size: number;
  encoding: string;
  eol: string;
  lineCount: number;
  calibration: LfCalibration[];
}

interface LfWindow {
  startLine: number;
  count: number;
  lines: string[];
  nextOffset: number;
  nextLine: number;
  truncated: boolean;
}

interface LfHit {
  line: number;
  preview: string;
}

const lfInfo = signal<LfInfo | null>(null);
const lfWindow = signal<LfWindow | null>(null);
const lfError = signal<string | null>(null);
const lfProgress = signal<{ scanned: number; total: number } | null>(null);
const lfLoadingWindow = signal(false);
const lfScroll = signal({ offsetY: 0, viewportH: 600 });
const lfGoto = signal("");
const lfSelectedLine = signal<number | null>(null);
const lfSelectedText = signal("");
const lfSearchQuery = signal("");
const lfSearchCase = signal(false);
const lfSearchHits = signal<LfHit[]>([]);
const lfSearchTruncated = signal(false);
const lfSearching = signal(false);
const lfSearchProgress = signal<{ scanned: number; total: number } | null>(null);

let lfScanId = "";
let lfLoadedKey = "";
let lfSearchId = "";
let lfPollTimer: ReturnType<typeof setInterval> | null = null;
let lfSearchPoll: ReturnType<typeof setInterval> | null = null;

function errText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function clearPoll(): void {
  if (lfPollTimer) {
    clearInterval(lfPollTimer);
    lfPollTimer = null;
  }
  if (lfSearchPoll) {
    clearInterval(lfSearchPoll);
    lfSearchPoll = null;
  }
}

function anchorForLine(info: LfInfo, targetLine: number): { anchorLine: number; anchorOffset: number } {
  let anchorLine = 1;
  let anchorOffset = info.calibration[0]?.offset ?? 0;
  for (const point of info.calibration) {
    if (point.line <= targetLine) {
      anchorLine = point.line;
      anchorOffset = point.offset;
    } else {
      break;
    }
  }
  return { anchorLine, anchorOffset };
}

async function loadWindow(path: string, info: LfInfo, targetLine: number): Promise<void> {
  const chunkStart = Math.max(1, Math.floor((targetLine - 1) / WINDOW_LINES) * WINDOW_LINES + 1);
  const key = `${path}|${chunkStart}|${info.encoding}`;
  if (lfLoadedKey === key) return;
  const anchor = anchorForLine(info, chunkStart);
  lfLoadingWindow.set(true);
  try {
    const window = await api.request<LfWindow>("large_file.lines", {
      path,
      encoding: info.encoding,
      anchorOffset: anchor.anchorOffset,
      anchorLine: anchor.anchorLine,
      targetLine: chunkStart,
      maxLines: WINDOW_LINES,
    });
    lfLoadedKey = key;
    lfWindow.set(window);
    lfError.set(null);
  } catch (error) {
    lfError.set(errText(error));
  } finally {
    lfLoadingWindow.set(false);
  }
}

async function scanLargeFile(path: string): Promise<void> {
  clearPoll();
  lfScanId = `lf-${Date.now()}-${Math.floor(Math.random() * 1_000_000)}`;
  const scanId = lfScanId;
  lfInfo.set(null);
  lfWindow.set(null);
  lfError.set(null);
  lfLoadedKey = "";
  lfProgress.set({ scanned: 0, total: 0 });
  lfSearchHits.set([]);
  lfSearchTruncated.set(false);
  lfSearching.set(false);
  lfSearchQuery.set("");
  lfSearchCase.set(false);
  lfGoto.set("");
  lfSelectedLine.set(null);
  lfSelectedText.set("");
  lfPollTimer = setInterval(() => {
    void api
      .request<{ scanned: number; total: number } | null>("large_file.progress", { scanId })
      .then((value) => {
        if (value && lfScanId === scanId) lfProgress.set(value);
      })
      .catch(() => {});
  }, 180);
  try {
    const info = await api.request<LfInfo>("large_file.info", { path, scanId });
    if (lfScanId !== scanId) return;
    lfInfo.set(info);
    lfProgress.set(null);
    clearPoll();
    void loadWindow(path, info, 1);
  } catch (error) {
    if (lfScanId !== scanId) return;
    lfProgress.set(null);
    clearPoll();
    const message = errText(error);
    lfError.set(
      message.toLowerCase().includes("cancel")
        ? pick("已取消索引", "Indexing cancelled")
        : message,
    );
  }
}

async function cancelIndex(): Promise<void> {
  if (!lfScanId) return;
  try {
    await api.request("large_file.cancel", { scanId: lfScanId });
  } catch {
    /* 取消失败无副作用 */
  }
}

async function runLargeSearch(path: string): Promise<void> {
  const info = lfInfo();
  if (!info) return;
  const needle = lfSearchQuery().trim();
  if (needle === "") {
    lfSearchHits.set([]);
    lfSearchTruncated.set(false);
    return;
  }
  clearPoll();
  lfSearchId = `lfs-${Date.now()}-${Math.floor(Math.random() * 1_000_000)}`;
  const searchId = lfSearchId;
  lfSearching.set(true);
  lfSearchProgress.set({ scanned: 0, total: info.size });
  lfSearchPoll = setInterval(() => {
    void api
      .request<{ scanned: number; total: number } | null>("large_file.progress", { scanId: searchId })
      .then((value) => {
        if (value && lfSearchId === searchId) lfSearchProgress.set(value);
      })
      .catch(() => {});
  }, 180);
  try {
    const result = await api.request<{ hits: LfHit[]; truncated: boolean }>("large_file.search", {
      path,
      needle,
      caseSensitive: lfSearchCase(),
      maxHits: 100,
      scanId: searchId,
    });
    if (lfSearchId !== searchId) return;
    lfSearchHits.set(result.hits ?? []);
    lfSearchTruncated.set(result.truncated === true);
    lfSearching.set(false);
    lfSearchProgress.set(null);
    clearPoll();
  } catch (error) {
    if (lfSearchId !== searchId) return;
    lfSearching.set(false);
    lfSearchProgress.set(null);
    clearPoll();
    const message = errText(error);
    if (!message.toLowerCase().includes("cancel")) {
      lfError.set(message);
    }
  }
}

function cancelSearch(): void {
  if (!lfSearchId) return;
  void api
    .request("large_file.cancel", { scanId: lfSearchId })
    .catch(() => {});
}

function percentText(scanned: number, total: number): string {
  if (total <= 0) return `${api.formatBytes(scanned)}`;
  return `${api.formatBytes(scanned)} / ${api.formatBytes(total)} · ${Math.min(100, Math.round((scanned / total) * 100))}%`;
}

function LargeFileRows(props: {
  info: () => LfInfo | null;
  rowHeight: number;
  fontSize: number;
  rowsPerUnit: number;
  kickLoad: (line: number) => void;
}) {
  const window = () => lfWindow();
  const firstLine = (unit: number) => unit * props.rowsPerUnit + 1;
  const visibleUnits = () => {
    const info = props.info();
    if (!info) return [];
    const scroll = lfScroll();
    const unitCount = Math.ceil(info.lineCount / props.rowsPerUnit);
    const topUnit = Math.max(0, Math.floor(scroll.offsetY / props.rowHeight));
    const visibleCount = Math.ceil(scroll.viewportH / props.rowHeight) + 2;
    const overscan = 3;
    const start = Math.max(0, topUnit - overscan);
    const end = Math.min(unitCount, topUnit + visibleCount + overscan);
    const loaded = window();
    const out: Array<{
      unit: number;
      line: number;
      lineEnd: number;
      text: string;
      selected: boolean;
    }> = [];
    for (let unit = start; unit < end; unit += 1) {
      const line = firstLine(unit);
      const lineEnd = Math.min(info.lineCount, line + props.rowsPerUnit - 1);
      const text =
        loaded && line >= loaded.startLine && line < loaded.startLine + loaded.count
          ? loaded.lines[line - loaded.startLine] ?? ""
          : "";
      out.push({
        unit,
        line,
        lineEnd,
        text,
        selected: lfSelectedLine() === line,
      });
    }
    return out;
  };
  // 可见区间不在当前行窗口时按需拉取；延迟到 effect 外执行（loadWindow 同步段会写信号）。
  effect(() => {
    const info = props.info();
    if (!info) return;
    const scroll = lfScroll();
    const unit = Math.max(0, Math.floor(scroll.offsetY / props.rowHeight));
    const line = Math.min(info.lineCount, unit * props.rowsPerUnit + 1);
    const timer = setTimeout(() => props.kickLoad(line), 0);
    return () => clearTimeout(timer);
  });
  return (
    <Each of={visibleUnits()} key={(row) => row.unit}>
      {(row) => (
        <View
          class={`flex-row items-start gap-2 px-2 ${
            row().selected ? "bg-sidebar-accent" : ""
          }`}
          style={{ height: props.rowHeight }}
          testID={`editor-large-line-${row().line}`}
          onPress={() => {
            lfSelectedLine.set(row().line);
            lfSelectedText.set(row().text);
          }}
        >
          <Text
            class="shrink-0 text-right text-[11px] font-mono text-muted-foreground"
            style={{ width: GUTTER_WIDTH }}
          >
            {row().line === row().lineEnd ? String(row().line) : `${row().line}–${row().lineEnd}`}
          </Text>
          <Text
            class={`flex-1 min-w-0 font-mono text-foreground ${
              row().text === "" ? "text-muted-foreground" : ""
            }`}
            style={{ fontSize: props.fontSize, lineHeight: props.rowHeight }}
          >
            {row().text}
          </Text>
        </View>
      )}
    </Each>
  );
}

/** 大文件只读视图：元信息 + 虚拟行窗口 + 转到行 + 流式搜索 + 进度/取消。 */
export function LargeFileView(props: { path: string; fontSize: number }) {
  let scrollRef!: ScrollRef;
  const path = () => props.path;
  const info = () => lfInfo();
  const rowHeight = () => Math.max(18, props.fontSize + 7);
  const rowsPerUnit = () => {
    const current = info();
    if (!current) return 1;
    const total = current.lineCount * rowHeight();
    if (total <= MAX_CONTENT_HEIGHT) return 1;
    return Math.max(1, Math.min(64, Math.ceil(total / MAX_CONTENT_HEIGHT)));
  };
  const contentHeight = () => {
    const current = info();
    if (!current) return 0;
    return Math.ceil(current.lineCount / rowsPerUnit()) * rowHeight();
  };
  const jumpToLine = (rawLine: number) => {
    const current = info();
    if (!current) return;
    const line = Math.max(1, Math.min(current.lineCount, Math.floor(rawLine) || 1));
    const unit = Math.floor((line - 1) / rowsPerUnit());
    scrollRef?.scrollTo({ y: unit * rowHeight(), animated: false });
    lfScroll.set({ offsetY: unit * rowHeight(), viewportH: lfScroll().viewportH });
    void loadWindow(path(), current, line);
    lfSelectedLine.set(line);
  };
  effect(() => {
    const currentPath = path();
    if (!currentPath) return;
    // 延迟到 effect 外执行：scanLargeFile 同步段会重置多个信号，避免在 effect 内写信号。
    const timer = setTimeout(() => void scanLargeFile(currentPath), 0);
    return () => {
      clearTimeout(timer);
      clearPoll();
      void cancelIndex();
    };
  });
  return (
    <View class="flex-1 min-h-0 min-w-0 w-full flex-col" testID="editor-large-view">
      <View
        class="shrink-0 w-full flex-row flex-wrap items-center gap-2 px-3 py-1.5 border-b border-border bg-muted"
        testID="editor-large-banner"
      >
        <Text class="text-[11px] font-mono text-muted-foreground" testID="editor-large-info">
          {info()
            ? `${api.formatBytes(info()?.size ?? 0)} · ${info()?.lineCount ?? 0} ${pick("行", "lines")} · ${info()?.encoding ?? ""} · ${(info()?.eol ?? "lf").toUpperCase()}`
            : pick("正在索引大文件…", "Indexing large file…")}
        </Text>
        <View class="flex-1" />
        <SmallField
          value={lfGoto()}
          onChange={lfGoto.set}
          placeholder={pick("行号", "Line")}
          class="w-20"
          testID="editor-large-goto"
        />
        <Btn
          variant="action"
          onPress={() => jumpToLine(Number(lfGoto()) || 1)}
          class="h-7 px-2"
          disabled={info() === null}
          testID="editor-large-goto-go"
        >
          <Text class="text-[12px] text-foreground">{pick("跳转", "Go")}</Text>
        </Btn>
        <Btn
          variant="action"
          onPress={() => {
            const text = lfSelectedText();
            if (!text) return;
            void copyText(text);
          }}
          class="h-7 px-2"
          disabled={lfSelectedLine() === null}
          testID="editor-large-copy"
        >
          <Icon name="copy" size={12} />
          <Text class="text-[12px] text-muted-foreground">{pick("复制行", "Copy line")}</Text>
        </Btn>
      </View>
      <If when={lfProgress() !== null}>
        <View
          class="h-8 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
          testID="editor-large-progress"
        >
          <Icon name="loader" size={12} color="muted-foreground" />
          <Text class="flex-1 text-[12px] text-foreground">
            {pick(
              `正在索引… ${percentText(lfProgress()?.scanned ?? 0, lfProgress()?.total ?? 0)}`,
              `Indexing… ${percentText(lfProgress()?.scanned ?? 0, lfProgress()?.total ?? 0)}`,
            )}
          </Text>
          <Btn variant="action" onPress={() => void cancelIndex()} class="h-7 px-2" testID="editor-large-cancel">
            <Text class="text-[12px] text-destructive">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <If when={lfError() !== null}>
        <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="editor-large-error">
          <Text class="text-[12px] text-destructive">{lfError() ?? ""}</Text>
        </View>
      </If>
      <View class="shrink-0 w-full flex-row items-center gap-2 px-3 py-1.5 border-b border-border">
        <SmallField
          value={lfSearchQuery()}
          onChange={lfSearchQuery.set}
          onSubmit={() => void runLargeSearch(path())}
          placeholder={pick("全文搜索（子串，流式扫描）…", "Search in file (streaming substring)…")}
          class="w-[260px]"
          testID="editor-large-search"
        />
        <Btn
          variant="action"
          onPress={() => void runLargeSearch(path())}
          class="h-7 px-2"
          disabled={info() === null}
          testID="editor-large-search-go"
        >
          <Icon name="search" size={12} />
          <Text class="text-[12px] text-foreground">{pick("搜索", "Search")}</Text>
        </Btn>
        <Btn
          variant="action"
          onPress={() => lfSearchCase.set(!lfSearchCase())}
          classList={{ "border-primary bg-sidebar-accent": lfSearchCase() }}
          class="h-7 px-2 rounded-[6px] border border-border"
          testID="editor-large-search-case"
        >
          <Text class="text-[11px] text-foreground">Aa</Text>
        </Btn>
        <If when={lfSearching()}>
          <Text class="text-[11px] font-mono text-muted-foreground">
            {percentText(lfSearchProgress()?.scanned ?? 0, lfSearchProgress()?.total ?? 0)}
          </Text>
          <Btn variant="action" onPress={cancelSearch} class="h-7 px-2">
            <Text class="text-[12px] text-destructive">{t("取消")}</Text>
          </Btn>
        </If>
        <If when={!lfSearching() && lfSearchHits().length > 0}>
          <Text class="text-[11px] font-mono text-muted-foreground">
            {`${lfSearchHits().length} ${pick("处命中", "hits")}${
              lfSearchTruncated() ? pick("（仅前 100 条）", " (first 100)") : ""
            }`}
          </Text>
        </If>
      </View>
      <If when={lfSearchHits().length > 0}>
        <Scroll class="shrink-0 w-full max-h-[120px] border-b border-border" testID="editor-large-hits" wheelMomentum>
          <View class="w-full flex-col p-1">
            <Each of={lfSearchHits()} key={(hit) => hit.line}>
              {(hit) => (
                <View
                  class="w-full h-6 flex-row items-center gap-2 px-2 rounded-[5px] hover:bg-accent"
                  onPress={() => jumpToLine(hit().line)}
                  testID={`editor-large-hit-${hit().line}`}
                >
                  <Text class="w-[46px] shrink-0 text-right text-[11px] font-mono text-muted-foreground">
                    {String(hit().line)}
                  </Text>
                  <Text class="flex-1 min-w-0 text-[11px] font-mono text-foreground truncate">
                    {hit().preview}
                  </Text>
                </View>
              )}
            </Each>
          </View>
        </Scroll>
      </If>
      <If
        when={info() !== null}
        else={
          <View class="flex-1 min-h-0 w-full items-center justify-center">
            <Text class="text-[12px] text-muted-foreground">
              {lfProgress() !== null
                ? percentText(lfProgress()?.scanned ?? 0, lfProgress()?.total ?? 0)
                : pick("等待索引…", "Waiting for index…")}
            </Text>
          </View>
        }
      >
        <Scroll
          ref={scrollRef}
          class="flex-1 min-h-0 w-full"
          wheelMomentum
          testID="editor-large-scroll"
          onScroll={(event: {
            offset: { x: number; y: number };
            size: { width: number; height: number };
          }) => {
            const current = lfScroll();
            if (
              Math.abs(current.offsetY - event.offset.y) > 0.5 ||
              Math.abs(current.viewportH - event.size.height) > 0.5
            ) {
              lfScroll.set({ offsetY: event.offset.y, viewportH: event.size.height });
            }
          }}
        >
          <View class="w-full" style={{ height: contentHeight() }}>
            <LargeFileRows
              info={info}
              rowHeight={rowHeight()}
              fontSize={props.fontSize}
              rowsPerUnit={rowsPerUnit()}
              kickLoad={(line) => {
                const current = info();
                if (current) void loadWindow(path(), current, line);
              }}
            />
          </View>
        </Scroll>
      </If>
    </View>
  );
}
