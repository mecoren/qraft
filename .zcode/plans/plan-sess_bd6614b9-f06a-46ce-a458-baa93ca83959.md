# Qraft → GPUI 迁移执行计划

## Context

Qraft 现有 Tauri v2 + React 壳（46 个已注册工具、48 条目录条目）功能稳定。目标是在**不删除、不破坏 Tauri 壳**的前提下，新增 `src-tauri/qraft-gpui`（入口 `qraft-gpui.exe`），用 GPUI + GPUI Kit 0.11 重建同等信息架构、布局与交互，复用 `qraft-core` / `qraft-runtime`，与 Tauri 版共用 `%APPDATA%\cn.wait.qraft` 数据，可随时回退。

工作区已有上一轮产出的 `prd/gpui-migration/00–04` 五份文档与 1267 行逐行台账，且 `qraft-runtime` 下沉已开工；但 `src-tauri/Cargo.toml` 已把 `qraft-gpui` 写入 workspace，目录却不存在，当前 workspace 不可构建。本轮先修复这个中间态并定稿文档，再按 M0–M9 连续执行。

已确认范围（2026-12-04）：**43 个工具**。PDF/Office 砍掉 GPUI 工具入口，Markdown 编辑器暂缓；三者台账行保留并标 `砍掉(CAP-02/03/04)`，Tauri 壳继续提供。工具数按仓库实测 46/48 校正（旧口径 47 为过期快照，登记 `DIFF-BASE-01`，不改任何 toolId）。

## 不可动摇的约束

- `gpui = { package = "gpui-kit", version = "=0.11.0" }`；窗口必须经 `gpui::open_window`；禁止 `gpui-webview` 托管现有 React。
- 业务规则只允许在 `qraft-core` / `qraft-runtime`；GPUI 视图只渲染与转发事件，不复制业务逻辑。
- toolId 四处一致：`src/tools/registry.ts`、`src/lib/tool-catalog.ts`、`qraft-core` 的 `register_tool!`、GPUI 工具注册表；禁止改名。
- `config.json` / `history.jsonl` / `.window-state.json` 已发布格式与路径不变；GPUI 额外使用 `prefs.json`，首次从 WebView2 LevelDB 只读导入，失败回退默认 + 设置页手动导入/导出。
- 视觉语言借 Argus/GPUI Kit（32px 自绘标题栏、46×32 窗控、主题 token、虚拟表格、菜单/对话框/浮层规范），页面结构与交互以 Qraft 为准；不搬 Argus 的页面内容。
- Tauri 前端构建、依赖与行为零改动；Tauri 侧 `cargo test` / `pnpm test` 保持全绿。

## 当前状态与第一批修复

- 已存在：`prd/gpui-migration/00-master-plan.md`、`01-ui-parity-inventory.md`（含 01a–01e 分册/汇总，1267 行）、`02-gpui-kit-api-map.md`、`03-backend-service-map.md`、`04-capability-decision-table.md`、`scripts/check-gpui-ledger.mjs`。
- 已下沉：`qraft-runtime` 的 `paths`、`store/{config,history,file_history}`、`media/fs_write`；`src-tauri/src/store`、`media/mod.rs` 已改为 re-export。
- 需修复：`qraft-gpui` 目录缺失；`02` 仍有 PDF/Office/Markdown 旧口径与「自建模态栈」自相矛盾；`03` 状态标注仍旧；`00` 基线写「clean」但工作区为脏；台账校验器 `--strict` 尚未强制「零待实现 / 降级与砍掉必须带 CAP 编号」。
- 第一批动作：创建 `qraft-gpui` 最小骨架恢复 workspace 可解析；跑 Tauri 全量测试确认 runtime 下沉零回归；修订上述文档与校验器；不覆盖工作区既有未提交改动。

## 里程碑与交付物

