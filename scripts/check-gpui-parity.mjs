#!/usr/bin/env node
/**
 * Qraft 双壳（Tauri ↔ GPUI）对齐度校验。
 *
 * 聚合以下可自动验证的契约，任一失败即退出码 1：
 * - 版本单一来源：`apps/desktop-tauri/package.json` 与三处 Cargo.toml / tauri.conf.json 一致
 * - 工具注册表：目录条目与 GPUI `tool_views!` 数量/ID 一致（复用 check-gpui-tools）
 * - 生成物：theme / i18n / catalog 与源一致（复用 gen-*-gpui-* --check）
 * - 台账：`01-ui-parity-inventory.md` 覆盖全部工具且 ID 唯一（复用 check-gpui-ledger）
 * - CI：Windows / Linux / macOS 三个 GPUI job 都跑 fmt / clippy / test
 * - 发版标签：tag ↔ 6 处版本来源 ↔ 双更新日志（复用 verify-release-tag --skip-git）
 * - 发版流水线：release.yml 的 GPUI 六平台构建、打包命令、publish-extras 与校验和
 * - Windows 安装器：NSI / 便携注册 / tauri.conf 的 40 个扩展名一致，流水线与预算已接线
 * - 交互动效：工具卡 200ms 悬停过渡、阴影端点与壳层按需刷新 Content
 * - 侧栏键盘/菜单提示：方向键导航、搜索框 Down、菜单快捷键提示、菜单期间 Tooltip 抑制
 * - 文档口径：便携版说明的工具数与注册表一致
 *
 * 输出即对标检查报告；CI 与本地门禁共用。
 */
