#!/usr/bin/env node
/**
 * 生成 GPUI 双壳对标报告（功能覆盖 + 发版流程 + 自动校验结果）。
 *
 * 数据来源全部是仓库内的可验证事实，不做主观打分：
 * - `check-gpui-parity.mjs` 的逐项输出与退出码；
 * - `tool-catalog.ts` 生成物里的工具数（parity 输出携带）；
 * - `01-ui-parity-inventory.md` 的逐行状态分布；
 * - `package.json` 版本与当前 commit。
 *
 * 由 `.github/workflows/gpui-parity.yml` 每周一 01:00 UTC 运行并上传 artifact；
 * 本地也可随时执行。退出码沿用 parity，报告失败状态也可直接当门禁。
 *
 * 用法：
 *   node scripts/gpui-parity-report.mjs
 *   node scripts/gpui-parity-report.mjs --out gpui-parity-report.md
 */
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const outArg = process.argv.indexOf('--out');
const outPath = resolve(
  root,
  outArg !== -1 && process.argv[outArg + 1] ? process.argv[outArg + 1] : 'gpui-parity-report.md',
);

function read(path) {
  return readFileSync(resolve(root, path), 'utf8');
}

function git(args) {
  const result = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (result.status !== 0) return 'unknown';
  return (result.stdout ?? '').trim() || 'unknown';
}

const parity = spawnSync(process.execPath, [resolve(root, 'scripts/check-gpui-parity.mjs')], {
  cwd: root,
  encoding: 'utf8',
});
const parityOutput = `${parity.stdout ?? ''}${parity.stderr ?? ''}`.trim();
const parityPassed = parity.status === 0;
const parityTotal = (parityOutput.match(/对齐度：(\d+)\/(\d+)/) ?? [])[2] ?? '?';
const toolMatch = parityOutput.match(/(\d+) registered, (\d+) expected/);
const tools = toolMatch ? `${toolMatch[1]} / ${toolMatch[2]}` : 'unknown';

// 台账状态以 `check-gpui-ledger` 的解析结果为准（与 CI strict 门禁同源），
// 避免在报告脚本里再维护一套行解析规则。
const ledgerCheck = spawnSync(process.execPath, [resolve(root, 'scripts/check-gpui-ledger.mjs')], {
  cwd: root,
  encoding: 'utf8',
});
const ledgerOutput = `${ledgerCheck.stdout ?? ''}${ledgerCheck.stderr ?? ''}`.trim();
const ledgerTotal = (ledgerOutput.match(/台账行数：(\d+)/) ?? [])[1] ?? '?';
const statusMatch = ledgerOutput.match(/状态分布：砍掉=(\d+) 已实现=(\d+) 降级=(\d+)/);
const counts = statusMatch
  ? { 已实现: statusMatch[2], 降级: statusMatch[3], 砍掉: statusMatch[1] }
  : { 已实现: '?', 降级: '?', 砍掉: '?' };

const version = JSON.parse(read('apps/desktop-tauri/package.json')).version;
const commit = git(['rev-parse', '--short', 'HEAD']);
const branch = git(['rev-parse', '--abbrev-ref', 'HEAD']);
const generatedAt = new Date().toISOString().replace('T', ' ').slice(0, 19) + ' UTC';

