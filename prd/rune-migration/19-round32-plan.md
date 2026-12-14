# desktop-rune 第三十二轮计划：编辑器交互、三壳对标机制与发版复验

> 2026-12-14 · 基线 `main` @ `136355f`（`desktop-rune` 0.3.8）
> 口径：**布局与工具目录以 Qraft Tauri 为真相源；组件工艺、动效与运行时性能以
> Argus（GPUI Kit）为质量基准**。Argus 是 Windows 任务管理器，其业务页面（进程 /
> 性能 / 历史图表）不属于 Qraft 的产品形态，不复刻；只对齐其组件规范、交互细节与
> 性能水平。该口径与 `00-implementation-plan.md`、前三十一轮账本一致。

## 0. 当前基线

| 项 | 状态 |
| --- | --- |
| 在途批次 | 第三十一轮第三批（Cron/IP/PDF/正则/Office 写回/GPUI Markdown+PDF）未提交 |
| Rune 门禁 | `check.sh` 0；403 passed / 2 ignored；clippy/fmt 0 |
| GPUI 门禁 | fmt/clippy 0；586 passed |
| 前端门禁 | typecheck 0；全量 vitest 运行中（基线 2222） |
| 对齐校验 | `check-rune-parity --release` 20/20；`check-gpui-parity` 11/11 |

## 1. 阶段拆解

### S0 在途批次验证、分笔提交与合并（预计 0.5h）

**交付**

- 第三十一轮第三批按 `feat(rune)` / `feat(gpui)` / `docs(parity)` 分笔提交；
- 账本、验收文档、GPUI 台账、性能基线一并入库；
- 分支合并回 `main`，工作区干净。

**验收**

- `apps/desktop-rune/scripts/check.sh` 退出码 0；
- GPUI `cargo fmt --check` / `clippy -D warnings` / `cargo test` 退出码 0；
- 前端 `pnpm typecheck` / `pnpm test` 全量通过；
- `node scripts/check-rune-parity.mjs --release` 0；
- `git status` 干净。

### S1 编辑器交互平价：括号配对 + 折叠（预计 3h）

**背景**：Tauri 的 Monaco 与 GPUI 文本编辑器均提供括号配对高亮与缩进折叠；Rune
文本编辑器目前只有语法高亮、当前行与查找底色。rune-kit 的 `CodeEditor` 已内置
`highlight_matching_brackets`、`FoldRange`/折叠槽、原生行号槽，可直接复用，避免
自研文本模型。

**交付**

1. 复用 `rune_kit::CodeEditor` 内置的括号配对高亮（`highlight_matching_brackets`，
   跳过字符串 / 注释、支持嵌套与越界保护），不重复实现扫描器。
2. 纯函数 `fold_ranges(text)`：按缩进生成可折叠区间（至少 2 行、跳过空行），
   O(n) 扫描并输出 0-based 行区间，供编辑器与测试共用。
3. 文本编辑器主编辑区迁移到 `rune_kit::CodeEditor`：
   - 保留现有 `TextEdit` 状态、`on_edit`、`on_key`、`on_input_press`、查找底色、
     当前行填充与状态栏；
   - 启用原生行号槽、括号配对高亮、缩进折叠槽；
   - 折叠状态随标签切换独立保存（每标签一组折叠头行）。
4. 菜单 / 快捷键：`Ctrl+Shift+[` / `Ctrl+Shift+]` 折叠 / 展开当前块；视图菜单增加
   「折叠全部 / 展开全部」。
5. 用例：折叠范围 4 组、折叠状态 1 组、46 工具无头渲染不回归；截图 `editor` /
   `editor-fold` 场景。

**验收**

- `cargo test` 全绿，新增用例全部通过；
- headless 场景截图可见行号槽折叠箭头，`editor-fold` 场景正文 2–3 行隐藏；
- 20k 行 / 1.5 MB 以上文件不启用折叠与行号槽（性能保护），行为有测试；
- 既有编辑器用例（多标签、查找、脏关闭、外部修改、拖拽、草稿恢复）全部保持通过。

**风险与回退**：若 `CodeEditor` 迁移导致多光标 / 查找 / 滚动回归且 2 小时内无法
收敛，回退到自绘编辑器，仅保留 `fold_ranges` 纯函数，并在验收文档登记折叠为
「框架升级待办」；不交付半可用状态。

### S2 三壳统一能力矩阵与定期对标报告（预计 2h）

**交付**

1. `scripts/three-shell-parity-report.mjs`：
   - 聚合 `check-gpui-parity.mjs`、`check-gpui-ledger.mjs --strict`、
     `check-rune-parity.mjs --release`、`verify-release-tag.mjs --skip-git`；
   - 生成 46 工具 × Tauri/GPUI/Rune 三壳存在性矩阵（目录 / 生成物 / 分发 / 无头渲染）；
   - 输出版本、快捷键、发版资产、已知边界与 CI 状态到
     `prd/three-shell-parity-report.md`；
   - 任一门禁失败退出码非 0。
2. `.github/workflows/three-shell-parity.yml`：每周一 01:00 UTC 运行并上传 artifact；
   与 GPUI 周报并存，报告互相引用。
3. `prd/rune-migration/04-release-process.md` §8 增补该机制的入口与复现命令。

**验收**

- 本地 `node scripts/three-shell-parity-report.mjs` 退出码 0，报告 46/46 行齐全；
- 人为改坏一个工具 id / 版本号，报告退出码非 0（负向用例）；
- `node --check` 通过；workflow YAML 可被解析；
- 报告不含时间戳以外的机器相关路径。

