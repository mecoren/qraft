//! 工具页：统一工具面板（头部 + caption 配置栏 + 执行条 + 左右分栏）与工作区分发。

import { Image, Scroll, Text, View, type JSX } from "nsh";
import { Input, ResizablePanel, ResizablePanelGroup } from "nsh/base";

import * as api from "./api";
import type { CatalogEntry, OptionSpec, ToolSpec } from "./api";
import { find } from "./catalog";
import { pick, t } from "./i18n";
import {
  clearInput,
  clearOutput,
  chooseInputFile,
  copyOutput,
  fillSample,
  runTool,
  saveOutput,
  sessionOf,
  setInput,
  setParam,
  toolSpec,
  type ToolSession,
} from "./tool-session";
import { Btn, Icon, SmallField, Toggle } from "./ui";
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
  return <GenericTool entry={entry} spec={spec} />;
}

function GenericTool(props: { entry: CatalogEntry; spec: ToolSpec }) {
  const id = props.entry.id;
  const spec = props.spec;
  const session = () => sessionOf(id);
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
    <View class="h-10 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border">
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
      <View class="flex-1" />
      <Text
        class={`text-[12px] font-mono truncate ${
          props.session().error ? "text-destructive" : "text-muted-foreground"
        }`}
      >
        {status()}
      </Text>
    </View>
  );
}

function ConfigArea(props: { id: string; options: OptionSpec[] }) {
  return (
    <View class="shrink-0 w-full max-h-[240px] border-b border-border overflow-hidden">
      <Scroll class="w-full">
        <View class="w-full flex-col gap-1.5 px-3 py-2">
          <Each of={props.options} key={(option) => option.key}>
            {(option) => (
              <ConfigRow id={props.id} option={option()} />
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

function ConfigRow(props: { id: string; option: OptionSpec }) {
  const option = props.option;
  const value = () => {
    const params = sessionOf(props.id).params;
    return params[option.key] ?? option.default;
  };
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
    return (
      <SmallField
        value={props.value()}
        onChange={(next) => setParam(props.id, option.key, next)}
        placeholder={option.placeholder ? t(option.placeholder) : undefined}
        class="w-[220px]"
        testID={`cfg-${option.key}`}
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
    return `${Array.from(input).length} ${t("字符")} · ${
      input === "" ? 0 : input.split("\n").length
    } ${t("行")}`;
  };
  return (
    <View class="w-full h-full min-h-0 min-w-0 flex-col">
      <PanelHeader title={t(spec.inputLabel)}>
        {spec.inputKind !== "text" ? (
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
        <Input
          multiline
          value={props.session().input}
          onChange={({ value }) => setInput(id, value)}
          onSubmit={() => void runTool(id)}
          placeholder={t(spec.placeholder)}
          testID="tool-input"
          class="w-full h-full flex-1 p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground caret-primary"
        />
      </View>
    </View>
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
  return (
    <View class="w-full h-full min-h-0 min-w-0 flex-col">
      <PanelHeader title={t(spec.outputLabel)}>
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
      <If when={preview()}>
        {(image) => (
          <PreviewPane image={image()} />
        )}
      </If>
      <View class="flex-1 min-h-0 w-full p-1.5">
        <Input
          multiline
          readonly
          value={outputText()}
          placeholder={t("结果会显示在这里")}
          testID="tool-output"
          class="w-full h-full flex-1 p-2.5 rounded-[6px] border border-input bg-card font-mono text-[12px] text-foreground placeholder:text-muted-foreground"
        />
      </View>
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
