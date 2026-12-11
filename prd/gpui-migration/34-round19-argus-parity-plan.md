# 第十九轮实施计划（Argus 工艺全面对齐：交互状态 / 焦点 / 提示 / 排版 / 动效 / 性能）

> 基线：`main` @ `f312f48`（46 工具、526 GPUI 测试、46/46 冒烟、首帧 311–422ms / RSS 69–81MB / 空闲 CPU ≤0.31%）。
> 口径（沿用第十八轮计划并再次确认）：
> - **布局与信息架构**：Qraft Tauri+React 为基准（32px 标题栏、224/56px 侧栏、工具页配置栏 + 左右分栏、26px 面板标题栏）。
> - **组件工艺、交互细节、动效、性能**：Argus（GPUI Kit 0.12）为唯一基准。
> - Argus 是任务管理器，**不复刻其页面内容**（进程表、性能曲线、历史回溯、顶部页签导航、48px 标题栏整页搜索、22px 状态栏）；只复刻其 GPUI 工程范式与交互工艺。

## 0. 完成定义（Oracle，缺一不可）

1. `cargo build --release`（`CARGO_TARGET_DIR=C:/qraft-target`）退出码 0。
2. `cargo fmt --all -- --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、`cargo test -p qraft-gpui` 全绿（≥526 + 本轮新增）。
3. release 冒烟 `TOTAL 46 FAIL 0` 连续两轮。
4. 性能（release、系统空闲、冷却后三轮）：first-frame ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
5. 以下界面逐项截图核对并记录（`evidence/r19-*.png`）：
   - 标题栏（主窗 / popout / 窄窗）
   - 侧栏（展开 / 折叠 / 搜索过滤 / 键盘焦点）
   - 欢迎页（1536×1094 与 800×600 窄窗）
   - 工具页（Base64、JSON、TextEditor、FolderAnalyzer 四个基准）
   - 设置 / 关于 / 命令面板 / 全局搜索 / 历史
6. 交互状态清单（§2）全部落地，且每项有代码位置与验证方式。
7. `35-round19-verification.md` + `.goal-loop-ledger.md` 记录实际证据；无 TODO、无占位文案。

## 1. 本轮真实差距（以代码与 Argus 参考实现为准）

| # | 差距 | Argus 基准 | Qraft 现状 |
| - | ---- | ---------- | ---------- |
| G1 | 自定义可点击元素缺「仅键盘可见」焦点环 | `widgets.rs:402 focus_ring`：焦点态 2px 环、外扩 3px、圆角 7px；按钮/输入默认启用 | 仅侧栏部分行有 `focus_outline`（`sidebar.rs:1056`）；工具卡、历史行、命令面板行、设置主题卡等自定义点击区无焦点环，也无 `track_focus` |
| G2 | 键盘激活不完整 | Argus 按钮/行统一 Enter/Space 激活（`button.rs` 焦点处理） | 侧栏部分行手写了 Enter/Space；工具卡、设置卡片、欢迎页分类/卡片区仅鼠标可点 |
| G3 | 隐藏元素的语义与提示缺失 | `role`/`aria_label`/`aria_toggled` 全覆盖；tooltip 走统一 12px 系统字体、无阴影、长文自动换行（`widgets.rs:483-573`） | 图标按钮/自绘点击区约 70% 无 `aria-label`；18 处裸 `Tooltip::new` 样式不一；无换行封装 |
| G4 | 字体阶梯未收敛 | 13px 基准、1.4 行高；`fontSize/lineHeight/layout.unit` 来自 `theme.json` | shell 与工具内散落 9/10/11/12/13/14/15/16/18/20/22/24/26/40px（`text_size(px(12))` 190 处、`11px` 161 处、`10px` 54 处），无统一常量 |
| G5 | 悬停重绘范围过大 | 纯底色悬停标记 `hover_fills_in_place`，不重绘视图（`tables/body.rs`、侧栏行） | 侧栏行、历史行、命令面板行使用 `.hover()` 触发整视图重绘；标题栏已用 `hover_fills_in_place`，其余未覆盖 |
| G6 | 浮层视觉策略不统一 | 菜单/下拉/提示：背景 + 1px 边框、无投影；对话框：保留遮罩与投影（`docs/design/window.md`） | 菜单/提示多处带 `shadow`；对话框与浮层使用同一组投影，层次不清 |
| G7 | 工具页主区一致性仍有漏网 | 26px 面板标题栏、左右分栏、贴缝 border、空态双向居中 | 51 个工具文件中 27 个使用 `pane_header/editor_pane`；其余自绘标题栏/空态，需逐项审计 |
| G8 | 控件面缺少 Fluent 底部强调边 | `control_edge`：控件 1px 描边内侧底部再加 1px 强边；聚焦时文字框底边转 2px accent（`widgets.rs:374/388`） | 无对应实现；输入框/搜索框/下拉触发器与 Argus 的 Fluent 控件面不同 |

## 2. 交互状态清单（本轮必须全部落地）

| 类别 | 状态 | 规格 | 验证 |
| ---- | ---- | ---- | ---- |
| 可点击行/卡片 | hover | 底色 `hover`（暗色 4.5% 白 / 亮色 4% 黑），`hover_fills_in_place` | 截图 + 代码 grep |
| 可点击行/卡片 | press | 底色 `press`（暗色 3% / 亮色 7%），不位移、不缩放 | 截图 |
| 可点击行/卡片 | focus-visible | 2px `ring` 50% 环，外扩 3px，圆角 8px | 无头测试 + 截图 |
| 文字框/搜索框 | focus | 1px 边框转 `ring`，底部 2px accent 强调边 | 截图 |
| Switch / Toggle | focus-visible | 2px 环；hover 底色提升；开关滑块 167ms | 无头测试 |
| 菜单/下拉 | 样式 | `popover` 不透明底 + 1px `border` + 圆角 8px，无投影 | 截图 |
| Tooltip | 样式 | 12px、`faint` 文字、`tip` 底、1px 边框、无投影、长文 420px 换行 | 截图 + 单测宽度 |
| Toast | 动效 | 250ms 入场 / 4s 停留 / 167ms 退场；`reduce_motion` 直接终态 | 单测 |
| 页面切换 | 动效 | 250ms 淡入 + 6px 位移；`reduce_motion` 直接终态 | 单测 |
| 侧栏折叠 | 动效 | 167ms 宽度过渡；`reduce_motion` 直接终态 | 单测 + 截图 |

## 3. 阶段拆解、交付标准与时间节点

> 时间节点从开工计，是排期锚点；门禁不过顺延，不降级。

### P0 基线与设计规格（T+0.5h）

- release 构建、`cargo test -p qraft-gpui`、46 工具冒烟、性能三轮，记录基线。
- 抓取 `r19-baseline-*.png`（欢迎/工具/设置/关于/搜索/命令面板）。
- 交付：本文件 + 基线记录；提交 `docs(gpui): 第十九轮 Argus 工艺对齐计划`。

### P1 交互状态与焦点系统（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | 新增 `ui/interaction.rs`：`focus_ring`、`focus_visible` 判定、`press` 底色、`activate_on_enter_space`、统一 `tooltip` 封装 | 纯样式辅助，无业务状态；单元可测 | 单测：环颜色/外扩；无头：Tab 聚焦 |
| P1-2 | 工具卡：`track_focus` + Enter/Space 打开 + focus-visible 环 + aria_label；hover 保持 paint transform，press 加底色 | Tab 可遍历全部卡片；Enter 打开；鼠标行为不变 | 无头测试 + 截图 |
| P1-3 | 侧栏：所有行（分类、工具、收藏、底部入口、折叠栏）统一 focus-visible 环与 Enter/Space；Collapsed rail 同步 | 鼠标/键盘双通道；不改变宽度与布局 | 无头测试；截图 |
| P1-4 | 历史行、命令面板行、全局搜索结果行、设置主题卡/语言行：focus-visible 环 + Enter 激活 + aria | 全键盘可操作；`role` 正确 | 无头测试；截图 |
| P1-5 | 图标按钮补齐 `aria-label`；`role=Button` 校验（titlebar/popout/复制/关闭/清空等） | 无未命名图标按钮 | grep 清单 + 截图 |

### P2 字体阶梯与信息密度（T+6h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | 新增 `ui/typography.rs`：`CAPTION=10/11`、`META=12`、`BODY=13`、`SUBTITLE=14`、`TITLE=16/20`、`PAGE=26`，行高 1.4；提供 `text_*` 辅助 | 常量单一来源；不改变工具内既有尺寸（本轮只收敛 shell 面） | 单测：尺寸/行高 |
| P2-2 | 标题栏、侧栏、欢迎页、设置、关于、命令面板、全局搜索：统一到阶梯（标题 13 medium、正文 13、元信息 11/12） | 与 Tauri 视觉差异只在亚像素级；截图对照 | 1536×1094 + 800×600 截图 |
| P2-3 | 欢迎页工具卡：标题 13 medium、描述 12/16、卡片 72px、图标盒 44px；KPI 数字 26；分组标题 13 medium | 窄窗不溢出、描述两行截断、卡片等高 | 截图；无头渲染 |

### P3 提示、菜单与滚动条（T+8h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | 统一 Tooltip：12px、系统字体栈、`faint` 文字、`tip` 底、1px 边框、无阴影；长文 `max 420px` 换行 | 所有 Tooltip 走同一封装；无裸 `Tooltip::new` | grep；截图 |
| P3-2 | 菜单/下拉：去阴影，改 `popover` + 1px `border`；圆角 8px；对话框/遮罩保留投影 | 菜单层级清晰；对话框不受影响 | 截图 |
| P3-3 | 滚动条：12/20/27% 三态 token 复核；细条 hover 悬浮；列表内滚动条不占布局宽度 | 与 Tauri 一致；无跳动 | 截图 |
| P3-4 | Toast：核对 250/4000/167ms 与 reduce_motion；位置、层级、最大宽度 | 单测时序；截图 | 单测 |

### P4 工具页一致性清扫（T+12h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | 脚本审计 51 个工具文件：配置区是否 `ConfigSection/ConfigRow` caption 模式、主区是否左右分栏、面板标题栏是否 26px、空态是否双向居中 | 生成差异清单，按清单修 | 审计脚本输出 |
| P4-2 | 修复清单中的 P1 项（布局偏差、控件撑高标题栏、空态顶到顶部、分栏缺 border） | 每项有截图对照 | 工具页截图 ×6 |
| P4-3 | 方向/模式二选一控件复核：必须 `Tabs segmented`，不得 Switch/两项 Select；`h-7 w-fit text-xs` | 46 工具全部符合 | grep + 截图 |
| P4-4 | 控件尺寸统一：`Input/SelectTrigger h-7 text-xs`、按钮 `size=sm`、组间距 `gap-x-3 gap-y-2.5` | 配置栏基准实现（TextProcessor）可对照 | 截图 |

### P5 悬停重绘与动效收口（T+14h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P5-1 | 纯底色 hover 的侧栏行/历史行/命令面板行/搜索结果行改 `hover_fills_in_place` | 悬停不触发整视图重绘；视觉不变 | 代码 grep；性能抽查 |
| P5-2 | 所有动画入口检查 `cx.reduce_motion()`；新增辅助 `motion::animate_or` | 减少动效时直接终态 | 单测 |
| P5-3 | 页面切换/侧栏折叠/浮层/Toast 四类动效时长与缓动统一 | 167/250ms、ease-out-quint | 单测 + 截图 |

### P6 验证与交付（T+16h）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P6-1 | 全部门禁：fmt/clippy/test/typecheck/lint/prettier/codegen/check-gpui-tools/ledger | 全绿 |
| P6-2 | release 构建 + 46 工具冒烟 ×2 + 性能三轮 | 达 Oracle |
| P6-3 | 证据归档 `evidence/r19-*` + `35-round19-verification.md` + `.goal-loop-ledger.md` | 可复核 |
| P6-4 | 分阶段提交（每大步骤一笔，直接进 `main`） | 提交历史清晰 |

## 4. 明确不做（写入验收文档）

- 不复刻 Argus 的任务管理器业务页面（进程/性能/服务/历史/连接）与图表。
- 不把 Qraft 侧栏改为 Argus 顶部页签导航；不引入 48px 标题栏整页搜索（Qraft 已有侧栏搜索 + Ctrl+K，三者并存会造成入口冗余）。
- 不新增 22px 底部状态栏（Tauri 版没有，属产品结构变更，需单独立项）。
- 不改动已发布数据契约（`config.json` / `history.jsonl` / localStorage / `prefs.json`）。
- 不引入新依赖、不动 `qraft-core` / `qraft-runtime` / Tauri 壳。

## 5. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 字体/间距调整导致窄窗溢出 | 每个 P2 节点都在 800×600 截图核对；溢出即回退该项 |
| 焦点环改变命中盒 | 环用绝对定位、`pointer-events` 继承父级，不参与布局 |
| `hover_fills_in_place` 在 gpui-pre 版本中语义变化 | 先查 vendored `vendor/gpui-pre` 源码；仅对纯底色 hover 使用 |
| 工具清扫引入回归 | 每次只改一个工具，跑该工具冒烟 + 对应单测 |
| 冷构建耗时 | 统一 `CARGO_TARGET_DIR=C:/qraft-target`，后台构建，不与编辑并行冲突 |
