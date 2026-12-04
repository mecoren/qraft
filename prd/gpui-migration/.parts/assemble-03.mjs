#!/usr/bin/env node
// 组装 03-backend-service-map.md：封面 + 一页结论 + 03a/03b 正文（标题降级）+ 目录。
import { readFileSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, '..', '03-backend-service-map.md');

const PARTS = [
  ['03a-backend.md', '第一部分 IPC 命令与 Service 层（命令契约 / 62 条总表 / 工具执行 / 配置历史持久化 / 文件系统 / 事件 / service 划分 / 风险）'],
  ['03b-systems.md', '第二部分 系统集成与平台能力（单实例 / 文件关联与拖放 / 窗口状态 / 更新器 / 剪贴板对话框 Shell 字体 / 数据路径 / Windows 打包 / system service / 降级 / CI / 双壳共存）'],
];

const demote = (line) => (/^#{1,5} /.test(line) ? '#' + line : line);

const toc = [];
let body = '';
let partIndex = 0;
for (const [file, label] of PARTS) {
  const prefix = partIndex === 0 ? 'A·' : 'B·';
  partIndex += 1;
  const raw = readFileSync(join(here, file), 'utf8').split(/\r?\n/);
  const idx = raw.findIndex((l) => l.startsWith('# '));
  if (idx >= 0) raw.splice(idx, 1);
  body += `\n## ${label}\n\n`;
  const lines = raw.map(demote);
  for (const l of lines) {
    if (/^### \d+\./.test(l) || /^### \d+\.\d+/.test(l)) toc.push(prefix + l.slice(4).trim());
    body += l + '\n';
  }
}

const cover = `# Qraft GPUI 迁移 · 后端能力与 Service 层映射

> 状态：计划阶段（\`04-capability-decision-table.md\` 待用户确认）· 编写日期 2026-12-03 · 基线 commit \`8395859\`
> 配套：\`00-master-plan.md\`（里程碑与架构）、\`01-ui-parity-inventory.md\`（逐行台账）、\`02-gpui-kit-api-map.md\`（GPUI API）。
> 用途：M0 建 crate、M3–M8 写 service / 系统能力时查本文件；**业务规则一律落 \`qraft-runtime\` 或 \`qraft-core\`，GPUI 壳只做编排与事件转发**。

## 一页结论

1. **62 条 IPC 命令** = 工具执行 9 + 配置/历史 6 + 文件系统 33 + 媒体/网络/系统/窗口 14（\`src-tauri/src/lib.rs:269-332\`、\`src-tauri/src/commands/*\`）。复用分档：**22 条直接复用**（qraft-core 工具执行器、media/net/regex_lab 已有 Tauri-free 逻辑）、**20 条先下沉 \`qraft-runtime\`**（store/config、history、file_history、large_file、fs_write、fs_watch、text_encoding、png/gif、ip_lookup、AuthorizedPaths 等）、**20 条在 GPUI 壳重写**（dialog / reveal / updater / window / app / clipboard / font 等系统能力入口）。
2. **依赖方向**：\`qraft-gpui → qraft-runtime → qraft-core\`（另加 \`qraft-core\` 直连）。\`qraft-gpui\` **不得依赖 Tauri 根包 \`qraft\`**；\`qraft-runtime\` 以测试先行的方式从 \`src-tauri/src/{store,media,net,regex_lab}\` 迁移，Tauri 命令层改为薄封装（双壳共用同一实现，行为零回归）。
3. **数据契约不变**：GPUI 与 Tauri 共用 \`%APPDATA%\\cn.wait.qraft\\{config.json,history.jsonl,.window-state.json,file-history/}\`；localStorage 的收藏/最近/主题/窗口偏好迁到 GPUI 自己的 \`prefs.json\`（首次从 WebView2 LevelDB 只读导入，失败回退默认值 + 设置页导入/导出）。回退 = 删 \`prefs.json\`，Tauri 侧零改动。
4. **10 个后端工具**直接复用（\`qraft-core\`，2 个流式：folder_analyzer / hash_calculator）；46 个工具的 UI 在 GPUI 侧重建，业务不复制（纯前端 36 个的 TS 逻辑按台账逐条移植成 Rust 纯函数，放 \`qraft-gpui/src/logic/\` 或工具目录，不依赖窗口）。
5. **系统能力按 Qraft 实际清单**：单实例、文件关联/拖放（GPUI 原生 \`on_drop::<ExternalPaths>\`）、窗口状态/popout、更新器、剪贴板、系统文件对话框、Shell 打开、字体枚举、Mica 背景。**没有**托盘 / 全局热键 / 系统通知 / 开机自启 / 系统消息框 / 打印（print 仅 MarkdownEditor 一处，登录砍掉清单）；Argus 的托盘/热键/服务不得带入。
6. **关键坑（已实测）**：两壳同 identifier → single-instance mutex 名相同，GPUI 必须用 \`{identifier}-gpui\` 后缀（否则先启动者胜、另一壳退出）；\`on_window_should_close\` 是同步布尔，需自研「首次拒绝 + 确认后再关」两阶段状态机；Mica 用 \`WindowBackgroundAppearance::MicaBackdrop\`，不需要 window-vibrancy；字体用 \`TextSystem::all_font_names()\`，不迁 DirectWrite；\`tauri-plugin-window-state\` 的写盘非原子且无 label 清理路径（GPUI 侧自管 \`.window-state.json\` 并做原子写）。
7. **事件层**：17 个事件名、19 处 emit 全部映射为 \`Entity<AppEventBus>\` 的 \`AppEvent\` 变体，接收侧合帧（流式 ≤1 次/帧）；\`window.emit_to\` 的定向投递改为按 \`WindowId\` 定向派发；\`history_cleared\` 现状只发不收（F6），不迁。
8. **更新器首版**：检查更新 + 打开下载页（读 \`latest.json\` 的 version/notes/pub_date/platforms 字段）；自动下载安装留 M8 后半，缺 minisign 校验与安装器调用，缺件表见 03b §4.2。

## 怎么用

1. 建 crate / 写 service：先读第一部分 §8（service 文件树与签名草案）与第二部分 §8（system service 9 文件）。
2. 写某条命令的 GPUI 版：先在第一部分 §3 命令总表查它的分组、复用方式与 GPUI 方案列，再读对应 §4–§7 的现状与事件。
3. 系统能力：第二部分 §0 总览表 → 对应小节 §1–§7；平台细节（注册表/NSIS/Mica/DPI）以 §7 为准。
4. 任何「Tauri 有、GPUI 没有」的能力必须登记到 \`00-master-plan.md\` §9 差异表；不得静默省略。

## 目录

${toc.map((t) => `- ${t}`).join('\n')}

`;

writeFileSync(out, cover + body, 'utf8');
console.log(`wrote ${out}; parts=${PARTS.length}; toc=${toc.length}`);
