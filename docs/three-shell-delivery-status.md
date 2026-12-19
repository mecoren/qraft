# 三壳计划交付状态（P0–P3）

> 对应 `docs/three-shell-comparison.md` §7 改进计划。状态只认可复跑证据；
> 外部阻塞项见 `docs/three-shell-external-validation.md`，不写成“已验证”。

## P0：交付门禁与口径统一

| 项                  | 状态                | 证据 / 说明                                                                                                                              |
| ------------------- | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| P0-1 生成物一致性   | **DONE**            | `check-gpui-parity` 18/18；`check-rune-parity --release` 23/23；`gen-gpui-i18n --check` 连跑两次一致；生成器改为内容哈希，格式化不再误报 |
| P0-2 三壳同协议性能 | **PARTIAL**         | 2026-12-16 三次复测（同机 Android 模拟器/后台进程，LoadPercentage 62→40 / 15→23 / 65→100）均未满足空载定稿条件；读数与背景负载记入 `docs/performance-baseline.md`「三壳同协议 2026-12-16 复测」节，不改 550ms/100MB/1% 门禁 |
| P0-3 外部验证 gate  | **BLOCKED（外部）** | `scripts/check-three-shell-external.mjs` 13 项（含 NSH 3 项）均为 `BLOCKED` 且有原因；`--require-pass` 退出 1；签名/公证/NVDA/IME 需证书与真机          |

## P1：高影响平价缺口

| 项                    | 状态                | 证据 / 说明                                                                                                                                                                                                                                         |
| --------------------- | ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| P1-1 GPUI popout 回写 | **DONE**            | `cargo test popout_edit_survives_close_and_restores_main_view` 1 passed；共享 `ToolView` 实体，关闭后内容与实体 ID 保持                                                                                                                             |
| P1-2 Rune popout 同步 | **DONE**            | `SYNC_SLOT` 共享状态槽 + epoch/origin 防回环；节流 400ms→80ms；`cargo test sync_` 4 passed                                                                                                                                                          |
| P1-3 编辑器小缺口     | **PARTIAL（GPUI 已交付；Rune 上游阻塞）** | GPUI 已用 `EditorState` 预览布局与 `canvas` 自绘补齐 Minimap、吸顶作用域条与括号配对着色（2026-12-17，设置项热更新、测试覆盖）；Rune `rune-kit CodeEditor` 无绘制钩子，Minimap/参考线仍待上游 |
| P1-4 Rune Office 写回 | **PARTIAL**         | xlsx 单元格点击编辑、覆盖层合并、另存 `<stem>-edited.xlsx`、导出含编辑；截断工作表只读（第 37 轮对齐 GPUI `editable = !truncated`，`truncated_sheet_rejects_cell_edit`）；docx 段落写回与 GPUI 共用 `office_edit.rs`；第 41 轮补齐 **Office 多文档标签**（同路径复用刷新、每标签工作表/幻灯片/Word 编辑态与单元格编辑矩阵快照、关闭相邻激活、`Ctrl+Tab`/中键关闭、虚拟列表滚动不在 growth 栈下整树重建）；`cargo test office_` 覆盖多标签/点击关闭/键盘循环；`cargo test office_export` 5 passed（含 xlsx 往返、短行补列、只改目标表）。**docx 表格结构化编辑两壳都没有**（`office_edit.rs` 只扁平化段落文本），不再算 Rune 单侧缺口；无真实 golden 样本入库，用 export→parse 往返替代 |
| P1-5 视觉回归 RMSE    | **PARTIAL**         | 本步新增 `scripts/run-visual-matrix.ps1`（GPUI/Rune 各 3 页面 × 2 宽度 = 12 张），固定本机生成基线并复跑：GPUI 6 张 0%；Rune welcome/pdf 0%，editor 1.2593% / 1.4517%，全部 ≤2.5%。`check-visual-rmse.ps1` 像素循环改 C# 后分钟级降到秒级；新增 `.github/workflows/visual-regression.yml` 在自托管 `rune-dev` Windows GPU runner 上以 Actions cache 保存基线并执行完整对比（仅上传 rmse.json；首次 runner 执行待触发）。 |

## P2：文档保真与平台