| 里程碑 | 内容 | 退出判据 |
| --- | --- | --- |
| **M0 工程基座** | 完成 `qraft-runtime` 纯搬移（media/large_file、png、gif、text_encoding、net/ip_lookup、regex_lab；AuthorizedPaths 按 M1 授权矩阵再下沉）；`qraft-gpui` crate、boot、日志、数据目录；`application().run` + `init` + `open_window`；32px 自绘标题栏 + WindowControlArea（拖动/双击最大化/最小化/最大化/关闭）；1200×800、min 800×600、Mica 回退；主题/i18n codegen 脚本 + 生成物 + `--check`；无头测试骨架（标题栏 32px/窗控几何/颜色）；CI 独立 `gpui` job | `cargo run -p qraft-gpui` 出窗口且窗控可用；Tauri `cargo test` 全绿；生成脚本 `--check` 通过；首张亮/暗截图 `evidence/m0-*.png` |
| **M1 壳层与主题** | 7 套 palette × 亮暗、字体 token；标题栏工具菜单栏、当前工具名、popout 按钮；侧栏 224/56 + 折叠 + 分组；Welcome/Extensions/History 页面；ToolPanel 外壳；路由 keepalive；收藏/最近使用 `prefs.json` + 首次导入；窗口状态读写；单实例启动锁；快捷键注册与分发框架 | 7 套 palette 截图并排；侧栏折叠、菜单下拉、欢迎页工具卡打开主路径可用；Ctrl+B/Ctrl+K 生效；台账 SHELL/THEME/I18N/STATE 行回填 |
| **M2 浮层与检索** | CommandPalette、SearchDialog + 搜索索引、HistoryPanel 虚拟列表、Settings 六页签、About + 更新日志、Rename/Confirm、模态栈（同时只开一个、Esc 关顶层、焦点归还）、右键菜单、Tooltip/Toast、剪贴板检测条、中文 IME、系统对话框/Shell 打开/字体枚举、任意非 special 工具的 popout 窗口 | 浮层截图并排；Esc/焦点/模态栈无头测试；IME 手工清单；popout 开关与窗口态恢复 |
| **M3 简单工具（20 个）** | 工具视图注册表（46 项，43 实现 + 3 砍掉）；ConfigSection/ConfigRow caption 微标签；空态/错误态/复制/发送到菜单；工具执行 service 直调 `qraft-core` executor；10 个 Rust 后端工具接线；CodeEditor 基础只读/可编辑 | 20 工具冒烟；toolId 四处一致性测试；台账 TOOL-* 行回填 |
| **M4 中等工具（10 个）** | CodeEditor 基础版（行号/选区/撤销/查找替换/大文件只读/语法高亮可选降级）；虚拟表格/列表；图片、二维码、表格类工具主路径 | 10 工具冒烟；万级列表滚动；编辑器输入/查找无头测试 |
| **M5 复杂工具（7 个）** | JsonFormatter、Base64Codec、RegexTester、TextProcessor、ImageConverter、FolderAnalyzer、TextCompare/DuplicateDetector 等按台账归位 | 主路径 + 边界；台账对应行回填 |
| **M6 编辑器工作区** | 多标签、模型池等价、打开/保存/另存/编码/EOL、文件树、跨文件查找替换、diff 视图、大文件窗口化、本地历史、外部变更提示、workspace 持久化 | 10 万行输入性能记录；跨文件替换正确性；台账编辑器行回填 |
| **M7 图像/视频与差异闭环** | color_blindness、image_converter、png_compressor、image_metadata、video_to_gif 全量重建；pdf/office/markdown 入口保持砍掉/暂缓并逐项闭环差异表 | 每项有实现或已登记 CAP；截图/说明 |
| **M8 系统集成与发布** | 单实例 `{identifier}-gpui` 互斥 + argv 转发；文件关联/拖放授权；窗口状态原子写与 prune；更新检查（首版检查 + 打开下载页）；剪贴板/对话框/Shell/字体；release 打包、便携 zip、运行与回退说明 | 安装/便携版可双击文件打开；更新检查可用；回退文档可执行；smoke 全绿 |
| **M9 验收** | 台账 `--strict` 零悬空；全量亮暗/100%/200% DPI 并排；交互清单；性能对照；CI 全绿；release 二进制日常可用 | A1–A8 全部有证据；未验证项不得声称完成 |

## 关键文件

- `src-tauri/Cargo.toml`（workspace，已有 `qraft-gpui` 成员，不加入 default-members）
- `src-tauri/qraft-runtime/src/{paths,store,media,net,regex_lab,fs/authorize}.rs`
- `src-tauri/qraft-gpui/src/{main,boot,theme,i18n,routing,state,service,views,dialogs,widgets,tools}/`
- `src-tauri/qraft-gpui/tests/{headless_*,pure_*}.rs`
- `src-tauri/src/{store,media,net,regex_lab}/mod.rs`（仅 re-export 薄层）
- `scripts/gen-gpui-theme.mjs`、`scripts/gen-gpui-i18n.mjs`、`scripts/check-gpui-ledger.mjs`、`scripts/gpui-capture.ps1`、`scripts/gpui-smoke.ps1`
- `.github/workflows/ci.yml`（新增独立 `gpui` job，Tauri job 不动）
- `prd/gpui-migration/00–04`、`baseline/`、`evidence/`

## 验证

```bash
# Tauri 零回归
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
pnpm prettier --check . && pnpm lint && pnpm typecheck && pnpm test

# GPUI
cargo fmt --check -p qraft-gpui -p qraft-runtime
cargo clippy -p qraft-gpui --all-targets -- -D warnings
cargo test -p qraft-gpui -p qraft-runtime
node scripts/gen-gpui-theme.mjs --check
node scripts/gen-gpui-i18n.mjs --check
node scripts/check-gpui-ledger.mjs --strict
cargo build -p qraft-gpui --release
```

- 视觉：同一窗口尺寸、100%/200% DPI、亮/暗，与 Tauri 基线并排截图；7 套 palette 逐套核对。
- 交互：快捷键、模态栈、Esc 只关顶层、焦点归还、中文 IME、拖拽、右键菜单、虚拟滚动、Tab 焦点环。
- 功能：43 个工具逐工具至少 1 条主路径 + 1 条错误路径；收藏/最近/历史/设置持久化；双壳来回切换。
- 性能：冷启动、空闲 RSS、空闲 CPU、万级列表滚动、编辑器 10 万行输入，写入 `evidence/performance.md`。

## 风险与回退

- 最大风险：GPUI Kit 0.11 大量 API 仍标「待验证」→ M0 先读缓存 crate 源码/写探针，核实后才写视图；锁定 `=0.11.0`。
- 中文 IME、Mica、无头截图、Linux 编译 → M0/M1 早做探针；不可用即登记并降级，不静默绕过。
- 主题/i18n codegen 偏差 → 抽样 sRGB 对照 + key 集合测试；超 1/255 回退自研换算。
- 数据迁移 → LevelDB 只读解析失败不影响启动；`prefs.json` 可删；`config.json` 原子写、解析失败备份；Tauri 侧零改动。
- 工期 → 按批次推进，每批 fmt/clippy/test + 截图 + 台账回填；未完成批次不允许标「已实现」。
- 回退：删除 `qraft-gpui.exe` 与 `prefs.json` 即回到 Tauri 版；不删旧壳、不改旧前端构建、不主动提交。

批准后从第一批（文档定稿 + workspace 修复）直接开始，按 M0→M9 连续执行，不再逐步请示；能力缺失一律进差异表并在 UI 可见。