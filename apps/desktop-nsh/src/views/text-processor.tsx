//! 文本处理工具（json_minifier toolId）：33 项变换 + 查找替换 / 提取 / 词频 / 行操作 + 实时统计。

import { Clipboard, Scroll, Text, View, effect, signal } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup } from "nsh/base";

import * as api from "../api";
import { consumeHandoff, handoff } from "../handoff";
import { pick, t } from "../i18n";
import { toast } from "../state";
import { copyText, registerToolActions } from "../tool-session";
import { SendToMenu } from "../send-to-menu";
import { Btn, Icon, SmallField } from "../ui";
import { ToolHeader } from "../workspace-chrome";
import { utf8Bytes } from "./shared";

interface TextStats {
  chars: number;
  charsNoSpaces: number;
  words: number;
  lines: number;
  bytes: number;
  sentences: number;
  paragraphs: number;
}

interface TextOpResult {
  output: string;
  stats: TextStats;
}

interface TransformDef {
  id: string;
  zh: string;
  en: string;
}

const PRIMARY_TRANSFORMS: TransformDef[] = [
  { id: "escape", zh: "转义", en: "Escape" },
  { id: "unescape", zh: "去转义", en: "Unescape" },
  { id: "strip_whitespace", zh: "去空格", en: "Strip spaces" },
  { id: "url_encode", zh: "URL 编码", en: "URL encode" },
  { id: "url_encode_uri", zh: "URI 编码", en: "URI encode" },
  { id: "url_decode", zh: "URL 解码", en: "URL decode" },
  { id: "unicode_to_chinese", zh: "Unicode 转中文", en: "Unicode → Chinese" },
  { id: "chinese_to_unicode", zh: "中文转 Unicode", en: "Chinese → Unicode" },
  { id: "chinese_symbol_to_ascii", zh: "中文标点转英文", en: "CJK punctuation" },
  { id: "fullwidth_to_ascii", zh: "全角转半角", en: "Full-width → ASCII" },
  { id: "uppercase", zh: "大写", en: "UPPERCASE" },
  { id: "lowercase", zh: "小写", en: "lowercase" },
  { id: "capitalize_sentences", zh: "句首大写", en: "Sentence case" },
  { id: "capitalize_words", zh: "词首大写", en: "Title Case" },
  { id: "reverse_text", zh: "反转文本", en: "Reverse" },
  { id: "unique_lines", zh: "行去重", en: "Unique lines" },
  { id: "sort_lines", zh: "行排序", en: "Sort lines" },
  { id: "remove_consecutive_duplicates", zh: "删相邻重复", en: "Adjacent dedupe" },
];

const ADVANCED_TRANSFORMS: TransformDef[] = [
  { id: "camel_case", zh: "camelCase", en: "camelCase" },
  { id: "pascal_case", zh: "PascalCase", en: "PascalCase" },
  { id: "snake_case", zh: "snake_case", en: "snake_case" },
  { id: "kebab_case", zh: "kebab-case", en: "kebab-case" },
  { id: "constant_case", zh: "CONSTANT_CASE", en: "CONSTANT_CASE" },
  { id: "trim_lines", zh: "去行首尾空格", en: "Trim lines" },
  { id: "remove_empty_lines", zh: "删空行", en: "Remove empty lines" },
  { id: "remove_line_breaks", zh: "移除换行", en: "Remove line breaks" },
  { id: "to_crlf", zh: "LF→CRLF", en: "LF→CRLF" },
  { id: "to_lf", zh: "CRLF→LF", en: "CRLF→LF" },
  { id: "sort_lines_desc", zh: "行倒序", en: "Sort lines desc" },
  { id: "natural_sort_lines", zh: "自然排序", en: "Natural sort" },
  { id: "reverse_lines", zh: "反转行序", en: "Reverse lines" },
  { id: "shuffle_lines", zh: "打乱行序", en: "Shuffle lines" },
  { id: "swap_case", zh: "大小写互换", en: "Swap case" },
];

const EXTRACT_PRESETS: Array<{ id: string; zh: string; en: string }> = [
  { id: "url", zh: "URL", en: "URL" },
  { id: "email", zh: "邮箱", en: "Email" },
  { id: "ip", zh: "IP 地址", en: "IP address" },
  { id: "date", zh: "日期", en: "Date" },
  { id: "quoted", zh: "引号内文本", en: "Quoted text" },
];

