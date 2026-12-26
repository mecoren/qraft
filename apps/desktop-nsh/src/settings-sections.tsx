//! 设置（5 分区：主题 / 字体 / 通用 / 工具设置 / 快捷键）与关于（4 分区：信息 / 更新日志 /
//! 开源许可 / 开源组件）弹窗。配置结构与 Tauri 共享 `config.json` 契约；字体族枚举走 Rust。

import { Scroll, Text, View, effect, openUrl, signal, token, type ViewRef } from "nsh";
import { Button, Select } from "nsh/base";

import * as api from "./api";
import { CHANGELOG_VERSIONS } from "./changelog-data";
import { pick, t } from "./i18n";
import { PALETTE_PRESETS } from "./palettes";
import {
  COMPONENT_GROUPS,
  EDITOR_DISPLAY_SWITCHES,
  EDITOR_FONT_SIZES,
  EDITOR_TAB_SIZES,
  FONT_SIZE_LEVELS,
  FONT_WEIGHT_LEVELS,
  LICENSES,
  NAMING_CONVENTIONS,
  SHORTCUT_DEFS,
} from "./settings-data";
import {
  checkUpdate,
  clearHistory,
  closeOverlay,
  fileAssocAction,
  openOverlay,
  resetConfigSection,
  setAboutSection,
  setAnimations,
  setConfirmOnClear,
  setCustomAccent,
  setEditorDisplay,
  setFontMono,
  setFontScaleLevel,
  setFontUi,
  setFontWeightLevel,
  setJsonIndent,
  setLanguageCode,
  setMaxHistory,
  setNamingConvention,
  setPalettePreset,
  setSettingsSection,
  setShortcut,
  setSmartDetection,
  setThemeMode,
  shell,
  updateBusy,
  version,
} from "./state";
import { parseHex, swatchList } from "./theme";
import { ABOUT_WIDTH, SETTINGS_HEIGHT, SETTINGS_WIDTH } from "./tokens";
import { Btn, DialogFrame, Divider, Icon, PreferenceRow, SmallField, Toggle, motionMs } from "./ui";

/* ------------------------------- 共享小部件 ------------------------------- */

interface SelectOption {
  value: string;
  title: string;
}

function SettingsSelect(props: {
  value: string;
  items: SelectOption[];
  onChange: (value: string) => void;
  width?: number;
  testID?: string;
  accessibilityLabel?: string;
  header?: string;
}) {
  return (
    <Select
      items={props.items}
      value={props.value}
      onChange={({ value }) => {
        if (value !== null) props.onChange(value);
      }}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      offset={4}
      searchable={props.items.length > 24}
      searchPlaceholder={pick("搜索…", "Search…")}
      header={
        props.header ? (
          <Text class="px-2 py-1 text-[12px] font-medium text-foreground">{props.header}</Text>
        ) : undefined
      }
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[300px]"
      listClass="flex-col"
      itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
      trigger={
        <View
          class="h-8 min-w-[120px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent transition-colors"
          style={{ width: props.width ?? 180, transitionDuration: motionMs(120) }}
          testID={props.testID ? `${props.testID}-trigger` : undefined}
        >
          <Text class="text-[12px] text-foreground truncate">
            {props.items.find((item) => item.value === props.value)?.title ?? props.value}
          </Text>
          <Icon name="chevron-down" size={12} color="muted-foreground" />
        </View>
      }
    />
  );
}

function ModeTabs(props: {
  options: Array<{ value: string; label: string; testID?: string }>;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <View class="flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
      <Each of={props.options} key={(option) => option.value}>
        {(option) => {
          const current = option();
          const active = () => props.value === current.value;
          return (
            <Button
              onPress={() => props.onChange(current.value)}
              testID={current.testID}
              classList={{ "bg-card border border-card-hover-border": active() }}
              class="h-7 px-2.5 rounded-[6px] border border-transparent"
            >
              <Text
                classList={{
                  "font-medium text-foreground": active(),
                  "text-muted-foreground": !active(),
                }}
                class="text-[12px]"
              >
                {current.label}
              </Text>
            </Button>
          );
        }}
      </Each>
    </View>
  );
}

function SectionHeading(props: { title: string; desc?: string }) {
  return (
    <View class="flex-col gap-0.5">
      <Text class="text-[15px] font-semibold text-foreground">{props.title}</Text>
      {props.desc ? <Text class="text-[12px] text-muted-foreground">{props.desc}</Text> : null}
    </View>
  );
}

/* ------------------------------- 设置弹窗 ------------------------------- */

const SETTINGS_SECTIONS: Array<[string, string, string]> = [
  ["theme", "palette", "settings.theme_title"],
  ["font", "type", "settings.font_title"],
  ["general", "sliders", "settings.general_title"],
  ["tools", "wand", "settings.tools_title"],
  ["shortcuts", "keyboard", "settings.shortcut_title"],
];

export function SettingsModal() {
  return (
    <DialogFrame width={SETTINGS_WIDTH} height={SETTINGS_HEIGHT} label={t("设置")}>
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
                focusable
                role="button"
                classList={{
                  "bg-sidebar-accent": shell().settingsSection === section()[0],
                }}
                class="w-full h-[34px] px-2 flex-row items-center gap-2 rounded-[6px] hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
                onPress={() => setSettingsSection(section()[0])}
                accessibilityLabel={t(section()[2])}
                accessibilityState={{ selected: shell().settingsSection === section()[0] }}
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
        <Scroll class="flex-1 min-h-0" wheelMomentum>
          <View class="w-full flex-col p-4">
            <If when={shell().settingsSection === "theme"} else={<SettingsOtherSections />}>
              <ThemeSection />
            </If>
          </View>
        </Scroll>
      </View>
    </DialogFrame>
  );
}

