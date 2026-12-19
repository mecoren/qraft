# Rune 第 49 轮最新 dev 快照升级与端到端交付验收（2026-12-20）

> `desktop-rune` 0.3.8 · 基线 `main @ 8999db7`（第 49 轮执行期间并行会话合入 mobile-cmp 1.5.0 / NSH 能力，
> 本分支每步同步 `main`）
> 快照：`anomalyco/rune` `dev @ a2c59a478a24bd14e40f8fa09a563a23b5135cd9`（2026-12-20 04:59 +1100，
> 相对上轮 `30689d802e` 共 +20 提交；同日 GitHub `refs/heads/dev` 最新）
> 快照 `Cargo.lock` SHA-256：`f22fd419ae0cf82734c787b08db1ad4b57bd1bdef18aa52d02711b894753c574`；
> 应用 `Cargo.lock` 5228 行（sha256 `e6e548a27d2d2d675cdf31f04776bed9befdaf201552a677b86d5f3ff0c1a341`，本轮无变化）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | rune / rune-kit 升级到 GitHub `anomalyco/rune` `refs/heads/dev` 最新 `a2c59a478a`（较上轮 `30689d802e` +20 提交）；申请上游未改 `Cargo.toml` 特性定义与 workspace lock，本壳保留裁剪特性并显式声明直接使用的 `virtual-list` |
| 构建与测试 | `bash scripts/check.sh` 连续两轮退出 0：**531 passed / 0 failed / 2 ignored**（较第 48 轮 +2 用例：`pdf_continuous_virtual_rows_mount_bounded_window`、`multipage_pdf_fixture_helper_builds_requested_pages`）；`fetch-rune-snapshot.sh --check` commit 与 lock sha 一致 |
| 静态门禁 | `node scripts/check-rune-parity.mjs --release` **23/23** 通过（tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0）；`--write` 刷新 `parity-report.md`；`scripts/check-rune-installer.mjs` OK（扩展名 40，ProgID Qraft.Rune）；`node scripts/release.mjs --check` 通过 |
| 功能对齐 | 46 工具与 Tauri 参考壳逐项一致（目录/分发/文档工具 46/46）；抽样核对 JSON 格式化、文本比较、重复检测、文件夹分析的配置项与 Tauri 一致；修正 README 末尾过时的「尚未实现」登记（本地文件历史与标签对比、比较多标签/交换两侧、重复检测表/TSV、文件夹报告、搜索字段索引/逐文件替换、剪贴板粘贴、单实例文件转发均已在源码落地） |
| UI / 交互修复 | 暗色场景下右上角窗控符号由近乎不可见变为清晰：`view` 中显式 `cx.caption_color(theme.foreground)`，使窗控配色始终跟随当前主题（含 headless 场景与系统配色切换） |
| 虚拟列表回归 | 大文件只读视图（300 行）有界挂载断言：仅挂载可见窗口（0 < mounted < 120）且远端行 `large-line-299` 不在树中；PDF 连续模式（60 页）仅挂载 `pdf-page-0/1`（0 < mounted < 20）且 `pdf-page-59` 不在树中；新增多页 PDF 夹具 |
| 无头与视觉 | `1200×800` 全量 52/52 场景截图非空（135,704–592,082 B）；窄宽矩阵 24/24（900×640 / 800×600 × 12 场景）非空；用 `--at 2 --settle` 补采 `pdf`/`pdf-continuous`/`pdf-form`/`pdf-mark`/`office` 与 `markdown-math`（`--realtime`）核对：PDF 页面位图与文本面板、Office DOCX 解析、KaTeX 公式均真实渲染；本轮改动涉及 `dark`/`light`/`welcome`/`settings-tools`/`extensions`/`editor-large`/`markdown-tabs`/`palette`/`search`/`compare`/`about` 逐张核对 |
| 生产交付 | `cargo build --release --locked --no-default-features` 退出 0（63m48s，并行会话占满 6 核）；exe **75,620,352 B（72.12 MiB）** sha256 `84dd481b…`；`package.mjs` 产出便携 zip **30,354,657 B（28.95 MiB）** sha256 `8b7b7922…`、SBOM **526 组件**；`verify-portable --require-clean` **5/5 OK**；真窗性能 3 轮中位 external **124ms** / firstFrame **59.8ms** / RSS **70.66MB** / idle CPU **0%**、单进程，预算全部满足 |

## 2. 最新 dev 快照升级（`ed4e5fe` → merge `ec7c164`）

