# 第二十轮实施计划（全量交付：Argus 工艺收口 + 工具页契约清扫 + 运行时性能）

> 基线：`main` @ `a89d761`（第十九轮收尾）。release 首帧 **223–240ms**（外部可见 260–411ms）、
> RSS **68.1MB**、空闲 CPU **0.16%**、46 工具冒烟 **FAIL 0 ×2**、GPUI **527 tests**、
> fmt/clippy 全绿。
>
> 口径（沿用第十八/十九轮，评审已确认）：**布局与信息架构以 Qraft Tauri+React 为基准**
> （32px 标题栏、224/56px 侧栏、配置栏 + 左右分栏、26px 面板标题栏）；
> **组件工艺、交互状态、动效、运行时性能以 Argus（GPUI Kit 0.12）为基准**。
> Argus 的任务管理器业务页面（进程/性能/服务/历史/连接）、48px 标题栏整页搜索、
> 顶部页签与 22px 状态栏**不复刻**——它们属于另一产品的信息架构，搬入工具箱会造成
> 入口冗余与产品结构变更（第十九轮验收 §4 已登记）。

## 0. 完成定义（Oracle，缺一不可）

1. `cargo build --release`（`CARGO_TARGET_DIR=C:/qraft-target`）退出码 0。
2. `cargo fmt --all -- --check`、`cargo clippy --release --all-targets -- -D warnings`、
   `cargo test --release` 全绿（≥527 + 本轮新增）。
3. 46 工具 release 冒烟 `TOTAL 46 FAIL 0` 连续两轮。
4. 性能（release、系统空闲、冷却后三轮）：first-frame ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
5. 四路只读审计（壳层工艺 / 工具页一致性 / 性能动效 / 能力占位符）的 P1 项全部关闭，
   未关闭项写入验收文档并说明原因。
6. `37-round20-verification.md` + `.goal-loop-ledger.md` 记录实际证据；无 TODO、无新增占位文案。

## 1. P0 基线（已完成）

| 项 | 结果 |
| ---- | ---- |
| release 构建 | 通过（缓存命中） |
| fmt / clippy | 通过 |
| `cargo test --release` | 527 passed / 0 failed |
| 46 工具冒烟 | `TOTAL 46 FAIL 0` ×2 |
| 性能三轮 | 240/226/223ms；RSS 68.1/68.1/68.2MB；空闲 CPU 0.16% |
| 截图 | `r20-welcome`、`r20-settings`、`r20-about`、`r20-search`、`r20-palette`、`r20-welcome-dark`、`r20-settings-dark`、`r20-tool-{base64_codec,json_formatter,text_editor,folder_analyzer,image_converter,text_compare,qrcode_tool}` |

## 2. 审计结论（只读，file:line 见验收文档）

1. **壳层工艺**：press 态缺失；图标关闭按钮/标题栏 popout 无键盘焦点；关于页更新日志/组件行/
   详情链接鼠标专用（第十九轮 §4 遗留）；侧栏工具行 hover 改文字色使原地填充失效；
   调色板行/搜索开关 hover 重绘整个区域。
2. **工具页一致性**：6 个工具自绘分栏缺缝边框（aes/hmac/hash/html/json_csv/toml）；
   list_comparer 空态左上角（回归）；cron_parser/json_array_table 结果面板缺 `overflow_hidden`；
   5 个 Switch 缺可访问名称；regex_tester 的 `trash-2` 图标在资产包中不存在（空白）；
   folder_analyzer 模式页签拉通栏；正则/JSON 树用文本箭头代替 lucide。
3. **性能/动效**：TextCompare 120ms 轮询永不停止；TextEditor 700ms 轮询在切走后仍运行且
   工作区快照/写盘在 UI 线程；页切换用 `.relative().left` 触发布局回流；共享工具栏 hover
   重绘整个 ToolView；JSON 格式化器每次渲染复制 2MiB×2 文本。
4. **能力/占位符**：46 工具注册与视图一一对应，无 TODO/unimplemented；PDF/Office/Markdown
   为已登记 CAP-B 边界；Cross-shell 契约（prefs/history/收藏/文件关联/剪贴板/更新/单实例/
   窗口态/i18n/主题/快捷键）全部已实现。发现的真问题：正则会话不持久化（Tauri localStorage）、
   folder analyzer 通栏页签、个别硬编码中文错误串（低概率初始化失败路径）。

## 3. 阶段拆解与交付标准

