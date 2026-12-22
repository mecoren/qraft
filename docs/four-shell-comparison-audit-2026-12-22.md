# Qraft 四壳对比分析独立核验版：Tauri / GPUI / Rune / NSH

> 快照时间：**2026-12-22 13:36 +08:00** · 仓库：`mecoren/qraft` · 版本 0.3.8
> 代码基线：`HEAD 0fe208a`（2026-12-22 08:23，main）+ 工作区在研改动（未提交、未进构建产物，不计分）
> 产物基线：以核验时磁盘上实际存在的 release 产物与性能 JSON 为准；不引用不存在或无法复现的产物数字。
> 复算脚本：`node scripts/four-shell-audit-check.mjs`（或 `--json`），权重、分项分、折算与总分同源校验。
> 与同日早先生成的 `docs/four-shell-comparison-2026-12-22.md` 的差异及原因见 §1.3；本文件是独立核验结果。

## 模块 1 · 填写说明

1. **评分对象**：Qraft 四壳当前交付状态与当前代码能力（Tauri v2 参考壳、GPUI 原生壳、Rune 原生壳、NSH TSX+Rust 壳），不是框架理论上限。Tauri 自 2026-12-19 起冻结为参考实现。
2. **源码与产物分开取证**：
   - UI 能力、功能覆盖：以 `HEAD` 已提交源码 + 项目既有测试/验收记录为准；验收记录来自当前版本（0.3.8）的 A/B 级证据。
   - 运行时性能、包体、发行闭环：以磁盘上**实际存在的 release exe/zip/Setup 与性能采样 JSON** 为准；验收文档里不存在对应产物的数字不采信。
   - 工作区未提交改动（Rune hover/粘性作用域、GPUI 导入 Rune 偏好、Rune i18n 独立扫描）只列 §1.4，不计分。
3. **评分区间与取档**：每项 1–10 分，分数越高越好，允许 0.5 步进；每项给出“1–3 / 4–6 / 7–8 / 9–10”四档量化门槛，再按统一锚点取整数或半分。半分必须能对应锚点触发条件，否则回到相邻整数。
4. **证据等级**：A = 本轮直接读取/执行的代码、产物、JSON 或检查输出；B = 当前版本项目验收/性能文档记录（本轮未复跑）；C = 官方文档/架构事实。缺 A/B 证据只降不升。
5. **折算规则**：分项折算分 = 原始分 ÷ 10 × 分项权重；维度折算分 = 维度内各分项折算分之和；维度原始均分 = 维度内分项原始分算术平均（仅展示，不用于总分）；总分 = 19 项折算分之和（满分 100）。权重合计 100，维度权重 UI 30 / 功能 40 / 性能 30，由复算脚本强制校验。
6. **日常使用优先级**：**Tauri > GPUI > Rune > NSH**。这是产品定位与权重依据，不与加权得分排序绑定；性能或总分反超不自动改写默认主壳。
7. **不可比边界**：Tauri 启动/内存为历史 B 证据（本地无 release exe，参考壳冻结）；Tauri 热缓存 164ms 为进程→主窗口，GPUI/Rune 为统一协议 external + firstFrame + 整树 RSS，NSH 为单进程 external/RSS，不直接相减排序；签名/公证、macOS/Linux 真机、NVDA/IME 真机仍属外部 gate。
8. **复算命令**：`node scripts/four-shell-audit-check.mjs`；修改脚本内权重/分数后自动校验，权重不等于 100、分项数不符、分数越界或非 0.5 步进将直接报错。

### 1.1 本轮核验的代码与构建产物快照

