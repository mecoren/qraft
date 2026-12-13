# 第二十五轮实施计划（Argus 图标动效、定期对标报告与全量复验）

> 基线：`main` @ `e97c8fa`（GPUI 571 tests / 46 工具 / parity 9/9）· 日期：2026-12-14
> 口径（沿用第十九轮并再次确认）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus（GPUI Kit 0.12.0）为唯一基准。
> - Argus 的任务管理器业务页面与顶部页签导航、48px 标题栏、22px 状态栏不复刻。
> - 版本栈保持与 Argus 相同的 `gpui-kit = 0.12.0` / `gpui-pre = 0.3.15`。Argus 自身锁定
>   该组合，升级 0.13 会脱离其 vendor 补丁基线；「使用最新技术栈」以参考项目钉住的
>   版本为准，不单独追新。

## 0. 本轮真实差距

| # | 差距 | 基准 | 现状 |
| - | ---- | ---- | ---- |
| G1 | 图标悬停动效缺失 | Argus `icon_motion.rs`：指针进入控件时图标播放一次短动效（旋转 / 摆动 / 轻推 / 胀缩 / 眨眼 / 换图入场），结束时严格回到静止态；减少动效时不启动 | Qraft 工具卡只有整卡 200ms 过渡，图标盒缩放但图标本身静止；无 `Motion/Pose` 与逐帧姿态 |
| G2 | 对标报告没有定期输出机制 | 用户要求「建立对齐度校验机制，定期输出功能与流程的对标检查报告」 | `check-gpui-parity.mjs` 仅在 push / PR / release 跑；无定时任务、无机器生成报告、无 artifact |
| G3 | 报告缺少功能覆盖快照 | 台账 1267 行有 621 已实现 / 385 降级 / 261 砍掉，但 parity 报告只列工具数 | 需要把台账状态分布、发版链路、边界纳入定期报告 |
| G4 | 本轮改动后证据过期 | 第二十四轮性能 / 冒烟读数 | 需重新跑 46 工具冒烟 ×2、性能三轮与真实进程截图 |

## 1. 阶段与节点

### P0 基线与计划（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | `cargo test --locked`（GPUI）与 parity 基线 | 571 passed / 0 failed；9/9 | 实测输出 |
| P0-2 | 本文件 + `.goal-loop-ledger.md` 登记 | 计划可复核 | `git status` |
| P0-3 | 提交计划 | `docs(gpui): 第二十五轮图标动效与定期对标计划` | `git log -1` |

### P1 Argus 图标动效（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `ui/motion.rs` 增加 Argus 缓动：`bezier`（CSS cubic-bezier 采样）、`ease_enter` / `ease_move` / `ease_out` | 端点严格 0/1；曲线采样与 Argus 常量逐点一致 | 单测：端点、单调、给定采样值 |
| P1-2 | 新增 `ui/icon_motion.rs`：`Motion`（Spin/Swing/Nudge/Pop/Blink/Enter）、`Pose`、`IconPlay`、`Motion::of`、时长表、绝对时间 `played/pose`、`moving_icon` | 动效结束严格 `Pose::REST`；`reduce_motion` 不建动画元素；图标变换不参与布局 | 单测：各类姿态端点、映射、时长、播放窗口 |
| P1-3 | 壳层 `icon_plays` 注册表：工具卡 hover-in 启动播放、页面切换清理；`set_hovered_card` 带图标名 | 同一卡片再次进入可重播；切页不残留；键盘路径不变 | 单测：播放状态转移 / 切页清理 |
| P1-4 | `tool_card.rs` 用 `moving_icon` 渲染图标，整卡 200ms hover 过渡保持 | 悬停进入播放图标动效，离开后图标静止 | 无头渲染树 + 目视截图 |
| P1-5 | `check-gpui-parity.mjs` 第 10 项「图标动效契约」 | 删除 `Motion::of` / `with_animation` / `icon_plays` 任一契约即退出 1 | 正常退出 0；破坏性自测退出 1 |
| P1-6 | 提交 | `feat(gpui): 工具卡图标动效对齐 Argus icon_motion` | `git log -1` |

**明确边界**：本轮只接入工具卡（唯一已经由 hover 状态驱动、且位于缓存 Content 区域的表面）。
侧栏行 / 工具页 112 处图标沿用「hover 原地填色」，不逐行重建缓存视图；逐行图标动效需
Entity 级图标视图，单独立项，不以整栏重绘换取动效。

