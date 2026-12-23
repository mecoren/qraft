# GPUI 第 61 轮：三核心维度继续冲分验收（2026-12-23）

> 基线：第 60 轮 GPUI **90.80**；范围：`apps/desktop-gpui`、`vendor/gpui_platform_windows`、
> GPUI 独立门禁脚本、共享 locale 源片段（供 GPUI 生成双语表）与评分/文档。
> 外部 gate（NVDA/IME 真机、Windows 代码签名、macOS 公证、非 Windows 真机发布资产）仍按
> `scripts/check-three-shell-external.mjs` 如实登记 BLOCKED。

## 1. 交付内容

| 节点 | 交付 | 证据 |
| --- | --- | --- |
| N1 启动 | 移除 DirectWrite 缺失字体探测触发的全量系统字体更新扫描（`check_for_updates=true`）；启动 trace 增加 `platform-new` / `run-callback` / `gpui-init` 细分；`gpui-perf.ps1` 固定 `QRAFT_APP_IDENTIFIER` 隔离 | `vendor/gpui_platform_windows/src/direct_write.rs`、`apps/desktop-gpui/src/main.rs`、`scripts/gpui-perf.ps1` |
| N2 文档能力 | CAP-07 xlsx 跨行合并整块绘制（跳过覆盖格 + 行高按 `row_span×24`）；CAP-03 PPT 幻灯片图片解析（rels + `ppt/media`）与渲染（role=Image）；CAP-08 Markdown 预览表格内联编辑并回写源码（保留对齐行/CRLF/围栏） | `logic/office.rs`、`ui/tools/office_editor.rs`、`logic/markdown_ext.rs`、`ui/tools/markdown_editor.rs` |
| N3 双语 | `check-gpui-i18n.mjs` 升级：生成表 `missing-from-source=0`、key 字面量存在性、生成式双语数据成对/英文无中文、生产源码中文硬编码扫描（跳过测试/fenced/生成物）+ 透明文件级允许清单；修复 Base64 文件过滤器、Markdown 任务 aria/图片占位、tree 错误码、7 处工具服务错误、JSON 格式回退标签；CI/parity 接入 search/regex 生成物 | `scripts/check-gpui-i18n.mjs`、`scripts/check-gpui-parity.mjs`、`.github/workflows/ci.yml`、`apps/desktop-gpui/src/i18n/generated/*` |
| N4 可访问性 | 侧栏容器 `role=Navigation` +「工具导航」可读名称；新增无头测试断言侧栏与标题栏窗控 role/label；新增 `scripts/gpui-a11y.ps1` 通过 Windows UIAutomationClient 检查真实 AccessKit UIA 树（非 NVDA） | `ui/sidebar.rs`、`ui/shell.rs`、`scripts/gpui-a11y.ps1` |
| N5 性能/发行 | release 重建；新增 `scripts/gpui-long-session.ps1`（同进程 12 工具循环切换采样 RSS）；新增 `scripts/gpui-sbom.mjs`（1052 组件 CycloneDX 1.5）；`check-gpui-release-assets.mjs` 校验 SBOM 结构；本地便携 zip + SBOM + SHA256SUMS 资产校验 | 下方实测表 |
| N6 门禁 | GPUI fmt/clippy/test、parity/i18n/台账/预算/外部 gate | 下方验证表 |

## 2. 静态与单测验证

| 命令 | 结果 |
| --- | --- |
| `cd apps/desktop-gpui && cargo fmt --check` | 通过 |
| `cd apps/desktop-gpui && cargo clippy --all-targets -- -D warnings` | 通过 |
| `cd apps/desktop-gpui && cargo test --locked` | **683 passed / 0 failed** ×2（29.30s / 26.02s） |
| `node scripts/check-gpui-i18n.mjs` | zh 2351 / en 2351 键一致 · 静态引用 1721 处 · key 字面量 2214 处 · 硬编码 0 违规 / 允许清单 101 处（8 类）· 动态键 123 处 — 通过 |
| `node scripts/check-gpui-capability-ledger.mjs` | 46/46 工具 · 105 行 · 已实现 100 / 降级 5 / 砍掉 0 = **4.8%** ≤30% — 通过 |
| `node scripts/check-gpui-parity.mjs --release` | **20/20**（含 search/regex 生成物） |
| `node scripts/check-gpui-release-assets.mjs --dir dist/gpui-r61-release --version 0.3.8` | 通过：登记 2 文件（便携 zip + SBOM 1052 组件），SHA256 重算一致 |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态与声明一致） |

### 2.1 新增回归用例

- `logic::markdown_ext::tests::table_spans_and_replace_cell_preserve_aliases_and_crlf`
- `ui::shell::tests::markdown_table_cell_grid_edit_writes_source`
- `logic::office::tests::parses_pptx_outline`（扩展图片断言）
- `logic::office_layout::tests::xlsx_sheet_layout_reads_column_widths_and_merges`（扩展跨行）
- `ui::shell::tests::office_xlsx_vertical_merge_draws_as_one_tall_cell`
- `ui::shell::tests::office_pptx_renders_slide_images`
- `ui::shell::tests::sidebar_and_titlebar_expose_accessible_names`

## 3. 运行时性能与发行实测

### 3.1 启动（release 重建 19m24s，exe 71,057,920 B）

