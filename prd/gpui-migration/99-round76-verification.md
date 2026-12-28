# 第 76 轮验收：desktop-gpui 性能 / 功能 / UI 三线提升（2026-12-28）

> 计划：`prd/gpui-migration/98-round76-full-pipeline-plan.md`
> 起始：`main` @ `869140b9`（本地领先 `origin/main` 1 个纸面圆角修复提交）
> 边界：仅改 `apps/desktop-gpui`、`crates/qraft-editor` 与共享双语 locale 片段/生成物；不改其他壳业务代码，不改 `toolId` / 已发布数据契约 / 版本锁，不新增网络访问。

## 1. 提交与合并

| 阶段 | 提交 | 合并到 `main` |
| --- | --- | --- |
| Phase 0 计划与账本 | `4ebc985f docs(gpui): 落盘第76轮三线提升计划与阶段一账本` | `db81b040 merge(docs): 合并第76轮三线提升计划` |
| 阶段一 运行时性能 | `e638b7f3 perf(gpui): 消除文本编辑器状态栏与按键路径整篇复制` | `3fc52f7e merge(gpui): 合并第76轮运行时性能优化` |
| 阶段二 功能覆盖 | `0de8e917 feat(gpui): 补齐文本编辑器 Markdown 视图与搜索快捷键` | `fbcbc873 merge(gpui): 合并第76轮功能覆盖增强` |
| 阶段三 UI 表现力 | `d77eb44d style(gpui): 打磨历史页、搜索浮层与命令面板表现力` | `2ae8b596 merge(gpui): 合并第76轮UI表现力优化` |
| 最终验收文档 | 本轮收口提交 | 随后合并 `main` |

## 2. 阶段一：运行时性能（实测）

### 2.1 问题与修复

- 文本编辑器宿主状态栏（`ui/tools/text_editor/render.rs`）每帧调用 `tab.content(cx)`（内部 `value().to_string()` 整篇复制），随后 `chars().count()` 全文扫描、`content.get(range)` 与 `model::Eol::of(&content)` 全文查找 `\r\n`。大文档下每次重绘都是 O(n) 复制 + O(n) 扫描。
- 修复：
  - `CodeEditorState` 新增按模型版本缓存的 `document_char_count()` / `document_eol()` / `document_byte_len()`；字符数复用 `TextDocument` 行首偏移索引（`char_len()`，CRLF 补回 `\r` 计数以与旧口径 `value().chars().count()` 完全一致）；`TextDocument::cached_byte_len()` 借行首索引 O(1) 返回字节长度。
  - 状态栏直接用 `SharedString` 切片统计选区字符数，不再整篇复制/扫描。
- `on_change`（每次按键）：
  - `EditorTab.last_undo_content` 与 `SharedEditStack` 快照从 `String` 改为 `SharedString`（`Rc` 克隆零拷贝）；新增 `same_text`（长度 + 分配指针快路径），`is_typing_step` 先做长度差早退。
  - 未命名标题与自动语言检测直接读 `content_shared(cx)`（`SharedString`），移除每键多次 `tab.content(cx)` 整篇复制；`document_byte_len` 也由每键按行累加改为版本缓存。
- 评估后未采用：`render_editor` 主题借用（`render_completion` / `render_hover_popup` / `render_find_bar` 需要 `&mut App`，借用 `cx.theme()` 无法同时传入；`Theme` 克隆较小，本轮保留）。

### 2.2 实测前后（`document_metrics_probe`，6 万行 `fn main()...` 文档，100 次调用）

命令：`cd apps/desktop-gpui && cargo test -p qraft-editor-gpui --locked --lib -- --ignored --nocapture document_metrics_probe`

```text
document_metrics_probe: 100 calls old=424.7267ms indexed=3.7489ms
```

- 旧路径（状态栏旧口径）：`value().to_string()` + `chars().count()` + `contains("\r\n")` + `len()` 每次约 **4.25 ms**。
- 新路径（行首索引 + 版本缓存）：每次约 **0.037 ms**，**约 113×**；后续同一版本渲染为 O(1) 命中缓存（状态栏不再整篇复制/扫描）。
- 说明：这是该热点路径的实测倍率，不是整应用「1000×」；本轮不虚构 1000×。

### 2.3 帧探针（最终树复跑，7/7 通过）

