//! 工作区共享控件：工具头、文档标签条、工具栏、紧凑动作按钮、状态栏与关闭确认条。

import {
  PanResponder,
  Scroll,
  Text,
  View,
  effect,
  signal,
  type JSX,
  type PanResponderInstance,
  type ScrollRef,
} from "nsh";
import { Button, ContextMenu, MenuItem, MenuSeparator } from "nsh/base";

import type { CatalogEntry } from "./api";
import { defaultToolId, displayDescription, displayName } from "./catalog";
import { pick, t, tFmt } from "./i18n";
import {
  isFavorite,
  requestPopout,
  toggleFavorite,
} from "./state";
import { Btn, Icon, Tip, motionMs } from "./ui";

/** 工具页头部：图标 + 名称 / 描述 + 收藏 + 弹窗 + 调用方附加动作。 */
export function ToolHeader(props: { entry: CatalogEntry; extra?: JSX.Element }) {
  const entry = props.entry;
  return (
    <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border">
      <View class="size-7 shrink-0 items-center justify-center rounded-[7px] border border-border bg-surface-2">
        <Icon name={entry.icon} size={15} color="ink-2" />
      </View>
      <View class="flex-1 min-w-0 flex-col gap-[1px]">
        <Text class="text-[15px] font-semibold text-foreground truncate">{displayName(entry)}</Text>
        <Text class="text-[12px] text-muted-foreground truncate">{displayDescription(entry)}</Text>
      </View>
      <View class="flex-row items-center gap-1">
        <If when={entry.id !== defaultToolId()}>
          <Btn
            variant="icon"
            accessibilityLabel={t("收藏 / 取消收藏")}
            tooltip={<Tip text={t("收藏 / 取消收藏")} />}
            onPress={() => toggleFavorite(entry.id)}
            class="size-[30px] h-[30px] w-[30px]"
          >
            <Icon
              name="star"
              size={16}
              color={isFavorite(entry.id) ? "primary" : "muted-foreground"}
            />
          </Btn>
        </If>
        {props.extra}
        <If when={!entry.special}>
          <Btn
            variant="icon"
            accessibilityLabel={t("在新窗口打开")}
            tooltip={<Tip text={t("在新窗口打开")} />}
            onPress={() => requestPopout(entry.id)}
            class="size-[30px] h-[30px] w-[30px]"
            testID="tool-popout"
          >
            <Icon name="external-link" size={16} />
          </Btn>
        </If>
      </View>
    </View>
  );
}

export interface TabItem {
  id: number;
  title: string;
  dirty?: boolean;
  pinned?: boolean;
  icon?: string;
}

const tabDragId = signal<number | null>(null);

/** 文档标签条：点击切换、关闭按钮、脏标记、右键菜单（固定/重命名/移动/关闭）、中键关闭与拖拽排序；
 *  标签溢出时横向滚动，激活标签变更自动滚入可视区，尾部「新建」按钮固定不随滚动。 */
