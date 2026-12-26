//! 侧栏：224 px 展开 / 56 px 图标栏。
//!
//! 结构对齐 GPUI：52 px 顶栏（折叠 + 搜索）、导航列表（所有工具 / 固定编辑器 /
//! 收藏 / 8 分类展开）、底部扩展 / 设置 / 关于。

import { Scroll, Text, View } from "nsh";
import { ContextMenu, MenuItem, MenuSeparator } from "nsh/base";

import type { CatalogEntry } from "./api";
import {
  categories,
  defaultToolId,
  displayCategoryLabel,
  displayName,
  find,
  search,
  visibleTools,
} from "./catalog";
import { pick, t, tFmt } from "./i18n";
import {
  collapsedForWindow,
  expandCategory,
  isFavorite,
  moveFavorite,
  openTool,
  requestPopout,
  setSidebarQuery,
  shell,
  showExtensions,
  showWelcome,
  toggleCategory,
  toggleFavorite,
  toggleOverlay,
  toggleSidebar,
} from "./state";
import { Btn, Field, Icon, Tip, motionMs, type TokenColor } from "./ui";
import { SIDEBAR_WIDTH } from "./tokens";

export function Sidebar() {
  return (
    <View
      class="h-full min-h-0 shrink-0 flex-col overflow-hidden border-r border-sidebar-border bg-sidebar text-sidebar-foreground"
      style={{ width: collapsedForWindow() ? 56 : SIDEBAR_WIDTH }}
      classList={{
        "w-14 items-center": collapsedForWindow(),
        "w-56": !collapsedForWindow(),
      }}
      role="navigation"
      accessibilityLabel={pick("主导航", "Main navigation")}
      testID="sidebar"
    >
      <If when={collapsedForWindow()} else={<SidebarExpanded />}>
        <SidebarRail />
      </If>
    </View>
  );
}

function ToggleButton(props: { rail: boolean }) {
  return (
    <Btn
      variant="icon"
      onPress={toggleSidebar}
      accessibilityLabel={t(props.rail ? "chrome.sidebar.expand" : "chrome.sidebar.collapse")}
      tooltip={<Tip text={t(props.rail ? "chrome.sidebar.expand" : "chrome.sidebar.collapse")} />}
      class="size-8 h-8 w-8"
      testID="sidebar-toggle"
    >
      <Icon name="menu" size={16} />
    </Btn>
  );
}

function SidebarExpanded() {
  return (
    <>
      <View class="h-[52px] shrink-0 w-full flex-row items-center gap-2 px-3">
        <ToggleButton rail={false} />
        <Field
          value={shell().sidebarQuery}
          onChange={setSidebarQuery}
          placeholder={t("chrome.sidebar.search_placeholder")}
          accessibilityLabel={t("chrome.sidebar.search_label")}
          class="flex-1 min-w-0"
          testID="sidebar-search"
        />
      </View>
      <SidebarList />
      <View class="shrink-0 w-full flex-col gap-[2px] px-1.5 py-1.5 border-t border-sidebar-border">
        <NavRow
          icon="puzzle"
          label={t("chrome.sidebar.manage_extensions")}
          active={shell().view === "extensions"}
          onPress={showExtensions}
          testID="sidebar-extensions"
        />
        <NavRow
          icon="settings"
          label={t("chrome.sidebar.settings")}
          active={shell().overlay === "settings"}
          onPress={() => toggleOverlay("settings")}
          testID="sidebar-settings"
        />
        <NavRow
          icon="info"
          label={t("chrome.sidebar.about")}
          active={shell().overlay === "about"}
          onPress={() => toggleOverlay("about")}
          testID="sidebar-about"
        />
      </View>
    </>
  );
}

function SidebarList() {
  const query = () => shell().sidebarQuery.trim();
  return (
    <View class="flex-1 min-h-0 w-full flex-col gap-[2px] px-2 pb-2 overflow-hidden">
      <If
        when={query() !== ""}
        else={<SidebarBrowse />}
      >
        <SidebarFiltered />
      </If>
    </View>
  );
}

