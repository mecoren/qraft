import { Qraft } from "qraft-native";
import { expect, open, test } from "nsh/test";

import { PALETTE_PRESETS } from "./src/palettes";
import { resolveMarkdownAssets } from "./src/markdown-assets";
import { applySyncedPrefs, shell } from "./src/state";
import { contrastRatio, highContrastTokens, paletteTokens } from "./src/theme";
import {
  bracketMarks,
  editorDiagnostics,
  languageCompletionItems,
  languageDefinition,
  languageHover,
  mergeEditorCompletions,
  minimapRows,
  stickyScopeAt,
} from "./src/workspaces/editor-language";
import { editorWordCompletions } from "./src/workspaces/editor";
import { decodeHtmlBlocks, encodeHtmlBlocks } from "./src/workspaces/markdown";
import { sheetGridLayout, wordTableGrid } from "./src/workspaces/office";

const DESKTOP = { width: 1200, height: 800, platform: "windows" as const };

function fixtureUrl(name: string): string {
  const raw = new URL(`./assets/fixtures/${name}`, import.meta.url).href;
  if (raw.startsWith("file:")) return raw;
  return `file:///${raw.replace(/^\/+/, "").replaceAll(" ", "%20")}`;
}

function fixtureDir(): string {
  const raw = new URL("./assets/fixtures/", import.meta.url).href;
  return decodeURIComponent(raw.replace(/^file:\/\/\/?/, "")).replace(/\/+$/, "");
}

function fileUrlFor(nativePath: string): string {
  const normalized = nativePath.replaceAll("\\", "/");
  const prefix = normalized.startsWith("/") ? "file://" : "file:///";
  return `${prefix}${normalized.replaceAll(" ", "%20")}`;
}

async function writeTempFixture(name: string, content: string): Promise<string> {
  const target = `${fixtureDir()}/${name}`;
  await Qraft.request("files.write_text", JSON.stringify({ path: target, content }));
  return target;
}

async function deleteTempFixture(target: string): Promise<void> {
  await Qraft.request("files.delete_entry", JSON.stringify({ path: target }));
}

test("welcome page shows catalog, stats and chrome", async () => {
  const app = await open("./App.tsx", DESKTOP);
  expect(app.shows("text:Qraft")).toBe(true);
  expect(app.shows("text:欢迎使用 Qraft")).toBe(true);
  expect(app.shows("id:welcome-tool-base64_codec")).toBe(true);
  expect(app.shows("id:titlebar")).toBe(true);
  expect(app.shows("id:sidebar")).toBe(true);
  expect(app.texts()).toContain("46");
});

test("palette opens a tool, sample runs and history records it", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "zzz-none");
  await app.waitUntil(() => app.texts().some((text) => text.includes("zzz-none")));
  await app.clear("id:palette-input");
  await app.type("id:palette-input", "base64");
  await app.waitFor("id:palette-item-base64_codec");
  await app.waitUntil(() => app.count("id:palette-item-gzip_codec") === 0);
  await app.press("id:palette-item-base64_codec");
  await app.waitFor("id:b64-run");
  await app.press("id:b64-sample");
  await app.waitUntil(() => (app.value("id:b64-output") ?? "").includes("UXJhZnQ="));
  expect(app.value("id:b64-output")).toContain("UXJhZnQ=");

  await app.keyboard.press("ctrl+h");
  await app.waitFor("id:history-page");
  await app.waitUntil(() => app.texts().includes("Base64 转换器"), { timeout: 15000 });
});

test("sidebar expands categories and opens tools", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-category-encoder");
  await app.waitFor("id:sidebar-tool-base64_codec");
  await app.press("id:sidebar-tool-gzip_codec");
  await app.waitFor("id:gzip-input");
  expect(app.shows("id:gzip-input")).toBe(true);
  expect(app.shows("id:gzip-output")).toBe(true);
  // 折叠回初始态：测试共用隔离 preferences 文件，避免展开的分类把后续用例的分类行挤出可视区。
  await app.press("id:sidebar-category-encoder");
  await app.waitUntil(() => !app.shows("id:sidebar-tool-base64_codec"));
  await new Promise((resolve) => setTimeout(resolve, 120));
});

test("settings switches language and theme then restores defaults", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-font");
  await app.press("id:settings-nav-font");
  expect(app.shows("id:font-ui-select-trigger")).toBe(true);
  expect(app.shows("id:font-size-standard")).toBe(true);

  await app.press("id:settings-nav-general");
  await app.waitFor("id:language-en");
  await app.press("id:language-en");
  await app.waitFor("text:Settings");
  expect(app.texts()).toContain("Max history entries");

  await app.press("id:settings-nav-theme");
  await app.press("id:theme-mode-dark");
  await app.waitUntil(() => (app.viewStyle("id:app-root")?.backgroundColor ?? "").startsWith("#0e0e10"));
  await app.press("id:theme-mode-light");
  await app.waitUntil(() => (app.viewStyle("id:app-root")?.backgroundColor ?? "").startsWith("#f7f8fa"));

  await app.press("id:settings-nav-general");
  await app.press("id:language-zh");
  await app.waitFor("text:设置");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
});

test("markdown workspace switches modes, toggles outline and renames", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "markdown");
  await app.waitFor("id:palette-item-markdown_editor");
  await app.press("id:palette-item-markdown_editor");
  await app.waitFor("id:markdown-preview");
  expect(app.shows("id:markdown-source")).toBe(true);
  expect(app.shows("id:markdown-outline")).toBe(true);
  await app.waitUntil(() => app.texts().includes("Qraft Markdown"));

  await app.press("id:md-mode-source");
  await app.waitFor("id:markdown-source");
  expect(app.shows("id:markdown-preview")).toBe(false);
  await app.press("id:md-mode-preview");
  await app.waitFor("id:markdown-preview");
  expect(app.shows("id:markdown-source")).toBe(false);
  await app.press("id:md-mode-split");
  await app.waitFor("id:markdown-preview");
  await app.waitFor("id:markdown-source");

  await app.press("id:md-toggle-outline");
  expect(app.shows("id:markdown-outline")).toBe(false);
  await app.press("id:md-toggle-outline");
  await app.waitFor("id:markdown-outline");
  await app.press("id:md-outline-toggle-list");
  await app.waitFor("id:md-outline-collapsed");
  await app.press("id:md-outline-toggle-list");
  await app.waitUntil(() => !app.shows("id:md-outline-collapsed"));

  await app.press("id:md-theme-github");
  await app.press("id:md-rename");
  await app.waitFor("id:md-rename-input");
  await app.clear("id:md-rename-input");
  await app.type("id:md-rename-input", "Notes");
  expect(app.value("id:md-rename-input")).toBe("Notes");
  await app.press("text:确定");
  expect(app.texts()).toContain("Notes");
});

test("markdown source editor context menu opens find", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "markdown");
  await app.waitFor("id:palette-item-markdown_editor");
  await app.press("id:palette-item-markdown_editor");
  await app.waitFor("id:markdown-source");
  await app.rightClick("id:markdown-source");
  await app.waitUntil(() => app.menu() !== null);
  await app.chooseMenuItem("查找替换");
  await app.waitFor("id:md-find-bar");
  expect(app.menu()).toBeNull();
  await app.press("id:md-find-toggle");
  await app.waitUntil(() => !app.shows("id:md-find-bar"));
});

test("editor workspace edits text, toggles find and changes font size", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  expect(app.texts()).toContain("打开的编辑器");

  await app.type("id:editor-workspace", "hello world");
  await app.press("id:editor-toggle-find");
  await app.waitFor("id:editor-find-query");
  await app.type("id:editor-find-query", "hello");
  await app.waitUntil(() => app.texts().some((text) => text.includes("1 匹配")));
  await app.press("id:editor-toggle-find");
  await app.waitUntil(() => !app.shows("id:editor-find-query"));

  await app.press("text:字号 +");
  await app.waitUntil(() => app.texts().includes("14 px"));
  const wideBefore = app.layout("id:editor-workspace")?.width ?? 0;
  await app.press("id:editor-toggle-sidebar");
  await app.waitUntil(() => (app.layout("id:editor-workspace")?.width ?? 0) > wideBefore + 50);
});

test("editor context menu exposes edit and navigation actions", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.type("id:editor-workspace", "hello world");
  await app.rightClick("id:editor-input");
  await app.waitUntil(() => app.menu() !== null);
  const labels = (app.menu() ?? []).map((entry) => entry.label);
  for (const label of [
    "撤销",
    "重做",
    "剪切",
    "复制",
    "粘贴",
    "全选",
    "查找替换",
    "使用选区查找",
    "转到定义",
    "显示补全",
    "循环命名风格",
    "切换大小写",
  ]) {
    expect(labels).toContain(label);
  }
  await app.chooseMenuItem("查找替换");
  await app.waitFor("id:editor-find-query");
  expect(app.menu()).toBeNull();
  await app.press("id:editor-toggle-find");
  await app.waitUntil(() => !app.shows("id:editor-find-query"));
});

test("editor find with selection seeds the find bar", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.type("id:editor-workspace", "alpha beta gamma");
  await app.keyboard.press("ctrl+a");
  await app.rightClick("id:editor-input");
  await app.waitUntil(() => app.menu() !== null);
  await app.chooseMenuItem("使用选区查找");
  await app.waitFor("id:editor-find-query");
  expect(app.value("id:editor-find-query")).toBe("alpha beta gamma");
  await app.waitUntil(() => app.texts().some((text) => text.includes("1 匹配")));
});

test("pdf workspace opens via drop, edits overlays and switches text view", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("sample.pdf")]);
  await app.waitFor("id:pdf-save");
  expect(app.texts()).toContain("sample.pdf");
  await app.type("id:pdf-overlay-text", "note one");
  await app.press("id:pdf-overlay-add");
  await app.waitUntil(() => app.texts().some((text) => text.includes("p1 · 文本 · note one")));
  await app.waitFor("id:pdf-overlay-1-0");
  await app.press("id:pdf-overlay-edit-0");
  await app.waitFor("id:pdf-overlay-edit-field-0");
  await app.clear("id:pdf-overlay-edit-field-0");
  await app.type("id:pdf-overlay-edit-field-0", "note edited");
  await app.waitUntil(() => app.texts().some((text) => text.includes("p1 · 文本 · note edited")));
  await app.press("id:pdf-image-scale-2");
  await app.press("id:pdf-view-text");
  await app.press("id:pdf-view-viewer");
  expect(app.shows("id:pdf-overlay-add")).toBe(true);
});

test("office workspace opens docx via drop and edits a paragraph", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("sample.docx")]);
  await app.waitFor("id:office-save");
  expect(app.texts()).toContain("sample.docx");
  await app.waitFor("id:office-word-layout");
  expect(app.texts()).toContain("Qraft Office sample");
  await app.press("id:office-view-edit");
  await app.waitFor("id:office-paragraph-0");
  await app.type("id:office-paragraph-0", " Edited");
  await app.waitUntil(() => app.texts().some((text) => text.includes("未保存")));
});

test("extensions and about pages open", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-extensions");
  await app.waitFor("id:extensions-page");
  await app.press("id:sidebar-about");
  await app.waitFor("id:overlay-scrim");
  await app.waitFor("id:about-nav-info");
  await app.press("id:about-nav-changelog");
  await app.waitFor("id:changelog-0.3.8");
  await app.press("id:about-nav-licenses");
  await app.waitUntil(() => app.texts().includes("Native Shell (nsh)"));
  await app.press("id:about-nav-components");
  await app.waitUntil(() => app.texts().includes("QuickJS engine"));
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
});

test("settings tool sections, accent and shortcuts render", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-tools");
  await app.press("id:settings-nav-tools");
  await app.waitFor("id:tool-tab-editor");
  await app.waitFor("id:editor-font-size-trigger");
  await app.press("id:tool-tab-json_formatter");
  await app.waitFor("id:json-indent-size");
  await app.press("id:settings-nav-shortcuts");
  await app.waitFor("id:sc-open_command_palette");
  await app.waitFor("id:sc-diff_next_change");

  await app.press("id:settings-nav-theme");
  await app.press("id:accent-preset-3B82F6");
  await app.waitFor("id:accent-clear");
  await app.press("id:accent-clear");
  await app.waitUntil(() => !app.shows("id:accent-clear"));

  await app.press("id:settings-nav-general");
  await app.waitFor("id:general-max-history");
});

