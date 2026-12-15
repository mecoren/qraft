# 第二十九轮实施计划（侧栏键盘导航、菜单快捷键提示、发版复验收口）

> 基线：`main` @ `c1dff7b`（GPUI 593 tests / 46 工具 / parity 13/13 / 台账 647·403·217）· 日期：2026-12-15
> 口径（沿用 `00-master-plan.md` 第十九轮确认）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus（GPUI Kit 0.12.0）为唯一基准。
> - Argus 的任务管理器业务页面、顶部页签导航、48px 标题栏、22px 状态栏不复刻。
> - 不升级 `gpui-kit` 0.12.0（Argus 钉同版 + vendor `gpui-pre 0.3.15` 补丁）。

## 0. 本轮真实差距

| # | 差距 | 基准 | GPUI 现状 |
| - | ---- | ---- | --------- |
| G1 | 侧栏列表键盘导航 | Argus `frontend/backend.rs`：列表获得焦点后 Up/Down/Home/End/PageUp/PageDown 移动选中项，跳过分组标题并保持可见 | 每个侧栏行只支持 Tab / Enter / Space；方向键无响应 |
| G2 | 菜单快捷键提示 | Tauri `TabContextMenu.tsx`：保存项右侧显示 `Ctrl+S`（其余无真实快捷键的项不显示伪快捷键） | 标签右键菜单「保存」无提示；文本编辑器「文件」菜单已有提示，保持 |
| G3 | 发版实测读数为空 | `53-round28-verification.md` §2/§3 的预算、release 性能、发布物料仍为「待填」 | 需跑 release 链路补齐，否则验收不可复核 |
| G4 | 交接批次未入库 | — | 工作树含死代码清理、滚动条主题拆分、Office 表格高度修复、对齐报告脚本改动 |

## 1. 范围决策

- **只做可验证的差距**：G1、G2 为代码 + 单测；G3 为 release 构建、预算脚本、46 工具冒烟与性能三轮；G4 先过门禁再提交。
- **侧栏导航语义对齐 Argus 列表**：方向键移动焦点（不改变当前工具），Home/End 到首尾，PageUp/PageDown 按可视页步进；分组标题也是可停靠行（qraft 侧栏每个标题本身就是可聚焦按钮），不额外跳过；焦点移动时调用 `ScrollHandle::scroll_to_item` 保证行可见。
- **菜单提示只显示真实快捷键**：仅标签右键菜单「保存」补 `Ctrl+S`（Tauri 同款），不引入伪快捷键。
- 不新增第三方依赖；不改数据契约；不发版、不打 tag；版本号保持 0.3.8。

## 2. 阶段与节点

### P0 基线（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | 交接批次门禁：fmt / clippy / 全量测试 | 退出码 0，593 passed 基线不回退 | 命令输出 |
| P0-2 | 本计划落盘 + 账本登记 | 计划可复核 | `git status` |
| P0-3 | 交接批次提交 | `fix(gpui): 滚动条主题拆分与 Office 表格高度修正` 等 | `git log -1` |

### P1 侧栏键盘导航（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `QraftShell` 记录侧栏可见行顺序（展开/收起/搜索三种形态），提供 `navigate_sidebar(key, window, cx)`：Up/Down/Home/End/PageUp/PageDown 移动焦点，越界钳制；列表内行同步 `scroll_to_item` | 方向键在侧栏行之间移动焦点；首尾与翻页位置正确 | 无头用例：构造 5 行焦点序列，逐键断言焦点 key |
| P1-2 | 所有侧栏行（nav/tool/category/footer、折叠 rail）接入方向键，且不吞掉 Enter/Space/Tab | 原激活语义不变 | 既有 `sidebar_rows_are_tab_focusable` 等用例不回退 |
| P1-3 | 提交 | `feat(gpui): 侧栏方向键导航对齐 Argus` | `git log -1` |

### P2 菜单快捷键提示（T+1h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | 标签右键菜单「保存」补 `Ctrl+S` 提示（复用标题栏菜单的右对齐 muted 小字结构） | 与 Tauri `TabContextMenu` 一致；其余项无提示 | 无头用例断言菜单项文案含 `Ctrl+S` |
| P2-2 | 提交 | `feat(gpui): 标签菜单保存项快捷键提示` | `git log -1` |

### P3 发版链路复验（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | `scripts/check-gpui-budgets.mjs` 对当前 release exe/zip 与安装器复跑 | 预算通过并回填读数 | 脚本退出码 0 |
| P3-2 | release 构建 + 46 工具冒烟 ×2 | `TOTAL 46 FAIL 0` ×2 | 冒烟脚本输出 |
| P3-3 | 性能三轮（首帧/RSS/空闲 CPU） | 首帧 ≤550ms、RSS ≤100MB、空闲 ≤1% | `gpui-argus-perf.ps1` / 性能脚本输出 |
| P3-4 | 回填 `53-round28-verification.md` §2/§3 | 无「待填」 | `grep 待填` |

### P4 全量门禁与交付（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | GPUI fmt/clippy/test；root fmt/clippy/test；src-tauri fmt/clippy/check | 全部退出码 0 | 命令输出 |
| P4-2 | 前端 prettier/lint/typecheck/test 全量 | 全部退出码 0 | 命令输出 |
| P4-3 | parity `--release`、46/46、台账 strict、生成物 `--check`、发布资产/标签校验 | 全部通过 | 脚本输出 |
| P4-4 | 验收文档 `55-round29-verification.md` + 账本回填 + 提交 | 文档与实测一致，工作树干净 | `git status` |

## 3. 验收（Oracle）

1. `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --locked`（`apps/desktop-gpui`）全绿，测试数 ≥593。
2. 侧栏方向键导航有可复现单测（至少覆盖 Down、End、PageDown、越界钳制与滚动请求）。
3. 标签右键菜单保存项显示 `Ctrl+S`，有单测断言。
4. `53-round28-verification.md` 无「待填」，release/冒烟/性能读数与实测一致。
5. `check-gpui-parity.mjs --release` **14/14**（本轮新增侧栏键盘与菜单提示契约）、46/46、台账 strict、生成物 check 全部通过。
6. 工作树干净，全部改动按阶段提交进 `main`。