const inputSig = signal("");
const outputSig = signal("");
const statsSig = signal<TextStats | null>(null);
const errorSig = signal<string | null>(null);
const advancedOpenSig = signal(false);
const findSig = signal("");
const replaceSig = signal("");
const findRegexSig = signal(true);
const findCaseSig = signal(false);
const keywordSig = signal("");
const prefixSig = signal("");
const suffixSig = signal("");

function statsOf(text: string): TextStats {
  let chars = 0;
  let charsNoSpaces = 0;
  for (const ch of text) {
    chars += 1;
    if (!/\s/.test(ch)) charsNoSpaces += 1;
  }
  return {
    chars,
    charsNoSpaces,
    words: text.trim() === "" ? 0 : text.trim().split(/\s+/).length,
    lines: text === "" ? 0 : text.split("\n").length,
    bytes: utf8Bytes(text),
    sentences: (text.match(/[^.!?。！？]+[.!?。！？]+/g) ?? []).length,
    paragraphs: text.split(/\n{2,}/).filter((part) => part.trim().length > 0).length,
  };
}

let outputStatsCache: { text: string; stats: TextStats | null } | null = null;

/** 输出侧统计按文本缓存，避免每次渲染重新扫描整段文本。 */
function cachedOutputStats(text: string): TextStats | null {
  if (outputStatsCache && outputStatsCache.text === text) return outputStatsCache.stats;
  const stats = text === "" ? null : statsOf(text);
  outputStatsCache = { text, stats };
  return stats;
}