- `.refs/rune` 从 `30689d802e` 切到 `a2c59a478a`（2026-12-20 04:59:52 +1100，GitHub `refs/heads/dev` 当前最新）。
  本轮 20 提交主要是上游 EG1-PR5 空间渲染对齐批次与虚拟列表/焦点修复：
  - `perf(render)` 粘性 SpatialTree 裁剪窗口、平滑滑动纯滚动、软淡出对齐、NO_CLIP 作用域字形裁剪
    （`#10330` / `#10337`）；`perf(render)` 持久化逐 chunk GPU 上传切片（上轮快照已含 `#10324` 的后续修正）；
  - `fix(runtime,paint)` spatial 偏移在 a11y / input / native_view / rest 可见性、drawn 读取与命中
    geometry 的一致性（`#10352`–`#10362`）；
  - `perf(virtual-list)` 限制 VirtualFill instant-pose 跨度、共享预算与显式 overscan 尾部（`#10321`）；
  - `fix(runtime)` 离屏虚拟化非输入控件焦点保持（`#10349`）；`fix(paint-keep)` 分数缩放吸底（`#10329`）；
  - Web 路径的 CJK/全角标点宽度、IME preedit 光标与构建脚本修正（不影响本壳桌面目标）。
- 上游 `crates/rune/Cargo.toml`、`crates/rune-kit/Cargo.toml` 特性定义与 workspace `Cargo.lock` 无变化；
  应用 `Cargo.lock` 维持 5228 行。无需新增或改动依赖。
- 同步改动：`Cargo.toml` 快照注释 → `a2c59a478a`；`scripts/fetch-rune-snapshot.sh` 固定 commit →
  `a2c59a478a24bd14e40f8fa09a563a23b5135cd9`；README 快照日期与提交跨度更新。
- 实测快照指纹：`bash scripts/fetch-rune-snapshot.sh --check` 输出 commit `a2c59a478a…`、lock sha256
  `f22fd419…` 一致。
- `cargo check --all-targets` 通过（1m40s）；`cargo build` debug 产物重测：`welcome` 503 布局节点 /
  558 字形；`editor-large` 422 节点 / 1795 字形 / 1883 实例（与上轮指纹一致）；`editor-large --tree`
  中 300 行仅挂载 58 个 `large-line-*` 键（虚拟窗口生效）。

## 3. 参考项目审计（refproj/rune · darkline · CodeNomad · opencode）

| 参考 | 观察（2026-12-20 快照） | 本壳对齐结论 |
| --- | --- | --- |
| `refproj/rune`（`dev @ a2c59a478a`） | EG1-PR5 空间渲染批次、虚拟列表填充预算、离屏虚拟行焦点保持；窗口/布局/文本栈均为第一方 crate，特性门控 `virtual-list`、`text-selection` 等可由 `rune-kit-core` 统一启用 | 快照升级到该 commit；`Cargo.toml` 显式声明 `virtual-list`（本壳大文件只读与 PDF 连续页直接调用 `El::virtual_rows`，不依赖 rune-kit-core 的传递启用） |
| `darkline`（`96488165`） | `Sidebar::new().virtual_rows(...)` 渲染大纲/图层/页面列表；`is_reduced_motion()` 贯穿阅读/演示视图；`CpuFirst::Only` 可通过开关切换 | 本壳继续使用 `CpuFirst::Only`（AMD DX12 驱动空闲空转规避）；`reduced_motion` 由 runtime 的 opacity/press 轨道降级 + 侧栏 167ms 动画短路；无需新增抽象 |
| `CodeNomad`（`5bc4ac9de`） | `virtual_rows_version` 驱动缓存失效；回归测试断言 200/400 行里只构建/挂载可见窗口；`rt.set_system_reduced_motion` 双态测试；`is_headless()` 绕过单实例；按需裁剪 rune 特性 | 采用其「有界挂载」断言模式，为大文件只读与 PDF 连续页补回归测试；本壳已有 `is_headless()` 与特性裁剪 |
| `opencode`（`8fc3c8b92f`，桌面固定 rune rev 并逐特性注释理由） | 懒填充时间线 overscan、窗口化长 Markdown、静止共享淡出轨道不进入工作区戳、限制并发解码 worker | 本壳 `virtual_overscan(1.0, 0.5)` 保持前沿一屏/后沿半屏；虚拟列表版本键已使用；无需引入新依赖或额外调度层 |

审计未发现需要新增依赖、抽象层或重构的项；本轮落地快照升级、显式特性声明、窗控配色修复与虚拟窗口回归。

## 4. 功能与文档对齐（`781b7e6` → merge `5cb832c`）