export function TabStrip(props: {
  tabs: TabItem[];
  active: number;
  onSelect: (id: number) => void;
  onClose?: (id: number) => void;
  onCloseOthers?: (id: number) => void;
  onCloseRight?: (id: number) => void;
  onCloseSaved?: () => void;
  onCloseAll?: () => void;
  onTogglePin?: (id: number) => void;
  onRename?: (id: number) => void;
  onMove?: (id: number, direction: -1 | 1) => void;
  onReorder?: (id: number, targetIndex: number) => void;
  onSave?: (id: number) => void;
  onHistory?: (id: number) => void;
  onReveal?: (id: number) => void;
  onCopyPath?: (id: number) => void;
  /** 标签是否有可定位/可复制的本地路径（无路径时禁用相应菜单项）。 */
  hasPath?: (id: number) => boolean;
  /** 标签条尾部的「新建」按钮（多文档视图用）。 */
  onNew?: () => void;
  newTestID?: string;
}) {
  const dragWidths: number[] = [];
  const dragOffsets: number[] = [];
  let scrollRef!: ScrollRef;
  const responders = new Map<number, PanResponderInstance>();
  const scrollActiveIntoView = (): void => {
    const index = props.tabs.findIndex((tab) => tab.id === props.active);
    const offset = index >= 0 ? dragOffsets[index] : undefined;
    if (offset === undefined) return;
    scrollRef?.scrollTo({ x: Math.max(0, offset - 48), animated: true });
  };
  effect(() => {
    const activeId = props.active;
    const count = props.tabs.length;
    if (activeId >= 0 && count > 0) scrollActiveIntoView();
  });
  const finishDrag = (id: number, dx: number): void => {
    const tabs = props.tabs;
    const from = tabs.findIndex((item) => item.id === id);
    if (from >= 0 && props.onReorder && Math.abs(dx) > 8) {
      let target = from;
      if (dx > 0) {
        let acc = 0;
        for (let i = from + 1; i < tabs.length; i += 1) {
          acc += dragWidths[i] ?? 150;
          if (dx > acc) target = i;
          else break;
        }
      } else {
        let acc = 0;
        for (let i = from - 1; i >= 0; i -= 1) {
          acc += dragWidths[i] ?? 150;
          if (-dx > acc) target = i;
          else break;
        }
      }
      if (target !== from) props.onReorder(id, target);
    }
    tabDragId.set(null);
  };
  const responderFor = (id: number): PanResponderInstance => {
    const existing = responders.get(id);
    if (existing) return existing;
    const created = PanResponder.create({
      onMoveShouldSetPanResponder: (_event, gesture) => Math.abs(gesture.dx) > 6,
      onPanResponderGrant: () => tabDragId.set(id),
      onPanResponderRelease: (_event, gesture) => finishDrag(id, gesture.dx),
      onPanResponderTerminate: () => tabDragId.set(null),
      onPanResponderTerminationRequest: () => true,
    });
    responders.set(id, created);
    return created;
  };
  return (
    <View
      class="h-[34px] shrink-0 w-full flex-row items-center border-b border-border bg-muted"
      role="tablist"
      testID="tab-strip"
    >
      <Scroll
        horizontal
        ref={scrollRef}
        scrollbar={false}
        fadingEdgeLength={12}
        class="flex-1 min-w-0 h-[34px]"
        contentClass="h-[34px] flex-row items-center gap-[2px] px-2"
        testID="tab-strip-scroll"
      >
      <Each of={props.tabs} key={(tab) => tab.id}>
        {(tab) => {
          const index = () => props.tabs.findIndex((item) => item.id === tab().id);
          const pan = responderFor(tab().id);
          const body = (
            <View
              {...pan.panHandlers}
              onLayout={({ bounds }) => {
                dragWidths[index()] = bounds.size.width;
                dragOffsets[index()] = bounds.origin.x;
                if (props.active === tab().id) scrollActiveIntoView();
              }}
              classList={{ "border-primary": tabDragId() === tab().id }}
              class={`h-7 min-w-0 max-w-[220px] flex-row items-center gap-1 rounded-[6px] border ${
                props.active === tab().id
                  ? "border-card-hover-border bg-sidebar-accent text-foreground"
                  : "border-transparent text-muted-foreground"
              } hover:bg-accent transition-colors focus-visible:ring-2 focus-visible:ring-ring`}
              style={{ transitionDuration: motionMs(167) }}
              onPress={() => props.onSelect(tab().id)}
              onAuxClick={(event) => {
                if (event.button === "middle") props.onClose?.(tab().id);
              }}
              role="tab"
              focusable
              accessibilityState={{ selected: props.active === tab().id }}
              accessibilityLabel={tab().title}
              testID={`tab-item-${index()}`}
            >
              {tab().icon ? (
                <Icon name={tab().icon ?? ""} size={12} color="muted-foreground" />
              ) : null}
              <View
                class={`flex-1 min-w-0 flex-row items-center gap-1 ${
                  tab().icon ? "" : "pl-1.5"
                } ${props.onClose ? "pr-0.5" : "pr-1.5"}`}
              >
                <Text
                  class={`text-[12px] truncate ${
                    props.active === tab().id
                      ? "font-medium text-foreground"
                      : "text-muted-foreground"
                  }`}
                >
                  {tab().title}
                </Text>
                {tab().pinned ? <Icon name="star" size={10} color="primary" /> : null}
                {tab().dirty ? <View class="size-1.5 shrink-0 rounded-full bg-primary" /> : null}
              </View>
              {props.onClose ? (
                <Button
                  onPress={() => props.onClose?.(tab().id)}
                  accessibilityLabel={t("关闭")}
                  testID={`tab-close-${index()}`}
                  class="flex-row items-center justify-center size-5 mr-1 rounded-[6px] hover:bg-accent"
                >
                  <Icon name="x" size={12} />
                </Button>
              ) : null}
            </View>
          );
          return props.onTogglePin ||
            props.onRename ||
            props.onMove ||
            props.onClose ||
            props.onCloseOthers ||
            props.onCloseRight ||
            props.onCloseSaved ||
            props.onCloseAll ||
            props.onSave ||
            props.onHistory ||
            props.onReveal ||
            props.onCopyPath ? (
            <ContextMenu
              trigger={body}
              header={
                <Text class="px-2 pb-1 text-[12px] font-medium text-foreground truncate">
                  {tab().title}
                </Text>
              }
              popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md min-w-[160px]"
            >
              <View class="flex-col">
                {props.onTogglePin ? (
                  <MenuItem
                    onSelect={() => props.onTogglePin?.(tab().id)}
                    class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                    testID={`tab-ctx-pin-${tab().id}`}
                  >
                    <Text class="text-[12px] text-popover-foreground">
                      {tab().pinned ? pick("取消固定", "Unpin") : pick("固定标签", "Pin tab")}
                    </Text>
                  </MenuItem>
                ) : null}
                {props.onRename ? (
                  <MenuItem
                    onSelect={() => props.onRename?.(tab().id)}
                    class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                    testID={`tab-ctx-rename-${tab().id}`}
                  >
                    <Text class="text-[12px] text-popover-foreground">
                      {pick("重命名", "Rename")}
                    </Text>
                  </MenuItem>
                ) : null}
                {props.onMove ? (
                  <>
                    <MenuItem
                      disabled={index() <= 0 || index() < pinnedCount(props.tabs)}
                      onSelect={() => props.onMove?.(tab().id, -1)}
                      class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
                      testID={`tab-ctx-move-left-${tab().id}`}
                    >
                      <Text class="text-[12px] text-popover-foreground">
                        {pick("左移", "Move left")}
                      </Text>
                    </MenuItem>
                    <MenuItem
                      disabled={index() < 0 || index() >= props.tabs.length - 1}
                      onSelect={() => props.onMove?.(tab().id, 1)}
                      class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
                      testID={`tab-ctx-move-right-${tab().id}`}
                    >
                      <Text class="text-[12px] text-popover-foreground">
                        {pick("右移", "Move right")}
                      </Text>
                    </MenuItem>
                  </>
                ) : null}
                {props.onClose ? (
                  <>
                    <MenuSeparator class="my-1 h-px w-full bg-border" />
                    <MenuItem
                      onSelect={() => props.onClose?.(tab().id)}
                      class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                      testID={`tab-ctx-close-${tab().id}`}
                    >
                      <Text class="text-[12px] text-popover-foreground">
                        {pick("关闭", "Close")}
                      </Text>
                    </MenuItem>
                  </>
                ) : null}
                {props.onCloseOthers ? (
                  <MenuItem
                    onSelect={() => props.onCloseOthers?.(tab().id)}
                    class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                    testID={`tab-ctx-close-others-${tab().id}`}
                  >
                    <Text class="text-[12px] text-popover-foreground">
                      {pick("关闭其他", "Close Others")}
                    </Text>
                  </MenuItem>
                ) : null}
                {props.onCloseRight ? (
                  <MenuItem
                    disabled={index() >= props.tabs.length - 1}
                    onSelect={() => props.onCloseRight?.(tab().id)}
                    class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
                    testID={`tab-ctx-close-right-${tab().id}`}
                  >
                    <Text class="text-[12px] text-popover-foreground">
                      {pick("关闭右侧", "Close Right")}
                    </Text>
                  </MenuItem>
                ) : null}
                {props.onCloseSaved ? (
                  <MenuItem
                    onSelect={() => props.onCloseSaved?.()}
                    class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                    testID="tab-ctx-close-saved"
                  >
                    <Text class="text-[12px] text-popover-foreground">
                      {pick("关闭已保存", "Close Saved")}
                    </Text>
                  </MenuItem>
                ) : null}
                {props.onCloseAll ? (
                  <MenuItem
                    onSelect={() => props.onCloseAll?.()}
                    class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                    testID="tab-ctx-close-all"
                  >
                    <Text class="text-[12px] text-popover-foreground">
                      {pick("全部关闭", "Close All")}
                    </Text>
                  </MenuItem>
                ) : null}
                {props.onReveal || props.onCopyPath ? (
                  <>
                    <MenuSeparator class="my-1 h-px w-full bg-border" />
                    {props.onReveal ? (
                      <MenuItem
                        disabled={!(props.hasPath ? props.hasPath(tab().id) : true)}
                        onSelect={() => props.onReveal?.(tab().id)}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
                        testID={`tab-ctx-reveal-${tab().id}`}
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("在资源管理器中显示", "Reveal in Explorer")}
                        </Text>
                      </MenuItem>
                    ) : null}
                    {props.onCopyPath ? (
                      <MenuItem
                        disabled={!(props.hasPath ? props.hasPath(tab().id) : true)}
                        onSelect={() => props.onCopyPath?.(tab().id)}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
                        testID={`tab-ctx-copy-path-${tab().id}`}
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("复制路径", "Copy Path")}
                        </Text>
                      </MenuItem>
                    ) : null}
                  </>
                ) : null}
                {props.onSave || props.onHistory ? (
                  <>
                    <MenuSeparator class="my-1 h-px w-full bg-border" />
                    {props.onSave ? (
                      <MenuItem
                        onSelect={() => props.onSave?.(tab().id)}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                        testID={`tab-ctx-save-${tab().id}`}
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("保存", "Save")}
                        </Text>
                      </MenuItem>
                    ) : null}
                    {props.onHistory ? (
                      <MenuItem
                        disabled={!(props.hasPath ? props.hasPath(tab().id) : true)}
                        onSelect={() => props.onHistory?.(tab().id)}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent disabled:opacity-40"
                        testID={`tab-ctx-history-${tab().id}`}
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("历史版本", "History")}
                        </Text>
                      </MenuItem>
                    ) : null}
                  </>
                ) : null}
              </View>
            </ContextMenu>
          ) : (
            body
          );
        }}
      </Each>
      </Scroll>
      {props.onNew ? (
        <Button
          onPress={() => props.onNew?.()}
          accessibilityLabel={t("新建")}
          testID={props.newTestID ?? "tab-new"}
          class="h-6 w-6 ml-1 mr-2 flex-row items-center justify-center rounded-[6px] hover:bg-accent"
        >
          <Icon name="plus" size={13} />
        </Button>
      ) : null}
    </View>
  );
}

