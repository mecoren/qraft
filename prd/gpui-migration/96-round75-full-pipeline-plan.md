# 第 75 轮：desktop-gpui 性能 / 功能 / UI 三线并进提升计划（2026-12-27）

> 基线：`main` @ `7b411008`（第 74 轮收口，工作区干净、`main == origin/main`）
> 目标：按「运行时性能 → 功能覆盖 → UI 表现力」三个独立大步骤推进，每个大步骤完成后立即独立提交、`--no-ff` 合并 `main` 并推送 `origin/main`，主分支始终可编译可测试。
> 用户要求「UI 表现力、功能覆盖、运行时性能都优化提升 1000 倍」：**不虚构 1000×**，只写实测倍率；以真实热点（O(n²)→O(n)、每帧全量扫描→按版本缓存/可视区预过滤）追求数量级收益，其余按可验证的功能/视觉/体验提升交付。

## 0. 基线证据（2026-12-27）

- 全量测试：`cd apps/desktop-gpui && cargo test --locked` → **719 passed / 0 failed**（首次全量编译 7m22s，33.36s 跑完）。
- 静态门禁：`check-gpui-parity` 20/20、`check-gpui-tools` 46/46、i18n 0 违规、能力台账 108 行（104 实现 / 4 降级 / 0 砍掉，3.7%）。
- 编辑器帧探针（第 74 轮复跑，`probe` profile）：6/6 预算通过；median/p95：滚动 10k `2.076/2.807`、100k `1.849/2.694`、CJK `1.365/2.058`、富装饰 `3.919/4.379`、键入 `5.691/7.973`、查找 `2.922/8.313`、minimap 重建 `4.635/6.939`（ms）。
- 第 74 轮生产读数：release exe 76.11MB / 便携 zip 28.28MB；`gpui-perf` external 350ms / firstFrame 222ms / RSS 67.9MB / 空闲 CPU 0%。
- 能力台账 4 项降级：外部 LSP、加密 PDF 读取、Base64 音视频内嵌播放、非 Windows 视频转 GIF。

## 1. 阶段一 · 运行时性能（预计 60 分钟）

以真实热点与可测倍率为准；改前/改后都以完整路径计时（不把「缓存读取 vs 全量扫描」当虚高倍率）。

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1.1 编辑器 `value()` O(n) 复制消除 | `EditorModel::value()` 按文本版本缓存 `SharedString`（增删改后版本变化才重建） | 单测：编辑后版本/文本更新、重复读取零复制（指针相同）；工具渲染路径不再每帧拼接整篇文本 |
| P1.2 状态栏指标缓存 | `TextCursor.text` 改 `SharedString` + 按文本指针缓存字符数/CRLF；`config::editor_status` 与 `json_minifier::compute_stats` 命中缓存；`json_minifier` 输入/输出统计按版本缓存 | 输出等价；大文本下重复渲染状态栏为 O(1)；新增缓存一致性单测 |
| P1.3 JSON5 解析 O(n²) 修复 | `parse_literal_or_number` 不再为每个字面量 `collect` 余下全文，改为零分配前缀匹配 | 50k 元素 JSON5 数字数组解析耗时数量级下降（记录前后实测）；既有 JSON5 单测全绿 |
| P1.4 `FoldingModel` 隐藏区间缓存 | `hidden_ranges` 结果按折叠代次缓存（`Rc<[Range]>`），`update` 建旧区间索引避免 O(old×new)；`set_collapsed/toggle/collapse_all/expand_all/update` 失效缓存 | 折叠语义单测全绿；多折叠大文档 `view_line/model_line/minimap` 路径无每调用分配 |
| P1.5 编辑器每帧预处理 | `prepare_overlays` 先按可视行字节窗口过滤装饰/高亮/语义 token/诊断再换算位置；`measure_char_width` 按字体/字号/缩放缓存；无自定义主题时避免每帧 `Theme::clone` | `qraft-editor-gpui` 单测全绿；帧探针不回归（富装饰/查找场景 p95 改善或持平） |
| P1.6 minimap 重建热路径 | `CharRenderer` 单例（`OnceLock`），避免每次重建解码+软化字形表；画布 BGRA 转换不再整块 clone | minimap 探针不回归并记录改善；单测全绿 |
| P1.7 主题 token 预计算 | 生成调色板（Deep Sea/Twilight/Emerald Night/Custom）的 `ColorSpec → Hsla` 一次性预计算，`spec_color/token_for` 不再每调用做 OKLCH 三角/幂运算 | 颜色等价单测（WCAG/主题）全绿；welcome 页多行渲染 `token_for` 成本显著下降 |
| P1.8 共享热路径小幅修复 | `folder_analyzer::search` 列号改为增量字符计数（消除长行密集匹配 O(n²)）；`hash_calculator` 文本哈希不再复制整段字节 | 根 workspace 测试全绿；新增列号/哈希一致单测 |

阶段一提交：`perf(gpui): 消除编辑器每帧全量扫描与 JSON5 二次方解析`；合并 `main` 并推送。

