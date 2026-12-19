# Qraft GPUI 迁移总计划

> **当前口径（2026-12-15 第三十二轮）**：框架已升级到 `gpui-kit = =1.0.0`（官方 `gpui 0.3.0`），Argus 私有补丁缺口登记为 `CAP-UPSTREAM-01`；PDF 与 Office 均已补齐多文档标签（同路径复用、关闭激活相邻、每文档编辑态、PDF 关闭确认/合并全部/提取新标签）。下文历史章节中的 `0.11.0` / `0.12.0` 仅作当时记录，以 `apps/desktop-gpui/Cargo.toml`、`42-parity-report.md` 与 `60-round32-completion-plan.md` 为准。

> 文档：`prd/gpui-migration/00-master-plan.md`
> 版本：v1.1（2026-12-04，用户已确认能力决策，进入 M0 编码）
> 基线：`main` @ `8395859` + 未提交的 `qraft-runtime` / `qraft-gpui` M0 工作（开工时已确认，不覆盖，只在其上继续）
> 依据：`AGENTS.md`、`docs/gpui-migration-assessment.md`、omnipass `docs/38-*.md` 方法论、Argus `src-gpui` 视觉与实现范式
> 配套：`01-ui-parity-inventory.md`（逐行台账）、`02-gpui-kit-api-map.md`（API 映射与坑）、`03-backend-service-map.md`（服务层映射）、`04-capability-decision-table.md`（能力降级决策表）
> **范围决策（2026-12-04 用户确认，详见 `04` §9）**：CAP-01 同意「重建核心 + 降级多光标/折叠/Minimap/补全」；CAP-02 PDF **砍掉工具入口**；CAP-03 Office **砍掉工具入口**；CAP-04 Markdown 编辑器**暂缓（先不做）**；CAP-05/06 随 CAP-04 暂缓。因此 GPUI 交付范围 = **43 个工具**（Tauri 基线 46 不变；被砍工具的代码与数据不删除，Tauri 壳继续提供）。

---

## 0. 一页结论

1. **迁移可行，但「可日常使用」与「完整平价」是两档目标**。评估文档（`docs/gpui-migration-assessment.md`）给出全量平价 20–29 人月；本计划按 M0–M9 分批推进，每批独立可回滚，优先把「46 个工具主路径 + 壳层五页 + 持久化」做到可日常使用，重资产渲染（PDF/Office/Markdown WYSIWYG/Mermaid/KaTeX/HTML 预览）已作为显式决策项交用户确认（见 `04` §9），不静默砍。
2. **三个硬约束**：`gpui-kit = =0.11.0`（已实测本机编译并创建窗口）；业务全部复用 `qraft-core`，GPUI 壳不复制业务规则；双壳并存、共用 `%APPDATA%\cn.wait.qraft` 数据目录，GPUI 写坏可回退。
3. **已定的事**：`04` 能力取舍已确认（CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 随之暂缓）；`qraft-runtime` 下沉范围见 §4.4。其余能力均可重建。
4. **视觉按 Argus/GPUI Kit 规范，页面结构按 Qraft**。不把 Argus 的任务管理器布局、页面内容带进 Qraft；只借 32px 自绘标题栏 + WindowControlArea、主题 token、虚拟表格、对话框/菜单/浮层规范、窗口验证工具。
5. **实测基线校正**：目标原文与评估文档称「47 个工具 / 48 目录条目」；实测 `apps/desktop-tauri/src/tools/registry.ts` 为 **46 个 `registerTool`**，`apps/desktop-tauri/src/lib/tool-catalog.ts` 为 **48 条目录条目**（46 工具 + `extensions` + `settings`）。本计划与台账一律按实测值，差异登记为 `DIFF-BASE-01`；不据此改任何 toolId。

---

## 1. 目标与非目标

### 1.1 目标