function pinnedCount(tabs: TabItem[]): number {
  return tabs.filter((tab) => tab.pinned).length;
}

/** 工作区工具栏容器（40 px 高）。 */
export function WorkspaceToolbar(props: { children?: JSX.Element | JSX.Element[] }) {
  return (
    <View class="min-h-10 shrink-0 w-full flex-row flex-wrap items-center gap-1 px-3 py-1 border-b border-border">
      {props.children}
    </View>
  );
}

/** 工具栏紧凑按钮（28 px 高，图标 14 px + 文本 12 px）。 */
export function ActionButton(props: {
  label?: string;
  icon?: string;
  onPress?: () => void;
  active?: boolean;
  testID?: string;
  class?: string;
  accessibilityLabel?: string;
}) {
  return (
    <Btn
      variant="action"
      onPress={props.onPress}
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      class={`h-7 px-2 ${props.active ? "bg-sidebar-accent" : ""} ${props.class ?? ""}`}
    >
      {props.icon ? <Icon name={props.icon} size={14} color="muted-foreground" /> : null}
      {props.label ? <Text class="text-[12px] text-foreground">{props.label}</Text> : null}
    </Btn>
  );
}

/** 底部状态栏（26 px 高，等宽数字）。 */
export function StatusBar(props: { left: string; right: string }) {
  return (
    <View class="h-[26px] shrink-0 w-full flex-row items-center justify-between gap-2 px-3 border-t border-border bg-card">
      <Text class="flex-1 min-w-0 text-[12px] font-mono text-muted-foreground truncate" testID="workspace-status-left">
        {props.left}
      </Text>
      <Text class="shrink-0 max-w-[55%] text-[12px] font-mono text-muted-foreground truncate" testID="workspace-status-right">
        {props.right}
      </Text>
    </View>
  );
}

