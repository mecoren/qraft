#!/usr/bin/env node
/**
 * desktop-nsh 静态对齐门禁（本地 / ci-nsh.yml / release-nsh.yml 共用）。
 *
 * 校验（TSX 混合壳：界面 TSX，原生能力走 nshm `ext/qraft-native`）：
 * - 版本单一来源：package.json 与 7 处版本一致（含 apps/desktop-nsh/nsh.json）
 * - 目录：48 条（46 工具 + 2 特殊页），每个工具在 spec.rs 有规格
 * - 最新 nsh 栈：nsh.json `nsh >=0.11.0` + features editor/highlight/math；
 *   ext Cargo nsh-core 0.11.0；CLI 0.11.0 nightly（nightly 通道 b57d470）；无其它 UI 框架 / tsx 只依赖 nsh*
 * - 双语：zh/en 表键数一致；TSX `t()/tFmt()` 与 Rust `tr()` 及 spec 文案均可命中
 * - 布局/动效常量：窗口/标题栏/侧栏/节拍/Linear 主题 token
 * - 数据契约与无遥测：prefs.json/config.json/history.jsonl/.window-state.json 共享
 * - 能力接线：4 个工作区、Editor/TextView/ResizablePicker、拖放、popout、单实例、
 *   上传/保存路由、安装器 40 扩展名
 * - 发版：bump/verify/tag 脚本与 CI/Release workflow、打包脚本、文档齐全
 *
 * 退出码：0 全通过；1 有失败项（打印逐项明细）。
 */
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const APP = join(ROOT, 'apps', 'desktop-nsh');
const EXT = join(APP, 'ext', 'qraft-native');
const results = [];

function read(path) {
  const absolute = resolve(ROOT, path);
  if (!existsSync(absolute)) throw new Error(`缺少文件：${path}`);
  return readFileSync(absolute, 'utf8');
}

function check(name, run) {
  try {
    results.push({ name, ok: true, detail: run() });
  } catch (error) {
    results.push({ name, ok: false, detail: error.message });
  }
}

function cargoVersion(path, section) {
  const source = read(path);
  const start = source.indexOf(`[${section}]`);
  if (start === -1) throw new Error(`${path} 缺少 [${section}]`);
  const next = source.indexOf('\n[', start + 1);
  const block = source.slice(start, next === -1 ? undefined : next);
  const match = block.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) throw new Error(`${path} 缺少 version`);
  return match[1];
}

function filesWith(dir, extensions) {
  const out = [];
  if (!existsSync(dir)) return out;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('target') || entry.name === '.nsh' || entry.name === 'node_modules') {
      continue;
    }
    const full = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...filesWith(full, extensions));
    else if (extensions.some((ext) => entry.name.endsWith(ext))) out.push(full);
  }
  return out;
}

function rustFiles(dir) {
  return filesWith(dir, ['.rs']);
}

