//! 专用工具视图（转换器 / 解析器）：时间戳、颜色、Cron、OTP、JWT、IP 解析。

import { Image, Scroll, Text, View, effect, signal } from "nsh";
import {
  ColorArea,
  ColorField,
  ColorPicker,
  ColorSlider,
  ColorSwatch,
  Popover,
  Select,
} from "nsh/base";

import * as api from "../api";
import { consumeHandoff, handoff } from "../handoff";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import { shell } from "../state";
import { copyText, runTool, sessionOf, setInput, setParam } from "../tool-session";
import { Btn, Icon, SmallField, Tip } from "../ui";
import { ToolHeader } from "../workspace-chrome";

/* 模块级瞬时状态：组件重渲染不重建信号 / 计时器。 */
const timestampTick = signal(0);
const otpTick = signal(0);
const geoData = signal<Record<string, unknown> | null>(null);
const geoErrorSig = signal<string | null>(null);
const geoLoadingSig = signal(false);

interface Row {
  key?: string;
  label?: string;
  value?: string;
}

function rowLabel(row: Row): string {
  const label = row.key ?? row.label ?? "";
  if (label.startsWith("tools.")) return t(label);
  return label;
}

function RowsList(props: { rows: Row[] }) {
  return (
    <View class="w-full flex-col gap-1">
      <Each of={props.rows} key={(row, index) => `${row.key ?? row.label ?? ""}-${index}`}>
        {(row) => (
          <View class="w-full flex-row items-start gap-2 px-2 py-1.5 rounded-[6px] hover:bg-accent">
            <View class="w-[150px] shrink-0">
              <Text class="text-[12px] text-muted-foreground">{rowLabel(row())}</Text>
            </View>
            <Text class="flex-1 min-w-0 text-[12px] font-mono text-foreground">
              {row().value ?? ""}
            </Text>
            <Btn
              variant="action"
              onPress={() => void copyText(row().value ?? "")}
              class="h-[22px] px-1"
              accessibilityLabel={t("复制")}
            >
              <Icon name="copy" size={12} />
            </Btn>
          </View>
        )}
      </Each>
    </View>
  );
}

function useHandoffText(toolId: string): void {
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== toolId) return;
    const timer = setTimeout(() => {
      const text = consumeHandoff(toolId);
      if (text !== null) setInput(toolId, text);
    }, 0);
    return () => clearTimeout(timer);
  });
}

function OptionSelect(props: {
  toolId: string;
  keyName: string;
  value: string;
  choices: api.ChoiceSpec[];
  testID?: string;
}) {
  const items = () => props.choices.map((choice) => ({ value: choice.value, title: pick(choice.zh, choice.en) }));
  return (
    <Select
      items={items()}
      value={props.value}
      onChange={({ value }) => {
        if (value !== null) setParam(props.toolId, props.keyName, value);
      }}
      testID={props.testID}
      offset={4}
      searchable={props.choices.length > 20}
      searchPlaceholder={pick("搜索…", "Search…")}
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[300px]"
      listClass="flex-col"
      itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
      trigger={
        <View class="h-7 min-w-[120px] max-w-[220px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent">
          <Text class="text-[12px] text-foreground truncate">
            {items().find((item) => item.value === props.value)?.title ?? props.value}
          </Text>
          <Icon name="chevron-down" size={12} color="muted-foreground" />
        </View>
      }
    />
  );
}

/* ------------------------------- 时间戳 ------------------------------- */