| 壳 / 版本 | 磁盘上实际最新产物（核验时） | 源码与门禁证据 |
| --- | --- | --- |
| Tauri 0.3.8 | GitHub Release v0.3.8（2026-11-27 发布，API 实测 15 个资产）：Windows x64 Setup **14,467,497 B（13.80 MiB / 14.47 MB）**、Portable zip **16,567,221 B（15.80 MiB / 16.57 MB）**；含 Windows/macOS/Linux × x64/arm64 六平台/架构与 `latest.json`。本地无 release exe。 | 参考壳冻结；`apps/desktop-tauri/package.json` 0.3.8；`.github/workflows/release.yml` 六平台矩阵 + `publish-updater-manifest` + `publish-extras`（SBOM/校验和/灰度回滚文档）。 |
| GPUI 0.3.8 | `dist/gpui-portable-v0.3.8/qraft-gpui.exe` **70,223,872 B（66.97 MiB）**，mtime **2026-12-21 16:03:22**；便携 zip **24,970,428 B（23.81 MiB）**（同为 12-21 封包，exe 未变）；Setup 18,031,313 B 为 2026-12-16 旧档包。**磁盘上不存在** 70,628,352 B exe、25,131,457 B zip 或 `dist/perf-2026-12-22-gpui.json`。 | 源码已升级 gpui-kit 1.1.0（官方 gpui 0.3.0）并恢复 5 档字号/字重（`9c34e77`）；但现有 exe 早于该源码，属**产物滞后**。本轮复跑：`check-gpui-parity --release` 18/18；`check-gpui-ledger --strict` 1267 行 712 已实现/399 降级/156 砍掉；`check-gpui-tools` 46/46；`check-gpui-budgets --exe/--zip --strict` 通过；`check-gpui-release-assets` **失败**（缺 `dist/Qraft-GPUI-0.3.8-SHA256SUMS.txt`）。 |
| Rune 0.3.8 | `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **31,754,380 B（30.28 MiB）** + `.sha256`；`dist/rune-portable-v0.3.8/qraft-rune.exe` **78,819,840 B（75.17 MiB）**；Setup **23,718,428 B（22.62 MiB）**；SBOM 526 组件；VERSION 记录 git 0fe208a、rune 快照 lock sha `b60b184d…`。 | 第 58 轮最新 dev `9c801146bf` 构建；本轮复跑 `check-rune-parity --release`：工作区脚本 **24/24**（含在研独立 i18n 扫描），HEAD 交付口径为 23/23；`check-rune-i18n.mjs` 通过（1270 条 bi + 21 处动态转换）。验收记录 B：`check.sh` ×2 613 passed / 2 ignored、69×1200×800 + 69×800×600 截图 138/138 非空、verify-portable 5/5。 |
| NSH 0.3.8 | `dist/nsh/Qraft/Qraft.exe` **81,513,984 B（77.74 MiB）**、便携 zip **32,868,005 B（31.35 MiB）**、更新归档 44,076,880 B、SBOM 465 组件；`bundle.nshc` **735,539 B**，mtime **2026-12-21 17:03**，VERSION `built 2026-12-21T09:09:08Z`。**该包早于第 56 轮 TSX 改动**（JSON/文本比较多文档、搜索增强、词级补全、可访问性；提交时间 2026-12-22 01:09–03:00）。**磁盘上不存在** 81,452,032 B exe、32,857,711 B zip、34,007,302 B 更新归档或 `dist/perf-2026-12-22-nsh.json`。 | 源码 HEAD 已含第 56 轮功能；文档 B：隔离 `nsh test` 304 passed、parity 13/13；本轮复跑 `check-nsh-parity` **12/13**（唯一失败为当前 PATH 无 nsh 0.10.1 CLI，其余 12 项通过）；`check-nsh-release-assets --dir dist/nsh` PASS（针对旧包）；外部 `nsh-release-closure` BLOCKED。 |

### 1.2 本轮实际核验动作与性能读数

| 项目 | 本轮读数 / 输出 | 来源与口径 |
| --- | --- | --- |
| GPUI 性能（实际最新 exe，12-21 构建） | 3 轮：external 931 / 483 / 516ms（中位 **516ms**）；firstFrame 544 / 519 / 554ms（中位 **544ms**，≤550ms 门禁内余 6ms）；RSS 81.2 / 79.6 / 79.6MB（中位 **79.6MB**）；idle CPU 0.16 / 0 / 0%（中位 **0%**） | `dist/perf-verify-2026-12-22-gpui-actual.json`（10:54 采样，实际 exe 为 12-21 包；文件未记录负载）。旧报告声称的 528/466ms、69.1MB、0.31% 无对应 JSON，不采用。 |
| Rune 性能（第 58 轮 release） | 3 轮：external 442 / 61 / 78ms（中位 **78ms**，首轮 442 为冷扫）；firstFrame 28.3 / 28.9 / 29.9ms（中位 **28.9ms**）；RSS 71.42 / 71.58 / 71.20MB（中位 **71.42MB**）；CPU 0 / 0 / 0% | `dist/perf-verify-2026-12-22-rune-actual.json`（10:56，负载 22%→28%）；另一份 `dist/perf-2026-12-22-rune.json`（08:09，负载 4%→12%）为 60ms / 30.6ms / 71.56MB / 0%，同样满足预算。 |
| NSH 性能（实际最新旧包） | 3 轮 startup 700.4 / 317.4 / 311.3ms（中位 **317.4ms**）；RSS 86.18 / 83.64 / 83.36MB（中位 **83.64MB**）；CPU 0 / 0 / 0% | `dist/perf-verify-2026-12-22-nsh-actual.json`（10:55 复测，exe 81,513,984 B）。旧包运行数据，不含第 56 轮 TSX 改动。 |
| 静态门禁 | GPUI parity 18/18、Rune parity 24/24（工作区在研版，HEAD 口径 23/23）、NSH parity 12/13（仅 CLI 版本检查失败）、`check-rune-i18n` 通过、外部 gate PASS 0 / BLOCKED 13 与声明一致 | 本轮直接运行 |
| 发布资产检查 | `check-nsh-release-assets` PASS（旧包）；`check-gpui-release-assets` FAIL（缺 GPUI SHA256SUMS）；GPUI size budget PASS（exe 70.22≤90MB、zip 24.97≤32MB） | 本轮直接运行 |
| 未复跑 | Tauri 无本地 release 产物；GPUI/Rune/NSH 的 cargo/nsh 全量测试与打包未在本轮重跑（仓库有并发构建占用，且文档 B 证据齐全）；Tauri 登记项用 B 证据 | 证据边界 |

### 1.3 对同日早先报告的核验纠正（重要）

早先 `docs/four-shell-comparison-2026-12-22.md` 的结论为 Tauri 89.00 / GPUI 83.40 / Rune 86.70 / NSH 78.60。本轮逐文件核验后确认以下差异：

1. **GPUI 第 56 轮“重建产物”不存在**：报告中的 exe 70,628,352 B、zip 25,131,457 B、`dist/perf-2026-12-22-gpui.json` 均不可在磁盘复核；实际最新 exe 为 12-21 构建 70,223,872 B，实际复测 544ms / 79.6MB / 0%。故 GPUI 启动只按 544ms 压线通过（P1 仍 6 分），投影/包体证据改为实际值（P2 仍 9、P3 证据改为 0% 中位但保留波动余量仍 9、P4 仍 8）。
2. **NSH 第 56 轮“重打包产物”不存在**：报告中的 81,452,032 B / 32,857,711 B / 34,007,302 B 与 346.7ms 无对应产物；实际 dist 是 12-21 17:03 的旧 bundle（早于第 56 轮提交），实际复测 317.4ms / 83.64MB / 0%。功能评分仍按 HEAD 源码与测试记录评估（U2/U4/F2 不变），但发行闭环（F7）与产物方面明确登记滞后。
3. **Tauri 资产单位纠正**：13.80 / 15.80 是 MiB（x64 Setup 14,467,497 B、Portable zip 16,567,221 B），GitHub API 实测 v0.3.8 共 15 个资产、2026-11-27 发布；P4 10 分结论不变。
4. **评分校准 5 处**（按原 1–10 分档规则的严格读取）：
   - **F4 系统集成**：GPUI 9.0→**8.0**、Rune 8.5→**8.0**。9–10 档要求“≥5 平台发布资产”；两者只有 Windows 实测/发布，GPUI 六平台流水线尚未产出 Release 资产，工作流不等于发布资产。
   - **F5 数据契约**：GPUI 10→**8.0**、NSH 10→**8.0**。9–10 档要求“双向兼容/迁移测试”；GPUI 仅 Tauri→GPUI 单向导入/快照，无自有备份导出；NSH 仅与 GPUI 共享格式并合并写回，无用户可见导出/恢复与迁移往返测试；Rune 有带版本校验的导出/导入往返（8.5）。
   - **F7 发行闭环**：GPUI 8.5→**7.5**。`check-gpui-release-assets` 实测失败（缺校验和清单），本地无 GPUI SBOM/发布资产核验，且最新源码未进包；仅达到 7–8 档大部分。
   - 结果：总分由 89.00 / 83.40 / 86.70 / 78.60 修正为 **89.00 / 81.70 / 86.40 / 77.80**（顺序仍为 Tauri > Rune > GPUI > NSH）。

### 1.4 工作区在研改动（未提交、未进构建产物，不计分）

- **GPUI**：`state/prefs.rs` 新增 Rune 备份解析/只读导入（`parse_rune_backup`、版本上限、字段映射、快捷键转换），`ui/settings.rs` + `ui/shell.rs` 新增“从 Rune 导入偏好”设置项与测试；若合并并进包，F5 可从 8.0 重估至 8.5–9.0。
- **Rune**：`tools/editor.rs` + `ui/tool_panel.rs` 新增悬停符号提示（内建文档表、出现次数、`HoverCard` 浮层）与顶部粘性作用域条；若合并并验证，U4 可从 7.5 重估至 8.0–8.5。`scripts/check-rune-i18n.mjs` + parity 新增独立双语缺失扫描（本轮工作区 parity 24/24）；若合并，F6 可从 8.5→9.0。
- **验证状态**：快照时工作区有并行 cargo/rustc 构建进程，未见提交；上述改动仅登记为后续批次，不计入本轮评分与总分。

## 模块 2 · 评分维度定义

| 维度 | 权重 | 定义 |
| --- | ---: | --- |
| UI 表现力（UI） | 30% | 用户能看到、能操作、能读到的界面能力：主题/壳层/富内容/编辑器/可访问性/视觉证据工程；不以工具数量或注册表条数代替界面质量。 |
| 功能覆盖（F） | 40% | 工具与系统能力是否真正可用：目录一致、能力深度、文件与文档工作流、系统集成、数据契约、双语、发行闭环；不以 46/46 注册代替能力平价。 |
| 运行时性能（P） | 30% | 同机 release 构建的用户可感性能与交付成本：冷启动/首帧、全进程树内存、空闲 CPU、包体/平台矩阵、执行路径、重负载/长会话；读数必须注明协议、负载与产物。 |

### 2.1 统一 1–10 分锚点（19 项共用）

| 分值 | 通用判定规则 |
| ---: | --- |
| 10 | 满足该项 9–10 档全部门槛 + A 级证据 + 无已知缺口。 |
| 9.5 | 满足 9–10 档全部门槛 + A 级证据，仅余一个非本地可验证的外部 gate（如签名/公证/NVDA）且未发现缺陷。 |
| 9 | 满足 9–10 档全部门槛，但为 B 级证据、存在波动/样本深度余量，或受外部 gate 限制。 |
| 8.5 | 满足 7–8 档全部门槛，且至少达成一项 9–10 档子门槛。 |
| 8 | 满足 7–8 档全部门槛，未达 9–10 档核心门槛。 |
| 7.5 | 满足 7–8 档主门槛，但有一项子门槛仅部分满足或受产物滞后影响。 |
| 7 | 满足 7–8 档主门槛，但存在一项明确缺口（如缺 LSP/补全/吸顶之一、外部验证未执行）。 |
| 6 | 满足 4–6 档全部门槛，但 7–8 档缺一项以上关键门槛。 |
| 5.5 | 满足 4–6 档全部门槛，并部分达到一项 7–8 档门槛。 |
| 5 | 满足 4–6 档核心门槛，但仍缺一项主要能力。 |
| 4.5 | 仅满足 4–6 档核心门槛，多项能力仍为基础接线。 |
| 4 | 仅满足 4–6 档最低门槛（基础接线/部分可用）。 |
| 3 | 满足 1–3 档全部门槛（基础可用但能力原始）。 |
| 2 | 仅满足 1–3 档部分门槛（明显短板）。 |
| 1 | 对应能力缺失或完全不可用。 |

> 半分只允许对应上表 9.5 / 8.5 / 7.5 / 5.5 / 4.5 的触发条件之一，并在模块 5 写明；不允许凭主观印象跨档加分。

### 2.2 19 项四档量化判定规则

| 子项 | 权重 | 1–3 分 | 4–6 分 | 7–8 分 | 9–10 分 |
| --- | ---: | --- | --- | --- | --- |
| U1 主题与视觉定制 | 4 | 少于 3 套主题或仅单一外观，颜色硬编码，无亮/暗切换 | 2–5 套主题或仅亮/暗两态；语义 token 不完整，缺自定义强调色或字号/字重设置 | 5 套以上预设 + 亮暗 + 自定义强调色 + 字族/字号/字重；缺 System/7 套完整矩阵或存在生成物缺口 | 7 套主题 + 系统/亮暗 + 自定义实时取色 + 字族/字号/字重 + 语义 token 与参考一致 + 生成物校验 |
| U2 壳层与信息架构 | 6 | 缺侧栏/命令面板/设置等核心壳层 | 五页可用，但缺全局搜索/popout/快捷键/历史/扩展中的多项 | 五页 + 命令面板 + 全局搜索 + popout + 快捷键；存在跨窗状态同步/快捷键覆盖等单项缺口 | 全壳层 1:1，含菜单键盘操作、popout 状态回写、历史/扩展/Toast/剪贴板检测 |
| U3 富内容渲染 | 7 | 纯文本，无文档渲染 | 仅 PDF 位图或 Office 只读、Markdown 源码+预览，缺表单/标注/版式 | PDF 位图+表单/标注+提取/合并、Markdown Mermaid/KaTeX、Office 可编辑但无版式还原；仅基础 WYSIWYG 或无 WYSIWYG | 完整 WYSIWYG + 完整 HTML + Mermaid/KaTeX + PDF 表单/标注/提取/合并 + Office 版式还原 |
| U4 编辑器体验 | 7 | 纯 textarea | 语法高亮 + 查找替换 + 多光标；缺折叠/补全/大文件 | + 折叠/大文件只读 + 缩略图/补全/hover/吸顶中的部分能力；LSP 仍未实现 | Monaco 级：LSP/语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件 |
| U5 可访问性与输入 | 3 | 无可访问性树/键盘路径，IME 未验证 | 有 AccessKit/role/label 接线，但 NVDA/IME 清单未执行；键盘路径部分 | DOM/ARIA + 原语键盘语义，NVDA 未执行；焦点环/高对比/缩放有证据 | NVDA + IME + 高对比 + 缩放全部实测通过 |
| U6 视觉/交互保真证据 | 3 | 无视觉基线 | 少量手工截图 | 多页面/多宽度截图 + 静态 parity 检查；无量化阈值 | 参考基线 + 像素/RMSE 阈值 + CI 门禁 + 文本密度校正 |
| F1 工具注册/目录一致 | 5 | 工具注册 <80% | 80–95% | 96–99% | 100% + id/version/i18n 一致性门禁 |
| F2 工具能力深度 | 10 | 多个核心工具不可用/大量 stub | 核心工具可用，但 >50% 子能力降级/砍掉，或关键工作流缺失 | 所有工具可用，30–50% 子能力降级/砍掉，边界有文档 | ≤30% 子能力降级/砍掉，核心工作流完整 |
| F3 文件/文档工作流 | 9 | 纯文本/无文件工作流 | PDF 位图 + Office 只读；无表单/标注/版式 | PDF 表单/标注/提取/合并/多文档标签/连续多页虚拟化 + Office 编辑/多文档 + 大文件 + 文件关联；缺版式/签名编辑 | 全文档工作流：PDF 表单/标注/提取/合并 + Office 版式还原 + 大文件 + 文件关联 |
| F4 系统集成 | 6 | 无更新器/文件关联 | 有更新器或关联之一；无签名/单实例/窗口态 | 更新器 + 验签 + 关联 + 单实例/窗口态；仅 Windows 单平台或端到端验证未闭环 | 更新器 + 验签 + 关联 + 单实例/窗口态 + ≥5 平台发布资产；签名/公证作为外部 gate |
| F5 持久化与数据契约 | 4 | 无持久化/迁移 | 自有配置，无导入 | 自有配置 + 一次性导入/兼容，文档化 | 双向兼容/迁移测试 + 已发布格式不破坏 |
| F6 双语 i18n | 3 | 仅中文 | 中英部分 | 全量中英 + 生成物/目录/关于；存在生成物过期或接线缺口 | 全量中英 + CI 扫描 + 双更新日志 + 文档 |
| F7 发行闭环 | 3 | 无安装器/发版脚本 | 本地构建 + 单一包形态；缺校验/SBOM/更新清单/CI 发版 | 安装器/便携包 + 校验 + SBOM/版本元数据 + CI 发版任务；签名清单/资产校验仍有缺口 | 完整发行闭环：多平台资产 + 签名清单 + SBOM + 资产校验 + 灰度/回滚文档 + CI 门禁 |
| P1 冷启动/首帧 | 7 | >600ms | 300–600ms；在项目 550ms 硬门禁内取 6，超门禁取 5 | 180–300ms | ≤180ms |
| P2 空闲内存 | 6 | >350MB | 200–350MB | 100–200MB | ≤100MB |
| P3 空闲 CPU | 4 | >3% | 1–3% | >0.2–1% | ≤0.2% |
| P4 包体与平台 | 5 | zip >40MB，或仅 1 个平台且无安装器/校验/更新能力 | zip 25–40MB，或仅 1–2 个平台；单平台且 zip 25–40MB 取 4–4.5 | zip 15–25MB 且 ≥3 平台/架构（含 CI），或 zip 20–25MB 单平台 | 安装器 ≤15MB（或 zip ≤16MB）+ ≥5 平台/架构 + 更新器 |
| P5 工具执行路径 | 5 | >500ms@1MB 或 >5ms 小输入 | 100–500ms@1MB 或 2–5ms 小输入 | 30–100ms@1MB 或 0.5–2ms 小输入（端到端） | ≤30ms@1MB 或 ≤0.2ms 小输入，且无 IPC |
| P6 重负载/长会话 | 3 | 内存增长 >2 倍或崩溃/卡死 | 基本稳定但增长明显或存在卡顿 | 长会话稳定，缓存/流式有界，轻微增长 | 多轮长会话 + 大文件/流式虚拟化验证，RSS 增长有界、无回归 |

## 模块 3 · 权重分配依据

- **维度层**：功能覆盖 40 > UI 表现力 30 = 运行时性能 30。Qraft 首先是 46 个工具与文档工作流的生产力工具；UI 是 Tauri 参考壳的核心护城河与每日可见面；性能是原生壳相对 WebView 的核心交换价值。按日常优先级 Tauri > GPUI > Rune > NSH 加权，不按框架偏好。
- **分项层**：单个工具能力深度（F2，10%）与文档工作流（F3，9%）最高；启动（P1，7%）、内存（P2，6%）、壳层（U2，6%）、富内容（U3，7%）、编辑器（U4，7%）、系统集成（F4，6%）为第二梯队；包体/执行路径 5%；主题/数据契约/空闲 CPU 4%；可访问性/视觉证据/i18n/发行闭环/长会话 3%。
- **不按“容易得分”配权**：四壳均已达标的目录一致只给 5%；尚未验证的可访问性给 3%，避免外部 gate 主导总分。

| 维度 | 分项 | 权重 | 分配依据 |
| --- | --- | ---: | --- |
| UI | U1 主题与视觉定制 | 4% | 每天打开工具的第一眼观感，Tauri 参考壳强项；中上权重。 |
| UI | U2 壳层与信息架构 | 6% | 承载全部工具入口与状态切换，缺失直接伤可用性。 |
| UI | U3 富内容渲染 | 7% | Markdown/PDF/Office 是 Qraft 区别于普通 DevToys 的差异化能力。 |
| UI | U4 编辑器体验 | 7% | 文本编辑器是最高频工具之一，补全/折叠/导航直接影响效率。 |
| UI | U5 可访问性与输入 | 3% | NVDA/IME 真机是外部阻塞，role/label 与键盘路径作为基础门槛，中低权重。 |
| UI | U6 视觉/交互保真证据 | 3% | 保证 UI 不回归，但不直接产生新功能，低权重。 |
| F | F1 工具注册/目录一致 | 5% | 46 工具目录是产品边界，门槛项；四壳均已对齐，权重不高但必须校验。 |
| F | F2 工具能力深度 | 10% | 最高权重：用户打开 Qraft 是为了完成具体任务，注册数不等于能力深度。 |
| F | F3 文件/文档工作流 | 9% | PDF/Office/Markdown/大文件/文件关联构成文档交付链路，高频重场景。 |
| F | F4 系统集成 | 6% | 更新器/关联/单实例/窗口态是安装版日常体验的必要条件。 |
| F | F5 持久化与数据契约 | 4% | 数据兼容关系升级与迁移安全，但触发频率低于工具与文档工作流。 |
| F | F6 双语 i18n | 3% | zh-CN 源 / en-US 同步是发布门槛，属质量维度。 |
| F | F7 发行闭环 | 3% | 决定用户能否稳定拿到新版本，但迭代频率低于功能开发。 |
| P | P1 冷启动/首帧 | 7% | 启动速度是原生壳相对 WebView 的核心卖点，每次打开都能感知。 |
| P | P2 空闲内存 | 6% | 全进程树内存决定后台常驻成本，是 Tauri WebView 的主要短板与原生壳核心优势。 |
| P | P3 空闲 CPU | 4% | 影响续航与风扇噪音，相对内存/启动低一档。 |
| P | P4 包体与平台 | 5% | 下载体积与平台覆盖影响分发与安装意愿，低于已安装后的启动/内存体验。 |
| P | P5 工具执行路径 | 5% | 工具执行是核心路径，IPC 往返与小输入延迟影响批量体验。 |
| P | P6 重负载/长会话 | 3% | 影响后台常驻信心，可观测差异小于启动/内存/CPU。 |

## 模块 4 · 评分结果汇总

### 4.1 总分与维度汇总（100 分制）

| 维度（权重） | 指标 | Tauri | GPUI | Rune | NSH | 相对 Tauri 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| UI 表现力（30%） | 6 项原始均分 / 折算 | 8.75 / 27.75 | 7.58 / 23.45 | 8.33 / 25.20 | 7.33 / 23.00 | GPUI 主体对齐未全面（主题仅 Linear 两外观、富内容无 WYSIWYG/Office 版式、可访问性未真机）；Rune 主体对齐未全面（主题/壳层/证据追平，富内容/编辑器/可访问性有差距）；NSH 部分对齐、差距明显（富内容 8.5 最接近，但编辑器/可访问性/视觉证据/主题拖累） |
| 功能覆盖（40%） | 7 项原始均分 / 折算 | 9.93 / 39.70 | 8.36 / 33.45 | 8.64 / 34.45 | 8.29 / 32.65 | GPUI 基本全面对齐、能力深度与发行闭环未完成；Rune 核心对齐、文档版式/跨壳迁移/平台与签名有差距；NSH 部分对齐、工具长尾与发行闭环差距明显 |
| 运行时性能（30%） | 6 项原始均分 / 折算 | 7.25 / 21.55 | 8.50 / 24.80 | 8.92 / 26.75 | 7.58 / 22.15 | Rune 启动/内存/CPU/执行路径/长会话超越，包体/平台明显落后；GPUI 内存/CPU/执行路径/长会话超越，启动压线、包体/平台落后；NSH 仅内存/CPU 超越，启动/包体/平台落后、产物滞后 |
| **100 分制总分** | 加权求和 | **89.00** | **81.70** | **86.40** | **77.80** | 按本项目日常使用优先级排序：Tauri > GPUI > Rune > NSH |

> 得分排序：Tauri 89.00 > Rune 86.40 > GPUI 81.70 > NSH 77.80。产品日常优先级仍为 Tauri > GPUI > Rune > NSH，与得分排序解耦（理由见 §1、模块 6）。
> 以上数字由 `node scripts/four-shell-audit-check.mjs` 复算：UI 27.75+39.70+21.55=89.00；GPUI 23.45+33.45+24.80=81.70；Rune 25.20+34.45+26.75=86.40；NSH 23.00+32.65+22.15=77.80。

### 4.2 分项明细（原始分→折算分）

| 分项 | 名称 | 权重 | Tauri | GPUI | Rune | NSH | 9–10 档门槛 |
| --- | --- | ---: | --- | --- | --- | --- | --- |
| U1 | 主题与视觉定制 | 4% | 10→4.00 | 6→2.40 | 10→4.00 | 8.5→3.40 | 7 套主题 + 系统/亮暗 + 自定义实时取色 + 字族/字号/字重 + 语义 token 一致 + 生成物校验 |
| U2 | 壳层与信息架构 | 6% | 10→6.00 | 10→6.00 | 10→6.00 | 8.5→5.10 | 全壳层 1:1，含菜单键盘、popout 状态回写、历史/扩展/Toast/剪贴板检测 |
| U3 | 富内容渲染 | 7% | 10→7.00 | 7→4.90 | 8→5.60 | 8.5→5.95 | 完整 WYSIWYG + 完整 HTML + Mermaid/KaTeX + PDF 表单/标注/提取/合并 + Office 版式还原 |
| U4 | 编辑器体验 | 7% | 10→7.00 | 8.5→5.95 | 7.5→5.25 | 7.5→5.25 | Monaco 级：LSP/语言服务 + Minimap + 吸顶 + 折叠 + 多光标 + 大文件 |
| U5 | 可访问性与输入 | 3% | 7→2.10 | 4→1.20 | 4.5→1.35 | 5.5→1.65 | NVDA + IME + 高对比 + 缩放全部实测通过 |
| U6 | 视觉/交互保真证据 | 3% | 5.5→1.65 | 10→3.00 | 10→3.00 | 5.5→1.65 | 参考基线 + 像素/RMSE 阈值 + CI 门禁 + 文本密度校正 |
| F1 | 工具注册/目录一致 | 5% | 10→5.00 | 10→5.00 | 10→5.00 | 10→5.00 | 100% + id/version/i18n 一致性门禁 |
| F2 | 工具能力深度 | 10% | 10→10.00 | 8→8.00 | 8.5→8.50 | 7.5→7.50 | ≤30% 子能力降级/砍掉，核心工作流完整 |
| F3 | 文件/文档工作流 | 9% | 10→9.00 | 8.5→7.65 | 8.5→7.65 | 8.5→7.65 | 全文档工作流：PDF 全能力 + Office 版式还原 + 大文件 + 文件关联 |
| F4 | 系统集成 | 6% | 9.5→5.70 | 8→4.80 | 8→4.80 | 7→4.20 | 更新器 + 验签 + 关联 + 单实例/窗口态 + ≥5 平台发布资产；签名/公证为外部 gate |
| F5 | 持久化与数据契约 | 4% | 10→4.00 | 8→3.20 | 8.5→3.40 | 8→3.20 | 双向兼容/迁移测试 + 已发布格式不破坏 |
| F6 | 双语 i18n | 3% | 10→3.00 | 8.5→2.55 | 8.5→2.55 | 10→3.00 | 全量中英 + CI 扫描 + 双更新日志 + 文档 |
| F7 | 发行闭环 | 3% | 10→3.00 | 7.5→2.25 | 8.5→2.55 | 7→2.10 | 多平台资产 + 签名清单 + SBOM + 资产校验 + 灰度/回滚文档 + CI 门禁 |
| P1 | 冷启动/首帧 | 7% | 9→6.30 | 6→4.20 | 10→7.00 | 6→4.20 | ≤180ms |
| P2 | 空闲内存 | 6% | 2→1.20 | 9→5.40 | 10→6.00 | 9→5.40 | ≤100MB |
| P3 | 空闲 CPU | 4% | 6→2.40 | 9→3.60 | 10→4.00 | 10→4.00 | ≤0.2% |
| P4 | 包体与平台 | 5% | 10→5.00 | 8→4.00 | 4.5→2.25 | 4→2.00 | 安装器 ≤15MB（或 zip ≤16MB）+ ≥5 平台/架构 + 更新器 |
| P5 | 工具执行路径 | 5% | 8.5→4.25 | 9.5→4.75 | 9→4.50 | 8→4.00 | ≤30ms@1MB 或 ≤0.2ms 小输入，且无 IPC |
| P6 | 重负载/长会话 | 3% | 8→2.40 | 9.5→2.85 | 10→3.00 | 8.5→2.55 | 多轮长会话 + 大文件/流式虚拟化验证，RSS 增长有界、无回归 |

> 折算公式：原始分 ÷ 10 × 权重。例：F2 权重 10，原始分 8.0 → 8.00；U3 权重 7，原始分 8.0 → 5.60。

### 4.3 权重与折算复算校验

- 权重合计 **100**；维度权重：UI 表现力 30 / 功能覆盖 40 / 运行时性能 30；分项数 6 / 7 / 6 = 19。
- 各壳维度折算：Tauri 27.75 + 39.70 + 21.55 = **89.00**；GPUI 23.45 + 33.45 + 24.80 = **81.70**；Rune 25.20 + 34.45 + 26.75 = **86.40**；NSH 23.00 + 32.65 + 22.15 = **77.80**。
- 复算脚本已校验：权重和、维度分项数与权重、分项 id 唯一、分数范围 1–10、0.5 步进全部通过；`--json` 可机读。

### 4.4 分维度结论

- **UI 表现力（30%）**
  - **GPUI：主体对齐、未全面对齐；无维度超越。** 23.45/30。壳层 10、视觉证据 10 与 Tauri 持平，编辑器 8.5 接近 Monaco 级（仅缺 LSP）；但主题受 Linear 单设计语言限制（两外观 + Custom accent；5 档字号/字重仅在源码，旧 exe 未含）、富内容 7.0 缺 Markdown WYSIWYG 与 Office 版式、可访问性 4.0 且 NVDA/IME 未走查。差距集中在富内容渲染引擎与主题矩阵，属结构性/设计取舍差距。
  - **Rune：主体对齐、未全面对齐；无维度超越。** 25.20/30，为原生壳最高。主题 10、壳层 10、视觉证据 10 与 Tauri 持平；富内容 8.0（基础 WYSIWYG + PDF 搜索/缩放 + Office 大纲/幻灯片/表格）、编辑器 7.5（Minimap/折叠/词级补全/查找，缺 LSP/hover/吸顶；hover/吸顶在研未计）；可访问性 4.5（角色/标签/焦点归还多，但 NVDA/IME 未验证）。差距集中在完整 TipTap 能力、Office 版式、编辑器语义能力与真机无障碍。
  - **NSH：部分对齐、差距明显；无维度超越。** 23.00/30。富内容 8.5 最接近 Tauri（TipTap 级 WYSIWYG），壳层 8.5、主题 8.5 次之；编辑器 7.5、可访问性 5.5、视觉证据 5.5 明显拖累。且第 56 轮 UI（工具栏换行、TabStrip 角色、词级补全）尚未进入 `dist/nsh` 旧包，实际可下载产物滞后于源码。
  - 相对 Tauri，没有壳体达到“全面对齐 + 局部超越”；Rune 与 GPUI 属于“主体对齐未全面”，NSH 属于“部分对齐、差距明显”。

- **功能覆盖（40%）**
  - **GPUI：基本全面对齐、能力深度与发行闭环未完成；无维度超越。** 33.45/40。F1 目录 10、F6 双语生成表 8.5、F3 文档 8.5、F2 能力 8.0；但能力台账 1267 行中降级+砍掉占 43.8%（555/1267），F4 只有 Windows 实测、六平台资产未真正发布（8.0），F5 仅单向导入/快照（8.0），F7 缺校验和清单/SBOM 本地资产核验且最新源码未进包（7.5）。
  - **Rune：核心对齐、结构长尾与平台/签名有差距；无维度超越。** 34.45/40，为原生壳最高。F1 10、F2 8.5、F3 8.5、F5 8.5（版本化偏好导出/导入 + 兼容 Tauri/GPUI 读取）、F6 8.5（在研独立扫描可升 9）、F7 8.5（SBOM/SHA256/verify-portable 5/5/CI）；扣分在 F4 仅 Windows x64（8.0）、Office 版式/完整 WYSIWYG/完整台账缺失、外部签名与 NVDA/IME 未闭环。
  - **NSH：部分对齐、工具长尾与发行闭环差距明显；无维度超越。** 32.65/40。F1 10、F6 10 已对齐；F3 8.5 文档工作流接近；但 F2 7.5（Markdown 图片粘贴资源/打印、编辑器 Minimap/吸顶/hover/括号着色、JSON per-doc 缩进、独立能力台账缺失）、F4 7.0（更新公钥/密钥未配置、无真实 Release E2E、无安装器在 dist）、F5 8.0（无用户导出/恢复）、F7 7.0（旧包早于第 56 轮源码，签名/发行闭环未完成）。

- **运行时性能（30%）**
  - **Rune：总量超越、非全面超越。** 26.75/30，高于 Tauri 21.55。启动/首帧 10（28.9ms/78ms external，三平台统一口径中最低）、内存 10（71.42MB）、CPU 10（0%）、长会话 10、执行路径 9（与 GPUI 共用 qraft-core，无 IPC；未单独复跑 bench，B 证据）；但包体/平台 4.5（zip 30.28MiB、单平台、Setup 22.62MiB）明显落后，属于“速度/内存压倒性优势 + 分发维度短板”。
  - **GPUI：局部超越、非全面超越。** 24.80/30。内存 9（79.6MB）、空闲 CPU 9（中位 0%、保留波动余量）、执行路径 9.5（小输入 0.09–0.12ms，1MB 37.3ms，无 IPC）、长会话 9.5 超越 Tauri；启动 6（544ms 首帧，仅比 550ms 门禁低 6ms，且为旧源码包）、包体/平台 8（zip 23.81MiB、Setup 18.03MB，六平台有 CI 未发布资产）落后。未在启动/包体/平台上对齐或超越。
  - **NSH：局部超越，整体未全面超越。** 22.15/30，仅比 Tauri 高 0.60。内存 9（83.64MB）、CPU 10（0%）超越 Tauri；启动 6（317.4ms）、包体/平台 4（zip 31.35MiB、无安装器在 dist、仅 Windows）落后，执行路径 8、长会话 8.5 仍弱于 Rune/GPUI；且性能读数是旧 bundle 口径，尚无第 56 轮新包的 A 级实测。

## 模块 5 · 逐项判定依据（源码 + 产物 + 实测 + 文档）

| 分项 | 判定依据（分数触发条件 + 项目场景 + 证据） |
| --- | --- |
| U1 主题与视觉定制 | **Tauri 10**：`color-theme.ts` 支持 Obsidian/Deep Sea/Twilight/Emerald Night/Daylight/Custom/System，OKLCH 语义 token + HEX 实时取色 + 5 档字号/字重。**GPUI 6**：`Cargo.toml` gpui-kit 1.1.0；`ui/settings.rs` 已有 System/Light/Dark/Custom + ColorPicker/HEX、5 档字号（small–xxlarge）与 5 档字重（light–bold）、`apply_typography`；但设计仅 Linear 两外观 + Custom accent，无 5 套预设（书面非目标），且现有 exe 为 12-21 旧包不包含排版设置；满足 4–6 档全部、未达 7–8 档。**Rune 10**：`theme.rs` `PaletteId::ALL` 7 档（System + 6 预设），自定义 HEX + 12 预设色块、系统字体枚举、5 档字号/字重与生成物校验。**NSH 8.5**：`palettes.ts` 5 套预设 + Custom accent、UI/Mono 系统字体、字号/字重、旧 ID 兼容；无 System 自动档与 7 套矩阵；7–8 档全满足并达成 9–10 档“字族/字号/字重”子门槛。 |
| U2 壳层与信息架构 | **Tauri 10**：五页 + 命令面板 + 全局搜索 + popout + 快捷键 + 剪贴板检测。**GPUI 10**：同五页与 popout、共享实体回写、侧栏键盘/菜单提示契约（`check-gpui-parity` 交互契约通过）。**Rune 10**：五页/命令面板/全局搜索/popout（80ms 状态槽同步 + 关闭回写）/46 快捷键校验；工作区在研 hover 不影响壳层。**NSH 8.5**：五页/浮层/popout/快捷键/虚拟化历史与搜索齐全，但跨窗共享与快捷键深度弱于前两者；7–8 档全满足并达成虚拟化历史一项 9–10 子门槛。 |
| U3 富内容渲染 | **Tauri 10**：TipTap 3.31.3 WYSIWYG + pdfjs 4.10.38 表单/标注 + docx-preview 0.4/SheetJS Office 版式 + Mermaid 11/KaTeX 0.18 + DOMPurify。**GPUI 7**：PDF 连续页虚拟化/表单/标注/提取/合并、Mermaid/KaTeX、白名单内联 HTML、Office 段落/单元格编辑；无 Markdown WYSIWYG 与 Office 版式还原（书面非目标）；7–8 档主门槛达标、富内容核心缺口明确。**Rune 8**：第 53 轮基础 WYSIWYG（标题/段落/引用/列表/代码块/分隔线/行内样式，表格/公式/图片/任务诚实回退）、front matter、GitHub alerts、任务写回；PDF 跨页搜索/当前页同步/50–300% 缩放；Office 标题大纲/原文档段落重写/幻灯片画布/工作表行号与粘性表头；第 58 轮 Markdown 查找替换/外部修改/保存冲突；仍缺完整 TipTap 扩展与 Office 版式，8.0 位于 7–8 档中上。**NSH 8.5**：TipTap 级 RichEditor WYSIWYG + Mermaid/KaTeX + 白名单 HTML + PDF/Office 工作区，Office 不做版式；7–8 全满足且达成 WYSIWYG 子门槛；旧包未含部分第 56 轮改动。 |
| U4 编辑器体验 | **Tauri 10**：Monaco 0.56 + ts/css/html 语言 worker + Minimap + 吸顶 + 折叠 + 多光标。**GPUI 8.5**：语法高亮/折叠/查找替换/多光标/词级补全/hover/Minimap/吸顶/括号着色/>20MB 只读，无 LSP/语言服务；7–8 全满足且达成 9–10 除 LSP 外全部子门槛。**Rune 7.5**：`Ctrl+G` 跳转行、72px 96 桶 minimap（点击跳行，>2 万行/1.5MB 隐藏）、查找计数 `k/n` 与当前行高亮、折叠/多光标/括号配对/编码 EOL 缩进/大文件只读/本地历史/目录树/标签对比/第 58 轮词级补全；仍无语义补全/LSP/hover/吸顶（hover 与粘性作用域在当前工作区在研，未计）；7–8 主门槛达标、缺口明确。**NSH 7.5**：`nsh/base` Editor 折叠/多光标/查找/大文件/目录树/历史/对比 + 第 56 轮源码词级补全（`editorWordCompletions`，`editor.tsx:1148`）；缺 LSP/Minimap/吸顶/hover/括号着色；旧包无第 56 轮补全。 |
| U5 可访问性与输入 | **Tauri 7**：DOM/ARIA + Radix 原语键盘语义，NVDA 未执行；焦点环/缩放可用。**GPUI 4**：AccessKit/`aria_label`/`accessibility_id`/UIAutomation 接线（gpui-kit 1.1.0 为字体/字重选项补稳定 ID），`a11y-ime-checklist.md` 未执行，键盘路径部分。**Rune 4.5**：`accessibility` feature，源码 role/label 调用 464 处（含重复静态匹配，外部清单登记约 140 处），全局快捷键连发过滤、错误 `role=alert` + assertive live、侧栏 navigation/current、分类 expanded、输入 label、tablist/selected、焦点归还、更新忙碌防误关；NVDA/IME 未验证（`ime-rune`/`nvda-rune` BLOCKED）。**NSH 5.5**：Button/Switch/Input/侧栏 `accessibilityLabel`、TabStrip `role=tablist/tab` + selected；NVDA/IME 未走查（BLOCKED）。`check-three-shell-external.mjs` 实测 PASS 0 / BLOCKED 13。 |
| U6 视觉/交互保真证据 | **Tauri 5.5**：作为参考基线有多页截图，无独立视觉阈值/CI 门禁。**GPUI 10**：多宽度截图、工具页/浮层/popout 核对、静态 parity 18/18、视觉矩阵 RMSE 门禁与 `.github/workflows/visual-regression.yml`（自托管 runner）。**Rune 10**：第 58 轮 69 场景×1200×800 + 69 场景×800×600，共 **138/138** 非空；视觉矩阵 welcome/pdf 0%、editor 1.37–1.56% ≤2.5%；静态 parity 本轮 24/24（含在研检查）。**NSH 5.5**：工具/工作区截图 + parity 13/13，缺多宽度/RMSE 量化门禁；且旧包未覆盖第 56 轮 UI。 |
| F1 工具注册/目录一致 | 四壳均 46/46、版本 0.3.8 单一来源。本轮实测：`check-gpui-parity --release` 18/18、`check-gpui-tools` 46/46；`check-rune-parity --release` 工作区 24/24（tools 46/46、shortcuts 46/46、todo 0，HEAD 为 23/23）；`check-nsh-parity` 12/13，唯一失败是 PATH 无 nsh 0.10.1（工具目录 46 + 2、spec 46/46 均 PASS），隔离 0.10.1 环境的历史记录 13/13。四者均 10。 |
| F2 工具能力深度 | **Tauri 10**：46 工具完整参考（JSON 树/表格/历史/修复、正则调试、比较块复制、证书/公钥、图片批处理等）。**GPUI 8**：`check-gpui-ledger --strict` 1267 行：已实现 712 / 降级 399 / 砍掉 156，降级+砍掉 = **43.8%**，落 30–50% 的 7–8 档；核心工具与正则调试/比较保留。**Rune 8.5**：共享 GPUI 纯逻辑并补正则调试器（≤500 步）、比较差异块双向复制、JSON 目标格式转换/精度告警/树 JSONPath、文本处理 7 项统计、IPv4 类别/作用域/掩码；核心工作流完整（达成 9–10 一项关键子门槛），但无独立全量台账证明降级 ≤30%，不升 9。**NSH 7.5**：第 55/56 轮源码补 JSON 精度告警、比较差异块双向应用、JSON/文本比较多文档、全局搜索分组/行内高亮/50 条分页/逐文件替换（`editor.tsx:1082`）、编辑器词级补全；仍缺 Markdown 图片粘贴资源/打印、编辑器 Minimap/吸顶/hover/括号着色、JSON per-doc 缩进、独立全量台账；7–8 主门槛达标但文档化边界仍多，7.5。 |
| F3 文件/文档工作流 | **Tauri 10**：PDF 表单/标注/提取/合并 + Office 版式 + >20MB 大文件只读 + 40 扩展名关联。**GPUI 8.5**：PDF 全工作流 + 多文档标签 + docx 段落编辑/xlsx 单元格编辑导出 + 大文件 + 40 关联；缺 Office 版式（7–8 全满足 + PDF 全能力一项 9–10 子门槛）。**Rune 8.5**：与 GPUI 共享 PDF 真源（表单/标注/提取/合并/页码范围/签名域只读），第 53 轮加跨页搜索/当前页同步/缩放；Word 标题大纲与原文档段落重写、幻灯片画布翻页、工作表行号/横向滚动/粘性表头；第 58 轮 Markdown 查找替换（Aa/整词/正则/`$1` 捕获/全部替换）+ 2s 外部修改轮询 + 保存冲突三选；多文档标签、>20MB 只读、40 关联；仍缺 Office 版式、预览内高亮查找。**NSH 8.5**：PDF hayro 按可见页懒渲染/表单/标注/提取/合并 + Office 标签编辑/文本与工作表 CSV 导出/大文件流式只读/40 关联；Office 仅标签编辑且“不做版式”边界更多；旧包早于第 56 轮，但文档工作流核心已在旧包/源码。 |
| F4 系统集成 | **Tauri 9.5**：更新器 + minisign + 40 HKCU 关联 + 单实例 + 窗口态 + GitHub Release v0.3.8 实测 15 资产/六平台；Windows Authenticode 与 macOS 公证为外部 BLOCKED；9–10 全满足但余一个外部签名/公证 gate → 9.5。**GPUI 8**：复用 Tauri `latest.json` + NSIS 验签、40 关联、单实例、窗口态，release.yml 已有六平台 CI 矩阵；但 GitHub Release 未实际发布 GPUI 资产、仅 Windows 验证、未签名；7–8 档全满足，9–10 的“≥5 平台发布资产”未达 → 8.0（原报告 9.0 过宽）。**Rune 8**：下载/验签（同 Tauri 公钥 + semver）/NSIS `/P /UPDATE` 安装、40 关联、单实例参数转发、窗口态、popout；仅 Windows x64、未签名；7–8 全满足，无多平台资产 → 8.0。**NSH 7**：nsh/updater + latest.json/latest-nsh.json + GitHub Releases 回退 + 40 关联 + 单实例；`package-windows.mjs` 已接 `NSH_UPDATER_SECRET_KEY`→`latest.json.sig` 并纳入 SHA256SUMS，但 `nsh.json` 无生产 `updater.publicKey`、清单未签名、真实 Release 下载→验签→安装→重启未跑、dist 无安装器；7–8 主门槛仅部分满足 → 7.0。 |
| F5 持久化与数据契约 | **Tauri 10**：`config.json` + `history.jsonl` + `localStorage` 已发布契约与迁移，是四壳契约源。**GPUI 8**：`state/prefs.rs` 用 `prefs.json`，通过 `config.json#tool_prefs.shell_ui` 带 `updatedAt/source` 双向同步同目录快照，首次可导入 Tauri；但无用户导出/恢复入口，跨壳仅 Tauri→GPUI 单向；7–8 档全满足 → 8.0（原报告 10 过宽）。**Rune 8.5**：独立数据目录 `%APPDATA%\cn.wait.qraft.rune`；首启只读导入 Tauri/GPUI 收藏/最近/主题，`prefs.rs` 用 serde alias 兼容 GPUI 的 `fontUi`/`fontMono`；第 54 轮 N5 `export_json`/`from_export_json` 导出/导入带 `version` 校验（拒绝未来版本）、保留窗口几何、立即应用语言/主题/accent/字重/快捷键，测试覆盖往返与非法/未来版本；缺 GPUI/NSH 反向恢复 Rune 备份（工作区 GPUI→Rune 导入在研未计）；7–8 全满足 + 版本化往返一项 9–10 子门槛 → 8.5。**NSH 8**：`store.rs` 与 GPUI 共享 `prefs.json` + `config.json#tool_prefs`，合并写入保留其他壳/未知字段，工具 prefs/工作区持久化；无用户可见导出/恢复、无跨壳迁移往返测试；7–8 全满足 → 8.0（原报告 10 过宽）。 |
| F6 双语 i18n | **Tauri 10**：2342 keys + `en-locale-sweep` 扫描 + 双更新日志。**GPUI 8.5**：2342 keys 生成式双语表 + 目录/关于，`gen-gpui-i18n --check` 一致；缺独立中英缺失扫描（7–8 全满足 + 全量生成表子门槛）。**Rune 8.5**：全量 `bi(lang, zh, en)` 成对双語（`check-rune-i18n`：1270 条 + 21 处动态转换）+ 共享生成表 2342 + 壳层/分页/更新模态双语 label + parity 校验生成物与双日志；HEAD 缺独立缺失扫描；7–8 全满足 + 成对双語子门槛 → 8.5；工作区新增 `check-rune-i18n` 在研，合并后可重估 9.0。**NSH 10**：GPUI 2342 键 + 512 条补充双语 + EXTRA_KEYS 13 全命中；parity 第 5 项实测 zh/en 2342 键一致、TSX/Rust key 全命中，CI 检查 + 双日志/文档齐。 |
| F7 发行闭环 | **Tauri 10**：Release v0.3.8 实测 15 资产（六平台 + Portable + latest.json 等），minisign 更新清单、release.yml 含 SBOM/校验和/灰度回滚契约；9–10 档满足（签名清单验签已具备，Authenticode 属外部 gate 不单独扣此维度）。**GPUI 7.5**：便携 zip + Setup（旧档）+ 版本元数据 + 六平台 CI + 预算/parity 门禁；`check-gpui-release-assets` 实测 FAIL（缺 `dist/Qraft-GPUI-0.3.8-SHA256SUMS.txt`），本地无 SBOM 与发布资产核验，最新源码未进包；7–8 档仅部分满足 → 7.5。**Rune 8.5**：便携 zip + NSIS Setup + SHA256 + SBOM 526 组件 + VERSIONINFO/git/rune 快照 + `verify-portable --require-clean` 5/5 + CI 发版脚本 + rc/回滚文档；仅 Windows x64、未签名；7–8 全满足并达成 SBOM/资产校验多项 9–10 子门槛 → 8.5。**NSH 7**：便携 zip + 更新归档 + SHA256SUMS + latest manifests + SBOM 465 + `check-nsh-release-assets` PASS（旧包）；但 `dist/nsh` 旧包早于第 56 轮代码、无安装器在 dist、`nsh.json` 无生产公钥、清单未签名、真实 Release 端到端未闭环；7–8 主门槛有明确缺口 → 7.0。 |
| P1 冷启动/首帧 | **Tauri 9**：历史 B 证据 164ms（热缓存进程→主窗口）≤180ms，但为 B 级且口径不同 → 9。**GPUI 6**：实际最新 12-21 包 `perf-verify-2026-12-22-gpui-actual.json` 3 轮 firstFrame 544/519/554ms，中位 **544ms**（≤550ms 硬门禁，余 6ms），external 中位 516ms；300–600ms 档且门禁内 → 6；旧报告 466ms 无产物支撑。**Rune 10**：第 58 轮 release 实际复测 firstFrame 28.3/28.9/29.9ms 中位 **28.9ms**，external 中位 78ms（首轮 442ms 冷扫；另一轮 60ms），≤180ms，A 证据 → 10。**NSH 6**：实际旧包 3 轮 startup 700.4/317.4/311.3ms，中位 **317.4ms**，300–600ms 档且预算 ≤550ms 内 → 6；旧报告 346.7ms 无对应产物；新包未复测。 |
| P2 空闲内存 | **Tauri 2**：全进程树 563–572MB / 7 进程（2026-12-16 同协议，B 证据）>350MB → 2。**GPUI 9**：实际 exe 3 轮 81.2/79.6/79.6MB，中位 **79.6MB** ≤100MB，A 证据；但较 100MB 红线余量约 20MB 且历史波动 76.7–80MB，留 1 分余量 → 9。**Rune 10**：3 轮 71.42/71.58/71.20MB，中位 **71.42MB**；第 57 轮 71.42MB、第 58 轮正式采样 71.56MB，连续稳定在 71–72MB，≤100MB 且 A/B 证据连续 → 10。**NSH 9**：实际旧包 3 轮 86.18/83.64/83.36MB，中位 **83.64MB** ≤100MB，A 证据；距 100MB 余量约 16MB，且第 56 轮新包未测，留 1 分 → 9。四壳均无遥测常驻。 |
| P3 空闲 CPU | **Tauri 6**：历史同协议 0.31–1.25%、跨协议 0.47–1.4%，跨 4–6（1–3%）与 7–8（>0.2–1%）档，从紧取 4–6 档上限 6。**GPUI 9**：实际 exe 3 轮 0.16/0/0%（中位 0%，≤0.2%），按门槛落 9–10 档；但历史曾出现 0.31%/0.31%（负载 71%）与 0.63% 探针波动，按统一锚点 9 留波动余量 → 9。**Rune 10**：3 轮均 0%，多轮验收 0%，CPU-first 不透明表面规避 AMD DX12 空转，A/B 证据 → 10。**NSH 10**：实际旧包 3 轮均 0%，历史多轮 0%，→ 10。 |
| P4 包体与平台 | **Tauri 10**：x64 Setup 14,467,497 B（14.47 MB / 13.80 MiB）≤15MB、Portable zip 15.80 MiB，GitHub Release 实测 6 平台组合 + 更新器 → 10。**GPUI 8**：exe 70,223,872 B（66.97 MiB）、便携 zip 24,970,428 B（23.81 MiB / 24.97 MB）、Setup 18,031,313 B（17.20 MiB）；zip 在 15–25MB 区间且六平台 CI 矩阵（未实际发布）、仅 Windows 实测 → 7–8 档上限 8。**Rune 4.5**：exe 78,819,840 B（75.17 MiB）、zip 31,754,380 B（30.28 MiB / 31.75 MB）、Setup 23,718,428 B（22.62 MiB）；仅 Windows x64、zip 25–40MiB，单平台该档取 4–4.5，按 Setup/SBOM/verify-portable 更完整取 4.5。**NSH 4**：exe 81,513,984 B（77.74 MiB）、zip 32,868,005 B（31.35 MiB）、更新归档 44,076,880 B；仅 Windows x64、无安装器在 dist、旧包，单平台 zip 25–40MB 取 4。 |
| P5 工具执行路径 | **Tauri 8.5**：小输入 0.59–0.79ms、1MB IPC 17.9–28.8ms，7–8 全满足且 1MB ≤30ms，但有 IPC 不升 9。**GPUI 9.5**：小输入 0.09–0.12ms ≤0.2ms、直连 qraft-core executor 无 IPC，9–10 门槛达成；1MB 37.3ms 落 7–8 档，按 A 证据留 0.5 余量 → 9.5。**Rune 9**：与 GPUI 共用 qraft-core 执行器、无 IPC（同架构 B 证据，未单独复跑 bench）→ 9。**NSH 8**：Rust 工具直连 qraft-core + Rust 回退，TSX 重计算经 nshm 边界，小输入/大文件有额外序列化成本；7–8 全满足 → 8。 |
| P6 重负载/长会话 | **Tauri 8**：3 轮共 36 次工具切换，全树 564→824MB / 7 进程，keepalive 8 名额使挂载工具恒为 5，增长 36–46% 后不再线性上升；7–8 全满足但绝对内存高。**GPUI 9.5**：大文件只读视图 60 万行/39.4MB 仅增约 7MB，PDF 虚拟化/LRU 缓存/46 工具冒烟两轮；9–10 门槛达成但多轮样本少于 Rune，留 0.5 → 9.5。**Rune 10**：大文件行窗口、PDF 连续页只写可见页位图、虚拟列表有界挂载回归；第 57/58 轮 release RSS 71.42–71.56MB 稳定；多轮/多场景验证 → 10。**NSH 8.5**：大文件流式行窗口、PDF 按可见页懒渲染、Mermaid 16 条缓存、虚拟列表；长会话以 N10/N11 性能采样为证，但新包未测、样本深度弱于 GPUI/Rune；7–8 全满足 + 部分 9–10 证据 → 8.5。 |

