//! 全局浮层：命令面板、全局搜索、更新弹窗；设置 / 关于弹窗在 settings-sections.tsx。

import { Scroll, Text, View, colorScheme, keymap, openUrl, signal, windowSize, type JSX } from "nsh";
import { Button, Dialog } from "nsh/base";

import { displayDescription, displayName } from "./catalog";
import { pick, t, tFmt } from "./i18n";
import { featureResults, type FeatureHit } from "./search";
import { AboutModal, SettingsModal, selectSettingsToolTab } from "./settings-sections";
import {
  checkUpdate,
  closeOverlay,
  installOnlineOnQuit,
  installOnlineUpdate,
  movePaletteCursor,
  moveSearchCursor,
  openOverlay,
  openTool,
  paletteItems,
  pulseSearchAnchor,
  setGlobalQuery,
  setPaletteQuery,
  setSearchMode,
  setSearchReplace,
  setSettingsSection,
  shell,
  showExtensions,
  showHistory,
  showWelcome,
  submitPaletteCursor,
  toast,
  toggleSearchCase,
  toggleSearchRegex,
  toggleSearchWord,
  updateBusy,
  version,
} from "./state";
import { PALETTE_WIDTH, SEARCH_WIDTH, UPDATE_WIDTH } from "./tokens";
import { Btn, DialogFrame, Divider, Icon, SmallField, motionMs } from "./ui";
import {
  EDITOR_SEARCH_BATCH,
  editorSearchRanges,
  replaceInEditorDoc,
  replaceInEditorTabs,
  revealEditorPosition,
  searchEditorGroups,
  selectEditorTab,
  type EditorSearchGroup,
  type EditorSearchOptions,
} from "./workspaces/editor";

export function OverlayLayer() {
  return (
    <If when={shell().overlay !== null}>
      {() => {
        const overlay = () => shell().overlay;
        const label = () => {
          const current = overlay();
          if (current === "palette") return t("命令面板");
          if (current === "search") return t("搜索工具、设置与页面");
          if (current === "settings") return t("设置");
          if (current === "about") return t("关于");
          return t("检查更新");
        };
        // 更新下载/安装中不允许 Esc / 点背景关闭（与 Tauri 一致）。
        const locked = () => overlay() === "update" && updateBusy();
        return (
          <Dialog
            open={overlay() !== null}
            testID={`overlay-dialog-${overlay() ?? "none"}`}
            accessibilityLabel={label()}
            animation="fade"
            closeOnEscape={!locked()}
            closeOnBackdropPress={!locked()}
            onOpenChange={({ open }) => {
              if (!open) closeOverlay();
            }}
            backdropTestID="overlay-scrim"
            backdropStyle={{
              backgroundColor:
                colorScheme() === "dark" ? "rgba(0,0,0,0.45)" : "rgba(0,0,0,0.28)",
            }}
          >
            {/* Modal 独立根布局从左上排布：用满窗居中容器 + box-none 让空白处点击穿透回背景。 */}
            <View
              class="w-full items-center justify-center"
              style={{
                height: windowSize().height,
                pointerEvents: "box-none",
              }}
            >
              <OverlayCard />
            </View>
          </Dialog>
        );
      }}
    </If>
  );
}

function OverlayCard() {
  const overlay = () => shell().overlay;
  return (
    <>
      <If when={overlay() === "palette"}>
        <PaletteModal />
      </If>
      <If when={overlay() === "search"}>
        <SearchModal />
      </If>
      <If when={overlay() === "settings"}>
        <SettingsModal />
      </If>
      <If when={overlay() === "about"}>
        <AboutModal />
      </If>
      <If when={overlay() === "update"}>
        <UpdateModal />
      </If>
    </>
  );
}

/* ------------------------------- 命令面板 ------------------------------- */

function FooterHint(props: { keys: string; label: string; right?: string }) {
  return (
    <View class="h-9 px-3 flex-row items-center gap-2">
      <View class="px-1.5 py-0.5 rounded-[6px] bg-muted">
        <Text class="text-[12px] font-mono text-muted-foreground">{props.keys}</Text>
      </View>
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
      <View class="flex-1" />
      {props.right ? (
        <Text class="text-[12px] text-muted-foreground" testID="palette-count">
          {props.right}
        </Text>
      ) : null}
    </View>
  );
}

