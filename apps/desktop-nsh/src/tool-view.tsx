//! 工具页：统一工具面板（头部 + caption 配置栏 + 执行条 + 左右分栏）与工作区分发。

import { Image, Scroll, Text, View, effect, type JSX } from "nsh";
import {
  Input,
  ResizablePanel,
  ResizablePanelGroup,
  Select,
} from "nsh/base";

import * as api from "./api";
import type { CatalogEntry, OptionSpec, ToolSpec } from "./api";
import { find } from "./catalog";
import { consumeHandoff, handoff } from "./handoff";
import { pick, t } from "./i18n";
import { SendToMenu } from "./send-to-menu";
import {
  clearInput,
  clearOutput,
  chooseInputFile,
  copyOutput,
  copyText,
  fillSample,
  runTool,
  saveOutput,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
  usesFilePathInput,
  type ToolSession,
} from "./tool-session";
import { Btn, Icon, SearchAnchor, SmallField, Toggle } from "./ui";
import { charCount } from "./views/shared";
import { Base64View, CertificateView, HashView, PublicKeyView } from "./views/codecs";
import { ColorView, CronView, IpParserView, JwtView, OtpView, TimestampView } from "./views/converters";
import {
  SqlFormatterView,
  TomlFormatterView,
  XmlFormatterView,
  XmlXsdTesterView,
  YamlFormatterView,
} from "./views/formatters";
import {
  HmacGeneratorView,
  LoremIpsumView,
  NanoidGeneratorView,
  PasswordGeneratorView,
  UlidGeneratorView,
  UuidGeneratorView,
} from "./views/generators";
import { AesCryptoView, BasicAuthView, GzipView, HtmlView } from "./views/codec-tools";
import { Ipv4SubnetView, VideoToGifView } from "./views/network-media";
import {
  DuplicateView,
  FolderAnalyzerView,
  JsonCsvView,
  JsonTableView,
  ListCompareView,
  NumberBaseView,
} from "./views/data-tools";
import { JsonFormatterView } from "./views/json-formatter";
import {
  ColorBlindnessView,
  ImageConverterView,
  ImageMetadataView,
  PngCompressorView,
  QrCodeView,
} from "./views/media";
import { RegexLabView } from "./views/regex-lab";
import { TextCompareView } from "./views/text-compare";
import { TextProcessorView } from "./views/text-processor";
import { PanelHeader, ToolHeader } from "./workspace-chrome";
import { EditorWorkspace } from "./workspaces/editor";
import { MarkdownWorkspace } from "./workspaces/markdown";
import { OfficeWorkspace } from "./workspaces/office";
import { PdfWorkspace } from "./workspaces/pdf";

function firstLine(text: string): string {
  const line = text.split("\n")[0] ?? text;
  return Array.from(line).slice(0, 80).join("");
}

