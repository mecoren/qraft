//! 生成器专用视图：UUID / ULID / NanoID / 密码 / Lorem Ipsum / HMAC。
//! 实时自动生成 + 配置栏微标签 + 强度/熵/字母表校验 + 输出/复制/发送到。

import { Text, View, effect, type JSX } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { SendToMenu } from "../send-to-menu";
import {
  copyOutput,
  runTool,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
} from "../tool-session";
import { Btn, Icon, SmallField } from "../ui";
import { PanelHeader, ToolHeader } from "../workspace-chrome";
import { ChoiceSelect, ConfigLine, Flag, Seg, lineCount, useHandoffTool } from "./shared";

const INPUT_CLASS =
  "w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary";

/** 无输入生成器：首次进入且尚无输出时自动生成一次（对齐通用面板体验）。 */
function useInitialGenerate(id: string): void {
  effect(() => {
    const spec = toolSpec(id);
    const current = sessionOf(id);
    if (spec.live && !spec.needsInput && current.output === "" && !current.running) {
      const timer = setTimeout(() => {
        const now = sessionOf(id);
        if (now.output === "" && !now.running) void runTool(id, true);
      }, 0);
      return () => clearTimeout(timer);
    }
  });
}

/** 可翻译错误文本：后端返回 `tools.*` i18n key 时转译，其余原文展示。 */
function errorText(id: string): string {
  const raw = sessionOf(id).error ?? "";
  return raw.startsWith("tools.") ? t(raw) : raw;
}

function OutputPanel(props: {
  id: string;
  title: string;
  prefix: string;
  generateLabel?: string;
  generateTestID?: string;
  disabled?: boolean;
  note?: string;
  placeholder?: string;
  onGenerate?: () => void;
}) {
  const session = () => sessionOf(props.id);
  const error = () => errorText(props.id);
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col">
      <PanelHeader title={props.title}>
        <If when={props.note !== undefined && props.note !== ""}>
          <Text class="text-[11px] font-mono text-muted-foreground" testID={`${props.prefix}-stats`}>
            {props.note ?? ""}
          </Text>
        </If>
        <SendToMenu id={props.id} text={() => sessionOf(props.id).output} />
        <If when={props.onGenerate !== undefined}>
          <Btn
            variant="primary"
            onPress={() => props.onGenerate?.()}
            disabled={props.disabled === true || session().running}
            class="h-[22px] px-2"
            testID={props.generateTestID ?? `${props.prefix}-generate`}
          >
            <Icon name="play" size={11} color="primary-foreground" />
            <Text class="text-[11px] text-primary-foreground">
              {props.generateLabel ?? pick("生成", "Generate")}
            </Text>
          </Btn>
        </If>
        <Btn
          variant="action"
          onPress={() => void copyOutput(props.id)}
          class="h-[22px] px-1.5"
          testID={`${props.prefix}-copy`}
        >
          <Icon name="copy" size={12} />
          <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
        </Btn>
      </PanelHeader>
      <If when={error() !== ""}>
        <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID={`${props.prefix}-error`}>
          <Text class="text-[12px] text-destructive">{`${t("错误")}: ${error()}`}</Text>
        </View>
      </If>
      <View class="flex-1 min-h-0 w-full p-1.5">
        <Input autoCorrect={false}
          multiline
          readonly
          value={error() !== "" ? "" : session().output}
          placeholder={
            props.placeholder ??
            pick("点击生成后结果显示在这里", "Output appears here after generating")
          }
          testID={`${props.prefix}-output`}
          class={INPUT_CLASS}
        />
      </View>
    </View>
  );
}

function ConfigBar(props: { children?: JSX.Element | JSX.Element[] }) {
  return (
    <View class="shrink-0 w-full flex-col gap-2 px-3 py-2 border-b border-border">
      {props.children}
    </View>
  );
}

/** 单输出生成器外壳：配置区 + 全高输出区（与 Tauri 生成器布局同构）。 */
function GeneratorShell(props: {
  id: string;
  entry: api.CatalogEntry;
  prefix: string;
  title: string;
  generateLabel?: string;
  generateTestID?: string;
  disabled?: boolean;
  note?: string;
  placeholder?: string;
  children?: JSX.Element | JSX.Element[];
}) {
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <ConfigBar>{props.children}</ConfigBar>
      <OutputPanel
        id={props.id}
        title={props.title}
        prefix={props.prefix}
        generateLabel={props.generateLabel}
        generateTestID={props.generateTestID}
        disabled={props.disabled}
        note={props.note}
        placeholder={props.placeholder}
        onGenerate={() => void runTool(props.id, true)}
      />
    </View>
  );
}

/* ------------------------------- UUID ------------------------------- */