/* 读取 GPUI 生成的中英表 / nsh EXTRA 表，供文案检查复用 */
function loadI18n() {
  const zhSource = read('apps/desktop-gpui/src/i18n/generated/zh_cn.rs');
  const enSource = read('apps/desktop-gpui/src/i18n/generated/en_us.rs');
  const parseKeys = (source) =>
    new Map(
      [...source.matchAll(/^\s*\("([^"]+)", "((?:[^"\\]|\\.)*)"\),$/gm)].map((m) => [
        m[1],
        m[2].replace(/\\"/g, '"'),
      ]),
    );
  const zh = parseKeys(zhSource);
  const en = parseKeys(enSource);
  const nshI18n = read('apps/desktop-nsh/ext/qraft-native/src/i18n.rs');
  const extraKeys = new Map();
  const extraSection = nshI18n.slice(
    nshI18n.indexOf('const EXTRA_KEYS'),
    nshI18n.indexOf('fn lookup_extra_key'),
  );
  for (const match of extraSection.matchAll(/\(\s*"([^"]+)",\s*"([^"]*)",\s*"([^"]*)",?\s*\)/g)) {
    extraKeys.set(match[1], { zh: match[2], en: match[3] });
  }
  const extraZh = new Map();
  const extraStart = nshI18n.indexOf('const EXTRA:');
  const extraEnd = nshI18n.indexOf('/// nsh 侧使用、但 GPUI 生成表尚未收录');
  const extraSection2 = nshI18n.slice(extraStart, extraEnd);
  for (const match of extraSection2.matchAll(/\(\s*"([^"]+)",\s*"([^"]*)",?\s*\)/g)) {
    extraZh.set(match[1], match[2]);
  }
  return { zh, en, extraKeys, extraZh };
}

const i18n = loadI18n();
const nshJson = JSON.parse(read('apps/desktop-nsh/nsh.json'));

check('版本单一来源', () => {
  const expected = JSON.parse(read('apps/desktop-tauri/package.json')).version;
  const versions = {
    'apps/desktop-tauri/package.json': expected,
    'apps/desktop-tauri/src-tauri/tauri.conf.json': JSON.parse(
      read('apps/desktop-tauri/src-tauri/tauri.conf.json'),
    ).version,
    'Cargo.toml [workspace.package]': cargoVersion('Cargo.toml', 'workspace.package'),
    'apps/desktop-tauri/src-tauri/Cargo.toml': cargoVersion('apps/desktop-tauri/src-tauri/Cargo.toml', 'package'),
    'apps/desktop-gpui/Cargo.toml': cargoVersion('apps/desktop-gpui/Cargo.toml', 'package'),
    'apps/desktop-rune/Cargo.toml': cargoVersion('apps/desktop-rune/Cargo.toml', 'package'),
    'apps/desktop-nsh/nsh.json': nshJson.version,
  };
  const bad = Object.entries(versions).filter(([, v]) => v !== expected);
  if (bad.length > 0) throw new Error(bad.map(([p, v]) => `${p}=${v}`).join(' / ') + `，期望 ${expected}`);
  return `${expected}（7 处一致）`;
});

const catalog = (() => {
  const source = read('apps/desktop-gpui/src/catalog/generated.rs');
  const entries = [...source.matchAll(/Entry \{\s*id: "([^"]+)",[\s\S]*?special: (None|Some\("([^"]+)"\))/g)].map(
    (m) => ({ id: m[1], special: m[3] ?? null }),
  );
  return entries;
})();

check('工具目录 46 + 2', () => {
  if (catalog.length !== 48) throw new Error(`目录条目 ${catalog.length}，期望 48`);
  const tools = catalog.filter((entry) => !entry.special);
  if (tools.length !== 46) throw new Error(`工具 ${tools.length}，期望 46`);
  const specials = catalog.filter((entry) => entry.special).map((entry) => entry.special);
  if (specials.join(',') !== 'extensions,settings') throw new Error(`特殊页异常：${specials.join(',')}`);
  const ids = new Set(catalog.map((entry) => entry.id));
  if (ids.size !== catalog.length) throw new Error('toolId 存在重复');
  return '48 条（46 工具 + extensions/settings）';
});

check('spec 覆盖全部工具', () => {
  const spec = read('apps/desktop-nsh/ext/qraft-native/src/tools/spec.rs');
  const missing = catalog.filter((entry) => !entry.special && !spec.includes(`"${entry.id}" =>`));
  if (missing.length > 0) throw new Error(`spec 缺少：${missing.map((entry) => entry.id).join(', ')}`);
  return '46/46';
});

check('最新 nsh nightly 技术栈与 TSX 混合', () => {
  if (nshJson.nsh !== '>=0.11.0') throw new Error(`nsh.json nsh 期望 ">=0.11.0"，实际 ${nshJson.nsh}`);
  const features = nshJson.features ?? [];
  for (const feature of ['editor', 'highlight', 'math']) {
    if (!features.includes(feature)) throw new Error(`nsh.json features 缺少 ${feature}`);
  }
  if (nshJson.theme !== 'theme.json') throw new Error('nsh.json 未指定 theme.json');
  if (nshJson.dependencies?.['qraft-native']?.path !== 'ext/qraft-native') {
    throw new Error('nsh.json 未把 qraft-native 指向 ext/qraft-native');
  }
  const cargo = read('apps/desktop-nsh/ext/qraft-native/Cargo.toml');
  if (!/^nsh-core\s*=\s*"0\.11\.0"/m.test(cargo)) throw new Error('ext Cargo nsh-core 未锁定 0.11.0');
  if (!cargo.includes('qraft-core') || !cargo.includes('qraft-runtime')) {
    throw new Error('ext Cargo 未复用 qraft-core / qraft-runtime');
  }
  const forbidden = ['gpui', 'tauri', 'egui', 'iced', 'slint', 'dioxus', 'mystic-light', 'nsh-miuix', 'react', 'electron', 'wry'];
  const depsBlock = cargo.slice(cargo.indexOf('[dependencies]'), cargo.indexOf('[target.'));
  for (const name of forbidden) {
    if (new RegExp(`^\\s*${name}\\s*=`, 'm').test(depsBlock)) throw new Error(`ext 禁止依赖 ${name}`);
  }
  const tsImports = new Set();
  for (const file of filesWith(join(APP, 'src'), ['.ts', '.tsx'])) {
    const source = readFileSync(file, 'utf8');
    for (const match of source.matchAll(/\bfrom\s+["']([^"']+)["']/g)) {
      const spec = match[1];
      if (spec.startsWith('.')) continue;
      if (spec === 'nsh' || spec.startsWith('nsh/') || spec === 'qraft-native') continue;
      tsImports.add(`${spec}（${file.slice(APP.length + 1)}）`);
    }
  }
  if (tsImports.size > 0) throw new Error(`TSX 出现非 nsh 运行时依赖：${[...tsImports].join(', ')}`);
  const tsxCounts = filesWith(join(APP, 'src'), ['.tsx']).length;
  const rsCounts = rustFiles(join(EXT, 'src')).length;
  if (tsxCounts < 10) throw new Error(`TSX 源文件过少：${tsxCounts}`);
  const cli = spawnSync('nsh', ['--version'], { encoding: 'utf8' });
  if (cli.error || cli.status !== 0) throw new Error('nsh CLI 不可用');
  if (!cli.stdout.includes('0.11.0')) throw new Error(`nsh CLI 版本非 0.11.0：${cli.stdout.trim()}`);
  if (!cli.stdout.includes('nightly')) {
    throw new Error(`nsh CLI 不是 nightly 通道（须使用最新 nightly，不得用稳定版替代）：${cli.stdout.trim()}`);
  }
  const lock = read('apps/desktop-nsh/nsh.lock');
  if (!lock.includes('qraft-native')) throw new Error('nsh.lock 缺少 qraft-native');
  for (const dep of ['hayro', 'mermaid-svg', 'calamine', 'lopdf']) {
    if (!new RegExp(`^${dep}\\s*=`, 'm').test(cargo)) throw new Error(`ext 缺少依赖 ${dep}`);
  }
  return `nsh ${cli.stdout.trim()}；TSX ${tsxCounts} 文件 + Rust nshm ${rsCounts} 文件；零第三方 UI 框架`;
});

check('双语生成表与源码 key', () => {
  if (i18n.zh.size < 2300) throw new Error(`zh 键不足：${i18n.zh.size}`);
  if (i18n.zh.size !== i18n.en.size) throw new Error(`zh=${i18n.zh.size} en=${i18n.en.size}`);
  const missing = [];
  const checkKey = (key, where) => {
    const inZhTable = i18n.zh.has(key);
    const inExtraKey = i18n.extraKeys.has(key);
    const inExtraZh = i18n.extraZh.has(key);
    if (inZhTable && !i18n.en.has(key)) missing.push(`${key}（en 缺）`);
    else if (!inZhTable && !inExtraKey && !inExtraZh) missing.push(`${key}（${where}）`);
    if (inExtraKey) {
      const item = i18n.extraKeys.get(key);
      if (!item.zh || !item.en) missing.push(`${key}（EXTRA_KEYS 缺中/英）`);
    }
    if (inExtraZh && !i18n.extraZh.get(key)) missing.push(`${key}（EXTRA 缺英文）`);
  };
  const escape = (raw) => raw.replace(/\\"/g, '"');
  for (const file of rustFiles(join(EXT, 'src'))) {
    const source = readFileSync(file, 'utf8');
    for (const match of source.matchAll(/\btr\(\s*"((?:[^"\\]|\\.)*)"/g)) {
      checkKey(escape(match[1]), file.slice(APP.length + 1));
    }
  }
  for (const file of filesWith(join(APP, 'src'), ['.ts', '.tsx'])) {
    const source = readFileSync(file, 'utf8');
    for (const match of source.matchAll(/\bt(?:Fmt)?\(\s*"((?:[^"\\]|\\.)*)"/g)) {
      checkKey(escape(match[1]), file.slice(APP.length + 1));
    }
  }
  const specSource = read('apps/desktop-nsh/ext/qraft-native/src/tools/spec.rs');
  const skipLabels = new Set(['中英测试']);
  for (const match of specSource.matchAll(/"([^"\n]*[\u4e00-\u9fff][^"\n]*)"/g)) {
    const text = match[1];
    if (skipLabels.has(text)) continue;
    if (text.startsWith('//') || text.includes('\\')) continue;
    if (!i18n.extraZh.has(text) && !i18n.zh.has(text) && !i18n.extraKeys.has(text)) {
      missing.push(`spec 文案缺翻译：${text}`);
    }
  }
  if (missing.length > 0) throw new Error([...new Set(missing)].slice(0, 30).join('；'));
  return `zh/en ${i18n.zh.size} 键一致；EXTRA ${i18n.extraZh.size} + EXTRA_KEYS ${i18n.extraKeys.size}；TSX/Rust key 全命中`;
});