/** 脏关闭确认条：保存并关闭 / 不保存 / 取消；批量关闭（Close All）隐藏保存按钮。 */
export function CloseConfirmBar(props: {
  title: string;
  hideSave?: boolean;
  onSaveClose: () => void;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  return (
    <View
      class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary"
      testID="close-confirm-bar"
    >
      <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
        {tFmt("是否保存对 {{count}} 的更改？", [props.title])}
      </Text>
      {props.hideSave ? null : (
        <Btn variant="primary" onPress={props.onSaveClose} class="h-7">
          <Text class="text-[12px] text-primary-foreground">{t("保存并关闭")}</Text>
        </Btn>
      )}
      <ActionButton label={t("不保存")} onPress={props.onDiscard} />
      <ActionButton label={t("取消")} onPress={props.onCancel} />
    </View>
  );
}

/** 通用工作区卡片外壳：头部 + 正文。 */
export function WorkspaceShell(props: { entry: CatalogEntry; children?: JSX.Element | JSX.Element[] }) {
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      {props.children}
    </View>
  );
}

/** 面板内标题栏（28 px，内容区上方）；`wrap` 时动作区在窄宽度换行，避免右侧按钮被裁切。 */
export function PanelHeader(props: {
  title: string;
  children?: JSX.Element | JSX.Element[];
  wrap?: boolean;
}) {
  return (
    <View
      class={`${props.wrap ? "min-h-7 py-1" : "h-7"} shrink-0 w-full flex-row items-center justify-between gap-1.5 border-b border-input px-1.5`}
    >
      <Text
        class={`min-w-0 text-[12px] font-medium text-foreground truncate ${props.wrap ? "shrink-0" : "flex-1"}`}
      >
        {props.title}
      </Text>
      {props.children ? (
        <View
          class={`flex-row items-center gap-1 ${props.wrap ? "flex-1 min-w-0 flex-wrap justify-end" : ""}`}
        >
          {props.children}
        </View>
      ) : null}
    </View>
  );
}

/** 小字号计数文本（等宽）。 */
export function MonoMeta(props: { children: string; class?: string }) {
  return (
    <Text class={`text-[11px] font-mono text-muted-foreground ${props.class ?? ""}`}>
      {props.children}
    </Text>
  );
}
