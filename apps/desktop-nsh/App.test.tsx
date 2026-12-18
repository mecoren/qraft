import { expect, open, test } from "nsh/test";

const DESKTOP = { width: 1200, height: 800, platform: "windows" as const };

function fixtureUrl(name: string): string {
  const raw = new URL(`./assets/fixtures/${name}`, import.meta.url).href;
  if (raw.startsWith("file:")) return raw;
  return `file:///${raw.replace(/^\/+/, "").replaceAll(" ", "%20")}`;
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
  await app.waitFor("id:tool-run");
  await app.press("id:tool-sample");
  await app.waitUntil(() => (app.value("id:tool-output") ?? "").includes("UXJhZnQ="));
  expect(app.value("id:tool-output")).toContain("UXJhZnQ=");

  await app.keyboard.press("ctrl+h");
  await app.waitFor("id:history-page");
  await app.waitUntil(() => app.texts().includes("Base64 转换器"));
});

test("sidebar expands categories and opens tools", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.press("id:sidebar-category-encoder");
  await app.waitFor("id:sidebar-tool-base64_codec");
  await app.press("id:sidebar-tool-gzip_codec");
  await app.waitFor("id:tool-run");
  expect(app.shows("id:tool-input")).toBe(true);
  expect(app.shows("id:tool-output")).toBe(true);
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
  await app.waitUntil(() => !app.shows("id:markdown-preview"));
  await app.press("id:md-mode-preview");
  await app.waitUntil(() => !app.shows("id:markdown-source"));
  await app.press("id:md-mode-split");
  await app.waitFor("id:markdown-preview");
  await app.waitFor("id:markdown-source");

  await app.press("id:md-toggle-outline");
  await app.waitUntil(() => !app.shows("id:markdown-outline"));
  await app.press("id:md-toggle-outline");
  await app.waitFor("id:markdown-outline");

  await app.press("id:md-theme-github");
  await app.press("id:md-rename");
  await app.waitFor("id:md-rename-input");
  await app.clear("id:md-rename-input");
  await app.type("id:md-rename-input", "Notes");
  await app.press("text:确定");
  await app.waitUntil(() => app.texts().includes("Notes"));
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

test("pdf workspace opens via drop, edits overlays and switches text view", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("sample.pdf")]);
  await app.waitFor("id:pdf-save");
  expect(app.texts()).toContain("sample.pdf");
  await app.type("id:pdf-overlay-text", "note one");
  await app.press("id:pdf-overlay-add");
  await app.waitUntil(() => app.texts().some((text) => text.includes("p1 · 文本 · note one")));
  await app.press("id:pdf-view-text");
  await app.press("id:pdf-view-viewer");
  expect(app.shows("id:pdf-overlay-add")).toBe(true);
});

test("office workspace opens docx via drop and edits a paragraph", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.dropFiles("id:app-root", [fixtureUrl("sample.docx")]);
  await app.waitFor("id:office-save");
  expect(app.texts()).toContain("sample.docx");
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
  await app.waitFor("id:tool-input");
  await app.type("id:tool-input", "192.168.1.10/24");
  await app.waitUntil(() => app.texts().includes("192.168.1.0"));
  expect(app.texts()).toContain("255.255.255.0");

  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "UUID");
  await app.waitFor("id:palette-item-uuid_generator");
  await app.press("id:palette-item-uuid_generator");
  await app.waitUntil(() => (app.value("id:tool-output") ?? "").length >= 32);
});

test("smart clipboard detection suggests and prefills tools", async () => {
  const jwt =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IlFyYWZ0IiwiZXhwIjoyMDAwMDAwMDAwfQ.c2lnbmF0dXJl";
  const app = await open("./App.tsx", { ...DESKTOP, clipboard: jwt });
  await app.keyboard.press("ctrl+,");
  await app.waitFor("id:settings-nav-general");
  await app.press("id:settings-nav-general");
  await app.waitFor("id:smart-detect-toggle");
  await app.press("id:smart-detect-toggle");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:overlay-scrim"));
  await app.waitFor("id:clipboard-detect-bar");
  await app.waitFor("id:detect-chip-jwt_parser");
  await app.press("id:detect-chip-jwt_parser");
  await app.waitFor("id:tool-input");
  await app.waitUntil(() => (app.value("id:tool-input") ?? "").startsWith("eyJ"));
});

test("send-to menu hands output to another tool", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+k");
  await app.waitFor("id:palette-input");
  await app.type("id:palette-input", "base64");
  await app.waitFor("id:palette-item-base64_codec");
  await app.press("id:palette-item-base64_codec");
  await app.waitFor("id:tool-run");
  await app.press("id:tool-sample");
  await app.waitUntil(() => (app.value("id:tool-output") ?? "").includes("UXJhZnQ="));
  await app.press("id:tool-send-to");
  await app.waitFor("id:send-to-json_formatter");
  await app.press("id:send-to-json_formatter");
  await app.waitFor("id:tool-input");
  await app.waitUntil(() => (app.value("id:tool-input") ?? "").includes("UXJhZnQ="));
});

test("global search supports feature and text modes", async () => {
  const app = await open("./App.tsx", DESKTOP);
  await app.keyboard.press("ctrl+shift+f");
  await app.waitFor("id:search-input");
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
  await app.type("id:search-input", "hello");
  await app.waitFor("id:search-text-hit");
  await app.type("id:search-replace", "hi");
  await app.press("id:search-replace-all");
  await app.waitUntil(() => app.texts().some((text) => text.includes("已替换 1 处")));
});
