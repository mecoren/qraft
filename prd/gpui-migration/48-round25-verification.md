# 第二十五轮验收记录（Argus 图标动效、定期对标报告与全量复验）

> 基线：`main` @ `d34e634` + 本轮收口改动 · 日期：2026-12-14
> 计划：`47-round25-completion-plan.md`
> 环境：Windows 11 x64 · Rust 1.100 · Node 24

## 1. 本轮交付

### 1.1 Argus 图标动效

- `ui/motion.rs`：新增 Argus 同源缓动 `bezier`（CSS cubic-bezier 二分采样）、
  `ease_enter`（0.33, 1, 0.68, 1）、`ease_move`（0.33, 0, 0.1, 1）、
  `ease_out`（0.1, 0.9, 0.2, 1）；端点严格 0 / 1。
- `ui/icon_motion.rs`：
  - `Motion`：Spin / Swing / Nudge / Pop / Blink / Enter，按图标语义映射；
  - `Pose`：缩放 / 旋转 / 位移 / alpha，`Pose::REST` 为严格静止态；
  - 时长分级与 Argus 一致：Spin 420 / 620ms、Swing 460ms、Nudge 420ms、
    Pop 320ms、Blink 240ms、Enter 260ms；
  - `played` 按绝对时间取相位，播放只走一遍；`pose(1.0)` 提前返回静止；
  - `moving_icon` 用 `with_animation` + `Transformation` 只变换 SVG 本身，
    不参与布局；`reduce_motion` 直接返回静止图标。
- 壳层：`card_icon_plays` 记录工具卡播放戳，hover-in 递增播放序号；
  切页 / 打开工具时与悬停进度一起清理；工具卡图标改用 `moving_icon` 渲染。

### 1.2 定期对标报告

- `scripts/gpui-parity-report.mjs`：聚合 parity 输出、版本 / commit / 分支、
  工具注册数、`check-gpui-ledger` 状态分布、发版链路与已知边界，生成 Markdown；
  退出码沿用 parity，可直接当门禁。
- `.github/workflows/gpui-parity.yml`：每周一 01:00 UTC（北京时间 09:00）+
  手动触发；写入 job summary，并上传 artifact 保留 30 天。
- `check-gpui-parity.mjs` 新增第 10 项「图标动效契约」与第 11 项「定期对标报告」；
  删除任一动效 / 定时机制即退出 1。

## 2. 门禁结果

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（qraft-gpui） | 通过 |
| `cargo clippy --all-targets -- -D warnings`（qraft-gpui） | 通过 |
| `cargo test --locked`（qraft-gpui） | **581 passed / 0 failed** ×2（基线 571 + 10 新增） |
| `node scripts/check-gpui-parity.mjs` | **11/11 通过** |
| `node scripts/gpui-parity-report.mjs` | 退出码 0；46/46 工具、台账 621 / 385 / 261 |
| `node scripts/check-gpui-tools.mjs` | 46 registered / 46 expected |
| `node scripts/gen-gpui-theme/i18n/catalog --check` | 一致（7 palettes / 2332 keys / 48 entries） |
| `node scripts/check-gpui-ledger.mjs --strict` | 通过（1267 行，46/46） |
| `node scripts/check-gpui-budgets.mjs` | 通过（未提供产物时只校验预算文件） |

## 3. 冒烟与性能

### 3.1 release 构建

`cargo build --release --locked` 退出码 0：最终二进制 75,639,296 B（第二次构建
10m52s；首次 17m06s，均含 thin LTO + `codegen-units=1`）。

### 3.2 46 工具真实进程冒烟

最终 release 二进制连续两轮：

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

### 3.3 性能三轮（系统空闲，最终二进制）

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 415 ms | 319 ms | 78.7 MB | 0.31% |
| 2 | 312 ms | 357 ms | 77.9 MB | 0% |
| 3 | 326 ms | 358 ms | 77.8 MB | 0% |
| 中位 | 326 ms | 357 ms | 77.9 MB | 0% |

三项门禁全部满足：首帧 ≤550 ms、RSS ≤100 MB、空闲 CPU ≤1%。

> 另有一次与其它 workspace 的 `cargo build --release` 并行的测量，首帧
> 440 / 837 / 868 ms、空闲 CPU 峰值 10.16%；同一二进制在负载清空后重跑为
> 319 / 357 / 358 ms。冷启动读数受编译负载影响明显，门禁以空闲复测为准。

### 3.4 悬停刷新与陈旧标记修复

- 指针移入 Base64 卡后，Frame trace 记录 `qraft-region Content` 共 26 次重绘，
  说明整卡 200 ms 过渡与图标动效由同一区域按需刷新，标题栏 / 侧栏不重绘。
- 修复启动边界：应用启动瞬间指针已在卡片上时，逐帧任务的「刷新中」标记可能
  残留，后续 hover 只刷新一帧。`card_hover_refreshing` 改为记录启动时刻，
  超过 2s 视为陈旧标记并重开任务（`ui/shell.rs`）。

## 4. 真实进程视觉证据（本地 `evidence/`，PNG 不入库）

| 截图 | 核对点 |
| ---- | ------ |
| `r25-welcome-rest.png` | 指针在窗口外：Base64 卡静止态，描边为 border、无上浮、图标未放大 |
| `r25-welcome-hover-early.png` | 移入 120ms：图标 Pop 动效进行中（像素差集中在图标 489–511 × 842–870） |
| `r25-welcome-hover.png` | 移入 1.1s：整卡上浮、描边转 primary、阴影加深、图标盒 1.05 缩放；与静止态像素差 50,110 个（整卡 bbox 414–888 × 772–942） |

截图保存在 `%TEMP%\qraft-r25-capture\`，因含本机窗口位置 / DPI，不提交版本库。

## 5. 未覆盖 / 已知边界

- 图标动效覆盖工具卡；侧栏行与工具页图标保持 hover 就地填色，避免每次悬停重建
  缓存侧栏 / 工具视图。侧栏逐行图标动效需 Entity 级图标视图，单独立项。
- `gpui-kit` 保持 0.12.0：参考项目 Argus 同锁该版本；0.13 需要整轮 rebase
  vendor 补丁，不作为本轮目标。
- 每周对标报告只跑 Node 侧静态 / 生成物校验，不替代 push / PR 的 Rust 编译、
  clippy 与测试门禁。
- macOS / Linux 仅由 CI 真编与 `cargo test` 验证；无本机真机运行证据。
- PDF 页面渲染、Office 版式、Markdown WYSIWYG、编辑器 LSP 等沿用 CAP 决策。