import { readFileSync, existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const results = [];

function read(path) {
  const absolute = resolve(root, path);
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

function runNode(script, args = []) {
  const result = spawnSync(process.execPath, [resolve(root, 'scripts', script), ...args], {
    cwd: root,
    encoding: 'utf8',
  });
  if (result.status !== 0) {
    const output = `${result.stdout ?? ''}${result.stderr ?? ''}`.trim();
    throw new Error(output || `${script} 退出码 ${result.status}`);
  }
  return (result.stdout ?? '').trim();
}

/** 从 Cargo.toml 取 `[workspace.package]` 或 `[package]` 的 version。 */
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

check('版本单一来源', () => {
  const expected = JSON.parse(read('apps/desktop-tauri/package.json')).version;
  const versions = {
    'package.json': expected,
    'tauri.conf.json': JSON.parse(read('apps/desktop-tauri/src-tauri/tauri.conf.json')).version,
    'Cargo.toml [workspace.package]': cargoVersion('Cargo.toml', 'workspace.package'),
    'src-tauri/Cargo.toml': cargoVersion('apps/desktop-tauri/src-tauri/Cargo.toml', 'package'),
    'desktop-gpui/Cargo.toml': cargoVersion('apps/desktop-gpui/Cargo.toml', 'package'),
    'desktop-rune/Cargo.toml': cargoVersion('apps/desktop-rune/Cargo.toml', 'package'),
  };
  const mismatched = Object.entries(versions).filter(([, version]) => version !== expected);
  if (mismatched.length > 0) {
    throw new Error(
      mismatched.map(([path, version]) => `${path}=${version}`).join(' / ') + `，期望 ${expected}`,
    );
  }
  return `${expected}（6 处一致）`;
});

let toolCount = 0;

check('工具注册表', () => {
  const output = runNode('check-gpui-tools.mjs');
  const match = output.match(/(\d+) registered, (\d+) expected/);
  if (!match) throw new Error(`无法解析输出：${output}`);
  toolCount = Number(match[1]);
  return output;
});

check('生成物 theme/i18n/catalog/about/search/regex', () => {
  for (const script of [
    'gen-gpui-theme.mjs',
    'gen-gpui-i18n.mjs',
    'gen-gpui-catalog.mjs',
    'gen-gpui-about.mjs',
    'gen-gpui-search.mjs',
    'gen-gpui-regex-data.mjs',
  ]) {
    runNode(script, ['--check']);
  }
  return 'theme / i18n / catalog / about / search / regex 与源一致';
});

check('能力台账', () => {
  const output = runNode('check-gpui-ledger.mjs');
  const coverage = output.match(/覆盖工具：(\d+\/\d+)/);
  if (!coverage) throw new Error(`无法解析输出：${output}`);
  if (coverage[1].split('/')[0] !== coverage[1].split('/')[1]) {
    throw new Error(`工具覆盖不完整：${coverage[1]}`);
  }
  return `台账 ${coverage[1]}，ID 唯一`;
});

check('双语缺失扫描', () => {
  const output = runNode('check-gpui-i18n.mjs');
  const summary = output.split(/\r?\n/)[0] ?? output;
  if (!summary.includes('通过')) throw new Error(`双语扫描失败：${output}`);
  return summary;
});

check('能力级台账', () => runNode('check-gpui-capability-ledger.mjs'));

check('CI 三平台 GPUI', () => {
  const workflow = read('.github/workflows/ci.yml');
  for (const job of ['gpui-windows:', 'gpui-linux:', 'gpui-macos:']) {
    const start = workflow.indexOf(`  ${job}`);
    if (start === -1) throw new Error(`缺少 job ${job}`);
    // 下一个顶格 job 键（恰好两个空格 + 名称 + 冒号），步骤行缩进更深不会误伤。
    const rest = workflow.slice(start + job.length + 2);
    const end = rest.search(/\n {2}[a-z][\w-]*:/);
    const block = rest.slice(0, end === -1 ? undefined : end);
    for (const step of ['cargo fmt --check', 'cargo clippy', 'cargo test --locked']) {
      if (!block.includes(step)) throw new Error(`${job} 缺少 ${step}`);
    }
  }
  return 'Windows / Linux / macOS 均跑 fmt + clippy + test';
});

check('发版标签契约', () => {
  const version = JSON.parse(read('apps/desktop-tauri/package.json')).version;
  return runNode('verify-release-tag.mjs', [`v${version}`, '--skip-git']);
});

check('发版流水线 GPUI', () => {
  const workflow = read('.github/workflows/release.yml');

  if (!workflow.includes('verify-release-tag.mjs')) {
    throw new Error('release.yml 缺少发版 tag 校验');
  }

  const start = workflow.indexOf('  gpui:');
  if (start === -1) throw new Error('release.yml 缺少 gpui job');
  const rest = workflow.slice(start + '  gpui:'.length);
  const end = rest.search(/\n {2}[a-z][\w-]*:/);
  const block = rest.slice(0, end === -1 ? undefined : end);

  const targets = [
    ['windows', 'x86_64-pc-windows-msvc'],
    ['windows', 'aarch64-pc-windows-msvc'],
    ['linux', 'x86_64-unknown-linux-gnu'],
    ['linux', 'aarch64-unknown-linux-gnu'],
    ['macos', 'aarch64-apple-darwin'],
    ['macos', 'x86_64-apple-darwin'],
  ];
  for (const [platform, target] of targets) {
    if (!block.includes(`platform: ${platform}`) || !block.includes(`rust-target: ${target}`)) {
      throw new Error(`gpui 矩阵缺少 ${platform} / ${target}`);
    }
  }

  for (const marker of [
    'cargo build --release --locked',
    'package-gpui-portable.mjs --release',
    'name: qraft-gpui-${{ matrix.platform }}-${{ matrix.arch }}',
    'pattern: qraft-{portable,sbom,gpui}-*',
    'Qraft-GPUI-$VER-SHA256SUMS.txt',
  ]) {
    if (!workflow.includes(marker)) throw new Error(`release.yml 缺少：${marker}`);
  }

  return 'tag 校验 + 6 平台矩阵 + 便携打包 + 发布资产 + SHA256SUMS';
});

check('Windows 安装器契约', () => runNode('check-gpui-installer.mjs'));

check('发布物料与灰度契约', () => {
  const release = read('.github/workflows/release.yml');
  const ci = read('.github/workflows/ci.yml');
  const process = read('prd/gpui-migration/05-release-process.md');
  const checker = read('scripts/check-gpui-release-assets.mjs');

  for (const marker of [
    'Generate GPUI SBOM',
    'cargo-cyclonedx',
    'qraft-gpui-sbom-',
    'check-gpui-release-assets.mjs',
  ]) {
    if (!release.includes(marker)) throw new Error(`release.yml 缺少：${marker}`);
  }
  if (!release.includes('extras/qraft-gpui-sbom-*.cdx.json')) {
    throw new Error('release.yml 校验和未覆盖 GPUI SBOM');
  }
  if (!ci.includes('gen-gpui-about.mjs --check')) {
    throw new Error('ci.yml 缺少 GPUI About 生成物检查');
  }
  if (!checker.includes('createHash') || !checker.includes('SHA256SUMS')) {
    throw new Error('check-gpui-release-assets.mjs 缺少哈希重算');
  }
  for (const anchor of ['rc', 'Pre-release', 'soak', '回滚', 'SHA256SUMS']) {
    if (!process.includes(anchor)) throw new Error(`05-release-process.md 缺少：${anchor}`);
  }
  return 'SBOM + 校验和重算 + About 门禁 + 灰度/回滚文档';
});

check('便携版文档口径', () => {
  const readme = read('prd/gpui-migration/PORTABLE-README.md');
  if (toolCount === 0) throw new Error('工具数未知');
  if (!readme.includes(`${toolCount} 个工具`)) {
    throw new Error(`文档未写「${toolCount} 个工具」`);
  }
  if (!readme.includes('Qraft-GPUI-<ver>-SHA256SUMS.txt')) {
    throw new Error('文档未写发布资产校验和');
  }
  if (!readme.includes('Setup.exe')) {
    throw new Error('文档未写 Windows 安装器资产');
  }
  return `${toolCount} 个工具 + 发布资产命名（含安装器）`;
});

check('交互动效契约', () => {
  const motion = read('apps/desktop-gpui/src/ui/motion.rs');
  const theme = read('apps/desktop-gpui/src/theme/mod.rs');
  const card = read('apps/desktop-gpui/src/ui/tool_card.rs');
  const shell = read('apps/desktop-gpui/src/ui/shell.rs');

  for (const marker of [
    'pub const HOVER: Duration = Duration::from_millis(200)',
    'pub fn ease_standard(',
    'pub struct HoverTransition',
  ]) {
    if (!motion.includes(marker)) throw new Error(`motion.rs 缺少：${marker}`);
  }

  for (const marker of ['fn card_shadow_at(', 'pub fn mix_color(']) {
    if (!theme.includes(marker)) throw new Error(`theme 缺少：${marker}`);
  }

  for (const marker of [
    'set_hovered_card(id, entry.icon, *hovered, cx)',
    'hover_bg = theme.accent',
    'hover(move |style| style.bg(hover_bg))',
  ]) {
    if (!card.includes(marker)) throw new Error(`tool_card.rs 缺少：${marker}`);
  }

  for (const marker of [
    'pub(crate) fn card_hover_value(',
    'pub(crate) fn set_hovered_card(',
    'fn spawn_card_hover_frames(',
  ]) {
    if (!shell.includes(marker)) throw new Error(`shell.rs 缺少：${marker}`);
  }

  return '工具行 hover 5% 填充 + 扁平表面（Linear）+ Content 按需刷新';
});

check('图标动效契约', () => {
  const motion = read('apps/desktop-gpui/src/ui/motion.rs');
  const icons = read('apps/desktop-gpui/src/ui/icon_motion.rs');
  const card = read('apps/desktop-gpui/src/ui/tool_card.rs');
  const shell = read('apps/desktop-gpui/src/ui/shell.rs');

  for (const marker of [
    'pub fn bezier(',
    'pub fn ease_enter(',
    'pub fn ease_move(',
    'pub fn ease_out(',
  ]) {
    if (!motion.includes(marker)) throw new Error(`motion.rs 缺少：${marker}`);
  }

  for (const marker of [
    'pub enum Motion',
    'pub fn of(',
    'fn there_and_back(',
    'pub fn played(',
    'pub fn pose(',
    'pub fn next_play(',
    'pub fn moving_icon(',
    'with_animation(',
    'Transformation::scale(',
  ]) {
    if (!icons.includes(marker)) throw new Error(`icon_motion.rs 缺少：${marker}`);
  }

  for (const marker of [
    'icon_motion::moving_icon(',
    'shell.card_icon_play(id)',
    'set_hovered_card(id, entry.icon',
  ]) {
    if (!card.includes(marker)) throw new Error(`tool_card.rs 缺少：${marker}`);
  }

  for (const marker of [
    'card_icon_plays',
    'pub(crate) fn card_icon_play(',
    'crate::ui::icon_motion::next_play(',
    'self.card_icon_plays.clear()',
  ]) {
    if (!shell.includes(marker)) throw new Error(`shell.rs 缺少：${marker}`);
  }

  return '工具卡图标播放 + 绝对时间姿态 + 减少动效静止';
});

check('侧栏键盘与菜单提示契约', () => {
  const shell = read('apps/desktop-gpui/src/ui/shell.rs');
  const sidebar = read('apps/desktop-gpui/src/ui/sidebar.rs');
  const ui = read('apps/desktop-gpui/src/ui/mod.rs');
  const editor = read('apps/desktop-gpui/src/ui/tools/text_editor/render.rs');

  for (const marker of [
    'fn navigate_sidebar(',
    'fn focus_first_sidebar_row(',
    'fn row_navigates(',
    'sidebar_arrow_keys_move_focus_and_clamp',
    'sidebar_search_down_enters_list',
    'editor_tab_menu_shows_save_shortcut_hint',
  ]) {
    if (!shell.includes(marker)) throw new Error(`shell.rs 缺少：${marker}`);
  }

  for (const marker of ['fn push_list(', 'fn push_chrome(', 'row_navigates(event, window, cx)']) {
    if (!sidebar.includes(marker)) throw new Error(`sidebar.rs 缺少：${marker}`);
  }

  for (const marker of [
    'MENU_TOOLTIP_DELAY',
    'pub fn gated_context_menu<F>',
    'pub fn dropdown_menu_open_changed(',
    'DismissEvent',
    'menus_suppress_tooltips_until_all_close',
  ]) {
    if (!ui.includes(marker)) throw new Error(`ui/mod.rs 缺少：${marker}`);
  }

  for (const marker of ['fn menu_item_with_hint(', '"Ctrl+S"']) {
    if (!editor.includes(marker)) throw new Error(`文本编辑器缺少：${marker}`);
  }

  return '方向键导航 + 搜索框 Down + 菜单快捷键提示 + 菜单期间 Tooltip 抑制';
});

check('PDF 编辑契约', () => {
  const overlay = read('apps/desktop-gpui/src/logic/pdf_overlay.rs');
  const form = read('apps/desktop-gpui/src/logic/pdf_form.rs');
  const render = read('apps/desktop-gpui/src/logic/pdf_render.rs');
  const editor = read('apps/desktop-gpui/src/ui/tools/pdf_editor.rs');
  const shell = read('apps/desktop-gpui/src/ui/shell.rs');

  for (const marker of [
    'pub fn apply_overlays',
    'QraftHelv',
    'QraftGS35',
    'rejects_unencodable_text_per_item',
  ]) {
    if (!overlay.includes(marker)) throw new Error(`pdf_overlay.rs 缺少：${marker}`);
  }

  for (const marker of [
    'pub fn extract_fields',
    'pub fn apply_values',
    'NeedAppearances',
    'applies_values_and_reloads_them',
  ]) {
    if (!form.includes(marker)) throw new Error(`pdf_form.rs 缺少：${marker}`);
  }

  for (const marker of ['pub fn render_pages', 'export_file_name', 'ImageFormat']) {
    if (!render.includes(marker)) throw new Error(`pdf_render.rs 缺少：${marker}`);
  }

  for (const marker of [
    'fn place_overlay(',
    'fn save_edits(',
    'fn form_values(',
    'fn form_list(',
    'pdf-export-images',
  ]) {
    if (!editor.includes(marker)) throw new Error(`pdf_editor.rs 缺少：${marker}`);
  }

  for (const marker of [
    'pdf_annotation_click_places_chip_and_list_row',
    'pdf_annotation_save_writes_stream_and_resets',
    'pdf_form_panel_edits_and_saves',
  ]) {
    if (!shell.includes(marker)) throw new Error(`PDF 编辑用例缺少：${marker}`);
  }

  return '标注写入/放置 + 表单读写/面板 + 页面转图片';
});

check('PDF 缩放与 xlsx 编辑契约', () => {
  const pdf = read('apps/desktop-gpui/src/ui/tools/pdf_editor.rs');
  const office = read('apps/desktop-gpui/src/ui/tools/office_editor.rs');
  const officeExport = read('apps/desktop-gpui/src/logic/office_export.rs');
  const shell = read('apps/desktop-gpui/src/ui/shell.rs');

  for (const marker of [
    'const ZOOM_MIN: f32 = 0.5;',
    'const ZOOM_MAX: f32 = 3.0;',
    'const ZOOM_STEP: f32 = 0.25;',
    'fn zoom_by_step(',
    'fn scroll_zoom_direction(',
    'fn adjust_zoom(',
    'fn zoom_controls(',
    'item.font_size.unwrap_or(0.02) * width',
    'pdf-preview-scroll',
    'pdf-zoom-in',
  ]) {
    if (!pdf.includes(marker)) throw new Error(`pdf_editor.rs 缺少：${marker}`);
  }

  for (const marker of [
    'edit_sheets: HashMap<usize, Vec<Vec<String>>>',
    'fn begin_cell_edit(',
    'fn effective_rows',
    'fn merge_edits(',
    'office-cell-editor',
    'fn test_export_xlsx_to(',
  ]) {
    if (!office.includes(marker)) throw new Error(`office_editor.rs 缺少：${marker}`);
  }

  for (const marker of ['pub fn workbook_to_xlsx']) {
    if (!officeExport.includes(marker)) throw new Error(`office_export.rs 缺少：${marker}`);
  }

  for (const marker of [
    'pdf_zoom_buttons_step_and_scale_preview',
    'office_xlsx_cell_edit_and_export',
    'office_xlsx_truncated_sheet_stays_readonly',
  ]) {
    if (!shell.includes(marker)) throw new Error(`缩放/xlsx 用例缺少：${marker}`);
  }

  return 'PDF 50–300% 步进/滚轮 + xlsx 内联编辑/导出';
});

check('GPUI Kit 1.1 / GPUI Fast 锁版契约', () => {
  const manifest = read('apps/desktop-gpui/Cargo.toml');
  const lock = read('apps/desktop-gpui/Cargo.lock');
  const ratex = read('vendor/ratex-gpui/Cargo.toml');
  const rootPlugin = read('apps/desktop-gpui/src/ui/root_plugin.rs');
  const about = read('apps/desktop-gpui/src/ui/about.rs');
  const report = read('prd/gpui-migration/42-parity-report.md');
  const capability = read('prd/gpui-migration/04-capability-decision-table.md');
  const comparison = read('docs/three-shell-comparison.md');
  const portable = read('prd/gpui-migration/PORTABLE-README.md');

  for (const marker of [
    'package = "gpui-kit", version = "=1.1.0"',
    'default-features = false',
    'features = ["gpui-fast"',
    'ratex-gpui = { path = "../../vendor/ratex-gpui" }',
  ]) {
    if (!manifest.includes(marker)) throw new Error(`desktop-gpui/Cargo.toml 缺少：${marker}`);
  }
  if (manifest.includes('gpui-pre = { path')) {
    throw new Error('desktop-gpui/Cargo.toml 仍把 gpui-pre 本地补丁接回依赖图');
  }
  if (manifest.includes('gpui_platform_windows = { path')) {
    throw new Error(
      'desktop-gpui/Cargo.toml 仍接回官方 gpui 的 Windows 平台补丁（GPUI Fast 后端不需要）',
    );
  }
  if (!/name = "gpui-kit"\r?\nversion = "1\.1\.0"/.test(lock)) {
    throw new Error('Cargo.lock 未锁定 gpui-kit 1.1.0');
  }
  if (!/name = "gpui"\r?\nversion = "0\.3\.0"/.test(lock)) {
    throw new Error('Cargo.lock 未锁定官方 gpui 0.3.0');
  }
  if (!/name = "gpui-fast"\r?\nversion = "0\.1\.24"/.test(lock)) {
    throw new Error('Cargo.lock 未锁定 GPUI Fast 0.1.24');
  }
  if (/name = "gpui-pre"\r?\n/.test(lock)) {
    throw new Error('Cargo.lock 仍链接 gpui-pre');
  }
  if (
    !ratex.includes('package = "gpui-fast"') ||
    !ratex.includes('version = "=0.1.24"') ||
    ratex.includes('package = "gpui-pre"')
  ) {
    throw new Error('vendor/ratex-gpui 未改接 GPUI Fast 0.1.24');
  }
  for (const marker of ['set_ui_rem_size', 'UI_REM_SIZE', 'ui_rem_size()']) {
    if (!rootPlugin.includes(marker)) throw new Error(`root_plugin.rs 缺少：${marker}`);
  }
  if (!about.includes('GPUI (gpui-kit 1.1)')) {
    throw new Error('About 未显示 gpui-kit 1.1');
  }
  for (const doc of [report, capability, comparison, portable]) {
    if (!doc.includes('CAP-UPSTREAM-01')) {
      throw new Error('文档缺少 CAP-UPSTREAM-01 登记');
    }
  }
  return 'gpui-kit 1.1.0 / GPUI Fast 0.1.24 / 官方 gpui 0.3.0 / ratex-gpui 本体补丁 / 字号与字重档位 / CAP-UPSTREAM-01';
});

check('PDF / Office 多文档契约', () => {
  const pdf = read('apps/desktop-gpui/src/ui/tools/pdf_editor.rs');
  const office = read('apps/desktop-gpui/src/ui/tools/office_editor.rs');
  const shell = read('apps/desktop-gpui/src/ui/shell.rs');
  const sharedTab = read('apps/desktop-gpui/crates/qraft-editor-gpui/src/tabs.rs');

  if (!sharedTab.includes('MouseButton::Middle')) {
    throw new Error('共享 EditorTab 缺少：MouseButton::Middle');
  }
  for (const marker of [
    'struct PdfTab',
    'struct PdfWorkspaceState',
    'fn snapshot_active(',
    'fn close_confirm_overlay(',
    'fn save_and_close_confirm(',
    'fn merge_all_tabs(',
    'fn open_bytes_tab(',
    'fn save_edits_then(',
    '"pdf-doc-tabs"',
    '"pdf-doc-tab-close-{index}"',
    '"pdf-merge-all"',
    '"pdf-doc-close-dialog-cancel"',
    '"pdf-doc-close-dialog-discard"',
    '"pdf-doc-close-dialog-save"',
    'fn tab_focus_handle(',
    '.on_middle_click(',
    'test_focus_tab',
    'scroll_to_item(index)',
    'Role::TabList',
    'Role::Tab',
    'aria_selected(active)',
  ]) {
    if (!pdf.includes(marker)) throw new Error(`pdf_editor.rs 缺少：${marker}`);
  }
  for (const marker of [
    'struct OfficeTab',
    'struct OfficeSnapshot',
    'fn snapshot_active(',
    'fn activate_tab(',
    'fn close_tab(',
    '"office-doc-tabs"',
    '"office-doc-tab-close-{index}"',
    '"office-open-more"',
    'fn office_icon(',
    'fn tab_focus_handle(',
    'test_focus_tab',
    'scroll_to_item(index)',
    'Role::TabList',
    'aria_selected(active)',
  ]) {
    if (!office.includes(marker)) throw new Error(`office_editor.rs 缺少：${marker}`);
  }
  for (const marker of [
    'pdf_tabs_reuse_switch_preserve_edits_and_close_confirm',
    'pdf_dirty_close_save_and_extract_merge_open_tabs',
    'pdf_tab_keyboard_activation_and_middle_click_close',
    'pdf_tab_bar_auto_scrolls_active_tab',
    'office_tabs_reuse_switch_preserve_edits_and_close_neighbor',
    'office_tab_keyboard_activation',
    'office_tab_bar_auto_scrolls_active_tab',
  ]) {
    if (!shell.includes(marker)) throw new Error(`多文档用例缺少：${marker}`);
  }
  return 'PDF/Office 多文档标签 + 关闭确认 + 提取/合并新标签 + 每文档编辑态';
});

check('定期对标报告', () => {
  const workflow = read('.github/workflows/gpui-parity.yml');
  const report = read('scripts/gpui-parity-report.mjs');

  for (const marker of [
    'cron: "0 1 * * 1"',
    'workflow_dispatch:',
    'node scripts/gpui-parity-report.mjs',
    'actions/upload-artifact@v4',
    'retention-days: 30',
    '$GITHUB_STEP_SUMMARY',
  ]) {
    if (!workflow.includes(marker)) throw new Error(`gpui-parity.yml 缺少：${marker}`);
  }

  for (const marker of [
    'check-gpui-parity.mjs',
    'check-gpui-ledger.mjs',
    '01-ui-parity-inventory.md',
    '--out',
  ]) {
    if (!report.includes(marker)) throw new Error(`gpui-parity-report.mjs 缺少：${marker}`);
  }

  return '每周一 09:00 + 同源校验 + artifact 30 天';
});

for (const result of results) {
  console.log(`${result.ok ? '✓' : '✗'} ${result.name}：${result.detail}`);
}

const failed = results.filter((result) => !result.ok);
console.log(`\n对齐度：${results.length - failed.length}/${results.length} 项通过`);
process.exit(failed.length === 0 ? 0 : 1);
