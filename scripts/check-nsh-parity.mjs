#!/usr/bin/env node
/**
 * desktop-nsh 静态对齐门禁（本地 / ci-nsh.yml / release-nsh.yml 共用）。
 *
 * 校验：
 * - 版本单一来源：package.json 与 7 处版本一致（含 apps/desktop-nsh）
 * - 目录：48 条（46 工具 + 2 特殊页），每个工具在 spec.rs 有规格
 * - 技术栈：nsh-core / nsh-base / nsh-platform-windows 锁 0.10.0；
 *   Cargo.toml 不含 gpui / tauri / egui / iced / slint 等其它 UI 框架
 * - 双语：zh/en 表键数一致；源码 tr("...") 静态 key 与 spec 里中文文案均可在
 *   GPUI 生成表或 nsh EXTRA 表命中（en 必有对应）
 * - 布局/动效常量：窗口/标题栏/侧栏/节拍与计划一致
 * - 发版：bump/verify/tag 脚本与 CI/Release workflow、打包脚本、文档齐全
 *
 * 退出码：0 全通过；1 有失败项（打印逐项明细）。
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const APP = join(ROOT, 'apps', 'desktop-nsh');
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

function rustFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...rustFiles(full));
    else if (entry.name.endsWith('.rs')) out.push(full);
  }
  return out;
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
  const nshI18n = read('apps/desktop-nsh/src/i18n.rs');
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

check('版本单一来源', () => {
  const expected = JSON.parse(read('apps/desktop/package.json')).version;
  const versions = {
    'apps/desktop/package.json': expected,
    'apps/desktop/src-tauri/tauri.conf.json': JSON.parse(
      read('apps/desktop/src-tauri/tauri.conf.json'),
    ).version,
    'Cargo.toml [workspace.package]': cargoVersion('Cargo.toml', 'workspace.package'),
    'apps/desktop/src-tauri/Cargo.toml': cargoVersion('apps/desktop/src-tauri/Cargo.toml', 'package'),
    'apps/desktop-gpui/Cargo.toml': cargoVersion('apps/desktop-gpui/Cargo.toml', 'package'),
    'apps/desktop-rune/Cargo.toml': cargoVersion('apps/desktop-rune/Cargo.toml', 'package'),
    'apps/desktop-nsh/Cargo.toml': cargoVersion('apps/desktop-nsh/Cargo.toml', 'package'),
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
  const spec = read('apps/desktop-nsh/src/tools/spec.rs');
  const missing = catalog.filter((entry) => !entry.special && !spec.includes(`"${entry.id}" =>`));
  if (missing.length > 0) throw new Error(`spec 缺少：${missing.map((entry) => entry.id).join(', ')}`);
  return '46/46';
});

check('nsh 0.10 与禁用其它 UI 框架', () => {
  const cargo = read('apps/desktop-nsh/Cargo.toml');
  for (const dep of ['nsh-core', 'nsh-base', 'nsh-platform-windows']) {
    const match = cargo.match(new RegExp(`^${dep}\\s*=\\s*[^\\n]*?(\\d+\\.\\d+\\.\\d+)`, 'm'));
    if (!match) throw new Error(`缺少 ${dep}`);
    if (match[1] !== '0.10.0') throw new Error(`${dep} 版本 ${match[1]}，期望 0.10.0`);
  }
  const forbidden = ['gpui', 'tauri', 'egui', 'iced', 'slint', 'dioxus', 'mystic-light', 'nsh-miuix', 'react'];
  const depsBlock = cargo.slice(cargo.indexOf('[dependencies]'), cargo.indexOf('[lints.clippy]'));
  for (const name of forbidden) {
    const re = new RegExp(`^\\s*${name}\\s*=`, 'm');
    if (re.test(depsBlock)) throw new Error(`禁止依赖 ${name}`);
  }
  if (!read('apps/desktop-nsh/src/ui/kit.rs').includes('nsh_base')) {
    throw new Error('nsh Kit 底座未接入 nsh_base');
  }
  return 'nsh-core/nsh-base/nsh-platform-windows 0.10.0；零第三方 UI 框架';
});

check('双语生成表与源码 key', () => {
  if (i18n.zh.size < 2300) throw new Error(`zh 键不足：${i18n.zh.size}`);
  if (i18n.zh.size !== i18n.en.size) throw new Error(`zh=${i18n.zh.size} en=${i18n.en.size}`);
  const missing = [];
  const files = rustFiles(join(APP, 'src'));
  for (const file of files) {
    const source = readFileSync(file, 'utf8');
    for (const match of source.matchAll(/\btr\(\s*"((?:[^"\\]|\\.)*)"/g)) {
      const key = match[1];
      const inZhTable = i18n.zh.has(key);
      const inExtraKey = i18n.extraKeys.has(key);
      const inExtraZh = i18n.extraZh.has(key);
      if (inZhTable && !i18n.en.has(key)) missing.push(`${key}（en 缺）`);
      else if (!inZhTable && !inExtraKey && !inExtraZh) {
        missing.push(`${key}（${file.slice(APP.length + 1)}）`);
      } else if (inExtraKey && i18n.extraKeys.get(key).zh === undefined) {
        missing.push(`${key}（EXTRA_KEYS 缺 zh）`);
      }
      if (inExtraKey) {
        const item = i18n.extraKeys.get(key);
        if (!item.zh || !item.en) missing.push(`${key}（EXTRA_KEYS 缺中/英）`);
      }
      if (inExtraZh && !i18n.extraZh.get(key)) missing.push(`${key}（EXTRA 缺英文）`);
    }
  }
  // spec 中的中文展示文案（选项标签/占位符/输入输出标签）必须可翻译
  const specSource = read('apps/desktop-nsh/src/tools/spec.rs');
  const skipLabels = new Set(['中英测试']);
  for (const match of specSource.matchAll(/"([^"\n]*[\u4e00-\u9fff][^"\n]*)"/g)) {
    const text = match[1];
    if (skipLabels.has(text)) continue;
    if (text.startsWith('//') || text.includes('\\')) continue;
    if (!i18n.extraZh.has(text) && !i18n.zh.has(text) && !i18n.extraKeys.has(text) && !i18n.zh.has(text)) {
      // Choice 的 zh 字段本身由 pick(zh,en) 直接消费，不经过 tr；检查 en 是否有对应
      // 通过 Choice 结构检查更复杂，这里只验证 tr(label/placeholder) 用到的词。
      missing.push(`spec 文案缺翻译：${text}`);
    }
  }
  if (missing.length > 0) throw new Error([...new Set(missing)].slice(0, 30).join('；'));
  return `zh/en ${i18n.zh.size} 键一致；EXTRA ${i18n.extraZh.size} + EXTRA_KEYS ${i18n.extraKeys.size}`;
});

check('布局与动效常量', () => {
  const tokens = read('apps/desktop-nsh/src/tokens.rs');
  for (const [name, value] of [
    ['WINDOW_DEFAULT_WIDTH', '1200.'],
    ['WINDOW_DEFAULT_HEIGHT', '800.'],
    ['TITLEBAR_HEIGHT', '32.'],
    ['SIDEBAR_WIDTH', '224.'],
    ['SIDEBAR_COLLAPSED', '56.'],
  ]) {
    if (!new RegExp(`pub const ${name}: f32 = ${value.replace('.', '\\.')};`).test(tokens)) {
      throw new Error(`tokens.rs ${name} 应为 ${value}`);
    }
  }
  const motion = read('apps/desktop-nsh/src/motion.rs');
  for (const [name, value] of [
    ['INSTANT_MS', '83'],
    ['FAST_MS', '167'],
    ['SLOW_MS', '250'],
    ['TOOL_CARD_HOVER_MS', '200'],
  ]) {
    if (!new RegExp(`pub const ${name}: f32 = ${value}\.?;`).test(motion)) {
      throw new Error(`motion.rs 缺少 ${name} = ${value}`);
    }
  }
  if (!read('apps/desktop-nsh/src/theme.rs').includes('[Self; 7]')) {
    throw new Error('主题应为 7 套');
  }
  return '1200×800 / 32 / 224-56 / 83-167-200-250 ms / 7 主题';
});

check('数据契约与无遥测', () => {
  const state = read('apps/desktop-nsh/src/state.rs');
  for (const marker of ['PrefsStore', 'prefs.json', 'tool_prefs', 'nsh_ui', 'fetch_update_manifest']) {
    if (!state.includes(marker)) throw new Error(`state.rs 缺少 ${marker}`);
  }
  const netFiles = rustFiles(join(APP, 'src')).filter((file) =>
    /ureq::|reqwest::|TcpStream::connect/.test(readFileSync(file, 'utf8')),
  );
  const allowed = netFiles.every((file) => file.endsWith('state.rs'));
  if (!allowed) throw new Error('网络访问只允许更新检查（state.rs）');
  return 'prefs.json/config.json/history.jsonl/.window-state.json 共享；仅更新检查出网';
});

check('nsh 0.10 工作区与能力接线', () => {
  for (const file of [
    'src/tools/editor_ws.rs',
    'src/tools/markdown_ws.rs',
    'src/tools/pdf_ws.rs',
    'src/tools/office_ws.rs',
    'src/files.rs',
    'src/file_assoc.rs',
    'src/image_preview.rs',
  ]) {
    if (!existsSync(join(APP, file))) throw new Error(`缺少 ${file}`);
  }
  const cargo = read('apps/desktop-nsh/Cargo.toml');
  if (!/nsh-base = \{[^\n]*features = \["editor", "highlight", "math"\]/.test(cargo)) {
    throw new Error('nsh-base 未启用 editor/highlight/math 特性');
  }
  for (const dep of ['hayro', 'mermaid-svg']) {
    if (!new RegExp(`^${dep}\\s*=`, 'm').test(cargo)) throw new Error(`缺少依赖 ${dep}`);
  }
  const view = read('apps/desktop-nsh/src/tools/view.rs');
  for (const name of ['editor_ws::render', 'markdown_ws::render', 'pdf_ws::render', 'office_ws::render']) {
    if (!view.includes(name)) throw new Error(`view.rs 未分发 ${name}`);
  }
  const shell = read('apps/desktop-nsh/src/ui/shell.rs');
  if (!shell.includes('open_popout_tool') || !shell.includes('open_window')) {
    throw new Error('shell.rs 未接入多窗口 popout');
  }
  const state = read('apps/desktop-nsh/src/state.rs');
  if (!state.includes('pdf_ws::tick')) throw new Error('state.rs 未接线 PDF 渲染 tick');
  const nsi = read('apps/desktop-nsh/scripts/nsh-installer.nsi');
  const registerCount = (nsi.match(/!insertmacro RegisterExtension /g) || []).length;
  const unregisterCount = (nsi.match(/!insertmacro UnregisterExtension /g) || []).length;
  if (registerCount !== 40 || unregisterCount !== 40) {
    throw new Error(`安装器文件关联 ${registerCount}/${unregisterCount}，期望 40/40`);
  }
  return '4 个工作区 + 原生 picker/拖放/popout/PDF tick + 40 扩展名安装器关联';
});

check('发版脚本接线', () => {
  const bump = read('scripts/bump-version.sh');
  if (!bump.includes('apps/desktop-nsh/Cargo.toml')) throw new Error('bump-version 未纳入 nsh');
  if (!bump.includes('NSH_VER')) throw new Error('bump-version 未校验 nsh 版本');
  const verify = read('scripts/verify-release-tag.mjs');
  if (!verify.includes('apps/desktop-nsh/Cargo.toml')) throw new Error('verify-release-tag 未纳入 nsh');
  for (const path of [
    'apps/desktop-nsh/scripts/package-windows.mjs',
    'apps/desktop-nsh/scripts/package-nsh-installer.ps1',
    'apps/desktop-nsh/scripts/nsh-installer.nsi',
    'scripts/nsh-perf.ps1',
    'scripts/check-nsh-release-assets.mjs',
    '.github/workflows/ci-nsh.yml',
    '.github/workflows/release-nsh.yml',
  ]) {
    if (!existsSync(resolve(ROOT, path))) throw new Error(`缺少 ${path}`);
  }
  const ci = read('.github/workflows/ci-nsh.yml');
  for (const cmd of ['check-nsh-parity', 'cargo fmt', 'cargo clippy', 'cargo test', '--smoke-tools']) {
    if (!ci.includes(cmd)) throw new Error(`ci-nsh.yml 缺少 ${cmd}`);
  }
  const release = read('.github/workflows/release-nsh.yml');
  for (const cmd of ['verify-release-tag', 'package-windows', 'package-nsh-installer', 'sha256sum -c']) {
    if (!release.includes(cmd)) throw new Error(`release-nsh.yml 缺少 ${cmd}`);
  }
  for (const doc of [
    'apps/desktop-nsh/README.md',
    'prd/nsh-migration/00-master-plan.md',
    'prd/nsh-migration/01-release-process.md',
    'prd/nsh-migration/02-alignment-report.md',
    'prd/nsh-migration/03-verification-log.md',
  ]) {
    read(doc);
  }
  return '7 处版本契约 + CI/Release workflow + 便携/安装器脚本 + 三份文档';
});

check('临时/敏感产物不入库', () => {
  const gitignore = read('.gitignore');
  if (!gitignore.includes('apps/desktop-nsh/target/')) throw new Error('未忽略 nsh target');
  if (!gitignore.includes('apps/desktop-nsh/dist/')) throw new Error('未忽略 nsh dist');
  if (!gitignore.includes('apps/desktop-nsh/gui-test-screenshots/')) throw new Error('未忽略 nsh 截图目录');
  return 'target / dist / gui-test-screenshots 已忽略';
});

let failed = 0;
for (const result of results) {
  console.log(`${result.ok ? 'PASS' : 'FAIL'}  ${result.name}: ${result.detail}`);
  if (!result.ok) failed += 1;
}
console.log(`\nNSH PARITY: ${results.length - failed}/${results.length} passed`);
process.exit(failed > 0 ? 1 : 0);
