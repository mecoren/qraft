//! 文本比较：双输入实时 diff（忽略空白/大小写/换行）、交换、统计与统一补丁复制。

import { Scroll, Text, View, effect, signal } from "nsh";
import {
  DiffView,
  Input,
  ResizablePanel,
  ResizablePanelGroup,
  type DiffViewRef,
} from "nsh/base";

import * as api from "../api";
import { consumeHandoffPayload, handoff } from "../handoff";
import { pick, t } from "../i18n";
import { toast, toastError } from "../state";
import { copyText } from "../tool-session";
import { Btn, Icon } from "../ui";
import { ToolHeader } from "../workspace-chrome";

interface DiffRow {
  kind: "equal" | "delete" | "insert";
  leftNo: number | null;
  rightNo: number | null;
  left: string | null;
  right: string | null;
}

interface CompareExtra {
  rows: DiffRow[];
  identical: boolean;
  stats: { added: number; removed: number; unchanged: number; similarity: number };
  text: string;
}

const leftSig = signal("");
const rightSig = signal("");
const ignoreWsSig = signal(true);
const ignoreCaseSig = signal(false);
const ignoreEolSig = signal(false);
const layoutSig = signal<"split" | "unified">("split");
const foldSig = signal(false);
const diffSig = signal<CompareExtra | null>(null);
const errorSig = signal<string | null>(null);
const seqRef = { value: 0 };

function splitHandoff(text: string): [string, string] {
  if (text.includes("\n---\n")) {
    const [left, ...rest] = text.split("\n---\n");
    return [left ?? "", rest.join("\n---\n")];
  }
  return [text, ""];
}

/** 单侧打开本地文本文件（与 Tauri 文本比较的逐侧打开文件入口一致）。 */
async function openCompareFile(side: "left" | "right"): Promise<void> {
  try {
    const paths = await api.request<string[]>("files.pick", {
      title: pick("打开文件", "Open file"),
      filterName: pick("文本文件", "Text files"),
      extensions: [],
      multiple: false,
    });
    const path = paths[0];
    if (!path) return;
    const file = await api.request<{ content: string }>("files.read_text_encoded", {
      path,
      maxBytes: 2 * 1024 * 1024,
      encoding: "",
    });
    if (side === "left") leftSig.set(file.content);
    else rightSig.set(file.content);
  } catch (error) {
    toastError(error);
  }
}

/** 把统一补丁导出为 .patch / .diff 文件。 */
async function exportComparePatch(): Promise<void> {
  const patch = diffSig()?.text ?? "";
  if (!patch) return;
  try {
    const path = await api.request<string | null>("files.pick_save", {
      title: pick("导出补丁", "Export patch"),
      defaultName: "changes.patch",
      filterName: "Patch",
      extensions: ["patch", "diff"],
    });
    if (!path) return;
    await api.request("files.write_text", { path, content: patch });
    toast("success", pick("已导出补丁", "Patch exported"));
  } catch (error) {
    toastError(error);
  }
}

async function runDiff(): Promise<void> {
  const seq = ++seqRef.value;
  const left = leftSig();
  const right = rightSig();
  if (left === "" && right === "") {
    diffSig.set(null);
    return;
  }
  try {
    const result = await api.request<api.ToolRunResult>("tools.run", {
      id: "text_compare",
      input: `${left}\n---\n${right}`,
      params: {
        ignore_whitespace: ignoreWsSig() ? "true" : "false",
        ignore_case: ignoreCaseSig() ? "true" : "false",
        ignore_eol: ignoreEolSig() ? "true" : "false",
      },
    });
    if (seq !== seqRef.value) return;
    if (result.ok) {
      diffSig.set((result.extra as CompareExtra | null) ?? null);
      errorSig.set(null);
    } else {
      errorSig.set(result.error ?? t("运行失败"));
    }
  } catch (error) {
    if (seq !== seqRef.value) return;
    errorSig.set(error instanceof Error ? error.message : String(error));
  }
}