test("live tools and structured rows work in the generic workbench", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "IP 地址");
  await app.waitFor("id:palette-item-ip_parser");
  await app.press("id:palette-item-ip_parser");
  await app.waitFor("id:ip-input");
  await app.type("id:ip-input", "192.168.1.10/24");
  await app.waitUntil(() => app.texts().includes("192.168.1.0"));
  expect(app.texts()).toContain("255.255.255.0");

  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "UUID");
  await app.waitFor("id:palette-item-uuid_generator");
  await app.press("id:palette-item-uuid_generator");
  await app.waitUntil(() => (app.value("id:uuid-output") ?? "").length >= 32);
});

test("smart clipboard detection suggests and prefills tools", async () => {
  const jwt =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IlFyYWZ0IiwiZXhwIjoyMDAwMDAwMDAwfQ.c2lnbmF0dXJl";
  const app = await open("./App.tsx", { ...DESKTOP, clipboard: jwt });
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-general");
  await app.press("id:settings-nav-general");
  await app.waitFor("id:smart-detect-toggle");
  if (app.accessibility("id:smart-detect-toggle")?.checked !== "true") {
    await app.press("id:smart-detect-toggle");
  }
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
  await app.waitFor("id:clipboard-detect-bar");
  await app.waitFor("id:detect-chip-jwt_parser");
  await app.press("id:detect-chip-jwt_parser");
  await app.waitFor("id:jwt-input");
  await app.waitUntil(() => (app.value("id:jwt-input") ?? "").startsWith("eyJ"));
});

test("send-to menu hands output to another tool", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "base64");
  await app.waitFor("id:palette-item-base64_codec");
  await app.press("id:palette-item-base64_codec");
  await app.waitFor("id:b64-run");
  await app.press("id:b64-sample");
  await app.waitUntil(() => (app.value("id:b64-output") ?? "").includes("UXJhZnQ="));
  await app.press("id:tool-send-to");
  await app.waitFor("id:send-to-json_formatter");
  await app.press("id:send-to-json_formatter");
  await app.waitFor("id:json-input");
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes("UXJhZnQ="));
});

test("global search supports feature and text modes", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "accent");
  await app.waitFor("id:search-hit-setting-accent");
  await app.press("id:search-hit-setting-accent");
  await app.waitFor("id:settings-nav-theme");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));

  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.type("id:editor-workspace", "hello world");

  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-text");
  await app.waitFor("id:search-opt-case");
  await app.type("id:search-input", "hello");  await app.waitFor("id:search-text-hit");
  await app.type("id:search-replace", "hi");
  await app.press("id:search-replace-all");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已替换 1 处")));
  await app.clear("id:search-input");
  await app.type("id:search-input", "world");
  await app.waitFor("id:search-text-hit");
  await app.press("id:search-text-hit");
  await app.waitUntil(() =>
    app.texts().some((text) => text.includes("Ln 1.9") && text.includes("5 已选")),
  );
});

test("global search groups hits by file with paging and per-file replace", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.paste("id:editor-workspace", {
    text: Array.from({ length: 60 }, (_, i) => `findline ${i}`).join("\n"),
  });
  await app.waitUntil(() => app.texts().some((text) => text.includes("findline 59")));
  await app.press("id:editor-new");
  await app.waitUntil(() => app.shows("id:editor-workspace"));
  await app.clear("id:editor-workspace");
  await app.paste("id:editor-workspace", { text: "findline second file" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("findline second file")));

  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-text");
  await app.waitFor("id:search-opt-case");
  await app.type("id:search-input", "findline");
  await app.waitUntil(() => app.count("id:search-text-group") === 2, { timeout: 20000 });
  await app.waitFor("id:search-load-more");
  await app.waitUntil(() => app.count("id:search-text-hit") === 51, { timeout: 20000 });
  await app.press("id:search-load-more");
  await app.waitUntil(() => !app.shows("id:search-load-more"), { timeout: 20000 });
  await app.waitUntil(() => app.count("id:search-text-hit") >= 55, { timeout: 20000 });

  await app.type("id:search-replace", "replacedline");
  await app.waitUntil(() => app.texts().some((text) => text.includes("替换该文件")), {
    timeout: 20000,
  });
  await app.press("text:替换该文件 >> nth=0");
  await app.waitUntil(
    () => app.texts().some((text) => text.startsWith("已替换 ") && !text.includes("已替换 0")),
    { timeout: 20000 },
  );
  await app.waitUntil(() => app.count("id:search-text-group") === 1, { timeout: 20000 });
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
});

async function openPaletteTool(
  app: Awaited<ReturnType<typeof open>>,
  query: string,
  toolId: string,
): Promise<void> {
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", query);
  await app.waitFor(`id:palette-item-${toolId}`);
  await app.press(`id:palette-item-${toolId}`);
}

test("send-to menu targets text compare sides separately", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "Base64", "base64_codec");
  await app.waitFor("id:b64-run");
  await app.press("id:b64-sample");
  await app.waitUntil(() => (app.value("id:b64-output") ?? "").includes("UXJhZnQ="));
  await app.press("id:tool-send-to");
  await app.waitFor("id:send-to-text_compare-left");
  await app.press("id:send-to-text_compare-left");
  await app.waitFor("id:compare-input-left");
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("UXJhZnQ="));
  expect((app.value("id:compare-input-right") ?? "").trim()).toBe("");
});

test("specialized json, regex, text and compare views work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");
  await app.clear("id:json-input");
  await app.type("id:json-input", '{"b":1,"a":2}');
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"a": 2'));
  await app.press("id:json-view-tree");
  await app.waitFor("id:json-tree");
  await app.press("id:json-view-jsonpath");
  await app.clear("id:json-query-expr");
  await app.type("id:json-query-expr", "$.a");
  await app.waitUntil(() => (app.value("id:json-query-result") ?? "").includes("2"));
  await app.press("id:json-view-text");
  await app.press("id:json-escape");
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('\\"b\\"'));
  await app.clear("id:json-input");
  await app.type("id:json-input", '"{\\"a\\":1}"');
  await app.press("id:json-unescape");
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('{"a":1}'));
  await app.clear("id:json-input");
  await app.type("id:json-input", '{"nested":"{\\"a\\":1}","ts":1700000000}');
  await app.press("id:json-expand-nested");
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes('"nested": {'));
  await app.press("id:json-ts-to-date");
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes('"ts": "20'));
  await app.press("id:json-ts-to-timestamp");
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes("1700000000"));
  await app.clear("id:json-input");
  await app.type("id:json-input", '{"id":9007199254740993,"price":0.12345678901234567}');
  await app.waitFor("id:json-precision-warning");
  await app.waitUntil(() => (app.texts().join(" ")).includes("9007199254740993"));
  await app.clear("id:json-input");
  await app.type("id:json-input", '{"id":42}');
  await app.waitUntil(() => app.count("id:json-precision-warning") === 0);

  await openPaletteTool(app, "正则", "regex_tester");
  await app.waitFor("id:regex-pattern");
  await app.press("id:regex-template-email");
  await app.waitUntil(() => (app.value("id:regex-text") ?? "").includes("alice@example.com"));
  await app.press("id:regex-templates-more");
  await app.waitFor("id:regex-templates-panel");
  await app.type("id:regex-template-search", "hex");
  await app.waitFor("id:regex-template-item-hex_literal");
  await app.press("id:regex-template-item-hex_literal");
  await app.waitUntil(() => (app.value("id:regex-pattern") ?? "").includes("0x"));
  await app.press("id:regex-mode-tools");
  await app.waitUntil(() => (app.texts().join(" ")).includes("Regex"));
  await app.press("id:regex-mode-tests");
  await app.press("id:regex-tests-run");
  await app.waitUntil(() => app.shows("id:regex-tests-add"));

  await openPaletteTool(app, "文本处理工具", "json_minifier");
  await app.waitFor("id:textproc-input");
  await app.type("id:textproc-input", "hello");
  await app.press("id:textproc-btn-uppercase");
  await app.waitUntil(() => (app.value("id:textproc-output") ?? "").includes("HELLO"));
  await app.press("id:textproc-advanced-toggle");
  await app.waitFor("id:textproc-find");
  await app.type("id:textproc-find", "HELLO");
  await app.type("id:textproc-replace", "HI");
  await app.press("id:textproc-find-replace");
  await app.waitUntil(() => (app.value("id:textproc-output") ?? "") === "HI");

  await openPaletteTool(app, "文本比较", "text_compare");
  await app.waitFor("id:compare-input-left");
  await app.type("id:compare-input-left", "alpha\nbeta");
  await app.type("id:compare-input-right", "alpha\ngamma");
  await app.waitUntil(() => app.shows("id:compare-stats"));
  expect(app.texts()).toContain("gamma");
});

test("json query supports jsonpath and jmespath engines with filters and functions", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");
  await app.clear("id:json-input");
  await app.type(
    "id:json-input",
    '{"store":{"book":[{"category":"fiction","price":10},{"category":"fiction","price":20}]}}',
  );
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"price": 10'));
  await app.press("id:json-view-jsonpath");
  await app.waitFor("id:json-engine-jsonpath");

  await app.clear("id:json-query-expr");
  await app.type("id:json-query-expr", "$.store.book[*].price");
  await app.waitUntil(() => {
    const text = app.value("id:json-query-result") ?? "";
    return text.includes("10") && text.includes("20");
  });

  await app.press("id:json-engine-jmespath");
  await app.clear("id:json-query-expr");
  await app.type("id:json-query-expr", "store.book[?price > `15`].price");
  await app.waitUntil(() => {
    const text = app.value("id:json-query-result") ?? "";
    return text.includes("20") && !text.includes("10");
  });

  await app.clear("id:json-query-expr");
  await app.type("id:json-query-expr", "length(store.book)");
  await app.waitUntil(() => (app.value("id:json-query-result") ?? "").trim() === "2");

  await app.clear("id:json-query-expr");
  await app.type("id:json-query-expr", "store..[");
  await app.waitUntil(() => (app.value("id:json-query-result") ?? "").includes("JMESPath"));
});

test("json formatter parses non-json formats, repairs with report and enriches tree", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");

  await app.clear("id:json-input");
  await app.paste("id:json-input", { text: "a: 1\nb:\n  - x\n" });
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"a": 1'), {
    timeout: 10000,
  });
  expect(app.value("id:json-output")).toContain('"b"');

  await app.clear("id:json-input");
  await app.type("id:json-input", '{"a": 1 "b": 2}');
  await app.waitFor("id:json-error");
  await app.press("id:json-repair");
  await app.waitFor("id:json-repair-report");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已修复")), {
    timeout: 10000,
  });
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"a": 1'));
  expect(app.value("id:json-input")).toContain('"a": 1');

  await app.clear("id:json-input");
  await app.type("id:json-input", '{"a" 1}');
  await app.waitFor("id:json-error-loc");
  await app.waitUntil(() => app.texts().some((text) => text.includes("缺少冒号")));

  await app.clear("id:json-input");
  await app.type("id:json-input", '{"url":"https://example.com","c":"#ff8800"}');
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes("example.com"));
  await app.press("id:json-view-tree");
  await app.waitFor("id:json-tree");
  await app.waitFor("id:json-tree-inferred-$.url");
  await app.waitFor("id:json-tree-inferred-$.c");
  expect(app.shows("id:json-tree-copy-$.url")).toBe(true);
  await app.wait(900);
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_history_v1", value: null }),
  );
});

test("regex quick reference inserts tokens and test cases are editable", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "正则", "regex_tester");
  await app.waitFor("id:regex-pattern");
  await app.press("id:regex-quickref-toggle");
  await app.waitFor("id:regex-quickref-panel");
  await app.type("id:regex-quickref-search", "digit");
  await app.waitFor("id:regex-quickref-token-meta-digit");
  await app.press("id:regex-quickref-token-meta-digit");
  await app.waitUntil(() => (app.value("id:regex-pattern") ?? "").endsWith("\\d"));
  await app.press("id:regex-quickref-close");
  await app.waitUntil(() => !app.shows("id:regex-quickref-panel"));

  await app.press("id:regex-mode-tests");
  await app.waitFor("id:regex-case-desc-0");
  await app.clear("id:regex-case-desc-0");
  await app.type("id:regex-case-desc-0", "custom case");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(app.value("id:regex-case-desc-0")).toBe("custom case");
  await app.clear("id:regex-case-text-0");
  await app.type("id:regex-case-text-0", "nomatch");
  await new Promise((resolve) => setTimeout(resolve, 300));
  expect(app.value("id:regex-case-text-0")).toBe("nomatch");
  await app.press("id:regex-tests-run");
  await app.waitUntil(() => app.texts().includes("1 ✓ / 1 ✗"));
  await app.press("id:regex-case-match-0");
  await app.press("id:regex-tests-run");
  await app.waitUntil(() => app.texts().includes("2 ✓ / 0 ✗"));

  await app.press("id:regex-tests-clear");
  await app.waitFor("id:regex-tests-clear-confirm");
  await app.press("id:regex-tests-clear-cancel");
  await app.waitUntil(() => !app.shows("id:regex-tests-clear-confirm"));
  await app.press("id:regex-tests-clear");
  await app.waitFor("id:regex-tests-clear-confirm");
  await app.press("id:regex-tests-clear-ok");
  await app.waitUntil(() => !app.shows("id:regex-case-desc-0"));
  await app.waitFor("id:regex-tests-empty");
});