function PaletteModal() {
  keymap.bind({
    up: () => movePaletteCursor(-1),
    down: () => movePaletteCursor(1),
  });
  const items = () => paletteItems();
  const cursor = () => shell().paletteCursor;
  const groupTitle = (group?: string) =>
    group === "detect"
      ? pick("剪贴板检测", "Clipboard detected")
      : group === "action"
        ? pick("操作", "Actions")
        : pick("工具", "Tools");
  return (
    <DialogFrame width={PALETTE_WIDTH} label={t("命令面板")}>
      <View class="p-3 shrink-0">
        <SmallField
          value={shell().paletteQuery}
          onChange={setPaletteQuery}
          onSubmit={submitPaletteCursor}
          placeholder={t("搜索工具、设置与页面")}
          accessibilityLabel={t("命令面板")}
          class="w-full h-9"
          testID="palette-input"
        />
      </View>
      <Divider />
      <Scroll class="max-h-[420px]" wheelMomentum>
        <View class="flex-col gap-[2px] py-1" role="listbox" accessibilityLabel={t("命令面板")}>
          <If
            when={items().length > 0}
            else={
              <Text class="text-[12px] text-muted-foreground px-3 py-4">
                {tFmt("chrome.sidebar.search_empty", [shell().paletteQuery])}
              </Text>
            }
          >
            <Each of={items()} key={(item) => item.key}>
              {(item, index) => {
                const current = item();
                const rowIndex = index();
                const showHeader =
                  rowIndex === 0 || items()[rowIndex - 1]?.group !== current.group;
                return (
                  <View class="w-full flex-col">
                    <If when={showHeader}>
                      <Text class="px-3 pt-1.5 pb-1 text-[11px] font-medium text-muted-foreground">
                        {groupTitle(current.group)}
                      </Text>
                    </If>
                    <View
                      class={`w-full px-3 py-1 flex-row items-center gap-2 rounded-[6px] hover:bg-accent transition-colors ${
                        cursor() === rowIndex ? "bg-accent" : ""
                      }`}
                      style={{ minHeight: current.description ? 48 : 36, transitionDuration: motionMs(120) }}
                      role="option"
                      accessibilityState={{ selected: cursor() === rowIndex }}
                      onPress={() => {
                        closeOverlay();
                        current.run();
                      }}
                      accessibilityLabel={current.label}
                      testID={`palette-item-${current.key}`}
                    >
                      <Icon name={current.icon} size={16} />
                      <View class="flex-1 min-w-0 flex-col gap-[1px]">
                        <Text class="text-[15px] text-foreground truncate">
                          {current.label}
                        </Text>
                        {current.description ? (
                          <Text class="text-[12px] text-muted-foreground truncate">
                            {current.description}
                          </Text>
                        ) : null}
                      </View>
                      {current.badge ? (
                        <View class="h-[20px] px-1.5 shrink-0 items-center justify-center rounded-[6px] border border-border">
                          <Text class="text-[11px] text-muted-foreground">{current.badge}</Text>
                        </View>
                      ) : null}
                    </View>
                  </View>
                );
              }}
            </Each>
          </If>
        </View>
      </Scroll>
      <Divider />
      <FooterHint
        keys="Ctrl K"
        label={t("命令面板")}
        right={`${items().length} ${pick("项", "items")}`}
      />
    </DialogFrame>
  );
}

/* ------------------------------- 全局搜索 ------------------------------- */

/** 文本模式每次「加载更多」推进的命中行批次（按文件各自截断）。 */
const searchBatchSig = signal(EDITOR_SEARCH_BATCH);

function currentSearchOptions(): EditorSearchOptions {
  return {
    caseSensitive: shell().searchCase,
    wholeWord: shell().searchWord,
    regex: shell().searchRegex,
  };
}