| # | 目标 | 说明 |
| - | ---- | ---- |
| G1 | 双壳并存 | 新增 `apps/desktop-gpui`（包名 `qraft-gpui`，入口 `qraft-gpui.exe`）；Tauri 壳（`apps/desktop-tauri/src/` + `apps/desktop-tauri/src-tauri` 根包）保持可构建、可发布、行为不变 |
| G2 | 功能对齐 | 43 个纳入范围工具的主路径（Tauri 46 个中 pdf/office/markdown 三个入口按用户决策不实现）、壳层五页（Welcome/Extensions/HistoryPanel/CommandPalette/SearchDialog 所属浮层）+ Settings/About/ClipboardDetectBar/ToolPanel + popout 窗口（范围内工具均可弹出；text_compare/text_editor 1100×720，其余 900×640）全部可用 |
| G3 | 信息架构/布局/交互对齐 | 32px 自绘标题栏（左品牌 + 工具菜单栏，中当前工具名 + popout，右窗控）、侧栏 224/56、tool shell + ConfigSection/ConfigRow + 左右分栏 + CodeEditor、快捷键/模态栈/IME/拖拽/右键菜单/虚拟滚动/Tab 焦点环 |
| G4 | 视觉按 Argus/GPUI Kit | 主题 token 化、亮/暗、7 套调色板（obsidian/deep-sea/twilight/emerald-night/daylight/custom + 默认）、100%/200% DPI 并排比对 |
| G5 | 数据契约不破 | `config.json`、`history.jsonl`、`.window-state.json` 格式与路径不变；localStorage 等价存储 + 首次导入 + 回退策略 |
| G6 | 质量门禁 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test` 全绿；无头 UI 测试断言几何与状态；非 Windows stub 编译通过 |
| G7 | 可日常使用 | release 二进制完成 43 个纳入范围工具的主路径；收藏/最近/历史/设置持久化；与 Tauri 版可来回切换 |

### 1.2 非目标

- 不复刻 Argus 的 Processes / Performance / History 页面与任务管理器布局。
- 不删除、不破坏 Tauri/React 壳；不改前端构建流程（Vite/Monaco/PDF 资产拷贝）。
- 不在 `qraft-core` 引入 `tauri`；不在 UI 层复制业务规则。
- 不做移动端/Web 版；Windows 为交付优先，macOS/Linux 至少编译通过（平台 stub）。
- 不追求与 WebView 渲染的像素级一致，按 GPUI 文本/控件规范做视觉等价（见 §2 A2）。

---

## 2. 验收标准（量化，缺一不可）

| ID | 标准 | 量化口径 | 证据 |
| -- | ---- | -------- | ---- |
| A1 | 台账零悬空 | `01-ui-parity-inventory.md` 每行有「已实现 / 降级（含 04 决策 ID）/ 砍掉（含 04 决策 ID）」之一；无 `待实现` 行；脚本 `node scripts/check-gpui-ledger.mjs` 校验 | 台账 + 校验脚本输出 |
| A2 | 视觉等价 | 同窗口尺寸（1200×800 默认，另测 1440×900）、100%/200% DPI、亮/暗：布局顺序、间距、字号、圆角、边框、图标、选中/悬停/焦点态与 Tauri 截图并排一致；差异逐条进台账 | `prd/gpui-migration/evidence/*.png` 并排图（命名 `<view>-<palette>-<mode>-<dpi>.png`） |
| A3 | 交互 | 快捷键表全覆盖（01 台账 SHORTCUT-*）；模态栈同时只开一个、Esc 只关顶层、焦点归还；中文 IME 输入；文本/文件拖拽；右键菜单；虚拟滚动；Tab 焦点环 | 无头测试（几何/焦点/文本断言）+ 真实窗口手工清单 `evidence/manual-checklist.md` |
| A4 | 可直接用 | release 二进制完成 43 个纳入范围工具的主路径（每工具至少 1 条主路径 + 1 条错误路径）；收藏/最近/历史/设置持久化；与 Tauri 版共用数据路径并可回退 | `evidence/smoke.md` 逐工具勾选 + `scripts/gpui-smoke.ps1` 启动/退出/数据比对 |
| A5 | 质量门禁 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test` 全绿（含 `qraft-core` 与 `qraft-runtime`）；Tauri 侧 `cargo test`/`pnpm test` 零回归；`cargo check --target x86_64-unknown-linux-gnu`（stub 或真编）通过 | CI 两个 job 绿 + 本地日志 |
| A6 | 无头 UI 测试 | 壳层视图与 ConfigSection/表格/对话框等关键组件用 gpui-base `test_support()` + `snapshots()/find()` 断言 bounds/visible/focused/label/value；交互用 `VisualTestAppContext` 模拟按键/鼠标；能截图时做亮暗自拍比对 | `tests/headless_*.rs` + `evidence/headless/` |
| A7 | 性能对照 | 冷启动（到主窗口可见）、空闲 RSS、空闲 CPU、万级列表滚动、编辑器 10 万行输入，给出 GPUI vs Tauri 对照数字；冷启动不得比 Tauri 基线慢 >20ms 以外的合理性判断（GPUI 预期更快，需实测） | `prd/gpui-migration/evidence/performance.md`，扩展 `scripts/perf-baseline.ps1` |
| A8 | 非 Windows | macOS/Linux 至少 `cargo check` 通过（平台 stub 允许）；CI 不红 | CI matrix 或 `--target` check 日志 |

### 2.1 视觉基线获取方式

- 先在 Tauri 版按固定脚本（`scripts/gpui-capture.ps1`，新建）截取：Welcome、Extensions、CommandPalette、SearchDialog、HistoryPanel、Settings、About、ToolPanel（3 个代表工具）、popout 工具 ×2、剪贴板检测条、7 套调色板 × 亮暗 × 100%/200%。
- 截图存 `prd/gpui-migration/baseline/`（Tauri）与 `evidence/`（GPUI），文件名同构便于并排。
- 同一尺寸/DPI 用 Windows 显示缩放切换（100%/200%），不改 CSS 变量；GPUI 侧用 `WindowOptions` 的 scale factor 验证。

---

## 3. 实测基线（2026-12-03）

| 维度 | 实测值 | 来源 |
| ---- | ------ | ---- |
| 工具 | 46 个 `registerTool`（`apps/desktop-tauri/src/tools/registry.ts`）；48 条目录条目（`apps/desktop-tauri/src/lib/tool-catalog.ts`） | grep |
| Rust 后端工具 | 10 个 backendId；10 个 `register_tool!` + 2 个 `register_stream_tool!`（2 个流式工具同时注册普通入口） | `qraft-core/src/tools/`、`Cargo.toml` |
| IPC 命令 | 62 条（`crates/qraft-tauri/src/lib.rs:269-332` 的 `generate_handler!`）；分组：工具执行 9 / 配置历史 6 / 文件系统 33 / 媒体网络系统窗口 14；复用分档 22 直接复用 / 20 下沉 `qraft-runtime` / 20 GPUI 壳重写（详见 03） | 精确计数 |
| 事件 | 17 个事件名、19 处 `emit`（`tool_*` 6、`config_changed` 2、`history_*` 2、`fs:*` 2、`app:*` 6、`update-*` 2）；`history_cleared` 只发不收；`window.emit_to` 定向投递 1 处（popout close） | 03 §7 |
| Tauri 插件 | 6 个：dialog、clipboard-manager、shell、updater、window-state、single-instance；**无托盘 / 无全局热键 / 无系统通知 / 无开机自启 / 无系统消息框 / 无打印**（`window.print()` 仅 `MarkdownEditor.tsx:1080` 一处，已进砍掉清单） | `Cargo.toml:17-24`、`crates/qraft-tauri/src/lib.rs:125-152` |
| UI 原语 | 35 个 `apps/desktop-tauri/src/components/ui/*.tsx`（含非 Radix 自研：window-controls、code-editor、line-editor、font-picker、theme-mode-toggle 等） | 文件计数 |
| CodeEditor 使用点 | `<CodeEditor` 63 处 / 69 个文件提及 | grep |
| 主题 | `apps/desktop-tauri/src/styles/globals.css` 180 个唯一 CSS 变量；7 套 palette；亮/暗用 `.dark` | 解析 |
| i18n | 主 locale `zh-CN.json` 438 叶子 key；`locales/tools/` 90 个文件（45 组 zh/en）；en 缺失由 `en-locale-sweep.test.tsx` 强制 | 解析 |
| 前端规模 | `src` 486 个 ts/tsx（100 个测试）；`apps/desktop-tauri/src/tools/*.tsx` 30,093 行；评估文档：生产前端 70,313 行/296 文件，前端测试 29,278 行/190 文件 | wc / 评估文档 |
| Rust 规模 | 20,497 行；`qraft-core` + Tauri 壳 | 评估文档 |
| Rust 模块 Tauri 耦合 | `store/`、`media/`、`net/`、`regex_lab/` **已 Tauri-free**；`shell/`（file_open、fs_reveal、updater、state）与 `commands/` 耦合 `tauri` | grep `use tauri` |
| 数据路径（实测） | `%APPDATA%\cn.wait.qraft\`：`config.json`（1.8MB 实数据）、`history.jsonl`、`.window-state.json`、`file-history/`；WebView2 localStorage 在 `%LOCALAPPDATA%\cn.wait.qraft\EBWebView\Default\Local Storage\leveldb` | 磁盘检查 |
| config.json schema | `version` / `general` / `theme` / `shortcuts`（26 键）/ `tool_prefs`（6 键）/ `editor` | 实数据解析 + `qraft-runtime/src/store/config.rs` |
| history.jsonl 行格式 | `{"tool_id","input_summary","output_summary","timestamp","duration_ms"}` | 实数据 |
| window-state 格式 | `{"main":{"width","height","x","y","prev_x","prev_y","maximized","visible","decorated","fullscreen"}}` | 实数据 |
| 性能基线 | 冷启动 164ms（热缓存）、主进程 RSS 33.2MB、空闲 CPU 0.5–1.4%、WebView2 ~350MB；JSON 小输入 23.6µs；IPC 小输入 0.59–0.79ms、1MB 17.9–28.8ms | `docs/performance-baseline.md` |
| CI | 3 job：lint（ubuntu-22.04）、test、audit；现有审计只扫 Tauri lock | `.github/workflows/ci.yml` |
| 工具链 | rustc/cargo 1.100.0（2026-12-04 本机实测；评估文档的 1.96 为旧快照）；`gpui-kit 0.11.0` 已缓存并实测编译（812 crates，8m04s，debug exe 54.9MB，窗口创建成功） | `docs/gpui-migration-assessment.md` |
| popout 窗口 | 范围内 43 工具均可弹出（`isPopoutSupported` = 目录条目非 special，`apps/desktop-tauri/src/lib/popout-window.ts:52`）；Tauri 基线 5 个声明 `popoutSize`，仍在范围的是 text_compare 1100×720（tool-catalog.ts:496）、text_editor 1100×720（:566），其余 900×640（markdown/pdf/office 的尺寸随工具砍掉） | grep |
| tauri.conf | identifier `cn.wait.qraft`，version 0.3.8，主窗口 1200×800（min 800×600，visible false 由前端显示），26 组 fileAssociations/40 扩展名，updater 已启用 | 配置文件 |

> 旧评估文档中的 `47 工具 / 56 处 CodeEditor / 34 文件` 为当时快照，已过时；台账以本次实测为准并登记 `DIFF-BASE-01/02/03`。

---

## 4. 目标架构

### 4.1 交付形态与 crate 边界

```
src-tauri/
  Cargo.toml            # 现有 workspace 根（root package qraft，Tauri）
  qraft-core/           # 工具引擎（Tauri-free，已有）
  qraft-runtime/        # 新增：Tauri-free 共享运行时（下沉自 Tauri 壳，见 §4.4）
  qraft-gpui/           # 新增：GPUI 壳（bin qraft-gpui.exe）
  apps/desktop-tauri/src/                  # 现有 Tauri 壳代码（commands/shell/store/...），改为薄封装
```

依赖方向（单向，禁止反向）：

```
qraft-gpui ──> qraft-runtime ──> qraft-core
     │                                ^
     └──────────────> qraft-core ─────┘
qraft (Tauri 根包) ──> qraft-runtime ──> qraft-core
```

- `qraft-core`：工具注册表、`Tool`/`StreamingTool` trait、executor（超时/取消/panic 隔离）、全部后端工具。禁止引入 `tauri`。
- `qraft-runtime`：**只放「GPUI 与 Tauri 都需要、且当前已在 Tauri 壳里被测试覆盖」的非 UI 编排**：config/history/file-history 存储、媒体处理（large_file/png/gif/text_encoding/fs_write）、net/ip_lookup、regex_lab 引擎、路径授权模型。不得依赖 `tauri`、不得依赖 GPUI。
- `qraft-gpui`：壳层、视图、主题、i18n、状态、服务、窗口；依赖 `gpui`（即 gpui-kit 包）与 `qraft-runtime`/`qraft-core`。
- `qraft`（Tauri 根包）：命令层改为薄封装调用 `qraft-runtime`；前端契约（62 命令 + `CommandResponse` envelope）不动。

### 4.2 `qraft-gpui` 目录（按 omnipass 38 映射）

```
apps/desktop-gpui/
  Cargo.toml
  build.rs                 # Windows manifest/icon；codegen 新鲜度检查
  apps/desktop-tauri/src/
    main.rs                # boot 顺序：日志 → 数据目录 → 单实例 → theme/i18n 初始化 → app().run()
    boot/{app,window,data_dir,single_instance,logging}.rs
    theme/{mod,tokens,resolver,generated/*.rs,fonts,radius,spacing}.rs
    i18n/{mod,lang,generated/{zh_cn,en_us}.rs,format}.rs
    routing/{mod,route,open,history}.rs
    state/{mod,prefs,ui,favorites,recents,config,history,tool_state,search,handoff,menubar}.rs
    service/{mod,tools,config,history,fs,clipboard,dialog,shell,updater,window,fonts,assets,dnd}.rs
    views/{mod,titlebar,sidebar,menubar,tool_panel,welcome,extensions,popout,clipboard_bar}.rs
    dialogs/{mod,command_palette,search,history,settings,about,rename,confirm}.rs
    widgets/{mod,config_section,config_row,code_editor,table,virtual_list,tree,icon,toast,tooltip,diff,empty_state}.rs
    tools/                 # 43 个工具视图（仅纳入范围者；按域分子目录，与 apps/desktop-tauri/src/tools 结构对应）
  tests/{pure_*, headless_*, golden_*}.rs
  assets/{icons,file-assoc,fonts?}   # 图标从 apps/desktop-tauri/src/assets 复制或引用，不重复维护
```

纯逻辑（无窗口依赖，可普通单测）：`theme/tokens.rs` + `resolver.rs`、`i18n/*`、`routing/route.rs`、`state/*`（serde 与业务规则）、`service/tools.rs` 的过滤/排序/摘要、工具内的纯函数（校验/格式化/主题换算）。

### 4.3 依赖与版本锁

```toml
[workspace.dependencies]
gpui = { package = "gpui-kit", version = "=0.11.0" }
gpui-kit-assets = "=0.11.0"          # 若需要内置图标/字体资源
qraft-core = { path = "../qraft-core" }
qraft-runtime = { path = "../qraft-runtime" }
```

- `use gpui_kit::*;` 即 GPUI（**实际锁定 `gpui-pre 0.3.14`**，`gpui-kit-0.11.0/Cargo.toml:275-277` 以 `version = "=0.3.14", package = "gpui-pre"` 传递依赖；本地 registry 同时存在 0.3.12，读源码/写 API 时不要抄错版本）；组件走 `gpui::component::*`；窗口必须经 `gpui::open_window` 创建（内部套 `base::Root`，见 `gpui-kit-0.11.0/src/lib.rs:181`）。
- 平台能力依赖：`arboard = "3"`（剪贴板）、`rfd`（文件对话框，0.16/0.17 在 M0 定版）、`notify = "8"`（文件监视）、`interprocess` 或 Win32 命名管道（单实例转发）；Windows 专有 API 经 `windows` crate 0.61（已在 Tauri 依赖树缓存）。
- **平台门控（DIFF-ARCH-03）**：GPUI 依赖放在 `[target.'cfg(windows)'.dependencies]`；非 Windows 只编译 `main.rs` 的平台 stub，不链接 GPUI/Vulkan/X11，CI 的 `gpui-linux-stub` job 因此无需系统图形库。
  - **2026-12-12 第 21 轮更新**：已撤销该门控——GPUI 改为三平台共用依赖，`main.rs` 不再有平台 stub；Windows 专有 crate 仍留 target 段。CI 换成 `gpui-linux`（安装 X11/Wayland/fontconfig 系统库）与 `gpui-macos` 两个真编 job。macOS/Linux 的首轮 CI 验证与安装器/公证仍待后续批次（见 `38-round21-completion-plan.md`）。
- 不沿用 omnipass 的 gpui-kit 0.10，不照搬 Argus 的 vendored gpui 1.100 工具链。
- 版本升级流程：先升级 `gpui-kit` 与配套 `gpui-pre-*` 全家桶，跑 `02-gpui-kit-api-map.md` 的核对清单，再合入。
- 新增第三方依赖准入：纯 Rust、无网络、许可证 MIT/Apache-2.0/BSD、能在 CI 三平台编译；每次新增在 03 文档登记。

### 4.4 业务复用与下沉（M0/M3 的前置重构）

实测 `crates/qraft-tauri/src/{store,media,net,regex_lab}` 已无 `tauri` 引用，下沉为 `qraft-runtime` 的成本低、风险小：

| 现有模块 | 内容 | 下沉目标 | 前置测试 |
| -------- | ---- | -------- | -------- |
| `apps/desktop-tauri/src/store/config.rs` | `ConfigStore` trait + `JsonConfigStore`（config.json 原子写） | `qraft-runtime/src/store/` | 现有 store 测试补齐：默认值合并、`version` 迁移、损坏文件回退 |
| `apps/desktop-tauri/src/store/history.rs` | `HistoryStore` trait + `JsonlHistoryStore`（追加/裁剪） | 同上 | 追加顺序、max_history 裁剪、非法行跳过 |
| `apps/desktop-tauri/src/store/file_history.rs` | 文件历史索引（`file-history/`） | 同上 | 增删改查 |
| `apps/desktop-tauri/src/media/*` | large_file 行索引/窗口、png、gif、text_encoding、fs_write | `qraft-runtime/src/media/` | 已有单元测试；补大文件边界 |
| `apps/desktop-tauri/src/net/ip_lookup.rs` | 域名白名单 + ureq 查询 | `qraft-runtime/src/net/` | mock 网络，不真连 |
| `apps/desktop-tauri/src/regex_lab/*` | 正则引擎共享逻辑（live/tests/codegen/debug） | `qraft-runtime/src/regex_lab/` | 现有测试 |
| `commands/fs.rs` 中的路径授权集合 `AuthorizedPaths` | 拖放授权模型 | `qraft-runtime/src/fs/authorize.rs` | 授权/拒绝矩阵 |

约束：Tauri 命令改为薄封装（同一函数签名与返回 envelope）；`cargo test`、`pnpm test`、`pnpm typecheck` 全绿才算完成；每步一个可回滚提交。Tauri 独有的窗口态/更新器/对话框/剪贴板/Shell 打开**不下沉**，GPUI 侧按 Windows API 重建（见 §4.7）。

> **执行修正（2026-12-04，DIFF-ARCH-02）**：M0 只下沉 `paths` / `store` / `media::fs_write`（已完成，38 个 runtime 测试全绿）。`media::{large_file,png,gif,text_encoding}`、`net/ip_lookup`、`regex_lab` 随首个消费者里程碑（M4/M5/M6）下沉，避免 GPUI 早期编译未使用的重依赖（png/oxipng/gif/ureq）。搬移方式不变：纯搬移 + Tauri `pub use` 薄层 + 原有测试全绿。

### 4.5 i18n 生成管线

- 真相源仍是 `apps/desktop-tauri/src/i18n/locales/zh-CN.json`、`en-US.json` 与 `locales/tools/*.json`（45 组片段，构建期合并）。
- `scripts/gen-gpui-i18n.mjs`：读取上述文件 → 合并（与 `apps/desktop-tauri/src/i18n/index.ts` 合并规则一致：主 locale 打平 + 工具片段前缀）→ 生成 `qraft-gpui/src/i18n/generated/{zh_cn,en_us}.rs`（`pub static KEYS: &[(&str,&str)]` 的有序表 + 二分查找访问器），并生成 `key_count` 常量。
- en 缺失键在生成时回退到 zh 值并计数；Rust 测试断言 zh/en key 集合一致（等价 `en-locale-sweep`）且 key_count 与 JSON 解析结果一致；生成文件头写来源哈希，CI 校验「生成物与源一致」（`--check` 模式）。
- 不手抄、不运行时读文件；`t!` 宏按 `Lang` 查表，未命中返回 key 并在 debug 下 `warn!`。

### 4.6 主题生成管线

- **颜色来源（2026-12-03 核实）**：`gpui-component 0.11` 已自带 `theme::color::oklch(lightness, chroma, hue) -> Hsla`（`gpui-component-0.11.0/src/theme/color.rs:149`，实现为 OKLab→linear sRGB→sRGB 并逐通道裁剪，无 alpha；alpha 走 `Colorize::opacity`）。
- `scripts/gen-gpui-theme.mjs`：解析 `apps/desktop-tauri/src/styles/globals.css` 的 `:root`、`.dark`、`[data-palette="..."]` 块 → 解析 `var()` 间接引用与 `oklch()`/`hsl()`/`rgb()`/hex → **直接生成 `oklch(L, C, H)` 常量**（调用 gpui-component 的换算，避免自研公式偏差；含 `/ N%` 的 token 生成 `(L, C, H, alpha)` 四元组，构造时套 `.opacity(a)`）→ 输出 `qraft-gpui/src/theme/generated/{default,obsidian,deep_sea,twilight,emerald_night,daylight,custom}.rs`（每个 palette × light/dark 的 `Hsla` 常量与 token 名）。
- **兜底**：若 M0 抽样发现库的换算与 WebView2 CSS 实测相差 >1 个 8bit 步进（矩阵常量或裁剪顺序不同），生成脚本加 `--srgb` 开关，回退为自研 OKLab→sRGB 精确转换后写 `Rgba` 常量；两种产物共用同一个 token 结构体，视图层无需改动（登记 DIFF-THEME-02 记录选择）。
- 两层映射：① `QraftTokens`（自绘用，覆盖壳层已用的语义组：background/foreground/card/popover/sidebar/border/input/ring/primary/…/titlebar/mica-tint/editor-*/hero-*/kpi-*/md-*/hl-*）；② `gpui_component::Theme` 语义 token 映射（内置控件跟随），通过 `Theme::apply_semantic_config_str` 写入 JSON（见 02 文档）。
- 验证：① 生成脚本对每个 palette 抽样 ≥8 token 输出 sRGB hex，与浏览器 `getComputedStyle` 实测值比对（人工核对一次，存 `evidence/theme-samples.md`）；② Rust 单测：sRGB→OKLCH→sRGB 往返误差 <1/255，亮暗 token 差异断言；③ 无头测试断言标题栏/侧栏背景色等于 token 常量（不是硬编码色）。
- 字体：跟随设置 `general.font_size` 与两族 token（UI sans / mono），在 GPUI 用 `font_family` + `px(size)` 映射；候选字体枚举直接用 GPUI 内置 `TextSystem::all_font_names()`（`gpui-pre-0.3.14/src/text_system.rs:290`），**不需要**迁 DirectWrite 自实现（现有 Rust `list_system_fonts` 仍服务 Tauri 壳）。

