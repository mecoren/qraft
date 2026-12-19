//! 扩展页与历史页：内置工具分类摘要 + 最近执行记录。

import { Scroll, Text, View, effect, signal } from "nsh";

import * as api from "./api";
import {
  byCategory,
  categories,
  displayCategoryLabel,
  displayName,
  find,
  tools,
} from "./catalog";
import { pick, t, tFmt } from "./i18n";
import { clearHistory, openTool, shell, toastError } from "./state";
import { Btn, EmptyState, Icon } from "./ui";

export function ExtensionsPage() {
  return (
    <View class="flex-1 min-h-0 w-full items-center" testID="extensions-page">
      <Scroll class="flex-1 min-h-0">
        <View class="w-full max-w-3xl flex-col gap-4 p-4">
          <View class="flex-row items-center gap-3">
            <View class="size-10 items-center justify-center rounded-[14px] border border-border bg-card">
              <Icon name="puzzle" size={20} color="foreground" />
            </View>
            <View class="flex-col gap-0.5">
              <Text class="text-[26px] font-medium text-foreground">
                {t("extensions.title")}
              </Text>
              <Text class="text-[12px] text-muted-foreground">
                {t("extensions.subtitle")}
              </Text>
            </View>
          </View>
          <View class="flex-col gap-2 p-4 rounded-[14px] border border-border bg-card">
            <Text class="text-[14px] font-semibold text-foreground">
              {t("extensions.builtin_title")}
            </Text>
            <Text class="text-[12px] text-muted-foreground">
              {tFmt("extensions.builtin_summary", [String(tools().length)])}
            </Text>
            <View class="flex-col">
              <Each of={categories()} key={(category) => category.id}>
                {(category) => {
                  const info = category();
                  const count = () => byCategory(info.id).length;
                  return (
                    <If when={count() > 0}>
                      <View class="flex-row items-center gap-3 py-2.5 px-3 border-b border-border">
                        <Icon name={info.icon} size={16} />
                        <Text class="flex-1 text-[12px] text-foreground">
                          {displayCategoryLabel(info)}
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">
                          {tFmt("extensions.group_count", [String(count())])}
                        </Text>
                      </View>
                    </If>
                  );
                }}
              </Each>
            </View>
          </View>
          <View class="flex-col gap-1.5 p-4 rounded-[14px] border border-border">
            <Text class="text-[14px] font-semibold text-foreground">
              {t("extensions.thirdparty_title")}
            </Text>
            <Text class="text-[12px] text-muted-foreground">
              {t("extensions.thirdparty_desc")}
            </Text>
          </View>
        </View>
      </Scroll>
    </View>
  );
}

type HistoryRowWithKey = api.HistoryRow & { _key: string };

const historyRows = signal<HistoryRowWithKey[]>([]);
const confirmingClear = signal(false);
let historyLoadedKey = "";

/** 按当前 historyTick / 最大历史数拉取最近历史（幂等；同一 key 不重复请求）。 */
async function loadHistory(tick: number, maxHistory: number): Promise<void> {
  const limit = Math.max(1, Math.min(500, maxHistory || 200));
  const key = `${tick}:${limit}`;
  if (historyLoadedKey === key) return;
  historyLoadedKey = key;
  try {
    const rows = await api.request<api.HistoryRow[]>("shell.history", { limit });
    historyRows.set(
      rows.map((row, index) => ({
        ...row,
        _key: `${index}-${row.timestamp ?? 0}-${row.tool_id ?? ""}`,
      })),
    );
  } catch (error) {
    historyRows.set([]);
    historyLoadedKey = "";
    toastError(error);
  }
}