function SidebarFiltered() {
  const results = () => search(shell().sidebarQuery);
  return (
    <If
      when={results().length > 0}
      else={
        <View class="px-2 py-6">
          <Text class="text-[12px] text-muted-foreground">
            {tFmt("chrome.sidebar.search_empty", [shell().sidebarQuery])}
          </Text>
        </View>
      }
    >
      <Scroll class="flex-1 min-h-0" wheelMomentum>
        <View class="flex-col gap-[2px]">
          <Each of={results()} key={(entry) => entry.id}>
            {(entry) => {
              const current = entry();
              return (
                <ToolRow
                  entry={current}
                  active={() =>
                    shell().view === "tool" && shell().currentTool === current.id
                  }
                  nested={false}
                />
              );
            }}
          </Each>
        </View>
      </Scroll>
    </If>
  );
}

function SidebarBrowse() {
  return (
    <Scroll class="flex-1 min-h-0" wheelMomentum>
      <View class="flex-col gap-[2px]">
        <NavRow
          icon="house"
          label={t("chrome.sidebar.tools")}
          active={shell().view === "welcome"}
          onPress={showWelcome}
          testID="sidebar-home"
        />
        <DefaultToolRow />
        <FavoritesRows />
        <Each of={categories()} key={(category) => category.id}>
          {(category) => {
            const info = category();
            const tools = () =>
              visibleTools().filter(
                (entry) => entry.category === info.id && entry.id !== defaultToolId(),
              );
            const expanded = () => shell().expandedCategories.includes(info.id);
            return (
              <If when={tools().length > 0}>
                <View class="flex-col gap-[2px]">
                  <CategoryRow
                    icon={info.icon}
                    label={displayCategoryLabel(info)}
                    expanded={expanded()}
                    onPress={() => toggleCategory(info.id)}
                    testID={`sidebar-category-${info.id}`}
                  />
                  <If when={expanded()}>
                    <Each of={tools()} key={(entry) => entry.id}>
                      {(entry) => {
                        const current = entry();
                        return (
                          <ToolRow
                            entry={current}
                            active={() =>
                              shell().view === "tool" && shell().currentTool === current.id
                            }
                            nested
                          />
                        );
                      }}
                    </Each>
                  </If>
                </View>
              </If>
            );
          }}
        </Each>
      </View>
    </Scroll>
  );
}

function DefaultToolRow() {
  const entry = find(defaultToolId());
  if (!entry) return null;
  return (
    <ToolRow
      entry={entry}
      active={() =>
        shell().view === "tool" && shell().currentTool === entry.id
      }
      nested={false}
    />
  );
}

function FavoritesRows() {
  const favorites = () =>
    shell()
      .favorites.map((id) => find(id))
      .filter((entry): entry is CatalogEntry => !!entry && !entry.special);
  return (
    <Each of={favorites()} key={(entry) => entry.id}>
      {(entry) => {
        const current = entry();
        return (
          <ToolRow
            entry={current}
            active={() =>
              shell().view === "tool" && shell().currentTool === current.id
            }
            nested={false}
          />
        );
      }}
    </Each>
  );
}

function rowColors(active: boolean): { bg: string; fg: TokenColor } {
  return active
    ? { bg: "bg-sidebar-accent", fg: "sidebar-accent-foreground" }
    : { bg: "", fg: "sidebar-foreground" };
}