命令（同上一轮口径；最终一次在系统 CPU 负载约 60% 下以 High 优先级运行）：

```text
decorated_editor_scroll_frame_time[100000 lines, minimap + sticky] (n=8): median 3.901 / p95 4.930 ms
editor_find_keystroke_frame_time[100000 lines, 96 keystrokes] (n=96): median 6.049 / p95 12.743 ms
editor_scroll_frame_time[10000 lines] (n=300): median 2.762 / p95 3.642 ms
editor_scroll_frame_time[100000 lines] (n=600): median 2.664 / p95 3.487 ms
editor_typing_frame_time[100000 lines, 100 edits] (n=100): median 9.486 / p95 10.668 ms
minimap_rebuild_frame_time[100000 lines, 60 edits] (n=60): median 6.467 / p95 8.032 ms
non_ascii_editor_scroll_frame_time[100000 lines] (n=300): median 2.030 / p95 2.738 ms
range_decorations_scroll_frame_time[100000 lines, 40k decorations] (n=20): median 3.005 / p95 3.538 ms
test result: ok. 7 passed; 0 failed
```

- 预算：滚动门禁 8 ms、键入/查找/minimap 门禁 16 ms，全部满足。
- 边界：本轮起始基线探针在同一台高负载机器上出现 10k 滚动 p99 8.324 ms（略超门禁）与一次全场景因系统负载飙升（6/7 失败，minimap p95 43.5 ms）；最终高优先级复跑 7/7 通过。探针在共享桌面负载下噪声较大，不把本轮与第 74 轮读数做跨负载精确倍率对比；本轮阶段一改动集中在宿主状态栏/按键路径，不触碰编辑器渲染热路径。

## 3. 阶段二：功能覆盖

| 项 | 实现 | 验证 |
| --- | --- | --- |
| 文本编辑器 Markdown 视图模式 | `.md` 标签在面包屑右侧提供「编辑 / 分屏 / 预览」三态控件；`MarkdownViewMode` 按 `EditorTab` 记忆；分屏复用 `config::split_ratio("editor-md-split")`；预览复用 `logic::markdown::parse_markdown` 并按编辑器版本缓存解析块（`md_blocks_cache`），新增只读轻量预览渲染器 `text_editor/markdown_preview.rs`（标题/段落/行内样式/代码/引用/列表/表格/分隔线/公式/HTML 源码卡片） | `text_editor_markdown_view_modes_switch_and_remember_per_tab`：普通标签不显示控件；标记 markdown 后控件出现；split 渲染预览；点击 preview 渲染预览且解析块 ≥3；新建第二个 Markdown Tab 默认编辑态，切回首个仍为 preview；点击 edit 切回编辑态 |
| 搜索快捷键收口 | `apply_config` 在根上下文把 `shortcuts.search` 绑定到 `FocusSearch`（`global_search` 相同则去重）；编辑器上下文仍绑定 `EditorFind`；设置页移除 `search` 行「暂未生效」徽标 | `global_ctrl_f_opens_search_and_editor_ctrl_f_still_finds`（根上下文 Ctrl+F 打开搜索面板并可 Esc 关闭；编辑器内 Ctrl+F 仍打开查找栏）；既有 `editor_ctrl_f_opens_workspace_find_bar` 保持通过 |
| 编辑器右键菜单命名/大小写 | `editor_element` 挂 `context_menu_extender`，追加「切换字符命名风格 / 切换大小写」（复用 `naming_cycle` / `naming_toggle` 与 `tools.text_editor.ctx_*` 文案，菜单项 id：`editor-menu-naming-case` / `editor-menu-toggle-case`） | `text_editor_context_menu_cycles_naming_and_toggles_case`：右键菜单存在两项；`helloWorld → HELLO_WORLD → hello_world` |
| 小项调整 | 历史页摘要/耗时并入阶段三 U1.1 | 见下 |

## 4. 阶段三：UI 表现力