### 4.7 系统能力清单（Qraft 实际需要，不抄 Argus）

| 能力 | Tauri 现状 | GPUI 方案 | 里程碑 |
| ---- | ---------- | --------- | ------ |
| 单实例 + 二次启动转发文件 | `tauri-plugin-single-instance`（mutex 名 `{identifier}-sim`，`windows.rs:66-80`） | 命名 mutex + 命名管道（`interprocess` 或 Win32 `CreateNamedPipe`），**mutex 名必须用 `{identifier}-gpui` 后缀**（否则与 Tauri 壳互斥、先启动者胜，SYS-004/DIFF-SYS-08）；argv 路径转发到首实例 | M8 |
| 文件关联（26 组/40 扩展名） | tauri.conf `fileAssociations` + NSIS 安装器 | 安装器注册表（NSIS 脚本，复用 Tauri 产物同一注册表键）；GPUI 解析 argv/open-with | M8 |
| 拖放文件进窗口 | Tauri `onDragDropEvent` + `fs_authorize_dropped_paths` | **GPUI 已有原生拖放**：`on_drop::<ExternalPaths>` / `FileDropEvent`（`gpui-pre-0.3.14/src/interactive.rs:715/758`，平台 FileDrop 由 `window.rs:6175-6208` 合成 `active_drag` 再按 hitbox 派发），不需要 `WM_DROPFILES`/`IDropTarget` 自建；授权走 `qraft-runtime::fs::authorize` | M1 打通窗口级 / M8 完整 |
| 窗口状态 | `tauri-plugin-window-state` 写 `.window-state.json`（实测写盘是 `fs::write` 非原子、对每个 label `or_insert_with` 后无删除路径，动态 popout 会让文件无限膨胀，`lib.rs:117-145/:437-444`） | 自管同格式文件（字段已实测），主窗口 + 每个已开 popout 各自 entry；原子写 + 关闭窗口时删除 entry + 启动时 prune；多显示器负坐标按 `x/y/prev_x/prev_y` 原样保留 | M1 |
| 多窗口 / popout | WebviewWindow（`isPopoutSupported` 对范围内 43 个工具全开：`apps/desktop-tauri/src/lib/popout-window.ts:52`） | `gpui::open_window` 按需创建（主窗 + 每工具单实例 popout），窗口间事件用 GPUI entity/全局 channel | M2/M6 |
| 更新器 | `tauri-plugin-updater`（签名 + GitHub release） | 自实现：检查 feed（同 endpoint JSON）、下载、签名校验（minisign/ed25519）；首版先「检查 + 打开下载页」，自动安装进 04 决策 | M8 |
| 剪贴板读写 + 检测条轮询 | `tauri-plugin-clipboard-manager` | `arboard`（已缓存）；轮询在后台 executor，内容哈希去重 | M2 |
| 系统对话框（打开/保存/文件夹） | `tauri-plugin-dialog` | `rfd`（已缓存，GPUI 生态常用，支持 async）；路径授权同一套 | M2 |
| Shell 打开外部/资源管理器 | `tauri-plugin-shell` / `fs_reveal_in_explorer` | `std::process::Command` + `ShellExecuteW`（Rust 已有 Win32 代码可下沉）；白名单校验 | M2 |
| 系统字体枚举 | Rust `list_system_fonts`（DirectWrite） | GPUI 内置 `TextSystem::all_font_names()`（`gpui-pre-0.3.14/src/text_system.rs:290`）直接枚举；Tauri 侧原命令保留不动 | M2 |
| 云母/亚克力背景 | `window-vibrancy` | GPUI 原生 `WindowBackgroundAppearance::MicaBackdrop`（`gpui-pre-0.3.14/src/platform.rs:2989`，Windows 实现直连 `dwm_set_window_composition_attribute(hwnd, DWMSBT_MAINWINDOW=2)`，`gpui-pre-windows-0.3.14/src/window.rs:934-940`；需 Win11 build ≥22621），**不需要** window-vibrancy；不可用回退纯色 | M1 |
| 托盘 / 全局热键 / 开机自启 / 服务 | Qraft **没有** | 不做（不引入） | — |
| 深链 / 协议注册 | 无 | 不做 | — |