| 项                              | 状态                 | 证据 / 说明                                                                                                                                                                                     |
| ------------------------------- | -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| P2-1 Office 版式还原            | **NON-GOAL（书面）** | GPUI 已经用户确认不做（`prd/gpui-migration/38-round21-completion-plan.md:56`）；Rune 在 `prd/rune-migration/19-round32-plan.md:170` 登记为独立立项。两壳保留“简化网格/段落”口径，不声称版式对齐 |
| P2-2 Markdown WYSIWYG/完整 HTML | **NON-GOAL（书面）** | GPUI `04-capability-decision-table.md:17`、`07-editor-parity-plan.md:38`；Rune `01-acceptance.md:109,273`。现状为源码 + 受限预览，明确不使用“已对齐”描述                                        |
| P2-3 PDF 签名域/多文档          | **DONE**             | 签名域已完成（第 37 轮）：Rune 以 `#[path]` 复用 `pdf_form.rs` / `pdf_overlay.rs` / `pdf_edit.rs`，删除自研 940 行 `pdf_edit.rs`；签名/按钮域只读识别、`/Ff` 继承、只写变更域、逐域错误、页码范围提取与 GPUI 同一实现（GPUI `FieldKind::Signature` 只读识别，`cargo test pdf_form` 6 passed）。多文档：GPUI 标签栏/关闭确认/合并全部/提取新标签已落地（`pdf_editor.rs`，第 32 轮），2026-12-17 第二轮补齐 68/32 工作区布局与连续多页虚拟化（仅建可见页节点、滚出释放位图）；Rune 第 39 轮补齐标签栏、同路径复用刷新、每标签工作区快照、脏关闭确认（取消/不保存/保存并关闭）、合并全部标签与按范围提取到新标签；第 41 轮补 `Ctrl+Tab`/`Ctrl+Shift+Tab`、Enter/Space 激活、中键关闭、自动滚入与可换行工具条；`cargo test` 483 passed / 2 ignored。 |
| P2-4 平台矩阵                   | **BLOCKED（外部）**  | GPUI macOS/Linux 仅 CI 编译（`cross-platform-checklist.md` 未执行）；Rune 只发 Windows x64（`package.mjs` 非 Windows 拒绝）；签名/公证缺证书                                                    |

## P3：性能与产品化

| 项                  | 状态                | 证据 / 说明                                                                                                                                                                          |
| ------------------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| P3-1 冷启动收口     | **PARTIAL**         | 同协议三次复测受同机 Android 模拟器等后台负载影响：Tauri external 64–110ms；GPUI 623–877ms（平均负载 15–65% 波动）；Rune 61–251ms / 首帧 342.8–733.7ms；未达空载定稿条件。GPUI 启动 90% 以上在 `gpui::init`/平台建窗；Rune 首帧改由第一次 `view()` 埋点，等空载窗口复测 |
| P3-2 包体收口       | **PARTIAL**         | **Rune 第 41 轮（最新 dev `bd587424` / `--locked` / `--no-default-features` / fat LTO）**：exe 73,432,576 B（70.03 MiB）、便携 zip 29,340,193 B（27.98 MiB ≤28）、NSIS 安装器 21,770,066 B（20.76 MiB，≤24MB 门禁；旧 20MiB 软目标 +0.76MiB）；`verify-portable` 5/5、installer 契约 OK、SBOM 511 组件；静默安装/启动/卸载冒烟全清。**GPUI 体积档**（壳 `opt-level="s"` + 依赖 2 + fat LTO，见 `65-size-profile.md`）：exe 70,007,808 B（70.01MB）、zip 24,879,053 B（24.88MB ≤26 target）、Setup 18,031,313 B（18.03MB ≤20 target），预算门禁与安装器契约通过；同机 A/B 首帧中位 676ms vs 默认 715ms（负载 17–45%，无回归，绝对 ≤550ms 待空载复测）；exe target ≤60MB 未达。 |
| P3-3 可访问性       | **BLOCKED（外部）** | `a11y-ime-checklist.md` 状态“未执行”；NVDA/IME 清单需真机；gate 禁止写成“已通过”                                                                                                     |
| P3-4 发布通道       | **DONE**            | `release.yml:250` rc/灰度 tag 自动 `prerelease`，normalize 保留；GPUI/Rune 资产追加同一 Release、不进 `latest.json`；`docs/release-checklist.md` 已写通道口径与核对命令              |
| P3-5 Tauri 内存策略 | **DONE**            | `docs/tauri-webview-memory.md`：保留 Tauri 默认壳、不 kill WebView2、GPUI/Rune 定位性能版、全树口径与重新评估触发条件                                                                |

## 汇总

- **DONE**：P0-1、P1-1、P1-2、P2-3、P3-4、P3-5。
- **PARTIAL**：P0-2、P1-4、P1-5、P3-1、P3-2。
- **BLOCKED（外部/上游）**：P0-3、P1-3、P2-4、P3-3。
- **NON-GOAL（书面）**：P2-1、P2-2。