export function UuidGeneratorView(props: { entry: api.CatalogEntry }) {
  const id = "uuid_generator";
  useInitialGenerate(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  return (
    <GeneratorShell
      id={id}
      entry={props.entry}
      prefix="uuid"
      title="UUID"
      note={`${lineCount(session().output)} ${pick("行", "lines")}`}
    >
      <ConfigLine label={pick("版本", "Version")}>
        <Seg
          value={params().version ?? "v4"}
          options={[
            { value: "v4", label: "v4" },
            { value: "v7", label: "v7" },
          ]}
          onChange={(value) => setParam(id, "version", value)}
          testIDPrefix="uuid-version"
        />
      </ConfigLine>
      <ConfigLine label={pick("数量", "Count")}>
        <SmallField
          value={params().count ?? "1"}
          onChange={(value) => setParam(id, "count", value)}
          placeholder="1 ~ 1000"
          class="w-24"
          testID="uuid-count"
        />
        <Flag
          checked={params().uppercase === "true"}
          label={pick("大写", "Uppercase")}
          onChange={(checked) => setParam(id, "uppercase", checked ? "true" : "false")}
          testID="uuid-uppercase"
        />
        <Flag
          checked={params().hyphens !== "false"}
          label={pick("包含连字符", "Hyphens")}
          onChange={(checked) => setParam(id, "hyphens", checked ? "true" : "false")}
          testID="uuid-hyphens"
        />
      </ConfigLine>
    </GeneratorShell>
  );
}

/* ------------------------------- ULID ------------------------------- */

export function UlidGeneratorView(props: { entry: api.CatalogEntry }) {
  const id = "ulid_generator";
  useInitialGenerate(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  return (
    <GeneratorShell
      id={id}
      entry={props.entry}
      prefix="ulid"
      title="ULID"
      note={`${lineCount(session().output)} ${pick("行", "lines")}`}
    >
      <ConfigLine label={pick("数量", "Count")}>
        <SmallField
          value={params().count ?? "5"}
          onChange={(value) => setParam(id, "count", value)}
          placeholder="1 ~ 100"
          class="w-24"
          testID="ulid-count"
        />
        <Text class="text-[11px] text-muted-foreground">
          {pick("Crockford Base32 · 按毫秒时间戳有序", "Crockford Base32 · ordered by millisecond timestamp")}
        </Text>
      </ConfigLine>
    </GeneratorShell>
  );
}

/* ------------------------------- NanoID ------------------------------- */

function validAlphabet(alphabet: string): boolean {
  if (alphabet.length < 2 || alphabet.length > 255) return false;
  let seen = "";
  for (const ch of alphabet) {
    if (seen.includes(ch)) return false;
    seen += ch;
  }
  return true;
}

export function NanoidGeneratorView(props: { entry: api.CatalogEntry }) {
  const id = "nanoid_generator";
  useInitialGenerate(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const alphabet = () =>
    params().alphabet ?? "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
  const alphabetValid = () => validAlphabet(alphabet());
  const alphabetError = () =>
    alphabetValid()
      ? ""
      : pick("字母表需要 2–255 个不重复字符", "Alphabet needs 2–255 unique characters");
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <ConfigBar>
        <ConfigLine label={pick("数量", "Count")}>
          <SmallField
            value={params().count ?? "5"}
            onChange={(value) => setParam(id, "count", value)}
            placeholder="1 ~ 500"
            class="w-24"
            testID="nanoid-count"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("长度", "Size")}</Text>
          <SmallField
            value={params().size ?? "21"}
            onChange={(value) => setParam(id, "size", value)}
            placeholder="1 ~ 256"
            class="w-24"
            testID="nanoid-size"
          />
        </ConfigLine>
        <ConfigLine label={pick("字母表", "Alphabet")}>
          <SmallField
            value={alphabet()}
            onChange={(value) => setParam(id, "alphabet", value)}
            placeholder="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-"
            class="flex-1 max-w-[520px] font-mono"
            testID="nanoid-alphabet"
          />
        </ConfigLine>
        <If when={!alphabetValid()}>
          <View class="w-full pl-[104px]" testID="nanoid-alphabet-error">
            <Text class="text-[12px] text-destructive">{alphabetError()}</Text>
          </View>
        </If>
      </ConfigBar>
      <OutputPanel
        id={id}
        title="NanoID"
        prefix="nanoid"
        disabled={!alphabetValid()}
        note={`${lineCount(session().output)} ${pick("行", "lines")}`}
        onGenerate={() => void runTool(id, true)}
      />
    </View>
  );
}

/* ------------------------------- 密码生成器 ------------------------------- */

interface PasswordExtra {
  entropy?: number;
  strength?: number;
  count?: number;
}

const STRENGTH_LABELS: Array<{ zh: string; en: string; percent: number }> = [
  { zh: "弱", en: "Weak", percent: 20 },
  { zh: "偏弱", en: "Below average", percent: 40 },
  { zh: "中等", en: "Medium", percent: 60 },
  { zh: "强", en: "Strong", percent: 80 },
  { zh: "很强", en: "Very strong", percent: 100 },
];

export function PasswordGeneratorView(props: { entry: api.CatalogEntry }) {
  const id = "password_generator";
  useInitialGenerate(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const extra = () => (session().extra as PasswordExtra | null) ?? {};
  const noType = () =>
    params().lower === "false" &&
    params().upper === "false" &&
    params().digits === "false" &&
    params().symbols !== "true";
  const strength = () => {
    const value = Math.max(0, Math.min(4, Math.round(Number(extra().strength ?? 0))));
    return STRENGTH_LABELS[value];
  };
  const percent = () => (noType() ? 0 : strength().percent);
  const strengthText = () =>
    noType()
      ? pick("未选择字符集", "No character set selected")
      : pick(
          `${strength().zh} · 熵 ${extra().entropy ?? 0} bit`,
          `${strength().en} · entropy ${extra().entropy ?? 0} bit`,
        );
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <ConfigBar>
        <ConfigLine label={pick("长度", "Length")}>
          <SmallField
            value={params().length ?? "16"}
            onChange={(value) => setParam(id, "length", value)}
            placeholder="4 ~ 256"
            class="w-24"
            testID="pw-length"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("数量", "Count")}</Text>
          <SmallField
            value={params().count ?? "5"}
            onChange={(value) => setParam(id, "count", value)}
            placeholder="1 ~ 1000"
            class="w-24"
            testID="pw-count"
          />
        </ConfigLine>
        <ConfigLine label={pick("字符集", "Charsets")}>
          <Flag
            checked={params().lower !== "false"}
            label={pick("小写", "Lowercase")}
            onChange={(checked) => setParam(id, "lower", checked ? "true" : "false")}
            testID="pw-lower"
          />
          <Flag
            checked={params().upper !== "false"}
            label={pick("大写", "Uppercase")}
            onChange={(checked) => setParam(id, "upper", checked ? "true" : "false")}
            testID="pw-upper"
          />
          <Flag
            checked={params().digits !== "false"}
            label={pick("数字", "Digits")}
            onChange={(checked) => setParam(id, "digits", checked ? "true" : "false")}
            testID="pw-digits"
          />
          <Flag
            checked={params().symbols === "true"}
            label={pick("符号", "Symbols")}
            onChange={(checked) => setParam(id, "symbols", checked ? "true" : "false")}
            testID="pw-symbols"
          />
          <Flag
            checked={params().exclude_ambiguous === "true"}
            label={pick("排除易混淆字符", "Exclude ambiguous")}
            onChange={(checked) =>
              setParam(id, "exclude_ambiguous", checked ? "true" : "false")
            }
            testID="pw-ambiguous"
          />
        </ConfigLine>
        <ConfigureStrength
          percent={percent()}
          text={strengthText()}
          destructive={noType()}
        />
      </ConfigBar>
      <OutputPanel
        id={id}
        title={pick("随机密码", "Generated passwords")}
        prefix="pw"
        generateLabel={pick("生成", "Generate")}
        generateTestID="pw-generate"
        disabled={noType()}
        note={`${lineCount(session().output)} ${pick("行", "lines")}`}
        onGenerate={() => void runTool(id, true)}
      />
    </View>
  );
}