export function TextCompareView(props: { entry: api.CatalogEntry }) {
  let diffRef!: DiffViewRef;
  effect(() => {
    leftSig();
    rightSig();
    ignoreWsSig();
    ignoreCaseSig();
    ignoreEolSig();
    const timer = setTimeout(() => void runDiff(), 220);
    return () => clearTimeout(timer);
  });
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== "text_compare") return;
    const timer = setTimeout(() => {
      const payload = consumeHandoffPayload("text_compare");
      if (payload === null) return;
      if (payload.side === "left") {
        leftSig.set(payload.text);
      } else if (payload.side === "right") {
        rightSig.set(payload.text);
      } else {
        const [left, right] = splitHandoff(payload.text);
        leftSig.set(left);
        rightSig.set(right);
      }
    }, 0);
    return () => clearTimeout(timer);
  });
  const extra = () => diffSig();
  const stats = () => extra()?.stats;
  const rows = () => extra()?.rows ?? [];
  const diffOld = () => {
    const text = leftSig();
    return ignoreEolSig() ? text.replace(/\r\n/g, "\n").replace(/\r/g, "\n") : text;
  };
  const diffNew = () => {
    const text = rightSig();
    return ignoreEolSig() ? text.replace(/\r\n/g, "\n").replace(/\r/g, "\n") : text;
  };
  const toggle = (
    label: string,
    active: boolean,
    onPress: () => void,
    testID: string,
  ) => (
    <Btn
      onPress={onPress}
      testID={testID}
      classList={{ "border-primary bg-sidebar-accent": active }}
      class="h-6 px-2 rounded-[6px] border border-border"
    >
      <Text class={`text-[11px] ${active ? "font-medium text-foreground" : "text-muted-foreground"}`}>
        {label}
      </Text>
    </Btn>
  );
  const inputPanel = (side: "left" | "right") => {
    const value = () => (side === "left" ? leftSig() : rightSig());
    const setValue = (next: string) => (side === "left" ? leftSig.set(next) : rightSig.set(next));
    return (
      <View class={`flex-1 min-h-0 min-w-0 flex-col ${side === "left" ? "border-b border-border" : ""}`}>
        <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
          <Text class="flex-1 text-[12px] font-medium text-foreground">
            {side === "left" ? pick("原始文本 A", "Original A") : pick("修改文本 B", "Modified B")}
          </Text>
          <Btn
            variant="action"
            onPress={() => void openCompareFile(side)}
            class="h-[22px] px-1.5"
            testID={`compare-open-${side}`}
          >
            <Icon name="folder-open" size={12} />
            <Text class="text-[11px] text-muted-foreground">{pick("打开", "Open")}</Text>
          </Btn>
          <Btn
            variant="action"
            onPress={() => setValue("")}
            class="h-[22px] px-1.5"
            testID={`compare-clear-${side}`}
          >
            <Text class="text-[11px] text-muted-foreground">{t("清空")}</Text>
          </Btn>
        </View>
        <View class="flex-1 min-h-0 w-full p-1.5">
          <Input
            multiline
            value={value()}
            onChange={({ value: next }) => setValue(next)}
            placeholder={t("在这里输入或粘贴内容…")}
            testID={`compare-input-${side}`}
            class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
          />
        </View>
      </View>
    );
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="h-10 shrink-0 w-full flex-row items-center gap-1.5 px-3 border-b border-border">
        {toggle(pick("忽略空白", "Ignore whitespace"), ignoreWsSig(), () => ignoreWsSig.set(!ignoreWsSig()), "compare-opt-ws")}
        {toggle(pick("忽略大小写", "Ignore case"), ignoreCaseSig(), () => ignoreCaseSig.set(!ignoreCaseSig()), "compare-opt-case")}
        {toggle(pick("忽略换行符", "Ignore EOL"), ignoreEolSig(), () => ignoreEolSig.set(!ignoreEolSig()), "compare-opt-eol")}
        <Btn
          onPress={() => {
            const left = leftSig();
            leftSig.set(rightSig());
            rightSig.set(left);
          }}
          class="h-6 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="compare-swap"
        >
          <Icon name="arrow-left-right" size={12} />
          <Text class="text-[11px] text-foreground">{pick("交换", "Swap")}</Text>
        </Btn>
        <View class="flex-1" />
        <If when={!ignoreCaseSig()}>
          {toggle(
            pick("并排", "Split"),
            layoutSig() === "split",
            () => layoutSig.set("split"),
            "compare-layout-split",
          )}
          {toggle(
            pick("统一", "Unified"),
            layoutSig() === "unified",
            () => layoutSig.set("unified"),
            "compare-layout-unified",
          )}
          {toggle(
            pick("折叠未变", "Fold unchanged"),
            foldSig(),
            () => foldSig.set(!foldSig()),
            "compare-fold",
          )}
          <Btn
            onPress={() => void diffRef.previousHunk()}
            class="h-6 px-2 rounded-[6px] border border-border hover:bg-accent"
            testID="compare-prev-hunk"
            accessibilityLabel={pick("上一个差异", "Previous change")}
          >
            <Icon name="arrow-up" size={11} />
          </Btn>
          <Btn
            onPress={() => void diffRef.nextHunk()}
            class="h-6 px-2 rounded-[6px] border border-border hover:bg-accent"
            testID="compare-next-hunk"
            accessibilityLabel={pick("下一个差异", "Next change")}
          >
            <Icon name="arrow-down" size={11} />
          </Btn>
        </If>
        <If when={stats() !== undefined}>
          <Text class="text-[11px] font-mono text-muted-foreground" testID="compare-stats">
            {`+${stats()?.added ?? 0} -${stats()?.removed ?? 0} · ${stats()?.similarity ?? 0}%`}
          </Text>
        </If>
        <Btn
          variant="action"
          onPress={() => void copyText(extra()?.text ?? "")}
          class="h-[22px] px-1.5"
          testID="compare-copy"
        >
          <Icon name="copy" size={12} />
          <Text class="text-[11px] text-muted-foreground">{pick("复制补丁", "Copy patch")}</Text>
        </Btn>
        <Btn
          variant="action"
          onPress={() => void exportComparePatch()}
          class="h-[22px] px-1.5"
          testID="compare-export-patch"
        >
          <Icon name="save" size={12} />
          <Text class="text-[11px] text-muted-foreground">{pick("导出补丁", "Export patch")}</Text>
        </Btn>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          {inputPanel("left")}
          {inputPanel("right")}
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
            <Text class="flex-1 text-[12px] font-medium text-foreground">
              {pick("差异结果", "Diff")}
            </Text>
            <Text class="text-[11px] text-muted-foreground">
              {extra()?.identical ? pick("两侧相同", "Identical") : ""}
            </Text>
          </View>
          <If when={errorSig() !== null}>
            <Text class="text-[12px] text-destructive px-2 py-1">{errorSig() ?? ""}</Text>
          </If>
          <If when={ignoreCaseSig()}>
            <Scroll class="flex-1 min-h-0 w-full" testID="compare-rows">
              <View class="w-full flex-col py-1">
                <Each of={rows()} key={(row, index) => `${index}-${row.kind}-${row.leftNo ?? 0}-${row.rightNo ?? 0}`}>
                  {(row) => {
                    const current = row();
                    const bg =
                      current.kind === "delete"
                        ? "bg-destructive/10"
                        : current.kind === "insert"
                          ? "bg-success/10"
                          : "";
                    const sign = current.kind === "delete" ? "-" : current.kind === "insert" ? "+" : " ";
                    const lineNo =
                      current.kind === "delete"
                        ? String(current.leftNo ?? "")
                        : String(current.rightNo ?? current.leftNo ?? "");
                    return (
                      <View class={`w-full flex-row items-start gap-2 px-2 ${bg}`}>
                        <Text class="w-[34px] shrink-0 text-right text-[11px] font-mono text-ink-3">
                          {lineNo}
                        </Text>
                        <Text class="w-[10px] shrink-0 text-[11px] font-mono text-muted-foreground">
                          {sign}
                        </Text>
                        <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">
                          {current.kind === "delete" ? current.left ?? "" : current.right ?? current.left ?? ""}
                        </Text>
                      </View>
                    );
                  }}
                </Each>
              </View>
            </Scroll>
          </If>
          <If when={!ignoreCaseSig()}>
            <View class="flex-1 min-h-0 w-full" testID="compare-diffview">
              <DiffView
                ref={diffRef}
                oldValue={diffOld()}
                newValue={diffNew()}
                ignoreWhitespace={ignoreWsSig()}
                layout={layoutSig()}
                language="plaintext"
                fontSize={12}
                lineHeight={18}
                expandAll={!foldSig()}
                contextLines={foldSig() ? 3 : undefined}
                onChange={({ change }) => {
                  leftSig.set(change.oldValue);
                  rightSig.set(change.newValue);
                }}
                renderHunkActions={(hunk) => (
                  <View class="flex-row items-center gap-1">
                    <Btn
                      variant="action"
                      onPress={() => diffRef.revertHunk(hunk.index)}
                      class="h-[22px] px-1.5"
                      testID={`compare-use-left-${hunk.index}`}
                      accessibilityLabel={pick("用左侧替换右侧", "Use left for right")}
                    >
                      <Text class="text-[11px] text-muted-foreground">
                        {pick("← 用左侧", "← Use left")}
                      </Text>
                    </Btn>
                    <Btn
                      variant="action"
                      onPress={() => diffRef.acceptHunk(hunk.index)}
                      class="h-[22px] px-1.5"
                      testID={`compare-use-right-${hunk.index}`}
                      accessibilityLabel={pick("用右侧替换左侧", "Use right for left")}
                    >
                      <Text class="text-[11px] text-muted-foreground">
                        {pick("用右侧 →", "Use right →")}
                      </Text>
                    </Btn>
                  </View>
                )}
                class="flex-1 min-h-0 w-full"
              />
            </View>
          </If>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}