/** 工具页入口：按 workspaceKind 分派到专用文档工作区或通用面板。 */
export function ToolView(props: { toolId: string }) {
  const entry = find(props.toolId);
  if (!entry) {
    return (
      <View class="flex-1 items-center justify-center">
        <Text class="text-[15px] text-foreground">{t("打开工具")}</Text>
      </View>
    );
  }
  const spec = toolSpec(props.toolId);
  if (spec?.workspaceKind === "text_editor") return <EditorWorkspace entry={entry} />;
  if (spec?.workspaceKind === "markdown") return <MarkdownWorkspace entry={entry} />;
  if (spec?.workspaceKind === "pdf") return <PdfWorkspace entry={entry} />;
  if (spec?.workspaceKind === "office") return <OfficeWorkspace entry={entry} />;
  switch (props.toolId) {
    case "regex_tester":
      return <RegexLabView entry={entry} />;
    case "json_minifier":
      return <TextProcessorView entry={entry} />;
    case "text_compare":
      return <TextCompareView entry={entry} />;
    case "json_formatter":
      return <JsonFormatterView entry={entry} />;
    case "xml_formatter":
      return <XmlFormatterView entry={entry} />;
    case "yaml_formatter":
      return <YamlFormatterView entry={entry} />;
    case "toml_formatter":
      return <TomlFormatterView entry={entry} />;
    case "sql_formatter":
      return <SqlFormatterView entry={entry} />;
    case "xml_xsd_tester":
      return <XmlXsdTesterView entry={entry} />;
    case "uuid_generator":
      return <UuidGeneratorView entry={entry} />;
    case "ulid_generator":
      return <UlidGeneratorView entry={entry} />;
    case "nanoid_generator":
      return <NanoidGeneratorView entry={entry} />;
    case "password_generator":
      return <PasswordGeneratorView entry={entry} />;
    case "lorem_ipsum":
      return <LoremIpsumView entry={entry} />;
    case "hmac_generator":
      return <HmacGeneratorView entry={entry} />;
    case "aes_crypto":
      return <AesCryptoView entry={entry} />;
    case "basic_auth_generator":
      return <BasicAuthView entry={entry} />;
    case "gzip_codec":
      return <GzipView entry={entry} />;
    case "html_codec":
      return <HtmlView entry={entry} />;
    case "ipv4_subnet_calculator":
      return <Ipv4SubnetView entry={entry} />;
    case "video_to_gif":
      return <VideoToGifView entry={entry} />;
    case "timestamp_converter":
      return <TimestampView entry={entry} />;
    case "color_converter":
      return <ColorView entry={entry} />;
    case "cron_parser":
      return <CronView entry={entry} />;
    case "otp_generator":
      return <OtpView entry={entry} />;
    case "jwt_parser":
      return <JwtView entry={entry} />;
    case "ip_parser":
      return <IpParserView entry={entry} />;
    case "base64_codec":
      return <Base64View entry={entry} />;
    case "hash_calculator":
      return <HashView entry={entry} />;
    case "certificate_decoder":
      return <CertificateView entry={entry} />;
    case "public_key_decoder":
      return <PublicKeyView entry={entry} />;
    case "json_csv_converter":
      return <JsonCsvView entry={entry} />;
    case "json_array_table":
      return <JsonTableView entry={entry} />;
    case "number_base_converter":
      return <NumberBaseView entry={entry} />;
    case "duplicate_detector":
      return <DuplicateView entry={entry} />;
    case "list_comparer":
      return <ListCompareView entry={entry} />;
    case "folder_analyzer":
      return <FolderAnalyzerView entry={entry} />;
    case "qrcode_tool":
      return <QrCodeView entry={entry} />;
    case "image_converter":
      return <ImageConverterView entry={entry} />;
    case "png_compressor":
      return <PngCompressorView entry={entry} />;
    case "color_blindness_simulator":
      return <ColorBlindnessView entry={entry} />;
    case "image_metadata":
      return <ImageMetadataView entry={entry} />;
    default:
      return <GenericTool entry={entry} spec={spec} />;
  }
}

function GenericTool(props: { entry: CatalogEntry; spec: ToolSpec }) {
  const id = props.entry.id;
  const spec = props.spec;
  const session = () => sessionOf(id);
  // 生成器类工具打开即自动生成一次（对齐 Tauri 初始即有内容的体验）。
  effect(() => {
    if (spec.live && !spec.needsInput && session().output === "" && !session().running) {
      const timer = setTimeout(() => {
        const current = sessionOf(id);
        if (current.output === "" && !current.running) void runTool(id, true);
      }, 0);
      return () => clearTimeout(timer);
    }
  });
  // 消费工具间交接文本（剪贴板检测 / Send-to / 命令面板检测分组）。
  effect(() => {
    const pending = handoff();
    if (!pending || pending.toolId !== id) return;
    const timer = setTimeout(() => {
      const text = consumeHandoff(id);
      if (text !== null) {
        setInput(id, text);
        if (!spec.live) void runTool(id, true);
      }
    }, 0);
    return () => clearTimeout(timer);
  });
  return (
    <View class="flex-1 min-h-0 min-w-0 flex-col rounded-[14px] border border-border bg-card overflow-hidden">
      <ToolHeader entry={props.entry} />
      <GenericToolbar id={id} spec={spec} session={session} />
      {spec.options.length > 0 ? <ConfigArea id={id} options={spec.options} /> : null}
      <ResizablePanelGroup
        axis="horizontal"
        class="flex-1 min-h-0 w-full flex-row"
        handleClass="w-[2px] bg-border"
        handleAccessibilityLabel={t("调整分栏")}
      >
        <ResizablePanel minSize={180} class="min-w-0 min-h-0 flex-col border-r border-border">
          <InputPanel id={id} spec={spec} session={session} />
        </ResizablePanel>
        <ResizablePanel class="min-w-0 min-h-0 flex-col">
          <OutputPanel id={id} spec={spec} session={session} />
        </ResizablePanel>
      </ResizablePanelGroup>
    </View>
  );
}