> **2026-12-17 更新**：Rune 第 40 轮升级至上游 dev `03ac00b07`（fat LTO）：exe 69.16 MiB / zip 27.59 MiB（≤28）/ Setup 20.47 MiB（≤24MB 门禁；旧 20MiB 软目标 +0.47MiB）；测试 480 passed / 2 ignored。详见 `prd/rune-migration/33-round40-verification.md`。
>
> **2026-12-17 第 41 轮更新**：Rune 续升最新上游 dev `bd587424`（补 `retained-paint` / `partial-damage` / `text-full`）；Office 多文档标签、PDF 标签键盘/中键/自动滚入与可换行工具条、搜索/设置按键可达性收尾；测试 **483 passed / 2 ignored**，46 工具冒烟与静态 parity `23/23` / GPUI `18/18` 通过。详见 `prd/rune-migration/34-round41-verification.md`。
>
> **2026-12-17 第 42 轮更新**：Rune 快照续升到上游 dev `1482c1f`（`Cargo.lock` 4979 行、`cargo test --locked` 483 passed / 2 ignored、clippy 0、parity `23/23` / GPUI `18/18`）；本轮为收尾交付，release 资产沿用第 41 轮产物。详见 `prd/rune-migration/35-round42-verification.md`。
>
> **2026-12-18 第 43 轮更新**：Rune 快照续升到上游 dev 最新 `3132d20`（会话初 `78e03cdc`，收尾续升 114 提交；`Cargo.lock` 5210 行、`rune-host` 抽取、DX12 命令池、布局/文本性能修复）；`rune::is_headless()` 绕过无头单实例锁；主窗口/popout 改走不透明 CPU-first（`CpuFirst::Only`）规避新版 DX12 合成在 AMD 驱动上触发后台线程空转（idle CPU ~100% → 0%）；Markdown 工作区补齐多文档标签/三视图/五主题/大纲/状态栏/富文本与 HTML 复制/持久化，源码改 `CodeEditor` 固定视口滚动；测试 **491 passed / 2 ignored**，46 工具/52 场景无头渲染与静态 parity 通过。详见 `prd/rune-migration/36-round43-verification.md`。

> **2026-12-19 第 44 轮更新**：Rune 快照续升到上游 dev 最新 `774adeac`（会话初 `3132d20` → `5b19093e`（+23）→ 收尾续升 38 提交；含 markdown 修复、kit 特性门控、ColorSpan 快速路径、ink cache 共享、tracked read frame 池化、UIA/NVDA 修复、DX12/Vulkan/Metal encoders 池化、Markdown 流式代码块与文本换行性能修复等），适配 `menu` / `shell-layout` / `extra-widgets` 特性门控；按 Tauri 基准补齐 TOML 选项、JSON↔CSV 分隔符/推断/深展平、Cron 秒开关/上次执行/100 条、IPv4 子网划分、正则 U/R 与六语言代码生成、文本比较忽略行尾、列表比较默认与计数、YAML 压缩文案、颜色格式、文件夹隐藏项、JSON 数组表格形态、编辑器右键复制路径/资源管理器显示与命令面板弹出当前工具；修复 Markdown 900/800 宽工具条孤行与源码视口溢出，新增整窗文件拖放反馈与按钮键盘激活补齐。测试 **505 passed / 2 ignored**（+14），46 工具冒烟 ×2、52 场景 + 窄宽关键场景通过；详见 `prd/rune-migration/37-round44-verification.md`。

> **2026-12-19 第 45 轮更新**：Rune 快照续升到上游 dev 最新 `e3e36f92`（相对上轮 `774adeac` +58 提交：FxHash/分配池/scratch 复用、DX12/Vulkan/Metal 资源合并、文本 ASCII 快路径/GSUB 审计、Win32 IME 与 X11 修复、ButtonSkin/FindBar 增强等）；按 Tauri 基准收口第 44 轮遗留差距：文本比较多文档标签/交换两侧/`prefs.json#compareWorkspace` 持久化、重复检测值/数量结果表/统计/去重/TSV 导出、文件夹分析结构化扫描报告与按文件分组搜索、编辑器本地文件历史（快照/列表/恢复/对比/清空）与标签对比基准、全局搜索字段索引/逐文件替换/每页 50 条分页、图片工具 Ctrl+V 剪贴板图片粘贴、单实例二次启动文件参数转发；最终快照下 `check.sh` ×2 **516 passed / 2 ignored**、46 工具冒烟 ×2、52 场景 + 22 窄宽场景通过，静态 parity `23/23`、GPUI `18/18`、三壳/外部/i18n 门禁通过；release/便携包/NSIS/性能读数见 `prd/rune-migration/38-round45-verification.md`。