test("json formatter multi-document tabs create, switch, rename, pin and close", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");
  await app.waitFor("id:json-new-doc");
  await app.press("id:json-new-doc");
  await app.waitFor("id:tab-item-1");
  expect((app.value("id:json-input") ?? "").trim()).toBe("");
  await app.type("id:json-input", '{"b":1,"a":2}');
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"a": 2'));

  await app.press("id:tab-item-0");
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes("Qraft"));
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"name": "Qraft"'));

  await app.rightClick("id:tab-item-1");
  await app.waitUntil(() => app.texts().includes("重命名"));
  await app.press("text:重命名");
  await app.waitFor("id:json-rename-input");
  await app.clear("id:json-rename-input");
  await app.type("id:json-rename-input", "Payload");
  await app.press("id:json-rename-ok");
  await app.waitUntil(() => app.texts().includes("Payload"));

  await app.rightClick("id:tab-item-1");
  await app.waitUntil(() => app.texts().includes("固定标签"));
  await app.press("text:固定标签");
  await app.waitUntil(() => app.texts().includes("Payload"));

  await app.press("id:tab-close-0");
  await app.waitFor("id:json-close-confirm");
  await app.press("id:json-close-confirm-cancel");
  await app.waitUntil(() => !app.shows("id:json-close-confirm"));
  await app.press("id:tab-close-1");
  await app.waitFor("id:json-close-confirm");
  await app.press("id:json-close-confirm-close");
  await app.waitUntil(() => app.count("id:tab-item-1") === 0);
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes('"b":1'));
  await app.waitUntil(() => (app.value("id:json-output") ?? "").includes('"a": 2'));
});

test("text compare multi-document tabs keep independent sides and options", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_options_v1", value: null }),
  );
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "文本比较", "text_compare");
  await app.waitFor("id:compare-input-left");
  await app.waitFor("id:compare-new-doc");
  await app.type("id:compare-input-left", "alpha\nbeta");
  await app.type("id:compare-input-right", "alpha\ngamma");
  await app.waitUntil(() => app.shows("id:compare-stats"));

  await app.press("id:compare-new-doc");
  await app.waitFor("id:tab-item-1");
  expect((app.value("id:compare-input-left") ?? "").trim()).toBe("");
  await app.type("id:compare-input-left", "one");
  await app.type("id:compare-input-right", "two");
  await app.waitUntil(() => app.shows("id:compare-stats"));

  await app.press("id:tab-item-0");
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("alpha"));
  await app.waitUntil(() => (app.value("id:compare-input-right") ?? "").includes("gamma"));

  await app.rightClick("id:tab-item-1");
  await app.waitUntil(() => app.texts().includes("重命名"));
  await app.press("text:重命名");
  await app.waitFor("id:compare-rename-input");
  await app.clear("id:compare-rename-input");
  await app.type("id:compare-rename-input", "Payload");
  await app.press("id:compare-rename-ok");
  await app.waitUntil(() => app.texts().includes("Payload"));

  await app.press("id:compare-opt-case");
  await app.waitFor("id:compare-rows");
  await app.press("id:compare-opt-case");
  await app.waitFor("id:compare-diffview");

  await app.press("id:tab-close-0");
  await app.waitFor("id:compare-close-confirm");
  await app.press("id:compare-close-confirm-close");
  await app.waitUntil(() => app.count("id:tab-item-1") === 0);
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("one"));

  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_options_v1", value: null }),
  );
});

test("specialized converter views work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "日期转换", "timestamp_converter");
  await app.waitFor("id:timestamp-input");
  await app.type("id:timestamp-input", "1700000000");
  await app.waitUntil(() => app.texts().some((text) => text.includes("2023-11-14")));

  await openPaletteTool(app, "颜色转换", "color_converter");
  await app.waitFor("id:color-input");
  await app.clear("id:color-input");
  await app.type("id:color-input", "#ff0000");
  await app.waitUntil(() => app.texts().some((text) => text.includes("rgb(255, 0, 0)")));
  await app.waitFor("id:color-swatch");
  await app.press("id:color-picker-trigger");
  await app.waitFor("id:color-preset-5E6AD2");
  await app.press("id:color-preset-5E6AD2");
  await app.waitUntil(() => (app.value("id:color-input") ?? "").toUpperCase().includes("#5E6AD2"));

  await openPaletteTool(app, "Cron", "cron_parser");
  await app.waitFor("id:cron-input");
  await app.waitFor("id:cron-count");
  await app.press("id:cron-preset-*/5 * * * *");
  await app.waitUntil(() => app.shows("id:cron-description"));

  await openPaletteTool(app, "OTP", "otp_generator");
  await app.waitFor("id:otp-secret");
  await app.type("id:otp-secret", "JBSWY3DPEHPK3PXP");
  await app.waitUntil(() => (app.texts().some((text) => /^\d{6}$/.test(text.trim()))));
  await app.clear("id:otp-period");
  await app.type("id:otp-period", "1");
  const readOtp = () => app.texts().find((text) => /^\d{6}$/.test(text.trim())) ?? "";
  await app.waitUntil(() => readOtp() !== "");
  const otpBefore = readOtp();
  await app.waitUntil(() => {
    const next = readOtp();
    return next !== "" && next !== otpBefore;
  }, { timeout: 5000 });

  await openPaletteTool(app, "JWT", "jwt_parser");
  await app.waitFor("id:jwt-input");
  await app.type(
    "id:jwt-input",
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IlFyYWZ0IiwiZXhwIjoyMDAwMDAwMDAwfQ.c2lnbmF0dXJl",
  );
  await app.waitFor("id:jwt-status");
  await app.waitFor("id:jwt-times");
  await app.waitUntil(() => (app.texts().join(" ")).includes("Qraft"));
});

test("editor word completions filter and rank identifiers from the document", () => {
  expect(editorWordCompletions("alphabet alpha\n al", "al").map((item) => item.label)).toEqual([
    "alpha",
    "alphabet",
  ]);
  expect(editorWordCompletions("alphabet", "a")).toEqual([]);
  expect(
    editorWordCompletions("foo bar foobar foo\nfoobar2", "fo").map((item) => item.label),
  ).toEqual(["foo", "foobar", "foobar2"]);
  expect(editorWordCompletions("alpha beta", "zz")).toEqual([]);
});

test("editor workspace status controls, tabs and reopen work", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.waitFor("id:editor-format-trigger");

  const ensureFormatPopover = async (): Promise<void> => {
    if (!app.shows("id:editor-format-popover")) {
      await app.press("id:editor-format-trigger");
      await app.waitFor("id:editor-format-popover");
    }
  };
  await ensureFormatPopover();
  await app.press("id:editor-encoding-trigger");
  await app.wait(120);
  expect(app.texts().some((text) => text.includes("UTF-16 LE"))).toBe(true);
  await app.press("text:UTF-16 LE");
  await app.wait(120);
  expect(app.texts().some((text) => text.includes("UTF-16 LE"))).toBe(true);
  await ensureFormatPopover();
  await app.press("id:editor-eol-trigger");
  await app.wait(120);
  expect(app.texts().some((text) => text.includes("CRLF"))).toBe(true);
  await app.press("text:CRLF");
  await app.wait(120);
  await ensureFormatPopover();
  await app.press("id:editor-indent-trigger");
  await app.wait(120);
  expect(app.texts().some((text) => text.includes("Tab"))).toBe(true);
  await app.press("text:Tab");
  await app.wait(120);

  await app.press("id:editor-new");
  await app.waitFor("id:tab-item-1");
  await app.rightClick("id:tab-item-1");
  await app.waitUntil(() => app.texts().includes("重命名"));
  await app.press("text:重命名");
  await app.waitFor("id:editor-rename-input");
  await app.clear("id:editor-rename-input");
  await app.type("id:editor-rename-input", "PinnedNote");
  await app.press("text:确定");
  await app.waitUntil(() => app.texts().includes("PinnedNote"));

  await app.rightClick("id:tab-item-1");
  await app.waitUntil(() => app.texts().includes("固定标签"));
  await app.press("text:固定标签");
  await app.press("id:tab-close-0");
  await app.waitFor("id:close-confirm-bar");
  await app.press("text:不保存");
  await app.waitUntil(() => !app.texts().includes("PinnedNote"));
  await app.press("id:editor-reopen");
  await app.waitUntil(() => app.texts().includes("PinnedNote"));
});

test("markdown workspace format toolbar, front matter and rich copy work", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "markdown", "markdown_editor");
  await app.waitFor("id:markdown-source");
  await app.waitFor("id:md-format-bar");
  expect(app.shows("id:md-frontmatter")).toBe(true);

  await app.clear("id:markdown-source");
  await app.press("id:md-fmt-h1");
  await app.type("id:markdown-source", "hello");
  await app.waitUntil(() => app.texts().includes("hello"));
  await app.press("id:md-fmt-bold");
  await app.waitUntil(() => app.texts().some((text) => text.includes("**")));
  await app.press("id:md-copy-rich");
  await app.waitUntil(() => app.texts().includes("已复制富文本"));
});

test("markdown pastes image files into local mdasset assets", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "markdown", "markdown_editor");
  await app.waitFor("id:markdown-source");
  await app.clear("id:markdown-source");
  await app.paste("id:markdown-source", {
    files: [new URL("./assets/icon.png", import.meta.url).href],
  });
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("mdasset:img-")),
    { timeout: 15000 },
  );
  const name = /mdasset:(img-[A-Za-z0-9._-]+\.png)/.exec(app.texts().join("\n"))?.[1];
  expect(Boolean(name)).toBe(true);

  const base64 = JSON.parse(
    await Qraft.request("markdown.read_image", JSON.stringify({ name })),
  ) as string;
  expect(base64.startsWith("iVBORw0KGgo")).toBe(true);

  const ref = `![image](mdasset:${name})`;
  const resolved = await resolveMarkdownAssets(ref);
  expect(resolved.startsWith("![image](data:image/png;base64,iVBORw0KGgo")).toBe(true);
  const html = await Qraft.request(
    "markdown.html",
    JSON.stringify({ title: "t", source: resolved }),
  );
  expect(html.includes("data:image/png;base64,iVBORw0KGgo")).toBe(true);

  await app.press("id:md-mode-preview");
  await app.waitFor("id:markdown-preview");
  await app.waitUntil(() => !app.texts().some((text) => text.includes("mdasset:")));
  // 等 800ms 防抖落盘后还原 Markdown 文档偏好，避免污染后续用例的默认样例文档。
  await app.wait(900);
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "markdown_preview_docs_v1", value: null }),
  );
});

test("editor markdown preview renders mermaid and strips front matter", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.paste("id:editor-workspace", {
    text: "---\ntitle: Hidden\n---\n\n# Preview Title\n\n```mermaid\ngraph TD\n  A --> B\n```\n",
  });
  await app.waitFor("id:editor-md-preview");
  await app.press("id:editor-md-preview");
  await app.waitFor("id:editor-md-preview-pane");
  await app.waitFor("id:editor-md-preview-content");
  await app.waitUntil(() =>
    app.texts("id:editor-md-preview-content").some((text) => text.includes("Preview Title")),
  );
  await app.waitUntil(
    () => !app.texts("id:editor-md-preview-content").join("\n").includes("graph TD"),
    { timeout: 15000 },
  );
  expect(app.texts("id:editor-md-preview-content").join("\n").includes("title: Hidden")).toBe(false);
  await app.press("id:editor-md-preview-copy");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已复制")));
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
});

