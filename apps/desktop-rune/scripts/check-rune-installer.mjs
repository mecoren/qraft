#!/usr/bin/env node
/**
 * Rune Windows 安装器与文件关联漂移校验。
 *
 * 真相源：`apps/desktop-tauri/src-tauri/tauri.conf.json` 的 bundle.fileAssociations
 * （Tauri 安装版的 26 组 / 40 个扩展名）。
 *
 * 校验：
 * - `apps/desktop-rune/src/file_assoc.rs` 的便携版扩展名清单与真相源一致；
 * - `apps/desktop-rune/scripts/installer.nsi` 的安装 / 卸载宏调用集合一致，
 *   且 ProgID / exe 名与 Rust 常量一致；
 * - NSI 只写 HKCU、只登记 OpenWithProgids，不写默认关联或 HKLM；
 * - `package-installer.ps1` 支持显式 makensis、DryRun、版本校验与 .sha256；
 * - `release.mjs` 与 `rune-compile.yml` 的 tag 作业接入安装器构建与体积预算。
 *
 * 退出码非 0 即失败；`check-rune-parity.mjs --release` 复用本脚本。
 */
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const root = resolve(app, '../..');

function read(absolute) {
  if (!existsSync(absolute)) throw new Error(`缺少文件：${absolute}`);
  return readFileSync(absolute, 'utf8');
}

function uniqueSorted(values) {
  return [...new Set(values)].sort();
}

function equalSets(actual, expected) {
  return (
    actual.length === expected.length && actual.every((value, index) => value === expected[index])
  );
}

function describeDrift(actual, expected) {
  const missing = expected.filter((ext) => !actual.includes(ext));
  const extra = actual.filter((ext) => !expected.includes(ext));
  return `缺失 ${missing.join(',') || '-'} 多余 ${extra.join(',') || '-'}`;
}

const config = JSON.parse(read(resolve(root, 'apps/desktop-tauri/src-tauri/tauri.conf.json')));
const groups = config.bundle?.fileAssociations ?? [];
const expected = uniqueSorted(groups.flatMap((group) => group.ext ?? []));
if (expected.length !== 40) {
  throw new Error(`tauri.conf.json 文件关联应为 40 个扩展名，实际 ${expected.length}`);
}

const rust = read(resolve(app, 'src/file_assoc.rs'));
const rustStart = rust.indexOf('const EXTENSIONS');
if (rustStart === -1) throw new Error('file_assoc.rs 缺少 EXTENSIONS');
const rustEnd = rust.indexOf('];', rustStart);
const rustExtensions = uniqueSorted(
  [...rust.slice(rustStart, rustEnd).matchAll(/"([^"]+)"/g)].map((match) => match[1]),
);
if (!equalSets(rustExtensions, expected)) {
  throw new Error(
    `file_assoc.rs 与 tauri.conf.json 漂移：${describeDrift(rustExtensions, expected)}`,
  );
}

const progId = /const PROG_ID: &str = "([^"]+)";/.exec(rust)?.[1] ?? '';
const appExe = /const APP_EXE: &str = "([^"]+)";/.exec(rust)?.[1] ?? '';
if (!progId) throw new Error('file_assoc.rs 缺少 PROG_ID');
if (!appExe) throw new Error('file_assoc.rs 缺少 APP_EXE');

const nsi = read(resolve(app, 'scripts/installer.nsi'));
const nsiCode = nsi
  .split(/\r?\n/)
  .filter((line) => !line.trimStart().startsWith(';'))
  .join('\n');
if (/\bHKLM\b/i.test(nsiCode)) throw new Error('installer.nsi 不得写 HKLM');
if (!/RequestExecutionLevel user/.test(nsiCode)) {
  throw new Error('installer.nsi 必须以当前用户权限运行（RequestExecutionLevel user）');
}
const nsiProgId = /!define APP_PROGID "([^"]+)"/.exec(nsiCode)?.[1] ?? '';
const nsiExe = /!define APP_EXE_NAME "([^"]+)"/.exec(nsiCode)?.[1] ?? '';
if (nsiProgId !== progId) {
  throw new Error(
    `installer.nsi ProgID ${nsiProgId || '<缺失>'} 与 file_assoc.rs ${progId} 不一致`,
  );
}
if (nsiExe !== appExe) {
  throw new Error(`installer.nsi exe ${nsiExe || '<缺失>'} 与 file_assoc.rs ${appExe} 不一致`);
}

const installStart = nsi.indexOf('Section "Qraft Rune"');
const installEnd = installStart === -1 ? -1 : nsi.indexOf('SectionEnd', installStart);
const uninstallStart = nsi.indexOf('Section "Uninstall"');
const uninstallEnd = uninstallStart === -1 ? -1 : nsi.indexOf('SectionEnd', uninstallStart);
if (installStart === -1 || installEnd === -1 || uninstallStart === -1 || uninstallEnd === -1) {
  throw new Error('installer.nsi 缺少安装 / 卸载 Section');
}

function macros(section, name) {
  return uniqueSorted(
    [...section.matchAll(new RegExp(`!insertmacro\\s+${name}\\s+([a-z0-9]+)`, 'g'))].map(
      (match) => match[1],
    ),
  );
}

const registered = macros(nsi.slice(installStart, installEnd), 'RegisterExtension');
if (!equalSets(registered, expected)) {
  throw new Error(`installer.nsi 安装宏与真相源漂移：${describeDrift(registered, expected)}`);
}
const unregistered = macros(nsi.slice(uninstallStart, uninstallEnd), 'UnregisterExtension');
if (!equalSets(unregistered, expected)) {
  throw new Error(`installer.nsi 卸载宏与真相源漂移：${describeDrift(unregistered, expected)}`);
}

// 只能写 OpenWithProgids；不允许直接改 `Software\Classes\.ext` 默认值。
const direct = [...nsiCode.matchAll(/WriteRegStr\s+HKCU\s+"Software\\Classes\\\.\$\{EXT\}"\s*/g)];
if (direct.length > 0) {
  throw new Error('installer.nsi 不得直接写 Software\\Classes\\.ext 默认关联');
}
if (!/Software\\Classes\\\.\$\{EXT\}\\OpenWithProgids/.test(nsiCode)) {
  throw new Error('installer.nsi 缺少 OpenWithProgids 注册');
}

const ps1 = read(resolve(app, 'scripts/package-installer.ps1'));
for (const anchor of [
  '[string]$Makensis',
  '[switch]$DryRun',
  'FileVersion',
  '-Rune-Setup.exe',
  '.sha256',
  'Get-FileHash',
]) {
  if (!ps1.includes(anchor)) {
    throw new Error(`package-installer.ps1 缺少接线：${anchor}`);
  }
}

const release = read(resolve(app, 'scripts/release.mjs'));
for (const anchor of ['package-installer.ps1', 'Rune-Setup.exe', 'installerMb']) {
  if (!release.includes(anchor)) {
    throw new Error(`release.mjs 缺少安装器接线：${anchor}`);
  }
}

const workflow = read(resolve(root, '.github/workflows/rune-compile.yml'));
for (const anchor of ['package-installer.ps1', 'Rune-Setup.exe', 'upload-release.mjs']) {
  if (!workflow.includes(anchor)) {
    throw new Error(`rune-compile.yml 缺少安装器接线：${anchor}`);
  }
}

console.log(
  `check-rune-installer: OK（扩展名 ${expected.length}，ProgID ${progId}，exe ${appExe}）`,
);
