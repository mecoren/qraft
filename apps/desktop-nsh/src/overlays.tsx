//! 全局浮层：命令面板、全局搜索、设置、关于、更新弹窗。

import { Scroll, Text, View, colorScheme, keymap, openUrl, token } from "nsh";
import { Button } from "nsh/base";

import { displayDescription, displayName, tools } from "./catalog";
import { pick, t, tFmt } from "./i18n";
import {
  checkUpdate,
  clearHistory,
  closeOverlay,
  fileAssocAction,
  movePaletteCursor,
  moveSearchCursor,
  openTool,
  openOverlay,
  paletteItems,
  searchResults,
  setAnimations,
  setFontMono,
  setFontUi,
  setGlobalQuery,
  setLanguageCode,
  setPaletteQuery,
  setSettingsSection,
  setThemeMode,
  shell,
  submitPaletteCursor,
  submitSearchCursor,
  version,
} from "./state";
import { swatchList } from "./theme";
import { ABOUT_WIDTH, PALETTE_WIDTH, SEARCH_WIDTH, SETTINGS_HEIGHT, SETTINGS_WIDTH, UPDATE_WIDTH } from "./tokens";
import { Btn, DialogFrame, Divider, Icon, PreferenceRow, SmallField, Toggle } from "./ui";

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

/* ------------------------------- 设置 ------------------------------- */

const SETTINGS_SECTIONS: Array<[string, string, string]> = [
  ["theme", "palette", "settings.theme_title"],
  ["font", "type", "settings.font_title"],
  ["general", "sliders", "settings.general_title"],
  ["about", "info", "chrome.about.nav_info"],
];

function SettingsModal() {
  return (
    <DialogFrame width={SETTINGS_WIDTH} height={SETTINGS_HEIGHT}>
      <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-4 border-b border-border">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">{t("设置")}</Text>
        <Btn variant="icon" onPress={closeOverlay} accessibilityLabel={t("关闭")}>
          <Icon name="x" size={16} />
        </Btn>
      </View>
      <View class="flex-1 min-h-0 flex-row">
        <View class="w-[200px] shrink-0 h-full flex-col gap-[2px] p-2 border-r border-border">
          <Each of={SETTINGS_SECTIONS} key={(section) => section[0]}>
            {(section) => (
              <View
                classList={{
                  "bg-sidebar-accent": shell().settingsSection === section()[0],
                }}
                class="w-full h-[34px] px-2 flex-row items-center gap-2 rounded-[6px] hover:bg-accent"
                onPress={() => setSettingsSection(section()[0])}
                accessibilityLabel={t(section()[2])}
                testID={`settings-nav-${section()[0]}`}
              >
                <Icon
                  name={section()[1]}
                  size={16}
                  color={shell().settingsSection === section()[0] ? "foreground" : "muted-foreground"}
                />
                <Text
                  classList={{
                    "font-medium text-foreground": shell().settingsSection === section()[0],
                    "text-muted-foreground": shell().settingsSection !== section()[0],
                  }}
                  class="text-[15px]"
                >
                  {t(section()[2])}
                </Text>
              </View>
            )}
          </Each>
        </View>
        <Scroll class="flex-1 min-h-0">
          <If when={shell().settingsSection === "font"} else={<ThemeOrOtherSection />}>
            <FontSection />
          </If>
        </Scroll>
      </View>
    </DialogFrame>
  );
}

function ThemeOrOtherSection() {
  return (
    <>
      <If when={shell().settingsSection === "general"} else={<ThemeOrAboutSection />}>
        <GeneralSection />
      </If>
    </>
  );
}

function ThemeOrAboutSection() {
  return (
    <>
      <If when={shell().settingsSection === "about"} else={<ThemeSection />}>
        <SettingsAboutSection />
      </If>
    </>
  );
}