function NavRow(props: {
  icon: string;
  label: string;
  active: boolean;
  onPress: () => void;
  testID?: string;
}) {
  const colors = rowColors(props.active);
  return (
    <View
      focusable
      role="button"
      class={`relative w-full h-8 flex-row items-center gap-2 rounded-[6px] ${colors.bg} hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring`}
      style={{ paddingLeft: 8, paddingRight: 8, transitionDuration: motionMs(167) }}
      onPress={props.onPress}
      accessibilityLabel={props.label}
      accessibilityState={{ selected: props.active }}
      testID={props.testID ?? `sidebar-nav-${props.label}`}
    >
      <Icon name={props.icon} size={16} color={colors.fg} />
      <View class="flex-1 min-w-0">
        <Text
          class={`text-[15px] truncate ${
            props.active ? "font-medium text-sidebar-accent-foreground" : "text-sidebar-foreground"
          }`}
        >
          {props.label}
        </Text>
      </View>
    </View>
  );
}

function CategoryRow(props: {
  icon: string;
  label: string;
  expanded: boolean;
  onPress: () => void;
  testID?: string;
}) {
  return (
    <View
      focusable
      role="button"
      class="relative w-full h-8 flex-row items-center gap-2 rounded-[6px] hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring"
      style={{ paddingLeft: 8, paddingRight: 8, transitionDuration: motionMs(167) }}
      onPress={props.onPress}
      accessibilityLabel={props.label}
      accessibilityState={{ expanded: props.expanded }}
      testID={props.testID}
    >
      <Icon name={props.icon} size={16} color="sidebar-foreground" />
      <View class="flex-1 min-w-0">
        <Text class="text-[15px] truncate text-sidebar-foreground">{props.label}</Text>
      </View>
      <Icon name={props.expanded ? "chevron-down" : "chevron-right"} size={14} />
    </View>
  );
}

function ToolRow(props: {
  entry: CatalogEntry;
  active: () => boolean;
  nested: boolean;
}) {
  const entry = props.entry;
  const favorite = () => isFavorite(entry.id);
  const favoriteIndex = () => shell().favorites.indexOf(entry.id);
  const row = (
    <View
      focusable
      role="button"
      class={`relative w-full h-8 flex-row items-center gap-2 rounded-[6px] hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring ${
        props.active() ? "bg-sidebar-accent" : ""
      }`}
      style={{
        paddingLeft: props.nested ? 28 : 8,
        paddingRight: 8,
        transitionDuration: motionMs(167),
      }}
      onPress={() => openTool(entry.id)}
      accessibilityLabel={displayName(entry)}
      accessibilityState={{ selected: props.active() }}
      testID={`sidebar-tool-${entry.id}`}
    >
      <Icon name={entry.icon} size={16} color={props.active() ? "sidebar-accent-foreground" : "sidebar-foreground"} />
      <View class="flex-1 min-w-0">
        <Text
          class={`text-[15px] truncate ${
            props.active()
              ? "font-medium text-sidebar-accent-foreground"
              : "text-sidebar-foreground"
          }`}
        >
          {displayName(entry)}
        </Text>
      </View>
      <If when={!entry.special && entry.id !== defaultToolId()}>
        <Btn
          variant="icon"
          onPress={() => toggleFavorite(entry.id)}
          accessibilityLabel={t("收藏 / 取消收藏")}
          tooltip={<Tip text={t("收藏 / 取消收藏")} />}
          class="size-[22px] h-[22px] w-[22px] shrink-0"
        >
          <Icon name="star" size={14} color={favorite() ? "primary" : "muted-foreground"} />
        </Btn>
      </If>
    </View>
  );
  if (entry.special) return row;
  return (
    <ContextMenu
      trigger={row}
      header={
        <Text class="px-2 pb-1 text-[12px] font-medium text-foreground truncate">
          {displayName(entry)}
        </Text>
      }
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md min-w-[170px]"
    >
      <View class="flex-col">
        <MenuItem
          onSelect={() => requestPopout(entry.id)}
          class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
          testID={`sidebar-ctx-popout-${entry.id}`}
        >
          <Text class="text-[12px] text-popover-foreground">
            {pick("在新窗口打开", "Open in new window")}
          </Text>
        </MenuItem>
        <MenuSeparator class="my-1 h-px w-full bg-border" />
        <If when={entry.id !== defaultToolId()}>
          <MenuItem
            onSelect={() => toggleFavorite(entry.id)}
            class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
            testID={`sidebar-ctx-favorite-${entry.id}`}
          >
            <Text class="text-[12px] text-popover-foreground">
              {favorite() ? pick("取消收藏", "Remove from favorites") : pick("收藏", "Add to favorites")}
            </Text>
          </MenuItem>
        </If>
        <If when={favorite()}>
          <MenuItem
            disabled={favoriteIndex() <= 0}
            onSelect={() => moveFavorite(entry.id, "up")}
            class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
            testID={`sidebar-ctx-move-up-${entry.id}`}
          >
            <Text class="text-[12px] text-popover-foreground">
              {pick("收藏上移", "Move favorite up")}
            </Text>
          </MenuItem>
          <MenuItem
            disabled={favoriteIndex() >= shell().favorites.length - 1}
            onSelect={() => moveFavorite(entry.id, "down")}
            class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
            testID={`sidebar-ctx-move-down-${entry.id}`}
          >
            <Text class="text-[12px] text-popover-foreground">
              {pick("收藏下移", "Move favorite down")}
            </Text>
          </MenuItem>
        </If>
      </View>
    </ContextMenu>
  );
}