/** 结果行预览：命中片段以 warning 底色高亮（与搜索/替换共用匹配器）。 */
function highlightedPreview(text: string, query: string): JSX.Element {
  const ranges = editorSearchRanges(text, query, currentSearchOptions());
  const segments: Array<{ text: string; match: boolean }> = [];
  let from = 0;
  for (const range of ranges) {
    if (range.start > from) {
      segments.push({ text: text.slice(from, range.start), match: false });
    }
    segments.push({ text: text.slice(range.start, range.end), match: true });
    from = range.end;
  }
  if (from < text.length) segments.push({ text: text.slice(from), match: false });
  return (
    <View class="flex-row items-center min-w-0 overflow-hidden">
      <If
        when={segments.length > 0}
        else={<Text class="text-[12px] font-mono text-muted-foreground truncate">{text}</Text>}
      >
        <Each
          of={segments}
          key={(seg, index) => `${index}-${seg.match ? "m" : "t"}-${seg.text.length}`}
        >
          {(seg) => {
            const current = seg();
            return (
              <Text
                class={
                  current.match
                    ? "text-[12px] font-mono text-foreground bg-warning/20 rounded-[2px] shrink-0"
                    : "text-[12px] font-mono text-muted-foreground shrink-0"
                }
              >
                {current.text}
              </Text>
            );
          }}
        </Each>
      </If>
    </View>
  );
}

