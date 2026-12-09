# 第十五轮完成计划（全量 1:1 终验：壳层/页面/工具 + 动效 + 性能封口）

> 输入：第十四轮验收后对 `main`（28a2ce4）做的新一轮截图与代码审计（2026-12-10）。
> 口径不变：布局/交互以 Qraft Tauri+React 为唯一基准；组件工艺与性能以 Argus 为工程基准。
> 交付形态：`main` 分支上的可运行代码，每个阶段一笔提交。

## 0. 本轮真实差距（代码 + 截图实证）

### 0.1 壳层与页面

| # | 位置 | Tauri（基准） | GPUI（现状） |
| - | ---- | ------------- | ------------ |
| S1 | `ui/shell.rs:3664` | 外壳表面使用 `background-layer` 等半透明 token，Mica/窗口材质可见 | 根表面/标题栏/侧栏/内容均画不透明实色（P0） |
| S2 | `ui/shell.rs:3945`、`ui/motion.rs:33` | Toast 两行标题/描述、4px 类型色左边、20px 图标、阴影、4s 停留 | 单行 360px 卡片、全边框、16px 图标、2.5s（P1） |
| S3 | `ui/tool_panel.rs:73` | 工具主区只有 `px-3 pt-2 pb-3` 留白，无外层卡片 | 非编辑器工具多包一层 8px 圆角描边卡片（P1） |
| S4 | `ui/overlays.rs:169`、`ui/search_dialog.rs:200` | 设置/关于/搜索/命令面板 `shadow-2xl/lg`，设置/关于用更深的 `bg-background` | 仅描边、弹层偏亮（P1） |
| S5 | `ui/settings.rs:89`、`ui/about.rs` | 设置/关于标题条 `bg-muted/30`，左导航未选中项 muted | 无标题条底色，未选中项全前景色（P2） |
| S6 | `ui/settings.rs:955` | 命名风格：裸 Checkbox 网格 + 单一分隔列表 | 每个开关套描边盒、顺序为独立卡片（P2） |
| S7 | `ui/settings.rs:637` | 字体预览 3 行 UI + 3 组 mono 样例 | 2 行 UI + 1 行 mono（P2） |
| S8 | `ui/settings.rs:760`、`ui/settings.rs:1294` | 通用卡标题无图标；表单控件 h-9；Reset 仅还原表单 | 通用/快捷键卡标题带图标；控件 small；Reset 立即写回（P2） |
| S9 | `ui/about.rs:785` | 变更类别为实底 Badge（feature=primary、fix=destructive、refactor=secondary、chore=outline），日期为 outline 徽标 | 15% 透明底彩色文字；日期为纯文本（P2） |
| S10 | `ui/about.rs:941` | 开源组件分 Frontend/Rust 两页签，可折叠 | 两列表平铺（P1） |
| S11 | `ui/sidebar.rs:181` | 「所有工具」用 Home 图标；收藏/搜索结果为深度 0；折叠 rail 有分隔线、Menu 图标；收藏上下移首尾禁用 | grid 图标、缩进 28px、rail 无分隔线、上下移恒可用（P2） |
| S12 | `ui/shell.rs:1502` | 侧栏/命令面板搜索覆盖完整目录（含设置/扩展页） | 只搜非 special 工具（P2） |
| S13 | `ui/shell.rs:898` | 命令面板初始无选中，首次方向键才选中 | 初始高亮第 0 行（P2） |
| S14 | `ui/overlays.rs:392` | 命令面板类别尾标为 muted 圆角徽标 | 纯 10px 文本（P2） |
| S15 | `welcome.rs:104` | KPI 行 `grid-cols-2 lg:grid-cols-4`（4 卡等宽一行） | flex-wrap 固定宽导致 3+1 换行（P1，截图实证） |
| S16 | `ui/titlebar.rs:282` | File 菜单带图标；Save All 在全部已保存时禁用；工具名为可悬停按钮 + 描述 | 纯文本菜单、Save All 恒可用、工具名无 tooltip（P2） |
| S17 | `ui/extensions.rs:93` | 内置扩展卡带 `shadow-card`，页头图标继承前景色 | 无阴影、图标 muted（P2） |

### 0.2 搜索与交互

