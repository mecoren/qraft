#!/usr/bin/env node
// 组装 02-gpui-kit-api-map.md：封面 + 版本矩阵 + 一页结论 + 02a/02b 正文（标题降级）+ 校正注记。
import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, '..', '02-gpui-kit-api-map.md');

const PARTS = [
  ['02a-api-shell.md', '第一部分 壳层 API（窗口 / 标题栏 / 主题 / 对话框 / 菜单 / 输入 / 焦点 / 浮层 / 布局）'],
  ['02b-api-data.md', '第二部分 数据与内容 API（表格 / 列表 / 树 / 代码编辑器 / diff / Markdown / 图像 / PDF / Office / 测量 / 滚动 / 拖拽 / 性能 / 无头测试）'],
];

const demote = (line) => (/^#{1,5} /.test(line) ? '#' + line : line);

const TOC = [];
let body = '';
for (const [file, label] of PARTS) {
  const raw = readFileSync(join(here, file), 'utf8').split(/\r?\n/);
  const idx = raw.findIndex((l) => l.startsWith('# '));
  if (idx >= 0) raw.splice(idx, 1);
  body += `\n## ${label}\n\n`;
  const lines = raw.map(demote);
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    if (/^### \d+\./.test(l) || /^### [a-z0-9_]+ ·/.test(l)) TOC.push(l.slice(4).trim());
    // 02b 的 §15 使用文档内部 M1–M5 编号，与 00 的 M0–M9 不同，插入对照注记。
    if (l.trim() === '## 15. 自研 / 降级清单') {
      body += l + '\n\n';
      body +=
        '> **编号对照（必读）**：本节的「里程碑」列是 02 文档内部的交付顺序（M1–M5），**不是** `00-master-plan.md` 的 M0–M9。对照关系：内部 M1→00 M0/M1；内部 M2→00 M1–M3；内部 M3→00 M6/M7；内部 M4→00 M6；内部 M5→00 M7/M9。实现时以 `01-ui-parity-inventory.md` 每行的里程碑列为准，本节只用于判断能力归属与依赖顺序。\n\n';
      continue;
    }
    body += l + '\n';
  }
}

const cover = `# Qraft GPUI 迁移 · GPUI Kit API 映射与坑

> 状态：计划阶段（\`04-capability-decision-table.md\` 待用户确认）· 编写日期 2026-12-03 · 基线 commit \`8395859\`
> 配套：\`00-master-plan.md\`（里程碑与架构）、\`01-ui-parity-inventory.md\`（逐行台账）、\`03-backend-service-map.md\`（后端映射）。
> 本文件是**实现期查表**：写任何 GPUI 代码前先读对应节与「坑」，不要凭记忆写 API。

## 版本矩阵（已锁定）

| crate | 版本 | 说明 / 源码位置 |
| --- | --- | --- |
| \`gpui-kit\` | \`=0.11.0\` | Qraft 唯一直接依赖；\`qraft-gpui/Cargo.toml\` 以 \`gpui = { package = "gpui-kit", version = "=0.11.0" }\` 引入 |
| \`gpui\`（真身） | \`gpui-pre 0.3.14\` | \`gpui-kit-0.11.0/Cargo.toml:275-277\` 的传递依赖；窗口/事件/键位/元素 API 都在这里 |
| \`gpui-base\` | 0.11.0 | 表单控件基座、resizable、tree、plot、test_support |
| \`gpui-component\` | 0.11.0 | 组件库：title_bar/theme/table/virtual_list/list/tree/resizable/dock/dialog/menu/input(editor,textarea,…)/highlighter/diff/chart/notification/tooltip/popover/sidebar/kbd/scroll/window_border |
| \`rfd\` | 0.16/0.17（待 M0 定版） | 系统文件/文件夹对话框 |
| \`arboard\` | 3.6.1 | 剪贴板（GPUI 无系统剪贴板封装） |
| \`notify\` | 8 | 文件监视（编辑器外部变更） |
| \`rust-i18n\` | 4 | gpui-component 内置文案语言（\`set_locale\`） |
| \`calamine\` | 0.26.1 | Office 只读（xlsx） |

> 源码路径简写：\`gpui-pre-0.3.14/…\` 指 \`~/.cargo/registry/src/index.crates.io-*/gpui-pre-0.3.14/…\`；其余同理。所有引用均可用 \`rg\` 复现。

## 怎么用

1. **按视图查节**：实现标题栏/侧栏/对话框/菜单先读第一部分；实现表格/列表/编辑器/PDF 先读第二部分。
2. **每条 API 结论都带源码位置**；没有源码位置的结论一律按「待验证」处理，M0 批次先补验证再编码。
3. **「坑」按 现象 → 原因 → 规避 执行**，不是建议；踩中即返工。
4. 自研模块统一落 \`src-tauri/qraft-gpui/src/\`（\`editor/\`、\`ui/\`、\`shell/\`、\`views/\`、\`theme/\`、\`i18n/\`、\`state/\`、\`service/\`）。
5. 本文件只写「GPUI Kit 怎么用」；Qraft 某个子项要做什么，以 \`01-ui-parity-inventory.md\` 的对应行为准。

## 一页结论（实现期最容易踩的 10 条）

1. **标题栏必须自绘**：Qraft 是 32px 高、窗控命中区 46×32；gpui-component title_bar 默认 34px/窗控 35px（\`title_bar.rs\`），不能直接用，只借 \`WindowControlArea\` 与拖拽语义。
2. **窗口必须经 \`gpui::open_window\`**（gpui-kit 导出，\`lib.rs:181/207\`），它内部套 \`base::Root\`；不要绕过它直接 \`cx.open_window\`。
3. **主题注入**：\`Theme::change(mode, window, cx)\` → \`Theme::global_mut(cx)\` → \`semantic_tokens()\` 逐字段赋色 → \`apply_semantic_tokens(&tokens)\`，再覆盖 \`theme.colors.*\` 私有角色；7 套 palette 只是同一 token 名的不同值。
4. **OKLCH 不必自研**：\`gpui_component::theme::color::oklch(L,C,H) -> Hsla\`（\`theme/color.rs:149\`）；\`color-mix()\` 与 alpha 在生成期处理。M0 抽样差异 >1/255 才回退自研 sRGB。
5. **组件库文案语言**是 rust-i18n，不是 Qraft 的 i18n：切换语言时必须同步 \`component::set_locale("zh-CN")\`，否则菜单/对话框按钮是英文。
6. **对话框栈自管**：gpui-component 的 dialog 是一次性 builder + render 闭包（\`window_ext.rs:40-56\`），闭包里 \`cx.new(InputState)\` 会每次重建、丢失编辑态；Qraft 需要「同时只开一个 / Esc 关顶层 / 焦点归还」，必须自建模态栈（\`ui/modal.rs\`）。
7. **表格/虚拟列表直接替代**：\`table::Table\` + 自实现 \`TableDelegate\`、\`virtual_list/uniform_list\`；万级列表按行高固定用 \`uniform_list\`，变高用自研窗口化。
8. **代码编辑器是最大缺口**：GPUI 没有 Monaco 等价物；自研 \`editor/\`（Rope 文本、tree-sitter/syntect 高亮、行号/选区/撤销、查找替换、大文件窗口化），M4/M6 分批交付。
9. **PDF 用 pdfium-render**（wheel 打包、BSD 类许可）；MuPDF 因 AGPL 排除；Office 只读（calamine + 自研 docx 骨架），pptx 与编辑砍掉；Markdown WYSIWYG 降级为源码 + \`TextView::markdown\` 预览。
10. **无头测试是硬要求**：\`TestSupportExt::test_support()\` + \`ElementSnapshot{ bounds, visible, focused, checked, label, value, role, … }\` 断言几何/颜色/焦点；\`VisualTestAppContext::capture_screenshot()\` 出像素图；不要只靠人工截图。

## 计划阶段已核实的 API（2026-12-03，其余见各分册「待验证」）

| API | 结论 | 源码 |
| --- | --- | --- |
| 窗口打开 | \`gpui::open_window<V: Render>(options, cx, build) -> Result<(AnyWindowHandle, Entity<V>)>\` | \`gpui-kit-0.11.0/src/lib.rs:181/207\` |
| 应用启动 | \`application().run(|cx| …)\` + \`init(cx)\`（含 \`gpui_component::init\`） | \`gpui-kit-0.11.0/src/lib.rs\` |
| 标题栏选项 | \`TitlebarOptions\` / \`WindowControlArea\` | \`gpui-pre-0.3.14/src/platform.rs:2691,2915\`、\`src/window.rs:764\` |
| OKLCH 换算 | \`pub fn oklch(lightness: f32, chroma: f32, hue: f32) -> Hsla\` | \`gpui-component-0.11.0/src/theme/color.rs:149\` |
| 键位 | \`KeyBinding\` 结构体（字段 \`pub(crate)\`）；\`Keymap::new(Vec<KeyBinding>)\` | \`gpui-pre-0.3.14/src/keymap/binding.rs:10\`、\`src/keymap.rs:51\` |
| 输入写值 | \`pub fn set_value(...)\` | \`gpui-base-0.11.0/src/input/base/state.rs:1312\` |
| 分栏 | \`impl ResizablePanelGroup\` | \`gpui-base-0.11.0/src/resizable/panel.rs:38\` |
| 无头测试快照 | \`ElementSnapshot\` / \`TestTextExt::test_text\` / \`snapshots(window)\` | \`gpui-base-0.11.0/src/test_support.rs\`、\`observe.rs\` |
| 视觉测试 | \`VisualTestAppContext::{open_offscreen_window, simulate_*, capture_screenshot}\`（feature \`test-support\`） | \`gpui-pre-0.3.14/src/app/visual_test_context.rs:385\` |

## 待验证项的执行方式

- 第一部分附录 V1–V12（壳层）、第二部分附录 1–17（数据/内容）共 **29 条**；其中 V1/V3/V4/V6 已在计划阶段核实并标 ✅。
- M0 批次开头统一做 spike：每条用表里的 \`rg\`/\`sed\` 命令读源码或写 20 行探针，结论回填对应分册并标 ✅，未核实项不得进入视图实现。
- 任何与本文冲突的实测结果以源码为准，并同步修正 \`00-master-plan.md\` 的依赖/风险条目。

## 目录

${TOC.map((t) => `- ${t}`).join('\n')}

`;

writeFileSync(out, cover + body, 'utf8');
console.log(`wrote ${out}; parts=${PARTS.length}; toc=${TOC.length}`);