function SettingsOtherSections() {
  return (
    <>
      <If when={shell().settingsSection === "font"} else={<SettingsOtherSections2 />}>
        <FontSection />
      </If>
    </>
  );
}

function SettingsOtherSections2() {
  return (
    <>
      <If when={shell().settingsSection === "general"} else={<SettingsOtherSections3 />}>
        <GeneralSection />
      </If>
    </>
  );
}

function SettingsOtherSections3() {
  return (
    <>
      <If when={shell().settingsSection === "tools"} else={<ShortcutsSection />}>
        <ToolsSection />
      </If>
    </>
  );
}

const THEME_MODES = [
  { value: "system", labelKey: "chrome.theme_mode.system" },
  { value: "light", labelKey: "chrome.theme_mode.light" },
  { value: "dark", labelKey: "chrome.theme_mode.dark" },
];

const ACCENT_PRESETS = [
  "#5E6AD2",
  "#3B82F6",
  "#10B981",
  "#EF4444",
  "#F59E0B",
  "#8B5CF6",
  "#14B8A6",
  "#EC4899",
];

const accentDraft = signal("");

function normalizeHex(value: string): string {
  const trimmed = value.trim();
  return trimmed.startsWith("#") ? trimmed.toUpperCase() : `#${trimmed.toUpperCase()}`;
}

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
  const draft = () => accentDraft() || shell().customAccent;
  const invalid = () => draft().trim() !== "" && parseHex(draft()) === null;
  const onAccentInput = (value: string) => {
    accentDraft.set(value);
    if (parseHex(value)) setCustomAccent(normalizeHex(value));
  };
  const pickPreset = (hex: string) => {
    accentDraft.set(hex);
    setCustomAccent(hex);
  };
  const clearAccent = () => {
    accentDraft.set("");
    setCustomAccent("");
  };
  return (
    <View class="w-full flex-col gap-4">
      <SectionHeading
        title={t("settings.theme_title")}
        desc={pick("色彩系统，跟随系统 / 亮色 / 暗色外观", "Color system with system / light / dark appearance")}
      />
      <PreferenceRow
        title={t("settings.theme_mode")}
        anchor="setting-theme-mode"
        testID="setting-row-theme-mode"
      >
        <ModeTabs
          options={THEME_MODES.map((option) => ({
            value: option.value,
            label: t(option.labelKey),
            testID: `theme-mode-${option.value}`,
          }))}
          value={modeNow()}
          onChange={setThemeMode}
        />
      </PreferenceRow>
      <Text class="text-[12px] text-muted-foreground">{hint()}</Text>
      <PreferenceRow
        title={pick("预设色板", "Preset palette")}
        summary={pick(
          "7 套预设 + 跟随系统 + 自定义强调色（Linear 为当前默认外观）",
          "Seven presets + Follow system + custom accent (Linear remains the default)",
        )}
        anchor="setting-palette"
        testID="setting-row-palette"
      >
        <View class="flex-row items-center flex-wrap gap-1">
          <Btn
            onPress={() => setPalettePreset("system")}
            classList={{
              "border-primary bg-sidebar-accent": shell().palette === "system",
            }}
            class="h-6 px-2 rounded-[6px] border border-border"
            testID="palette-system"
          >
            <Text class="text-[11px] text-foreground">{pick("跟随系统", "System")}</Text>
          </Btn>
          <Btn
            onPress={() => setPalettePreset("daylight")}
            classList={{
              "border-primary bg-sidebar-accent": shell().palette === "daylight",
            }}
            class="h-6 px-2 rounded-[6px] border border-border"
            testID="palette-linear"
          >
            <Text class="text-[11px] text-foreground">Linear</Text>
          </Btn>
          <Each of={PALETTE_PRESETS} key={(preset) => preset.id}>
            {(preset) => {
              const value = () => `preset:${preset().id}`;
              return (
                <Btn
                  onPress={() => setPalettePreset(value())}
                  classList={{
                    "border-primary bg-sidebar-accent": shell().palette === value(),
                  }}
                  class="h-6 px-2 rounded-[6px] border border-border"
                  testID={`palette-${preset().id}`}
                >
                  <Text class="text-[11px] text-foreground">
                    {pick(preset().zh, preset().en)}
                  </Text>
                </Btn>
              );
            }}
          </Each>
        </View>
      </PreferenceRow>
      <View class="w-full flex-col gap-3 p-3 rounded-[14px] border border-border bg-card">
        <PreferenceRow
          title={t("settings.accent_label")}
          summary={pick("覆盖主操作 / 选中态强调色", "Overrides primary action and selection accent")}
          anchor="setting-accent"
          testID="setting-row-accent"
        >
          <SmallField
            value={draft()}
            onChange={onAccentInput}
            placeholder="#RRGGBB"
            class="w-[120px]"
            accessibilityLabel={t("settings.accent_label")}
            testID="accent-hex"
          />
        </PreferenceRow>
        <View class="flex-row flex-wrap items-center gap-2 px-2">
          <Each of={ACCENT_PRESETS} key={(hex) => hex}>
            {(hex) => (
              <Btn
                variant="icon"
                onPress={() => pickPreset(hex())}
                accessibilityLabel={hex()}
                testID={`accent-preset-${hex().slice(1)}`}
                class="size-7 items-center justify-center rounded-full p-0"
              >
                <View
                  class="size-5 rounded-full border border-border"
                  style={{ backgroundColor: hex() }}
                />
              </Btn>
            )}
          </Each>
          <If when={shell().customAccent !== ""}>
            <Btn variant="action" onPress={clearAccent} testID="accent-clear">
              <Text class="text-[12px] text-muted-foreground">{pick("恢复默认", "Reset")}</Text>
            </Btn>
          </If>
        </View>
        <If when={invalid()}>
          <Text class="text-[12px] text-destructive">
            {pick("#RRGGBB 格式无效", "Invalid #RRGGBB color")}
          </Text>
        </If>
      </View>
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

const systemFonts = signal<string[] | null>(null);
const fontsLoading = signal(false);

async function ensureSystemFonts(): Promise<void> {
  if (systemFonts() !== null || fontsLoading()) return;
  fontsLoading.set(true);
  try {
    const fonts = await api.request<string[]>("shell.fonts");
    systemFonts.set(fonts);
  } catch {
    systemFonts.set([]);
  } finally {
    fontsLoading.set(false);
  }
}

function FontSection() {
  effect(() => {
    if (systemFonts() === null && !fontsLoading()) {
      const timer = setTimeout(() => void ensureSystemFonts(), 0);
      return () => clearTimeout(timer);
    }
  });
  const fonts = () => systemFonts() ?? [];
  const uiItems = () => [
    { value: "", title: t("settings.font_ui_default") },
    ...fonts().map((family) => ({ value: family, title: family })),
  ];
  const monoItems = () => {
    const mono = fonts().filter((family) =>
      /mono|code|consol|courier|menlo|cascadia|jetbrains|firacode|source code/i.test(family),
    );
    return [
      { value: "", title: t("settings.font_mono_default") },
      ...(mono.length > 0 ? mono : fonts()).map((family) => ({ value: family, title: family })),
    ];
  };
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
      <Text class="text-[11px] font-mono text-ink-3">
        {`SELECT * FROM users WHERE id = 42;  ·  const greet = (name) => \`Hello, \${name}!\`;`}
      </Text>
    </View>
  );
  return (
    <View class="w-full flex-col gap-3">
      <SectionHeading
        title={t("settings.font_title")}
        desc={pick("字族 / 字号 / 字重可选；预览即时生效", "Families, size and weight are selectable with live preview")}
      />
      {preview()}
      <PreferenceRow
        title={t("settings.font_ui_label")}
        summary={
          fontsLoading()
            ? pick("正在枚举系统字体…", "Enumerating system fonts…")
            : pick(
                `系统字体 ${fonts().length} 款`,
                `${fonts().length} system fonts`,
              )
        }
        anchor="setting-font-ui"
        testID="setting-row-font-ui"
      >
        <SettingsSelect
          value={shell().fontUi}
          items={uiItems()}
          onChange={(value) => setFontUi(value)}
          width={230}
          testID="font-ui-select"
          accessibilityLabel={t("settings.font_ui_label")}
          header={t("settings.font_ui_label")}
        />
      </PreferenceRow>
      <PreferenceRow
        title={t("settings.font_mono_label")}
        summary={t("settings.font_mono_hint")}
        anchor="setting-font-mono"
        testID="setting-row-font-mono"
      >
        <SettingsSelect
          value={shell().fontMono}
          items={monoItems()}
          onChange={(value) => setFontMono(value)}
          width={230}
          testID="font-mono-select"
          accessibilityLabel={t("settings.font_mono_label")}
          header={t("settings.font_mono_label")}
        />
      </PreferenceRow>
      <PreferenceRow
        title={t("settings.font_size_label")}
        anchor="setting-font-size"
        testID="setting-row-font-size"
      >
        <View class="flex-row items-center gap-1">
          <Each of={FONT_SIZE_LEVELS} key={(level) => level.id}>
            {(level) => {
              const current = level();
              const active = () => shell().fontScale === current.id;
              return (
                <Btn
                  onPress={() => setFontScaleLevel(current.id)}
                  testID={`font-size-${current.id}`}
                  accessibilityState={{ selected: active() }}
                  classList={{
                    "border-primary bg-sidebar-accent": active(),
                    "border-border": !active(),
                  }}
                  class="h-7 px-2.5 rounded-[6px] border"
                >
                  <Text
                    classList={{
                      "font-medium text-foreground": active(),
                      "text-muted-foreground": !active(),
                    }}
                    class="text-[12px]"
                  >
                    {t(current.labelKey)}
                  </Text>
                </Btn>
              );
            }}
          </Each>
        </View>
      </PreferenceRow>
      <PreferenceRow
        title={t("settings.font_weight_label")}
        anchor="setting-font-weight"
        testID="setting-row-font-weight"
      >
        <View class="flex-row items-center gap-1">
          <Each of={FONT_WEIGHT_LEVELS} key={(level) => level.id}>
            {(level) => {
              const current = level();
              const active = () => shell().fontWeight === current.id;
              return (
                <Btn
                  onPress={() => setFontWeightLevel(current.id)}
                  testID={`font-weight-${current.id}`}
                  accessibilityState={{ selected: active() }}
                  classList={{
                    "border-primary bg-sidebar-accent": active(),
                    "border-border": !active(),
                  }}
                  class="h-7 px-2.5 rounded-[6px] border"
                >
                  <Text
                    classList={{
                      "font-medium text-foreground": active(),
                      "text-muted-foreground": !active(),
                    }}
                    class="text-[12px]"
                  >
                    {t(current.labelKey)}
                  </Text>
                </Btn>
              );
            }}
          </Each>
        </View>
      </PreferenceRow>
      <PreferenceRow
        title={t("减少动效")}
        summary={t("settings.font_mono_hint")}
        anchor="setting-animations"
        testID="setting-row-animations"
      >
        <Toggle
          checked={shell().animations}
          onChange={setAnimations}
          label={t("减少动效")}
          testID="animations-toggle"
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
  const isEn = () => shell().language === "en-US";
  return (
    <View class="w-full flex-col gap-3">
      <SectionHeading title={t("settings.general_title")} desc={t("settings.general_desc")} />
      <View class="w-full flex-col gap-1 p-2 rounded-[14px] border border-border bg-card">
        <PreferenceRow
          title={t("settings.max_history")}
          summary={pick("范围 0–10000", "Range 0–10000")}
          anchor="setting-max-history"
          testID="setting-row-max-history"
        >
          <SmallField
            value={String(shell().maxHistory)}
            onChange={(value) => {
              if (/^\d*$/.test(value)) setMaxHistory(Number(value || "0"));
            }}
            class="w-[100px] text-right font-mono"
            testID="general-max-history"
          />
        </PreferenceRow>
        <PreferenceRow
          title={t("settings.confirm_clear")}
          anchor="setting-confirm-clear"
          testID="setting-row-confirm-clear"
        >
          <Toggle
            checked={shell().confirmOnClear}
            onChange={setConfirmOnClear}
            label={t("settings.confirm_clear")}
            testID="confirm-clear-toggle"
          />
        </PreferenceRow>
        <PreferenceRow
          title={t("settings.smart_detect")}
          summary={t("settings.smart_detect_hint")}
          anchor="setting-smart-detect"
          testID="setting-row-smart-detect"
        >
          <Toggle
            checked={shell().smartDetection}
            onChange={setSmartDetection}
            label={t("settings.smart_detect")}
            testID="smart-detect-toggle"
          />
        </PreferenceRow>
        <PreferenceRow
          title={t("settings.language_label")}
          anchor="setting-language"
          testID="setting-row-language"
        >
          <ModeTabs
            options={[
              { value: "zh-CN", label: "简体中文", testID: "language-zh" },
              { value: "en-US", label: "English", testID: "language-en" },
            ]}
            value={isEn() ? "en-US" : "zh-CN"}
            onChange={setLanguageCode}
          />
        </PreferenceRow>
      </View>
      <Text class="text-[12px] text-muted-foreground">{t("chrome.about.cap_data_body")}</Text>
      <Each of={rows()} key={(row) => row[0]}>
        {(row) => (
          <View class="p-3 rounded-[14px] border border-border bg-card flex-col gap-1">
            <Text class="text-[12px] text-muted-foreground">{row()[0]}</Text>
            <Text class="text-[12px] font-mono text-foreground">{row()[1]}</Text>
          </View>
        )}
      </Each>
      <View class="flex-row flex-wrap items-center gap-2">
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

const settingsToolsTab = signal<"editor" | "json_formatter">("editor");

/** 全局搜索跳转工具设置字段时切换到对应子页签。 */
export function selectSettingsToolTab(tab: "editor" | "json_formatter"): void {
  settingsToolsTab.set(tab);
}

function ToolsSection() {
  return (
    <View class="w-full flex-col gap-3">
      <SectionHeading title={t("settings.tools_title")} />
      <View class="flex-row items-center gap-2">
        <Btn
          onPress={() => settingsToolsTab.set("editor")}
          testID="tool-tab-editor"
          classList={{
            "bg-sidebar-accent border-card-hover-border": settingsToolsTab() === "editor",
            "border-border": settingsToolsTab() !== "editor",
          }}
          class="h-8 px-3 rounded-[6px] border"
        >
          <Icon name="file-text" size={14} />
          <Text class="text-[12px] text-foreground">{t("settings.editor_title")}</Text>
        </Btn>
        <Btn
          onPress={() => settingsToolsTab.set("json_formatter")}
          testID="tool-tab-json_formatter"
          classList={{
            "bg-sidebar-accent border-card-hover-border": settingsToolsTab() === "json_formatter",
            "border-border": settingsToolsTab() !== "json_formatter",
          }}
          class="h-8 px-3 rounded-[6px] border"
        >
          <Icon name="braces" size={14} />
          <Text class="text-[12px] text-foreground">
            {t("settings.tools_tab_json_formatter")}
          </Text>
        </Btn>
      </View>
      <If when={settingsToolsTab() === "editor"} else={<JsonFormatterSection />}>
        <EditorSection />
      </If>
    </View>
  );
}

function SwitchRow(props: {
  title: string;
  summary: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  testID?: string;
  anchor?: string;
}) {
  return (
    <PreferenceRow title={props.title} summary={props.summary} anchor={props.anchor}>
      <Toggle
        checked={props.checked}
        onChange={props.onChange}
        label={props.title}
        testID={props.testID}
      />
    </PreferenceRow>
  );
}

function EditorSection() {
  const display = () => shell().editorDisplay;
  const naming = () => shell().namingConvention;
  const enabledList = () =>
    naming().enabled.length > 0
      ? naming().enabled
      : ["SNAKE_CASE", "CamelCase", "camelCase", "snake_case"];
  const orderList = () =>
    naming().order.length > 0
      ? naming().order
      : [
          "snake_case",
          "camelCase",
          "SNAKE_CASE",
          "CamelCase",
          "kebab-case",
          "space case",
          "Camel Case",
        ];
  const toggleConvention = (id: string) => {
    const current = enabledList();
    const next = current.includes(id)
      ? current.filter((item) => item !== id)
      : [...current, id];
    setNamingConvention({ enabled: next });
  };
  const moveConvention = (index: number, delta: number) => {
    const order = [...orderList()];
    const target = index + delta;
    if (target < 0 || target >= order.length) return;
    [order[index], order[target]] = [order[target], order[index]];
    setNamingConvention({ order });
  };
  return (
    <View class="w-full flex-col gap-3">
      <View class="w-full flex-col gap-1 p-2 rounded-[14px] border border-border bg-card">
        <Text class="px-2 pt-1 text-[12px] font-medium text-muted-foreground">
          {t("settings.editor_display_label")}
        </Text>
        <Each of={EDITOR_DISPLAY_SWITCHES} key={(item) => item.key}>
          {(item) => (
            <SwitchRow
              title={t(item().labelKey)}
              summary={t(item().hintKey)}
              checked={display()[item().key]}
              onChange={(checked) => setEditorDisplay({ [item().key]: checked })}
              testID={`editor-display-${item().key}`}
              anchor={`setting-editor-${item().key}`}
            />
          )}
        </Each>
        <PreferenceRow
          title={t("settings.editor_fontSize")}
          summary={t("settings.editor_fontSize_hint")}
          anchor="setting-editor-font-size"
          testID="setting-row-editor-font-size"
        >
          <SettingsSelect
            value={String(display().fontSize)}
            items={EDITOR_FONT_SIZES.map((size) => ({ value: String(size), title: `${size} px` }))}
            onChange={(value) => setEditorDisplay({ fontSize: Number(value) })}
            width={110}
            testID="editor-font-size"
          />
        </PreferenceRow>
        <PreferenceRow
          title={t("settings.editor_tabSize")}
          summary={t("settings.editor_tabSize_hint")}
          anchor="setting-editor-tab-size"
          testID="setting-row-editor-tab-size"
        >
          <SettingsSelect
            value={String(display().tabSize)}
            items={EDITOR_TAB_SIZES.map((size) => ({ value: String(size), title: String(size) }))}
            onChange={(value) => setEditorDisplay({ tabSize: Number(value) })}
            width={110}
            testID="editor-tab-size"
          />
        </PreferenceRow>
        <PreferenceRow
          title={t("settings.editor_insertSpaces")}
          summary={t("settings.editor_insertSpaces_hint")}
        >
          <SettingsSelect
            value={display().insertSpaces ? "spaces" : "tabs"}
            items={[
              { value: "spaces", title: t("settings.editor_indent_spaces") },
              { value: "tabs", title: t("settings.editor_indent_tabs") },
            ]}
            onChange={(value) => setEditorDisplay({ insertSpaces: value === "spaces" })}
            width={110}
            testID="editor-insert-spaces"
          />
        </PreferenceRow>
      </View>
      <View class="w-full flex-col gap-2 p-3 rounded-[14px] border border-border bg-card">
        <Text class="text-[12px] font-medium text-foreground">
          {t("settings.editor_naming_title")}
        </Text>
        <Text class="text-[12px] text-muted-foreground">
          {t("settings.editor_naming_desc")}
        </Text>
        <Text class="text-[12px] text-muted-foreground">{t("settings.editor_enabled_label")}</Text>
        <View class="flex-row flex-wrap gap-2">
          <Each of={NAMING_CONVENTIONS} key={(item) => item.id}>
            {(item) => {
              const current = item();
              const active = () => enabledList().includes(current.id);
              return (
                <Btn
                  onPress={() => toggleConvention(current.id)}
                  testID={`naming-${current.id}`}
                  classList={{
                    "border-card-hover-border bg-sidebar-accent": active(),
                    "border-border": !active(),
                  }}
                  class="h-7 px-2.5 rounded-[6px] border"
                >
                  <Text
                    classList={{
                      "font-medium text-foreground": active(),
                      "text-muted-foreground": !active(),
                    }}
                    class="text-[12px]"
                  >
                    {current.label}
                  </Text>
                </Btn>
              );
            }}
          </Each>
        </View>
        <Text class="text-[12px] text-muted-foreground">{t("settings.editor_order_label")}</Text>
        <View class="flex-col rounded-[10px] border border-border bg-background overflow-hidden">
          <Each of={orderList()} key={(id) => id}>
            {(id, index) => (
              <View class="w-full h-8 px-3 flex-row items-center justify-between border-b border-border">
                <Text class="text-[12px] text-foreground">
                  {NAMING_CONVENTIONS.find((item) => item.id === id())?.label ?? id()}
                </Text>
                <View class="flex-row items-center gap-1">
                  <Btn
                    variant="icon"
                    disabled={index() === 0}
                    onPress={() => moveConvention(index(), -1)}
                    accessibilityLabel={t("上移")}
                    class="h-6 w-6"
                  >
                    <Icon name="arrow-up" size={12} />
                  </Btn>
                  <Btn
                    variant="icon"
                    disabled={index() === orderList().length - 1}
                    onPress={() => moveConvention(index(), 1)}
                    accessibilityLabel={t("下移")}
                    class="h-6 w-6"
                  >
                    <Icon name="arrow-down" size={12} />
                  </Btn>
                </View>
              </View>
            )}
          </Each>
        </View>
        <Text class="text-[12px] text-muted-foreground">{t("settings.editor_cycle_hint")}</Text>
      </View>
    </View>
  );
}

function JsonFormatterSection() {
  const indent = () => shell().jsonIndent;
  return (
    <View class="w-full flex-col gap-3 p-3 rounded-[14px] border border-border bg-card">
      <Text class="text-[15px] font-semibold text-foreground">
        {t("settings.tools_tab_json_formatter")}
      </Text>
      <Text class="text-[12px] text-muted-foreground">{t("settings.json_formatter_desc")}</Text>
      <PreferenceRow
        title={t("settings.json_indent")}
        summary={pick("缩进空格数 0–8", "Indent size 0–8")}
        anchor="setting-json-indent"
        testID="setting-row-json-indent"
      >
        <SmallField
          value={String(indent().size)}
          onChange={(value) => {
            if (/^\d*$/.test(value)) {
              setJsonIndent({ size: Math.max(0, Math.min(8, Number(value || "0"))) });
            }
          }}
          class="w-[80px] text-right font-mono"
          testID="json-indent-size"
        />
      </PreferenceRow>
      <PreferenceRow
        title={t("settings.json_use_tabs")}
        summary={t("settings.json_use_tabs_hint")}
        anchor="setting-json-use-tabs"
        testID="setting-row-json-use-tabs"
      >
        <Toggle
          checked={indent().useTabs}
          onChange={(checked) => setJsonIndent({ useTabs: checked })}
          label={t("settings.json_use_tabs")}
        />
      </PreferenceRow>
      <View class="flex-row items-center gap-2">
        <Btn onPress={() => void resetConfigSection("json_formatter")} testID="json-indent-reset">
          <Text class="text-[12px] text-secondary-foreground">{t("settings.reset")}</Text>
        </Btn>
      </View>
    </View>
  );
}

const capturingShortcut = signal<string | null>(null);

function normalizeCapturedKey(key: string): string {
  switch (key) {
    case " ":
      return "Space";
    case "ArrowLeft":
      return "Left";
    case "ArrowRight":
      return "Right";
    case "ArrowUp":
      return "Up";
    case "ArrowDown":
      return "Down";
    case "PageUp":
      return "PageUp";
    case "PageDown":
      return "PageDown";
    default:
      return key.length === 1 ? key.toUpperCase() : key;
  }
}

function ShortcutField(props: { shortcutKey: string; value: string }) {
  const holder: { ref: ViewRef | null } = { ref: null };
  const capturing = () => capturingShortcut() === props.shortcutKey;
  return (
    <View
      ref={(node: ViewRef) => {
        holder.ref = node;
      }}
      focusable
      role="button"
      accessibilityLabel={props.shortcutKey}
      onPress={() => {
        capturingShortcut.set(props.shortcutKey);
        holder.ref?.focus();
      }}
      onKeyDown={(event) => {
        if (!capturing()) return;
        if (event.key === "Escape") {
          capturingShortcut.set(null);
          holder.ref?.blur();
          return;
        }
        if (event.key === "Backspace" || event.key === "Delete") {
          setShortcut(props.shortcutKey, "");
          capturingShortcut.set(null);
          holder.ref?.blur();
          return;
        }
        if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) return;
        const parts: string[] = [];
        if (event.modifiers.control) parts.push("Ctrl");
        if (event.modifiers.shift) parts.push("Shift");
        if (event.modifiers.alt) parts.push("Alt");
        if (event.modifiers.platform) parts.push("Meta");
        parts.push(normalizeCapturedKey(event.key));
        setShortcut(props.shortcutKey, parts.join("+"));
        capturingShortcut.set(null);
        holder.ref?.blur();
      }}
      testID={`sc-${props.shortcutKey}`}
      classList={{
        "border-primary": capturing(),
        "border-input": !capturing(),
      }}
      class="h-8 w-full px-2 flex-row items-center justify-between gap-1 rounded-[6px] border bg-card hover:bg-accent"
    >
      <Text
        classList={{
          "text-muted-foreground": capturing() || !props.value,
          "font-mono text-foreground": !capturing() && !!props.value,
        }}
        class="text-[12px] truncate"
      >
        {capturing()
          ? t("settings.shortcut_capture")
          : props.value || t("settings.shortcut_none")}
      </Text>
      <If when={!!props.value && !capturing()}>
        <Btn
          variant="icon"
          onPress={() => setShortcut(props.shortcutKey, "")}
          accessibilityLabel={t("settings.shortcut_clear_aria")}
          class="h-5 w-5"
        >
          <Icon name="x" size={12} />
        </Btn>
      </If>
    </View>
  );
}

function ShortcutsSection() {
  return (
    <View class="w-full flex-col gap-3">
      <SectionHeading title={t("settings.shortcut_title")} desc={t("settings.shortcut_desc")} />
      <View class="w-full flex-row flex-wrap gap-x-4 gap-y-3">
        <Each of={SHORTCUT_DEFS} key={(item) => item.key}>
          {(item) => {
            const current = item();
            return (
              <View class="flex-col gap-1" style={{ width: "47%" }}>
                <View class="flex-row items-center gap-1">
                  <Text class="text-[12px] font-medium text-foreground">
                    {t(current.labelKey)}
                  </Text>
                  {current.pending ? (
                    <Text class="text-[11px] text-muted-foreground">
                      {t("settings.pending_badge")}
                    </Text>
                  ) : null}
                </View>
                <ShortcutField
                  shortcutKey={current.key}
                  value={shell().shortcuts[current.key] ?? ""}
                />
              </View>
            );
          }}
        </Each>
      </View>
      <View class="flex-row items-center gap-2">
        <Btn onPress={() => void resetConfigSection("shortcuts")} testID="shortcuts-reset">
          <Text class="text-[12px] text-secondary-foreground">
            {t("settings.restore_defaults")}
          </Text>
        </Btn>
      </View>
    </View>
  );
}

/* ------------------------------- 关于弹窗 ------------------------------- */

const ABOUT_SECTIONS: Array<[string, string, string]> = [
  ["info", "info", "chrome.about.nav_info"],
  ["changelog", "history", "chrome.about.nav_changelog"],
  ["licenses", "file-text", "chrome.about.nav_licenses"],
  ["components", "package", "chrome.about.nav_components"],
];

const expandedVersion = signal("");

export function AboutModal() {
  const section = () => {
    const current = shell().aboutSection;
    return ABOUT_SECTIONS.some(([id]) => id === current) ? current : "info";
  };
  return (
    <DialogFrame width={ABOUT_WIDTH + 180} height={620} label={t("关于")}>
      <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-4 border-b border-border">
        <Text class="flex-1 text-[15px] font-semibold text-foreground">{t("关于")}</Text>
        <Btn variant="icon" onPress={closeOverlay} accessibilityLabel={t("chrome.about.close_aria")}>
          <Icon name="x" size={16} />
        </Btn>
      </View>
      <View class="flex-1 min-h-0 flex-row">
        <View class="w-[190px] shrink-0 h-full flex-col gap-[2px] p-2 border-r border-border">
          <Each of={ABOUT_SECTIONS} key={(item) => item[0]}>
            {(item) => (
              <View
                focusable
                role="button"
                classList={{
                  "bg-sidebar-accent": section() === item()[0],
                }}
                class="w-full h-[34px] px-2 flex-row items-center gap-2 rounded-[6px] hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring"
                onPress={() => setAboutSection(item()[0])}
                accessibilityLabel={t(item()[2])}
                accessibilityState={{ selected: section() === item()[0] }}
                testID={`about-nav-${item()[0]}`}
              >
                <Icon
                  name={item()[1]}
                  size={16}
                  color={section() === item()[0] ? "foreground" : "muted-foreground"}
                />
                <Text
                  classList={{
                    "font-medium text-foreground": section() === item()[0],
                    "text-muted-foreground": section() !== item()[0],
                  }}
                  class="text-[15px]"
                >
                  {t(item()[2])}
                </Text>
              </View>
            )}
          </Each>
        </View>
        <Scroll class="flex-1 min-h-0" wheelMomentum>
          <View class="w-full flex-col gap-3 p-4">
            <If when={section() === "info"} else={<AboutOtherSections />}>
              <AboutInfoSection />
            </If>
          </View>
        </Scroll>
      </View>
    </DialogFrame>
  );
}

function AboutOtherSections() {
  return (
    <>
      <If when={shell().aboutSection === "changelog"} else={<AboutOtherSections2 />}>
        <AboutChangelogSection />
      </If>
    </>
  );
}

function AboutOtherSections2() {
  return (
    <>
      <If when={shell().aboutSection === "licenses"} else={<AboutComponentsSection />}>
        <AboutLicensesSection />
      </If>
    </>
  );
}

function AboutInfoSection() {
  const infoRows = () => [
    [t("chrome.about.item_name"), "Qraft"],
    [t("chrome.about.item_version"), `v${version}`],
    [t("chrome.about.item_ui_framework"), "Native Shell (nsh) 0.11.0 + nsh Kit"],
    [
      t("chrome.about.item_stack"),
      pick(
        "TSX + Rust nshm · Win32 · Direct2D · DirectWrite · 无 WebView",
        "TSX + Rust nshm · Win32 · Direct2D · DirectWrite · no WebView",
      ),
    ],
    [t("chrome.about.item_update_source"), "GitHub Releases"],
    [t("settings.language_label"), pick("简体中文", "English")],
  ];
  return (
    <View class="w-full flex-col gap-3">
      <View class="flex-row items-center gap-3">
        <Icon name="logo" size={40} />
        <View class="flex-col gap-0.5">
          <Text class="text-[26px] font-medium text-foreground">Qraft</Text>
          <Text class="text-[12px] text-muted-foreground">
            {`${pick("Native Shell 0.11 · 无 WebView · 单进程", "Native Shell 0.11 · no WebView · single process")} · ${pick("工具目录与 GPUI / Tauri 同源", "Catalog shared with GPUI / Tauri")}`}
          </Text>
        </View>
        <View class="flex-1" />
        <Btn
          variant="primary"
          onPress={() => void checkUpdate()}
          disabled={updateBusy()}
          testID="about-check-update"
        >
          <Icon name="refresh" size={14} color="primary-foreground" />
          <Text class="text-[12px] text-primary-foreground">{t("检查更新")}</Text>
        </Btn>
      </View>
      <View class="flex-col rounded-[14px] border border-border bg-card">
        <Each of={infoRows()} key={(row) => row[0]}>
          {(row) => (
            <View class="w-full flex-row items-center justify-between gap-3 px-3 py-[10px] border-b border-border">
              <Text class="text-[12px] text-muted-foreground">{row()[0]}</Text>
              <Text class="text-[12px] text-foreground">{row()[1]}</Text>
            </View>
          )}
        </Each>
      </View>
      <Text class="text-[12px] text-muted-foreground">{t("chrome.about.cap_data_body")}</Text>
      <View class="flex-row flex-wrap items-center gap-2">
        <Btn onPress={() => void openUrl("https://github.com/mecoren/qraft")}>
          <Text class="text-[12px] text-secondary-foreground">{t("项目主页")}</Text>
        </Btn>
        <Btn onPress={() => void openUrl("https://nsh.dev")}>
          <Text class="text-[12px] text-secondary-foreground">Native Shell</Text>
        </Btn>
        <Btn onPress={() => openOverlay("settings")}>
          <Text class="text-[12px] text-secondary-foreground">{t("设置")}</Text>
        </Btn>
      </View>
    </View>
  );
}

function AboutChangelogSection() {
  const current = () => expandedVersion() || CHANGELOG_VERSIONS[0]?.version || "";
  return (
    <View class="w-full flex-col gap-2">
      <Each of={CHANGELOG_VERSIONS} key={(entry) => entry.version}>
        {(entry) => {
          const info = entry();
          const open = () => (current() || CHANGELOG_VERSIONS[0]?.version || "") === info.version;
          return (
            <View class="w-full flex-col rounded-[14px] border border-border bg-card overflow-hidden">
              <View
                class="w-full flex-row items-center gap-2 px-3 py-2.5 hover:bg-accent"
                onPress={() =>
                  expandedVersion.set(open() ? "__none__" : info.version)
                }
                accessibilityLabel={`v${info.version}`}
                testID={`changelog-${info.version}`}
              >
                <Icon name="chevron-right" size={14} color="muted-foreground" />
                <Text class="text-[13px] font-semibold text-foreground">{`v${info.version}`}</Text>
                <Text class="text-[12px] text-muted-foreground">{info.date}</Text>
                <Text class="flex-1 text-[12px] text-ink-2 truncate">
                  {pick(info.summary.zh, info.summary.en)}
                </Text>
              </View>
              <If when={open()}>
                <View class="w-full flex-col gap-1.5 px-3 py-2 border-t border-border">
                  <Each of={info.changes} key={(change, index) => `${info.version}-${index}`}>
                    {(change) => (
                      <View class="w-full flex-row items-start gap-2">
                        <View class="h-[18px] px-1.5 items-center justify-center rounded-[6px] border border-border shrink-0">
                          <Text class="text-[11px] text-muted-foreground">
                            {t(`chrome.about.cat_${change().category}`)}
                          </Text>
                        </View>
                        <Text class="flex-1 min-w-0 text-[12px] text-foreground">
                          {pick(change().description.zh, change().description.en)}
                        </Text>
                      </View>
                    )}
                  </Each>
                </View>
              </If>
            </View>
          );
        }}
      </Each>
    </View>
  );
}

function AboutLicensesSection() {
  return (
    <View class="w-full flex-col gap-2">
      <Text class="text-[12px] text-muted-foreground">
        {pick(
          "Qraft 使用的开源软件与许可（详情见各项目主页）",
          "Open-source software and licenses used by Qraft (see each project homepage)",
        )}
      </Text>
      <View class="w-full flex-col rounded-[14px] border border-border bg-card">
        <Each of={LICENSES} key={(item) => item.name}>
          {(item) => (
            <View class="w-full min-h-10 flex-row items-center gap-2 px-3 py-1.5 border-b border-border">
              <Text class="flex-1 text-[12px] font-medium text-foreground truncate">
                {item().name}
              </Text>
              <Text class="text-[12px] text-muted-foreground shrink-0">{item().license}</Text>
              <If when={!!item().homepage}>
                <Btn
                  variant="action"
                  onPress={() => void openUrl(item().homepage ?? "")}
                  accessibilityLabel={item().name}
                  class="h-6 px-1"
                >
                  <Icon name="external-link" size={12} />
                </Btn>
              </If>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

function AboutComponentsSection() {
  return (
    <View class="w-full flex-col gap-3">
      <Each of={COMPONENT_GROUPS} key={(group) => group.titleKey}>
        {(group) => (
          <View class="w-full flex-col gap-2">
            <Text class="text-[12px] font-medium text-muted-foreground">
              {t(group().titleKey)}
            </Text>
            <View class="w-full flex-col rounded-[14px] border border-border bg-card">
              <Each of={group().items} key={(item) => item.name}>
                {(item) => (
                  <View class="w-full min-h-10 flex-row items-center gap-2 px-3 py-1.5 border-b border-border">
                    <View class="flex-1 min-w-0 flex-col gap-0.5">
                      <View class="flex-row items-center gap-1.5">
                        <Text class="text-[12px] text-foreground truncate">{item().name}</Text>
                        <If when={!!item().version}>
                          <Text class="text-[11px] font-mono text-muted-foreground shrink-0">
                            {item().version}
                          </Text>
                        </If>
                      </View>
                      <If when={!!item().description}>
                        <Text class="text-[11px] text-muted-foreground truncate">
                          {item().description}
                        </Text>
                      </If>
                    </View>
                    <Text class="text-[12px] text-muted-foreground shrink-0">{item().license}</Text>
                    <If when={!!item().repo}>
                      <Btn
                        variant="action"
                        onPress={() => void openUrl(item().repo ?? "")}
                        accessibilityLabel={item().name}
                        class="h-6 px-1"
                        testID={`about-component-repo-${item().name}`}
                      >
                        <Icon name="file-code" size={12} />
                      </Btn>
                    </If>
                    <If when={!!item().homepage}>
                      <Btn
                        variant="action"
                        onPress={() => void openUrl(item().homepage ?? "")}
                        accessibilityLabel={item().name}
                        class="h-6 px-1"
                      >
                        <Icon name="external-link" size={12} />
                      </Btn>
                    </If>
                  </View>
                )}
              </Each>
            </View>
          </View>
        )}
      </Each>
      <Divider />
      <Text class="text-[12px] text-muted-foreground">{t("chrome.about.cap_data_body")}</Text>
    </View>
  );
}