## 模块 6 · 最优适用场景判断

### 6.1 各壳最优场景

- **Tauri（默认多平台发布壳 / 参考基线，WebView 路线）**：需要 Windows + macOS + Linux 六平台发行资产、应用内更新验签、完整 PDF 表单/标注、TipTap WYSIWYG、Office 版式还原与成熟打包链路的用户。接受 WebView2 全进程树 563–824MB 内存与 IPC 成本，换取最小安装包（Setup 14.47MB）和 Web 富内容生态。仍是 Qraft 的默认发布壳与 toolId/数据契约参考源。
- **GPUI（Windows 优先的原生 GPU 壳，成熟原生替代）**：Windows x64 上需要原生 GPU、低内存（79.6MB 级）、低空闲 CPU（0%）与无 WebView 的技术用户；优势在编辑器（Minimap/吸顶/hover/括号着色/词级补全/大文件只读）、PDF 连续页虚拟化/多文档、壳层/视觉证据工程、长会话稳定；适合大文件编辑与长会话、习惯 Linear 单设计语言的用户。可接受无 Markdown WYSIWYG、Office 仅段落/单元格编辑不还原版式、无 LSP、主题仅两外观 + Custom accent；使用前需先重建 12-22 源码包（当前 exe 仍是 12-21 构建，缺 5 档字号/字重）。
- **Rune（Windows 专用轻量原生壳，当前总分最高的原生壳）**：Windows 10/11 x64 上追求最快窗口/首帧（28.9ms 首帧 / 78ms external）、71.42MB RSS、0% 空闲 CPU、无 WebView，并需要 7 档主题/Custom、PDF 表单/标注/提取/合并/搜索/缩放、Markdown 多文档/基础 WYSIWYG/查找替换/外部冲突、Office 多文档/编辑写回/大纲/幻灯片/表格、正则调试器、比较块复制、版本化偏好备份的用户。最适合作为 Windows 默认轻量原生发行候选；不适用 macOS/Linux、Office 原版式、完整 TipTap 扩展、NVDA/IME 关键场景。
- **NSH（TSX + Rust nshm 混合壳，生态试验与快速页面开发）**：希望用 TSX 快速迭代 UI、同时将重计算留在 Rust nshm 的团队；内置 TipTap 级 RichEditor、DiffView、列表虚拟化、46 工具专用视图；第 55/56 轮源码补 JSON 精度告警、比较差异块应用、JSON/文本比较多文档、全局搜索分组/行内高亮/分页/逐文件替换与编辑器词级补全。适合快速页面开发与生态试验；当前 `dist/nsh` 仍是 12-21 旧包、无安装器在 dist、更新签名/真实 Release E2E 未闭环，包体 31.35MiB、启动 317.4ms，均不宜作为默认发布壳，使用前须先重打包第 56 轮源码。