test("pdf workspace supports lazy pages, click placement and close confirm", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("sample.pdf")]);
  await app.waitFor("id:pdf-save");
  await app.waitFor("id:pdf-page-1");

  await app.type("id:pdf-overlay-text", "placed note");
  await app.press("id:pdf-place-toggle");
  await app.press("id:pdf-page-1", { position: { x: 80, y: 120 } });
  await app.waitUntil(() => app.texts().some((text) => text.includes("placed note")));
  await app.press("id:pdf-overlay-1-0");
  await app.waitFor("id:pdf-overlay-remove-1-0");

  await app.press("id:tab-close-0");
  await app.waitFor("id:close-confirm-bar");
  await app.press("text:不保存");
  await app.waitUntil(() => !app.shows("id:pdf-save"));
});

test("office workspace shows details and confirms dirty close", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("sample.docx")]);
  await app.waitFor("id:office-save");
  await app.waitFor("id:office-detail");
  await app.waitFor("id:office-word-layout");
  await app.press("id:office-view-edit");
  await app.waitFor("id:office-paragraph-0");
  await app.type("id:office-paragraph-0", " Edited");
  await app.waitUntil(() => app.texts().some((text) => text.includes("未保存")));
  await app.press("id:tab-close-0");
  await app.waitFor("id:close-confirm-bar");
  await app.press("text:取消");
  await app.waitUntil(() => !app.shows("id:close-confirm-bar"));
  expect(app.shows("id:office-save")).toBe(true);
});

test("codec views base64, hash, certificate and public key work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "base64", "base64_codec");
  await app.waitFor("id:b64-run");
  await app.type("id:b64-input", "hello");
  await app.press("id:b64-action-encode");
  await app.waitUntil(() => (app.value("id:b64-output") ?? "").includes("aGVsbG8="));
  await app.waitFor("id:b64-bytes");
  await app.press("id:b64-action-decode");
  await app.clear("id:b64-input");
  await app.type("id:b64-input", "A");
  await app.press("id:b64-run");
  await app.waitFor("id:b64-error");
  await app.waitFor("id:b64-error-location");
  expect(app.texts()).toContain("L1:1");
  await app.press("id:b64-action-encode");
  await app.dropFiles("id:app-root", [fixtureUrl("sample.gif")]);
  await app.waitFor("id:b64-dropzone");
  await app.waitUntil(() => (app.value("id:b64-output") ?? "").startsWith("data:image/gif"));
  expect(app.value("id:b64-file-path") ?? "").toContain("sample.gif");

  await openPaletteTool(app, "哈希", "hash_calculator");
  await app.waitFor("id:hash-input");
  await app.type("id:hash-input", "qraft");
  await app.press("id:hash-run");
  await app.waitUntil(() => (app.value("id:hash-output") ?? "").length === 64);
  await app.press("id:hash-alg-md5");
  await app.waitUntil(() => (app.value("id:hash-output") ?? "").length === 32);
  const textMd5 = app.value("id:hash-output") ?? "";
  await app.press("id:hash-source-file");
  await app.waitFor("id:hash-dropzone");
  await app.dropFiles("id:hash-dropzone", [fixtureUrl("sample.pdf")]);
  await app.waitUntil(() => {
    const value = app.value("id:hash-output") ?? "";
    return value.length === 32 && value !== textMd5;
  });
  expect(app.value("id:hash-input") ?? "").toContain("sample.pdf");

  await openPaletteTool(app, "证书", "certificate_decoder");
  await app.waitFor("id:cert-input");
  await app.press("id:cert-sample");
  await app.waitFor("id:cert-status");
  await app.waitFor("id:cert-rows");
  await app.waitUntil(() => app.texts().some((text) => text.includes("basicConstraints")));
  expect(app.texts().some((text) => text.includes("subjectAltName"))).toBe(true);
  await app.waitFor("id:cert-extensions");
  await app.waitFor("id:cert-ext-critical");
  expect(app.texts().some((text) => text.includes("(关键)"))).toBe(true);
  expect(app.texts().some((text) => text.includes("自签名"))).toBe(true);

  await openPaletteTool(app, "公钥", "public_key_decoder");
  await app.waitFor("id:pubkey-input");
  await app.press("id:pubkey-sample");
  await app.waitFor("id:pubkey-rows");
  await app.waitUntil(() => app.texts().some((text) => text.includes("RSA Exponent")));
  expect(app.texts().some((text) => text.includes("RSA"))).toBe(true);
});

test("data views json csv, table, number base, duplicate, list and folder work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "CSV", "json_csv_converter");
  await app.waitFor("id:jcsv-input");
  await app.press("id:jcsv-sample");
  await app.waitUntil(() => (app.value("id:jcsv-output") ?? "").includes("name,role"));

  await openPaletteTool(app, "表格", "json_array_table");
  await app.waitFor("id:jtable-input");
  await app.press("id:jtable-sample");
  await app.waitFor("id:jtable-table");
  await app.waitFor("id:jtable-download-tsv");
  await app.waitUntil(() => app.texts().includes("Ada"));
  await app.press("id:jtable-th-0");

  await openPaletteTool(app, "进制", "number_base_converter");
  await app.waitFor("id:numbase-input");
  await app.type("id:numbase-input", "255");
  await app.waitUntil(() => app.texts().some((text) => text.includes("FF")));

  await openPaletteTool(app, "重复", "duplicate_detector");
  await app.waitFor("id:dup-input");
  await app.type("id:dup-input", "a\nb\na");
  await app.waitUntil(() => app.texts().some((text) => text.includes("1 重复组")));
  expect(app.shows("id:dup-export")).toBe(true);

  await openPaletteTool(app, "列表比对", "list_comparer");
  await app.waitFor("id:lcmp-left");
  await app.type("id:lcmp-left", "a\nb");
  await app.type("id:lcmp-right", "b\nc");
  await app.waitUntil(() => app.texts().includes("1 项"));

  await openPaletteTool(app, "文件夹", "folder_analyzer");
  await app.waitFor("id:fldr-path");
  await app.type("id:fldr-path", fixtureDir());
  await app.press("id:fldr-run");
  await app.waitFor("id:fldr-scan-results");
  await app.waitFor("id:fldr-stat-files");
  await app.press("id:fldr-tab-category");
  await app.press("id:fldr-view-text");
  await app.waitUntil(() => (app.value("id:fldr-output") ?? "").length > 0);
  const inspectPath = await writeTempFixture("n11-inspect.txt", "hello inspect\nsecond line\n");
  await app.press("id:fldr-mode-file");
  await app.clear("id:fldr-path");
  await app.type("id:fldr-path", inspectPath);
  await app.press("id:fldr-run");
  await app.waitFor("id:fldr-inspect-panel");
  await app.waitUntil(() => app.texts().some((text) => text.includes("n11-inspect.txt")));
  await deleteTempFixture(inspectPath);
});

test("media views qrcode, image tools and metadata work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "二维码", "qrcode_tool");
  await app.waitFor("id:qr-input");
  await app.type("id:qr-input", "https://qraft.dev");
  await app.waitFor("id:qr-preview");
  await app.waitFor("id:qr-export-png");
  await app.waitFor("id:qr-export-svg");
  await app.press("id:qr-format-png");
  await app.waitFor("id:qr-preview");
  await app.dropFiles("id:app-root", [fixtureUrl("sample.gif")]);
  await app.waitUntil(() => !app.shows("id:qr-format"));
  await app.clear("id:qr-input");
  await app.type("id:qr-input", `${fixtureDir()}/sample.gif`);
  await app.waitUntil(() => !app.shows("id:qr-format"));
  expect(app.shows("id:qr-paste")).toBe(true);

  await openPaletteTool(app, "图片格式", "image_converter");
  await app.waitFor("id:img-input");
  await app.press("id:img-sample");
  await app.waitFor("id:img-preview");
  expect(app.shows("id:img-stats")).toBe(true);
  expect(app.shows("id:img-paste")).toBe(true);

  await openPaletteTool(app, "PNG 压缩", "png_compressor");
  await app.waitFor("id:img-input");
  await app.press("id:img-sample");
  await app.waitFor("id:img-preview");
  await app.waitFor("id:png-original");
  await app.waitFor("id:png-result");
  await app.waitUntil(() => app.shows("id:png-saving"));
  expect(app.shows("id:png-save-original")).toBe(true);

  await openPaletteTool(app, "色盲", "color_blindness_simulator");
  await app.waitFor("id:img-input");
  await app.press("id:img-sample");
  await app.waitFor("id:img-preview");
  await app.waitFor("id:blind-grid");
  await app.waitFor("id:blind-tile-original");
  await app.waitFor("id:blind-tile-protanopia");
  await app.waitFor("id:blind-tile-deuteranopia");
  await app.waitFor("id:blind-tile-tritanopia");
  expect(app.shows("id:blind-save-protanopia")).toBe(true);

  await openPaletteTool(app, "图片元数据", "image_metadata");
  await app.waitFor("id:img-input");
  await app.press("id:img-sample");
  await app.waitFor("id:img-meta-base");
  expect(app.texts().some((text) => text.includes("GIF") || text.includes("PNG"))).toBe(true);
});

test("hash calculator streams file digest through the progress route", async () => {
  const path = await writeTempFixture("hash-stream-input.txt", "qraft streaming hash");
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "哈希", "hash_calculator");
  await app.waitFor("id:hash-input");
  await app.press("id:hash-source-file");
  await app.waitFor("id:hash-pick");
  await app.clear("id:hash-input");
  await app.type("id:hash-input", path);
  await app.press("id:hash-run");
  await app.waitUntil(
    () =>
      app.value("id:hash-output") ===
      "1543f081f752ebd2cd6777d349ade30ed2100aa45d0ddfd8480c4b6597731d1e",
  );
  expect(app.shows("id:hash-cancel")).toBe(false);
  await deleteTempFixture(path);
});

test("formatter views xml, yaml, toml and sql format with stats and errors", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "XML 格式化", "xml_formatter");
  await app.waitFor("id:xmlfmt-input");
  await app.type("id:xmlfmt-input", "<root><a>1</a></root>");
  await app.waitUntil(() => (app.value("id:xmlfmt-output") ?? "").includes("<a>1</a>"));
  await app.press("id:xmlfmt-indent-four");
  await app.waitUntil(() => (app.value("id:xmlfmt-output") ?? "").includes("    <a>1</a>"));
  await app.clear("id:xmlfmt-input");
  await app.type("id:xmlfmt-input", "<root><unclosed></root>");
  await app.waitFor("id:xmlfmt-error");

  await openPaletteTool(app, "YAML 格式化", "yaml_formatter");
  await app.waitFor("id:yamlfmt-input");
  await app.press("id:yamlfmt-sample");
  await app.waitUntil(() => (app.value("id:yamlfmt-output") ?? "").length > 0);
  await app.waitFor("id:yamlfmt-stats");
  await app.press("id:yamlfmt-sort-keys");

  await openPaletteTool(app, "TOML 格式化", "toml_formatter");
  await app.waitFor("id:tomlfmt-input");
  await app.press("id:tomlfmt-sample");
  await app.waitUntil(() => (app.value("id:tomlfmt-output") ?? "").includes('name = "qraft"'));
  await app.waitFor("id:tomlfmt-stats");
  await app.press("id:tomlfmt-align-entries");
  await app.clear("id:tomlfmt-input");
  await app.type("id:tomlfmt-input", "name = ");
  await app.waitFor("id:tomlfmt-error");

  await openPaletteTool(app, "SQL 格式化", "sql_formatter");
  await app.waitFor("id:sqlfmt-input");
  await app.type("id:sqlfmt-input", "select id,name from users where id=1");
  await app.waitUntil(() => (app.value("id:sqlfmt-output") ?? "").includes("SELECT"));
  await app.press("id:sqlfmt-case-lower");
  await app.waitUntil(() => (app.value("id:sqlfmt-output") ?? "").startsWith("select"));
  await app.press("id:sqlfmt-minify");
  await app.waitUntil(() => !app.shows("id:sqlfmt-indent-two"));
});

test("xml xsd tester validates, reports issues and clears", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "XSD", "xml_xsd_tester");
  await app.waitFor("id:xml-input");
  await app.press("id:xsd-sample");
  await app.waitUntil(() => app.texts().some((text) => text.includes("通过 XSD 校验")));

  await app.clear("id:xml-input");
  await app.type("id:xml-input", "<root><bad>1</bad></root>");
  await app.waitUntil(() => app.shows("id:xsd-issues") || app.shows("id:xsd-error"));
  await app.press("id:xsd-clear");
  await app.waitUntil(() => (app.value("id:xml-input") ?? "") === "");
});