function ConfigureStrength(props: { percent: number; text: string; destructive: boolean }) {
  return (
    <ConfigLine label={pick("强度", "Strength")}>
      <View class="h-1.5 w-40 rounded-full bg-muted overflow-hidden">
        <View
          class={`h-full rounded-full ${props.destructive ? "bg-destructive" : "bg-primary"}`}
          style={{ width: `${props.percent}%` }}
        />
      </View>
      <Text
        class={`text-[12px] ${props.destructive ? "text-destructive" : "text-foreground"}`}
        testID="pw-strength"
      >
        {props.text}
      </Text>
    </ConfigLine>
  );
}

/* ------------------------------- Lorem Ipsum ------------------------------- */

export function LoremIpsumView(props: { entry: api.CatalogEntry }) {
  const id = "lorem_ipsum";
  useInitialGenerate(id);
  const session = () => sessionOf(id);
  const params = () => session().params;
  return (
    <GeneratorShell
      id={id}
      entry={props.entry}
      prefix="lorem"
      title="Lorem Ipsum"
      generateLabel={pick("重新生成", "Regenerate")}
      generateTestID="lorem-regenerate"
      note={`${lineCount(session().output)} ${pick("行", "lines")}`}
    >
      <ConfigLine label={pick("粒度", "Granularity")}>
        <Seg
          value={params().granularity ?? "paragraphs"}
          options={[
            { value: "words", label: pick("词", "Words") },
            { value: "sentences", label: pick("句", "Sentences") },
            { value: "paragraphs", label: pick("段", "Paragraphs") },
          ]}
          onChange={(value) => setParam(id, "granularity", value)}
          testIDPrefix="lorem-type"
        />
      </ConfigLine>
      <ConfigLine label={pick("数量", "Count")}>
        <SmallField
          value={params().count ?? "3"}
          onChange={(value) => setParam(id, "count", value)}
          placeholder="1 ~ 999"
          class="w-24"
          testID="lorem-count"
        />
        <Flag
          checked={params().start_lorem !== "false"}
          label={pick("以 Lorem ipsum 开头", "Start with Lorem ipsum")}
          onChange={(checked) => setParam(id, "start_lorem", checked ? "true" : "false")}
          testID="lorem-start"
        />
      </ConfigLine>
    </GeneratorShell>
  );
}