### 6.2 两类技术路线（WebView vs 原生）的最优场景

| 路线 | 代表壳 | 最优场景 | 主要代价 / 不适用 |
| --- | --- | --- | --- |
| WebView 路线 | Tauri | 多平台统一发行、重富内容（WYSIWYG + Office 版式 + PDF）、需要最成熟更新/发布流水线的默认场景 | WebView2 全进程树约 563–824MB、IPC 往返、启动受 WebView 初始化影响；Windows 签名/macOS 公证仍为外部 gate |
| 原生路线 | GPUI / Rune / NSH | Windows 日常轻量使用、低内存/低 CPU/快速启动、长会话/大文件、无 WebView 与无 IPC 直连 qraft-core；Rune 偏“最快+最全 Windows 功能”，GPUI 偏“编辑器+视觉工艺+长会话”，NSH 偏“TSX 迭代+Rust 计算” | 文档版式/完整 WYSIWYG 生态弱、跨平台/签名/NVDA/IME 真机成本高；GPUI/NSH 当前产物滞后，Rune 仅 Windows x64 |

日常产品优先级保持 **Tauri > GPUI > Rune > NSH**；本次独立核验加权得分排序为 **Tauri 89.00 > Rune 86.40 > GPUI 81.70 > NSH 77.80**。排序差异主要来自 Rune 第 58 轮功能补齐与启动/内存优势、GPUI 最新源码未进包与发行资产未发布、NSH 旧 bundle 滞后与发行闭环未完成；不因此自动改写产品主壳顺序。