function SearchModal() {
  const hits = () => featureResults(shell().globalQuery);
  const textSearch = () => searchEditorGroups(shell().globalQuery, currentSearchOptions(), searchBatchSig());
  const textFlat = () => textSearch().groups.flatMap((group) => group.matches);
  const total = () => (shell().searchMode === "feature" ? hits().length : textSearch().total);
  const onQuery = (value: string) => {
    setGlobalQuery(value);
    searchBatchSig.set(EDITOR_SEARCH_BATCH);
  };
  const onMode = (mode: "feature" | "text") => {
    setSearchMode(mode);
    searchBatchSig.set(EDITOR_SEARCH_BATCH);
  };
  const onToggleCase = () => {
    toggleSearchCase();
    searchBatchSig.set(EDITOR_SEARCH_BATCH);
  };
  const onToggleWord = () => {
    toggleSearchWord();
    searchBatchSig.set(EDITOR_SEARCH_BATCH);
  };
  const onToggleRegex = () => {
    toggleSearchRegex();
    searchBatchSig.set(EDITOR_SEARCH_BATCH);
  };
  keymap.bind({
    up: () => moveSearchCursor(-1, total()),
    down: () => moveSearchCursor(1, total()),
  });
  const runHit = (hit: FeatureHit) => {
    if (hit.kind === "tool" && hit.toolId) {
      openTool(hit.toolId);
      return;
    }
    if (hit.kind === "tool-section" && hit.toolId) {
      openTool(hit.toolId);
      pulseSearchAnchor(hit.anchor ?? null);
      return;
    }
    if (hit.kind === "setting") {
      if (hit.settingsTab) selectSettingsToolTab(hit.settingsTab);
      setSettingsSection(hit.settingsSection ?? "theme");
      openOverlay("settings");
      pulseSearchAnchor(hit.anchor ?? null);
      return;
    }
    if (hit.kind === "page") {
      if (hit.page === "welcome") showWelcome();
      else if (hit.page === "history") showHistory();
      else if (hit.page === "extensions") showExtensions();
      else if (hit.page === "about") openOverlay("about");
    }
  };
  const jumpToHit = (hit: {
    docId: number;
    line: number;
    col: number;
    preview?: string;
    matchStart?: number;
    matchEnd?: number;
  }) => {
    openTool("text_editor");
    selectEditorTab(hit.docId);
    const start = hit.matchStart ?? Math.max(0, hit.col - 1);
    const ranges = hit.preview
      ? editorSearchRanges(hit.preview, shell().globalQuery, currentSearchOptions())
      : [];
    const range = ranges.find((item) => item.start === start);
    const length = range
      ? range.end - range.start
      : Math.max(0, (hit.matchEnd ?? 0) - (hit.matchStart ?? 0));
    void revealEditorPosition(hit.docId, hit.line, hit.col, length);
  };
  const submit = () => {
    const index = Math.min(shell().searchCursor, Math.max(0, total() - 1));
    if (shell().searchMode === "feature") {
      const hit = hits()[index];
      if (hit) runHit(hit);
    } else {
      const hit = textFlat()[index];
      if (hit) jumpToHit(hit);
    }
  };
  const doReplaceAll = () => {
    const outcome = replaceInEditorTabs(
      shell().globalQuery,
      shell().searchReplace,
      currentSearchOptions(),
    );
    if (outcome.error) return;
    toast("success", t("已替换 {{count}} 处").replace("{{count}}", String(outcome.replaced)));
  };
  const doReplaceFile = (group: EditorSearchGroup) => {
    const outcome = replaceInEditorDoc(
      group.docId,
      shell().globalQuery,
      shell().searchReplace,
      currentSearchOptions(),
    );
    if (outcome.error) return;
    if (outcome.replaced > 0) {
      toast("success", t("已替换 {{count}} 处").replace("{{count}}", String(outcome.replaced)));
    } else {
      toast("info", pick("没有可替换的命中", "No matches to replace"));
    }
  };
  const toggleChip = (props: {
    active: boolean;
    label: string;
    testID: string;
    onPress: () => void;
  }) => {
    return (
      <Btn
        onPress={props.onPress}
        testID={props.testID}
        classList={{
          "bg-card border-card-hover-border": props.active,
          "border-border": !props.active,
        }}
        class="h-7 px-2 rounded-[6px] border"
      >
        <Text
          classList={{
            "font-medium text-foreground": props.active,
            "text-muted-foreground": !props.active,
          }}
          class="text-[12px]"
        >
          {props.label}
        </Text>
      </Btn>
    );
  };
  return (
    <DialogFrame width={SEARCH_WIDTH} label={pick("搜索", "Search")}>
      <View class="p-3 shrink-0 flex-col gap-2">
        <SmallField
          value={shell().globalQuery}
          onChange={onQuery}
          onSubmit={submit}
          placeholder={
            shell().searchMode === "feature"
              ? `${t("chrome.search_dialog.placeholder_global")} · ${t("chrome.search_dialog.mode_feature")}`
              : pick("搜索已打开的编辑器标签…", "Search open editor tabs…")
          }
          accessibilityLabel={t("chrome.search_dialog.aria_global")}
          class="w-full h-9"
          testID="search-input"
        />
        <View class="flex-row items-center flex-wrap gap-2">
          <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
            <Btn
              onPress={() => onMode("feature")}
              testID="search-mode-feature"
              classList={{
                "bg-card border border-card-hover-border": shell().searchMode === "feature",
              }}
              class="h-7 px-2.5 rounded-[6px] border border-transparent"
            >
              <Text
                class={`text-[12px] ${
                  shell().searchMode === "feature"
                    ? "font-medium text-foreground"
                    : "text-muted-foreground"
                }`}
              >
                {pick("功能", "Features")}
              </Text>
            </Btn>
            <Btn
              onPress={() => onMode("text")}
              testID="search-mode-text"
              classList={{
                "bg-card border border-card-hover-border": shell().searchMode === "text",
              }}
              class="h-7 px-2.5 rounded-[6px] border border-transparent"
            >
              <Text
                class={`text-[12px] ${
                  shell().searchMode === "text"
                    ? "font-medium text-foreground"
                    : "text-muted-foreground"
                }`}
              >
                {pick("文本", "Text")}
              </Text>
            </Btn>
          </View>
          <Text class="text-[12px] text-muted-foreground" testID="search-count">
            {shell().searchMode === "feature"
              ? `${total()} ${pick("项结果", "results")}`
              : textSearch().loaded < total()
                ? `${textSearch().loaded} / ${total()} ${pick("处匹配", "matches")}`
                : `${total()} ${pick("处匹配", "matches")}`}
          </Text>
        </View>
        <If when={shell().searchMode === "text"}>
          <View class="flex-col gap-2">
            <View class="flex-row items-center flex-wrap gap-1.5">
              {toggleChip({
                active: shell().searchCase,
                label: pick("区分大小写", "Case sensitive"),
                testID: "search-opt-case",
                onPress: onToggleCase,
              })}
              {toggleChip({
                active: shell().searchWord,
                label: pick("全词匹配", "Whole word"),
                testID: "search-opt-word",
                onPress: onToggleWord,
              })}
              {toggleChip({
                active: shell().searchRegex,
                label: pick("正则表达式", "Regex"),
                testID: "search-opt-regex",
                onPress: onToggleRegex,
              })}
            </View>
            <View class="flex-row items-center gap-2">
              <SmallField
                value={shell().searchReplace}
                onChange={setSearchReplace}
                placeholder={pick("替换为…", "Replace with…")}
                class="flex-1 h-8"
                testID="search-replace"
              />
              <Btn
                onPress={doReplaceAll}
                disabled={shell().globalQuery === ""}
                class="h-8 px-2.5"
                testID="search-replace-all"
              >
                <Text class="text-[12px] text-secondary-foreground">
                  {pick("全部替换", "Replace all")}
                </Text>
              </Btn>
            </View>
            <If when={textSearch().error}>
              <Text class="text-[12px] text-destructive">
                {pick("正则表达式无效", "Invalid regular expression")}
              </Text>
            </If>
          </View>
        </If>
      </View>
      <Divider />
      <Scroll class="max-h-[380px]" wheelMomentum>
        <View class="flex-col gap-[2px] py-1">
          <If when={shell().searchMode === "feature"}>
            <If
              when={hits().length > 0}
              else={
                <Text class="text-[12px] text-muted-foreground px-3 py-5">
                  {t("chrome.search_dialog.no_matches")}
                </Text>
              }
            >
              <Each of={hits()} key={(hit) => hit.key}>
                {(hit, index) => {
                  const current = hit();
                  const rowIndex = index();
                  return (
                    <View
                      class={`w-full min-h-12 px-3 py-1 flex-row items-center gap-2 rounded-[6px] hover:bg-accent transition-colors ${
                        shell().searchCursor === rowIndex ? "bg-accent" : ""
                      }`}
                      style={{ transitionDuration: motionMs(120) }}
                      role="option"
                      accessibilityState={{ selected: shell().searchCursor === rowIndex }}
                      onPress={() => runHit(current)}
                      accessibilityLabel={current.label}
                      testID={`search-hit-${current.key}`}
                    >
                      <Icon name={current.icon} size={16} />
                      <View class="flex-1 min-w-0 flex-col gap-[1px]">
                        <Text class="text-[15px] text-foreground truncate">{current.label}</Text>
                        {current.description ? (
                          <Text class="text-[12px] text-muted-foreground truncate">
                            {current.description}
                          </Text>
                        ) : null}
                      </View>
                      {current.badge ? (
                        <View class="h-[20px] px-1.5 shrink-0 items-center justify-center rounded-[6px] border border-border">
                          <Text class="text-[11px] text-muted-foreground">{current.badge}</Text>
                        </View>
                      ) : null}
                    </View>
                  );
                }}
              </Each>
            </If>
          </If>
          <If when={shell().searchMode === "text"}>
            <If
              when={textSearch().groups.length > 0}
              else={
                <Text class="text-[12px] text-muted-foreground px-3 py-5">
                  {shell().globalQuery === ""
                    ? pick("输入关键字搜索所有打开的编辑器标签", "Type to search all open editor tabs")
                    : t("chrome.search_dialog.no_matches")}
                </Text>
              }
            >
              <Each
                of={textSearch().groups}
                key={(group) => `${group.docId}-${group.matches.length}`}
              >
                {(group) => {
                  const g = group();
                  return (
                    <View class="w-full flex-col" testID="search-text-group">
                      <View class="h-8 w-full flex-row items-center gap-2 px-3 bg-muted">
                        <Icon name="file-text" size={14} color="ink-2" />
                        <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
                          {g.title}
                        </Text>
                        <Btn
                          variant="action"
                          onPress={() => doReplaceFile(g)}
                          disabled={shell().globalQuery === ""}
                          class="h-[22px] px-1.5"
                          testID={`search-replace-file-${g.docId}`}
                          accessibilityLabel={pick("替换该文件", "Replace in this file")}
                        >
                          <Text class="text-[11px] text-muted-foreground">
                            {pick("替换该文件", "Replace file")}
                          </Text>
                        </Btn>
                        <Text
                          class="text-[11px] text-muted-foreground tabular-nums"
                          testID={`search-group-count-${g.docId}`}
                        >
                          {g.truncated ? `${g.matches.length}/${g.count}` : `${g.count}`}
                        </Text>
                      </View>
                      <Each
                        of={g.matches}
                        key={(match) => `${match.docId}-${match.line}-${match.col}`}
                      >
                        {(match) => {
                          const current = match();
                          const flatIndex = () =>
                            textFlat().findIndex(
                              (item) =>
                                item.docId === current.docId &&
                                item.line === current.line &&
                                item.col === current.col,
                            );
                          return (
                            <View
                              class={`w-full min-h-10 px-3 py-1 flex-row items-center gap-2 rounded-[6px] hover:bg-accent transition-colors ${
                                shell().searchCursor === flatIndex() ? "bg-accent" : ""
                              }`}
                              style={{ transitionDuration: motionMs(120) }}
                              role="option"
                              accessibilityState={{ selected: shell().searchCursor === flatIndex() }}
                              onPress={() => jumpToHit(current)}
                              accessibilityLabel={`${current.title} ${current.line}`}
                              testID="search-text-hit"
                            >
                              <Icon name="file-text" size={16} />
                              <View class="flex-1 min-w-0 flex-col gap-[1px]">
                                <Text class="text-[12px] font-mono text-muted-foreground truncate">
                                  {`${current.title} · L${current.line}:${current.col}`}
                                </Text>
                                {highlightedPreview(current.preview, shell().globalQuery)}
                              </View>
                            </View>
                          );
                        }}
                      </Each>
                    </View>
                  );
                }}
              </Each>
              <If when={textSearch().groups.some((group) => group.truncated)}>
                <Btn
                  variant="action"
                  onPress={() => searchBatchSig.set(searchBatchSig() + EDITOR_SEARCH_BATCH)}
                  class="h-8 w-full justify-center"
                  testID="search-load-more"
                >
                  <Text class="text-[12px] text-muted-foreground">
                    {`${pick("命中过多", "Too many hits")} · ${pick("加载更多", "Load more")} ${EDITOR_SEARCH_BATCH}`}
                  </Text>
                </Btn>
              </If>
            </If>
          </If>
        </View>
      </Scroll>
      <Divider />
      <FooterHint keys="Ctrl Shift F" label={t("搜索工具、设置与页面")} />
    </DialogFrame>
  );
}

