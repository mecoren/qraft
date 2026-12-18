//! 工作区共享控件：工具头、文档标签条、工具栏、紧凑动作按钮、状态栏与关闭确认条。

import { Text, View, type JSX } from "nsh";
import { Button } from "nsh/base";

import type { CatalogEntry } from "./api";
import { displayDescription, displayName } from "./catalog";
import { t, tFmt } from "./i18n";
import {
  isFavorite,
  requestPopout,
  toggleFavorite,
} from "./state";
import { Btn, Icon, motionMs } from "./ui";

/** 工具页头部：图标 + 名称 / 描述 + 收藏 + 弹窗 + 调用方附加动作。 */
export function ToolHeader(props: { entry: CatalogEntry; extra?: JSX.Element }) {
  const entry = props.entry;
  return (
    <View class="h-12 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border">
      <View class="size-7 shrink-0 items-center justify-center rounded-[7px] border border-border bg-surface-2">
        <Icon name={entry.icon} size={15} color="ink-2" />
      </View>
      <View class="flex-1 min-w-0 flex-col gap-[1px]">
        <Text class="text-[15px] font-semibold text-foreground">{displayName(entry)}</Text>
        <Text class="text-[12px] text-muted-foreground truncate">{displayDescription(entry)}</Text>
      </View>
      <View class="flex-row items-center gap-1">
        <Btn
          variant="icon"
          accessibilityLabel={t("收藏 / 取消收藏")}
          onPress={() => toggleFavorite(entry.id)}
          class="size-[30px] h-[30px] w-[30px]"
        >
          <Icon
            name="star"
            size={16}
            color={isFavorite(entry.id) ? "primary" : "muted-foreground"}
          />
        </Btn>
        {props.extra}
        <Btn
          variant="icon"
          accessibilityLabel={t("在新窗口打开")}
          onPress={() => requestPopout(entry.id)}
          class="size-[30px] h-[30px] w-[30px]"
        >
          <Icon name="external-link" size={16} />
        </Btn>
      </View>
    </View>
  );
}

export interface TabItem {
  id: number;
  title: string;
  dirty?: boolean;
}

/** 文档标签条：点击切换、可选关闭按钮、脏标记圆点。 */
export function TabStrip(props: {
  tabs: TabItem[];
  active: number;
  onSelect: (id: number) => void;
  onClose?: (id: number) => void;
}) {
  return (
    <View class="h-[34px] shrink-0 w-full flex-row items-center gap-[2px] px-2 border-b border-border bg-muted">
      <Each of={props.tabs} key={(tab) => tab.id}>
        {(tab) => (
          <View
            class={`h-7 min-w-0 max-w-[220px] flex-row items-center gap-1 rounded-[6px] border ${
              props.active === tab().id
                ? "border-card-hover-border bg-sidebar-accent text-foreground"
                : "border-transparent text-muted-foreground"
            } hover:bg-accent transition-colors`}
            style={{ transitionDuration: motionMs(167) }}
            onPress={() => props.onSelect(tab().id)}
            accessibilityLabel={tab().title}
          >
            <View
              class={`flex-1 min-w-0 flex-row items-center gap-1 pl-1.5 ${
                props.onClose ? "pr-0.5" : "pr-1.5"
              }`}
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
              {tab().dirty ? <View class="size-1.5 shrink-0 rounded-full bg-primary" /> : null}
            </View>
            {props.onClose ? (
              <Button
                onPress={() => props.onClose?.(tab().id)}
                accessibilityLabel={t("关闭")}
                class="flex-row items-center justify-center size-5 mr-1 rounded-[6px] hover:bg-accent"
              >
                <Icon name="x" size={12} />
              </Button>
            ) : null}
          </View>
        )}
      </Each>
    </View>
  );
}

/** 工作区工具栏容器（40 px 高）。 */
export function WorkspaceToolbar(props: { children?: JSX.Element | JSX.Element[] }) {
  return (
    <View class="h-10 shrink-0 w-full flex-row items-center gap-1 px-3 border-b border-border">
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
      <Text class="text-[12px] font-mono text-muted-foreground truncate">{props.left}</Text>
      <Text class="text-[12px] font-mono text-muted-foreground truncate">{props.right}</Text>
    </View>
  );
}

/** 脏关闭确认条：保存并关闭 / 不保存 / 取消。 */
export function CloseConfirmBar(props: {
  title: string;
  onSaveClose: () => void;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  return (
    <View class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-secondary">
      <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
        {tFmt("是否保存对 {{count}} 的更改？", [props.title])}
      </Text>
      <Btn variant="primary" onPress={props.onSaveClose} class="h-7">
        <Text class="text-[12px] text-primary-foreground">{t("保存并关闭")}</Text>
      </Btn>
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

/** 面板内标题栏（28 px，内容区上方）。 */
export function PanelHeader(props: { title: string; children?: JSX.Element | JSX.Element[] }) {
  return (
    <View class="h-7 shrink-0 w-full flex-row items-center justify-between gap-1.5 border-b border-input px-1.5">
      <Text class="flex-1 min-w-0 text-[12px] font-medium text-foreground truncate">
        {props.title}
      </Text>
      {props.children ? <View class="flex-row items-center gap-1">{props.children}</View> : null}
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
