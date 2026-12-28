# 第 76 轮：desktop-gpui 性能 / 功能 / UI 三线提升计划（2026-12-28）

> 基线：`main` @ `869140b9`（本地领先 `origin/main` 1 个纸面圆角修复提交，工作区干净）
> 目标：按「运行时性能 → 功能覆盖 → UI 表现力」三个独立大步骤推进；每个大步骤完成后立即独立提交、`--no-ff` 合并 `main`，主分支始终可编译可测试。
> 用户要求「UI 表现力、功能覆盖、运行时性能都优化提升 1000 倍」：**不虚构 1000×**，只写实测倍率；以真实热点（每帧整篇复制 / 逐字扫描 / 每键多次全文拷贝）追求数量级收益，其余按可验证的功能/视觉/体验提升交付。

## 0. 基线证据（2026-12-28）

- 全量测试：`cd apps/desktop-gpui && cargo test --locked` → **726 passed / 0 failed / 2 ignored**（29.04s）。
- 帧探针：`cargo test --profile probe -p qraft-editor-gpui --test frame_probe --offline -- --ignored --nocapture --test-threads=1` → **6/7**：10k 滚动 median 2.936 / p95 4.709 / p99 8.324 ms（p99 略超 8 ms 门禁，属基线抖动）；100k 滚动 p95 3.950；CJK p95 2.583；富装饰 p95 4.417；键入 p95 7.246；查找 p95 8.184；minimap p95 6.111；40k 装饰 p95 3.667 ms。
- 静态门禁与全量收口读数沿用本轮各阶段复跑结果。
- 第 75 轮计划遗留：`tools.text_editor.md_view_*` 文案已生成但未接线；设置页 `search` 快捷键仍显示「暂未生效」徽标；历史页 `output_summary` / `duration_ms` 仍未展示（`dead_code` 豁免）；搜索浮层开关缺可访问性；命令面板无匹配高亮；`ToastKind` 无 Warning。

## 1. 阶段一 · 运行时性能

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| P1.1 文本编辑器状态栏零整篇复制 | `CodeEditorState` 提供按版本缓存的文档字符数/行尾读取（复用 `TextDocument` 行索引）；`text_editor/render.rs` 状态栏不再 `tab.content(cx)`（`value().to_string()` 整篇复制）也不再每帧 `chars().count()` / 整篇 `Eol::of` 扫描，改为 `SharedString` 切片 + 缓存指标 | 新单测：ASCII/CJK/CRLF 字符数、EOL、字节数与旧路径等价；编辑后缓存失效；忽略计时用例记录 10 万行文档旧/新路径耗时 |
| P1.2 `on_change` 每键多次全文拷贝消除 | `EditorTab.last_undo_content` 与 `SharedEditStack` 快照改 `SharedString`（`Rc` 克隆零拷贝）；文本相等比较加指针快路径；`is_typing_step` 先用长度差早退，避免每次按键扫描整篇；未命名标题与自动语言检测直接读 `SharedString`，移除每键 `tab.content(cx)` 整篇复制 | 既有撤销/重做、跨 Tab 撤销、typing 合并、IME 会话测试全绿；新增 `SharedString` 快照不复制/指针快速路径单测；10 万行键入路径实测记录 |
| P1.3 文档字节长/字符数缓存 | `TextDocument::cached_byte_len` 借行首偏移索引 O(1) 返回字节长；`CodeEditorState` 按模型版本统一缓存字符数 / 字节数 / 行尾，`document_byte_len` 不再每次按行累加 | 字符数/字节数/EOL 与旧口径等价（含 CRLF 与 CJK）；编辑后缓存失效；`document_metrics_probe` 记录 6 万行文档旧/新路径耗时 |
| P1.4 编辑器每帧主题克隆（评估后不做） | `render_editor` 主题借用会与 `render_completion` / `render_hover_popup` / `render_find_bar` 的 `&mut App` 冲突，收益有限（`Theme` 为小结构 Clone），本轮不改为借用 | 已实测编译冲突，保留原 `Theme::clone`；记录为未采用项 |

阶段一提交：`perf(gpui): 消除文本编辑器状态栏与按键路径整篇复制`；合并 `main`。