function GenericToolbar(props: {
  id: string;
  spec: ToolSpec;
  session: () => ToolSession;
}) {
  const status = () => {
    const current = props.session();
    if (current.running) return t("运行中…");
    if (current.error) return `${t("错误")}: ${firstLine(current.error)}`;
    if (current.elapsedMs > 0) return `${t("就绪")} · ${current.elapsedMs.toFixed(2)} ms`;
    return t("就绪");
  };
  return (
    <View class="min-h-10 shrink-0 w-full flex-row flex-wrap items-center gap-2 px-3 py-1 border-b border-border">
      <Btn
        variant="primary"
        onPress={() => void runTool(props.id)}
        disabled={props.session().running}
        class="h-7 px-3"
        testID="tool-run"
      >
        <Icon name="play" size={14} color="primary-foreground" />
        <Text class="text-[12px] text-primary-foreground">{t(props.spec.runLabel)}</Text>
      </Btn>
      <Btn variant="ghost" onPress={() => clearInput(props.id)} class="h-7 px-2" testID="tool-clear-input">
        <Text class="text-[12px] text-foreground">{t("清空")}</Text>
      </Btn>
      <Btn variant="ghost" onPress={() => clearOutput(props.id)} class="h-7 px-2">
        <Text class="text-[12px] text-foreground">{t("清空输出")}</Text>
      </Btn>
      <Btn variant="ghost" onPress={() => fillSample(props.id)} class="h-7 px-2" testID="tool-sample">
        <Text class="text-[12px] text-foreground">{t("样例")}</Text>
      </Btn>
      {props.spec.live ? (
        <View class="h-[20px] px-1.5 items-center justify-center rounded-[6px] border border-border">
          <Text class="text-[11px] text-muted-foreground">
            {pick("自动运行", "Auto")}
          </Text>
        </View>
      ) : null}
      <View class="flex-1 min-w-[80px]" />
      <Text
        class={`min-w-0 max-w-full text-[12px] font-mono truncate ${
          props.session().error ? "text-destructive" : "text-muted-foreground"
        }`}
      >
        {status()}
      </Text>
    </View>
  );
}

/** 配置项当前值。 */
function paramValue(id: string, key: string, fallback: string): string {
  return sessionOf(id).params[key] ?? fallback;
}

function optionVisible(id: string, option: OptionSpec): boolean {
  const rule = option.visibleWhen;
  if (!rule) return true;
  const current = paramValue(id, rule.key, "");
  return rule.values.includes(current);
}

function ConfigArea(props: { id: string; options: OptionSpec[] }) {
  const visibleOptions = () => props.options.filter((option) => optionVisible(props.id, option));
  return (
    <SearchAnchor
      anchor={`${props.id}:config`}
      testID="tool-config"
      class="shrink-0 w-full max-h-[240px] border-b border-border overflow-hidden"
    >
      <Scroll class="w-full" wheelMomentum>
        <View class="w-full flex-col gap-2 px-3 py-2">
          <Each of={visibleOptions()} key={(option) => option.key}>
            {(option) => (
              <ConfigRow id={props.id} option={option()} />
            )}
          </Each>
        </View>
      </Scroll>
    </SearchAnchor>
  );
}

function ConfigRow(props: { id: string; option: OptionSpec }) {
  const option = props.option;
  const value = () => paramValue(props.id, option.key, option.default);
  return (
    <View class="w-full flex-row items-start gap-2">
      <View class="w-24 shrink-0 pt-[5px]">
        <Text class="text-[12px] text-muted-foreground">{t(option.label)}</Text>
      </View>
      <View class="flex-1 min-w-0 min-h-7 flex-row items-center flex-wrap">
        <OptionControl id={props.id} option={option} value={value} />
      </View>
    </View>
  );
}