test("generator views uuid, ulid, nanoid, password, lorem and hmac work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "UUID", "uuid_generator");
  await app.waitFor("id:uuid-output");
  await app.waitUntil(() => (app.value("id:uuid-output") ?? "").length >= 32);
  await app.press("id:uuid-version-v7");
  await app.press("id:uuid-uppercase");
  await app.waitUntil(() => /^[0-9A-F-]{32,}$/.test((app.value("id:uuid-output") ?? "").trim()));
  await app.clear("id:uuid-count");
  await app.type("id:uuid-count", "2");
  await app.waitUntil(() => (app.value("id:uuid-output") ?? "").split("\n").length === 2);

  await openPaletteTool(app, "ULID", "ulid_generator");
  await app.waitFor("id:ulid-output");
  await app.waitUntil(() => (app.value("id:ulid-output") ?? "").length >= 26);
  await app.press("id:ulid-generate");

  await openPaletteTool(app, "NanoID", "nanoid_generator");
  await app.waitFor("id:nanoid-output");
  await app.press("id:nanoid-generate");
  await app.clear("id:nanoid-alphabet");
  await app.type("id:nanoid-alphabet", "aa");
  await app.waitFor("id:nanoid-alphabet-error");
  await app.clear("id:nanoid-alphabet");
  await app.type("id:nanoid-alphabet", "abcdef0123456789");
  await app.waitUntil(() => !app.shows("id:nanoid-alphabet-error"));

  await openPaletteTool(app, "密码", "password_generator");
  await app.waitFor("id:pw-output");
  await app.waitUntil(() => (app.value("id:pw-output") ?? "").length >= 16);
  await app.waitFor("id:pw-strength");
  await app.press("id:pw-symbols");
  await app.press("id:pw-generate");

  await openPaletteTool(app, "Lorem", "lorem_ipsum");
  await app.waitFor("id:lorem-output");
  await app.waitUntil(() => (app.value("id:lorem-output") ?? "").length > 0);
  await app.press("id:lorem-regenerate");
  await app.press("id:lorem-type-words");

  await openPaletteTool(app, "HMAC", "hmac_generator");
  await app.waitFor("id:hmac-secret");
  await app.type("id:hmac-message", "hello");
  await app.waitFor("id:hmac-secret-hint");
  await app.type("id:hmac-secret", "secret");
  await app.waitUntil(() => (app.value("id:hmac-output") ?? "").length === 64);
  await app.press("id:hmac-encoding-base64");
  await app.waitUntil(() => {
    const out = (app.value("id:hmac-output") ?? "").trim();
    return out.length > 0 && out.length !== 64;
  });
});

test("codec and media views aes, basic auth, gzip, html, ipv4 and video work", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "AES", "aes_crypto");
  await app.waitFor("id:aes-input");
  await app.type("id:aes-input", "hello aes");
  await app.type("id:aes-key", "secret-key");
  await app.waitUntil(() => (app.value("id:aes-output") ?? "").length >= 20);
  const cipher = app.value("id:aes-output") ?? "";
  await app.clear("id:aes-input");
  await app.press("id:dir-decrypt");
  await app.type("id:aes-input", cipher);
  await app.waitUntil(() => (app.value("id:aes-output") ?? "") === "hello aes");
  await app.clear("id:aes-key");
  await app.type("id:aes-key", "wrong-key");
  await app.waitFor("id:aes-error");

  await openPaletteTool(app, "Basic Auth", "basic_auth_generator");
  await app.waitFor("id:auth-user");
  await app.type("id:auth-user", "ada");
  await app.type("id:auth-password", "s3cret");
  await app.waitUntil(() => (app.value("id:auth-output") ?? "").startsWith("Basic "));
  await app.press("id:dir-decode");
  await app.waitFor("id:auth-encoded-input");
  await app.type("id:auth-encoded-input", "YWRhOnMzY3JldA==");
  await app.waitUntil(() => app.texts().includes("ada") && app.texts().includes("s3cret"));
  await app.clear("id:auth-encoded-input");
  await app.type("id:auth-encoded-input", "!!!");
  await app.waitFor("id:auth-decode-error");

  await openPaletteTool(app, "GZip", "gzip_codec");
  await app.waitFor("id:gzip-input");
  await app.type("id:gzip-input", "hello gzip");
  await app.waitUntil(() => (app.value("id:gzip-output") ?? "").length > 0);
  await app.waitFor("id:gzip-ratio");
  const gz = app.value("id:gzip-output") ?? "";
  await app.clear("id:gzip-input");
  await app.press("id:dir-decompress");
  await app.type("id:gzip-input", gz);
  await app.waitUntil(() => (app.value("id:gzip-output") ?? "") === "hello gzip");
  await app.press("id:gzip-source-file");
  await app.waitFor("id:gzip-dropzone");
  await app.dropFiles("id:gzip-dropzone", [fixtureUrl("sample.gif")]);
  await app.waitUntil(() => {
    const value = app.value("id:gzip-output") ?? "";
    return value.length > 0 && value !== "hello gzip";
  });
  expect(app.value("id:gzip-file-path") ?? "").toContain("sample.gif");

  await openPaletteTool(app, "HTML文本", "html_codec");
  await app.waitFor("id:html-input");
  await app.type("id:html-input", "<b>&</b>");
  await app.waitUntil(() => (app.value("id:html-output") ?? "").includes("&lt;b&gt;"));
  await app.press("id:dir-decode");
  await app.clear("id:html-input");
  await app.type("id:html-input", "&lt;b&gt;");
  await app.waitUntil(() => (app.value("id:html-output") ?? "") === "<b>");

  await openPaletteTool(app, "IPv4", "ipv4_subnet_calculator");
  await app.waitFor("id:subnet-input");
  await app.type("id:subnet-input", "192.168.1.10/24");
  await app.waitUntil(() => app.texts().includes("255.255.255.0"));
  await app.waitFor("id:subnet-split");
  await app.waitFor("id:subnet-split-count");

  await openPaletteTool(app, "视频转", "video_to_gif");
  await app.waitFor("id:vtg-input");
  await app.press("id:vtg-sample");
  await app.waitUntil(() => app.shows("id:vtg-result-info"));
  await app.waitFor("id:vtg-preview");
  await app.press("id:vtg-clear");
  await app.waitFor("id:vtg-dropzone");
  await app.dropFiles("id:vtg-dropzone", [fixtureUrl("sample.gif")]);
  await app.waitUntil(() => app.shows("id:vtg-result-info"));
  await app.waitFor("id:vtg-preview");
});

test("text compare uses DiffView with layout and hunk controls", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "文本比较", "text_compare");
  await app.waitFor("id:compare-input-left");
  await app.type("id:compare-input-left", "alpha\nbeta");
  await app.type("id:compare-input-right", "alpha\ngamma");
  await app.waitFor("id:compare-diffview");
  await app.waitFor("id:compare-stats");
  expect(app.shows("id:compare-open-left")).toBe(true);
  expect(app.shows("id:compare-export-patch")).toBe(true);
  await app.waitFor("id:compare-use-left-0");
  await app.press("id:compare-use-left-0");
  await app.waitUntil(() => (app.value("id:compare-input-right") ?? "").includes("beta"));
  await app.clear("id:compare-input-right");
  await app.type("id:compare-input-right", "alpha\ngamma");
  await app.waitFor("id:compare-use-right-0");
  await app.press("id:compare-use-right-0");
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("gamma"));
  await app.clear("id:compare-input-left");
  await app.type("id:compare-input-left", "alpha\nbeta");
  await app.waitFor("id:compare-stats");
  await app.press("id:compare-fold");
  await app.press("id:compare-fold");
  await app.press("id:compare-layout-unified");
  await app.press("id:compare-next-hunk");
  await app.press("id:compare-opt-case");
  await app.waitFor("id:compare-rows");
  await app.press("id:compare-opt-case");
  await app.waitFor("id:compare-diffview");
});

test("text compare ignore-case fallback supports block actions and folding", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_options_v1", value: null }),
  );
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "文本比较", "text_compare");
  await app.waitFor("id:compare-input-left");
  await app.clear("id:compare-input-left");
  await app.clear("id:compare-input-right");
  await app.type("id:compare-input-left", "Alpha\nkeep\nbeta");
  await app.type("id:compare-input-right", "alpha\nkeep\ngamma");
  await app.press("id:compare-opt-case");
  await app.waitFor("id:compare-rows");
  await app.waitUntil(() => app.texts("id:compare-rows").some((text) => text.includes("keep")));
  await app.press("id:compare-fold");
  await app.waitUntil(() => !app.texts("id:compare-rows").some((text) => text.includes("keep")));
  await app.press("id:compare-fold");
  await app.waitFor("id:compare-use-left-0");
  await app.press("id:compare-use-left-0");
  await app.waitUntil(() => (app.value("id:compare-input-right") ?? "").includes("beta"));
  await app.clear("id:compare-input-right");
  await app.type("id:compare-input-right", "alpha\nkeep\nomega");
  await app.waitFor("id:compare-use-right-0");
  await app.press("id:compare-use-right-0");
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("omega"));
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_options_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
});

test("popout window opens, flushes workspace on close and rehydrates", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "文本比较", "text_compare");
  await app.waitFor("id:compare-input-left");
  await app.type("id:compare-input-left", "flush probe");
  await app.type("id:compare-input-right", "flush probe b");
  await app.press("id:tool-popout");
  await app.waitUntil(() => app.windowIds().includes("tool:text_compare"));
  const popout = app.window("tool:text_compare");
  expect(popout.state() !== null).toBe(true);
  await popout.pressClose();
  await app.waitUntil(() => !app.windowIds().includes("tool:text_compare"));
  const saved = JSON.parse(
    await Qraft.request("prefs.load_tool", JSON.stringify({ key: "text_compare_docs_v1" })),
  ) as { docs?: Array<{ original?: string; modified?: string }> } | null;
  expect(saved?.docs?.[0]?.original ?? "").toContain("flush probe");
  expect(saved?.docs?.[0]?.modified ?? "").toContain("flush probe b");
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("flush probe"));
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
});

test("markdown wysiwyg mode edits rich text and syncs markdown", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "markdown", "markdown_editor");
  await app.waitFor("id:markdown-preview");
  await app.press("text:新建");
  await app.press("id:md-mode-wysiwyg");
  await app.waitFor("id:markdown-wysiwyg");
  await app.press("id:md-fmt-h1");
  await app.type("id:markdown-wysiwyg", "WYSIWYG Title");
  await app.waitUntil(() => app.texts().includes("WYSIWYG Title"));
  await app.waitUntil(() => app.texts().some((text) => text.includes("1 标题")));
  await app.press("id:md-mode-source");
  await app.waitFor("id:markdown-source");
  await app.waitUntil(() => app.texts().some((text) => text.includes("WYSIWYG Title")));
});

test("markdown wysiwyg mode keeps html blocks editable and roundtrips source", async () => {
  const app = await open("./App.tsx", DESKTOP);
  const mdPath = await writeTempFixture(
    "n63-html-block.md",
    '<div class="box">html-left</div>\n\n# Tail Head\n',
  );
  await app.dropFiles("id:app-root", [fileUrlFor(mdPath)]);
  await app.waitFor("id:markdown-source");
  await app.waitUntil(() => app.texts().some((text) => text.includes("html-left")));
  await app.press("id:md-mode-wysiwyg");
  await app.waitFor("id:markdown-wysiwyg");
  await app.waitUntil(() => app.texts().some((text) => text.includes("html-left")));
  await app.press("id:md-mode-source");
  await app.waitFor("id:markdown-source");
  await app.waitUntil(() =>
    app.texts().some((text) => text.includes('<div class="box">html-left</div>')),
  );
  await app.waitUntil(() => app.texts().some((text) => text.includes("# Tail Head")));
  await deleteTempFixture(mdPath);
});

test("markdown html block codec skips fences and roundtrips comments", () => {
  const source =
    '```html\n<div>fenced</div>\n```\n\n<div class="box">raw</div>\n\n<!-- note -->\n\n# Tail';
  const encoded = encodeHtmlBlocks(source);
  expect(encoded).toContain('```qraft-html\n<div class="box">raw</div>\n```');
  expect(encoded).toContain("```html\n<div>fenced</div>\n```");
  expect(encoded).toContain("```qraft-html\n<!-- note -->\n```");
  const decoded = decodeHtmlBlocks(encoded);
  expect(decoded).toContain('<div class="box">raw</div>');
  expect(decoded).toContain("<!-- note -->");
  expect(decoded).not.toContain("qraft-html");
});