export function TimestampView(props: { entry: api.CatalogEntry }) {
  useHandoffText("timestamp_converter");
  const tick = timestampTick;
  effect(() => {
    const timer = setInterval(() => tick.set(tick() + 1), 1000);
    return () => clearInterval(timer);
  });
  const session = () => sessionOf("timestamp_converter");
  const spec = () => api.boot().specs["timestamp_converter"];
  const timezone = () => session().params.timezone ?? "local";
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const nowSeconds = () => Math.floor(Date.now() / 1000);
  const nowMillis = () => Date.now();
  const weekdayNames = () =>
    shell().language === "en-US"
      ? ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
      : ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
  const formatNow = () => {
    const date = new Date();
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")} ${String(date.getHours()).padStart(2, "0")}:${String(date.getMinutes()).padStart(2, "0")}:${String(date.getSeconds()).padStart(2, "0")}`;
  };
  const relativeLabel = (data: Record<string, unknown>): string => {
    const seconds = Number(data.unix_seconds);
    if (!Number.isFinite(seconds)) return String(data.relative ?? "");
    const diff = seconds - nowSeconds();
    const abs = Math.abs(diff);
    if (abs < 45) return pick("刚刚", "just now");
    const units: Array<[string, number, string]> = [
      ["年", 31_536_000, "year"],
      ["个月", 2_592_000, "month"],
      ["周", 604_800, "week"],
      ["天", 86_400, "day"],
      ["小时", 3_600, "hour"],
      ["分钟", 60, "minute"],
      ["秒", 1, "second"],
    ];
    for (const [zh, size, en] of units) {
      if (abs >= size) {
        const count = Math.floor(abs / size);
        if (shell().language === "en-US") {
          const unit = count === 1 ? en : `${en}s`;
          return diff < 0 ? `${count} ${unit} ago` : `in ${count} ${unit}`;
        }
        return diff < 0 ? `${count} ${zh}前` : `${count} ${zh}后`;
      }
    }
    return pick("刚刚", "just now");
  };
  const rows = () => {
    tick();
    if (session().error || !session().output) return [];
    const data = extra();
    const weekday = () => {
      const index = Number(data.weekday_index ?? 0);
      return index >= 1 && index <= 7 ? weekdayNames()[index - 1] : "-";
    };
    return [
      { label: pick("Unix 秒", "Unix seconds"), value: String(data.unix_seconds ?? "") },
      { label: pick("Unix 毫秒", "Unix millis"), value: String(data.unix_millis ?? "") },
      { label: "ISO 8601", value: String(data.iso8601 ?? "") },
      { label: pick("所选时区", "Selected timezone"), value: String(data.local ?? "") },
      { label: pick("UTC 偏移", "UTC offset"), value: String(data.utc_offset ?? "") },
      { label: pick("星期", "Weekday"), value: `${weekday()} (${data.weekday_index ?? "-"})` },
      { label: pick("年内第几天", "Day of year"), value: String(data.day_of_year ?? "") },
      { label: pick("ISO 周", "ISO week"), value: String(data.iso_week ?? "") },
      { label: pick("相对时间", "Relative"), value: relativeLabel(data) },
    ];
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row flex-wrap items-center gap-2 px-3 py-2 border-b border-border bg-muted">
        <Text class="text-[12px] text-muted-foreground">{pick("当前时间", "Now")}</Text>
        <Text class="text-[13px] font-mono text-foreground" testID="timestamp-now">
          {`${nowSeconds()} / ${nowMillis()} · ${formatNow()}`}
        </Text>
        <Btn
          variant="action"
          onPress={() => void copyText(String(nowMillis()))}
          class="h-[22px] px-1.5"
          accessibilityLabel={pick("复制当前毫秒时间戳", "Copy current millisecond timestamp")}
          testID="timestamp-now-copy"
        >
          <Icon name="copy" size={12} />
        </Btn>
        <Btn
          onPress={() => setInput("timestamp_converter", String(nowMillis()))}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="timestamp-now-fill"
        >
          <Text class="text-[12px] text-foreground">{pick("填入当前时间戳", "Use now")}</Text>
        </Btn>
      </View>
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row items-center gap-2">
          <View class="w-24 shrink-0">
            <Text class="text-[12px] text-muted-foreground">{t("时间戳 / 日期")}</Text>
          </View>
          <SmallField
            value={session().input}
            onChange={(value) => setInput("timestamp_converter", value)}
            placeholder={spec().placeholder}
            class="flex-1 max-w-[420px] font-mono"
            testID="timestamp-input"
          />
        </View>
        <View class="w-full flex-row items-center gap-2">
          <View class="w-24 shrink-0">
            <Text class="text-[12px] text-muted-foreground">{t("时区")}</Text>
          </View>
          <OptionSelect
            toolId="timestamp_converter"
            keyName="timezone"
            value={timezone()}
            choices={spec().options.find((option) => option.key === "timezone")?.choices ?? []}
            testID="timestamp-timezone"
          />
        </View>
      </View>
      <If when={session().error !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-2" testID="timestamp-error">
          {session().error ?? ""}
        </Text>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full p-2">
          <If when={rows().length > 0} else={<Text class="text-[12px] text-muted-foreground px-2 py-2">{pick("输入 Unix 时间戳或日期字符串开始转换", "Enter a Unix timestamp or date string")}</Text>}>
            <RowsList rows={rows()} />
          </If>
        </View>
      </Scroll>
      <View class="h-[26px] shrink-0 w-full flex-row items-center gap-2 px-3 border-t border-border">
        <Text class="flex-1 text-[11px] font-mono text-muted-foreground">
          {session().error ? "" : `${pick("耗时", "Elapsed")} ${session().elapsedMs.toFixed(2)} ms`}
        </Text>
        <SendToMenu id="timestamp_converter" text={() => session().output} />
        <Btn variant="action" onPress={() => void copyText(session().output)} class="h-[20px] px-1.5">
          <Icon name="copy" size={11} />
        </Btn>
      </View>
    </View>
  );
}

/* ------------------------------- 颜色转换 ------------------------------- */

function hexToRgb(hex: string): [number, number, number] | null {
  const match = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!match) return null;
  const value = parseInt(match[1], 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (value: number) => Math.max(0, Math.min(255, Math.round(value)));
  return `#${[r, g, b].map((value) => clamp(value).toString(16).padStart(2, "0")).join("")}`;
}

function mixColor(rgb: [number, number, number], target: [number, number, number], ratio: number): string {
  return rgbToHex(
    rgb[0] + (target[0] - rgb[0]) * ratio,
    rgb[1] + (target[1] - rgb[1]) * ratio,
    rgb[2] + (target[2] - rgb[2]) * ratio,
  );
}

const COLOR_PRESETS = [
  "#5E6AD2",
  "#0088F2",
  "#0099C8",
  "#00A267",
  "#43C07A",
  "#EEB154",
  "#E64343",
  "#FF6467",
  "#D946EF",
  "#8B5CF6",
  "#F97316",
  "#14B8A6",
];

export function ColorView(props: { entry: api.CatalogEntry }) {
  useHandoffText("color_converter");
  const session = () => sessionOf("color_converter");
  const spec = () => api.boot().specs["color_converter"];
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const rgb = () => hexToRgb(String(extra().hex ?? ""));
  const rows = () => {
    if (session().error || !session().output) return [];
    const data = extra();
    const list: Row[] = [
      { label: "HEX", value: String(data.hex ?? "") },
      { label: "RGB", value: String(data.rgb ?? "") },
      { label: "HSL", value: String(data.hsl ?? "") },
      { label: "HSV", value: String(data.hsv ?? "") },
      { label: "CMYK", value: String(data.cmyk ?? "") },
    ];
    if (data.exact_name) list.push({ label: pick("精确名称", "Exact name"), value: String(data.exact_name) });
    if (data.nearest_name) list.push({ label: pick("最接近名称", "Nearest name"), value: String(data.nearest_name) });
    return list;
  };
  const shades = () => {
    const base = rgb();
    if (!base) return [];
    const steps: Array<{ label: string; hex: string }> = [];
    for (let index = 1; index <= 5; index += 1) {
      steps.push({ label: `${index * 15}%`, hex: mixColor(base, [255, 255, 255], index * 0.15) });
    }
    steps.push({ label: "100%", hex: rgbToHex(base[0], base[1], base[2]) });
    for (let index = 1; index <= 5; index += 1) {
      steps.push({ label: `-${index * 15}%`, hex: mixColor(base, [0, 0, 0], index * 0.15) });
    }
    return steps;
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row items-center gap-2 px-3 py-2 border-b border-border">
        <View class="w-24 shrink-0">
          <Text class="text-[12px] text-muted-foreground">{pick("颜色值", "Color")}</Text>
        </View>
        <SmallField
          value={session().input}
          onChange={(value) => setInput("color_converter", value)}
          placeholder={spec().placeholder}
          class="w-[240px] font-mono"
          testID="color-input"
        />
        <Popover
          placement="bottom"
          align="start"
          offset={4}
          popupClass="rounded-[10px] border border-border bg-popover p-3 shadow-md w-[248px]"
          trigger={
            <View
              class="h-7 px-2 flex-row items-center gap-1.5 rounded-[6px] border border-input bg-card hover:bg-accent"
              testID="color-picker-trigger"
              accessibilityLabel={pick("取色器", "Color picker")}
            >
              <View
                class="size-4 rounded-[4px] border border-border"
                style={{
                  backgroundColor:
                    session().error || session().output === ""
                      ? "#808080"
                      : String(extra().hex ?? "#000000"),
                }}
              />
              <Icon name="chevron-down" size={12} color="muted-foreground" />
            </View>
          }
        >
          <View class="flex-col gap-2">
            <ColorPicker
              value={
                session().error || session().output === ""
                  ? "#808080"
                  : String(extra().hex ?? "#000000")
              }
              format="hex"
              onChange={({ formatted }) => setInput("color_converter", formatted)}
            >
              <ColorArea class="w-full h-[132px] rounded-[8px]" />
              <ColorSlider channel="hue" class="w-full h-5" />
              <ColorField class="h-7 w-full px-2 rounded-[6px] border border-input bg-card text-[12px] font-mono text-foreground" />
            </ColorPicker>
            <View class="w-full flex-row flex-wrap gap-1">
              <Each of={COLOR_PRESETS} key={(color) => color}>
                {(color) => (
                  <ColorSwatch
                    color={color()}
                    class="size-6 rounded-[5px] border border-border"
                    testID={`color-preset-${color().slice(1)}`}
                    accessibilityLabel={color()}
                    onPress={({ color: picked }) => setInput("color_converter", picked)}
                  />
                )}
              </Each>
            </View>
          </View>
        </Popover>
        <Text class="text-[12px] text-muted-foreground">{pick("输入格式", "Format")}</Text>
        <OptionSelect
          toolId="color_converter"
          keyName="from_format"
          value={session().params.from_format ?? "auto"}
          choices={spec().options.find((option) => option.key === "from_format")?.choices ?? []}
          testID="color-format"
        />
        <View class="flex-1" />
        <SendToMenu id="color_converter" text={() => session().output} />
      </View>
      <If when={session().error !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-2" testID="color-error">
          {session().error ?? ""}
        </Text>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-3 p-3">
          <If when={session().error === null && session().output !== ""}>
            <View class="w-full flex-row items-stretch gap-3">
              <View
                class="w-[160px] h-[96px] shrink-0 rounded-[10px] border border-border p-1"
                style={{ backgroundColor: "#80808033" }}
                testID="color-swatch"
              >
                <View
                  class="flex-1 rounded-[8px]"
                  style={{ backgroundColor: String(extra().hex ?? "#000000") }}
                />
              </View>
              <View class="flex-1 min-w-0 flex-row flex-wrap gap-1">
                <Each of={shades()} key={(step) => step.label}>
                  {(step) => (
                    <View
                      class="flex-1 min-w-[36px] h-[96px] flex-col items-center justify-end gap-1"
                      onPress={() => void copyText(step().hex)}
                    >
                      <View
                        class="w-full h-[58px] rounded-[6px] border border-border"
                        style={{ backgroundColor: step().hex }}
                      />
                      <Text class="text-[10px] font-mono text-muted-foreground">{step().label}</Text>
                      <Text class="text-[10px] font-mono text-ink-3">{step().hex.slice(1)}</Text>
                    </View>
                  )}
                </Each>
              </View>
            </View>
            <RowsList rows={rows()} />
          </If>
          <If when={session().error === null && session().output === ""}>
            <Text class="text-[12px] text-muted-foreground">
              {pick("输入 #hex / rgb() / hsl() 或 CSS 颜色名称", "Enter #hex, rgb(), hsl() or a CSS color name")}
            </Text>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/* ------------------------------- Cron ------------------------------- */

const CRON_PRESETS = [
  { expr: "* * * * *", zh: "每分钟", en: "Every minute" },
  { expr: "*/5 * * * *", zh: "每 5 分钟", en: "Every 5 minutes" },
  { expr: "0 * * * *", zh: "每小时", en: "Every hour" },
  { expr: "0 0 * * *", zh: "每天 0 点", en: "Every day at midnight" },
  { expr: "0 9 * * 1-5", zh: "工作日 9 点", en: "Weekdays at 9:00" },
  { expr: "0 0 * * 0", zh: "每周日 0 点", en: "Sundays at midnight" },
  { expr: "0 0 1 * *", zh: "每月 1 日 0 点", en: "1st of every month" },
  { expr: "0 0 1 1 *", zh: "每年 1 月 1 日", en: "January 1st" },
];

export function CronView(props: { entry: api.CatalogEntry }) {
  useHandoffText("cron_parser");
  const session = () => sessionOf("cron_parser");
  const spec = () => api.boot().specs["cron_parser"];
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const fields = () => (extra().fields as Array<{ name: string; value: string }> | undefined) ?? [];
  const next = () => (extra().next as string[] | undefined) ?? [];
  const previous = () => (extra().previous as string[] | undefined) ?? [];
  const presetExpr = (expr: string) =>
    session().params.include_seconds === "true" ? `0 ${expr}` : expr;
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row items-center gap-2">
          <View class="w-24 shrink-0">
            <Text class="text-[12px] text-muted-foreground">{t("Cron 表达式")}</Text>
          </View>
          <SmallField
            value={session().input}
            onChange={(value) => setInput("cron_parser", value)}
            placeholder="*/5 * * * *"
            class="w-[260px] font-mono"
            testID="cron-input"
          />
          <Btn
            onPress={() =>
              setParam("cron_parser", "include_seconds", session().params.include_seconds === "true" ? "false" : "true")
            }
            classList={{ "border-primary bg-sidebar-accent": session().params.include_seconds === "true" }}
            class="h-7 px-2 rounded-[6px] border border-border"
            testID="cron-seconds"
          >
            <Text class="text-[12px] text-foreground">{t("包含秒（6 段）")}</Text>
          </Btn>
          <Text class="text-[12px] text-muted-foreground">{t("未来次数")}</Text>
          <SmallField
            value={session().params.count ?? "5"}
            onChange={(value) =>
              setParam("cron_parser", "count", value.replace(/\D/g, "").slice(0, 3))
            }
            class="w-[60px] text-right font-mono"
            testID="cron-count"
          />
          <View class="flex-1" />
          <Text class="text-[12px] text-muted-foreground">{t("时区")}</Text>
          <OptionSelect
            toolId="cron_parser"
            keyName="timezone"
            value={session().params.timezone ?? "local"}
            choices={spec().options.find((option) => option.key === "timezone")?.choices ?? []}
            testID="cron-timezone"
          />
          <SendToMenu id="cron_parser" text={() => session().output} />
        </View>
        <View class="w-full flex-row flex-wrap items-center gap-1 pl-[104px]">
          <Each of={CRON_PRESETS} key={(preset) => preset.expr}>
            {(preset) => (
              <Btn
                onPress={() => setInput("cron_parser", presetExpr(preset().expr))}
                tooltip={<Tip text={preset().expr} />}
                class="h-[24px] px-2 rounded-[6px] border border-border hover:bg-accent"
                testID={`cron-preset-${preset().expr}`}
              >
                <Text class="text-[11px] text-ink-2">{pick(preset().zh, preset().en)}</Text>
              </Btn>
            )}
          </Each>
        </View>
      </View>
      <If when={session().error !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-2" testID="cron-error">
          {session().error ?? ""}
        </Text>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-3 p-3">
          <If when={session().error === null && extra().description}>
            <View class="w-full flex-col gap-1">
              <Text class="text-[15px] font-medium text-foreground" testID="cron-description">
                {String(extra().description ?? "")}
              </Text>
              <View class="w-full flex-row flex-wrap items-center gap-1.5">
                <Each of={fields()} key={(field) => field.name}>
                  {(field) => (
                    <View class="h-6 px-2 flex-row items-center gap-1 rounded-[6px] border border-border bg-background">
                      <Text class="text-[11px] text-muted-foreground">{field().name}</Text>
                      <Text class="text-[11px] font-mono text-foreground">{field().value}</Text>
                    </View>
                  )}
                </Each>
              </View>
              <Text class="text-[12px] text-muted-foreground">{String(extra().timezone ?? "")}</Text>
            </View>
          </If>
          <If when={next().length > 0}>
            <View class="w-full flex-row items-start gap-3">
              <View class="flex-1 flex-col gap-1 rounded-[10px] border border-border bg-background p-2">
                <View class="w-full flex-row items-center">
                  <Text class="flex-1 text-[12px] font-medium text-foreground">
                    {pick("未来执行", "Next runs")}
                  </Text>
                  <Btn variant="action" onPress={() => void copyText(next().join("\n"))} class="h-[20px] px-1">
                    <Icon name="copy" size={11} />
                  </Btn>
                </View>
                <Each of={next()} key={(item) => item}>
                  {(item) => (
                    <Text class="text-[12px] font-mono text-foreground">{item()}</Text>
                  )}
                </Each>
              </View>
              <View class="flex-1 flex-col gap-1 rounded-[10px] border border-border bg-background p-2">
                <View class="w-full flex-row items-center">
                  <Text class="flex-1 text-[12px] font-medium text-foreground">
                    {pick("历史执行", "Previous runs")}
                  </Text>
                  <Btn variant="action" onPress={() => void copyText(previous().join("\n"))} class="h-[20px] px-1">
                    <Icon name="copy" size={11} />
                  </Btn>
                </View>
                <Each of={previous()} key={(item) => item}>
                  {(item) => (
                    <Text class="text-[12px] font-mono text-foreground">{item()}</Text>
                  )}
                </Each>
              </View>
            </View>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/* ------------------------------- OTP ------------------------------- */

export function OtpView(props: { entry: api.CatalogEntry }) {
  const tick = otpTick;
  let lastWindow = Math.floor(
    Date.now() / 1000 / Math.max(1, Number(sessionOf("otp_generator").params.period ?? 30) || 30),
  );
  effect(() => {
    const timer = setInterval(() => {
      tick.set(tick() + 1);
      const current = sessionOf("otp_generator");
      const mode = current.params.mode ?? "totp";
      const period = Math.max(1, Number(current.params.period ?? 30) || 30);
      const windowIndex = Math.floor(Date.now() / 1000 / period);
      if (mode !== "hotp" && windowIndex !== lastWindow) {
        lastWindow = windowIndex;
        if ((current.params.secret ?? "").trim() !== "") {
          void runTool("otp_generator", true);
        }
      }
    }, 1000);
    return () => clearInterval(timer);
  });
  const session = () => sessionOf("otp_generator");
  const params = () => session().params;
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const code = () => String(extra().code ?? "");
  const period = () => Math.max(1, Number(params().period ?? 30) || 30);
  const remaining = () => {
    tick();
    const seconds = Math.floor(Date.now() / 1000);
    return period() - (seconds % period());
  };
  const verified = () => extra().verified;
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row items-center gap-2">
          <View class="w-24 shrink-0">
            <Text class="text-[12px] text-muted-foreground">{t("模式")}</Text>
          </View>
          <View class="flex-row items-center h-7 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
            <Each of={["totp", "hotp"]} key={(mode) => mode}>
              {(mode) => {
                const active = () => (params().mode ?? "totp") === mode();
                return (
                  <Btn
                    onPress={() => setParam("otp_generator", "mode", mode())}
                    testID={`otp-mode-${mode()}`}
                    classList={{ "bg-card border border-card-hover-border": active() }}
                    class="h-6 px-2.5 rounded-[6px] border border-transparent"
                  >
                    <Text class={`text-[12px] ${active() ? "font-medium text-foreground" : "text-muted-foreground"}`}>
                      {mode().toUpperCase()}
                    </Text>
                  </Btn>
                );
              }}
            </Each>
          </View>
        </View>
        <View class="w-full flex-row items-center gap-2">
          <View class="w-24 shrink-0">
            <Text class="text-[12px] text-muted-foreground">{t("Base32 密钥")}</Text>
          </View>
          <SmallField
            value={params().secret ?? ""}
            onChange={(value) => setParam("otp_generator", "secret", value)}
            placeholder="JBSWY3DPEHPK3PXP"
            class="w-[260px] font-mono"
            testID="otp-secret"
          />
          <Text class="text-[12px] text-muted-foreground">{t("位数")}</Text>
          <SmallField
            value={params().digits ?? "6"}
            onChange={(value) => setParam("otp_generator", "digits", value.replace(/\D/g, "").slice(0, 1))}
            class="w-[52px] text-right font-mono"
            testID="otp-digits"
          />
          <If when={(params().mode ?? "totp") === "hotp"}>
            <Text class="text-[12px] text-muted-foreground">{t("HOTP 计数器")}</Text>
            <SmallField
              value={params().counter ?? "0"}
              onChange={(value) => setParam("otp_generator", "counter", value.replace(/\D/g, ""))}
              class="w-[80px] text-right font-mono"
              testID="otp-counter"
            />
          </If>
          <If when={(params().mode ?? "totp") !== "hotp"}>
            <Text class="text-[12px] text-muted-foreground">{t("周期（秒）")}</Text>
            <SmallField
              value={params().period ?? "30"}
              onChange={(value) => setParam("otp_generator", "period", value.replace(/\D/g, ""))}
              class="w-[60px] text-right font-mono"
              testID="otp-period"
            />
          </If>
        </View>
        <View class="w-full flex-row items-center gap-2">
          <View class="w-24 shrink-0">
            <Text class="text-[12px] text-muted-foreground">{t("校验码")}</Text>
          </View>
          <SmallField
            value={params().verify ?? ""}
            onChange={(value) => setParam("otp_generator", "verify", value.replace(/\D/g, "").slice(0, 8))}
            placeholder={t("输入验证码进行校验")}
            class="w-[160px] font-mono"
            testID="otp-verify"
          />
        </View>
      </View>
      <If when={session().error !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-2" testID="otp-error">
          {session().error ?? ""}
        </Text>
      </If>
      <View class="flex-1 min-h-0 w-full items-center justify-center p-4">
        <View class="flex-col items-center gap-3">
          <Text class="text-[44px] font-mono font-medium tracking-[0.12em] text-foreground" testID="otp-code">
            {code() !== "" ? code() : "------"}
          </Text>
          <View class="flex-row items-center gap-3">
            <If when={(params().mode ?? "totp") !== "hotp" && code() !== ""}>
              <Text class="text-[12px] font-mono text-muted-foreground" testID="otp-countdown">
                {`${pick("剩余", "Remaining")} ${remaining()} s`}
              </Text>
            </If>
            <If when={code() !== ""}>
              <Btn
                variant="action"
                onPress={() => void copyText(code())}
                class="h-7 px-2"
                testID="otp-copy"
              >
                <Icon name="copy" size={13} />
                <Text class="text-[12px] text-foreground">{t("复制")}</Text>
              </Btn>
            </If>
            <If when={verified() !== null && verified() !== undefined}>
              <Text
                class={`text-[12px] font-medium ${verified() ? "text-success" : "text-destructive"}`}
                testID="otp-verified"
              >
                {verified() ? pick("校验通过", "Verified") : pick("校验失败", "Mismatch")}
              </Text>
            </If>
            <If when={code() !== ""}>
              <SendToMenu id="otp_generator" text={() => session().output} />
            </If>
          </View>
          <Text class="text-[12px] text-muted-foreground">
            {pick(
              "TOTP 每 30 秒自动刷新；HOTP 使用计数器生成。",
              "TOTP refreshes every 30 seconds; HOTP uses a counter.",
            )}
          </Text>
        </View>
      </View>
    </View>
  );
}

/* ------------------------------- JWT ------------------------------- */

function prettyJson(value: unknown): string {
  if (typeof value === "string") {
    try {
      return JSON.stringify(JSON.parse(value), null, 2);
    } catch {
      return value;
    }
  }
  return JSON.stringify(value ?? null, null, 2) ?? "";
}

function formatEpoch(seconds: number): string {
  const date = new Date(seconds * 1000);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function JwtView(props: { entry: api.CatalogEntry }) {
  useHandoffText("jwt_parser");
  const session = () => sessionOf("jwt_parser");
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const payload = () => {
    try {
      const raw = extra().payload;
      return typeof raw === "string" ? JSON.parse(raw) : raw;
    } catch {
      return null;
    }
  };
  const status = () => {
    const data = payload() as Record<string, unknown> | null;
    if (!data) return { key: "unknown", text: "" };
    const now = Math.floor(Date.now() / 1000);
    const exp = typeof data.exp === "number" ? data.exp : null;
    const nbf = typeof data.nbf === "number" ? data.nbf : null;
    if (exp !== null && now > exp) return { key: "expired", text: pick("已过期", "Expired") };
    if (nbf !== null && now < nbf) return { key: "notyet", text: pick("尚未生效", "Not yet valid") };
    return { key: "valid", text: pick("有效", "Valid") };
  };
  const sections = () => [
    { key: "header", title: pick("Header", "Header"), value: prettyJson(extra().header) },
    { key: "payload", title: pick("Payload", "Payload"), value: prettyJson(extra().payload) },
    { key: "signature", title: pick("Signature", "Signature"), value: String(extra().signature ?? "") },
  ];
  const timeRows = () => {
    const data = payload() as Record<string, unknown> | null;
    if (!data) return [];
    const rows: Array<{ key: string; zh: string; en: string; value: string }> = [];
    if (typeof data.iat === "number") {
      rows.push({ key: "iat", zh: "签发时间", en: "Issued at", value: formatEpoch(data.iat) });
    }
    if (typeof data.exp === "number") {
      rows.push({ key: "exp", zh: "过期时间", en: "Expires at", value: formatEpoch(data.exp) });
    }
    if (typeof data.nbf === "number") {
      rows.push({ key: "nbf", zh: "生效时间", en: "Not before", value: formatEpoch(data.nbf) });
    }
    return rows;
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
        <View class="w-full flex-row items-center gap-2">
          <Text class="text-[12px] text-muted-foreground">JWT</Text>
          <SmallField
            value={session().input}
            onChange={(value) => setInput("jwt_parser", value)}
            placeholder={session().error ? "" : pick("粘贴 JWT（header.payload.signature）…", "Paste JWT…")}
            class="flex-1 font-mono"
            testID="jwt-input"
          />
          <SendToMenu id="jwt_parser" text={() => session().output} />
          <If when={session().error === null && session().output !== ""}>
            <View
              class={`h-6 px-2 items-center justify-center rounded-[6px] border ${
                status().key === "valid"
                  ? "border-success"
                  : status().key === "expired"
                    ? "border-destructive"
                    : "border-border"
              }`}
              testID="jwt-status"
            >
              <Text
                class={`text-[11px] font-medium ${
                  status().key === "valid"
                    ? "text-success"
                    : status().key === "expired"
                      ? "text-destructive"
                      : "text-muted-foreground"
                }`}
              >
                {status().text}
              </Text>
            </View>
          </If>
        </View>
      </View>
      <If when={session().error === null && timeRows().length > 0}>
        <View
          class="shrink-0 w-full flex-row flex-wrap items-center gap-x-3 gap-y-1 px-3 py-1.5 border-b border-border"
          testID="jwt-times"
        >
          <Each of={timeRows()} key={(row) => row.key}>
            {(row) => (
              <Text class="text-[12px] font-mono text-muted-foreground">
                {`${pick(row().zh, row().en)}: ${row().value}`}
              </Text>
            )}
          </Each>
        </View>
      </If>
      <If when={session().error !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-2" testID="jwt-error">
          {session().error ?? ""}
        </Text>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-2 p-2">
          <If when={session().error === null && session().output !== ""}>
            <Each of={sections()} key={(section) => section.key}>
              {(section) => (
                <View class="w-full flex-col gap-1 rounded-[10px] border border-border bg-background p-2">
                  <View class="w-full flex-row items-center">
                    <Text class="flex-1 text-[12px] font-medium text-foreground">
                      {section().title}
                    </Text>
                    <Btn
                      variant="action"
                      onPress={() => void copyText(section().value)}
                      class="h-[20px] px-1"
                    >
                      <Icon name="copy" size={11} />
                    </Btn>
                  </View>
                  <Text class="text-[12px] font-mono text-foreground" testID={`jwt-${section().key}`}>
                    {section().value}
                  </Text>
                </View>
              )}
            </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}

/* ------------------------------- IP 解析（含归属地） ------------------------------- */

export function IpParserView(props: { entry: api.CatalogEntry }) {
  useHandoffText("ip_parser");
  const session = () => sessionOf("ip_parser");
  const extra = () => (session().extra as Record<string, unknown> | null) ?? {};
  const rows = () => (extra().rows as Row[] | undefined) ?? [];
  const summary = () => String(extra().summary ?? "");
  const version = () => Number(extra().version ?? 0);
  const geo = geoData;
  const geoError = geoErrorSig;
  const geoLoading = geoLoadingSig;
  const lookupGeo = async () => {
    geoLoading.set(true);
    geoError.set(null);
    try {
      const data = await api.request<Record<string, unknown>>("ip.lookup", {
        ip: summary(),
      });
      geo.set(data);
    } catch (error) {
      geoError.set(error instanceof Error ? error.message : String(error));
      geo.set(null);
    } finally {
      geoLoading.set(false);
    }
  };
  const geoRows = () => {
    const data = geo();
    if (!data) return [];
    const list: Row[] = [];
    const push = (label: string, key: string) => {
      const value = data[key];
      if (value !== null && value !== undefined && String(value) !== "") {
        list.push({ label, value: String(value) });
      }
    };
    push(t("chrome.about.item_name"), "queryIp");
    push(pick("国家 / 地区", "Country"), "country");
    push(pick("省州", "Region"), "region");
    push(pick("城市", "City"), "city");
    push(pick("运营商 / ISP", "Organization / ISP"), "orgIsp");
    push("ASN", "asnNumber");
    push(pick("AS 组织", "AS org"), "asnOrg");
    push(pick("网络类型", "Network type"), "networkType");
    push(pick("时区", "Timezone"), "timezoneDisplay");
    push(pick("邮编", "Postal code"), "postalCode");
    return list;
  };
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-row items-center gap-2 px-3 py-2 border-b border-border">
        <Text class="text-[12px] text-muted-foreground">IP / CIDR</Text>
        <SmallField
          value={session().input}
          onChange={(value) => setInput("ip_parser", value)}
          placeholder="192.168.1.10/24"
          class="w-[260px] font-mono"
          testID="ip-input"
        />
        <If when={session().error === null && summary() !== ""}>
          <View class="h-6 px-2 items-center justify-center rounded-[6px] border border-border">
            <Text class="text-[11px] font-mono text-foreground" testID="ip-summary">
              {`${summary()} · IPv${version()}`}
            </Text>
          </View>
        </If>
        <View class="flex-1" />
        <SendToMenu id="ip_parser" text={() => session().output} />
        <Btn
          onPress={() => void lookupGeo()}
          disabled={geoLoading()}
          class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
          testID="ip-geo-query"
        >
          <Icon name="globe" size={13} />
          <Text class="text-[12px] text-foreground">
            {geoLoading() ? pick("查询中…", "Querying…") : pick("查询归属地", "Look up geolocation")}
          </Text>
        </Btn>
      </View>
      <If when={session().error !== null}>
        <Text class="shrink-0 text-[12px] text-destructive px-3 py-2" testID="ip-error">
          {session().error ?? ""}
        </Text>
      </If>
      <Scroll class="flex-1 min-h-0 w-full" wheelMomentum>
        <View class="w-full flex-col gap-3 p-2">
          <If when={rows().length > 0}>
            <RowsList rows={rows()} />
          </If>
          <If when={geoError() !== null}>
            <Text class="text-[12px] text-destructive px-2 py-1" testID="ip-geo-error">
              {geoError() ?? ""}
            </Text>
          </If>
          <If when={geo() !== null}>
            <View class="w-full flex-col gap-2 rounded-[10px] border border-border bg-background p-2" testID="ip-geo-result">
              <View class="w-full flex-row items-center gap-2">
                <If when={typeof geo()?.flagDataUri === "string"}>
                  <Image
                    src={String((geo() as Record<string, unknown> | null)?.flagDataUri ?? "")}
                    style={{ width: 28, height: 20 }}
                    class="rounded-[3px]"
                  />
                </If>
                <Text class="text-[12px] font-medium text-foreground">
                  {pick("归属地信息", "Geolocation")}
                </Text>
              </View>
              <RowsList rows={geoRows()} />
            </View>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