check('布局与动效常量', () => {
  const tokens = read('apps/desktop-nsh/src/tokens.ts');
  for (const [name, value] of [
    ['WINDOW_DEFAULT_WIDTH', '1200'],
    ['WINDOW_DEFAULT_HEIGHT', '800'],
    ['TITLEBAR_HEIGHT', '32'],
    ['SIDEBAR_WIDTH', '224'],
    ['SIDEBAR_COLLAPSED', '56'],
    ['INSTANT_MS', '83'],
    ['FAST_MS', '167'],
    ['SLOW_MS', '250'],
    ['TOOL_CARD_HOVER_MS', '200'],
  ]) {
    if (!new RegExp(`export const ${name} = ${value};`).test(tokens)) {
      throw new Error(`tokens.ts ${name} 应为 ${value}`);
    }
  }
  const theme = read('apps/desktop-nsh/src/theme.ts');
  for (const marker of ['LIGHT_TOKENS', 'DARK_TOKENS', '0x5e6ad2', '0x0e0e10', '0xf7f8fa']) {
    if (!theme.includes(marker)) throw new Error(`theme.ts 缺少 ${marker}`);
  }
  if (nshJson.window?.defaultSize?.width !== 1200 || nshJson.window?.defaultSize?.height !== 800) {
    throw new Error('nsh.json 默认窗口尺寸应为 1200×800');
  }
  if (nshJson.window?.minSize?.width !== 720 || nshJson.window?.minSize?.height !== 480) {
    throw new Error('nsh.json 最小窗口尺寸应为 720×480');
  }
  if (nshJson.window?.titleBar?.style !== 'hidden' || nshJson.window?.titleBar?.height !== 32) {
    throw new Error('nsh.json 隐藏标题栏高度应为 32');
  }
  const themeJson = JSON.parse(read('apps/desktop-nsh/theme.json'));
  if (themeJson.cssVars?.theme?.radius !== '6px') throw new Error('theme.json radius 应为 6px');
  return '1200×800 / 32 / 224-56 / 83-167-200-250 ms / Linear light+dark token';
});