/* ------------------------------- 更新 ------------------------------- */

function UpdateModal() {
  const status = () => shell().updateStatus;
  const installing = () =>
    status().status === "available" && (status() as UpdateAvailableState).installing;
  return (
    <DialogFrame width={UPDATE_WIDTH} label={t("检查更新")}>
      <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-4 border-b border-border">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">{t("检查更新")}</Text>
        <Btn
          variant="icon"
          onPress={closeOverlay}
          disabled={installing()}
          accessibilityLabel={t("关闭")}
        >
          <Icon name="x" size={16} />
        </Btn>
      </View>
      <View class="w-full flex-col gap-3 p-4">
        <View class="flex-row items-center gap-2">
          <Icon name="refresh" size={20} />
          <View class="flex-col gap-0.5">
            <Text class="text-[15px] font-semibold text-foreground">{t("检查更新")}</Text>
            <Text class="text-[12px] text-muted-foreground">
              {`${t("当前版本")} v${version}`}
            </Text>
          </View>
        </View>
        <If when={status().status === "available"}>
          <UpdateAvailable />
        </If>
        <If when={status().status === "latest"}>
          <View class="flex-row items-center gap-2">
            <Icon name="check" size={16} color="success" />
            <Text class="text-[15px] text-foreground">
              {(status() as { message: string }).message}
            </Text>
          </View>
        </If>
        <If when={status().status === "error"}>
          <View class="flex-row items-center gap-2">
            <Icon name="alert" size={16} color="destructive" />
            <Text class="text-[12px] text-destructive">
              {(status() as { message: string }).message}
            </Text>
          </View>
        </If>
        <If when={status().status === "idle" || status().status === "checking"}>
          <View class="flex-row items-center gap-2">
            <Icon name="loader" size={16} />
            <Text class="text-[15px] text-muted-foreground">{t("正在检查更新…")}</Text>
          </View>
        </If>
        <View class="flex-row items-center gap-2">
          <Btn
            variant="primary"
            onPress={() => void checkUpdate()}
            disabled={updateBusy()}
            testID="update-recheck"
          >
            <Text class="text-[12px] text-primary-foreground">{t("重新检查")}</Text>
          </Btn>
          <Btn onPress={closeOverlay} disabled={installing()}>
            <Text class="text-[12px] text-secondary-foreground">{t("关闭")}</Text>
          </Btn>
          <View class="flex-1" />
          <Text class="text-[12px] text-muted-foreground">{t("仅访问 GitHub Releases latest.json")}</Text>
        </View>
      </View>
    </DialogFrame>
  );
}