## 模块 7 · 优化计划表

> 排序原则：先保住“最新源码 = 最新产物 = 报告证据”的可追溯性，再关外部发布 gate，最后补结构长尾。以下 P0 均为阻断“最新交付”成立的事项。

| 优先级 | 对象 | 优化项 | 对应分项 | 验收标准 |
| --- | --- | --- | --- | --- |
| P0 | 共享/产物一致性 | 修复报告与产物的漂移：以 HEAD 重打 GPUI/NSH 包，清理/更正早先报告中不存在的 GPUI（70,628,352/25,131,457/528/466/69.1MB/0.31%）与 NSH（81,452,032/32,857,711/34,007,302/346.7ms）数字；为 scorecard 增加产物存在性/哈希/大小校验，统一 MiB 与 MB 标注 | F7 / P1 / P4 / 全报告 | 报告中每个产物路径/大小/哈希可在磁盘复算；旧错误数字零残留；`node scripts/four-shell-audit-check.mjs` 与 scorecard 校验通过 |
| P0 | GPUI | 用 `HEAD`（gpui-kit 1.1.0 + 5 档字号/字重）重建 release，重打便携 zip 与 Setup，生成 `Qraft-GPUI-0.3.8-SHA256SUMS.txt` 与 SBOM；空载 3 轮复测确保 firstFrame ≤550ms（当前旧包中位 544ms，仅余 6ms） | U1 / P1 / P4 / F7 | exe mtime/VERSION/HEAD 一致；`cargo test --locked`、parity 18/18、`check-gpui-budgets --exe/--zip --strict`、`check-gpui-release-assets`、`gpui-perf.ps1 -Rounds 3` 全通过并落盘 JSON（含负载） |
| P0 | NSH | 用第 56 轮最新 TSX 重打 `dist/nsh`（当前 `bundle.nshc` 735,539 B 早于提交），核对 bundle 字节数/时间戳与 exe/zip/更新归档/SHA256SUMS/SBOM；随后配置生产 `updater.publicKey` 与 `NSH_UPDATER_SECRET_KEY`，生成并签名 `latest.json`（含 `.sig`），在真实 Release 完成下载→验签→安装→重启 E2E；把 Inno Setup 安装器纳入 CI 产出 | F4 / F7 / P1 / P4 | `nsh check`、隔离 `nsh test`（≥304）、parity 13/13、`nsh package` + 打包 + `check-nsh-release-assets` 全绿；新包 `nsh-perf.ps1 -Rounds 3` 落盘；真实 Release 走查记录与失败拒绝验签用例 |
| P0 | 共享（外部 gate） | 清零 13 项外部阻塞：Windows Authenticode（Tauri/GPUI/Rune）、更新验签安装真机、macOS 公证、macOS/Linux 真机（GPUI）、NVDA/IME 真机（四壳） | U5 / F4 / F7 | `node scripts/check-three-shell-external.mjs --require-pass` 退出 0；逐项证据文件落盘；未过前不写“全面对齐” |
| P1 | GPUI | 发布真实多平台资产：触发/补齐 GPUI 六平台 release workflow，产出并上传便携归档、Windows Setup、SHA256SUMS、CycloneDX SBOM；做 Windows 安装器实机冒烟；macOS/Linux runner 冒烟；解决 F4/F7 第 9 档门槛 | F4 / F7 / P4 | GitHub Release 出现 GPUI 六平台资产 + 校验和 + SBOM；`check-gpui-release-assets` PASS；Windows 安装/卸载/文件关联冒烟通过 |
| P1 | 共享 | 数据契约补全：为 GPUI/NSH 增加用户可见偏好导出/备份恢复与版本校验；合并工作区 Rune→GPUI 只读导入（在研）并补双向往返测试；统一 `prefs.json`/备份 schema 与迁移文档，NSH 补独立迁移测试 | F5 | GPUI/NSH 有导出→修改→导入往返回归；保留 Tauri `config.json`/`history.jsonl` 未知字段与已发布键；Rune/GPUI 互相导入双方测试通过 |
| P1 | GPUI | 富内容与编辑器深水区决策/实现：Markdown WYSIWYG、Office docx 段落样式/表格版式还原、编辑器语言服务；若维持书面非目标，更新对 Tauri 差距说明并停止以“对齐”表述；用台账把降级+砍掉占比 43.8% 压到 ≤30% 或逐项书面非目标 | U3 / U4 / F2 / F3 | 台账 CAP 行转为已实现或非目标；新增场景截图与无头测试；不破坏 46 工具冒烟与 18/18 parity；重估后 U3/F2 上升有 A 证据 |
| P1 | 共享/性能 | 四壳同口径性能复测：固定版本/隔离数据目录/空载阈值/3 轮采样；补 Tauri 本地 release exe（参考壳冻结，仅作测量不可改）或明确保留 B 证据；GPUI/Rune/NSH 用**重建后的新包**复测并记录负载、exe 哈希 | P1 / P2 / P3 / P6 | 同日同脚本 3 轮 JSON，含协议/负载/exe 路径；负载超阈值标“不作定稿”；GPUI 启动门禁有 ≥20ms 余量或书面调整门禁 |
| P2 | NSH | 能力长尾：Markdown 图片粘贴资源/打印、编辑器 Minimap/吸顶/hover/括号着色/LSP（或书面非目标）、JSON per-doc 缩进、独立全量能力台账；保持包体 ≤40MB | U4 / F2 / F3 | 逐项 TSX/Rust 测试 + parity 13/13；更新 `prd/nsh-migration/06-n11-parity-gap-plan.md` 边界；新包实际验证 |
| P2 | Rune | 收口在研：提交并进包 hover 文档/粘性作用域、独立 i18n 扫描（工作区 parity 24/24）、GPUI 导入 Rune 偏好；再评估 Office 版式、完整 TipTap、LSP/语义补全；补独立全量能力台账；维持 zip ≤31MiB（当前 30.28MiB） | U3 / U4 / F2 / F3 / F5 / F6 / P4 | `check.sh` ×2、`check-rune-parity --release` 24/24、场景/窄宽截图全非空、release 重建 + verify-portable 5/5；每项明确实现/降级/非目标 |
| P2 | Rune / GPUI / Tauri（冻结） | 平台与定位决策：Rune 明确 Windows-only 或立 macOS/Linux 项；GPUI 继续 Windows 优先；Tauri 只维护参考契约与外部 gate，不新增功能，避免默认壳定位回退 | F4 / P4 / F7 | 决策写入 README/路线图；若维持 Windows-only 则从“对齐 Tauri”话术中移除多平台暗示；Tauri 门禁保持绿、无未登记契约漂移 |

