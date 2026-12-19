#!/usr/bin/env node
/**
 * GPUI Windows 安装器与文件关联漂移校验。
 *
 * 真相源：`apps/desktop-tauri/src-tauri/tauri.conf.json` 的 bundle.fileAssociations
 * （Tauri 安装版的 26 组 / 40 个扩展名）。
 *
 * 校验：
 * - `apps/desktop-gpui/src/boot/file_assoc.rs` 的便携版手动注册清单与真相源一致；
 * - `scripts/gpui-installer.nsi` 的安装 / 卸载宏调用集合一致，且等于真相源；
 * - NSI 只写 HKCU、只登记 OpenWithProgids，不写默认关联或 HKLM；
 * - `scripts/package-gpui-installer.ps1` 支持显式 makensis、图标与架构命名；
 * - release.yml Windows job 安装 NSIS、构建 Setup.exe，校验和与体积预算覆盖安装器。
 *
 * 退出码非 0 即失败；`check-gpui-parity.mjs` 第 12 项复用本脚本。
 */
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

function read(path) {
  const absolute = resolve(root, path);
  if (!existsSync(absolute)) throw new Error(`缺少文件：${path}`);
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

const config = JSON.parse(read('apps/desktop-tauri/src-tauri/tauri.conf.json'));
const groups = config.bundle?.fileAssociations ?? [];
const expected = uniqueSorted(groups.flatMap((group) => group.ext ?? []));
if (expected.length !== 40) {
  throw new Error(`tauri.conf.json 文件关联应为 40 个扩展名，实际 ${expected.length}`);
}

const rust = read('apps/desktop-gpui/src/boot/file_assoc.rs');
const rustStart = rust.indexOf('const EXTENSIONS');
if (rustStart === -1) throw new Error('file_assoc.rs 缺少 EXTENSIONS');
const rustEnd = rust.indexOf('];', rustStart);
const rustExtensions = uniqueSorted(
  [...rust.slice(rustStart, rustEnd).matchAll(/"([^"]+)"/g)].map((match) => match[1]),
);
if (!equalSets(rustExtensions, expected)) {
  const missing = expected.filter((ext) => !rustExtensions.includes(ext));
  const extra = rustExtensions.filter((ext) => !expected.includes(ext));
  throw new Error(`file_assoc.rs 与 tauri.conf.json 漂移：缺失 ${missing.join(',')} 多余 ${extra.join(',')}`);
}

const nsi = read('scripts/gpui-installer.nsi');
const nsiCode = nsi
  .split(/\r?\n/)
  .filter((line) => !line.trimStart().startsWith(';'))
  .join('\n');
if (/\bHKLM\b/i.test(nsiCode)) throw new Error('gpui-installer.nsi 不得写 HKLM');

const installStart = nsi.indexOf('Section "Qraft GPUI"');
const installEnd = installStart === -1 ? -1 : nsi.indexOf('SectionEnd', installStart);
const uninstallStart = nsi.indexOf('Section "Uninstall"');
const uninstallEnd = uninstallStart === -1 ? -1 : nsi.indexOf('SectionEnd', uninstallStart);
if (installStart === -1 || installEnd === -1 || uninstallStart === -1 || uninstallEnd === -1) {
  throw new Error('gpui-installer.nsi 缺少安装 / 卸载 Section');
}

function macros(section, name) {
  return uniqueSorted(
    [...section.matchAll(new RegExp(`!insertmacro\\s+${name}\\s+([a-z0-9]+)`, 'g'))].map(
      (match) => match[1],
    ),
  );
}

const installed = macros(nsi.slice(installStart, installEnd), 'RegisterExtension');
const removed = macros(nsi.slice(uninstallStart, uninstallEnd), 'UnregisterExtension');
if (!equalSets(installed, expected)) {
  throw new Error(`NSI 安装扩展名与 tauri.conf.json 漂移（${installed.length} vs ${expected.length}）`);
}
if (!equalSets(removed, installed)) {
  throw new Error(`NSI 卸载扩展名与安装不对称（${removed.length} vs ${installed.length}）`);
}

for (const marker of [
  'OpenWithProgids',
  'Software\\Classes\\${APP_PROGID}\\DefaultIcon',
  'Software\\Classes\\Applications\\${APP_EXE_NAME}\\shell\\open\\command',
  'DeleteRegKey HKCU "Software\\Classes\\Applications\\${APP_EXE_NAME}"',
  'DeleteRegKey HKCU "Software\\Classes\\${APP_PROGID}"',
  'MUI_ICON',
  'UninstallIcon',
  'InstallLocation',
  'NoModify',
  'NoRepair',
]) {
  if (!nsi.includes(marker)) throw new Error(`gpui-installer.nsi 缺少：${marker}`);
}

if (!nsi.includes('WriteRegStr HKCU "Software\\Classes\\.${EXT}\\OpenWithProgids"')) {
  throw new Error('NSI 扩展名登记必须只写 OpenWithProgids');
}

const ps1 = read('scripts/package-gpui-installer.ps1');
for (const marker of [
  '[string]$Makensis',
  '[string]$Arch',
  '/DAPP_ICON=$Icon',
  'Qraft-GPUI-$Version-Windows-$Arch-Setup.exe',
  'Get-FileHash -Algorithm SHA256',
  'makensis not found',
]) {
  if (!ps1.includes(marker)) throw new Error(`package-gpui-installer.ps1 缺少：${marker}`);
}
if (!existsSync(resolve(root, 'apps/desktop-tauri/src-tauri/icons/icon.ico'))) {
  throw new Error('缺少安装器图标 apps/desktop-tauri/src-tauri/icons/icon.ico');
}

const workflow = read('.github/workflows/release.yml');
for (const marker of [
  'name: Install NSIS (Windows)',
  'choco install nsis',
  'name: Package GPUI Windows installer',
  'package-gpui-installer.ps1',
  '-Makensis $makensis',
  'extras/gpui/Qraft-GPUI-*-Setup.exe',
  '--installer',
]) {
  if (!workflow.includes(marker)) throw new Error(`release.yml 缺少安装器接线：${marker}`);
}
const checksumFiles = workflow.match(/files=\(([^)]*)\)/);
if (!checksumFiles || !checksumFiles[1].includes('Qraft-GPUI-*-Setup.exe')) {
  throw new Error('release.yml 校验和未覆盖 Setup.exe');
}

console.log(
  `安装器契约：${expected.length} 个扩展名一致，安装/卸载对称，Windows 流水线已接线 — OK`,
);
