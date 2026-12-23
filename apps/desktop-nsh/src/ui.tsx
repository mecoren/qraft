//! 自绘 UI 基座：Linear 设计语言的按钮、输入框、开关、分段控件、弹层卡片与图标。
//! 只依赖 `nsh` 原语与 `nsh/base` 无外观行为组件，颜色全部走主题 token。

import { Image, Text, View, effect, reduceMotion, token, type JSX, type ViewRef } from "nsh";
import { Button, Input, Switch, Tooltip } from "nsh/base";

import { iconDataUri } from "./icons";
import { searchAnchor, shell } from "./state";

export type TokenColor =
  | "foreground"
  | "background"
  | "card"
  | "card-foreground"
  | "popover"
  | "primary"
  | "primary-foreground"
  | "secondary"
  | "secondary-foreground"
  | "muted"
  | "muted-foreground"
  | "accent"
  | "accent-foreground"
  | "border"
  | "destructive"
  | "warning"
  | "success"
  | "sidebar"
  | "sidebar-foreground"
  | "sidebar-accent"
  | "sidebar-accent-foreground"
  | "sidebar-border"
  | "ink-2"
  | "ink-3"
  | "surface-2"
  | "accent-ink";

/** 过渡时长（跟随「减少动效」开关与系统辅助功能偏好；关闭时立即到达终态）。 */
export function motionMs(ms: number): number {
  return shell().animations && !reduceMotion() ? ms : 0;
}

export function Icon(props: {
  name: string;
  size?: number;
  color?: TokenColor;
  class?: string;
}) {
  return (
    <Image
      src={iconDataUri(
        props.name,
        props.size ?? 16,
        token(props.color ?? "muted-foreground"),
      )}
      style={{ width: props.size ?? 16, height: props.size ?? 16, flexShrink: 0 }}
      class={props.class}
    />
  );
}

export type BtnVariant = "default" | "primary" | "ghost" | "action" | "icon" | "danger";

const BTN_BASE: Record<BtnVariant, string> = {
  default:
    "h-8 px-3 gap-1.5 rounded-[6px] border border-border bg-secondary text-[12px] font-medium text-secondary-foreground hover:bg-secondary-hover active:bg-border transition-colors focus-visible:ring-2 focus-visible:ring-ring",
  primary:
    "h-8 px-3 gap-1.5 rounded-[6px] border border-primary bg-primary text-[12px] font-medium text-primary-foreground hover:opacity-90 active:opacity-85 transition-opacity focus-visible:ring-2 focus-visible:ring-ring",
  ghost:
    "h-8 px-2 gap-1.5 rounded-[6px] text-[12px] text-foreground hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring",
  action:
    "h-7 px-2 gap-1 rounded-[6px] text-[12px] text-foreground hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring",
  icon: "size-7 items-center justify-center rounded-[6px] hover:bg-accent active:bg-secondary transition-colors focus-visible:ring-2 focus-visible:ring-ring",
  danger:
    "h-8 px-3 gap-1.5 rounded-[6px] border border-border bg-secondary text-[12px] font-medium text-destructive hover:bg-destructive/10 active:bg-destructive/15 transition-colors focus-visible:ring-2 focus-visible:ring-ring",
};

export function Btn(props: {
  variant?: BtnVariant;
  onPress?: () => void;
  disabled?: boolean;
  accessibilityLabel?: string;
  accessibilityState?: { selected?: boolean; checked?: boolean; disabled?: boolean };
  tooltip?: JSX.Element;
  testID?: string;
  class?: string;
  classList?: Record<string, boolean>;
  style?: Record<string, unknown>;
  children?: JSX.Element | JSX.Element[];
}) {
  const variant = props.variant ?? "default";
  return (
    <Button
      onPress={() => props.onPress?.()}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={props.accessibilityState}
      tooltip={props.tooltip}
      testID={props.testID}
      class={`flex-row items-center justify-center ${BTN_BASE[variant]} ${props.class ?? ""}`}
      classList={props.classList}
      style={{ transitionDuration: motionMs(167), ...(props.style ?? {}) }}
    >
      {props.children}
    </Button>
  );
}

const FIELD_BASE =
  "h-8 px-2.5 rounded-[6px] border border-input bg-card text-[12px] text-foreground placeholder:text-muted-foreground caret-primary";

/** 主题化悬浮提示气泡：配合 `tooltip={<Tip text="…" />}` 使用（0.11 `tooltip` 需传元素）。 */
export function Tip(props: { text: string }) {
  return (
    <Tooltip
      class="px-2 py-1 rounded-[6px] border border-border bg-popover shadow-md"
      offset={6}
    >
      <Text class="text-[12px] text-popover-foreground">{props.text}</Text>
    </Tooltip>
  );
}

export function Field(props: {
  value?: string;
  onChange?: (value: string) => void;
  onSubmit?: () => void;
  placeholder?: string;
  multiline?: boolean;
  readonly?: boolean;
  masked?: boolean;
  autoFocus?: boolean;
  accessibilityLabel?: string;
  testID?: string;
  class?: string;
  style?: Record<string, unknown>;
}) {
  return (
    <Input autoCorrect={false}
      value={props.value ?? ""}
      onChange={({ value }) => props.onChange?.(value)}
      onSubmit={() => props.onSubmit?.()}
      placeholder={props.placeholder}
      multiline={props.multiline}
      readonly={props.readonly}
      masked={props.masked}
      autoFocus={props.autoFocus}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      class={`${FIELD_BASE} ${props.class ?? ""}`}
      style={props.style}
    />
  );
}

