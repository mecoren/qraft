# 第十九轮验收记录（Argus 工艺对齐：交互状态 / 焦点 / 提示 / 排版 / 性能）

> 口径（与第十八轮计划一致）：
> - **布局与信息架构**以 Qraft Tauri+React 为基准：32px 标题栏、224/56px 侧栏、配置栏 + 左右分栏、26px 面板标题栏。
> - **组件工艺、交互细节、动效、运行时性能**以 Argus（GPUI Kit 0.12）为基准。
> - Argus 的任务管理器页面（进程/性能/服务/历史/连接）、48px 标题栏整页搜索、顶部页签导航、22px 状态栏**不复刻**：它们属于另一产品的信息架构，搬入工具箱会造成入口冗余与产品结构变更。

## 1. 本轮交付

| 提交 | 内容 |
| ---- | ---- |
| `1e459a5` | 第十九轮实施计划（本目录 `34-round19-argus-parity-plan.md`） |
| `dea268a` | **修复导航缓存区域零宽回归**：壳层显式传入侧栏宽度，宽度动画由壳层逐帧插值（缓存视图不按内容测量） |
| `8d90e4e` | `ui/interaction.rs`（焦点环 / Tab / Enter-Space）；工具卡与主题卡焦点环 + 键盘激活；欢迎反馈按钮；统一 12px Tooltip；历史/搜索/剪贴板行就地悬停；工具卡两行省略 |
| （本轮收尾） | 侧栏动画帧数改用 `u8 → f32` 精确转换；工具卡 `text_ellipsis`；台账与验收文档 |

### 1.1 修复的真实回归（本轮最大发现）

第十六轮把侧栏改为 `ViewElement::cached` 区域时，`Navigation` 区域只给了 `h_full + flex_shrink_0`，**没有宽度**。GPUI 的缓存视图不会按内容测量（`vendor/gpui-pre/src/view.rs:262-268`），于是导航区域布局宽为 0，欢迎页内容整体压在侧栏上。第十八轮截图恰好处于锁屏状态（`r18-audit-gpui-screen*.png` 是锁屏合成图），526 个无头测试与 46 工具冒烟都不检查布局，因此没有暴露。

修复后 `r19-fixed-welcome.png` 与 `r19-narrow-800.png` 均显示侧栏 224px、内容从 224px 开始，窄窗 800×600 下 KPI 2×2、工具卡 2 列，无溢出。

### 1.2 交互状态落地清单

| 元素 | hover | press | focus-visible | 键盘 | 备注 |
| ---- | ----- | ----- | ------------- | ---- | ---- |
| 工具卡 | 上浮 2px / 描边 / 光晕（沿用） | — | 2px 内描边环 | Enter/Space 打开；Tab 可达 | `tool_card_is_reachable_with_tab` 无头测试 |
| 主题卡（设置） | 描边转 primary | — | 2px 外扩环 | Enter/Space 选中 | `aria_label/aria_selected` |
| 侧栏行 / 分类 / 折叠栏 / 底部 | 底色 50% | — | 2px 外扩环（既有，本轮保持） | Enter/Space、Tab | 已有 `hover_fills_in_place` |
| 欢迎页反馈按钮 | 底色 | — | 2px 外扩环 | Enter/Space | 新增 role/aria |
| 历史行 / 搜索命中行 / 剪贴板 chip | 底色 | — | 列表级焦点（既有） | ↑/↓/Enter（既有） | 本轮改 `hover_fills_in_place`，悬停不重绘整视图 |
| 标题栏窗控 | 主题 hover | 主题 active | 原生命中区 | — | 46×32（既有） |

### 1.3 提示与排版

- 全部 18 处裸 `Tooltip::new` 收敛到 `ui::tooltip`：**12px**（Tauri `TooltipContent` 的 `text-xs`）、长文 420px 换行；folder analyzer 等长路径保留 640/720px 覆盖。
- 工具卡描述改 `line_clamp(2) + text_ellipsis()`：两行截断并带省略号，替代原来的 `max_h(32) + overflow_hidden` 硬裁。
- 未做全局字体阶梯重构：现有 shell 面字号已与 Tauri 对齐（侧栏 13px、面板标题 12px、正文 12/13px、KPI 26px），引入常量层不产生可见收益，按「不做无收益重构」跳过。