### 4.8 数据路径、持久化与迁移/回退

- **路径（实测）**：配置 `%APPDATA%\cn.wait.qraft\config.json`；历史 `history.jsonl`；文件历史 `file-history/`；窗口态 `.window-state.json`；Markdown 资产 `markdown_assets/`。开发形态用 `cn.wait.qraft.dev`（与 `pnpm tauri dev` 一致）。
- GPUI 启动时解析同一 identifier 路径（硬编码 `cn.wait.qraft`，dev 用 `cn.wait.qraft.dev`），**不**用 `directories` 的 `ProjectDirs` 组织/应用名推导（会得到 `Roaming\wait\qraft`，与 Tauri 不一致——这是必须记录的坑）。
- 并发写保护：原子写（temp + rename，复用 `atomicwrites`）；启动时获取 `qraft.lock`（advisory lock），检测到 Tauri 版持有则提示「另一版本正在运行，本次以只读模式启动或退出」。
- **localStorage 等价存储**：GPUI 新建 `prefs.json`（`%APPDATA%\cn.wait.qraft\prefs.json`，schema 由 01 台账 STATE-* 定义）：favorites、recents、theme palette/mode、window prefs、tool menubar 展开态、命令面板最近项等。首次启动：
  1. `prefs.json` 存在 → 直接用；
  2. 不存在且检测到 WebView2 Local Storage LevelDB → 只读解析（Chromium LevelDB + Snappy，`rusty-leveldb` + `snap` 读取；**路径为 `%LOCALAPPDATA%\\cn.wait.qraft\\EBWebView\\Default\\Local Storage\\leveldb`，不在 Roaming**，实测存在；解析失败不阻断，记日志）；
  3. 失败或不存在 → 用默认值，并在设置页提供「导入 Tauri 偏好 JSON / 导出当前偏好」；
  4. 回退到 Tauri 版：Tauri 完全不受影响（GPUI 只读 WebView2 数据，不写）；`prefs.json` 删除即回到首次状态。
