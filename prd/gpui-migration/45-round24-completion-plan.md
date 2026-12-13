# 第二十四轮实施计划（交互动效收口、对齐校验扩展与全量复验）

> 基线：`main` @ `4f7e52d`（GPUI 562 tests / 46 工具 / parity 8/8）· 日期：2026-12-13
> 口径（沿用第十九轮并再次确认）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus（GPUI Kit 0.12）为唯一基准。
> - Argus 的任务管理器业务页面（进程/性能/服务/历史/连接、顶部页签导航、48px 标题栏、
>   22px 状态栏）不复刻；只复刻其 GPUI 工程范式与交互工艺。
> - 版本栈保持与 Argus 相同的 `gpui-kit = 0.12.0` / `gpui-pre = 0.3.15`：Argus 自身也锁定
>   该组合，升级 0.13 会脱离其 vendor 补丁基线，不作为本轮目标。

## 0. 本轮真实差距

| # | 差距 | 基准 | 现状 |
| - | ---- | ---- | ---- |
| G1 | 工具卡 hover 无过渡 | Tauri `tool-card.tsx`：`transition-all 200ms cubic-bezier(0.4,0,0.2,1)`，上浮/描边/阴影/光晕/图标缩放同步渐变 | `tool_card.rs` 用 `group_hover` 直接写终态，悬停瞬间跳变；代码注释自述「无 CSS transition，悬停瞬间到位」 |
| G2 | 悬停过渡缺少可复用能力 | Argus 动效按 167/250/420ms 分级，且 `reduce_motion` 直接落终态 | `ui/motion.rs` 只有浮层/Toast/侧栏/页面时长，无 hover 档位与缓动；无保证减少动效时终态的实现 |
| G3 | 对齐校验未覆盖交互动效 | 发版/能力/台账已有自动校验（8 项） | `check-gpui-parity.mjs` 无动效契约项，无法防止后续改动把过渡退回瞬间跳变 |
| G4 | 视觉基线缺少本轮真实进程留证 | 第十九轮要求逐页截图核对 | 本轮需重新采集欢迎页 / 工具页 / 设置 / 关于 / Markdown 并确认无 P1 偏差 |

## 1. 阶段与节点

### P0 基线与证据（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | `cargo test --locked`（GPUI） | 562 passed / 0 failed | 实测输出 |
| P0-2 | 真实进程截图：欢迎页、Base64、设置（主题）、关于（开源组件）、Markdown | 5 张 PNG 本地留证（不入库） | 目视核对布局契约 |
| P0-3 | 本文件 + 账本登记 | 提交 `docs(gpui): 第二十四轮交互动效收口计划` | `git status` 仅计划文件 |

### P1 工具卡 200ms 悬停过渡（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `ui/motion.rs` 增加 `HOVER = 200ms`、`ease_standard`（cubic-bezier 0.4,0,0.2,1 的精确实现）与 `HoverTransition`（绝对时间插值） | 常量单一来源；文档说明与 Tauri token 的对应关系 | 单测：时长值、缓动端点 0→1、单调性、中途反向连续 |
| P1-2 | `theme` 增加 `card_shadow_at(background, t)`：在静止/悬停阴影之间逐层插值 | `t=0` 与 `card_shadow` 完全一致，`t=1` 与 `card_shadow_hover` 完全一致 | 单测：两端点逐字段相等 |
| P1-3 | `QraftShell` 增加 `card_hover` 状态；工具卡 `on_hover` 通知重绘；全页共用一个逐帧刷新任务 | 指针进出卡片只切换一次状态；A→B 移动不会误清 B；快速扫过多卡不叠加刷新 | 单测：状态转移（A 入 / A 出 / A→B / 页面切换清空）；鼠标悬停无头测试 |
| P1-4 | `tool_card` 按 `HoverTransition` 当前值驱动：整卡上浮 2px、描边转 primary/30、阴影渐变、光晕淡入、图标盒 1.05 缩放 | 悬停/离开均 200ms 过渡，可中途反向不跳变；减少动效时直接终态 | 截图 + 代码核对 |
| P1-5 | 焦点环、Enter/Space、点击打开路径保持不变 | 键盘路径回归 | 既有 `tool_card_is_reachable_with_tab` 通过 |

### P2 对齐校验扩展（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | `check-gpui-parity.mjs` 增加第 9 项「交互动效契约」 | 校验 `motion::HOVER`、`card_shadow_at` 端点、工具卡 spring 调用、`hovered_card` 状态 | 正常退出 0；删除任一契约标记时退出 1 |
| P2-2 | `42-parity-report.md` 更新为 9/9 并记录本轮口径 | 报告与脚本输出一致 | `node scripts/check-gpui-parity.mjs` |

### P3 全量门禁与性能（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | GPUI：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked` | 全部退出码 0，测试数 ≥562 + 新增 | 实测输出 |
| P3-2 | 生成物与工具台账：`check-gpui-tools`、`gen-gpui-theme/i18n/catalog --check`、`check-gpui-ledger --strict` | 一致 | 实测输出 |
| P3-3 | release 构建 | 退出码 0 | 实测 |
| P3-4 | 46 工具冒烟 ×2 | `TOTAL 46 FAIL 0` | 脚本输出 |
| P3-5 | 性能三轮 | 首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% | `gpui-perf.ps1` JSON |

### P4 文档与提交（T+1h）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P4-1 | `46-round24-verification.md` 记录实测输出与截图清单 | 与命令输出一致 |
| P4-2 | `.goal-loop-ledger.md` 追加本轮分段记录 | 可复核 |
| P4-3 | 分阶段提交（计划 / 动效 / 校验 / 文档），直接进 `main` | Conventional Commits + 中文描述 |

## 2. 验收 Oracle

1. `cargo test --locked`（`apps/desktop-gpui`）全绿且包含新增动效/阴影/状态测试。
2. `cargo fmt --check` 与 `cargo clippy --all-targets -- -D warnings` 退出码 0。
3. `node scripts/check-gpui-parity.mjs` 9/9 通过。
4. release 冒烟连续两轮 `TOTAL 46 FAIL 0`。
5. 性能三轮均满足首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
6. 5 张真实进程截图核对无 P1 布局偏差；工具卡悬停过渡在真实进程可见（200ms 级）。

## 3. 明确不做

- 不复刻 Argus 的任务管理器页面与图表、顶部页签导航、48px 标题栏、22px 状态栏。
- 不升级 `gpui-kit` 0.13：参考项目 Argus 仍锁定 0.12.0，升级会脱离其 vendor 补丁基线。
- 不引入 Argus vendor 中与其业务强绑定的补丁（RTL 镜像、表格文本审计、图表合成层）；
  qraft 的 vendor 仅保留已登记的通用子集（按需帧时钟、绘制期 paint_transform）。
- 不改变已发布数据契约（`config.json` / `history.jsonl` / `prefs.json` / localStorage）。
- 不新增依赖。

## 4. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 插值曲线与 Tauri 200ms 曲线不完全一致 | `ease_standard` 精确解 cubic-bezier(0.4,0,0.2,1)；端点与终态严格一致，只影响中间插值 |
| 悬停重绘整页导致欢迎页卡顿 | 只在进出卡片时更新状态；全部过渡共用一个逐帧任务，只刷新缓存的 Content 区域 |
| 指针 A→B 快速移动时状态串扰 | 过渡以卡片 id + 绝对时间为键；单测覆盖 A 入 / A 出 / A→B / 页面切换清空 |
| 阴影插值破坏主题切换 | 端点必须与现有 token 完全相等；单测锁死 |