### P2 定期对标报告（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | `scripts/gpui-parity-report.mjs`：运行 parity、采集版本 / commit / 日期 / 工具数 / 台账状态分布 / 发版链路，输出 Markdown；`--out` 指定路径；退出码沿用 parity | 报告含「自动校验结果 / 功能覆盖 / 发版流程 / 已知边界」四节 | 本地生成并核对 46 工具与台账计数 |
| P2-2 | `.github/workflows/gpui-parity.yml`：每周一 01:00 UTC（09:00 北京时间）+ 手动触发；安装依赖、生成报告、写 job summary、上传 artifact 30 天 | YAML 可解析；workflow_dispatch 存在；artifact 步骤存在 | 文本契约校验 + `node scripts/check-gpui-parity.mjs` |
| P2-3 | parity 第 11 项「定期对标报告」：校验 workflow 的 cron / 报告脚本 / artifact | 删除任一项即退出 1 | 正常 11/11 |
| P2-4 | `42-parity-report.md` 更新为 11/11，补「功能覆盖快照」与「定期报告机制」 | 与脚本输出一致 | 实测输出 |
| P2-5 | 提交 | `ci(gpui): 每周生成功能与发版对标报告` | `git log -1` |

### P3 全量门禁与交付（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | GPUI：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked` ×2 | 全部退出码 0；测试数 ≥571 + 新增 | 实测输出 |
| P3-2 | 生成物 / 工具台账：`gen-* --check`、`check-gpui-tools`、`check-gpui-ledger --strict`、parity 11/11、报告脚本 | 全部一致 | 实测输出 |
| P3-3 | release 构建；46 工具冒烟 ×2；性能三轮 | 冒烟 `TOTAL 46 FAIL 0` ×2；首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% | 脚本输出 |
| P3-4 | 真实进程截图：欢迎页静止 / 悬停（图标动效帧） | 无 P1 布局偏差；动效可见 | 本地 PNG（不入库） |
| P3-5 | `48-round25-verification.md` + 账本 | 与命令输出一致 | 文档核对 |
| P3-6 | 提交 | `docs(gpui): 第二十五轮验收与对标报告` | `git log -1` |

## 2. 验收 Oracle

1. `cargo test --locked`（`apps/desktop-gpui`）连续两轮全绿，且包含新增缓动 / 姿态 / 播放状态测试。
2. `cargo fmt --check` 与 `cargo clippy --all-targets -- -D warnings` 退出码 0。
3. `node scripts/check-gpui-parity.mjs` 11/11；`node scripts/gpui-parity-report.mjs --out …` 退出码 0，
   报告含 46 工具与台账 621/385/261 计数。
4. `.github/workflows/gpui-parity.yml` 含 `schedule` / 报告脚本 / `upload-artifact`。
5. release 构建退出码 0；46 工具冒烟连续两轮 `TOTAL 46 FAIL 0`；性能三轮均达阈值。
6. 截图核对工具卡悬停：整卡过渡 + 图标动效同时可见，无布局回流。

## 3. 明确不做

- 不复刻 Argus 的任务管理器页面、图表、顶部页签导航、48px 标题栏、22px 状态栏。
- 不升级 `gpui-kit` 0.13：参考项目 Argus 仍锁定 0.12.0，升级会脱离其 vendor 补丁基线。
- 不接入侧栏 / 工具页图标的逐行动效（缓存视图重建代价 > 动效收益），登记为边界。
- 不改变已发布数据契约（`config.json` / `history.jsonl` / `prefs.json` / localStorage）。
- 不新增 Rust 依赖；报告脚本只用 Node 标准库。

## 4. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 动画元素在 200ms 整卡过渡结束后停止刷新 | 图标动效由 `with_animation` 自身的帧时钟驱动，不依赖壳层刷新任务；播放结束回落到静止图标 |
| 再次悬停同一卡片不重播 | 每次 hover-in 递增 `plays` 并刷新 `ElementId`，确保动画实例重建 |
| 减少动效仍创建动画 | `moving_icon` 在 `reduce_motion` 时直接返回静止图标；单测锁死 |
| 逐帧姿态与剧终残影 | `played` 到时长即 `None`，`pose(1.0)` 提前返回 `REST`；端点严格相等 |
| 定期 workflow 与 push CI 重复烧分钟 | 每周一次 + 手动触发；只跑 Node 校验，不编译 Rust |