- `config.json` 写回必须保持 schema 与未知字段保留（serde `#[serde(flatten)]` 收集未知键再写回，已由 `qraft-runtime` 单测覆盖），避免破坏 Tauri 版；`history.jsonl` 只追加，不重排。

### 4.9 CI

- 新增独立 job `gpui`（ubuntu-22.04）：安装 GPUI Linux 依赖（X11/Wayland 系统库，与 Argus CI 对齐）、`cargo fmt --check -p qraft-gpui -p qraft-runtime`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、`cargo test -p qraft-gpui -p qraft-runtime`、`cargo check -p qraft-gpui --target x86_64-unknown-linux-gnu`；使用 `Swatinem/rust-cache` 单独 key（按 `qraft-gpui/Cargo.lock` 或 workspace lock + `gpui` 前缀）。
- 现有 3 个 job 不动；GPUI crate 加入 workspace 但**不加入 `default-members`**，所以 `cargo test`/`cargo clippy --all-targets`（根目录）不会编译 GPUI，Tauri CI 不变慢。
- 风险检查：workspace 合并 lock 后 `cargo audit` 会扫到 GPUI 依赖；M0 先本地跑，若新增 advisory 导致红，则改为独立 workspace（`apps/desktop-gpui/Cargo.toml` 自带 `[workspace]`）并登记 `DIFF-ARCH-01`。
- 生成物校验 job：`node scripts/gen-gpui-i18n.mjs --check` + `node scripts/gen-gpui-theme.mjs --check` + `node scripts/check-gpui-ledger.mjs`。

---

## 5. 里程碑 M0–M9

> 每个里程碑 = 1–3 批；每批结束必须：fmt/clippy/test 绿 → 真实窗口截图（亮/暗）→ 更新台账与差异表 → 独立可回滚。

| 里程碑 | 名称 | 交付物 | 退出判据 |
| ------ | ---- | ------ | -------- |
| **M0** | 工程基座 | `qraft-runtime` 首批（paths/store/fs_write）；`qraft-gpui` crate 加入 workspace；gpui-kit 0.11 锁定；`main.rs` 启动最小窗口（1200×800，无边框 + 32px 自绘标题栏 + WindowControlArea：拖动/双击最大化/最小化/最大化/关闭）；theme/i18n 生成脚本 + 生成物 + 校验测试；日志（tracing）；CI `gpui` job；无头测试骨架（`test_support` + bounds 断言） | `cargo run -p qraft-gpui` 出窗口且窗控可用；生成脚本 `--check` 通过；`cargo test -p qraft-gpui` 绿；CI gpui job 绿；截图 `evidence/m0-window-*.png` |
| **M1** | 壳层与主题 | 数据目录/配置读取（复用 config.json）；7 palette（各自固定明暗）+ 字体 token；侧栏 224/56 + 折叠动画 + 工具分组；标题栏工具菜单栏（工具菜单 + 当前工具名 + popout 按钮）；Welcome/Extensions 页面；ToolPanel 骨架；路由（openTool/toolId → 视图）；快捷键注册表与分发框架；窗口态读写；收藏/最近使用（prefs.json）+ 首次导入；单例锁 | 7 palette 截图与基线并排；折叠/展开、菜单下拉、欢迎页工具卡打开主路径可用；快捷键 Ctrl+B/Ctrl+K 生效；`cargo test` 绿；台账 SHELL-/THEME-/I18N-/STATE- 行全部落地 |
| **M2** | 浮层与检索 | CommandPalette（模糊搜索 + 最近/收藏分组）；SearchDialog + 全局搜索索引；HistoryPanel（虚拟列表）；Settings（通用/主题/快捷键/关于/更新六个页签对齐现状）；About + 更新日志渲染；RenameDialog；确认对话框；模态栈（同时只开一个、Esc 关顶层、焦点归还）；右键菜单；Tooltip；Toast；剪贴板检测条；中文 IME 验证；系统对话框/Shell 打开/字体枚举接线；popout 窗口（5 个自定义尺寸基准 + 缺省 900×640） | 浮层截图并排；Esc/焦点/模态栈无头测试；IME 手工清单；popout 打开/关闭/窗口态恢复；台账 DIA-/SHORTCUT-/UI-/SYS- 行落地 |
| **M3** | 简单工具（20 个，实测 <250 行或轻量） | 工具视图注册表（46 项，toolId 与现有四处一致）；ConfigSection/ConfigRow 标准件；空态/错误态/复制/发送到菜单；工具执行服务（直接调 qraft-core executor，不走 IPC）；10 个 Rust 后端工具接线；19 个简单工具主路径 | 19 工具冒烟 + 截图；toolId 一致性测试（registry.rs ↔ apps/desktop-tauri/src/tools/registry.ts ↔ tool-catalog.ts ↔ qraft-core register_tool!）；台账 TOOL-* 行（19）落地 |
| **M4** | 中等工具（10 个，250–600 行） | CodeEditor 基础版（语法高亮可选降级、行号、选区、撤销重做、查找/替换单文件、Tab/缩进、右键菜单、大文件只读）；图片/二维码/表格类工具（虚拟表格/树）；剩余 21 个工具主路径 | 21 工具冒烟；编辑器无头测试（输入/选区/查找）；万级列表滚动帧率；台账 21 行落地 |
| **M5** | 复杂工具（7 个，>600 行） | JsonFormatter（树/表格/历史/文档多标签）；RegexTester（高亮/测试表/代码生成）；Base64Codec（双向/拖放/大文件流式）；TextProcessor（多模式）；ImageConverter | 5 工具主路径 + 边界；台账对应行落地 |
| **M6** | 编辑器与代码工作区（1 工具） | `code-editor-workspace` 多标签、跨文件查找替换、diff 视图、打开/保存/另存、编码切换、文件监视、大文件窗口化；text_compare/duplicate_detector 的 diff 渲染（Markdown 编辑器按用户决策暂缓，不在本版） | 编辑器 10 万行输入性能达标并记录；跨文件查找替换正确性；台账 SHELL/TOOL 编辑器行落地 |
| **M7** | 重资产落地（5 工具） | color_blindness/image_converter/png/image_metadata/video_to_gif 全量重建；pdf/office/markdown 入口按 `04` 决策砍掉/暂缓（不实现视图，仅登记差异）；差异表逐项闭环 | 04 中每项有实现或已登记砍掉；截图/说明；用户已确认 |
| **M8** | 系统集成与发布 | 单实例/文件关联/拖放/更新器/发布打包（NSIS + 便携版）；release 说明与回退说明；双壳数据一致性验证脚本；`scripts/gpui-smoke.ps1` | `qraft-gpui.exe` 安装后双击文件可打开对应工具；更新检查可用；回退文档可执行；Smoke 全绿 |
| **M9** | 验收 | 台账零悬空校验；视觉并排全量；交互清单；性能对照报告；CI 全绿；release 二进制日常可用 | §2 A1–A8 全部有证据；用户验收 |

> **工具级里程碑口径**：以 `01-ui-parity-inventory.md` 每工具台账行的多数里程碑为准。Tauri 基线 46 = M3 20 + M4 10 + M5 7 + M6 2（text_editor、markdown_editor）+ M7 7；**GPUI 范围 43 = M3 20 + M4 10 + M5 7 + M6 1（text_editor）+ M7 5（color_blindness/image_converter/png/image_metadata/video_to_gif）**，pdf/office/markdown 三工具台账行状态改为砍掉(CAP-02/03/04)。实测单文件行数分布为 <250:17 / 250–600:19 / >600:10；台账把 250–400 行的轻量工具并入 M3 以平衡批次，M6/M7 的 4 个大工具按形态而非行数归位。批量实现时以台账为准，不再按行数重新分档。

### 5.1 批次预算（按当前单人会话估算，实际以完成判据为准）

| 批次 | 范围 | 说明 |
| ---- | ---- | ---- |
| B0 | M0 | 基座 + 生成脚本 + CI + 首张截图 |
| B1–B2 | M1 | 壳层两批（先布局与主题，后状态与路由） |
| B3–B4 | M2 | 浮层与检索两批 |
| B5 | M3 | 20 个简单工具（批量模板化） |
| B6–B7 | M4 | CodeEditor 基础版 + 10 个中等工具两批 |
| B8–B9 | M5/M6 | 复杂工具与编辑器工作区 |
| B10 | M7 | 图像/视频 5 工具与差异闭环 |
| B11 | M8 | 系统集成与发布 |
| B12 | M9 | 验收与报告 |