## 2. 门禁结果

| 项 | 结果 |
| ---- | ---- |
| `cargo fmt --all -- --check`（desktop-gpui） | 通过 |
| `cargo clippy --release --all-targets -- -D warnings` | 通过 |
| `cargo test --release`（qraft-gpui） | **527 passed / 0 failed**（新增 `tool_card_is_reachable_with_tab`） |
| `cargo test --release -p qraft-core -p qraft-runtime -p qraft-tauri` | 261 / 83 / 85 + 集成/文档测试全通过 |
| 46 工具 release 冒烟 | `TOTAL 46 FAIL 0` ×2 |
| 性能（release，冷却后三轮） | first-frame **225 / 212 / 209 ms**；window-open 258 / 239 / 239 ms；RSS **68.3 / 68.1 / 68.1 MB**；空闲 CPU **0.16 / 0 / 0%** |
| `check-gpui-tools` | 46 registered / 46 expected — OK |
| `check-gpui-ledger --strict` | 通过 |

性能较第十八轮（311–422ms / 69–81MB）**首帧中位下降约 100ms**，主要来自侧栏宽度不再依赖内容测量与区域缓存布局稳定；RSS 回落到 68MB 档。

## 3. 截图证据（本地 `evidence/r19-*.png`，PNG 不入库）

| 截图 | 核对点 |
| ---- | ---- |
| `r19-baseline-welcome.png` / `r19-baseline-welcome3.png` | 修复前：内容压在侧栏上（保留作为回归证据） |
| `r19-fixed-welcome.png` | 修复后：侧栏 224px、内容正确偏移、46 工具 |
| `r19-focus-card.png` | 工具卡 Tab 焦点（第一版钩子未重绘） |
| `r19-focus-card2.png` | 工具卡 2px 焦点环可见 |
| `r19-settings-focus.png` | 设置主题卡焦点环 + 选中态共存 |
| `r19-about.png` / `r19-search.png` | 关于 / 全局搜索浮层布局 |
| `r19-popout.png` | popout 标题栏（无品牌、左对齐工具名、46×32 窗控）与工具页布局 |
| `r19-sidebar-collapsed2.png` | 折叠栏 56px（camelCase `sidebarCollapsed` 注入），内容从 56px 开始 |
| `r19-tool-image_converter.png` / `video_to_gif.png` / `password_generator.png` / `json_formatter.png` | 配置栏 caption、26px 面板标题、左右分栏、空态双向居中、状态栏 |
| `r19-narrow-800-final.png` | 800×600：KPI 2×2、工具卡 2 列、两行描述省略号，无横向溢出 |

## 4. 显式保留边界

| 项 | 说明 |
| ---- | ---- |
| Argus 的任务管理器页面与图表 | 产品域不同，不复刻。 |
| 48px 标题栏 / 标题栏居中搜索 / 顶部页签 / 22px 状态栏 | 会改变 Qraft 的信息架构与入口数量；如需此方向，应单独立项做整壳重设计。 |
| 菜单/提示阴影策略 | Argus 菜单无投影、对话框有投影；Qraft 视觉基准是 Tauri（shadcn 弹层带 `--shadow-card-hover`），本轮只统一字号，不撤阴影。 |
| 关于页更新日志/组件行的 Tab 焦点 | 非主路径，保留鼠标展开；登记为后续无障碍批次。 |
| 字体阶梯常量层 | 无可见收益，未引入。 |

## 5. 结论

本轮交付了两个层面的结果：

1. **修复了上一轮区域缓存引入、且被锁屏截图掩盖的侧栏零宽回归**——这是本轮最重要的用户可见缺陷。
2. 按 Argus 工艺补齐了工具卡/主题卡的键盘焦点与激活、统一 12px 提示、两行省略与就地悬停重绘，并在 1216×808（本机屏幕上限）、800×600 两种宽度与 5 个工具页/4 个浮层/popout/折叠栏上完成截图核对。

门禁全绿：527 GPUI 测试、429 后端测试、46/46 冒烟 ×2、首帧 209–225ms、RSS 68MB、空闲 CPU ≤0.16%。「1:1 Argus」按本仓库既定口径理解为**组件工艺与性能基准**，不是把工具箱改成任务管理器；未搬入的 Argus 壳层元素已在 §4 登记。