### S3 Rune 托管 CI 编译诊断（预计 2h）

**背景**：`rune-compile.yml` 目前只在自托管 `rune-dev` runner 上编译，托管 runner
无法解析仓库外快照。公开的 rune 快照（`anomalyco/rune` @ `82bf8554`）可以按
commit 拉取到仓库同级的 `.refs/rune`，从而让托管 runner 也能编译 / 测试。

**交付**

1. `apps/desktop-rune/scripts/fetch-rune-snapshot.sh`：按 `Cargo.toml` 解析快照
   路径，按固定 commit 浅克隆（已存在则校验），输出快照 commit 与 `Cargo.lock` 指纹；
2. 新增 `.github/workflows/rune-hosted-compile.yml`：托管 Windows 跑 `check.sh`，
   Linux / macOS 跑 `cargo check`，均标记 `continue-on-error` 作为诊断；保留
   `rune-compile.yml` 自托管作业为正式发版门禁；
3. 文档记录托管作业的适用范围与首次失败排查路径。

**验收**

- 本地执行 `bash scripts/fetch-rune-snapshot.sh --check` 0（使用已有快照）；
- 临时目录真实浅克隆固定 commit 成功，输出 commit 与 lock 指纹；
- workflow YAML 解析通过；
- 不改变现有 `rune-static` 与自托管 release 作业。

**边界**：托管 runner 的首次真实运行需推送后观察，本轮只保证脚本与接线可复现；
macOS/Linux 真机验收仍按外部清单执行。

### S4 启动性能画像与首帧收口（预计 3h）

**交付**

1. 用 `QRAFT_RUNE_TIMING=1` 对 release 构建做 3 轮阶段采样，拆分
   `app-init` / 主题 / 标题栏 / 侧栏 / 欢迎页 / 首帧；
2. 针对占比最高且可控的应用内阶段做优化（懒初始化、缓存复用、减少首帧布局），
   每项优化附前后读数；
3. 目标：应用内首帧 ≤300ms；若平台层占比导致不可达，给出阶段分解与决策记录，
   不以「已完成」掩盖。

**验收**

- release 构建 0；3 轮读数与产物哈希入库到验收文档；
- WorkingSet ≤128MB（Argus 同机 128.3MB；Private Bytes 另记）、空闲 CPU ≤1%；
- 优化项均有代码与读数前后对照；无优化则明确不改并说明证据。

**复现命令**

```bash
cd apps/desktop-rune
QRAFT_RUNE_TIMING=1 QRAFT_RUNE_TIMING_FILE=%TEMP%/rune-timing.log \
  ./target/release/qraft-rune.exe --snap %TEMP%/rune-perf.png --scene welcome --frames 1
# 外部可见 / RSS / 空闲 CPU（同机三轮）
powershell -ExecutionPolicy Bypass -File ../../scripts/gpui-argus-perf.ps1 \
  -Exe ./target/release/qraft-rune.exe -ProcessName qraft-rune -Rounds 3 -IdleSeconds 10
```

### S5 终门禁、发版制品与文档（预计 3h）

**交付**

1. Rune：`check.sh`、46 工具冒烟 ×2、parity `--release`；
2. GPUI / workspace / Tauri 薄壳 / 前端 CI 等价门禁；
3. `release.mjs --skip-audit`（或完整预检）→ `package.mjs` → `verify-portable.mjs`；
4. 验收文档 `20-round32-verification.md`、README、账本回填；
5. 分支合并 `main`，工作区干净。

**验收**

- 全部命令退出码 0；
- 便携包 zip 内含 exe / README / VERSION / SBOM，SHA-256 复验一致；
- 解压产物启动冒烟 0；
- 46 工具冒烟连续两轮 `FAIL 0`。

## 2. 本轮不做（书面边界）

| 项 | 原因 | 下一步 |
| --- | --- | --- |
| macOS / Linux 发布 | 无真机与对应 rune 快照验证；托管编译仅诊断 | 外部清单 + 首次真机验收 |
| 安装器 / 代码签名 / 公证 | 无证书与公证环境 | 证书采购后接 CI |
| 屏幕阅读器验收 | 需 NVDA / 讲述人真机 | 按 a11y 清单执行 |
| Office 版式还原 | 等价重写 Word/PPT 渲染器，独立立项 | 保持只读 + 段落写回 |
| LSP / Minimap | 需语言服务与自绘视图，独立立项 | 编辑器后续批次 |
| PDF 页面渲染以外的编辑 | 表单/标注已落地；页面内容编辑需完整编辑器 | 按产品决策 |

## 3. 时间与提交

| 阶段 | 预估 | 提交信息 |
| --- | --- | --- |
| S0 | 0.5h | `feat(rune): 第三十一轮第三批（Cron/IP/PDF/正则/Office 写回）` 等分笔 |
| S1 | 3h | `feat(rune): 文本编辑器支持括号配对与代码折叠` |
| S2 | 2h | `feat(parity): 三壳能力矩阵与定期对标报告` |
| S3 | 2h | `ci(rune): 托管 runner 快照拉取与编译诊断` |
| S4 | 3h | `perf(rune): 启动阶段画像与首帧优化` |
| S5 | 3h | `docs(rune): 第三十二轮验收与发版复验` |

每阶段完成即提交；阶段之间保持 `check.sh` 通过。全部完成后合并 `main`。