> 每批结束即产出截图与台账更新；任何能力缺口当批登记，不留到 M9。

### 5.2 M0 验证 spike（来自 02 API 映射的 V1–V12 + 03 系统能力实测 V13–V18，先验证再编码）

> 原则：不靠记忆写 GPUI 代码。每条在 M0 用 `rg`/`sed` 读已缓存 crate 源码或写 20 行探针确认，结论回写 `02-gpui-kit-api-map.md`；未验证项不得进入视图实现。

| # | 待验证 | 状态（2026-12-03） | 结论 / 验证方式 |
| --- | --- | --- | --- |
| V1 | `KeyBinding` 构造签名 | ✅ 已核实 | `gpui-pre-0.3.14/src/keymap/binding.rs:10` 结构体字段 `pub(crate)`；只有 `Keymap::new(Vec<KeyBinding>)`（`apps/desktop-tauri/src/keymap.rs:51`），绑定动作需经 `KeyBinding::new(action, keystrokes, predicate)`（M0 用探针确认该构造器） |
| V2 | `TestAppContext` / `add_window` / `simulate_*` 签名 | 待验证 | 读 `gpui-pre-0.3.14/src/test_context.rs`；visual context 在 `apps/desktop-tauri/src/app/visual_test_context.rs:385` |
| V3 | GPUI 是否有 OKLCH 类型 | ✅ 已核实 | `gpui-component-0.11.0/src/theme/color.rs:149` `pub fn oklch(f32,f32,f32)->Hsla`；gpui-pre 只有 `rgb()/rgba()`（`apps/desktop-tauri/src/color.rs:14/20`） |
| V4 | `InputBaseState::set_value` 等写值 API | ✅ 已核实 | `gpui-base-0.11.0/src/input/base/state.rs:1312` `pub fn set_value(...)` |
| V5 | `SearchInput` 是否存在 | 待验证 | `gpui-component-0.11.0/src/input/search.rs` |
| V6 | `ResizablePanelGroup` 面板尺寸配置 | ✅ 部分 | `gpui-base-0.11.0/src/resizable/panel.rs:38` `impl ResizablePanelGroup`（尺寸/最小尺寸参数 M0 读实现确认） |
| V7 | 窗口外观变化事件 | 待验证 | `gpui-pre-0.3.14/src/window.rs` 的 `on_appearance`/`WindowAppearance` |
| V8 | `Window::bounds()` / `is_maximized()` | 待验证 | `gpui-pre-0.3.14/src/window.rs` |
| V9 | local key context 层级规则 | 待验证 | `gpui-pre-0.3.14/src/keymap*.rs`（局部优先全局） |
| V10 | `Card` / `ButtonGroup` 是否在 gpui-component | 待验证 | `gpui-component-0.11.0/src/{card,button}.rs` |
| V11 | 单实例应用支持 | 待验证（大概率自研） | `gpui-platform-*/src` 无 SingleInstance → 自研命名 mutex + 管道（M8） |
| V12 | Tooltip 能否覆盖默认阴影 | 待验证 | `gpui-component-0.11.0/src/tooltip.rs:93-130`；Popover 的 `popover_shadow` 是 `pub(crate)`（`popover.rs:101,270`），大概率只能 `appearance(false)` 自绘 |
| V13 | Mica 背景 | ✅ 已核实 | `WindowBackgroundAppearance::MicaBackdrop`（`gpui-pre-0.3.14/src/platform.rs:2989`）+ `gpui-pre-windows-0.3.14/src/window.rs:934-940`；需 build ≥22621，不可用回退纯色 |
| V14 | 拖放 | ✅ 已核实 | `on_drop::<ExternalPaths>` / `FileDropEvent`（`gpui-pre-0.3.14/src/interactive.rs:715/758`，`window.rs:6175-6208`） |
| V15 | 字体枚举 | ✅ 已核实 | `TextSystem::all_font_names()`（`gpui-pre-0.3.14/src/text_system.rs:290`），不迁 DirectWrite |
| V16 | 单实例互斥命名 | ⚠️ 实测风险 | Tauri 的 mutex 名 `{identifier}-sim`（`tauri-plugin-single-instance-2.4.5/src/windows.rs:66-80`）；GPUI 必须用 `{identifier}-gpui` 后缀，否则两壳互斥（SYS-004/DIFF-SYS-08） |
| V17 | 关窗拦截语义 | ⚠️ 需自研 | Tauri `CloseRequested + prevent_close` 是异步两阶段；GPUI `on_window_should_close` 是同步布尔 → 自研「首次拒绝 + 确认后再关」状态机（SYS-023/DIFF-SYS-06），否则 popout 关不掉 |
| V18 | 窗口状态持久化 | ⚠️ 需自管 | `tauri-plugin-window-state` 写盘非原子、无 label 清理（`lib.rs:117-145/:437-444`）；GPUI 自管同格式文件 + 原子写 + prune（SYS-0xx/DIFF-SYS-05） |

---

## 6. 每批工作协议

1. **读**：台账对应行（ID + 证据 `file:line`）→ 现有 TSX/Rust 源码（按符号定位，不整文件读）→ `02-gpui-kit-api-map.md` 对应章节。
2. **纯逻辑先行**：先写无窗口依赖模块（排序/过滤/格式化/校验/主题换算/i18n 回退）+ 失败测试；再写视图；视图只做渲染与事件转发。
3. **质量门禁**：`cargo fmt`、`cargo clippy --all-targets -- -D warnings`、`cargo test`（含 qraft-core / qraft-runtime）；Tauri 侧行为与测试零回归。
4. **真实窗口验证**：启动窗口截图亮/暗，与 `baseline/` 并排核对；无头测试断言几何/焦点/颜色。
5. **台账**：更新 `01` 对应行为「已实现/降级/砍掉」；差异立即写进 `04` 或 `DIFF-*` 表；不推迟。
6. **回滚**：每批一个可回滚提交范围；不改 Tauri 前端构建、不删旧壳、不改已发布数据格式。
7. **证据**：截图命名 `<view>-<palette>-<mode>-<dpi>.png`；性能数字进 `evidence/performance.md`。

---

## 7. 双壳并存与回退

- **并存**：两个可执行文件（`qraft.exe` 与 `qraft-gpui.exe`）各自安装/独立运行；共用 `%APPDATA%\cn.wait.qraft` 数据目录（config/history/file-history/window-state），GPUI 额外 `prefs.json`。
- **启动互斥**：同一时刻建议只运行一个（启动锁提示），避免 config.json 并发写；两壳都使用原子写，最坏情况是后写覆盖，不产生损坏。
- **回退**：Tauri 壳完全不依赖 GPUI 的生成物与 `prefs.json`；删除 `qraft-gpui.exe` 即回到原状态。GPUI 首次启动对 WebView2 localStorage **只读**，不修改 Tauri 数据。
- **发布**：GPUI 首版单独分发（安装包 + 便携 zip），不替换 Tauri 自动更新通道；两壳共享版本号（`0.3.x`），在标题栏 About 中注明「GPUI 预览版 / 稳定版」。
- **数据回滚**：若 GPUI 写坏 `config.json`（格式错误），Tauri 版启动有损坏回退逻辑（现有）；GPUI 同样实现「解析失败 → 备份为 `config.json.bak-<ts>` → 默认值」。

---

## 8. 风险登记