const report = `# Qraft GPUI 双壳对标报告

> 自动生成：${generatedAt} · 版本 \`${version}\` · commit \`${commit}\`（\`${branch}\`）
> 生成命令：\`node scripts/gpui-parity-report.mjs\`
> 定时任务：\`.github/workflows/gpui-parity.yml\`（每周一 01:00 UTC / 09:00 北京时间）

## 1. 自动校验结果

\`\`\`text
${parityOutput}
\`\`\`

结论：**${parityPassed ? `${parityTotal}/${parityTotal} 项通过` : '存在未通过项'}**。

## 2. 功能覆盖快照

| 维度 | 数值 |
| ---- | ---- |
| 工具注册（Tauri 目录 ↔ GPUI） | ${tools} |
| 台账行数 | ${ledgerTotal} |
| 已实现 | ${counts.已实现} |
| 降级（有 DIFF / CAP 登记） | ${counts.降级} |
| 砍掉（有 CAP / DIFF 登记） | ${counts.砍掉} |

台账：\`prd/gpui-migration/01-ui-parity-inventory.md\`。降级 / 砍掉项均需在
\`04-capability-decision-table.md\` 或 \`00-master-plan.md\` §9 有对应决策编号，
\`check-gpui-ledger --strict\` 会拒绝无登记的差异。

## 3. 发版流程对齐

| 环节 | 自动校验口径 |
| ---- | ---- |
| 版本单一来源 | \`package.json\` + 根 \`Cargo.toml\` + 2 个 app \`Cargo.toml\` + \`tauri.conf.json\` + \`desktop-rune/Cargo.toml\` 六处一致 |
| tag 前置门禁 | \`verify-release-tag.mjs\`：tag 格式、六处版本、双更新日志、tag 在 \`origin/main\` 祖先 |
| 多平台构建 | GPUI 六平台矩阵（Windows / Linux / macOS × x64 / arm64） |
| 打包 | 便携归档 \`Qraft-GPUI-<ver>-<Platform>-<Arch>.zip|.tar.gz\`（二进制 + README + VERSION）；Windows 追加未签名 \`Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe\` |
| Windows 安装器 | NSIS：开始菜单/卸载快捷方式、HKCU \`OpenWithProgids\` 40 扩展名；\`check-gpui-installer.mjs\` 拒绝三处漂移 |
| 发布资产 | \`publish-extras\` 追加 \`qraft-gpui-*\`、\`Qraft-GPUI-<ver>-SHA256SUMS.txt\`（含安装器与 SBOM） |
| 校验和 | \`check-gpui-release-assets.mjs\` 重算每个文件哈希，拒绝缺失/未登记/清单自身 |
| 预算门禁 | \`check-gpui-budgets.mjs\` 在 release 构建后校验 exe / 归档 / 安装器体积 |
| 灰度 / 回滚 | \`prd/gpui-migration/05-release-process.md\`：rc → soak → stable、近两稳定版保留、撤包与数据安全回滚 |
| 定期复核 | 本报告每周生成，job summary + artifact 保留 30 天 |

## 4. 已知边界

- 布局与信息架构以 Qraft Tauri+React 为基准；Argus 的任务管理器业务页面与顶部页签导航不复刻。
- 组件工艺 / 动效 / 性能以 Argus 为质量基准；当前锁版 \`gpui-kit = 1.0.0\`（官方 \`gpui 0.3.0\`），未迁移的 Argus 私有补丁登记为 \`CAP-UPSTREAM-01\`。
- 图标悬停动效覆盖工具卡；侧栏行与工具页图标保持 hover 就地填色，避免重建缓存视图。
- macOS / Linux 仅由 CI 真编与 \`cargo test\` 验证；Windows 提供未签名 NSIS 安装器，代码签名与公证未进入。
- PDF 支持多文档标签、当前页位图、逐页文本、50%–300% 缩放、按范围提取页、合并多文件、AcroForm 表单填写、叠加标注与页面转图片，仍不支持连续多页虚拟化与版式重排；Office 支持多文档标签、docx 段落编辑另存、xlsx 单元格编辑与导出，仍不还原版式；Markdown WYSIWYG、完整 HTML 块与编辑器 LSP 按 CAP 决策降级或砍掉。

---

_本文件由脚本生成，不提交版本库；需要长期留档时把内容并入
\`prd/gpui-migration/42-parity-report.md\`。_
`;

mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath, report, 'utf8');
process.stdout.write(`GPUI 对标报告已写入 ${outPath}\n`);
process.exit(parityPassed ? 0 : 1);