const THEME_MODES = [
  { value: "system", labelKey: "chrome.theme_mode.system" },
  { value: "light", labelKey: "chrome.theme_mode.light" },
  { value: "dark", labelKey: "chrome.theme_mode.dark" },
];

function ThemeSection() {
  const modeNow = () => {
    const mode = shell().themeMode;
    return mode === "light" || mode === "dark" ? mode : "system";
  };
  const isDark = () => token("background").toLowerCase().startsWith("#0");
  const hint = () =>
    isDark()
      ? pick(
          "暗色——暖黑画布、7% 白发丝线、indigo 只给主操作",
          "Dark — warm-black canvas, 7% white hairlines, indigo reserved for the primary action",
        )
      : pick(
          "亮色——纸白画布、7% 墨色发丝线、indigo 只给主操作",
          "Light — paper canvas, 7% ink hairlines, indigo reserved for the primary action",
        );
  const swatches = () =>
    swatchList((name) => token(name as never) as string).map(([name, hex]) => [
      name,
      String(hex).slice(0, 7).toUpperCase(),
    ]);
  return (
    <View class="w-full flex-col gap-4 p-4">
      <View class="flex-col gap-0.5">
        <Text class="text-[15px] font-semibold text-foreground">{t("settings.theme_title")}</Text>
        <Text class="text-[12px] text-muted-foreground">
          {pick("色彩系统，跟随系统 / 亮色 / 暗色外观", "Color system with system / light / dark appearance")}
        </Text>
      </View>
      <PreferenceRow title={t("settings.theme_mode")}>
        <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
          <Each of={THEME_MODES} key={(option) => option.value}>
            {(option) => (
              <Button
                onPress={() => setThemeMode(option().value)}
                testID={`theme-mode-${option().value}`}
                classList={{
                  "bg-card border border-card-hover-border": modeNow() === option().value,
                }}
                class="h-7 px-2.5 rounded-[6px]"
              >
                <Text
                  classList={{
                    "font-medium text-foreground": modeNow() === option().value,
                    "text-muted-foreground": modeNow() !== option().value,
                  }}
                  class="text-[12px]"
                >
                  {t(option().labelKey)}
                </Text>
              </Button>
            )}
          </Each>
        </View>
      </PreferenceRow>
      <Text class="text-[12px] text-muted-foreground">{hint()}</Text>
      <View class="w-full flex-row flex-wrap gap-x-3.5 gap-y-2">
        <Each of={swatches()} key={(item) => item[0]}>
          {(item) => (
            <View class="flex-row items-center gap-2 h-6">
              <View
                class="size-4 rounded-[6px] border border-border"
                style={{ backgroundColor: item()[1] }}
              />
              <Text class="text-[12px] text-ink-2">{item()[0]}</Text>
              <Text class="text-[11px] font-mono text-ink-3">{item()[1]}</Text>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

function FontSection() {
  const isEn = () => shell().language === "en-US";
  const preview = () => (
    <View class="p-4 rounded-[14px] border border-border bg-card flex-col gap-2">
      <Text class="text-[12px] font-medium text-ink-3">{pick("预览", "Preview")}</Text>
      <Text class="text-[26px] font-medium text-foreground">
        {pick("页标题 26 Medium", "Page title 26 Medium")}
      </Text>
      <Text class="text-[15px] font-semibold text-foreground">
        {pick("标题 15 Semibold", "Title 15 Semibold")}
      </Text>
      <Text class="text-[15px] text-ink-2">
        {pick(
          "正文 15 Regular · 行距 +5：编码、格式化、生成与图像处理都在本机完成。",
          "Body 15 Regular · line height +5: encoding, formatting, generators and image work all run on this machine.",
        )}
      </Text>
      <Text class="text-[12px] font-medium text-ink-3">
        {pick("元信息 13 Medium", "Meta 13 Medium")}
      </Text>
      <Text class="text-[11px] font-mono text-ink-3">QRAFT-05</Text>
    </View>
  );
  return (
    <View class="w-full flex-col gap-2 p-4">
      <Text class="text-[15px] font-semibold text-foreground">{t("settings.font_title")}</Text>
      <Text class="text-[12px] text-muted-foreground">
        {pick(
          "字族可换；字号、字重与行高遵循固定类型尺度，不随设置偏移",
          "Families are selectable; sizes, weights and line heights follow the fixed type scale",
        )}
      </Text>
      {preview()}
      <PreferenceRow title={t("settings.language_label")}>
        <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
          <Button
            onPress={() => setLanguageCode("zh-CN")}
            testID="language-zh"
            class={`h-7 px-2.5 rounded-[6px] ${
              !isEn() ? "bg-card border border-card-hover-border" : ""
            }`}
          >
            <Text
              class={`text-[12px] ${!isEn() ? "font-medium text-foreground" : "text-muted-foreground"}`}
            >
              简体中文
            </Text>
          </Button>
          <Button
            onPress={() => setLanguageCode("en-US")}
            testID="language-en"
            class={`h-7 px-2.5 rounded-[6px] ${
              isEn() ? "bg-card border border-card-hover-border" : ""
            }`}
          >
            <Text
              class={`text-[12px] ${isEn() ? "font-medium text-foreground" : "text-muted-foreground"}`}
            >
              English
            </Text>
          </Button>
        </View>
      </PreferenceRow>
      <PreferenceRow title={t("settings.font_ui_label")} summary={t("settings.font_ui_default")}>
        <SmallField
          value={shell().fontUi}
          onChange={setFontUi}
          placeholder={t("settings.font_ui_default")}
          class="w-[240px]"
        />
      </PreferenceRow>
      <PreferenceRow title={t("settings.font_mono_label")} summary={t("settings.font_mono_default")}>
        <SmallField
          value={shell().fontMono}
          onChange={setFontMono}
          placeholder={t("settings.font_mono_default")}
          class="w-[240px]"
        />
      </PreferenceRow>
      <PreferenceRow title={t("减少动效")} summary={t("settings.font_mono_hint")}>
        <Toggle
          checked={shell().animations}
          onChange={setAnimations}
          label={t("减少动效")}
        />
      </PreferenceRow>
    </View>
  );
}

function GeneralSection() {
  const paths = () => shell().paths;
  const rows = () => [
    [t("配置目录"), paths().configDir],
    [t("历史文件"), paths().historyFile],
    [t("偏好文件"), paths().prefsFile],
  ];
  return (
    <View class="w-full flex-col gap-2 p-4">
      <Text class="text-[15px] font-semibold text-foreground">{t("settings.general_title")}</Text>
      <Text class="text-[12px] text-muted-foreground">{t("chrome.about.cap_data_body")}</Text>
      <Each of={rows()} key={(row) => row[0]}>
        {(row) => (
          <View class="p-3 rounded-[14px] border border-border bg-card flex-col gap-1">
            <Text class="text-[12px] text-muted-foreground">{row()[0]}</Text>
            <Text class="text-[12px] font-mono text-foreground">{row()[1]}</Text>
          </View>
        )}
      </Each>
      <View class="flex-row items-center gap-2">
        <Btn onPress={() => void clearHistory()}>
          <Text class="text-[12px] text-secondary-foreground">{t("chrome.history.clear")}</Text>
        </Btn>
        <Btn onPress={() => void checkUpdate()}>
          <Text class="text-[12px] text-secondary-foreground">{t("检查更新")}</Text>
        </Btn>
        <Text class="text-[12px] text-muted-foreground">{t("本地优先，无遥测")}</Text>
      </View>
      <View class="flex-col gap-1.5 p-3 rounded-[14px] border border-border bg-card">
        <Text class="text-[12px] font-medium text-foreground">
          {`${t("文件关联")}: ${shell().fileAssocRegistered ? t("已注册") : t("未注册")}`}
        </Text>
        <Text class="text-[12px] text-muted-foreground">
          {t("仅写入当前用户 HKCU\\Software\\Classes，不抢占默认打开方式，可随时撤销")}
        </Text>
        <View class="flex-row items-center gap-2">
          <Btn onPress={() => void fileAssocAction("register")}>
            <Text class="text-[12px] text-secondary-foreground">{t("注册文件关联")}</Text>
          </Btn>
          <Btn onPress={() => void fileAssocAction("unregister")}>
            <Text class="text-[12px] text-secondary-foreground">{t("撤销文件关联")}</Text>
          </Btn>
        </View>
      </View>
    </View>
  );
}

function SettingsAboutSection() {
  return (
    <View class="w-full flex-col gap-3 p-4">
      <View class="flex-row items-center gap-3">
        <Icon name="logo" size={40} />
        <View class="flex-col gap-0.5">
          <Text class="text-[26px] font-medium text-foreground">Qraft</Text>
          <Text class="text-[12px] text-muted-foreground">
            {`${t("版本")} ${version} · ${t("Native Shell 0.10 · 无 WebView · 单进程")}`}
          </Text>
        </View>
      </View>
      <Divider />
      <Text class="text-[12px] text-muted-foreground">{t("本地优先，无遥测")}</Text>
      <Btn onPress={() => openOverlay("about")} class="self-start">
        <Text class="text-[12px] text-secondary-foreground">{t("关于")}</Text>
      </Btn>
    </View>
  );
}

/* ------------------------------- 关于 ------------------------------- */

function AboutModal() {
  const infoRows = () => [
    [t("chrome.about.item_name"), "Qraft"],
    [t("chrome.about.item_version"), `v${version}`],
    [t("chrome.about.item_ui_framework"), "Native Shell (nsh) 0.10.1 + nsh Kit"],
    [
      t("chrome.about.item_stack"),
      "TSX + Rust nshm · Win32 · Direct2D · DirectWrite · 无 WebView",
    ],
    [t("settings.language_label"), pick("简体中文", "English")],
  ];
  return (
    <DialogFrame width={ABOUT_WIDTH}>
      <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-4 border-b border-border">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">{t("关于")}</Text>
        <Btn variant="icon" onPress={closeOverlay} accessibilityLabel={t("chrome.about.close_aria")}>
          <Icon name="x" size={16} />
        </Btn>
      </View>
      <Scroll class="flex-1 min-h-0">
        <View class="w-full flex-col gap-3 p-4">
          <View class="flex-row items-center gap-3">
            <Icon name="logo" size={40} />
            <View class="flex-col gap-0.5">
              <Text class="text-[26px] font-medium text-foreground">Qraft</Text>
              <Text class="text-[12px] text-muted-foreground">
                {`${t("Native Shell 0.10 · 无 WebView · 单进程")} · ${t("工具目录与 GPUI / Tauri 同源")}`}
              </Text>
            </View>
          </View>
          <View class="flex-col rounded-[14px] border border-border bg-card">
            <Each of={infoRows()} key={(row) => row[0]}>
              {(row) => (
                <View class="flex-row items-center justify-between gap-3 px-3 py-[10px] border-b border-border">
                  <Text class="text-[12px] text-muted-foreground">{row()[0]}</Text>
                  <Text class="text-[12px] text-foreground">{row()[1]}</Text>
                </View>
              )}
            </Each>
          </View>
          <Text class="text-[12px] text-muted-foreground">{t("chrome.about.cap_data_body")}</Text>
          <View class="flex-row items-center gap-2">
            <Btn onPress={() => void openUrl("https://github.com/mecoren/qraft")}>
              <Text class="text-[12px] text-secondary-foreground">{t("项目主页")}</Text>
            </Btn>
            <Btn onPress={() => void openUrl("https://nsh.dev")}>
              <Text class="text-[12px] text-secondary-foreground">Native Shell</Text>
            </Btn>
          </View>
        </View>
      </Scroll>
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