## 模块 8 · 框架特性与官方文档依据

| 壳 | 技术栈与锁定来源 | 官方特性 / 项目证据 |
| --- | --- | --- |
| Tauri | Tauri 2（`tauri 2`、`@tauri-apps/plugin-updater 2.14.1`、React 19.2 / TypeScript 6 / Vite 8 / Tailwind v4）；冻结参考壳 | 官方文档 <https://tauri.app/llms-full.txt>：多平台打包、WebView2、updater、IPC 契约。项目证据：GitHub Release v0.3.8（15 资产，六平台 + Setup/Portable + latest.json）；`apps/desktop-tauri/package.json`（monaco-editor 0.56、pdfjs-dist 4.10.38、@tiptap 3.31.3、docx-preview 0.4、xlsx 0.20.3、mermaid 11.17、katex 0.18、dompurify 3.4）；`docs/performance-baseline.md`（Tauri 164ms / 全树 563–572MB / IPC 0.59–0.79ms 与 1MB 17.9–28.8ms）；`apps/desktop-tauri/src-tauri` 40 关联与 minisign。 |
| GPUI | gpui-kit `=1.1.0`（官方 gpui `0.3.0`、gpui-base/component/assets 1.1.0、gpui-fast 0.1.24）；`vendor/gpui_platform_windows` 按需帧补丁；Rust edition 2024 | 官方 crate <https://crates.io/crates/gpui/0.3.0>、<https://crates.io/crates/gpui-kit/1.1.0>：原生 GPU 绘制、无 WebView、AccessKit/无障碍 ID、Table/List/Tree 多选、TabBar 拖拽排序。项目证据：`apps/desktop-gpui/Cargo.toml`、`src/theme/mod.rs`、`src/ui/settings.rs`（字号/字重）、`scripts/check-gpui-parity` 18/18、台账 712/399/156、`prd/gpui-migration/70-round56-delivery.md`（源码交付）；实际产物见 §1.1（旧 exe 12-21 16:03 / 70,223,872 B / zip 24,970,428 B）与 §1.2（544ms / 79.6MB / 0%）。Linear 单设计语言（两外观 + Custom accent）为书面非目标；Office 版式、Markdown TipTap WYSIWYG、LSP 为书面边界。 |
| Rune | Rune upstream dev 快照 `9c801146bf` + rune-kit（`apps/desktop-rune/Cargo.toml` path 依赖 `.refs/rune`，预发布框架） | 官方仓库 <https://github.com/anomalyco/rune>：原生渲染、retained-paint/partial-damage、virtual-list、accessibility/a11y-tree、code-editor 等 Cargo feature 显式裁剪。项目证据：`apps/desktop-rune/src/theme.rs`（7 档）、`src/tools/editor.rs`（minimap/补全/查找；在研 hover/sticky）、`prd/rune-migration/58-round58-verification.md`（check.sh ×2 613 passed / 2 ignored、69+69 截图、exe 78,819,840 B、zip 31,754,380 B、Setup 23,718,428 B、SBOM 526、verify-portable 5/5）、`dist/perf-verify-2026-12-22-rune-actual.json`（78ms / 28.9ms / 71.42MB / 0%）、`prd/rune-migration/53-round55-package-budget.md`（zip 软目标 ≤31MiB）。 |
| NSH | nsh 0.10.1 CLI + `nsh-core`/`nsh-base`/`nsh-updater` 0.10.1 + `ext/qraft-native` Rust nshm；TSX 界面 + Rust 重计算 | 官方 crate <https://crates.io/crates/nsh-core/0.10.1>、<https://crates.io/crates/nsh-base/0.10.1>：TSX + Rust nshm、无 WebView、nsh/updater、原生 Editor/DiffView/Resizable。项目证据：`prd/nsh-migration/08-round56-delivery.md`（隔离 nsh test 304、parity 13/13、源码交付）；`prd/nsh-migration/02-alignment-report.md` §10–11；`apps/desktop-nsh/src/workspaces/editor.tsx`（词级补全/逐文件替换）、`src/overlays.tsx`、`src/views/json-formatter.tsx`（多文档）；实际 dist 仍为 12-21 旧包（exe 81,513,984 B / zip 32,868,005 B / bundle 735,539 B / SBOM 465），性能 317.4ms / 83.64MB / 0%。 |

### 8.1 结论边界

- 本报告评分对象是 **Qraft 当前四壳交付状态 + HEAD 源码能力**，不是 GPUI/Rune/NSH/Tauri 框架理论上限。
- 性能数字只作同口径参考；不同日期/协议/负载的读数已注明，不直接相减排序；GPUI/NSH 的运行时读数是旧源码包，贡献仅用于“当前可下载产物”评估，不作为第 56 轮新包预测。
- 外部签名、公证、macOS/Linux 真机、NVDA/IME 真机仍为 BLOCKED，不因本报告视为完成。
- 工作区在研改动（Rune hover/粘性作用域、GPUI 导入 Rune 偏好、Rune i18n 独立扫描）未被提交、构建或打包，不计入本轮评分；合并重测后的分数变化以下一版报告为准。
- 早先 `docs/four-shell-comparison-2026-12-22.md` 保留为历史生成物；以本核验版与 `scripts/four-shell-audit-check.mjs` 为最新口径，直至工程侧重建产物并统一刷新 scorecard。