function formatHistoryTime(timestampMs: number): string {
  if (!timestampMs) return "-";
  const date = new Date(timestampMs);
  if (Number.isNaN(date.getTime())) return String(timestampMs);
  const diffMs = Date.now() - timestampMs;
  if (diffMs >= 0 && diffMs < 60_000) return pick("刚刚", "just now");
  if (diffMs >= 60_000 && diffMs < 3_600_000) {
    const minutes = Math.floor(diffMs / 60_000);
    return pick(`${minutes} 分钟前`, `${minutes} min ago`);
  }
  if (diffMs >= 3_600_000 && diffMs < 86_400_000) {
    const hours = Math.floor(diffMs / 3_600_000);
    return pick(`${hours} 小时前`, `${hours} h ago`);
  }
  if (diffMs >= 86_400_000 && diffMs < 7 * 86_400_000) {
    const days = Math.floor(diffMs / 86_400_000);
    return pick(`${days} 天前`, `${days} d ago`);
  }
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(
    date.getMinutes(),
  )}`;
}

export function HistoryPage() {
  effect(() => {
    void loadHistory(shell().historyTick, shell().maxHistory);
  });
  const rows = () => historyRows();
  const doClear = () => {
    void clearHistory().then((ok) => {
      if (ok) {
        historyRows.set([]);
        historyLoadedKey = "";
      }
      confirmingClear.set(false);
    });
  };
  return (
    <View class="flex-1 min-h-0 w-full flex-col" testID="history-page">
      <View class="shrink-0 flex-row items-center gap-2 px-4 py-2 border-b border-border">
        <Text class="flex-1 text-[14px] font-semibold text-foreground">
          {t("chrome.history.title")}
        </Text>
        <If when={rows().length > 0 && !confirmingClear()}>
          <Btn
            variant="ghost"
            onPress={() => {
              if (shell().confirmOnClear) {
                confirmingClear.set(true);
              } else {
                doClear();
              }
            }}
            class="h-7"
            testID="history-clear"
          >
            <Icon name="trash" size={14} />
            <Text class="text-[12px] text-foreground">{t("chrome.history.clear")}</Text>
          </Btn>
        </If>
        <If when={confirmingClear()}>
          <Text class="text-[12px] text-muted-foreground">
            {pick("确认清空全部历史？", "Clear all history?")}
          </Text>
          <Btn variant="danger" onPress={doClear} class="h-7" testID="history-clear-confirm">
            <Text class="text-[12px] text-destructive">{t("chrome.history.clear")}</Text>
          </Btn>
          <Btn variant="ghost" onPress={() => confirmingClear.set(false)} class="h-7" testID="history-clear-cancel">
            <Text class="text-[12px] text-foreground">{t("取消")}</Text>
          </Btn>
        </If>
      </View>
      <If
        when={rows().length > 0}
        else={<EmptyState icon="history" title={t("chrome.history.empty")} />}
      >
        <Scroll class="flex-1 min-h-0">
          <View class="flex-col">
            <Each of={rows()} key={(row) => row._key}>
              {(row) => {
                const entry = () => find(row().tool_id ?? "");
                const name = () => {
                  const found = entry();
                  return found ? displayName(found) : row().tool_id ?? "";
                };
                return (
                  <View
                    class="w-full min-h-14 px-2 py-2 flex-row items-center gap-3 rounded-[7px] hover:bg-accent active:bg-sidebar-accent"
                    onPress={() => {
                      const toolId = row().tool_id;
                      if (toolId) openTool(toolId);
                    }}
                    accessibilityLabel={name()}
                  >
                    <View class="size-7 shrink-0 items-center justify-center rounded-[7px] bg-surface-2">
                      <Icon name={entry()?.icon ?? "file"} size={15} />
                    </View>
                    <View class="flex-1 min-w-0 flex-col gap-0.5">
                      <Text class="text-[15px] font-medium text-foreground truncate">{name()}</Text>
                      <Text class="text-[12px] text-muted-foreground truncate">
                        {(row().input_summary ?? "").replaceAll(String.fromCharCode(10), " ")}
                      </Text>
                    </View>
                    <Text class="text-[12px] font-mono text-muted-foreground">
                      {`${formatHistoryTime(row().timestamp ?? 0)} · ${row().duration_ms ?? 0} ms`}
                    </Text>
                  </View>
                );
              }}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}