export function TextProcessorView(props: { entry: api.CatalogEntry }) {
  effect(() =>
    registerToolActions("json_minifier", {
      clearInput: () => {
        inputSig.set("");
        outputSig.set("");
        errorSig.set(null);
        statsSig.set(statsOf(""));
      },
      copyOutput: () => {
        const value = outputSig();
        if (value) void copyText(value);
      },
    }),
  );
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== "json_minifier") return;
    const timer = setTimeout(() => {
      const text = consumeHandoff("json_minifier");
      if (text !== null) {
        inputSig.set(text);
        statsSig.set(statsOf(text));
      }
    }, 0);
    return () => clearTimeout(timer);
  });
  const stats = () => statsSig();
  const apply = async (params: Record<string, string>): Promise<void> => {
    const source = inputSig();
    if (source.trim() === "") {
      toast("info", pick("请先输入内容", "Enter some text first"));
      return;
    }
    try {
      const result = await api.request<TextOpResult>("text.op", {
        input: source,
        params,
      });
      outputSig.set(result.output);
      statsSig.set(result.stats);
      errorSig.set(null);
      if (result.output === source) toast("info", pick("内容没有变化", "No change"));
    } catch (error) {
      errorSig.set(error instanceof Error ? error.message : String(error));
    }
  };
  const transform = (id: string) => void apply({ op: "transform", transform: id });
  const statsLine = (value: TextStats | null) =>
    value
      ? `${pick("字符", "Chars")} ${value.chars} · ${pick("不含空格", "No space")} ${value.charsNoSpaces} · ${pick("单词", "Words")} ${value.words} · ${pick("行", "Lines")} ${value.lines} · ${pick("字节", "Bytes")} ${value.bytes} · ${pick("句子", "Sentences")} ${value.sentences} · ${pick("段落", "Paragraphs")} ${value.paragraphs}`
      : pick("等待输入…", "Waiting for input…");
  const outputStats = () => cachedOutputStats(outputSig());
  const transformButton = (item: TransformDef) => (
    <Btn
      onPress={() => transform(item.id)}
      disabled={inputSig().trim() === ""}
      testID={`textproc-btn-${item.id}`}
      class="h-[26px] px-2 rounded-[6px] border border-border hover:bg-accent disabled:opacity-40"
    >
      <Text class="text-[12px] text-foreground">{pick(item.zh, item.en)}</Text>
    </Btn>
  );
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <View class="shrink-0 w-full flex-col gap-1.5 px-3 py-2 border-b border-border">
        <View class="w-full flex-row flex-wrap items-center gap-1">
          <Each of={PRIMARY_TRANSFORMS} key={(item) => item.id}>
            {(item) => transformButton(item())}
          </Each>
        </View>
        <View class="w-full flex-row items-center gap-2">
          <Btn
            onPress={() => advancedOpenSig.set(!advancedOpenSig())}
            class="h-[26px] px-2 rounded-[6px] border border-border hover:bg-accent"
            testID="textproc-advanced-toggle"
          >
            <Icon
              name={advancedOpenSig() ? "chevron-down" : "chevron-right"}
              size={12}
              color="muted-foreground"
            />
            <Text class="text-[12px] text-foreground">
              {pick("高级转换与查找替换", "Advanced transforms & find/replace")}
            </Text>
          </Btn>
          <If when={errorSig() !== null}>
            <Text class="text-[12px] text-destructive">{errorSig() ?? ""}</Text>
          </If>
        </View>
        <If when={advancedOpenSig()}>
          <View class="w-full flex-col gap-2 pt-1">
            <View class="w-full flex-row flex-wrap items-center gap-1">
              <Each of={ADVANCED_TRANSFORMS} key={(item) => item.id}>
                {(item) => transformButton(item())}
              </Each>
            </View>
            <View class="w-full flex-row flex-wrap items-center gap-1.5">
              <SmallField
                value={findSig()}
                onChange={findSig.set}
                placeholder={pick("查找", "Find")}
                class="w-[150px]"
                testID="textproc-find"
              />
              <SmallField
                value={replaceSig()}
                onChange={replaceSig.set}
                placeholder={pick("替换为", "Replace with")}
                class="w-[150px]"
                testID="textproc-replace"
              />
              <Btn
                onPress={() =>
                  void apply({
                    op: "find_replace",
                    pattern: findSig(),
                    replacement: replaceSig(),
                    regex: findRegexSig() ? "true" : "false",
                    case_sensitive: findCaseSig() ? "true" : "false",
                  })
                }
                class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
                testID="textproc-find-replace"
              >
                <Text class="text-[12px] text-foreground">{pick("替换", "Replace")}</Text>
              </Btn>
              <Btn
                onPress={() => findRegexSig.set(!findRegexSig())}
                classList={{ "border-primary bg-sidebar-accent": findRegexSig() }}
                class="h-7 px-2 rounded-[6px] border border-border"
                testID="textproc-find-regex"
              >
                <Text class="text-[12px] text-foreground">{pick("正则", "Regex")}</Text>
              </Btn>
              <Btn
                onPress={() => findCaseSig.set(!findCaseSig())}
                classList={{ "border-primary bg-sidebar-accent": findCaseSig() }}
                class="h-7 px-2 rounded-[6px] border border-border"
                testID="textproc-find-case"
              >
                <Text class="text-[12px] text-foreground">{pick("区分大小写", "Case")}</Text>
              </Btn>
            </View>
            <View class="w-full flex-row flex-wrap items-center gap-1.5">
              <Each of={EXTRACT_PRESETS} key={(preset) => preset.id}>
                {(preset) => (
                  <Btn
                    onPress={() => void apply({ op: "extract", preset: preset().id })}
                    class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
                    testID={`textproc-extract-${preset().id}`}
                  >
                    <Text class="text-[12px] text-foreground">
                      {`${pick("提取", "Extract")} ${pick(preset().zh, preset().en)}`}
                    </Text>
                  </Btn>
                )}
              </Each>
              <Btn
                onPress={() => void apply({ op: "word_freq" })}
                class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
                testID="textproc-wordfreq"
              >
                <Text class="text-[12px] text-foreground">{pick("词频统计", "Word frequency")}</Text>
              </Btn>
            </View>
            <View class="w-full flex-row flex-wrap items-center gap-1.5">
              <SmallField
                value={keywordSig()}
                onChange={keywordSig.set}
                placeholder={pick("关键字", "Keyword")}
                class="w-[140px]"
                testID="textproc-keyword"
              />
              <Btn
                onPress={() => void apply({ op: "remove_lines_with", keyword: keywordSig() })}
                class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
                testID="textproc-remove-lines"
              >
                <Text class="text-[12px] text-foreground">
                  {pick("删除包含关键字的行", "Remove lines with keyword")}
                </Text>
              </Btn>
              <SmallField
                value={prefixSig()}
                onChange={prefixSig.set}
                placeholder={pick("前缀", "Prefix")}
                class="w-[100px]"
                testID="textproc-prefix"
              />
              <SmallField
                value={suffixSig()}
                onChange={suffixSig.set}
                placeholder={pick("后缀", "Suffix")}
                class="w-[100px]"
                testID="textproc-suffix"
              />
              <Btn
                onPress={() =>
                  void apply({ op: "add_prefix", prefix: prefixSig(), suffix: suffixSig() })
                }
                class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
                testID="textproc-add-prefix"
              >
                <Text class="text-[12px] text-foreground">
                  {pick("添加前缀/后缀", "Add prefix/suffix")}
                </Text>
              </Btn>
              <Btn
                onPress={() => void apply({ op: "number_lines" })}
                class="h-7 px-2 rounded-[6px] border border-border hover:bg-accent"
                testID="textproc-number-lines"
              >
                <Text class="text-[12px] text-foreground">{pick("添加行号", "Number lines")}</Text>
              </Btn>
            </View>
          </View>
        </If>
      </View>
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={200} class="min-w-0 min-h-0 flex-col border-r border-border">
          <View class="h-7 shrink-0 w-full flex-row items-center gap-1 px-2 border-b border-input">
            <Text class="flex-1 text-[12px] font-medium text-foreground truncate">
              {pick("输入", "Input")}
            </Text>
            <Btn
              variant="action"
              onPress={() => {
                void (async () => {
                  try {
                    const text = await Clipboard.readText();
                    inputSig.set(text);
                    statsSig.set(statsOf(text));
                  } catch {
                    /* ignore */
                  }
                })();
              }}
              class="h-[22px] px-1.5"
              testID="textproc-paste"
            >
              <Text class="text-[11px] text-muted-foreground">{pick("粘贴", "Paste")}</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => {
                void (async () => {
                  try {
                    const paths = await api.request<string[]>("files.pick", {
                      title: t("打开文件"),
                      filterName: t("文件"),
                      extensions: [],
                      multiple: false,
                    });
                    if (paths[0]) {
                      const file = await api.request<api.TextFilePayload>("files.read_text", {
                        path: paths[0],
                        maxBytes: 20 * 1024 * 1024,
                      });
                      inputSig.set(file.content);
                      statsSig.set(statsOf(file.content));
                    }
                  } catch {
                    /* ignore */
                  }
                })();
              }}
              class="h-[22px] px-1.5"
              testID="textproc-open"
            >
              <Text class="text-[11px] text-muted-foreground">{pick("打开", "Open")}</Text>
            </Btn>
            <Btn
              variant="action"
              onPress={() => {
                inputSig.set("");
                statsSig.set(null);
              }}
              class="h-[22px] px-1.5"
              testID="textproc-clear"
            >
              <Text class="text-[11px] text-muted-foreground">{pick("清空", "Clear")}</Text>
            </Btn>
          </View>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              value={inputSig()}
              onChange={({ value }) => {
                inputSig.set(value);
                statsSig.set(statsOf(value));
              }}
              placeholder={t("在这里输入或粘贴内容…")}
              testID="textproc-input"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
            />
          </View>
          <View class="h-[24px] shrink-0 w-full flex-row items-center gap-2 px-2 border-t border-border">
            <Text class="flex-1 text-[11px] font-mono text-muted-foreground truncate" testID="textproc-stats">
              {statsLine(stats())}
            </Text>
            <Btn
              variant="action"
              onPress={() => void copyText(statsLine(stats()))}
              class="h-[20px] px-1"
              testID="textproc-stats-copy"
            >
              <Icon name="copy" size={11} />
            </Btn>
          </View>
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <View class="h-7 shrink-0 w-full flex-row items-center gap-2 px-2 border-b border-input">
            <Text class="flex-1 text-[12px] font-medium text-foreground truncate">
              {pick("输出", "Output")}
            </Text>
            <Btn
              variant="action"
              onPress={() => {
                inputSig.set(outputSig());
                outputSig.set("");
                statsSig.set(statsOf(inputSig()));
              }}
              class="h-[22px] px-1.5"
              testID="textproc-as-input"
            >
              <Text class="text-[11px] text-muted-foreground">
                {pick("作为输入", "Use as input")}
              </Text>
            </Btn>
            <SendToMenu id="json_minifier" text={() => outputSig()} />
            <Btn
              variant="action"
              onPress={() => void copyText(outputSig())}
              class="h-[22px] px-1.5"
              testID="textproc-copy"
            >
              <Icon name="copy" size={12} />
            </Btn>
          </View>
          <View class="flex-1 min-h-0 w-full p-1.5">
            <Input autoCorrect={false}
              multiline
              readonly
              value={outputSig()}
              placeholder={t("结果会显示在这里")}
              testID="textproc-output"
              class="w-full h-full p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
            />
          </View>
          <View class="h-[24px] shrink-0 w-full flex-row items-center gap-2 px-2 border-t border-border">
            <Text
              class="flex-1 text-[11px] font-mono text-muted-foreground truncate"
              testID="textproc-output-stats"
            >
              {statsLine(outputStats())}
            </Text>
            <Btn
              variant="action"
              onPress={() => void copyText(statsLine(outputStats()))}
              class="h-[20px] px-1"
              testID="textproc-output-stats-copy"
            >
              <Icon name="copy" size={11} />
            </Btn>
          </View>
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

/** 供 Scroll 引用（保持导入一致性）；当前输出区使用编辑器自带滚动。 */
export type { Scroll };