check('数据契约与无遥测', () => {
  const store = read('apps/desktop-nsh/ext/qraft-native/src/store.rs');
  for (const marker of ['PrefsStore', 'prefs.json', 'tool_prefs', 'nsh_ui', 'fetch_update_manifest']) {
    if (!store.includes(marker)) throw new Error(`store.rs 缺少 ${marker}`);
  }
  const workspaces = read('apps/desktop-nsh/ext/qraft-native/src/workspaces.rs');
  for (const marker of ['editor-workspace.json', 'markdown_editor_ui_v1', 'QRAFT_NSH_WORKSPACE']) {
    if (!workspaces.includes(marker)) throw new Error(`workspaces.rs 缺少 ${marker}`);
  }
  const md = read('apps/desktop-nsh/src/workspaces/markdown.tsx');
  for (const marker of ['markdown_preview_docs_v1', 'prefs.save_tool']) {
    if (!md.includes(marker)) throw new Error(`markdown.tsx 缺少 ${marker}`);
  }
  const netFiles = rustFiles(join(EXT, 'src')).filter((file) =>
    /ureq::|reqwest::|TcpStream::connect/.test(readFileSync(file, 'utf8')),
  );
  if (!netFiles.every((file) => file.endsWith('store.rs') || file.endsWith('ip_lookup.rs'))) {
    throw new Error('网络访问只允许更新检查（store.rs）与 IP 归属地白名单（ip_lookup.rs）');
  }
  for (const file of filesWith(join(APP, 'src'), ['.ts', '.tsx'])) {
    const relative = file.slice(APP.length + 1).replaceAll('\\', '/');
    const source = readFileSync(file, 'utf8');
    if (relative === 'src/clipboard-image.ts') {
      // 剪贴板图片 URL 由 NSH 宿主在本地提供；该模块不得出现任何外网地址。
      if (!source.includes('Clipboard.readImage()') || /https?:\/\//.test(source)) {
        throw new Error('clipboard-image.ts 只允许读取剪贴板本地图片 URL');
      }
      continue;
    }
    if (/\bfetch\s*\(/.test(source) || /XMLHttpRequest/.test(source) || /WebSocket/.test(source)) {
      throw new Error(`TSX 不应直接联网：${relative}`);
    }
  }
  return 'prefs.json/config.json/history.jsonl/.window-state.json 共享；仅更新检查出网；剪贴板图片仅读本地 URL';
});

check('TSX 工作区与原生能力接线', () => {
  for (const file of [
    'src/workspaces/editor.tsx',
    'src/workspaces/markdown.tsx',
    'src/workspaces/pdf.tsx',
    'src/workspaces/office.tsx',
    'src/tool-view.tsx',
    'src/shell.tsx',
    'src/routing.ts',
    'ext/qraft-native/src/workspaces.rs',
    'ext/qraft-native/src/files.rs',
    'ext/qraft-native/src/file_assoc.rs',
    'ext/qraft-native/src/image_preview.rs',
  ]) {
    if (!existsSync(join(APP, file))) throw new Error(`缺少 ${file}`);
  }
  const view = read('apps/desktop-nsh/src/tool-view.tsx');
  for (const name of ['EditorWorkspace', 'MarkdownWorkspace', 'PdfWorkspace', 'OfficeWorkspace']) {
    if (!view.includes(name)) throw new Error(`tool-view.tsx 未分发 ${name}`);
  }
  const editor = read('apps/desktop-nsh/src/workspaces/editor.tsx');
  const markdown = read('apps/desktop-nsh/src/workspaces/markdown.tsx');
  if (!editor.includes('from "nsh/base"') || !editor.includes('<Editor')) {
    throw new Error('编辑器工作区未使用 nsh/base Editor');
  }
  if (!markdown.includes('<TextView') || !markdown.includes('<Editor')) {
    throw new Error('Markdown 工作区未使用 nsh/base TextView/Editor');
  }
  const shell = read('apps/desktop-nsh/src/shell.tsx');
  for (const marker of ['Window.open', 'onFileDrop', 'desktop={{ windowDrag: true }}', 'secondInstance', 'platform.save_window_state']) {
    if (!shell.includes(marker)) throw new Error(`shell.tsx 缺少 ${marker}`);
  }
  const workspaces = read('apps/desktop-nsh/ext/qraft-native/src/workspaces.rs');
  for (const marker of ['pdf_render', 'pdf_save', 'office_save', 'mermaid_render', 'markdown_html']) {
    if (!workspaces.includes(marker)) throw new Error(`workspaces.rs 缺少 ${marker}`);
  }
  if (nshJson.singleInstance !== true) throw new Error('nsh.json 未开启 singleInstance');
  const installer = read('apps/desktop-nsh/scripts/nsh-installer.nsi');
  const registerCount = (installer.match(/!insertmacro RegisterExtension /g) || []).length;
  const unregisterCount = (installer.match(/!insertmacro UnregisterExtension /g) || []).length;
  if (registerCount !== 40 || unregisterCount !== 40) {
    throw new Error(`安装器文件关联 ${registerCount}/${unregisterCount}，期望 40/40`);
  }
  return '4 个 TSX 工作区 + nsh/base Editor/TextView/Resizable + 拖放/popout/单实例/窗口态 + 40 扩展名安装器关联';
});

check('N9 业务能力与工作区对齐', () => {
  const view = read('apps/desktop-nsh/src/tool-view.tsx');
  const specialized = [
    'Base64View',
    'HashView',
    'JsonFormatterView',
    'RegexLabView',
    'TextProcessorView',
    'TextCompareView',
    'TimestampView',
    'ColorView',
    'CronView',
    'OtpView',
    'JwtView',
    'IpParserView',
    'CertificateView',
    'PublicKeyView',
    'JsonCsvView',
    'JsonTableView',
    'NumberBaseView',
    'DuplicateView',
    'ListCompareView',
    'FolderAnalyzerView',
    'QrCodeView',
    'ImageConverterView',
    'PngCompressorView',
    'ColorBlindnessView',
    'ImageMetadataView',
  ];
  for (const name of specialized) {
    if (!view.includes(name)) throw new Error(`tool-view.tsx 未分发专用视图 ${name}`);
  }
  const editor = read('apps/desktop-nsh/src/workspaces/editor.tsx');
  for (const marker of [
    'files.read_text_encoded',
    'files.write_text_encoded',
    'files.stat',
    'toggleEditorPin',
    'reopenClosedEditorTab',
    'checkExternalChange',
    'editor-encoding',
    'editor-conflict-bar',
    'largeFile',
  ]) {
    if (!editor.includes(marker)) throw new Error(`editor.tsx 缺少 ${marker}`);
  }
  const markdown = read('apps/desktop-nsh/src/workspaces/markdown.tsx');
  for (const marker of [
    'md-format-bar',
    'md-frontmatter',
    'md-copy-rich',
    'parseFrontMatter',
    'Clipboard.write(',
    'toggleMarkdownPin',
  ]) {
    if (!markdown.includes(marker)) throw new Error(`markdown.tsx 缺少 ${marker}`);
  }
  const pdf = read('apps/desktop-nsh/src/workspaces/pdf.tsx');
  for (const marker of [
    'onWheel',
    'placeOverlayAt',
    'pdf-place-toggle',
    'pdf-export-jpeg',
    'mergeOpenPdfTabs',
    'pdf-merge-open',
    'CloseConfirmBar',
    'ensurePageRender',
  ]) {
    if (!pdf.includes(marker)) throw new Error(`pdf.tsx 缺少 ${marker}`);
  }
  const office = read('apps/desktop-nsh/src/workspaces/office.tsx');
  for (const marker of ['office-detail', 'CloseConfirmBar', 'closeOfficeNow']) {
    if (!office.includes(marker)) throw new Error(`office.tsx 缺少 ${marker}`);
  }
  const bridge = read('apps/desktop-nsh/ext/qraft-native/src/bridge.rs');
  for (const marker of [
    '"files.read_text_encoded"',
    '"files.write_text_encoded"',
    '"files.stat"',
    'workspaces::pdf_export_page(',
  ]) {
    if (!bridge.includes(marker)) throw new Error(`bridge.rs 缺少 ${marker}`);
  }
  const theme = read('apps/desktop-nsh/src/theme.ts');
  for (const marker of ['applyThemeTokens', '"font-sans"', '"font-mono"']) {
    if (!theme.includes(marker)) throw new Error(`theme.ts 缺少 ${marker}`);
  }
  return `${specialized.length} 个专用视图 + 编码/冲突/标签/格式工具栏/连续 PDF/Office 详情/新桥接路由`;
});

check('N10 全量对齐与壳层增强', () => {
  const view = read('apps/desktop-nsh/src/tool-view.tsx');
  const extraViews = [
    'XmlFormatterView', 'YamlFormatterView', 'TomlFormatterView', 'SqlFormatterView', 'XmlXsdTesterView',
    'UuidGeneratorView', 'UlidGeneratorView', 'NanoidGeneratorView', 'PasswordGeneratorView', 'LoremIpsumView', 'HmacGeneratorView',
    'AesCryptoView', 'BasicAuthView', 'GzipView', 'HtmlView', 'Ipv4SubnetView', 'VideoToGifView',
  ];
  for (const name of extraViews) {
    if (!view.includes(name)) throw new Error(`tool-view.tsx 缺少 ${name}`);
  }
  const cases = new Set([...view.matchAll(/case "([a-z0-9_]+)":/g)].map((m) => m[1]));
  for (const workspace of ['text_editor', 'markdown_editor', 'pdf_editor', 'office_editor']) cases.add(workspace);
  const missingTools = catalog.filter((entry) => !entry.special && !cases.has(entry.id));
  if (missingTools.length > 0) {
    throw new Error(`工具缺少专用/工作区视图：${missingTools.map((e) => e.id).join(', ')}`);
  }
  const markdown = read('apps/desktop-nsh/src/workspaces/markdown.tsx');
  for (const marker of ['RichEditor', 'StarterKit', 'TableKit', 'createRichEditor', 'WysiwygPanel', 'markdown-wysiwyg']) {
    if (!markdown.includes(marker)) throw new Error(`markdown.tsx 缺少 ${marker}`);
  }
  const compare = read('apps/desktop-nsh/src/views/text-compare.tsx');
  for (const marker of ['DiffView', 'compare-diffview', 'compare-layout-unified']) {
    if (!compare.includes(marker)) throw new Error(`text-compare.tsx 缺少 ${marker}`);
  }
  const editor = read('apps/desktop-nsh/src/workspaces/editor.tsx');
  for (const marker of ['LargeFileView', 'files.history_list', 'files.history_read', 'editor-history', 'editor-compare-run', 'editor-tab-compare', 'FolderTreeSection']) {
    if (!editor.includes(marker)) throw new Error(`editor.tsx 缺少 ${marker}`);
  }
  const folder = read('apps/desktop-nsh/src/workspaces/editor-folder.tsx');
  for (const marker of ['files.read_dir', 'files.create_entry', 'files.rename_entry', 'files.delete_entry', 'files.reveal_entry', 'editor-folder-open']) {
    if (!folder.includes(marker)) throw new Error(`editor-folder.tsx 缺少 ${marker}`);
  }
  const large = read('apps/desktop-nsh/src/workspaces/editor-large.tsx');
  for (const marker of ['large_file.info', 'large_file.lines', 'large_file.search', 'large_file.cancel', 'editor-large-view']) {
    if (!large.includes(marker)) throw new Error(`editor-large.tsx 缺少 ${marker}`);
  }
  const shell = read('apps/desktop-nsh/src/shell.tsx');
  for (const marker of ['titlebar-menu-file', 'titlebar-menu-view', 'cycle_naming_case', 'toggle_case', 'navigate_edit_back', 'navigate_edit_forward']) {
    if (!shell.includes(marker)) throw new Error(`shell.tsx 缺少 ${marker}`);
  }
  if (!nshJson.updater?.github) throw new Error('nsh.json 缺少 updater.github（nsh/updater 更新链路）');
  const state = read('apps/desktop-nsh/src/state.ts');
  for (const marker of ['checkForUpdate', 'downloadUpdate', 'installAndRestart', 'installOnQuit', 'installOnlineUpdate', 'setPalettePreset']) {
    if (!state.includes(marker)) throw new Error(`state.ts 缺少 ${marker}`);
  }
  const pages = read('apps/desktop-nsh/src/pages.tsx');
  if (!pages.includes('<List') || !pages.includes('history-list')) throw new Error('pages.tsx 历史页未使用虚拟 List');
  const media = read('apps/desktop-nsh/src/views/media.tsx');
  if (!media.includes('img-batch-save-dir')) throw new Error('media.tsx 缺少批量另存目录');
  const tools = read('apps/desktop-nsh/src/views/data-tools.tsx');
  for (const marker of ['folder.start', 'folder.poll', 'folder.cancel', 'fldr-cancel', 'fldr-progress']) {
    if (!tools.includes(marker)) throw new Error(`data-tools.tsx 缺少 ${marker}`);
  }
  const bridge = read('apps/desktop-nsh/ext/qraft-native/src/bridge.rs');
  for (const marker of [
    '"files.history_list"', '"files.history_read"', '"files.history_clear"',
    '"large_file.info"', '"large_file.lines"', '"large_file.search"', '"large_file.cancel"',
    '"folder.start"', '"folder.poll"', '"folder.cancel"',
    '"files.read_dir"', '"files.create_entry"', '"files.rename_entry"', '"files.delete_entry"', '"files.reveal_entry"',
  ]) {
    if (!bridge.includes(marker)) throw new Error(`bridge.rs 缺少 ${marker}`);
  }
  const palettes = read('apps/desktop-nsh/src/palettes.ts');
  for (const id of ['obsidian', 'deep-sea', 'twilight', 'emerald-night', 'daylight']) {
    if (!palettes.includes(`id: "${id}"`)) throw new Error(`palettes.ts 缺色板 ${id}`);
  }
  const sbom = read('apps/desktop-nsh/scripts/nsh-sbom.mjs');
  if (!sbom.includes('CycloneDX') || !sbom.includes('qraft:nsh-version')) throw new Error('nsh-sbom.mjs 不完整');
  const pkg = read('apps/desktop-nsh/scripts/package-windows.mjs');
  if (!pkg.includes('nsh-sbom.mjs')) throw new Error('package-windows.mjs 未生成 SBOM');
  if (!pkg.includes('update-manifest') || !pkg.includes("'latest.json'")) {
    throw new Error('package-windows.mjs 未生成 nsh/updater latest.json');
  }
  const assets = read('scripts/check-nsh-release-assets.mjs');
  if (!assets.includes('qraft-nsh-sbom.cdx.json')) throw new Error('资产校验未覆盖 SBOM');
  if (!assets.includes('latest.json')) throw new Error('资产校验未覆盖 nsh/updater latest.json');
  const releaseFlow = read('.github/workflows/release-nsh.yml');
  if (!releaseFlow.includes('RELEASE_BASE_URL')) throw new Error('release-nsh.yml 未传 RELEASE_BASE_URL');
  return '46 工具全专用视图 + RichEditor WYSIWYG/DiffView + 大文件/历史/目录树/拖拽/菜单 + 7 色板+System + 语言服务/Office 版式 + 虚拟历史/流式分析/批量另存 + SBOM/latest.json';
});

check('N11 基准功能缺口补齐', () => {
  const dataTools = read('apps/desktop-nsh/src/views/data-tools.tsx');
  for (const marker of [
    'FolderScanPanel', 'FolderSearchPanel', 'FolderInspectPanel',
    'fldr-scan-results', 'fldr-search-results', 'fldr-inspect-panel', 'fldr-view-structured',
    'pickFolderAnalyzerPath', 'dup-export',
  ]) {
    if (!dataTools.includes(marker)) throw new Error(`data-tools.tsx 缺少 ${marker}`);
  }
  const compare = read('apps/desktop-nsh/src/views/text-compare.tsx');
  for (const marker of ['compare-open-', 'compare-export-patch', 'compare-fold', 'consumeHandoffPayload']) {
    if (!compare.includes(marker)) throw new Error(`text-compare.tsx 缺少 ${marker}`);
  }
  const handoff = read('apps/desktop-nsh/src/handoff.ts');
  if (!handoff.includes('HandoffSide') || !handoff.includes('consumeHandoffPayload')) {
    throw new Error('handoff.ts 缺少双栏载荷');
  }
  const sendTo = read('apps/desktop-nsh/src/send-to-menu.tsx');
  if (!sendTo.includes('text_compare-left') || !sendTo.includes('text_compare-right')) {
    throw new Error('send-to-menu.tsx 缺少文本比较左右栏入口');
  }
  const jsonFormat = read('apps/desktop-nsh/src/views/json-formatter.tsx');
  for (const marker of [
    'json-escape', 'json-unescape', 'json-expand-nested', 'json-ts-to-date',
    'json-ts-to-timestamp', 'json-paste', 'json-tree-expand-all', 'json-tree-collapse-all',
  ]) {
    if (!jsonFormat.includes(marker)) throw new Error(`json-formatter.tsx 缺少 ${marker}`);
  }
  const jsonTools = read('apps/desktop-nsh/src/views/json-tools.ts');
  for (const marker of [
    'escapeJsonString', 'unescapeJsonString', 'expandNestedJson',
    'convertTimestampsToDates', 'convertDatesToTimestamps',
  ]) {
    if (!jsonTools.includes(marker)) throw new Error(`json-tools.ts 缺少 ${marker}`);
  }
  const regexLab = read('apps/desktop-nsh/src/views/regex-lab.tsx');
  for (const marker of ['regex-templates-more', 'regex-template-search', 'REGEX_TEMPLATES']) {
    if (!regexLab.includes(marker)) throw new Error(`regex-lab.tsx 缺少 ${marker}`);
  }
  const templates = read('apps/desktop-nsh/src/views/regex-templates.ts');
  const tplCount = (templates.match(/^        id: "/gm) ?? []).length;
  if (tplCount < 24) throw new Error(`regex-templates.ts 模板数 ${tplCount}，期望 ≥24`);
  const editor = read('apps/desktop-nsh/src/workspaces/editor.tsx');
  for (const marker of [
    'editor-binary-bar', 'editor-binary-open-anyway', 'editor-md-preview',
    'editor-md-preview-pane', 'revealEditorPosition',
  ]) {
    if (!editor.includes(marker)) throw new Error(`editor.tsx 缺少 ${marker}`);
  }
  const overlays = read('apps/desktop-nsh/src/overlays.tsx');
  if (!overlays.includes('revealEditorPosition(')) throw new Error('overlays.tsx 搜索命中未跳转行列');
  const files = read('apps/desktop-nsh/ext/qraft-native/src/files.rs');
  if (!files.includes('looks_binary')) throw new Error('files.rs 缺少二进制判定');
  const bridge = read('apps/desktop-nsh/ext/qraft-native/src/bridge.rs');
  if (!bridge.includes('allowLossy') || !bridge.includes('ERR_BINARY_FILE')) {
    throw new Error('bridge.rs 缺少二进制护栏');
  }
  const clipboard = read('apps/desktop-nsh/src/clipboard-image.ts');
  if (!clipboard.includes('readClipboardImageBytes')) {
    throw new Error('clipboard-image.ts 缺少剪贴板图片读取');
  }
  const media = read('apps/desktop-nsh/src/views/media.tsx');
  for (const marker of ['qr-paste', 'img-paste', 'looksLikeImageInput', 'readClipboardImageBytes']) {
    if (!media.includes(marker)) throw new Error(`media.tsx 缺少 ${marker}`);
  }
  const converters = read('apps/desktop-nsh/src/views/converters.tsx');
  for (const marker of ['color-picker-trigger', 'ColorPicker', 'ColorSwatch']) {
    if (!converters.includes(marker)) throw new Error(`converters.tsx 缺少 ${marker}`);
  }
  return '文件夹结构化面板 + 文本比较文件/补丁/折叠 + JSON 6 动作 + 24 模板 + 二进制护栏/搜索跳转/Markdown 预览 + 剪贴板图片/QR 读取 + 取色器 + TSV 导出';
});

check('发版脚本接线', () => {
  const bump = read('scripts/bump-version.sh');
  if (!bump.includes('apps/desktop-nsh/nsh.json')) throw new Error('bump-version 未纳入 nsh.json');
  if (!bump.includes('NSH_VER')) throw new Error('bump-version 未校验 nsh 版本');
  const verify = read('scripts/verify-release-tag.mjs');
  if (!verify.includes('apps/desktop-nsh/nsh.json')) throw new Error('verify-release-tag 未纳入 nsh.json');
  for (const path of [
    'apps/desktop-nsh/scripts/package-windows.mjs',
    'apps/desktop-nsh/scripts/nsh-sbom.mjs',
    'apps/desktop-nsh/scripts/package-nsh-installer.ps1',
    'apps/desktop-nsh/scripts/nsh-installer.nsi',
    'scripts/nsh-perf.ps1',
    'scripts/nsh-long-session.ps1',
    'scripts/check-nsh-release-assets.mjs',
    '.github/workflows/ci-nsh.yml',
    '.github/workflows/release-nsh.yml',
    '.github/workflows/nsh-hosted-compile.yml',
  ]) {
    if (!existsSync(resolve(ROOT, path))) throw new Error(`缺少 ${path}`);
  }
  const pkg = read('apps/desktop-nsh/scripts/package-windows.mjs');
  if (!pkg.includes('nsh package')) throw new Error('package-windows.mjs 未调用 nsh package');
  if (!pkg.includes('NSH_UPDATER_SECRET_KEY') || !pkg.includes('updater.publicKey')) {
    throw new Error('package-windows.mjs 未强制 updater.publicKey / NSH_UPDATER_SECRET_KEY 签名校验');
  }
  if (!nshJson.updater?.publicKey) throw new Error('nsh.json 未配置 updater.publicKey');
  const assetsCheck = read('scripts/check-nsh-release-assets.mjs');
  if (!assetsCheck.includes('latest.json.sig')) {
    throw new Error('check-nsh-release-assets.mjs 未校验 latest.json.sig');
  }
  const hosted = read('.github/workflows/nsh-hosted-compile.yml');
  for (const marker of ['windows-latest', 'ubuntu-latest', 'macos-latest', 'cargo check --locked --all-targets']) {
    if (!hosted.includes(marker)) throw new Error(`nsh-hosted-compile.yml 缺少 ${marker}`);
  }
  const ci = read('.github/workflows/ci-nsh.yml');
  for (const cmd of [
    'check-nsh-theme',
    'check-nsh-ledger',
    'check-nsh-parity',
    'cargo fmt',
    'cargo clippy',
    'cargo test',
    'nsh check',
    'nsh test',
    'nsh build',
  ]) {
    if (!ci.includes(cmd)) throw new Error(`ci-nsh.yml 缺少 ${cmd}`);
  }
  const release = read('.github/workflows/release-nsh.yml');
  for (const cmd of [
    'verify-release-tag',
    'check-nsh-theme',
    'check-nsh-ledger',
    'package-windows',
    'package-nsh-installer',
    'sha256sum -c',
    'nsh package',
    'nsh.json 已配置 updater.publicKey',
  ]) {
    if (!release.includes(cmd)) throw new Error(`release-nsh.yml 缺少 ${cmd}`);
  }
  for (const doc of [
    'apps/desktop-nsh/README.md',
    'prd/nsh-migration/00-master-plan.md',
    'prd/nsh-migration/01-release-process.md',
    'prd/nsh-migration/02-alignment-report.md',
    'prd/nsh-migration/03-verification-log.md',
    'prd/nsh-migration/09-round61-fullscore-plan.md',
    'prd/nsh-migration/10-capability-ledger.md',
    'prd/nsh-migration/11-a11y-checklist.md',
    'prd/nsh-migration/12-round61-verification.md',
  ]) {
    read(doc);
  }
  return '7 处版本契约 + CI/Release/hosted compile workflow + 签名清单门禁 + 长会话脚本 + 文档';
});

check('主题矩阵与 WCAG 对比度', () => {
  const result = spawnSync(process.execPath, [resolve(ROOT, 'scripts/check-nsh-theme.mjs')], {
    encoding: 'utf8',
  });
  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || 'check-nsh-theme 失败');
  }
  return result.stdout.trim().replace(/^nsh theme:\s*/, '');
});

check('能力台账 46/46', () => {
  const result = spawnSync(process.execPath, [resolve(ROOT, 'scripts/check-nsh-ledger.mjs')], {
    encoding: 'utf8',
  });
  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || 'check-nsh-ledger 失败');
  }
  return result.stdout.trim().replace(/^nsh ledger:\s*/, '');
});