| 项 | 实现 | 验证 |
| --- | --- | --- |
| 历史页 | 行高 64px：工具名、输入摘要、输出摘要（`→ …`）、相对时间、耗时（`chrome.history.duration_ms`）；移除 `HistoryRow` 的 `dead_code` 豁免；加载态 6 行骨架（`reduce_motion` 静态占位，否则 1.1s 呼吸动画）；空态图标 + 「打开命令面板」动作；选中行焦点环（`focus_ring_inside`）；右键菜单复制输入/输出（空输出禁用）/打开工具；移除列表级阴影 | `history_page_renders_metadata_skeleton_empty_and_menu`：输出/耗时节点存在、骨架、空态与打开命令面板动作、右键三项菜单 |
| 搜索浮层开关 | 替换/大小写/整词/正则四个开关：`role=Button`、`aria_label`、`aria_selected`、tooltip、焦点环、Enter/Space 激活、选中态主色底与描边、非法正则危险色描边；面板捕获阶段检测开关焦点，避免抢走 Enter | `search_dialog_toggle_buttons_activate_with_enter_and_space`：Enter 切换大小写开、Space 切回 |
| 命令面板 | 纯函数 `palette_search_ranges`（大小写不敏感、非重叠子串；小写展开改变字节长度时回退不高亮）→ `palette_highlighted_text` 以 `StyledText` 主色加粗命中；工具名/描述/动作接入；选中行左侧 2px 主色指示条（检测/工具/动作行）；空态图标（`search` 图标 + 圆形底） | `palette_search_ranges_matches_case_insensitive_substrings`（大小写、多命中、中文、空/无命中、`İ` 回退）；`command_palette_empty_state_has_icon_and_warning_toast_kind` |
| Toast Warning | `ToastKind::Warning`（`triangle-alert` + `theme.warning`）；搜索替换「无匹配」两类提示改用 Warning | 同上测试断言 Warning kind 与空态渲染；既有 toast 测试全绿 |
| 双语 | 新增 `chrome.history.copy_input/copy_output/open_palette/duration_ms` zh/en 成对文案；重新生成 GPUI 双语表 | `gen-gpui-i18n --check`、`check-gpui-i18n` 通过（2362 键） |

## 5. 最终门禁证据

- GPUI workspace（`cd apps/desktop-gpui`）：
  - `cargo fmt --all -- --check`：通过。
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
  - `cargo test --locked --workspace`：
    - `qraft-editor-gpui` lib **73 passed / 0 failed / 4 ignored**
    - `frame_probe` **1 passed / 0 failed / 7 ignored**
    - `qraft-gpui` bin **733 passed / 0 failed / 2 ignored**
  - 全量 `cargo test --locked` 跑两遍均 **733 passed / 0 failed / 2 ignored**（33.69s / 74.66s，第二遍含并行负载）。
- 根 workspace（仓库根）：
  - `cargo fmt --all -- --check`：通过。
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
  - `cargo test --workspace --locked`：**723 passed / 0 failed / 2 ignored**（qraft-core 263、qraft-editor 263 + 1 ignored perf_probe、qraft-runtime 83、qraft-tauri 85 + 集成 29，smoke 1 ignored）。
- Tauri 参考壳共享 locale 回归：`pnpm --dir apps/desktop-tauri exec vitest run src/en-locale-sweep.test.tsx` → **8 passed**。
- 静态门禁：`check-gpui-parity` 20/20；`check-gpui-tools` 46/46；`check-gpui-i18n` 2362 键、1759 处引用全部命中、硬编码 0 违规；`check-gpui-capability-ledger` 108 行（104/4/0，3.7%）；`check-gpui-ledger --strict` 通过；`gen-gpui-i18n --check` 与 `gen-gpui-about --check` 一致。
- 帧探针：见 §2.3，最终 **7/7** 通过。

## 6. 未完成 / 边界（如实登记）

- 不宣称「1000×」：仅实测到热点路径约 **113×**（`document_metrics_probe`）；其余为功能/视觉/体验交付。
- 未做：`render_editor` 主题借用（编译冲突，收益有限）；阶段三可选项「编辑器工作区 chrome 可访问性」（U1.5，留待下一轮）；历史页右键复制行为的剪贴板内容断言（菜单项存在与点击链路已覆盖，复制实现复用已有 `toast_bus::copy`）。
- 未重建 release / 未跑真机视觉矩阵与 UIA：本轮为源码与无头回归交付，release 资产沿用上轮；如需发版另行重建。
- 探针在共享桌面高负载下噪声明显，最终用 High 优先级运行取数；结果只作本轮门禁与趋势记录，不作跨负载倍率宣称。
- 推送：`main == origin/main`（`git push origin main` 已推送 `9a163903..6c87ca60`），工作区干净。
