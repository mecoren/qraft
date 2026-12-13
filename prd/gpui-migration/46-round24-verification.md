# 第二十四轮验收记录（交互动效收口与全量复验）

> 基线：`main` @ `62117fe` + 本轮改动 · 日期：2026-12-14
> 计划：`45-round24-completion-plan.md`
> 环境：Windows 11 x64 · Rust 1.100 · Node 24

## 1. 本轮交付

### 1.1 工具卡 200ms 悬停过渡

- `ui/motion.rs`：
  - `HOVER = 200ms`（Tauri `--duration-base`）。
  - `ease_standard`：精确求解 CSS `cubic-bezier(0.4, 0, 0.2, 1)`（x 轴二分求参数，
    y 轴取三次贝塞尔），端点严格为 0 / 1。
  - `HoverTransition`：记录 `from / to / started`，按绝对时间取值；中途反向时以
    当前值为新起点，连续、不跳变。
- `theme`：
  - `mix_color`：色相走最短弧的 RGBA 插值，端点原样返回。
  - `card_shadow_at`：在 `--shadow-card` 与 `--shadow-card-hover` 之间逐层插值，
    `t=0/1` 与两套 token 逐字段相等。
- `ui/shell.rs`：
  - `card_hover: HashMap<&'static str, HoverTransition>` + `card_hover_refreshing`。
  - 所有卡片共用一个逐帧任务（16ms），直到全部过渡落定；快速扫过多卡不会叠加刷新。
  - 页面切换 / 打开工具时清空悬停进度，避免卡片卸载后不补发 hover-out 造成残留。
  - `reduce_motion` 时直接落终态，不启动逐帧任务。
- `ui/tool_card.rs`：
  - 整卡上浮 2px、描边转 `primary/30`、阴影渐变、光晕淡入、图标盒 1.05 缩放，
    全部由同一个 `hover` 进度驱动；静止态与旧实现逐字段一致。

### 1.2 对齐校验扩展

- `scripts/check-gpui-parity.mjs` 第 9 项「交互动效契约」：静态校验 `HOVER`、
  `ease_standard`、`HoverTransition`、`card_shadow_at`、`mix_color`、工具卡接入点
  与壳层单刷新任务。任一契约被删除即退出码 1。
- `42-parity-report.md` 更新为 9/9，并记录本轮交互动效对齐表。
- 顺带修复 i18n 生成物哈希漂移（源变化后未重生成，`gen-gpui-i18n --check` 原本已红）。

### 1.3 测试

| 测试 | 覆盖 |
| ---- | ---- |
| `ui::motion::tests` ×4 | 缓动端点 / 单调性与中点前置 / 200ms 过渡 / 中途反向连续 |
| `theme::tests` ×3 | 颜色端点与最短色相弧 / 阴影两端点与中点 |
| `ui::shell::tests::tool_card_hover_transitions_do_not_cross_talk` | A 入 / A 出 / A→B / 幂等 / 页面切换清空 |
| `ui::shell::tests::mouse_over_tool_card_starts_and_ends_hover` | 真实渲染树鼠标移入 / 移出触发 `on_hover` |

## 2. 门禁结果

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（qraft-gpui） | 通过 |
| `cargo clippy --all-targets -- -D warnings`（qraft-gpui） | 通过 |
| `cargo test --locked`（qraft-gpui） | **571 passed / 0 failed**（基线 562 + 9 新增） |
| `node scripts/check-gpui-parity.mjs` | **9/9 通过** |
| `node scripts/check-gpui-tools.mjs` | 46 registered / 46 expected |
| `node scripts/gen-gpui-theme/i18n/catalog --check` | 一致（7 palettes / 2332 keys / 48 entries） |
| `node scripts/check-gpui-ledger.mjs --strict` | 通过（46/46，1267 行） |
| release 构建 | 退出码 0；`qraft-gpui.exe` 75,607,040 B |
| 46 工具冒烟 ×2 | `TOTAL 46 FAIL 0` / `TOTAL 46 FAIL 0`（release，12s 超时） |
| 性能三轮（首帧） | **325 / 334 / 346 ms**（阈值 ≤550ms） |
| 性能三轮（外部可见） | 428 / 269 / 297 ms |
| 性能三轮（RSS） | **77.7 / 77.7 / 77.6 MB**（阈值 ≤100MB） |
| 性能三轮（空闲 CPU） | **0 / 0 / 0.16%**（阈值 ≤1%） |

## 3. 真实进程视觉证据（本地 `evidence/`，PNG 不入库）

| 截图 | 核对点 |
| ---- | ------ |
| `r24-welcome.png` | 欢迎页静止态：46 工具、KPI、最近使用、分类卡片 |
| `r24-base64.png` | 工具页：配置栏 caption、方向分段控件、左右分栏、双状态栏 |
| `r24-settings.png` | 设置（主题）：5 分区、7 主题卡、选中态 + 焦点环 |
| `r24-about.png` | 关于（开源组件）：前后端页签、依赖行展开箭头 |
| `r24-markdown.png` | Markdown：工具栏、源码 + 预览分栏、空态双向居中 |
| `r24-welcome-rest.png` | 同尺寸静止对照：Base64 卡描边为 `border`、无上浮、无光晕 |
| `r24-welcome-hover.png` | 指针悬停工具卡：上浮 2px、描边转 primary、阴影加深、光晕与图标放大 |

## 4. 性能与冒烟

### 4.1 46 工具真实进程冒烟

连续两轮，每轮 46 个工具各起一次进程并等待主窗口句柄：

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

### 4.2 性能三轮（release，系统空闲，冷却后）

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 428 ms | 325 ms | 77.7 MB | 0% |
| 2 | 269 ms | 334 ms | 77.7 MB | 0% |
| 3 | 297 ms | 346 ms | 77.6 MB | 0.16% |

三项均满足门禁：首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。与第二十三轮
（377–404ms / 77.6–78.5MB / 0.16–0.47%）相比，首帧中位下降约 40ms，RSS 持平。

### 4.3 悬停逐帧刷新取证

`QRAFT_GPUI_FRAME_TRACE=1` 启动后统计 `qraft-region Content` 行数：

| 时刻 | Content 重绘次数 |
| ---- | ---------------- |
| 启动稳定后 | 3 |
| 前台激活后 | 3（无新增） |
| 指针移入 Base64 卡并等待 1s | 12（**+9**） |

说明悬停期间只有缓存的 Content 区域被逐帧刷新，标题栏 / 侧栏 / 浮层没有
跟着重绘；9 次略低于 200ms/16ms 的理论 13 次，来自帧间隔合并与计时抖动，
与 `HoverTransition` 的绝对时间取值一致（不会因少帧而变慢）。

## 5. 未覆盖 / 已知边界

- 悬停过渡只覆盖工具卡；侧栏 / 历史 / 命令面板行保持既有「底色就地变化」，
  与 Argus `hover_fills_in_place` 口径一致，不逐帧重绘。
- 200ms 过渡曲线按 Tauri `--ease-standard` 精确实现，但 GPUI 逐帧刷新粒度为
  ~16ms，实际采样点数取决于显示器刷新率与负载。
- Argus 的图标整体运动（`icon_motion`）未引入：qraft 的图标由 gpui-component
  渲染，批量包裹会改变 112 处图标结构；本轮只对齐工具卡这一处可见过渡。
- 跨平台真机、安装器签名、PDF/Office/Markdown 重资产能力沿用既有边界。