test("editor menus, naming case, large file streaming and history compare work", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  if (!app.shows("id:editor-history")) {
    await app.press("id:editor-toggle-sidebar");
  }
  await app.waitFor("id:editor-history");
  await app.waitFor("id:titlebar-menu-file");
  await app.press("id:titlebar-menu-file");
  await app.waitFor("id:titlebar-file-new");
  await app.press("id:titlebar-file-new");
  await app.waitFor("id:tab-item-1");

  const wordName = `n10-word-${Date.now()}.txt`;
  const wordPath = await writeTempFixture(wordName, "helloWorld");
  await app.dropFiles("id:app-root", [fileUrlFor(wordPath)]);
  await app.waitUntil(() => app.texts().includes(wordName));
  await app.waitFor("id:editor-workspace");
  await app.keyboard.press("ctrl+shift+u");
  await app.waitUntil(() => app.texts().some((text) => text.includes("11 字符")));

  const largeName = `n10-large-${Date.now()}.txt`;
  const lines: string[] = [];
  for (let i = 1; i <= 100_000; i += 1) lines.push(`line ${i} qraft large file payload`);
  const largePath = await writeTempFixture(largeName, lines.join("\n"));
  await app.dropFiles("id:app-root", [fileUrlFor(largePath)]);
  await app.waitFor("id:editor-large-view");
  await app.waitUntil(() => app.shows("id:editor-large-line-1"));
  await app.type("id:editor-large-search", "line 5000 ");
  await app.press("id:editor-large-search-go");
  await app.waitFor("id:editor-large-hit-5000");
  await app.type("id:editor-large-goto", "90000");
  await app.press("id:editor-large-goto-go");
  await app.waitUntil(() => app.shows("id:editor-large-line-90000"));
  await app.press("id:editor-large-hit-5000");

  const histName = `n10-hist-${Date.now()}.txt`;
  const histPath = await writeTempFixture(histName, "alpha");
  await app.dropFiles("id:app-root", [fileUrlFor(histPath)]);
  await app.waitUntil(() => app.texts().includes(histName));
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.type("id:editor-workspace", "beta");
  await app.press("id:editor-save");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已保存")));
  await new Promise((resolve) => setTimeout(resolve, 260));
  await app.clear("id:editor-workspace");
  await app.type("id:editor-workspace", "gamma");
  await app.press("id:editor-save");
  await new Promise((resolve) => setTimeout(resolve, 260));
  await app.press("id:editor-history");
  await app.waitFor("id:editor-history-bar");
  await app.press("id:editor-history-compare");
  await app.waitFor("id:editor-history-diff");
  await app.press("id:editor-history-diff-close");
  await app.waitFor("id:editor-workspace");
  await app.press("id:editor-history-close");
  await deleteTempFixture(wordPath);
  await deleteTempFixture(largePath);
  await deleteTempFixture(histPath);
});

test("theme palettes cover seven presets and meet wcag contrast thresholds", async () => {
  expect(PALETTE_PRESETS.length).toBeGreaterThanOrEqual(7);
  const ids = PALETTE_PRESETS.map((preset) => preset.id);
  expect(new Set(ids).size).toBe(ids.length);
  for (const preset of PALETTE_PRESETS) {
    const tokens = paletteTokens(`preset:${preset.id}`, preset.mode === "dark");
    expect(tokens["foreground"]).toBeDefined();
    expect(contrastRatio(tokens.foreground, tokens.background)).toBeGreaterThanOrEqual(7);
    expect(contrastRatio(tokens["muted-foreground"], tokens.background)).toBeGreaterThanOrEqual(
      4.5,
    );
    expect(contrastRatio(tokens["primary-foreground"], tokens.primary)).toBeGreaterThanOrEqual(
      4.5,
    );
    for (const key of ["destructive", "warning", "success"]) {
      expect(contrastRatio(tokens[key], tokens.background)).toBeGreaterThanOrEqual(3);
    }
    expect(contrastRatio(tokens.ring, tokens.background)).toBeGreaterThanOrEqual(3);
  }
  const systemLight = paletteTokens("system", false);
  const systemDark = paletteTokens("system", true);
  expect(systemLight.background.toLowerCase().startsWith("#fafcff")).toBe(true);
  expect(systemDark.background.toLowerCase().startsWith("#0b0d12")).toBe(true);
  // 高亮自定义强调色（黄）在亮底上会自动混暗焦点环，主按钮前景按对比度取深墨色。
  const custom = paletteTokens("daylight", false, "#FFFF00");
  expect(contrastRatio(custom.ring, custom.background)).toBeGreaterThanOrEqual(3);
  expect(contrastRatio(custom["primary-foreground"], custom.primary)).toBeGreaterThanOrEqual(4.5);
});

test("editor language service provides symbols, definition, completions, diagnostics and hover", async () => {
  const rust = "fn format_json() {}\nfn main() {\n  fo\n  format_json();\n}\n";
  const completions = languageCompletionItems(rust, "rust", rust.indexOf("fo\n") + 2, 10);
  expect(completions[0]?.label).toBe("format_json");
  const hover = languageHover(rust, "rust", rust.indexOf("main") + 1);
  expect(hover?.name).toBe("main");
  expect(hover?.kind).toBe("fn");
  expect(hover?.references ?? 0).toBeGreaterThanOrEqual(1);
  const definition = languageDefinition(rust, "rust", rust.indexOf("format_json();") + 3);
  expect(definition?.name).toBe("format_json");
  expect(definition?.line).toBe(1);
  const diagnostics = editorDiagnostics("fn main() {\n  let x = (1;\n}\n", "rust");
  expect(diagnostics.length).toBeGreaterThan(0);
  expect(diagnostics[0]?.severity).toBe("error");
  const merged = mergeEditorCompletions(
    [{ label: "format_json", kind: "fn" }],
    [{ label: "formatter", kind: "text", insertText: "formatter" }],
    "fo",
    10,
  );
  expect(merged[0]?.label).toBe("format_json");
  expect(merged[0]?.kind).toBe("function");
  expect(bracketMarks("fn main() { (1) }").length).toBeGreaterThanOrEqual(4);
  expect(minimapRows("line\n".repeat(120), 10).length).toBe(10);
  const scope = stickyScopeAt([{ name: "main", kind: "fn", line: 1, column: 1 }], 3);
  expect(scope?.name).toBe("main");
});

test("cross-window session sync applies remote prefs patch", async () => {
  applySyncedPrefs({
    favorites: ["base64_codec"],
    recents: ["base64_codec"],
    palette: "preset:nord",
    themeMode: "dark",
    language: "en-US",
    fontScale: "large",
    shortcuts: { toggle_sidebar: "Ctrl+Shift+B" },
  });
  expect(shell().favorites).toEqual(["base64_codec"]);
  expect(shell().palette).toBe("preset:nord");
  expect(shell().language).toBe("en-US");
  expect(shell().shortcuts.toggle_sidebar).toBe("Ctrl+Shift+B");
  applySyncedPrefs({
    favorites: [],
    recents: [],
    palette: "daylight",
    themeMode: "light",
    language: "zh-CN",
    fontScale: "standard",
    shortcuts: { toggle_sidebar: "Ctrl+B" },
  });
  expect(shell().favorites).toEqual([]);
  expect(shell().language).toBe("zh-CN");
});

test("titlebar menus open from keyboard and expose accessible items", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-category-editor");
  await app.waitFor("id:sidebar-tool-text_editor");
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.keyboard.press("alt+f");
  await app.waitFor("id:titlebar-file-new");
  expect(app.shows("id:titlebar-file-new")).toBe(true);
  await app.keyboard.press("escape");
  await app.keyboard.press("alt+v");
  await app.waitFor("id:titlebar-view-sidebar");
  await app.press("id:titlebar-view-sidebar");
  await app.waitFor("id:editor-workspace");
  await app.press("id:sidebar-category-editor");
});

test("editor workspace wires diagnostics badge, sticky scope and minimap", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-category-editor");
  await app.waitFor("id:sidebar-tool-text_editor");
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  expect(app.shows("id:editor-minimap")).toBe(true);
  expect(app.shows("id:editor-diagnostics-badge")).toBe(true);
  await app.clear("id:editor-workspace");
  await app.type("id:editor-workspace", "fn main() { let x = (1; }");
  await app.press("id:editor-format-trigger");
  await app.waitFor("id:editor-format-popover");
  await app.press("id:editor-language-trigger");
  await app.wait(120);
  await app.press("text:Rust");
  await app.waitUntil(() => {
    const badge = app.texts().find((text) => text.includes("diagnostics") || text.includes("诊断"));
    return typeof badge === "string" && /[1-9]/.test(badge);
  });
  expect(app.shows("id:editor-sticky-scope")).toBe(true);
  await app.keyboard.press("escape");
  await app.press("id:sidebar-category-editor");
});

test("settings palette presets and virtualized history list work", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-theme");
  await app.press("id:settings-nav-theme");
  expect(app.shows("id:palette-system")).toBe(true);
  await app.press("id:palette-obsidian");
  await app.waitUntil(() =>
    (app.viewStyle("id:app-root")?.backgroundColor ?? "").startsWith("#0b0d12"),
  );
  await app.press("id:palette-nord");
  await app.waitUntil(() =>
    (app.viewStyle("id:app-root")?.backgroundColor ?? "").startsWith("#0f141c"),
  );
  await app.press("id:palette-sepia");
  await app.waitUntil(() =>
    (app.viewStyle("id:app-root")?.backgroundColor ?? "").startsWith("#f6f1e7"),
  );
  await app.press("id:palette-linear");
  await app.press("id:theme-mode-light");
  await app.waitUntil(() =>
    (app.viewStyle("id:app-root")?.backgroundColor ?? "").startsWith("#f7f8fa"),
  );
  await app.press("id:palette-system");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
  await app.keyboard.press("ctrl+h");
  await app.waitFor("id:history-page");
  await app.waitFor("id:history-list");
});

test("editor guards binary files and previews markdown split", async () => {
  const app = await open("./App.tsx", DESKTOP);
  const binPath = `${fixtureDir()}/n11-binary.bin`;
  await Qraft.request(
    "files.save_base64",
    JSON.stringify({ path: binPath, data: "AAECAwQ=" }),
  );
  await app.dropFiles("id:app-root", [fileUrlFor(binPath)]);
  await app.waitFor("id:editor-binary-bar");
  await app.press("id:editor-binary-open-anyway");
  await app.waitFor("id:editor-workspace");
  await deleteTempFixture(binPath);

  await app.press("id:editor-new");
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.paste("id:editor-workspace", { text: "preview" });
  await app.press("id:editor-format-trigger");
  await app.waitFor("id:editor-format-popover");
  await app.press("id:editor-language-trigger");
  await app.wait(120);
  await app.press("text:Markdown");
  await app.waitFor("id:editor-md-preview");
  await app.press("id:editor-md-preview");
  await app.waitFor("id:editor-md-preview-pane");
  await app.waitUntil(() => app.texts().filter((text) => text.includes("preview")).length >= 2);
});

test("markdown save detects external modification and reloads from disk", async () => {
  const app = await open("./App.tsx", DESKTOP);
  const mdPath = await writeTempFixture("n11-conflict.md", "# Original\n");
  await app.dropFiles("id:app-root", [fileUrlFor(mdPath)]);
  await app.waitFor("id:markdown-source");
  await app.clear("id:markdown-source");
  await app.type("id:markdown-source", "local edit");
  await app.waitUntil(() => app.texts().some((text) => text.includes("local edit")));
  await Qraft.request(
    "files.write_text",
    JSON.stringify({ path: mdPath, content: "# External change\n" }),
  );
  await app.press("id:md-save");
  await app.waitFor("id:markdown-conflict-bar");
  await app.press("id:markdown-conflict-reload");
  await app.waitUntil(() => app.texts().some((text) => text.includes("External change")));
  await deleteTempFixture(mdPath);
});

test("sidebar search commits IME composition and stays focused", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.compose("id:sidebar-search", "nihao");
  expect(app.value("id:sidebar-search") ?? "").toBe("");
  expect(app.shows("id:sidebar-search")).toBe(true);
  await app.compose("id:sidebar-search", "你好");
  await app.keyboard.press("Enter");
  await app.waitUntil(() => (app.value("id:sidebar-search") ?? "") === "你好");
  expect(app.value("id:sidebar-search")).toBe("你好");
});

