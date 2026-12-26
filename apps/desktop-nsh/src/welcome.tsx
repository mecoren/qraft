//! 欢迎页：紧凑品牌栏 + 页标题/统计元信息 + 分组工具列表。
//!
//! Linear 设计语言：工具行是「28pt 图标盒 + 15pt 名称 + 14pt 单行副标题」；
//! 分组靠 22pt 留白与小号组标题分隔，整屏只保留少量 indigo 主操作。

import { Scroll, Text, View, computed, openUrl, windowSize } from "nsh";

import { categories, displayCategoryLabel, displayDescription, displayName, find, tools, byCategory } from "./catalog";
import type { CatalogEntry } from "./api";
import { t } from "./i18n";
import { collapsedForWindow, openTool, shell, version } from "./state";
import { Btn, Icon, motionMs } from "./ui";
import { TOOL_CARD_HOVER_MS, WELCOME_PADDING_X } from "./tokens";

const ISSUES_URL = "https://github.com/mecoren/qraft/issues/new";

function gridRowWidth(): number {
  const sidebar = collapsedForWindow() ? 56 : 224;
  const content = Math.max(288, windowSize().width - sidebar - WELCOME_PADDING_X * 2);
  const columns = Math.min(4, Math.max(1, Math.floor((content + 8) / 360)));
  return Math.max(200, (content - 8 * (columns - 1)) / columns - 2);
}

/** 行宽随窗口尺寸/侧栏折叠变化，全部工具行共享同一缓存值。 */
const rowWidthCached = computed(gridRowWidth);

export function WelcomePage() {
  return (
    <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
      <View class="w-full flex-col px-5 pt-[22px] pb-4">
        <Hero />
        <RecentSection />
        <FavoriteSection />
        <Each of={categories()} key={(category) => category.id}>
          {(category) => {
            const items = () => byCategory(category().id);
            return (
              <If when={items().length > 0}>
                <>
                  <GroupHeading
                    icon={category().icon}
                    label={displayCategoryLabel(category())}
                    count={items().length}
                  />
                  <ToolGrid entries={items()} scope="tool" />
                </>
              </If>
            );
          }}
        </Each>
        <Feedback />
      </View>
    </Scroll>
  );
}

function Hero() {
  return (
    <View class="w-full flex-col gap-1.5 pb-5">
      <View class="flex-row items-center gap-2.5">
        <View class="size-7 shrink-0 items-center justify-center rounded-[7px] border border-border bg-surface-2">
          <Icon name="code-xml" size={15} color="ink-2" />
        </View>
        <Text class="text-[26px] font-medium text-foreground">{t("chrome.welcome.greeting")}</Text>
        <Text class="text-[11px] font-mono text-ink-3 ml-1">{`v${version}`}</Text>
      </View>
      <Text class="text-[15px] text-ink-2">{t("chrome.welcome.tagline")}</Text>
      <View class="flex-row flex-wrap items-center gap-x-[18px] gap-y-1 mt-2.5">
        <InlineStat value={String(tools().length)} label={t("工具")} />
        <InlineStat value={String(shell().favorites.length)} label={t("收藏")} />
        <InlineStat value={String(shell().recents.length)} label={t("最近")} />
        <InlineStat value={String(categories().length)} label={t("分类")} />
      </View>
    </View>
  );
}

function InlineStat(props: { value: string; label: string }) {
  return (
    <View class="flex-row items-center gap-1">
      <Text class="text-[15px] font-medium text-foreground">{props.value}</Text>
      <Text class="text-[12px] font-medium text-ink-3">{props.label}</Text>
    </View>
  );
}

function GroupHeading(props: { icon: string; label: string; count: number }) {
  return (
    <View class="flex-row items-center gap-2 mt-[22px] mb-2">
      <Icon name={props.icon} size={12} color="ink-3" />
      <Text class="text-[13px] font-medium text-ink-2">{props.label}</Text>
      <Text class="text-[13px] font-medium text-ink-3 ml-0.5">{String(props.count)}</Text>
    </View>
  );
}

function ToolGrid(props: { entries: CatalogEntry[]; scope: "recent" | "favorite" | "tool" }) {
  return (
    <View class="w-full flex-row flex-wrap gap-2">
      <Each of={props.entries} key={(entry) => entry.id}>
        {(entry) => <ToolRow entry={entry()} scope={props.scope} />}
      </Each>
    </View>
  );
}

function ToolRow(props: { entry: CatalogEntry; scope: "recent" | "favorite" | "tool" }) {
  const entry = props.entry;
  return (
    <View
      focusable
      role="button"
      class="h-12 min-w-0 shrink-0 flex-row items-center gap-3 px-1.5 rounded-[7px] hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring"
      style={{
        width: rowWidthCached(),
        transitionDuration: motionMs(TOOL_CARD_HOVER_MS),
      }}
      onPress={() => openTool(entry.id)}
      accessibilityLabel={displayName(entry)}
      testID={`welcome-${props.scope}-${entry.id}`}
    >
      <View class="size-7 shrink-0 items-center justify-center rounded-[7px] bg-surface-2">
        <Icon name={entry.icon} size={15} color="ink-2" />
      </View>
      <View class="flex-1 min-w-0 flex-col gap-[1px]">
        <Text class="text-[15px] font-semibold text-foreground truncate">
          {displayName(entry)}
        </Text>
        <Text class="text-[14px] text-ink-2 truncate">{displayDescription(entry)}</Text>
      </View>
    </View>
  );
}

function RecentSection() {
  const recents = () =>
    shell()
      .recents.map((id) => find(id))
      .filter((entry): entry is CatalogEntry => !!entry && !entry.special)
      .slice(0, 6);
  return (
    <If when={recents().length > 0}>
      <>
        <GroupHeading icon="clock" label={t("chrome.welcome.section_recents")} count={recents().length} />
        <ToolGrid entries={recents()} scope="recent" />
      </>
    </If>
  );
}

function FavoriteSection() {
  const favorites = () =>
    shell()
      .favorites.map((id) => find(id))
      .filter((entry): entry is CatalogEntry => !!entry);
  return (
    <If when={favorites().length > 0}>
      <>
        <GroupHeading icon="heart" label={t("chrome.welcome.section_favorites")} count={favorites().length} />
        <ToolGrid entries={favorites()} scope="favorite" />
      </>
    </If>
  );
}

function Feedback() {
  return (
    <View class="w-full mt-[22px] pt-3.5 flex-row items-center justify-between gap-4 border-t border-border">
      <View class="flex-row items-center gap-2">
        <Icon name="info" size={14} color="ink-3" />
        <Text class="text-[12px] font-medium text-ink-2">{t("chrome.welcome.feedback")}</Text>
      </View>
      <Btn
        variant="ghost"
        onPress={() => void openUrl(ISSUES_URL)}
        class="h-7 px-2.5 border border-border"
      >
        <Text class="text-[12px] font-medium text-foreground">
          {t("chrome.welcome.propose_idea")}
        </Text>
      </Btn>
    </View>
  );
}