| ID | 风险 | 概率/影响 | 对策 |
| -- | ---- | --------- | ---- |
| R1 | PDF/Office/Markdown/Mermaid/KaTeX/HTML 预览无对应能力（最大缺口） | 高/高 | `04-capability-decision-table.md` 先行决策；能降级就降级并显式提示；不静默假实现 |
| R2 | 中文 IME 在 gpui-pre 0.3.x 的成熟度 | 中/高 | M0 即做 IME 探针（输入「中文测试」+ 候选窗）；不通过则评估平台层补丁（Win32 IMM32 消息转发）并登记风险 |
| R3 | 无头 UI 测试能力不足（GPU/字体依赖） | 中/中 | 结构断言优先（gpui-base `ElementSnapshot`：bounds/visible/focused/label/value）；`capture_screenshot` 可用时做像素，不可用则 theme 常量单测 + 真实窗口截图证据；CI 设 `LIBGL_ALWAYS_SOFTWARE=1`/llvmpipe |
| R4 | 字体度量与 WebView 差异导致布局偏差 | 高/中 | A2 口径为「视觉等价」而非像素一致；用 token 间距/字号；截图并排逐项核 |
| R5 | 大文件/虚拟列表性能（GPUI 表格虚拟化需实测） | 中/高 | M4 先做 1 万行压测；10 万行编辑器 M6 做行窗口 + 只绘制可见行；不达标则登记性能差异 |
| R6 | 二进制体积（GPUI + 资源可能显著大于 Tauri 安装包） | 中/中 | M0 记录 debug/release 大小；strip + LTO + opt-level；目标 <60MB，超限登记并说明（PRD 30MB 针对 Tauri 安装包） |
| R7 | macOS/Linux 编译与 CI（X11/Wayland 依赖、平台 stub） | 中/中 | CI ubuntu 安装系统库；平台相关代码 `cfg` 隔离；非 Windows 可降级为「启动日志 + 空视图」stub |
| R8 | 数据迁移（localStorage → prefs.json） | 中/中 | 只读解析 LevelDB + 解析失败回退默认；提供导入/导出 JSON；Tauri 侧零改动 |
| R9 | GPUI Kit API 坑（Argus AGENTS 已列：hover 只能设一次、缓存视图不随父刷新、溢出内边距等） | 高/中 | `02` 文档逐条转译成 Qraft 侧规则；每批 review 时对照 |
| R10 | workspace 合并后 `cargo audit` 变红 / Tauri CI 变慢 | 中/中 | M0 实测；必要时改独立 workspace 并登记 `DIFF-ARCH-01` |
| R11 | 范围/时间（全量平价 20–29 人月） | 高/高 | 本计划按「可日常使用」优先；M9 前以台账 + 04 决策为边界；差异表是交付物的一部分，不追求隐藏债务 |
| R12 | clippy pedantic 与 gpui 代码风格冲突（如 `needless_pass_by_value`） | 中/低 | 优先改代码；个别 gpui 回调签名必须 by-value 时用 `#[allow]` + 注释；禁止全局放宽 lint |
| R13 | 双壳互斥：single-instance mutex 同名会让 Tauri/GPUI 只能跑一个 | 高/高 | GPUI 用 `{identifier}-gpui` 后缀（V16）；启动提示由两壳各自负责；发布说明写清「同时只建议跑一个」 |
| R14 | 动态 popout 把 `.window-state.json` 撑大 / 写坏 | 中/中 | GPUI 自管窗口态：原子写、关闭即删 entry、启动 prune（V18）；写坏时备份 `.bak-<ts>` 回默认 |

---

## 9. 差异登记制度

- 编号：`DIFF-<域>-<序号>`，域 = `BASE`（基线偏差）/`CAP`（能力降级，对应 04）/`UI`（视觉/布局）/`BEH`（交互行为）/`ARCH`（架构）/`OPS`（构建发布）。
- 每个差异必须写：**现象/证据**、**Tauri 行为**、**GPUI 行为**、**原因**、**影响面**、**是否需用户决策**。
- 能力类差异必须同步进 `04-capability-decision-table.md`，且在该工具视图上可见（如「GPUI 版暂不支持 X」提示 + 设置页说明），不允许只在文档里存在。
- 已登记但不实现的条目在台账状态列标 `砍掉(CAP-xx)`，不标「已实现」。

### 9.1 已登记差异索引（随批次追加）

| 编号段 | 主题 | 明细位置 | 当前处置 |
| ------ | ---- | -------- | -------- |
| BASE-01..14 | 计划期发现的事实偏差（46 工具、popoutSize 5 个、旧式 ConfigSection、DARK_PALETTES 重复、gpui-pre 0.3.14、OKLCH 库函数等） | `01-ui-parity-inventory.md` 附录 A | 已按实测校正计划与台账 |
| DIFF-SYS-01..08 | 平台/系统集成差异（gpui-pre 版本、路径授权语义、Mica、字体枚举、rfd 对话框、关窗语义、窗口态原子写、单实例互斥名） | `03-backend-service-map.md` 第二部分 §9 | 实现时按表执行，M8 回收证 |
| CAP-01..06 | 能力降级决策（编辑器子矩阵 / PDF / Office / Markdown / Mermaid·KaTeX / HTML 预览） | `04-capability-decision-table.md` §9 | **2026-12-04 用户确认**：CAP-01 同意；CAP-02/03 砍入口；CAP-04 暂缓；CAP-05/06 暂缓 |
| DIFF-ARCH-01 | workspace 合并后 `cargo audit` 变红则改独立 workspace | 本文件 §4.3、§8 R10 | **2026-12-04 实测：`cargo audit` exit 0（19 条 warning 级），无需独立 workspace** |
| DIFF-ARCH-02 | `qraft-runtime` 剩余模块（media/net/regex_lab）改为随消费者里程碑下沉 | 本文件 §4.4 | M0 先交付 paths/store/fs_write；后续纯搬移 + re-export |
| DIFF-ARCH-03 | 非 Windows 平台暂为可编译 stub（GPUI deps 仅 cfg(windows)） | 本文件 §4.3 | M8 前补 macOS/Linux 真实后端 |
| DIFF-ARCH-04 | 主题/i18n 生成走 `scripts/gen-gpui-*.mjs` + `--check`，不是 `build.rs` | §4.5/§4.6 | 生成物入库；CI 校验新鲜度 |
| DIFF-I18N-02 | 未命中 key 返回 `<missing>` 而非 key 本身（`t()` 返回 `&'static str`） | §4.5；台账 I18N-008 | M1 若需要原 key 再改为 `Cow<'static, str>` |
| DIFF-THEME-01/02 | `DARK_PALETTES` 单一来源；OKLCH 用组件库换算，差异超 1/255 时回退自研 sRGB | 本文件 §4.6 | M0 抽样比对后定案 |
| DIFF-UI-01..03 | `IpParser`/`ListComparer` 旧式配置区、`ImageConverter` 原生 range/color | `01-ui-parity-inventory.md` 附录 A BASE-12 | M3/M5 实现时按仓库统一标准收紧 |
| DIFF-UI-05 | 标题栏背景用 sidebar 基色，未做 `color-mix(border 60%, transparent)` 图层混合 | 台账 SHELL-058 | M2 主题层补齐混合 |
| DIFF-ARCH-05 | React/Tauri 机制类子项（Provider 嵌套、useEffect 清理、HMR 退订、localStorage 键名、Tauri IPC 事件信封、Monaco onMount 等）在 GPUI 单进程壳中不适用 | 台账 SHELL/DIA/STATE 相关行 | 可见结果由等价机制保留时仍记「已实现」；纯内部机制记「砍掉(DIFF-ARCH-05)」 |
| DIFF-BEH-01 | 工具高级子项（文档历史、转换/上下文菜单、pin/rename、批量菜单等）未逐项复刻，主路径可用 | 台账 TOOL-* 行 | 逐工具在台账标注；后续按用户优先级补 |
| DIFF-UI-06 | 工具次要视觉细节（统计徽标、精度警示、状态栏扩展）未复刻 | 台账 TOOL-*/UI 行 | 视觉细节差异，不影响主流程 |
| DIFF-SYS-09 | 更新检查打开 Releases 页，不内嵌下载/安装 | 台账 SYS 相关行 | 与 Tauri 行为差异；如需要再接 updater |
| BEH / OPS | 实现期新发现的交互/构建差异 | 逐批追加到本节 | 每批收尾必须登记，不留到以后 |

---

## 10. 交付物与证据清单

```
prd/gpui-migration/
  00-master-plan.md
  01-ui-parity-inventory.md
  02-gpui-kit-api-map.md
  03-backend-service-map.md
  04-capability-decision-table.md
  baseline/                 # Tauri 截图基线
  evidence/
    m0-window-*.png ...     # 每批截图
    theme-samples.md        # OKLCH→sRGB 抽样核对
    manual-checklist.md     # 交互/IME/拖拽/右键/焦点
    smoke.md                # 43 工具主路径勾选
    performance.md          # 性能对照
    release-notes.md        # 运行说明与回退说明
scripts/
  gen-gpui-i18n.mjs
  gen-gpui-theme.mjs
  gen-gpui-catalog.mjs       # apps/desktop-tauri/src/lib/tool-catalog.ts → GPUI 目录（AST，不手抄）
  check-gpui-ledger.mjs
  gpui-capture.ps1          # 截图（Tauri/GPUI 同口径）
  gpui-smoke.ps1            # 启动/退出/数据一致性
```