function OptionControl(props: { id: string; option: OptionSpec; value: () => string }) {
  const option = props.option;
  if (option.kind === "text") {
    if (option.multiline) {
      return (
        <Input autoCorrect={false}
          multiline
          value={props.value()}
          onChange={({ value }) => setParam(props.id, option.key, value)}
          placeholder={option.placeholder ? t(option.placeholder) : undefined}
          testID={`cfg-${option.key}`}
          class="w-full min-h-[72px] h-[88px] p-2 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
        />
      );
    }
    return (
      <SmallField
        value={props.value()}
        onChange={(next) => setParam(props.id, option.key, next)}
        placeholder={option.placeholder ? t(option.placeholder) : undefined}
        class="w-[220px] max-w-full"
        testID={`cfg-${option.key}`}
      />
    );
  }
  if (option.kind === "password") {
    return (
      <SmallField
        masked
        value={props.value()}
        onChange={(next) => setParam(props.id, option.key, next)}
        placeholder={option.placeholder ? t(option.placeholder) : undefined}
        class="w-[220px] max-w-full"
        testID={`cfg-${option.key}`}
      />
    );
  }
  if (option.kind === "select") {
    const currentTitle = () => {
      const found = option.choices.find((choice) => choice.value === props.value());
      return found ? pick(found.zh, found.en) : props.value();
    };
    const items = () =>
      option.choices.map((choice) => ({
        value: choice.value,
        title: pick(choice.zh, choice.en),
      }));
    return (
      <Select
        items={items()}
        value={props.value()}
        onChange={({ value }) => {
          if (value !== null) setParam(props.id, option.key, value);
        }}
        testID={`cfg-${option.key}`}
        accessibilityLabel={t(option.label)}
        offset={4}
        popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md max-h-[280px]"
        listClass="flex-col"
        itemClass="h-7 px-2 rounded-[6px] flex-row items-center text-[12px] text-popover-foreground focus:bg-accent selected:bg-sidebar-accent"
        trigger={
          <View class="h-7 min-w-[120px] max-w-[220px] flex-row items-center justify-between gap-2 px-2 rounded-[6px] border border-input bg-card hover:bg-accent">
            <Text class="text-[12px] text-foreground truncate" testID={`cfg-${option.key}-value`}>
              {currentTitle()}
            </Text>
            <Icon name="chevron-down" size={12} color="muted-foreground" />
          </View>
        }
      />
    );
  }
  if (option.kind === "seg") {
    return (
      <View class="flex-row items-center h-7 p-[2px] gap-[2px] rounded-[6px] border border-border bg-muted">
        <Each of={option.choices} key={(choice) => choice.value}>
          {(choice) => {
            const item = choice();
            const active = () => props.value() === item.value;
            return (
              <Btn
                onPress={() => setParam(props.id, option.key, item.value)}
                testID={`cfg-${option.key}-${item.value}`}
                class={`h-6 px-2.5 rounded-[6px] ${
                  active()
                    ? "bg-card border border-card-hover-border"
                    : "border border-transparent"
                }`}
              >
                <Text
                  class={`text-[12px] ${
                    active() ? "font-medium text-foreground" : "text-muted-foreground"
                  }`}
                >
                  {pick(item.zh, item.en)}
                </Text>
              </Btn>
            );
          }}
        </Each>
      </View>
    );
  }
  if (option.kind === "choice") {
    return (
      <View class="flex-row flex-wrap items-center gap-1">
        <Each of={option.choices} key={(choice) => choice.value}>
          {(choice) => {
            const item = choice();
            const active = () => props.value() === item.value;
            return (
              <Btn
                onPress={() => setParam(props.id, option.key, item.value)}
                testID={`cfg-${option.key}-${item.value}`}
                class={`h-[26px] px-2 rounded-[6px] border ${
                  active()
                    ? "border-card-hover-border bg-sidebar-accent"
                    : "border-border"
                } hover:bg-accent`}
              >
                <Text
                  class={`text-[12px] ${
                    active() ? "font-medium text-foreground" : "text-ink-2"
                  }`}
                >
                  {pick(item.zh, item.en)}
                </Text>
              </Btn>
            );
          }}
        </Each>
      </View>
    );
  }
  return (
    <View class="flex-row items-center gap-1.5">
      <Toggle
        checked={props.value() === "true"}
        onChange={(checked) => setParam(props.id, option.key, checked ? "true" : "false")}
        label={t(option.label)}
      />
      <Text class="text-[12px] text-muted-foreground">{t(option.label)}</Text>
    </View>
  );
}