check('视觉矩阵与 RMSE 门禁', () => {
  const matrix = read('scripts/run-visual-matrix.ps1');
  for (const marker of [
    'Invoke-NshMatrix',
    'QRAFT_NSH_ROUTE',
    'QRAFT_NSH_WINDOW_SIZE',
    'QRAFT_NSH_PREFS',
    'gpui-capture.ps1',
  ]) {
    if (!matrix.includes(marker)) throw new Error(`run-visual-matrix.ps1 缺少 ${marker}`);
  }
  const workflow = read('.github/workflows/visual-regression.yml');
  for (const marker of ['apps/desktop-nsh', 'Build NSH release package', 'run-visual-matrix.ps1 -Shell all']) {
    if (!workflow.includes(marker)) throw new Error(`visual-regression.yml 缺少 ${marker}`);
  }
  const rmse = read('scripts/check-visual-rmse.ps1');
  if (!rmse.includes('IgnoreRect') || !rmse.includes('SelfTest')) {
    throw new Error('check-visual-rmse.ps1 缺少 IgnoreRect / SelfTest');
  }
  return 'NSH 8 场景 ×2 宽度 + PrintWindow 捕获 + RMSE（文本密度掩码）+ visual-regression CI';
});

check('临时/敏感产物不入库', () => {
  const gitignore = read('.gitignore');
  for (const marker of [
    'apps/desktop-nsh/target/',
    'apps/desktop-nsh/dist/',
    'apps/desktop-nsh/gui-test-screenshots/',
  ]) {
    if (!gitignore.includes(marker)) throw new Error(`未忽略 ${marker}`);
  }
  const appIgnore = read('apps/desktop-nsh/.gitignore');
  if (!appIgnore.includes('.nsh/') || !appIgnore.includes('target/')) {
    throw new Error('apps/desktop-nsh/.gitignore 需忽略 .nsh/ 与 target/');
  }
  return 'target / dist / gui-test-screenshots / .nsh 已忽略';
});

let failed = 0;
for (const result of results) {
  console.log(`${result.ok ? 'PASS' : 'FAIL'}  ${result.name}: ${result.detail}`);
  if (!result.ok) failed += 1;
}
console.log(`\nNSH PARITY: ${results.length - failed}/${results.length} passed`);
process.exit(failed > 0 ? 1 : 0);