- README「已知边界」末条原称「编辑器本地文件历史弹窗与标签对比、文本比较多文档标签与交换两侧、重复检测结果表/TSV 导出、文件夹分析结构化报告区、全局搜索字段索引/锚点/逐文件替换、图片工具剪贴板粘贴、单实例文件转发尚未实现」。源码核对这些能力均已存在：
  - 编辑器本地历史：`ui/editor_history.rs`、`tools/editor.rs`（`FileHistoryStore`、`compare_history`、`restore_history`、`request_clear_history`、`compare_selection` 标签对比）；
  - 文本比较：`ui/tool_panel.rs` `compare_tabs_strip`、`tools/compare.rs` `swap_sides`、`compare_tabs` 状态；
  - 重复检测：`tools/run.rs` `build_duplicates` / `DuplicateTable` + `ui/tool_panel.rs` 结果表 / 统计 / TSV 导出；
  - 文件夹分析：`folder_report` 状态 + `ui/tool_panel.rs` `folder_report_card`；
  - 全局搜索：`ui/search.rs` 字段索引（`tools::fields::flat_fields`）、游标锚点、`replace_file_button` / `replace_all`；
  - 图片剪贴板粘贴：`app.rs` `paste_clipboard_image`；
  - 单实例文件转发：`main.rs` `rune::single_instance` + `app.rs` `on_open_args` / `open_launch_args`。
- 已将 README 末条改写为「剩余差异仅限上游 `CodeEditor` 绘制钩子与既有 Monaco/PDF/Office 能力边界」，与源码一致。
- Tauri 选项抽样：`JsonFormatter`（视图/缩进/键排序/压缩/实体/JSONPath-JMESPath）、`TextCompare`（忽略大小写/空白/行尾、多标签/交换/导出补丁）、`DuplicateDetector`（行/子串、参数、三种去重策略、忽略大小写/空白/空行、统计不重复项、TSV）、`FolderAnalyzer`（扫描/搜索、隐藏项、正则/忽略大小写、扩展名、深度）均与 Rune `fields.rs` 声明对齐；工具目录 46/46 由 `check-rune-parity` 与 `every_tool_opens_and_renders` 覆盖。

## 5. UI / 虚拟列表回归（`915e18a` → merge `10355cb`）

- **窗控配色**：`app.rs::view` 在取得当前主题后调用 `cx.caption_color(theme.foreground)`。rune 自绘窗控默认按 window color scheme 取黑/白；headless `dark` 场景直接注入 `palette = Obsidian` 而窗口 scheme 仍为初始 Light，导致右上角 `— □ ×` 为深色符号叠在深色背景上几乎不可见。显式设置后 `dark` 截图窗控为清晰浅色，`light` 保持深色，与方向一致。
- **虚拟列表有界挂载测试**：
  - `app_tests::large_file_view_renders_rows_and_search_hits` 新增：统计 `large-line-*` 挂载数量满足 `0 < mounted < 120`（300 行场景实测 58），且 `large-line-299` 不在树中；
  - `tools::documents::tests::pdf_continuous_virtual_rows_mount_bounded_window` 新增：构造 60 页 PDF 夹具，连续模式仅挂载 `pdf-page-0`/`pdf-page-1`（`0 < mounted < 20`），`pdf-page-59` 不在树中（侧栏页面列表 `pdf-page-image-*` 不参与虚拟行计数）；
  - `multipage_pdf_fixture_helper_builds_requested_pages` 自检多页夹具；`minimal_pdf_bytes()` 复用多页夹具实现（1 页）。
- 定向运行：`cargo test pdf_continuous` 3 passed；`cargo test large_file_view_renders_rows_and_search_hits` 1 passed；随后全量 `check.sh` ×2 覆盖 531 用例。
- 风格复核：未改变既有 Linear 主题、圆角、间距与动效节奏；无新增依赖、无新增状态。

## 6. 门禁与产物

### 6.1 全量门禁

```text
check1.log: test result: ok. 531 passed; 0 failed; 2 ignored; finished in 25.57s  (FIRST_EXIT=0)
check2.log: test result: ok. 531 passed; 0 failed; 2 ignored; finished in 10.22s  (SECOND_EXIT=0)
rune parity: tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · release 23/23 — 通过
check-rune-installer: OK（扩展名 40，ProgID Qraft.Rune，exe qraft-rune.exe）
release --check: 静态接线通过（未编译）
```

### 6.2 无头截图矩阵

- `1200×800`：52/52 场景非空，体积 135,704–592,082 B；`--snap` 逐场景独立数据目录执行。
- 窄宽：`900×640` 与 `800×600` × 12 场景（welcome / base64 / json / markdown-tabs / markdown /
  settings / settings-tools / about / palette / search / editor-large / compare）共 24/24 非空。
- 异步场景补采（`--at 2 --settle`，`markdown-math` 加 `--realtime`）：`settled-pdf.png`（页面位图 +
  文本面板）、`settled-pdf-continuous.png`、`settled-pdf-form.png`、`settled-pdf-mark.png`、
  `settled-office.png`（DOCX 932 B，`Qraft Office sample`）、`settled-markdown-math.png`（KaTeX 积分公式
  真实排版）逐张核对通过。