### P1 关于页与壳层键盘可达性（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | 关于页更新日志版本卡：`track_focus` + Tab + Enter/Space + 焦点环 + `role=Button` + `aria_expanded` | 键盘可展开/收起 | `about_disclosures_are_reachable_with_tab` |
| P1-2 | 开源组件页签：Tab 焦点 + Enter/Space + 焦点环；组件行/仓库/主页链接同样可聚焦激活 | 全链路键盘可用 | 同上（三个焦点键） |
| P1-3 | 标题栏 popout 按钮、设置/关于/搜索关闭按钮：role + Tab + Enter/Space + 焦点环 | 无键盘死角 | 无头渲染 + 截图 |
| P1-4 | 搜索模式页签键盘可达；历史行 `aria_selected` 与 press 态；调色板/搜索开关 hover 原地填充 | 状态齐全、悬停不重绘 | 代码 grep + 截图 |
| P1-5 | **修复浮层区域缓存不随 shell 状态刷新**（关于页分区/页签/折叠、设置子页签切换后内容不更新）：浮层区域改为不缓存渲染树；语言/字体/主题全局变更刷新全部区域 | 内容切换即时生效、Tab 可达新内容 | `about_disclosures_are_reachable_with_tab` + 设置/关于截图 |

### P2 工具页布局契约清扫（T+7h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | aes/hmac/hash/html/json_csv/toml 六处分栏改共享 `split_half` | 缝两侧 1px 边框、`min_w_0` | 工具页截图 ×6 |
| P2-2 | list_comparer 空态改双向居中 `empty_hint`；cron/json_array_table 结果面板 `overflow_hidden` | 空态不顶左上、长内容不撑破 | 截图 + 无头渲染 |
| P2-3 | list_comparer/toml/png/image_converter 的 Switch 补 `accessibility_label`；regex `trash` 图标修正 | 可访问名称非空、图标可见 | 代码 grep + 截图 |
| P2-4 | folder_analyzer 模式页签不再拉通栏；正则参考/模板分类与 JSON 树箭头改 lucide | 与 Tauri `TabsList w-fit` 同形 | 截图 |

### P3 运行时性能与动效（T+10h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | TextCompare 120ms 滚动同步改为仅在工具可见 + 并排 + 开启同步时运行；切走/切行内即停 | 缓存视图无后台轮询 | 单测/代码 + 空闲 CPU |
| P3-2 | TextEditor 700ms 节拍改为当前工具时运行；切走先冲刷工作区再停；编辑器回归活跃时重启 | 切走后无定时唤醒 | 单测/代码 + 空闲 CPU |
| P3-3 | 浮层打开时暂停当前工具轮询，关闭时恢复 | 设置/关于遮住工具时无后台工作 | 代码 + 空闲 CPU |
| P3-4 | 页切换改 `LiveTransformValue` 绘制期位移；工具栏 hover 只做原地底色；JSON 渲染去掉 2×2MiB 文本复制；侧栏行/调色板行/历史行原地悬停 | 无布局回流、无全视图重绘 | 代码 grep + 帧追踪 + 首帧/RSS |

### P4 验证与交付（T+14h）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P4-1 | fmt/clippy/全量测试/46 冒烟 ×2/性能三轮 | 达 Oracle |
| P4-2 | 截图复核：欢迎（明/暗）、设置、关于（更新日志/组件）、搜索、调色板、6 个分栏工具、folder analyzer、list comparer、regex | 无布局偏差 |
| P4-3 | `37-round20-verification.md` + `.goal-loop-ledger.md`；分步提交进 `main` | 证据可复核 |

## 4. 明确不做（写入验收文档）

- 不复刻 Argus 的任务管理器业务页面与图表；不改 Qraft 侧栏/页签信息架构。
- 不把 shadcn/GPUI 控件面改成 Fluent `control_edge` 底部强调边：Qraft 视觉基准是 Tauri
  的 shadcn 控件（1px 描边 + 聚焦 ring），Fluent 底边会改变整套控件的视觉身份。
- 不撤菜单/提示投影：Tauri `TooltipContent` 明确使用 `--shadow-card-hover`，与 Argus
  「菜单无投影」是两套设计系统。
- PDF 页面渲染/AcroForm、Office 版式与写回、Markdown WYSIWYG/Mermaid/KaTeX 仍为 CAP-B。
- 不新增依赖；不改 `qraft-core` / `qraft-runtime` / Tauri 壳。