/* ------------------------------- 折叠图标栏 ------------------------------- */

function SidebarRail() {
  return (
    <>
      <View class="h-12 shrink-0 w-full items-center justify-center">
        <ToggleButton rail />
      </View>
      <Scroll class="flex-1 min-h-0" wheelMomentum>
        <View class="w-full flex-col items-center gap-[2px] py-1">
          <RailButton
            icon="house"
            label={t("chrome.sidebar.tools")}
            active={shell().view === "welcome"}
            onPress={showWelcome}
          />
          <RailDefaultTool />
          <View class="my-1 h-px w-6 bg-sidebar-border" />
          <Each of={categories()} key={(category) => category.id}>
            {(category) => {
              const info = category();
              return (
                <RailButton
                  icon={info.icon}
                  label={displayCategoryLabel(info)}
                  active={shell().expandedCategories.includes(info.id)}
                  testID={`rail-category-${info.id}`}
                  onPress={() => {
                    if (shell().sidebarCollapsed) toggleSidebar();
                    expandCategory(info.id);
                  }}
                />
              );
            }}
          </Each>
        </View>
      </Scroll>
      <View class="shrink-0 w-full flex-col items-center gap-[2px] py-1.5 border-t border-sidebar-border">
        <RailButton
          icon="settings"
          label={t("chrome.sidebar.settings")}
          active={shell().overlay === "settings"}
          onPress={() => toggleOverlay("settings")}
        />
        <RailButton
          icon="info"
          label={t("chrome.sidebar.about")}
          active={shell().overlay === "about"}
          onPress={() => toggleOverlay("about")}
        />
      </View>
    </>
  );
}

function RailDefaultTool() {
  const entry = find(defaultToolId());
  if (!entry) return null;
  return (
    <RailButton
      icon={entry.icon}
      label={displayName(entry)}
      active={shell().view === "tool" && shell().currentTool === entry.id}
      onPress={() => openTool(entry.id)}
    />
  );
}

function RailButton(props: {
  icon: string;
  label: string;
  active: boolean;
  onPress: () => void;
  testID?: string;
}) {
  return (
    <Btn
      variant="icon"
      onPress={props.onPress}
      accessibilityLabel={props.label}
      accessibilityState={{ selected: props.active }}
      tooltip={<Tip text={props.label} />}
      testID={props.testID}
      class={`size-9 h-9 w-9 rounded-[6px] ${
        props.active ? "bg-sidebar-accent" : ""
      } hover:bg-accent active:bg-secondary`}
    >
      <Icon name={props.icon} size={16} color="sidebar-foreground" />
    </Btn>
  );
}