interface UpdateAvailableState {
  message: string;
  notes: string;
  online: { version: string; notes: string; canInstall: boolean; url: string } | null;
  installing: boolean;
  progress: number | null;
  installError: string | null;
}

function UpdateAvailable() {
  const state = () => shell().updateStatus as UpdateAvailableState;
  const canInstall = () => state().online?.canInstall === true;
  return (
    <>
      <View class="w-full flex-row items-center gap-2">
        <Icon name="download" size={16} />
        <Text class="flex-1 text-[15px] font-medium text-foreground">{state().message}</Text>
        <Text class="text-[11px] text-muted-foreground" testID="update-install-mode">
          {canInstall()
            ? pick("应用内更新（nsh/updater）", "In-app update (nsh/updater)")
            : pick("手动下载（GitHub Releases）", "Manual download (GitHub Releases)")}
        </Text>
      </View>
      <If when={state().notes.trim() !== ""}>
        <View class="w-full max-h-[180px] p-2 rounded-[14px] border border-border bg-muted">
          <Scroll class="max-h-[164px]" wheelMomentum>
            <Text class="text-[12px] text-foreground">{state().notes}</Text>
          </Scroll>
        </View>
      </If>
      <If when={canInstall()}>
        <View class="w-full flex-row items-center gap-2">
          <Btn
            variant="primary"
            onPress={() => void installOnlineUpdate()}
            disabled={state().installing}
            class="h-7"
            testID="update-install-online"
          >
            <Icon name="download" size={13} color="primary-foreground" />
            <Text class="text-[12px] text-primary-foreground">
              {state().installing
                ? pick("下载中…", "Downloading…")
                : pick("下载并安装", "Download & install")}
            </Text>
          </Btn>
          <Btn
            onPress={() => void installOnlineOnQuit()}
            disabled={state().installing}
            class="h-7"
            testID="update-install-on-quit"
          >
            <Text class="text-[12px] text-secondary-foreground">
              {pick("退出时安装", "Install on quit")}
            </Text>
          </Btn>
          <If when={state().progress !== null}>
            <Text class="text-[12px] font-mono text-muted-foreground" testID="update-progress">
              {`${state().progress ?? 0}%`}
            </Text>
          </If>
        </View>
      </If>
      <If when={state().progress !== null}>
        <View
          class="w-full h-1.5 rounded-full bg-muted overflow-hidden"
          testID="update-progress-bar"
        >
          <View
            class="h-full bg-primary"
            style={{ width: `${Math.max(0, Math.min(100, state().progress ?? 0))}%` }}
          />
        </View>
      </If>
      <If when={state().installError !== null}>
        <Text class="text-[12px] text-destructive" testID="update-install-error">
          {state().installError ?? ""}
        </Text>
      </If>
      <Btn
        onPress={() => void openUrl("https://github.com/mecoren/qraft/releases/latest")}
        class="self-start"
      >
        <Icon name="external-link" size={14} color="foreground" />
        <Text class="text-[12px] text-secondary-foreground">{t("打开发布页")}</Text>
      </Btn>
    </>
  );
}