## 2. 阶段二 · 功能覆盖（预计 60 分钟）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| F1.1 编辑器右键上下文菜单 | `qraft-editor-gpui` 提供可复用编辑器菜单（撤销/重做/剪切/复制/粘贴/全选/查找/替换/折叠/展开/自动换行），复用已有 `chrome.editor_menu.*` 文案；宿主可扩展菜单项；接入文本编辑器、JSON 格式化器、正则测试器等全部 `CodeEditor` 宿主 | 组件测试验证菜单项存在与命令分发（撤销/重做/全选/复制等状态变化）；`cargo test --locked` 全绿 |
| F1.2 JSON 格式化器编辑器上下文动作 | 菜单内提供 格式化/压缩/排序 A-Z/排序 Z-A/转 TypeScript（复用现有 handler 与 `tools.json_formatter.ctx_*` 文案） | 交互测试：右键菜单点击格式化/排序后输出正确；i18n key 被引用 |
| F1.3 文本编辑器 Markdown 视图模式 | `.md` 标签支持「编辑 / 分屏 / 预览」三态切换（复用 `logic::markdown` 渲染），模式按标签记忆 | 交互测试：切换三态、渲染块生效、编辑态可写；无 `md_view_*` 未接线缺口 |
| F1.4 搜索快捷键接线 | 去掉设置页「暂未生效」徽标，`search` 快捷键打开搜索对话框（文本/当前文档语义与 Tauri 对齐），保存/冲突/恢复默认路径生效 | 快捷键动作测试：触发后打开搜索浮层；设置页不再显示 pending 徽标 |
| F1.5 小项补齐 | 文本编辑器标签右键菜单补「命名格式循环/大小写切换」；文本处理工具状态栏加「复制统计」按钮；历史页展示 `output_summary` / `duration_ms`（去掉 `dead_code` 豁免） | 对应单测/交互测试 + `check-gpui-i18n` 0 违规 |

阶段二提交：`feat(gpui): 补齐编辑器上下文菜单、Markdown 视图与搜索快捷键`；合并 `main` 并推送。

## 3. 阶段三 · UI 表现力（预计 60 分钟）

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| U1.1 欢迎页卡片悬停过渡真正渲染 | `card_hover_value` 按 `card_key`（section+id）分键并读取，200ms 过渡填充色生效；同工具多卡片不串态；reduce-motion 直达终态 | 单测：两端点颜色 + 多 section 不串；实拍欢迎页截图（若有） |
| U1.2 搜索对话框控件可访问性与视觉 | 大小写/全词/正则/替换切换按钮加 `role=Button`、`aria_label/aria_selected`、tooltip、焦点环、Enter/Space 激活、选中态主色背景；替换图标展开态旋转；搜索面板圆角/尺寸与 shell 浮层一致并做视口夹取（800×600 不溢出） | GPUI 测试：键盘切换 `global_case_sensitive` 等；800×600 几何断言在视口内 |
| U1.3 编辑器弹窗统一浮层打磨 | `text_editor/pickers.rs` 弹窗使用 `theme::palette_shadow()` / 主题化遮罩 / 83ms 淡入 + `reduce_motion` 分支，与 shell 浮层一致 | 组件测试断言阴影/遮罩 token；高对比主题下不出现硬编码色 |
| U1.4 编辑器工作区 chrome | 状态栏项（行列/缩进/编码/EOL）可聚焦 + role/aria/tooltip + Enter/Space；诊断徽标改用 Lucide 图标并可点击跳转；`×` 文本换 `x.svg` 图标按钮；标签/文件树/语言徽标按扩展名映射文件类型图标 | 交互/纯映射单测；高对比/浅深主题断言 |
| U1.5 历史页表现力 | 加载态改为骨架行（reduce-motion 降级）、空态图标 + 「打开命令面板」动作、行内展示耗时与输出摘要、行焦点环与右键菜单（复制输入/输出、弹出工具）、移除列表级阴影 | 页面渲染/交互测试；截图实拍核对 |
| U1.6 命令面板与高对比 token | 命令面板匹配字符高亮、选中行左侧主色指示条 + 独立选中底色、空态图标；`theme::token_for` 在高对比模式下返回系统语义色；搜索匹配高亮/编辑器锚点等硬编码色改走 token/共享 helper | 高对比测试断言系统色生效；纯 `highlight_matches` 单测；命令面板测试全绿 |
| U1.7 Toast 警告级别与空态/拖放反馈 | `ToastKind::Warning`（warning 色 + triangle-alert）并接入警告类消息；工具空态统一走 `empty_state` 图标态、拖拽悬停加主色边框 + 提示 | 单测/冒烟；代表性工具截图 |

阶段三提交：`style(gpui): 打磨悬停动效、浮层与历史/搜索结果表现力`；合并 `main` 并推送。

## 4. 收口门禁（每阶段最小集 + 最终全量）

- 每阶段：`cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked`（GPUI workspace）；涉及共享 crate 时根 `cargo test --workspace --locked`。
- 静态门禁：`gen-gpui-* --check`、`check-gpui-parity`、`check-gpui-tools`、`check-gpui-i18n`、`check-gpui-capability-ledger`、`check-gpui-ledger --strict`。
- 最终：`cargo test --locked` ×2、帧探针复跑、`prd/gpui-migration/97-round75-verification.md` 落盘（含实测前后读数与未达标边界）；`main == origin/main` 且工作区干净（临时日志不入库）。

## 5. 边界

- 仅改 `apps/desktop-gpui`、`apps/desktop-gpui/crates/qraft-editor-gpui`、`crates/qraft-editor`、`crates/qraft-core`（仅共享热路径修复）与共享双语 locale 片段；不改 Tauri/Rune/NSH/mobile-cmp。
- 不改 `toolId`、`config.json`、`history.jsonl` 已发布契约；不改版本锁；不新增网络访问。
- 架构边界保持：外部 LSP、完整 WYSIWYG、媒体内嵌播放、非 Windows 视频转 GIF；第 75 轮不宣称覆盖。
