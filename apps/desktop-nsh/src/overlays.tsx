//! 全局浮层：命令面板、全局搜索、更新弹窗；设置 / 关于弹窗在 settings-sections.tsx。

import { Scroll, Text, View, colorScheme, keymap, openUrl } from "nsh";
import { Button } from "nsh/base";

import { displayDescription, displayName } from "./catalog";
import { AboutModal, SettingsModal } from "./settings-sections";
import { pick, t, tFmt } from "./i18n";
import {
  checkUpdate,
  closeOverlay,
  movePaletteCursor,
  moveSearchCursor,
  openTool,
  paletteItems,
  searchResults,
  setGlobalQuery,
  setPaletteQuery,
  shell,
  submitPaletteCursor,
  submitSearchCursor,
  version,
} from "./state";
import { PALETTE_WIDTH, SEARCH_WIDTH, UPDATE_WIDTH } from "./tokens";
import { Btn, DialogFrame, Divider, Icon, SmallField } from "./ui";

export function OverlayLayer() {
  return (
    <If when={shell().overlay !== null}>
      <View
        class="absolute inset-0 items-center justify-center"
        style={{
          backgroundColor:
            colorScheme() === "dark" ? "rgba(0,0,0,0.45)" : "rgba(0,0,0,0.28)",
        }}
        testID="overlay-scrim"
      >
        <OverlayCard />
      </View>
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

function FooterHint(props: { keys: string; label: string }) {
  return (
    <View class="h-9 px-3 flex-row items-center gap-2">
      <View class="px-1.5 py-0.5 rounded-[6px] bg-muted">
        <Text class="text-[12px] font-mono text-muted-foreground">{props.keys}</Text>
      </View>
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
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
  return (
    <DialogFrame width={PALETTE_WIDTH}>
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
      <Scroll class="max-h-[420px]">
        <View class="flex-col gap-[2px] py-1">
          <If
            when={items().length > 0}
            else={
              <Text class="text-[12px] text-muted-foreground px-3 py-4">
                {tFmt("chrome.sidebar.search_empty", [shell().paletteQuery])}
              </Text>
            }
          >
            <Each of={items()} key={(item) => item.key}>
              {(item, index) => (
                <View
                  class={`w-full px-3 py-1 flex-row items-center gap-2 rounded-[6px] hover:bg-accent ${
                    cursor() === index() ? "bg-accent" : ""
                  }`}
                  style={{ minHeight: item().description ? 48 : 36 }}
                  onPress={() => item().run()}
                  accessibilityLabel={item().label}
                  testID={`palette-item-${item().key}`}
                >
                  <Icon name={item().icon} size={16} />
                  <View class="flex-1 min-w-0 flex-col gap-[1px]">
                    <Text class="text-[15px] text-foreground truncate">{item().label}</Text>
                    {item().description ? (
                      <Text class="text-[12px] text-muted-foreground truncate">
                        {item().description ?? ""}
                      </Text>
                    ) : null}
                  </View>
                </View>
              )}
            </Each>
          </If>
        </View>
      </Scroll>
      <Divider />
      <FooterHint keys="Ctrl K" label={t("命令面板")} />
    </DialogFrame>
  );
}

/* ------------------------------- 全局搜索 ------------------------------- */

function SearchModal() {
  keymap.bind({
    up: () => moveSearchCursor(-1),
    down: () => moveSearchCursor(1),
  });
  const results = () => searchResults();
  const total = () => searchResults().length;
  return (
    <DialogFrame width={SEARCH_WIDTH}>
      <View class="p-3 shrink-0 flex-col gap-2">
        <SmallField
          value={shell().globalQuery}
          onChange={setGlobalQuery}
          onSubmit={submitSearchCursor}
          placeholder={`${t("chrome.search_dialog.placeholder_global")} · ${t("chrome.search_dialog.mode_feature")}`}
          accessibilityLabel={t("chrome.search_dialog.aria_global")}
          class="w-full h-9"
          testID="search-input"
        />
        <View class="flex-row items-center gap-2">
          <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
            <Button class="h-7 px-2.5 rounded-[6px] bg-card border border-card-hover-border">
              <Text class="text-[12px] font-medium text-foreground">
                {t("chrome.search_dialog.mode_feature")}
              </Text>
            </Button>
          </View>
          <Text class="text-[12px] text-muted-foreground">
            {`${total()} ${t("chrome.search_dialog.group_tool")}`}
          </Text>
        </View>
      </View>
      <Divider />
      <Scroll class="max-h-[420px]">
        <View class="flex-col gap-[2px] py-1">
          <If
            when={results().length > 0}
            else={
              <Text class="text-[12px] text-muted-foreground px-3 py-5">
                {t("chrome.search_dialog.no_matches")}
              </Text>
            }
          >
            <Each of={results()} key={(entry) => entry.id}>
              {(entry, index) => (
                <View
                  class={`w-full min-h-12 px-3 py-1 flex-row items-center gap-2 rounded-[6px] hover:bg-accent ${
                    shell().searchCursor === index() ? "bg-accent" : ""
                  }`}
                  onPress={() => openTool(entry().id)}
                  accessibilityLabel={displayName(entry())}
                >
                  <Icon name={entry().icon} size={16} />
                  <View class="flex-1 min-w-0 flex-col gap-[1px]">
                    <Text class="text-[15px] text-foreground truncate">
                      {displayName(entry())}
                    </Text>
                    <Text class="text-[12px] text-muted-foreground truncate">
                      {displayDescription(entry())}
                    </Text>
                  </View>
                </View>
              )}
            </Each>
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
  return (
    <DialogFrame width={UPDATE_WIDTH}>
      <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-4 border-b border-border">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">{t("检查更新")}</Text>
        <Btn variant="icon" onPress={closeOverlay} accessibilityLabel={t("关闭")}>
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
          <Btn variant="primary" onPress={() => void checkUpdate()}>
            <Text class="text-[12px] text-primary-foreground">{t("重新检查")}</Text>
          </Btn>
          <Btn onPress={closeOverlay}>
            <Text class="text-[12px] text-secondary-foreground">{t("关闭")}</Text>
          </Btn>
          <View class="flex-1" />
          <Text class="text-[12px] text-muted-foreground">{t("仅访问 GitHub Releases latest.json")}</Text>
        </View>
      </View>
    </DialogFrame>
  );
}

function UpdateAvailable() {
  const state = () => shell().updateStatus as { message: string; notes: string };
  return (
    <>
      <View class="flex-row items-center gap-2">
        <Icon name="download" size={16} />
        <Text class="text-[15px] font-medium text-foreground">{state().message}</Text>
      </View>
      <If when={state().notes.trim() !== ""}>
        <View class="w-full max-h-[180px] p-2 rounded-[14px] border border-border bg-muted">
          <Scroll class="max-h-[164px]">
            <Text class="text-[12px] text-foreground">{state().notes}</Text>
          </Scroll>
        </View>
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