function InputPanel(props: {
  id: string;
  spec: ToolSpec;
  session: () => ToolSession;
}) {
  const { id, spec } = props;
  const stats = () => {
    const input = props.session().input;
    return `${charCount(input)} ${t("字符")} · ${
      input === "" ? 0 : input.split("\n").length
    } ${t("行")}`;
  };
  if (spec.inputKind === "none") {
    return (
      <View class="w-full h-full min-h-0 min-w-0 flex-col">
        <PanelHeader title={t(spec.inputLabel)} />
        <View class="flex-1 min-h-0 w-full items-center justify-center p-4">
          <View class="w-full max-w-[280px] flex-col items-center gap-2">
            <View class="size-9 items-center justify-center rounded-[10px] border border-border bg-surface-2">
              <Icon name="sparkles" size={18} color="ink-2" />
            </View>
            <Text class="text-[13px] font-medium text-foreground">
              {pick("此工具无需输入", "No input needed")}
            </Text>
            <Text class="text-[12px] text-muted-foreground text-center">
              {pick(
                "调整上方配置即可生成结果；生成类工具会自动刷新。",
                "Adjust the configuration above to generate results; generator tools refresh automatically.",
              )}
            </Text>
          </View>
        </View>
      </View>
    );
  }
  return (
    <SearchAnchor
      anchor={`${id}:input`}
      testID="tool-input-panel"
      class="w-full h-full min-h-0 min-w-0 flex-col"
    >
      <PanelHeader title={t(spec.inputLabel)}>
        {spec.inputKind === "file" ||
        spec.inputKind === "folder" ||
        spec.inputKind === "image" ||
        usesFilePathInput(id) ? (
          <Btn
            variant="action"
            onPress={() => void chooseInputFile(id)}
            class="h-[22px] px-1.5"
            testID="tool-pick-input"
          >
            <Icon name="folder-open" size={12} />
            <Text class="text-[12px] text-muted-foreground">
              {t(spec.inputKind === "folder" ? "选择文件夹" : "选择文件")}
            </Text>
          </Btn>
        ) : null}
        <Text class="text-[11px] font-mono text-muted-foreground">{stats()}</Text>
      </PanelHeader>
      <View class="flex-1 min-h-0 w-full p-1.5">
        <Input autoCorrect={false}
          multiline
          value={props.session().input}
          onChange={({ value }) => setInput(id, value)}
          onSubmit={() => void runTool(id)}
          placeholder={t(spec.placeholder)}
          testID="tool-input"
          class="w-full h-full flex-1 p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
        />
      </View>
    </SearchAnchor>
  );
}

function OutputPanel(props: {
  id: string;
  spec: ToolSpec;
  session: () => ToolSession;
}) {
  const { id, spec } = props;
  const outputText = () => {
    const current = props.session();
    if (current.error) return `${t("错误")}: ${current.error}`;
    if (current.running) return t("运行中…");
    return current.output;
  };
  const preview = () => props.session().preview;
  const alerts = () => props.session().alerts;
  const extra = () => props.session().extra as Record<string, unknown> | null;
  const hasRows = () => {
    const value = extra();
    return !!value && Array.isArray(value.rows) && (value.rows as unknown[]).length > 0;
  };
  const hasTable = () => {
    const value = extra();
    return !!value && Array.isArray(value.columns) && Array.isArray(value.rows);
  };
  return (
    <SearchAnchor
      anchor={`${id}:output`}
      testID="tool-output-panel"
      class="w-full h-full min-h-0 min-w-0 flex-col"
    >
      <PanelHeader title={t(spec.outputLabel)}>
        <SendToMenu id={id} text={() => props.session().output} />
        <Btn
          variant="action"
          onPress={() => void saveOutput(id)}
          class="h-[22px] px-1.5"
          testID="tool-save-output"
        >
          <Icon name="save" size={12} />
          <Text class="text-[12px] text-muted-foreground">{t("保存结果")}</Text>
        </Btn>
        <Btn
          variant="action"
          onPress={() => void copyOutput(id)}
          class="h-[22px] px-1.5"
          testID="tool-copy-output"
        >
          <Icon name="copy" size={12} />
          <Text class="text-[12px] text-muted-foreground">{t("复制结果")}</Text>
        </Btn>
      </PanelHeader>
      <If when={alerts().length > 0}>
        <View class="shrink-0 w-full flex-col gap-1 px-2 py-1.5 border-b border-border bg-muted">
          <Each of={alerts()} key={(message) => message}>
            {(message) => (
              <Text class="text-[12px] text-warning">
                {`⚠ ${message()}`}
              </Text>
            )}
          </Each>
        </View>
      </If>
      <If when={preview()}>
        {(image) => (
          <PreviewPane image={image()} />
        )}
      </If>
      <If when={hasRows()}>
        <ExtraRows rows={extra()?.rows as ExtraRow[]} />
      </If>
      <If when={!hasRows() && hasTable()}>
        <ExtraTable
          columns={extra()?.columns as string[]}
          rows={extra()?.rows as string[][]}
        />
      </If>
      <If when={!hasRows() && !hasTable()}>
        <View class="flex-1 min-h-0 w-full p-1.5">
          <Input autoCorrect={false}
            multiline
            readonly
            value={outputText()}
            placeholder={t("结果会显示在这里")}
            testID="tool-output"
            class="w-full h-full flex-1 p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
          />
        </View>
      </If>
    </SearchAnchor>
  );
}