test("high contrast tokens follow system colors and meet wcag thresholds", () => {
  const tokens = highContrastTokens({
    active: true,
    window: "#000000",
    text: "#ffffff",
    highlight: "#ffff00",
    highlightText: "#000000",
    disabled: "#c0c0c0",
    button: "#101010",
    buttonText: "#ffffff",
    link: "#00ffff",
  });
  expect(tokens.background).toBe("#000000ff");
  expect(tokens.foreground).toBe("#ffffffff");
  expect(tokens.border).toBe("#ffffffff");
  expect(tokens.primary).toBe("#ffff00ff");
  expect(contrastRatio(tokens.foreground, tokens.background)).toBeGreaterThanOrEqual(7);
  expect(contrastRatio(tokens["muted-foreground"], tokens.background)).toBeGreaterThanOrEqual(4.5);
  expect(contrastRatio(tokens.primary, tokens["primary-foreground"])).toBeGreaterThanOrEqual(4.5);
  expect(contrastRatio(tokens["sidebar-primary"], tokens["sidebar-primary-foreground"])).toBeGreaterThanOrEqual(4.5);
  expect(contrastRatio(tokens.ring, tokens.background)).toBeGreaterThanOrEqual(3);
});

test("high contrast system colors reach the app root when forced", async () => {
  const contrast = JSON.parse(Qraft.systemContrast()) as { active: boolean };
  if (!contrast.active) return;
  const app = await open("./App.tsx", DESKTOP);
  await app.waitUntil(() =>
    (app.viewStyle("id:app-root")?.backgroundColor ?? "").toLowerCase().startsWith("#000000"),
  );
  expect((app.viewStyle("id:app-root")?.backgroundColor ?? "").toLowerCase()).toContain("#000000");
});

test("rail category expands sidebar and escape leaves auxiliary views without clearing input", async () => {
  const app = await open("./App.tsx", DESKTOP);
  if (!app.shows("id:sidebar-search")) {
    await app.press("id:sidebar-toggle");
    await app.waitFor("id:sidebar-search");
  }
  await app.press("id:sidebar-toggle");
  await app.waitFor("id:rail-category-encoder");
  await app.press("id:rail-category-encoder");
  await app.waitFor("id:sidebar-search");
  await app.waitFor("id:sidebar-tool-base64_codec");

  await app.press("id:sidebar-tool-base64_codec");
  await app.waitFor("id:b64-input");
  await app.type("id:b64-input", "keep me");

  await app.keyboard.press("ctrl+h");
  await app.waitFor("id:history-page");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:history-page"));
  await app.waitFor("id:b64-input");
  expect(app.value("id:b64-input")).toBe("keep me");
});

test("font weight setting selects bold and restores regular", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-font");
  await app.press("id:settings-nav-font");
  await app.waitFor("id:font-weight-regular");
  await app.press("id:font-weight-bold");
  await app.waitUntil(() => app.accessibility("id:font-weight-bold")?.selected === true);
  expect(app.accessibility("id:font-weight-regular")?.selected).not.toBe(true);
  await app.press("id:font-weight-regular");
  await app.waitUntil(() => app.accessibility("id:font-weight-regular")?.selected === true);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
});

test("global search indexes tool sections and setting fields with anchor jumps", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "font size");
  await app.waitFor("id:search-hit-setting-font-size");
  await app.press("id:search-hit-setting-font-size");
  await app.waitFor("id:setting-row-font-size");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));

  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "json indent");
  await app.waitFor("id:search-hit-setting-json-indent");
  await app.press("id:search-hit-setting-json-indent");
  await app.waitFor("id:setting-row-json-indent");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));

  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "base64 config");
  await app.waitFor("id:search-hit-base64_codec-config");
  await app.press("id:search-hit-base64_codec-config");
  await app.waitFor("id:b64-input");
});

test("global search jumps to workspace and tool section anchors", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "markdown 预览");
  await app.waitFor("id:search-hit-markdown_editor-preview");
  await app.press("id:search-hit-markdown_editor-preview");
  await app.waitFor("id:markdown-preview");

  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "文本比较 差异");
  await app.waitFor("id:search-hit-text_compare-output");
  await app.press("id:search-hit-text_compare-output");
  await app.waitFor("id:compare-diffview");

  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
  await app.press("id:search-mode-feature");
  await app.type("id:search-input", "编辑器 打开的");
  await app.waitFor("id:search-hit-text_editor-sidebar");
  await app.press("id:search-hit-text_editor-sidebar");
  await app.waitFor("id:editor-workspace");
});

test("editor close all closes every tab after discard", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.type("id:editor-workspace", "dirty one");
  await app.press("id:editor-new");
  await app.waitUntil(() => app.shows("id:tab-item-1"));
  await app.type("id:editor-workspace", "dirty two");
  await app.keyboard.press("ctrl+shift+w");
  await app.waitFor("id:close-confirm-bar");
  await app.waitUntil(() => app.texts().every((text) => !text.includes("保存并关闭")));
  await app.press("text:不保存");
  await app.waitUntil(() => !app.shows("id:tab-item-1"));
  await app.waitUntil(() => !app.shows("id:close-confirm-bar"));
});

test("editor save and close reopens in clean state", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  const path = await writeTempFixture("n12-save-close.txt", "baseline");
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  await app.dropFiles("id:app-root", [fileUrlFor(path)]);
  await app.waitFor("id:editor-workspace");
  await app.clear("id:editor-workspace");
  await app.paste("id:editor-workspace", { text: "edited content" });
  await app.keyboard.press("ctrl+w");
  await app.waitFor("id:close-confirm-bar");
  await app.press("text:保存并关闭");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已保存")));
  await app.keyboard.press("ctrl+shift+t");
  await app.waitFor("id:editor-workspace");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已保存")));
  expect(app.texts().some((text) => text.includes("未保存"))).toBe(false);
  await deleteTempFixture(path);
});

test("editor dismiss silences repeated external modification prompt", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  const path = await writeTempFixture("n12-ext-dismiss.txt", "base");
  await app.dropFiles("id:app-root", [fileUrlFor(path)]);
  await app.waitFor("id:editor-workspace");
  await Qraft.request(
    "files.write_text",
    JSON.stringify({ path, content: "changed once" }),
  );
  await app.waitFor("id:editor-external-bar", { timeout: 9000 });
  await app.press("id:editor-external-dismiss");
  await app.waitUntil(() => !app.shows("id:editor-external-bar"));
  await new Promise((resolve) => setTimeout(resolve, 4300));
  expect(app.shows("id:editor-external-bar")).toBe(false);
  await deleteTempFixture(path);
});

test("markdown tab switch clears rename and conflict bars", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "markdown");
  await app.waitFor("id:palette-item-markdown_editor");
  await app.press("id:palette-item-markdown_editor");
  await app.waitFor("id:md-rename");
  await app.press("id:md-rename");
  await app.waitFor("id:md-rename-input");
  await app.press("text:新建");
  await app.waitUntil(() => !app.shows("id:md-rename-input"));
});

test("office word table grid resolves vertical merges and column weights", () => {
  const paragraph = {
    level: 0,
    align: "left" as const,
    indentLeftTwips: 0,
    spaceBeforeTwips: 0,
    spaceAfterTwips: 0,
    list: false,
    runs: [],
  };
  const rows = [
    [
      { span: 1, vMerge: "restart" as const, shading: null, paragraphs: [paragraph] },
      { span: 1, vMerge: null, shading: null, paragraphs: [paragraph] },
    ],
    [
      { span: 1, vMerge: "continue" as const, shading: null, paragraphs: [paragraph] },
      { span: 1, vMerge: null, shading: null, paragraphs: [paragraph] },
    ],
  ];
  const widths = [2400, 1200];
  const grid = wordTableGrid(rows, widths);
  expect(wordTableGrid(rows, widths)).toBe(grid);
  expect(grid.cols).toBe(2);
  expect(grid.weights).toEqual([2400, 1200]);
  expect(grid.rows.length).toBe(2);
  expect(grid.rows[0].length).toBe(2);
  expect(grid.rows[0][0].rowSpan).toBe(2);
  expect(grid.rows[1].length).toBe(1);
  expect(grid.rows[1][0].col).toBe(1);
});

test("office layout renders vMerge tables and xlsx number formats", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("r69-vmerge.docx")]);
  await app.waitFor("id:office-word-layout");
  await app.waitFor("id:office-layout-cell-0-0");
  expect(app.shows("id:office-layout-cell-1-0")).toBe(false);
  expect(app.shows("id:office-layout-cell-1-1")).toBe(true);
  await app.waitUntil(() => app.texts().includes("Merged"));
  expect(app.texts().some((text) => text.includes("Hidden"))).toBe(false);

  await app.dropFiles("id:app-root", [fixtureUrl("r69-format.xlsx")]);
  await app.waitUntil(() => app.texts().join(" ").includes("25.60%"), { timeout: 8000 });
  await app.waitUntil(() => app.texts().join(" ").includes("2024-01-01"), { timeout: 8000 });
});

test("office sheet grid windows large workbooks", () => {
  const rows = Array.from({ length: 2000 }, (_, r) => [
    `r${r}`,
    ...Array.from({ length: 99 }, (_, c) => `v${r}-${c}`),
  ]);
  const top = sheetGridLayout({ rows }, undefined, 2000, 100, 0, 0);
  expect(top.cells.length).toBeLessThan(4000);
  expect(top.cells.some((cell) => cell.row === 0 && cell.col === 0)).toBe(true);
  expect(top.cells.some((cell) => cell.row === 1999)).toBe(false);
  expect(top.cells.some((cell) => cell.col === 99)).toBe(false);
  const far = sheetGridLayout({ rows }, undefined, 2000, 100, 1990 * 26, 7000);
  expect(far.cells.some((cell) => cell.row === 1999)).toBe(true);
  expect(far.cells.some((cell) => cell.col === 99)).toBe(true);
  expect(far.cells.some((cell) => cell.row === 0)).toBe(false);
});

test("clipboard detection re-shows after dismiss and palette actions close overlay", async () => {
  const jwt =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IlFyYWZ0IiwiZXhwIjoyMDAwMDAwMDAwfQ.c2lnbmF0dXJl";
  const app = await open("./App.tsx", { ...DESKTOP, clipboard: jwt });
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-general");
  await app.press("id:settings-nav-general");
  await app.waitFor("id:smart-detect-toggle");
  if (app.accessibility("id:smart-detect-toggle")?.checked !== "true") {
    await app.press("id:smart-detect-toggle");
  }
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
  await app.waitFor("id:clipboard-detect-bar");
  await app.press("id:detect-bar-close");
  await app.waitUntil(() => !app.shows("id:clipboard-detect-bar"));

  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "home");
  await app.waitFor("id:palette-item-home");
  await app.press("id:palette-item-home");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
  await app.waitFor("id:clipboard-detect-bar");
});

test("default editor excludes favorite actions", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.rightClick("id:sidebar-tool-text_editor");
  await app.waitUntil(() => app.texts().includes("在新窗口打开"));
  expect(app.shows("id:sidebar-ctx-favorite-text_editor")).toBe(false);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
});

test("tool quick actions cover ms timestamp, cron labels, text stats and image drop", async () => {
  const app = await open("./App.tsx", DESKTOP);

  await openPaletteTool(app, "日期转换", "timestamp_converter");
  await app.waitFor("id:timestamp-input");
  await app.press("id:timestamp-now-fill");
  await app.waitUntil(() => /^\d{13}$/.test(app.value("id:timestamp-input") ?? ""));
  await app.press("id:timestamp-now-copy");
  await app.waitUntil(() => /^\d{13}$/.test(app.clipboard() ?? ""));
  expect(app.texts("id:timestamp-now").some((text) => /\d{10} \/ \d{13}/.test(text))).toBe(true);

  await openPaletteTool(app, "Cron", "cron_parser");
  await app.waitFor("id:cron-input");
  await app.waitUntil(() => app.texts().includes("每 5 分钟"));

  await openPaletteTool(app, "文本处理工具", "json_minifier");
  await app.waitFor("id:textproc-input");
  await app.type("id:textproc-input", "HELLO");
  await app.press("id:textproc-btn-uppercase");
  await app.waitUntil(() => app.texts().some((text) => text.includes("没有变化")));
  await app.waitUntil(() =>
    app.texts("id:textproc-output-stats").some((text) => text.includes("5")),
  );

  await openPaletteTool(app, "图片格式", "image_converter");
  await app.waitFor("id:img-input");
  await app.dropFiles("id:img-input", [fixtureUrl("sample.gif")]);
  await app.waitUntil(() => (app.value("id:img-input") ?? "").includes("sample.gif"));
  await app.waitFor("id:img-preview");
  await app.press("id:img-clear");
  await app.waitUntil(() => (app.value("id:img-input") ?? "") === "");
  await app.waitUntil(() =>
    app.texts().some((text) => text.includes("选择图片并执行后显示预览")),
  );
});