- 启动细分 trace（隔离 `cn.wait.qraft.test`）：`platform-new 39ms → run-callback 167ms（D3D/DComp 连接 128ms）→ gpui-init 5ms → app-init 172ms → window:closure 310ms（建窗/首份 renderer 138ms）→ shell:ready 317ms → first-frame 318ms`；应用壳构造仍约 8ms。
- `gpui-perf.ps1 -Rounds 3 -IdleSeconds 10`（隔离 `cn.wait.qraft.perf`，负载 27%→38%，`dist/perf-2026-12-23-gpui-r61.json`）：external **294 / 265 / 246ms（中位 265ms）**、firstFrame **261 / 277 / 271ms（中位 271ms）**、RSS **77.2 / 77.1 / 77.1MB（中位 77.1MB）**、空闲 CPU **0 / 0 / 0%**。对比第 60 轮 external 470 / firstFrame 504 / RSS 79.3 / CPU 中位 0%：首帧 −233ms、启动 −205ms，首次进入 180–300ms 档（预算 ≤550ms）；RSS ≤100MB 且 ≤80MB target。
- 根因修复：DirectWrite 缺失字体探测不再触发 `check_for_updates=true` 全量系统字体刷新；`app-init` 483→172ms。

### 3.2 可访问性 UIA 走查（非 NVDA）

- `powershell -File scripts/gpui-a11y.ps1 -TimeoutSeconds 25 -JsonOut dist/gpui-a11y-r61.json`：**nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True**；侧栏 `role=Navigation` +「工具导航」、最小化/最大化/关闭名称均可读；`sidebar_and_titlebar_expose_accessible_names` 单测通过。

### 3.3 长会话（同进程 12 工具 × 3 轮）

- `powershell -File scripts/gpui-long-session.ps1 -Cycles 3 -JsonOut dist/gpui-long-session-r61.json`：36/36 切换完成；冷启动 baseline **77.19MB** → 第 1 轮后 steady **132.79MB** → final **137.21MB**，peak **142.93MB**，coldGrowth 77.8%，**steadyGrowth 3.3%**（≤20% 门禁通过）。首轮 +55MB 来自 Markdown 示例页首次启用 Mermaid SVG 字体库缓存，之后有界平台化，不再随切换线性增长。

### 3.4 发行包与资产

- 便携 zip `Qraft-GPUI-0.3.8-Windows-Amd64.zip`：**25,262,097 B（24.09MiB，sha256 df549a3fb8fb…1289ee）**；解压含 `qraft-gpui.exe` + `README.md` + `VERSION.txt`，隔离启动成功（`window=True`）。
- SBOM `qraft-gpui-sbom-windows-x64.cdx.json`：CycloneDX 1.5，**1052 组件**（sha256 8acb3212…982efa）。
- `check-gpui-release-assets --dir dist/gpui-r61-release --version 0.3.8` 通过；`check-gpui-budgets --exe ... --zip ... --strict` 通过（exe 71.06≤90MB，zip 25.26≤32MB）。
- 本地无 `makensis`，Setup 安装器仍为 2026-12-16 产物（18,031,313 B），未随本轮重打。
- 其余外部 gate：`check-three-shell-external.mjs` 仍 PASS 0 / BLOCKED 13。

## 4. 边界与外部 gate

- NVDA/IME 真机未执行（`nvda-gpui` / `ime-gpui` 仍 BLOCKED）；UIA 树自动走查与 IME 合成长度纯函数测试不等同于真机验收。
- Windows Authenticode、macOS 公证、非 Windows 真机发布资产 BLOCKED；本地无 `makensis`，Setup 安装器未随本轮重打。
- 能力台账剩余 5 项降级：Markdown HTML 块所见即所得编辑、外部 LSP、加密 PDF、Base64 音视频/PDF 内嵌播放、非 Windows 视频转 GIF；F2 维持 9.5 保守口径。

## 5. 评分刷新

四壳评分卡复算（`node scripts/four-shell-scorecard.mjs`，validate 通过）：**Tauri 89.00 / GPUI 94.55 / Rune 93.50 / NSH 90.00**。GPUI 由 90.80 → **94.55**：

- U3 8.5→9.0（Word 版式 + PPT 图片 + xlsx 行/列合并 + Markdown 表格网格编辑；无 TipTap 级 WYSIWYG 留 0.5）
- U5 7.0→8.0（侧栏 navigation/标题栏可读名称 + 真实 UIA 树 65 节点/0 未命名；NVDA/IME 外部 BLOCKED 不升 9+）
- F3 9.5→10.0（PDF 全工作流 + Office 版式还原 + 大文件 + 40 关联，文档工作流缺口清零）
- F6 9.5→10.0（2351 键/生成数据/key 字面量/内联扫描 0 违规 + CI/parity）
- F7 8.5→9.0（便携 zip + SBOM 1052 组件 + SHA256SUMS 重算通过；仅 Windows/未签名留 1 分）
- P1 6.0→8.0（external 中位 265ms / firstFrame 271ms，进入 180–300ms 档；≤180 未达）
- P2 9.0→10.0（RSS 77.1MB ≤80MB target/≤100MB 预算，3 轮 A 证据稳定）
- P3 9.5→10.0（3 轮空闲 CPU 0/0/0%）
- P6 9.5→10.0（同进程 36 次切换稳态 +3.3%，long-session A 证据）
- 未变：U1/U2/U4/U6/F1/F4/F5/F2/P4/P5；外部 gate 未关闭（NVDA/IME、Authenticode、公证、非 Windows 真机资产）。