| # | 位置 | Tauri（基准） | GPUI（现状） |
| - | ---- | ------------- | ------------ |
| I1 | `ui/shell.rs:2085` | 搜索结果只打开工具并定位锚点，不把查询词写进工具 | 把查询作为 handoff 灌进工具（P1） |
| I2 | `ui/search_dialog.rs:556` | 文本结果内联橙色 `<mark>` 高亮 | 原始行文本（P1） |
| I3 | `catalog/mod.rs:84`、`shell.rs:4135` | 模糊评分（子串优先、缩写回退）+ 相关度排序 | 纯 `contains` + 目录顺序（P1） |
| I4 | `ui/tools/json_formatter.rs:2834` | 每次复制出 Toast（含内容预览/失败提示） | 静默写剪贴板（P1） |
| I5 | `ui/shell.rs:1689` | 窗口重新聚焦时重新检测剪贴板并重置 dismiss | 内容不变就一直隐藏（P2） |
| I6 | `ui/tool_card.rs:70` | `radial-gradient(120px 80px at 10% 0%)` 光晕 | 135° 线性渐变（P2，已登记边界，尽量近似） |

### 0.3 工具页

| # | 位置 | 说明 |
| - | ---- | ---- |
| T1 | 全局 | 配置栏 caption 微标签、h-7 控件、左右分栏、空态双向居中已在第十三/十四轮收口；本轮抽查 43 工具确认无回归 |
| T2 | `ui/tools/*` | 复制按钮统一接入 Toast（与 I4 同一组件） |
| T3 | `ui/tools/json_formatter.rs` 等 | 保持 JSON/文本编辑器/图片/视频等既有能力不退化 |

## 1. 阶段与交付标准

| 阶段 | 任务 | 交付标准 | 时间节点 |
| ---- | ---- | -------- | -------- |
| P0 | 基线：截图 12 张、性能三轮、审计 25 项、本计划入库 | 本文档 + `r15-*` 截图（本地）+ 审计表 | T+0.5h |
| P1 | 壳层视觉：S1 Mica 表面、S15 KPI 网格、S3 工具主区、S4 弹层阴影/底色、S9 About 徽标 | 截图与 `baseline/tauri-*` 逐项目视一致；`cargo test -p qraft-gpui` 绿 | T+3h |
| P2 | 页面与侧栏：S5–S8、S10–S14、S16、S17、I1–I3 | 功能可用 + 截图；新增/更新单测覆盖模糊搜索、初始选中、剪贴板重检 | T+6h |
| P3 | 工艺与动效：S2 Toast、I4 复制 Toast、I5 剪贴板重检、reduce-motion 全路径、hover 光晕近似 | 截图 `r15-toast`；`cargo test` 绿；Argus 动效时长不变 | T+8h |
| P4 | 性能封口：首帧/RSS/空闲 CPU/交互延迟；定位启动后 10s 内的 CPU 尖峰与周期性重绘 | `gpui-perf.ps1` 三轮：first-frame ≤550ms、RSS ≤100MB、稳定后空闲 CPU ≤1% | T+10h |
| P5 | 门禁与交付：fmt/clippy/GPUI+workspace test/vitest/lint/typecheck/prettier/codegen/43 工具/ledger/冒烟×2/便携包 | 全部命令退出码 0；`TOTAL 43 FAIL 0` ×2；验收文档 + 账本 | T+12h |

## 2. 验证方式

- 每阶段：`cargo fmt --all -- --check` + `cargo clippy -p qraft-gpui --all-targets -- -D warnings` + `cargo test -p qraft-gpui`。
- 视觉：`QRAFT_GPUI_OVERLAY=settings|about|palette|search`、`QRAFT_GPUI_TOOL=<id>` 启动真实进程，`scripts/gpui-capture.ps1` 截图，与 `prd/gpui-migration/baseline/tauri-*.png` 对照。
- 性能：`scripts/gpui-perf.ps1 -Exe dist/.../qraft-gpui.exe -Rounds 3`；启动 trace 读 `QRAFT_GPUI_STARTUP_TRACE_FILE`；空闲 CPU 以窗口可见后 15s 起的 10s 采样为准（排除启动期后台任务）。
- 门禁：`node scripts/check-gpui-tools.mjs`、`node scripts/check-gpui-ledger.mjs --strict`、生成物 `--check`、`pnpm test`、`scripts/gpui-smoke.ps1` ×2。

## 3. 边界（沿用已登记项）

- 不引入 GPUI 无法表达的能力（PDF/Office/Markdown/Monaco 高级能力维持 CAP-01..04）。
- 无签名自动安装、UIAutomation 全树、WebP 有损维持书面边界。
- 截图证据只留本地，`evidence/` 只提交文字记录。