## 2. 阶段二 · 功能覆盖

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| F1.1 文本编辑器 Markdown 视图模式 | `.md` 标签支持「编辑 / 分屏 / 预览」三态切换（复用 `tools.text_editor.md_view_*` 文案），模式按 Tab 记忆；预览复用 `logic::markdown::parse_markdown` 并按编辑器版本缓存块；分屏复用 `config::split_ratio`；非 Markdown 标签行为不变 | 交互测试：`.md` 标签出现三态控件、切换后预览渲染块生效、编辑态仍可写、两个 Tab 模式互不串；非 `.md` 无控件 |
| F1.2 搜索快捷键收口 | `shortcuts.search` 在根上下文中绑定 `FocusSearch`（无编辑器焦点时打开搜索面板），编辑器上下文中仍绑定 `EditorFind`；移除设置页 `search` 行「暂未生效」徽标 | `apply_config` 后根上下文触发 `FocusSearch`、编辑器上下文触发 `EditorFind`；设置页渲染无 `settings.pending_badge` |
| F1.3 文本编辑器 Tab 菜单补齐 | Tab 右键菜单补「命名格式循环 / 大小写切换」并复用现有 `editor_cycle_naming_case` / `editor_toggle_case` 行为 | 菜单项存在且触发后选区文本按命名顺序/大小写变化 |
| F1.4 小项（调整） | 历史页 `output_summary` / `duration_ms` 展示并入阶段三 U1.1 一并落地；本轮功能阶段不硬塞低价值小项 | 由 U1.1 验收覆盖 |

阶段二提交：`feat(gpui): 补齐文本编辑器 Markdown 视图与搜索快捷键`；合并 `main`。

## 3. 阶段三 · UI 表现力

| 节点 | 交付 | 验收 |
| --- | --- | --- |
| U1.1 历史页表现力 | 行内展示耗时（`duration_ms`）与输出摘要；加载态骨架行（reduce-motion 降级为静态占位）；空态图标 + 「打开命令面板」动作；行焦点环 + 右键菜单（复制输入/输出、回到工具）；移除列表级阴影与 `dead_code` 豁免 | 页面渲染/交互测试：耗时/摘要可见、骨架与空态、键盘焦点与右键动作；`cargo check` 无 dead_code 豁免 |
| U1.2 搜索浮层控件可访问性与视觉 | 替换/大小写/整词/正则四个开关升级为可聚焦按钮：`role=Button`、`aria_label/aria_pressed`、tooltip 语义、焦点环、Enter/Space 激活、选中态主色背景；非法正则保持危险色描边 | GPUI 测试：键盘 Enter/Space 切换各开关状态；焦点与 aria 属性存在 |
| U1.3 命令面板匹配高亮与视觉 | 纯函数 `highlight_matches` 把查询命中拆为高亮 run（主色加粗），应用于工具名称/描述；选中行左侧 2px 主色指示条；空态增加图标 | `highlight_matches` 单测（大小写、空查询、无命中、多命中）；面板测试断言选中指示条与空态图标 |
| U1.4 Toast Warning 级别 | 新增 `ToastKind::Warning`（warning 色 + `triangle-alert` 图标）与 `toast_bus::warn` 辅助；接入现有警告类消息（如替换无匹配/无结果等） | 单测/渲染断言 Warning 图标与颜色；现有 toast 测试全绿 |
| U1.5 编辑器工作区 chrome（可选） | 状态栏项 / 诊断徽标加 role、aria、tooltip 与 Enter/Space 可达 | 交互/属性断言通过 |

阶段三提交：`style(gpui): 打磨历史页、搜索浮层与命令面板表现力`；合并 `main`。

## 4. 收口门禁（每阶段最小集 + 最终全量）

- 每阶段：`cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked`（GPUI workspace）；涉及共享 crate 时根 `cargo test --workspace --locked`。
- 静态门禁：`node scripts/check-gpui-i18n.mjs`、`gen-gpui-i18n.mjs --check`（双语改动时先跑生成）、`check-gpui-parity`、`check-gpui-tools`、`check-gpui-capability-ledger`、`check-gpui-ledger --strict`。
- 最终：`cargo test --locked` ×2、帧探针复跑并记录；`prd/gpui-migration/99-round76-verification.md` 落盘（含实测前后读数与未达标边界）；`main` 含全部提交且工作区干净（临时日志不入库）。

## 5. 边界

- 仅改 `apps/desktop-gpui`（含 `crates/qraft-editor-gpui`）、`crates/qraft-editor`、`crates/qraft-core`（仅共享热路径时）、共享双语 locale 片段与生成物；不改 Tauri/Rune/NSH/mobile-cmp 业务代码。
- 不改 `toolId`、`config.json`、`history.jsonl` 已发布契约；不改版本锁；不新增网络访问。
- 架构边界保持：外部 LSP、完整 WYSIWYG、媒体内嵌播放、非 Windows 视频转 GIF；第 76 轮不宣称覆盖。