interface ExtraRow {
  key?: string;
  label?: string;
  value?: string;
}

function rowLabel(row: ExtraRow): string {
  const label = row.key ?? row.label ?? "";
  if (label.startsWith("tools.")) return t(label);
  return label;
}

function ExtraRows(props: { rows: ExtraRow[] }) {
  return (
    <View class="flex-1 min-h-0 w-full p-1.5">
      <Scroll class="w-full h-full" wheelMomentum>
        <View class="w-full flex-col gap-1 p-1">
          <Each of={props.rows} key={(row) => `${row.key ?? row.label ?? ""}-${row.value ?? ""}`}>
            {(row) => (
              <View class="w-full flex-row items-start gap-2 px-2 py-1.5 rounded-[6px] hover:bg-accent">
                <View class="w-[104px] shrink-0">
                  <Text class="text-[12px] text-muted-foreground">
                    {rowLabel(row())}
                  </Text>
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
      </Scroll>
    </View>
  );
}

function ExtraTable(props: { columns: string[]; rows: string[][] }) {
  return (
    <View class="flex-1 min-h-0 w-full p-1.5">
      <Scroll class="w-full h-full" wheelMomentum>
        <View class="w-full flex-col">
          <View class="w-full flex-row border-b border-border bg-muted">
            <Each of={props.columns} key={(column) => column}>
              {(column) => (
                <Text class="flex-1 min-w-[96px] px-2 py-1.5 text-[12px] font-medium text-foreground">
                  {column()}
                </Text>
              )}
            </Each>
          </View>
          <Each of={props.rows} key={(row) => row.join("\u0001")}>
            {(row) => (
              <View class="w-full flex-row border-b border-border">
                <Each of={row()} key={(cell, index) => `${index}-${cell}`}>
                  {(cell) => (
                    <Text class="flex-1 min-w-[96px] px-2 py-1 text-[12px] font-mono text-foreground truncate">
                      {cell()}
                    </Text>
                  )}
                </Each>
              </View>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

function PreviewPane(props: { image: api.PreviewImage }) {
  const maxW = 360;
  const maxH = 200;
  const scale = Math.min(maxW / props.image.width, maxH / props.image.height, 1);
  const width = Math.max(16, props.image.width * scale);
  const height = Math.max(16, props.image.height * scale);
  return (
    <View class="w-full h-[224px] shrink-0 flex-col items-center justify-center gap-1 p-1.5 border-b border-border bg-muted">
      <Image
        src={props.image.dataUri}
        style={{ width, height }}
        class="rounded-[6px]"
      />
      <Text class="text-[11px] font-mono text-muted-foreground">
        {`${props.image.width}×${props.image.height} · ${api.formatBytes(props.image.encodedLen)}`}
      </Text>
    </View>
  );
}

/** 供外部（shell）判断通用工具的输入类型。 */
export type { JSX };