/* ------------------------------- HMAC ------------------------------- */

export function HmacGeneratorView(props: { entry: api.CatalogEntry }) {
  const id = "hmac_generator";
  useHandoffTool(id, false);
  const session = () => sessionOf(id);
  const params = () => session().params;
  const entryError = () => errorText(id);
  const algorithmChoices = () =>
    toolSpec(id).options.find((option) => option.key === "algorithm")?.choices ?? [];
  const missingSecret = () =>
    session().input !== "" && (params().secret ?? "") === "" && entryError() === "";
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <ConfigBar>
        <ConfigLine label="Secret Key">
          <SmallField
            masked
            value={params().secret ?? ""}
            onChange={(value) => setParam(id, "secret", value)}
            placeholder={pick("输入密钥…", "Enter secret key…")}
            class="w-72 max-w-full"
            accessibilityLabel="Secret Key"
            testID="hmac-secret"
          />
          <Text class="text-[11px] text-muted-foreground">
            {pick("仅本机内存计算，不落盘不上传", "Computed in memory only")}
          </Text>
        </ConfigLine>
        <ConfigLine label={pick("算法", "Algorithm")}>
          <ChoiceSelect
            value={params().algorithm ?? "sha256"}
            choices={algorithmChoices()}
            onChange={(value) => setParam(id, "algorithm", value)}
            testID="hmac-algorithm"
          />
          <Text class="text-[12px] text-muted-foreground">{pick("编码", "Encoding")}</Text>
          <Seg
            value={params().encoding ?? "hex"}
            options={[
              { value: "hex", label: "Hex" },
              { value: "base64", label: "Base64" },
              { value: "base64url", label: "Base64URL" },
            ]}
            onChange={(value) => setParam(id, "encoding", value)}
            testIDPrefix="hmac-encoding"
          />
        </ConfigLine>
      </ConfigBar>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <PanelHeader title={pick("消息", "Message")}>
            <Text class="text-[11px] font-mono text-muted-foreground">
              {`${lineCount(session().input)} ${pick("行", "lines")}`}
            </Text>
          </PanelHeader>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={session().input}
              onChange={({ value }) => setInput(id, value)}
              placeholder={pick("输入消息文本…", "Enter the message text…")}
              testID="hmac-message"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <PanelHeader title={pick("HMAC 摘要", "HMAC digest")}>
            <SendToMenu id={id} text={() => sessionOf(id).output} />
            <Btn
              variant="action"
              onPress={() => void copyOutput(id)}
              class="h-[22px] px-1.5"
              testID="hmac-copy"
            >
              <Icon name="copy" size={12} />
              <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
            </Btn>
          </PanelHeader>
          <If when={entryError() !== ""}>
            <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="hmac-error">
              <Text class="text-[12px] text-destructive">
                {`${t("错误")}: ${entryError()}`}
              </Text>
            </View>
          </If>
          <If when={missingSecret()}>
            <View class="shrink-0 w-full px-3 py-1.5 border-b border-border" testID="hmac-secret-hint">
              <Text class="text-[12px] text-destructive">
                {pick("请输入 Secret Key 后自动计算", "Enter a Secret Key to compute the HMAC")}
              </Text>
            </View>
          </If>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={entryError() !== "" ? "" : session().output}
              placeholder={pick(
                "输入消息与 Secret Key 后自动计算",
                "Enter a message and secret key to compute",
              )}
              testID="hmac-output"
              class={INPUT_CLASS}
            />
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}