test("json input context menu opens", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
  const app = await open("./App.tsx", DESKTOP);
  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");
  await app.rightClick("id:json-input");
  await app.waitUntil(() => app.menu() !== null);
  expect((app.menu() ?? []).map((entry) => entry.label)).toContain("压缩 JSON");
});

test("json formatter file load, history confirm, error jump, stats and menu work", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_history_v1", value: null }),
  );
  const filePath = await writeTempFixture(
    "r69-json-open.json",
    '{"alpha":{"beta":1},"gamma":[1,2,3]}',
  );
  const app = await open("./App.tsx", DESKTOP);
  const stepWait = async (label: string, cond: () => boolean): Promise<void> => {
    try {
      await app.waitUntil(cond);
    } catch (error) {
      throw new Error(`STEP ${label}: ${String(error)}`);
    }
  };
  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");

  await app.dropFiles("id:json-input-wrap", [fileUrlFor(filePath)]);
  await stepWait("input-gamma", () => (app.value("id:json-input") ?? "").includes("gamma"));
  await stepWait("file-name", () => app.texts().some((text) => text.includes("r69-json-open.json")));
  await stepWait("output-beta", () => (app.value("id:json-output") ?? "").includes('"beta": 1'));
  await stepWait("stats-d2", () => app.texts("id:json-stats").some((text) => text.includes("d2")));
  expect(app.texts("id:json-stats").some((text) => text.includes("B"))).toBe(true);

  await app.clear("id:json-input");
  await app.type("id:json-input", '{"a" 1}');
  await app.waitFor("id:json-error-loc");
  await app.press("id:json-error-loc");

  await app.clear("id:json-input");
  await app.paste("id:json-input", { text: '"{\\"x\\": 1}"' });
  await app.waitFor("id:json-escaped-hint");
  await app.press("id:json-escaped-hint");
  await stepWait("hint-output", () => (app.value("id:json-output") ?? "").includes('"x": 1'));

  await app.clear("id:json-input");
  await app.paste("id:json-input", { text: '{"x": 1, "a": 2}' });
  await stepWait("plain-input", () => (app.value("id:json-output") ?? "").includes('"x": 1'));
  await app.rightClick("id:json-input");
  await stepWait("context-menu", () => app.menu() !== null);
  const menuLabels = (app.menu() ?? []).map((entry) => entry.label);
  for (const label of [
    "格式化 JSON",
    "压缩 JSON",
    "转义",
    "去转义",
    "排序 A→Z",
    "排序 Z→A",
    "转为 TypeScript",
  ]) {
    expect(menuLabels).toContain(label);
  }
  await app.chooseMenuItem("压缩 JSON");
  await stepWait("minified", () => (app.value("id:json-output") ?? "").includes('"x":1'));

  // 关闭非空标签前记录历史快照；清空历史需要二次确认
  await app.press("id:json-new-doc");
  await app.waitFor("id:tab-item-1");
  expect(app.value("id:json-input") ?? "").toBe("");
  await app.paste("id:json-input", { text: '{"close":"snapshot"}' });
  await stepWait("new-doc-output", () => (app.value("id:json-output") ?? "").includes('"snapshot"'));
  expect(app.value("id:json-input") ?? "").toBe('{"close":"snapshot"}');
  await app.press("id:tab-close-1");
  await app.waitFor("id:json-close-confirm");
  await app.press("id:json-close-confirm-close");
  await stepWait("tab-closed", () => !app.shows("id:tab-item-1"));
  await app.press("id:json-history");
  await stepWait("history-snapshot", () => app.texts().some((text) => text.includes("snapshot")));
  await app.press("id:json-history-clear");
  await app.waitFor("id:json-history-confirm");
  await app.press("id:json-history-confirm-cancel");
  expect(app.texts().some((text) => text.includes("snapshot"))).toBe(true);
  await app.press("id:json-history-clear");
  await app.press("id:json-history-confirm-ok");
  await stepWait("history-cleared", () => !app.texts().some((text) => text.includes("snapshot")));

  await deleteTempFixture(filePath);
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_history_v1", value: null }),
  );
});

test("json formatter offers clipboard fill prompt when smart detection is enabled", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
  const app = await open("./App.tsx", { ...DESKTOP, clipboard: '{"from":"clipboard"}' });
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-general");
  await app.press("id:settings-nav-general");
  await app.waitFor("id:smart-detect-toggle");
  if (app.accessibility("id:smart-detect-toggle")?.checked !== "true") {
    await app.press("id:smart-detect-toggle");
  }
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
  await openPaletteTool(app, "JSON 格式化", "json_formatter");
  await app.waitFor("id:json-input");
  await app.press("id:json-new-doc");
  await app.waitFor("id:json-clipboard-fill-bar");
  await app.press("id:json-clipboard-fill-ok");
  await app.waitUntil(() => (app.value("id:json-input") ?? "").includes("clipboard"));
  await app.waitUntil(() => !app.shows("id:json-clipboard-fill-bar"));
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "json_formatter_docs_v1", value: null }),
  );
});

test("text compare tracks per-side files, drop, paste and language", async () => {
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_options_v1", value: null }),
  );
  const leftPath = await writeTempFixture("r69-compare-left.json", "{\"alpha\":1}\n");
  const rightPath = await writeTempFixture("r69-compare-right.rs", "fn main() {}\n");
  const app = await open("./App.tsx", { ...DESKTOP, clipboard: "pasted compare line" });
  await openPaletteTool(app, "文本比较", "text_compare");
  await app.waitFor("id:compare-input-left");

  await app.dropFiles("id:compare-pane-left", [fileUrlFor(leftPath)]);
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("alpha"));
  await app.waitUntil(() =>
    app.texts("id:compare-file-left").some((text) => text.includes("r69-compare-left.json")),
  );

  await app.dropFiles("id:compare-pane-right", [fileUrlFor(rightPath)]);
  await app.waitUntil(() => (app.value("id:compare-input-right") ?? "").includes("fn main"));
  expect(
    app.texts("id:compare-file-right").some((text) => text.includes("r69-compare-right.rs")),
  ).toBe(true);
  await app.waitFor("id:compare-diffview");

  await app.press("id:compare-paste-left");
  await app.waitUntil(() => (app.value("id:compare-input-left") ?? "").includes("pasted compare line"));

  await app.press("id:compare-clear-right");
  await app.waitUntil(() => !app.shows("id:compare-file-right"));
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_docs_v1", value: null }),
  );
  await Qraft.request(
    "prefs.save_tool",
    JSON.stringify({ key: "text_compare_options_v1", value: null }),
  );
  await deleteTempFixture(leftPath);
  await deleteTempFixture(rightPath);
});

test("editor tab context menu supports bulk close, save, history and path actions", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const filePath = await writeTempFixture("r69-editor-tab.txt", "alpha\nbeta\n");
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");
  expect(app.shows("id:tab-strip-scroll")).toBe(true);

  await app.press("id:editor-new");
  await app.waitFor("id:tab-item-1");
  await app.dropFiles("id:app-root", [fileUrlFor(filePath)]);
  await app.waitUntil(() => app.texts().some((text) => text.includes("r69-editor-tab.txt")));
  await app.press("id:editor-new");
  await app.waitFor("id:tab-item-3");
  await app.paste("id:editor-workspace", { text: "draft" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("draft")));

  await app.rightClick("id:tab-item-2");
  await app.waitUntil(() => app.texts().includes("复制路径"));
  for (const label of [
    "保存",
    "历史版本",
    "在资源管理器中显示",
    "复制路径",
    "关闭其他",
    "关闭右侧",
    "关闭已保存",
    "全部关闭",
  ]) {
    expect(app.texts()).toContain(label);
  }
  await app.press("text:复制路径");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已复制路径")));

  await app.rightClick("id:tab-item-2");
  await app.waitUntil(() => app.texts().includes("历史版本"));
  await app.press("text:历史版本");
  await app.waitFor("id:editor-history-bar");
  await app.press("id:editor-history-close");
  await app.waitUntil(() => !app.shows("id:editor-history-bar"));
  await app.waitFor("id:editor-workspace");

  await app.rightClick("id:tab-item-2");
  await app.waitUntil(() => app.texts().includes("关闭其他"));
  await app.press("text:关闭其他");
  await app.waitFor("id:close-confirm-bar");
  await app.press("text:不保存");
  await app.waitUntil(() => !app.shows("id:tab-item-1") && !app.shows("id:tab-item-3"));
  expect(app.shows("id:tab-item-0")).toBe(true);

  await app.press("id:editor-new");
  await app.waitFor("id:tab-item-1");
  await app.paste("id:editor-workspace", { text: "dirty" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("dirty")));
  await app.rightClick("id:tab-item-0");
  await app.waitUntil(() => app.texts().includes("关闭已保存"));
  await app.press("text:关闭已保存");
  await app.waitUntil(() => !app.texts().some((text) => text.includes("r69-editor-tab.txt")));
  await deleteTempFixture(filePath);
});

test("editor tab menu, indent follow, folding, full preview and folder collapse work", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-tool-text_editor");
  await app.waitFor("id:editor-workspace");

  await app.waitUntil(() => app.texts().some((text) => text.includes("尚未打开文件夹")));
  await app.press("id:editor-folder-toggle");
  await app.waitUntil(() => !app.texts().some((text) => text.includes("尚未打开文件夹")));
  await app.press("id:editor-folder-toggle");
  await app.waitUntil(() => app.texts().some((text) => text.includes("尚未打开文件夹")));

  await app.paste("id:editor-workspace", { text: "line one\nline two\nline three" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("line three")));
  await app.rightClick("id:editor-input");
  await app.waitUntil(() => app.menu() !== null);
  const labels = (app.menu() ?? []).map((entry) => entry.label);
  for (const label of ["折叠", "展开", "全部折叠", "全部展开", "自动换行"]) {
    expect(labels).toContain(label);
  }
  await app.chooseMenuItem("自动换行");
  await app.waitUntil(() => app.menu() === null);

  const ensureFormatPopover = async (): Promise<void> => {
    if (!app.shows("id:editor-format-popover")) {
      await app.press("id:editor-format-trigger");
      await app.waitFor("id:editor-format-popover");
    }
  };
  await ensureFormatPopover();
  await app.press("id:editor-indent-trigger");
  await app.wait(120);
  await app.press("text:Tab");
  await app.wait(120);
  await ensureFormatPopover();
  await app.press("id:editor-indent-trigger");
  await app.wait(120);
  await app.waitUntil(() => app.texts().includes("跟随设置"));
  await app.press("text:跟随设置");
  await app.waitUntil(() => app.texts().some((text) => text.includes("跟随设置")));

  await ensureFormatPopover();
  await app.press("id:editor-language-trigger");
  await app.wait(120);
  await app.press("text:Markdown");
  await app.waitFor("id:editor-md-preview");
  await app.press("id:editor-md-preview");
  await app.waitFor("id:editor-md-preview-pane");
  await app.press("id:editor-md-preview-full");
  await app.waitUntil(() => !app.shows("id:editor-workspace"));
  expect(app.shows("id:editor-md-preview-pane")).toBe(true);
  await app.press("id:editor-md-preview-full");
  await app.waitFor("id:editor-workspace");
});

test("editor save conflict supports disk compare panel", async () => {
  await Qraft.request("editor.save", JSON.stringify({ tabs: [], active: 0 }));
  const filePath = await writeTempFixture("r69-editor-conflict.txt", "base\n");
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fileUrlFor(filePath)]);
  await app.waitFor("id:editor-workspace");
  await app.paste("id:editor-workspace", { text: "local edit" });
  await app.waitUntil(() => app.texts().some((text) => text.includes("local edit")));
  await app.wait(50);
  await Qraft.request(
    "files.write_text",
    JSON.stringify({ path: filePath, content: "disk edit\n" }),
  );
  await app.press("id:editor-save");
  await app.waitFor("id:editor-conflict-bar");
  await app.press("id:editor-conflict-compare");
  await app.waitFor("id:editor-conflict-diff");
  await app.waitUntil(() => app.texts().some((text) => text.includes("磁盘版本")));
  await app.press("id:editor-conflict-diff-overwrite");
  await app.waitUntil(() => !app.shows("id:editor-conflict-diff"));
  await app.waitFor("id:editor-workspace");
  await deleteTempFixture(filePath);
});