---

## 10.1 执行进度（2026-12-04）

| 里程碑 | 状态 | 证据 |
| ------ | ---- | ---- |
| M0 | **已完成** | `evidence/m0.md`；窗口亮/暗截图；`cargo test -p qraft-gpui` 24 passed；Tauri 124 + 10 集成文件 + core 261 + runtime 38 全绿 |
| M1 | **已完成** | `evidence/m1.md`；侧栏搜索、Ctrl+B/K/`,`、命令面板、设置/关于、7 palette、窗口态、单实例、popout 全部有代码 + 无头测试；7 张 palette 截图 |
| M2 | **主路径完成** | 命令面板/设置/关于/Esc 焦点归还/popout 已有；本轮补历史页（`uniform_list`）、剪贴板检测条（1.5s 轮询 + 命中 chip）、Toast 复用错误条；全局搜索仍由侧栏搜索 + 命令面板承担（差异见 `04` §10） |
| M3 | **已完成（22/22 含 M4 首批）** | 工具服务 + ConfigSection/ConfigRow + 全部工具视图与纯逻辑测试 |
| M4 | **已完成（13/13）** | `ip_parser` / `json_array_table` / `image_metadata` / `certificate_decoder` / `public_key_decoder` / `duplicate_detector` / `qrcode_tool` / `folder_analyzer` / `gzip_codec` / `otp_generator` / `color_converter` / `color_blindness_simulator` / `regex_tester` |
| M5 | **已完成（4/4）** | `base64_codec`（文本/ASCII/Hex/Basic/文件）、`json_formatter`（格式化/minify/排序/统计）、`text_compare`（并排 diff/统一补丁/忽略选项）、`json_minifier`（TextProcessor 全转换集） |
| M6 | **降级交付** | `text_editor`：多标签、新建/打开/保存/另存、查找计数/全部替换、状态栏；无 Monaco 多光标/折叠/LSP（CAP-01/CAP-08） |
| M7 | **主路径完成（4/4，video 降级）** | `image_converter`、`png_compressor`、`image_metadata`、`video_to_gif`（GIF 编码管线完整；真实视频解码缺失，CAP-07） |
| M8 | **部分完成** | 单实例、窗口态 prune、popout 已有；文件关联 argv / 更新检查 / 打包脚本仍按 §5 推进 |
| M9 | **部分完成** | `scripts/check-gpui-tools.mjs` 43/43 覆盖；`cargo fmt/clippy/test` 与根包 `cargo test` 全绿；逐行台账回填与截图证据留待收尾 |

> 2026-12-04 额外完成：工具目录 codegen（48 条目，TypeScript AST）、7 palette token 应用、`prefs.json` 持久化、非 Windows 平台 stub 与 `gpui-linux-stub` CI job。
> 2026-12-12（第 21 轮）：编辑器命令层对齐 Zed（多光标/选中下次出现/选中全部/行命令，538 GPUI 测试）；macOS/Linux 从 stub 切到真编（Cargo 三平台共用、`main.rs` 去门控、单实例文件锁、`open`/`xdg-open`、gpui 字体表、Media Foundation 之外的视频解码明确降级），CI 增加 `gpui-linux` / `gpui-macos` job。Markdown 预览补行间 KaTeX（`ratex-gpui`）与 Mermaid（`mermaid-svg` → gpui `SvgRenderer`），不引入 WebView；行内公式/内联 HTML/WYSIWYG 未做。PDF 渲染/Office 版式（用户确认砍掉）、LSP 与安装签名仍未动（`38-round21-completion-plan.md` §2）。
> 2026-12-05：43 个纳入范围工具全部有 GPUI 视图（`node scripts/check-gpui-tools.mjs` 输出 43 registered / 43 expected）；`cargo test -p qraft-gpui` 250 passed；`cargo clippy -p qraft-gpui --all-targets -D warnings` 与 `cargo fmt --check` 全绿；7 个代表工具真实进程启动冒烟（5s 存活、无 stderr）。
> 台账仍保留大量 `待实现` 行（逐行验收证据未回填）；`check-gpui-ledger.mjs` 非 strict 模式通过，不声称零悬空。
> 2026-12-14（第 26 轮）：PDF 增加当前页 320px 位图预览（`hayro`）、Office Word 段落编辑并另存、Markdown 白名单内联 HTML（`b/i/s/code/a/br`）；行内公式、完整 HTML 块与 WYSIWYG 仍未做。
> 2026-12-14（第 27 轮）：Windows GPUI 未签名 NSIS 安装器进入 release 流水线（图标、开始菜单/卸载快捷方式、HKCU `OpenWithProgids` 40 扩展名）；`check-gpui-installer.mjs` 成为 parity 第 12 项，安装器体积纳入预算，PORTABLE-README 对齐实际能力（`50-round27-completion-plan.md`）。
> 2026-12-14（第 28 轮）：PDF 补按范围提取页与合并多文件（`logic/pdf_edit.rs`），Office 补 xlsx 导出（`logic/office_export.rs`）；窗口显示淡入、滚动条常显/尺寸、侧栏行 press、菜单图标与 Tooltip 对齐 Argus；GPUI SBOM 进入 release，`check-gpui-release-assets.mjs` 重算校验和，`05-release-process.md` 固化灰度/回滚，parity 升为 13/13（`52-round28-completion-plan.md`）。
> 2026-12-15（第 30 轮）：PDF 编辑闭环落地——叠加标注（文本/便签/高亮/删除线）与 AcroForm 表单填写写入页，页面按范围导出 PNG/JPEG；parity 升为 15/15（`56-round30-completion-plan.md`）。
> 2026-12-15（第 31 轮）：PDF 补 50%–300% 缩放（工具条 + Ctrl/Cmd+滚轮，按 zoom 重栅格化），Office xlsx 补单元格内联编辑与编辑后导出（截断大表只读）；台账 664/402/201，parity 升为 16/16（`58-round31-completion-plan.md`）。
> 2026-12-15（第 29 轮）：侧栏方向键导航（Up/Down/Home/End/PageUp/PageDown + 搜索框 Down）、标签菜单 `Ctrl+S` 提示、菜单期间 Tooltip 抑制落地；窗口淡入经 A/B 后按首帧预算移除；parity 升为 14/14（`54-round29-completion-plan.md`）。

## 11. M0 立即可执行清单（文件级）

1. `Cargo.toml`：`members` 加 `"qraft-runtime"`, `"qraft-gpui"`；**不改** `default-members`。
2. `crates/qraft-runtime/Cargo.toml` + `lib.rs`：先搬 `store/`（config/history/file_history）并补测试；Tauri 命令改薄封装；`cargo test` 绿。
3. `apps/desktop-gpui/Cargo.toml`：`gpui = { package = "gpui-kit", version = "=0.11.0" }`；`[features] test-support = ["gpui/test-support", "gpui-base/test-support"]`；Windows 资源。
4. `apps/desktop-gpui/src/main.rs` + `boot/{app,window,logging}.rs`：`gpui_kit::application().run` + `init(cx)` + `open_window(WindowOptions{titlebar: None?...})`；32px 自绘标题栏（左品牌「Qraft」、右 WindowControlArea 三键）+ 拖动区；窗口 1200×800、min 800×600、居中/恢复 `.window-state.json`。
5. `scripts/gen-gpui-theme.mjs` + `theme/generated/default.rs`（先默认 palette 亮暗）+ `theme/tokens.rs` + 单测。
6. `scripts/gen-gpui-i18n.mjs` + `i18n/generated/{zh_cn,en_us}.rs` + 单测（key 集合一致、样本文案）。
7. `tests/headless_titlebar.rs`：开窗口 → `snapshots()` 断言标题栏高度 32px、品牌文本、三个窗控 hitbox。
8. `.github/workflows/ci.yml`：新增 `gpui` job（只依赖 `-p qraft-gpui -p qraft-runtime`）。
9. `scripts/gpui-capture.ps1`：Win32 截图（PrintWindow/Graphics Capture），供 M0 截图与后续每批使用。
10. 记录 `evidence/m0-window-light.png` / `m0-window-dark.png` 并更新台账（SHELL-001…）。

> 完成后进入 M1；任何一步卡住（gpui-kit 编译/窗口/IME）先登记风险再继续，不静默绕行。