export function SmallField(props: {
  value?: string;
  onChange?: (value: string) => void;
  onSubmit?: () => void;
  placeholder?: string;
  readonly?: boolean;
  masked?: boolean;
  accessibilityLabel?: string;
  testID?: string;
  class?: string;
  style?: Record<string, unknown>;
}) {
  return (
    <Field
      {...props}
      class={`h-7 ${props.class ?? ""}`}
    />
  );
}

export function Toggle(props: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  testID?: string;
}) {
  return (
    <View
      focusable
      role="switch"
      accessibilityLabel={props.label}
      accessibilityState={{ checked: props.checked }}
      testID={props.testID}
      onPress={() => props.onChange(!props.checked)}
      class="flex-row items-center"
    >
      <Switch
        checked={props.checked}
        disabled
        onChange={({ checked }) => props.onChange(checked)}
        accessibilityLabel={props.label}
        trackClass="w-10 h-[22px] flex-row items-center rounded-full p-[3px] bg-surface-2 checked:bg-primary transition-colors"
        thumbClass={`size-4 rounded-full bg-ink-3 checked:bg-foreground ${props.checked ? "translate-x-[18px]" : ""}`}
        style={{ transitionDuration: motionMs(167) }}
      />
    </View>
  );
}

export interface SegmentOption {
  value: string;
  label: string;
}

export function Segmented(props: {
  options: SegmentOption[];
  value: string;
  onChange: (value: string) => void;
  testID?: string;
  class?: string;
}) {
  return (
    <View
      class={`flex-row items-center h-8 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted ${props.class ?? ""}`}
      testID={props.testID}
    >
      <IfEach {...props} />
    </View>
  );
}

function IfEach(props: {
  options: SegmentOption[];
  value: string;
  onChange: (value: string) => void;
  testID?: string;
}) {
  return (
    <>
      <Each of={props.options}>
        {(option) => {
          const active = () => props.value === option().value;
          return (
            <Button
              onPress={() => props.onChange(option().value)}
              accessibilityLabel={option().label}
              testID={`${props.testID ?? "seg"}-${option().value}`}
              class={`h-7 px-2.5 rounded-[6px] text-[12px] ${
                active() ? "bg-card text-foreground font-medium" : "text-muted-foreground"
              } hover:bg-card/70 transition-colors`}
              style={{ transitionDuration: motionMs(167) }}
            >
              <Text>{option().label}</Text>
            </Button>
          );
        }}
      </Each>
    </>
  );
}

export function Card(props: { class?: string; style?: Record<string, unknown>; children?: JSX.Element | JSX.Element[] }) {
  return (
    <View
      class={`flex-col rounded-[14px] border border-border bg-card overflow-hidden ${props.class ?? ""}`}
      style={props.style}
    >
      {props.children}
    </View>
  );
}

export function DialogFrame(props: {
  width: number;
  height?: number;
  label?: string;
  children?: JSX.Element | JSX.Element[];
}) {
  return (
    <View
      class="flex-col rounded-[14px] border border-border bg-popover overflow-hidden shadow-lg"
      style={{
        width: props.width,
        maxWidth: "92%",
        maxHeight: "88%",
        ...(props.height ? { height: props.height } : {}),
      }}
      role="dialog"
      accessibilityLabel={props.label ?? "Dialog"}
    >
      {props.children}
    </View>
  );
}

export function Divider() {
  return <View class="h-px w-full shrink-0 bg-border" />;
}

export function SectionTitle(props: { children: string }) {
  return <Text class="text-[15px] font-semibold text-foreground">{props.children}</Text>;
}

export function PreferenceRow(props: {
  title: string;
  summary?: string;
  anchor?: string;
  testID?: string;
  children?: JSX.Element | JSX.Element[];
}) {
  let node: ViewRef | null = null;
  effect(() => {
    if (props.anchor && searchAnchor() === props.anchor && node) {
      node.reveal({ animated: true });
    }
  });
  return (
    <View
      ref={(value) => {
        node = value;
      }}
      testID={props.testID}
      classList={{ "ring-2 ring-ring": props.anchor !== undefined && searchAnchor() === props.anchor }}
      class="w-full flex-row items-center justify-between gap-3 py-2 px-2 rounded-[6px]"
    >
      <View class="flex-1 min-w-0 flex-col gap-0.5">
        <Text class="text-[12px] font-medium text-foreground">{props.title}</Text>
        {props.summary ? (
          <Text class="text-[12px] text-muted-foreground">{props.summary}</Text>
        ) : null}
      </View>
      {props.children}
    </View>
  );
}

/** 搜索跳转目标容器：锚点命中时滚动到位并短暂高亮。 */
export function SearchAnchor(props: {
  anchor: string;
  class?: string;
  testID?: string;
  children?: JSX.Element | JSX.Element[];
}) {
  let node: ViewRef | null = null;
  effect(() => {
    if (searchAnchor() === props.anchor && node) {
      node.reveal({ animated: true });
    }
  });
  return (
    <View
      ref={(value) => {
        node = value;
      }}
      testID={props.testID}
      classList={{ "ring-2 ring-ring": searchAnchor() === props.anchor }}
      class={props.class}
    >
      {props.children}
    </View>
  );
}

export function EmptyState(props: { icon: string; title: string; hint?: string }) {
  return (
    <View class="flex-1 min-h-0 w-full items-center justify-center p-6">
      <View class="flex-col items-center justify-center gap-2">
        <Icon name={props.icon} size={32} />
        <Text class="text-[15px] font-medium text-foreground">{props.title}</Text>
        {props.hint ? <Text class="text-[12px] text-muted-foreground">{props.hint}</Text> : null}
      </View>
    </View>
  );
}

export function Label(props: { children: string; class?: string }) {
  return <Text class={`text-[12px] text-muted-foreground ${props.class ?? ""}`}>{props.children}</Text>;
}
