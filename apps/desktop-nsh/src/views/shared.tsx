//! 专用视图共享小件：分段控件、开关、下拉选择、交接消费与格式化统计辅助。

import { Text, View, effect, type JSX } from "nsh";
import { Select } from "nsh/base";

import * as api from "../api";
import { consumeHandoff, handoff } from "../handoff";
import { pick } from "../i18n";
import { runTool, setInput } from "../tool-session";
import { Btn, Icon, Toggle } from "../ui";

export function Seg(props: {
  value: string;
  options: Array<{ value: string; label: string }>;
  onChange: (value: string) => void;
  testIDPrefix: string;
}) {
  return (
    <View class="flex-row items-center h-7 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
      <Each of={props.options} key={(option) => option.value}>
        {(option) => {
          const current = option();
          const active = () => props.value === current.value;
          return (
            <Btn
              onPress={() => props.onChange(current.value)}
              testID={`${props.testIDPrefix}-${current.value}`}
              classList={{ "bg-card border border-card-hover-border": active() }}
              class="h-6 px-2.5 rounded-[6px] border border-transparent"
            >
              <Text
                class={`text-[12px] ${
                  active() ? "font-medium text-foreground" : "text-muted-foreground"
                }`}
              >
                {current.label}
              </Text>
            </Btn>
          );
        }}
      </Each>
    </View>
  );
}

export function Flag(props: {
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
  testID?: string;
}) {
  return (
    <View class="flex-row items-center gap-1.5">
      <Toggle
        checked={props.checked}
        onChange={props.onChange}
        label={props.label}
        testID={props.testID}
      />
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
    </View>
  );
}

export function ChoiceSelect(props: {
  value: string;
  choices: api.ChoiceSpec[];
  onChange: (value: string) => void;
  testID?: string;
  class?: string;
}) {
  const items = () =>
    props.choices.map((choice) => ({ value: choice.value, title: pick(choice.zh, choice.en) }));
  return (
    <Select
      items={items()}
      value={props.value}
      onChange={({ value }) => {
        if (value !== null) props.onChange(value);
      }}
      testID={props.testID}
      offset={4}
      searchable={props.choices.length > 20}
      searchPlaceholder={pick("搜索…", "Search…")}
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[300px]"
      listClass="flex-col"
      itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
      trigger={
        <View
          class={`h-7 min-w-[120px] max-w-[220px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent ${
            props.class ?? ""
          }`}
        >
          <Text class="text-[12px] text-foreground truncate">
            {items().find((item) => item.value === props.value)?.title ?? props.value}
          </Text>
          <Icon name="chevron-down" size={12} color="muted-foreground" />
        </View>
      }
    />
  );
}

/** 消费 Send-to / 剪贴板检测 / 命令面板交接文本；实时工具由 setInput 自动触发运行。 */
export function useHandoffTool(toolId: string, autoRun: boolean): void {
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== toolId) return;
    const timer = setTimeout(() => {
      const text = consumeHandoff(toolId);
      if (text !== null) {
        setInput(toolId, text);
        if (autoRun) void runTool(toolId, true);
      }
    }, 0);
    return () => clearTimeout(timer);
  });
}

export function lineCount(text: string): number {
  if (text === "") return 0;
  return text.split("\n").length;
}

const UTF8_CACHE_LIMIT = 8;
const utf8Cache = new Map<string, number>();

/** UTF-8 字节长度：按文本双缓存（Base64/文本处理同帧多次读取输入与输出，避免单槽互相驱逐）。 */
export function utf8Bytes(text: string): number {
  const cached = utf8Cache.get(text);
  if (cached !== undefined) return cached;
  let bytes = 0;
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    bytes += code <= 0x7f ? 1 : code <= 0x7ff ? 2 : code <= 0xffff ? 3 : 4;
  }
  if (utf8Cache.size >= UTF8_CACHE_LIMIT) {
    const oldest = utf8Cache.keys().next().value;
    if (oldest !== undefined) utf8Cache.delete(oldest);
  }
  utf8Cache.set(text, bytes);
  return bytes;
}

const CHAR_COUNT_CACHE_LIMIT = 8;
const charCountCache = new Map<string, number>();

/** Unicode 码点字符数：按输入有界缓存，避免渲染期 `Array.from(text)` 分配大数组。 */
export function charCount(text: string): number {
  const cached = charCountCache.get(text);
  if (cached !== undefined) return cached;
  let chars = 0;
  for (let index = 0; index < text.length; index += 1) {
    const code = text.charCodeAt(index);
    chars += 1;
    if (code >= 0xd800 && code <= 0xdbff && index + 1 < text.length) index += 1;
  }
  if (charCountCache.size >= CHAR_COUNT_CACHE_LIMIT) {
    const oldest = charCountCache.keys().next().value;
    if (oldest !== undefined) charCountCache.delete(oldest);
  }
  charCountCache.set(text, chars);
  return chars;
}

/** 从后端错误消息提取行列定位（`L3:C5` / `line 3 column 5` / `[offset=N]` 无行列返回空串）。 */
export function errorLocation(message: string | null | undefined): string {
  if (!message) return "";
  const lc = message.match(/L(\d+):C(\d+)/);
  if (lc) return `L${lc[1]}:C${lc[2]}`;
  const lineColumn = message.match(/line\s+(\d+)\s+column\s+(\d+)/i);
  if (lineColumn) return `L${lineColumn[1]}:C${lineColumn[2]}`;
  return "";
}

/** 工具页通用配置行：96px 标签列 + 控件列。 */
export function ConfigLine(props: { label: string; children?: JSX.Element | JSX.Element[] }) {
  return (
    <View class="w-full flex-row items-center gap-2">
      <View class="w-24 shrink-0">
        <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
      </View>
      <View class="flex-1 min-w-0 min-h-7 flex-row items-center flex-wrap gap-2">
        {props.children}
      </View>
    </View>
  );
}

/** 拖放区：居中提示 + 点击选择；拖拽悬停高亮。外层由 flex 容器给高度。 */
export function DropZone(props: {
  testID: string;
  label: string;
  hint: string;
  active?: boolean;
  onPick: () => void;
}) {
  const active = () => props.active ?? false;
  return (
    <Btn
      onPress={props.onPick}
      testID={props.testID}
      accessibilityLabel={props.label}
      classList={{
        "border-primary bg-sidebar-accent": active(),
        "border-border bg-background": !active(),
      }}
      class="flex-1 min-h-0 w-full p-0 rounded-[8px] border border-dashed hover:bg-accent"
    >
      <View class="w-full h-full min-h-[96px] flex-col items-center justify-center gap-1.5 p-4">
        <Icon name="upload" size={22} color={active() ? "primary" : "muted-foreground"} />
        <Text class="text-[12px] font-medium text-foreground">{props.label}</Text>
        <Text class="text-[11px] text-muted-foreground text-center">{props.hint}</Text>
      </View>
    </Btn>
  );
}

/** 路径文件名（最后一段，去空白）。 */
export function fileBaseName(path: string): string {
  return path.trim().split(/[\\/]/).pop() ?? "";
}