- 本轮改动相关截图逐张核对：`welcome`、`dark`（窗控清晰）、`light`、`settings-tools`、`extensions`、
  `editor-large`、`markdown-tabs`、`palette`、`search`、`compare`、`about`、窄宽 `narrow-editor-large`。

### 6.3 Release 构建与便携包

- 构建命令：`cargo build --release --locked --no-default-features`，退出 0，耗时 63m48s（机器 6 核 12 线程
  被并行会话占满，构建期间系统负载 100%，耗时长于第 48 轮的 24m33s）。
- exe：`target/release/qraft-rune.exe` **75,620,352 B（72.12 MiB）**，sha256
  `84dd481b9b15b049694ce47b5e55c187e319e4ae3c0b08c45efeb62f52d8530f`；FileVersion 0.3.8。
- 便携包：`dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **30,354,657 B（28.95 MiB）**，sha256
  `8b7b792222ee3753a90f8ee48713563bad0bffe4e48ec4a01f701a11e4c8bf9b`；`dist/qraft-rune-sbom.cdx.json`
  526 组件；`dist/rune-portable-v0.3.8/VERSION.txt` 记录 `git b7e8fff`、`rustc 1.99.1`、快照指纹
  `f22fd419…`。
- 复验：`node scripts/verify-portable.mjs --require-clean` 在干净 checkout 上输出 5 条 OK
  （zip SHA-256 / 条目 4/4 无目录壳 / exe FileVersion 0.3.8 / VERSION 版本-git-快照-rustc 齐全 /
  SBOM 526 组件 serial 与元数据一致），`verified: ok`。

### 6.4 真窗性能（release）

- 命令：`powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -RuneExe apps/desktop-rune/target/release/qraft-rune.exe -JsonOut dist/rune-r49/rune-perf-r49.json`
- 3 轮读数：

| 轮次 | external (ms) | firstFrame (ms) | rssTree (MB) | idleCpu (%) | procs |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 3642 | 91.1 | 70.38 | 0.16 | 1 |
| 2 | 124 | 59.8 | 71.94 | 0 | 1 |
| 3 | 76 | 36.6 | 70.66 | 0 | 1 |
| 中位 | **124** | **59.8** | **70.66** | **0** | **1** |

- 预算门禁（firstFrame ≤ 550ms / RSS ≤ 100MB / idle CPU ≤ 1%）全部满足；exe 72.12 MB。
- 环境注记：采样前系统负载 100%（release 构建与并行会话刚结束），采样后降至 15%；第 1 轮
  external/firstFrame 受瞬时负载影响偏高，中位以 3 轮计，仍满足预算。

## 7. 复现命令

```bash
cd apps/desktop-rune
bash scripts/fetch-rune-snapshot.sh --check              # commit a2c59a478a + lock sha f22fd419…
bash scripts/check.sh                                   # fmt + clippy -D warnings + test（531 passed / 2 ignored）×2
cargo check --all-targets
cargo build --release --locked --no-default-features    # 发布构建，不编入 tooling
node scripts/package.mjs                                # 便携 zip + sha256 + SBOM
node scripts/verify-portable.mjs --require-clean
cd ../.. && node scripts/check-rune-parity.mjs --release --write
# 无头矩阵：QRAFT_RUNE_DATA_DIR=<tmp> target/debug/qraft-rune.exe --snap <out>.png --scene <scene>
#   （52 场景 1200×800；窄宽 QRAFT_RUNE_SNAP_SIZE=900x640 / 800x600 × 12 场景；
#    异步场景加 --at 2 --settle，markdown-math 加 --realtime，pdf/office 设 QRAFT_RUNE_PDF_SAMPLE /
#    QRAFT_RUNE_OFFICE_SAMPLE）
```

## 8. 边界与遗留（如实登记）

- 未改 Tauri 参考壳（冻结）；GPUI / NSH / mobile-cmp 由并行会话维护，本轮未越界修改（仅按流程同步
  `main` 并保证 Rune 门禁独立全绿）。
- 既有书面边界不变：上游 `CodeEditor` 绘制钩子（Minimap / 吸顶 / 参考线 / 补全）与 LSP、Office 版式还原、
  Markdown WYSIWYG、PDF CMap/CJK、仅 Windows x64、签名/公证、NVDA/IME 真机等外部阻断项未在本轮伪装完成。
- 本轮未重新打包 NSIS 安装器（沿用脚本与对账校验通过，便携包为完整复验对象）；未运行跨平台实机验证。
- `docs`/`README` 的既有功能边界与 Tauri 差异描述保持原口径，仅修正已过时的「尚未实现」登记。
